use std::borrow::Cow;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use indexmap::IndexMap;
use rand::seq::IndexedRandom;
use serde::Serialize;

use crate::error::Error;
use crate::process::{Launcher, Worker};
use crate::protocol::{Entry, Reply, Request, Run};
use crate::source;

const MAX_WORLDS: usize = 64;
const MAX_RUNNING: usize = 4;
const NAME_LENGTH: usize = 6;
const NAME_LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
const OPENING_CHARACTERS: usize = 80;

type SharedWorld = Arc<tokio::sync::Mutex<World>>;

#[derive(Debug)]
pub(crate) struct Worlds {
    launcher: Launcher,
    worlds: Mutex<IndexMap<String, SharedWorld>>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Listing {
    worlds: Vec<Summary>,
}

#[derive(Debug, Serialize)]
struct Summary {
    world_id: String,
    changes: usize,
    begins: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct Undone {
    world_id: String,
    undone: String,
}

impl Worlds {
    #[must_use]
    pub(crate) fn new(launcher: Launcher) -> Self {
        Self {
            launcher,
            worlds: Mutex::default(),
        }
    }

    pub(crate) async fn run(
        &self,
        world: Option<&str>,
        code: String,
        guided: bool,
    ) -> Result<Reply, Error> {
        let (name, shared) = match world {
            Some(name) => (name.to_owned(), self.find(name)?),
            None => match self.named_in(&code) {
                Some(name) => return Err(Error::MisplacedId(name)),
                None => (new_name(), SharedWorld::default()),
            },
        };
        let twin = match world {
            Some(_) => None,
            None => self.holding(&code),
        };
        let request = Request::Run(Run {
            world: name.clone(),
            new: world.is_none(),
            code,
            time: now(),
            twin,
            guided,
        });
        let mut open = shared.lock().await;
        let reply = open.ask(&self.launcher, &name, &request).await?;
        let begun = world.is_none() && !open.journal.is_empty();
        drop(open);
        if begun {
            self.add(name, shared);
        }
        Ok(reply)
    }

    pub(crate) async fn state(&self, world: &str) -> Result<Reply, Error> {
        let shared = self.find(world)?;
        let request = Request::State {
            world: world.to_owned(),
        };
        let mut open = shared.lock().await;
        open.ask(&self.launcher, world, &request).await
    }

    pub(crate) async fn source(&self, world: &str) -> Result<String, Error> {
        let shared = self.find(world)?;
        let open = shared.lock().await;
        Ok(source::program(&open.journal))
    }

    pub(crate) async fn undo(&self, world: &str) -> Result<Undone, Error> {
        let shared = self.find(world)?;
        let mut open = shared.lock().await;
        let undone = open
            .journal
            .pop()
            .ok_or_else(|| Error::NothingToUndo(world.to_owned()))?;
        open.worker = None;
        Ok(Undone {
            world_id: world.to_owned(),
            undone: undone.code,
        })
    }

    pub(crate) async fn list(&self) -> Listing {
        let known = self.registry().clone();
        let mut worlds = Vec::with_capacity(known.len());
        for (world_id, shared) in known.into_iter().rev() {
            let open = shared.lock().await;
            worlds.push(Summary {
                world_id,
                changes: open.journal.len(),
                begins: open.opening(),
            });
        }
        Listing { worlds }
    }

    fn registry(&self) -> MutexGuard<'_, IndexMap<String, SharedWorld>> {
        self.worlds.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn named_in(&self, code: &str) -> Option<String> {
        let worlds = self.registry();
        worlds.keys().find(|name| code.contains(*name)).cloned()
    }

    fn holding(&self, code: &str) -> Option<String> {
        let worlds = self.registry();
        let mut latest = worlds.iter().rev();
        let twin = latest.find(|(_, world)| {
            world
                .try_lock()
                .is_ok_and(|open| matches!(open.journal.as_slice(), [entry] if entry.code == code))
        });
        twin.map(|(name, _)| name.clone())
    }

    fn find(&self, name: &str) -> Result<SharedWorld, Error> {
        let mut worlds = self.registry();
        let world = worlds
            .shift_remove(name)
            .ok_or_else(|| Error::UnknownWorld(name.to_owned()))?;
        worlds.insert(name.to_owned(), Arc::clone(&world));
        rest(&worlds);
        Ok(world)
    }

    fn add(&self, name: String, world: SharedWorld) {
        let mut worlds = self.registry();
        worlds.insert(name, world);
        if worlds.len() > MAX_WORLDS {
            worlds.shift_remove_index(0);
        }
        rest(&worlds);
    }
}

fn rest(worlds: &IndexMap<String, SharedWorld>) {
    for world in worlds.values().rev().skip(MAX_RUNNING) {
        if let Ok(mut idle) = world.try_lock() {
            idle.worker = None;
        }
    }
}

#[derive(Debug, Default)]
struct World {
    journal: Vec<Entry>,
    building: Duration,
    worker: Option<Worker>,
}

impl World {
    async fn ask(
        &mut self,
        launcher: &Launcher,
        name: &str,
        request: &Request<'_>,
    ) -> Result<Reply, Error> {
        let mut worker = self.worker(launcher, name).await?;
        let started = Instant::now();
        let mut reply = worker.ask(request, launcher.timeout).await?;
        self.worker = Some(worker);
        if let Some(entry) = reply.entry.take() {
            self.journal.push(entry);
            self.building += started.elapsed();
        }
        Ok(reply)
    }

    async fn worker(&mut self, launcher: &Launcher, name: &str) -> Result<Worker, Error> {
        if let Some(mut worker) = self.worker.take()
            && worker.is_running()
        {
            return Ok(worker);
        }
        let mut worker = Worker::start(launcher)?;
        if self.journal.is_empty() {
            return Ok(worker);
        }
        let request = Request::Rebuild(Cow::Borrowed(&self.journal));
        let limit = launcher.timeout + self.building * 2;
        let reason = match worker.ask(&request, limit).await {
            Ok(reply) if reply.failed => reply.text,
            Ok(_) => return Ok(worker),
            Err(error) => error.to_string(),
        };
        Err(Error::Rebuild {
            world: name.to_owned(),
            reason,
        })
    }

    fn opening(&self) -> String {
        self.journal
            .iter()
            .flat_map(|entry| entry.code.lines())
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default()
            .chars()
            .take(OPENING_CHARACTERS)
            .collect()
    }
}

fn new_name() -> String {
    let mut random = rand::rng();
    let letters = std::iter::repeat_with(|| NAME_LETTERS.choose(&mut random))
        .take(NAME_LENGTH)
        .flatten()
        .copied()
        .map(char::from);
    "w-".chars().chain(letters).collect()
}

fn now() -> u64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

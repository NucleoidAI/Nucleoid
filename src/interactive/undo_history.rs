use std::borrow::Cow;
use std::collections::VecDeque;
use std::mem;
use std::sync::Arc;

use nucleoid::graph::Graph;
use nucleoid::state::State;
use nucleoid::transaction::Transaction;
use nucleoid::{CompiledProgram, Runtime, Value};

use super::{CLEAR, MAX_UNDO_CHANGES, MAX_UNDO_STEPS, NOTHING_TO_UNDO};
use crate::compiled_source::CompiledSource;
use crate::diagnostics::InputError;

const NOTHING_TO_REDO: &str = "Nothing to redo.";

#[derive(Debug, Default)]
pub(crate) struct UndoHistory {
    pub(super) steps: VecDeque<UndoStep>,
    undone: Vec<UndoStep>,
    pub(super) changes: usize,
    pub(super) settled: Vec<Arc<str>>,
}

#[derive(Debug)]
pub(super) struct UndoStep {
    pub(super) input: Input,
    pub(super) changes: usize,
    restore: Restore,
}

#[derive(Debug)]
pub(super) enum Input {
    Typed(Arc<str>),
    Loaded { command: String, text: Arc<str> },
    Clear,
}

impl Input {
    pub(super) fn text(&self) -> Option<&Arc<str>> {
        match self {
            Self::Typed(text) | Self::Loaded { text, .. } => Some(text),
            Self::Clear => None,
        }
    }

    fn name(&self) -> Cow<'_, str> {
        match self {
            Self::Typed(text) => Cow::Owned(summary(text)),
            Self::Loaded { command, .. } => Cow::Borrowed(command),
            Self::Clear => Cow::Borrowed(CLEAR),
        }
    }
}

#[derive(Debug)]
enum Restore {
    Rollback(Transaction),
    World(Box<World>),
}

impl Restore {
    fn reverse(&mut self, runtime: &mut Runtime) {
        match self {
            Self::Rollback(transaction) => {
                *transaction =
                    transaction.rollback_undoable(&mut runtime.state, &mut runtime.graph);
            }
            Self::World(world) => {
                mem::swap(&mut runtime.state, &mut world.state);
                mem::swap(&mut runtime.graph, &mut world.graph);
            }
        }
    }
}

#[derive(Debug)]
struct World {
    state: State,
    graph: Graph,
}

impl UndoHistory {
    #[must_use]
    pub(crate) fn new(opening: Vec<Arc<str>>) -> Self {
        Self {
            settled: opening,
            ..Self::default()
        }
    }

    pub(crate) fn run(&mut self, runtime: &mut Runtime, source: &str) -> Result<Value, InputError> {
        let program = CompiledProgram::new(source).map_err(InputError::Compile)?;
        let run = runtime
            .run_compiled_undoable(&program)
            .map_err(InputError::Run)?;
        Ok(self.record_run(run, |_| Input::Typed(Arc::from(source))))
    }

    pub(crate) fn load(
        &mut self,
        runtime: &mut Runtime,
        command: &str,
        source: &str,
    ) -> Result<Value, InputError> {
        let compiled = CompiledSource::new(source).map_err(InputError::Compile)?;
        let run = runtime
            .run_compiled_undoable(&compiled.program)
            .map_err(InputError::Run)?;
        Ok(self.record_run(run, |history| Input::Loaded {
            command: command.to_owned(),
            text: history.shared(&compiled.session_text()),
        }))
    }

    fn record_run(
        &mut self,
        (value, transaction): (Value, Transaction),
        input: impl FnOnce(&Self) -> Input,
    ) -> Value {
        if !transaction.is_empty() {
            self.record(UndoStep {
                input: input(self),
                changes: transaction.len(),
                restore: Restore::Rollback(transaction),
            });
        }
        value
    }

    fn shared(&self, source: &str) -> Arc<str> {
        self.settled
            .iter()
            .chain(self.steps.iter().filter_map(|step| step.input.text()))
            .find(|kept| kept.as_ref() == source)
            .map_or_else(|| Arc::from(source), Arc::clone)
    }

    pub(crate) fn clear(&mut self, runtime: &mut Runtime) {
        let graph = runtime.graph.clone();
        let state = mem::take(&mut runtime.state);
        runtime.clear();
        self.record(UndoStep {
            input: Input::Clear,
            changes: graph.len(),
            restore: Restore::World(Box::new(World { state, graph })),
        });
    }

    pub(crate) fn undo(&mut self, runtime: &mut Runtime) -> String {
        let Some(mut step) = self.steps.pop_back() else {
            return NOTHING_TO_UNDO.to_owned();
        };
        step.restore.reverse(runtime);
        let reply = format!("Undid '{}'.", step.input.name());
        self.undone.push(step);
        self.check();
        reply
    }

    pub(crate) fn redo(&mut self, runtime: &mut Runtime) -> String {
        let Some(mut step) = self.undone.pop() else {
            return NOTHING_TO_REDO.to_owned();
        };
        step.restore.reverse(runtime);
        let reply = format!("Redid '{}'.", step.input.name());
        self.steps.push_back(step);
        self.check();
        reply
    }

    fn record(&mut self, step: UndoStep) {
        let forgotten: usize = self.undone.drain(..).map(|undone| undone.changes).sum();
        self.changes = self.changes.saturating_sub(forgotten);
        self.changes = self.changes.saturating_add(step.changes);
        self.steps.push_back(step);
        while self.steps.len() > 1
            && (self.steps.len() > MAX_UNDO_STEPS || self.changes > MAX_UNDO_CHANGES)
        {
            let Some(oldest) = self.steps.pop_front() else {
                break;
            };
            self.changes = self.changes.saturating_sub(oldest.changes);
            match oldest.input {
                Input::Typed(text) | Input::Loaded { text, .. } => self.settled.push(text),
                Input::Clear => self.settled = Vec::new(),
            }
        }
        self.check();
    }

    fn check(&self) {
        let kept = self.steps.len() + self.undone.len();
        debug_assert!(kept <= MAX_UNDO_STEPS);
        debug_assert!(kept <= 1 || self.changes <= MAX_UNDO_CHANGES);
        debug_assert_eq!(
            self.changes,
            self.steps
                .iter()
                .chain(&self.undone)
                .map(|step| step.changes)
                .sum::<usize>()
        );
    }
}

fn summary(input: &str) -> String {
    let mut lines = input.lines().map(str::trim).filter(|line| !line.is_empty());
    let first = lines.next().unwrap_or_default();
    if lines.next().is_some() {
        format!("{first} ...")
    } else {
        first.to_owned()
    }
}

#[cfg(test)]
mod tests;

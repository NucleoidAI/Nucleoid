use indexmap::IndexSet;
use std::sync::Arc;

use super::{Observed, Tracking, TrackingFrame, TrackingMode};
use crate::error::Result;
use crate::graph::{NodeKey, ShapeKey};
use crate::runtime::Runtime;
use crate::stack::Fact;
use crate::value::{Newcomers, ObjectId};

#[derive(Debug, Clone)]
pub(crate) struct Silent {
    quiet: Quiet,
    newcomers: Newcomers,
    follows: Follows,
    muted: Arc<IndexSet<NodeKey>>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Quiet {
    pub missing: IndexSet<NodeKey>,
    pub own: Reads,
    pub started: Reads,
    pub assigned: IndexSet<NodeKey>,
    pub compared: IndexSet<NodeKey>,
    pub kept: IndexSet<NodeKey>,
    pub nulled: IndexSet<NodeKey>,
}

#[derive(Debug)]
pub(crate) struct Noted<T> {
    pub value: T,
    pub loud: Reads,
    pub quiet: Quiet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Follows {
    Newcomers,
    Everything,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Reads {
    pub keys: IndexSet<NodeKey>,
    pub observed: Observed,
}

impl Reads {
    fn of(frame: TrackingFrame) -> Self {
        Reads {
            keys: frame.keys,
            observed: Observed {
                shapes: frame.shapes,
                names: frame.names,
            },
        }
    }

    fn absorb(&mut self, frame: &TrackingFrame) {
        self.keys.extend(frame.keys.iter().cloned());
        let observed = &mut self.observed;
        observed.shapes.extend(frame.shapes.iter().cloned());
        observed.names.extend(frame.names.iter().cloned());
    }

    pub(crate) fn forget_definitions(&mut self) {
        let shapes = &mut self.observed.shapes;
        shapes.retain(|shape| !shape.is_definition());
    }

    pub(crate) fn note_grounds(&mut self) {
        let shapes = self.observed.shapes.iter();
        self.keys.extend(shapes.filter_map(ShapeKey::ground));
    }

    pub(crate) fn forget(&mut self, newcomers: Newcomers) {
        self.keys.retain(|key| !newcomers.own(key.as_str()));
        let observed = &mut self.observed;
        let is_new = |shape: &ShapeKey| shape.place().is_some_and(|place| newcomers.own(place));
        observed.shapes.retain(|shape| !is_new(shape));
        observed
            .names
            .retain(|object| !newcomers.own(object.as_str()));
    }
}

impl Tracking {
    pub(super) fn note_silent(&mut self, frame: &TrackingFrame, is_draining: bool) {
        if let Some(silent) = &mut self.silent {
            let quiet = &mut silent.quiet;
            let reads = if is_draining && silent.follows == Follows::Everything {
                &mut quiet.started
            } else {
                &mut quiet.own
            };
            reads.absorb(frame);
        }
    }

    fn quiet_of_everything(&mut self) -> Option<&mut Quiet> {
        let silent = self.silent.as_mut()?;
        (silent.follows == Follows::Everything).then_some(&mut silent.quiet)
    }

    pub(crate) fn note_missing(&mut self, name: &str) {
        if let Some(silent) = &mut self.silent {
            silent.quiet.missing.insert(NodeKey::variable(name));
        }
    }

    pub(crate) fn note_kept(&mut self, statement: NodeKey) {
        if let Some(silent) = &mut self.silent {
            silent.quiet.kept.insert(statement);
        }
    }

    pub(crate) fn hears_null_of(&mut self, statement: &NodeKey) -> bool {
        let Some(silent) = &mut self.silent else {
            return true;
        };
        if silent.muted.contains(statement) {
            return false;
        }
        silent.quiet.nulled.insert(statement.clone());
        true
    }

    pub(crate) fn set_aside(
        &mut self,
        statement: &NodeKey,
        instance: Option<&ObjectId>,
    ) -> Option<Box<Silent>> {
        self.silent.take_if(|silent| {
            let newcomers = silent.newcomers;
            let is_new = instance.is_some_and(|instance| newcomers.own(instance.as_str()));
            silent.follows == Follows::Newcomers && !is_new && !newcomers.own(statement.as_str())
        })
    }

    pub(crate) fn resume(&mut self, aside: Option<Box<Silent>>) {
        if aside.is_some() {
            self.silent = aside;
        }
    }
}

impl Runtime {
    pub(crate) fn with_observation<T>(
        &mut self,
        newcomers: Newcomers,
        follows: Follows,
        muted: Arc<IndexSet<NodeKey>>,
        operation: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<Noted<T>> {
        let outer = self.tracking.silent.replace(Box::new(Silent {
            quiet: Quiet::default(),
            newcomers,
            follows,
            muted,
        }));
        let observed = self.tracked(TrackingMode::Isolated, |runtime| {
            let value = operation(runtime)?;
            Ok((value, runtime.tracking.silent.take()))
        });
        self.tracking.silent = outer;
        observed.map(|((value, silent), frame)| Noted {
            value,
            loud: Reads::of(frame),
            quiet: silent.map(|silent| silent.quiet).unwrap_or_default(),
        })
    }

    pub(crate) fn note_assigned(&mut self, key: &NodeKey) {
        if let Some(quiet) = self.tracking.quiet_of_everything() {
            quiet.assigned.insert(key.clone());
        }
    }

    pub(crate) fn note_compared(&mut self, fact: Fact<'_>) {
        let Some(quiet) = self.tracking.quiet_of_everything() else {
            return;
        };
        let key = fact.node();
        let node = self.graph.retrieve(&key);
        if node.is_some_and(|node| !node.dependents.is_empty()) {
            quiet.compared.insert(key.clone());
        }
        quiet.assigned.insert(key);
    }

    pub(crate) fn unobserved<T>(&mut self, operation: impl FnOnce(&mut Self) -> T) -> T {
        let silent = self.tracking.silent.take();
        let result = operation(self);
        self.tracking.silent = silent;
        result
    }
}

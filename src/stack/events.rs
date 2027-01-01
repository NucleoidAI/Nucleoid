use std::collections::BTreeSet;
use std::mem;
use std::sync::Arc;

use super::Stack;
use crate::error::{Error, Result};
use crate::graph::NodeKey;
use crate::nuc::Nuc;
use crate::nuc::when::When;
use crate::runtime::Runtime;
use crate::runtime::error_traces::Change;
use crate::value::ObjectId;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Turn {
    sequence: u64,
    key: NodeKey,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    FirstTests,
    Suite,
    LaterTests,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Events {
    tests: BTreeSet<Turn>,
    due: BTreeSet<Turn>,
    changes: usize,
    phase: Phase,
    reevaluations: usize,
}

#[derive(Debug)]
enum Next {
    Test(Turn),
    Suite(Turn),
}

impl Events {
    pub(super) fn begin_drain(&mut self) {
        if self.phase == Phase::Idle {
            self.reevaluations = 0;
        }
    }

    fn begin_rounds(&mut self) {
        debug_assert_eq!(self.phase, Phase::Idle);
        debug_assert!(self.due.is_empty());
        self.phase = Phase::FirstTests;
    }

    fn end_rounds(&mut self) {
        self.phase = Phase::Idle;
        self.reevaluations = 0;
    }

    fn next(&mut self) -> Option<Next> {
        self.tests
            .pop_first()
            .map(Next::Test)
            .or_else(|| self.due.pop_first().map(Next::Suite))
    }

    pub(super) fn clear(&mut self) {
        self.tests.clear();
        self.due.clear();
    }
}

impl Stack {
    pub(crate) fn await_test(&mut self, sequence: u64, key: NodeKey, cause: Option<&Arc<Change>>) {
        if let Some(cause) = cause {
            self.keep_cause(&key, cause);
        }
        self.events.tests.insert(Turn { sequence, key });
    }

    fn is_unsettled(&self) -> bool {
        self.draining || self.events.phase == Phase::Suite || self.events.changes > 0
    }

    pub(crate) fn forget_events(&mut self) {
        self.events.clear();
    }

    pub(crate) fn keep_count_of(&mut self, other: &Stack) {
        self.events.reevaluations = other.events.reevaluations;
    }
}

impl Runtime {
    pub(crate) fn as_one_change<T>(&mut self, change: impl FnOnce(&mut Self) -> T) -> T {
        self.stack.events.changes += 1;
        let changed = change(self);
        debug_assert!(self.stack.events.changes > 0);
        self.stack.events.changes -= 1;
        changed
    }

    pub(crate) fn carry_out_whole<T>(&mut self, suite: impl FnOnce(&mut Self) -> T) -> T {
        let standing = !self.is_imperative();
        self.enter_imperative();
        let carried_out = if standing {
            self.as_one_change(suite)
        } else {
            suite(self)
        };
        self.leave_imperative();
        carried_out
    }

    pub(crate) fn settle_events(&mut self) -> Result<()> {
        if self.stack.is_unsettled() {
            return Ok(());
        }
        if self.stack.events.tests.is_empty() {
            self.stack.events.reevaluations = 0;
            return Ok(());
        }

        self.stack.events.begin_rounds();
        let result = self.with_isolated_reads(Self::act_in_rounds);
        self.stack.events.end_rounds();

        if result.is_err() {
            self.stack.clear();
        }
        result
    }

    fn act_in_rounds(&mut self) -> Result<()> {
        while let Some(next) = self.next_event()? {
            match next {
                Next::Test(turn) => self.test_event(turn)?,
                Next::Suite(turn) => self.carry_out_event(&turn)?,
            }
        }
        Ok(())
    }

    fn next_event(&mut self) -> Result<Option<Next>> {
        self.drain_pending()?;
        Ok(self.stack.events.next())
    }

    pub(super) fn count_reevaluation(&mut self) -> Result<()> {
        self.stack.events.reevaluations += 1;
        if self.stack.events.reevaluations > self.inquiries.propagation_limit() {
            self.inquiries.note_run_away();
            return Err(Error::type_error("Propagation did not settle"));
        }
        Ok(())
    }

    fn event_at(&self, turn: &Turn) -> Option<(When, Option<ObjectId>)> {
        let node = self.graph.retrieve(&turn.key)?;
        match &node.node {
            Some(Nuc::When(when)) if node.sequence == turn.sequence => {
                Some((when.clone(), node.instance.clone()))
            }
            _ => None,
        }
    }

    fn test_event(&mut self, turn: Turn) -> Result<()> {
        let Some((mut when, instance)) = self.event_at(&turn) else {
            return Ok(());
        };
        let key = &turn.key;
        let cause = self.stack.causes.get(key).cloned();
        let evaluating = self.begin_rerun(key);
        let result = self.while_testing(key, |runtime| {
            if when.was_tested() || runtime.stack.events.phase == Phase::LaterTests {
                runtime.count_reevaluation()?;
            }
            when.test(runtime, key, instance.as_ref())
        });
        if self.end_evaluation(evaluating, result)? {
            if let Some(cause) = &cause {
                self.stack.keep_cause(key, cause);
            }
            self.stack.events.due.insert(turn);
        } else {
            self.stack.events.due.remove(&turn);
        }
        Ok(())
    }

    fn while_testing<T>(
        &mut self,
        key: &NodeKey,
        test: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let started = self.stack.running.insert(key.clone());
        debug_assert!(started);
        let deleted = self.deleted.clone();
        self.stack.draining = true;
        let result = test(self);
        self.stack.draining = false;
        self.deleted = deleted;
        let finished = self.stack.running.shift_remove(key);
        debug_assert!(finished);
        result
    }

    fn carry_out_event(&mut self, turn: &Turn) -> Result<()> {
        let Some((when, instance)) = self.event_at(turn) else {
            return Ok(());
        };
        self.mark_event(&turn.key);
        let evaluating = self.begin_rerun(&turn.key);
        let due = mem::take(&mut self.stack.events.due);
        self.stack.events.phase = Phase::Suite;
        let result = when.carry_out(self, instance.as_ref());
        self.stack.events.phase = Phase::LaterTests;
        debug_assert!(self.stack.events.due.is_empty());
        self.stack.events.due = due;
        self.end_evaluation(evaluating, result)
    }

    fn mark_event(&mut self, key: &NodeKey) {
        if self.transaction.needs_node(key) {
            let before = self.graph.retrieve(key).cloned();
            self.transaction.record_node(key, before);
        }
        let node = self.graph.get_mut(key).and_then(|node| node.node.as_mut());
        debug_assert!(matches!(node, Some(Nuc::When(_))));
        if let Some(Nuc::When(when)) = node {
            when.mark();
        }
    }
}

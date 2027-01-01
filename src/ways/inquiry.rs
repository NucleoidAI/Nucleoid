use std::collections::HashMap;

use crate::error::{Error, Result};
use crate::graph::{NodeKey, NodeKind};
use crate::runtime::Runtime;
use crate::stack::{MAX_PROPAGATION, Stack};

const MAX_NESTED: usize = 4;
const MAX_ROUNDS: usize = 1_000;
const MAX_PROPAGATION_AGAIN: usize = 1_000;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Inquiry {
    depth: usize,
    is_woken: bool,
    is_counted: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Inquiries {
    current: Inquiry,
    rounds: HashMap<NodeKey, usize>,
    has_run_away: bool,
}

impl Inquiries {
    fn open(&mut self, stack: &Stack) -> Result<Inquiry> {
        if self.current.depth == MAX_NESTED {
            return Err(Error::type_error(format!(
                "ways asks at most {MAX_NESTED} queries inside each other"
            )));
        }
        self.count_round(stack)?;
        let outer = self.current;
        self.has_run_away &= outer.depth > 0;
        self.current.depth += 1;
        Ok(outer)
    }

    fn count_round(&mut self, stack: &Stack) -> Result<()> {
        let is_first = !self.current.is_counted && self.current.depth == 0;
        if !is_first || !stack.is_draining() {
            return Ok(());
        }
        self.current.is_counted = true;
        if let Some(statement) = stack.innermost().cloned() {
            let rounds = self.rounds.entry(statement).or_default();
            *rounds += 1;
            if *rounds > MAX_ROUNDS {
                return Err(Error::type_error("Propagation did not settle"));
            }
        }
        Ok(())
    }

    pub(crate) fn begin_rounds(&mut self) {
        if self.current.depth == 0 {
            self.rounds.clear();
        }
    }

    pub(crate) fn wake(&mut self) -> Inquiry {
        let outer = self.current;
        self.current.is_woken = outer.depth > 0;
        self.current.is_counted = false;
        outer
    }

    pub(crate) fn resume(&mut self, outer: Inquiry) {
        let entered = self.current.depth.checked_sub(outer.depth);
        debug_assert!(matches!(entered, Some(0 | 1)));
        self.current = outer;
    }

    #[must_use]
    pub(crate) fn propagation_limit(&self) -> usize {
        if self.has_run_away && self.current.depth > 0 {
            MAX_PROPAGATION_AGAIN
        } else {
            MAX_PROPAGATION
        }
    }

    pub(crate) fn note_run_away(&mut self) {
        self.has_run_away = true;
    }
}

impl Runtime {
    pub(super) fn inquire(&mut self) -> Result<Option<Inquiry>> {
        if self.inquiries.current.is_woken {
            if let Some(statement) = self.stack.innermost().cloned() {
                self.tracking.note_kept(statement);
            }
            return Ok(None);
        }
        self.inquiries.open(&self.stack).map(Some)
    }

    #[must_use]
    pub(crate) fn keeps_its_answer(&self, statement: &NodeKey) -> bool {
        self.inquiries.current.depth > 0 && self.answers(statement)
    }

    #[must_use]
    pub(super) fn answers(&self, statement: &NodeKey) -> bool {
        let node = self.graph.retrieve(statement);
        node.is_some_and(|node| matches!(node.kind, NodeKind::Variable | NodeKind::Property))
            && self.graph.asks_ways(statement)
    }
}

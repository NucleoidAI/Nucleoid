use std::collections::HashMap;
use std::mem;
use std::sync::Arc;

use super::Query;
use super::arena::Id;
use super::footprint::Footprint;
use super::formula::Leaf;
use super::goal::{Step, StepKind};
use super::region::{Back, Marks, Spot};
use super::way::Token;
use crate::error::Result;
use crate::graph::NodeKey;

#[derive(Debug, Default)]
pub(super) struct Asides {
    of_latches: HashMap<NodeKey, Arc<Marks>>,
    beside: usize,
}

impl Query<'_> {
    pub(super) fn under<T>(
        &mut self,
        latch: Option<NodeKey>,
        operation: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let outside = mem::replace(&mut self.latch, latch);
        let result = operation(self);
        self.latch = outside;
        result
    }

    pub(super) fn latch_behind(&mut self, reach: Footprint) -> Result<Option<NodeKey>> {
        let Some(latch) = self.latch.clone() else {
            return Ok(None);
        };
        let reach = self.follow_back(reach, Back::ThroughRules)?;
        Ok(reach.has(&latch).then_some(latch))
    }

    pub(super) fn aside(&mut self, marks: &Marks, latch: &NodeKey) -> Arc<Marks> {
        if self.asides.beside != marks.serial {
            self.forget_asides();
            self.asides.beside = marks.serial;
        }
        if let Some(aside) = self.asides.of_latches.get(latch) {
            return aside.clone();
        }
        let aside = Arc::new(marks.beside(&Spot::Key(latch.clone()), &self.region));
        self.asides.of_latches.insert(latch.clone(), aside.clone());
        aside
    }

    pub(super) fn forget_asides(&mut self) {
        self.asides.of_latches.clear();
    }

    pub(super) fn is_in_circle(&mut self, leaf: Id<Leaf>) -> Result<bool> {
        let subject = self.leaves.get(leaf)?.subject;
        let env = self.subjects.get(subject)?.env;
        let Some(statement) = self.envs.get(env)?.statement().cloned() else {
            return Ok(false);
        };
        let behind = self.reach_behind(leaf, Back::ThroughEverything)?;
        if behind.has(&statement) {
            return Ok(true);
        }
        let Some(writer) = self.writer(&statement) else {
            return Ok(false);
        };
        Ok(self.writers.get(writer)?.writes_into(&behind))
    }

    pub(super) fn is_latched(&self, key: &NodeKey, open: &[Id<Step>]) -> Result<bool> {
        for step in open {
            if let StepKind::Rule {
                slot,
                latches: true,
                ..
            } = &self.steps.get(*step)?.kind
            {
                if slot.key == *key {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    pub(super) fn reads_within(&self, inner: &[Token], key: &NodeKey) -> Result<bool> {
        for token in inner {
            if let Token::Held(leaf) = token {
                let leaf = self.leaves.get(*leaf)?;
                if leaf.latch.as_ref() == Some(key) || leaf.reads.contains(key) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    pub(super) fn turns_on_itself(&mut self, token: Token, open: &[Id<Step>]) -> Result<bool> {
        let (leaf, is_listed) = match token {
            Token::Listed(leaf) | Token::Told { asked: leaf, .. } => (leaf, true),
            Token::Held(leaf) | Token::Answered(leaf) => (leaf, false),
            Token::Enter(_) | Token::Exit | Token::Fork => return Ok(false),
        };
        for step in open {
            let StepKind::Rule {
                slot,
                author,
                latches,
                ..
            } = &self.steps.get(*step)?.kind
            else {
                continue;
            };
            if *author == slot.key || (*latches && matches!(token, Token::Held(_))) {
                continue;
            }
            let key = slot.key.clone();
            let is_read = if is_listed {
                let grounds = self.reach_behind(leaf, Back::ThroughRules)?;
                grounds.keys.contains(&key)
            } else {
                self.leaves.get(leaf)?.reads.contains(&key)
            };
            if is_read {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

use std::collections::HashMap;

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::formula::{Branch, Formula, Leaf, Part};
use super::goal::{Step, StepKind};
use super::region::{Back, Marks};
use super::rivals::Verdict;
use super::way::{Token, listed_in};
use crate::error::Result;

#[derive(Debug, Clone, Copy)]
pub(super) enum Passage {
    Free,
    Contested(Id<Leaf>),
    Moved(Id<Leaf>),
    Excluded,
}

#[derive(Debug, Default)]
pub(super) struct Contests {
    passages: HashMap<Id<Step>, Passage>,
    verdicts: HashMap<(Id<Step>, Option<Id<Part>>), Verdict>,
}

impl Query<'_> {
    pub(super) fn passage(&mut self, id: Id<Step>) -> Result<Passage> {
        let Some(current) = &self.context else {
            return Ok(Passage::Free);
        };
        if let Some(known) = current.contests.passages.get(&id) {
            return Ok(*known);
        }
        let step = self.steps.get(id)?.clone();
        self.admit_step(&step)?;
        let passage = self.within(|query, context| {
            let marks = &context.marks;
            if marks.has_any(&step.supports) {
                return Ok(Passage::Moved(step.start));
            }
            let is_stated = match &step.kind {
                StepKind::Rule {
                    slot,
                    may_be_stated,
                    ..
                } => *may_be_stated && marks.may_state(&slot.key),
                StepKind::Path | StepKind::Members | StepKind::Guard | StepKind::Passing => false,
            };
            Ok(if is_stated || query.has_moved_rival(&step, marks)? {
                Passage::Contested(step.start)
            } else {
                Passage::Free
            })
        })?;
        let mut passage = passage.unwrap_or(Passage::Free);
        if matches!(passage, Passage::Free) {
            for given in self.given_beside(step.start)? {
                if self.excludes(given, step.start)? {
                    passage = Passage::Excluded;
                }
            }
        }
        if let Some(changed) = &mut self.context {
            changed.contests.passages.insert(id, passage);
        }
        Ok(passage)
    }

    pub(super) fn guards_of(&mut self, id: Id<Step>) -> Result<Vec<Id<Formula>>> {
        let guards = self.within(|query, context| query.guards_against(id, &context.marks))?;
        Ok(guards.unwrap_or_default())
    }

    pub(super) fn contested(
        &mut self,
        step: Id<Step>,
        branches: Vec<Branch>,
    ) -> Result<Vec<Branch>> {
        let mut found = Vec::with_capacity(branches.len());
        let mut pending: Vec<(Id<Step>, Branch)> = branches
            .into_iter()
            .rev()
            .map(|branch| (step, branch))
            .collect();
        let mut is_taken_back = false;
        while let Some((id, branch)) = pending.pop() {
            match self.verdict_on(id, branch)? {
                Verdict::Stands => found.extend(self.through(id, &[branch])),
                Verdict::TakeBack if is_taken_back => {}
                Verdict::TakeBack => {
                    is_taken_back = true;
                    found.extend(self.at_leaf(self.steps.get(id)?.start)?);
                }
                Verdict::Guard {
                    step: guarded,
                    formula,
                } => {
                    for guard in self.combine(formula)?.into_iter().rev() {
                        pending.push((guarded, self.joined(branch, guard)));
                    }
                }
            }
        }
        self.pruned(found)
    }

    pub(super) fn judge(
        &mut self,
        id: Id<Step>,
        inner: &[Token],
        listed: &IndexSet<Id<Leaf>>,
        marks: &Marks,
    ) -> Result<Verdict> {
        let is_moved = marks.has_any(&self.steps.get(id)?.supports);
        if is_moved || self.is_stated_beside(id, inner, listed, marks)? {
            return Ok(Verdict::TakeBack);
        }
        self.judge_rivals(id, inner, marks)
    }

    fn is_stated_beside(
        &mut self,
        id: Id<Step>,
        inner: &[Token],
        listed: &IndexSet<Id<Leaf>>,
        marks: &Marks,
    ) -> Result<bool> {
        let StepKind::Rule {
            slot,
            may_be_stated: true,
            ..
        } = &self.steps.get(id)?.kind
        else {
            return Ok(false);
        };
        let key = slot.key.clone();
        if !marks.may_state(&key) {
            return Ok(false);
        }
        let inside = listed_in(inner);
        for leaf in listed.iter().filter(|leaf| !inside.contains(*leaf)) {
            let grounds = self.reach_behind(*leaf, Back::ThroughEverything)?;
            if grounds.has(&key) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn verdict_on(&mut self, id: Id<Step>, branch: Branch) -> Result<Verdict> {
        let Some(current) = &self.context else {
            return Ok(Verdict::Stands);
        };
        let entry = (id, branch.part);
        if let Some(known) = current.contests.verdicts.get(&entry) {
            return Ok(*known);
        }
        let tokens = self.flatten(branch)?;
        let judged =
            self.within(|query, context| query.judge(id, &tokens, &context.given, &context.marks))?;
        let verdict = judged.unwrap_or(Verdict::Stands);
        if let Some(changed) = &mut self.context {
            changed.contests.verdicts.insert(entry, verdict);
        }
        Ok(verdict)
    }
}

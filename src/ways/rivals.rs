use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::children::is_eager;
use super::formula::{Formula, Leaf, Shape};
use super::goal::{Step, StepKind};
use super::region::Marks;
use super::slot::Slot;
use super::test::{Ask, Judgement};
use super::way::Token;
use super::writers::{Reach, Writer};
use crate::error::Result;
use crate::graph::NodeKey;

#[derive(Debug, Clone, Copy)]
pub(super) enum Verdict {
    Stands,
    TakeBack,
    Guard {
        step: Id<Step>,
        formula: Id<Formula>,
    },
}

#[derive(Debug, Clone)]
pub(super) struct Rival {
    writer: Option<Id<Writer>>,
    pub key: NodeKey,
    sequence: u64,
    reach: Reach,
}

#[derive(Debug, Clone, Copy)]
struct Turn<'a> {
    sequence: u64,
    certain: &'a IndexSet<NodeKey>,
    marks: &'a Marks,
}

#[derive(Debug, Default)]
pub(super) struct Rivals {
    of_slots: HashMap<NodeKey, Arc<[Rival]>>,
    moved: HashMap<NodeKey, Arc<[Rival]>>,
    moved_by: usize,
}

impl Query<'_> {
    pub(super) fn rivals_of(&mut self, slot: &Slot) -> Result<Arc<[Rival]>> {
        if let Some(rivals) = self.rivals.of_slots.get(&slot.key) {
            return Ok(rivals.clone());
        }
        let mut rivals = Vec::new();
        if self.is_ruled(&slot.key) {
            if let Some(node) = self.runtime.graph.retrieve(&slot.key) {
                rivals.push(Rival {
                    writer: None,
                    key: slot.key.clone(),
                    sequence: node.sequence,
                    reach: Reach::Now,
                });
            }
        }
        for (writer, reach) in self.writers_of(slot)?.iter() {
            let known = self.writers.get(*writer)?;
            if known.key != slot.key {
                rivals.push(Rival {
                    writer: Some(*writer),
                    key: known.key.clone(),
                    sequence: known.sequence,
                    reach: *reach,
                });
            }
        }
        let rivals: Arc<[Rival]> = rivals.into();
        self.rivals
            .of_slots
            .insert(slot.key.clone(), rivals.clone());
        Ok(rivals)
    }

    pub(super) fn moved_rivals(&mut self, slot: &Slot, marks: &Marks) -> Result<Arc<[Rival]>> {
        debug_assert!(self.region.has_admitted(&slot.key));
        if self.rivals.moved_by != marks.serial {
            self.rivals.moved.clear();
            self.rivals.moved_by = marks.serial;
        }
        if let Some(moved) = self.rivals.moved.get(&slot.key) {
            return Ok(moved.clone());
        }
        let mut moved = Vec::new();
        for rival in self.rivals_of(slot)?.iter() {
            if marks.has_any(self.dependencies(&rival.key)?.iter()) {
                moved.push(rival.clone());
            }
        }
        let moved: Arc<[Rival]> = moved.into();
        self.rivals.moved.insert(slot.key.clone(), moved.clone());
        Ok(moved)
    }

    pub(super) fn admit_step(&mut self, step: &Step) -> Result<()> {
        if let StepKind::Rule { slot, .. } = &step.kind {
            self.admit([&slot.key])?;
            for rival in self.rivals_of(slot)?.iter() {
                self.admit_reads(&rival.key)?;
            }
        }
        self.admit(&step.supports)
    }

    pub(super) fn has_moved_rival(&mut self, step: &Step, marks: &Marks) -> Result<bool> {
        let StepKind::Rule { slot, author, .. } = &step.kind else {
            return Ok(false);
        };
        let test = self.leaves.get(step.start)?.ask.test.clone();
        for rival in self.moved_rivals(slot, marks)?.iter() {
            if rival.key != *author && !self.only_gives(&rival.key, slot, &test)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn judge_rivals(
        &mut self,
        id: Id<Step>,
        inner: &[Token],
        marks: &Marks,
    ) -> Result<Verdict> {
        let step = self.steps.get(id)?.clone();
        let StepKind::Rule {
            slot,
            author,
            latches,
            ..
        } = &step.kind
        else {
            return Ok(Verdict::Stands);
        };
        let rests_on_itself = *latches && self.reads_within(inner, &slot.key)?;
        let sequence = self.sequence_of(author);
        let test = self.leaves.get(step.start)?.ask.test.clone();
        let mut certain = None;
        for rival in self.moved_rivals(slot, marks)?.iter() {
            if rival.key == *author || self.only_gives(&rival.key, slot, &test)? {
                continue;
            }
            if rests_on_itself {
                return Ok(Verdict::TakeBack);
            }
            if rival.reach == Reach::Later {
                if self.may_come_to(rival, slot, marks)? {
                    return Ok(Verdict::TakeBack);
                }
                continue;
            }
            let certain = match &certain {
                Some(certain) => certain,
                None => certain.insert(self.certain_reads(inner, marks)?),
            };
            let turn = Turn {
                sequence,
                certain,
                marks,
            };
            if !self.is_covered(&rival.key, turn, &mut HashSet::new())? {
                return Ok(Verdict::TakeBack);
            }
            if rival.sequence < sequence || step.answered.contains(&rival.key) {
                continue;
            }
            let Some(formula) = self.guard_against(rival, slot, step.start)? else {
                return Ok(Verdict::TakeBack);
            };
            return Ok(Verdict::Guard {
                step: self.guarded_step(id, &step, &rival.key),
                formula,
            });
        }
        Ok(Verdict::Stands)
    }

    fn guarded_step(&mut self, id: Id<Step>, step: &Step, rival: &NodeKey) -> Id<Step> {
        let entry = (id, rival.clone());
        if let Some(known) = self.guarded.get(&entry) {
            return *known;
        }
        let mut guarded = step.clone();
        guarded.answered.push(rival.clone());
        let guarded = self.steps.add(guarded);
        self.guarded.insert(entry, guarded);
        guarded
    }

    pub(super) fn guards_against(
        &mut self,
        id: Id<Step>,
        marks: &Marks,
    ) -> Result<Vec<Id<Formula>>> {
        let step = self.steps.get(id)?.clone();
        let StepKind::Rule { slot, author, .. } = &step.kind else {
            return Ok(Vec::new());
        };
        let sequence = self.sequence_of(author);
        let test = self.leaves.get(step.start)?.ask.test.clone();
        let mut guards = Vec::new();
        for rival in self.moved_rivals(slot, marks)?.iter() {
            if rival.key != *author
                && rival.reach == Reach::Now
                && rival.sequence >= sequence
                && !self.only_gives(&rival.key, slot, &test)?
            {
                guards.extend(self.guard_against(rival, slot, step.start)?);
            }
        }
        Ok(guards)
    }

    fn guard_against(
        &mut self,
        rival: &Rival,
        slot: &Slot,
        start: Id<Leaf>,
    ) -> Result<Option<Id<Formula>>> {
        let entry = (start, rival.key.clone());
        if let Some(known) = self.guards.get(&entry) {
            return Ok(*known);
        }
        let mut guard = self.yields(rival, slot, start)?;
        if let Some(formula) = guard {
            let step = self.steps.add(Step {
                kind: StepKind::Guard,
                supports: IndexSet::new(),
                start,
                answered: Vec::new(),
            });
            guard = Some(self.formula(Shape::Through(step, formula)));
        }
        self.guards.insert(entry, guard);
        Ok(guard)
    }

    fn sequence_of(&self, key: &NodeKey) -> u64 {
        self.runtime
            .graph
            .retrieve(key)
            .map_or(u64::MAX, |node| node.sequence)
    }

    fn may_come_to(&mut self, rival: &Rival, slot: &Slot, marks: &Marks) -> Result<bool> {
        let Some(writer) = rival.writer else {
            return Ok(false);
        };
        let writer = self.writers.get(writer)?.clone();
        for (receiver, property) in &writer.paths {
            if slot.key.property_name() != Some(property.as_str()) {
                continue;
            }
            let (_, reads) = self.receiver_of(&writer, receiver)?;
            if marks.has_any(&reads) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn is_covered(
        &mut self,
        statement: &NodeKey,
        turn: Turn<'_>,
        judged: &mut HashSet<NodeKey>,
    ) -> Result<bool> {
        if !judged.insert(statement.clone()) {
            return Ok(true);
        }
        let read = self.footprint_of_node(statement)?;
        let marks = turn.marks;
        if read.names.iter().any(|name| marks.has_name(name))
            || read.hops.iter().any(|hop| marks.has_any(&hop.receiver))
        {
            return Ok(false);
        }
        let observed = self.dependencies(statement)?;
        for key in read.keys.iter().filter(|key| !turn.certain.contains(*key)) {
            let is_known = self.region.has_admitted(key) || !self.is_movable(key);
            if is_known && !marks.has(key) {
                continue;
            }
            let is_awaited = is_known && !observed.contains(key) && !marks.may_set(key);
            if !is_awaited || !self.is_set_before(key, statement, turn, judged)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn is_set_before(
        &mut self,
        key: &NodeKey,
        reader: &NodeKey,
        turn: Turn<'_>,
        judged: &mut HashSet<NodeKey>,
    ) -> Result<bool> {
        for setter in self.rivals_of(&Slot::at(key))?.iter() {
            let dependencies = self.dependencies(&setter.key)?;
            if setter.key == *reader || !turn.marks.has_any(dependencies.iter()) {
                continue;
            }
            if setter.sequence >= turn.sequence || !self.is_covered(&setter.key, turn, judged)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn yields(
        &mut self,
        rival: &Rival,
        slot: &Slot,
        start: Id<Leaf>,
    ) -> Result<Option<Id<Formula>>> {
        let Some(writer) = rival.writer else {
            return Ok(None);
        };
        let ask = Ask {
            test: self.leaves.get(start)?.ask.test.through_rule(),
            judgement: Judgement::Strict,
        };
        let Some(followed) = self.follow(writer, slot, &ask)? else {
            return Ok(None);
        };
        if !followed.supports.is_empty() {
            return Ok(None);
        }
        self.either(followed.leaves, followed.gives).map(Some)
    }

    fn certain_reads(&mut self, inner: &[Token], marks: &Marks) -> Result<IndexSet<NodeKey>> {
        let mut certain = IndexSet::new();
        let mut hidden: Option<usize> = None;
        let mut depth = 0_usize;
        for token in inner {
            match token {
                Token::Enter(step) => {
                    depth += 1;
                    if hidden.is_some() {
                        continue;
                    }
                    let step = self.steps.get(*step)?;
                    match &step.kind {
                        StepKind::Path | StepKind::Members | StepKind::Passing => {
                            certain.extend(step.supports.iter().cloned());
                        }
                        StepKind::Rule { slot, .. } => {
                            certain.insert(slot.key.clone());
                            if self.leaves.get(step.start)?.ask.test.is_loose() {
                                return Ok(certain);
                            }
                            hidden = Some(depth);
                        }
                        StepKind::Guard => hidden = Some(depth),
                    }
                }
                Token::Exit => {
                    if hidden == Some(depth) {
                        hidden = None;
                    }
                    depth = depth.saturating_sub(1);
                }
                Token::Held(leaf)
                | Token::Listed(leaf)
                | Token::Told { asked: leaf, .. }
                | Token::Answered(leaf)
                    if hidden.is_none() =>
                {
                    if !self.reads_of(*leaf, marks, &mut certain)? {
                        return Ok(certain);
                    }
                }
                Token::Fork if hidden.is_none() => return Ok(certain),
                Token::Held(_)
                | Token::Listed(_)
                | Token::Told { .. }
                | Token::Answered(_)
                | Token::Fork => {}
            }
        }
        Ok(certain)
    }

    fn reads_of(
        &self,
        leaf: Id<Leaf>,
        marks: &Marks,
        certain: &mut IndexSet<NodeKey>,
    ) -> Result<bool> {
        let leaf = self.leaves.get(leaf)?;
        let is_moved = marks.has_any(leaf.reads.iter());
        if let Some(slot) = &leaf.slot {
            certain.insert(slot.key.clone());
        } else {
            let expression = &self.subjects.get(leaf.subject)?.expression;
            if !is_moved || is_eager(expression) {
                certain.extend(leaf.reads.iter().cloned());
            }
        }
        Ok(!leaf.ask.test.is_loose() || (!is_moved && leaf.continues))
    }
}

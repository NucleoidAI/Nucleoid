use std::collections::HashSet;
use std::sync::Arc;

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::contest::Passage;
use super::goal::{Goal, Step};
use super::observe::{Seen, Subject};
use super::slot::Slot;
use super::target::Target;
use super::test::{Absence, Ask, Check, Test};
use crate::error::Result;
use crate::graph::NodeKey;
use crate::lang::ast::Expr;
use crate::lang::ast::identifier::SNAPSHOT;

#[derive(Debug, Clone)]
pub(super) struct Leaf {
    pub subject: Id<Subject>,
    pub ask: Ask,
    pub slot: Option<Slot>,
    pub target: Option<Target>,
    pub holds: bool,
    pub is_final: bool,
    pub continues: bool,
    pub reads: Arc<IndexSet<NodeKey>>,
    pub latch: Option<NodeKey>,
}

#[derive(Debug, Clone)]
pub(super) enum Shape {
    Never,
    Always,
    Leaf(Id<Leaf>),
    Goal(Id<Goal>),
    Together(Vec<Id<Formula>>),
    Either(Vec<Id<Formula>>),
    Chain(Vec<(Id<Formula>, Id<Formula>)>),
    Member(Member),
    Through(Id<Step>, Id<Formula>),
    OrElse(Id<Formula>, Id<Formula>),
    Offered(Id<Formula>),
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Member {
    pub part: Id<Formula>,
    pub decisive: Option<Id<Formula>>,
    pub step: Id<Step>,
}

#[derive(Debug, Clone)]
pub(super) struct Combined {
    pub era: usize,
    pub epoch: usize,
    pub branches: Vec<Branch>,
}

#[derive(Debug, Clone)]
pub(super) struct Formula {
    pub shape: Shape,
    pub combined: Option<Combined>,
    pub changed: Option<(usize, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Part {
    Leaf(Id<Leaf>),
    Listed(Id<Leaf>),
    Told { asked: Id<Leaf>, by: Id<Leaf> },
    Answered(Id<Leaf>),
    Fork,
    Both(Id<Part>, Id<Part>),
    Through(Id<Step>, Option<Id<Part>>),
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Branch {
    pub part: Option<Id<Part>>,
    pub missing: bool,
    pub size: usize,
    pub packed: usize,
}

impl Branch {
    pub(super) const NOTHING: Branch = Branch {
        part: None,
        missing: false,
        size: 0,
        packed: 0,
    };

    #[must_use]
    pub(super) fn new(part: Option<Id<Part>>, missing: bool, size: usize) -> Self {
        Branch {
            part,
            missing,
            size,
            packed: size,
        }
    }
}

impl Query<'_> {
    pub(super) fn formula(&mut self, shape: Shape) -> Id<Formula> {
        self.formulas.add(Formula {
            shape,
            combined: None,
            changed: None,
        })
    }

    pub(super) fn is_never(&self, formula: Id<Formula>) -> Result<bool> {
        Ok(matches!(self.formulas.get(formula)?.shape, Shape::Never))
    }

    pub(super) fn is_always(&self, formula: Id<Formula>) -> Result<bool> {
        Ok(matches!(self.formulas.get(formula)?.shape, Shape::Always))
    }

    pub(super) fn never(&mut self) -> Id<Formula> {
        self.formula(Shape::Never)
    }

    pub(super) fn always(&mut self) -> Id<Formula> {
        self.formula(Shape::Always)
    }

    pub(super) fn both(&mut self, left: Id<Formula>, right: Id<Formula>) -> Result<Id<Formula>> {
        if self.is_never(left)? || self.is_always(right)? {
            return Ok(left);
        }
        if self.is_never(right)? || self.is_always(left)? {
            return Ok(right);
        }
        if self.are_opposed(left, right)? {
            return Ok(self.never());
        }
        Ok(self.formula(Shape::Together(vec![left, right])))
    }

    fn are_opposed(&mut self, left: Id<Formula>, right: Id<Formula>) -> Result<bool> {
        let (before, added) = (self.conjuncts(left)?, self.conjuncts(right)?);
        self.work.spend_steps(before.len() * added.len())?;
        for first in before {
            for second in &added {
                if self.is_opposed(first, *second)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn conjuncts(&self, formula: Id<Formula>) -> Result<Vec<Id<Leaf>>> {
        let mut found = Vec::new();
        let mut pending = vec![formula];
        while let Some(id) = pending.pop() {
            if let Shape::Together(parts) = &self.formulas.get(id)?.shape {
                pending.extend(parts);
            } else {
                found.extend(self.asked_by(id)?);
            }
        }
        Ok(found)
    }

    fn is_opposed(&mut self, first: Id<Leaf>, second: Id<Leaf>) -> Result<bool> {
        let (one, other) = (self.leaves.get(first)?, self.leaves.get(second)?);
        let has_place = one.target.or(other.target).is_some();
        if one.holds && other.holds || !has_place || !one.reads.iter().eq(other.reads.iter()) {
            return Ok(false);
        }
        let (first, second) = (self.placed(first)?, self.placed(second)?);
        let target = self.leaves.get(first)?.target;
        if target.is_none() || target != self.leaves.get(second)?.target {
            return Ok(false);
        }
        self.excludes(first, second)
    }

    fn placed(&mut self, id: Id<Leaf>) -> Result<Id<Leaf>> {
        let leaf = self.leaves.get(id)?;
        if leaf.is_final || leaf.target.is_some() {
            return Ok(id);
        }
        let opening = self.opening(id)?;
        Ok(self.asked_by(opening)?.unwrap_or(id))
    }

    fn asked_by(&self, formula: Id<Formula>) -> Result<Option<Id<Leaf>>> {
        Ok(match &self.formulas.get(formula)?.shape {
            Shape::Leaf(leaf) => Some(*leaf),
            Shape::Goal(goal) => Some(self.goals.get(*goal)?.itself),
            Shape::Member(member) => self.asked_by(member.part)?,
            _ => None,
        })
    }

    pub(super) fn either(&mut self, left: Id<Formula>, right: Id<Formula>) -> Result<Id<Formula>> {
        if self.is_never(left)? {
            return Ok(right);
        }
        if self.is_never(right)? {
            return Ok(left);
        }
        Ok(self.formula(Shape::Either(vec![left, right])))
    }

    pub(super) fn mentions(&mut self, formula: Id<Formula>) -> Result<Vec<Id<Goal>>> {
        let mut found = Vec::new();
        let mut visited = HashSet::new();
        let mut pending = vec![formula];
        while let Some(id) = pending.pop() {
            if !visited.insert(id) {
                continue;
            }
            match self.formulas.get(id)?.shape.clone() {
                Shape::Never | Shape::Always => {}
                Shape::Leaf(leaf) => found.extend(self.opened_by(leaf)?),
                Shape::Goal(goal) => found.push(goal),
                Shape::Together(parts) | Shape::Either(parts) => {
                    pending.extend(parts.iter().rev());
                }
                Shape::Chain(links) => {
                    for (clear, decisive) in links.iter().rev() {
                        pending.extend([*clear, *decisive]);
                    }
                }
                Shape::Member(member) => {
                    pending.push(member.part);
                    pending.extend(member.decisive);
                }
                Shape::Through(step, inner) => match self.passage(step)? {
                    Passage::Free => pending.push(inner),
                    Passage::Contested(start) => {
                        pending.extend(self.guards_of(step)?);
                        pending.push(inner);
                        found.extend(self.opened_by(start)?);
                    }
                    Passage::Moved(start) => found.extend(self.opened_by(start)?),
                    Passage::Excluded => {}
                },
                Shape::OrElse(first, second) => pending.extend([second, first]),
                Shape::Offered(inner) => pending.push(inner),
            }
        }
        self.work.spend_steps(visited.len())?;
        Ok(found)
    }

    fn shared_leaf(&mut self, mut leaf: Leaf) -> Result<Id<Leaf>> {
        if self.latch.is_some() {
            let grounds = self.grounds_of(leaf.subject, &leaf.reads)?;
            leaf.latch = self.latch_behind(grounds)?;
        }
        let subject = self.subjects.get(leaf.subject)?;
        let reader = self.envs.get(subject.env)?.reader(subject.env);
        let reads = (reader, leaf.reads.iter().cloned().collect());
        for known in self.leaves_by_reads.get(&reads).into_iter().flatten() {
            let other = self.leaves.get(*known)?;
            if other.is_final == leaf.is_final
                && other.latch == leaf.latch
                && other.ask.same(&leaf.ask)
                && self.subjects.get(other.subject)?.expression == subject.expression
            {
                return Ok(*known);
            }
        }
        let leaf = self.leaves.add(leaf);
        self.leaves_by_reads.entry(reads).or_default().push(leaf);
        Ok(leaf)
    }

    fn target_of(
        &mut self,
        subject: Id<Subject>,
        seen: &Seen,
        reads: &IndexSet<NodeKey>,
    ) -> Result<Option<Target>> {
        let fixed = seen.reads.iter().take_while(|key| !reads.contains(*key));
        let is_connected = !reads.is_empty() && fixed.count() + reads.len() == seen.reads.len();
        let is_place = is_reached(&self.subjects.get(subject)?.expression, &seen.reads);
        Ok((is_place && is_connected).then(|| self.targets.of(reads.iter().cloned().collect())))
    }

    pub(super) fn place_of(&mut self, subject: Id<Subject>) -> Result<Option<Target>> {
        let seen = self.observe(subject)?;
        let reads = self.movable(&seen.reads);
        self.target_of(subject, &seen, &reads)
    }

    pub(super) fn held(
        &mut self,
        subject: Id<Subject>,
        ask: &Ask,
        seen: &Seen,
    ) -> Result<Id<Formula>> {
        let reads = self.movable(&seen.reads);
        if reads.is_empty() && !seen.shaped {
            return Ok(self.always());
        }
        let target = self.target_of(subject, seen, &reads)?;
        let continues = self.goes_on(seen, ask)?;
        let leaf = self.shared_leaf(Leaf {
            subject,
            ask: ask.clone(),
            slot: None,
            target,
            holds: true,
            is_final: false,
            continues,
            reads: Arc::new(reads),
            latch: None,
        })?;
        Ok(self.formula(Shape::Leaf(leaf)))
    }

    pub(super) fn as_written(&mut self, subject: Id<Subject>, ask: &Ask) -> Result<Id<Formula>> {
        let seen = self.observe(subject)?;
        if seen.kept.is_circular() {
            return Ok(self.never());
        }
        let holds = self.meets(&seen, ask)?;
        let reads = self.movable(&seen.reads);
        if reads.iter().all(NodeKey::is_class) && !seen.shaped {
            if holds && reads.is_empty() {
                return Ok(self.always());
            }
            let expression = self.subjects.get(subject)?.expression.clone();
            if !holds && (!seen.null_read || self.effects_in(&expression).is_none()) {
                return Ok(self.never());
            }
        }
        if !holds {
            match ask.test {
                Test::Unknown(Absence::Asked)
                    if self.is_computed(subject)? || self.has_owner(subject)? => {}
                Test::Unknown(_) | Test::Spoiled(_) => return Ok(self.never()),
                Test::Ask {
                    check: Check::Any(_),
                    known: false,
                } if self.outcome_of(subject, ask)?.is_none() => {
                    let leaf = self.written_leaf(subject, &ask.known())?;
                    return Ok(self.formula(Shape::Leaf(leaf)));
                }
                Test::Ask { .. } => {}
            }
        }
        let leaf = self.written_leaf(subject, ask)?;
        let formula = self.formula(Shape::Leaf(leaf));
        if !holds || !self.passes_as_null(&seen, ask)? {
            return Ok(formula);
        }
        let unknown = self.written_leaf(subject, &ask.kept_unknown())?;
        let unknown = self.formula(Shape::Leaf(unknown));
        self.either(unknown, formula)
    }

    fn has_owner(&mut self, subject: Id<Subject>) -> Result<bool> {
        let expression = self.subjects.get(subject)?.expression.clone();
        let Expr::Member { object, property } = &*expression else {
            return Ok(false);
        };
        let receiver = self.part(subject, 0, object)?;
        Ok(property != SNAPSHOT && self.observe(receiver)?.object().is_some())
    }

    pub(super) fn is_computed(&mut self, subject: Id<Subject>) -> Result<bool> {
        let subject = self.subjects.get(subject)?;
        let (expression, env) = (subject.expression.clone(), subject.env);
        self.may_compute_null(&expression, env)
    }

    pub(super) fn written_leaf(&mut self, subject: Id<Subject>, ask: &Ask) -> Result<Id<Leaf>> {
        let seen = self.observe(subject)?;
        let holds = self.meets(&seen, ask)?;
        let reads = self.movable(&seen.reads);
        let target = self.target_of(subject, &seen, &reads)?;
        self.shared_leaf(Leaf {
            subject,
            ask: ask.clone(),
            slot: None,
            target,
            holds,
            is_final: true,
            continues: true,
            reads: Arc::new(reads),
            latch: None,
        })
    }
}

fn is_reached(path: &Expr, reads: &IndexSet<NodeKey>) -> bool {
    let mut members = 0;
    let mut root = path;
    while let Expr::Member { object, .. } = root {
        members += 1;
        root = object;
    }
    let is_read = match root {
        Expr::Identifier(name) => reads.first() == Some(&NodeKey::variable(name)),
        Expr::ObjectRef(_) | Expr::ClassRef(_) | Expr::This => false,
        _ => return false,
    };
    reads.len() == members + usize::from(is_read)
}

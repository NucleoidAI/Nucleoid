use std::collections::{HashMap, HashSet};

use indexmap::{IndexMap, IndexSet};

use super::Query;
use super::arena::Id;
use super::formula::{Branch, Formula, Leaf};
use super::lack::Lack;
use super::slot::Slot;
use super::test::Test;
use crate::error::{Error, Result};
use crate::graph::NodeKey;

#[derive(Debug, Clone)]
pub(super) enum StepKind {
    Path,
    Members,
    Rule {
        slot: Slot,
        author: NodeKey,
        may_be_stated: bool,
        latches: bool,
    },
    Guard,
    Passing,
}

impl StepKind {
    #[must_use]
    pub(super) fn concludes(&self) -> bool {
        matches!(self, StepKind::Path | StepKind::Rule { .. })
    }
}

#[derive(Debug, Clone)]
pub(super) struct Step {
    pub kind: StepKind,
    pub supports: IndexSet<NodeKey>,
    pub start: Id<Leaf>,
    pub answered: Vec<NodeKey>,
}

#[derive(Debug, Clone)]
pub(super) enum State {
    Fresh,
    Open { index: usize },
    Done(Vec<Branch>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Offer {
    Never,
    WhenEmpty,
    Always,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Rule {
    formula: Id<Formula>,
    is_spent: bool,
}

impl Rule {
    #[must_use]
    pub(super) fn new(formula: Id<Formula>) -> Self {
        Rule {
            formula,
            is_spent: false,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Goal {
    pub slot: Option<Slot>,
    pub test: Test,
    pub holds: bool,
    pub rules: Vec<Rule>,
    pub itself: Id<Leaf>,
    pub offer: Offer,
    pub state: State,
    pub changed: usize,
    pub concluded_when: Option<bool>,
    pub latch: Option<NodeKey>,
}

#[derive(Debug)]
struct Visit {
    goal: Id<Goal>,
    mentions: Vec<Id<Goal>>,
    next: usize,
    index: usize,
    low: usize,
}

#[derive(Debug)]
struct Member {
    goal: Id<Goal>,
    mentions: Vec<usize>,
    known: HashSet<Lack>,
    changed: usize,
    combined: usize,
}

impl Query<'_> {
    pub(super) fn solve(&mut self, formula: Id<Formula>) -> Result<Vec<Branch>> {
        for goal in self.mentions(formula)? {
            self.solve_goal(goal)?;
        }
        self.combine(formula)
    }

    fn solve_goal(&mut self, root: Id<Goal>) -> Result<()> {
        if !matches!(self.goals.get(root)?.state, State::Fresh) {
            return Ok(());
        }
        let mut opened = 0;
        let mut waiting = Vec::new();
        let mut visits = vec![self.visit(root, &mut opened, &mut waiting)?];
        while let Some(visit) = visits.last_mut() {
            if let Some(child) = visit.mentions.get(visit.next).copied() {
                visit.next += 1;
                match self.goals.get(child)?.state {
                    State::Fresh => {
                        let next = self.visit(child, &mut opened, &mut waiting)?;
                        visits.push(next);
                    }
                    State::Open { index } => visit.low = visit.low.min(index),
                    State::Done(_) => {}
                }
                continue;
            }
            let (goal, index, low) = (visit.goal, visit.index, visit.low);
            let refers_to_itself = visit.mentions.contains(&goal);
            visits.pop();
            if let Some(parent) = visits.last_mut() {
                parent.low = parent.low.min(low);
            }
            if low == index {
                let start = waiting
                    .iter()
                    .rposition(|waiting| *waiting == goal)
                    .ok_or_else(|| Error::type_error("ways lost one of its goals"))?;
                let component = waiting.split_off(start);
                self.close_component(&component, refers_to_itself)?;
            }
        }
        debug_assert_eq!(waiting.len(), 0);
        Ok(())
    }

    fn visit(
        &mut self,
        goal: Id<Goal>,
        opened: &mut usize,
        waiting: &mut Vec<Id<Goal>>,
    ) -> Result<Visit> {
        self.conclude(goal)?;
        let index = *opened;
        *opened += 1;
        waiting.push(goal);
        self.goals.get_mut(goal)?.state = State::Open { index };
        let mut mentions = Vec::new();
        for rule in self.goals.get(goal)?.rules.clone() {
            mentions.extend(self.mentions(rule.formula)?);
        }
        Ok(Visit {
            goal,
            mentions,
            next: 0,
            index,
            low: index,
        })
    }

    fn close_component(&mut self, component: &[Id<Goal>], refers_to_itself: bool) -> Result<()> {
        if let (&[goal], false) = (component, refers_to_itself) {
            let mut branches = self.through_rules(goal)?;
            branches.extend(self.offered(goal, branches.is_empty())?);
            return self.finish(goal, branches);
        }
        for goal in component {
            let branches = self.offered(*goal, false)?.into_iter().collect();
            self.finish(*goal, branches)?;
        }
        self.saturating(|query| query.saturate(component))?;
        for goal in component.iter().rev() {
            if !matches!(&self.goals.get(*goal)?.state, State::Done(found) if found.is_empty()) {
                continue;
            }
            let mut branches = self.through_rules(*goal)?;
            if branches.is_empty() {
                branches.extend(self.offered(*goal, true)?);
            }
            if !branches.is_empty() {
                self.finish(*goal, branches)?;
                self.saturating(|query| query.saturate(component))?;
            }
        }
        self.saturating(|query| query.arrange(component))
    }

    fn saturating(&mut self, operation: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        self.is_saturating = true;
        self.era += 1;
        let result = operation(self);
        self.is_saturating = false;
        self.era += 1;
        result
    }

    fn offered(&mut self, goal: Id<Goal>, is_empty: bool) -> Result<Option<Branch>> {
        let goal = self.goals.get(goal)?;
        let is_offered = match goal.offer {
            Offer::Always => true,
            Offer::WhenEmpty => is_empty,
            Offer::Never => false,
        };
        let itself = goal.itself;
        if is_offered || self.is_known(itself)? {
            return self.alone(itself);
        }
        Ok(None)
    }

    fn finish(&mut self, goal: Id<Goal>, branches: Vec<Branch>) -> Result<()> {
        let branches = self.packed(branches)?;
        self.epoch += 1;
        let changed = self.epoch;
        let goal = self.goals.get_mut(goal)?;
        goal.state = State::Done(branches);
        goal.changed = changed;
        Ok(())
    }

    fn through_rules(&mut self, id: Id<Goal>) -> Result<Vec<Branch>> {
        let goal = self.goals.get(id)?;
        let holds = goal.holds;
        let mut found = Vec::new();
        for (place, rule) in goal.rules.clone().into_iter().enumerate() {
            if rule.is_spent {
                continue;
            }
            let branches = self.combine(rule.formula)?;
            if holds || branches.iter().all(|branch| branch.missing) {
                found.push(branches);
            } else if self.context.is_none() {
                if let Some(spent) = self.goals.get_mut(id)?.rules.get_mut(place) {
                    spent.is_spent = true;
                }
            }
        }
        self.united(found)
    }

    pub(super) fn found(&self, goal: Id<Goal>) -> Result<Vec<Branch>> {
        Ok(match &self.goals.get(goal)?.state {
            State::Done(branches) => branches.clone(),
            State::Fresh | State::Open { .. } => Vec::new(),
        })
    }

    fn members_in(&mut self, component: &[Id<Goal>]) -> Result<Vec<Member>> {
        let places: HashMap<Id<Goal>, usize> = component
            .iter()
            .enumerate()
            .map(|(place, goal)| (*goal, place))
            .collect();
        let mut members = Vec::with_capacity(component.len());
        for goal in component {
            let mut mentions = Vec::new();
            for rule in self.goals.get(*goal)?.rules.clone() {
                let mentioned = self.mentions(rule.formula)?;
                mentions.extend(mentioned.iter().filter_map(|other| places.get(other)));
            }
            let branches = self.found(*goal)?;
            members.push(Member {
                goal: *goal,
                mentions,
                known: self.lacks_of(&branches)?,
                changed: 1,
                combined: 0,
            });
        }
        Ok(members)
    }

    fn saturate(&mut self, component: &[Id<Goal>]) -> Result<()> {
        let mut members = self.members_in(component)?;
        let mut clock = 1;
        let mut is_growing = true;
        while is_growing {
            is_growing = false;
            for place in 0..members.len() {
                let is_behind = members.get(place).is_some_and(|member| {
                    let mut mentioned = member.mentions.iter().filter_map(|at| members.get(*at));
                    mentioned.any(|other| other.changed > member.combined)
                });
                let Some(member) = members.get_mut(place).filter(|_| is_behind) else {
                    continue;
                };
                clock += 1;
                member.combined = clock;
                if self.grows(member)? {
                    clock += 1;
                    member.changed = clock;
                    is_growing = true;
                }
            }
        }
        Ok(())
    }

    fn grows(&mut self, member: &mut Member) -> Result<bool> {
        self.runtime.spend_step()?;
        let mut fresh = Vec::new();
        for branch in self.through_rules(member.goal)? {
            if member.known.insert(self.lack_of(branch)?) {
                fresh.push(branch);
            }
        }
        if fresh.is_empty() {
            return Ok(false);
        }
        let before = self.found(member.goal)?;
        let after = self.pruned([before.as_slice(), &fresh].concat())?;
        let old = before.iter().map(|branch| branch.part);
        let grew = !old.eq(after.iter().map(|branch| branch.part));
        self.finish(member.goal, after)?;
        Ok(grew)
    }

    fn arrange(&mut self, component: &[Id<Goal>]) -> Result<()> {
        let mut arranged = Vec::with_capacity(component.len());
        for goal in component {
            let mut found = IndexMap::new();
            for branch in self.found(*goal)? {
                found.insert(self.lack_of(branch)?, branch);
            }
            let mut ordered = Vec::with_capacity(found.len());
            for branch in self.through_rules(*goal)? {
                let lack = self.lack_of(branch)?;
                ordered.extend(found.shift_remove(&lack));
            }
            ordered.extend(found.into_values());
            arranged.push((*goal, ordered));
        }
        for (goal, branches) in arranged {
            self.finish(goal, branches)?;
        }
        Ok(())
    }
}

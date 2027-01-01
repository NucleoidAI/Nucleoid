use std::collections::HashMap;
use std::mem;

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::contest::Contests;
use super::formula::{Branch, Formula, Leaf};
use super::goal::{Goal, Offer, Rule, State};
use super::lack::Lacks;
use super::region::Marks;
use super::target::Target;
use super::telling::Tellers;
use crate::error::Result;

#[derive(Debug, Clone, Copy)]
pub(super) enum Footing {
    Stands,
    Missing,
    Listed,
    Given(Id<Leaf>),
    Told(Id<Leaf>),
    Excluded,
    Opens(Id<Goal>),
}

#[derive(Debug)]
pub(super) struct Context {
    pub place: usize,
    pub given: IndexSet<Id<Leaf>>,
    by_target: HashMap<Target, Vec<Id<Leaf>>>,
    tellers: Tellers,
    pub marks: Marks,
    is_closed: bool,
    footings: HashMap<Id<Leaf>, Footing>,
    pub contests: Contests,
}

impl Query<'_> {
    pub(super) fn solve_given(
        &mut self,
        root: Id<Formula>,
        (place, given): (usize, IndexSet<Id<Leaf>>),
        marks: Marks,
    ) -> Result<Vec<Branch>> {
        let mut by_target: HashMap<Target, Vec<Id<Leaf>>> = HashMap::new();
        for leaf in &given {
            if let Some(target) = self.leaves.get(*leaf)?.target {
                by_target.entry(target).or_default().push(*leaf);
            }
        }
        let tellers = self.tellers(&given)?;
        let outside = mem::take(&mut self.lacks);
        self.context = Some(Box::new(Context {
            place,
            given,
            by_target,
            tellers,
            marks,
            is_closed: true,
            footings: HashMap::new(),
            contests: Contests::default(),
        }));
        let mut branches = self.solve_anew(root)?;
        if branches.is_empty() {
            branches = self.solve_further(root)?;
        }
        self.context = None;
        self.lacks = outside;
        Ok(branches)
    }

    fn solve_anew(&mut self, root: Id<Formula>) -> Result<Vec<Branch>> {
        self.lacks = Lacks::default();
        self.restart()?;
        let branches = self.solve(root)?;
        self.least(&branches)
    }

    fn solve_further(&mut self, root: Id<Formula>) -> Result<Vec<Branch>> {
        let Some(context) = &mut self.context else {
            return Ok(Vec::new());
        };
        context.is_closed = false;
        let given: Vec<Id<Leaf>> = context.given.iter().copied().collect();
        let branches = self.solve_anew(root)?;
        let mut fitting = Vec::with_capacity(branches.len());
        for branch in branches {
            if self.rests_on(branch, &given)? {
                fitting.push(branch);
            }
        }
        Ok(fitting)
    }

    #[must_use]
    pub(super) fn is_closed(&self) -> bool {
        self.context
            .as_ref()
            .is_some_and(|context| context.is_closed)
    }

    #[must_use]
    pub(super) fn is_given(&self, leaf: Id<Leaf>) -> bool {
        self.context
            .as_ref()
            .is_some_and(|context| context.given.contains(&leaf))
    }

    pub(super) fn is_known(&mut self, leaf: Id<Leaf>) -> Result<bool> {
        Ok(self.context.is_some() && matches!(self.footing(leaf)?, Footing::Given(_)))
    }

    pub(super) fn within<T>(
        &mut self,
        operation: impl FnOnce(&mut Self, &Context) -> Result<T>,
    ) -> Result<Option<T>> {
        let Some(context) = self.context.take() else {
            return Ok(None);
        };
        let result = operation(self, &context);
        self.context = Some(context);
        result.map(Some)
    }

    pub(super) fn footing(&mut self, leaf: Id<Leaf>) -> Result<Footing> {
        let known = self.leaves.get(leaf)?;
        let holds = known.holds;
        let Some(current) = &self.context else {
            return Ok(if holds {
                Footing::Stands
            } else {
                Footing::Missing
            });
        };
        if let Some(footing) = current.footings.get(&leaf) {
            return Ok(*footing);
        }
        let mut is_needed = true;
        if holds {
            let reads = known.reads.clone();
            self.admit(reads.iter())?;
            let touched =
                self.within(|query, context| query.is_touched(leaf, &context.marks, &[]))?;
            is_needed = touched == Some(true);
        }
        let footing = if is_needed {
            self.needed(leaf)?
        } else {
            Footing::Stands
        };
        if let Some(changed) = &mut self.context {
            changed.footings.insert(leaf, footing);
        }
        Ok(footing)
    }

    fn needed(&mut self, leaf: Id<Leaf>) -> Result<Footing> {
        if self.is_given(leaf) {
            return Ok(Footing::Given(leaf));
        }
        for given in self.given_beside(leaf)? {
            if self.excludes(given, leaf)? {
                return Ok(Footing::Excluded);
            }
            if self.ask_implies(given, leaf)? {
                return Ok(Footing::Given(given));
            }
        }
        let told = self.within(|query, context| query.told_beside(leaf, &context.tellers))?;
        if let Some(given) = told.flatten() {
            return Ok(Footing::Told(given));
        }
        let known = self.leaves.get(leaf)?;
        Ok(match (known.holds, known.is_final) {
            (false, _) => Footing::Missing,
            (true, true) => Footing::Listed,
            (true, false) => Footing::Opens(self.opening_goal(leaf)?),
        })
    }

    pub(super) fn given_beside(&self, leaf: Id<Leaf>) -> Result<Vec<Id<Leaf>>> {
        let target = self.leaves.get(leaf)?.target;
        let beside = self
            .context
            .as_ref()
            .zip(target)
            .and_then(|(context, target)| context.by_target.get(&target));
        Ok(beside.cloned().unwrap_or_default())
    }

    pub(super) fn opened_by(&mut self, leaf: Id<Leaf>) -> Result<Option<Id<Goal>>> {
        if self.context.is_none() {
            return Ok(None);
        }
        Ok(match self.footing(leaf)? {
            Footing::Opens(goal) => Some(goal),
            Footing::Stands
            | Footing::Missing
            | Footing::Listed
            | Footing::Given(_)
            | Footing::Told(_)
            | Footing::Excluded => None,
        })
    }

    pub(super) fn opening(&mut self, id: Id<Leaf>) -> Result<Id<Formula>> {
        if let Some(formula) = self.openings.get(&id) {
            return Ok(*formula);
        }
        let leaf = self.leaves.get(id)?;
        let (subject, ask, latch) = (leaf.subject, leaf.ask.clone(), leaf.latch.clone());
        let formula = self.under(latch, |query| query.expand(subject, &ask))?;
        self.openings.insert(id, formula);
        Ok(formula)
    }

    fn opening_goal(&mut self, leaf: Id<Leaf>) -> Result<Id<Goal>> {
        if let Some(goal) = self.opened_goals.get(&leaf) {
            return Ok(*goal);
        }
        let formula = self.opening(leaf)?;
        let test = self.leaves.get(leaf)?.ask.test.clone();
        let offer = if self.is_never(formula)? {
            Offer::Always
        } else {
            Offer::Never
        };
        let goal = self.goals.add(Goal {
            slot: None,
            test,
            holds: true,
            rules: vec![Rule::new(formula)],
            itself: leaf,
            offer,
            state: State::Fresh,
            changed: 0,
            concluded_when: None,
            latch: None,
        });
        self.opened_goals.insert(leaf, goal);
        Ok(goal)
    }
}

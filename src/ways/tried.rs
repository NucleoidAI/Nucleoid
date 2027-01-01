use std::collections::{HashMap, HashSet};

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::formula::{Branch, Leaf};
use super::goal::Step;
use super::work::Work;
use crate::error::Result;

#[derive(Debug, Default)]
pub(super) struct Tried {
    contexts: IndexSet<Vec<Id<Leaf>>>,
    reopened: HashSet<usize>,
    members: HashMap<Id<Step>, Offers>,
    named: HashMap<Id<Leaf>, Vec<Id<Step>>>,
    taken_back: HashSet<Id<Leaf>>,
}

#[derive(Debug, Default)]
struct Offers {
    leaves: HashSet<Id<Leaf>>,
    used: HashSet<Id<Leaf>>,
    directed: Vec<Id<Leaf>>,
    passed: Vec<usize>,
}

impl Tried {
    #[must_use]
    pub(super) fn contains(&self, wanted: &[Id<Leaf>]) -> bool {
        let place = self.contexts.get_index_of(wanted);
        place.is_some_and(|place| !self.reopened.contains(&place))
    }

    pub(super) fn enter(&mut self, wanted: Vec<Id<Leaf>>) -> Option<usize> {
        let (place, is_new) = self.contexts.insert_full(wanted);
        (is_new || self.reopened.remove(&place)).then_some(place)
    }

    #[must_use]
    pub(super) fn is_named(&self, whole: Id<Leaf>) -> bool {
        self.named.contains_key(&whole)
    }

    #[must_use]
    pub(super) fn has_replaced(&self, whole: Id<Leaf>, leaf: Id<Leaf>) -> bool {
        let mut members = self.named.get(&whole).into_iter().flatten();
        members.any(|member| {
            let offers = self.members.get(member);
            offers
                .is_some_and(|offers| offers.leaves.contains(&leaf) || offers.used.contains(&leaf))
        })
    }

    pub(super) fn name(&mut self, whole: Id<Leaf>, member: Id<Step>) {
        let members = self.named.entry(whole).or_default();
        if !members.contains(&member) {
            members.push(member);
        }
    }

    fn pass(&mut self, member: Id<Step>, place: usize) {
        let passed = &mut self.members.entry(member).or_default().passed;
        if passed.last() != Some(&place) {
            passed.push(place);
        }
    }

    fn offer(
        &mut self,
        member: Id<Step>,
        (leaf, is_directed): (Id<Leaf>, bool),
        work: &mut Work,
    ) -> Result<()> {
        let offers = self.members.entry(member).or_default();
        work.spend_steps(1)?;
        if !offers.leaves.insert(leaf) {
            return Ok(());
        }
        if is_directed {
            offers.directed.push(leaf);
        }
        for place in &offers.passed {
            let context = self.contexts.get_index(*place);
            work.spend_steps(context.map_or(0, Vec::len))?;
            if is_directed || context.is_some_and(|given| given.contains(&leaf)) {
                self.reopened.insert(*place);
            }
        }
        Ok(())
    }
}

impl Query<'_> {
    pub(super) fn passed_over(
        &mut self,
        member: Id<Step>,
        branches: Vec<Branch>,
    ) -> Result<Vec<Branch>> {
        let mut passing = Vec::with_capacity(branches.len());
        for branch in branches {
            let given = self.given_by(branch)?;
            if given.is_empty() || self.rests_on_offers(member, &given)? {
                passing.push(branch);
            } else {
                if let Some(context) = &self.context {
                    self.tried.pass(member, context.place);
                }
                passing.extend(self.through(member, &[branch]));
            }
        }
        Ok(passing)
    }

    pub(super) fn take_back(&mut self, step: Id<Step>) -> Result<Id<Leaf>> {
        let start = self.steps.get(step)?.start;
        self.tried.taken_back.insert(start);
        Ok(start)
    }

    pub(super) fn note_offers(&mut self, member: Id<Step>, branches: &[Branch]) -> Result<()> {
        for branch in branches {
            let used = self.given_by(*branch)?;
            self.work.spend_steps(used.len())?;
            let offers = self.tried.members.entry(member).or_default();
            offers.used.extend(used);
            for leaf in self.owed_by(*branch)? {
                self.note_offer(member, leaf)?;
            }
        }
        Ok(())
    }

    pub(super) fn note_taken_back(&mut self, member: Id<Step>, branches: &[Branch]) -> Result<()> {
        for branch in branches {
            for leaf in self.owed_by(*branch)? {
                self.work.spend_steps(1)?;
                if self.tried.taken_back.contains(&leaf) {
                    self.note_offer(member, leaf)?;
                }
            }
        }
        Ok(())
    }

    fn note_offer(&mut self, member: Id<Step>, leaf: Id<Leaf>) -> Result<()> {
        let is_directed = self.outcome_leaf(leaf)?.is_some();
        self.tried
            .offer(member, (leaf, is_directed), &mut self.work)
    }

    pub(super) fn adds_to_offers(&mut self, member: Id<Step>, branches: &[Branch]) -> Result<bool> {
        for branch in branches {
            let given = self.given_by(*branch)?;
            if !self.owed_by(*branch)?.is_empty() && self.rests_on_offers(member, &given)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn rests_on_offers(&mut self, member: Id<Step>, given: &[Id<Leaf>]) -> Result<bool> {
        self.work.spend_steps(given.len())?;
        let Some(offers) = self.tried.members.get(&member) else {
            return Ok(false);
        };
        if given.iter().any(|leaf| offers.leaves.contains(leaf)) {
            return Ok(true);
        }
        for leaf in offers.directed.clone() {
            if self.is_told_by(given, leaf)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

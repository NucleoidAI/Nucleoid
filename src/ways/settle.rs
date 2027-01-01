use std::collections::HashSet;

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::formula::{Branch, Formula, Leaf, Part};
use super::region::Marks;
use super::rivals::Verdict;
use super::way::{Token, ends_of, listed_in};
use super::work::check_branches;
use crate::error::Result;

#[derive(Debug)]
pub(super) struct Settled {
    pub listed: IndexSet<Id<Leaf>>,
    pub marks: Marks,
}

#[derive(Debug)]
enum Judged {
    Stands(Settled),
    Falls,
    TakenBack(Branch),
}

#[derive(Debug)]
struct Way {
    branch: Branch,
    settled: Option<Settled>,
}

impl Way {
    fn open(branch: Branch) -> Self {
        Way {
            branch,
            settled: None,
        }
    }

    fn settled(branch: Branch, settled: Settled) -> Self {
        Way {
            branch,
            settled: Some(settled),
        }
    }
}

impl Query<'_> {
    pub(super) fn settle(
        &mut self,
        root: Id<Formula>,
        branches: Vec<Branch>,
    ) -> Result<Vec<Settled>> {
        let mut ways: Vec<Way> = branches.into_iter().map(Way::open).collect();
        while ways.iter().any(|way| way.settled.is_none()) {
            let mut next = Vec::with_capacity(ways.len());
            let untried = self.untried(ways)?;
            for way in self.least_ways(untried)? {
                if way.settled.is_some() {
                    next.push(way);
                    continue;
                }
                self.advance(root, way.branch, &mut next)?;
                check_branches(next.len())?;
            }
            ways = next;
        }
        let ways = self.least_ways(ways)?;
        Ok(ways.into_iter().filter_map(|way| way.settled).collect())
    }

    fn least_ways(&mut self, ways: Vec<Way>) -> Result<Vec<Way>> {
        let branches: Vec<Branch> = ways.iter().map(|way| way.branch).collect();
        let is_open: Vec<bool> = ways.iter().map(|way| way.settled.is_none()).collect();
        let kept = self.least_places(&branches, &is_open)?;
        let mut ways: Vec<Option<Way>> = ways.into_iter().map(Some).collect();
        let mut kept_ways = Vec::with_capacity(kept.len());
        for place in kept {
            kept_ways.extend(ways.get_mut(place).and_then(Option::take));
        }
        Ok(kept_ways)
    }

    fn untried(&mut self, ways: Vec<Way>) -> Result<Vec<Way>> {
        let mut untried = Vec::with_capacity(ways.len());
        for way in ways {
            untried.extend(if way.settled.is_some() {
                Some(way)
            } else {
                self.beyond_tried(way.branch)?
            });
        }
        Ok(untried)
    }

    fn beyond_tried(&mut self, branch: Branch) -> Result<Option<Way>> {
        let mut current = self.retold(branch)?;
        let mut owed = self.owed_by(current)?;
        while self.tried.contains(&owed) {
            current = match self.judged(current)? {
                Judged::Stands(settled) => return Ok(Some(Way::settled(current, settled))),
                Judged::Falls => return Ok(None),
                Judged::TakenBack(instead) => instead,
            };
            owed = self.owed_by(current)?;
        }
        Ok(Some(Way::open(current)))
    }

    fn advance(&mut self, root: Id<Formula>, branch: Branch, next: &mut Vec<Way>) -> Result<()> {
        let mut pending = Some(branch);
        while let Some(current) = pending {
            self.runtime.spend_step()?;
            pending = match self.judged(current)? {
                Judged::Stands(settled) => {
                    next.push(Way::settled(current, settled));
                    return Ok(());
                }
                Judged::Falls => None,
                Judged::TakenBack(instead) => Some(instead),
            };
            self.derive_anew(root, current, next)?;
        }
        Ok(())
    }

    fn derive_anew(
        &mut self,
        root: Id<Formula>,
        branch: Branch,
        next: &mut Vec<Way>,
    ) -> Result<()> {
        let owed = self.owed_by(branch)?;
        let Some(wanted) = self.together(owed)? else {
            return Ok(());
        };
        let Some(place) = self.tried.enter(wanted.clone()) else {
            return Ok(());
        };
        let listed: IndexSet<Id<Leaf>> = wanted.iter().copied().collect();
        let marks = self.marks_of(&listed)?;
        for derived in self.solve_given(root, (place, listed), marks)? {
            if self.owed_by(derived)? != wanted {
                next.push(Way::open(derived));
            } else if let Judged::Stands(settled) = self.judged(derived)? {
                next.push(Way::settled(derived, settled));
            }
        }
        Ok(())
    }

    fn admit_branch(&mut self, branch: Branch) -> Result<()> {
        let mut pending: Vec<Id<Part>> = branch.part.into_iter().collect();
        while let Some(id) = pending.pop() {
            if !self.admitted.insert(id) {
                continue;
            }
            match *self.parts.get(id)? {
                Part::Leaf(leaf) | Part::Listed(leaf) | Part::Answered(leaf) => {
                    self.admit_leaf(leaf)?;
                }
                Part::Told { asked, by } => {
                    self.admit_leaf(asked)?;
                    self.admit_leaf(by)?;
                }
                Part::Fork => {}
                Part::Both(left, right) => pending.extend([left, right]),
                Part::Through(step, inner) => {
                    pending.extend(inner);
                    let step = self.steps.get(step)?.clone();
                    self.admit_step(&step)?;
                }
            }
        }
        Ok(())
    }

    fn admit_leaf(&mut self, leaf: Id<Leaf>) -> Result<()> {
        let reads = self.leaves.get(leaf)?.reads.clone();
        self.admit(reads.iter())
    }

    fn judged(&mut self, branch: Branch) -> Result<Judged> {
        self.admit_branch(branch)?;
        let tokens = self.flatten(branch)?;
        let owed = self.owed_by(branch)?;
        let mut listed = listed_in(&tokens);
        listed.retain(|leaf| owed.contains(leaf));
        let marks = self.marks_of(&listed)?;
        let ends = ends_of(&tokens);
        let mut open = Vec::new();
        let mut concluded = HashSet::new();
        let mut instead = Vec::with_capacity(tokens.len());
        let (mut stands, mut is_taken_back) = (true, false);
        let mut until = 0;
        for (place, (token, end)) in tokens.iter().zip(ends).enumerate() {
            if place < until {
                continue;
            }
            stands = stands && !self.turns_on_itself(*token, &open)?;
            let mut taken_back = None;
            match token {
                Token::Listed(leaf) | Token::Told { asked: leaf, .. } => {
                    concluded.insert(*leaf);
                }
                Token::Answered(leaf) => {
                    taken_back = Some(*leaf).filter(|leaf| !concluded.contains(leaf));
                }
                Token::Exit => {
                    if let Some(step) = open.pop() {
                        let step = self.steps.get(step)?;
                        concluded.extend(step.kind.concludes().then_some(step.start));
                    }
                }
                Token::Enter(step) => {
                    let inner = tokens.get(place + 1..end).unwrap_or_default();
                    let verdict = self.judge(*step, inner, &listed, &marks)?;
                    stands = stands && matches!(verdict, Verdict::Stands);
                    if matches!(verdict, Verdict::TakeBack) {
                        taken_back = Some(self.take_back(*step)?);
                        until = end + 1;
                    } else {
                        open.push(*step);
                    }
                }
                Token::Held(leaf) => {
                    stands = stands && !self.is_touched(*leaf, &marks, &open)?;
                }
                Token::Fork => {}
            }
            concluded.extend(taken_back);
            is_taken_back |= taken_back.is_some();
            instead.push(taken_back.map_or(*token, Token::Listed));
        }
        if is_taken_back {
            let restated = self.restated(instead)?;
            return Ok(Judged::TakenBack(self.retold(restated)?));
        }
        Ok(if stands {
            Judged::Stands(Settled { listed, marks })
        } else {
            Judged::Falls
        })
    }
}

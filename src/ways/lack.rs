use std::collections::{BTreeSet, HashMap, HashSet};

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::bits::Bits;
use super::formula::{Branch, Leaf, Part};
use super::goal::StepKind;
use crate::error::Result;

const STEPS_PER_GAP: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Lack(usize);

impl Lack {
    const NOTHING: Lack = Lack(0);
}

#[derive(Debug, Clone, Copy)]
struct Price {
    owed: Lack,
    given: Lack,
    passed: Lack,
    is_possible: bool,
}

impl Price {
    const FREE: Price = Price {
        owed: Lack::NOTHING,
        given: Lack::NOTHING,
        passed: Lack::NOTHING,
        is_possible: true,
    };
}

#[derive(Debug, Clone, Copy)]
struct Joined {
    lack: Lack,
    is_possible: bool,
}

#[derive(Debug)]
pub(super) struct Lacks {
    known: IndexSet<Vec<Id<Leaf>>>,
    bits: Vec<Bits>,
    of_parts: HashMap<Id<Part>, Price>,
    joined: HashMap<(Lack, Lack), Joined>,
}

impl Default for Lacks {
    fn default() -> Self {
        Lacks {
            known: IndexSet::from([Vec::new()]),
            bits: vec![Bits::default()],
            of_parts: HashMap::new(),
            joined: HashMap::new(),
        }
    }
}

impl Lacks {
    fn intern(&mut self, gaps: Vec<Id<Leaf>>) -> Lack {
        debug_assert!(gaps.is_sorted());
        let bits = Bits::of(gaps.iter().map(|gap| gap.index()));
        let (index, is_new) = self.known.insert_full(gaps);
        if is_new {
            self.bits.push(bits);
        }
        debug_assert_eq!(self.known.len(), self.bits.len());
        Lack(index)
    }

    fn gaps(&self, lack: Lack) -> &[Id<Leaf>] {
        self.known.get_index(lack.0).map_or(&[], Vec::as_slice)
    }

    fn includes(&self, larger: Lack, smaller: Lack) -> bool {
        let bits = self.bits.get(larger.0).zip(self.bits.get(smaller.0));
        let mut remaining = self.gaps(larger).iter();
        bits.is_some_and(|(all, some)| all.may_include(*some))
            && self
                .gaps(smaller)
                .iter()
                .all(|wanted| remaining.any(|gap| gap == wanted))
    }
}

#[derive(Debug, Clone, Copy)]
struct Candidate {
    origin: usize,
    place: usize,
    size: usize,
    is_open: bool,
    price: Price,
}

#[derive(Debug, Default)]
struct Least {
    kept: Vec<Candidate>,
    empty: Vec<usize>,
    by_rarest: HashMap<Id<Leaf>, Vec<usize>>,
    uses: HashMap<Id<Leaf>, usize>,
    compared: usize,
}

impl Least {
    fn count(&mut self, gaps: &[Id<Leaf>]) {
        for gap in gaps {
            *self.uses.entry(*gap).or_default() += 1;
        }
    }

    fn keep(&mut self, candidate: Candidate, gaps: &[Id<Leaf>]) {
        let rarest = gaps.iter().min_by_key(|gap| self.uses.get(*gap));
        let places = match rarest {
            Some(rarest) => self.by_rarest.entry(*rarest).or_default(),
            None => &mut self.empty,
        };
        places.push(self.kept.len());
        self.kept.push(candidate);
    }

    fn covers(&mut self, lacks: &Lacks, candidate: Candidate) -> bool {
        let owed = candidate.price.owed;
        let by_gap = lacks
            .gaps(owed)
            .iter()
            .filter_map(|gap| self.by_rarest.get(gap));
        for place in self.empty.iter().chain(by_gap.flatten()) {
            self.compared += 1;
            if let Some(smaller) = self.kept.get_mut(*place) {
                if lacks.includes(owed, smaller.price.owed) {
                    if smaller.price.owed == owed {
                        smaller.place = smaller.place.min(candidate.place);
                    }
                    return true;
                }
            }
        }
        false
    }
}

impl Query<'_> {
    fn price_of(&mut self, branch: Branch) -> Result<Price> {
        let Some(whole) = branch.part else {
            return Ok(Price::FREE);
        };
        let mut unknown = BTreeSet::new();
        let mut pending = vec![whole];
        while let Some(part) = pending.pop() {
            if self.lacks.of_parts.contains_key(&part) || !unknown.insert(part) {
                continue;
            }
            match *self.parts.get(part)? {
                Part::Leaf(_)
                | Part::Listed(_)
                | Part::Told { .. }
                | Part::Answered(_)
                | Part::Fork => {}
                Part::Both(left, right) => pending.extend([left, right]),
                Part::Through(_, inner) => pending.extend(inner),
            }
        }
        self.work.spend_steps(STEPS_PER_GAP * unknown.len())?;
        for part in unknown {
            let price = self.price_from(part)?;
            self.lacks.of_parts.insert(part, price);
        }
        Ok(self.known_price(whole))
    }

    fn known_price(&self, part: Id<Part>) -> Price {
        let known = self.lacks.of_parts.get(&part);
        known.copied().unwrap_or(Price::FREE)
    }

    fn price_from(&mut self, part: Id<Part>) -> Result<Price> {
        let leaf = match *self.parts.get(part)? {
            Part::Leaf(leaf) if self.leaves.get(leaf)?.holds => return Ok(Price::FREE),
            Part::Leaf(leaf) | Part::Listed(leaf) | Part::Told { by: leaf, .. } => leaf,
            Part::Answered(_) | Part::Fork => return Ok(Price::FREE),
            Part::Both(left, right) => {
                let left = self.known_price(left);
                let right = self.known_price(right);
                let owed = self.joined_lack(left.owed, right.owed)?;
                let given = self.joined_lack(left.given, right.given)?;
                let passed = self.joined_lack(left.passed, right.passed)?;
                let is_possible = owed.is_possible && given.is_possible;
                return Ok(Price {
                    owed: owed.lack,
                    given: given.lack,
                    passed: passed.lack,
                    is_possible: is_possible && left.is_possible && right.is_possible,
                });
            }
            Part::Through(step, inner) => {
                let price = inner.map_or(Price::FREE, |inner| self.known_price(inner));
                return Ok(match self.steps.get(step)?.kind {
                    StepKind::Passing => Price {
                        given: Lack::NOTHING,
                        passed: self.joined_lack(price.given, price.passed)?.lack,
                        ..price
                    },
                    StepKind::Path
                    | StepKind::Members
                    | StepKind::Rule { .. }
                    | StepKind::Guard => price,
                });
            }
        };
        let gap = self.lacks.intern(vec![leaf]);
        Ok(if self.is_given(leaf) {
            Price {
                given: gap,
                ..Price::FREE
            }
        } else {
            Price {
                owed: gap,
                ..Price::FREE
            }
        })
    }

    fn joined_lack(&mut self, left: Lack, right: Lack) -> Result<Joined> {
        let alone = |lack| Joined {
            lack,
            is_possible: true,
        };
        if left == right || right == Lack::NOTHING {
            return Ok(alone(left));
        }
        if left == Lack::NOTHING {
            return Ok(alone(right));
        }
        if let Some(joined) = self.lacks.joined.get(&(left, right)) {
            return Ok(*joined);
        }
        let gaps = [self.lacks.gaps(left), self.lacks.gaps(right)].concat();
        let joined = self.strongest(gaps)?;
        self.lacks.joined.insert((left, right), joined);
        self.lacks.joined.insert((right, left), joined);
        Ok(joined)
    }

    fn strongest(&mut self, mut gaps: Vec<Id<Leaf>>) -> Result<Joined> {
        self.work.spend_steps(STEPS_PER_GAP * gaps.len())?;
        gaps.sort_unstable();
        gaps.dedup();
        let mut targeted = Vec::new();
        for leaf in &gaps {
            let target = self.leaves.get(*leaf)?.target;
            targeted.extend(target.map(|target| (target, *leaf)));
        }
        targeted.sort_unstable();
        let mut weaker = HashSet::new();
        let mut is_possible = true;
        for beside in targeted.chunk_by(|(first, _), (second, _)| first == second) {
            for (_, leaf) in beside {
                for (_, other) in beside {
                    if other == leaf || weaker.contains(other) {
                        continue;
                    }
                    if self.ask_implies(*other, *leaf)? {
                        weaker.insert(*leaf);
                        break;
                    }
                    is_possible = is_possible && !self.excludes(*other, *leaf)?;
                }
            }
        }
        gaps.retain(|leaf| !weaker.contains(leaf));
        Ok(Joined {
            lack: self.lacks.intern(gaps),
            is_possible,
        })
    }

    pub(super) fn together(&mut self, leaves: Vec<Id<Leaf>>) -> Result<Option<Vec<Id<Leaf>>>> {
        let Joined { lack, is_possible } = self.strongest(leaves)?;
        Ok(is_possible.then(|| self.lacks.gaps(lack).to_vec()))
    }

    pub(super) fn owed_by(&mut self, branch: Branch) -> Result<Vec<Id<Leaf>>> {
        let owed = self.lack_of(branch)?;
        Ok(self.lacks.gaps(owed).to_vec())
    }

    pub(super) fn given_by(&mut self, branch: Branch) -> Result<Vec<Id<Leaf>>> {
        let given = self.price_of(branch)?.given;
        Ok(self.lacks.gaps(given).to_vec())
    }

    pub(super) fn lack_of(&mut self, branch: Branch) -> Result<Lack> {
        Ok(self.price_of(branch)?.owed)
    }

    pub(super) fn leans_on_nothing(&mut self, branches: &[Branch]) -> Result<bool> {
        for branch in branches {
            let price = self.price_of(*branch)?;
            if price.owed != Lack::NOTHING || price.given != Lack::NOTHING {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn rests_on(&mut self, branch: Branch, given: &[Id<Leaf>]) -> Result<bool> {
        let price = self.price_of(branch)?;
        if price.owed == Lack::NOTHING {
            return Ok(true);
        }
        let used = self.lacks.gaps(price.given);
        let unused = given
            .iter()
            .filter(|leaf| used.binary_search(leaf).is_err());
        let unused: Vec<Id<Leaf>> = unused.copied().collect();
        let stated = [used, self.lacks.gaps(price.owed)].concat();
        for leaf in unused {
            let has_replaced = |whole: &Id<Leaf>| self.tried.has_replaced(*whole, leaf);
            if !stated.iter().any(has_replaced) && !self.is_told_by(&stated, leaf)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn is_told_by(&mut self, stated: &[Id<Leaf>], leaf: Id<Leaf>) -> Result<bool> {
        self.work.spend_steps(stated.len())?;
        let outcome = self.outcome_leaf(leaf)?;
        for other in stated {
            if outcome == Some(*other) || self.asks_no_less(*other, leaf)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn lacks_of(&mut self, branches: &[Branch]) -> Result<HashSet<Lack>> {
        branches
            .iter()
            .map(|branch| self.lack_of(*branch))
            .collect()
    }

    pub(super) fn least(&mut self, branches: &[Branch]) -> Result<Vec<Branch>> {
        let places = self.least_places(branches, &[])?;
        Ok(places
            .into_iter()
            .filter_map(|place| branches.get(place).copied())
            .collect())
    }

    pub(super) fn weakest(&mut self, branches: &[Branch]) -> Result<Vec<Branch>> {
        let mut weakest: Vec<Branch> = Vec::new();
        for branch in self.least(branches)? {
            if self.asks_more_than_any(branch, &weakest)? {
                continue;
            }
            let mut kept = Vec::with_capacity(weakest.len() + 1);
            for other in weakest {
                if !self.asks_more_than_any(other, &[branch])? {
                    kept.push(other);
                }
            }
            kept.push(branch);
            weakest = kept;
        }
        Ok(weakest)
    }

    fn asks_more_than_any(&mut self, branch: Branch, others: &[Branch]) -> Result<bool> {
        let asked = self.owed_by(branch)?;
        for other in others {
            let wanted = self.owed_by(*other)?;
            if self.imply_all(&asked, &wanted)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn imply_all(&mut self, asked: &[Id<Leaf>], wanted: &[Id<Leaf>]) -> Result<bool> {
        self.work.spend_steps(asked.len() * wanted.len())?;
        for leaf in wanted {
            let stated = self.outcome_leaf(*leaf)?.unwrap_or(*leaf);
            let mut is_implied = false;
            for other in asked {
                is_implied = other == leaf || self.asks_no_less(*other, stated)?;
                if is_implied {
                    break;
                }
            }
            if !is_implied {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn asks_no_less(&mut self, leaf: Id<Leaf>, wanted: Id<Leaf>) -> Result<bool> {
        let (first, second) = (self.leaves.get(leaf)?, self.leaves.get(wanted)?);
        let is_beside = first.target.is_some() && first.target == second.target;
        if (is_beside || first.subject == second.subject) && self.ask_implies(leaf, wanted)? {
            return Ok(true);
        }
        Ok(self.tells(leaf, wanted)? || self.evaluates(leaf, wanted)?)
    }

    pub(super) fn least_places(
        &mut self,
        branches: &[Branch],
        is_open: &[bool],
    ) -> Result<Vec<usize>> {
        let mut kept = self.least_among(branches, is_open)?.kept;
        kept.sort_by_key(|candidate| candidate.place);
        Ok(kept.into_iter().map(|candidate| candidate.origin).collect())
    }

    fn least_among(&mut self, branches: &[Branch], is_open: &[bool]) -> Result<Least> {
        let mut least = Least::default();
        let mut candidates = Vec::with_capacity(branches.len());
        for (place, branch) in branches.iter().enumerate() {
            let price = self.price_of(*branch)?;
            let gaps = self.lacks.gaps(price.owed);
            self.work.spend_steps(STEPS_PER_GAP * (1 + gaps.len()))?;
            if self.context.is_some() && !price.is_possible {
                continue;
            }
            least.count(gaps);
            candidates.push(Candidate {
                origin: place,
                place,
                size: branch.size,
                is_open: is_open.get(place).copied().unwrap_or_default(),
                price,
            });
        }
        candidates.sort_by_key(|candidate| {
            let owed = self.lacks.gaps(candidate.price.owed).len();
            let given = self.lacks.gaps(candidate.price.given);
            let passed = self.lacks.gaps(candidate.price.passed);
            let passed = passed.iter().filter(|leaf| !given.contains(leaf)).count();
            let unused = if owed == 0 {
                (given.len() + passed, passed)
            } else {
                (!given.len(), 0)
            };
            (
                owed,
                candidate.is_open,
                unused,
                candidate.size,
                candidate.place,
            )
        });
        for candidate in candidates {
            if !least.covers(&self.lacks, candidate) {
                least.keep(candidate, self.lacks.gaps(candidate.price.owed));
            }
        }
        self.work.spend_steps(least.compared)?;
        Ok(least)
    }

    pub(super) fn short_of(
        &mut self,
        branches: Vec<Branch>,
        found: &[Branch],
    ) -> Result<Vec<Branch>> {
        let mut least = self.least_among(found, &[])?;
        let mut short = Vec::with_capacity(branches.len());
        for branch in branches {
            let candidate = Candidate {
                origin: usize::MAX,
                place: usize::MAX,
                size: branch.size,
                is_open: false,
                price: self.price_of(branch)?,
            };
            if !least.covers(&self.lacks, candidate) {
                short.push(branch);
            }
        }
        Ok(short)
    }
}

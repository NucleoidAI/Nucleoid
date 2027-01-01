use super::Query;
use super::arena::Id;
use super::contest::Passage;
use super::context::Footing;
use super::formula::{Branch, Combined, Formula, Leaf, Part, Shape};
use super::goal::Step;
use super::work::check_branches;
use crate::error::Result;

const FEW_BRANCHES: usize = 24;

impl Query<'_> {
    pub(super) fn combine(&mut self, id: Id<Formula>) -> Result<Vec<Branch>> {
        let formula = self.formulas.get(id)?;
        let known = formula.combined.as_ref();
        let known = known.filter(|known| known.era == self.era);
        if let Some(epoch) = known.map(|known| known.epoch) {
            if epoch == self.epoch || self.last_change(id)? <= epoch {
                let current = self.epoch;
                let combined = self.formulas.get_mut(id)?.combined.as_mut();
                return Ok(combined.map_or_else(Vec::new, |combined| {
                    combined.epoch = current;
                    combined.branches.clone()
                }));
            }
        }
        let shape = self.formulas.get(id)?.shape.clone();
        let branches = self.combine_shape(&shape)?;
        self.work.spend(1 + branches.len())?;
        let branches = self.packed(branches)?;
        self.formulas.get_mut(id)?.combined = Some(Combined {
            era: self.era,
            epoch: self.epoch,
            branches: branches.clone(),
        });
        Ok(branches)
    }

    fn last_change(&mut self, id: Id<Formula>) -> Result<usize> {
        let formula = self.formulas.get(id)?;
        if let Some((_, change)) = formula.changed.filter(|(epoch, _)| *epoch == self.epoch) {
            return Ok(change);
        }
        self.work.spend_steps(1)?;
        let mut change = 0;
        let mut parts = Vec::new();
        match &formula.shape {
            Shape::Never | Shape::Always => {}
            Shape::Goal(goal) => change = self.goals.get(*goal)?.changed,
            Shape::Leaf(leaf) => change = self.opened_change(*leaf)?,
            Shape::Together(inner) | Shape::Either(inner) => parts.clone_from(inner),
            Shape::Chain(links) => {
                parts.extend(
                    links
                        .iter()
                        .flat_map(|(clear, decisive)| [*clear, *decisive]),
                );
            }
            Shape::Member(member) => {
                parts.push(member.part);
                parts.extend(member.decisive);
            }
            Shape::Through(step, inner) => {
                let (step, inner) = (*step, *inner);
                match self.passage(step)? {
                    Passage::Free => parts.push(inner),
                    Passage::Contested(start) => {
                        parts.extend(self.guards_of(step)?);
                        parts.push(inner);
                        change = self.opened_change(start)?;
                    }
                    Passage::Moved(start) => change = self.opened_change(start)?,
                    Passage::Excluded => {}
                }
            }
            Shape::OrElse(first, second) => parts.extend([*first, *second]),
            Shape::Offered(inner) => parts.push(*inner),
        }
        for part in parts {
            change = change.max(self.last_change(part)?);
        }
        self.formulas.get_mut(id)?.changed = Some((self.epoch, change));
        Ok(change)
    }

    fn opened_change(&mut self, leaf: Id<Leaf>) -> Result<usize> {
        match self.opened_by(leaf)? {
            Some(goal) => Ok(self.goals.get(goal)?.changed),
            None => Ok(0),
        }
    }

    fn combine_shape(&mut self, shape: &Shape) -> Result<Vec<Branch>> {
        match shape {
            Shape::Always => Ok(vec![Branch::NOTHING]),
            Shape::Leaf(leaf) => self.at_leaf(*leaf),
            Shape::Goal(goal) => self.found(*goal),
            Shape::Together(parts) => {
                let mut running = vec![Branch::NOTHING];
                for part in parts {
                    let branches = self.combine(*part)?;
                    running = self.product(&running, &branches)?;
                }
                Ok(running)
            }
            Shape::Either(parts) => {
                let mut found = Vec::with_capacity(parts.len());
                for part in parts {
                    found.push(self.combine(*part)?);
                }
                self.united(found)
            }
            Shape::Chain(links) => self.chained(links),
            Shape::Member(member) => self.of_member(*member),
            Shape::Through(step, inner) => match self.passage(*step)? {
                Passage::Free => {
                    let branches = self.combine(*inner)?;
                    Ok(self.through(*step, &branches))
                }
                Passage::Contested(_) => {
                    let branches = self.combine(*inner)?;
                    self.contested(*step, branches)
                }
                Passage::Moved(start) => self.at_leaf(start),
                Passage::Excluded => Ok(Vec::new()),
            },
            Shape::Offered(inner) if self.is_offering => self.combine(*inner),
            Shape::Never | Shape::Offered(_) => Ok(Vec::new()),
            Shape::OrElse(first, second) => {
                let found = self.combine(*first)?;
                if found.is_empty() && !self.is_saturating {
                    self.combine(*second)
                } else {
                    Ok(found)
                }
            }
        }
    }

    pub(super) fn at_leaf(&mut self, leaf: Id<Leaf>) -> Result<Vec<Branch>> {
        match self.opened_by(leaf)? {
            Some(goal) => self.found(goal),
            None => Ok(self.alone(leaf)?.into_iter().collect()),
        }
    }

    pub(super) fn alone(&mut self, leaf: Id<Leaf>) -> Result<Option<Branch>> {
        let is_closed = self.is_closed();
        let part = match self.footing(leaf)? {
            Footing::Missing | Footing::Listed | Footing::Opens(_) if is_closed => return Ok(None),
            Footing::Stands | Footing::Missing => Part::Leaf(leaf),
            Footing::Listed | Footing::Opens(_) => Part::Listed(leaf),
            Footing::Given(given) => return self.told_by(given, leaf).map(Some),
            Footing::Told(by) => Part::Told { asked: leaf, by },
            Footing::Excluded => return Ok(None),
        };
        let missing = !self.leaves.get(leaf)?.holds;
        let part = Some(self.parts.add(part));
        Ok(Some(Branch::new(part, missing, 1)))
    }

    fn told_by(&mut self, given: Id<Leaf>, leaf: Id<Leaf>) -> Result<Branch> {
        let listed = self.parts.add(Part::Listed(given));
        let is_loose = self.leaves.get(given)?.ask.test.is_loose();
        let leaf = self.leaves.get(leaf)?;
        if is_loose || !leaf.ask.test.is_loose() {
            return Ok(Branch::new(Some(listed), !leaf.holds, 1));
        }
        let fork = self.parts.add(Part::Fork);
        let part = self.parts.add(Part::Both(listed, fork));
        Ok(Branch::new(Some(part), !leaf.holds, 2))
    }

    pub(super) fn through(&mut self, step: Id<Step>, branches: &[Branch]) -> Vec<Branch> {
        branches
            .iter()
            .map(|branch| Branch {
                part: Some(self.parts.add(Part::Through(step, branch.part))),
                size: branch.size.saturating_add(2),
                ..*branch
            })
            .collect()
    }

    fn chained(&mut self, links: &[(Id<Formula>, Id<Formula>)]) -> Result<Vec<Branch>> {
        let mut found = Vec::new();
        let mut known = 0;
        let mut prefix = vec![Branch::NOTHING];
        for (clear, decisive) in links {
            let decided = self.combine(*decisive)?;
            let further = self.product(&prefix, &decided)?;
            let is_mixed = !found.is_empty() && !further.is_empty();
            found.extend(further);
            if !is_mixed {
                known = found.len();
            } else if found.len() > 2 * known + FEW_BRANCHES {
                found = self.pruned(found)?;
                known = found.len();
            }
            let cleared = self.combine(*clear)?;
            prefix = self.product(&prefix, &cleared)?;
            if prefix.len() > 1 {
                prefix = self.short_of(prefix, &found)?;
            }
            if prefix.is_empty() {
                break;
            }
        }
        if found.len() > known {
            return self.pruned(found);
        }
        Ok(found)
    }

    pub(super) fn united(&mut self, mut sources: Vec<Vec<Branch>>) -> Result<Vec<Branch>> {
        sources.retain(|source| !source.is_empty());
        let is_mixed = sources.len() > 1;
        let found = sources.concat();
        if is_mixed {
            return self.pruned(found);
        }
        Ok(found)
    }

    pub(super) fn pruned(&mut self, branches: Vec<Branch>) -> Result<Vec<Branch>> {
        if branches.len() < 2 {
            return Ok(branches);
        }
        let least = self.least(&branches)?;
        check_branches(least.len())?;
        Ok(least)
    }

    fn product(&mut self, left: &[Branch], right: &[Branch]) -> Result<Vec<Branch>> {
        let size = left.len().saturating_mul(right.len());
        self.work.spend(size)?;
        let mut found = Vec::with_capacity(size);
        for first in left {
            for second in right {
                found.push(self.joined(*first, *second));
            }
        }
        self.pruned(found)
    }

    pub(super) fn joined(&mut self, first: Branch, second: Branch) -> Branch {
        let part = match (first.part, second.part) {
            (None, part) | (part, None) => part,
            (Some(left), Some(right)) => Some(self.parts.add(Part::Both(left, right))),
        };
        Branch {
            part,
            missing: first.missing || second.missing,
            size: first.size.saturating_add(second.size),
            packed: first.packed.max(second.packed),
        }
    }
}

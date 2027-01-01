use std::collections::{HashMap, HashSet};
use std::iter;

use indexmap::{IndexMap, IndexSet};

use super::Query;
use super::bits::Bits;
use super::condition::{Claim, Condition, Likeness, Order};
use super::test::{Check, Test};
use super::witness::witnesses;
use crate::error::Result;
use crate::value::Value;

#[derive(Debug, Clone)]
struct Known {
    text: String,
    target: usize,
    claim: Claim,
    denial: Option<String>,
    is_defined: bool,
    places: Vec<(usize, bool)>,
    likened: Vec<(usize, Likeness)>,
}

#[derive(Debug)]
struct Kept {
    way: Vec<usize>,
    asked: Bits,
    mentioned: Bits,
}

#[derive(Debug, Default)]
struct Beside(HashMap<usize, IndexSet<usize>>);

impl Beside {
    fn of(&self, target: usize) -> impl Iterator<Item = usize> {
        self.0.get(&target).into_iter().flatten().copied()
    }
}

#[derive(Debug, Default)]
pub(super) struct Reducer {
    conditions: IndexMap<String, Known>,
    targets: IndexMap<String, bool>,
    implied: HashMap<(usize, usize), bool>,
    kept: Vec<Option<Kept>>,
    by_first: HashMap<usize, Vec<usize>>,
    by_target: HashMap<usize, Vec<usize>>,
}

impl Reducer {
    fn target_named(&mut self, name: String, computes_null: bool) -> usize {
        let entry = self.targets.entry(name);
        let index = entry.index();
        *entry.or_default() |= computes_null;
        index
    }

    fn entered(&mut self, conditions: Vec<Condition>) -> IndexSet<usize> {
        let mut way = IndexSet::with_capacity(conditions.len());
        let mut required = HashSet::new();
        let mut readings: IndexMap<usize, Vec<usize>> = IndexMap::new();
        for mut condition in conditions {
            let reading = condition.reading.take();
            let reading = reading.map(|name| self.target_named(name, true));
            let condition = self.intern(condition);
            way.insert(condition);
            match reading {
                Some(target) => readings.entry(condition).or_default().push(target),
                None => {
                    required.insert(condition);
                }
            }
        }
        for (condition, targets) in readings.iter().rev() {
            let is_read = |target: &usize| {
                let mut others = way.iter().filter(|other| *other != condition);
                others.any(|other| self.mentioned_by(*other).any(|place| place == *target))
            };
            if !required.contains(condition) && targets.iter().all(is_read) {
                way.shift_remove(condition);
            }
        }
        way
    }

    fn intern(&mut self, condition: Condition) -> usize {
        let target = self.target_named(condition.target, condition.computes_null);
        if let Some(index) = self.conditions.get_index_of(&condition.key) {
            return index;
        }
        let places = condition.places.into_iter();
        let places = places
            .map(|place| (self.target_named(place.name, false), place.is_needed))
            .collect();
        let likened = condition.likened.into_iter();
        let likened = likened
            .map(|(name, likeness)| (self.target_named(name, false), likeness))
            .collect();
        let known = Known {
            text: condition.text,
            target,
            claim: condition.claim,
            denial: condition.denial,
            is_defined: condition.is_defined,
            places,
            likened,
        };
        self.conditions.insert_full(condition.key, known).0
    }

    fn known(&self, condition: usize) -> Option<&Known> {
        self.conditions.get_index(condition).map(|(_, known)| known)
    }

    fn kept(&self, place: usize) -> Option<&Kept> {
        self.kept.get(place).and_then(Option::as_ref)
    }

    fn target(&self, condition: usize) -> Option<usize> {
        self.known(condition).map(|known| known.target)
    }

    fn computes_null(&self, target: usize) -> bool {
        let known = self.targets.get_index(target);
        known.is_some_and(|(_, computes_null)| *computes_null)
    }

    fn claim(&self, condition: usize) -> Option<Claim> {
        self.known(condition).map(|known| known.claim.clone())
    }

    fn is_defined(&self, condition: usize) -> bool {
        self.known(condition).is_some_and(|known| known.is_defined)
    }

    fn denies(&self, condition: usize, way: &IndexSet<usize>, beside: &Beside) -> bool {
        let Some(known) = self.known(condition) else {
            return false;
        };
        let denial = known.denial.as_ref();
        denial
            .and_then(|denial| self.conditions.get_index_of(denial))
            .is_some_and(|denial| way.contains(&denial))
            || (matches!(known.claim, Claim::Test(Test::Unknown(_)))
                && beside
                    .of(known.target)
                    .any(|other| self.rules_out_null(other, known)))
    }

    fn needs(&self, condition: usize, target: usize) -> Option<bool> {
        let mut places = self.known(condition)?.places.iter();
        let (_, is_needed) = places.find(|(place, _)| *place == target)?;
        Some(*is_needed)
    }

    fn rules_out_null(&self, condition: usize, asked: &Known) -> bool {
        self.needs(condition, asked.target)
            .is_some_and(|is_needed| is_needed || asked.is_defined)
    }

    fn likens(&self, condition: usize, asked: usize) -> bool {
        let asked = self.known(asked);
        let Some((place, Claim::Itself(wanted))) = asked.map(|known| (known.target, &known.claim))
        else {
            return false;
        };
        self.known(condition).is_some_and(|known| {
            let mut likened = known.likened.iter();
            likened.any(|(other, likeness)| *other == place && likeness >= wanted)
        })
    }

    fn tells_known(&self, condition: usize, asked: usize) -> bool {
        let Some(asked) = self.known(asked) else {
            return false;
        };
        let Claim::Test(Test::Ask {
            check: Check::Any(_),
            known: is_value,
        }) = asked.claim
        else {
            return false;
        };
        self.needs(condition, asked.target)
            .is_some_and(|is_needed| is_needed || asked.is_defined || !is_value)
    }

    fn mentioned_by(&self, condition: usize) -> impl Iterator<Item = usize> {
        self.known(condition).into_iter().flat_map(|known| {
            let places = known.places.iter().map(|(place, _)| *place);
            iter::once(known.target).chain(places)
        })
    }

    fn mentioned_in(&self, way: &[usize]) -> IndexSet<usize> {
        way.iter()
            .flat_map(|condition| self.mentioned_by(*condition))
            .collect()
    }

    fn beside(&self, way: &IndexSet<usize>) -> Beside {
        let mut beside = Beside::default();
        for condition in way {
            for target in self.mentioned_by(*condition) {
                beside.0.entry(target).or_default().insert(*condition);
            }
        }
        beside
    }

    fn asked_in(&self, way: &[usize]) -> Bits {
        Bits::of(way.iter().filter_map(|condition| self.target(*condition)))
    }

    fn may_cover(&self, way: &[usize]) -> Vec<usize> {
        let mentioned = self.mentioned_in(way);
        let bits = Bits::of(mentioned.iter().copied());
        mentioned
            .iter()
            .filter_map(|target| self.by_first.get(target))
            .flatten()
            .copied()
            .filter(|place| {
                self.kept(*place)
                    .is_some_and(|small| bits.may_include(small.asked))
            })
            .collect()
    }

    fn may_be_covered(&self, way: &[usize]) -> Vec<usize> {
        let asked = self.asked_in(way);
        let first = way.first().and_then(|first| self.target(*first));
        first
            .and_then(|target| self.by_target.get(&target))
            .into_iter()
            .flatten()
            .copied()
            .filter(|place| {
                self.kept(*place)
                    .is_some_and(|large| large.mentioned.may_include(asked))
            })
            .collect()
    }

    fn way(&self, place: usize) -> Vec<usize> {
        let kept = self.kept(place);
        kept.map(|kept| kept.way.clone()).unwrap_or_default()
    }

    fn keep(&mut self, way: Vec<usize>) {
        let place = self.kept.len();
        if let Some(target) = way.first().and_then(|first| self.target(*first)) {
            self.by_first.entry(target).or_default().push(place);
        }
        let mentioned = self.mentioned_in(&way);
        for target in &mentioned {
            self.by_target.entry(*target).or_default().push(place);
        }
        self.kept.push(Some(Kept {
            asked: self.asked_in(&way),
            mentioned: Bits::of(mentioned),
            way,
        }));
    }

    pub(super) fn texts(&self) -> Vec<Vec<String>> {
        self.kept
            .iter()
            .flatten()
            .map(|kept| {
                let known = kept.way.iter().filter_map(|place| self.known(*place));
                known.map(|known| known.text.clone()).collect()
            })
            .collect()
    }

    #[must_use]
    pub(super) fn count(&self) -> usize {
        self.kept.iter().flatten().count()
    }
}

impl Query<'_> {
    pub(super) fn reduce(
        &mut self,
        reducer: &mut Reducer,
        conditions: Vec<Condition>,
    ) -> Result<()> {
        let way = reducer.entered(conditions);
        let beside = reducer.beside(&way);
        if way.is_empty() || !self.may_hold(reducer, &way, &beside)? {
            return Ok(());
        }
        let way = self.without_implied(reducer, way, &beside)?;
        if self.asks_for_more(reducer, &way)? {
            return Ok(());
        }
        self.drop_larger(reducer, &way)?;
        reducer.keep(way);
        Ok(())
    }

    fn may_hold(
        &mut self,
        reducer: &Reducer,
        way: &IndexSet<usize>,
        beside: &Beside,
    ) -> Result<bool> {
        if way
            .iter()
            .any(|condition| reducer.denies(*condition, way, beside))
        {
            return Ok(false);
        }
        let mut orders: IndexMap<usize, Order> = IndexMap::new();
        let mut groups: IndexMap<usize, Vec<Test>> = IndexMap::new();
        for condition in way {
            let Some(target) = reducer.target(*condition) else {
                continue;
            };
            match reducer.claim(*condition) {
                Some(Claim::Test(test)) => groups.entry(target).or_default().push(test),
                Some(Claim::Order(order)) => {
                    let known = orders.entry(target).or_insert(order);
                    *known = known.both(order);
                }
                Some(Claim::Itself(_)) | None => {}
            }
        }
        if orders.values().any(|order| order.is_impossible()) {
            return Ok(false);
        }
        for (target, tests) in groups.iter().filter(|(_, tests)| tests.len() > 1) {
            if !self.may_pass_together(tests, reducer.computes_null(*target))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn may_pass_together(&mut self, tests: &[Test], computes_null: bool) -> Result<bool> {
        let Some(values) = witnesses(tests) else {
            return Ok(true);
        };
        for value in &values {
            if self.passes_all(tests, value, computes_null)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn passes_all(&mut self, tests: &[Test], value: &Value, computes_null: bool) -> Result<bool> {
        for test in tests {
            if !self.states(test, value, computes_null)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn states(&mut self, test: &Test, value: &Value, computes_null: bool) -> Result<bool> {
        match test {
            Test::Unknown(_) | Test::Spoiled(_) => Ok(value.is_nullish()),
            Test::Ask {
                check: Check::Any(_),
                known: true,
            } => Ok(!value.is_nullish()),
            Test::Ask { check, .. } => {
                if value.is_null() && !computes_null {
                    return Ok(false);
                }
                self.passes(check, value)
            }
        }
    }

    fn without_implied(
        &mut self,
        reducer: &mut Reducer,
        way: IndexSet<usize>,
        beside: &Beside,
    ) -> Result<Vec<usize>> {
        let mut implied = HashSet::new();
        for condition in way.iter().rev() {
            let Some(target) = reducer.target(*condition) else {
                continue;
            };
            for other in beside.of(target) {
                if other != *condition
                    && !implied.contains(&other)
                    && self.implies(reducer, other, *condition)?
                {
                    implied.insert(*condition);
                    break;
                }
            }
        }
        Ok(way
            .into_iter()
            .filter(|condition| !implied.contains(condition))
            .collect())
    }

    fn implies(&mut self, reducer: &mut Reducer, first: usize, second: usize) -> Result<bool> {
        if first == second || reducer.likens(first, second) {
            return Ok(true);
        }
        let target = reducer.target(first);
        if target != reducer.target(second) {
            return Ok(reducer.tells_known(first, second));
        }
        if let Some(known) = reducer.implied.get(&(first, second)) {
            return Ok(*known);
        }
        let is_defined = reducer.is_defined(first) || reducer.is_defined(second);
        let computes_null = target.is_some_and(|target| reducer.computes_null(target));
        let implied = match (reducer.claim(first), reducer.claim(second)) {
            (Some(Claim::Test(first)), Some(Claim::Test(second))) => {
                self.test_implies(&first, &second, is_defined, computes_null)?
            }
            (Some(Claim::Order(first)), Some(Claim::Order(second))) => first.is_within(second),
            _ => false,
        };
        reducer.implied.insert((first, second), implied);
        Ok(implied)
    }

    fn test_implies(
        &mut self,
        first: &Test,
        second: &Test,
        is_defined: bool,
        computes_null: bool,
    ) -> Result<bool> {
        let Some(values) = witnesses([first, second]) else {
            return Ok(false);
        };
        for value in &values {
            if is_defined && value.is_undefined() {
                continue;
            }
            if self.states(first, value, computes_null)?
                && !self.states(second, value, computes_null)?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn covers(&mut self, reducer: &mut Reducer, small: &[usize], large: &[usize]) -> Result<bool> {
        for wanted in small {
            let mut compared = 0;
            let mut is_implied = false;
            for condition in large {
                compared += 1;
                is_implied = self.implies(reducer, *condition, *wanted)?;
                if is_implied {
                    break;
                }
            }
            self.work.spend_steps(compared)?;
            if !is_implied {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn asks_for_more(&mut self, reducer: &mut Reducer, way: &[usize]) -> Result<bool> {
        for place in reducer.may_cover(way) {
            let small = reducer.way(place);
            if self.covers(reducer, &small, way)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn drop_larger(&mut self, reducer: &mut Reducer, way: &[usize]) -> Result<()> {
        for place in reducer.may_be_covered(way) {
            let large = reducer.way(place);
            if self.covers(reducer, way, &large)? {
                if let Some(dropped) = reducer.kept.get_mut(place) {
                    *dropped = None;
                }
            }
        }
        Ok(())
    }
}

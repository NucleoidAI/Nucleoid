use super::Query;
use super::arena::Id;
use super::formula::Leaf;
use super::observe::Seen;
use super::target::Target;
use super::test::Ask;
use super::witness::witnesses;
use crate::error::Result;
use crate::value::Value;

impl Query<'_> {
    pub(super) fn ask_implies(&mut self, first: Id<Leaf>, second: Id<Leaf>) -> Result<bool> {
        if first == second {
            return Ok(true);
        }
        if let Some(known) = self.implying.get(&(first, second)) {
            return Ok(*known);
        }
        let (asks, target) = self.asks_of(first, second)?;
        let implies = match self.readings(&asks, target) {
            Some(readings) => self.none_only(&readings, &asks)?,
            None => false,
        };
        self.implying.insert((first, second), implies);
        Ok(implies)
    }

    fn none_only(&mut self, readings: &[Seen], [first, second]: &[Ask; 2]) -> Result<bool> {
        for reading in readings {
            if self.meets(reading, first)? && !self.meets(reading, second)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn excludes(&mut self, first: Id<Leaf>, second: Id<Leaf>) -> Result<bool> {
        if let Some(known) = self.excluding.get(&(first, second)) {
            return Ok(*known);
        }
        let (asks, target) = self.asks_of(first, second)?;
        let excludes = match self.readings(&asks, target) {
            Some(readings) => !self.some_both(&readings, &asks)?,
            None => false,
        };
        self.excluding.insert((first, second), excludes);
        self.excluding.insert((second, first), excludes);
        Ok(excludes)
    }

    fn some_both(&mut self, readings: &[Seen], [first, second]: &[Ask; 2]) -> Result<bool> {
        for reading in readings {
            if self.meets(reading, first)? && self.meets(reading, second)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn asks_of(&self, first: Id<Leaf>, second: Id<Leaf>) -> Result<([Ask; 2], Option<Target>)> {
        let first = self.leaves.get(first)?;
        let second = self.leaves.get(second)?;
        debug_assert_eq!(first.target, second.target);
        Ok(([first.ask.clone(), second.ask.clone()], first.target))
    }

    fn readings(&self, asks: &[Ask; 2], target: Option<Target>) -> Option<Vec<Seen>> {
        let values = witnesses(asks.iter().map(|ask| &ask.test))?;
        let path = target.map_or(&[][..], |target| self.targets.path(target));
        let is_defined = matches!(path, [key] if !self.is_undefined(key));
        let mut readings: Vec<Seen> = values
            .into_iter()
            .filter(|value| !(is_defined && value.is_undefined()))
            .map(Seen::reading)
            .collect();
        if path.len() > 1 {
            readings.push(Seen {
                null_read: true,
                undefined_read: false,
                ..Seen::reading(Value::Undefined)
            });
        }
        Some(readings)
    }
}

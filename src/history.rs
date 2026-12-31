//! Retained values belong to storage slots, never to a second kind of value.

use std::{fmt, iter};

use crate::lang::ast::VersionSelector;
use crate::splice::Splice;
use crate::value::{ObjectId, Value};

const ITEMS_PER_STEP: usize = 2;
const BYTES_PER_STEP: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum HistoryKey {
    Variable(String),
    Property(ObjectId, String),
}

#[derive(Debug, Clone)]
pub(crate) enum Version {
    Whole(Value),
    Sealed(Box<Value>),
    Items(Box<Step<Value>>),
    Text(Box<Step<u8>>),
}

#[derive(Debug, Clone)]
pub(crate) struct Step<T> {
    splice: Splice<T>,
    count: usize,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Appended {
    pub(crate) length: usize,
    pub(crate) base: Option<usize>,
}

#[derive(Debug, Clone)]
pub(crate) struct Tail {
    first: Option<Value>,
    versions: Vec<Version>,
}

#[derive(Clone, Default)]
pub(crate) struct History {
    versions: Vec<Version>,
}

struct Values<'h>(&'h History);

impl History {
    pub(crate) fn len(&self) -> usize {
        self.versions.len()
    }

    pub(crate) fn is_sealed(&self) -> bool {
        matches!(self.versions.last(), Some(Version::Sealed(_)))
    }

    pub(crate) fn ends_with_step(&self) -> bool {
        matches!(
            self.versions.last(),
            Some(Version::Items(_) | Version::Text(_))
        )
    }

    pub(crate) fn current(&self) -> Option<usize> {
        if self.is_sealed() {
            return None;
        }
        self.versions.len().checked_sub(1)
    }

    pub(crate) fn seal(&mut self) {
        if self.is_sealed() {
            return;
        }
        let value = self.get(VersionSelector::Last);
        if let (Some(last), Some(value)) = (self.versions.last_mut(), value) {
            *last = Version::Sealed(Box::new(value));
        }
    }

    pub(crate) fn push(&mut self, before: Option<&Value>, value: &Value) -> Appended {
        let version = match (before, value) {
            (Some(Value::List(before)), Value::List(items)) => self
                .step(items.len() / ITEMS_PER_STEP, || {
                    Splice::between(before, items, Value::same_value)
                })
                .map(Version::Items),
            (Some(Value::String(before)), Value::String(text)) => self
                .step(text.len() / BYTES_PER_STEP, || {
                    Splice::between_texts(before, text)
                })
                .map(Version::Text),
            _ => None,
        };
        self.append(version.unwrap_or_else(|| Version::Whole(value.clone())))
    }

    pub(crate) fn splice(&mut self, items: &mut Vec<Value>, splice: Splice<Value>) -> Appended {
        splice.clone().apply(items);
        let version = self
            .step(items.len() / ITEMS_PER_STEP, || Some(splice))
            .map_or_else(
                || Version::Whole(Value::List(items.clone())),
                Version::Items,
            );
        self.append(version)
    }

    fn append(&mut self, version: Version) -> Appended {
        let length = self.versions.len();
        self.versions.push(version);
        let base = length.checked_sub(1).filter(|_| self.ends_with_step());
        Appended { length, base }
    }

    fn step<T>(
        &self,
        most: usize,
        splice: impl FnOnce() -> Option<Splice<T>>,
    ) -> Option<Box<Step<T>>> {
        let count = self.next_count()?;
        if count > most {
            return None;
        }
        splice().map(|splice| Box::new(Step { splice, count }))
    }

    fn next_count(&self) -> Option<usize> {
        Some(self.versions.last()?.steps()? + 1)
    }

    pub(crate) fn truncate(&mut self, length: usize) {
        self.versions.truncate(length);
    }

    #[must_use]
    pub(crate) fn split_off(&mut self, length: usize) -> Option<Tail> {
        let first = match self.versions.get(length)?.whole() {
            Some(_) => None,
            None => self.get(VersionSelector::Index(length)),
        };
        let versions = self.versions.split_off(length);
        Some(Tail { first, versions })
    }

    pub(crate) fn join(&mut self, tail: Tail) {
        let Tail { first, versions } = tail;
        let length = self.versions.len();
        let follows = self.next_count() == versions.first().and_then(Version::steps);
        self.versions.extend(versions);
        let Some(first) = first else {
            return;
        };
        if follows && self.holds(length, &first) {
            return;
        }
        if let Some(version) = self.versions.get_mut(length) {
            *version = Version::Whole(first);
        }
    }

    pub(crate) fn ends_with(&self, value: &Value) -> bool {
        let last = self.versions.len().checked_sub(1);
        last.is_some_and(|last| self.holds(last, value))
    }

    fn holds(&self, index: usize, value: &Value) -> bool {
        let Some((whole, steps)) = self.steps_to(index) else {
            return false;
        };
        let steps = steps.iter();
        match (whole, value) {
            (Value::List(items), Value::List(current)) => {
                let splices = steps.filter_map(Version::items);
                Splice::rebuilds_to(items, splices, current, same_items)
            }
            (Value::String(text), Value::String(current)) => {
                let splices = steps.filter_map(Version::text);
                let (text, current) = (text.as_bytes(), current.as_bytes());
                Splice::rebuilds_to(text, splices, current, |part, start| part == start)
            }
            (whole, value) => whole.same_value(value),
        }
    }

    fn steps_to(&self, index: usize) -> Option<(&Value, &[Version])> {
        let versions = self.versions.get(..=index)?;
        let whole = versions
            .iter()
            .rposition(|version| version.whole().is_some())?;
        Some((versions.get(whole)?.whole()?, versions.get(whole + 1..)?))
    }

    pub(crate) fn get(&self, selector: VersionSelector) -> Option<Value> {
        let index = match selector {
            VersionSelector::Index(index) => index,
            VersionSelector::First => 0,
            VersionSelector::Last => self.versions.len().checked_sub(1)?,
            VersionSelector::Previous => self.versions.len().checked_sub(2)?,
        };
        let (whole, steps) = self.steps_to(index)?;
        let steps = steps.iter();
        match whole {
            Value::List(items) => {
                let items = Splice::rebuild(items, steps.filter_map(Version::items));
                Some(Value::List(items))
            }
            Value::String(text) => {
                let bytes = Splice::rebuild(text.as_bytes(), steps.filter_map(Version::text));
                String::from_utf8(bytes).ok().map(Value::String)
            }
            value => Some(value.clone()),
        }
    }
}

fn same_items(left: &[Value], right: &[Value]) -> bool {
    iter::zip(left, right).all(|(left, right)| left.same_value(right))
}

impl Version {
    fn whole(&self) -> Option<&Value> {
        match self {
            Version::Whole(value) => Some(value),
            Version::Sealed(value) => Some(value),
            Version::Items(_) | Version::Text(_) => None,
        }
    }

    fn steps(&self) -> Option<usize> {
        match self {
            Version::Whole(_) => Some(0),
            Version::Sealed(_) => None,
            Version::Items(step) => Some(step.count),
            Version::Text(step) => Some(step.count),
        }
    }

    fn items(&self) -> Option<&Splice<Value>> {
        match self {
            Version::Items(step) => Some(&step.splice),
            Version::Whole(_) | Version::Sealed(_) | Version::Text(_) => None,
        }
    }

    fn text(&self) -> Option<&Splice<u8>> {
        match self {
            Version::Text(step) => Some(&step.splice),
            Version::Whole(_) | Version::Sealed(_) | Version::Items(_) => None,
        }
    }
}

impl fmt::Debug for History {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("History")
            .field("values", &Values(self))
            .finish()
    }
}

impl fmt::Debug for Values<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Values(history) = self;
        let values = (0..history.len()).filter_map(|at| history.get(VersionSelector::Index(at)));
        f.debug_list().entries(values).finish()
    }
}

#[cfg(test)]
mod tests;

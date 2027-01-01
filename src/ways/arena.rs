use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use indexmap::IndexSet;

use crate::error::{Error, Result};

pub(super) struct Id<T> {
    index: usize,
    kind: PhantomData<T>,
}

impl<T> Id<T> {
    pub(super) fn index(self) -> usize {
        self.index
    }
}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Id<T> {}

impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

impl<T> Eq for Id<T> {}

impl<T> PartialOrd for Id<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for Id<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.index.cmp(&other.index)
    }
}

impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.index.hash(state);
    }
}

impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "#{}", self.index)
    }
}

#[derive(Debug)]
pub(super) struct Arena<T> {
    items: Vec<T>,
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Arena { items: Vec::new() }
    }
}

impl<T> Arena<T> {
    pub(super) fn add(&mut self, item: T) -> Id<T> {
        self.items.push(item);
        Id {
            index: self.items.len() - 1,
            kind: PhantomData,
        }
    }

    pub(super) fn get(&self, id: Id<T>) -> Result<&T> {
        debug_assert!(id.index < self.items.len());
        self.items.get(id.index).ok_or_else(lost)
    }

    pub(super) fn get_mut(&mut self, id: Id<T>) -> Result<&mut T> {
        debug_assert!(id.index < self.items.len());
        self.items.get_mut(id.index).ok_or_else(lost)
    }

    pub(super) fn ids(&self) -> impl Iterator<Item = Id<T>> + use<T> {
        (0..self.items.len()).map(|index| Id {
            index,
            kind: PhantomData,
        })
    }
}

#[derive(Debug)]
pub(super) struct Interner<T> {
    items: IndexSet<T>,
}

impl<T> Default for Interner<T> {
    fn default() -> Self {
        Interner {
            items: IndexSet::new(),
        }
    }
}

impl<T: Eq + Hash> Interner<T> {
    pub(super) fn add(&mut self, item: T) -> Id<T> {
        Id {
            index: self.items.insert_full(item).0,
            kind: PhantomData,
        }
    }

    pub(super) fn get(&self, id: Id<T>) -> Result<&T> {
        debug_assert!(id.index < self.items.len());
        self.items.get_index(id.index).ok_or_else(lost)
    }
}

fn lost() -> Error {
    Error::type_error("ways lost one of its parts")
}

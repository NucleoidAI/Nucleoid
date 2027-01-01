use indexmap::map::Entry;
use indexmap::{IndexMap, IndexSet};
use std::borrow::Borrow;
use std::hash::Hash;

#[derive(Debug, Clone)]
pub(crate) struct Positioned<V> {
    pub(crate) index: usize,
    pub(crate) value: V,
}

#[derive(Debug, Clone)]
pub(crate) enum Restore<V> {
    Insert(V),
    Remove,
    Place(Positioned<V>),
}

impl<V> From<Option<V>> for Restore<V> {
    fn from(before: Option<V>) -> Self {
        match before {
            Some(value) => Restore::Insert(value),
            None => Restore::Remove,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Removal {
    Shift,
    Swap,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Placement {
    entry: Option<(usize, Removal)>,
    index: usize,
}

#[must_use]
pub(crate) fn exchange<K, Q, V>(
    map: &mut IndexMap<K, V>,
    key: &Q,
    image: Restore<V>,
) -> Option<Restore<V>>
where
    K: Hash + Eq + Borrow<Q>,
    Q: Hash + Eq + ToOwned<Owned = K> + ?Sized,
{
    match image {
        Restore::Insert(value) => {
            let (index, before) = map.insert_full(key.to_owned(), value);
            Some(displaced(index, before))
        }
        Restore::Remove => map
            .shift_remove_full(key)
            .map(|(index, _, value)| Restore::Place(Positioned { index, value })),
        Restore::Place(Positioned { index, value }) => {
            let (current, before) = map.insert_full(key.to_owned(), value);
            move_within(map, current, index);
            Some(displaced(current, before))
        }
    }
}

#[must_use]
pub(crate) fn relocate<K, Q, V>(map: &mut IndexMap<K, V>, key: &Q, index: usize) -> Option<usize>
where
    K: Hash + Eq + Borrow<Q>,
    Q: Hash + Eq + ?Sized,
{
    let current = map.get_index_of(key)?;
    move_within(map, current, index);
    Some(current)
}

fn move_within<K, V>(map: &mut IndexMap<K, V>, current: usize, index: usize) {
    map.move_index(current, index.min(map.len().saturating_sub(1)));
}

fn displaced<V>(index: usize, before: Option<V>) -> Restore<V> {
    match before {
        Some(value) => Restore::Place(Positioned { index, value }),
        None => Restore::Remove,
    }
}

#[must_use]
pub(crate) fn place<T: Hash + Eq>(set: &mut IndexSet<T>, member: T, index: usize) -> bool {
    let (current, inserted) = set.insert_full(member);
    if inserted {
        set.move_index(current, index.min(set.len().saturating_sub(1)));
    }
    inserted
}

#[must_use]
pub(crate) fn take_member<K: Hash + Eq, T: Hash + Eq>(
    map: &mut IndexMap<K, IndexSet<T>>,
    key: &K,
    member: &T,
    removal: Removal,
) -> Option<Placement> {
    let (entry, _, members) = map.get_full_mut(key)?;
    let (index, _) = members.shift_remove_full(member)?;
    if members.is_empty() {
        match removal {
            Removal::Shift => map.shift_remove_index(entry),
            Removal::Swap => map.swap_remove_index(entry),
        };
        return Some(Placement {
            entry: Some((entry, removal)),
            index,
        });
    }
    Some(Placement { entry: None, index })
}

#[must_use]
pub(crate) fn place_member<K: Hash + Eq, T: Hash + Eq>(
    map: &mut IndexMap<K, IndexSet<T>>,
    key: K,
    member: T,
    placement: Placement,
) -> bool {
    let entry = map.entry(key);
    let current = entry.index();
    let created = matches!(entry, Entry::Vacant(_));
    let placed = place(entry.or_default(), member, placement.index);
    if let (true, Some((index, removal))) = (created, placement.entry) {
        match removal {
            Removal::Shift => move_within(map, current, index),
            Removal::Swap => map.swap_indices(current, index.min(map.len().saturating_sub(1))),
        }
    }
    placed
}

#[cfg(test)]
mod tests;

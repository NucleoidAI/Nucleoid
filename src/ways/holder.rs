use std::collections::HashMap;
use std::mem;
use std::slice;

use indexmap::IndexSet;

use super::Query;
use super::held::functions_in;
use super::region::{Back, Marks, Spot};
use super::slot::{Place, Slot};
use super::text::MAX_SEGMENTS;
use crate::error::Result;
use crate::graph::NodeKey;
use crate::value::{ObjectId, Value};

#[derive(Debug, Clone)]
pub(super) enum Base {
    Local(String),
    Fact(Slot),
}

#[derive(Debug, Clone)]
pub(super) struct Holder {
    pub base: Base,
    pub positions: Vec<usize>,
}

impl Holder {
    #[must_use]
    pub(super) fn key(&self) -> Option<&NodeKey> {
        match &self.base {
            Base::Local(_) => None,
            Base::Fact(slot) => Some(&slot.key),
        }
    }

    #[must_use]
    pub(super) fn is_still(&self, marks: &Marks) -> bool {
        self.key().is_none_or(|key| !marks.has(key))
    }

    #[must_use]
    fn owner(&self) -> Option<&ObjectId> {
        match &self.base {
            Base::Fact(Slot {
                place: Place::Property { owner, .. },
                ..
            }) => Some(owner),
            Base::Fact(_) | Base::Local(_) => None,
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Holders {
    pub places: HashMap<ObjectId, Holder>,
    pub locals: HashMap<ObjectId, Holder>,
    pub names: IndexSet<String>,
    facts: HashMap<NodeKey, bool>,
    has_begun: bool,
}

impl Holders {
    #[must_use]
    pub(super) fn holder_of(&self, object: &ObjectId) -> Option<&Holder> {
        let local = self.locals.get(object);
        local.or_else(|| self.places.get(object))
    }
}

#[must_use]
pub(super) fn objects_in(value: &Value) -> Vec<(ObjectId, Vec<usize>)> {
    let mut found = Vec::new();
    let mut pending = vec![(value, Vec::new())];
    while let Some((part, positions)) = pending.pop() {
        match part {
            Value::Object(id) => found.push((id.clone(), positions)),
            Value::List(items) if positions.len() < MAX_SEGMENTS => {
                for (position, item) in items.iter().enumerate().rev() {
                    if matches!(item, Value::Object(_) | Value::List(_)) {
                        let mut place = positions.clone();
                        place.push(position);
                        pending.push((item, place));
                    }
                }
            }
            _ => {}
        }
    }
    found
}

fn place_in(value: &Value, object: &ObjectId, depth: usize) -> Option<Vec<usize>> {
    match value {
        Value::Object(id) => (id == object).then(Vec::new),
        Value::List(items) if depth < MAX_SEGMENTS => {
            let mut items = items.iter().enumerate();
            items.find_map(|(position, item)| {
                let mut place = place_in(item, object, depth + 1)?;
                place.push(position);
                Some(place)
            })
        }
        _ => None,
    }
}

impl Query<'_> {
    #[must_use]
    pub(super) fn is_plain(&self, id: &ObjectId) -> bool {
        let state = &self.runtime.state;
        let Some(object) = state.object(id) else {
            return false;
        };
        let class = object.class.as_deref().and_then(|name| state.class(name));
        class.is_none() && !state.is_read_only(id)
    }

    pub(super) fn is_held(
        &mut self,
        object: &ObjectId,
        supports: &mut IndexSet<NodeKey>,
    ) -> Result<bool> {
        Ok(!self.is_plain(object) || self.are_held(slice::from_ref(object), supports)?)
    }

    pub(super) fn are_members_held(
        &mut self,
        members: &[Value],
        supports: &mut IndexSet<NodeKey>,
    ) -> Result<bool> {
        for function in members.iter().flat_map(functions_in) {
            if !self.is_defined(&function) {
                return Ok(false);
            }
        }
        let mut plain = Vec::new();
        for (object, _) in members.iter().flat_map(objects_in) {
            if self.newcomers.own(object.as_str()) {
                return Ok(false);
            }
            if self.is_plain(&object) {
                plain.push(object);
            }
        }
        Ok(plain.is_empty() || self.are_held(&plain, supports)?)
    }

    fn are_held(&mut self, objects: &[ObjectId], supports: &mut IndexSet<NodeKey>) -> Result<bool> {
        self.hold_locals()?;
        if !self.find_holders(objects, supports)? {
            return Ok(false);
        }
        if supports.is_empty() {
            return Ok(true);
        }
        for object in objects {
            let chain = self.chain_of(object, |held| self.holders.holder_of(held));
            let keys = chain.into_iter().flatten().filter_map(Holder::key);
            supports.extend(keys.cloned());
        }
        self.record.reads.extend(supports.iter().cloned());
        Ok(true)
    }

    pub(super) fn chain_of<'h>(
        &self,
        object: &ObjectId,
        holder_of: impl Fn(&ObjectId) -> Option<&'h Holder>,
    ) -> Option<Vec<&'h Holder>> {
        let mut chain = vec![holder_of(object)?];
        while let Some(owner) = chain.last().and_then(|holder| holder.owner()) {
            if !self.is_plain(owner) {
                break;
            }
            if chain.len() == MAX_SEGMENTS {
                return None;
            }
            chain.push(holder_of(owner)?);
        }
        Some(chain)
    }

    fn find_holders(&mut self, objects: &[ObjectId], reads: &IndexSet<NodeKey>) -> Result<bool> {
        let mut keys = reads.clone();
        let mut known = 0;
        while !self.are_rooted(objects) {
            if known == keys.len() {
                return Ok(false);
            }
            let found: Vec<NodeKey> = keys.iter().skip(known).cloned().collect();
            known = keys.len();
            for key in found {
                if !self.hold_from(&key)? {
                    let behind = self.behind_spot(Spot::Key(key), Back::ThroughEverything)?;
                    keys.extend(behind.keys.iter().cloned());
                }
            }
        }
        Ok(true)
    }

    fn are_rooted(&self, objects: &[ObjectId]) -> bool {
        let mut objects = objects.iter();
        objects.all(|object| {
            let chain = self.chain_of(object, |held| self.holders.holder_of(held));
            chain.is_some()
        })
    }

    fn hold_from(&mut self, key: &NodeKey) -> Result<bool> {
        if let Some(is_fact) = self.holders.facts.get(key) {
            return Ok(*is_fact);
        }
        self.runtime.spend_step()?;
        let is_fact = self.is_fact(key)?;
        self.holders.facts.insert(key.clone(), is_fact);
        if is_fact {
            let slot = Slot::at(key);
            let found = self.current(&slot).map(objects_in).unwrap_or_default();
            for (object, positions) in found {
                let place = self.chain_of(&object, |held| self.holders.places.get(held));
                if place.is_none() && self.is_plain(&object) {
                    let base = Base::Fact(slot.clone());
                    let holder = Holder { base, positions };
                    self.holders.places.insert(object, holder);
                }
            }
        }
        Ok(is_fact)
    }

    fn is_fact(&mut self, key: &NodeKey) -> Result<bool> {
        if self.own_names.contains(key) || self.runtime.graph.asks_ways(key) {
            return Ok(false);
        }
        let mut owners = key.owners();
        let is_replaced = owners.any(|owner| self.is_ruled(&owner));
        let follows = self.dependencies(key)?.iter().any(|read| read != key);
        Ok(!is_replaced && !follows && self.writers_of(&Slot::at(key))?.is_empty())
    }

    pub(super) fn hold_locals(&mut self) -> Result<()> {
        if mem::replace(&mut self.holders.has_begun, true) {
            return Ok(());
        }
        let scope = self.envs.get(self.inside)?.scope.clone();
        for (name, value) in scope.locals() {
            for (object, positions) in objects_in(value) {
                if self.is_plain(&object) {
                    let base = Base::Local(name.to_owned());
                    let holder = Holder { base, positions };
                    self.holders.locals.entry(object).or_insert(holder);
                    self.holders.names.insert(name.to_owned());
                }
            }
        }
        Ok(())
    }

    pub(super) fn look_for(&mut self, object: &ObjectId) -> Result<()> {
        let mut wanted = object.clone();
        for _ in 0..MAX_SEGMENTS {
            let mut place = self.first_fact(&wanted, self.variables_with(&wanted))?;
            for is_plain in [false, true] {
                if place.is_none() {
                    place = self.first_fact(&wanted, self.properties_with(&wanted, is_plain))?;
                }
            }
            let Some(place) = place else {
                return Ok(());
            };
            let owner = place.owner().filter(|owner| self.is_plain(owner)).cloned();
            self.holders.places.insert(wanted, place);
            match owner {
                Some(owner) => wanted = owner,
                None => return Ok(()),
            }
        }
        Ok(())
    }

    fn first_fact(&mut self, object: &ObjectId, keys: Vec<NodeKey>) -> Result<Option<Holder>> {
        for key in keys {
            if self.is_fact(&key)? {
                let slot = Slot::at(&key);
                let found = self
                    .current(&slot)
                    .and_then(|value| place_in(value, object, 0));
                return Ok(found.map(|positions| Holder {
                    base: Base::Fact(slot),
                    positions: positions.into_iter().rev().collect(),
                }));
            }
        }
        Ok(None)
    }

    fn variables_with(&self, object: &ObjectId) -> Vec<NodeKey> {
        let variables = self.runtime.state.variables();
        let holding = variables.filter(|(_, value)| place_in(value, object, 0).is_some());
        holding.map(|(name, _)| NodeKey::variable(name)).collect()
    }

    fn properties_with(&self, object: &ObjectId, is_plain: bool) -> Vec<NodeKey> {
        let objects = self.runtime.state.objects();
        let owners = objects.filter(|(owner, _)| self.is_plain(owner) == is_plain);
        let properties = owners.flat_map(|(owner, data)| {
            let properties = data.properties.iter();
            let holding = properties.filter(|(_, value)| place_in(value, object, 0).is_some());
            holding.map(|(name, _)| NodeKey::property(owner, name))
        });
        properties.collect()
    }
}

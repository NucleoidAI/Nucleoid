use std::collections::HashMap;
use std::sync::Arc;

use super::Query;
use super::footprint::Footprint;
use super::slot::Slot;
use crate::graph::{NodeKey, ShapeKey};
use crate::lang::ast::Function;
use crate::state::State;
use crate::value::Value;

#[derive(Debug, Default)]
pub(super) struct Held {
    named: Option<Vec<(String, Arc<Function>)>>,
    at: HashMap<NodeKey, Vec<Arc<Function>>>,
}

#[derive(Debug, Default)]
pub(super) struct Picked {
    keys: usize,
    functions: Vec<Arc<Function>>,
}

impl Picked {
    fn include(&mut self, function: &Arc<Function>) -> bool {
        let mut known = self.functions.iter();
        let is_new = !known.any(|known| Arc::ptr_eq(known, function));
        if is_new {
            self.functions.push(function.clone());
        }
        is_new
    }
}

#[must_use]
pub(super) fn functions_in(value: &Value) -> Vec<Arc<Function>> {
    let mut found = Vec::new();
    let mut pending = Vec::new();
    let mut next = Some(value);
    while let Some(part) = next {
        match part {
            Value::Function(function) => found.push(function.clone()),
            Value::List(items) => pending.extend(items.iter().rev()),
            _ => {}
        }
        next = pending.pop();
    }
    found
}

fn named_in(state: &State) -> Vec<(String, Arc<Function>)> {
    let objects = state.objects();
    let properties = objects.flat_map(|(_, object)| &object.properties);
    let held = properties.flat_map(|(name, value)| {
        let functions = functions_in(value).into_iter();
        functions.map(move |function| (name.clone(), function))
    });
    held.collect()
}

impl Query<'_> {
    pub(super) fn held_behind(
        &mut self,
        found: &Footprint,
        picked: &mut Picked,
    ) -> Vec<Arc<Function>> {
        let mut functions = Vec::new();
        for key in found.keys.iter().skip(picked.keys).chain(&found.whole.keys) {
            functions.extend(self.functions_at(key).iter().cloned());
        }
        picked.keys = found.keys.len();
        if found.whole.is_open {
            self.record.shapes.insert(ShapeKey::rules_anywhere());
            functions.extend(self.held_where(|_| true));
        } else {
            let hops = found.hops.iter().map(|hop| &hop.property);
            for name in hops.chain(&found.names) {
                functions.extend(self.held_as(name));
            }
        }
        functions.retain(|function| picked.include(function));
        functions
    }

    pub(super) fn held_as(&mut self, name: &str) -> Vec<Arc<Function>> {
        self.record.shapes.insert(ShapeKey::rules_named(name));
        self.held_where(|property| property == name)
    }

    fn held_where(&mut self, matches: impl Fn(&str) -> bool) -> Vec<Arc<Function>> {
        let state = &self.runtime.state;
        let named = &mut self.contents.held.named;
        let named = named.get_or_insert_with(|| named_in(state)).iter();
        let held = named.filter(|(name, _)| matches(name));
        held.map(|(_, function)| function.clone()).collect()
    }

    pub(super) fn is_defined(&mut self, function: &Arc<Function>) -> bool {
        let Some(name) = &function.name else {
            return true;
        };
        let key = NodeKey::function(name);
        self.note_definition(&key, &key);
        let known = self.runtime.state.function(name);
        known.is_some_and(|known| Arc::ptr_eq(known, function))
    }

    fn functions_at(&mut self, key: &NodeKey) -> &[Arc<Function>] {
        if !self.contents.held.at.contains_key(key) {
            let held = self.current(&Slot::at(key)).map(functions_in);
            let held = held.unwrap_or_default();
            self.contents.held.at.insert(key.clone(), held);
        }
        let held = self.contents.held.at.get(key);
        held.map(Vec::as_slice).unwrap_or_default()
    }
}

use std::collections::HashSet;

use indexmap::IndexSet;

use super::Query;
use super::footprint::Footprint;
use super::observe::Seen;
use super::region::Back;
use crate::error::Result;
use crate::graph::{Callee, NodeKey, Population, ShapeKey, WHOLE_READS, Write, Writes};
use crate::lang::ast::{Expr, Stmt};
use crate::state::{ClassData, State};
use crate::value::Value;

#[derive(Debug, Default, Clone)]
pub(super) struct Effects {
    pub names: IndexSet<NodeKey>,
    pub properties: IndexSet<String>,
    pub anything: bool,
    pub judges: bool,
    repeats: bool,
    pub through: IndexSet<NodeKey>,
    pub mentions: IndexSet<String>,
}

impl Effects {
    #[must_use]
    pub(super) fn of_calls(state: &State, calls: Vec<Callee>) -> Self {
        let mut effects = Effects::default();
        let mut visited = HashSet::new();
        let mut pending = calls;
        while let Some(callee) = pending.pop() {
            if !visited.insert(callee.clone()) {
                effects.repeats |= !matches!(callee, Callee::Passed(_));
                continue;
            }
            let further = match callee {
                Callee::Function(name) => effects.call(state, &name),
                Callee::Passed(name) if names_function(state, &name) => {
                    effects.repeats = true;
                    effects.call(state, &name)
                }
                Callee::Passed(name) => {
                    effects.through.insert(NodeKey::function(&name));
                    Vec::new()
                }
                Callee::Method(name) => effects.call_method(state, &name),
                Callee::Static { receiver, method } => {
                    effects.call_static(state, &receiver, method)
                }
            };
            pending.extend(further);
        }
        effects
    }

    fn call(&mut self, state: &State, name: &str) -> Vec<Callee> {
        if let Some(class) = class_named(state, name) {
            return self.create(state, class);
        }
        let writes = match (state.function(name), state.variable(name)) {
            (Some(function), _) | (None, Some(Value::Function(function))) => {
                Writes::of_function(function)
            }
            _ => Writes::default(),
        };
        self.run(NodeKey::function(name), writes)
    }

    fn call_static(&mut self, state: &State, receiver: &str, method: String) -> Vec<Callee> {
        let names = [NodeKey::variable(receiver), NodeKey::class(receiver)];
        self.through.extend(names);
        match class_named(state, receiver) {
            Some(class) if Population::of_method(&method) == Some(Population::Grows) => {
                self.create(state, class)
            }
            Some(_) => {
                self.anything = true;
                Vec::new()
            }
            None => vec![Callee::Method(method)],
        }
    }

    fn call_method(&mut self, state: &State, name: &str) -> Vec<Callee> {
        let mut calls = Vec::new();
        let mut is_own = false;
        for class in state.classes() {
            if let Some(method) = class.methods.get(name) {
                is_own = true;
                calls.extend(self.run(NodeKey::class(&class.name), Writes::of_function(method)));
            }
        }
        self.anything |= !is_own && Population::of_method(name).is_some();
        calls
    }

    fn create(&mut self, state: &State, class: &ClassData) -> Vec<Callee> {
        self.names.insert(NodeKey::class(&class.name));
        let mut calls = Vec::new();
        for ancestor in state.lineage(Some(class)) {
            let origin = NodeKey::class(&ancestor.name);
            let mut writes = Writes::of_constructor(&ancestor.constructor);
            for declaration in ancestor.declarations.values() {
                let statement = &declaration.statement;
                self.judges |= !matches!(statement, Stmt::Assign { .. });
                let mut declared = Writes::of_statement(statement);
                let is_own = |write: &Write| matches!(write, Write::Own { .. });
                declared.places.retain(|write| !is_own(write));
                writes.absorb(declared);
            }
            calls.extend(self.run(origin, writes));
        }
        calls
    }

    fn run(&mut self, origin: NodeKey, writes: Writes) -> Vec<Callee> {
        self.through.insert(origin);
        self.mentions.extend(writes.mentions);
        self.repeats |= writes.repeats;
        self.absorb(writes.places);
        writes.calls
    }

    fn absorb(&mut self, places: Vec<Write>) {
        let known = self.names.len();
        for write in places {
            match write {
                Write::Name(name) => {
                    let (place, _) = self.names.insert_full(NodeKey::variable(name));
                    self.repeats |= place < known;
                }
                Write::Through { property, .. } => {
                    self.properties.insert(property);
                }
                Write::Own { .. } | Write::Anything => self.anything = true,
            }
        }
    }

    #[must_use]
    pub(super) fn beside(mut self, assigned: &IndexSet<NodeKey>) -> Self {
        for key in assigned {
            if let Some(property) = key.property_name() {
                self.properties.insert(property.to_owned());
            } else {
                self.names.insert(key.clone());
            }
        }
        self
    }

    #[must_use]
    fn assigns(&self, place: &NodeKey) -> bool {
        match place.property_name() {
            Some(property) => self.properties.contains(property),
            None => self.names.contains(place),
        }
    }

    #[must_use]
    pub(super) fn replaces_owner_of(&self, key: &NodeKey) -> bool {
        key.owners().any(|owner| self.assigns(&owner))
    }

    #[must_use]
    pub(super) fn sets(&self, key: &NodeKey) -> bool {
        self.anything || self.assigns(key) || self.replaces_owner_of(key)
    }

    #[must_use]
    pub(super) fn touch(&self, footprint: &Footprint) -> bool {
        self.anything
            || footprint.keys.iter().any(|key| self.sets(key))
            || footprint
                .names
                .iter()
                .chain(footprint.hops.iter().map(|hop| &hop.property))
                .any(|property| self.properties.contains(property))
    }

    #[must_use]
    fn assigns_again(&self) -> bool {
        self.repeats && self.names.iter().any(|name| !name.is_class())
    }

    fn property_names(&self) -> impl Iterator<Item = &str> {
        let any = (!self.properties.is_empty()).then_some(WHOLE_READS);
        let names = self.properties.iter().map(String::as_str);
        names.chain(any.into_iter().flatten())
    }

    #[must_use]
    pub(super) fn is_empty(&self) -> bool {
        self.names.is_empty() && self.properties.is_empty() && !self.anything
    }
}

impl Query<'_> {
    pub(super) fn effects_in(&mut self, expression: &Expr) -> Option<Effects> {
        let Writes {
            places,
            calls,
            repeats,
            ..
        } = Writes::of_expression(expression);
        if places.is_empty() && calls.is_empty() {
            return None;
        }
        let mut effects = Effects::of_calls(&self.runtime.state, calls);
        effects.repeats |= repeats;
        effects.absorb(places);
        self.record.observe_definitions(&effects);
        (!effects.is_empty()).then_some(effects)
    }

    pub(super) fn follow_readers(&mut self, effects: &Effects) {
        let shapes = &mut self.record.shapes;
        shapes.insert(ShapeKey::rules_anywhere());
        shapes.extend(effects.names.iter().map(ShapeKey::readers_of));
        shapes.extend(effects.property_names().map(ShapeKey::readers_named));
        if effects.anything {
            shapes.insert(ShapeKey::readers_anywhere());
        }
    }

    pub(super) fn follow_assigned(&mut self, assigned: &IndexSet<NodeKey>) {
        let newcomers = self.newcomers;
        let state = &self.runtime.state;
        let shapes = &mut self.record.shapes;
        for key in assigned.iter().filter(|key| !newcomers.own(key.as_str())) {
            shapes.extend([ShapeKey::rules_anywhere(), ShapeKey::readers_of(key)]);
            let class = key.as_str().strip_prefix('$');
            let class = class.and_then(|name| state.class(name));
            for ancestor in state.lineage(class) {
                shapes.insert(ShapeKey::rules_of(&NodeKey::class(&ancestor.name)));
            }
        }
    }

    #[must_use]
    pub(super) fn disturbs(&self, effects: &Effects, read: &Footprint) -> bool {
        let mut names = effects.names.iter();
        effects.judges
            || effects.assigns_again()
            || effects.touch(read)
            || names.any(|name| self.names_itself(name.as_str()))
    }

    pub(super) fn changes_its_reads(
        &mut self,
        expression: &Expr,
        read: &Footprint,
        statement: &NodeKey,
    ) -> Result<bool> {
        let Some(effects) = self.effects_in(expression) else {
            return Ok(false);
        };
        let mut own = read.read_back.intersection(&effects.names);
        if own.any(|name| self.is_set_beside(statement, name)) {
            return Ok(true);
        }
        let read = self.follow_back(read.clone(), Back::ThroughEverything)?;
        Ok(self.disturbs(&effects, &read))
    }

    pub(super) fn rests_silently(&mut self, expression: &Expr, seen: &Seen) -> bool {
        if seen.silence.is_empty() {
            return false;
        }
        let effects = self.effects_in(expression).unwrap_or_default();
        let silent = self.movable(&seen.silence.keys);
        seen.silence.shaped || silent.iter().any(|key| !effects.sets(key))
    }

    #[must_use]
    pub(super) fn wakes(&mut self, effects: &Effects) -> bool {
        let graph = &self.runtime.graph;
        let is_read = graph.nodes().any(|node| {
            let mut readers = node.dependents.iter();
            let is_set = !node.dependents.is_empty() && effects.sets(&node.key);
            is_set && readers.any(|reader| !graph.is_observer(reader))
        });
        is_read || self.may_wake(effects)
    }

    fn may_wake(&mut self, effects: &Effects) -> bool {
        let callees = self.callees();
        let (graph, state) = (&self.runtime.graph, &self.runtime.state);
        let names = effects.names.iter().map(NodeKey::as_str);
        let names = names.map(|name| name.trim_start_matches('$'));
        let assigned: Vec<&str> = names.chain(effects.property_names()).collect();
        let is_mentioned = |name: &&str| graph.mentioning(name).next().is_some();
        assigned.iter().any(is_mentioned)
            || callees.into_iter().any(|callee| {
                let mentions = Effects::of_calls(state, vec![callee.clone()]).mentions;
                assigned.iter().any(|name| mentions.contains(*name))
                    && graph.calling(&callee).next().is_some()
            })
    }
}

#[must_use]
pub(super) fn names_function(state: &State, name: &str) -> bool {
    state.has_function(name) || matches!(state.variable(name), Some(Value::Function(_)))
}

fn class_named<'s>(state: &'s State, name: &str) -> Option<&'s ClassData> {
    if state.has_function(name) {
        return None;
    }
    state.class(name).or_else(|| match state.variable(name) {
        Some(Value::Class(class)) => state.class(class),
        _ => None,
    })
}

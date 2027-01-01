use std::sync::Arc;

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::children::is_eager;
use super::effects::{Effects, names_function};
use super::env::Env;
use super::footprint::Footprint;
use super::slot::{Place, Slot};
use crate::error::Result;
use crate::graph::{Callee, GraphNode, NodeKey, ShapeKey, Write, Writes};
use crate::lang::ast::Expr;
use crate::value::ObjectId;

#[derive(Debug, Clone)]
pub(super) struct Writer {
    pub key: NodeKey,
    pub sequence: u64,
    pub instance: Option<ObjectId>,
    pub keys: IndexSet<NodeKey>,
    pub paths: Vec<(Arc<Expr>, String)>,
    pub unknown: IndexSet<String>,
    anything: bool,
}

impl Writer {
    #[must_use]
    pub(super) fn writes_into(&self, places: &Footprint) -> bool {
        let mut keys = self.keys.iter();
        let written = self.paths.iter().map(|(_, property)| property);
        let mut properties = written.chain(&self.unknown);
        self.anything
            || keys.any(|key| places.has_within(key))
            || properties.any(|property| places.has_property(property))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reach {
    Now,
    Later,
}

pub(super) type Calls = Arc<Vec<(Callee, Effects)>>;

pub(super) type Reaching = Arc<[(Id<Writer>, Reach)]>;

impl Query<'_> {
    pub(super) fn assigned_names(&mut self) -> Vec<String> {
        let calls = self.effectful_calls();
        let called = calls.iter().flat_map(|(_, effects)| &effects.names);
        let called = called.filter(|key| !key.is_class());
        let mut names: IndexSet<String> = called.map(ToString::to_string).collect();
        let assigners = self.runtime.graph.assigners();
        names.extend(assigners.assigned_names().map(str::to_owned));
        names.into_iter().collect()
    }

    fn known_effects(&self) -> impl Iterator<Item = &Effects> {
        let calls = self.calls.iter().flat_map(|calls| calls.iter());
        calls.map(|(_, effects)| effects)
    }

    #[must_use]
    pub(super) fn may_be_set(&self, key: &NodeKey) -> bool {
        self.runtime.graph.may_assign(key) || self.known_effects().any(|effects| effects.sets(key))
    }

    #[must_use]
    pub(super) fn may_shrink(&self) -> bool {
        self.runtime.graph.may_assign_anything()
            || self.known_effects().any(|effects| effects.anything)
    }

    pub(super) fn callees(&mut self) -> Vec<Callee> {
        let state = &self.runtime.state;
        let assigners = self.runtime.graph.assigners();
        let handed = assigners
            .handed()
            .filter(|name| names_function(state, name));
        let handed = handed.map(|name| Callee::Passed(name.to_owned()));
        assigners.callees().cloned().chain(handed).collect()
    }

    pub(super) fn effectful_calls(&mut self) -> Calls {
        if let Some(calls) = &self.calls {
            return calls.clone();
        }
        let mut calls = Vec::new();
        for callee in self.callees() {
            let effects = Effects::of_calls(&self.runtime.state, vec![callee.clone()]);
            if !effects.is_empty() {
                calls.push((callee, effects));
            }
        }
        let calls = Arc::new(calls);
        self.calls = Some(calls.clone());
        let classes = self.runtime.state.classes();
        let names = classes.map(|class| NodeKey::variable(class.name.as_str()));
        self.replaceable = names.filter(|name| self.may_be_set(name)).collect();
        calls
    }

    fn statements_with(&mut self, reaches: impl Fn(&Effects) -> bool) -> IndexSet<NodeKey> {
        let calls = self.effectful_calls();
        let assigners = self.runtime.graph.assigners();
        let mut found: IndexSet<NodeKey> = assigners.anywhere().cloned().collect();
        for (callee, effects) in calls.iter().filter(|(_, effects)| reaches(effects)) {
            found.extend(assigners.calling(callee).cloned());
            self.record.observe_definitions(effects);
        }
        found
    }

    pub(super) fn is_set_beside(&mut self, statement: &NodeKey, name: &NodeKey) -> bool {
        self.record.shapes.insert(ShapeKey::rules_of(name));
        let calls = self.effectful_calls();
        let assigners = self.runtime.graph.assigners();
        let mut is_set = assigners.assigning(name).any(|setter| setter != statement);
        for (callee, effects) in calls.iter() {
            if effects.names.contains(name) {
                is_set |= assigners.calling(callee).any(|setter| setter != statement);
                self.record.observe_definitions(effects);
            }
        }
        is_set
    }

    pub(super) fn writer(&mut self, key: &NodeKey) -> Option<Id<Writer>> {
        if let Some(writer) = self.written.get(key) {
            return *writer;
        }
        let node = self.runtime.graph.retrieve(key);
        let writer = node.and_then(|node| self.writer_of(node));
        let writer = writer.map(|writer| self.writers.add(writer));
        self.written.insert(key.clone(), writer);
        writer
    }

    fn writer_of(&self, node: &GraphNode) -> Option<Writer> {
        let found = Writes::of_node(node);
        let effects = Effects::of_calls(&self.runtime.state, found.calls);
        let mut writer = Writer {
            key: node.key.clone(),
            sequence: node.last_turn(),
            instance: node.instance.clone(),
            keys: effects.names,
            paths: Vec::new(),
            unknown: effects.properties,
            anything: effects.anything,
        };
        for write in found.places {
            match write {
                Write::Name(name) => {
                    writer.keys.insert(NodeKey::variable(name));
                }
                Write::Own { class, property } => match &node.instance {
                    Some(owner) => {
                        let runtime = &self.runtime;
                        if !runtime.property_rule_is_overridden(&class, owner, &property) {
                            writer.keys.insert(NodeKey::property(owner, &property));
                        }
                    }
                    None => writer.anything = true,
                },
                Write::Through { receiver, property } => match &*receiver {
                    Expr::Identifier(name) if self.is_called(name) => {
                        let key = NodeKey::property(&ObjectId::named(name), &property);
                        writer.keys.insert(key);
                    }
                    _ => writer.paths.push((receiver, property)),
                },
                Write::Anything => writer.anything = true,
            }
        }
        let writes_nothing = writer.keys.is_empty()
            && writer.paths.is_empty()
            && writer.unknown.is_empty()
            && !writer.anything;
        (!writes_nothing).then_some(writer)
    }

    pub(super) fn may_reach(&self, writes: Writes, slot: &Slot) -> bool {
        let effects = Effects::of_calls(&self.runtime.state, writes.calls);
        let places: Vec<NodeKey> = slot.places().collect();
        effects.sets(&slot.key)
            || writes.places.iter().any(|write| match write {
                Write::Name(name) => places.iter().any(|place| place.as_str() == name),
                Write::Own { property, .. } | Write::Through { property, .. } => {
                    let mut names = places.iter().map(NodeKey::property_name);
                    names.any(|name| name == Some(property))
                }
                Write::Anything => true,
            })
    }

    pub(super) fn writers_through(&mut self, property: &str) -> Vec<Id<Writer>> {
        let mut found = self.statements_with(|effects| effects.properties.contains(property));
        found.extend(self.runtime.graph.assigners().reaching(property).cloned());
        found.iter().filter_map(|key| self.writer(key)).collect()
    }

    pub(super) fn writers_of(&mut self, slot: &Slot) -> Result<Reaching> {
        if let Some(writers) = self.writers_of.get(&slot.key) {
            return Ok(writers.clone());
        }
        let mut found = self.statements_with(|effects| effects.sets(&slot.key));
        let assigners = self.runtime.graph.assigners();
        for place in slot.places() {
            self.record.shapes.insert(ShapeKey::rules_of(&place));
            found.extend(assigners.assigning(&place).cloned());
            if let Some(property) = place.property_name() {
                found.extend(assigners.reaching(property).cloned());
            }
        }
        let mut ordered = Vec::with_capacity(found.len());
        for key in found {
            let Some(writer) = self.writer(&key) else {
                continue;
            };
            if let Some(reach) = self.reach_of(writer, slot)? {
                ordered.push((self.writers.get(writer)?.sequence, writer, reach));
            }
        }
        ordered.sort_by_key(|(sequence, _, _)| *sequence);
        let writers: Reaching = ordered
            .into_iter()
            .map(|(_, writer, reach)| (writer, reach))
            .collect();
        self.writers_of.insert(slot.key.clone(), writers.clone());
        Ok(writers)
    }

    fn reach_of(&mut self, writer: Id<Writer>, slot: &Slot) -> Result<Option<Reach>> {
        let mut found = self.reach_at(writer, slot)?;
        for owner in slot.key.owners() {
            if found == Some(Reach::Now) {
                break;
            }
            found = self.reach_at(writer, &Slot::at(&owner))?.or(found);
        }
        Ok(found)
    }

    fn reach_at(&mut self, writer: Id<Writer>, slot: &Slot) -> Result<Option<Reach>> {
        let known = self.writers.get(writer)?;
        if known.anything || known.keys.contains(&slot.key) {
            return Ok(Some(Reach::Now));
        }
        let Place::Property { owner, name } = &slot.place else {
            return Ok(None);
        };
        if known.unknown.contains(name) {
            return Ok(Some(Reach::Now));
        }
        let known = known.clone();
        let mut found = None;
        for (receiver, property) in &known.paths {
            if property != name {
                continue;
            }
            let (reached, _) = self.receiver_of(&known, receiver)?;
            if reached.is_none_or(|reached| reached == *owner) {
                return Ok(Some(Reach::Now));
            }
            found = Some(Reach::Later);
        }
        Ok(found)
    }

    pub(super) fn receiver_of(
        &mut self,
        writer: &Writer,
        receiver: &Expr,
    ) -> Result<(Option<ObjectId>, IndexSet<NodeKey>)> {
        let env = self.rule_env(&writer.key, writer.instance.as_ref());
        let seen = self.observing(env, |runtime, scope| runtime.evaluate(receiver, scope))?;
        let reads = self.movable(&seen.reads);
        let rests_on_contents =
            !is_eager(receiver) && self.footprint_of(receiver, env)?.whole.has_untracked;
        let reached = seen.object().filter(|_| !rests_on_contents);
        Ok((reached.cloned(), reads))
    }

    pub(super) fn rule_env(&mut self, statement: &NodeKey, instance: Option<&ObjectId>) -> Id<Env> {
        if let Some(env) = self.rule_envs.get(statement) {
            return *env;
        }
        let env = Env::of_rule(statement.clone(), instance.cloned());
        let env = self.envs.add(env);
        self.rule_envs.insert(statement.clone(), env);
        env
    }

    pub(super) fn is_ruled(&mut self, key: &NodeKey) -> bool {
        self.runtime.graph.asks_ways(key) || !self.filed_dependencies(key).is_empty()
    }

    pub(super) fn dependencies(&mut self, key: &NodeKey) -> Result<Arc<IndexSet<NodeKey>>> {
        if !self.runtime.graph.asks_ways(key) {
            return Ok(self.filed_dependencies(key));
        }
        if let Some(dependencies) = self.dependencies.get(key) {
            return Ok(dependencies.clone());
        }
        let ground = self.ground_of(key)?;
        let dependencies = Arc::new(self.movable(&ground.keys));
        self.dependencies.insert(key.clone(), dependencies.clone());
        Ok(dependencies)
    }

    pub(super) fn filed_dependencies(&mut self, key: &NodeKey) -> Arc<IndexSet<NodeKey>> {
        if let Some(dependencies) = self.dependencies.get(key) {
            return dependencies.clone();
        }
        let graph = &self.runtime.graph;
        let node = graph.retrieve(key);
        let read = node.into_iter().flat_map(|node| &node.dependencies);
        let definitions = read.filter(|name| self.names_definition(name));
        let shapes: Vec<ShapeKey> = definitions.map(ShapeKey::rules_of).collect();
        let dependencies = node.map(|node| self.movable(&node.dependencies));
        let mut dependencies = dependencies.unwrap_or_default();
        let grounds = graph.shape_dependencies(key).filter_map(ShapeKey::ground);
        dependencies.extend(grounds);
        let dependencies = Arc::new(dependencies);
        self.record.shapes.extend(shapes);
        self.dependencies.insert(key.clone(), dependencies.clone());
        dependencies
    }
}

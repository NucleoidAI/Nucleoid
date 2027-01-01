use indexmap::IndexSet;

use super::effects::Effects;
use super::held::functions_in;
use crate::error::Result;
use crate::graph::{Callee, GraphNode, NodeKey, NodeKind, Ruled, ShapeKey, Targets, Writes};
use crate::history::HistoryKey;
use crate::lang::ast::Stmt;
use crate::runtime::Runtime;
use crate::splice::Splice;
use crate::stack::Fact;
use crate::value::{ObjectData, ObjectId, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartedBy {
    Nothing,
    Facts,
    Shapes,
    Question,
}

type Filed<'n> = (&'n GraphNode, StartedBy);

#[must_use]
fn is_definition(node: &GraphNode) -> bool {
    matches!(node.kind, NodeKind::Class | NodeKind::Function)
}

fn functions_among<'v>(values: impl IntoIterator<Item = &'v Value>) -> Value {
    let functions = values.into_iter().flat_map(functions_in);
    Value::List(functions.map(Value::Function).collect())
}

impl Runtime {
    #[must_use]
    pub(crate) fn started_by(&self, statement: &NodeKey) -> StartedBy {
        if !self.graph.has_assigners() {
            return StartedBy::Nothing;
        }
        if self.answers(statement) {
            return StartedBy::Question;
        }
        let Some(node) = self.graph.retrieve(statement) else {
            return StartedBy::Nothing;
        };
        let mut shapes = self.graph.shape_dependencies(statement);
        if is_definition(node) || shapes.next().is_some() {
            StartedBy::Shapes
        } else if node.dependencies.is_empty() {
            StartedBy::Nothing
        } else {
            StartedBy::Facts
        }
    }

    #[must_use]
    pub(crate) fn is_newborn(&self, key: &NodeKey) -> bool {
        let id = ObjectId::named(key.as_str());
        let node = self.graph.retrieve(key);
        !id.is_anonymous()
            && self.state.object(&id).is_some()
            && node.is_some_and(|node| node.kind == NodeKind::Object)
    }

    pub(crate) fn queue_replaced(&mut self, slot: Fact<'_>, key: &HistoryKey, after: &Value) {
        if !self.graph.has_assigners() {
            return;
        }
        let before = self.state.slot(key).map(|before| match before {
            Value::Object(_) => before.clone(),
            other => functions_among([other]),
        });
        self.queue_holding(slot, before.as_ref(), Some(after));
    }

    pub(crate) fn queue_spliced(&mut self, key: &HistoryKey, splice: &Splice<Value>) {
        if !self.graph.has_assigners() {
            return;
        }
        let functions = functions_among(splice.changed_in(self.state.list(key)));
        let slot = match key {
            HistoryKey::Variable(name) => Fact::Variable(name),
            HistoryKey::Property(object, property) => Fact::Property(object, property),
        };
        self.queue_held(slot, &functions);
    }

    pub(crate) fn queue_holding(
        &mut self,
        slot: Fact<'_>,
        before: Option<&Value>,
        after: Option<&Value>,
    ) {
        if !self.graph.has_assigners() {
            return;
        }
        for held in [before, after].into_iter().flatten() {
            self.queue_held(slot, held);
        }
        self.queue_naming(slot, before, after);
    }

    fn queue_held(&mut self, slot: Fact<'_>, value: &Value) {
        let functions = functions_in(value);
        if functions.is_empty() {
            return;
        }
        let key = slot.node();
        let filed = Fact::Unvalued(&key);
        let named = key.property_name().map(ShapeKey::rules_named);
        let shapes = [ShapeKey::rules_of(&key), ShapeKey::rules_anywhere()];
        for shape in shapes.into_iter().chain(named) {
            self.queue_shape_change(&shape, filed);
        }
        for function in functions {
            self.queue_assigned(Targets::of_writes(Writes::of_function(&function)), filed);
        }
    }

    pub(crate) fn queue_contents(&mut self, object: &ObjectId, data: &ObjectData) {
        if self.graph.has_assigners() {
            for (property, value) in &data.properties {
                self.queue_held(Fact::Property(object, property), value);
            }
        }
    }

    fn queue_naming(&mut self, slot: Fact<'_>, before: Option<&Value>, after: Option<&Value>) {
        let is_object = |value: Option<&Value>| matches!(value, Some(Value::Object(_)));
        if !(is_object(before) || is_object(after)) {
            return;
        }
        let key = slot.node();
        let is_own = |value: Option<&Value>| matches!(value, Some(Value::Object(id)) if id.as_str() == key.as_str());
        let is_expected = before.is_none() && self.is_newborn(&key);
        if is_own(before) != is_own(after) && !is_expected {
            self.queue_shape_change(&ShapeKey::rules_of(&key), Fact::Unvalued(&key));
        }
    }

    pub(crate) fn moving_places(
        &mut self,
        leaving: &[ObjectId],
        operation: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        let first = self.first_place(leaving);
        operation(self)?;
        let Some((name, position)) = first else {
            return Ok(());
        };
        let placed = self.graph.placed();
        let members = self.state.class(&name).into_iter();
        let moved: Vec<ObjectId> = members
            .flat_map(|class| class.instances.iter().skip(position))
            .filter(|object| placed.contains(*object))
            .cloned()
            .collect();
        for object in moved {
            let place = ShapeKey::place_of(&object);
            self.queue_shape_change(&place, Fact::Instance(object.as_str()));
        }
        self.drain_pending()
    }

    fn first_place(&self, leaving: &[ObjectId]) -> Option<(String, usize)> {
        if self.graph.placed().is_empty() {
            return None;
        }
        let first = leaving.first()?;
        let class = self.state.object(first)?.class.clone()?;
        let mut members = self.state.class(&class)?.instances.iter();
        let position = members.position(|member| member == first)?;
        Some((class, position))
    }

    pub(crate) fn queue_changed_rules(
        &mut self,
        before: Option<Filed<'_>>,
        key: &NodeKey,
        filed: Fact<'_>,
    ) {
        if self.graph.has_assigners() && !self.stays_a_fact(before, key) {
            self.queue_rules(before, key, filed);
        }
    }

    fn stays_a_fact(&self, before: Option<Filed<'_>>, key: &NodeKey) -> bool {
        let after = self.graph.retrieve(key).zip(Some(self.started_by(key)));
        let mut statements = [before, after].into_iter();
        statements.all(|filed| {
            filed.is_some_and(|(node, started_by)| {
                matches!(node.kind, NodeKind::Variable | NodeKind::Property)
                    && node.dependencies.is_empty()
                    && started_by != StartedBy::Question
            })
        })
    }

    pub(crate) fn queue_rules(
        &mut self,
        before: Option<Filed<'_>>,
        key: &NodeKey,
        filed: Fact<'_>,
    ) {
        if !self.graph.has_assigners() {
            return;
        }
        let after = self.graph.retrieve(key);
        let mut targets = before
            .map(|(node, _)| Targets::of(node))
            .unwrap_or_default();
        if let Some(after) = after {
            targets.absorb(Targets::of(after));
            targets.callees.extend(self.declared_callees(after));
        }
        let after = after.map(|node| (node, self.started_by(key)));
        let mut statements = before.into_iter().chain(after);
        if statements
            .any(|(node, started_by)| started_by == StartedBy::Question || is_definition(node))
        {
            targets.keys.insert(key.clone());
        }
        let mut shapes = self.shapes_starting(before.into_iter().chain(after));
        if self.graph.asks_ways(key) {
            shapes.insert(ShapeKey::first_query());
        }
        for shape in shapes {
            self.queue_shape_change(&shape, filed);
        }
        self.queue_assigned(targets, filed);
    }

    fn shapes_starting<'n>(
        &self,
        statements: impl Iterator<Item = Filed<'n>>,
    ) -> IndexSet<ShapeKey> {
        let mut shapes = IndexSet::new();
        let anywhere = ShapeKey::rules_anywhere();
        if self.graph.shape_dependents(&anywhere).next().is_none() {
            return shapes;
        }
        for (node, started_by) in statements {
            match started_by {
                StartedBy::Nothing | StartedBy::Question => continue,
                StartedBy::Shapes => {
                    shapes.insert(anywhere.clone());
                }
                StartedBy::Facts => {}
            }
            shapes.insert(ShapeKey::readers_anywhere());
            for read in &node.dependencies {
                shapes.insert(ShapeKey::readers_of(read));
                shapes.extend(read.property_name().map(ShapeKey::readers_named));
            }
        }
        shapes
    }

    pub(crate) fn queue_class_rules<'s>(
        &mut self,
        class: &str,
        statements: impl IntoIterator<Item = &'s Stmt>,
    ) -> Result<()> {
        if !self.graph.has_assigners() {
            return Ok(());
        }
        let class = NodeKey::class(class);
        self.queue_shape_change(&ShapeKey::rules_of(&class), Fact::Unvalued(&class));
        for statement in statements {
            self.queue_assigned(Targets::of_statement(statement), Fact::Unvalued(&class));
        }
        self.drain_pending()
    }

    fn first_mentions(&self, targets: &Targets) -> IndexSet<String> {
        let anywhere = ShapeKey::rules_anywhere();
        if self.graph.shape_dependents(&anywhere).next().is_none() {
            return IndexSet::new();
        }
        let names = targets.mentions.iter();
        let first = names.filter(|name| self.graph.mentioning(name).nth(1).is_none());
        let mut mentions: IndexSet<String> = first.cloned().collect();
        for callee in &targets.callees {
            if self.graph.calling(callee).nth(1).is_none() {
                mentions.extend(Effects::of_calls(&self.state, vec![callee.clone()]).mentions);
            }
        }
        mentions
    }

    fn queue_assigned(&mut self, targets: Targets, filed: Fact<'_>) {
        let mentions = self.first_mentions(&targets);
        let effects = Effects::of_calls(&self.state, targets.callees.into_iter().collect());
        let mut keys = targets.keys;
        keys.extend(effects.names);
        let mut names: IndexSet<String> = targets.properties;
        names.extend(effects.properties);

        let mut shapes: IndexSet<ShapeKey> = IndexSet::new();
        for name in mentions {
            let places = [NodeKey::variable(name.as_str()), NodeKey::class(&name)];
            shapes.extend(places.iter().map(ShapeKey::readers_of));
            shapes.insert(ShapeKey::readers_named(&name));
        }
        for assigned in keys {
            if let Some(property) = assigned.property_name() {
                shapes.insert(ShapeKey::rules_named(property));
            }
            shapes.insert(ShapeKey::rules_of(&assigned));
        }
        shapes.extend(names.iter().map(|name| ShapeKey::rules_named(name)));
        let is_anything = targets.anything || effects.anything;
        if is_anything || !names.is_empty() {
            let observed = self.graph.observed_rules();
            shapes.extend(
                observed
                    .filter(|shape| match shape.ruled() {
                        Some(Ruled::Slot(slot)) => {
                            let property = slot.rsplit_once('.').map(|(_, name)| name);
                            is_anything || property.is_some_and(|name| names.contains(name))
                        }
                        Some(Ruled::Property(_)) => is_anything,
                        None => false,
                    })
                    .cloned(),
            );
        }
        for shape in shapes {
            self.queue_shape_change(&shape, filed);
        }
    }

    fn declared_callees(&self, node: &GraphNode) -> Vec<Callee> {
        let name = node.key.as_str();
        match node.kind {
            NodeKind::Function => vec![Callee::Function(name.to_owned())],
            NodeKind::Class => {
                let name = name.trim_start_matches('$');
                let class = self.state.class(name);
                let methods = class.into_iter().flat_map(|class| class.methods.keys());
                methods
                    .map(|method| Callee::Method(method.clone()))
                    .chain([Callee::Function(name.to_owned())])
                    .collect()
            }
            NodeKind::Pending
            | NodeKind::Variable
            | NodeKind::Property
            | NodeKind::Object
            | NodeKind::If
            | NodeKind::Block
            | NodeKind::When => Vec::new(),
        }
    }
}

use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};

use indexmap::IndexSet;

use super::writes::{Callee, Write, Writes};
use super::{GraphNode, NodeKey, NodeKind};
use crate::lang::ast::{Expr, Stmt};
use crate::nuc::Nuc;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Assigners {
    by_key: BTreeMap<NodeKey, BTreeSet<NodeKey>>,
    by_property: BTreeMap<String, BTreeSet<NodeKey>>,
    by_callee: BTreeMap<Callee, BTreeSet<NodeKey>>,
    by_mention: BTreeMap<String, BTreeSet<NodeKey>>,
    named: BTreeMap<String, BTreeSet<(NodeKey, NodeKey)>>,
    holders: BTreeSet<String>,
    handed: BTreeSet<String>,
    anything: BTreeSet<NodeKey>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Targets {
    pub(crate) keys: IndexSet<NodeKey>,
    pub(crate) properties: IndexSet<String>,
    pub(crate) callees: IndexSet<Callee>,
    pub(crate) mentions: IndexSet<String>,
    pub(crate) anything: bool,
}

impl Targets {
    pub(crate) fn absorb(&mut self, other: Targets) {
        self.keys.extend(other.keys);
        self.properties.extend(other.properties);
        self.callees.extend(other.callees);
        self.mentions.extend(other.mentions);
        self.anything |= other.anything;
    }

    #[must_use]
    pub(crate) fn of_statement(statement: &Stmt) -> Self {
        Targets::of_writes(Writes::of_statement(statement))
    }

    #[must_use]
    pub(crate) fn of_writes(writes: Writes) -> Self {
        let mut targets = Targets::default();
        for write in writes.places {
            match write {
                Write::Name(name) => {
                    targets.keys.insert(NodeKey::variable(name));
                }
                Write::Through { property, .. } => {
                    targets.properties.insert(property);
                }
                Write::Own { .. } => {}
                Write::Anything => targets.anything = true,
            }
        }
        targets.callees.extend(writes.calls);
        targets.mentions.extend(writes.mentions);
        targets
    }

    #[must_use]
    pub(crate) fn of(node: &GraphNode) -> Self {
        let mut targets = Targets::default();
        let is_own = matches!(node.kind, NodeKind::Variable | NodeKind::Property);
        if is_own && !node.dependencies.is_empty() {
            targets.keys.insert(node.key.clone());
        }
        let writes = Writes::of_node(node);
        for write in writes.places {
            match write {
                Write::Name(name) => {
                    targets.keys.insert(NodeKey::variable(name));
                }
                Write::Own { property, .. } => match &node.instance {
                    Some(owner) => {
                        targets.keys.insert(NodeKey::property(owner, &property));
                    }
                    None => targets.anything = true,
                },
                Write::Through { property, .. } => {
                    targets.properties.insert(property);
                }
                Write::Anything => targets.anything = true,
            }
        }
        targets.callees.extend(writes.calls);
        targets.mentions.extend(writes.mentions);
        targets
    }
}

impl Assigners {
    #[must_use]
    pub(super) fn of<'n>(nodes: impl IntoIterator<Item = &'n GraphNode>) -> Self {
        let mut assigners = Assigners::default();
        for node in nodes {
            assigners.note(node);
        }
        assigners
    }

    pub(super) fn note(&mut self, node: &GraphNode) {
        let targets = Targets::of(node);
        let statement = &node.key;
        for key in targets.keys {
            if let Some(property) = key.property_name() {
                let pair = (key.clone(), statement.clone());
                add(&mut self.named, property.to_owned(), pair);
            }
            if key != *statement {
                add(&mut self.by_key, key, statement.clone());
            }
        }
        for property in targets.properties {
            add(&mut self.by_property, property, statement.clone());
        }
        for callee in targets.callees {
            add(&mut self.by_callee, callee.clone(), statement.clone());
            self.pair(&callee);
        }
        for name in targets.mentions {
            add(&mut self.by_mention, name, statement.clone());
        }
        if may_hold_function(node) {
            self.holders.insert(statement.to_string());
            self.pair(&Callee::Passed(statement.to_string()));
        }
        if targets.anything {
            self.anything.insert(statement.clone());
        }
    }

    pub(super) fn forget(&mut self, node: &GraphNode) {
        let targets = Targets::of(node);
        let statement = &node.key;
        for key in &targets.keys {
            if let Some(property) = key.property_name() {
                let pair = (key.clone(), statement.clone());
                discard(&mut self.named, property, &pair);
            }
            discard(&mut self.by_key, key, statement);
        }
        for property in &targets.properties {
            discard(&mut self.by_property, property, statement);
        }
        for callee in &targets.callees {
            discard(&mut self.by_callee, callee, statement);
            self.pair(callee);
        }
        for name in &targets.mentions {
            discard(&mut self.by_mention, name, statement);
        }
        if self.holders.remove(statement.as_str()) {
            self.pair(&Callee::Passed(statement.to_string()));
        }
        self.anything.remove(statement);
    }

    fn pair(&mut self, callee: &Callee) {
        let Callee::Passed(name) = callee else {
            return;
        };
        if self.holders.contains(name) && self.by_callee.contains_key(callee) {
            self.handed.insert(name.clone());
        } else {
            self.handed.remove(name);
        }
    }

    pub(crate) fn assigned_names(&self) -> impl Iterator<Item = &str> {
        self.by_key
            .keys()
            .filter(|key| key.property_name().is_none())
            .map(NodeKey::as_str)
    }

    pub(crate) fn callees(&self) -> impl Iterator<Item = &Callee> {
        let callees = self.by_callee.keys();
        callees.take_while(|callee| !matches!(callee, Callee::Passed(_)))
    }

    pub(crate) fn handed(&self) -> impl Iterator<Item = &str> {
        self.handed.iter().map(String::as_str)
    }

    pub(crate) fn calling(&self, callee: &Callee) -> impl Iterator<Item = &NodeKey> {
        self.by_callee.get(callee).into_iter().flatten()
    }

    pub(crate) fn mentioning(&self, name: &str) -> impl Iterator<Item = &NodeKey> {
        self.by_mention.get(name).into_iter().flatten()
    }

    pub(crate) fn assigning(&self, key: &NodeKey) -> impl Iterator<Item = &NodeKey> {
        self.by_key.get(key).into_iter().flatten()
    }

    pub(crate) fn reaching(&self, property: &str) -> impl Iterator<Item = &NodeKey> {
        self.by_property.get(property).into_iter().flatten()
    }

    pub(crate) fn ruled(&self, property: &str) -> impl Iterator<Item = &NodeKey> {
        let pairs = self.named.get(property).into_iter().flatten();
        pairs.map(|(key, _)| key)
    }

    pub(crate) fn anywhere(&self) -> impl Iterator<Item = &NodeKey> {
        self.anything.iter()
    }
}

impl Writes {
    #[must_use]
    pub(crate) fn of_node(node: &GraphNode) -> Self {
        match &node.node {
            Some(Nuc::If(standing)) => {
                let mut writes = Writes::of_statements(&standing.consequent);
                if let Some(alternate) = &standing.alternate {
                    writes.absorb(Writes::of_statement(alternate));
                }
                writes.absorb(Writes::of_expression(&standing.condition));
                writes
            }
            Some(Nuc::Block(block)) => Writes::of_statements(&block.statements),
            Some(Nuc::When(event)) => {
                let mut writes = Writes::of_statements(&event.body);
                writes.absorb(Writes::of_expression(&event.prepared));
                writes
            }
            Some(Nuc::Variable(variable)) if !node.dependencies.is_empty() => {
                Writes::of_expression(&variable.value)
            }
            Some(Nuc::Property(property)) if !node.dependencies.is_empty() => {
                Writes::of_expression(&property.value)
            }
            _ => Writes::default(),
        }
    }
}

#[must_use]
fn may_hold_function(node: &GraphNode) -> bool {
    match &node.node {
        Some(Nuc::Variable(variable)) => matches!(
            variable.value,
            Expr::Function(_)
                | Expr::Identifier(_)
                | Expr::Member { .. }
                | Expr::Index { .. }
                | Expr::Version { .. }
                | Expr::Call { .. }
                | Expr::Logical { .. }
                | Expr::Conditional { .. }
        ),
        _ => node.kind == NodeKind::Function,
    }
}

fn add<K: Ord, V: Ord>(map: &mut BTreeMap<K, BTreeSet<V>>, key: K, value: V) {
    map.entry(key).or_default().insert(value);
}

fn discard<K, V, Q>(map: &mut BTreeMap<K, BTreeSet<V>>, key: &Q, value: &V)
where
    K: Ord + Borrow<Q>,
    V: Ord,
    Q: Ord + ?Sized,
{
    if let Some(statements) = map.get_mut(key) {
        statements.remove(value);
        if statements.is_empty() {
            map.remove(key);
        }
    }
}

#[cfg(test)]
mod tests;

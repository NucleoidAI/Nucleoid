use std::collections::HashSet;
use std::mem;
use std::slice;
use std::sync::Arc;

use indexmap::IndexSet;

use super::Query;
use super::answers::asks;
use super::arena::Id;
use super::effects::names_function;
use super::env::Env;
use super::held::functions_in;
use super::whole::{Extent, Whole, Wholes};
use crate::error::Result;
use crate::expression::visit_children;
use crate::graph::NodeKey;
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::{Expr, ForClause, Function, Quantifier, Stmt};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Hop {
    pub receiver: IndexSet<NodeKey>,
    pub property: String,
}

#[derive(Debug, Default, Clone)]
pub(super) struct Footprint {
    pub keys: IndexSet<NodeKey>,
    pub hops: Vec<Hop>,
    pub names: IndexSet<String>,
    pub read_back: IndexSet<NodeKey>,
    pub whole: Whole,
    pub is_quiet: bool,
}

impl Footprint {
    #[must_use]
    pub(super) fn at(key: NodeKey) -> Self {
        Footprint::of(IndexSet::from([key]))
    }

    #[must_use]
    pub(super) fn of(keys: IndexSet<NodeKey>) -> Self {
        Footprint {
            keys,
            ..Footprint::default()
        }
    }

    #[must_use]
    pub(super) fn has(&self, key: &NodeKey) -> bool {
        self.keys.contains(key)
            || key
                .property_name()
                .is_some_and(|property| self.names.contains(property))
    }

    #[must_use]
    pub(super) fn has_within(&self, key: &NodeKey) -> bool {
        let mut keys = self.keys.iter();
        self.has(key) || keys.any(|place| place.owners().any(|owner| owner == *key))
    }

    #[must_use]
    pub(super) fn has_property(&self, property: &str) -> bool {
        let mut keys = self.keys.iter();
        self.names.contains(property) || keys.any(|key| key.property_name() == Some(property))
    }

    #[must_use]
    fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.hops.is_empty() && self.names.is_empty()
    }

    pub(super) fn absorb(&mut self, other: &Footprint) {
        self.keys.extend(other.keys.iter().cloned());
        self.names.extend(other.names.iter().cloned());
        self.read_back.extend(other.read_back.iter().cloned());
        self.whole.absorb(&other.whole);
        for hop in &other.hops {
            if !self.hops.contains(hop) {
                self.hops.push(hop.clone());
            }
        }
        self.is_quiet |= other.is_quiet;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Receiver {
    Outside,
    Unknown,
    New,
}

#[derive(Debug)]
pub(super) struct Frame {
    pub env: Id<Env>,
    pub binders: Vec<String>,
    pub receiver: Receiver,
    pub is_called: bool,
}

#[derive(Debug)]
pub(super) struct Walk {
    pub frame: Frame,
    pub instance: Receiver,
    pub functions: HashSet<(String, bool)>,
    pub values: Vec<(Arc<Function>, bool)>,
    pub assigned: Vec<String>,
    pub leans_on: usize,
    pub is_silent: bool,
    pub is_interrupted: bool,
    pub wholes: Wholes,
    pub found: Footprint,
}

impl Walk {
    fn new(env: Id<Env>) -> Self {
        Walk {
            frame: Frame {
                env,
                binders: Vec::new(),
                receiver: Receiver::Outside,
                is_called: false,
            },
            instance: Receiver::Outside,
            functions: HashSet::new(),
            values: Vec::new(),
            assigned: Vec::new(),
            leans_on: usize::MAX,
            is_silent: false,
            is_interrupted: false,
            wholes: Wholes::default(),
            found: Footprint::default(),
        }
    }

    #[must_use]
    pub(super) fn binds(&self, name: &str) -> bool {
        self.frame.binders.iter().any(|binder| binder == name)
    }

    #[must_use]
    pub(super) fn has_assigned(&mut self, name: &str) -> bool {
        let place = self.assigned.iter().rposition(|assigned| assigned == name);
        let Some(place) = place else {
            return false;
        };
        self.leans_on = place.min(self.leans_on);
        self.found.read_back.insert(NodeKey::variable(name));
        true
    }

    #[must_use]
    fn receiver_of(&self, expression: &Expr) -> Receiver {
        match self.frame.receiver {
            Receiver::Outside => self.instance,
            Receiver::Unknown if matches!(expression, Expr::ClassRef(_)) => self.instance,
            known => known,
        }
    }

    pub(super) fn is_own(&self, object: &Expr) -> bool {
        matches!(object, Expr::This | Expr::ClassRef(_))
            && self.receiver_of(object) == Receiver::New
    }

    #[must_use]
    pub(super) fn is_unknown(&mut self, expression: &Expr) -> bool {
        match expression {
            Expr::Identifier(name) => self.binds(name) || self.has_assigned(name),
            Expr::This | Expr::ClassRef(_) => self.receiver_of(expression) != Receiver::Outside,
            _ => {
                let mut found = false;
                visit_children(expression, &mut |child| {
                    found = found || self.is_unknown(child);
                });
                found
            }
        }
    }
}

impl Query<'_> {
    pub(super) fn footprint_of(&mut self, expression: &Expr, env: Id<Env>) -> Result<Footprint> {
        if asks(expression) {
            return self.footprint_of_asked(expression, env);
        }
        let mut walk = Walk::new(env);
        self.walk_reads(expression, &mut walk)?;
        self.found_in(walk)
    }

    pub(super) fn footprint_of_asked(&mut self, goal: &Expr, env: Id<Env>) -> Result<Footprint> {
        self.effectful_calls();
        let mut walk = Walk::new(env);
        walk.is_interrupted = true;
        self.walk_reads(goal, &mut walk)?;
        self.found_in(walk)
    }

    pub(super) fn footprint_of_statements(
        &mut self,
        statements: &[Stmt],
        env: Id<Env>,
    ) -> Result<Footprint> {
        let mut walk = Walk::new(env);
        self.walk_suite(statements, &mut walk)?;
        self.found_in(walk)
    }

    pub(super) fn silently(
        &mut self,
        walk: &mut Walk,
        operation: impl FnOnce(&mut Self, &mut Walk) -> Result<()>,
    ) -> Result<()> {
        let was_silent = mem::replace(&mut walk.is_silent, true);
        let outside = mem::take(&mut walk.found);
        let result = operation(self, walk);
        let mut inside = mem::replace(&mut walk.found, outside);
        inside.is_quiet |= !inside.is_empty();
        walk.found.absorb(&inside);
        walk.is_silent = was_silent;
        result
    }

    pub(super) fn walk_reads(&mut self, expression: &Expr, walk: &mut Walk) -> Result<()> {
        self.deeper(|query| query.walk_expression(expression, walk))
    }

    fn walk_expression(&mut self, expression: &Expr, walk: &mut Walk) -> Result<()> {
        match expression {
            Expr::Identifier(name) => self.walk_name(expression, name, walk),
            Expr::This | Expr::ClassRef(_) => {
                if !walk.is_unknown(expression) {
                    walk.mention(expression);
                }
                Ok(())
            }
            Expr::Member { object, property } => {
                self.walk_member(object, slice::from_ref(property), walk)
            }
            Expr::Pick { object, properties } => self.walk_member(object, properties, walk),
            Expr::Transitive {
                object, property, ..
            } => {
                walk.found.names.insert(property.clone());
                self.walk_reads(object, walk)
            }
            Expr::TransitiveGroup {
                object, properties, ..
            } => {
                walk.found.names.extend(properties.iter().cloned());
                self.walk_reads(object, walk)
            }
            Expr::Index { object, index } => self.walk_index(object, index, walk),
            Expr::Call { callee, arguments } => self.walk_call(callee, arguments, walk),
            Expr::Function(function) => self.walk_body(function, walk),
            Expr::Destructured { patterns, body } => {
                let names = patterns.iter().flat_map(|pattern| &pattern.names);
                walk.frame.binders.extend(names.cloned());
                self.walk_function_body(body, walk)
            }
            Expr::Assign { target, value } => {
                self.walk_target(target, walk)?;
                self.walk_reads(value, walk)
            }
            Expr::Quantified { .. }
            | Expr::Counted { .. }
            | Expr::Consecutive { .. }
            | Expr::Plural { .. } => self.walk_quantified(expression, walk),
            Expr::Elements { element, clauses } => self.walk_elements(element, clauses, walk),
            other => {
                walk.found.is_quiet |= walk.is_silent && other.contains_reasoning();
                walk.takes_parts(other);
                self.walk_children(other, walk)
            }
        }
    }

    fn walk_index(&mut self, object: &Expr, index: &Expr, walk: &mut Walk) -> Result<()> {
        self.walk_reads(object, walk)?;
        self.walk_reads(index, walk)?;
        match index {
            Expr::Number(_) => {}
            Expr::String(property) => self.walk_property(object, property, walk)?,
            _ => walk.takes_whole(object, Extent::Keyed, true),
        }
        Ok(())
    }

    fn walk_quantified(&mut self, expression: &Expr, walk: &mut Walk) -> Result<()> {
        if let Expr::Quantified {
            quantifier: Quantifier::Distinct | Quantifier::Equal,
            condition,
            ..
        } = expression
        {
            walk.compares_each(condition);
        }
        match expression {
            Expr::Quantified {
                binder,
                collection,
                condition,
                ..
            }
            | Expr::Counted {
                binder,
                collection,
                condition,
                ..
            } => {
                self.walk_reads(collection, walk)?;
                self.walk_bound(slice::from_ref(binder), condition, walk)
            }
            Expr::Consecutive {
                binders,
                collection,
                condition,
                ..
            } => {
                self.walk_reads(collection, walk)?;
                self.walk_bound(binders, condition, walk)
            }
            Expr::Plural { groups, condition } => {
                let mut binders = Vec::new();
                for group in groups {
                    self.walk_reads(&group.collection, walk)?;
                    binders.push(group.binder.clone());
                }
                self.walk_bound(&binders, condition, walk)
            }
            _ => Ok(()),
        }
    }

    fn walk_elements(
        &mut self,
        element: &Expr,
        clauses: &[ForClause],
        walk: &mut Walk,
    ) -> Result<()> {
        let bound = walk.frame.binders.len();
        let result = self
            .walk_clauses(clauses, walk)
            .and_then(|()| self.walk_reads(element, walk));
        walk.frame.binders.truncate(bound);
        result
    }

    fn walk_clauses(&mut self, clauses: &[ForClause], walk: &mut Walk) -> Result<()> {
        for clause in clauses {
            self.walk_reads(&clause.collection, walk)?;
            walk.frame.binders.push(clause.binder.clone());
            for condition in &clause.conditions {
                self.walk_reads(condition, walk)?;
            }
        }
        Ok(())
    }

    fn walk_name(&mut self, expression: &Expr, name: &str, walk: &mut Walk) -> Result<()> {
        if walk.is_unknown(expression) {
            return Ok(());
        }
        walk.mention(expression);
        if let Some(local) = self.envs.get(walk.frame.env)?.scope.retrieve(name) {
            let held = functions_in(local);
            return held
                .iter()
                .try_for_each(|function| self.walk_value(function, walk));
        }
        if self.runtime.state.has_class(name) {
            walk.found.keys.insert(NodeKey::class(name));
        }
        if names_function(&self.runtime.state, name) {
            self.walk_function(name, walk)?;
        }
        let key = NodeKey::variable(name);
        if self.is_movable(&key) {
            if self.runtime.state.has_variable(name) || self.is_unassigned(expression, walk)? {
                walk.found.keys.insert(key);
            }
        } else if walk.is_silent && self.names_itself(name) {
            walk.found.is_quiet = true;
        }
        Ok(())
    }

    fn is_unassigned(&mut self, name: &Expr, walk: &Walk) -> Result<bool> {
        let read = self.observing(walk.frame.env, |runtime, scope| {
            runtime.evaluate(name, scope)
        })?;
        Ok(read.is_missing())
    }

    fn walk_children(&mut self, expression: &Expr, walk: &mut Walk) -> Result<()> {
        let mut children = Vec::new();
        visit_children(expression, &mut |child| children.push(child));
        for child in children {
            self.walk_reads(child, walk)?;
        }
        Ok(())
    }

    fn walk_bound(&mut self, binders: &[String], body: &Expr, walk: &mut Walk) -> Result<()> {
        let bound = walk.frame.binders.len();
        walk.frame.binders.extend(binders.iter().cloned());
        let result = self.walk_reads(body, walk);
        walk.frame.binders.truncate(bound);
        result
    }

    fn walk_member(&mut self, object: &Expr, names: &[String], walk: &mut Walk) -> Result<()> {
        if names.iter().any(|name| name == SNAPSHOT) {
            self.silently(walk, |query, walk| query.walk_reads(object, walk))?;
        } else {
            self.walk_receiver(object, walk)?;
        }
        for property in names.iter().filter(|name| *name != SNAPSHOT) {
            self.walk_property(object, property, walk)?;
        }
        Ok(())
    }

    pub(super) fn walk_receiver(&mut self, object: &Expr, walk: &mut Walk) -> Result<()> {
        match object {
            Expr::Identifier(name) if self.is_fixed(name) => {
                if !walk.is_unknown(object) {
                    walk.mention(object);
                }
                Ok(())
            }
            _ => self.walk_reads(object, walk),
        }
    }

    pub(super) fn walk_target(&mut self, target: &Expr, walk: &mut Walk) -> Result<()> {
        match target {
            Expr::Member { object, .. } => self.walk_receiver(object, walk),
            Expr::Index { object, index } => {
                self.walk_target(object, walk)?;
                self.walk_reads(index, walk)
            }
            _ => Ok(()),
        }
    }

    pub(super) fn walk_property(
        &mut self,
        object: &Expr,
        property: &str,
        walk: &mut Walk,
    ) -> Result<()> {
        if walk.is_own(object) || asks(object) {
            return Ok(());
        }
        if walk.is_unknown(object) {
            walk.found.names.insert(property.to_owned());
            return Ok(());
        }
        let seen = self.observing(walk.frame.env, |runtime, scope| {
            runtime.evaluate(object, scope)
        })?;
        let receiver = self.movable(&seen.reads);
        if let Some(owner) = seen.object() {
            let key = NodeKey::property(owner, property);
            if !self.newcomers.own(owner.as_str()) && self.is_movable(&key) {
                walk.found.keys.insert(key);
            }
        }
        if !receiver.is_empty() {
            let hop = Hop {
                receiver,
                property: property.to_owned(),
            };
            if !walk.found.hops.contains(&hop) {
                walk.found.hops.push(hop);
            }
        }
        Ok(())
    }
}

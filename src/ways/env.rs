use super::Query;
use super::arena::Id;
use crate::error::Result;
use crate::expression::visit_children;
use crate::graph::NodeKey;
use crate::lang::ast::Expr;
use crate::scope::Scope;
use crate::value::{ObjectId, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Cascade {
    Runs,
    WaitsFor(NodeKey),
}

#[derive(Debug, Clone)]
pub(super) struct Env {
    pub scope: Scope,
    pub cascade: Cascade,
    pub receiver: Option<ObjectId>,
    is_bound: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Reader {
    Rule(Option<ObjectId>),
    Env(Id<Env>),
}

impl Env {
    #[must_use]
    pub(super) fn of_goal(scope: Scope) -> Self {
        Env {
            scope,
            cascade: Cascade::Runs,
            receiver: None,
            is_bound: false,
        }
    }

    #[must_use]
    pub(super) fn of_rule(statement: NodeKey, instance: Option<ObjectId>) -> Self {
        let mut scope = Scope::new();
        scope.set_instance(instance.clone());
        Env {
            scope,
            cascade: Cascade::WaitsFor(statement),
            receiver: instance,
            is_bound: false,
        }
    }

    #[must_use]
    pub(super) fn statement(&self) -> Option<&NodeKey> {
        match &self.cascade {
            Cascade::WaitsFor(statement) => Some(statement),
            Cascade::Runs => None,
        }
    }

    #[must_use]
    pub(super) fn reader(&self, id: Id<Env>) -> Reader {
        match self.cascade {
            Cascade::WaitsFor(_) if !self.is_bound => Reader::Rule(self.receiver.clone()),
            Cascade::WaitsFor(_) | Cascade::Runs => Reader::Env(id),
        }
    }

    #[must_use]
    pub(super) fn has_place_of(&self, other: &Env) -> bool {
        self.receiver == other.receiver && self.scope.instance() == other.scope.instance()
    }

    #[must_use]
    pub(super) fn has_local_in(&self, expression: &Expr) -> bool {
        let mut pending = vec![expression];
        while let Some(part) = pending.pop() {
            match part {
                Expr::Identifier(name) if self.scope.has(name) => return true,
                Expr::This if self.scope.this().is_some() => return true,
                other => visit_children(other, &mut |child| pending.push(child)),
            }
        }
        false
    }

    #[must_use]
    pub(super) fn binding(&self, binder: &str, member: Value) -> Self {
        let mut bound = self.clone();
        bound.scope.push();
        bound.scope.declare(binder, member);
        bound.is_bound = true;
        bound
    }

    #[must_use]
    fn of_function(&self, instance: Option<ObjectId>) -> Self {
        let mut scope = Scope::new();
        scope.push();
        scope.set_instance(instance);
        Env {
            scope,
            cascade: self.cascade.clone(),
            receiver: self.receiver.clone(),
            is_bound: false,
        }
    }
}

impl Query<'_> {
    pub(super) fn function_env(&mut self, around: Id<Env>) -> Result<Id<Env>> {
        if let Some(known) = self.function_envs.get(&around) {
            return Ok(*known);
        }
        let env = self.envs.get(around)?;
        let instance = env.receiver.as_ref().or(self.runtime.instances.last());
        let inside = env.of_function(instance.cloned());
        let inside = self.envs.add(inside);
        self.function_envs.insert(around, inside);
        self.function_envs.insert(inside, inside);
        Ok(inside)
    }
}

//! Standing conditionals, re-evaluated whenever their dependencies change.
//! [`If::run`] handles class-level declarations and per-instance execution.

use indexmap::IndexSet;

use crate::error::Result;
use crate::graph::{NodeKey, NodeKind, conditional_name};
use crate::lang::ast::{Expr, Stmt, conditional_class_reference};
use crate::lang::evaluation::{Flow, Observed, TrackingMode};
use crate::nuc::place::{self, Earlier, Placement};
use crate::nuc::{Nuc, Outcome};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::state::DeclarationKey;
use crate::value::{ObjectId, Value};

#[derive(Debug, Clone)]
pub struct If {
    pub condition: Expr,
    pub consequent: Vec<Stmt>,
    pub alternate: Option<Box<Stmt>>,
    key: Option<NodeKey>,
    instance: Option<ObjectId>,
    class: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Identity<'rule> {
    condition: &'rule Expr,
    class: Option<&'rule str>,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Branch<'b> {
    Suite(&'b [Stmt]),
    Statement(&'b Stmt),
}

impl If {
    #[must_use]
    pub fn new(condition: Expr, consequent: Vec<Stmt>, alternate: Option<Box<Stmt>>) -> Self {
        If {
            condition,
            consequent,
            alternate,
            key: None,
            instance: None,
            class: None,
        }
    }

    /// `.value` in a condition means the value it has now, so the stored rule
    /// keeps it rather than re-reading it on every run.
    pub fn before(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<()> {
        // A condition kept on a class is re-run per instance and is not frozen,
        // so leave it alone until that is ruled out.
        if self.declaring_class(runtime, scope).is_some() {
            return Ok(());
        }

        if self.class.is_none() && !runtime.is_imperative() {
            self.class = self.governing_class(runtime, scope).map(str::to_owned);
        }

        let frozen = runtime.freeze(&self.condition, scope)?;
        if self.key.is_some() && !place::same_condition(&frozen, &self.condition) {
            self.key = None;
        }
        self.condition = frozen;
        Ok(())
    }

    fn mentioned_class(&self) -> Option<&str> {
        conditional_class_reference(&self.condition, &self.consequent, self.alternate.as_deref())
    }

    fn declaring_class(&self, runtime: &Runtime, scope: &Scope) -> Option<&str> {
        if scope.instance().is_some() {
            return None;
        }
        self.mentioned_class()
            .filter(|class| runtime.state.has_class(class))
    }

    fn governing_class(&self, runtime: &Runtime, scope: &Scope) -> Option<&str> {
        let instance = scope.instance()?;
        governing(self.mentioned_class(), runtime, instance)
    }

    fn statement(&self) -> Stmt {
        Stmt::If {
            condition: self.condition.clone(),
            consequent: self.consequent.clone(),
            alternate: self.alternate.clone(),
        }
    }

    pub fn run(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        if let Some(class) = self.declaring_class(runtime, scope) {
            let key = self.declaration_beside(runtime, class);
            runtime.declare_on_class(class, key, self.statement(), scope)?;
            return Ok(Outcome::null());
        }

        self.instance = scope.instance().cloned();
        if self.key.is_none() && !runtime.is_imperative() {
            self.key = Some(self.take_place(runtime));
        }

        let (flow, dependencies) = runtime.with_tracking(TrackingMode::Inherited, |runtime| {
            runtime.carry_out_whole(|runtime| self.branch(runtime, scope))
        })?;

        Ok(Outcome { flow, dependencies })
    }

    pub(super) fn taken<'b>(
        condition: &Expr,
        consequent: &'b [Stmt],
        alternate: Option<&'b Stmt>,
        runtime: &mut Runtime,
        scope: &mut Scope,
    ) -> Result<Option<Branch<'b>>> {
        let (test, unresolved) = runtime.evaluate_condition(condition, scope)?;

        // While a class-level rule still reads something undefined it stands
        // aside, rather than deciding on a value that is not there yet.
        if unresolved && scope.instance().is_some() {
            return Ok(None);
        }

        if test.truthy() {
            return Ok(Some(Branch::Suite(consequent)));
        }

        Ok(alternate.map(|alternate| match alternate {
            Stmt::Block(statements) => Branch::Suite(statements),
            other => Branch::Statement(other),
        }))
    }

    fn branch(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Flow> {
        let alternate = self.alternate.as_deref();
        let branch = If::taken(&self.condition, &self.consequent, alternate, runtime, scope)?;

        // Branch bodies run in the surrounding scope: only `{ }` introduces
        // locals, so an assignment in a branch is a state assignment.
        match branch {
            Some(Branch::Suite(statements)) => runtime.execute_all(statements, scope),
            Some(Branch::Statement(statement)) => runtime.execute(statement, scope),
            None => Ok(Flow::Normal(Value::Null)),
        }
    }

    pub fn graph(&self, runtime: &mut Runtime, dependencies: IndexSet<NodeKey>) -> Result<()> {
        self.graph_observed(runtime, dependencies, Observed::default())
    }

    pub(crate) fn graph_observed(
        &self,
        runtime: &mut Runtime,
        dependencies: IndexSet<NodeKey>,
        observed: Observed,
    ) -> Result<()> {
        if runtime.is_imperative() {
            return Ok(());
        }

        let Some(key) = &self.key else {
            return Ok(());
        };

        runtime.file_observed(
            key,
            NodeKind::If,
            Some(Nuc::If(self.clone())),
            dependencies,
            self.instance.as_ref(),
            observed,
        )
    }

    #[must_use]
    pub(crate) fn identity(&self) -> Identity<'_> {
        Identity {
            condition: &self.condition,
            class: self.class.as_deref(),
        }
    }

    fn declaration_beside(&self, runtime: &Runtime, class: &str) -> DeclarationKey {
        runtime.declaration_key(class, &conditional_name(&self.condition), |declared| {
            matches!(declared, Stmt::If { condition, .. }
                if place::same_condition(condition, &self.condition))
        })
    }

    fn take_place(&self, runtime: &mut Runtime) -> NodeKey {
        let place = self
            .identity()
            .place_beside(runtime, self.instance.as_ref());
        for key in &place.superseded {
            runtime.remove_node(key);
        }
        place.key
    }
}

impl<'rule> Identity<'rule> {
    #[must_use]
    pub(crate) fn written(
        statement: &'rule Stmt,
        runtime: &Runtime,
        instance: &ObjectId,
    ) -> Option<Self> {
        let Stmt::If {
            condition,
            consequent,
            alternate,
        } = statement
        else {
            return None;
        };
        let mentioned = conditional_class_reference(condition, consequent, alternate.as_deref());
        Some(Identity {
            condition,
            class: governing(mentioned, runtime, instance),
        })
    }

    #[must_use]
    pub(crate) fn key_at(self, runtime: &Runtime, instance: &ObjectId) -> NodeKey {
        self.place_beside(runtime, Some(instance)).key
    }

    fn place_beside(self, runtime: &Runtime, instance: Option<&ObjectId>) -> Placement {
        runtime.find_place(&conditional_name(self.condition), instance, |rule| {
            self.judge(rule, runtime, instance)
        })
    }

    fn judge(self, rule: &Nuc, runtime: &Runtime, instance: Option<&ObjectId>) -> Earlier {
        let Nuc::If(rule) = rule else {
            return Earlier::Kept;
        };
        let earlier = rule.identity();
        if earlier.is_left_over(runtime, instance) {
            Earlier::Superseded
        } else if !place::same_condition(self.condition, earlier.condition) {
            Earlier::Kept
        } else if self.class == earlier.class {
            Earlier::Restated
        } else if self.class.is_some() && earlier.class.is_some() {
            Earlier::Kept
        } else {
            Earlier::Superseded
        }
    }

    fn is_left_over(self, runtime: &Runtime, instance: Option<&ObjectId>) -> bool {
        self.class
            .zip(instance)
            .is_some_and(|(class, instance)| !runtime.state.is_instance_of(instance, class))
    }
}

fn governing<'s>(
    mentioned: Option<&'s str>,
    runtime: &Runtime,
    instance: &ObjectId,
) -> Option<&'s str> {
    mentioned.filter(|class| runtime.state.is_instance_of(instance, class))
}

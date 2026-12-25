//! Standing conditionals, re-evaluated whenever their dependencies change.
//! [`If::run`] handles class-level declarations and per-instance execution.

use indexmap::IndexSet;

use crate::error::Result;
use crate::graph::{NodeKey, NodeKind, ShapeKey};
use crate::lang::ast::{Expr, Stmt};
use crate::lang::evaluation::{Flow, TrackingMode};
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
        }
    }

    /// `.value` in a condition means the value it has now, so the stored rule
    /// keeps it rather than re-reading it on every run.
    pub fn before(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<()> {
        // A condition kept on a class is re-run per instance and is not frozen,
        // so leave it alone until that is ruled out.
        if runtime.class_reference(&self.statement(), scope).is_some() {
            return Ok(());
        }

        self.condition = runtime.freeze(&self.condition, scope)?;
        Ok(())
    }

    fn statement(&self) -> Stmt {
        Stmt::If {
            condition: self.condition.clone(),
            consequent: self.consequent.clone(),
            alternate: self.alternate.clone(),
        }
    }

    pub fn run(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let statement = self.statement();

        if let Some(class) = runtime.class_reference(&statement, scope) {
            let key = DeclarationKey::conditional(&self.condition);
            runtime.declare_on_class(&class, key, statement, scope)?;
            return Ok(Outcome::null());
        }

        self.instance = scope.instance().cloned();
        self.key = Some(NodeKey::conditional(
            &self.condition,
            self.instance.as_ref(),
        ));

        let (flow, dependencies) = runtime.with_tracking(TrackingMode::Inherited, |runtime| {
            runtime.enter_imperative();
            let outcome = self.branch(runtime, scope);
            runtime.leave_imperative();
            outcome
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
        self.graph_observed(runtime, dependencies, IndexSet::new())
    }

    pub(crate) fn graph_observed(
        &self,
        runtime: &mut Runtime,
        dependencies: IndexSet<NodeKey>,
        shapes: IndexSet<ShapeKey>,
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
            shapes,
        )
    }
}

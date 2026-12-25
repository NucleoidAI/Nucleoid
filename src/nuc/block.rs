//! Blocks: `{ ... }`, a run of statements filed as one declaration and
//! re-evaluated whenever anything it read changes. Statements run in a scope
//! of their own.

use indexmap::IndexSet;

use crate::error::{Error, Result};
use crate::graph::{NodeKey, NodeKind, ShapeKey};
use crate::lang::ast::{Expr, Stmt, collect_assigned_names, collect_read_roots};
use crate::lang::evaluation::TrackingMode;
use crate::nuc::{Nuc, Outcome};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::state::DeclarationKey;
use crate::value::{ObjectId, Value};

#[derive(Debug, Clone)]
pub struct Block {
    pub statements: Vec<Stmt>,
    /// Set while running: where the block is filed, and the instance whose
    /// rules it belongs to. A block declared against a class is kept on the
    /// class instead and files nothing of its own.
    key: Option<NodeKey>,
    instance: Option<ObjectId>,
}

impl Block {
    #[must_use]
    pub fn new(statements: Vec<Stmt>) -> Self {
        Block {
            statements,
            key: None,
            instance: None,
        }
    }

    pub fn run(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let statement = Stmt::Block(self.statements.clone());

        if let Some(class) = runtime.class_reference(&statement, scope) {
            // A rule states something about every instance, so it cannot be
            // built from the properties of one particular instance.
            if declares_class_rule(&self.statements) && self.reads_an_instance(runtime, scope) {
                return Err(Error::syntax(
                    "Cannot define class declaration in non-class block",
                ));
            }

            let key = DeclarationKey::block(&self.statements);
            runtime.declare_on_class(&class, key, statement, scope)?;
            return Ok(Outcome::null());
        }

        self.instance = scope.instance().cloned();
        self.key = Some(NodeKey::block(&self.statements, self.instance.as_ref()));

        let (flow, dependencies) = runtime.with_tracking(TrackingMode::Inherited, |runtime| {
            scope.push();
            runtime.enter_imperative();
            let outcome = runtime.execute_all(&self.statements, scope);
            runtime.leave_imperative();
            scope.pop();
            outcome
        })?;

        Ok(Outcome { flow, dependencies })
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
            NodeKind::Block,
            Some(Nuc::Block(self.clone())),
            dependencies,
            self.instance.as_ref(),
            shapes,
        )
    }

    /// Whether the block reads a named instance from the state, rather than only
    /// its own locals and the type it is stating a rule about.
    fn reads_an_instance(&self, runtime: &Runtime, scope: &Scope) -> bool {
        let mut assigned = Vec::new();
        for statement in &self.statements {
            collect_assigned_names(statement, &mut assigned);
        }

        let mut roots = Vec::new();
        for statement in &self.statements {
            collect_read_roots(statement, &mut roots, runtime, scope);
        }

        roots.iter().any(|root| {
            !assigned.contains(root)
                && !scope.has(root)
                && matches!(runtime.state.variable(root), Some(Value::Object(_)))
        })
    }
}

fn names_class_property(target: &Expr) -> bool {
    matches!(
        target,
        Expr::Member { object, .. } if matches!(object.as_ref(), Expr::ClassRef(_))
    )
}

/// Whether any statement states a rule about a type, as `$Class.property = ...`.
fn declares_class_rule(statements: &[Stmt]) -> bool {
    statements.iter().any(|statement| match statement {
        Stmt::Assign { target, .. }
        | Stmt::ValueAssign { target, .. }
        | Stmt::NullishValueAssign { target, .. }
        | Stmt::TruthyValueAssign { target, .. } => names_class_property(target),
        Stmt::Solve { unknowns, .. } | Stmt::Optimize { unknowns, .. } => unknowns
            .iter()
            .any(|unknown| names_class_property(&unknown.target)),
        Stmt::Block(nested) | Stmt::Defer(nested) | Stmt::Together(nested) => {
            declares_class_rule(nested)
        }
        Stmt::If {
            consequent,
            alternate,
            ..
        } => {
            declares_class_rule(consequent)
                || alternate
                    .as_ref()
                    .is_some_and(|branch| declares_class_rule(std::slice::from_ref(branch)))
        }
        _ => false,
    })
}

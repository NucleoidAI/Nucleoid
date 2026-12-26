//! Variable assignments: `a = 1`, a standing declaration filed under its name.

use indexmap::IndexSet;

use crate::error::Result;
use crate::graph::{NodeKey, NodeKind};
use crate::lang::ast::{Expr, literal};
use crate::lang::evaluation::{Flow, Observed};
use crate::nuc::object::Object;
use crate::nuc::{Nuc, Outcome};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::stack::Fact;
use crate::value::{ObjectId, Value};

#[derive(Debug, Clone)]
pub struct Variable {
    pub name: String,
    pub value: Expr,
    /// How the node should be filed, decided while running: `Object` when the
    /// value turned out to be an instantiation, and nothing at all while
    /// running imperatively, where a statement is carried out rather than
    /// declared.
    kind: Option<NodeKind>,
    changed: bool,
}

impl Variable {
    #[must_use]
    pub fn new(name: String, value: Expr) -> Self {
        Variable {
            name,
            value,
            kind: None,
            changed: false,
        }
    }

    #[must_use]
    pub fn key(&self) -> NodeKey {
        NodeKey::variable(self.name.clone())
    }

    pub fn before(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<()> {
        if !runtime.is_imperative()
            && self.value.has_named_arguments()
            && runtime.is_instantiation(&self.value)
        {
            return Ok(());
        }
        self.value = runtime.freeze(&self.value, scope)?;
        Ok(())
    }

    pub fn run(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let key = self.key();

        if runtime.is_imperative() {
            let (evaluated, _) = runtime.evaluate_tracked(&self.value, scope, Some(&key))?;
            self.changed = runtime.assign(&self.name, evaluated.clone());
            self.kind = None;
            return Ok(Outcome::value(evaluated));
        }

        // `a = Person(...)` names the new instance after what it is assigned to.
        if let Some(created) = self.instantiate(runtime, scope)? {
            runtime.assign(&self.name, created.clone());
            self.kind = Some(NodeKind::Object);
            self.changed = true;
            return Ok(Outcome::value(created));
        }

        let (evaluated, dependencies) = runtime.evaluate_tracked(&self.value, scope, Some(&key))?;
        self.changed = runtime.assign(&self.name, evaluated.clone());
        self.kind = Some(NodeKind::Variable);

        Ok(Outcome {
            flow: Flow::Normal(evaluated),
            dependencies,
        })
    }

    fn instantiate(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Option<Value>> {
        if let Some((class, arguments)) = runtime.instantiation(&self.value) {
            let object = Object::new(ObjectId::named(self.name.clone()), class, arguments);
            return object.run(runtime, scope).map(Some);
        }
        runtime.named_from(&self.value, &self.name, scope)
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
        let Some(kind) = self.kind else {
            return Ok(());
        };

        runtime.file_observed(
            &self.key(),
            kind,
            Some(Nuc::Variable(self.clone())),
            dependencies,
            None,
            observed,
        )
    }

    pub(super) fn queue(&self, runtime: &mut Runtime) {
        runtime.queue_change(Fact::Variable(&self.name), self.changed);
    }

    pub fn after(&self, runtime: &mut Runtime) -> Result<()> {
        self.queue(runtime);
        runtime.drain_pending()
    }

    pub(crate) fn hold(&mut self, value: &Value) -> Result<()> {
        if self.kind == Some(NodeKind::Variable) {
            self.value = literal::snapshot(value)?;
        }
        Ok(())
    }

    pub(super) fn assign(&mut self, runtime: &mut Runtime, value: Value) {
        self.changed = runtime.assign(&self.name, value);
    }

    pub(super) fn file(&mut self, value: &Value) -> Result<()> {
        self.kind = Some(NodeKind::Variable);
        self.hold(value)
    }
}

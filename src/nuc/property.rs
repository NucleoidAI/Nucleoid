//! Property assignments: `person.age = 30`, filed under `<object id>.<property>`,
//! and `$Person.mortal = true`, which applies to every instance of a type.
//! [`Owner`] distinguishes instance assignments from class-level rules.

use indexmap::IndexSet;

use crate::error::{Error, Result};
use crate::graph::{NodeKey, NodeKind, ShapeKey};
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::{Expr, Stmt, literal};
use crate::lang::evaluation::{Flow, PropertyEvaluation};
use crate::nuc::object::Object;
use crate::nuc::{Nuc, Outcome};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::stack::Fact;
use crate::state::DeclarationKey;
use crate::value::{ObjectId, Value};

/// What the property is being set on.
#[derive(Debug, Clone)]
pub enum Owner {
    Object(ObjectId),
    /// A type, so the assignment is a rule that holds for every instance.
    Class(String),
}

#[derive(Debug, Clone)]
pub struct Property {
    pub owner: Owner,
    pub name: String,
    pub value: Expr,
    kind: Option<NodeKind>,
    changed: bool,
    /// The `$Class` a class rule names its instance by, when it is one.
    receiver: Option<String>,
    /// Dependencies the last evaluation read only at fixed positions of that
    /// receiver. A cycle made of such edges settles.
    anchors: IndexSet<NodeKey>,
}

impl Property {
    #[must_use]
    pub fn new(owner: Owner, name: String, value: Expr) -> Self {
        Property {
            owner,
            name,
            value,
            kind: None,
            changed: false,
            receiver: None,
            anchors: IndexSet::new(),
        }
    }

    /// Marks a class rule applied to one instance, written on `$Class`.
    #[must_use]
    pub(crate) fn with_receiver(mut self, class: &str) -> Self {
        self.receiver = Some(class.to_string());
        self
    }

    /// Whether this rule reads `source` only at fixed history positions of
    /// its own receiver.
    pub(crate) fn anchors_on(&self, source: &NodeKey) -> bool {
        self.anchors.contains(source)
    }

    #[must_use]
    pub fn key(&self) -> Option<NodeKey> {
        match &self.owner {
            Owner::Object(id) => Some(NodeKey::property(id, &self.name)),
            Owner::Class(_) => None,
        }
    }

    /// A rule about a type keeps its expression as written — it is re-run for
    /// every instance, so there is no one value to freeze it to.
    pub fn before(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<()> {
        if let Owner::Object(_) = self.owner {
            if !self.value.has_named_arguments() || !runtime.is_instantiation(&self.value) {
                self.value = runtime.freeze(&self.value, scope)?;
            }
        }
        Ok(())
    }

    pub(crate) fn check_name(&self) -> Result<()> {
        if self.name == SNAPSHOT {
            return Err(Error::type_error("Cannot use 'value' as a property"));
        }
        Ok(())
    }

    pub fn run(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        self.check_name()?;

        match &self.owner {
            Owner::Class(class) => {
                let class = class.clone();

                // A rule is checked where it is written, not when an instance
                // finally arrives to run it.
                runtime.check_rule_references(&self.value, scope)?;

                let statement = Stmt::Assign {
                    target: Expr::Member {
                        object: Box::new(Expr::ClassRef(class.clone())),
                        property: self.name.clone(),
                    },
                    value: self.value.clone(),
                };

                let key = DeclarationKey::property(&class, &self.name);
                runtime.declare_on_class(&class, key, statement, scope)?;

                Ok(Outcome::null())
            }

            Owner::Object(object) => {
                if let Some((created, dependencies)) = self.instantiate(runtime, scope, object)? {
                    runtime.assign_property(object, &self.name, created.clone());
                    self.kind = Some(NodeKind::Object);
                    self.changed = true;
                    return Ok(Outcome {
                        flow: Flow::Normal(created),
                        dependencies,
                    });
                }

                let imperative = runtime.is_imperative();
                let evaluated = self.evaluate(runtime, scope, object)?;
                self.changed = !evaluated.pending_anchor
                    && runtime.assign_property(object, &self.name, evaluated.value.clone());
                self.anchors = evaluated.anchors;

                if imperative {
                    self.kind = None;
                    return Ok(Outcome::value(evaluated.value));
                }

                self.kind = Some(NodeKind::Property);

                Ok(Outcome {
                    flow: Flow::Normal(evaluated.value),
                    dependencies: evaluated.dependencies,
                })
            }
        }
    }

    fn instantiate(
        &self,
        runtime: &mut Runtime,
        scope: &mut Scope,
        object: &ObjectId,
    ) -> Result<Option<(Value, IndexSet<NodeKey>)>> {
        if let Some((class, arguments)) = runtime.instantiation(&self.value) {
            let id = ObjectId::nested(object, &self.name);
            let created = Object::new(id, class, arguments).run(runtime, scope)?;
            return Ok(Some((created, IndexSet::new())));
        }
        if self.receiver.is_some() {
            return runtime.rule_from(&self.value, object, &self.name, scope);
        }
        let nested = runtime.nested_from(&self.value, object, &self.name, scope)?;
        Ok(nested.map(|created| (created, IndexSet::new())))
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
        let (Some(kind), Owner::Object(object)) = (self.kind, &self.owner) else {
            return Ok(());
        };

        runtime.file_observed(
            &NodeKey::property(object, &self.name),
            kind,
            Some(Nuc::Property(self.clone())),
            dependencies,
            Some(object),
            shapes,
        )
    }

    pub(super) fn evaluate(
        &self,
        runtime: &mut Runtime,
        scope: &mut Scope,
        object: &ObjectId,
    ) -> Result<PropertyEvaluation> {
        runtime.evaluate_property_tracked(
            &self.value,
            scope,
            object,
            &self.name,
            self.receiver.as_deref(),
        )
    }

    pub(super) fn assign(&mut self, runtime: &mut Runtime, value: Value) {
        self.changed = match &self.owner {
            Owner::Object(object) => runtime.assign_property(object, &self.name, value),
            Owner::Class(_) => false,
        };
    }

    pub(super) fn file(&mut self, value: &Value) -> Result<()> {
        self.kind = Some(NodeKind::Property);
        self.hold(value)
    }

    pub(crate) fn hold(&mut self, value: &Value) -> Result<()> {
        if self.kind == Some(NodeKind::Property) {
            self.value = literal::snapshot(value)?;
            self.anchors.clear();
        }
        Ok(())
    }

    pub(super) fn queue(&self, runtime: &mut Runtime) {
        if let Owner::Object(object) = &self.owner {
            runtime.queue_change(Fact::Property(object, &self.name), self.changed);
        }
    }

    pub fn after(&self, runtime: &mut Runtime) -> Result<()> {
        self.queue(runtime);
        runtime.drain_pending()
    }
}

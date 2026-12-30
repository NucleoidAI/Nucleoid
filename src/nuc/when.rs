use std::mem;
use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};

use crate::error::{Error, Result};
use crate::graph::{NodeKey, NodeKind};
use crate::lang::ast::{EVENT_PLACE, Expr, Stmt, find_class_reference_statement};
use crate::lang::evaluation::TrackingMode;
use crate::nuc::r#if::If;
use crate::nuc::{Nuc, Outcome};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::state::DeclarationKey;
use crate::value::ObjectId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Untested,
    Waiting,
    CarriedOut,
}

#[derive(Debug, Clone)]
struct Place {
    key: NodeKey,
    instance: Option<ObjectId>,
}

#[derive(Debug, Clone)]
pub struct When {
    condition: Arc<Expr>,
    prepared: Arc<Expr>,
    body: Arc<[Stmt]>,
    class: Option<Arc<str>>,
    status: Status,
    place: Option<Place>,
}

impl When {
    #[must_use]
    pub(crate) fn new(statement: &Stmt, condition: &Expr, body: &[Stmt]) -> Self {
        let mut class = None;
        find_class_reference_statement(statement, &mut class);
        let condition = Arc::new(condition.clone());
        When {
            prepared: Arc::clone(&condition),
            condition,
            body: body.into(),
            class: class.map(Arc::from),
            status: Status::Untested,
            place: None,
        }
    }

    fn declaring_class(&self, runtime: &Runtime, scope: &Scope) -> Option<Arc<str>> {
        if scope.instance().is_some() {
            return None;
        }
        self.class
            .clone()
            .filter(|class| runtime.state.has_class(class))
    }

    fn states(&self, condition: &Expr, class: Option<&str>) -> bool {
        self.class.as_deref() == class && *self.condition == *condition
    }

    fn statement(&self) -> Stmt {
        Stmt::When {
            condition: self.condition.as_ref().clone(),
            body: self.body.to_vec(),
        }
    }

    pub(crate) fn before(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<()> {
        if self.declaring_class(runtime, scope).is_some() {
            return Ok(());
        }
        let frozen = runtime.freeze(&self.condition, scope)?;
        if frozen != *self.condition {
            self.prepared = Arc::new(frozen);
        }
        Ok(())
    }

    pub(crate) fn run(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        if runtime.is_imperative() {
            return Err(Error::syntax(EVENT_PLACE));
        }
        if let Some(class) = self.declaring_class(runtime, scope) {
            let key = runtime.event_declaration(&class, &self.condition);
            runtime.declare_on_class(&class, key, self.statement(), scope)?;
            return Ok(Outcome::null());
        }
        let instance = scope.instance().cloned();
        let key = runtime.event_key(&self.condition, self.class.as_deref(), instance.as_ref());
        if let Some(Nuc::When(held)) = runtime
            .graph
            .retrieve(&key)
            .and_then(|node| node.node.as_ref())
        {
            self.status = held.status;
        }
        self.place = Some(Place { key, instance });
        Ok(Outcome::null())
    }

    pub(crate) fn graph(&self, runtime: &mut Runtime) -> Result<()> {
        let Some(Place { key, instance }) = &self.place else {
            return Ok(());
        };
        let filed = When {
            place: None,
            ..self.clone()
        };
        runtime.file(
            key,
            NodeKind::When,
            Some(Nuc::When(filed)),
            IndexSet::new(),
            instance.as_ref(),
        )
    }

    pub(crate) fn after(&self, runtime: &mut Runtime) {
        let Some(Place { key, .. }) = &self.place else {
            return;
        };
        if let Some(node) = runtime.graph.retrieve(key) {
            let cause = runtime.present_cause();
            runtime
                .stack
                .await_test(node.sequence, key.clone(), cause.as_ref());
        }
    }

    #[must_use]
    pub(crate) fn was_tested(&self) -> bool {
        self.status != Status::Untested
    }

    pub(crate) fn mark(&mut self) {
        self.status = Status::CarriedOut;
    }

    pub(crate) fn test(
        &mut self,
        runtime: &mut Runtime,
        key: &NodeKey,
        instance: Option<&ObjectId>,
    ) -> Result<bool> {
        let depth = runtime.begin_statement()?;
        let tested = self.tested(runtime, key, instance);
        runtime.end_statement(depth);
        tested
    }

    fn tested(
        &mut self,
        runtime: &mut Runtime,
        key: &NodeKey,
        instance: Option<&ObjectId>,
    ) -> Result<bool> {
        let ((taken, dependencies), observed) =
            runtime.with_shape_tracking(TrackingMode::Isolated, |runtime| {
                runtime.as_event(instance, |runtime, scope| {
                    runtime.with_tracking(TrackingMode::Inherited, |runtime| {
                        If::taken(&self.prepared, &[], None, runtime, scope)
                    })
                })
            })?;
        let holds = taken.is_some();
        let due = holds && self.status != Status::CarriedOut;
        if !holds || due {
            self.status = Status::Waiting;
        }
        runtime.file_observed(
            key,
            NodeKind::When,
            Some(Nuc::When(self.clone())),
            dependencies,
            instance,
            observed,
        )?;
        Ok(due)
    }

    pub(crate) fn carry_out(
        &self,
        runtime: &mut Runtime,
        instance: Option<&ObjectId>,
    ) -> Result<()> {
        runtime
            .with_tracking(TrackingMode::Isolated, |runtime| {
                runtime.as_event(instance, |runtime, scope| {
                    runtime.execute_all(&self.body, scope)
                })
            })
            .map(|_| ())
    }
}

impl Runtime {
    fn as_event<T>(
        &mut self,
        instance: Option<&ObjectId>,
        evaluate: impl FnOnce(&mut Self, &mut Scope) -> T,
    ) -> T {
        let mut scope = Scope::new();
        scope.set_instance(instance.cloned());
        let instances = instance.cloned().into_iter().collect();
        let outer = mem::replace(&mut self.instances, instances);
        self.enter_imperative();
        let evaluated = evaluate(self, &mut scope);
        self.leave_imperative();
        self.instances = outer;
        evaluated
    }

    fn event_key(
        &self,
        condition: &Expr,
        class: Option<&str>,
        instance: Option<&ObjectId>,
    ) -> NodeKey {
        let mut free = None;
        for ordinal in 1..=self.graph.len() {
            let key = NodeKey::event(condition, ordinal, instance);
            let Some(node) = self.graph.retrieve(&key) else {
                return free.unwrap_or(key);
            };
            match &node.node {
                Some(Nuc::When(held)) if held.states(condition, class) => return key,
                Some(_) => {}
                None => {
                    free.get_or_insert(key);
                }
            }
        }
        free.unwrap_or_else(|| NodeKey::event(condition, self.graph.len() + 1, instance))
    }

    fn event_declaration(&self, class: &str, condition: &Expr) -> DeclarationKey {
        let declared = self.state.class(class).map(|data| &data.declarations);
        let count = declared.map_or(0, IndexMap::len);
        for ordinal in 1..=count {
            let key = DeclarationKey::event(condition, ordinal);
            let held = declared.and_then(|declarations| declarations.get(&key));
            let free_or_same = held.is_none_or(|declaration| {
                matches!(
                    &declaration.statement,
                    Stmt::When { condition: stated, .. } if stated == condition
                )
            });
            if free_or_same {
                return key;
            }
        }
        DeclarationKey::event(condition, count + 1)
    }

    pub(crate) fn retire_events(&mut self, instance: &ObjectId) {
        let class = self
            .state
            .object(instance)
            .and_then(|object| object.class.as_ref())
            .and_then(|name| self.state.class(name));
        let keys: Vec<NodeKey> = self
            .state
            .lineage(class)
            .flat_map(|data| data.declarations.values())
            .filter_map(|declaration| {
                let Stmt::When { condition, .. } = &declaration.statement else {
                    return None;
                };
                let mut mentioned = None;
                find_class_reference_statement(&declaration.statement, &mut mentioned);
                let key = self.event_key(condition, mentioned.as_deref(), Some(instance));
                let held = self.graph.retrieve(&key)?;
                held.node.is_some().then_some(key)
            })
            .collect();
        for key in keys {
            self.remove_node(&key);
        }
    }
}

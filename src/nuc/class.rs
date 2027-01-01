//! Classes and their methods, instances, and declarations. Class-level rules
//! are applied to each instance they govern.

use indexmap::IndexSet;

use crate::builtins;
use crate::error::{Error, Result};
use crate::expression::Expression;
use crate::graph::{NodeKey, NodeKind};
use crate::lang::ast::{
    ClassDecl, Expr, FunctionBody, ParameterDefault, Stmt, find_class_reference_statement,
};
use crate::lang::evaluation::TrackingMode;
use crate::nuc::Outcome;
use crate::nuc::object::Object;
use crate::runtime::Runtime;
use crate::runtime::error_traces::Occasion;
use crate::scope::Scope;
use crate::stack::Fact;
use crate::state::{ClassData, Declaration, DeclarationKey};
use crate::value::ObjectId;

#[derive(Debug, Clone)]
pub struct Class {
    pub declaration: ClassDecl,
}

impl Class {
    #[must_use]
    pub fn new(declaration: ClassDecl) -> Self {
        Class { declaration }
    }

    #[must_use]
    pub fn key(&self) -> NodeKey {
        NodeKey::class(&self.declaration.name)
    }

    pub fn run(&mut self, runtime: &mut Runtime, _scope: &mut Scope) -> Result<Outcome> {
        let name = &self.declaration.name;
        let mut ancestors = IndexSet::from([name.as_str()]);
        let mut parent = self.declaration.parent.as_deref();

        while let Some(ancestor) = parent {
            if !ancestors.insert(ancestor) {
                return Err(Error::type_error("Circular Inheritance"));
            }
            parent = runtime
                .state
                .class(ancestor)
                .and_then(|class| class.parent.as_deref());
        }

        let existing = runtime.state.class(name).cloned();

        let mut data = ClassData::new(name.clone());
        data.parent.clone_from(&self.declaration.parent);
        data.parameters.clone_from(&self.declaration.parameters);
        data.constructor.clone_from(&self.declaration.constructor);

        for method in &self.declaration.methods {
            if let Some(method_name) = &method.name {
                data.methods.insert(method_name.clone(), method.clone());
            }
        }

        // A redeclared class keeps its instances and class-level declarations.
        if let Some(existing) = existing {
            data.instances = existing.instances;
            data.declarations = existing.declarations;

            if data.parameters.is_empty() && data.constructor.is_empty() {
                data.adopt_initializer();
            }
        }

        if data.constructor.is_empty() {
            data.adopt_initializer();
        }

        runtime.insert_class(&name.clone(), data);

        Ok(Outcome::null())
    }

    pub fn graph(&self, runtime: &mut Runtime) -> Result<()> {
        runtime.file(&self.key(), NodeKind::Class, None, IndexSet::new(), None)
    }

    pub fn after(&self, runtime: &mut Runtime) -> Result<()> {
        runtime.propagate_population("Class", Fact::Unvalued(&self.key()))
    }
}

impl ClassData {
    /// A class written with an `init` method takes its parameters and its
    /// constructor body from it.
    fn adopt_initializer(&mut self) {
        let Some(initializer) = self.methods.get("init").cloned() else {
            return;
        };

        self.parameters.clone_from(&initializer.parameters);

        if let FunctionBody::Block(body) = &initializer.body {
            self.constructor.clone_from(body);
        }
    }
}

impl Runtime {
    /// Reports a name a class-level rule reads that nothing has defined.
    pub(crate) fn check_rule_references(&self, value: &Expr, scope: &Scope) -> Result<()> {
        self.check_constructor_bindings(value, scope, true)?;
        Expression::new(value)
            .check_calls(&|call| self.check_constructor_bindings(call, scope, false))?;
        for root in self.required_expression_roots(value, scope) {
            let known = scope.has(&root)
                || self.state.has_variable(&root)
                || self.state.has_class(&root)
                || self.state.has_function(&root)
                || builtins::is_global(&root)
                || ParameterDefault::from_name(&root).is_some();

            if !known {
                return Err(Error::not_defined(root));
            }
        }

        Ok(())
    }

    /// The class a statement declares against, if it mentions `$Class` outside
    /// of an instance scope.
    pub(crate) fn class_reference(&self, statement: &Stmt, scope: &Scope) -> Option<String> {
        if scope.instance().is_some() {
            return None;
        }

        let mut found = None;
        find_class_reference_statement(statement, &mut found);

        found
            .filter(|name| self.state.has_class(name))
            .map(str::to_owned)
    }

    /// Keeps a statement on the class and hands it to every instance there
    /// already is.
    pub(crate) fn declare_on_class(
        &mut self,
        class: &str,
        key: DeclarationKey,
        statement: Stmt,
        scope: &mut Scope,
    ) -> Result<()> {
        let statement = self.share_instantiation(class, statement, scope)?;

        self.check_class_cycle(class, &statement)?;

        let sequence = self.graph.next_sequence();

        if !self.state.has_class(class) {
            return Err(Error::not_defined(class));
        }

        let mut replaced = None;
        self.update_class(class, |data| {
            replaced = data.declarations.shift_remove(&key);
            data.declarations.insert(
                key.clone(),
                Declaration {
                    key,
                    statement: statement.clone(),
                    sequence,
                },
            );
        });

        let instances = self.instances_for_class(class);

        self.as_one_change(|runtime| {
            for instance in instances {
                runtime.apply_declaration(&statement, &instance, Occasion::Declaration)?;
            }
            Ok(())
        })?;

        let replaced = replaced.iter().map(|declaration| &declaration.statement);
        self.queue_class_rules(class, replaced.chain([&statement]))
    }

    fn share_instantiation(
        &mut self,
        class: &str,
        statement: Stmt,
        scope: &mut Scope,
    ) -> Result<Stmt> {
        // `$Class.property = Other()` creates one object that every instance
        // shares, rather than one per instance.
        let Stmt::Assign { target, value } = &statement else {
            return Ok(statement);
        };
        let Some((instantiated, arguments)) = self.instantiation(value) else {
            return Ok(statement);
        };
        let Expr::Member { object, property } = target else {
            return Ok(statement);
        };
        if !matches!(object.as_ref(), Expr::ClassRef(_)) {
            return Ok(statement);
        }

        let id = ObjectId::shared(class, property);
        let named = arguments
            .iter()
            .any(|argument| argument.named_argument().is_some());
        let shared = Object::new(id.clone(), instantiated, arguments);
        // Named/mixed invocations evaluate in their actual caller's
        // scope. Keep the accepted global-only shared-construction
        // scope for every positional constructor.
        let mut global_scope = Scope::new();
        let argument_scope = if named {
            &mut *scope
        } else {
            &mut global_scope
        };
        shared.run(self, argument_scope)?;

        Ok(Stmt::Assign {
            target: target.clone(),
            value: Expr::ObjectRef(id.to_string()),
        })
    }

    pub(crate) fn instances_for_class(&self, class: &str) -> Vec<ObjectId> {
        self.state
            .classes()
            .filter(|candidate| {
                self.state
                    .lineage(Some(candidate))
                    .any(|data| data.name == class)
            })
            .flat_map(|data| data.instances.iter().cloned())
            .collect()
    }

    pub(crate) fn property_rule_is_overridden(
        &self,
        class: &str,
        instance: &ObjectId,
        property: &str,
    ) -> bool {
        let mut overridden = false;

        for data in self.state.lineage(self.state.class_of(instance)) {
            if data.name == class {
                return overridden;
            }
            overridden |= data
                .declarations
                .contains_key(&DeclarationKey::property(&data.name, property));
        }

        false
    }

    /// Rejects a class-level rule that would make two properties of the same
    /// class depend on each other, before any instance exists to reveal it.
    ///
    /// A cycle whose every edge is a fixed history read settles, because a
    /// recorded position never changes during its slot's lifetime. The walk
    /// therefore remembers whether its path has crossed any other read.
    fn check_class_cycle(&self, class: &str, statement: &Stmt) -> Result<()> {
        let Stmt::Assign { target, value } = statement else {
            return Ok(());
        };

        let Expr::Member { object, property } = target else {
            return Ok(());
        };

        if !matches!(object.as_ref(), Expr::ClassRef(name) if name == class) {
            return Ok(());
        }

        let Some(data) = self.state.class(class) else {
            return Ok(());
        };

        let mut pending = class_edges(value, class, false);

        let mut seen: Vec<(String, bool)> = Vec::new();

        while let Some(state) = pending.pop() {
            let (current, live) = &state;

            if current == property {
                if *live {
                    return Err(Error::type_error("Circular Dependency"));
                }
                continue;
            }

            if seen.contains(&state) {
                continue;
            }

            if let Some(declaration) = data
                .declarations
                .get(&DeclarationKey::property(class, current))
            {
                if let Stmt::Assign { value: rule, .. } = &declaration.statement {
                    pending.extend(class_edges(rule, class, *live));
                }
            }

            seen.push(state);
        }

        Ok(())
    }

    /// Runs a class-level rule against one instance.
    pub(crate) fn apply_declaration(
        &mut self,
        statement: &Stmt,
        instance: &ObjectId,
        occasion: Occasion,
    ) -> Result<()> {
        let evaluating = self.begin_application(statement, instance, occasion);
        let mut scope = Scope::new();
        scope.set_instance(Some(instance.clone()));

        // A class-level statement is a declaration wherever the instantiation
        // that triggered it happened to be written.
        let nested = self.suspend_imperative();
        self.instances.push(instance.clone());
        let result = self.with_tracking(TrackingMode::Isolated, |runtime| {
            runtime.execute(statement, &mut scope)
        });
        let applied = self.instances.pop();
        debug_assert_eq!(applied.as_ref(), Some(instance));
        self.restore_imperative(nested);

        self.end_evaluation(evaluating, result).map(|_| ())
    }

    /// Every rule that applies to a class, its parents' first, in the order
    /// they were declared.
    pub(crate) fn declarations_for(&self, class_name: &str) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        let chain: Vec<&ClassData> = self.state.lineage(self.state.class(class_name)).collect();

        for class in chain.into_iter().rev() {
            declarations.extend(class.declarations_in_order());
        }

        declarations
    }
}

/// The class properties a rule reads, each paired with whether a path through
/// that read has crossed a live or moving read. Fixed reads keep the path's
/// state; every other read marks it live.
fn class_edges(rule: &Expr, class: &str, live: bool) -> Vec<(String, bool)> {
    let reads = Expression::new(rule).class_rule_reads(class);
    reads
        .live
        .into_iter()
        .map(|property| (property, true))
        .chain(reads.fixed.into_iter().map(|property| (property, live)))
        .collect()
}

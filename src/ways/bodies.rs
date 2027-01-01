use std::mem;
use std::slice;
use std::sync::Arc;

use super::Query;
use super::footprint::{Frame, Receiver, Walk};
use super::whole::Extent;
use crate::builtins::Global;
use crate::error::Result;
use crate::graph::{NodeKey, ShapeKey};
use crate::lang::ast::{ClassDecl, Expr, Function, FunctionBody, Parameter, Stmt, Unknown};
use crate::value::Value;

#[derive(Debug)]
struct Making {
    class: String,
    parameters: Vec<String>,
    constructor: Vec<Stmt>,
    declared: Vec<Stmt>,
}

fn names_of(parameters: &[Parameter]) -> Vec<String> {
    let parameters = parameters.iter();
    parameters.map(|parameter| parameter.name.clone()).collect()
}

impl Walk {
    fn assigns(&mut self, target: &Expr) {
        match target {
            Expr::Identifier(name) if !self.binds(name) => self.assigned.push(name.clone()),
            Expr::List(items) => {
                for item in items {
                    self.assigns(item);
                }
            }
            _ => {}
        }
    }

    fn finishes(&mut self, statement: &Stmt) {
        if !self.frame.is_called {
            return;
        }
        match statement {
            Stmt::Assign { target, .. }
            | Stmt::ValueAssign { target, .. }
            | Stmt::Suppose {
                target: Some(target),
                ..
            } => self.assigns(target),
            Stmt::Solve { unknowns, .. } | Stmt::Optimize { unknowns, .. } => {
                for unknown in unknowns {
                    self.assigns(&unknown.target);
                }
            }
            Stmt::Function(function) => self.assigned.extend(function.name.clone()),
            Stmt::Class(class) => self.assigned.push(class.name.clone()),
            _ => {}
        }
    }
}

impl Query<'_> {
    pub(super) fn walk_call(
        &mut self,
        callee: &Expr,
        arguments: &[Expr],
        walk: &mut Walk,
    ) -> Result<()> {
        match callee {
            Expr::Identifier(name) => self.walk_function(name, walk)?,
            Expr::Member { object, property } => {
                self.walk_reads(object, walk)?;
                self.walk_methods(property, walk)?;
                self.walk_held(callee, walk)?;
            }
            Expr::Function(_) | Expr::Destructured { .. } => self.walk_reads(callee, walk)?,
            other => {
                self.walk_reads(other, walk)?;
                self.walk_held(other, walk)?;
            }
        }
        walk.takes_call(callee, arguments);
        for argument in arguments {
            self.walk_reads(argument, walk)?;
            if matches!(argument, Expr::Member { .. } | Expr::Index { .. }) {
                self.walk_held(argument, walk)?;
            }
        }
        Ok(())
    }

    fn walk_held(&mut self, callee: &Expr, walk: &mut Walk) -> Result<()> {
        if walk.is_unknown(callee) {
            walk.found.is_quiet |= walk.is_silent;
            return Ok(());
        }
        let seen = self.observing(walk.frame.env, |runtime, scope| {
            runtime.evaluate(callee, scope)
        })?;
        let Some(Value::Function(function)) = seen.value().cloned() else {
            return Ok(());
        };
        walk.found.keys.extend(self.movable(&seen.reads));
        self.walk_value(&function, walk)
    }

    pub(super) fn walk_value(&mut self, function: &Arc<Function>, walk: &mut Walk) -> Result<()> {
        let is_silent = walk.is_silent;
        let mut known = walk.values.iter();
        if known.any(|(known, silent)| *silent == is_silent && Arc::ptr_eq(known, function)) {
            return Ok(());
        }
        walk.values.push((function.clone(), is_silent));
        self.walk_body(function, walk)
    }

    pub(super) fn walk_function(&mut self, name: &str, walk: &mut Walk) -> Result<()> {
        if walk.binds(name) || walk.has_assigned(name) {
            walk.found.is_quiet |= walk.is_silent;
            return Ok(());
        }
        if self.envs.get(walk.frame.env)?.scope.has(name) {
            return self.walk_held(&Expr::Identifier(name.to_owned()), walk);
        }
        let visit = (name.to_owned(), walk.is_silent);
        if !walk.functions.insert(visit.clone()) {
            return Ok(());
        }
        let known = walk.assigned.len();
        let leans_on = mem::replace(&mut walk.leans_on, usize::MAX);
        let result = self.walk_defined(name, walk);
        if walk.leans_on < known {
            walk.functions.remove(&visit);
        }
        walk.leans_on = walk.leans_on.min(leans_on);
        result
    }

    fn walk_defined(&mut self, name: &str, walk: &mut Walk) -> Result<()> {
        let state = &self.runtime.state;
        if let Some(class) = state.class(name) {
            let lineage = state.lineage(Some(class));
            let making = lineage.map(|ancestor| {
                let declarations = ancestor.declarations.values();
                let declared = declarations.map(|declaration| declaration.statement.clone());
                Making {
                    class: ancestor.name.clone(),
                    parameters: names_of(&ancestor.parameters),
                    constructor: ancestor.constructor.clone(),
                    declared: declared.collect(),
                }
            });
            let making: Vec<Making> = making.collect();
            return making.into_iter().try_for_each(|making| {
                self.walk_class(&making.class, walk);
                self.walk_new(making, walk)
            });
        }
        let key = NodeKey::function(name);
        if let Some(function) = state.function(name).cloned() {
            self.note_definition(&key, &key);
            if self.may_be_set(&key) {
                walk.found.keys.insert(key);
            }
            return self.walk_body(&function, walk);
        }
        if Global::from_callee(name).is_some() {
            return Ok(());
        }
        self.record.shapes.insert(ShapeKey::rules_of(&key));
        walk.found.keys.insert(key);
        match state.variable(name).cloned() {
            Some(Value::Function(function)) => self.walk_body(&function, walk),
            _ => Ok(()),
        }
    }

    pub(super) fn note_definition(&mut self, definition: &NodeKey, name: &NodeKey) {
        let replaced = [definition, name].map(ShapeKey::rules_of);
        self.record.shapes.extend(replaced);
    }

    fn walk_class(&mut self, name: &str, walk: &mut Walk) {
        let key = NodeKey::variable(name);
        self.note_definition(&NodeKey::class(name), &key);
        if self.may_be_set(&key) {
            walk.found.keys.insert(key);
            walk.found.is_quiet = true;
        }
    }

    fn inside(
        &mut self,
        binders: Vec<String>,
        receiver: Receiver,
        walk: &mut Walk,
        operation: impl FnOnce(&mut Self, &mut Walk) -> Result<()>,
    ) -> Result<()> {
        let frame = Frame {
            env: self.function_env(walk.frame.env)?,
            binders,
            receiver,
            is_called: true,
        };
        let outer = mem::replace(&mut walk.frame, frame);
        let result = operation(self, walk);
        walk.frame = outer;
        result
    }

    fn walk_new(&mut self, making: Making, walk: &mut Walk) -> Result<()> {
        let assigned = walk.assigned.len();
        let result = self.silently(walk, |query, walk| {
            query.inside(making.parameters, Receiver::New, walk, |query, walk| {
                query.walk_statements(&making.constructor, walk)
            })?;
            let instance = mem::replace(&mut walk.instance, Receiver::New);
            let declared = query.inside(Vec::new(), Receiver::Outside, walk, |query, walk| {
                query.walk_statements(&making.declared, walk)
            });
            walk.instance = instance;
            declared
        });
        walk.assigned.truncate(assigned);
        result
    }

    fn walk_methods(&mut self, name: &str, walk: &mut Walk) -> Result<()> {
        if !walk.functions.insert((format!(".{name}"), walk.is_silent)) {
            return Ok(());
        }
        let classes = self.runtime.state.classes();
        let methods = classes.filter_map(|class| {
            let method = class.methods.get(name)?;
            Some((class.name.clone(), method.clone()))
        });
        let methods: Vec<(String, Arc<Function>)> = methods.collect();
        for (class, method) in methods {
            self.walk_class(&class, walk);
            self.walk_callable(&method, Receiver::Unknown, walk)?;
        }
        let held = self.held_as(name);
        held.iter()
            .try_for_each(|function| self.walk_value(function, walk))
    }

    fn walk_callable(
        &mut self,
        function: &Function,
        receiver: Receiver,
        walk: &mut Walk,
    ) -> Result<()> {
        let parameters = names_of(&function.parameters);
        self.inside(parameters, receiver, walk, |query, walk| {
            query.walk_function_body(&function.body, walk)
        })
    }

    pub(super) fn walk_body(&mut self, function: &Function, walk: &mut Walk) -> Result<()> {
        self.walk_callable(function, Receiver::Outside, walk)
    }

    pub(super) fn walk_function_body(
        &mut self,
        body: &FunctionBody,
        walk: &mut Walk,
    ) -> Result<()> {
        match body {
            FunctionBody::Expression(expression) => self.walk_reads(expression, walk),
            FunctionBody::Block(statements) => self.walk_suite(statements, walk),
        }
    }

    pub(super) fn walk_suite(&mut self, statements: &[Stmt], walk: &mut Walk) -> Result<()> {
        let assigned = walk.assigned.len();
        let result = self.walk_statements(statements, walk);
        walk.assigned.truncate(assigned);
        result
    }

    fn walk_statements(&mut self, statements: &[Stmt], walk: &mut Walk) -> Result<()> {
        for statement in statements {
            self.deeper(|query| query.walk_statement(statement, walk))?;
            let known = walk.assigned.len();
            walk.finishes(statement);
            if walk.is_interrupted {
                self.keep_unshared(known, walk);
            }
        }
        Ok(())
    }

    fn keep_unshared(&mut self, known: usize, walk: &mut Walk) {
        for name in walk.assigned.split_off(known) {
            let key = NodeKey::variable(&name);
            self.record.shapes.insert(ShapeKey::rules_of(&key));
            if !self.may_be_set(&key) {
                walk.assigned.push(name);
            }
        }
    }

    fn walk_statement(&mut self, statement: &Stmt, walk: &mut Walk) -> Result<()> {
        match statement {
            Stmt::Assign { target, value } => {
                self.walk_target(target, walk)?;
                self.walk_reads(value, walk)
            }
            Stmt::ValueAssign { target, value } => self.silently(walk, |query, walk| {
                query.walk_target(target, walk)?;
                query.walk_reads(value, walk)
            }),
            Stmt::NullishValueAssign { target, value }
            | Stmt::TruthyValueAssign { target, value } => self.silently(walk, |query, walk| {
                query.walk_reads(target, walk)?;
                query.walk_reads(value, walk)
            }),
            Stmt::Expression(expression)
            | Stmt::Throw(expression)
            | Stmt::Return(Some(expression))
            | Stmt::Delete(expression) => self.walk_reads(expression, walk),
            Stmt::If {
                condition,
                consequent,
                alternate,
            } => {
                self.walk_reads(condition, walk)?;
                self.walk_suite(consequent, walk)?;
                match alternate {
                    Some(alternate) => self.walk_suite(slice::from_ref(&**alternate), walk),
                    None => Ok(()),
                }
            }
            Stmt::Block(body) => self.walk_statements(body, walk),
            Stmt::Defer(body) => self.walk_suite(body, walk),
            Stmt::Together(body) => {
                self.silently(walk, |query, walk| query.walk_statements(body, walk))
            }
            Stmt::For { .. }
            | Stmt::ForEntries { .. }
            | Stmt::While { .. }
            | Stmt::Repeat { .. }
            | Stmt::RepeatUntil { .. }
            | Stmt::RepeatAs { .. } => self.walk_repeated(statement, walk),
            Stmt::Try { .. } | Stmt::TryFinally { .. } => self.walk_tried(statement, walk),
            Stmt::Suppose { target, body } => self.walk_supposed(target.as_ref(), body, walk),
            Stmt::Solve { unknowns, goal } => self.walk_solved(unknowns, goal, walk),
            Stmt::Optimize {
                unknowns, value, ..
            } => self.walk_solved(unknowns, value, walk),
            Stmt::Theorem { proposition, .. } | Stmt::Example { proposition } => {
                self.silently(walk, |query, walk| query.walk_reads(proposition, walk))
            }
            Stmt::When { condition, body } => {
                self.walk_reads(condition, walk)?;
                self.walk_suite(body, walk)
            }
            Stmt::Function(function) => self.walk_inner(function, walk),
            Stmt::Class(class) => self.walk_inner_class(class, walk),
            Stmt::Return(None) | Stmt::Rethrow | Stmt::Declaration { .. } | Stmt::Pass => Ok(()),
        }
    }

    fn walk_supposed(
        &mut self,
        target: Option<&Expr>,
        body: &[Stmt],
        walk: &mut Walk,
    ) -> Result<()> {
        if let Some(target) = target {
            self.walk_target(target, walk)?;
        }
        let was_called = mem::replace(&mut walk.frame.is_called, true);
        let result = self.silently(walk, |query, walk| query.walk_suite(body, walk));
        walk.frame.is_called = was_called;
        result
    }

    fn walk_solved(&mut self, unknowns: &[Unknown], goal: &Expr, walk: &mut Walk) -> Result<()> {
        let assigned = walk.assigned.len();
        let result = self.silently(walk, |query, walk| {
            for unknown in unknowns {
                query.walk_target(&unknown.target, walk)?;
                query.walk_reads(&unknown.domain, walk)?;
            }
            for unknown in unknowns {
                walk.assigns(&unknown.target);
            }
            query.walk_reads(goal, walk)
        });
        walk.assigned.truncate(assigned);
        result
    }

    fn walk_inner(&mut self, function: &Function, walk: &mut Walk) -> Result<()> {
        let assigned = walk.assigned.len();
        walk.assigned.extend(function.name.clone());
        let result = self.walk_body(function, walk);
        walk.assigned.truncate(assigned);
        result
    }

    fn walk_inner_class(&mut self, class: &ClassDecl, walk: &mut Walk) -> Result<()> {
        let assigned = walk.assigned.len();
        walk.assigned.push(class.name.clone());
        let making = Making {
            class: class.name.clone(),
            parameters: names_of(&class.parameters),
            constructor: class.constructor.clone(),
            declared: Vec::new(),
        };
        let result = self.walk_new(making, walk).and_then(|()| {
            let mut methods = class.methods.iter();
            methods.try_for_each(|method| self.walk_callable(method, Receiver::Unknown, walk))
        });
        walk.assigned.truncate(assigned);
        result
    }

    fn walk_tried(&mut self, statement: &Stmt, walk: &mut Walk) -> Result<()> {
        let (Stmt::Try {
            body,
            parameter,
            catch,
        }
        | Stmt::TryFinally {
            body,
            parameter,
            catch,
            ..
        }) = statement
        else {
            return Ok(());
        };
        self.walk_suite(body, walk)?;
        walk.frame.binders.push(parameter.clone());
        let caught = self.walk_suite(catch, walk);
        walk.frame.binders.pop();
        caught?;
        match statement {
            Stmt::TryFinally { finally, .. } => self.walk_suite(finally, walk),
            _ => Ok(()),
        }
    }

    fn walk_repeated(&mut self, statement: &Stmt, walk: &mut Walk) -> Result<()> {
        let bound = walk.frame.binders.len();
        let result = match statement {
            Stmt::For {
                variable,
                iterable,
                body,
            } => self.walk_loop(iterable, slice::from_ref(variable), body, walk),
            Stmt::ForEntries {
                key,
                value,
                iterable,
                body,
            } => {
                walk.takes_whole(iterable, Extent::Own, false);
                self.walk_loop(iterable, &[key.clone(), value.clone()], body, walk)
            }
            Stmt::While { condition, body } | Stmt::RepeatUntil { body, condition } => {
                self.walk_loop(condition, &[], body, walk)
            }
            Stmt::Repeat { count, body } => self.walk_loop(count, &[], body, walk),
            Stmt::RepeatAs { count, name, body } => {
                self.walk_loop(count, slice::from_ref(name), body, walk)
            }
            _ => Ok(()),
        };
        walk.frame.binders.truncate(bound);
        result
    }

    fn walk_loop(
        &mut self,
        header: &Expr,
        binders: &[String],
        body: &[Stmt],
        walk: &mut Walk,
    ) -> Result<()> {
        self.walk_reads(header, walk)?;
        walk.frame.binders.extend(binders.iter().cloned());
        self.walk_suite(body, walk)
    }
}

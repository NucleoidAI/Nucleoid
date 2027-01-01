use std::sync::Arc;

use crate::expression::visit_children;
use crate::lang::ast::{ClassDecl, Expr, Function, FunctionBody, Parameter, Stmt};
use crate::reasoning::Stage;

const LIST_MUTATORS: [&str; 5] = ["push", "append", "pop", "shift", "sort"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Population {
    Grows,
    Shrinks,
}

impl Population {
    #[must_use]
    pub(crate) fn of_method(name: &str) -> Option<Self> {
        match name {
            "from" | "findOrCreate" => Some(Population::Grows),
            "remove" | "removeWhere" | "clear" => Some(Population::Shrinks),
            _ => None,
        }
    }
}

const ANY_PROPERTY: &str = "[]";

pub(crate) const WHOLE_READS: [&str; 2] = [ANY_PROPERTY, "Object"];

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Write {
    Name(String),
    Own {
        class: String,
        property: String,
    },
    Through {
        receiver: Arc<Expr>,
        property: String,
    },
    Anything,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Callee {
    Function(String),
    Method(String),
    Static { receiver: String, method: String },
    Passed(String),
}

#[derive(Debug, Default, Clone)]
pub(crate) struct Writes {
    pub places: Vec<Write>,
    pub calls: Vec<Callee>,
    pub mentions: Vec<String>,
    pub repeats: bool,
}

impl Writes {
    #[must_use]
    pub(crate) fn of_statement(statement: &Stmt) -> Self {
        let mut writes = Writes::default();
        writes.statement(statement);
        writes
    }

    #[must_use]
    pub(crate) fn of_statements(statements: &[Stmt]) -> Self {
        let mut writes = Writes::default();
        writes.suite(statements);
        writes
    }

    #[must_use]
    pub(crate) fn of_expression(expression: &Expr) -> Self {
        let mut writes = Writes::default();
        writes.expression(expression);
        writes
    }

    #[must_use]
    pub(crate) fn of_function(function: &Function) -> Self {
        let mut writes = Writes::default();
        writes.function(function);
        writes
    }

    pub(crate) fn absorb(&mut self, other: Writes) {
        self.places.extend(other.places);
        self.calls.extend(other.calls);
        self.mentions.extend(other.mentions);
        self.repeats |= other.repeats;
    }

    fn repeating(&mut self, walk: impl FnOnce(&mut Self)) {
        let calls = self.calls.len();
        walk(self);
        self.repeats |= self.calls.len() > calls;
    }

    fn suite(&mut self, statements: &[Stmt]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Assign { target, value }
            | Stmt::ValueAssign { target, value }
            | Stmt::NullishValueAssign { target, value }
            | Stmt::TruthyValueAssign { target, value } => {
                self.target(target);
                self.expression(value);
            }
            Stmt::Expression(expression)
            | Stmt::Throw(expression)
            | Stmt::Return(Some(expression)) => self.expression(expression),
            Stmt::If {
                condition,
                consequent,
                alternate,
            } => {
                self.expression(condition);
                self.suite(consequent);
                if let Some(alternate) = alternate {
                    self.statement(alternate);
                }
            }
            Stmt::Block(body) | Stmt::Defer(body) | Stmt::Together(body) => self.suite(body),
            Stmt::For { .. }
            | Stmt::ForEntries { .. }
            | Stmt::While { .. }
            | Stmt::Repeat { .. }
            | Stmt::RepeatUntil { .. }
            | Stmt::RepeatAs { .. } => self.repeating(|writes| writes.repeated(statement)),
            Stmt::Delete(target) => self.removal(target),
            Stmt::Try { body, catch, .. } => {
                self.suite(body);
                self.suite(catch);
            }
            Stmt::TryFinally {
                body,
                catch,
                finally,
                ..
            } => {
                self.suite(body);
                self.suite(catch);
                self.suite(finally);
            }
            Stmt::Suppose { .. }
            | Stmt::Solve { .. }
            | Stmt::Optimize { .. }
            | Stmt::When { .. }
            | Stmt::Theorem { .. }
            | Stmt::Example { .. } => self.settled(statement),
            Stmt::Function(function) => {
                self.places.extend(function.name.clone().map(Write::Name));
                self.repeating(|writes| writes.function(function));
            }
            Stmt::Class(class) => {
                self.places.push(Write::Name(class.name.clone()));
                self.repeating(|writes| writes.class(class));
            }
            Stmt::Return(None) | Stmt::Rethrow | Stmt::Declaration { .. } | Stmt::Pass => {}
        }
    }

    fn settled(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Suppose {
                target: Some(target),
                ..
            } => self.target(target),
            Stmt::Solve { unknowns, .. } | Stmt::Optimize { unknowns, .. } => {
                for unknown in unknowns {
                    self.expression(&unknown.domain);
                    self.target(&unknown.target);
                }
            }
            Stmt::When { condition, body } => {
                self.expression(condition);
                self.suite(body);
            }
            _ => {}
        }
    }

    fn class(&mut self, class: &ClassDecl) {
        self.scoped(&class.parameters, |writes| {
            *writes = Writes::of_constructor(&class.constructor);
        });
        for method in &class.methods {
            self.function(method);
        }
    }

    fn repeated(&mut self, statement: &Stmt) {
        match statement {
            Stmt::For { iterable, body, .. } | Stmt::ForEntries { iterable, body, .. } => {
                self.expression(iterable);
                self.suite(body);
            }
            Stmt::While { condition, body } | Stmt::RepeatUntil { body, condition } => {
                self.expression(condition);
                self.suite(body);
            }
            Stmt::Repeat { count, body } | Stmt::RepeatAs { count, body, .. } => {
                self.expression(count);
                self.suite(body);
            }
            _ => {}
        }
    }

    fn removal(&mut self, target: &Expr) {
        match target {
            Expr::Member { .. } => self.target(target),
            _ => self.places.push(Write::Anything),
        }
    }

    fn target(&mut self, target: &Expr) {
        let write = match target {
            Expr::Identifier(name) => Write::Name(name.clone()),
            Expr::Member { object, property } => match &**object {
                Expr::ClassRef(class) => Write::Own {
                    class: class.clone(),
                    property: property.clone(),
                },
                receiver => {
                    self.expression(receiver);
                    Write::Through {
                        receiver: Arc::new(receiver.clone()),
                        property: property.clone(),
                    }
                }
            },
            Expr::Index { object, index } => {
                self.expression(index);
                self.target(object);
                return;
            }
            Expr::List(items) => {
                for item in items {
                    self.target(item);
                }
                return;
            }
            _ => Write::Anything,
        };
        self.places.push(write);
    }

    fn expression(&mut self, expression: &Expr) {
        match expression {
            Expr::Identifier(name) => self.mentions.push(name.clone()),
            Expr::Member { property, .. } | Expr::Transitive { property, .. } => {
                self.mentions.push(property.clone());
                self.children(expression);
            }
            Expr::Pick { properties, .. } | Expr::TransitiveGroup { properties, .. } => {
                self.mentions.extend(properties.iter().cloned());
                self.children(expression);
            }
            Expr::Interpolated(_) | Expr::SpreadObject(_) => {
                self.mentions.push(ANY_PROPERTY.to_owned());
                self.children(expression);
            }
            Expr::Index { index, .. } => {
                match &**index {
                    Expr::Number(_) => {}
                    Expr::String(property) => self.mentions.push(property.clone()),
                    _ => self.mentions.push(ANY_PROPERTY.to_owned()),
                }
                self.children(expression);
            }
            Expr::Assign { target, value } => {
                if !matches!(&**target, Expr::Identifier(_)) {
                    self.target(target);
                }
                self.expression(value);
            }
            Expr::Delete(target) => self.removal(target),
            Expr::Call { callee, arguments } => {
                self.call(callee);
                for argument in arguments {
                    if let Expr::Identifier(name) = argument {
                        self.calls.push(Callee::Passed(name.clone()));
                    }
                    self.expression(argument);
                }
            }
            Expr::Function(function) => self.repeating(|writes| writes.function(function)),
            Expr::Destructured { body, .. } => self.repeating(|writes| writes.body(body)),
            Expr::Quantified { .. }
            | Expr::Counted { .. }
            | Expr::Plural { .. }
            | Expr::Consecutive { .. }
            | Expr::Elements { .. } => self.repeating(|writes| writes.children(expression)),
            Expr::Reason {
                stage: Stage::Ways, ..
            } => {}
            _ => self.children(expression),
        }
    }

    fn children(&mut self, expression: &Expr) {
        visit_children(expression, &mut |child| self.expression(child));
    }

    fn call(&mut self, callee: &Expr) {
        match callee {
            Expr::Identifier(name) => self.calls.push(Callee::Function(name.clone())),
            Expr::Member { object, property } => {
                self.expression(object);
                if LIST_MUTATORS.contains(&property.as_str()) {
                    self.target(object);
                }
                let method = property.clone();
                self.calls.push(match &**object {
                    Expr::Identifier(receiver) if Population::of_method(property).is_some() => {
                        let receiver = receiver.clone();
                        Callee::Static { receiver, method }
                    }
                    _ => Callee::Method(method),
                });
            }
            Expr::Function(function) => self.function(function),
            other => {
                self.expression(other);
                self.places.push(Write::Anything);
            }
        }
    }

    fn function(&mut self, function: &Function) {
        self.scoped(&function.parameters, |writes| writes.body(&function.body));
    }

    fn scoped(&mut self, parameters: &[Parameter], walk: impl FnOnce(&mut Self)) {
        let mut inner = Writes::default();
        walk(&mut inner);
        inner.places.retain(|write| {
            let mut parameters = parameters.iter();
            !matches!(write, Write::Name(name) if parameters.any(|own| own.name == *name))
        });
        self.absorb(inner);
    }

    fn body(&mut self, body: &FunctionBody) {
        match body {
            FunctionBody::Expression(expression) => self.expression(expression),
            FunctionBody::Block(statements) => self.suite(statements),
        }
    }

    #[must_use]
    pub(crate) fn of_constructor(statements: &[Stmt]) -> Self {
        let mut writes = Writes::default();
        for statement in statements {
            match statement {
                Stmt::Assign {
                    target: Expr::Member { object, .. },
                    value,
                } if matches!(&**object, Expr::This) => writes.expression(value),
                other => writes.statement(other),
            }
        }
        writes
    }
}

#[cfg(test)]
mod tests;

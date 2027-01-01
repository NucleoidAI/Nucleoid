//! Executable statement kinds, each with its own module and type.
//!
//! [`Nuc`] is the closed enum that dispatches each statement's execution.
//!
//! Each kind follows the same four-phase lifecycle:
//!
//! | phase | what it does |
//! | --- | --- |
//! | [`Nuc::before`] | prepare the node's expressions — freezing `.value` reads |
//! | [`Nuc::run`] | carry the statement out, reporting what it read |
//! | [`Nuc::graph`] | file the node and wire its edges |
//! | [`Nuc::after`] | wake whatever read what the node just wrote |
//!
//! [`Scope`] carries local and instance context, while
//! [`NodeKind`](crate::graph::NodeKind) classifies statements filed in the
//! dependency graph.

pub mod block;
pub mod class;
pub mod delete;
pub mod expression;
pub mod function;
pub mod object;
pub mod optimize;
pub mod property;
pub mod repeat;
pub mod repeat_as;
pub mod repeat_until;
pub mod solve;
pub mod suppose;
pub mod theorem;
pub mod throw;
pub mod together;
pub mod r#try;
pub mod value_assign;
pub mod variable;
pub mod when;

#[path = "for.rs"]
pub mod r#for;
#[path = "if.rs"]
pub mod r#if;
#[path = "let.rs"]
pub mod r#let;
#[path = "return.rs"]
pub mod r#return;
#[path = "while.rs"]
pub mod r#while;

mod filing;
mod guarded_value_assign;
mod place;
mod search;

use indexmap::IndexSet;

use crate::error::{Error, Result};
use crate::graph::NodeKey;
use crate::lang::ast::{Direction, Expr, Stmt, Unknown};
use crate::lang::evaluation::{Flow, Observed, TrackingMode};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

use block::Block;
use class::Class;
use delete::Delete;
use expression::Expression;
use r#for::For;
use function::Function;
use guarded_value_assign::Guard;
use r#if::If;
use r#let::Let;
use optimize::Optimize;
use property::{Owner, Property};
use repeat::Repeat;
use repeat_as::RepeatAs;
use repeat_until::RepeatUntil;
use r#return::Return;
use solve::Solve;
use suppose::Suppose;
use theorem::Theorem;
use throw::Throw;
use together::Together;
use r#try::Try;
use value_assign::ValueAssign;
use variable::Variable;
use when::When;
use r#while::While;

const MAX_ITERATIONS: usize = 100_000;

/// What [`Nuc::run`] produced: the value or `return` it ended with, and the
/// dependency keys recorded during execution.
#[derive(Debug)]
pub struct Outcome {
    pub flow: Flow,
    pub dependencies: IndexSet<NodeKey>,
}

impl Outcome {
    #[must_use]
    pub fn value(value: Value) -> Self {
        Outcome {
            flow: Flow::Normal(value),
            dependencies: IndexSet::new(),
        }
    }

    #[must_use]
    pub fn null() -> Self {
        Outcome::value(Value::Null)
    }

    #[must_use]
    pub fn flow(flow: Flow) -> Self {
        Outcome {
            flow,
            dependencies: IndexSet::new(),
        }
    }
}

/// A statement in the executable form stored by the graph.
#[derive(Debug, Clone)]
pub enum Nuc {
    Let(Let),
    Variable(Variable),
    Property(Property),
    Class(Class),
    Block(Block),
    If(If),
    For(For),
    While(While),
    Repeat(Repeat),
    RepeatUntil(RepeatUntil),
    RepeatAs(RepeatAs),
    Function(Function),
    Return(Return),
    Throw(Throw),
    Delete(Delete),
    Expression(Expression),
    Try(Try),
    /// `a: int` — a type without a definition.
    Declaration,
    Pass,
    Suppose(Suppose),
    ValueAssign(ValueAssign),
    Solve(Solve),
    Optimize(Optimize),
    Together(Together),
    Theorem(Theorem),
    When(When),
}

impl Nuc {
    /// Builds a statement node, using its scope to distinguish local,
    /// variable and property assignments.
    pub fn convert(runtime: &mut Runtime, scope: &mut Scope, statement: &Stmt) -> Result<Nuc> {
        Ok(match statement {
            Stmt::Assign { target, value } => Nuc::assignment(runtime, scope, target, value)?,
            Stmt::ValueAssign { target, value } => value_assignment(runtime, scope, target, value)?,
            Stmt::NullishValueAssign { target, value } => nullish(runtime, scope, target, value)?,
            Stmt::TruthyValueAssign { target, value } => truthy(runtime, scope, target, value)?,
            Stmt::Expression(expression) => Nuc::Expression(Expression::new(expression.clone())),
            Stmt::If {
                condition,
                consequent,
                alternate,
            } => if_statement(condition, consequent, alternate.as_deref()),
            Stmt::Block(statements) => Nuc::Block(Block::new(statements.clone())),
            Stmt::Defer(_) => return Err(deferred_registration_error()),
            Stmt::Together(statements) => Nuc::Together(Together::new(statements.clone())),
            Stmt::Class(declaration) => Nuc::Class(Class::new(declaration.clone())),
            Stmt::Function(function) => Nuc::Function(Function::new(function.clone())),
            Stmt::For {
                variable,
                iterable,
                body,
            } => Nuc::For(For::new(variable.clone(), iterable.clone(), body.clone())),
            Stmt::ForEntries {
                key,
                value,
                iterable,
                body,
            } => for_entries(key, value, iterable, body),
            Stmt::While { condition, body } => while_loop(condition, body),
            Stmt::Repeat { count, body } => Nuc::Repeat(Repeat::new(count.clone(), body.clone())),
            Stmt::RepeatUntil { body, condition } => repeat_until(body, condition),
            Stmt::RepeatAs { count, name, body } => repeat_as(count, name, body),
            Stmt::Return(value) => Nuc::Return(Return::new(value.clone())),
            Stmt::Throw(exception) => Nuc::Throw(Throw::new(exception.clone())),
            Stmt::Rethrow => return Err(runtime.rethrown()),
            Stmt::Delete(target) => Nuc::Delete(Delete::new(target.clone())),
            Stmt::Try {
                body,
                parameter,
                catch,
            } => Nuc::Try(Try::new(body.clone(), parameter.clone(), catch.clone())),
            Stmt::TryFinally {
                body,
                parameter,
                catch,
                finally,
            } => try_finally(body, parameter, catch, finally),
            Stmt::Declaration { .. } => Nuc::Declaration,
            Stmt::Pass => Nuc::Pass,
            Stmt::Suppose { target, body } => suppose(target.as_ref(), body),
            Stmt::Solve { unknowns, goal } => solve(unknowns, goal),
            Stmt::Optimize {
                direction,
                unknowns,
                value,
            } => optimize(*direction, unknowns, value),
            Stmt::Theorem { name, proposition } => theorem(name, proposition),
            Stmt::When { condition, body } => Nuc::When(When::new(statement, condition, body)),
            Stmt::Example { proposition } => example(proposition),
        })
    }

    /// Which kind of assignment this is. Only names already bound as locals —
    /// parameters, loop variables — stay local; everything else is a state
    /// assignment, so a block can define what the statements after it depend on.
    fn assignment(
        runtime: &mut Runtime,
        scope: &mut Scope,
        target: &Expr,
        value: &Expr,
    ) -> Result<Nuc> {
        Ok(match target {
            Expr::Version { .. } => return Err(Error::type_error("State versions are read-only")),
            Expr::Identifier(name) => {
                if scope.has(name) || scope.assigned_by_enclosing(name) {
                    Nuc::Let(Let::new(name.clone(), value.clone()))
                } else {
                    if !scope.is_root() {
                        scope.record_assignment(name);
                    }
                    Nuc::Variable(Variable::new(name.clone(), value.clone()))
                }
            }

            Expr::Member { object, property } => {
                if let Expr::ClassRef(class) = object.as_ref() {
                    if scope.instance().is_some_and(|instance| {
                        runtime.property_rule_is_overridden(class, instance, property)
                    }) {
                        return Ok(Nuc::Pass);
                    }
                    if scope.instance().is_none() {
                        if !runtime.state.has_class(class) {
                            return Err(Error::not_defined(class));
                        }
                        return Ok(Nuc::Property(Property::new(
                            Owner::Class(class.clone()),
                            property.clone(),
                            value.clone(),
                        )));
                    }
                }

                let base = runtime.evaluate(object, scope)?;

                match base {
                    Value::Object(id) => {
                        runtime.ensure_writable(&id)?;
                        let assignment =
                            Property::new(Owner::Object(id), property.clone(), value.clone());
                        Nuc::Property(match object.as_ref() {
                            Expr::ClassRef(class) => assignment.with_receiver(class),
                            _ => assignment,
                        })
                    }
                    Value::Class(class) => Nuc::Property(Property::new(
                        Owner::Class(class),
                        property.clone(),
                        value.clone(),
                    )),
                    Value::Undefined | Value::Null => {
                        return Err(Error::not_defined(object.describe()));
                    }
                    other => {
                        return Err(Error::type_error(format!(
                            "Cannot assign '{property}' on {}",
                            other.type_name()
                        )));
                    }
                }
            }

            Expr::This => return Err(Error::type_error("Cannot assign to 'this'")),

            other => return Err(Error::syntax(format!("Cannot assign to {other}"))),
        })
    }

    /// Prepares expressions before execution.
    pub fn before(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<()> {
        match self {
            Nuc::Variable(node) => node.before(runtime, scope),
            Nuc::Property(node) => node.before(runtime, scope),
            Nuc::If(node) => node.before(runtime, scope),
            Nuc::When(node) => node.before(runtime, scope),
            _ => Ok(()),
        }
    }

    /// Executes the statement and records its dependencies.
    pub fn run(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        match self {
            Nuc::Let(node) => node.run(runtime, scope),
            Nuc::Variable(node) => node.run(runtime, scope),
            Nuc::Property(node) => node.run(runtime, scope),
            Nuc::Class(node) => node.run(runtime, scope),
            Nuc::Block(node) => node.run(runtime, scope),
            Nuc::If(node) => node.run(runtime, scope),
            Nuc::For(node) => node.run(runtime, scope),
            Nuc::While(node) => node.run(runtime, scope),
            Nuc::Repeat(node) => node.run(runtime, scope),
            Nuc::RepeatUntil(node) => node.run(runtime, scope),
            Nuc::RepeatAs(node) => node.run(runtime, scope),
            Nuc::Function(node) => node.run(runtime, scope),
            Nuc::Return(node) => node.run(runtime, scope),
            Nuc::Throw(node) => node.run(runtime, scope),
            Nuc::Delete(node) => node.run(runtime, scope),
            Nuc::Expression(node) => node.run(runtime, scope),
            Nuc::Try(node) => node.run(runtime, scope),
            Nuc::Declaration => Err(Error::reference("Missing definition")),
            Nuc::Pass => Ok(Outcome::null()),
            Nuc::Suppose(node) => node.run(runtime, scope),
            Nuc::ValueAssign(node) => node.run(runtime, scope),
            Nuc::Solve(node) => node.run(runtime, scope),
            Nuc::Optimize(node) => node.run(runtime, scope),
            Nuc::Together(node) => node.run(runtime, scope),
            Nuc::Theorem(node) => node.run(runtime, scope),
            Nuc::When(node) => node.run(runtime, scope),
        }
    }

    /// Files the node and wires edges to its dependencies. Kinds that hold no
    /// standing declaration do nothing.
    pub fn graph(&self, runtime: &mut Runtime, dependencies: IndexSet<NodeKey>) -> Result<()> {
        self.graph_observed(runtime, dependencies, Observed::default())
    }

    pub(crate) fn graph_observed(
        &self,
        runtime: &mut Runtime,
        dependencies: IndexSet<NodeKey>,
        observed: Observed,
    ) -> Result<()> {
        match self {
            Nuc::Variable(node) => node.graph_observed(runtime, dependencies, observed),
            Nuc::Property(node) => node.graph_observed(runtime, dependencies, observed),
            Nuc::Class(node) => node.graph(runtime),
            Nuc::Block(node) => node.graph_observed(runtime, dependencies, observed),
            Nuc::If(node) => node.graph_observed(runtime, dependencies, observed),
            Nuc::Function(node) => node.graph(runtime),
            Nuc::ValueAssign(node) => node.graph(runtime),
            Nuc::When(node) => node.graph(runtime),
            _ => Ok(()),
        }
    }

    /// Whether this node reads `source` only at fixed history positions of its
    /// own class receiver. Only such edges may close a cycle.
    pub(crate) fn anchors_on(&self, source: &NodeKey) -> bool {
        matches!(self, Nuc::Property(property) if property.anchors_on(source))
    }

    /// Wakes everything that read what this node wrote.
    /// A kind whose key nothing can read has nothing to wake.
    pub fn after(&self, runtime: &mut Runtime) -> Result<()> {
        match self {
            Nuc::Variable(node) => node.after(runtime),
            Nuc::Property(node) => node.after(runtime),
            Nuc::Class(node) => node.after(runtime),
            Nuc::Function(node) => node.after(runtime),
            Nuc::ValueAssign(node) => node.after(runtime),
            Nuc::When(node) => {
                node.after(runtime);
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

fn deferred_registration_error() -> Error {
    Error::syntax("Deferred suite requires an executable statement block")
}

fn nullish(runtime: &mut Runtime, scope: &mut Scope, target: &Expr, value: &Expr) -> Result<Nuc> {
    guarded_value_assign::convert(runtime, scope, target, value, Guard::Nullish)
}

fn truthy(runtime: &mut Runtime, scope: &mut Scope, target: &Expr, value: &Expr) -> Result<Nuc> {
    guarded_value_assign::convert(runtime, scope, target, value, Guard::Truthy)
}

fn value_assignment(
    runtime: &mut Runtime,
    scope: &mut Scope,
    target: &Expr,
    value: &Expr,
) -> Result<Nuc> {
    let (assignment, _) = runtime.with_tracking(TrackingMode::Isolated, |runtime| {
        Nuc::assignment(runtime, scope, target, value)
    })?;

    match assignment {
        Nuc::Property(Property {
            owner: Owner::Class(_),
            ..
        }) => Err(Error::type_error(
            "Cannot use ':=' on a class-level property",
        )),
        Nuc::Pass => Ok(Nuc::Pass),
        assignment => Ok(Nuc::ValueAssign(ValueAssign::new(assignment))),
    }
}

fn if_statement(condition: &Expr, consequent: &[Stmt], alternate: Option<&Stmt>) -> Nuc {
    Nuc::If(If::new(
        condition.clone(),
        consequent.to_vec(),
        alternate.cloned().map(Box::new),
    ))
}

fn for_entries(key: &str, value: &str, iterable: &Expr, body: &[Stmt]) -> Nuc {
    Nuc::For(For {
        value: Some(value.to_owned()),
        ..For::new(key.to_owned(), iterable.clone(), body.to_vec())
    })
}

fn while_loop(condition: &Expr, body: &[Stmt]) -> Nuc {
    Nuc::While(While::new(condition.clone(), body.to_vec()))
}

fn repeat_until(body: &[Stmt], condition: &Expr) -> Nuc {
    Nuc::RepeatUntil(RepeatUntil::new(body.to_vec(), condition.clone()))
}

fn repeat_as(count: &Expr, name: &str, body: &[Stmt]) -> Nuc {
    Nuc::RepeatAs(RepeatAs::new(count.clone(), name, body))
}

fn suppose(target: Option<&Expr>, body: &[Stmt]) -> Nuc {
    Nuc::Suppose(Suppose::new(target.cloned(), body.to_vec()))
}

fn solve(unknowns: &[Unknown], goal: &Expr) -> Nuc {
    Nuc::Solve(Solve::new(unknowns.to_vec(), goal.clone()))
}

fn optimize(direction: Direction, unknowns: &[Unknown], value: &Expr) -> Nuc {
    Nuc::Optimize(Optimize::new(direction, unknowns.to_vec(), value.clone()))
}

fn theorem(name: &str, proposition: &Expr) -> Nuc {
    Nuc::Theorem(Theorem::new(name.to_string(), proposition.clone()))
}

fn example(proposition: &Expr) -> Nuc {
    Nuc::Theorem(Theorem::example(proposition.clone()))
}

fn try_finally(body: &[Stmt], parameter: &str, catch: &[Stmt], finally: &[Stmt]) -> Nuc {
    Nuc::Try(Try {
        finally: Some(finally.to_vec()),
        ..Try::new(body.to_vec(), parameter.to_owned(), catch.to_vec())
    })
}

fn run_iteration(
    runtime: &mut Runtime,
    scope: &mut Scope,
    statements: &[Stmt],
) -> Result<Option<Outcome>> {
    runtime.spend_step()?;
    runtime.enter_imperative();
    let result = runtime.execute_all(statements, scope);
    runtime.leave_imperative();
    Ok(match result? {
        flow @ Flow::Return(_) => Some(Outcome::flow(flow)),
        Flow::Normal(_) => None,
    })
}

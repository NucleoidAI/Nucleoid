//! For loops execute once over a source snapshot rather than being filed as
//! standing declarations.

use crate::error::{Error, Result};
use crate::lang::ast::{Expr, Stmt};
use crate::lang::evaluation::Flow;
use crate::nuc::Outcome;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

#[derive(Debug, Clone)]
pub struct For {
    pub variable: String,
    pub value: Option<String>,
    pub array: Expr,
    pub statements: Vec<Stmt>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Header<'h> {
    pub(super) variable: &'h str,
    pub(super) value: Option<&'h str>,
    pub(super) array: &'h Expr,
}

impl For {
    #[must_use]
    pub fn new(variable: String, array: Expr, statements: Vec<Stmt>) -> Self {
        For {
            variable,
            value: None,
            array,
            statements,
        }
    }

    pub fn run(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let header = Header {
            variable: &self.variable,
            value: self.value.as_deref(),
            array: &self.array,
        };
        header
            .each(runtime, scope, |runtime, scope| {
                runtime.execute_all(&self.statements, scope)
            })
            .map(Outcome::flow)
    }
}

impl Header<'_> {
    pub(super) fn each(
        self,
        runtime: &mut Runtime,
        scope: &mut Scope,
        body: impl FnMut(&mut Runtime, &mut Scope) -> Result<Flow>,
    ) -> Result<Flow> {
        match self.value {
            None => {
                let items = self.iterate(runtime, scope)?;
                let bind = |frame: &mut Scope, item| frame.declare(self.variable, item);
                repeat(runtime, scope, items, bind, body)
            }
            Some(value) => {
                let entries = self.entries(runtime, scope)?;
                let bind = |frame: &mut Scope, (key, entry)| {
                    frame.declare(self.variable, Value::String(key));
                    frame.declare(value, entry);
                };
                repeat(runtime, scope, entries, bind, body)
            }
        }
    }

    fn entries(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Vec<(String, Value)>> {
        let Value::Object(id) = runtime.evaluate(self.array, scope)? else {
            return Err(Error::type_error(format!(
                "{} is not an object",
                self.array
            )));
        };

        Ok(runtime
            .state
            .object(&id)
            .map(|object| {
                object
                    .properties
                    .iter()
                    .filter(|(_, value)| !value.is_undefined())
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Snapshot class instances, registered instances in a list, or a string's
    /// Unicode scalars. Plain values in a list are still skipped.
    fn iterate(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Vec<Value>> {
        let value = runtime.evaluate(self.array, scope)?;

        Ok(match value {
            Value::Class(name) => runtime
                .state
                .class(&name)
                .map(|class| class.instances.clone())
                .unwrap_or_default()
                .into_iter()
                .map(Value::Object)
                .collect(),
            Value::List(items) => items
                .into_iter()
                .filter(|item| match item {
                    Value::Object(id) => runtime
                        .state
                        .object(id)
                        .and_then(|object| object.class.as_ref())
                        .is_some(),
                    _ => false,
                })
                .collect(),
            Value::String(text) => text
                .chars()
                .map(|character| Value::String(character.to_string()))
                .collect(),
            _ => {
                return Err(Error::type_error(format!("{} is not iterable", self.array)));
            }
        })
    }
}

fn repeat<T>(
    runtime: &mut Runtime,
    scope: &mut Scope,
    snapshot: Vec<T>,
    bind: impl Fn(&mut Scope, T),
    mut body: impl FnMut(&mut Runtime, &mut Scope) -> Result<Flow>,
) -> Result<Flow> {
    for item in snapshot {
        runtime.spend_step()?;
        scope.push();
        bind(scope, item);
        runtime.enter_imperative();
        let result = body(runtime, scope);
        runtime.leave_imperative();
        scope.pop();

        if let Flow::Return(value) = result? {
            return Ok(Flow::Return(value));
        }
    }

    Ok(Flow::Normal(Value::Null))
}

//! Raising a value, which rolls the transaction back to where it is caught.

use crate::error::{Error, Result};
use crate::lang::ast::Expr;
use crate::nuc::Outcome;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

#[derive(Debug, Clone)]
pub struct Throw {
    pub exception: Expr,
}

impl Throw {
    #[must_use]
    pub fn new(exception: Expr) -> Self {
        Throw { exception }
    }

    pub fn run(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        Err(runtime.thrown(&self.exception, scope))
    }
}

impl Runtime {
    #[must_use]
    pub(crate) fn thrown(&mut self, exception: &Expr, scope: &mut Scope) -> Error {
        match self.evaluate(exception, scope) {
            Ok(value) => Error::thrown(value),
            Err(error) => error,
        }
    }
}

/// The value a `catch` binds. Positions are deliberately left out: this text is
/// part of the language's behaviour and is compared against in programs.
pub(crate) fn caught(error: &Error) -> Value {
    match error.thrown_value() {
        Some(value) => value.clone(),
        None => Value::String(format!("{}: {}", error.kind().as_str(), error.message())),
    }
}

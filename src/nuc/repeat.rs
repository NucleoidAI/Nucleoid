use crate::error::{Error, Result};
use crate::lang::ast::{Expr, Stmt};
use crate::nuc::{self, MAX_ITERATIONS, Outcome};
use crate::number;
use crate::runtime::Runtime;
use crate::scope::Scope;

#[derive(Debug, Clone)]
pub struct Repeat {
    count: Expr,
    statements: Vec<Stmt>,
}

impl Repeat {
    #[must_use]
    pub(crate) fn new(count: Expr, statements: Vec<Stmt>) -> Self {
        Repeat { count, statements }
    }

    pub(crate) fn run(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let iterations = iterations(&self.count, runtime, scope)?;

        for _ in 0..iterations {
            if let Some(returned) = nuc::run_iteration(runtime, scope, &self.statements)? {
                return Ok(returned);
            }
        }

        Ok(Outcome::null())
    }
}

pub(super) fn iterations(count: &Expr, runtime: &mut Runtime, scope: &mut Scope) -> Result<usize> {
    let (value, _) = runtime.evaluate_condition(count, scope)?;
    let iterations = number::repetitions(value.to_number());
    if iterations > MAX_ITERATIONS {
        return Err(Error::type_error("Repeat count is too large"));
    }
    Ok(iterations)
}

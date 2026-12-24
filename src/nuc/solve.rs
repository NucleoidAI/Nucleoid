use crate::error::{Error, Result};
use crate::lang::ast::{Expr, Unknown};
use crate::nuc::{MAX_ITERATIONS, Outcome, search};
use crate::runtime::Runtime;
use crate::scope::Scope;

#[derive(Debug, Clone)]
pub struct Solve {
    unknowns: Vec<Unknown>,
    goal: Expr,
}

impl Solve {
    #[must_use]
    pub(crate) fn new(unknowns: Vec<Unknown>, goal: Expr) -> Self {
        Solve { unknowns, goal }
    }

    #[inline(never)]
    pub(crate) fn run(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let domains = search::domains(&self.unknowns, runtime, scope)?;
        for candidates in search::combinations(&domains) {
            let assignments = search::assignments(&self.unknowns, &candidates)?;
            let reached = runtime.trial(&assignments, scope, |runtime, scope| {
                let (reached, _) = runtime.evaluate_condition(&self.goal, scope)?;
                Ok(reached.truthy())
            })?;
            if reached == Some(true) {
                return search::assign(&assignments, runtime, scope).map(Outcome::value);
            }
        }
        let unsolved = search::found_none("solve", &self.unknowns);
        Err(Error::type_error(if search::leaves_untried(&domains) {
            format!("{unsolved} in {MAX_ITERATIONS} trials")
        } else {
            unsolved
        }))
    }
}

#[cfg(test)]
mod tests;

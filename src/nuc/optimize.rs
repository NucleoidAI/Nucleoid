use crate::error::{Error, Result};
use crate::lang::ast::array::Extreme;
use crate::lang::ast::{Direction, Expr, Unknown};
use crate::nuc::{MAX_ITERATIONS, Outcome, search};
use crate::runtime::Runtime;
use crate::scope::Scope;

#[derive(Debug, Clone)]
pub struct Optimize {
    direction: Direction,
    unknowns: Vec<Unknown>,
    value: Expr,
}

impl Optimize {
    #[must_use]
    pub(crate) fn new(direction: Direction, unknowns: Vec<Unknown>, value: Expr) -> Self {
        Optimize {
            direction,
            unknowns,
            value,
        }
    }

    #[inline(never)]
    pub(crate) fn run(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let word = self.direction.as_str();
        let domains = search::domains(&self.unknowns, runtime, scope)?;
        if search::leaves_untried(&domains) {
            return Err(Error::type_error(format!(
                "{word} tries at most {MAX_ITERATIONS} combinations"
            )));
        }
        let mut best = Extreme::new(self.direction);
        for candidates in search::combinations(&domains) {
            let assignments = search::assignments(&self.unknowns, &candidates)?;
            let settled = runtime.trial(&assignments, scope, |runtime, scope| {
                runtime.evaluate_settled(&self.value, scope)
            })?;
            let Some(value) = settled else {
                continue;
            };
            if value.is_nullish() || best.offer(assignments, value).is_err() {
                return Err(Error::type_error(format!(
                    "{} is not comparable",
                    self.value.describe()
                )));
            }
        }
        match best.into_item() {
            Some(assignments) => search::assign(&assignments, runtime, scope).map(Outcome::value),
            None => Err(Error::type_error(search::found_none(word, &self.unknowns))),
        }
    }
}

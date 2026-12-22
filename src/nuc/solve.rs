use std::num::NonZeroUsize;

use crate::error::{Error, Result};
use crate::lang::ast::{Expr, Stmt, Unknown, literal};
use crate::lang::evaluation::Flow;
use crate::nuc::{MAX_ITERATIONS, Outcome};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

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

    pub(crate) fn run(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let domains = self.domains(runtime, scope)?;
        for candidates in (0..MAX_ITERATIONS).map_while(|trial| combination(&domains, trial)) {
            let assignments = self.assignments(&candidates)?;
            if runtime.reaches_goal(&assignments, &self.goal, scope)? {
                return assign(&assignments, runtime, scope).map(Outcome::value);
            }
        }
        let unsolved = self.unsolved();
        let untried = combination(&domains, MAX_ITERATIONS);
        Err(Error::type_error(match untried {
            Some(_) => format!("{unsolved} in {MAX_ITERATIONS} trials"),
            None => unsolved,
        }))
    }

    fn domains(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Vec<Vec<Value>>> {
        runtime.with_isolated_reads(|runtime| {
            self.unknowns
                .iter()
                .map(|unknown| {
                    let candidates = runtime.members(&unknown.domain, scope)?;
                    Ok(candidates.unwrap_or_default())
                })
                .collect()
        })
    }

    fn assignments(&self, candidates: &[&Value]) -> Result<Vec<Stmt>> {
        debug_assert_eq!(self.unknowns.len(), candidates.len());
        self.unknowns
            .iter()
            .zip(candidates)
            .map(|(unknown, candidate)| {
                Ok(Stmt::ValueAssign {
                    target: unknown.target.clone(),
                    value: literal::snapshot(candidate)?,
                })
            })
            .collect()
    }

    fn unsolved(&self) -> String {
        let plural = if self.unknowns.len() > 1 { "s" } else { "" };
        let targets = self
            .unknowns
            .iter()
            .map(|unknown| unknown.target.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        format!("solve found no value{plural} for {targets}")
    }
}

fn combination(domains: &[Vec<Value>], trial: usize) -> Option<Vec<&Value>> {
    let mut remaining = trial;
    let mut candidates = Vec::with_capacity(domains.len());
    for domain in domains.iter().rev() {
        let size = NonZeroUsize::new(domain.len())?;
        candidates.push(domain.get(remaining % size)?);
        remaining /= size;
    }
    candidates.reverse();
    (remaining == 0).then_some(candidates)
}

fn assign(assignments: &[Stmt], runtime: &mut Runtime, scope: &mut Scope) -> Result<Value> {
    let mut assigned = |assignment: &Stmt| match runtime.execute(assignment, scope)? {
        Flow::Normal(value) | Flow::Return(value) => Ok(value),
    };
    match assignments {
        [assignment] => assigned(assignment),
        _ => assignments
            .iter()
            .map(assigned)
            .collect::<Result<Vec<_>>>()
            .map(Value::List),
    }
}

impl Runtime {
    fn reaches_goal(
        &mut self,
        assignments: &[Stmt],
        goal: &Expr,
        scope: &mut Scope,
    ) -> Result<bool> {
        self.spend_step()?;
        self.hypothetically(
            scope,
            |runtime, scope| {
                runtime.execute_all(assignments, scope)?;
                let (reached, _) = runtime.evaluate_condition(goal, scope)?;
                Ok(reached.truthy())
            },
            |_, reached| match reached {
                Err(error) if error.thrown_value().is_some() => Ok(false),
                reached => reached,
            },
        )
    }
}

#[cfg(test)]
mod tests;

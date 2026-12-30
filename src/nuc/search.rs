use std::num::NonZeroUsize;

use crate::error::Result;
use crate::lang::ast::{Stmt, Unknown, literal};
use crate::lang::evaluation::Flow;
use crate::nuc::MAX_ITERATIONS;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

pub(super) fn domains(
    unknowns: &[Unknown],
    runtime: &mut Runtime,
    scope: &mut Scope,
) -> Result<Vec<Vec<Value>>> {
    runtime.with_isolated_reads(|runtime| {
        unknowns
            .iter()
            .map(|unknown| {
                let candidates = runtime.members(&unknown.domain, scope)?;
                Ok(candidates.unwrap_or_default())
            })
            .collect()
    })
}

#[must_use]
pub(super) fn combination(domains: &[Vec<Value>], trial: usize) -> Option<Vec<&Value>> {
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

pub(super) fn combinations(domains: &[Vec<Value>]) -> impl Iterator<Item = Vec<&Value>> {
    (0..MAX_ITERATIONS).map_while(|trial| combination(domains, trial))
}

#[must_use]
pub(super) fn leaves_untried(domains: &[Vec<Value>]) -> bool {
    combination(domains, MAX_ITERATIONS).is_some()
}

pub(super) fn assignments(unknowns: &[Unknown], candidates: &[&Value]) -> Result<Vec<Stmt>> {
    debug_assert_eq!(unknowns.len(), candidates.len());
    unknowns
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

pub(super) fn assign(
    assignments: &[Stmt],
    runtime: &mut Runtime,
    scope: &mut Scope,
) -> Result<Value> {
    runtime.as_one_change(|runtime| {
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
    })
}

#[must_use]
pub(super) fn found_none(word: &str, unknowns: &[Unknown]) -> String {
    let plural = if unknowns.len() > 1 { "s" } else { "" };
    let targets = unknowns
        .iter()
        .map(|unknown| unknown.target.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    format!("{word} found no value{plural} for {targets}")
}

impl Runtime {
    pub(super) fn trial<T>(
        &mut self,
        assignments: &[Stmt],
        scope: &mut Scope,
        read: impl FnOnce(&mut Self, &mut Scope) -> Result<T>,
    ) -> Result<Option<T>> {
        self.spend_step()?;
        self.hypothetically(
            scope,
            |runtime, scope| {
                runtime.as_one_change(|runtime| runtime.execute_all(assignments, scope))?;
                runtime.settle_events()?;
                read(runtime, scope)
            },
            |_, outcome| match outcome {
                Err(error) if error.thrown_value().is_some() => Ok(None),
                outcome => outcome.map(Some),
            },
        )
    }
}

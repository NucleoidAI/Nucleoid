use std::collections::HashSet;

use crate::error::{Error, Result};
use crate::lang::ast::{Expr, Quantifier};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

pub(super) const CONSECUTIVE: &str = "consecutive";

const MIN_NAMES: usize = 2;

pub(super) fn binds_runs(binders: &[String]) -> bool {
    let mut seen = HashSet::with_capacity(binders.len());
    binders.len() >= MIN_NAMES && binders.iter().all(|binder| seen.insert(binder.as_str()))
}

fn decisive(quantifier: Quantifier) -> Option<bool> {
    match quantifier {
        Quantifier::All => Some(false),
        Quantifier::Any => Some(true),
        Quantifier::None
        | Quantifier::The
        | Quantifier::Most
        | Quantifier::Distinct
        | Quantifier::Equal
        | Quantifier::First
        | Quantifier::Last
        | Quantifier::Count
        | Quantifier::One => None,
    }
}

impl Runtime {
    pub(super) fn evaluate_consecutive(&mut self, node: &Expr, scope: &mut Scope) -> Result<Value> {
        let Expr::Consecutive {
            quantifier,
            binders,
            collection,
            condition,
        } = node
        else {
            return Err(Error::not_a_quantifier(node));
        };
        let decisive = match decisive(*quantifier) {
            Some(decisive) if binds_runs(binders) => decisive,
            _ => return Err(Error::not_a_quantifier(node)),
        };
        let Some(members) = self.members(collection, scope)? else {
            return Ok(Value::Undefined);
        };
        for run in members.windows(binders.len()) {
            if self.run_holds(binders, run, condition, scope)? == decisive {
                return Ok(Value::Bool(decisive));
            }
        }
        Ok(Value::Bool(!decisive))
    }

    fn run_holds(
        &mut self,
        binders: &[String],
        run: &[Value],
        condition: &Expr,
        scope: &mut Scope,
    ) -> Result<bool> {
        debug_assert_eq!(binders.len(), run.len());
        self.spend_step()?;
        scope.push();
        for (binder, member) in binders.iter().zip(run) {
            scope.declare(binder.as_str(), member.clone());
        }
        let value = self.evaluate(condition, scope);
        scope.pop();
        Ok(value?.truthy())
    }
}

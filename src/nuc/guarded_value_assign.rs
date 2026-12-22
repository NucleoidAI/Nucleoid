use crate::error::Result;
use crate::lang::ast::Expr;
use crate::nuc::Nuc;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy)]
pub(super) enum Guard {
    Nullish,
    Truthy,
}

impl Guard {
    fn takes(self, value: &Value) -> bool {
        match self {
            Self::Nullish => value.is_nullish(),
            Self::Truthy => value.truthy(),
        }
    }
}

pub(super) fn convert(
    runtime: &mut Runtime,
    scope: &mut Scope,
    target: &Expr,
    value: &Expr,
    guard: Guard,
) -> Result<Nuc> {
    runtime.with_isolated_reads(|runtime| {
        let prepared = if matches!(target, Expr::Identifier(_)) {
            None
        } else {
            let assignment = Nuc::value_assignment(runtime, scope, target, value.clone())?;
            if matches!(assignment, Nuc::Pass) {
                return Ok(assignment);
            }
            if let Nuc::ValueAssign(action) = &assignment {
                if let Nuc::Property(property) = action.assignment.as_ref() {
                    property.check_name()?;
                }
            }
            Some(assignment)
        };

        if !guard.takes(&runtime.evaluate(target, scope)?) {
            return Ok(Nuc::Pass);
        }

        match prepared {
            Some(assignment) => Ok(assignment),
            None => Nuc::value_assignment(runtime, scope, target, value.clone()),
        }
    })
}

#[cfg(test)]
mod tests;

use nucleoid::lang::ast::{Expr, Stmt};
use nucleoid::statement;

use super::listed;
use crate::fault::statement_starts;

#[must_use]
pub(super) fn note(code: &str) -> Option<String> {
    let claims = listed(idle_claims(code))?;
    Some(format!(
        "This states nothing: {claims}. A constraint is `if any Room.temp > 40: throw \"too hot\"`. A question is `all r in Room: r.temp > 10`, on the last line."
    ))
}

fn idle_claims(code: &str) -> Vec<String> {
    let starts = statement_starts(code).into_iter().map(|(_, start)| start);
    let starts: Vec<usize> = starts.collect();
    let ends = starts.iter().skip(1).copied().chain([code.len()]);
    let statements = starts.iter().zip(ends).filter_map(|(start, end)| {
        let statement = code.get(*start..end)?.trim();
        is_idle(statement, end == code.len()).then(|| format!("`{statement}`"))
    });
    statements.collect()
}

fn is_idle(statement: &str, is_last: bool) -> bool {
    let Ok(program) = statement::compile(statement) else {
        return false;
    };
    match program.statements.as_slice() {
        [Stmt::Expression(expression)] => {
            reads_class(expression) || (!is_last && is_claim(expression))
        }
        _ => false,
    }
}

fn is_claim(expression: &Expr) -> bool {
    matches!(
        expression,
        Expr::Binary { .. } | Expr::Logical { .. } | Expr::Quantified { .. } | Expr::Counted { .. }
    )
}

fn reads_class(expression: &Expr) -> bool {
    match expression {
        Expr::ClassRef(_) => true,
        Expr::Member { object, .. } => reads_class(object),
        Expr::Unary { operand, .. } => reads_class(operand),
        Expr::Binary { left, right, .. } | Expr::Logical { left, right, .. } => {
            reads_class(left) || reads_class(right)
        }
        _ => false,
    }
}

use super::{Direction, Expr, Stmt};
use crate::error::Error;

#[must_use]
pub(crate) fn excluded(statement: &Stmt) -> Option<&'static str> {
    Some(match statement {
        Stmt::Assign {
            value: Expr::Enum(_),
            ..
        } => "'enum'",
        Stmt::Assign { .. }
        | Stmt::ValueAssign { .. }
        | Stmt::NullishValueAssign { .. }
        | Stmt::TruthyValueAssign { .. }
        | Stmt::Expression(_)
        | Stmt::If { .. }
        | Stmt::For { .. }
        | Stmt::ForEntries { .. }
        | Stmt::Repeat { .. }
        | Stmt::RepeatAs { .. }
        | Stmt::Throw(_)
        | Stmt::Rethrow
        | Stmt::Pass => return None,
        Stmt::Block(_) => "a block",
        Stmt::Defer(_) => "'defer'",
        Stmt::Together(_) => "'together'",
        Stmt::Class(_) => "'class'",
        Stmt::Function(_) => "a function declaration",
        Stmt::While { .. } => "'while'",
        Stmt::RepeatUntil { .. } => "a repeat-until loop",
        Stmt::Return(_) => "'return'",
        Stmt::Delete(_) => "'delete'",
        Stmt::Try { .. } | Stmt::TryFinally { .. } => "'try'",
        Stmt::Declaration { .. } => "a typed declaration",
        Stmt::Suppose { .. } => "'suppose'",
        Stmt::Solve { .. } => "'solve'",
        Stmt::Optimize {
            direction: Direction::Maximize,
            ..
        } => "'maximize'",
        Stmt::Optimize {
            direction: Direction::Minimize,
            ..
        } => "'minimize'",
        Stmt::Theorem { .. } => "'theorem'",
        Stmt::When { .. } => "an event rule",
        Stmt::Example { .. } => "'example'",
    })
}

#[must_use]
pub(crate) fn refusal(name: &str) -> Error {
    Error::syntax(format!("Cannot use {name} inside together"))
}

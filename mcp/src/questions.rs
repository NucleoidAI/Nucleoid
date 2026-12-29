use nucleoid::lang::ast::Stmt;
use nucleoid::statement;

use crate::fault::statement_starts;

#[must_use]
pub(crate) fn only_asks(code: &str) -> bool {
    statement::compile(code).is_ok_and(|program| {
        program
            .statements
            .iter()
            .all(|statement| matches!(statement, Stmt::Expression(_)))
    })
}

#[must_use]
pub(crate) fn last_question(code: &str) -> Option<&str> {
    let (_, start) = *statement_starts(code).last()?;
    code.get(start..).filter(|statement| only_asks(statement))
}

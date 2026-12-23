use std::fmt;

use super::Shown;
use crate::lang::ast::Expr;
use crate::lang::ast::consecutive::CONSECUTIVE;
use crate::lang::ast::generator::join;

impl Shown<'_> {
    pub(super) fn consecutive(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Expr::Consecutive {
            quantifier,
            binders,
            collection,
            condition,
        } = self.expression
        else {
            return Ok(());
        };
        write!(
            f,
            "({} {CONSECUTIVE} {} in {}:{})",
            quantifier.as_str(),
            join(binders),
            self.inner(collection),
            self.inner(condition)
        )
    }
}

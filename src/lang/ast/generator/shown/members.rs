use std::fmt;

use super::Shown;
use crate::lang::ast::Expr;

impl Shown<'_> {
    pub(super) fn conditional_member(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Expr::ConditionalMember { value, condition } = self.expression else {
            return Ok(());
        };
        let value = Shown {
            expression: value,
            mode: self.mode,
        };
        write!(f, "{value} if {}", self.inner(condition))
    }
}

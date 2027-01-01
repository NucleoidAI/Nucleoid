use std::fmt;

use super::Shown;
use crate::lang::ast::{Expr, ForClause};

impl<'a> Shown<'a> {
    pub(super) fn elements(
        self,
        f: &mut fmt::Formatter<'_>,
        element: &'a Expr,
        clauses: &'a [ForClause],
    ) -> fmt::Result {
        fmt::Display::fmt(&self.inner(element), f)?;
        for clause in clauses {
            let collection = self.inner(&clause.collection);
            write!(f, " for {} in {collection}", clause.binder)?;
            for condition in &clause.conditions {
                write!(f, " if {}", self.inner(condition))?;
            }
        }
        Ok(())
    }
}

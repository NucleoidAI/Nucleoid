use std::fmt;

use super::Shown;
use crate::lang::ast::plural::THOSE;
use crate::lang::ast::{BinderGroup, Expr};

impl<'a> Shown<'a> {
    pub(super) fn plural(
        self,
        f: &mut fmt::Formatter<'_>,
        groups: &'a [BinderGroup],
        condition: &'a Expr,
    ) -> fmt::Result {
        write!(f, "({THOSE} ")?;
        for (index, group) in groups.iter().enumerate() {
            if index > 0 {
                f.write_str(",")?;
            }
            write!(f, "{} in {}", group.binder, self.inner(&group.collection))?;
        }
        write!(f, ":{})", self.inner(condition))
    }
}

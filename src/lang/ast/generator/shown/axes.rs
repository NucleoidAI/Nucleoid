use std::fmt;

use super::Shown;
use crate::lang::ast::{Axis, Expr, VersionSelector};

pub(super) fn bare(object: &Expr) -> bool {
    match object {
        Expr::Identifier(_)
        | Expr::ClassRef(_)
        | Expr::This
        | Expr::Super(_)
        | Expr::Index { .. }
        | Expr::Slice { .. }
        | Expr::SteppedSlice { .. }
        | Expr::Subscript { .. }
        | Expr::Call { .. }
        | Expr::Pick { .. }
        | Expr::List(_) => true,
        Expr::Member { property, .. } => property != "null",
        Expr::Version { selector, .. } => !matches!(selector, VersionSelector::Index(_)),
        _ => false,
    }
}

impl<'a> Shown<'a> {
    pub(super) fn bounds(
        self,
        f: &mut fmt::Formatter<'_>,
        parts: &[Option<&'a Expr>],
    ) -> fmt::Result {
        for (position, part) in parts.iter().enumerate() {
            if position > 0 {
                f.write_str(":")?;
            }
            if let Some(part) = part {
                write!(f, "{}", self.inner(part))?;
            }
        }
        Ok(())
    }

    pub(super) fn subscript(
        self,
        f: &mut fmt::Formatter<'_>,
        object: &'a Expr,
        axes: &'a [Axis],
    ) -> fmt::Result {
        if bare(object) {
            write!(f, "{}[", self.grouped(object))?;
        } else {
            write!(f, "({})[", self.inner(object))?;
        }
        for (position, axis) in axes.iter().enumerate() {
            if position > 0 {
                f.write_str(",")?;
            }
            match axis {
                Axis::Index(index) => write!(f, "{}", self.inner(index))?,
                Axis::Slice { start, end } => {
                    self.bounds(f, &[start.as_deref(), end.as_deref()])?;
                }
                Axis::SteppedSlice { start, end, step } => {
                    self.bounds(f, &[start.as_deref(), end.as_deref(), step.as_deref()])?;
                }
            }
        }
        f.write_str("]")
    }
}

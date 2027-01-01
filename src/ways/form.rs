use crate::lang::ast::Expr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    Constant,
    Reference,
    Operation,
    Whole,
    Nothing,
}

impl Form {
    #[must_use]
    pub(super) fn of(expression: &Expr) -> Self {
        match expression {
            Expr::Null | Expr::Bool(_) | Expr::Number(_) | Expr::String(_) | Expr::Regex(_) => {
                Form::Constant
            }
            Expr::Identifier(_)
            | Expr::Member { .. }
            | Expr::This
            | Expr::ClassRef(_)
            | Expr::ObjectRef(_) => Form::Reference,
            Expr::Unary { .. }
            | Expr::Logical { .. }
            | Expr::Conditional { .. }
            | Expr::Binary { .. }
            | Expr::Quantified { .. } => Form::Operation,
            Expr::Template(_)
            | Expr::Interpolated(_)
            | Expr::Super(_)
            | Expr::Transitive { .. }
            | Expr::TransitiveGroup { .. }
            | Expr::Pick { .. }
            | Expr::Version { .. }
            | Expr::Index { .. }
            | Expr::Slice { .. }
            | Expr::SteppedSlice { .. }
            | Expr::Subscript { .. }
            | Expr::Call { .. }
            | Expr::ConditionalMember { .. }
            | Expr::List(_)
            | Expr::ObjectLiteral(_)
            | Expr::SpreadObject(_)
            | Expr::Function(_)
            | Expr::Destructured { .. }
            | Expr::Assign { .. }
            | Expr::Delete(_)
            | Expr::Reason { .. }
            | Expr::Depth { .. }
            | Expr::Path { .. }
            | Expr::Combine { .. }
            | Expr::Union { .. }
            | Expr::Xor { .. }
            | Expr::Model
            | Expr::Counted { .. }
            | Expr::Plural { .. }
            | Expr::Consecutive { .. }
            | Expr::Elements { .. }
            | Expr::Of { .. }
            | Expr::Enum(_) => Form::Whole,
            Expr::Throw(_) => Form::Nothing,
        }
    }
}

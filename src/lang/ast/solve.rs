use super::Expr;

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub struct Unknown {
    pub target: Expr,
    pub domain: Expr,
}

impl Unknown {
    #[must_use]
    pub(crate) fn new(target: Expr, domain: Expr) -> Self {
        Unknown { target, domain }
    }
}

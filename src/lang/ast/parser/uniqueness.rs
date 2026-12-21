use super::Parser;
use crate::lang::ast::Quantifier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Uniqueness {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_uniqueness(&self) -> bool {
        self.mentions_opener(Quantifier::One.as_str())
    }

    pub(super) fn uniqueness_at(&self, offset: usize) -> bool {
        self.run.uniqueness == Uniqueness::Read && self.opener_at(offset, Quantifier::One.as_str())
    }
}

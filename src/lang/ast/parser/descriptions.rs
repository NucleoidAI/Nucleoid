use super::Parser;
use crate::lang::ast::Quantifier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Descriptions {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_descriptions(&self) -> bool {
        self.mentions_opener(Quantifier::The.as_str())
    }

    pub(super) fn description_at(&self, offset: usize) -> bool {
        self.run.descriptions == Descriptions::Read
            && self.opener_at(offset, Quantifier::The.as_str())
    }
}

use super::Parser;
use crate::lang::ast::Quantifier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tallies {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_tallies(&self) -> bool {
        self.mentions_opener(Quantifier::Count.as_str())
    }

    pub(super) fn tally_at(&self, offset: usize) -> bool {
        self.run.tallies == Tallies::Read && self.opener_at(offset, Quantifier::Count.as_str())
    }
}

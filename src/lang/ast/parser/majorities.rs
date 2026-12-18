use super::Parser;
use crate::lang::ast::Quantifier;
use crate::lang::ast::counting::{self, Counting};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Majorities {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_majorities(&self) -> bool {
        self.mentions_opener(Quantifier::Most.as_str())
    }

    pub(super) fn majority_at(&self, offset: usize) -> bool {
        self.run.majorities == Majorities::Read
            && self.opener_at(offset, Quantifier::Most.as_str())
            && !self.completes_at_most(offset)
    }

    fn completes_at_most(&self, offset: usize) -> bool {
        (self.position + offset)
            .checked_sub(1)
            .and_then(|before| counting::words(&self.tokens, before))
            .is_some_and(|(counting, _)| counting == Counting::AtMost)
    }
}

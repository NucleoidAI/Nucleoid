use super::Parser;
use crate::lang::ast::Quantifier;

const ORDINALS: [Quantifier; 2] = [Quantifier::First, Quantifier::Last];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ordinals {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_ordinals(&self) -> bool {
        ORDINALS
            .into_iter()
            .any(|ordinal| self.mentions_opener(ordinal.as_str()))
    }

    pub(super) fn ordinal_at(&self, offset: usize) -> Option<Quantifier> {
        if self.run.ordinals == Ordinals::Accepted {
            return None;
        }
        ORDINALS
            .into_iter()
            .find(|ordinal| self.opener_at(offset, ordinal.as_str()))
    }
}

pub(super) fn is_ordinal(word: &str) -> bool {
    ORDINALS.into_iter().any(|ordinal| ordinal.as_str() == word)
}

use super::Parser;
use crate::error::Result;
use crate::lang::ast::{Expr, Quantifier};

const EQUAL: &str = "equal";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Equals {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_equals(&self) -> bool {
        self.mentions_qualified(EQUAL)
    }

    pub(super) fn equal_at(&self, offset: usize) -> bool {
        self.run.equals == Equals::Read && self.qualified_at(offset, EQUAL)
    }

    pub(super) fn equal_quantified(&mut self) -> Result<Option<Expr>> {
        if !self.equal_at(0) {
            return Ok(None);
        }
        self.tentative_quantified(|parser, start| parser.qualified_prefix(start, Quantifier::Equal))
    }
}

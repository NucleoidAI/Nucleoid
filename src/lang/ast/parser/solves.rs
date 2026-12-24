use super::Parser;
use super::consecutives::Consecutives;
use super::control::is_identifier;
use super::searches::Header;
use crate::error::Result;
use crate::lang::ast::Stmt;

pub(super) const SOLVE: &str = "solve";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Solves {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_solves(&self) -> bool {
        self.mentions_search(SOLVE)
    }

    pub(super) fn solve_statement(&mut self) -> Result<Option<Stmt>> {
        if self.run.solves != Solves::Read || !is_identifier(self.peek(), SOLVE) {
            return Ok(None);
        }
        let Some(unknowns) = self.search_unknowns() else {
            return Ok(None);
        };
        if self.run.consecutives == Consecutives::Accepted {
            self.solve_header = Header::Complete;
        }
        let goal = self.expression()?;
        Ok(Some(Stmt::Solve { unknowns, goal }))
    }
}

#[cfg(test)]
mod tests;

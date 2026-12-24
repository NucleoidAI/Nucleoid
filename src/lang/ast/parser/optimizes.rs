use super::Parser;
use super::control::is_identifier;
use super::searches::Header;
use crate::error::Result;
use crate::lang::ast::lexer::Token;
use crate::lang::ast::{Direction, Stmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Optimizes {
    Accepted,
    Read,
}

pub(super) fn direction(token: &Token) -> Option<Direction> {
    Direction::ALL
        .into_iter()
        .find(|direction| is_identifier(token, direction.as_str()))
}

impl Parser {
    pub(super) fn mentions_optimizes(&self) -> bool {
        Direction::ALL
            .into_iter()
            .any(|direction| self.mentions_search(direction.as_str()))
    }

    pub(super) fn optimize_statement(&mut self) -> Result<Option<Stmt>> {
        if self.run.optimizes != Optimizes::Read {
            return Ok(None);
        }
        let Some(direction) = direction(self.peek()) else {
            return Ok(None);
        };
        let Some(unknowns) = self.search_unknowns() else {
            return Ok(None);
        };
        self.solve_header = Header::Complete;
        let value = self.expression()?;
        Ok(Some(Stmt::Optimize {
            direction,
            unknowns,
            value,
        }))
    }
}

#[cfg(test)]
mod tests;

use super::Parser;
use super::control::is_identifier;
use super::expression::PathTarget;
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Token};
use crate::lang::ast::{Stmt, Unknown};

const SOLVE: &str = "solve";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Solves {
    Accepted,
    Read,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Header {
    Absent,
    Complete,
}

fn roots_target(token: &Token) -> bool {
    matches!(
        token,
        Token::Identifier(_) | Token::ClassRef(_) | Token::Keyword(Keyword::This)
    )
}

impl Parser {
    pub(super) fn mentions_solves(&self) -> bool {
        self.tokens.windows(2).any(|tokens| {
            matches!(tokens, [word, root]
                if is_identifier(&word.token, SOLVE) && roots_target(&root.token))
        }) || self.templates_mention(SOLVE)
    }

    pub(super) fn solve_statement(&mut self) -> Result<Option<Stmt>> {
        if self.run.solves != Solves::Read || !is_identifier(self.peek(), SOLVE) {
            return Ok(None);
        }
        let Some(unknowns) =
            self.tentative_prefix(|parser| &mut parser.solve_prefixes, Self::unknowns)
        else {
            return Ok(None);
        };
        self.solve_header = Header::Complete;
        let goal = self.expression()?;
        Ok(Some(Stmt::Solve { unknowns, goal }))
    }

    fn unknowns(&mut self, start: usize) -> Option<Vec<Unknown>> {
        self.position = start + 1;
        let mut unknowns = vec![self.unknown()?];
        while self.eat(&Token::Comma) {
            unknowns.push(self.unknown()?);
        }
        if !self.owns_colon() {
            return None;
        }
        self.advance();
        Some(unknowns)
    }

    fn unknown(&mut self) -> Option<Unknown> {
        if !roots_target(self.peek()) {
            return None;
        }
        let target = self.postfix().ok()?;
        if PathTarget::of(&target) != PathTarget::Plain || !self.eat_keyword(Keyword::In) {
            return None;
        }
        let domain = self.clause_expression().ok()?;
        Some(Unknown::new(target, domain))
    }
}

#[cfg(test)]
mod tests;

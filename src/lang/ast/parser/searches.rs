use super::Parser;
use super::control::is_identifier;
use super::expression::PathTarget;
use super::optimizes::direction;
use super::solves::SOLVE;
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Token};
use crate::lang::ast::{Direction, Stmt, Unknown};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Header {
    Absent,
    Complete,
}

pub(super) fn search_word(token: &Token) -> Option<&'static str> {
    if is_identifier(token, SOLVE) {
        return Some(SOLVE);
    }
    direction(token).map(Direction::as_str)
}

pub(super) fn roots_target(token: &Token) -> bool {
    matches!(
        token,
        Token::Identifier(_) | Token::ClassRef(_) | Token::Keyword(Keyword::This)
    )
}

impl Parser {
    pub(super) fn mentions_search(&self, word: &str) -> bool {
        self.tokens.windows(2).any(|tokens| {
            matches!(tokens, [first, root]
                if is_identifier(&first.token, word) && roots_target(&root.token))
        }) || self.templates_mention(word)
    }

    pub(super) fn search_statement(&mut self) -> Result<Option<Stmt>> {
        self.refuse_search()?;
        if let Some(solved) = self.solve_statement()? {
            return Ok(Some(solved));
        }
        match self.optimize_statement()? {
            None => match self.theorem_statement()? {
                None => self.example_statement(),
                theorem => Ok(theorem),
            },
            optimized => Ok(optimized),
        }
    }

    pub(super) fn search_unknowns(&mut self) -> Option<Vec<Unknown>> {
        self.tentative_prefix(|parser| &mut parser.search_prefixes, Self::unknowns)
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

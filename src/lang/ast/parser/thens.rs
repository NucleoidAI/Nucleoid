mod level;
mod marking;
#[cfg(test)]
mod tests;

use std::mem;

use super::control::{REPEAT, WHILE, is_identifier};
use super::cursor::{between, holds};
use super::is_assignment::Branches;
use super::run::Run;
use super::{EVERY_INSIDE_IF, Parser, furthest};
use crate::error::{Error, Position, Result};
use crate::lang::ast::lexer::{Keyword, Spanned, Token};
use crate::lang::ast::{Expr, Stmt};
use level::Place;
use marking::{Marks, Word};

const THEN: &str = "then";

const ELSE: Token = Token::Keyword(Keyword::Else);

const LOOPS: [&str; 2] = [WHILE, REPEAT];

const ASSIGNED_CONDITION: &str = "Expected '==' but found '='";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Reading {
    #[default]
    Accepted,
    Marked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Opener {
    Colon,
    Then,
}

#[derive(Debug)]
pub(super) enum Alternate {
    Condition,
    Block(Vec<Stmt>),
}

#[derive(Debug, Default)]
pub(super) struct Thens {
    reading: Reading,
    marks: Marks,
    elifs: Vec<Position>,
    pub(super) begun: bool,
}

impl Thens {
    pub(super) fn new(elifs: Vec<Position>) -> Self {
        Thens {
            elifs,
            ..Self::default()
        }
    }

    pub(super) fn restarted(&self) -> Self {
        Self::new(self.elifs.clone())
    }

    pub(super) fn within(&self, span: (Position, Position)) -> Self {
        Self::new(between(&self.elifs, span).to_vec())
    }

    pub(super) fn choose(&self, accepted: Error, marked: Error) -> Error {
        if !self.begun {
            return accepted;
        }
        let precedes_word = matches!(
            marked.message().as_str(),
            EVERY_INSIDE_IF | ASSIGNED_CONDITION
        );
        if precedes_word || marked.position().is_none() {
            marked
        } else {
            furthest(accepted, marked)
        }
    }
}

pub fn clause_tokens(source: &str) -> Result<Vec<Spanned>> {
    let mut parser = Parser::from_source(source)?;
    let mut marks = parser.clause_marks();
    marks
        .words
        .retain(|_, word| word.place == Place::Statement && !word.may_be_name);
    parser.write_words(&marks);
    Ok(parser.tokens)
}

impl Parser {
    pub(super) fn marks_thens(&mut self) -> bool {
        debug_assert_eq!(self.thens.reading, Reading::Accepted);
        if !self.mentions_then() {
            return false;
        }
        self.mark_thens();
        !self.thens.marks.words.is_empty() || self.templates_mention(THEN)
    }

    fn mentions_then(&self) -> bool {
        self.tokens
            .iter()
            .any(|spanned| is_identifier(&spanned.token, THEN))
            || self.templates_mention(THEN)
    }

    pub(super) fn inherit_thens(&mut self, outer: &Thens) {
        if outer.reading == Reading::Marked {
            self.mark_thens();
        }
    }

    fn mark_thens(&mut self) {
        let marks = self.clause_marks();
        self.write_words(&marks);
        self.thens.reading = Reading::Marked;
        self.thens.marks = marks;
    }

    fn clause_marks(&mut self) -> Marks {
        self.position = 0;
        let run = mem::replace(&mut self.run, Run::OPTIMIZED);
        let marks = marking::marks(self);
        self.run = run;
        marks
    }

    fn write_words(&mut self, marks: &Marks) {
        for word in marks.words.values() {
            if let Some(spanned) = self.tokens.get_mut(word.index) {
                debug_assert!(is_identifier(&spanned.token, THEN));
                spanned.token = Token::Then;
            }
        }
    }

    pub(super) fn owns_then(&self, offset: usize, keyword: Keyword) -> bool {
        self.peek_at(offset) == &Token::Keyword(keyword)
            && self
                .thens
                .marks
                .words
                .contains_key(&(self.position + offset))
    }

    pub(super) fn follows_clause(&self, index: usize) -> bool {
        self.thens.marks.alternates.contains(&index)
    }

    pub(super) fn chains(&self, opener: Opener) -> bool {
        self.owns_then(0, Keyword::Else)
            || opener == Opener::Then
                && self.spells_elif(self.position)
                && self.peek_at(1) != &Token::Colon
                && !self.has_indented_body(1)
    }

    fn spells_elif(&self, index: usize) -> bool {
        self.tokens
            .get(index)
            .is_some_and(|spanned| holds(&self.thens.elifs, spanned.position))
    }

    pub(super) fn begin_condition(&mut self) -> Result<()> {
        let word = self
            .position
            .checked_sub(1)
            .and_then(|owner| self.thens.marks.words.get(&owner));
        let Some(&Word { assignment, .. }) = word else {
            return Ok(());
        };
        self.thens.begun = true;
        match assignment.and_then(|sign| self.tokens.get(sign)) {
            Some(sign) => Err(Error::syntax(ASSIGNED_CONDITION).at(sign.position)),
            None => Ok(()),
        }
    }

    pub(super) fn opener(&mut self) -> Opener {
        if self.eat(&Token::Then) {
            Opener::Then
        } else {
            Opener::Colon
        }
    }

    pub(super) fn check_loop_header(&mut self) -> Result<()> {
        let begins_loop = LOOPS.iter().any(|word| is_identifier(self.peek(), word));
        if begins_loop && self.owns_then(1, Keyword::If) {
            return Err(self.loop_header_error());
        }
        Ok(())
    }

    fn loop_header_error(&mut self) -> Error {
        self.advance();
        let header = self
            .clause_expression()
            .and_then(|_| self.expect(&Token::Colon));
        match header {
            Ok(()) => self.error(format!("Unexpected {}", Token::Colon.describe())),
            Err(error) => error,
        }
    }

    fn expect_then(&mut self) -> Result<()> {
        if is_identifier(self.peek(), THEN) {
            return Err(self.error(format!("Unexpected {}", self.peek().describe())));
        }
        self.expect(&Token::Then)
    }

    pub(super) fn bare_alternate(&mut self, alternate: usize) -> Result<Alternate> {
        let Some(line_end) = self.line_before_block(alternate) else {
            return self.suite_body().map(Alternate::Block);
        };
        let start = self.position;
        if self.reads_direct_condition(alternate) {
            return Ok(Alternate::Condition);
        }
        let braced = self.check(&Token::LeftBrace);
        let block = self.suite_body()?;
        if self.position < line_end {
            self.position = start;
            return Ok(Alternate::Condition);
        }
        if self.position == line_end && !braced {
            self.skip_newlines();
            return Err(self.error(format!("Unexpected {}", self.peek().describe())));
        }
        Ok(Alternate::Block(block))
    }

    fn line_before_block(&self, alternate: usize) -> Option<usize> {
        self.thens
            .marks
            .lines_before_blocks
            .get(&alternate)
            .copied()
    }

    fn reads_direct_condition(&mut self, alternate: usize) -> bool {
        let start = mem::replace(&mut self.position, alternate);
        let condition = self.tentative_prefix(
            |parser| &mut parser.direct_conditions,
            |parser, _| {
                parser.position = start;
                parser.clause_expression().ok()?;
                (parser.has_indented_suite(0) || parser.has_indented_body(0)).then_some(())
            },
        );
        self.position = start;
        condition.is_some()
    }

    pub(super) fn then_conditional(&mut self, branches: Branches) -> Result<Expr> {
        self.advance();
        self.begin_condition()?;
        let condition = self.unreserved(Self::clause_expression)?;
        self.expect_then()?;
        let consequent = self.branch(branches, |parser| parser.consequent(branches))?;
        let alternate = if self.chains(Opener::Then) {
            self.nested_expression(|parser| parser.then_conditional(branches))?
        } else if self.eat(&ELSE) {
            self.alternate(branches)?
        } else {
            return Err(self.error(format!(
                "Expected 'else' but found {}",
                self.peek().describe()
            )));
        };
        Ok(Expr::Conditional {
            condition: Box::new(condition),
            consequent: Box::new(consequent),
            alternate: Box::new(alternate),
        })
    }
}

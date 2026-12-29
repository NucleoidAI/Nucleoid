use super::StageReadings;
use crate::error::{Error, Position, Result};
use crate::lang::ast::Stmt;
use crate::lang::ast::lexer::{Spanned, Token};
use crate::lang::ast::parser::control::is_identifier;
use crate::lang::ast::parser::run::Run;
use crate::lang::ast::parser::searches::Header;
use crate::lang::ast::parser::thens::Thens;
use crate::lang::ast::parser::{Parser, furthest};

const THEOREM: &str = "theorem";

const HEADER_TOKENS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::lang::ast::parser) enum Theorems {
    Accepted,
    Read,
}

#[derive(Debug)]
pub(super) struct Start {
    tokens: Vec<Spanned>,
    thens: Thens,
}

impl Parser {
    pub(super) fn theorem_start(&self) -> Option<Start> {
        self.mentions_theorems().then(|| Start {
            tokens: self.tokens.clone(),
            thens: self.thens.restarted(),
        })
    }

    fn mentions_theorems(&self) -> bool {
        self.tokens
            .windows(HEADER_TOKENS)
            .any(|tokens| header_name(tokens).is_some())
            || self.templates_mention(THEOREM)
    }

    pub(super) fn attempt_theorems<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        start: Start,
        accepted: Error,
    ) -> Result<T> {
        *self = Parser {
            tokens: start.tokens,
            line_breaks: line_breaks.to_vec(),
            stage_readings: StageReadings::default(),
            solve_header: Header::Absent,
            thens: start.thens,
            run: Run::ACCEPTED.with_theorems(Theorems::Read),
            ..self.renewed()
        };
        self.attempt_passes(parse, line_breaks)
            .map_err(|read| theorem_error(accepted, read))
    }

    pub(in crate::lang::ast::parser) fn theorem_statement(&mut self) -> Result<Option<Stmt>> {
        if self.run.theorems != Theorems::Read {
            return Ok(None);
        }
        let header = self
            .tokens
            .get(self.position..self.position + HEADER_TOKENS);
        let Some(name) = header.and_then(header_name).map(str::to_owned) else {
            return Ok(None);
        };
        self.position += HEADER_TOKENS;
        let proposition = self.expression()?;
        Ok(Some(Stmt::Theorem { name, proposition }))
    }
}

fn header_name(tokens: &[Spanned]) -> Option<&str> {
    let [word, name, colon] = tokens else {
        return None;
    };
    let opens = is_identifier(&word.token, THEOREM) && colon.token == Token::Colon;
    match &name.token {
        Token::Identifier(identifier) if opens => Some(identifier.as_str()),
        _ => None,
    }
}

fn theorem_error(accepted: Error, read: Error) -> Error {
    if read.position().is_none() {
        read
    } else {
        furthest(accepted, read)
    }
}

use std::collections::BTreeSet;
use std::mem;

use super::start::Start;
use crate::error::{Error, Position, Result};
use crate::lang::ast::lexer::{Spanned, Token};
use crate::lang::ast::parser::control::is_identifier;
use crate::lang::ast::parser::cursor::between;
use crate::lang::ast::parser::run::Run;
use crate::lang::ast::parser::{Parser, furthest};
use crate::lang::ast::{EVENT_PLACE, Stmt};

const WHEN: &str = "when";
const UNTIL: &str = "until";
const THEN: &str = "then";
const RETURN_IN_EVENT: &str = "Cannot use 'return' inside an event rule";
const EVERY_INSIDE_WHEN: &str = "Use all instead of every inside when";

#[derive(Debug, Default)]
pub(in crate::lang::ast::parser) struct Whens {
    rules: BTreeSet<usize>,
    refused: Option<Error>,
    in_suite: bool,
}

impl Whens {
    fn reading(rules: BTreeSet<usize>) -> Self {
        Whens {
            rules,
            ..Whens::default()
        }
    }

    fn refuse(&mut self, error: Error) -> Error {
        self.refused.get_or_insert(error).clone()
    }

    fn choose(&mut self, accepted: Error, read: Error) -> Error {
        self.refused
            .take()
            .unwrap_or_else(|| furthest(read, accepted))
    }

    pub(in crate::lang::ast::parser) fn enter_body(&mut self) -> bool {
        mem::take(&mut self.in_suite)
    }

    pub(in crate::lang::ast::parser) fn leave_body(&mut self, in_suite: bool) {
        self.in_suite = in_suite;
    }
}

impl Parser {
    pub(super) fn event_start(&self) -> Option<Start> {
        self.event_words().next().map(|_| self.start())
    }

    pub(super) fn attempt_events<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        start: Start,
        accepted: Error,
    ) -> Result<T> {
        self.restart(start, line_breaks, Run::ACCEPTED);
        let rules = self.event_lines(line_breaks);
        if rules.is_empty() {
            return Err(accepted);
        }
        self.whens = Whens::reading(rules);
        self.attempt_statements(parse, line_breaks)
            .map_err(|read| self.whens.choose(accepted, read))
    }

    fn event_lines(&self, line_breaks: &[Position]) -> BTreeSet<usize> {
        self.event_words()
            .filter(|&index| !self.has_accepted_reading(index, line_breaks))
            .collect()
    }

    fn event_words(&self) -> impl Iterator<Item = usize> {
        self.tokens
            .iter()
            .enumerate()
            .filter(|(index, spanned)| {
                is_identifier(&spanned.token, WHEN) && self.may_start_statement(*index)
            })
            .map(|(index, _)| index)
    }

    fn may_start_statement(&self, index: usize) -> bool {
        self.starts_statement_at(index)
            || index
                .checked_sub(1)
                .and_then(|previous| self.tokens.get(previous))
                .is_some_and(|previous| is_identifier(&previous.token, THEN))
    }

    fn has_accepted_reading(&self, first: usize, line_breaks: &[Position]) -> bool {
        let tokens = self.tokens.get(first..).unwrap_or_default();
        let Extent { statement, line } = Extent::of(tokens);
        let reads_to = |end| {
            tokens
                .get(..end)
                .is_some_and(|tokens| self.reads_alone(tokens, line_breaks))
        };
        reads_to(statement) || line > statement && reads_to(line)
    }

    fn reads_alone(&self, tokens: &[Spanned], line_breaks: &[Position]) -> bool {
        let (Some(first), Some(last)) = (tokens.first(), tokens.last()) else {
            return false;
        };
        let span = (first.position, last.position);
        let mut line = tokens.to_vec();
        line.push(Spanned {
            token: Token::Eof,
            position: last.position,
        });
        let line_breaks = between(line_breaks, span).to_vec();
        let mut alone = Parser {
            line_starts: line_breaks.clone(),
            line_breaks: line_breaks.clone(),
            thens: self.thens.within(span),
            origin: self.origin.clone(),
            ..Self::new(line)
        };
        alone
            .attempt_statements(&Self::program, &line_breaks)
            .is_ok()
    }

    pub(in crate::lang::ast::parser) fn event_or_statement(&mut self) -> Result<Stmt> {
        match self.event_rule()? {
            Some(rule) => Ok(rule),
            None => self.statement_inner(),
        }
    }

    fn event_rule(&mut self) -> Result<Option<Stmt>> {
        if !self.whens.rules.contains(&self.position) || !self.starts_statement() {
            return Ok(None);
        }
        let start = self.position;
        let word = self.here();
        self.advance();
        self.if_statements += 1;
        let (condition, misplaced_every) = self.tentatively(Self::clause_before_colon);
        let Some(condition) = condition else {
            self.if_statements -= 1;
            self.position = start;
            return Ok(None);
        };
        if self.depth > 1 {
            return Err(self.whens.refuse(Error::syntax(EVENT_PLACE).at(word)));
        }
        let class = self.clause_class(&condition);
        self.whens.in_suite = true;
        let (body, misplaced_in_suite) =
            self.tentatively(|parser| parser.with_class(class, Self::suite));
        self.whens.in_suite = false;
        self.if_statements -= 1;
        if let Some(position) = misplaced_every.or(misplaced_in_suite) {
            let refused = Error::syntax(EVERY_INSIDE_WHEN).at(position);
            return Err(self.whens.refuse(refused));
        }
        Ok(Some(Stmt::When {
            condition,
            body: body?,
        }))
    }

    pub(in crate::lang::ast::parser) fn check_return(&mut self) -> Result<()> {
        if self.whens.in_suite {
            let refused = self.error(RETURN_IN_EVENT);
            return Err(self.whens.refuse(refused));
        }
        Ok(())
    }
}

struct Extent {
    statement: usize,
    line: usize,
}

impl Extent {
    fn of(tokens: &[Spanned]) -> Self {
        let mut depth = 0_usize;
        let mut statement = None;
        let mut line = tokens.len();
        for (offset, spanned) in tokens.iter().enumerate() {
            let rest = tokens.get(offset + 1..).unwrap_or_default();
            match (&spanned.token, depth_after(&spanned.token, depth)) {
                (Token::Semicolon, Some(0)) => {
                    statement.get_or_insert(offset);
                }
                (Token::Newline | Token::Dedent, Some(0)) if goes_on(rest) => depth = 0,
                (Token::Dedent, Some(0)) => {
                    line = offset + 1;
                    break;
                }
                (Token::Newline, Some(0)) | (Token::Eof, _) | (_, None) => {
                    line = offset;
                    break;
                }
                (_, Some(inner)) => depth = inner,
            }
        }
        Extent {
            statement: statement.unwrap_or(line),
            line,
        }
    }
}

fn depth_after(token: &Token, depth: usize) -> Option<usize> {
    match token {
        Token::Indent | Token::LeftParen | Token::LeftBracket | Token::LeftBrace => Some(depth + 1),
        Token::Dedent | Token::RightParen | Token::RightBracket | Token::RightBrace => {
            depth.checked_sub(1)
        }
        _ => Some(depth),
    }
}

fn goes_on(rest: &[Spanned]) -> bool {
    rest.iter()
        .find(|spanned| spanned.token != Token::Newline)
        .is_some_and(|spanned| {
            spanned.token == Token::Indent || is_identifier(&spanned.token, UNTIL)
        })
}

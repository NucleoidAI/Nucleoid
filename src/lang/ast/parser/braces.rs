use std::collections::HashMap;

use super::elements::Elements;
use super::implicit::Targets;
use super::receiver::{Dots, Receiver};
use super::run::Run;
use super::selectors::Selectors;
use super::template::TEMPLATE_FORM;
use super::thens::Thens;
use super::{EXPRESSIONS_TOO_DEEP, Parser, STATEMENTS_TOO_DEEP};
use crate::error::{Error, Result};
use crate::lang::ast::Expr;
use crate::lang::ast::lexer::{
    Extent, Frame, Inequality, Slashes, Spanned, Token, brace_extent, brace_frames, excerpt,
    tokenize_source,
};

const BRACE_NESTING: usize = 24;
const BRACE_TOKENS: usize = 32;
const BRACE_BYTES: usize = 1_000;

fn passes_limit(error: &Error) -> bool {
    let message = error.message();
    message == EXPRESSIONS_TOO_DEEP || message == STATEMENTS_TOO_DEEP
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum MemberAssignments {
    Accepted,
    Read,
}

#[derive(Clone, Debug)]
pub(super) struct Origin {
    pub(super) base: usize,
    pub(super) ceiling: usize,
    pub(super) tokens: usize,
    pub(super) if_statements: usize,
    pub(super) in_class: bool,
    pub(super) dots: Dots,
    pub(super) receiver: Receiver,
    pub(super) targets: Targets,
    pub(super) member_assignments: MemberAssignments,
    pub(super) selectors: Selectors,
    pub(super) elements: Elements,
    pub(super) inequality: Inequality,
}

impl Default for Origin {
    fn default() -> Self {
        Origin {
            base: 0,
            ceiling: usize::MAX,
            tokens: usize::MAX,
            if_statements: 0,
            in_class: false,
            dots: Dots::Accepted,
            receiver: Receiver::Absent,
            targets: Targets::Accepted,
            member_assignments: MemberAssignments::Read,
            selectors: Selectors::Accepted,
            elements: Elements::Read,
            inequality: Inequality::Accepted,
        }
    }
}

impl Origin {
    pub(super) fn exceeds(&self, depth: usize) -> bool {
        self.base.saturating_add(depth) > self.ceiling
    }

    pub(super) fn in_group(&self) -> bool {
        self.member_assignments == MemberAssignments::Accepted
    }
}

#[derive(Clone)]
pub(super) struct Group {
    pub(super) left: usize,
    pub(super) end: usize,
    pub(super) expression: Expr,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Memo {
    text: String,
    base: usize,
    ceiling: usize,
    tokens: usize,
    if_statements: usize,
    in_class: bool,
    dots: Dots,
    member_assignments: MemberAssignments,
}

impl Memo {
    pub(super) fn of(text: &str, origin: &Origin) -> Option<Self> {
        matches!(origin.receiver, Receiver::Absent).then(|| Memo {
            text: text.to_owned(),
            base: origin.base,
            ceiling: origin.ceiling,
            tokens: origin.tokens,
            if_statements: origin.if_statements,
            in_class: origin.in_class,
            dots: origin.dots,
            member_assignments: origin.member_assignments,
        })
    }
}

#[derive(Default)]
pub(super) struct Memos {
    groups: HashMap<Memo, Option<Expr>>,
    pub(super) readings: HashMap<Memo, Vec<Group>>,
}

#[derive(Default)]
pub(super) struct Groups {
    shared: HashMap<usize, Frame>,
    covered: usize,
    slashes: Slashes,
}

fn within(frame: Frame, tokens: usize) -> Option<Extent> {
    match frame {
        Frame::Closed(extent) => {
            (extent.tokens <= tokens && extent.end < BRACE_BYTES).then_some(extent)
        }
        Frame::Open | Frame::Beyond => None,
    }
}

impl Groups {
    fn extent(&mut self, raw: &str, left: usize, tokens: usize) -> Option<Extent> {
        let reads_further = self.covered < raw.len() && left + BRACE_BYTES > self.covered;
        if reads_further && !self.shared.contains_key(&left) {
            let frames = brace_frames(raw, left, BRACE_BYTES, &mut self.slashes);
            self.shared.extend(frames.found);
            self.covered = frames.end;
        }
        match self.shared.get(&left) {
            Some(frame) => within(*frame, tokens),
            None => brace_extent(raw, left + 1, BRACE_BYTES, tokens, &mut self.slashes),
        }
    }
}

fn counted(tokens: &[Spanned]) -> usize {
    tokens
        .iter()
        .filter(|spanned| {
            !matches!(
                spanned.token,
                Token::Newline | Token::Indent | Token::Dedent | Token::Eof
            )
        })
        .count()
}

impl Parser {
    pub(super) fn from_source_within(source: &str, mut origin: Origin) -> Result<Self> {
        let source = tokenize_source(source, origin.inequality)?;
        if origin.tokens < usize::MAX {
            let used = counted(&source.tokens);
            if used > origin.tokens {
                return Err(Error::syntax(EXPRESSIONS_TOO_DEEP));
            }
            origin.tokens -= used;
        }
        Ok(Parser {
            line_starts: source.line_breaks.clone(),
            line_breaks: source.line_breaks,
            mustaches: source.mustaches,
            thens: Thens::new(source.elifs),
            if_statements: origin.if_statements,
            in_class: origin.in_class,
            dots: origin.dots,
            receiver: origin.receiver.clone(),
            targets: origin.targets,
            origin,
            ..Self::new(source.tokens)
        })
    }

    pub(super) fn renewed(&mut self) -> Self {
        Parser {
            line_starts: std::mem::take(&mut self.line_starts),
            mustaches: std::mem::take(&mut self.mustaches),
            memos: std::mem::take(&mut self.memos),
            stage_readings: self.stage_readings,
            solve_header: self.solve_header,
            thens: std::mem::take(&mut self.thens),
            whens: std::mem::take(&mut self.whens),
            run: Run::ACCEPTED.with_theorems(self.run.theorems),
            if_statements: self.origin.if_statements,
            in_class: self.origin.in_class,
            dots: self.origin.dots,
            receiver: self.origin.receiver.clone(),
            origin: self.origin.clone(),
            ..Self::new(std::mem::take(&mut self.tokens))
        }
    }

    pub(super) fn inner_origin(&self, ceiling: usize, tokens: usize) -> Origin {
        Origin {
            base: self.origin.base.saturating_add(self.depth),
            ceiling,
            tokens,
            if_statements: self.if_statements,
            in_class: self.in_class,
            dots: self.dots,
            receiver: self.receiver.clone(),
            targets: self.targets,
            member_assignments: self.origin.member_assignments,
            selectors: self.origin.selectors,
            elements: self.origin.elements,
            inequality: self.origin.inequality,
        }
    }

    pub(super) fn mustache_group(
        &self,
        groups: &mut Groups,
        memos: &mut Memos,
        raw: &str,
        left: usize,
    ) -> Option<Group> {
        let ceiling = self.origin.ceiling.min(BRACE_NESTING);
        if self.origin.base.saturating_add(self.depth) >= ceiling {
            return None;
        }
        let tokens = self.origin.tokens.min(BRACE_TOKENS);
        let inner = left + 1;
        let body = inner + 1;
        let close = body + groups.extent(raw, inner, tokens)?.end;
        let end = close + 1;
        if raw.as_bytes().get(end) != Some(&b'}') {
            return None;
        }
        let text = excerpt(raw, body..close);
        let origin = Origin {
            targets: Targets::Written,
            member_assignments: MemberAssignments::Accepted,
            selectors: Selectors::Accepted,
            elements: Elements::Accepted,
            inequality: Inequality::Accepted,
            ..self.inner_origin(ceiling, tokens)
        };
        let expression = match Memo::of(text, &origin) {
            Some(memo) => memos
                .groups
                .entry(memo)
                .or_insert_with(|| read_group(text, origin))
                .clone()?,
            None => read_group(text, origin)?,
        };
        Some(Group {
            left,
            end,
            expression,
        })
    }
}

fn read_group(source: &str, origin: Origin) -> Option<Expr> {
    let mut first = Parser::from_source_within(source, origin.clone()).ok()?;
    match first.whole_expression(TEMPLATE_FORM) {
        Ok(expression) if first.misplaced_every.is_none() => return Some(expression),
        Err(error) if passes_limit(&error) => return None,
        _ => {}
    }
    Parser::from_source_within(source, origin)
        .and_then(|mut parser| {
            parser.attempt_accepted_runs(|parser| parser.whole_expression(TEMPLATE_FORM))
        })
        .ok()
}

#[cfg(test)]
mod tests;

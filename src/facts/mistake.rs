use crate::error::{Error, Position};
use crate::lang::ast::parser::EXPRESSIONS_TOO_DEEP;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(super) enum Reason<'text> {
    #[error("Cannot assign to '{0}'")]
    Unassignable(&'text str),
    #[error("{EXPRESSIONS_TOO_DEEP}")]
    TooDeep,
    #[error("Invalid JSON: expected an object")]
    MissingObject,
    #[error("Invalid JSON: expected a name in double quotes")]
    MissingName,
    #[error("Invalid JSON: expected ':'")]
    MissingColon,
    #[error("Invalid JSON: expected a value")]
    MissingValue,
    #[error("Invalid JSON: expected ',' or '{0}'")]
    MissingComma(&'static str),
    #[error("Invalid JSON: trailing comma")]
    TrailingComma,
    #[error("Invalid JSON: unterminated string")]
    UnterminatedString,
    #[error("Invalid JSON: invalid escape")]
    InvalidEscape,
    #[error("Invalid JSON: unescaped control character")]
    ControlCharacter,
    #[error("Invalid JSON: invalid number")]
    InvalidNumber,
    #[error("Invalid JSON: number out of range")]
    NumberOutOfRange,
    #[error("Invalid JSON: unexpected text after the object")]
    TrailingText,
    #[error("Invalid JSON: unexpected end of input")]
    UnexpectedEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Mistake<'text> {
    pub(super) offset: usize,
    pub(super) reason: Reason<'text>,
}

impl Mistake<'_> {
    pub(super) fn placed(self, text: &str) -> Error {
        let passed = text.get(..self.offset).unwrap_or(text);
        Error::syntax(self.reason.to_string()).at(moved(Position::new(1, 1), passed))
    }
}

pub(super) fn moved(from: Position, passed: &str) -> Position {
    match passed.rsplit_once('\n') {
        Some((lines, tail)) => Position::new(
            from.line + lines.matches('\n').count() + 1,
            tail.chars().count() + 1,
        ),
        None => Position::new(from.line, from.column + passed.chars().count()),
    }
}

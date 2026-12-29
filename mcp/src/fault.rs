#[cfg(test)]
mod tests;

use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::{Error, ErrorKind, Position, statement};

use crate::tokens;

pub(crate) const NOT_DEFINED: &str = " is not defined";

const ENDS_EARLY: &str = "Unexpected end of";
const CLOSING: [char; 3] = [')', ']', '}'];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fault<'code> {
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) source: &'code str,
}

impl<'code> Fault<'code> {
    #[must_use]
    pub(crate) fn of(error: &Error, code: &'code str) -> Option<Self> {
        let message = error.message();
        let position = unknown_name(&message, code).or_else(|| error.position())?;
        let ends_early = message.starts_with(ENDS_EARLY);
        let read = |line: &str, number: usize| {
            let columns = if number == position.line {
                position.column.saturating_sub(1)
            } else {
                usize::MAX
            };
            !line.chars().take(columns).all(char::is_whitespace)
        };
        let (line, source) = (1..)
            .zip(code.lines())
            .take(position.line)
            .filter(|(number, line)| !ends_early || read(line, *number))
            .last()?;
        let column = if line == position.line {
            position.column
        } else {
            source.trim_end().chars().count()
        };
        Some(Self {
            line,
            column,
            source: source.trim(),
        })
    }
}

fn unknown_name(message: &str, code: &str) -> Option<Position> {
    let name = message.strip_suffix(NOT_DEFINED)?;
    let positioned = tokenize(code).ok()?;
    let mut uses = positioned
        .iter()
        .filter(|spanned| matches!(&spanned.token, Token::Identifier(used) if used == name))
        .map(|spanned| spanned.position);
    if tokens::parameters(&tokens::of(code)).contains(name) {
        uses.next_back()
    } else {
        uses.next()
    }
}

#[must_use]
pub(crate) fn culprit(error: &Error, code: &str) -> Option<Error> {
    if error.kind() != ErrorKind::Syntax {
        return None;
    }
    let reported = error.position()?.line;
    let starts = statement_starts(code);
    let first = starts.iter().rposition(|(line, _)| *line <= reported)?;
    let later = starts.iter().skip(first + 1).map(|(_, start)| *start);
    let ends: Vec<usize> = later.chain([code.len()]).collect();
    let fine = ends.partition_point(|end| parses(code, *end));
    if fine == 0 {
        return None;
    }
    let (line, start) = *starts.get(first + fine)?;
    let end = *ends.get(fine)?;
    let found = statement::compile(code.get(..end)?).err()?;
    if found
        .position()
        .is_some_and(|position| position.line >= line)
    {
        return Some(found);
    }
    let alone = "\n".repeat(line.saturating_sub(1)) + code.get(start..end)?;
    statement::compile(&alone).err()
}

#[must_use]
pub(crate) fn statement_starts(code: &str) -> Vec<(usize, usize)> {
    let mut start = 0;
    let mut statements = Vec::new();
    for (line, text) in (1..).zip(code.split_inclusive('\n')) {
        if text.starts_with(|first: char| !first.is_whitespace() && !CLOSING.contains(&first)) {
            statements.push((line, start));
        }
        start += text.len();
    }
    statements
}

fn parses(code: &str, end: usize) -> bool {
    code.get(..end)
        .is_some_and(|start| statement::compile(start).is_ok())
}

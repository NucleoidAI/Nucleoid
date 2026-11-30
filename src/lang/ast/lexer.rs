mod indentation;
mod raw;
mod scanner;
mod source;
mod token;

use std::ops::Range;

use crate::error::{Position, Result};
use indentation::{Lines, layout};
use scanner::scan_until;
pub(super) use source::tokenize_source;
pub use token::{Keyword, Token};

pub(crate) const EXPECTED_VERSION_SELECTOR: &str =
    "Expected a non-negative integer, 'first', 'last', or 'previous' after '@'";

fn delimited(slice: &str) -> &str {
    let mut characters = slice.chars();
    characters.next();
    characters.next_back();
    characters.as_str()
}

pub(crate) fn excerpt(source: &str, range: Range<usize>) -> &str {
    debug_assert!(source.get(range.clone()).is_some());
    source.get(range).unwrap_or_default()
}

pub(crate) fn escaped(character: char) -> char {
    match character {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        '0' => '\0',
        other => other,
    }
}

pub(crate) fn unescape(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut characters = text.chars();

    while let Some(character) = characters.next() {
        if character != '\\' {
            output.push(character);
            continue;
        }

        match characters.next() {
            Some(other) => output.push(escaped(other)),
            None => output.push('\\'),
        }
    }

    output
}

pub(crate) fn starts_name(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

pub(crate) fn continues_name(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// A token and where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Spanned {
    pub token: Token,
    pub position: Position,
}

pub(super) struct SourceTokens {
    pub(super) tokens: Vec<Spanned>,
    pub(super) line_breaks: Vec<Position>,
}

pub fn tokenize(source: &str) -> Result<Vec<Spanned>> {
    let lines = Lines::new(source);
    let (flat, _) = scan_until(source, &lines, |_| false)?;
    Ok(layout(flat, lines.end()))
}

/// Finds an interpolation's closing brace using the same literal/comment rules
/// as its expression parser, without lexing the template text that follows it.
pub(crate) fn interpolation_end(source: &str) -> Result<Option<usize>> {
    let mut depth = 0usize;
    let (_, end) = scan_until(source, &Lines::new(source), |token| {
        match token {
            Token::LeftBrace => depth += 1,
            Token::RightBrace if depth == 0 => return true,
            Token::RightBrace => depth -= 1,
            _ => {}
        }
        false
    })?;
    Ok(end)
}

#[cfg(test)]
mod tests;

mod indentation;
mod raw;
mod scanner;
mod slashes;
mod source;
mod token;

use std::ops::Range;

use crate::error::{Position, Result};
use indentation::{Lines, layout};
use scanner::{Input, Scan, Window, scan_reading, scan_until};
pub(crate) use slashes::Slashes;
pub(super) use source::tokenize_source;
pub use token::{Keyword, Token};

pub(crate) const EXPECTED_VERSION_SELECTOR: &str =
    "Expected a non-negative integer, 'first', 'last', or 'previous' after '@'";

pub(crate) const LUA_NOT_EQUAL: &str = "~=";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Inequality {
    #[default]
    Accepted,
    Lua,
}

pub(crate) fn or_lua_inequality<T>(
    source: &str,
    accepted: Result<T>,
    lua: impl FnOnce() -> Result<T>,
) -> Result<T> {
    match accepted {
        Err(error) if source.contains(LUA_NOT_EQUAL) => lua().map_err(|_| error),
        accepted => accepted,
    }
}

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

pub(crate) fn spells_name(text: &str) -> bool {
    text.chars().all(continues_name)
        && tokenize(text).is_ok_and(|tokens| {
            tokens
                .first()
                .is_some_and(|first| matches!(first.token, Token::Identifier(_)))
        })
}

pub(crate) fn assigns_a_name(tokens: &[Spanned]) -> bool {
    matches!(tokens, [name, assign, ..]
        if matches!(name.token, Token::Identifier(_)) && assign.token == Token::Assign)
}

/// A token and where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Spanned {
    pub token: Token,
    pub position: Position,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MustacheString {
    pub(crate) position: Position,
    pub(crate) raw: String,
}

pub(super) struct SourceTokens {
    pub(super) tokens: Vec<Spanned>,
    pub(super) line_breaks: Vec<Position>,
    pub(super) mustaches: Vec<MustacheString>,
    pub(super) elifs: Vec<Position>,
}

pub fn tokenize(source: &str) -> Result<Vec<Spanned>> {
    let lines = Lines::new(source);
    let accepted = scan_until(source, &lines, Input::Whole, |_, _| false);
    let scan = or_lua_inequality(source, accepted, || {
        scan_reading(source, &lines, Input::Whole, Inequality::Lua, |_, _| false)
    })?;
    Ok(layout(scan.scanned, lines.end()))
}

/// Finds an interpolation's closing brace using the same literal/comment rules
/// as its expression parser, without lexing the template text that follows it.
pub(crate) fn interpolation_end(source: &str) -> Result<Option<usize>> {
    closing_brace(source, Inequality::Accepted)
}

pub(crate) fn lua_interpolation_end(source: &str) -> Result<Option<usize>> {
    closing_brace(source, Inequality::Lua)
}

fn closing_brace(source: &str, inequality: Inequality) -> Result<Option<usize>> {
    let mut depth = 0usize;
    let lines = Lines::new(source);
    let scan = scan_reading(source, &lines, Input::Whole, inequality, |token, _| {
        match token {
            Token::LeftBrace => depth += 1,
            Token::RightBrace if depth == 0 => return true,
            Token::RightBrace => depth -= 1,
            _ => {}
        }
        false
    })?;
    Ok(scan.stopped)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Extent {
    pub(crate) end: usize,
    pub(crate) tokens: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Frame {
    Closed(Extent),
    Open,
    Beyond,
}

struct Pending {
    left: usize,
    first: usize,
    shared: bool,
}

#[derive(Debug)]
pub(crate) struct Frames {
    pub(crate) found: Vec<(usize, Frame)>,
    pub(crate) end: usize,
}

const SHARED_WINDOW_LIMITS: usize = 2;

pub(crate) fn brace_frames(raw: &str, root: usize, bytes: usize, slashes: &mut Slashes) -> Frames {
    let body = root + 1;
    let window = bytes.saturating_mul(SHARED_WINDOW_LIMITS);
    let (source, cut) = rough_window(raw.get(body..).unwrap_or_default(), window);
    let mut frames = Vec::new();
    let mut pending = vec![Pending {
        left: root,
        first: 0,
        shared: true,
    }];
    let mut depth = 0usize;
    let mut index = 0usize;
    let mut last = body;
    let input = Input::Window(Window {
        raw,
        base: body,
        slashes,
    });
    let scanned = scan_until(source, &Lines::new(source), input, |token, start| {
        let at = body + start;
        last = at;
        match token {
            Token::LeftParen | Token::LeftBracket => depth += 1,
            Token::RightParen | Token::RightBracket => depth = depth.saturating_sub(1),
            Token::LeftBrace => pending.push(Pending {
                left: at,
                first: index + 1,
                shared: depth == 0,
            }),
            Token::RightBrace => {
                if let Some(open) = pending.pop().filter(|open| open.shared) {
                    let extent = Extent {
                        end: at - (open.left + 1),
                        tokens: index - open.first,
                    };
                    frames.push((open.left, Frame::Closed(extent)));
                }
            }
            _ => {}
        }
        if *token != Token::Newline {
            index += 1;
        }
        false
    });
    let end = body + source.len();
    let reach = match (scanned, cut) {
        (Ok(_), Cut::Whole) => None,
        (Ok(_), Cut::Spaced | Cut::Rough) => Some(end),
        (Err(_), _) => Some(last),
    };
    frames.extend(unclosed(pending, reach, bytes));
    Frames { found: frames, end }
}

fn unclosed(
    pending: Vec<Pending>,
    reach: Option<usize>,
    bytes: usize,
) -> impl Iterator<Item = (usize, Frame)> {
    pending
        .into_iter()
        .filter(|open| open.shared)
        .filter_map(move |open| match reach {
            None => Some((open.left, Frame::Open)),
            Some(reach) => {
                (reach.saturating_sub(open.left + 1) >= bytes).then_some((open.left, Frame::Beyond))
            }
        })
}

const FIRST_WINDOW: usize = 128;

enum Found {
    Closed(Extent),
    Open,
    Unread,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cut {
    Whole,
    Spaced,
    Rough,
}

fn rough_window(source: &str, bytes: usize) -> (&str, Cut) {
    if bytes >= source.len() {
        return (source, Cut::Whole);
    }
    let mut cut = bytes;
    while !source.is_char_boundary(cut) {
        cut -= 1;
    }
    (excerpt(source, 0..cut), Cut::Rough)
}

fn spaced_window(source: &str, bytes: usize) -> (&str, Cut) {
    if bytes >= source.len() {
        return (source, Cut::Whole);
    }
    let space = source
        .as_bytes()
        .get(..bytes)
        .and_then(|head| head.iter().rposition(u8::is_ascii_whitespace));
    match space {
        Some(space) if space > 0 => (excerpt(source, 0..space), Cut::Spaced),
        _ => rough_window(source, bytes),
    }
}

fn extent_within(
    raw: &str,
    body: usize,
    (window, cut): (&str, Cut),
    tokens: usize,
    slashes: &mut Slashes,
) -> Found {
    let beyond = tokens + 1;
    let mut depth = 0usize;
    let mut counted = 0usize;
    let mut closed = false;
    let input = Input::Window(Window {
        raw,
        base: body,
        slashes,
    });
    let scan = scan_until(window, &Lines::new(window), input, |token, _| {
        match token {
            Token::RightBrace if depth == 0 => {
                closed = true;
                return true;
            }
            Token::RightBrace => depth -= 1,
            Token::LeftBrace => depth += 1,
            _ => {}
        }
        if *token != Token::Newline {
            counted += 1;
        }
        counted > beyond
    });
    match scan {
        Ok(Scan {
            stopped: Some(end), ..
        }) if closed && counted <= tokens => Found::Closed(Extent {
            end,
            tokens: counted,
        }),
        Ok(_) if closed || counted > beyond => Found::Open,
        _ if counted > tokens && cut != Cut::Rough => Found::Open,
        _ if cut == Cut::Whole => Found::Open,
        _ => Found::Unread,
    }
}

pub(crate) fn brace_extent(
    raw: &str,
    body: usize,
    bytes: usize,
    tokens: usize,
    slashes: &mut Slashes,
) -> Option<Extent> {
    let source = raw.get(body..)?;
    let first = if bytes > FIRST_WINDOW {
        extent_within(
            raw,
            body,
            spaced_window(source, FIRST_WINDOW),
            tokens,
            slashes,
        )
    } else {
        Found::Unread
    };
    let found = match first {
        Found::Unread => extent_within(raw, body, rough_window(source, bytes), tokens, slashes),
        found => found,
    };
    match found {
        Found::Closed(extent) => Some(extent),
        Found::Open | Found::Unread => None,
    }
}

#[cfg(test)]
mod tests;

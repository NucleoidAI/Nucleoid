use std::ops::Range;

use logos::{Lexer, Logos};

use super::indentation::{Cursor, Lines};
use super::raw::{Quoted, Raw};
use super::slashes::Slashes;
use super::token::{ELIF, Keyword, Token};
use super::{
    EXPECTED_VERSION_SELECTOR, Inequality, LUA_NOT_EQUAL, MustacheString, excerpt, unescape,
};
use crate::error::{Error, Position, Result};

pub(super) struct Scanned {
    pub(super) token: Token,
    pub(super) position: Position,
    pub(super) end_line: usize,
    pub(super) line_start: bool,
    pub(super) indent: usize,
}

pub(super) enum Input<'a> {
    Whole,
    Window(Window<'a>),
}

pub(super) struct Window<'a> {
    pub(super) raw: &'a str,
    pub(super) base: usize,
    pub(super) slashes: &'a mut Slashes,
}

pub(super) struct Scan {
    pub(super) scanned: Vec<Scanned>,
    pub(super) stopped: Option<usize>,
    pub(super) mustaches: Vec<MustacheString>,
    pub(super) elifs: Vec<Position>,
}

pub(super) fn scan_until<'a>(
    source: &'a str,
    lines: &'a Lines<'a>,
    input: Input<'a>,
    stop: impl FnMut(&Token, usize) -> bool,
) -> Result<Scan> {
    scan_reading(source, lines, input, Inequality::Accepted, stop)
}

pub(super) fn scan_reading<'a>(
    source: &'a str,
    lines: &'a Lines<'a>,
    input: Input<'a>,
    inequality: Inequality,
    mut stop: impl FnMut(&Token, usize) -> bool,
) -> Result<Scan> {
    let mut lexer = Raw::lexer(source);
    let mut scanner = Scanner::new(source, lines, input);

    while let Some(next) = lexer.next() {
        let span = lexer.span();

        let raw = match next {
            Ok(raw) => raw,
            Err(()) => unmatched(&mut lexer, lines, inequality)?,
        };

        let (token, mustache) = match raw {
            Raw::Number(_) if scanner.follows_at() => (version_index(source, &span, lines)?, None),
            Raw::Str(Quoted::Mustache(text)) => (Token::Str(unescape(&text)), Some(text)),
            slash @ (Raw::Slash | Raw::SlashAssign) => {
                if let Some(end) = scanner.comment(span.start)? {
                    lexer.bump(end - span.end);
                    continue;
                }
                let token = match scanner.regex(span.start) {
                    Some((pattern, end)) => {
                        lexer.bump(end - span.end);
                        Token::Regex(pattern)
                    }
                    None => slash.plain(),
                };
                (token, None)
            }
            Raw::Dot if joins_assignment(source, span.start) => {
                lexer.bump(1);
                (Token::DotAssign, None)
            }
            other => (other.plain(), None),
        };

        if stop(&token, span.start) {
            return Ok(scanner.finish(Some(span.start)));
        }
        let position = scanner.record(token, span.start, lexer.span().end);
        if let Some(text) = mustache {
            scanner.mustaches.push(MustacheString {
                position,
                raw: text,
            });
        }
    }

    Ok(scanner.finish(None))
}

struct Scanner<'a> {
    source: &'a str,
    lines: &'a Lines<'a>,
    input: Input<'a>,
    scanned: Vec<Scanned>,
    comments: Vec<Range<usize>>,
    layout_depth: usize,
    // Keep suppressed trivia runs from repeatedly searching past old newlines.
    last_non_newline: Option<usize>,
    cursor: Cursor,
    mustaches: Vec<MustacheString>,
    elifs: Vec<Position>,
}

impl<'a> Scanner<'a> {
    fn new(source: &'a str, lines: &'a Lines<'a>, input: Input<'a>) -> Self {
        Scanner {
            source,
            lines,
            input,
            scanned: Vec::new(),
            comments: Vec::new(),
            layout_depth: 0,
            last_non_newline: None,
            cursor: Cursor::new(),
            mustaches: Vec::new(),
            elifs: Vec::new(),
        }
    }

    fn finish(self, stopped: Option<usize>) -> Scan {
        Scan {
            scanned: self.scanned,
            stopped,
            mustaches: self.mustaches,
            elifs: self.elifs,
        }
    }

    fn previous(&self) -> Option<&Scanned> {
        if self.layout_depth > 0 {
            self.last_non_newline
                .and_then(|index| self.scanned.get(index))
        } else {
            self.scanned.last()
        }
    }

    fn follows_at(&self) -> bool {
        self.previous()
            .is_some_and(|previous| previous.token == Token::At)
    }

    fn comment(&mut self, start: usize) -> Result<Option<usize>> {
        let remainder = self.source.get(start..).unwrap_or_default();
        let end = if remainder.starts_with("//") {
            start + remainder.find('\n').unwrap_or(remainder.len())
        } else if let Some(body) = remainder.strip_prefix("/*") {
            let closing = body.find("*/").ok_or_else(|| {
                Error::syntax("Unterminated block comment").at(self.lines.position(start))
            })?;
            start + 2 + closing + 2
        } else {
            return Ok(None);
        };
        // Keep physical line breaks for the ordinary layout
        // pass, but never count comment text as indentation.
        for (offset, byte) in excerpt(self.source, start..end).bytes().enumerate() {
            if byte == b'\n' {
                self.scanned.push(Scanned {
                    token: Token::Newline,
                    position: self.lines.position(start + offset),
                    end_line: self.lines.position(start + offset + 1).line,
                    line_start: false,
                    indent: 0,
                });
            }
        }
        self.comments.push(start..end);
        Ok(Some(end))
    }

    fn regex(&mut self, start: usize) -> Option<(String, usize)> {
        let starts_regex = self
            .previous()
            .is_none_or(|previous| previous.token.precedes_regex());
        if !starts_regex {
            return None;
        }
        // Logos may have consumed `/=`. In an operand position,
        // that `=` still belongs to an existing regex such as /=/.
        let remainder = self.source.get(start + 1..).unwrap_or_default();
        if let Input::Window(window) = &mut self.input {
            let terminator = window
                .slashes
                .terminator(window.raw, window.base + start + 1)?;
            if terminator >= window.base + self.source.len() {
                return Some((String::new(), self.source.len()));
            }
        }
        let read = read_regex(remainder);
        debug_assert!(read.is_some() || matches!(self.input, Input::Whole));
        let (pattern, consumed) = read?;
        Some((pattern, start + 1 + consumed))
    }

    fn record(&mut self, token: Token, start: usize, end: usize) -> Position {
        match token {
            Token::LeftParen | Token::LeftBracket => self.layout_depth += 1,
            Token::RightParen | Token::RightBracket => {
                self.layout_depth = self.layout_depth.saturating_sub(1);
            }
            _ => {}
        }
        let located = self.cursor.locate(self.lines, &self.comments, start);
        if token == Token::Keyword(Keyword::Else) && excerpt(self.source, start..end) == ELIF {
            self.elifs.push(located.position);
        }
        if token != Token::Newline {
            self.last_non_newline = Some(self.scanned.len());
        }
        self.scanned.push(Scanned {
            token,
            position: located.position,
            end_line: self.lines.line(end),
            line_start: located.line_start,
            indent: located.indent,
        });
        located.position
    }
}

fn unmatched(lexer: &mut Lexer<'_, Raw>, lines: &Lines<'_>, inequality: Inequality) -> Result<Raw> {
    let source = lexer.source();
    let span = lexer.span();
    if inequality == Inequality::Lua && starts_lua_not_equal(source, &span) {
        lexer.bump(1);
        return Ok(Raw::NotEqual);
    }
    Err(Error::syntax(format!(
        "Unexpected character '{}'",
        excerpt(source, span.clone())
    ))
    .at(lines.position(span.start)))
}

fn starts_lua_not_equal(source: &str, span: &Range<usize>) -> bool {
    excerpt(source, span.clone()) == "~"
        && source
            .get(span.start..)
            .and_then(|rest| rest.strip_prefix(LUA_NOT_EQUAL))
            .is_some_and(|after| !after.starts_with('='))
}

fn version_index(source: &str, span: &Range<usize>, lines: &Lines<'_>) -> Result<Token> {
    let digits = excerpt(source, span.clone());
    let index = digits
        .bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| digits.parse::<usize>().ok())
        .flatten();
    let malformed_suffix = source
        .get(span.end..)
        .and_then(|rest| rest.chars().next())
        .is_some_and(|character| character.is_ascii_alphanumeric() || character == '_');
    match index {
        Some(index) if !malformed_suffix => Ok(Token::VersionIndex(index)),
        _ => Err(Error::syntax(EXPECTED_VERSION_SELECTOR).at(lines.position(span.start))),
    }
}

fn joins_assignment(source: &str, dot: usize) -> bool {
    source
        .as_bytes()
        .split_at_checked(dot)
        .is_some_and(|(before, after)| {
            matches!(after, [b'.', b'=', ..]) && !matches!(before, [.., b'.'])
        })
}

/// Reads the body of a regular expression literal, given the source that
/// follows its opening slash. Returns the pattern and the bytes consumed.
fn read_regex(remainder: &str) -> Option<(String, usize)> {
    let mut pattern = String::new();
    let mut characters = remainder.char_indices();
    let mut in_class = false;

    while let Some((index, character)) = characters.next() {
        match character {
            '\\' => {
                pattern.push(character);
                let (_, escaped) = characters.next()?;
                pattern.push(escaped);
            }
            '\n' => return None,
            '[' => {
                in_class = true;
                pattern.push(character);
            }
            ']' => {
                in_class = false;
                pattern.push(character);
            }
            '/' if !in_class => {
                let mut consumed = index + character.len_utf8();

                for flag in remainder.get(consumed..).unwrap_or_default().chars() {
                    if flag.is_ascii_alphabetic() {
                        consumed += flag.len_utf8();
                    } else {
                        break;
                    }
                }

                return Some((pattern, consumed));
            }
            _ => pattern.push(character),
        }
    }

    None
}

use std::ops::Range;

use super::scanner::Scanned;
use super::token::Token;
use super::{Spanned, excerpt};
use crate::error::Position;

/// Turns byte offsets into line and column numbers.
pub(super) struct Lines<'a> {
    source: &'a str,
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        let mut starts = vec![0];

        for (index, byte) in source.bytes().enumerate() {
            if byte == b'\n' {
                starts.push(index + 1);
            }
        }

        Lines { source, starts }
    }

    fn line_index(&self, offset: usize) -> usize {
        let line = match self.starts.binary_search(&offset) {
            Ok(index) => index,
            Err(index) => index.saturating_sub(1),
        };
        debug_assert!(line < self.starts.len());
        line
    }

    fn line_start(&self, line: usize) -> usize {
        self.starts.get(line).copied().unwrap_or_default()
    }

    pub(super) fn line(&self, offset: usize) -> usize {
        self.line_index(offset.min(self.source.len())) + 1
    }

    pub(super) fn position(&self, offset: usize) -> Position {
        let offset = offset.min(self.source.len());
        let line = self.line_index(offset);
        let start = self.line_start(line);
        let column = excerpt(self.source, start..offset).chars().count() + 1;

        Position::new(line + 1, column)
    }

    pub(super) fn end(&self) -> Position {
        self.position(self.source.len())
    }
}

pub(super) struct Located {
    pub(super) position: Position,
    pub(super) line_start: bool,
    pub(super) indent: usize,
}

/// Comments have zero indentation width. Only actual whitespace outside them
/// may indent the first code token; whitespace inside a block is not layout.
pub(super) struct Cursor {
    line: usize,
    offset: usize,
    column: usize,
    blank: bool,
    indent: usize,
    comment: usize,
}

impl Cursor {
    pub(super) fn new() -> Self {
        Cursor {
            line: 0,
            offset: 0,
            column: 0,
            blank: true,
            indent: 0,
            comment: 0,
        }
    }

    pub(super) fn locate(
        &mut self,
        lines: &Lines<'_>,
        comments: &[Range<usize>],
        start: usize,
    ) -> Located {
        let start = start.min(lines.source.len());
        let line = lines.line_index(start);
        if line != self.line || start < self.offset {
            let comment = comments.partition_point(|comment| comment.end <= lines.line_start(line));
            *self = Cursor {
                line,
                offset: lines.line_start(line),
                comment,
                ..Cursor::new()
            };
        }
        for (index, character) in excerpt(lines.source, self.offset..start).char_indices() {
            let at = self.offset + index;
            while comments
                .get(self.comment)
                .is_some_and(|comment| comment.end <= at)
            {
                self.comment += 1;
            }
            self.column += 1;
            if comments
                .get(self.comment)
                .is_none_or(|comment| comment.start > at)
            {
                self.blank &= character.is_whitespace();
                self.indent += if character == '\t' { 4 } else { 1 };
            }
        }
        self.offset = start;
        Located {
            position: Position::new(line + 1, self.column + 1),
            line_start: self.blank,
            indent: self.indent,
        }
    }
}

/// Turns the flat token stream into a block-structured one by inserting
/// `Indent`, `Dedent` and `Newline` tokens. Layout is suppressed inside `(` and
/// `[`.
pub(super) fn layout(scanned: Vec<Scanned>, end: Position) -> Vec<Spanned> {
    let mut layout = Layout::new();
    let mut depth = 0usize;

    for item in scanned {
        if item.token == Token::Newline {
            if depth == 0 {
                layout.pending_newline = true;
            }
            continue;
        }

        let depth_before = depth;

        match item.token {
            Token::LeftParen | Token::LeftBracket => depth += 1,
            Token::RightParen | Token::RightBracket => depth = depth.saturating_sub(1),
            _ => {}
        }

        if depth_before == 0 {
            layout.separate(&item);
        }

        layout.previous = item.position;
        layout.push(item.token, item.position);
    }

    layout.finish(end)
}

struct Layout {
    output: Vec<Spanned>,
    indents: Vec<usize>,
    pending_newline: bool,
    // An end-of-line belongs to the line it ends, not to the one that follows.
    previous: Position,
}

impl Layout {
    fn new() -> Self {
        Layout {
            output: Vec::new(),
            indents: vec![0],
            pending_newline: false,
            previous: Position::new(1, 1),
        }
    }

    fn push(&mut self, token: Token, position: Position) {
        self.output.push(Spanned { token, position });
    }

    fn separate(&mut self, item: &Scanned) {
        if item.line_start {
            if self.pending_newline && !self.output.is_empty() {
                self.push(Token::Newline, self.previous);
            }
            self.pending_newline = false;
            self.indent(item.indent, item.position);
        } else if self.pending_newline {
            self.push(Token::Newline, self.previous);
            self.pending_newline = false;
        }
    }

    fn indent(&mut self, indent: usize, position: Position) {
        let current = self.indents.last().copied().unwrap_or_default();

        if indent > current {
            self.indents.push(indent);
            self.push(Token::Indent, position);
        } else if indent < current {
            while self.indents.len() > 1 && self.indents.last().is_some_and(|&top| top > indent) {
                self.indents.pop();
                self.push(Token::Dedent, position);
            }
        }

        debug_assert_eq!(self.indents.first(), Some(&0));
        debug_assert!(self.indents.is_sorted_by(|lower, upper| lower < upper));
    }

    fn finish(mut self, end: Position) -> Vec<Spanned> {
        if self.pending_newline {
            self.push(Token::Newline, self.previous);
        }

        while self.indents.len() > 1 {
            self.indents.pop();
            self.push(Token::Dedent, end);
        }

        self.push(Token::Eof, end);
        self.output
    }
}

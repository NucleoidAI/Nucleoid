use super::Parser;
use super::template::{
    Pieces, Remainder, UNTERMINATED_TEMPLATE, interpolation_close, template_position,
};
use crate::error::{Error, Position, Result};
use crate::lang::ast::Expr;
use crate::lang::ast::lexer::{continues_name, escaped, excerpt, starts_name};

const UNTERMINATED_F_STRING: &str = "Unterminated f-string expression";
const SINGLE_BRACE: &str = "Single '}' is not allowed in an f-string";
const TEMPLATE: Remainder = Remainder::Rejected("template");
const F_STRING: Remainder = Remainder::Rejected("f-string");

fn located(message: &str, origin: Position, raw: &str, index: usize) -> Error {
    Error::syntax(message).at(template_position(
        Position::new(1, 1),
        origin,
        excerpt(raw, 0..index),
    ))
}

fn name_end(raw: &str, start: usize) -> usize {
    let rest = raw.get(start..).unwrap_or_default();
    start
        + rest
            .find(|character: char| !continues_name(character))
            .unwrap_or(rest.len())
}

impl Parser {
    pub(super) fn string_template(&mut self, raw: &str) -> Result<Expr> {
        let origin = self.previous_position();
        let mut pieces = Pieces::default();
        let mut characters = raw.char_indices().peekable();

        while let Some((index, character)) = characters.next() {
            let next = characters.peek().map(|(_, next)| *next);
            let (span, resume, remainder) = match (character, next) {
                ('\\', Some(escape)) => {
                    characters.next();
                    pieces.text(escaped(escape));
                    continue;
                }
                ('$', Some('{')) => {
                    let start = index + 2;
                    let end = interpolation_close(raw, start, origin)?
                        .ok_or_else(|| located(UNTERMINATED_TEMPLATE, origin, raw, index))?;
                    (start..end, end + 1, TEMPLATE)
                }
                ('$', Some(name)) if starts_name(name) => {
                    let start = index + 1;
                    let end = name_end(raw, start);
                    (start..end, end, Remainder::Ignored)
                }
                _ => {
                    pieces.text(character);
                    continue;
                }
            };
            pieces.interpolation(self.interpolation(raw, span, origin, remainder)?);
            while characters.next_if(|(offset, _)| *offset < resume).is_some() {}
        }

        Ok(pieces.interpolated())
    }

    pub(super) fn f_string(&mut self, raw: &str) -> Result<Expr> {
        let prefix = self.previous_position();
        let origin = Position::new(prefix.line, prefix.column + 1);
        let mut pieces = Pieces::default();
        let mut characters = raw.char_indices().peekable();

        while let Some((index, character)) = characters.next() {
            let next = characters.peek().map(|(_, next)| *next);
            match (character, next) {
                ('\\', Some(escape)) => {
                    characters.next();
                    pieces.text(escaped(escape));
                }
                ('{', Some('{')) | ('}', Some('}')) => {
                    characters.next();
                    pieces.text(character);
                }
                ('{', _) => {
                    let start = index + 1;
                    let end = interpolation_close(raw, start, origin)?
                        .ok_or_else(|| located(UNTERMINATED_F_STRING, origin, raw, index))?;
                    pieces.interpolation(self.interpolation(raw, start..end, origin, F_STRING)?);
                    while characters.next_if(|(offset, _)| *offset <= end).is_some() {}
                }
                ('}', _) => return Err(located(SINGLE_BRACE, origin, raw, index)),
                _ => pieces.text(character),
            }
        }

        Ok(pieces.interpolated())
    }
}

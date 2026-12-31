use std::ops::Range;

use super::{ExpressionContext, Parser};
use crate::error::{Error, Position, Result};
use crate::lang::ast::lexer::{
    Inequality, Token, excerpt, interpolation_end, lua_interpolation_end,
};
use crate::lang::ast::{Expr, TemplatePart};

pub(super) const UNTERMINATED_TEMPLATE: &str = "Unterminated template expression";
pub(super) const TEMPLATE_FORM: &str = "template";

#[derive(Clone, Copy)]
pub(super) enum Remainder {
    Ignored,
    Rejected(&'static str),
}

#[derive(Default)]
pub(super) struct Pieces {
    parts: Vec<TemplatePart>,
    literal: String,
}

impl Pieces {
    pub(super) fn text(&mut self, character: char) {
        self.literal.push(character);
    }

    pub(super) fn interpolation(&mut self, expression: Expr) {
        self.flush();
        self.parts.push(TemplatePart::Expression(expression));
    }

    pub(super) fn into_parts(mut self) -> Vec<TemplatePart> {
        self.flush();
        self.parts
    }

    pub(super) fn interpolated(self) -> Expr {
        if self.parts.is_empty() {
            return Expr::String(self.literal);
        }
        Expr::Interpolated(self.into_parts())
    }

    fn flush(&mut self) {
        if !self.literal.is_empty() {
            self.parts
                .push(TemplatePart::Literal(std::mem::take(&mut self.literal)));
        }
    }
}

pub(super) fn template_position(relative: Position, origin: Position, prefix: &str) -> Position {
    let newlines = prefix.bytes().filter(|byte| *byte == b'\n').count();
    let column = match prefix.rsplit_once('\n') {
        Some((_, tail)) => tail.chars().count() + 1,
        None => origin.column + 1 + prefix.chars().count(),
    };
    Position::new(
        origin.line + newlines + relative.line - 1,
        if relative.line == 1 {
            column + relative.column - 1
        } else {
            relative.column
        },
    )
}

/// Secondary parsers report relative positions; diagnostics retain the location
/// in the caller's original template, including Unicode and newlines.
fn template_error(error: Error, origin: Position, prefix: &str) -> Error {
    let Some(relative) = error.position() else {
        return error;
    };
    error.at(template_position(relative, origin, prefix))
}

impl Parser {
    pub(super) fn template(&mut self, raw: &str) -> Result<Expr> {
        let origin = self.previous_position();
        let mut pieces = Pieces::default();
        let mut characters = raw.char_indices().peekable();

        while let Some((index, character)) = characters.next() {
            if character == '\\' {
                if let Some((_, escaped)) = characters.next() {
                    pieces.text(match escaped {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                }
                continue;
            }

            if character != '$' || characters.peek().map(|(_, next)| *next) != Some('{') {
                pieces.text(character);
                continue;
            }

            let start = index + 2;
            let Some(end) = self.interpolation_close(raw, start, origin)? else {
                return Err(self.error(UNTERMINATED_TEMPLATE));
            };

            pieces.interpolation(self.interpolation(
                raw,
                start..end,
                origin,
                Remainder::Ignored,
            )?);

            while let Some((offset, _)) = characters.peek() {
                if *offset <= end {
                    characters.next();
                } else {
                    break;
                }
            }
        }

        Ok(Expr::Template(pieces.into_parts()))
    }

    pub(super) fn interpolation_close(
        &self,
        raw: &str,
        start: usize,
        origin: Position,
    ) -> Result<Option<usize>> {
        let body = raw.get(start..).unwrap_or_default();
        let end = match self.origin.inequality {
            Inequality::Accepted => interpolation_end(body),
            Inequality::Lua => lua_interpolation_end(body),
        };
        Ok(end
            .map_err(|error| template_error(error, origin, excerpt(raw, 0..start)))?
            .map(|offset| start + offset))
    }

    pub(super) fn previous_position(&self) -> Position {
        self.position
            .checked_sub(1)
            .and_then(|previous| self.tokens.get(previous))
            .map_or_else(|| self.here(), |spanned| spanned.position)
    }

    pub(super) fn interpolation(
        &mut self,
        raw: &str,
        span: Range<usize>,
        origin: Position,
        remainder: Remainder,
    ) -> Result<Expr> {
        let prefix = excerpt(raw, 0..span.start);
        let (expression, misplaced_every) =
            self.interpolated_expression(excerpt(raw, span), remainder);
        self.adopt(misplaced_every.map(|relative| template_position(relative, origin, prefix)));
        expression.map_err(|error| template_error(error, origin, prefix))
    }

    fn interpolated_expression(
        &mut self,
        source: &str,
        remainder: Remainder,
    ) -> (Result<Expr>, Option<Position>) {
        let origin = self.inner_origin(self.origin.ceiling, self.origin.tokens);
        let fresh = match Parser::from_source_within(source, origin) {
            Ok(fresh) => fresh,
            Err(error) => return (Err(error), None),
        };
        let mut parser = Parser {
            words: self.words,
            lists: self.lists,
            list_separators: self.list_separators,
            object_values: self.object_values,
            additional_stage: self.additional_stage,
            stage_readings: self.stage_readings,
            selves: self.selves,
            sections: self.sections,
            ranges: self.ranges,
            run: self.run.without_members(),
            ..fresh
        };
        parser.inherit_thens(&self.thens);
        let expression = match remainder {
            // Trailing tokens after an interpolated expression are ignored,
            // so a top-level `lambda` keeps its accepted name reading here
            // and a trailing Python-style `if` stays ignored.
            Remainder::Ignored => parser.leading_expression(ExpressionContext::Interpolation),
            Remainder::Rejected(form) => parser.whole_expression(form),
        };
        self.solve_header = self.solve_header.max(parser.solve_header);
        self.thens.begun |= parser.thens.begun;
        self.stage_readings = parser.stage_readings;
        (expression, parser.misplaced_every)
    }

    pub(super) fn whole_expression(&mut self, form: &str) -> Result<Expr> {
        self.skip_layout();
        let expression =
            self.nested_expression_in(ExpressionContext::Interpolation, Self::conditional)?;
        self.skip_layout();
        match self.peek() {
            Token::Eof => Ok(expression),
            other => Err(self.error(format!(
                "Unexpected {} in {form} expression",
                other.describe()
            ))),
        }
    }
}

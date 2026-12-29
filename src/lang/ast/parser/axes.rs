use super::paths::spelled;
use super::selectors::Selectors;
use super::{MAX_CHAIN, Parser};
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Spanned, Token};
use crate::lang::ast::{Axis, Expr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Axes {
    Accepted,
    Read,
}

fn ends_at(token: &Token, width: usize, selectors: Selectors) -> bool {
    match token {
        Token::ClassRef(name) => name.chars().count() + 1 == width,
        Token::RightParen | Token::RightBracket | Token::RightBrace => width == 1,
        Token::Dot => selectors == Selectors::Read && width == 1,
        token => spelled(token, width),
    }
}

fn touching(tokens: &[Spanned], index: usize, selectors: Selectors) -> bool {
    let Some(before) = index.checked_sub(1).and_then(|before| tokens.get(before)) else {
        return false;
    };
    tokens.get(index).is_some_and(|bracket| {
        bracket.token == Token::LeftBracket
            && bracket.position.line == before.position.line
            && bracket
                .position
                .column
                .checked_sub(before.position.column)
                .is_some_and(|width| ends_at(&before.token, width, selectors))
    })
}

fn fold(object: Expr, axes: Vec<Axis>) -> Expr {
    let mut expression = object;
    let mut axes = axes.into_iter().peekable();
    while let Some(axis) = axes.next() {
        if matches!(axis, Axis::Index(_)) || axes.peek().is_none() {
            expression = axis.single(expression);
        } else {
            let mut fanned = vec![axis];
            fanned.extend(axes);
            return Expr::Subscript {
                object: Box::new(expression),
                axes: fanned,
            };
        }
    }
    expression
}

impl Parser {
    pub(super) fn mentions_axes(&self) -> bool {
        let mut open = Vec::new();
        for (index, spanned) in self.tokens.iter().enumerate() {
            match spanned.token {
                Token::LeftBracket => {
                    open.push(touching(&self.tokens, index, self.origin.selectors));
                }
                Token::LeftParen | Token::LeftBrace => open.push(false),
                Token::RightParen | Token::RightBracket | Token::RightBrace => {
                    open.pop();
                }
                Token::Comma if open.last() == Some(&true) => return true,
                _ => {}
            }
        }
        self.mentions_templates()
    }

    pub(super) fn subscript(&mut self, object: Expr, chain: &mut usize) -> Result<Expr> {
        let multiple = self.run.axes == Axes::Read
            && touching(&self.tokens, self.position, self.origin.selectors);
        self.advance();
        let mut axes = vec![self.axis(multiple)?];
        while multiple && self.continues_axes() {
            *chain += 1;
            if *chain > MAX_CHAIN {
                return Err(self.error("Expression has too many parts"));
            }
            self.advance();
            axes.push(self.axis(multiple)?);
        }
        self.expect(&Token::RightBracket)?;
        Ok(fold(object, axes))
    }

    fn continues_axes(&self) -> bool {
        self.check(&Token::Comma)
            && (self.peek_at(1) == &Token::Colon
                || self.begins_operand(1)
                || self.owns_then(1, Keyword::If))
    }

    fn axis(&mut self, multiple: bool) -> Result<Axis> {
        if self.eat(&Token::Colon) {
            return self.slice_axis(None, multiple);
        }

        let index = self.reserved(Self::clause_expression)?;

        if self.eat(&Token::Colon) {
            return self.slice_axis(Some(Box::new(index)), multiple);
        }

        Ok(Axis::Index(Box::new(index)))
    }

    fn slice_axis(&mut self, start: Option<Box<Expr>>, multiple: bool) -> Result<Axis> {
        let end = self.slice_part(multiple)?;

        if !self.eat(&Token::Colon) {
            return Ok(Axis::Slice { start, end });
        }

        let step = self.slice_part(multiple)?;
        Ok(Axis::SteppedSlice { start, end, step })
    }

    fn slice_part(&mut self, multiple: bool) -> Result<Option<Box<Expr>>> {
        if self.check(&Token::RightBracket)
            || self.check(&Token::Colon)
            || (multiple && self.check(&Token::Comma))
        {
            return Ok(None);
        }

        let part = self.reserved(|parser| parser.within(true, Self::expression))?;
        Ok(Some(Box::new(part)))
    }
}

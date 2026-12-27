use std::mem;

use super::{ExpressionContext, Parser};
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Spanned, Token};
use crate::lang::ast::{Expr, Stmt};

const THROW: Token = Token::Keyword(Keyword::Throw);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Throws {
    Accepted,
    Read,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Handler {
    Absent,
    Catch,
}

fn opens_throw(token: &Token) -> bool {
    matches!(
        token,
        Token::QuestionQuestion
            | Token::OrOr
            | Token::Question
            | Token::Colon
            | Token::Then
            | Token::Keyword(Keyword::Or | Keyword::Else)
    )
}

fn opens_body_throw(body: &[Spanned]) -> bool {
    body.iter()
        .find(|spanned| {
            !matches!(
                spanned.token,
                Token::Newline | Token::Semicolon | Token::Indent
            )
        })
        .is_some_and(|spanned| spanned.token == THROW)
}

impl Parser {
    pub(super) fn mentions_throws(&self) -> bool {
        self.tokens.windows(2).any(|pair| {
            matches!(pair, [opening, throw] if opens_throw(&opening.token) && throw.token == THROW)
        }) || self
            .tokens
            .split(|spanned| spanned.token.is_arrow())
            .skip(1)
            .any(opens_body_throw)
            || self.templates_mention(Keyword::Throw.as_str())
    }

    pub(super) fn thrown_or(
        &mut self,
        context: ExpressionContext,
        operand: impl FnOnce(&mut Self) -> Result<Expr>,
    ) -> Result<Expr> {
        if self.run.throws == Throws::Accepted || !self.check(&THROW) {
            return operand(self);
        }
        self.advance();
        let exception = self.expression_in(context)?;
        Ok(Expr::Throw(Box::new(exception)))
    }

    pub(super) fn expression_body(&mut self) -> Result<Expr> {
        let context = self.context;
        self.thrown_or(context, |body| body.expression_in(context))
    }

    pub(super) fn throw_statement(&mut self) -> Result<Stmt> {
        self.advance();
        if self.handler == Handler::Catch && self.ends_rethrow() {
            return Ok(Stmt::Rethrow);
        }
        self.expression().map(Stmt::Throw)
    }

    fn ends_rethrow(&self) -> bool {
        self.ends_line_statement() || self.starts_except_header()
    }

    pub(super) fn with_handler<T>(
        &mut self,
        handler: Handler,
        parse: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let outer = mem::replace(&mut self.handler, handler);
        let parsed = parse(self);
        self.handler = outer;
        parsed
    }
}

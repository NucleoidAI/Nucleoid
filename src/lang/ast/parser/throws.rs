use super::{ExpressionContext, Parser};
use crate::error::Result;
use crate::lang::ast::Expr;
use crate::lang::ast::lexer::{Keyword, Spanned, Token};

const THROW: Token = Token::Keyword(Keyword::Throw);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Throws {
    Accepted,
    Read,
}

fn opens_throw(token: &Token) -> bool {
    matches!(
        token,
        Token::QuestionQuestion
            | Token::OrOr
            | Token::Question
            | Token::Colon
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
            || self.tokens.iter().any(|spanned| {
                spanned
                    .token
                    .template_text()
                    .is_some_and(|raw| raw.contains(Keyword::Throw.as_str()))
            })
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
}

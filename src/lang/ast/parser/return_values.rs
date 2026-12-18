use std::iter;

use super::{ExpressionContext, Parser};
use crate::error::{Error, Result};
use crate::lang::ast::Expr;
use crate::lang::ast::lexer::{Keyword, Token};

const RETURN: Token = Token::Keyword(Keyword::Return);

const SEPARATOR: &str = ",";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReturnValues {
    Accepted,
    Read,
}

pub(super) fn ends_return(token: &Token) -> bool {
    matches!(
        token,
        Token::Newline | Token::Semicolon | Token::Dedent | Token::RightBrace | Token::Eof
    )
}

fn assigns(value: &Expr) -> bool {
    matches!(value, Expr::Assign { .. })
}

impl Parser {
    pub(super) fn mentions_return_values(&self) -> bool {
        self.mentions_comma_values(&RETURN, Keyword::Return.as_str())
    }

    pub(super) fn mentions_comma_values(&self, head: &Token, spelling: &str) -> bool {
        let holds = |wanted: &Token| self.tokens.iter().any(|spanned| &spanned.token == wanted);
        holds(head) && holds(&Token::Comma)
            || self.templates_mention(spelling) && self.templates_mention(SEPARATOR)
    }

    pub(super) fn return_value(&mut self) -> Result<Expr> {
        let first = self.expression()?;
        if self.run.return_values == ReturnValues::Accepted
            || assigns(&first)
            || !self.separates_value()
        {
            return Ok(first);
        }
        let later = self.later_values(ExpressionContext::Ordinary, assigns)?;
        Ok(Expr::List(iter::once(first).chain(later).collect()))
    }

    pub(super) fn later_values(
        &mut self,
        context: ExpressionContext,
        rejects: impl Fn(&Expr) -> bool,
    ) -> Result<Vec<Expr>> {
        let mut values = Vec::new();
        while self.separates_value() {
            self.advance();
            let start = self.position;
            let at = self.here();
            let value = self.expression_in(context)?;
            debug_assert!(self.position > start);
            if rejects(&value) {
                return Err(
                    Error::syntax(format!("Unexpected {}", Token::Comma.describe())).at(at),
                );
            }
            values.push(value);
        }
        Ok(values)
    }

    pub(super) fn separates_value(&self) -> bool {
        self.check(&Token::Comma)
            && !ends_return(self.peek_at(1))
            && !self.starts_line(0)
            && !self.starts_line(1)
    }

    fn starts_line(&self, offset: usize) -> bool {
        self.tokens
            .get(self.position + offset)
            .is_some_and(|spanned| {
                self.line_starts
                    .binary_search_by_key(
                        &(spanned.position.line, spanned.position.column),
                        |start| (start.line, start.column),
                    )
                    .is_ok()
            })
    }
}

#[cfg(test)]
mod tests;

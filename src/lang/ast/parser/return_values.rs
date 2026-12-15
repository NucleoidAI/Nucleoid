use super::Parser;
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
        let holds = |wanted: &Token| self.tokens.iter().any(|spanned| &spanned.token == wanted);
        holds(&RETURN) && holds(&Token::Comma)
            || self.templates_mention(Keyword::Return.as_str()) && self.templates_mention(SEPARATOR)
    }

    pub(super) fn return_value(&mut self) -> Result<Expr> {
        let first = self.expression()?;
        if self.run.return_values == ReturnValues::Accepted
            || assigns(&first)
            || !self.separates_value()
        {
            return Ok(first);
        }
        let mut values = vec![first];
        while self.separates_value() {
            self.advance();
            let start = self.position;
            let at = self.here();
            let value = self.expression()?;
            debug_assert!(self.position > start);
            if assigns(&value) {
                return Err(
                    Error::syntax(format!("Unexpected {}", Token::Comma.describe())).at(at),
                );
            }
            values.push(value);
        }
        Ok(Expr::List(values))
    }

    fn separates_value(&self) -> bool {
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

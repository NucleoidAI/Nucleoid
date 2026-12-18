use super::{ArgumentContext, Parser};
use crate::error::Result;
use crate::lang::ast::Expr;
use crate::lang::ast::lexer::Token;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ArgumentRows {
    Accepted,
    Read,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ArgumentList {
    Call,
    Row,
}

impl ArgumentList {
    pub(super) fn ends_argument(self, token: &Token) -> bool {
        match token {
            Token::Comma | Token::RightParen => true,
            Token::Semicolon => self == ArgumentList::Row,
            _ => false,
        }
    }
}

fn names_chain(callee: &Expr) -> bool {
    let mut head = callee;
    while let Expr::Member { object, .. } = head {
        head = object;
    }
    matches!(head, Expr::Identifier(_) | Expr::This | Expr::ClassRef(_))
}

impl Parser {
    pub(super) fn mentions_argument_rows(&self) -> bool {
        self.mentions_rows_in(&Token::LeftParen)
    }

    pub(super) fn opens_argument(&self, token: &Token) -> bool {
        match token {
            Token::LeftParen | Token::Comma => true,
            Token::Semicolon => self.run.argument_rows == ArgumentRows::Read,
            _ => false,
        }
    }

    pub(super) fn reads_argument_rows(&self, callee: &Expr) -> bool {
        self.run.argument_rows == ArgumentRows::Read
            && names_chain(callee)
            && self.list_holds(&Token::Semicolon)
    }

    pub(super) fn argument_rows(
        &mut self,
        callee: &Expr,
        context: ArgumentContext,
    ) -> Result<Expr> {
        let mut rows = vec![self.argument_row(callee, context)?];
        while self.eat(&Token::Semicolon) && !self.check(&Token::RightParen) {
            rows.push(self.argument_row(callee, context)?);
        }
        self.expect(&Token::RightParen)?;
        Ok(Expr::List(rows))
    }

    fn argument_row(&mut self, callee: &Expr, context: ArgumentContext) -> Result<Expr> {
        self.nested_expression(|parser| {
            let mut arguments = Vec::new();
            loop {
                let start = parser.position;
                let named = parser.starts_named_argument();
                arguments.push(parser.call_argument(context, ArgumentList::Row)?);
                debug_assert!(parser.position > start);

                let separated = parser.eat(&Token::Comma)
                    || (named && parser.continues_named_arguments(context));
                if !separated || parser.check(&Token::Semicolon) || parser.check(&Token::RightParen)
                {
                    return Ok(Expr::Call {
                        callee: Box::new(callee.clone()),
                        arguments,
                    });
                }
            }
        })
    }
}

#[cfg(test)]
mod tests;

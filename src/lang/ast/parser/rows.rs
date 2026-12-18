use super::Parser;
use super::members::{Literal, Written};
use crate::error::Result;
use crate::lang::ast::Expr;
use crate::lang::ast::lexer::Token;

const ROW_SEPARATOR: char = ';';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rows {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_rows(&self) -> bool {
        self.mentions_rows_in(&Token::LeftBracket)
    }

    pub(super) fn mentions_rows_in(&self, opener: &Token) -> bool {
        let mut open: Vec<&Token> = Vec::new();
        for spanned in &self.tokens {
            match &spanned.token {
                token @ (Token::LeftParen | Token::LeftBracket | Token::LeftBrace) => {
                    open.push(token);
                }
                Token::RightParen | Token::RightBracket | Token::RightBrace => {
                    open.pop();
                }
                Token::Semicolon if open.last() == Some(&opener) => return true,
                token
                    if token
                        .template_text()
                        .is_some_and(|raw| raw.contains(ROW_SEPARATOR)) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    pub(super) fn list_holds_rows(&self) -> bool {
        self.run.rows == Rows::Read && self.list_holds(&Token::Semicolon)
    }

    pub(super) fn list_rows(&mut self) -> Result<Expr> {
        let mut rows = Vec::new();

        while !self.check(&Token::RightBracket) {
            let start = self.position;
            let row = self.nested_expression(Self::list_row)?;
            debug_assert!(self.position > start);
            rows.push(row);

            if !self.eat(&Token::Semicolon) {
                break;
            }
        }

        self.expect(&Token::RightBracket)?;
        Ok(Expr::List(rows))
    }

    fn list_row(&mut self) -> Result<Expr> {
        let mut cells = Vec::new();

        loop {
            let start = self.position;
            let mut cell = self.within(true, Self::item)?;
            debug_assert!(self.position > start);
            self.items.mark(start, self.position, &mut cell);
            let written = Written::after(&cells);
            cells.push(self.conditional_member(start, cell, Literal::Row, written));

            let separated = self.eat(&Token::Comma) || self.list_line_break();
            if !separated || self.check(&Token::Semicolon) || self.check(&Token::RightBracket) {
                return Ok(Expr::List(cells));
            }
        }
    }
}

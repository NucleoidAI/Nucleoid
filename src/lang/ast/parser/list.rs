use super::Parser;
use super::cursor::holds;
use super::members::{Literal, Written};
use crate::error::Result;
use crate::lang::ast::Expr;
use crate::lang::ast::lexer::Token;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ListSeparators {
    Commas,
    PhysicalLines,
}

impl Parser {
    pub(super) fn list_literal(&mut self) -> Result<Expr> {
        if self.list_holds_rows() {
            return self.list_rows();
        }
        let mut items = Vec::new();

        while !self.check(&Token::RightBracket) {
            let start = self.position;
            let mut item = if items.is_empty() {
                self.list_head()?
            } else {
                self.within(true, Self::item)?
            };
            debug_assert!(self.position > start);
            if items.is_empty() && self.starts_comprehension() {
                return self.comprehension(start, item);
            }
            self.items.mark(start, self.position, &mut item);
            let written = Written::after(&items);
            items.push(self.conditional_member(start, item, Literal::List, written));

            if !self.eat(&Token::Comma) && !self.list_line_break() {
                break;
            }
        }

        self.expect(&Token::RightBracket)?;
        Ok(Expr::List(items))
    }

    pub(super) fn list_line_break(&self) -> bool {
        self.list_separators == ListSeparators::PhysicalLines
            && !matches!(self.peek(), Token::Identifier(name) if name == "is")
            && holds(&self.line_breaks, self.here())
    }

    pub(super) fn list_holds(&self, wanted: &Token) -> bool {
        let mut depth = 0usize;
        for spanned in self.tokens.iter().skip(self.position) {
            match &spanned.token {
                Token::LeftParen | Token::LeftBracket | Token::LeftBrace => depth += 1,
                Token::RightParen | Token::RightBracket | Token::RightBrace => {
                    let Some(outer) = depth.checked_sub(1) else {
                        return false;
                    };
                    depth = outer;
                }
                token if depth == 0 && token == wanted => return true,
                _ => {}
            }
        }
        false
    }
}

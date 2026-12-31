use super::argument_rows::ArgumentList;
use super::braces::Origin;
use super::{MAX_CHAIN, Parser};
use crate::error::Result;
use crate::lang::ast::lexer::Token;
use crate::lang::ast::{Expr, Function};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Selectors {
    #[default]
    Accepted,
    Read,
}

pub(super) fn read<T>(source: &str, parse: impl Fn(&mut Parser) -> Result<T>) -> Result<T> {
    read_within(source, Origin::default(), parse)
}

pub(super) fn read_within<T>(
    source: &str,
    base: Origin,
    parse: impl Fn(&mut Parser) -> Result<T>,
) -> Result<T> {
    let (failed, mentioned) = {
        let mut accepted = Parser::from_source_within(source, base.clone())?;
        match accepted.attempt(&parse) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => (error, accepted.mentions_subscript_selectors()),
        }
    };
    if !mentioned {
        return Err(failed);
    }
    let origin = Origin {
        selectors: Selectors::Read,
        ..base
    };
    Parser::from_source_within(source, origin)
        .and_then(|mut selecting| selecting.attempt(&parse))
        .map_err(|_| failed)
}

fn dot_then_bracket(raw: &str) -> bool {
    raw.split_once('.')
        .is_some_and(|(_, after)| after.contains('['))
}

impl Parser {
    fn mentions_subscript_selectors(&self) -> bool {
        let dotted = self.tokens.windows(2).any(|pair| {
            matches!(pair, [dot, bracket]
                if dot.token == Token::Dot && bracket.token == Token::LeftBracket)
        });
        dotted
            || self
                .tokens
                .iter()
                .any(|spanned| spanned.token.template_text().is_some_and(dot_then_bracket))
    }

    pub(super) fn starts_subscript_selector(&self, list: ArgumentList) -> bool {
        self.origin.selectors == Selectors::Read
            && self.check(&Token::Dot)
            && self.peek_at(1) == &Token::LeftBracket
            && self.subscripts_end_argument(list)
    }

    fn subscripts_end_argument(&self, list: ArgumentList) -> bool {
        let mut open = 1;
        for _ in 1..MAX_CHAIN {
            let Some(close) = self.closing_bracket(open) else {
                return false;
            };
            let next = self.peek_at(close + 1);
            if next != &Token::LeftBracket {
                return list.ends_argument(next);
            }
            open = close + 1;
        }
        false
    }

    fn closing_bracket(&self, open: usize) -> Option<usize> {
        debug_assert_eq!(self.peek_at(open), &Token::LeftBracket);
        let mut depth = 0_usize;
        let tokens = self.tokens.iter().skip(self.position + open);
        for (index, spanned) in tokens.enumerate() {
            match spanned.token {
                Token::LeftParen | Token::LeftBracket | Token::LeftBrace => depth += 1,
                Token::RightParen | Token::RightBracket | Token::RightBrace => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        let closed = spanned.token == Token::RightBracket;
                        return closed.then_some(open + index);
                    }
                }
                _ => {}
            }
        }
        None
    }

    pub(super) fn subscript_selector(&mut self, list: ArgumentList) -> Result<Expr> {
        self.advance();
        let mut body = Function::unnamed_parameter();
        let mut chain = 1;
        while self.check(&Token::LeftBracket) {
            body = self.subscript(body, &mut chain)?;
            chain += 1;
            if chain > MAX_CHAIN {
                return Err(self.error("Expression has too many parts"));
            }
        }
        debug_assert!(list.ends_argument(self.peek()));
        Ok(Expr::Function(Function::subscript_selector(body)))
    }
}

#[cfg(test)]
mod tests;

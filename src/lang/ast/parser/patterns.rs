use super::{ParameterList, Parser};
use crate::error::Result;
use crate::lang::ast::Expr;
use crate::lang::ast::lexer::{Spanned, Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Patterns {
    Accepted,
    Read,
}

fn pattern_end(tokens: &[Spanned], start: usize) -> Option<usize> {
    let token = |index: usize| tokens.get(index).map(|spanned| &spanned.token);
    if token(start) != Some(&Token::LeftBracket) {
        return None;
    }
    let mut index = start + 1;
    loop {
        if !matches!(token(index), Some(Token::Identifier(_))) {
            return None;
        }
        index += 1;
        match token(index) {
            Some(Token::Comma) => index += 1,
            Some(Token::RightBracket) => return Some(index + 1),
            _ => return None,
        }
    }
}

fn closes_parameter(token: Option<&Token>) -> bool {
    matches!(token, Some(Token::Comma | Token::RightParen))
}

fn opens_body(token: Option<&Token>) -> bool {
    token.is_some_and(Token::is_arrow)
}

fn followed(tokens: &[Spanned], start: usize, by: impl Fn(Option<&Token>) -> bool) -> bool {
    pattern_end(tokens, start).is_some_and(|end| by(tokens.get(end).map(|spanned| &spanned.token)))
}

impl Parser {
    pub(super) fn mentions_patterns(&self) -> bool {
        (0..self.tokens.len()).any(|index| {
            followed(&self.tokens, index, |next| {
                closes_parameter(next) || opens_body(next)
            })
        }) || self.mentions_templates()
    }

    pub(super) fn starts_list_pattern(&self) -> bool {
        self.run.patterns == Patterns::Read
            && followed(&self.tokens, self.position, closes_parameter)
    }

    pub(super) fn list_pattern(&mut self) -> Result<Vec<String>> {
        self.expect(&Token::LeftBracket)?;
        let mut names = Vec::new();
        loop {
            match self.advance() {
                Token::Identifier(name) => names.push(name),
                other => {
                    return Err(
                        self.error(format!("Expected a name but found {}", other.describe()))
                    );
                }
            }
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        self.expect(&Token::RightBracket)?;
        Ok(names)
    }

    pub(super) fn pattern_arrow(&mut self) -> Result<Option<Expr>> {
        if self.run.patterns != Patterns::Read || !followed(&self.tokens, self.position, opens_body)
        {
            return Ok(None);
        }
        let mut list = ParameterList::default();
        list.push_pattern(self.list_pattern()?);
        self.expect_arrow()?;
        self.arrow_body(list).map(Some)
    }
}

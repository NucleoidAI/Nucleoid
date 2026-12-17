use super::Parser;
use super::paths::repetition;
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::lexer::{Spanned, Token};
use crate::lang::ast::{Expr, Repetition};

const DOT: char = '.';

const LEFT_PAREN: char = '(';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PathGroups {
    Accepted,
    Read,
}

fn holds_group(raw: &str) -> bool {
    raw.split_once(DOT)
        .is_some_and(|(_, rest)| rest.contains(LEFT_PAREN))
}

fn followed(spanned: &Spanned) -> bool {
    matches!(&spanned.token, Token::Identifier(name) if name != SNAPSHOT)
}

fn names_close(tokens: &[Spanned], start: usize) -> Option<usize> {
    let mut index = start;
    while followed(tokens.get(index)?) {
        match tokens.get(index + 1)?.token {
            Token::RightParen => return Some(index + 1),
            Token::Comma if tokens.get(index + 2)?.token == Token::RightParen => {
                return Some(index + 2);
            }
            Token::Comma => index += 2,
            _ => return None,
        }
    }
    None
}

fn touches(close: &Spanned, suffix: &Spanned) -> bool {
    suffix.position.line == close.position.line
        && suffix.position.column.checked_sub(close.position.column) == Some(1)
}

pub(super) fn path(object: Expr, properties: Vec<String>, repetition: Repetition) -> Expr {
    let object = Box::new(object);
    match <[String; 1]>::try_from(properties) {
        Ok([property]) => Expr::Transitive {
            object,
            property,
            repetition,
        },
        Err(properties) => Expr::TransitiveGroup {
            object,
            properties,
            repetition,
        },
    }
}

impl Parser {
    pub(super) fn mentions_path_groups(&self) -> bool {
        self.tokens.windows(2).any(|pair| {
            matches!(pair, [dot, paren] if dot.token == Token::Dot && paren.token == Token::LeftParen)
        }) || self.tokens.iter().any(|spanned| {
            spanned
                .token
                .template_text()
                .is_some_and(holds_group)
        })
    }

    pub(super) fn path_group(&mut self) -> Option<(Vec<String>, Repetition)> {
        if self.run.path_groups == PathGroups::Accepted || !self.check(&Token::LeftParen) {
            return None;
        }
        let start = self.position + 1;
        let close = names_close(&self.tokens, start)?;
        let suffix = self.tokens.get(close + 1)?;
        let repetition = repetition(&suffix.token)?;
        let after = close + 2 - self.position;
        if !touches(self.tokens.get(close)?, suffix) || self.begins_operand(after) {
            return None;
        }
        let properties: Vec<String> = self
            .tokens
            .get(start..close)?
            .iter()
            .filter_map(|spanned| match &spanned.token {
                Token::Identifier(name) => Some(name.clone()),
                _ => None,
            })
            .collect();
        self.position = close + 2;
        Some((properties, repetition))
    }
}

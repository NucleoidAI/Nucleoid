use super::Parser;
use super::path_groups;
use crate::error::Result;
use crate::lang::ast::lexer::Token;
use crate::lang::ast::{Expr, counting};

const DOT: char = '.';

const LEFT_BRACE: char = '{';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Picks {
    Accepted,
    Read,
}

fn holds_pick(raw: &str) -> bool {
    raw.split_once(DOT)
        .is_some_and(|(_, rest)| rest.contains(LEFT_BRACE))
}

impl Parser {
    pub(super) fn mentions_picks(&self) -> bool {
        self.tokens.windows(2).any(|pair| {
            matches!(pair, [dot, brace] if dot.token == Token::Dot && brace.token == Token::LeftBrace)
        }) || self.tokens.iter().any(|spanned| {
            spanned
                .token
                .template_text()
                .is_some_and(holds_pick)
        })
    }

    pub(super) fn member_or_pick(&mut self, object: Expr) -> Result<Expr> {
        if let Some(properties) = self.pick_properties() {
            return Ok(Expr::Pick {
                object: Box::new(object),
                properties,
            });
        }
        if let Some((properties, repetition)) = self.path_group() {
            return Ok(path_groups::path(object, properties, repetition));
        }
        let property = self.member_property()?;
        Ok(self.member(object, property))
    }

    fn pick_properties(&mut self) -> Option<Vec<String>> {
        if self.run.picks == Picks::Accepted || !self.check(&Token::LeftBrace) {
            return None;
        }
        let start = self.position + 1;
        let end = counting::names_end(&self.tokens, start)?;
        let properties: Vec<String> = self
            .tokens
            .get(start..end)?
            .iter()
            .filter_map(|spanned| match &spanned.token {
                Token::Identifier(name) => Some(name.clone()),
                _ => None,
            })
            .collect();
        self.position = end;
        Some(properties)
    }
}

use super::Parser;
use super::is_assignment::{Items, begins_expression};
use super::receiver::{Dots, receiver_dot};
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::lexer::{Keyword, Spanned, Token};
use crate::lang::ast::{Expr, Repetition};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Paths {
    Accepted,
    Read,
}

pub(super) fn repetition(token: &Token) -> Option<Repetition> {
    match token {
        Token::Plus => Some(Repetition::OneOrMore),
        Token::Star => Some(Repetition::ZeroOrMore),
        _ => None,
    }
}

pub(super) fn spelled(name: &Token, width: usize) -> bool {
    match name {
        Token::Identifier(name) => name.chars().count() == width,
        Token::Keyword(keyword) => *keyword != Keyword::Null && keyword.as_str().len() == width,
        _ => false,
    }
}

pub(super) fn touches(name: &Spanned, suffix: &Spanned) -> bool {
    suffix.position.line == name.position.line
        && suffix
            .position
            .column
            .checked_sub(name.position.column)
            .is_some_and(|width| spelled(&name.token, width))
}

pub(super) fn suffixed(window: &[Spanned]) -> bool {
    let [dot, name, suffix] = window else {
        return false;
    };
    matches!(dot.token, Token::Dot | Token::DotAssign)
        && repetition(&suffix.token).is_some()
        && touches(name, suffix)
}

impl Parser {
    pub(super) fn mentions_paths(&self) -> bool {
        self.tokens.windows(3).any(suffixed) || self.mentions_templates()
    }

    pub(super) fn member(&mut self, object: Expr, property: String) -> Expr {
        match self.path_suffix(&property) {
            Some(repetition) => {
                self.advance();
                Expr::Transitive {
                    object: Box::new(object),
                    property,
                    repetition,
                }
            }
            None => Expr::Member {
                object: Box::new(object),
                property,
            },
        }
    }

    fn path_suffix(&self, property: &str) -> Option<Repetition> {
        if self.run.paths == Paths::Accepted || property == SNAPSHOT {
            return None;
        }
        let name = self.tokens.get(self.position.checked_sub(1)?)?;
        let suffix = self.tokens.get(self.position)?;
        let repetition = repetition(&suffix.token)?;
        (touches(name, suffix) && !self.begins_operand(1)).then_some(repetition)
    }

    pub(super) fn begins_operand(&self, offset: usize) -> bool {
        let index = self.position + offset;
        match self.peek_at(offset) {
            Token::Dot if self.dots == Dots::Accepted => receiver_dot(&self.tokens, index),
            Token::Dot => self.reads_at(index),
            Token::At => self.items != Items::Plain && self.variable_after(index).is_some(),
            token => begins_expression(token),
        }
    }
}

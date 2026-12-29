#[cfg(test)]
mod tests;

use std::collections::HashSet;

use nucleoid::Value;
use nucleoid::lang::ast::lexer::{Keyword, Token};
use nucleoid::state::State;

use crate::difference::instances;
use crate::tokens;

#[derive(Debug)]
pub(super) struct Operands<'run> {
    tokens: &'run [Token],
    pub(super) state: &'run State,
    unclear: HashSet<&'run str>,
}

impl<'run> Operands<'run> {
    #[must_use]
    pub(super) fn of(tokens: &'run [Token], before: &State, state: &'run State) -> Self {
        let mut unclear = tokens::parameters(tokens);
        let mut assigned = HashSet::new();
        for (preceding, following) in tokens::splits(tokens) {
            match following {
                [Token::Keyword(Keyword::In), ..] => unclear.extend(bound(preceding)),
                [
                    Token::Identifier(name),
                    Token::Assign | Token::ColonAssign,
                    ..,
                ] => {
                    let is_first = assigned.insert(name);
                    if !is_first || holds_object(name, before) {
                        unclear.insert(name);
                    }
                }
                _ => {}
            }
        }
        Self {
            tokens,
            state,
            unclear,
        }
    }

    pub(super) fn splits(&self) -> impl Iterator<Item = (&'run [Token], &'run [Token])> {
        tokens::splits(self.tokens)
    }

    #[must_use]
    pub(super) fn values(&self, path: &[Token]) -> Vec<&'run Value> {
        match path {
            [.., Token::Dot, Token::Identifier(property)] => {
                let objects = instances(self.state).map(|(_, _, object)| object);
                let values = objects.filter_map(|object| object.properties.get(property));
                values.filter(|value| !value.is_nullish()).collect()
            }
            [Token::Identifier(name)] if !self.unclear.contains(name.as_str()) => {
                self.state.variable(name).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }
}

fn holds_object(name: &str, state: &State) -> bool {
    matches!(state.variable(name), Some(Value::Object(_)))
}

fn bound(mut tokens: &[Token]) -> Vec<&str> {
    let mut names = Vec::new();
    while let [before @ .., Token::Identifier(name)] = tokens {
        names.push(name.as_str());
        match before {
            [before @ .., Token::Comma] => tokens = before,
            [.., Token::Identifier(_) | Token::Keyword(Keyword::For)] => return names,
            _ => break,
        }
    }
    Vec::new()
}

#[must_use]
pub(super) fn split_last_operand(tokens: &[Token]) -> (&[Token], &[Token]) {
    let mut before = match tokens {
        [before @ .., last] if is_literal(last) => before,
        _ => tokens,
    };
    while let [
        rest @ ..,
        Token::Identifier(_) | Token::Keyword(Keyword::This),
    ] = before
    {
        before = rest;
        match rest {
            [rest @ .., Token::Dot] => before = rest,
            _ => break,
        }
    }
    let (before, operand) = tokens.split_at(before.len());
    (operand, before)
}

#[must_use]
pub(super) fn split_first_operand(tokens: &[Token]) -> (&[Token], &[Token]) {
    let mut path = match tokens {
        [first, ..] if is_literal(first) => return tokens.split_at(1),
        [Token::Dot, path @ ..] => path,
        _ => tokens,
    };
    while let [
        Token::Identifier(_) | Token::Keyword(Keyword::This),
        after @ ..,
    ] = path
    {
        let [Token::Dot, rest @ ..] = after else {
            return tokens.split_at(tokens.len() - after.len());
        };
        path = rest;
    }
    (&[], tokens)
}

#[must_use]
pub(super) fn is_literal(token: &Token) -> bool {
    matches!(
        token,
        Token::Str(_)
            | Token::Number(_)
            | Token::StringTemplate(_)
            | Token::FString(_)
            | Token::Template(_)
    )
}

#[must_use]
pub(super) fn shown(operand: &[Token]) -> String {
    let shown = operand.iter().map(|token| match token {
        Token::Identifier(name) => name.clone(),
        Token::Keyword(keyword) => keyword.as_str().to_owned(),
        Token::Dot => ".".to_owned(),
        Token::Str(text) | Token::StringTemplate(text) => format!("{text:?}"),
        Token::Number(number) => number.to_string(),
        _ => "…".to_owned(),
    });
    shown.collect()
}

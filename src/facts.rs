mod grammar;
mod mistake;
mod program_text;
mod token;

use serde::de::IgnoredAny;

use crate::error::{Error, Position};
use crate::lang::ast::lexer::spells_name;
use crate::lang::ast::parser::MAX_NESTING;
use crate::lang::ast::{Expr, Program, Stmt, UnaryOp};
use grammar::first_mistake;
use mistake::{Mistake, Reason, moved};
pub(crate) use program_text::program_text;
use token::{Token, Tokens};

const BYTE_ORDER_MARK: char = '\u{feff}';

const ASSIGNED_VALUE_DEPTH: usize = 3;

pub(crate) fn compile(source: &str) -> Result<Program, Error> {
    let text = source.strip_prefix(BYTE_ORDER_MARK).unwrap_or(source);
    let read = if is_object(text) {
        Facts::new(text).program()
    } else {
        Err(first_mistake(text))
    };
    read.map_err(|mistake| mistake.placed(text))
}

fn is_object(text: &str) -> bool {
    Tokens::new(text)
        .next()
        .is_some_and(|first| first.text == "{")
        && serde_json::from_str::<IgnoredAny>(text).is_ok()
}

#[derive(Debug)]
struct Facts<'text> {
    text: &'text str,
    tokens: Tokens<'text>,
    offset: usize,
    position: Position,
}

impl<'text> Facts<'text> {
    fn new(text: &'text str) -> Self {
        Self {
            text,
            tokens: Tokens::new(text),
            offset: 0,
            position: Position::new(1, 1),
        }
    }

    fn program(mut self) -> Result<Program, Mistake<'text>> {
        self.tokens.next();
        let mut statements = Vec::new();
        let mut positions = Vec::new();
        while let Some((name, value)) = self.entry() {
            statements.push(Stmt::Assign {
                target: target(name)?,
                value: self.value(value, ASSIGNED_VALUE_DEPTH)?,
            });
            positions.push(self.place(name));
        }
        let rest = self.tokens.next();
        debug_assert_eq!(rest, None);
        Ok(Program {
            statements,
            positions,
        })
    }

    fn place(&mut self, name: Token<'text>) -> Position {
        let passed = self.text.get(self.offset..name.offset).unwrap_or_default();
        self.position = moved(self.position, passed);
        self.offset = name.offset;
        self.position
    }

    fn item(&mut self) -> Option<Token<'text>> {
        self.tokens
            .find(|token| !matches!(token.text, ":" | ","))
            .filter(|token| !matches!(token.text, "}" | "]"))
    }

    fn entry(&mut self) -> Option<(Token<'text>, Token<'text>)> {
        Some((self.item()?, self.item()?))
    }

    fn value(&mut self, token: Token<'text>, depth: usize) -> Result<Expr, Mistake<'text>> {
        if depth > MAX_NESTING {
            return Err(token.mistake(Reason::TooDeep));
        }
        match token.text {
            "{" => {
                let mut members = Vec::new();
                while let Some((name, value)) = self.entry() {
                    members.push((name.string()?, self.value(value, depth + 1)?));
                }
                Ok(Expr::ObjectLiteral(members))
            }
            "[" => {
                let mut items = Vec::new();
                while let Some(item) = self.item() {
                    items.push(self.value(item, depth + 1)?);
                }
                Ok(Expr::List(items))
            }
            "true" => Ok(Expr::Bool(true)),
            "false" => Ok(Expr::Bool(false)),
            "null" => Ok(Expr::Null),
            _ if token.is_string() => token.string().map(Expr::String),
            digits => match digits.strip_prefix('-') {
                Some(_) if depth == MAX_NESTING => Err(token.mistake(Reason::TooDeep)),
                Some(digits) => Ok(Expr::Unary {
                    operator: UnaryOp::Negate,
                    operand: Box::new(number(token, digits)?),
                }),
                None => number(token, digits),
            },
        }
    }
}

fn number<'text>(token: Token<'text>, digits: &str) -> Result<Expr, Mistake<'text>> {
    match digits.parse::<f64>() {
        Ok(number) if number.is_finite() => Ok(Expr::Number(number)),
        _ => Err(token.mistake(Reason::NumberOutOfRange)),
    }
}

fn target(token: Token<'_>) -> Result<Expr, Mistake<'_>> {
    let name = token.string()?;
    if spells_name(&name) {
        Ok(Expr::Identifier(name))
    } else {
        Err(token.mistake(Reason::Unassignable(token.quoted())))
    }
}

#[cfg(test)]
mod tests;

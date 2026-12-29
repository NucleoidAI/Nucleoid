#[cfg(test)]
mod tests;

use indexmap::IndexSet;
use nucleoid::Value;
use nucleoid::lang::ast::lexer::{Keyword, Token};
use nucleoid::state::State;

use super::listed;
use super::operands::{Operands, is_literal, shown, split_first_operand, split_last_operand};
use crate::difference::is_instance;

const CONTAINS: [&str; 2] = ["contains", "includes"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Plain,
    Plains,
    Instance,
    Instances,
}

impl Kind {
    fn of(value: &Value, state: &State) -> Option<Self> {
        match value {
            Value::Number(_) | Value::String(_) => Some(Self::Plain),
            Value::Object(id) => is_instance(id, state).then_some(Self::Instance),
            Value::List(items) => {
                let items = items.iter().map(|item| Self::of(item, state));
                match common(items)? {
                    Self::Plain => Some(Self::Plains),
                    Self::Instance => Some(Self::Instances),
                    Self::Plains | Self::Instances => None,
                }
            }
            _ => None,
        }
    }
}

#[must_use]
pub(super) fn note(operands: &Operands<'_>) -> Option<String> {
    let comparisons = listed(unequal_kinds(operands))?;
    Some(format!(
        "Never equal, because an instance is no text or number: {comparisons}. Compare with the instance itself, as in `r.next == hall` or `hall in r.next+`, or compare its property, as in `r.next.name == \"hall\"`."
    ))
}

fn unequal_kinds(operands: &Operands<'_>) -> IndexSet<String> {
    let mut comparisons = IndexSet::new();
    for (preceding, rest) in operands.splits() {
        let comparison = match rest {
            [Token::Equal | Token::StrictEqual, following @ ..] => {
                operands.equality(preceding, "==", following)
            }
            [Token::NotEqual | Token::StrictNotEqual, following @ ..] => {
                operands.equality(preceding, "!=", following)
            }
            [Token::Keyword(Keyword::In), following @ ..] => {
                operands.membership(preceding, following)
            }
            [
                Token::Dot,
                Token::Identifier(method),
                Token::LeftParen,
                following @ ..,
            ] if CONTAINS.contains(&method.as_str()) => {
                operands.search(preceding, method, following)
            }
            _ => None,
        };
        comparisons.extend(comparison.map(|comparison| format!("`{comparison}`")));
    }
    comparisons
}

impl Operands<'_> {
    fn equality(&self, preceding: &[Token], operator: &str, following: &[Token]) -> Option<String> {
        let (left, _) = split_last_operand(preceding);
        let (right, [next, ..]) = split_first_operand(following) else {
            return None;
        };
        let kinds = (self.kind(left)?, self.kind(right)?);
        let is_unequal = matches!(
            kinds,
            (Kind::Plain, Kind::Instance) | (Kind::Instance, Kind::Plain)
        );
        (is_unequal && ends_operand(next))
            .then(|| format!("{} {operator} {}", shown(left), shown(right)))
    }

    fn membership(&self, preceding: &[Token], following: &[Token]) -> Option<String> {
        let (preceding, operator) = match preceding {
            [preceding @ .., Token::Keyword(Keyword::Not)] => (preceding, "not in"),
            _ => (preceding, "in"),
        };
        let (item, _) = split_last_operand(preceding);
        let (list, rest) = split_first_operand(following);
        let (sign, next) = match rest {
            [Token::Plus, next, ..] => ("+", next),
            [Token::Star, next, ..] => ("*", next),
            [next, ..] => ("", next),
            [] => return None,
        };
        (ends_operand(next) && self.never_holds(list, item))
            .then(|| format!("{} {operator} {}{sign}", shown(item), shown(list)))
    }

    fn search(&self, preceding: &[Token], method: &str, following: &[Token]) -> Option<String> {
        let (list, _) = split_last_operand(preceding);
        let (item, [Token::RightParen, ..]) = split_first_operand(following) else {
            return None;
        };
        self.never_holds(list, item)
            .then(|| format!("{}.{method}({})", shown(list), shown(item)))
    }

    fn never_holds(&self, list: &[Token], item: &[Token]) -> bool {
        matches!(
            (self.kind(list), self.kind(item)),
            (Some(Kind::Instances), Some(Kind::Plain)) | (Some(Kind::Plains), Some(Kind::Instance))
        )
    }

    fn kind(&self, operand: &[Token]) -> Option<Kind> {
        match operand {
            [literal] if is_literal(literal) => Some(Kind::Plain),
            [Token::Keyword(Keyword::This)] => Some(Kind::Instance),
            [Token::Identifier(class)] if self.state.has_class(class) => Some(Kind::Instances),
            _ => {
                let values = self.values(operand).into_iter();
                let values =
                    values.filter(|value| !matches!(value, Value::List(items) if items.is_empty()));
                common(values.map(|value| Kind::of(value, self.state)))
            }
        }
    }
}

fn common(mut kinds: impl Iterator<Item = Option<Kind>>) -> Option<Kind> {
    let first = kinds.next()??;
    kinds.all(|kind| kind == Some(first)).then_some(first)
}

fn ends_operand(token: &Token) -> bool {
    matches!(
        token,
        Token::RightParen
            | Token::RightBracket
            | Token::RightBrace
            | Token::Comma
            | Token::Colon
            | Token::Semicolon
            | Token::Question
            | Token::AndAnd
            | Token::OrOr
            | Token::Keyword(
                Keyword::And | Keyword::Or | Keyword::If | Keyword::Else | Keyword::For
            )
            | Token::Newline
            | Token::Indent
            | Token::Dedent
            | Token::Eof
    )
}

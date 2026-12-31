#[cfg(test)]
mod tests;

use indexmap::IndexSet;
use nucleoid::Value;
use nucleoid::lang::ast::lexer::Token;

use super::operands::{Operands, shown, split_last_operand};
use super::reads::is_of_instances;
use super::{LENGTH, listed};
use crate::tokens;

const SNAPSHOT: &str = "value";
const THOSE: &str = "those";
const LISTS: [&str; 19] = [
    "chunk", "clusters", "collect", "concat", "distinct", "entries", "filter", "flat", "flatMap",
    "keys", "map", "reverse", "select", "slice", "sort", "sortBy", "split", "unique", "values",
];

#[must_use]
pub(super) fn note(operands: &Operands<'_>) -> Option<String> {
    let reads = listed(absent_members(operands))?;
    Some(format!(
        "Null, because lists, texts, numbers and classes have no property but `length`: {reads}. Methods need parentheses, as in `xs.max()`. One instance is found with `Room.find(r => r.name == \"hall\").temp`, and all values are `Room.map(.temp)`."
    ))
}

fn absent_members(operands: &Operands<'_>) -> IndexSet<String> {
    let mut reads = IndexSet::new();
    for (preceding, rest) in operands.splits() {
        let [Token::Dot, Token::Identifier(property), next, ..] = rest else {
            continue;
        };
        let is_known = [LENGTH, SNAPSHOT].contains(&property.as_str());
        let is_read = !matches!(next, Token::LeftParen | Token::Assign | Token::ColonAssign);
        if is_read
            && !is_known
            && let Some(owner) = bare_owner(preceding, property, operands)
        {
            reads.insert(format!("`{owner}.{property}`"));
        }
    }
    reads
}

fn bare_owner(preceding: &[Token], property: &str, operands: &Operands<'_>) -> Option<String> {
    if let [.., Token::RightParen | Token::RightBracket] = preceding {
        return list(preceding);
    }
    let (path, before) = split_last_operand(preceding);
    let has_no_properties = match path {
        [Token::Identifier(class)] if operands.state.has_class(class) => {
            let is_quantified = matches!(before, [.., Token::Identifier(_)]);
            !is_quantified && !is_of_instances(class, property, operands.state)
        }
        _ => {
            let values = operands.values(path);
            !values.is_empty() && values.into_iter().all(is_bare)
        }
    };
    has_no_properties.then(|| shown(path))
}

fn is_bare(value: &Value) -> bool {
    matches!(
        value,
        Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::List(_)
    )
}

fn list(tokens: &[Token]) -> Option<String> {
    let (head, body) = tokens.split_at(tokens::opening(tokens)?);
    match (head, body) {
        ([.., Token::Dot, Token::Identifier(method)], [Token::LeftParen, arguments @ ..])
            if LISTS.contains(&method.as_str()) =>
        {
            let (call, _) = split_last_operand(head);
            let arguments = if arguments.len() > 1 { "…" } else { "" };
            Some(format!("{}({arguments})", shown(call)))
        }
        (
            [
                ..,
                Token::Identifier(_) | Token::RightParen | Token::RightBracket,
            ],
            _,
        ) => None,
        (_, [Token::LeftBracket, ..]) => Some("[…]".to_owned()),
        (_, [Token::LeftParen, Token::Identifier(word), ..]) if word == THOSE => {
            Some("(those …)".to_owned())
        }
        (
            _,
            [
                Token::LeftParen,
                path @ ..,
                sign @ (Token::Plus | Token::Star),
                Token::RightParen,
            ],
        ) => {
            let sign = if *sign == Token::Plus { "+" } else { "*" };
            Some(format!("({}{sign})", shown(path)))
        }
        _ => None,
    }
}

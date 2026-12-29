#[cfg(test)]
mod tests;

use std::slice;

use indexmap::IndexSet;
use nucleoid::Value;
use nucleoid::lang::ast::lexer::Token;
use nucleoid::state::State;

use super::listed;
use super::operands::shown;
use crate::tokens;

#[derive(Debug, PartialEq, Eq, Hash)]
struct Lookup {
    call: String,
    search: String,
}

#[must_use]
pub(super) fn note(tokens: &[Token], state: &State) -> Option<String> {
    let lookups = tokens::splits(tokens).filter_map(|(_, call)| lookup(call, state));
    let lookups: IndexSet<Lookup> = lookups.collect();
    let calls = listed(lookups.iter().map(|lookup| &lookup.call))?;
    let Lookup { search, .. } = lookups.first()?;
    Some(format!(
        "Each call creates another instance: {calls}. An existing one goes by its name, or is found with {search}."
    ))
}

fn lookup(call: &[Token], state: &State) -> Option<Lookup> {
    let [Token::Identifier(class), arguments @ ..] = call else {
        return None;
    };
    let known = state.class(class)?;
    let (property, value, rest) = match arguments {
        [
            Token::LeftParen,
            Token::Identifier(name),
            Token::Assign,
            value,
            rest @ ..,
        ] => (name, value, rest),
        [Token::LeftParen, value, rest @ ..] => (&known.parameters.first()?.name, value, rest),
        _ => return None,
    };
    let sought = match value {
        Token::Str(text) => Value::string(text.as_str()),
        Token::Number(number) => Value::number(*number),
        _ => return None,
    };
    let instances = known.instances.iter().filter_map(|id| state.object(id));
    let twins = instances.filter(|instance| instance.properties.get(property) == Some(&sought));
    let value = shown(slice::from_ref(value));
    let more = match rest {
        [Token::RightParen, ..] => "",
        _ => ", …",
    };
    (is_read(arguments) && twins.count() > 1).then(|| Lookup {
        call: format!("`{class}({value}{more})`"),
        search: format!("`{class}.find(x => x.{property} == {value})`"),
    })
}

fn is_read(arguments: &[Token]) -> bool {
    let next = tokens::closing(arguments).and_then(|end| arguments.get(end + 1));
    next == Some(&Token::Dot)
}

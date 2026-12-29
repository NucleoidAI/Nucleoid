#[cfg(test)]
mod tests;

use indexmap::IndexSet;
use nucleoid::lang::ast::Stmt;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::Token;
use nucleoid::state::State;

use super::{LENGTH, listed};
use crate::tokens;

#[must_use]
pub(super) fn note(statements: &[Stmt], state: &State) -> Option<String> {
    let reads = listed(nameless_reads(statements, state))?;
    Some(format!(
        "Null, because no instance is named: {reads}. A rule is `every Room.hot = .temp > 30`, a constraint `if any r in Room: r.temp > 40: throw \"too hot\"`, and all values are `Room.map(.temp)`."
    ))
}

fn nameless_reads(statements: &[Stmt], state: &State) -> IndexSet<String> {
    let tokens = tokens::of(&generate_all(statements));
    let mut reads = IndexSet::new();
    for (preceding, rest) in tokens::splits(&tokens) {
        let [
            Token::Identifier(class),
            Token::Dot,
            Token::Identifier(property),
            following @ ..,
        ] = rest
        else {
            continue;
        };
        let is_part = matches!(preceding, [.., Token::Dot]);
        let is_target = matches!(following, [Token::Assign | Token::LeftParen, ..]);
        if !is_part && !is_target && is_of_instances(class, property, state) {
            reads.insert(format!("`{class}.{property}`"));
        }
    }
    reads
}

#[must_use]
pub(super) fn is_of_instances(class: &str, property: &str, state: &State) -> bool {
    let Some(class) = state.class(class) else {
        return false;
    };
    let mut parameters = class.parameters.iter();
    let mut instances = class.instances.iter().filter_map(|id| state.object(id));
    property != LENGTH
        && (parameters.any(|parameter| parameter.name == property)
            || instances.any(|instance| instance.properties.contains_key(property)))
}

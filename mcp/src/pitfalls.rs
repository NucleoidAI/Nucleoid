mod claims;
mod classes;
mod comparisons;
mod displaced;
mod gaps;
mod lookups;
mod loops;
mod members;
mod operands;
mod reads;
#[cfg(test)]
mod tests;

use std::fmt::Display;

use nucleoid::state::State;
use nucleoid::statement;

use crate::tokens;
use operands::Operands;

pub(crate) use gaps::Gaps;
pub(crate) use loops::{Loops, holds_plain_items};

const LENGTH: &str = "length";
const MAX_NAMES: usize = 5;

#[must_use]
pub(crate) fn notes(code: &str, before: &State, after: &State) -> Vec<String> {
    let mut notes = Vec::from_iter(displaced::note(before, after));
    if let Ok(program) = statement::compile(code) {
        let statements = &program.statements;
        let tokens = tokens::of(code);
        let operands = Operands::of(&tokens, before, after);
        notes.extend(classes::notes(&tokens, statements, before, after));
        notes.extend(reads::note(statements, after));
        notes.extend(members::note(&operands));
        notes.extend(comparisons::note(&operands));
        notes.extend(lookups::note(&tokens, after));
        notes.extend(claims::note(code, after));
    }
    notes
}

fn listed(entries: impl IntoIterator<Item: Display>) -> Option<String> {
    let mut entries = entries.into_iter().map(|entry| entry.to_string());
    let shown: Vec<String> = entries.by_ref().take(MAX_NAMES).collect();
    if shown.is_empty() {
        return None;
    }
    let shown = shown.join(", ");
    match entries.count() {
        0 => Some(shown),
        more => Some(format!("{shown} and {more} more")),
    }
}

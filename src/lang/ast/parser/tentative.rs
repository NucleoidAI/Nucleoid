use std::collections::HashMap;

use super::Parser;
use super::at_variable::Rejection;
use super::is_assignment::Items;
use crate::error::Position;

pub(super) type Prefixes<T> = HashMap<(usize, usize, Items), Option<Tentative<T>>>;

#[derive(Clone)]
pub(super) struct Tentative<T> {
    parts: T,
    end: usize,
    misplaced_every: Option<Position>,
    at_variables: Vec<(usize, Rejection)>,
}

impl Parser {
    pub(super) fn tentative_prefix<T: Clone>(
        &mut self,
        memo: impl Fn(&mut Self) -> &mut Prefixes<T>,
        parse: impl FnOnce(&mut Self, usize) -> Option<T>,
    ) -> Option<T> {
        let attempt = (self.position, self.depth, self.items);
        let outcome = if let Some(outcome) = memo(self).get(&attempt) {
            outcome.clone()
        } else {
            let outcome = self.attempt_prefix(parse);
            memo(self).insert(attempt, outcome.clone());
            outcome
        };
        let Tentative {
            parts,
            end,
            misplaced_every,
            at_variables,
        } = outcome?;
        self.position = end;
        self.at_variables.extend(at_variables);
        self.adopt(misplaced_every);
        Some(parts)
    }

    fn attempt_prefix<T>(
        &mut self,
        parse: impl FnOnce(&mut Self, usize) -> Option<T>,
    ) -> Option<Tentative<T>> {
        let start = self.position;
        let at_variables = self.at_variables.clone();
        let (parts, misplaced_every) = self.tentatively(|parser| parse(parser, start));
        let end = self.position;
        debug_assert!(start < end);
        let recorded = self
            .at_variables
            .range(start..end)
            .map(|(&at, &rejection)| (at, rejection))
            .collect();
        self.position = start;
        self.at_variables = at_variables;
        Some(Tentative {
            parts: parts?,
            end,
            misplaced_every,
            at_variables: recorded,
        })
    }
}

use super::Parser;
use super::at_variable::Rejection;
use crate::error::{Position, Result};
use crate::lang::ast::Expr;
use crate::lang::ast::counting::{self, Prefix};
use crate::lang::ast::lexer::{Keyword, Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Counts {
    Accepted,
    Read,
}

#[derive(Clone)]
pub(super) struct CountedPrefix {
    count: Expr,
    binder: String,
    collection: Expr,
    end: usize,
    misplaced_every: Option<Position>,
    at_variables: Vec<(usize, Rejection)>,
}

impl Parser {
    pub(super) fn mentions_counting(&self) -> bool {
        self.tokens
            .iter()
            .enumerate()
            .any(|(index, spanned)| match spanned.token {
                Token::Template(_) => true,
                Token::Identifier(_) => counting::words(&self.tokens, index).is_some(),
                _ => false,
            })
    }

    pub(super) fn counting_at(&self, offset: usize) -> Option<Prefix> {
        if self.counts == Counts::Accepted {
            return None;
        }
        counting::prefix(
            self.tokens
                .get(self.position + offset..)
                .unwrap_or_default(),
        )
    }

    pub(super) fn counted(&mut self) -> Result<Option<Expr>> {
        let Some(prefix) = self.counting_at(0) else {
            return Ok(None);
        };
        let attempt = (self.position, self.depth, self.items);
        let outcome = if let Some(outcome) = self.counted_prefixes.get(&attempt) {
            outcome.clone()
        } else {
            let outcome = self.attempt_counted_prefix(prefix);
            self.counted_prefixes.insert(attempt, outcome.clone());
            outcome
        };
        let Some(CountedPrefix {
            count,
            binder,
            collection,
            end,
            misplaced_every,
            at_variables,
        }) = outcome
        else {
            return Ok(None);
        };
        self.position = end;
        self.at_variables.extend(at_variables);
        self.adopt(misplaced_every);
        let condition = self.expression_in(self.context)?;
        Ok(Some(Expr::Counted {
            counting: prefix.counting,
            count: Box::new(count),
            binder,
            collection: Box::new(collection),
            condition: Box::new(condition),
        }))
    }

    fn attempt_counted_prefix(&mut self, prefix: Prefix) -> Option<CountedPrefix> {
        let start = self.position;
        let at_variables = self.at_variables.clone();
        let (parsed, misplaced_every) =
            self.tentatively(|parser| parser.counting_prefix(start, prefix));
        let end = self.position;
        let recorded = self
            .at_variables
            .range(start..end)
            .map(|(&at, &rejection)| (at, rejection))
            .collect();
        self.position = start;
        self.at_variables = at_variables;
        let (count, binder, collection) = parsed?;
        Some(CountedPrefix {
            count,
            binder,
            collection,
            end,
            misplaced_every,
            at_variables: recorded,
        })
    }

    fn counting_prefix(&mut self, start: usize, prefix: Prefix) -> Option<(Expr, String, Expr)> {
        self.position = start + prefix.words;
        let count = self.nested_expression(Self::unary).ok()?;
        if self.position != start + prefix.binder {
            return None;
        }
        let Token::Identifier(binder) = self.advance() else {
            return None;
        };
        if !self.eat_keyword(Keyword::In) {
            return None;
        }
        let collection = self.clause_before_colon()?;
        self.advance();
        Some((count, binder, collection))
    }
}

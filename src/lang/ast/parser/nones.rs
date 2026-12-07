use std::mem;

use super::Parser;
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Spanned, Token};
use crate::lang::ast::{Expr, Quantifier};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Nones {
    Accepted,
    Read,
}

fn names_none(token: &Token) -> bool {
    matches!(token, Token::Identifier(name) if name == Quantifier::None.as_str())
}

fn opens(tokens: &[Spanned]) -> bool {
    matches!(
        tokens,
        [word, binder, keyword, ..]
            if names_none(&word.token)
                && matches!(binder.token, Token::Identifier(_))
                && keyword.token == Token::Keyword(Keyword::In)
    )
}

impl Parser {
    pub(super) fn mentions_nones(&self) -> bool {
        let quantifier = Quantifier::None.as_str();
        self.tokens.windows(3).any(opens)
            || self.tokens.iter().any(|spanned| {
                spanned
                    .token
                    .template_text()
                    .is_some_and(|raw| raw.contains(quantifier))
            })
    }

    pub(super) fn none_at(&self, offset: usize) -> bool {
        self.run.nones == Nones::Read
            && opens(
                self.tokens
                    .get(self.position + offset..)
                    .unwrap_or_default(),
            )
    }

    pub(super) fn reading_count<T>(
        &mut self,
        binder_at: usize,
        parse: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let counts_none = binder_at
            .checked_sub(1)
            .and_then(|index| self.tokens.get(index))
            .is_some_and(|spanned| names_none(&spanned.token));
        if !counts_none {
            return parse(self);
        }
        let nones = mem::replace(&mut self.run.nones, Nones::Accepted);
        let parsed = parse(self);
        self.run.nones = nones;
        parsed
    }

    pub(super) fn negated(&mut self) -> Result<Option<Expr>> {
        if !self.none_at(0) {
            return Ok(None);
        }
        let Some((binder, collection)) =
            self.tentative_prefix(|parser| &mut parser.none_prefixes, Self::none_prefix)
        else {
            return Ok(None);
        };
        let condition = self.expression_in(self.context)?;
        Ok(Some(Expr::Quantified {
            quantifier: Quantifier::None,
            binder,
            collection: Box::new(collection),
            condition: Box::new(condition),
        }))
    }

    fn none_prefix(&mut self, start: usize) -> Option<(String, Expr)> {
        self.position = start + 1;
        let Token::Identifier(binder) = self.advance() else {
            return None;
        };
        if !self.eat_keyword(Keyword::In) {
            return None;
        }
        let collection = self.clause_before_colon()?;
        self.advance();
        Some((binder, collection))
    }
}

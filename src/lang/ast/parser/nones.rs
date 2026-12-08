use super::Parser;
use super::descriptions::Descriptions;
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Spanned, Token};
use crate::lang::ast::{Expr, Quantifier};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Nones {
    Accepted,
    Read,
}

fn names(token: &Token, quantifier: Quantifier) -> bool {
    matches!(token, Token::Identifier(name) if name == quantifier.as_str())
}

fn opens(tokens: &[Spanned], quantifier: Quantifier) -> bool {
    matches!(
        tokens,
        [word, binder, keyword, ..]
            if names(&word.token, quantifier)
                && matches!(binder.token, Token::Identifier(_))
                && keyword.token == Token::Keyword(Keyword::In)
    )
}

impl Parser {
    pub(super) fn mentions_nones(&self) -> bool {
        self.mentions_opener(Quantifier::None)
    }

    pub(super) fn mentions_opener(&self, quantifier: Quantifier) -> bool {
        let word = quantifier.as_str();
        self.tokens
            .windows(3)
            .any(|tokens| opens(tokens, quantifier))
            || self.tokens.iter().any(|spanned| {
                spanned
                    .token
                    .template_text()
                    .is_some_and(|raw| raw.contains(word))
            })
    }

    pub(super) fn none_at(&self, offset: usize) -> bool {
        self.run.nones == Nones::Read && self.opener_at(offset, Quantifier::None)
    }

    pub(super) fn opener_at(&self, offset: usize, quantifier: Quantifier) -> bool {
        opens(
            self.tokens
                .get(self.position + offset..)
                .unwrap_or_default(),
            quantifier,
        )
    }

    pub(super) fn reading_count<T>(
        &mut self,
        binder_at: usize,
        parse: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let run = self.run;
        match binder_at
            .checked_sub(1)
            .and_then(|index| self.tokens.get(index))
            .map(|spanned| &spanned.token)
        {
            Some(token) if names(token, Quantifier::None) => self.run.nones = Nones::Accepted,
            Some(token) if names(token, Quantifier::The) => {
                self.run.descriptions = Descriptions::Accepted;
            }
            _ => return parse(self),
        }
        let parsed = parse(self);
        self.run = run;
        parsed
    }

    pub(super) fn binder_quantified(&mut self) -> Result<Option<Expr>> {
        if !self.none_at(0) && !self.description_at(0) {
            return Ok(None);
        }
        let Some((quantifier, binder, collection)) =
            self.tentative_prefix(|parser| &mut parser.binder_prefixes, Self::binder_prefix)
        else {
            return Ok(None);
        };
        let condition = self.expression_in(self.context)?;
        Ok(Some(Expr::Quantified {
            quantifier,
            binder,
            collection: Box::new(collection),
            condition: Box::new(condition),
        }))
    }

    fn binder_prefix(&mut self, start: usize) -> Option<(Quantifier, String, Expr)> {
        let quantifier = if self.none_at(0) {
            Quantifier::None
        } else {
            Quantifier::The
        };
        self.position = start + 1;
        let Token::Identifier(binder) = self.advance() else {
            return None;
        };
        if !self.eat_keyword(Keyword::In) {
            return None;
        }
        let collection = self.clause_before_colon()?;
        self.advance();
        Some((quantifier, binder, collection))
    }
}

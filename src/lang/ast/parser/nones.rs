use super::Parser;
use super::descriptions::Descriptions;
use super::majorities::Majorities;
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
        self.tokens
            .windows(3)
            .any(|tokens| opens(tokens, quantifier))
            || self.templates_mention(quantifier.as_str())
    }

    pub(super) fn none_at(&self, offset: usize) -> bool {
        self.run.nones == Nones::Read && self.opener_at(offset, Quantifier::None)
    }

    pub(super) fn binder_word_at(&self, offset: usize) -> Option<Quantifier> {
        if self.none_at(offset) {
            Some(Quantifier::None)
        } else if self.description_at(offset) {
            Some(Quantifier::The)
        } else if self.majority_at(offset) {
            Some(Quantifier::Most)
        } else {
            None
        }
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
            Some(token) if names(token, Quantifier::Most) => {
                self.run.majorities = Majorities::Accepted;
            }
            _ => return parse(self),
        }
        let parsed = parse(self);
        self.run = run;
        parsed
    }

    pub(super) fn binder_quantified(&mut self) -> Result<Option<Expr>> {
        if self.binder_word_at(0).is_none() {
            return Ok(None);
        }
        self.tentative_quantified(Self::binder_prefix)
    }

    pub(super) fn tentative_quantified(
        &mut self,
        prefix: impl FnOnce(&mut Self, usize) -> Option<(Quantifier, String, Expr)>,
    ) -> Result<Option<Expr>> {
        let Some((quantifier, binder, collection)) =
            self.tentative_prefix(|parser| &mut parser.binder_prefixes, prefix)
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
        let quantifier = self.binder_word_at(0)?;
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

use super::Parser;
use super::picks::Picks;
use crate::error::Result;
use crate::lang::ast::Expr;
use crate::lang::ast::counting::{self, Prefix, Suffixes};
use crate::lang::ast::lexer::{Keyword, Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Counts {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_counting(&self) -> bool {
        self.tokens
            .iter()
            .enumerate()
            .any(|(index, spanned)| match &spanned.token {
                Token::Identifier(_) => counting::words(&self.tokens, index).is_some(),
                token => token.template_text().is_some(),
            })
    }

    pub(super) fn counting_at(&self, offset: usize) -> Option<Prefix> {
        if self.run.counts == Counts::Accepted {
            return None;
        }
        let suffixes = match self.run.picks {
            Picks::Accepted => Suffixes::Accepted,
            Picks::Read => Suffixes::WithPicks,
        };
        let tokens = self
            .tokens
            .get(self.position + offset..)
            .unwrap_or_default();
        counting::prefix(tokens, suffixes).or_else(|| self.percentage_in(tokens, suffixes))
    }

    pub(super) fn counted(&mut self) -> Result<Option<Expr>> {
        let Some(prefix) = self.counting_at(0) else {
            return Ok(None);
        };
        let Some((count, binder, collection)) = self.tentative_prefix(
            |parser| &mut parser.counted_prefixes,
            |parser, start| parser.counting_prefix(start, prefix),
        ) else {
            return Ok(None);
        };
        let condition = self.expression_in(self.context)?;
        Ok(Some(Expr::Counted {
            counting: prefix.counting,
            count: Box::new(count),
            binder,
            collection: Box::new(collection),
            condition: Box::new(condition),
        }))
    }

    fn counting_prefix(&mut self, start: usize, prefix: Prefix) -> Option<(Expr, String, Expr)> {
        self.position = start + prefix.words;
        let count_end = start + prefix.count_end;
        let count = self
            .reading_count(count_end, |parser| parser.nested_expression(Self::unary))
            .ok()?;
        if self.position != count_end {
            return None;
        }
        self.position = start + prefix.binder;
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

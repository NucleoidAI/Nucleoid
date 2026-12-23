use super::Parser;
use crate::error::Result;
use crate::lang::ast::consecutive::{CONSECUTIVE, binds_runs};
use crate::lang::ast::lexer::{Keyword, Spanned, Token};
use crate::lang::ast::{Expr, Quantifier};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Consecutives {
    Accepted,
    Read,
}

fn quantifier(token: &Token) -> Option<Quantifier> {
    match token {
        Token::Identifier(word) => match word.as_str() {
            "all" | "every" => Some(Quantifier::All),
            "any" => Some(Quantifier::Any),
            _ => None,
        },
        _ => None,
    }
}

fn opens(tokens: &[Spanned]) -> Option<Quantifier> {
    match tokens {
        [word, relation, binder, comma, ..]
            if matches!(&relation.token, Token::Identifier(name) if name == CONSECUTIVE)
                && matches!(binder.token, Token::Identifier(_))
                && comma.token == Token::Comma =>
        {
            quantifier(&word.token)
        }
        _ => None,
    }
}

impl Parser {
    pub(super) fn mentions_consecutives(&self) -> bool {
        self.tokens.windows(4).any(|tokens| opens(tokens).is_some())
            || self.templates_mention(CONSECUTIVE)
    }

    pub(super) fn consecutive_at(&self, offset: usize) -> bool {
        self.consecutive_opener(offset).is_some()
    }

    fn consecutive_opener(&self, offset: usize) -> Option<Quantifier> {
        if self.run.consecutives != Consecutives::Read {
            return None;
        }
        opens(
            self.tokens
                .get(self.position + offset..)
                .unwrap_or_default(),
        )
    }

    pub(super) fn consecutive_quantified(&mut self) -> Result<Option<Expr>> {
        let Some(quantifier) = self.consecutive_opener(0) else {
            return Ok(None);
        };
        let Some((binders, collection)) = self.tentative_prefix(
            |parser| &mut parser.consecutive_prefixes,
            Self::consecutive_prefix,
        ) else {
            return Ok(None);
        };
        let condition = self.expression_in(self.context)?;
        Ok(Some(Expr::Consecutive {
            quantifier,
            binders,
            collection: Box::new(collection),
            condition: Box::new(condition),
        }))
    }

    fn consecutive_prefix(&mut self, start: usize) -> Option<(Vec<String>, Expr)> {
        self.position = start + 2;
        let mut binders = Vec::new();
        loop {
            let Token::Identifier(binder) = self.advance() else {
                return None;
            };
            binders.push(binder);
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        if !binds_runs(&binders) || !self.eat_keyword(Keyword::In) {
            return None;
        }
        let collection = self.clause_before_colon()?;
        self.advance();
        Some((binders, collection))
    }
}

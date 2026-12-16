use super::Parser;
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Spanned, Token};
use crate::lang::ast::{Expr, Quantifier};

const DISTINCT: &str = "distinct";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Distincts {
    Accepted,
    Read,
}

fn names(token: &Token, words: &[&str]) -> bool {
    matches!(token, Token::Identifier(name) if words.contains(&name.as_str()))
}

fn opens(tokens: &[Spanned]) -> bool {
    matches!(
        tokens,
        [word, distinct, binder, keyword, ..]
            if names(&word.token, &["all", "every"])
                && names(&distinct.token, &[DISTINCT])
                && matches!(binder.token, Token::Identifier(_))
                && keyword.token == Token::Keyword(Keyword::In)
    )
}

impl Parser {
    pub(super) fn mentions_distincts(&self) -> bool {
        self.tokens.windows(4).any(opens) || self.templates_mention(DISTINCT)
    }

    pub(super) fn distinct_at(&self, offset: usize) -> bool {
        self.run.distincts == Distincts::Read
            && opens(
                self.tokens
                    .get(self.position + offset..)
                    .unwrap_or_default(),
            )
    }

    pub(super) fn distinct_quantified(&mut self) -> Result<Option<Expr>> {
        if !self.distinct_at(0) {
            return Ok(None);
        }
        self.tentative_quantified(Self::distinct_prefix)
    }

    fn distinct_prefix(&mut self, start: usize) -> Option<(Quantifier, String, Expr)> {
        self.position = start + 2;
        let Token::Identifier(binder) = self.advance() else {
            return None;
        };
        if !self.eat_keyword(Keyword::In) {
            return None;
        }
        let collection = self.clause_before_colon()?;
        self.advance();
        Some((Quantifier::Distinct, binder, collection))
    }
}

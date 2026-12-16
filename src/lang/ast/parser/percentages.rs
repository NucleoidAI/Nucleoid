use super::Parser;
use crate::lang::ast::counting::{self, Counting, Prefix, Suffixes};
use crate::lang::ast::lexer::{Spanned, Token};

const PERCENT: char = '%';

const COUNTING_WORDS: [&str; 3] = ["exactly", "least", "most"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Percentages {
    Accepted,
    Read,
}

fn holds_percentage(raw: &str) -> bool {
    raw.contains(PERCENT) && COUNTING_WORDS.iter().any(|word| raw.contains(word))
}

impl Parser {
    pub(super) fn mentions_percentages(&self) -> bool {
        self.tokens
            .iter()
            .enumerate()
            .any(|(index, spanned)| match &spanned.token {
                Token::Identifier(_) => {
                    Counting::percentage_starting(self.tokens.get(index..).unwrap_or_default())
                        .is_some()
                }
                token => token.template_text().is_some_and(holds_percentage),
            })
    }

    pub(super) fn percentage_in(&self, tokens: &[Spanned], suffixes: Suffixes) -> Option<Prefix> {
        if self.run.percentages == Percentages::Accepted {
            return None;
        }
        counting::percentage_prefix(tokens, suffixes)
    }
}

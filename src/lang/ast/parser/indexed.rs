use super::Parser;
use super::control::{REPEAT, is_identifier};
use crate::error::Result;
use crate::lang::ast::lexer::{Spanned, Token};
use crate::lang::ast::{Expr, Stmt};

const AS: &str = "as";

const STATEMENT_WORDS: [&str; 4] = ["suppose", "lambda", "assert", REPEAT];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Indexed {
    Accepted,
    Read,
}

fn binds(tokens: &[Spanned]) -> bool {
    matches!(
        tokens,
        [word, name, colon, ..]
            if is_identifier(&word.token, AS)
                && matches!(name.token, Token::Identifier(_))
                && colon.token == Token::Colon
    )
}

impl Parser {
    pub(super) fn mentions_indexed(&self) -> bool {
        let written = self
            .tokens
            .iter()
            .any(|spanned| is_identifier(&spanned.token, REPEAT))
            && self.tokens.windows(3).any(binds);
        written
            || self.tokens.iter().any(|spanned| {
                spanned
                    .token
                    .template_text()
                    .is_some_and(|raw| raw.contains(REPEAT))
            })
    }

    pub(super) fn indexed_statement(&mut self) -> Result<Option<Stmt>> {
        if self.run.indexed == Indexed::Accepted || !is_identifier(self.peek(), REPEAT) {
            return Ok(None);
        }
        let start = self.position;
        let Some((count, name)) =
            self.tentative_prefix(|parser| &mut parser.indexed_prefixes, Self::indexed_header)
        else {
            return Ok(None);
        };
        self.reserve_count(start)?;
        let body = self.suite()?;
        Ok(Some(Stmt::RepeatAs { count, name, body }))
    }

    fn indexed_header(&mut self, start: usize) -> Option<(Expr, String)> {
        self.position = start + 1;
        let count = self.clause_expression().ok()?;
        let name = self.bound_name()?;
        self.position += 2;
        Some((count, name))
    }

    fn bound_name(&self) -> Option<String> {
        let Token::Identifier(name) = self.peek_at(1) else {
            return None;
        };
        let qualifies = binds(self.tokens.get(self.position..).unwrap_or_default())
            && !STATEMENT_WORDS.contains(&name.as_str())
            && !self.is_type_declaration_at(1);
        qualifies.then(|| name.clone())
    }
}

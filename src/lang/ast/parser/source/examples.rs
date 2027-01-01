use super::Theorems;
use crate::error::Result;
use crate::lang::ast::Stmt;
use crate::lang::ast::lexer::{Spanned, Token, assigns_a_name};
use crate::lang::ast::parser::Parser;
use crate::lang::ast::parser::control::is_identifier;

const EXAMPLE: &str = "example";

const HEADER_TOKENS: usize = 2;

impl Parser {
    pub(super) fn mentions_examples(&self) -> bool {
        self.tokens.windows(HEADER_TOKENS).any(opens_example) || self.templates_mention(EXAMPLE)
    }

    pub(in crate::lang::ast::parser) fn example_statement(&mut self) -> Result<Option<Stmt>> {
        if self.run.theorems != Theorems::Examples || !self.starts_statement() {
            return Ok(None);
        }
        let Some(ahead) = self.tokens.get(self.position..) else {
            return Ok(None);
        };
        let opens = ahead.get(..HEADER_TOKENS).is_some_and(opens_example);
        if !opens || declares_with_value(ahead) {
            return Ok(None);
        }
        self.position += HEADER_TOKENS;
        let proposition = self.expression()?;
        Ok(Some(Stmt::Example { proposition }))
    }
}

fn opens_example(tokens: &[Spanned]) -> bool {
    matches!(tokens, [word, colon]
        if is_identifier(&word.token, EXAMPLE) && colon.token == Token::Colon)
}

fn declares_with_value(tokens: &[Spanned]) -> bool {
    tokens.get(HEADER_TOKENS..).is_some_and(assigns_a_name)
}

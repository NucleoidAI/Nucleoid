use super::Parser;
use super::guards::guarded;
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Token};
use crate::lang::ast::{Expr, Quantifier};

const SEPARATOR: &str = ",";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BinderGroups {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_binder_groups(&self) -> bool {
        let separates = self
            .tokens
            .iter()
            .any(|spanned| spanned.token == Token::Comma)
            || self.templates_mention(SEPARATOR);
        self.mentions_quantifiers() && separates
    }

    pub(super) fn quantified_group(&mut self, quantifier: Quantifier) -> Result<Expr> {
        let binder = match self.advance() {
            Token::Identifier(binder) => binder,
            other => {
                return Err(self.error(format!("Expected a name but found {}", other.describe())));
            }
        };
        self.advance();
        let collection = self.clause_expression()?;
        let condition = if self.starts_binder_group() {
            self.advance();
            self.nested_expression(|parser| parser.quantified_group(quantifier))?
        } else {
            let guard = self.quantifier_guard()?;
            self.expect(&Token::Colon)?;
            let condition = self.expression_in(self.context)?;
            guarded(quantifier, guard, condition)
        };
        Ok(Expr::Quantified {
            quantifier,
            binder,
            collection: Box::new(collection),
            condition: Box::new(condition),
        })
    }

    fn starts_binder_group(&self) -> bool {
        self.run.binder_groups == BinderGroups::Read && self.starts_later_group()
    }

    pub(super) fn starts_later_group(&self) -> bool {
        self.check(&Token::Comma)
            && matches!(self.peek_at(1), Token::Identifier(_))
            && self.peek_at(2) == &Token::Keyword(Keyword::In)
    }
}

use super::Parser;
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Token};
use crate::lang::ast::plural::THOSE;
use crate::lang::ast::{BinderGroup, Expr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Plurals {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_plurals(&self) -> bool {
        self.mentions_opener(THOSE)
    }

    pub(super) fn plural_at(&self, offset: usize) -> bool {
        self.run.plurals == Plurals::Read && self.opener_at(offset, THOSE)
    }

    pub(super) fn plural(&mut self) -> Result<Option<Expr>> {
        if !self.plural_at(0) {
            return Ok(None);
        }
        let Some(groups) =
            self.tentative_prefix(|parser| &mut parser.plural_prefixes, Self::plural_prefix)
        else {
            return Ok(None);
        };
        let condition = self.expression_in(self.context)?;
        Ok(Some(Expr::Plural {
            groups,
            condition: Box::new(condition),
        }))
    }

    fn plural_prefix(&mut self, start: usize) -> Option<Vec<BinderGroup>> {
        self.position = start + 1;
        let mut groups = vec![self.plural_group()?];
        while self.starts_later_group() {
            self.advance();
            groups.push(self.plural_group()?);
        }
        if !self.owns_colon() {
            return None;
        }
        self.advance();
        Some(groups)
    }

    fn plural_group(&mut self) -> Option<BinderGroup> {
        let Token::Identifier(binder) = self.advance() else {
            return None;
        };
        if !self.eat_keyword(Keyword::In) {
            return None;
        }
        let collection = self.clause_expression().ok()?;
        Some(BinderGroup::new(binder, collection))
    }
}

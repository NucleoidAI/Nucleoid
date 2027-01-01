use super::argument_rows::ArgumentList;
use super::section::section_operator;
use super::{ArgumentContext, MAX_CHAIN, Parser, inequality};
use crate::error::Result;
use crate::lang::ast::elements::{Fold, JOIN};
use crate::lang::ast::lexer::{Keyword, Token};
use crate::lang::ast::{Expr, ForClause, UnaryOp};

const FOR: Token = Token::Keyword(Keyword::For);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Elements {
    Accepted,
    Read,
}

pub(super) fn read_expression(source: &str) -> Result<Expr> {
    let accepted = inequality::read(source, |parser| {
        parser.origin.elements = Elements::Accepted;
        parser.standalone_expression()
    });
    if accepted.is_ok() || !source.contains(Keyword::For.as_str()) {
        return accepted;
    }
    inequality::read(source, Parser::standalone_expression)
}

fn is_assignment(argument: &Expr) -> bool {
    match argument {
        Expr::Assign { .. } => true,
        Expr::Unary {
            operator: UnaryOp::Positional,
            operand,
        } => matches!(operand.as_ref(), Expr::Assign { .. }),
        _ => false,
    }
}

impl Parser {
    pub(super) fn element_reading(&self, callee: &Expr) -> Elements {
        let name = match callee {
            Expr::Identifier(name) if Fold::from_name(name).is_some() => name,
            Expr::Member { property, .. } if property == JOIN => property,
            _ => return Elements::Accepted,
        };
        if self.names_callee(name) {
            self.origin.elements
        } else {
            Elements::Accepted
        }
    }

    fn names_callee(&self, name: &str) -> bool {
        let token = |back: usize| {
            let index = self.position.checked_sub(back)?;
            self.tokens.get(index).map(|spanned| &spanned.token)
        };
        debug_assert_eq!(token(1), Some(&Token::LeftParen));
        matches!(token(2), Some(Token::Identifier(written)) if written == name)
            && !matches!(token(3), Some(Token::At | Token::Keyword(Keyword::New)))
    }

    pub(super) fn leading_argument(&mut self, context: ArgumentContext) -> Result<Expr> {
        if self.check(&Token::Dot) && self.clauses_follow() {
            return self.without_instance(|parser| parser.within(true, Self::expression));
        }
        self.call_argument(context, ArgumentList::Call)
    }

    fn clauses_follow(&self) -> bool {
        self.find_unbracketed(self.position, |index, token| {
            token == &FOR && !self.names_property(index)
        })
        .is_some()
    }

    fn names_property(&self, index: usize) -> bool {
        index
            .checked_sub(1)
            .and_then(|before| self.tokens.get(before))
            .is_some_and(|spanned| matches!(spanned.token, Token::Dot | Token::DotAssign))
    }

    pub(super) fn starts_clauses(&self, start: usize, argument: &Expr) -> bool {
        if !self.check(&FOR) {
            return false;
        }
        let section = self
            .tokens
            .get(start)
            .is_some_and(|spanned| section_operator(&spanned.token));
        !section && (!is_assignment(argument) || self.is_grouped(start))
    }

    fn is_grouped(&self, start: usize) -> bool {
        self.find_unbracketed(start, |_, _| true) == Some(self.position)
    }

    pub(super) fn elements(&mut self, argument: Expr) -> Result<Expr> {
        debug_assert!(self.check(&FOR));
        let element = if matches!(argument, Expr::Assign { .. }) {
            Expr::Unary {
                operator: UnaryOp::Positional,
                operand: Box::new(argument),
            }
        } else {
            argument
        };
        let mut clauses = Vec::new();
        while self.check(&FOR) {
            if clauses.len() >= MAX_CHAIN {
                return Err(self.error("Expression has too many parts"));
            }
            self.advance();
            clauses.push(self.for_clause()?);
        }
        Ok(Expr::Elements {
            element: Box::new(element),
            clauses,
        })
    }

    fn for_clause(&mut self) -> Result<ForClause> {
        let (binder, collection) = self.drawn_source()?;
        let mut conditions = Vec::new();
        while self.eat_keyword(Keyword::If) {
            conditions.push(self.within(true, Self::expression)?);
        }
        Ok(ForClause::new(binder.name, collection, conditions))
    }
}

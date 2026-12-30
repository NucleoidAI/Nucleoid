use std::mem;

use super::Parser;
use super::expression::PathTarget;
use super::receiver::{Dots, Receiver, receiver_dot};
use super::throws::Handler;
use crate::error::{Error, Result};
use crate::expression::Expression;
use crate::lang::ast::lexer::Token;
use crate::lang::ast::{Expr, Stmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Targets {
    Accepted,
    Implicit,
    Written,
}

impl Targets {
    pub(super) fn received(self) -> Self {
        match self {
            Targets::Accepted | Targets::Implicit => Targets::Implicit,
            Targets::Written => Targets::Written,
        }
    }
}

impl Parser {
    pub(super) fn clause_class(&self, condition: &Expr) -> Option<String> {
        if self.targets != Targets::Implicit || self.in_class {
            return None;
        }
        Expression::new(condition)
            .class_reference()
            .or_else(|| self.class.clone())
    }

    pub(super) fn with_class<T>(
        &mut self,
        class: Option<String>,
        parse: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let outer = mem::replace(&mut self.class, class);
        let parsed = parse(self);
        self.class = outer;
        parsed
    }

    pub(super) fn function_body<T>(&mut self, parse: impl FnOnce(&mut Self) -> T) -> T {
        let outer = self.class.take();
        self.events.enter_body();
        let in_suite = self.whens.enter_body();
        let parsed = self.with_handler(Handler::Absent, |parser| parser.without_instance(parse));
        self.whens.leave_body(in_suite);
        self.events.leave_body();
        self.class = outer;
        parsed
    }

    pub(super) fn with_operand(
        &mut self,
        operand: Option<Expr>,
        parse: impl FnOnce(&mut Self) -> Result<Expr>,
    ) -> Result<Expr> {
        debug_assert!(self.operand.is_none());
        self.operand = operand;
        let parsed = parse(self);
        let unread = self.operand.take();
        debug_assert!(parsed.is_err() || unread.is_none());
        parsed
    }

    pub(super) fn implicit_class(&self) -> Option<String> {
        let reads = self.targets == Targets::Implicit && receiver_dot(&self.tokens, self.position);
        if reads { self.class.clone() } else { None }
    }

    pub(super) fn implicit_statement(&mut self, class: String) -> Result<Stmt> {
        let head = self.position;
        let outer_depth = self.guarded_assignment_depth.replace(self.depth + 1);
        let outer_head = self.implicit_head.replace(head);
        let expression = self.with_operand(Some(Expr::ClassRef(class)), Self::expression);
        self.implicit_head = outer_head;
        self.guarded_assignment_depth = outer_depth;
        let expression = expression?;
        if self.starts_implicit_is(&expression) {
            return self.implicit_is_assignment(expression);
        }
        if matches!(expression, Expr::Assign { .. }) || self.continues_value_assignment() {
            return self.expression_tail(head, expression);
        }
        let position = self
            .tokens
            .get(head + 1)
            .map_or_else(|| self.here(), |spanned| spanned.position);
        Err(Error::syntax("Unexpected '.'").at(position))
    }

    fn starts_implicit_is(&self, target: &Expr) -> bool {
        let dotted = matches!(self.peek(), Token::Identifier(name) if name == "is")
            && self.peek_at(1) == &Token::Dot
            && matches!(self.peek_at(2), Token::Identifier(_) | Token::Keyword(_))
            && PathTarget::of(target) == PathTarget::Plain;
        dotted || self.starts_is_assignment(target)
    }

    pub(super) fn continues_value_assignment(&self) -> bool {
        self.check(&Token::ColonAssign)
            || self.starts_nullish_assignment()
            || self.starts_truthy_assignment()
    }

    fn implicit_is_assignment(&mut self, target: Expr) -> Result<Stmt> {
        self.is_statement(target, |parser, target| {
            parser.receiving(target, Self::implicit_is_value)
        })
    }

    fn implicit_is_value(&mut self) -> Result<Expr> {
        self.with_operand(self.leading_read(), Self::is_value)
    }

    fn leading_read(&self) -> Option<Expr> {
        let dotted = self.check(&Token::Dot)
            && matches!(self.peek_at(1), Token::Identifier(_) | Token::Keyword(_));
        match &self.receiver {
            Receiver::Path(path) if dotted && self.dots == Dots::Receivers => Some(path.clone()),
            Receiver::Absent | Receiver::Instance | Receiver::Path(_) | Receiver::Unreadable => {
                None
            }
        }
    }
}

use std::collections::HashMap;

use super::Parser;
use super::is_assignment::Items;
use crate::error::{Position, Result};
use crate::expression::visit_children;
use crate::lang::ast::Expr;
use crate::lang::ast::lexer::{Keyword, Spanned, Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Members {
    Accepted,
    Read,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Literal {
    List,
    Row,
    Object,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Written {
    First,
    Later,
}

impl Written {
    pub(super) fn after<T>(members: &[T]) -> Self {
        if members.is_empty() {
            Written::First
        } else {
            Written::Later
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct MemberAttempt {
    position: usize,
    depth: usize,
    items: Items,
    literal: Literal,
}

#[derive(Clone, Debug)]
pub(super) struct MemberCondition {
    condition: Expr,
    end: usize,
    misplaced_every: Option<Position>,
}

pub(super) type MemberConditions = HashMap<MemberAttempt, Option<MemberCondition>>;

const IF: Token = Token::Keyword(Keyword::If);

fn first_bracketed_if(tokens: &[Spanned]) -> Option<(usize, Token)> {
    let mut open = Vec::new();
    for (index, spanned) in tokens.iter().enumerate() {
        match &spanned.token {
            Token::LeftBracket => open.push(Token::RightBracket),
            Token::LeftBrace => open.push(Token::RightBrace),
            Token::LeftParen => open.push(Token::RightParen),
            Token::RightParen | Token::RightBracket | Token::RightBrace => {
                open.pop();
            }
            Token::Keyword(Keyword::If) => match open.last() {
                Some(closer) if *closer != Token::RightParen => {
                    return Some((index, closer.clone()));
                }
                _ => {}
            },
            _ => {}
        }
    }
    None
}

fn holds_member(target: &Expr) -> bool {
    let mut pending = vec![target];
    while let Some(expression) = pending.pop() {
        if matches!(expression, Expr::ConditionalMember { .. }) {
            return true;
        }
        visit_children(expression, &mut |child| pending.push(child));
    }
    false
}

impl Parser {
    pub(super) fn mentions_member_conditions(&self) -> bool {
        first_bracketed_if(&self.tokens).is_some()
    }

    pub(super) fn conditional_member(
        &mut self,
        start: usize,
        value: Expr,
        literal: Literal,
        written: Written,
    ) -> Expr {
        if self.run.members == Members::Accepted || !self.check(&IF) || self.chains_else(start) {
            return value;
        }
        let attempt = MemberAttempt {
            position: self.position,
            depth: self.depth,
            items: self.items,
            literal,
        };
        let outcome = if let Some(outcome) = self.member_conditions.get(&attempt) {
            outcome.clone()
        } else {
            let outcome = self.attempt_member_condition(literal);
            self.member_conditions.insert(attempt, outcome.clone());
            outcome
        };
        let Some(MemberCondition {
            condition,
            end,
            misplaced_every,
        }) = outcome
        else {
            return value;
        };
        if written == Written::First && self.closes_alone(end, literal) {
            return value;
        }
        self.position = end;
        self.adopt(misplaced_every);
        Expr::ConditionalMember {
            value: Box::new(value),
            condition: Box::new(condition),
        }
    }

    fn attempt_member_condition(&mut self, literal: Literal) -> Option<MemberCondition> {
        let start = self.position;
        self.advance();
        let (condition, misplaced_every) =
            self.tentatively(|parser| parser.clause(Self::coalescing_expression));
        let outcome = match condition {
            Ok(condition) if self.ends_member(literal) => Some(MemberCondition {
                condition,
                end: self.position,
                misplaced_every,
            }),
            _ => None,
        };
        self.position = start;
        outcome
    }

    fn ends_member(&mut self, literal: Literal) -> bool {
        match literal {
            Literal::List => {
                matches!(self.peek(), Token::Comma | Token::RightBracket) || self.list_line_break()
            }
            Literal::Row => {
                matches!(
                    self.peek(),
                    Token::Comma | Token::Semicolon | Token::RightBracket
                ) || self.list_line_break()
            }
            Literal::Object => {
                let end = self.position;
                self.skip_newlines();
                let ends = matches!(self.peek(), Token::Comma | Token::RightBrace)
                    || self.starts_object_property();
                self.position = end;
                ends
            }
        }
    }

    fn closes_alone(&mut self, end: usize, literal: Literal) -> bool {
        let position = std::mem::replace(&mut self.position, end);
        let alone = match literal {
            Literal::List => {
                self.eat(&Token::Comma);
                self.check(&Token::RightBracket)
            }
            Literal::Row => {
                self.eat(&Token::Comma);
                matches!(self.peek(), Token::Semicolon | Token::RightBracket)
            }
            Literal::Object => {
                self.skip_newlines();
                self.eat(&Token::Comma);
                self.skip_newlines();
                self.check(&Token::RightBrace)
            }
        };
        self.position = position;
        alone
    }

    pub(super) fn check_member_target(&mut self, start: usize, target: &Expr) -> Result<()> {
        if self.run.members == Members::Accepted || !holds_member(target) {
            return Ok(());
        }
        let tokens = self.tokens.get(start..self.position).unwrap_or_default();
        let Some((offset, closer)) = first_bracketed_if(tokens) else {
            return Ok(());
        };
        let position = std::mem::replace(&mut self.position, start + offset);
        let refused = self.expect(&closer);
        self.position = position;
        debug_assert!(refused.is_err());
        refused
    }

    pub(super) fn check_value_target(&mut self, start: usize, target: &Expr) -> Result<()> {
        if self.continues_value_assignment() {
            self.check_member_target(start, target)
        } else {
            Ok(())
        }
    }

    fn chains_else(&self, start: usize) -> bool {
        let mut depth = 0usize;
        let value = self.tokens.get(start..self.position).unwrap_or_default();
        for (index, spanned) in (start..).zip(value) {
            match spanned.token {
                Token::LeftParen | Token::LeftBracket | Token::LeftBrace => depth += 1,
                Token::RightParen | Token::RightBracket | Token::RightBrace => {
                    depth = depth.saturating_sub(1);
                }
                Token::Keyword(Keyword::Else) if depth == 0 && !self.follows_clause(index) => {
                    return true;
                }
                _ => {}
            }
        }
        false
    }
}

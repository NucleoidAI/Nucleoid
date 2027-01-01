use std::iter;

use super::expression::PathTarget;
use super::{MAX_CHAIN, MAX_NESTING, Parser};
use crate::error::Result;
use crate::lang::ast::lexer::Token;
use crate::lang::ast::{Expr, LogicalOp};

const ASSIGNMENT: &str = "=";

const OPERANDS: usize = MAX_NESTING * MAX_CHAIN;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AssignmentValues {
    Accepted,
    Read,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Assigned {
    Single,
    Listed,
}

#[derive(Clone, Copy, Debug)]
enum Ending<'a> {
    RunsOn,
    Operand(&'a Expr),
    Closed,
}

fn ending(value: &Expr) -> Ending<'_> {
    match value {
        Expr::Assign { .. }
        | Expr::Function(_)
        | Expr::Destructured { .. }
        | Expr::Throw(_)
        | Expr::Quantified { .. }
        | Expr::Counted { .. }
        | Expr::Plural { .. }
        | Expr::Consecutive { .. }
        | Expr::Elements { .. }
        | Expr::Conditional { .. }
        | Expr::ConditionalMember { .. }
        | Expr::Logical {
            operator: LogicalOp::Or | LogicalOp::Coalesce,
            ..
        } => Ending::RunsOn,
        Expr::Unary { operand, .. }
        | Expr::Of { operand, .. }
        | Expr::Delete(operand)
        | Expr::Reason {
            source: operand, ..
        }
        | Expr::Binary { right: operand, .. }
        | Expr::Logical { right: operand, .. } => Ending::Operand(operand),
        Expr::Null
        | Expr::Bool(_)
        | Expr::Number(_)
        | Expr::String(_)
        | Expr::Template(_)
        | Expr::Interpolated(_)
        | Expr::Regex(_)
        | Expr::Identifier(_)
        | Expr::ClassRef(_)
        | Expr::ObjectRef(_)
        | Expr::This
        | Expr::Super(_)
        | Expr::Member { .. }
        | Expr::Transitive { .. }
        | Expr::TransitiveGroup { .. }
        | Expr::Pick { .. }
        | Expr::Version { .. }
        | Expr::Index { .. }
        | Expr::Slice { .. }
        | Expr::SteppedSlice { .. }
        | Expr::Subscript { .. }
        | Expr::Call { .. }
        | Expr::List(_)
        | Expr::ObjectLiteral(_)
        | Expr::SpreadObject(_)
        | Expr::Depth { .. }
        | Expr::Path { .. }
        | Expr::Combine { .. }
        | Expr::Union { .. }
        | Expr::Xor { .. }
        | Expr::Model
        | Expr::Enum(_) => Ending::Closed,
    }
}

fn closed(value: &Expr) -> bool {
    let mut operand = value;
    for _ in 0..OPERANDS {
        match ending(operand) {
            Ending::RunsOn => return false,
            Ending::Operand(last) => operand = last,
            Ending::Closed => return true,
        }
    }
    false
}

impl Parser {
    pub(super) fn mentions_assignment_values(&self) -> bool {
        self.mentions_comma_values(&Token::Assign, ASSIGNMENT)
    }

    pub(super) fn assigned(&self, target: &Expr) -> Assigned {
        let listed = self.run.assignment_values == AssignmentValues::Read
            && self.guarded_assignment_depth == Some(self.depth)
            && self.check(&Token::Assign)
            && PathTarget::of(target) == PathTarget::Plain;
        if listed {
            Assigned::Listed
        } else {
            Assigned::Single
        }
    }

    pub(super) fn assigned_value(&mut self, assigned: Assigned) -> Result<Expr> {
        let first = self.expression_in(self.context)?;
        match assigned {
            Assigned::Single => Ok(first),
            Assigned::Listed => self.assignment_values(first),
        }
    }

    fn assignment_values(&mut self, first: Expr) -> Result<Expr> {
        if !closed(&first) || !self.separates_value() {
            return Ok(first);
        }
        let comma = self.position;
        let (later, misplaced_every) =
            self.tentatively(|parser| parser.later_values(parser.context, |value| !closed(value)));
        let later = later?;
        if !self.ends_values() {
            self.position = comma;
            return Ok(first);
        }
        self.adopt(misplaced_every);
        Ok(Expr::List(iter::once(first).chain(later).collect()))
    }

    fn ends_values(&self) -> bool {
        self.ends_line_statement() || self.starts_except_header()
    }
}

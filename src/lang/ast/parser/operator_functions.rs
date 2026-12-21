use super::Parser;
use crate::lang::ast::lexer::{Spanned, Token};
use crate::lang::ast::{BinaryOp, Expr, Function, LogicalOp};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OperatorFunctions {
    Accepted,
    Read,
}

const WRITTEN_TOKENS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    Binary(BinaryOp),
    Logical(LogicalOp),
}

impl Operation {
    fn of(token: &Token) -> Option<Self> {
        let operation = match token {
            Token::Plus => Self::Binary(BinaryOp::Add),
            Token::Minus => Self::Binary(BinaryOp::Subtract),
            Token::Star => Self::Binary(BinaryOp::Multiply),
            Token::Percent => Self::Binary(BinaryOp::Modulo),
            Token::StarStar => Self::Binary(BinaryOp::Power),
            Token::Equal => Self::Binary(BinaryOp::Equal),
            Token::NotEqual => Self::Binary(BinaryOp::NotEqual),
            Token::StrictEqual => Self::Binary(BinaryOp::StrictEqual),
            Token::StrictNotEqual => Self::Binary(BinaryOp::StrictNotEqual),
            Token::Less => Self::Binary(BinaryOp::Less),
            Token::LessEqual => Self::Binary(BinaryOp::LessEqual),
            Token::Greater => Self::Binary(BinaryOp::Greater),
            Token::GreaterEqual => Self::Binary(BinaryOp::GreaterEqual),
            Token::AndAnd => Self::Logical(LogicalOp::And),
            Token::OrOr => Self::Logical(LogicalOp::Or),
            Token::QuestionQuestion => Self::Logical(LogicalOp::Coalesce),
            _ => return None,
        };
        Some(operation)
    }

    fn written(tokens: &[Spanned]) -> Option<Self> {
        let [opening, operator, closing] = tokens else {
            return None;
        };
        if opening.token != Token::LeftParen || closing.token != Token::RightParen {
            return None;
        }
        Self::of(&operator.token)
    }

    fn function(self) -> Expr {
        let left = Box::new(Function::unnamed_parameter());
        let right = Box::new(Function::right_parameter());
        let body = match self {
            Self::Binary(operator) => Expr::Binary {
                operator,
                left,
                right,
            },
            Self::Logical(operator) => Expr::Logical {
                operator,
                left,
                right,
            },
        };
        Expr::Function(Function::operator(body))
    }
}

impl Parser {
    pub(super) fn mentions_operator_functions(&self) -> bool {
        self.mentions_templates()
            || self
                .tokens
                .windows(WRITTEN_TOKENS)
                .any(|tokens| Operation::written(tokens).is_some())
    }

    pub(super) fn operator_function(&mut self) -> Option<Expr> {
        if self.run.operator_functions == OperatorFunctions::Accepted {
            return None;
        }
        let tokens = self
            .tokens
            .get(self.position..self.position + WRITTEN_TOKENS)?;
        let operation = Operation::written(tokens)?;
        self.position += WRITTEN_TOKENS;
        Some(operation.function())
    }
}

#[cfg(test)]
mod tests;

use super::Parser;
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Token};
use crate::lang::ast::{Expr, LogicalOp, Quantifier, UnaryOp};

const GUARD: Token = Token::Keyword(Keyword::If);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Guards {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_guards(&self) -> bool {
        let guards = self.tokens.iter().any(|spanned| spanned.token == GUARD)
            || self.templates_mention(Keyword::If.as_str());
        self.mentions_quantifiers() && guards
    }

    pub(super) fn quantifier_guard(&mut self) -> Result<Option<Expr>> {
        if self.run.guards == Guards::Accepted || !self.check(&GUARD) {
            return Ok(None);
        }
        self.advance();
        self.clause_expression().map(Some)
    }
}

pub(super) fn guarded(quantifier: Quantifier, guard: Option<Expr>, condition: Expr) -> Expr {
    let Some(guard) = guard else {
        return condition;
    };
    debug_assert!(matches!(quantifier, Quantifier::All | Quantifier::Any));
    let (operator, left) = match quantifier {
        Quantifier::Any
        | Quantifier::None
        | Quantifier::The
        | Quantifier::Most
        | Quantifier::Distinct
        | Quantifier::Equal
        | Quantifier::First
        | Quantifier::Last
        | Quantifier::Count
        | Quantifier::One => (LogicalOp::And, guard),
        Quantifier::All => (
            LogicalOp::Or,
            Expr::Unary {
                operator: UnaryOp::Not,
                operand: Box::new(guard),
            },
        ),
    };
    Expr::Logical {
        operator,
        left: Box::new(left),
        right: Box::new(condition),
    }
}

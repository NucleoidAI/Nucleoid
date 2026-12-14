use super::Parser;
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Token};
use crate::lang::ast::{Expr, LogicalOp, Quantifier, UnaryOp};

const GUARD: Token = Token::Keyword(Keyword::If);
const GUARDED_WORDS: [&str; 3] = ["all", "every", "any"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Guards {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_guards(&self) -> bool {
        let opens = self.tokens.windows(3).any(|tokens| {
            matches!(tokens, [word, binder, keyword]
                if Quantifier::starting(&word.token, &binder.token, &keyword.token).is_some())
        });
        let quantifies = opens
            || GUARDED_WORDS
                .into_iter()
                .any(|word| self.templates_mention(word));
        let guards = self.tokens.iter().any(|spanned| spanned.token == GUARD)
            || self.templates_mention(Keyword::If.as_str());
        quantifies && guards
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
        Quantifier::Any | Quantifier::None | Quantifier::The | Quantifier::Most => {
            (LogicalOp::And, guard)
        }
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

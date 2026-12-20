use super::Parser;
use crate::lang::ast::function::SELECTOR_PARAMETER;
use crate::lang::ast::lexer::{Keyword, Spanned, Token};
use crate::lang::ast::{BinaryOp, Expr, LogicalOp, UnaryOp};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Abbreviations {
    Accepted,
    Read,
}

const JOINER_SPELLINGS: [&str; 4] = ["and", "or", "&&", "||"];
const OPERATOR_STARTS: [&str; 4] = ["<", ">", "==", "!="];
const BLANKS: [char; 2] = [' ', '\t'];
const OR_OR_WIDTH: usize = 2;

fn joins(token: &Token) -> bool {
    matches!(
        token,
        Token::AndAnd | Token::OrOr | Token::Keyword(Keyword::And | Keyword::Or)
    )
}

fn compares(token: &Token) -> bool {
    matches!(
        token,
        Token::Less
            | Token::LessEqual
            | Token::Greater
            | Token::GreaterEqual
            | Token::Equal
            | Token::NotEqual
            | Token::StrictEqual
            | Token::StrictNotEqual
    )
}

fn pipes(joiner: &Spanned, operator: &Spanned) -> bool {
    joiner.token == Token::OrOr
        && operator.token == Token::Greater
        && operator.position.column == joiner.position.column + OR_OR_WIDTH
}

fn abbreviates(joiner: &Spanned, operator: &Spanned) -> bool {
    joins(&joiner.token)
        && compares(&operator.token)
        && operator.position.line == joiner.position.line
        && !pipes(joiner, operator)
}

fn template_abbreviates(text: &str) -> bool {
    JOINER_SPELLINGS
        .into_iter()
        .flat_map(|joiner| text.split(joiner).skip(1))
        .any(|after| {
            let rest = after.trim_start_matches(BLANKS);
            OPERATOR_STARTS
                .into_iter()
                .any(|operator| rest.starts_with(operator))
        })
}

fn symbolic(operator: BinaryOp) -> bool {
    matches!(
        operator,
        BinaryOp::Equal
            | BinaryOp::NotEqual
            | BinaryOp::StrictEqual
            | BinaryOp::StrictNotEqual
            | BinaryOp::Less
            | BinaryOp::LessEqual
            | BinaryOp::Greater
            | BinaryOp::GreaterEqual
    )
}

fn comparison(operator: BinaryOp) -> bool {
    symbolic(operator)
        || matches!(
            operator,
            BinaryOp::Is | BinaryOp::IsNot | BinaryOp::In | BinaryOp::NotIn
        )
}

fn is_comparison(operand: &Expr) -> bool {
    matches!(operand, Expr::Binary { operator, .. } if comparison(*operator))
}

fn continued(left: &Expr) -> Option<&Expr> {
    let mut written_last = left;
    while let Expr::Logical {
        operator: LogicalOp::And | LogicalOp::Or,
        right,
        ..
    } = written_last
    {
        written_last = right;
    }
    let Expr::Binary {
        operator,
        left: subject,
        right: bound,
    } = written_last
    else {
        return None;
    };
    let continues = symbolic(*operator)
        && !is_comparison(subject)
        && !is_comparison(bound)
        && !matches!(
            subject.as_ref(),
            Expr::Unary {
                operator: UnaryOp::Not,
                ..
            }
        )
        && !matches!(subject.as_ref(), Expr::Identifier(name) if name == SELECTOR_PARAMETER);
    continues.then_some(subject.as_ref())
}

impl Parser {
    pub(super) fn mentions_abbreviations(&self) -> bool {
        self.tokens
            .windows(2)
            .any(|pair| matches!(pair, [joiner, operator] if abbreviates(joiner, operator)))
            || self.tokens.iter().any(|spanned| {
                spanned
                    .token
                    .template_text()
                    .is_some_and(template_abbreviates)
            })
    }

    pub(super) fn record_comparison_end(&mut self, operator: BinaryOp) {
        if symbolic(operator) {
            self.comparison_end = Some(self.position);
        }
    }

    pub(super) fn abbreviated_subject(&self, left: &Expr) -> Option<Expr> {
        if self.run.abbreviations == Abbreviations::Accepted {
            return None;
        }
        let joiner = self.position.checked_sub(1)?;
        let [joining, operator] = self.tokens.get(joiner..joiner + 2)? else {
            return None;
        };
        if !abbreviates(joining, operator) || self.comparison_end != Some(joiner) {
            return None;
        }
        continued(left).cloned()
    }
}

#[cfg(test)]
mod tests;

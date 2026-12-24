use super::Parser;
use crate::error::Result;
use crate::expression::visit_children;
use crate::lang::ast::function::SELECTOR_PARAMETER;
use crate::lang::ast::lexer::{Keyword, Spanned, Token};
use crate::lang::ast::{BinaryOp, Expr, FunctionBody, LogicalOp, UnaryOp};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Abbreviations {
    Accepted,
    Read,
    Memberships,
}

const JOINER_SPELLINGS: [&str; 4] = ["and", "or", "&&", "||"];
const OPERATOR_STARTS: [&str; 4] = ["<", ">", "==", "!="];
const MEMBERSHIP_STARTS: [&str; 3] = ["in", "not", "!in"];
const BLANKS: [char; 2] = [' ', '\t'];
const OR_OR_WIDTH: usize = 2;
const MAX_ABBREVIATED_NODES: usize = 64;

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

fn joins_on_line(joiner: &Spanned, first: &Spanned) -> bool {
    joins(&joiner.token) && first.position.line == joiner.position.line
}

fn abbreviates(joiner: &Spanned, operator: &Spanned) -> bool {
    joins_on_line(joiner, operator) && compares(&operator.token) && !pipes(joiner, operator)
}

fn starts_membership(joiner: &Spanned, first: &Spanned, second: &Spanned) -> bool {
    let negates = matches!(first.token, Token::Keyword(Keyword::Not) | Token::Bang)
        && second.token == Token::Keyword(Keyword::In);
    joins_on_line(joiner, first) && (first.token == Token::Keyword(Keyword::In) || negates)
}

fn template_joins_before(text: &str, starts: &[&str]) -> bool {
    JOINER_SPELLINGS
        .into_iter()
        .flat_map(|joiner| text.split(joiner).skip(1))
        .any(|after| {
            let rest = after.trim_start_matches(BLANKS);
            starts.iter().any(|start| rest.starts_with(start))
        })
}

fn template_abbreviates(text: &str) -> bool {
    template_joins_before(text, &OPERATOR_STARTS)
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

fn continues(operator: BinaryOp, abbreviations: Abbreviations) -> bool {
    symbolic(operator)
        || (abbreviations == Abbreviations::Memberships
            && matches!(operator, BinaryOp::In | BinaryOp::NotIn))
}

fn continued(left: &Expr, abbreviations: Abbreviations) -> Option<&Expr> {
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
    let qualifies = continues(*operator, abbreviations)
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
    qualifies.then_some(subject.as_ref())
}

fn copyable(subject: &Expr) -> bool {
    let mut nodes = 1;
    let mut pending = vec![subject];
    while let Some(expression) = pending.pop() {
        if matches!(
            expression,
            Expr::Destructured { body, .. } if matches!(body.as_ref(), FunctionBody::Block(_))
        ) {
            return false;
        }
        visit_children(expression, &mut |child| {
            nodes += 1;
            if nodes <= MAX_ABBREVIATED_NODES {
                pending.push(child);
            }
        });
        if nodes > MAX_ABBREVIATED_NODES {
            return false;
        }
    }
    true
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

    pub(super) fn mentions_membership_abbreviations(&self) -> bool {
        self.tokens.windows(3).any(|window| {
            matches!(window, [joiner, first, second] if starts_membership(joiner, first, second))
        }) || self.tokens.iter().any(|spanned| {
            spanned
                .token
                .template_text()
                .is_some_and(|text| template_joins_before(text, &MEMBERSHIP_STARTS))
        })
    }

    pub(super) fn record_comparison_end(&mut self, operator: BinaryOp) {
        if continues(operator, self.run.abbreviations) {
            self.comparison_end = Some(self.position);
        }
    }

    pub(super) fn abbreviation(
        &mut self,
        left: &Expr,
        parse: impl FnOnce(&mut Self) -> Result<Expr>,
    ) -> Option<Result<Expr>> {
        let joiner = self.position.checked_sub(1)?;
        let [joining, operator] = self.tokens.get(joiner..joiner + 2)? else {
            return None;
        };
        let starts = match self.run.abbreviations {
            Abbreviations::Accepted => false,
            Abbreviations::Read => abbreviates(joining, operator),
            Abbreviations::Memberships => {
                abbreviates(joining, operator)
                    || (joins_on_line(joining, operator) && self.membership().is_some())
            }
        };
        if !starts || self.comparison_end != Some(joiner) {
            return None;
        }
        let subject = continued(left, self.run.abbreviations)?;
        Some(match self.run.abbreviations {
            Abbreviations::Memberships => self.bounded_abbreviation(subject, parse),
            Abbreviations::Accepted | Abbreviations::Read => {
                self.with_operand(Some(subject.clone()), parse)
            }
        })
    }

    fn bounded_abbreviation(
        &mut self,
        subject: &Expr,
        parse: impl FnOnce(&mut Self) -> Result<Expr>,
    ) -> Result<Expr> {
        let operator = self.position;
        if copyable(subject) {
            let right = self.with_operand(Some(subject.clone()), parse)?;
            if self.position > operator {
                return Ok(right);
            }
        }
        Err(self.error(format!("Unexpected {}", self.peek().describe())))
    }
}

#[cfg(test)]
mod tests;

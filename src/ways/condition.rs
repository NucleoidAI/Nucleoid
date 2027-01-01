use super::children::is_eager;
use super::form::Form;
use super::onward::Onward;
use super::source::written;
use super::test::{Absence, Check, Comparison, Test, complement, mirrored};
use crate::error::Result;
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::{BinaryOp, Expr, UnaryOp};

#[derive(Debug, Clone)]
pub(super) struct Condition {
    pub target: String,
    pub computes_null: bool,
    pub claim: Claim,
    pub text: String,
    pub key: String,
    pub denial: Option<String>,
    pub is_defined: bool,
    pub places: Vec<Place>,
    pub likened: Vec<(String, Likeness)>,
    pub reading: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) enum Claim {
    Test(Test),
    Order(Order),
    Itself(Likeness),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Likeness {
    Same,
    Equal,
    Ordered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Order(u8);

#[derive(Debug, Clone)]
pub(super) struct Place {
    pub name: String,
    pub is_needed: bool,
}

impl Likeness {
    #[must_use]
    fn of(operator: BinaryOp) -> Option<Self> {
        match operator {
            BinaryOp::StrictEqual => Some(Likeness::Same),
            BinaryOp::Equal => Some(Likeness::Equal),
            other => puts_in_order(other).then_some(Likeness::Ordered),
        }
    }
}

impl Order {
    const LESS: Order = Order(1);
    const EQUAL: Order = Order(2);
    const GREATER: Order = Order(4);

    #[must_use]
    fn of(operator: BinaryOp) -> Option<Self> {
        match operator {
            BinaryOp::Less => Some(Order::LESS),
            BinaryOp::LessEqual => Some(Order(Order::LESS.0 | Order::EQUAL.0)),
            BinaryOp::Greater => Some(Order::GREATER),
            BinaryOp::GreaterEqual => Some(Order(Order::GREATER.0 | Order::EQUAL.0)),
            _ => None,
        }
    }

    #[must_use]
    pub(super) fn both(self, other: Self) -> Self {
        Order(self.0 & other.0)
    }

    #[must_use]
    pub(super) fn is_impossible(self) -> bool {
        self.0 == 0
    }

    #[must_use]
    pub(super) fn is_within(self, other: Self) -> bool {
        self.both(other) == self
    }
}

impl Condition {
    pub(super) fn new(expression: &Expr, test: Test) -> Result<Self> {
        let source = stated(expression, &test);
        let key = in_one_order(&source)?;
        let denial = denied(expression, &test).map(|denial| in_one_order(&denial));
        let denial = denial.transpose()?;
        let places = places_in(expression, &test)?;
        let likened = likened(expression, &test)?;
        let (target, claim) = match compared_in(expression, &test)? {
            Some(compared) => compared,
            None => (written(expression.clone())?, Claim::Test(test)),
        };
        Ok(Condition {
            target,
            computes_null: matches!(claim, Claim::Test(_)) && computes_null(expression),
            claim,
            text: written(source)?,
            key,
            denial,
            is_defined: false,
            places,
            likened,
            reading: None,
        })
    }

    pub(super) fn to_read(part: Expr, whole: &Expr, outcome: Check) -> Result<Self> {
        let test = Test::Ask {
            check: outcome,
            known: false,
        };
        Ok(Condition {
            reading: Some(written(part)?),
            ..Condition::new(whole, test)?
        })
    }
}

fn computes_null(expression: &Expr) -> bool {
    match expression {
        Expr::Member { property, .. } => property == SNAPSHOT,
        Expr::Version { .. } => false,
        Expr::Unary {
            operator: UnaryOp::Positional,
            operand,
        } => computes_null(operand),
        other => Form::of(other) != Form::Reference,
    }
}

fn compared_in(expression: &Expr, test: &Test) -> Result<Option<(String, Claim)>> {
    let (
        Test::Ask {
            check: Check::Truthy,
            ..
        },
        Expr::Binary {
            operator,
            left,
            right,
        },
    ) = (test, expression)
    else {
        return Ok(None);
    };
    let first = written((**left).clone())?;
    let second = written((**right).clone())?;
    if first == second {
        let likeness = Likeness::of(*operator).filter(|_| !is_never_of_itself(*operator));
        return Ok(likeness.map(|likeness| (first, Claim::Itself(likeness))));
    }
    if !is_eager(left) || !is_eager(right) {
        return Ok(None);
    }
    let (operator, first, second) = if first <= second {
        (Some(*operator), first, second)
    } else {
        (mirrored(*operator), second, first)
    };
    let Some(order) = operator.and_then(Order::of) else {
        return Ok(None);
    };
    Ok(Some((format!("{first}<>{second}"), Claim::Order(order))))
}

pub(super) fn is_at_odds(expression: &Expr, test: &Test) -> bool {
    let is_asked = matches!(
        test,
        Test::Ask {
            check: Check::Truthy,
            ..
        }
    );
    is_asked
        && matches!(
            expression,
            Expr::Binary {
                operator,
                left,
                right,
            } if is_never_of_itself(*operator) && left == right
        )
}

fn is_never_of_itself(operator: BinaryOp) -> bool {
    matches!(
        operator,
        BinaryOp::Less | BinaryOp::Greater | BinaryOp::NotEqual | BinaryOp::StrictNotEqual
    )
}

fn in_one_order(expression: &Expr) -> Result<String> {
    let text = written(expression.clone())?;
    let Expr::Binary {
        operator:
            operator @ (BinaryOp::Equal
            | BinaryOp::NotEqual
            | BinaryOp::StrictEqual
            | BinaryOp::StrictNotEqual),
        left,
        right,
    } = expression
    else {
        return Ok(text);
    };
    Ok(text.min(written(compared(right, *operator, (**left).clone()))?))
}

fn likened(expression: &Expr, test: &Test) -> Result<Vec<(String, Likeness)>> {
    let Test::Ask { check, .. } = test else {
        return Ok(Vec::new());
    };
    let (operator, operands) = match (check, expression) {
        (
            Check::Truthy,
            Expr::Binary {
                operator,
                left,
                right,
            },
        ) => (*operator, vec![&**left, &**right]),
        (Check::Compare(comparison), _) if !comparison.is_refuted => {
            (comparison.operator, vec![expression])
        }
        _ => return Ok(Vec::new()),
    };
    let Some(likeness) = Likeness::of(operator) else {
        return Ok(Vec::new());
    };
    let named = operands
        .into_iter()
        .map(|operand| Ok((written(operand.clone())?, likeness)));
    named.collect()
}

pub(super) fn known() -> Test {
    Test::Ask {
        check: Check::Any(Onward::Either),
        known: true,
    }
}

fn negated(expression: &Expr) -> Expr {
    Expr::Unary {
        operator: UnaryOp::Not,
        operand: Box::new(expression.clone()),
    }
}

fn compared(expression: &Expr, operator: BinaryOp, constant: Expr) -> Expr {
    Expr::Binary {
        operator,
        left: Box::new(expression.clone()),
        right: Box::new(constant),
    }
}

fn compared_with(expression: &Expr, comparison: &Comparison) -> Expr {
    let constant = (*comparison.constant.expression).clone();
    compared(expression, comparison.operator, constant)
}

fn stated(expression: &Expr, test: &Test) -> Expr {
    match test {
        Test::Unknown(_) | Test::Spoiled(_) => compared(expression, BinaryOp::Equal, Expr::Null),
        Test::Ask { check, known } => match check {
            Check::Any(_) if *known => compared(expression, BinaryOp::NotEqual, Expr::Null),
            Check::Any(_) => compared(expression, BinaryOp::StrictNotEqual, Expr::Null),
            Check::Truthy => expression.clone(),
            Check::Falsy => negated(expression),
            Check::Compare(comparison) if comparison.is_refuted => {
                negated(&compared_with(expression, comparison))
            }
            Check::Compare(comparison) => compared_with(expression, comparison),
        },
    }
}

fn denied(expression: &Expr, test: &Test) -> Option<Expr> {
    match test {
        Test::Unknown(_) | Test::Spoiled(_) => Some(stated(expression, &known())),
        Test::Ask { check, known } => match check {
            Check::Any(_) => known.then(|| stated(expression, &Test::Unknown(Absence::Asked))),
            Check::Falsy => Some(expression.clone()),
            Check::Compare(comparison) if comparison.is_refuted => {
                Some(compared_with(expression, comparison))
            }
            Check::Compare(comparison) => {
                let constant = (*comparison.constant.expression).clone();
                complement(comparison.operator)
                    .map(|operator| compared(expression, operator, constant))
            }
            Check::Truthy => Some(reversed(expression).unwrap_or_else(|| negated(expression))),
        },
    }
}

fn reversed(expression: &Expr) -> Option<Expr> {
    let Expr::Binary {
        operator,
        left,
        right,
    } = expression
    else {
        return None;
    };
    complement(*operator).map(|operator| compared(left, operator, (**right).clone()))
}

fn places_in(expression: &Expr, test: &Test) -> Result<Vec<Place>> {
    let mut places = Vec::new();
    match (test, expression) {
        (Test::Unknown(_) | Test::Spoiled(_), _) => {}
        (
            Test::Ask {
                check: Check::Truthy,
                ..
            },
            Expr::Binary {
                operator,
                left,
                right,
            },
        ) if puts_in_order(*operator) || is_equality(*operator) => {
            let is_ordered = puts_in_order(*operator);
            add_places(left, is_ordered || is_variable(right), &mut places)?;
            add_places(right, is_ordered || is_variable(left), &mut places)?;
        }
        (Test::Ask { check, known }, _) => {
            let is_needed = match check {
                Check::Any(_) => *known,
                Check::Truthy => true,
                Check::Falsy => false,
                Check::Compare(comparison) => needs_a_value(comparison),
            };
            add_places(expression, is_needed, &mut places)?;
        }
    }
    Ok(places)
}

fn add_places(expression: &Expr, is_needed: bool, places: &mut Vec<Place>) -> Result<()> {
    match expression {
        Expr::Identifier(_) => places.push(Place {
            name: written(expression.clone())?,
            is_needed,
        }),
        Expr::Member { object, property } if property != SNAPSHOT => {
            places.push(Place {
                name: written(expression.clone())?,
                is_needed,
            });
            if Form::of(object) == Form::Reference {
                add_places(object, is_needed, places)?;
            } else {
                places.push(Place {
                    name: written((**object).clone())?,
                    is_needed,
                });
            }
        }
        Expr::Unary {
            operator: UnaryOp::Positional,
            operand,
        } => add_places(operand, is_needed, places)?,
        Expr::Unary {
            operator: UnaryOp::Not | UnaryOp::Negate | UnaryOp::Plus,
            operand,
        } => add_places(operand, false, places)?,
        Expr::Binary { left, right, .. } => {
            add_places(left, false, places)?;
            add_places(right, false, places)?;
        }
        other => {
            if matches!(Form::of(other), Form::Whole | Form::Operation) {
                places.push(Place {
                    name: written(other.clone())?,
                    is_needed: false,
                });
            }
        }
    }
    Ok(())
}

fn needs_a_value(comparison: &Comparison) -> bool {
    let operator = comparison.operator;
    let is_equal = is_equality(operator) && !comparison.constant.value.is_nullish();
    !comparison.is_refuted && (puts_in_order(operator) || is_equal)
}

fn is_variable(expression: &Expr) -> bool {
    matches!(expression, Expr::Identifier(_))
}

fn is_equality(operator: BinaryOp) -> bool {
    matches!(operator, BinaryOp::Equal | BinaryOp::StrictEqual)
}

fn puts_in_order(operator: BinaryOp) -> bool {
    matches!(
        operator,
        BinaryOp::Less | BinaryOp::LessEqual | BinaryOp::Greater | BinaryOp::GreaterEqual
    )
}

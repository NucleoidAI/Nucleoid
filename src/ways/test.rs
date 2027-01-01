use std::sync::Arc;

use super::arena::Id;
use super::observe::Subject;
use super::onward::Onward;
use crate::lang::ast::{BinaryOp, Expr};
use crate::value::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Judgement {
    Strict,
    Settled,
    Class,
    Top,
}

impl Judgement {
    #[must_use]
    pub(super) fn settled(self) -> Self {
        match self {
            Judgement::Strict | Judgement::Top => Judgement::Strict,
            Judgement::Settled | Judgement::Class => Judgement::Settled,
        }
    }

    #[must_use]
    pub(super) fn is_strict(self) -> bool {
        match self {
            Judgement::Strict | Judgement::Settled => true,
            Judgement::Class | Judgement::Top => false,
        }
    }

    #[must_use]
    pub(super) fn is_spoiled_by(self, null_read: bool, undefined_read: bool) -> bool {
        match self {
            Judgement::Strict => null_read,
            Judgement::Settled => null_read || undefined_read,
            Judgement::Class => undefined_read,
            Judgement::Top => false,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Constant {
    pub expression: Arc<Expr>,
    pub value: Value,
}

#[derive(Debug, Clone)]
pub(super) struct Comparison {
    pub operator: BinaryOp,
    pub constant: Constant,
    pub is_refuted: bool,
}

impl Comparison {
    #[must_use]
    pub(super) fn new(operator: BinaryOp, constant: Constant) -> Self {
        Comparison {
            operator,
            constant,
            is_refuted: false,
        }
    }

    #[must_use]
    pub(super) fn same(&self, other: &Self) -> bool {
        self.operator == other.operator
            && self.is_refuted == other.is_refuted
            && self.constant.value.same_value(&other.constant.value)
    }

    #[must_use]
    pub(super) fn tells_absence(&self) -> bool {
        self.constant.value.is_null()
    }

    #[must_use]
    pub(super) fn onward(self) -> Onward {
        let operator = match self.operator {
            BinaryOp::Is if self.tells_absence() => BinaryOp::Equal,
            BinaryOp::IsNot if self.tells_absence() => BinaryOp::NotEqual,
            operator => operator,
        };
        Onward::When(Arc::new(Check::Compare(Comparison { operator, ..self })))
    }
}

#[derive(Debug, Clone)]
pub(super) enum Check {
    Any(Onward),
    Truthy,
    Falsy,
    Compare(Comparison),
}

impl Check {
    #[must_use]
    pub(super) fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Check::Any(left), Check::Any(right)) => left.same(right),
            (Check::Truthy, Check::Truthy) | (Check::Falsy, Check::Falsy) => true,
            (Check::Compare(left), Check::Compare(right)) => left.same(right),
            (Check::Any(_) | Check::Truthy | Check::Falsy | Check::Compare(_), _) => false,
        }
    }

    #[must_use]
    pub(super) fn within(&self, whole: Id<Subject>) -> Onward {
        match self {
            Check::Any(Onward::When(check)) => Onward::Where(whole, check.clone()),
            Check::Any(onward) => onward.clone(),
            Check::Truthy | Check::Falsy | Check::Compare(_) => {
                Onward::Where(whole, Arc::new(self.clone()))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Absence {
    Asked,
    Kept,
}

#[derive(Debug, Clone)]
pub(super) enum Test {
    Unknown(Absence),
    Spoiled(Absence),
    Ask { check: Check, known: bool },
}

impl Test {
    #[must_use]
    pub(super) fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Test::Unknown(absence), Test::Unknown(other))
            | (Test::Spoiled(absence), Test::Spoiled(other)) => absence == other,
            (
                Test::Ask { check, known },
                Test::Ask {
                    check: other,
                    known: also,
                },
            ) => known == also && check.same(other),
            (Test::Unknown(_) | Test::Spoiled(_) | Test::Ask { .. }, _) => false,
        }
    }

    #[must_use]
    pub(super) fn is_loose(&self) -> bool {
        matches!(
            self,
            Test::Ask {
                check: Check::Any(_),
                ..
            } | Test::Unknown(_)
                | Test::Spoiled(_)
        )
    }

    #[must_use]
    pub(super) fn makes_known(&self) -> bool {
        match self {
            Test::Ask {
                check: Check::Any(_),
                known,
            } => *known,
            Test::Ask { .. } => true,
            Test::Unknown(_) | Test::Spoiled(_) => false,
        }
    }

    #[must_use]
    pub(super) fn is_to_read(&self) -> bool {
        matches!(
            self,
            Test::Ask {
                check: Check::Any(_),
                known: false,
            }
        )
    }

    #[must_use]
    fn absence(&self) -> Absence {
        match self {
            Test::Unknown(absence) | Test::Spoiled(absence) => *absence,
            Test::Ask { .. } => Absence::Asked,
        }
    }

    #[must_use]
    pub(super) fn through_rule(&self) -> Test {
        match self {
            Test::Unknown(absence) | Test::Spoiled(absence) => Test::Unknown(*absence),
            Test::Ask { check, .. } => Test::Ask {
                check: check.clone(),
                known: true,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Ask {
    pub test: Test,
    pub judgement: Judgement,
}

impl Ask {
    #[must_use]
    pub(super) fn new(check: Check, known: bool, judgement: Judgement) -> Self {
        Ask {
            test: Test::Ask { check, known },
            judgement,
        }
    }

    #[must_use]
    pub(super) fn same(&self, other: &Self) -> bool {
        self.judgement == other.judgement && self.test.same(&other.test)
    }

    #[must_use]
    pub(super) fn with(&self, check: Check, known: bool) -> Self {
        Ask::new(check, known, self.judgement)
    }

    #[must_use]
    pub(super) fn truthy(&self) -> Self {
        self.with(Check::Truthy, false)
    }

    #[must_use]
    pub(super) fn falsy(&self) -> Self {
        self.with(Check::Falsy, false)
    }

    #[must_use]
    pub(super) fn clear(&self) -> Self {
        self.with(Check::Any(Onward::Either), false)
    }

    #[must_use]
    pub(super) fn clear_when(&self, outcome: bool) -> Self {
        self.with(Check::Any(Onward::when(outcome)), false)
    }

    #[must_use]
    pub(super) fn known(&self) -> Self {
        self.with(Check::Any(Onward::Either), true)
    }

    #[must_use]
    pub(super) fn unknown(&self) -> Self {
        Ask {
            test: Test::Unknown(self.test.absence()),
            judgement: self.judgement,
        }
    }

    #[must_use]
    pub(super) fn kept_unknown(&self) -> Self {
        Ask {
            test: Test::Unknown(Absence::Kept),
            judgement: self.judgement,
        }
    }

    #[must_use]
    pub(super) fn spoiled(&self) -> Self {
        Ask {
            test: Test::Spoiled(self.test.absence()),
            judgement: self.judgement,
        }
    }

    #[must_use]
    pub(super) fn judged(&self, judgement: Judgement) -> Self {
        Ask {
            test: self.test.clone(),
            judgement,
        }
    }
}

#[must_use]
pub(super) fn complement(operator: BinaryOp) -> Option<BinaryOp> {
    Some(match operator {
        BinaryOp::Equal => BinaryOp::NotEqual,
        BinaryOp::NotEqual => BinaryOp::Equal,
        BinaryOp::StrictEqual => BinaryOp::StrictNotEqual,
        BinaryOp::StrictNotEqual => BinaryOp::StrictEqual,
        BinaryOp::Less => BinaryOp::GreaterEqual,
        BinaryOp::GreaterEqual => BinaryOp::Less,
        BinaryOp::Greater => BinaryOp::LessEqual,
        BinaryOp::LessEqual => BinaryOp::Greater,
        BinaryOp::Is => BinaryOp::IsNot,
        BinaryOp::IsNot => BinaryOp::Is,
        BinaryOp::In => BinaryOp::NotIn,
        BinaryOp::NotIn => BinaryOp::In,
        BinaryOp::Add
        | BinaryOp::Subtract
        | BinaryOp::Multiply
        | BinaryOp::Divide
        | BinaryOp::Modulo
        | BinaryOp::Power
        | BinaryOp::Range
        | BinaryOp::RangeInclusive => return None,
    })
}

#[must_use]
pub(super) fn mirrored(operator: BinaryOp) -> Option<BinaryOp> {
    Some(match operator {
        BinaryOp::Equal | BinaryOp::NotEqual | BinaryOp::StrictEqual | BinaryOp::StrictNotEqual => {
            operator
        }
        BinaryOp::Is => BinaryOp::Equal,
        BinaryOp::IsNot => BinaryOp::NotEqual,
        BinaryOp::Less => BinaryOp::Greater,
        BinaryOp::Greater => BinaryOp::Less,
        BinaryOp::LessEqual => BinaryOp::GreaterEqual,
        BinaryOp::GreaterEqual => BinaryOp::LessEqual,
        BinaryOp::In
        | BinaryOp::NotIn
        | BinaryOp::Add
        | BinaryOp::Subtract
        | BinaryOp::Multiply
        | BinaryOp::Divide
        | BinaryOp::Modulo
        | BinaryOp::Power
        | BinaryOp::Range
        | BinaryOp::RangeInclusive => return None,
    })
}

use super::Query;
use super::arena::Id;
use super::form::Form;
use super::formula::{Formula, Shape};
use super::observe::Subject;
use super::onward::Onward;
use super::test::{Ask, Check, Test};
use crate::error::Result;
use crate::lang::ast::{Expr, LogicalOp, UnaryOp};
use crate::value::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcomes {
    Both,
    OnlyTrue,
    OnlyFalse,
    Neither,
}

impl Query<'_> {
    pub(super) fn pursue(&mut self, subject: Id<Subject>, ask: &Ask) -> Result<Id<Formula>> {
        let turned = self.turned(subject, ask)?;
        let ask = turned.as_ref().unwrap_or(ask);
        let asked = &self.subjects.get(subject)?.asked;
        if let Some((_, formula)) = asked.iter().find(|(known, _)| known.same(ask)) {
            return Ok(*formula);
        }
        let formula = self.deeper(|query| {
            let seen = query.observe(subject)?;
            if query.meets(&seen, ask)? {
                query.held(subject, ask, &seen)
            } else {
                query.expand(subject, ask)
            }
        })?;
        self.subjects
            .get_mut(subject)?
            .asked
            .push((ask.clone(), formula));
        Ok(formula)
    }

    pub(super) fn expand(&mut self, subject: Id<Subject>, ask: &Ask) -> Result<Id<Formula>> {
        let expression = self.subjects.get(subject)?.expression.clone();
        let is_divided = matches!(
            &*expression,
            Expr::Unary { .. } | Expr::Logical { .. } | Expr::Conditional { .. }
        );
        if !is_divided && self.observe(subject)?.kept.is_circular() {
            return Ok(self.never());
        }
        match Form::of(&expression) {
            Form::Constant => self.decided(subject, ask),
            Form::Reference => self.reference(subject, ask),
            Form::Operation => self.operation(subject, &expression, ask),
            Form::Whole => self.as_written(subject, ask),
            Form::Nothing => Ok(self.never()),
        }
    }

    fn operation(
        &mut self,
        subject: Id<Subject>,
        expression: &Expr,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        match expression {
            Expr::Unary { operator, operand } => match operator {
                UnaryOp::Not => self.negation(subject, operand, ask),
                UnaryOp::Positional => {
                    let operand = self.part(subject, 0, operand)?;
                    self.pursue(operand, ask)
                }
                UnaryOp::Negate | UnaryOp::Plus | UnaryOp::TypeOf => {
                    self.signed(subject, operand, ask)
                }
                UnaryOp::Word => self.named_word(subject, operand, ask),
            },
            Expr::Logical {
                operator,
                left,
                right,
            } => {
                let left = self.part(subject, 0, left)?;
                let right = self.part(subject, 1, right)?;
                match operator {
                    LogicalOp::Or => self.disjunction(left, right, ask),
                    LogicalOp::And => self.conjunction(left, right, ask),
                    LogicalOp::Coalesce => self.fallback(left, right, ask),
                }
            }
            Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                let condition = self.part(subject, 0, condition)?;
                let consequent = self.part(subject, 1, consequent)?;
                let alternate = self.part(subject, 2, alternate)?;
                self.conditional(condition, consequent, alternate, ask)
            }
            Expr::Binary {
                operator,
                left,
                right,
            } => self.comparison(subject, *operator, left, right, ask),
            Expr::Quantified {
                quantifier,
                binder,
                collection,
                condition,
            } => self.quantified(subject, *quantifier, (binder, collection, condition), ask),
            _ => self.as_written(subject, ask),
        }
    }

    fn named_word(
        &mut self,
        subject: Id<Subject>,
        operand: &Expr,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        let Expr::Identifier(word) = operand else {
            return self.as_written(subject, ask);
        };
        if self.unbound_word(subject, word)?.is_some() {
            return self.decided(subject, ask);
        }
        let operand = self.part(subject, 0, operand)?;
        self.pursue(operand, ask)
    }

    pub(super) fn decided(&mut self, subject: Id<Subject>, ask: &Ask) -> Result<Id<Formula>> {
        Ok(if self.holds_now(subject, ask)? {
            self.always()
        } else {
            self.never()
        })
    }

    pub(super) fn joint(
        &mut self,
        first: (Id<Subject>, &Ask),
        second: (Id<Subject>, &Ask),
    ) -> Result<Id<Formula>> {
        let left = self.pursue(first.0, first.1)?;
        if self.is_never(left)? {
            return Ok(left);
        }
        let right = self.pursue(second.0, second.1)?;
        self.both(left, right)
    }

    fn disjunction(
        &mut self,
        left: Id<Subject>,
        right: Id<Subject>,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        let falsy = ask.falsy();
        match &ask.test {
            Test::Unknown(_) | Test::Spoiled(_) => {
                let spoiled = self.spoiled(left, ask)?;
                let second = self.joint((left, &falsy), (right, ask))?;
                self.either(spoiled, second)
            }
            Test::Ask { check, .. } => match check {
                Check::Truthy | Check::Any(_) => {
                    let truthy = self.pursue(left, &ask.truthy())?;
                    let cleared = self.pursue(left, &ask.clear_when(false))?;
                    self.chain_of_two(cleared, truthy, right, ask)
                }
                Check::Falsy => self.joint((left, &falsy), (right, ask)),
                Check::Compare(_) => {
                    let first = self.joint((left, &ask.truthy()), (left, ask))?;
                    let second = self.joint((left, &falsy), (right, ask))?;
                    self.either(first, second)
                }
            },
        }
    }

    fn conjunction(
        &mut self,
        left: Id<Subject>,
        right: Id<Subject>,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        let truthy = ask.truthy();
        match &ask.test {
            Test::Unknown(_) | Test::Spoiled(_) => {
                let first = self.pursue(left, ask)?;
                let second = self.joint((left, &truthy), (right, ask))?;
                self.either(first, second)
            }
            Test::Ask { check, known } => match check {
                Check::Truthy => self.joint((left, &truthy), (right, ask)),
                Check::Falsy | Check::Any(_) => {
                    let falsy = self.pursue(left, &ask.with(Check::Falsy, *known))?;
                    let passing = ask.with(Check::Any(Onward::when(true)), *known);
                    let cleared = self.pursue(left, &passing)?;
                    self.chain_of_two(cleared, falsy, right, ask)
                }
                Check::Compare(_) => {
                    let first = self.joint((left, &ask.falsy()), (left, ask))?;
                    let second = self.joint((left, &truthy), (right, ask))?;
                    self.either(first, second)
                }
            },
        }
    }

    fn chain_of_two(
        &mut self,
        cleared: Id<Formula>,
        decisive: Id<Formula>,
        right: Id<Subject>,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        if self.is_never(cleared)? {
            return Ok(decisive);
        }
        let second = self.pursue(right, ask)?;
        let end = self.never();
        Ok(self.formula(Shape::Chain(vec![(cleared, decisive), (end, second)])))
    }

    fn fallback(
        &mut self,
        left: Id<Subject>,
        right: Id<Subject>,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        let settled = ask.judged(ask.judgement.settled());
        let otherwise = self.joint((left, &settled.unknown()), (right, ask))?;
        match &ask.test {
            Test::Unknown(_) | Test::Spoiled(_) => Ok(otherwise),
            Test::Ask { check, .. } => {
                let first = self.pursue(left, &settled.with(check.clone(), true))?;
                self.either(first, otherwise)
            }
        }
    }

    fn conditional(
        &mut self,
        condition: Id<Subject>,
        consequent: Id<Subject>,
        alternate: Id<Subject>,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        let first = self.joint((condition, &ask.truthy()), (consequent, ask))?;
        let second = self.joint((condition, &ask.falsy()), (alternate, ask))?;
        let chosen = self.either(first, second)?;
        match &ask.test {
            Test::Unknown(_) | Test::Spoiled(_) => {
                let spoiled = self.spoiled(condition, ask)?;
                self.either(spoiled, chosen)
            }
            Test::Ask { .. } => Ok(chosen),
        }
    }

    pub(super) fn spoiled(&mut self, subject: Id<Subject>, ask: &Ask) -> Result<Id<Formula>> {
        if ask.judgement.is_strict() {
            self.pursue(subject, &ask.spoiled())
        } else {
            Ok(self.never())
        }
    }

    fn negation(&mut self, subject: Id<Subject>, operand: &Expr, ask: &Ask) -> Result<Id<Formula>> {
        let operand = self.part(subject, 0, operand)?;
        match &ask.test {
            Test::Unknown(_) | Test::Spoiled(_) => self.spoiled(operand, ask),
            Test::Ask { check, .. } => match self.outcomes(check)? {
                Outcomes::Both => {
                    let onward = match self.heading(check)? {
                        Outcomes::Both => check.within(subject),
                        Outcomes::OnlyTrue => Onward::when(false),
                        Outcomes::OnlyFalse => Onward::when(true),
                        Outcomes::Neither => return Ok(self.never()),
                    };
                    self.pursue(operand, &ask.with(Check::Any(onward), false))
                }
                Outcomes::OnlyTrue => self.pursue(operand, &ask.falsy()),
                Outcomes::OnlyFalse => self.pursue(operand, &ask.truthy()),
                Outcomes::Neither => Ok(self.never()),
            },
        }
    }

    fn signed(&mut self, subject: Id<Subject>, operand: &Expr, ask: &Ask) -> Result<Id<Formula>> {
        let operand = self.part(subject, 0, operand)?;
        match &ask.test {
            Test::Ask {
                check: Check::Any(_),
                ..
            } => {
                let readable = self.part_of(subject, operand, ask)?;
                self.pursue(operand, &readable)
            }
            Test::Unknown(_) | Test::Spoiled(_) => self.spoiled(operand, ask),
            Test::Ask { .. } => self.as_written(subject, ask),
        }
    }

    pub(super) fn outcomes(&mut self, check: &Check) -> Result<Outcomes> {
        let when_true = self.passes(check, &Value::Bool(true))?;
        let when_false = self.passes(check, &Value::Bool(false))?;
        Ok(match (when_true, when_false) {
            (true, true) => Outcomes::Both,
            (true, false) => Outcomes::OnlyTrue,
            (false, true) => Outcomes::OnlyFalse,
            (false, false) => Outcomes::Neither,
        })
    }
}

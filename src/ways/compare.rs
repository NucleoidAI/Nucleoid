use std::sync::Arc;

use super::Query;
use super::arena::Id;
use super::form::Form;
use super::formula::Formula;
use super::observe::Subject;
use super::table::Outcomes;
use super::test::{Ask, Check, Comparison, Constant, Test, complement, mirrored};
use crate::error::Result;
use crate::lang::ast::{BinaryOp, Expr, UnaryOp, literal};
use crate::value::Value;

const LEFT: usize = 0;
const RIGHT: usize = 1;
const REVERSED: usize = 2;
const ABSENT: usize = 3;

impl Query<'_> {
    pub(super) fn comparison(
        &mut self,
        whole: Id<Subject>,
        operator: BinaryOp,
        left: &Expr,
        right: &Expr,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        let first = self.part(whole, LEFT, left)?;
        let second = self.part(whole, RIGHT, right)?;
        let Some(reverse) = complement(operator) else {
            return self.calculation(whole, (first, second), ask);
        };
        let is_membership = matches!(operator, BinaryOp::In | BinaryOp::NotIn);
        if !is_membership || !self.compares_contents(whole)? {
            let reads_word = matches!(operator, BinaryOp::Is | BinaryOp::IsNot);
            if let Some(constant) = self.constant(second, reads_word)? {
                let comparison = Comparison::new(operator, constant);
                return self.with_constant(whole, first, comparison, ask);
            }
            if let Some(operator) = mirrored(operator) {
                if let Some(constant) = self.constant(first, false)? {
                    let comparison = Comparison::new(operator, constant);
                    return self.with_constant(whole, second, comparison, ask);
                }
            }
        }
        let reversed = Expr::Binary {
            operator: reverse,
            left: Box::new(left.clone()),
            right: Box::new(right.clone()),
        };
        let reversed = self.part(whole, REVERSED, &reversed)?;
        if is_membership {
            return self.membership(whole, reversed, (first, second), ask);
        }
        self.of_two(whole, reversed, (first, second), ask)
    }

    fn compares_contents(&mut self, whole: Id<Subject>) -> Result<bool> {
        if !self.contents.has_untracked {
            return Ok(false);
        }
        let subject = self.subjects.get(whole)?;
        let (expression, env) = (subject.expression.clone(), subject.env);
        Ok(self.footprint_of(&expression, env)?.whole.has_untracked)
    }

    fn membership(
        &mut self,
        whole: Id<Subject>,
        reversed: Id<Subject>,
        (item, collection): (Id<Subject>, Id<Subject>),
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        let formula = self.of_two(whole, reversed, (item, collection), ask)?;
        let Test::Ask { check, known } = &ask.test else {
            return Ok(formula);
        };
        if !*known && self.passes(check, &Value::Undefined)? {
            return Ok(formula);
        }
        match self.outcomes(check)? {
            Outcomes::Both => {
                let readable = self.pursue(collection, &ask.known())?;
                self.both(readable, formula)
            }
            Outcomes::OnlyFalse => self.as_written(reversed, &ask.truthy()),
            Outcomes::OnlyTrue | Outcomes::Neither => Ok(formula),
        }
    }

    fn calculation(
        &mut self,
        whole: Id<Subject>,
        (first, second): (Id<Subject>, Id<Subject>),
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        match &ask.test {
            Test::Ask {
                check: Check::Any(_),
                ..
            } => {
                let left = self.part_of(whole, first, ask)?;
                let right = self.part_of(whole, second, ask)?;
                self.joint((first, &left), (second, &right))
            }
            Test::Unknown(_) | Test::Spoiled(_) => self.first_unknown((first, second), ask),
            Test::Ask { .. } => self.as_written(whole, ask),
        }
    }

    fn first_unknown(
        &mut self,
        (first, second): (Id<Subject>, Id<Subject>),
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        if !ask.judgement.is_strict() {
            return Ok(self.never());
        }
        let spoiled = self.spoiled(first, ask)?;
        let later = self.joint((first, &ask.clear()), (second, &ask.spoiled()))?;
        self.either(spoiled, later)
    }

    fn of_two(
        &mut self,
        whole: Id<Subject>,
        reversed: Id<Subject>,
        (first, second): (Id<Subject>, Id<Subject>),
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        match &ask.test {
            Test::Unknown(_) | Test::Spoiled(_) => self.first_unknown((first, second), ask),
            Test::Ask { check, .. } => match self.outcomes(check)? {
                Outcomes::Both => {
                    let onward = match self.heading(check)? {
                        Outcomes::Both => check.within(whole),
                        Outcomes::OnlyTrue => Check::Truthy.within(whole),
                        Outcomes::OnlyFalse => {
                            let (denied, outcome) = self.failing(whole, reversed, ask)?;
                            outcome.within(denied)
                        }
                        Outcomes::Neither => return Ok(self.never()),
                    };
                    let readable = ask.with(Check::Any(onward), false);
                    self.joint((first, &readable), (second, &readable))
                }
                Outcomes::OnlyTrue => self.as_written(whole, &ask.truthy()),
                Outcomes::OnlyFalse => {
                    let (denied, outcome) = self.failing(whole, reversed, ask)?;
                    self.as_written(denied, &ask.with(outcome, false))
                }
                Outcomes::Neither => Ok(self.never()),
            },
        }
    }

    fn failing(
        &mut self,
        whole: Id<Subject>,
        reversed: Id<Subject>,
        ask: &Ask,
    ) -> Result<(Id<Subject>, Check)> {
        let is_refuted =
            self.holds_now(whole, &ask.falsy())? && !self.holds_now(reversed, &ask.truthy())?;
        Ok(if is_refuted {
            (whole, Check::Falsy)
        } else {
            (reversed, Check::Truthy)
        })
    }

    pub(super) fn holds_now(&mut self, subject: Id<Subject>, ask: &Ask) -> Result<bool> {
        let seen = self.observe(subject)?;
        self.meets(&seen, ask)
    }

    fn with_constant(
        &mut self,
        whole: Id<Subject>,
        operand: Id<Subject>,
        comparison: Comparison,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        let is_membership = matches!(comparison.operator, BinaryOp::In | BinaryOp::NotIn);
        if is_membership && comparison.tells_absence() {
            return self.as_written(whole, ask);
        }
        match &ask.test {
            Test::Unknown(_) | Test::Spoiled(_) => self.spoiled(operand, ask),
            Test::Ask { check, .. } => match self.outcomes(check)? {
                Outcomes::Both => {
                    let onward = match self.heading(check)? {
                        Outcomes::Both => check.within(whole),
                        Outcomes::OnlyTrue => comparison.onward(),
                        Outcomes::OnlyFalse => {
                            let opposite = self.opposite(whole, operand, comparison, ask)?;
                            opposite.onward()
                        }
                        Outcomes::Neither => return Ok(self.never()),
                    };
                    self.pursue(operand, &ask.with(Check::Any(onward), false))
                }
                Outcomes::OnlyTrue => self.comparison_holds(whole, operand, comparison, ask),
                Outcomes::OnlyFalse => self.comparison_fails(whole, operand, comparison, ask),
                Outcomes::Neither => Ok(self.never()),
            },
        }
    }

    fn opposite(
        &mut self,
        whole: Id<Subject>,
        operand: Id<Subject>,
        comparison: Comparison,
        ask: &Ask,
    ) -> Result<Comparison> {
        let refuted = Comparison {
            is_refuted: true,
            ..comparison
        };
        let Some(operator) = complement(refuted.operator) else {
            return Ok(refuted);
        };
        let reversed = Comparison::new(operator, refuted.constant.clone());
        let passes = ask.with(Check::Compare(reversed.clone()), false);
        let is_refuted =
            self.holds_now(whole, &ask.falsy())? && !self.holds_now(operand, &passes)?;
        Ok(if is_refuted { refuted } else { reversed })
    }

    fn comparison_holds(
        &mut self,
        whole: Id<Subject>,
        operand: Id<Subject>,
        comparison: Comparison,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        if comparison.tells_absence() {
            match comparison.operator {
                BinaryOp::Equal | BinaryOp::Is => {
                    return self.is_absent(whole, operand, &ask.truthy(), ask);
                }
                BinaryOp::NotEqual | BinaryOp::IsNot => {
                    return self.pursue(operand, &ask.known());
                }
                BinaryOp::StrictEqual | BinaryOp::StrictNotEqual => {
                    return self.as_written(whole, &ask.truthy());
                }
                _ => {}
            }
        }
        self.pursue(operand, &ask.with(Check::Compare(comparison), false))
    }

    fn comparison_fails(
        &mut self,
        whole: Id<Subject>,
        operand: Id<Subject>,
        comparison: Comparison,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        let falsy = ask.falsy();
        if comparison.tells_absence() {
            match comparison.operator {
                BinaryOp::Equal | BinaryOp::Is => {
                    return self.pursue(operand, &ask.known());
                }
                BinaryOp::NotEqual | BinaryOp::IsNot => {
                    return self.is_absent(whole, operand, &falsy, ask);
                }
                BinaryOp::StrictEqual | BinaryOp::StrictNotEqual => {
                    return self.as_written(whole, &falsy);
                }
                _ => {}
            }
        }
        let opposite = self.opposite(whole, operand, comparison, ask)?;
        self.pursue(operand, &ask.with(Check::Compare(opposite), false))
    }

    fn is_absent(
        &mut self,
        whole: Id<Subject>,
        operand: Id<Subject>,
        wanted: &Ask,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        if !ask.judgement.is_strict() {
            return self.pursue(operand, &ask.unknown());
        }
        if self.is_computed(operand)? {
            let absence = Expr::Binary {
                operator: BinaryOp::Equal,
                left: Box::new((*self.subjects.get(operand)?.expression).clone()),
                right: Box::new(Expr::Null),
            };
            let absence = self.part(whole, ABSENT, &absence)?;
            return self.as_written(absence, &ask.truthy());
        }
        if self.holds_now(whole, wanted)? {
            return self.as_written(whole, wanted);
        }
        Ok(self.never())
    }

    pub(super) fn constant(
        &mut self,
        subject: Id<Subject>,
        reads_word: bool,
    ) -> Result<Option<Constant>> {
        let expression = self.subjects.get(subject)?.expression.clone();
        let is_literal = is_literal(&expression);
        let word = match &*expression {
            Expr::Identifier(word) if reads_word => self.unbound_word(subject, word)?,
            Expr::Unary {
                operator: UnaryOp::Word,
                operand,
            } => match &**operand {
                Expr::Identifier(word) => self.unbound_word(subject, word)?,
                _ => None,
            },
            _ => None,
        };
        if let Some(value) = word {
            let expression = if reads_word {
                expression
            } else {
                Arc::new(literal::constant(&value))
            };
            return Ok(Some(Constant { expression, value }));
        }
        if !is_literal && Form::of(&expression) != Form::Reference {
            return self.constant_list(subject, &expression);
        }
        let seen = self.observe(subject)?;
        if !is_literal && (seen.shaped || !self.movable(&seen.reads).is_empty()) {
            return Ok(None);
        }
        let Some(value) = seen.value().filter(|value| is_constant(value)).cloned() else {
            return Ok(None);
        };
        let expression = if is_literal || self.is_global(subject, &expression)? {
            expression
        } else {
            Arc::new(literal::constant(&value))
        };
        Ok(Some(Constant { expression, value }))
    }

    fn constant_list(
        &mut self,
        subject: Id<Subject>,
        expression: &Expr,
    ) -> Result<Option<Constant>> {
        let Expr::List(items) = expression else {
            return Ok(None);
        };
        let mut expressions = Vec::with_capacity(items.len());
        let mut values = Vec::with_capacity(items.len());
        for (ordinal, item) in items.iter().enumerate() {
            let item = self.part(subject, ordinal, item)?;
            let Some(constant) = self.deeper(|query| query.constant(item, false))? else {
                return Ok(None);
            };
            expressions.push((*constant.expression).clone());
            values.push(constant.value);
        }
        Ok(Some(Constant {
            expression: Arc::new(Expr::List(expressions)),
            value: Value::List(values),
        }))
    }

    pub(super) fn unbound_word(
        &mut self,
        subject: Id<Subject>,
        word: &str,
    ) -> Result<Option<Value>> {
        let env = self.subjects.get(subject)?.env;
        let read = self.observing(env, |runtime, scope| Ok(runtime.bound_word(word, scope)))?;
        let is_bound = read.outcome?.is_some();
        Ok((!is_bound).then(|| Value::String(word.to_owned())))
    }

    fn is_global(&self, subject: Id<Subject>, expression: &Expr) -> Result<bool> {
        let scope = &self.envs.get(self.subjects.get(subject)?.env)?.scope;
        let mut root = expression;
        while let Expr::Member { object, .. } = root {
            root = object;
        }
        Ok(matches!(root, Expr::Identifier(name) if !scope.has(name)))
    }
}

fn is_constant(value: &Value) -> bool {
    !matches!(value, Value::Undefined | Value::Class(_))
}

#[must_use]
pub(super) fn is_literal(expression: &Expr) -> bool {
    match expression {
        Expr::Unary {
            operator: UnaryOp::Negate | UnaryOp::Plus,
            operand,
        } => matches!(&**operand, Expr::Number(_)),
        Expr::Unary {
            operator: UnaryOp::Positional,
            operand,
        } => is_literal(operand),
        other => Form::of(other) == Form::Constant,
    }
}

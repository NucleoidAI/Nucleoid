use std::sync::Arc;

use super::Query;
use super::arena::Id;
use super::form::Form;
use super::observe::{Seen, Subject};
use super::table::Outcomes;
use super::test::{Ask, Check, Test};
use crate::error::Result;
use crate::lang::ast::Expr;

#[derive(Debug, Clone)]
pub(super) enum Onward {
    Either,
    When(Arc<Check>),
    Where(Id<Subject>, Arc<Check>),
}

impl Onward {
    #[must_use]
    pub(super) fn when(outcome: bool) -> Self {
        let check = if outcome { Check::Truthy } else { Check::Falsy };
        Onward::When(Arc::new(check))
    }

    #[must_use]
    pub(super) fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Onward::Either, Onward::Either) => true,
            (Onward::When(check), Onward::When(other)) => check.same(other),
            (Onward::Where(whole, check), Onward::Where(around, other)) => {
                whole == around && check.same(other)
            }
            (Onward::Either | Onward::When(_) | Onward::Where(..), _) => false,
        }
    }
}

impl Query<'_> {
    pub(super) fn heading(&mut self, check: &Check) -> Result<Outcomes> {
        match check {
            Check::Any(Onward::When(wanted)) => self.outcomes(wanted),
            Check::Any(Onward::Either | Onward::Where(..))
            | Check::Truthy
            | Check::Falsy
            | Check::Compare(_) => Ok(Outcomes::Both),
        }
    }

    pub(super) fn turned(&mut self, subject: Id<Subject>, ask: &Ask) -> Result<Option<Ask>> {
        let Test::Ask {
            check: check @ Check::Any(Onward::When(_) | Onward::Where(..)),
            known,
        } = &ask.test
        else {
            return Ok(None);
        };
        let form = Form::of(&self.subjects.get(subject)?.expression);
        if form == Form::Operation || form == Form::Whole && self.is_computed(subject)? {
            return Ok(None);
        }
        let onward = match self.heading(check)? {
            Outcomes::OnlyTrue if form == Form::Reference => Onward::when(true),
            Outcomes::OnlyFalse if form == Form::Reference => Onward::when(false),
            _ => Onward::Either,
        };
        Ok(Some(ask.with(Check::Any(onward), *known)))
    }

    pub(super) fn part_of(
        &mut self,
        whole: Id<Subject>,
        part: Id<Subject>,
        ask: &Ask,
    ) -> Result<Ask> {
        let Test::Ask { check, known } = &ask.test else {
            return Ok(ask.clone());
        };
        Ok(match check.within(whole) {
            onward @ Onward::Where(..) if self.hands_on_null(part)? => {
                ask.with(Check::Any(onward), false)
            }
            _ => ask.with(Check::Any(Onward::Either), *known),
        })
    }

    fn hands_on_null(&mut self, id: Id<Subject>) -> Result<bool> {
        let subject = self.subjects.get(id)?;
        let (expression, env) = (subject.expression.clone(), subject.env);
        let mut pending = vec![&*expression];
        while let Some(part) = pending.pop() {
            match part {
                Expr::Unary { operand, .. } => pending.push(operand),
                Expr::Logical { right, .. } => pending.push(right),
                Expr::Binary { left, right, .. } => pending.extend([&**left, &**right]),
                Expr::Conditional {
                    consequent,
                    alternate,
                    ..
                } => pending.extend([&**consequent, &**alternate]),
                Expr::Null => {}
                _ if self.may_compute_null(part, env)? => return Ok(true),
                _ => {}
            }
        }
        Ok(false)
    }

    pub(super) fn outcome_of(
        &mut self,
        subject: Id<Subject>,
        ask: &Ask,
    ) -> Result<Option<(Id<Subject>, Arc<Check>)>> {
        let Test::Ask {
            check: Check::Any(onward),
            known: false,
        } = &ask.test
        else {
            return Ok(None);
        };
        let outcome = match onward {
            Onward::Either => return Ok(None),
            Onward::When(check) => (subject, check.clone()),
            Onward::Where(whole, check) => (*whole, check.clone()),
        };
        Ok(self.is_computed(subject)?.then_some(outcome))
    }

    pub(super) fn goes_on(&mut self, seen: &Seen, ask: &Ask) -> Result<bool> {
        let Test::Ask {
            check: Check::Any(onward),
            ..
        } = &ask.test
        else {
            return Ok(true);
        };
        match onward {
            Onward::Either => Ok(true),
            Onward::When(check) => self.passes_now(seen, check),
            Onward::Where(whole, check) => {
                let around = self.observe(*whole)?;
                self.passes_now(&around, check)
            }
        }
    }

    fn passes_now(&mut self, seen: &Seen, check: &Check) -> Result<bool> {
        match seen.value() {
            Some(value) => self.passes(check, value),
            None => Ok(false),
        }
    }
}

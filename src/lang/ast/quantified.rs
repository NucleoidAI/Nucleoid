use std::iter;

use crate::error::{Error, Result};
use crate::lang::ast::object::{Kept, holds_object};
use crate::lang::ast::operator::binary;
use crate::lang::ast::{Counting, Expr, Quantifier};
use crate::number;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

#[derive(Debug)]
pub struct Quantified<'a> {
    pub node: &'a Expr,
}

impl<'a> Quantified<'a> {
    #[must_use]
    pub fn new(node: &'a Expr) -> Self {
        Quantified { node }
    }

    pub fn resolve(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Value> {
        match self.node {
            Expr::Quantified {
                quantifier,
                binder,
                collection,
                condition,
            } => runtime.evaluate_quantified(*quantifier, binder, collection, condition, scope),
            Expr::Counted {
                counting,
                count,
                binder,
                collection,
                condition,
            } => {
                let count = runtime.evaluate(count, scope)?;
                runtime.evaluate_counted(*counting, &count, binder, collection, condition, scope)
            }
            Expr::Plural { groups, condition } => runtime.evaluate_plural(groups, condition, scope),
            Expr::Consecutive { .. } => runtime.evaluate_consecutive(self.node, scope),
            Expr::Elements { element, clauses } => {
                runtime.evaluate_elements(element, clauses, scope)
            }
            _ => Err(Error::not_a_quantifier(self.node)),
        }
    }
}

impl Runtime {
    pub(crate) fn members(
        &mut self,
        collection: &Expr,
        scope: &mut Scope,
    ) -> Result<Option<Vec<Value>>> {
        let members = match self.evaluate(collection, scope)? {
            Value::List(items) => Some(items),
            Value::Class(name) => self.population(&name),
            Value::Null | Value::Undefined => return Ok(None),
            _ => None,
        };
        members
            .map(Some)
            .ok_or_else(|| Error::not_a_collection(collection.describe()))
    }

    pub(crate) fn evaluate_quantified(
        &mut self,
        quantifier: Quantifier,
        binder: &str,
        collection: &Expr,
        condition: &Expr,
        scope: &mut Scope,
    ) -> Result<Value> {
        let Some(members) = self.members(collection, scope)? else {
            return Ok(Value::Undefined);
        };

        let (decisive, decided) = match quantifier {
            Quantifier::All => (false, false),
            Quantifier::Any => (true, true),
            Quantifier::None => (true, false),
            Quantifier::The => return self.described_member(binder, members, condition, scope),
            Quantifier::Most => return self.majority(binder, members, condition, scope),
            Quantifier::Distinct => return self.all_distinct(binder, members, condition, scope),
            Quantifier::Equal => return self.all_equal(binder, members, condition, scope),
            Quantifier::First => return self.found_member(binder, members, condition, scope),
            Quantifier::Last => {
                return self.found_member(binder, members.into_iter().rev(), condition, scope);
            }
            Quantifier::Count => {
                let holding = self.holding(binder, members, condition, scope)?;
                return Ok(Value::Number(number::from_usize(holding)));
            }
            Quantifier::One => {
                let holding = self.holding(binder, members, condition, scope)?;
                return Ok(Value::Bool(holding == UNIQUE));
            }
        };

        for member in members {
            if self.member_holds(binder, member, condition, scope)? == decisive {
                return Ok(Value::Bool(decided));
            }
        }

        Ok(Value::Bool(!decided))
    }

    fn described_member(
        &mut self,
        binder: &str,
        members: Vec<Value>,
        condition: &Expr,
        scope: &mut Scope,
    ) -> Result<Value> {
        let mut members = members.into_iter();
        let described = self.found_member(binder, members.by_ref(), condition, scope)?;
        for member in members {
            if self.member_holds(binder, member, condition, scope)? {
                return Ok(Value::Null);
            }
        }
        Ok(described)
    }

    fn found_member(
        &mut self,
        binder: &str,
        members: impl IntoIterator<Item = Value>,
        condition: &Expr,
        scope: &mut Scope,
    ) -> Result<Value> {
        for member in members {
            if self.member_holds(binder, member.clone(), condition, scope)? {
                return Ok(member);
            }
        }
        Ok(Value::Null)
    }

    fn majority(
        &mut self,
        binder: &str,
        members: Vec<Value>,
        condition: &Expr,
        scope: &mut Scope,
    ) -> Result<Value> {
        let total = members.len();
        let holding = self.holding(binder, members, condition, scope)?;
        Ok(Value::Bool(holding > total - holding))
    }

    fn all_distinct(
        &mut self,
        binder: &str,
        members: Vec<Value>,
        key: &Expr,
        scope: &mut Scope,
    ) -> Result<Value> {
        if members.len() < 2 {
            return Ok(Value::Bool(true));
        }
        let mut kept = Kept::default();
        let mut holders = Vec::new();
        for member in members {
            let value = self.member_key(binder, member, key, scope)?;
            if holds_object(&value) {
                holders.push(value.clone());
            }
            if !self.keep_distinct(&mut kept, value) {
                return Ok(Value::Bool(false));
            }
        }
        Ok(Value::Bool(self.distinct_as_they_stand(holders)))
    }

    fn all_equal(
        &mut self,
        binder: &str,
        members: Vec<Value>,
        key: &Expr,
        scope: &mut Scope,
    ) -> Result<Value> {
        let mut members = members.into_iter();
        let (Some(first), Some(second)) = (members.next(), members.next()) else {
            return Ok(Value::Bool(true));
        };
        let first = self.member_key(binder, first, key, scope)?;
        let mut holders = Vec::new();
        for member in iter::once(second).chain(members) {
            let value = self.member_key(binder, member, key, scope)?;
            if !self.deep_equal(&first, &value) {
                return Ok(Value::Bool(false));
            }
            if holds_object(&value) {
                holders.push(value);
            }
        }
        Ok(Value::Bool(self.equal_as_they_stand(&first, &holders)))
    }

    fn distinct_as_they_stand(&self, keys: Vec<Value>) -> bool {
        let mut kept = Kept::default();
        for key in keys {
            if !self.keep_distinct(&mut kept, key) {
                return false;
            }
        }
        true
    }

    fn equal_as_they_stand(&self, first: &Value, keys: &[Value]) -> bool {
        keys.iter().all(|key| self.deep_equal(first, key))
    }

    fn holding(
        &mut self,
        binder: &str,
        members: Vec<Value>,
        condition: &Expr,
        scope: &mut Scope,
    ) -> Result<usize> {
        let mut holding = 0_usize;
        for member in members {
            if self.member_holds(binder, member, condition, scope)? {
                holding += 1;
            }
        }
        Ok(holding)
    }

    fn member_holds(
        &mut self,
        binder: &str,
        member: Value,
        condition: &Expr,
        scope: &mut Scope,
    ) -> Result<bool> {
        Ok(self.member_key(binder, member, condition, scope)?.truthy())
    }

    fn member_key(
        &mut self,
        binder: &str,
        member: Value,
        expression: &Expr,
        scope: &mut Scope,
    ) -> Result<Value> {
        self.bind_member(binder, member, scope)?;
        let value = self.evaluate(expression, scope);
        scope.pop();
        value
    }

    pub(crate) fn bind_member(
        &mut self,
        binder: &str,
        member: Value,
        scope: &mut Scope,
    ) -> Result<()> {
        self.spend_step()?;
        scope.push();
        scope.declare(binder, member);
        Ok(())
    }

    fn evaluate_counted(
        &mut self,
        counting: Counting,
        count: &Value,
        binder: &str,
        collection: &Expr,
        condition: &Expr,
        scope: &mut Scope,
    ) -> Result<Value> {
        let share = percentage(counting, count)?;
        let Some(members) = self.members(collection, scope)? else {
            return Ok(Value::Undefined);
        };

        let total = number::from_usize(members.len());
        let holding = number::from_usize(self.holding(binder, members, condition, scope)?);
        match share {
            Some(share) => binary(
                counting.comparison(),
                &Value::Number(holding * HUNDRED),
                &Value::Number(share * total),
            ),
            None => binary(counting.comparison(), &Value::Number(holding), count),
        }
    }
}

const UNIQUE: usize = 1;

const HUNDRED: f64 = 100.0;

const PERCENTAGE: &str = "percentage expects a number from 0 to 100";

fn percentage(counting: Counting, count: &Value) -> Result<Option<f64>> {
    if !counting.is_percentage() {
        return Ok(None);
    }
    match count {
        Value::Number(share) if (0.0..=HUNDRED).contains(share) => Ok(Some(*share)),
        _ => Err(Error::type_error(PERCENTAGE)),
    }
}

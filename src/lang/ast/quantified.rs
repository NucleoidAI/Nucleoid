use crate::error::{Error, Result};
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
            _ => Err(Error::type_error(format!(
                "{} is not a quantifier",
                self.node
            ))),
        }
    }
}

impl Runtime {
    fn members(&mut self, collection: &Expr, scope: &mut Scope) -> Result<Option<Vec<Value>>> {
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
        let mut described = Value::Null;
        for member in members.by_ref() {
            if self.member_holds(binder, member.clone(), condition, scope)? {
                described = member;
                break;
            }
        }
        for member in members {
            if self.member_holds(binder, member, condition, scope)? {
                return Ok(Value::Null);
            }
        }
        Ok(described)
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
        self.spend_step()?;
        scope.push();
        scope.declare(binder, member);
        let holds = self.evaluate(condition, scope);
        scope.pop();
        Ok(holds?.truthy())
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
        let Some(members) = self.members(collection, scope)? else {
            return Ok(Value::Undefined);
        };

        let holding = self.holding(binder, members, condition, scope)?;
        binary(
            counting.comparison(),
            &Value::Number(number::from_usize(holding)),
            count,
        )
    }
}

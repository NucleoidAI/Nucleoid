use indexmap::IndexMap;

use super::Expr;
use crate::error::{Error, Result};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

pub(crate) const THOSE: &str = "those";

const UNBOUND: &str = "A plural description binds at least one name";

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub struct BinderGroup {
    pub binder: String,
    pub collection: Expr,
}

impl BinderGroup {
    #[must_use]
    pub(crate) fn new(binder: String, collection: Expr) -> Self {
        BinderGroup { binder, collection }
    }
}

impl Runtime {
    pub(crate) fn evaluate_plural(
        &mut self,
        groups: &[BinderGroup],
        condition: &Expr,
        scope: &mut Scope,
    ) -> Result<Value> {
        let Some(first) = groups.first() else {
            return Err(Error::type_error(UNBOUND));
        };
        let Some(members) = self.members(&first.collection, scope)? else {
            return Ok(Value::Undefined);
        };
        let depth = scope.depth();
        let mut tuple = Vec::with_capacity(groups.len());
        let listed = self.list_tuples(groups, members, condition, &mut tuple, scope);
        for _ in &tuple {
            scope.pop();
        }
        debug_assert_eq!(scope.depth(), depth);
        listed.map(Value::List)
    }

    fn list_tuples(
        &mut self,
        groups: &[BinderGroup],
        members: Vec<Value>,
        condition: &Expr,
        tuple: &mut Vec<Value>,
        scope: &mut Scope,
    ) -> Result<Vec<Value>> {
        let mut listed = Vec::new();
        let mut levels = vec![members.into_iter()];
        while let Some(level) = levels.len().checked_sub(1) {
            debug_assert!(tuple.len() <= levels.len() && levels.len() <= groups.len());
            if tuple.len() > level {
                tuple.pop();
                scope.pop();
            }
            let next = levels.last_mut().and_then(Iterator::next);
            let (Some(group), Some(member)) = (groups.get(level), next) else {
                levels.pop();
                continue;
            };
            self.spend_step()?;
            scope.push();
            scope.declare(group.binder.as_str(), member.clone());
            tuple.push(member);
            match groups.get(level + 1) {
                Some(later) => {
                    if let Some(found) = self.members(&later.collection, scope)? {
                        levels.push(found.into_iter());
                    }
                }
                None if self.evaluate(condition, scope)?.truthy() => {
                    listed.push(self.described(groups, tuple));
                }
                None => {}
            }
        }
        Ok(listed)
    }

    fn described(&mut self, groups: &[BinderGroup], tuple: &[Value]) -> Value {
        if let ([_], [member]) = (groups, tuple) {
            return member.clone();
        }
        let mut record = IndexMap::with_capacity(tuple.len());
        for (group, member) in groups.iter().zip(tuple) {
            record.insert(group.binder.clone(), member.clone());
        }
        self.create_anonymous(record)
    }
}

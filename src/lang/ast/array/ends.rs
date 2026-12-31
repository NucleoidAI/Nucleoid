use super::index::found;
use super::place::ListSlot;
use crate::error::Result;
use crate::history::HistoryKey;
use crate::lang::ast::Expr;
use crate::number;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::splice::Splice;
use crate::stack::Fact;
use crate::value::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    Push,
    Pop,
    Shift,
}

impl End {
    fn splice(self, items: &[Value], values: Vec<Value>) -> (Splice<Value>, Value) {
        match self {
            End::Push => {
                let length = number::from_usize(items.len() + values.len());
                (Splice::append(items.len(), values), Value::Number(length))
            }
            End::Pop => (Splice::remove_last(items.len()), found(items.last())),
            End::Shift => (Splice::remove_first(items.len()), found(items.first())),
        }
    }
}

#[derive(Debug)]
struct Change {
    end: End,
    values: Vec<Value>,
    before: Option<Value>,
}

impl Change {
    fn copy(self, current: &[Value]) -> (Value, Value) {
        let mut items = match self.before {
            Some(Value::List(items)) => items,
            _ => current.to_vec(),
        };
        let (splice, answer) = self.end.splice(&items, self.values);
        splice.apply(&mut items);
        (Value::List(items), answer)
    }
}

fn change_local(name: &str, change: Change, scope: &mut Scope) -> Value {
    if change.before.is_some() {
        let (value, answer) = change.copy(scope.list(name));
        scope.assign(name, value);
        return answer;
    }
    let (splice, answer) = change.end.splice(scope.list(name), change.values);
    scope.splice(name, splice);
    answer
}

impl Runtime {
    pub(super) fn change_end(
        &mut self,
        receiver: &Expr,
        slot: &ListSlot,
        end: End,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Value> {
        let arguments = if end == End::Push { arguments } else { &[] };
        let ((values, owner), before) = self.evaluate_beside(slot, scope, |runtime, scope| {
            let values = runtime.evaluate_all(arguments, scope)?;
            let owner = runtime.evaluate_owner(receiver, scope)?;
            Ok((values, owner))
        })?;
        let change = Change {
            end,
            values,
            before,
        };
        match slot {
            ListSlot::Local(name) => Ok(change_local(name, change, scope)),
            ListSlot::Stored(key) => match owner {
                Some(owner) => self.change_property(&owner, key, change),
                None => self.change_variable(receiver, key, change, scope),
            },
        }
    }

    fn evaluate_owner(&mut self, receiver: &Expr, scope: &mut Scope) -> Result<Option<Value>> {
        match receiver {
            Expr::Member { object, .. } => self.evaluate(object, scope).map(Some),
            _ => Ok(None),
        }
    }

    fn change_variable(
        &mut self,
        receiver: &Expr,
        key: &HistoryKey,
        change: Change,
        scope: &mut Scope,
    ) -> Result<Value> {
        let shadowed = matches!(receiver, Expr::Identifier(name) if scope.has(name));
        if !shadowed && change.before.is_none() {
            return self.change_slot(key, change);
        }
        let (value, answer) = change.copy(self.state.list(key));
        self.write_back(receiver, value, scope)?;
        Ok(answer)
    }

    fn change_property(
        &mut self,
        owner: &Value,
        key: &HistoryKey,
        change: Change,
    ) -> Result<Value> {
        let (Value::Object(id), HistoryKey::Property(found, property)) = (owner, key) else {
            return Ok(change.copy(self.state.list(key)).1);
        };
        if id == found && change.before.is_none() {
            self.ensure_writable(id)?;
            return self.change_slot(key, change);
        }
        let (value, answer) = change.copy(self.state.list(key));
        self.write_property(id, property, value)?;
        Ok(answer)
    }

    fn change_slot(&mut self, key: &HistoryKey, change: Change) -> Result<Value> {
        debug_assert!(matches!(self.state.slot(key), Some(Value::List(_))));
        let (splice, answer) = change.end.splice(self.state.list(key), change.values);
        let changed = self.splice_list(key, splice);
        let fact = match key {
            HistoryKey::Variable(name) => Fact::Variable(name),
            HistoryKey::Property(id, property) => Fact::Property(id, property),
        };
        self.propagate_change(fact, changed)?;
        Ok(answer)
    }
}

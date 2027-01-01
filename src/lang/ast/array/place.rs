use super::ListTarget;
use super::ends::End;
use super::index::{Read, index_items};
use crate::error::Result;
use crate::graph::NodeKey;
use crate::history::HistoryKey;
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::{Ast, Expr, VersionSelector};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

#[derive(Debug, Clone)]
pub(super) enum ListSlot {
    Stored(HistoryKey),
    Local(String),
}

#[derive(Debug, Clone)]
pub(super) enum Place {
    List(ListSlot),
    Value(Value),
}

#[derive(Debug, Clone)]
pub(crate) enum InPlace {
    Done(Value),
    Receiver(Value, Option<ListTarget>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operation {
    Change(End),
    Read(Read),
}

impl Operation {
    fn of(method: &str, arity: usize) -> Option<Self> {
        Some(match (method, arity) {
            ("push" | "append", _) => Operation::Change(End::Push),
            ("pop", _) => Operation::Change(End::Pop),
            ("shift", _) => Operation::Change(End::Shift),
            ("at", _) => Operation::Read(Read::At),
            ("slice", _) => Operation::Read(Read::Slice),
            ("first" | "First", 0) => Operation::Read(Read::First),
            ("last" | "Last", 0) => Operation::Read(Read::Last),
            ("length" | "size" | "len", _) | ("Count", 0) => Operation::Read(Read::Length),
            ("isEmpty" | "is_empty", _) => Operation::Read(Read::IsEmpty),
            ("isNotEmpty", _) | ("Any", 0) => Operation::Read(Read::IsNotEmpty),
            _ => return None,
        })
    }
}

impl Runtime {
    pub(super) fn list_place(&mut self, expression: &Expr, scope: &mut Scope) -> Result<Place> {
        let depth = self.enter_depth()?;
        let place = self.locate_list(expression, scope);
        self.leave_depth(depth);
        place
    }

    fn locate_list(&mut self, expression: &Expr, scope: &mut Scope) -> Result<Place> {
        match expression {
            Expr::Identifier(name) => {
                if let Some(local) = scope.retrieve(name) {
                    if matches!(local, Value::List(_)) {
                        return Ok(Place::List(ListSlot::Local(name.clone())));
                    }
                } else if matches!(self.state.variable(name), Some(Value::List(_))) {
                    self.track(&NodeKey::variable(name));
                    let key = HistoryKey::Variable(name.clone());
                    return Ok(Place::List(ListSlot::Stored(key)));
                }
            }
            Expr::Member { object, property } if property != SNAPSHOT => {
                let base = self.evaluate(object, scope)?;
                if let Value::Object(id) = &base {
                    if matches!(self.state.property(id, property), Some(Value::List(_))) {
                        self.track(&NodeKey::property(id, property));
                        let key = HistoryKey::Property(id.clone(), property.clone());
                        return Ok(Place::List(ListSlot::Stored(key)));
                    }
                }
                return Ok(Place::Value(self.read_property(&base, property)));
            }
            _ => {}
        }
        Ast::convert(expression)
            .resolve(self, scope)
            .map(Place::Value)
    }

    pub(super) fn slot_items<'s>(&'s self, slot: &ListSlot, scope: &'s Scope) -> &'s [Value] {
        match slot {
            ListSlot::Stored(key) => self.state.list(key),
            ListSlot::Local(name) => scope.list(name),
        }
    }

    pub(super) fn evaluate_beside<T>(
        &mut self,
        slot: &ListSlot,
        scope: &mut Scope,
        evaluate: impl FnOnce(&mut Self, &mut Scope) -> Result<T>,
    ) -> Result<(T, Option<Value>)> {
        match slot {
            ListSlot::Stored(key) => {
                self.held.begin(key);
                let evaluated = evaluate(self, scope);
                let before = self.held.end();
                Ok((evaluated?, before))
            }
            ListSlot::Local(name) => {
                let versions = scope.versions(name);
                let evaluated = evaluate(self, scope)?;
                if scope.versions(name) == versions {
                    return Ok((evaluated, None));
                }
                let last = VersionSelector::Index(versions.saturating_sub(1));
                Ok((evaluated, scope.version(name, last)))
            }
        }
    }

    pub(super) fn read_items<T, R>(
        &mut self,
        slot: &ListSlot,
        scope: &mut Scope,
        evaluate: impl FnOnce(&mut Self, &mut Scope) -> Result<T>,
        read: impl FnOnce(&[Value], T) -> R,
    ) -> Result<R> {
        let (evaluated, before) = self.evaluate_beside(slot, scope, evaluate)?;
        let items = match &before {
            Some(Value::List(items)) => items,
            _ => self.slot_items(slot, scope),
        };
        Ok(read(items, evaluated))
    }

    pub(crate) fn receive(
        &mut self,
        object: &Expr,
        property: &str,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<InPlace> {
        if object.version_view() {
            let (value, target) = self.version_list_receiver(object, scope)?;
            return Ok(InPlace::Receiver(value, Some(target)));
        }
        if property == "sort" {
            let (value, target) = self.sort_receiver(object, scope)?;
            return Ok(InPlace::Receiver(value, target));
        }
        self.call_in_place(object, property, arguments, scope)
    }

    pub(crate) fn call_in_place(
        &mut self,
        receiver: &Expr,
        method: &str,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<InPlace> {
        let Some(operation) = Operation::of(method, arguments.len()) else {
            let value = self.evaluate(receiver, scope)?;
            return Ok(InPlace::Receiver(value, None));
        };
        let slot = match self.list_place(receiver, scope)? {
            Place::List(slot) => slot,
            Place::Value(value) => return Ok(InPlace::Receiver(value, None)),
        };
        let answer = match operation {
            Operation::Change(end) => self.change_end(receiver, &slot, end, arguments, scope)?,
            Operation::Read(read) => self.read_items(
                &slot,
                scope,
                |runtime, scope| runtime.evaluate_all(arguments, scope),
                |items, values| read.answer(items, &values),
            )?,
        };
        Ok(InPlace::Done(answer))
    }

    pub(crate) fn read_length(&mut self, object: &Expr, scope: &mut Scope) -> Result<Value> {
        match self.list_place(object, scope)? {
            Place::List(slot) => Ok(Read::Length.answer(self.slot_items(&slot, scope), &[])),
            Place::Value(base) => Ok(self.read_property(&base, "length")),
        }
    }

    pub(crate) fn evaluate_index(
        &mut self,
        object: &Expr,
        index: &Expr,
        scope: &mut Scope,
    ) -> Result<Value> {
        match self.list_place(object, scope)? {
            Place::List(slot) => self.read_items(
                &slot,
                scope,
                |runtime, scope| runtime.evaluate(index, scope),
                |items, index| index_items(items, &index),
            ),
            Place::Value(base) => {
                let index = self.evaluate(index, scope)?;
                Ok(self.read_index(&base, &index))
            }
        }
    }
}

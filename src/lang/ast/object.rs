//! Object literals, and the structural comparison objects are matched by.
//! Comparison uses the runtime state to resolve object identities.

mod equality;

pub(crate) use equality::{Kept, holds_object};

use std::collections::HashMap;

use indexmap::IndexMap;

use crate::error::{Error, Result};
use crate::graph::{NodeKey, ShapeKey};
use crate::lang::ast::identifier::{SNAPSHOT, snapshot};
use crate::lang::ast::operator::Membership;
use crate::lang::ast::{EnumMember, Expr, ObjectEntry};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::{ObjectData, ObjectId, Value};

#[derive(Debug)]
pub struct Object<'a> {
    pub node: &'a Expr,
}

impl<'a> Object<'a> {
    #[must_use]
    pub fn new(node: &'a Expr) -> Self {
        Object { node }
    }

    pub fn resolve(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Value> {
        match self.node {
            Expr::ObjectLiteral(entries) => runtime.evaluate_object_literal(entries, scope),
            Expr::SpreadObject(entries) => runtime.evaluate_spread_object(entries, scope),
            Expr::Pick { object, properties } => runtime.evaluate_pick(object, properties, scope),
            Expr::Enum(members) => Ok(runtime.create_enum(members)),
            other => Err(Error::type_error(format!("{other} is not an object"))),
        }
    }
}

impl Runtime {
    pub(crate) fn evaluate_object_literal(
        &mut self,
        entries: &[(String, Expr)],
        scope: &mut Scope,
    ) -> Result<Value> {
        let mut properties = IndexMap::new();

        for (key, value) in entries {
            self.store_entry(key, value, &mut properties, scope)?;
        }

        Ok(self.create_anonymous(properties))
    }

    fn store_entry(
        &mut self,
        key: &str,
        member: &Expr,
        properties: &mut IndexMap<String, Value>,
        scope: &mut Scope,
    ) -> Result<()> {
        match self.evaluate_member(member, scope)? {
            Membership::Plain(value) => {
                properties.insert(key.to_owned(), value);
            }
            Membership::Included(value) if !value.is_undefined() => {
                properties.insert(key.to_owned(), value);
            }
            Membership::Included(_) | Membership::Left => {}
        }
        Ok(())
    }

    fn evaluate_pick(
        &mut self,
        object: &Expr,
        properties: &[String],
        scope: &mut Scope,
    ) -> Result<Value> {
        let reads = properties.iter().any(|property| property != SNAPSHOT);
        self.depth += 1;
        let base = if reads {
            self.evaluate(object, scope)
        } else {
            self.read_value(object, scope)
        };
        self.depth -= 1;
        let base = base?;
        let mut picked = IndexMap::new();

        for property in properties {
            let value = if property == SNAPSHOT {
                snapshot(object, base.clone())?
            } else {
                self.read_property(&base, property)
            };
            picked.insert(property.clone(), value);
        }

        Ok(self.create_anonymous(picked))
    }

    fn evaluate_spread_object(
        &mut self,
        entries: &[ObjectEntry],
        scope: &mut Scope,
    ) -> Result<Value> {
        let keyed: HashMap<&str, usize> = entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| match entry {
                ObjectEntry::Property(_, Expr::ConditionalMember { .. })
                | ObjectEntry::Spread(_) => None,
                ObjectEntry::Property(key, _) => Some((key.as_str(), index)),
            })
            .collect();
        let mut properties = IndexMap::new();

        for (index, entry) in entries.iter().enumerate() {
            match entry {
                ObjectEntry::Property(key, value) => {
                    self.store_entry(key, value, &mut properties, scope)?;
                }
                ObjectEntry::Spread(source) => {
                    let value = self.evaluate(source, scope)?;
                    let replaced = |key: &str| keyed.get(key).is_some_and(|&last| last > index);
                    self.spread_entries(source, &value, &mut properties, replaced)?;
                }
            }
        }

        Ok(self.create_anonymous(properties))
    }

    fn spread_entries(
        &mut self,
        source: &Expr,
        value: &Value,
        properties: &mut IndexMap<String, Value>,
        replaced: impl Fn(&str) -> bool,
    ) -> Result<()> {
        let id = match value {
            Value::Object(id) => id,
            Value::Null | Value::Undefined => return Ok(()),
            Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::List(_)
            | Value::Class(_)
            | Value::Date(_)
            | Value::Regex(_)
            | Value::Function(_) => {
                return Err(Error::type_error(format!("{source} is not an object")));
            }
        };

        self.track_shape(&ShapeKey::Entries(id.clone()));

        let entries: Vec<(String, Value)> = self
            .state
            .object(id)
            .map(|object| {
                object
                    .properties
                    .iter()
                    .map(|(key, entry)| (key.clone(), entry.clone()))
                    .collect()
            })
            .unwrap_or_default();

        for (key, entry) in entries {
            let slot = NodeKey::property(id, &key);
            if self.declares(&slot) {
                continue;
            }
            if !replaced(&key) {
                self.track(&slot);
            }
            if !entry.is_undefined() {
                properties.insert(key, entry);
            }
        }

        Ok(())
    }

    /// Creates an object that belongs to no class, used for object literals and
    /// `Object()`. Such objects are skipped by `for ... of`.
    pub(crate) fn create_anonymous(&mut self, properties: IndexMap<String, Value>) -> Value {
        Value::Object(self.insert_anonymous(properties))
    }

    fn create_enum(&mut self, members: &[EnumMember]) -> Value {
        let properties = members
            .iter()
            .map(|member| (member.name.clone(), member.value.value()))
            .collect();
        let id = self.insert_anonymous(properties);
        self.state.mark_read_only(id.clone());
        Value::Object(id)
    }

    fn insert_anonymous(&mut self, properties: IndexMap<String, Value>) -> ObjectId {
        let id = ObjectId::anonymous();
        let mut data = ObjectData::new(None);
        data.properties = properties;

        self.insert_object(id.clone(), data);

        id
    }
}

#[cfg(test)]
mod tests;

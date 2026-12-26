use crate::error::{Error, Result};
use crate::graph::{NodeKey, ShapeKey};
use crate::lang::ast::Expr;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::{ObjectId, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryPart {
    Name,
    Value,
    Both,
}

impl EntryPart {
    #[must_use]
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "keys" => EntryPart::Name,
            "values" => EntryPart::Value,
            "entries" => EntryPart::Both,
            _ => return None,
        })
    }

    #[must_use]
    fn follows(self, entry: &Value) -> bool {
        match self {
            EntryPart::Name => entry.is_undefined(),
            EntryPart::Value | EntryPart::Both => true,
        }
    }

    #[must_use]
    fn of(self, name: &str, entry: &Value) -> Value {
        match self {
            EntryPart::Name => Value::string(name),
            EntryPart::Value => entry.clone(),
            EntryPart::Both => Value::List(vec![Value::string(name), entry.clone()]),
        }
    }
}

impl Runtime {
    pub(crate) fn list_entries(
        &mut self,
        part: EntryPart,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Value> {
        let values = self.evaluate_all(arguments, scope)?;
        let Some((source, value)) = arguments.first().zip(values.first()) else {
            return Ok(Value::Undefined);
        };
        let Some(object) = entry_source(source, value)? else {
            return Ok(Value::Undefined);
        };

        if part == EntryPart::Name {
            self.track_names(object);
        }
        let items = self.tracked_entries(
            object,
            |_, entry| part.follows(entry),
            |name, entry| part.of(name, entry),
        );
        Ok(Value::List(items))
    }

    pub(super) fn tracked_entries<T>(
        &mut self,
        id: &ObjectId,
        follows: impl Fn(&str, &Value) -> bool,
        item: impl Fn(&str, &Value) -> T,
    ) -> Vec<T> {
        self.track_shape(&ShapeKey::Entries(id.clone()));

        let Some(object) = self.state.object(id) else {
            return Vec::new();
        };
        let mut items = Vec::with_capacity(object.properties.len());
        for (name, entry) in &object.properties {
            let slot = NodeKey::property(id, name);
            if self.tracking.declares(&slot) {
                continue;
            }
            if follows(name, entry) {
                self.tracking.track(&slot);
            }
            if !entry.is_undefined() {
                items.push(item(name, entry));
            }
        }
        items
    }
}

pub(super) fn entry_source<'v>(source: &Expr, value: &'v Value) -> Result<Option<&'v ObjectId>> {
    match value {
        Value::Object(id) => Ok(Some(id)),
        Value::Null | Value::Undefined => Ok(None),
        Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::List(_)
        | Value::Class(_)
        | Value::Date(_)
        | Value::Regex(_)
        | Value::Function(_) => Err(Error::type_error(format!("{source} is not an object"))),
    }
}

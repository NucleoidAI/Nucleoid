use std::mem;

use indexmap::IndexMap;

use super::entries::check_label;
use crate::error::{Error, Result};
use crate::graph::ShapeKey;
use crate::lang::ast::operator::binary;
use crate::lang::ast::{BinaryOp, Expr};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::{ObjectId, Value};

const EXPECTS_OBJECT: &str = "findOrCreate expects an object";

#[derive(Clone, Copy, Default)]
struct NullishReads {
    null: bool,
    undefined: bool,
}

struct Argument {
    value: Value,
    followed: bool,
}

struct Lookup {
    matching: Vec<(String, Value)>,
    defaults: Vec<(String, Value)>,
    defaults_reads: NullishReads,
    followed: Vec<ObjectId>,
}

impl Runtime {
    pub(crate) fn find_or_create(
        &mut self,
        class: &str,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Value> {
        if !self.state.has_class(class) {
            return Err(Error::not_defined(class));
        }
        let lookup = self.lookup(arguments, scope)?;
        debug_assert!(self.state.has_class(class));
        let Some(instances) = self.population(class) else {
            return Err(Error::not_defined(class));
        };
        let (found, reads) =
            self.reading_apart(|runtime| runtime.first_match(instances, &lookup.matching))?;
        match found {
            Some(instance) if !reads.null => {
                self.undefined_read |= reads.undefined;
                Ok(instance)
            }
            Some(_) | None => self.create_missing(class, lookup),
        }
    }

    fn lookup(&mut self, arguments: &[Expr], scope: &mut Scope) -> Result<Lookup> {
        let mut expressions = arguments.iter();
        let matching = self.argument(expressions.next(), scope)?;
        let (defaults, defaults_reads) =
            self.reading_apart(|runtime| runtime.argument(expressions.next(), scope))?;
        self.evaluate_all(expressions.as_slice(), scope)?;
        let Value::Object(matching_id) = matching.value else {
            return Err(Error::type_error(EXPECTS_OBJECT));
        };
        let defaults_id = optional_object(defaults.value)?;
        let matching_entries = self.entries_of(&matching_id);
        let (defaults_entries, entry_reads) = match &defaults_id {
            Some(id) => self.reading_apart(|runtime| Ok(runtime.entries_of(id)))?,
            None => (Vec::new(), NullishReads::default()),
        };
        for (key, _) in matching_entries.iter().chain(&defaults_entries) {
            check_label(key)?;
        }
        let mut followed = Vec::new();
        if matching.followed {
            followed.push(matching_id);
        }
        if defaults.followed {
            followed.extend(defaults_id);
        }
        Ok(Lookup {
            matching: matching_entries,
            defaults: defaults_entries,
            defaults_reads: NullishReads {
                null: defaults_reads.null || entry_reads.null,
                undefined: defaults_reads.undefined || entry_reads.undefined,
            },
            followed,
        })
    }

    fn argument(&mut self, expression: Option<&Expr>, scope: &mut Scope) -> Result<Argument> {
        let Some(expression) = expression else {
            return Ok(Argument {
                value: Value::Undefined,
                followed: false,
            });
        };
        Ok(Argument {
            value: self.evaluate(expression, scope)?,
            followed: !builds_object(expression),
        })
    }

    fn reading_apart<T>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<(T, NullishReads)> {
        let null_read = mem::take(&mut self.null_read);
        let undefined_read = mem::take(&mut self.undefined_read);
        let result = operation(self);
        let reads = NullishReads {
            null: mem::replace(&mut self.null_read, null_read),
            undefined: mem::replace(&mut self.undefined_read, undefined_read),
        };
        result.map(|value| (value, reads))
    }

    fn first_match(
        &mut self,
        instances: Vec<Value>,
        matching: &[(String, Value)],
    ) -> Result<Option<Value>> {
        for instance in instances {
            if self.meets(&instance, matching)? {
                return Ok(Some(instance));
            }
        }
        Ok(None)
    }

    fn meets(&mut self, instance: &Value, matching: &[(String, Value)]) -> Result<bool> {
        for (key, wanted) in matching {
            let actual = self.read_property(instance, key);
            self.note_nullish(wanted);
            if !binary(BinaryOp::Equal, &actual, wanted)?.truthy() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn create_missing(&mut self, class: &str, lookup: Lookup) -> Result<Value> {
        self.null_read |= lookup.defaults_reads.null;
        self.undefined_read |= lookup.defaults_reads.undefined;
        for id in lookup.followed {
            self.track_shape(&ShapeKey::Entries(id));
        }
        let mut entries: IndexMap<String, Value> = lookup.matching.into_iter().collect();
        entries.extend(lookup.defaults);
        self.create_from_entries(ObjectId::anonymous(), class, entries)
    }
}

fn optional_object(value: Value) -> Result<Option<ObjectId>> {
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
        | Value::Function(_) => Err(Error::type_error(EXPECTS_OBJECT)),
    }
}

fn builds_object(expression: &Expr) -> bool {
    matches!(
        expression,
        Expr::ObjectLiteral(_) | Expr::SpreadObject(_) | Expr::Pick { .. }
    )
}

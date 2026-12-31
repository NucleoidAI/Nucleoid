//! Function, method and constructor calls.

use std::{iter, mem};

use indexmap::IndexMap;

use crate::builtins;
use crate::builtins::Global;
use crate::error::{Error, Result};
use crate::graph::NodeKey;
use crate::lang::ast::array::{InPlace, ListSource};
use crate::lang::ast::object::EntryPart;
use crate::lang::ast::{BinaryOp, Expr, operator};
use crate::nuc::object::Object;
use crate::runtime::{AssertionFailure, Runtime};
use crate::scope::Scope;
use crate::value::{ObjectId, Value};

pub(crate) const FROM: &str = "from";
const FIND_OR_CREATE: &str = "findOrCreate";

#[derive(Debug)]
pub struct Call<'a> {
    pub node: &'a Expr,
}

impl<'a> Call<'a> {
    #[must_use]
    pub fn new(node: &'a Expr) -> Self {
        Call { node }
    }

    /// The callee expression.
    #[must_use]
    pub fn function(&self) -> Option<&'a Expr> {
        match self.node {
            Expr::Call { callee, .. } => Some(callee),
            _ => None,
        }
    }

    #[must_use]
    pub fn arguments(&self) -> &'a [Expr] {
        match self.node {
            Expr::Call { arguments, .. } | Expr::Super(arguments) => arguments,
            _ => &[],
        }
    }

    pub fn resolve(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Value> {
        match self.node {
            Expr::Call { callee, arguments } => runtime.call(callee, arguments, scope),
            Expr::Super(arguments) => runtime.call_super(arguments, scope),
            // Exactly the route of the method call `OPERAND.NOUN()`.
            Expr::Of { noun, operand } => runtime.call_method(operand, noun.as_str(), &[], scope),
            other => Err(Error::type_error(format!("{other} is not a call"))),
        }
    }
}

impl Runtime {
    pub(crate) fn call(
        &mut self,
        callee: &Expr,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Value> {
        if let Expr::Identifier(name) = callee {
            return self.call_named(name, arguments, scope);
        }

        if let Expr::Member { object, property } = callee {
            return self.call_method(object, property, arguments, scope);
        }

        let value = self.evaluate(callee, scope)?;

        self.call_value(callee, value, arguments, scope)
    }

    fn call_value(
        &mut self,
        callee: impl std::fmt::Display,
        value: Value,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Value> {
        match value {
            Value::Function(function) => {
                let values = self.evaluate_all(arguments, scope)?;
                self.invoke(&function, &values)
            }
            Value::Null | Value::Undefined => {
                self.note_nullish(&value);
                self.undefined_read |= value.is_undefined();
                Ok(Value::Undefined)
            }
            _ => Err(Error::type_error(format!("{callee} is not a function"))),
        }
    }

    fn call_named(&mut self, name: &str, arguments: &[Expr], scope: &mut Scope) -> Result<Value> {
        if name == "assert" {
            let values = self.evaluate_all(arguments, scope)?;
            self.assertions_run += 1;
            let actual = values.first().cloned().unwrap_or(Value::Undefined);
            let expected = values.get(1).cloned().unwrap_or(Value::Undefined);

            if !self.deep_equal(&actual, &expected) {
                self.assertions.push(AssertionFailure { actual, expected });
            }

            return Ok(Value::Null);
        }

        if matches!(name, "ReferenceError" | "TypeError" | "SyntaxError") {
            let values = self.evaluate_all(arguments, scope)?;
            let message = values
                .first()
                .cloned()
                .unwrap_or(Value::String(String::new()))
                .to_string();
            return Ok(Value::String(format!("{name}: {message}")));
        }

        if let Some(value) = scope.retrieve(name).cloned() {
            return self.call_value(name, value, arguments, scope);
        }

        if let Some(function) = self.state.function(name).cloned() {
            self.track(&NodeKey::function(name));
            let values = self.evaluate_all(arguments, scope)?;
            return self.invoke(&function, &values);
        }

        if self.state.has_class(name) {
            let id = ObjectId::anonymous();
            let object = Object::new(id, name.to_string(), arguments.to_vec());
            return object.run(self, scope);
        }

        if let Some(value) = self.construct_global(name, arguments, scope)? {
            return Ok(value);
        }

        if let Some(value) = self.state.variable(name).cloned() {
            self.track(&NodeKey::variable(name));
            return self.call_value(name, value, arguments, scope);
        }

        let value = self.read_missing_identifier(name)?;
        self.call_value(name, value, arguments, scope)
    }

    fn construct_global(
        &mut self,
        name: &str,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Option<Value>> {
        Ok(Some(match Global::from_callee(name) {
            Some(Global::Object) => self.create_anonymous(IndexMap::new()),
            Some(Global::Boolean) => Value::Bool(self.first_argument(arguments, scope)?.truthy()),
            Some(Global::String) => {
                Value::String(self.first_argument(arguments, scope)?.to_string())
            }
            Some(Global::Number) => {
                Value::Number(self.first_argument(arguments, scope)?.to_number())
            }
            Some(Global::Date) => {
                let values = self.evaluate_all(arguments, scope)?;
                builtins::date::construct_on(self.clock(), &values)?
            }
            Some(Global::List) => Value::List(self.evaluate_all(arguments, scope)?),
            _ => return Ok(None),
        }))
    }

    fn first_argument(&mut self, arguments: &[Expr], scope: &mut Scope) -> Result<Value> {
        let values = self.evaluate_all(arguments, scope)?;
        Ok(values.into_iter().next().unwrap_or(Value::Undefined))
    }

    fn receive(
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

    fn call_method(
        &mut self,
        object: &Expr,
        property: &str,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Value> {
        // Static calls on the built-in namespaces.
        if let Expr::Identifier(name) = object {
            if !scope.has(name) && !self.state.has_variable(name) {
                if let Some(global) = Global::from_name(name) {
                    if let Some(value) = self.call_global(global, property, arguments, scope)? {
                        return Ok(value);
                    }
                }
            }
        }

        let (receiver, target) = match self.receive(object, property, arguments, scope)? {
            InPlace::Done(value) => return Ok(value),
            InPlace::Receiver(value, target) => (value, target),
        };

        if let Value::Number(number) = receiver {
            if let Some(coercion) = Coercion::of(property, arguments.len()) {
                return self.coerce(number, coercion, arguments, scope);
            }
            if property == "toFixed" {
                let values = self.evaluate_all(arguments, scope)?;
                return builtins::to_fixed(number, &values);
            }
        }

        match receiver {
            value if arguments.is_empty() && converts_to_text(&value, property) => {
                Ok(Value::String(value.to_string()))
            }

            value if arguments.len() == 1 && compares_equal(&value, property) => {
                let argument = self.first_argument(arguments, scope)?;
                operator::binary(BinaryOp::StrictEqual, &value, &argument)
            }

            Value::Class(name) => self.call_class_method(&name, property, arguments, scope),

            Value::List(items) => {
                self.call_list_method(object, items, property, arguments, scope, target)
            }

            Value::String(string) => self.call_string_method(&string, property, arguments, scope),

            Value::Date(millis) => {
                let values = self.evaluate_all(arguments, scope)?;
                builtins::date::method(millis, property, &values)
            }

            Value::Regex(regex) => {
                let values = self.evaluate_all(arguments, scope)?;
                let subject = values.first().cloned().unwrap_or(Value::Undefined);

                match property {
                    "test" => Ok(Value::Bool(regex.is_match(&subject.to_string()))),
                    _ => Err(Error::type_error(format!("{property} is not a function"))),
                }
            }

            Value::Object(id) => self.call_object_method(&id, property, arguments, scope),

            // A method on something not yet defined leaves the expression
            // undefined, so the assignment it feeds stores null and re-runs
            // once the receiver exists.
            Value::Undefined | Value::Null => Ok(Value::Undefined),

            other => Err(Error::type_error(format!(
                "{}.{property} is not a function",
                other.type_name()
            ))),
        }
    }

    fn coerce(
        &mut self,
        number: f64,
        coercion: Coercion,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Value> {
        let bounds = self.evaluate_all(arguments, scope)?;
        let values: Vec<Value> = iter::once(Value::Number(number)).chain(bounds).collect();
        builtins::math(coercion.operation(), &values)
    }

    fn call_string_method(
        &mut self,
        text: &str,
        property: &str,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Value> {
        let mut values = self.evaluate_all(arguments, scope)?;

        if property == "join" {
            if let Some((items, source)) = self.take_join_items(&mut values) {
                let separator = [Value::String(text.to_string())];
                return self.list_query(items, property, &separator, text, source);
            }
        }

        builtins::string_method(text, property, &values)
    }

    fn take_join_items(&mut self, values: &mut [Value]) -> Option<(Vec<Value>, ListSource)> {
        match values.first_mut()? {
            Value::List(items) => Some((mem::take(items), ListSource::List)),
            Value::Class(name) if !has_statics(name) => {
                Some((self.population(name)?, ListSource::Population))
            }
            _ => None,
        }
    }

    fn call_object_method(
        &mut self,
        id: &ObjectId,
        property: &str,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Value> {
        let method = self
            .state
            .object(id)
            .and_then(|object| object.class.clone())
            .and_then(|class| self.state.class(&class).cloned())
            .and_then(|class| class.methods.get(property).cloned());

        if let Some(method) = method {
            let values = self.evaluate_all(arguments, scope)?;
            return self.invoke_with_this(&method, &values, Some(id.clone()));
        }

        if property == "toString" && self.state.property(id, property).is_none() {
            self.evaluate_all(arguments, scope)?;
            return Ok(Value::String(id.to_string()));
        }

        let value = self.read_property(&Value::Object(id.clone()), property);
        self.call_value(format_args!("{id}.{property}"), value, arguments, scope)
    }

    fn call_class_method(
        &mut self,
        name: &str,
        property: &str,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Value> {
        if let Some(global) = Global::from_name(name) {
            if let Some(value) = self.call_global(global, property, arguments, scope)? {
                return Ok(value);
            }
        }

        if property == FROM {
            return self.create_from(name, arguments, scope);
        }

        if property == FIND_OR_CREATE {
            return self.find_or_create(name, arguments, scope);
        }

        let removal = matches!(property, "remove" | "clear" | "removeWhere");
        let limit = if removal { 0 } else { usize::MAX };

        let Some(instances) = self.first_instances(name, limit) else {
            return Err(Error::not_defined(name));
        };

        let values = self.evaluate_all(arguments, scope)?;

        match property {
            "remove" => self.remove_instance(name, values.first()),
            "clear" => self.clear_population(name),
            "removeWhere" => self.remove_where(name, values.first()),
            _ => self.list_query(instances, property, &values, name, ListSource::Population),
        }
    }

    /// A static call on a built-in namespace: `Math.max(...)`, `Date.now()`.
    /// `None` when the namespace has no statics, so the caller can carry on.
    fn call_global(
        &mut self,
        global: Global,
        property: &str,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Option<Value>> {
        if global == Global::Object {
            if let Some(part) = EntryPart::from_name(property) {
                return self.list_entries(part, arguments, scope).map(Some);
            }
        }

        let Some(statics) = Statics::of(global) else {
            return Ok(None);
        };

        let values = self.evaluate_all(arguments, scope)?;

        Ok(Some(match statics {
            Statics::Math => builtins::math(property, &values)?,
            Statics::Number => builtins::number(property, &values)?,
            Statics::String => builtins::string(property, &values)?,
            Statics::Date => builtins::date::statics_on(self.clock(), property, &values)?,
        }))
    }
}

#[must_use]
fn converts_to_text(receiver: &Value, property: &str) -> bool {
    matches!(property, "toString" | "ToString" | "to_string")
        && matches!(
            receiver,
            Value::Number(_) | Value::String(_) | Value::Bool(_) | Value::List(_)
        )
}

#[must_use]
fn compares_equal(receiver: &Value, property: &str) -> bool {
    matches!(property, "equals" | "Equals")
        && matches!(
            receiver,
            Value::Number(_) | Value::String(_) | Value::Bool(_) | Value::List(_)
        )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coercion {
    In,
    AtLeast,
    AtMost,
}

impl Coercion {
    #[must_use]
    fn of(property: &str, arity: usize) -> Option<Coercion> {
        match (property, arity) {
            ("coerceIn", 2) => Some(Coercion::In),
            ("coerceAtLeast", 1) => Some(Coercion::AtLeast),
            ("coerceAtMost", 1) => Some(Coercion::AtMost),
            _ => None,
        }
    }

    #[must_use]
    fn operation(self) -> &'static str {
        match self {
            Coercion::In => "clamp",
            Coercion::AtLeast => "max",
            Coercion::AtMost => "min",
        }
    }
}

#[must_use]
pub(crate) fn has_statics(name: &str) -> bool {
    Global::from_name(name).and_then(Statics::of).is_some()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Statics {
    Math,
    Number,
    String,
    Date,
}

impl Statics {
    #[must_use]
    fn of(global: Global) -> Option<Statics> {
        Some(match global {
            Global::Math => Statics::Math,
            Global::Number => Statics::Number,
            Global::String => Statics::String,
            Global::Date => Statics::Date,
            Global::Boolean
            | Global::Object
            | Global::Class
            | Global::List
            | Global::Function
            | Global::Json
            | Global::Regex => return None,
        })
    }
}

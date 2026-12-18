use std::mem;

use indexmap::IndexSet;

use super::{BoundCall, ClassShape, ConstructorCall, ID, Object, label_slot};
use crate::error::{Error, Result};
use crate::graph::NodeKey;
use crate::lang::ast::Expr;
use crate::lang::ast::call::{FROM, has_statics};
use crate::lang::ast::lexer::{Token, tokenize};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::{ObjectId, Value};

struct FromCall<'a> {
    class: String,
    receiver: Option<NodeKey>,
    arguments: &'a [Expr],
}

impl Runtime {
    pub(crate) fn create_from(
        &mut self,
        class: &str,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Value> {
        if !self.state.has_class(class) {
            return Err(Error::not_defined(class));
        }
        let id = ObjectId::anonymous();
        let source = self.source_object(arguments, scope)?;
        self.create_from_source(id, class, &source)
    }

    pub(crate) fn named_from(
        &mut self,
        value: &Expr,
        name: &str,
        scope: &mut Scope,
    ) -> Result<Option<Value>> {
        let Some(call) = self.recognized(value, scope) else {
            return Ok(None);
        };
        self.instantiate_from(&call, ObjectId::named(name), scope)
            .map(Some)
    }

    pub(crate) fn nested_from(
        &mut self,
        value: &Expr,
        owner: &ObjectId,
        property: &str,
        scope: &mut Scope,
    ) -> Result<Option<Value>> {
        let Some(call) = self.recognized(value, scope) else {
            return Ok(None);
        };
        let (created, _) = self.declared_from(&call, owner, property, scope)?;
        Ok(Some(created))
    }

    pub(crate) fn rule_from(
        &mut self,
        value: &Expr,
        owner: &ObjectId,
        property: &str,
        scope: &mut Scope,
    ) -> Result<Option<(Value, IndexSet<NodeKey>)>> {
        let Some(call) = self.recognized(value, scope) else {
            return Ok(None);
        };
        let null_read = mem::take(&mut self.null_read);
        let created = self.declared_from(&call, owner, property, scope);
        self.null_read = null_read;
        created.map(Some)
    }

    fn declared_from(
        &mut self,
        call: &FromCall<'_>,
        owner: &ObjectId,
        property: &str,
        scope: &mut Scope,
    ) -> Result<(Value, IndexSet<NodeKey>)> {
        let id = ObjectId::nested(owner, property);
        self.with_assignment_tracking(NodeKey::property(owner, property), |runtime| {
            runtime.instantiate_from(call, id, scope)
        })
    }

    fn recognized<'a>(&self, value: &'a Expr, scope: &Scope) -> Option<FromCall<'a>> {
        let Expr::Call { callee, arguments } = value else {
            return None;
        };
        let Expr::Member { object, property } = callee.as_ref() else {
            return None;
        };
        let Expr::Identifier(name) = object.as_ref() else {
            return None;
        };
        if property != FROM {
            return None;
        }
        let (class, receiver) = self.receiver_class(name, scope)?;
        Some(FromCall {
            class,
            receiver,
            arguments,
        })
    }

    fn receiver_class(&self, name: &str, scope: &Scope) -> Option<(String, Option<NodeKey>)> {
        if let Some(value) = scope.retrieve(name) {
            return self.created_class(value).map(|class| (class, None));
        }
        if let Some(value) = self.state.variable(name) {
            let class = self.created_class(value)?;
            return Some((class, Some(NodeKey::variable(name))));
        }
        self.creates(name).then(|| (name.to_string(), None))
    }

    fn created_class(&self, value: &Value) -> Option<String> {
        match value {
            Value::Class(class) if self.creates(class) => Some(class.clone()),
            _ => None,
        }
    }

    fn creates(&self, class: &str) -> bool {
        !has_statics(class) && self.state.has_class(class)
    }

    fn instantiate_from(
        &mut self,
        call: &FromCall<'_>,
        id: ObjectId,
        scope: &mut Scope,
    ) -> Result<Value> {
        if let Some(receiver) = &call.receiver {
            self.track(receiver);
        }
        let source = self.source_object(call.arguments, scope)?;
        self.create_from_source(id, &call.class, &source)
    }

    fn source_object(&mut self, arguments: &[Expr], scope: &mut Scope) -> Result<ObjectId> {
        match self.evaluate_all(arguments, scope)?.into_iter().next() {
            Some(Value::Object(source)) => Ok(source),
            _ => Err(Error::type_error("from expects an object")),
        }
    }

    fn create_from_source(
        &mut self,
        id: ObjectId,
        class: &str,
        source: &ObjectId,
    ) -> Result<Value> {
        let entries = self.entries_of(source);
        self.create_from_entries(id, class, entries)
    }

    pub(super) fn create_from_entries(
        &mut self,
        id: ObjectId,
        class: &str,
        entries: impl IntoIterator<Item = (String, Value)>,
    ) -> Result<Value> {
        let call = self.bind_entries(class, entries)?;
        Object::new(id, class.to_string(), Vec::new()).create(self, call)
    }

    pub(super) fn entries_of(&mut self, source: &ObjectId) -> Vec<(String, Value)> {
        let keys: Vec<String> = self
            .state
            .object(source)
            .map(|object| {
                let instance = object.class.is_some();
                object
                    .properties
                    .iter()
                    .filter(|(key, value)| !(value.is_undefined() || (instance && *key == ID)))
                    .map(|(key, _)| key.clone())
                    .collect()
            })
            .unwrap_or_default();
        let base = Value::Object(source.clone());
        let mut entries = Vec::with_capacity(keys.len());
        for key in keys {
            if self.declares(&NodeKey::property(source, &key)) {
                continue;
            }
            let value = self.read_property(&base, &key);
            entries.push((key, value));
        }
        entries
    }

    fn bind_entries(
        &self,
        class: &str,
        entries: impl IntoIterator<Item = (String, Value)>,
    ) -> Result<ConstructorCall> {
        let data = self.effective_constructor(class)?;
        let (keys, values): (Vec<String>, Vec<Value>) = entries.into_iter().unzip();
        let mut parameters = IndexSet::new();
        let mut properties = IndexSet::new();
        let mut slots = Vec::with_capacity(keys.len());
        for key in &keys {
            check_label(key)?;
            slots.push(label_slot(data, key, &mut parameters, &mut properties)?);
        }
        let mut call = BoundCall::new(ClassShape::of(data));
        for (slot, value) in slots.into_iter().zip(values) {
            call.bind(slot, value)?;
        }
        Ok(call.finish())
    }
}

pub(super) fn check_label(key: &str) -> Result<()> {
    if spells_label(key) {
        return Ok(());
    }
    Err(Error::type_error(format!(
        "Cannot use '{key}' as a property"
    )))
}

fn spells_label(key: &str) -> bool {
    let Ok(tokens) = tokenize(key) else {
        return false;
    };
    let mut words = tokens
        .iter()
        .map(|spanned| &spanned.token)
        .filter(|token| !matches!(token, Token::Newline | Token::Eof));
    matches!(
        (words.next(), words.next()),
        (Some(Token::Identifier(name)), None) if name == key
    )
}

use std::collections::HashSet;

use super::Expr;
use super::object::Kept;
use crate::error::Result;
use crate::graph::NodeKey;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::{ObjectId, Value};

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Repetition {
    OneOrMore,
    ZeroOrMore,
}

impl Repetition {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Repetition::OneOrMore => "+",
            Repetition::ZeroOrMore => "*",
        }
    }
}

#[derive(Default)]
struct Reached {
    objects: HashSet<ObjectId>,
    others: Kept,
}

fn items(value: Value) -> Vec<Value> {
    match value {
        Value::List(items) => items,
        other => vec![other],
    }
}

impl Runtime {
    pub(crate) fn read_transitive(
        &mut self,
        object: &Expr,
        properties: &[String],
        repetition: Repetition,
        scope: &mut Scope,
    ) -> Result<Value> {
        let start = self.evaluate(object, scope)?;
        Ok(Value::List(
            self.transitive_values(start, properties, repetition),
        ))
    }

    fn transitive_values(
        &mut self,
        start: Value,
        properties: &[String],
        repetition: Repetition,
    ) -> Vec<Value> {
        let mut reached = Reached::default();
        let mut listed = Vec::new();
        if repetition == Repetition::ZeroOrMore && !start.is_nullish() {
            let first = self.reach_value(&mut reached, &start);
            debug_assert!(first);
            listed.push(start);
        } else {
            self.follow_value(&mut reached, &mut listed, &start, properties);
        }
        let mut found = Vec::new();
        let mut followed = 0;
        while let Some(value) = listed.get(followed) {
            followed += 1;
            self.follow_value(&mut reached, &mut found, value, properties);
            listed.append(&mut found);
        }
        listed
    }

    fn follow_value(
        &mut self,
        reached: &mut Reached,
        found: &mut Vec<Value>,
        value: &Value,
        properties: &[String],
    ) {
        for property in properties {
            let link = self.follow_link(value, property);
            self.reach_link(reached, found, link);
        }
    }

    fn reach_link(&self, reached: &mut Reached, listed: &mut Vec<Value>, link: Value) {
        for item in items(link) {
            if !item.is_nullish() && self.reach_value(reached, &item) {
                listed.push(item);
            }
        }
    }

    fn reach_value(&self, reached: &mut Reached, value: &Value) -> bool {
        match value {
            Value::Object(id) => reached.objects.insert(id.clone()),
            other => self.keep_distinct(&mut reached.others, other.clone()),
        }
    }

    fn follow_link(&mut self, value: &Value, property: &str) -> Value {
        match value {
            Value::Object(id) => {
                self.track(&NodeKey::property(id, property));
                self.state
                    .property(id, property)
                    .cloned()
                    .unwrap_or(Value::Undefined)
            }
            other => self.read_property(other, property),
        }
    }
}

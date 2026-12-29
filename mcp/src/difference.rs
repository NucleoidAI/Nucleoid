#[cfg(test)]
mod tests;

use std::collections::HashSet;

use indexmap::IndexMap;
use nucleoid::state::State;
use nucleoid::value::ObjectData;
use nucleoid::{ObjectId, Value};
use serde::Serialize;

use crate::names::Names;
use crate::render::{Json, MAX_DEPTH, Renderer};

type Instances<'state> = Vec<(String, &'state ObjectData)>;
type Properties = IndexMap<String, Value>;

#[derive(Debug, Default)]
pub(crate) struct Difference<'state> {
    created: IndexMap<String, Instances<'state>>,
    changed: Vec<(String, &'state Value)>,
    removed: Vec<Value>,
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct Changes {
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    created: IndexMap<String, Json>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    changed: IndexMap<String, Json>,
    #[serde(skip_serializing_if = "Option::is_none")]
    removed: Option<Json>,
}

impl<'state> Difference<'state> {
    #[must_use]
    pub(crate) fn between(before: &State, after: &'state State) -> Self {
        let mut difference = Self {
            removed: removed(before, after).map(Value::String).collect(),
            ..Self::default()
        };
        let mut comparison = Comparison::new(before, after);
        difference.compare_variables(&mut comparison, after);
        difference.compare_instances(&mut comparison, after);
        difference
    }

    #[must_use]
    pub(crate) fn is_empty(&self) -> bool {
        self.created.is_empty() && self.changed.is_empty() && self.removed.is_empty()
    }

    #[must_use]
    pub(crate) fn render(self, renderer: &mut Renderer<'_>) -> Changes {
        Changes {
            created: renderer.entries(self.created, |renderer, _, instances| {
                Json::Object(renderer.entries(instances, Renderer::instance))
            }),
            changed: renderer.entries(self.changed, Renderer::fact),
            removed: (!self.removed.is_empty())
                .then(|| renderer.fact("", &Value::List(self.removed))),
        }
    }

    fn compare_variables<'states>(
        &mut self,
        comparison: &mut Comparison<'states>,
        after: &'state State,
    ) where
        'state: 'states,
    {
        for (name, value) in after.variables() {
            let unchanged = comparison
                .before
                .variable(name)
                .is_some_and(|old| comparison.same(name, old, value));
            if !unchanged && !names_itself(name, value, after) {
                self.changed.push((name.to_owned(), value));
            }
        }
    }

    fn compare_instances<'states>(
        &mut self,
        comparison: &mut Comparison<'states>,
        after: &'state State,
    ) where
        'state: 'states,
    {
        for (class, id, object) in instances(after) {
            let Some(old) = comparison.before.object(id) else {
                let created = self.created.entry(class.to_owned()).or_default();
                created.push((id.as_str().to_owned(), object));
                continue;
            };
            for (property, value) in &object.properties {
                let path = format!("{id}.{property}");
                let unchanged = old
                    .properties
                    .get(property)
                    .is_some_and(|old| comparison.same(&path, old, value));
                if !unchanged {
                    self.changed.push((path, value));
                }
            }
        }
    }
}

pub(crate) fn instances(state: &State) -> impl Iterator<Item = (&str, &ObjectId, &ObjectData)> {
    state.classes().flat_map(move |class| {
        class.instances.iter().filter_map(move |id| {
            let object = state.object(id)?;
            let own = object.class.as_deref() == Some(class.name.as_str());
            own.then_some((class.name.as_str(), id, object))
        })
    })
}

#[must_use]
pub(crate) fn is_instance(id: &ObjectId, state: &State) -> bool {
    state
        .object(id)
        .is_some_and(|object| object.class.is_some())
}

#[must_use]
pub(crate) fn names_itself(name: &str, value: &Value, state: &State) -> bool {
    matches!(value, Value::Object(id) if id.as_str() == name && is_instance(id, state))
}

fn removed(before: &State, after: &State) -> impl Iterator<Item = String> {
    let variables = before
        .variables()
        .filter(|(name, value)| !after.has_variable(name) && !names_itself(name, value, before))
        .map(|(name, _)| name.to_owned());
    let objects = instances(before)
        .filter(|(_, id, _)| !after.has_object(id))
        .map(|(_, id, _)| id.as_str().to_owned());
    variables.chain(objects)
}

#[derive(Debug)]
struct Comparison<'states> {
    before: &'states State,
    after: &'states State,
    old_names: Names<'states>,
    new_names: Names<'states>,
    seen: HashSet<(&'states ObjectId, &'states ObjectId)>,
    depth: usize,
}

impl<'states> Comparison<'states> {
    fn new(before: &'states State, after: &'states State) -> Self {
        Self {
            before,
            after,
            old_names: Names::of(before),
            new_names: Names::of(after),
            seen: HashSet::new(),
            depth: 0,
        }
    }

    fn same(&mut self, name: &str, old: &'states Value, new: &'states Value) -> bool {
        self.seen.clear();
        match (old, new) {
            (Value::Object(a), Value::Object(b))
                if [self.old_names.get(a), self.new_names.get(b)] == [Some(name); 2] =>
            {
                self.contents(a, b)
            }
            _ => self.values(old, new),
        }
    }

    fn values(&mut self, old: &'states Value, new: &'states Value) -> bool {
        match (old, new) {
            (Value::Number(a), Value::Number(b)) if a.is_nan() && b.is_nan() => true,
            (Value::List(a), Value::List(b)) => self.within(|comparison| {
                let mut pairs = a.iter().zip(b);
                a.len() == b.len() && pairs.all(|(one, other)| comparison.values(one, other))
            }),
            (Value::Object(a), Value::Object(b)) => {
                match (self.old_names.get(a), self.new_names.get(b)) {
                    (Some(old_name), Some(new_name)) => old_name == new_name,
                    _ => self.contents(a, b),
                }
            }
            _ => old == new,
        }
    }

    fn contents(&mut self, old: &'states ObjectId, new: &'states ObjectId) -> bool {
        match (self.before.object(old), self.after.object(new)) {
            (Some(a), Some(b)) if a.class.is_none() && b.class.is_none() => {
                !self.seen.insert((old, new))
                    || self.within(|comparison| comparison.properties(&a.properties, &b.properties))
            }
            _ => old == new,
        }
    }

    fn properties(&mut self, old: &'states Properties, new: &'states Properties) -> bool {
        old.len() == new.len()
            && old.iter().all(|(name, value)| {
                new.get(name)
                    .is_some_and(|current| self.values(value, current))
            })
    }

    fn within(&mut self, compare: impl FnOnce(&mut Self) -> bool) -> bool {
        if self.depth == MAX_DEPTH {
            return true;
        }
        self.depth += 1;
        let same = compare(self);
        self.depth -= 1;
        same
    }
}

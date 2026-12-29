use indexmap::IndexMap;
use nucleoid::builtins::date;
use nucleoid::state::State;
use nucleoid::value::{ObjectData, format_number};
use nucleoid::{ObjectId, Value};
use serde::Serialize;
use serde_json::Number;

use crate::names::Names;

pub(crate) const MAX_DEPTH: usize = 32;

const ELLIPSIS: &str = "…";
const REFERENCE: &str = "$ref";
const PUNCTUATION: usize = 4;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    Number(Number),
    Text(String),
    List(Vec<Json>),
    Object(IndexMap<String, Json>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Instances {
    Shown,
    Named,
}

#[derive(Debug)]
pub(crate) struct Renderer<'state> {
    state: &'state State,
    names: Names<'state>,
    left: usize,
    cut: bool,
}

impl<'state> Renderer<'state> {
    #[must_use]
    pub(crate) fn new(state: &'state State, characters: usize) -> Self {
        Self {
            state,
            names: Names::of(state),
            left: characters,
            cut: false,
        }
    }

    #[must_use]
    pub(crate) fn is_cut(&self) -> bool {
        self.cut
    }

    #[must_use]
    pub(crate) fn answer(&mut self, value: &Value) -> Json {
        self.value(value, Instances::Shown, 0)
    }

    #[must_use]
    pub(crate) fn fact(&mut self, name: &str, value: &Value) -> Json {
        if let Value::Object(id) = value
            && self.names.get(id) == Some(name)
            && let Some(object) = self.state.object(id)
        {
            return self.properties(object.properties.iter(), Instances::Named, 0);
        }
        self.value(value, Instances::Named, 0)
    }

    #[must_use]
    pub(crate) fn instance(&mut self, _: &str, object: &ObjectData) -> Json {
        let properties = object
            .properties
            .iter()
            .filter(|(name, _)| name.as_str() != "id");
        self.properties(properties, Instances::Named, 0)
    }

    pub(crate) fn entries<T>(
        &mut self,
        entries: impl IntoIterator<Item = (String, T), IntoIter: ExactSizeIterator>,
        mut render: impl FnMut(&mut Self, &str, T) -> Json,
    ) -> IndexMap<String, Json> {
        let mut entries = entries.into_iter();
        let mut shown = IndexMap::new();
        while self.left > 0 {
            let Some((name, entry)) = entries.next() else {
                return shown;
            };
            self.spend(name.len() + PUNCTUATION);
            let json = render(self, &name, entry);
            shown.insert(name, json);
        }
        if entries.len() > 0 {
            shown.insert(ELLIPSIS.to_owned(), self.more(entries.len()));
        }
        shown
    }

    fn value(&mut self, value: &Value, instances: Instances, depth: usize) -> Json {
        if depth > MAX_DEPTH {
            self.cut = true;
            return Json::Text(ELLIPSIS.to_owned());
        }
        match value {
            Value::Undefined | Value::Null => {
                self.spend(PUNCTUATION);
                Json::Null
            }
            Value::Bool(truth) => {
                self.spend(PUNCTUATION);
                Json::Bool(*truth)
            }
            Value::Number(number) => self.number(*number),
            Value::String(text) => self.text(text),
            Value::List(items) => self.list(items.iter(), instances, depth),
            Value::Object(id) => self.object(id, instances, depth),
            Value::Class(name) => self.class(name, instances, depth),
            Value::Date(millis) => self.text(&date::to_iso_string(*millis)),
            Value::Regex(_) | Value::Function(_) => self.text(&value.to_string()),
        }
    }

    fn number(&mut self, number: f64) -> Json {
        let digits = format_number(number);
        self.spend(digits.len());
        digits
            .parse()
            .map_or_else(|_| Json::Text(digits), Json::Number)
    }

    fn text(&mut self, text: &str) -> Json {
        let length = text.chars().count();
        if length <= self.left {
            self.spend(length + PUNCTUATION);
            return Json::Text(text.to_owned());
        }
        let shown: String = text.chars().take(self.left).collect();
        self.left = 0;
        self.cut = true;
        Json::Text(format!("{shown}{ELLIPSIS} ({length} characters)"))
    }

    fn list<'value>(
        &mut self,
        mut items: impl ExactSizeIterator<Item = &'value Value>,
        instances: Instances,
        depth: usize,
    ) -> Json {
        self.spend(PUNCTUATION);
        let mut shown = Vec::new();
        while self.left > 0 {
            let Some(item) = items.next() else {
                return Json::List(shown);
            };
            shown.push(self.value(item, instances, depth + 1));
        }
        if items.len() > 0 {
            shown.push(self.more(items.len()));
        }
        Json::List(shown)
    }

    fn object(&mut self, id: &ObjectId, instances: Instances, depth: usize) -> Json {
        let Some(object) = self.state.object(id) else {
            return self.reference(id.as_str());
        };
        let name = match object.class {
            Some(_) => Some(id.as_str()),
            None => self.names.get(id),
        };
        let within = match (name, instances) {
            (Some(name), Instances::Named) => return self.reference(name),
            (Some(_), Instances::Shown) => Instances::Named,
            (None, instances) => instances,
        };
        self.properties(object.properties.iter(), within, depth)
    }

    fn class(&mut self, name: &str, instances: Instances, depth: usize) -> Json {
        let (Instances::Shown, Some(class)) = (instances, self.state.class(name)) else {
            return self.text(&format!("class {name}"));
        };
        let population = class.instances.iter().cloned().map(Value::Object);
        let population: Vec<Value> = population.collect();
        self.list(population.iter(), instances, depth)
    }

    fn properties<'value>(
        &mut self,
        properties: impl Iterator<Item = (&'value String, &'value Value)>,
        instances: Instances,
        depth: usize,
    ) -> Json {
        self.spend(PUNCTUATION);
        let known: Vec<(String, &Value)> = properties
            .filter(|(_, value)| !value.is_undefined())
            .map(|(name, value)| (name.clone(), value))
            .collect();
        Json::Object(self.entries(known, |renderer, _, value| {
            renderer.value(value, instances, depth + 1)
        }))
    }

    fn reference(&mut self, name: &str) -> Json {
        self.spend(name.len() + REFERENCE.len() + PUNCTUATION);
        let name = Json::Text(name.to_owned());
        Json::Object(IndexMap::from([(REFERENCE.to_owned(), name)]))
    }

    fn more(&mut self, count: usize) -> Json {
        self.cut = true;
        Json::Text(format!("{ELLIPSIS} {count} more"))
    }

    fn spend(&mut self, characters: usize) {
        self.left = self.left.saturating_sub(characters);
    }
}

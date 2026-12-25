use crate::state::State;
use crate::value::{ObjectData, Value};

pub(super) const MAX_VALUE_LENGTH: usize = 10_000;
const MAX_VALUE_PROPERTIES: usize = 10_000;
const MAX_VALUE_NESTING: usize = 124;
const MAX_CHARACTER_BYTES: usize = 4;
const MIN_VALUE_LENGTH: usize = "[]".len();

#[derive(Debug, Default)]
struct Extent<'value> {
    objects: Option<&'value State>,
    characters: usize,
    properties: usize,
    pending: Vec<(&'value Value, usize)>,
}

#[must_use]
pub(super) fn may_fit(value: &Value) -> bool {
    Extent::default().admits_all(value)
}

#[must_use]
pub(super) fn fits(value: &Value, state: &State) -> bool {
    Extent::reading(state).admits_all(value)
}

impl<'value> Extent<'value> {
    #[must_use]
    fn reading(state: &'value State) -> Self {
        Extent {
            objects: Some(state),
            ..Extent::default()
        }
    }

    #[must_use]
    fn admits_all(mut self, value: &'value Value) -> bool {
        let mut next = Some((value, 0));
        while let Some((current, nesting)) = next {
            if !self.admits(current, nesting) {
                return false;
            }
            next = self.pending.pop();
        }
        true
    }

    #[must_use]
    fn admits(&mut self, value: &'value Value, nesting: usize) -> bool {
        match value {
            Value::List(items) => return self.admits_list(items, nesting),
            Value::Object(id) => match self.objects {
                Some(state) => return self.admits_object(state.object(id), nesting),
                None => self.count_enclosure(0),
            },
            Value::String(text) | Value::Class(text) => self.count_text(text),
            Value::Regex(regex) => self.count_text(regex.as_str()),
            Value::Undefined | Value::Null | Value::Bool(_) => self.characters += "null".len(),
            Value::Number(_) => self.characters += "0.0".len(),
            Value::Date(_) => self.characters += "\"0\"".len(),
            Value::Function(_) => self.characters += "\"[function]\"".len(),
        }
        self.has_room_for(0)
    }

    #[must_use]
    fn admits_list(&mut self, items: &'value [Value], nesting: usize) -> bool {
        self.count_enclosure(items.len());
        if nesting >= MAX_VALUE_NESTING || !self.has_room_for(items.len()) {
            return false;
        }
        let nested = items.iter().map(|item| (item, nesting + 1));
        self.pending.extend(nested);
        true
    }

    #[must_use]
    fn admits_object(&mut self, object: Option<&'value ObjectData>, nesting: usize) -> bool {
        let Some(ObjectData { properties, .. }) = object else {
            return false;
        };
        self.properties += properties.len();
        if nesting >= MAX_VALUE_NESTING || self.properties > MAX_VALUE_PROPERTIES {
            return false;
        }
        let shown = properties
            .iter()
            .filter(|(_, property)| !property.is_undefined());
        self.count_enclosure(shown.clone().count());
        for (name, property) in shown {
            self.count_text(name);
            self.characters += ":".len();
            self.pending.push((property, nesting + 1));
            if !self.has_room_for(0) {
                return false;
            }
        }
        true
    }

    fn count_enclosure(&mut self, members: usize) {
        self.characters += "[]".len() + members.saturating_sub(1) * ",".len();
    }

    fn count_text(&mut self, text: &str) {
        let least = text.len() / MAX_CHARACTER_BYTES;
        self.characters += "\"\"".len();
        self.characters += if least > MAX_VALUE_LENGTH {
            least
        } else {
            text.chars().count()
        };
    }

    #[must_use]
    fn has_room_for(&self, members: usize) -> bool {
        let unread = self.pending.len() + members;
        self.characters + unread * MIN_VALUE_LENGTH <= MAX_VALUE_LENGTH
    }
}

#[cfg(test)]
mod tests;

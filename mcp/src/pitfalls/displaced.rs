#[cfg(test)]
mod tests;

use std::mem::discriminant;

use nucleoid::state::State;
use nucleoid::value::ObjectData;
use nucleoid::{ObjectId, Value};

use super::listed;
use crate::difference::names_itself;

#[derive(Debug)]
struct Displaced {
    name: String,
    property: String,
}

#[must_use]
pub(super) fn note(before: &State, after: &State) -> Option<String> {
    let displaced = displaced(before, after);
    let names = displaced
        .iter()
        .map(|Displaced { name, .. }| format!("`{name}`"));
    let names = listed(names)?;
    let Displaced { name, property } = displaced.first()?;
    Some(format!(
        "No longer the name of its instance: {names}. To change an instance, name its property, as in `{name}.{property} = …`. nucleoid_undo takes this run back."
    ))
}

fn displaced(before: &State, after: &State) -> Vec<Displaced> {
    before
        .variables()
        .filter(|(name, value)| names_itself(name, value, before))
        .filter_map(|(name, _)| {
            let object = after.object(&ObjectId::from(name))?;
            let value = after.variable(name)?;
            if matches!(value, Value::Object(_)) {
                return None;
            }
            Some(Displaced {
                name: name.to_owned(),
                property: likely_property(object, value)?.to_owned(),
            })
        })
        .collect()
}

fn likely_property<'object>(object: &'object ObjectData, value: &Value) -> Option<&'object str> {
    let properties = || {
        let properties = object.properties.iter();
        properties.filter(|(name, _)| name.as_str() != "id")
    };
    properties()
        .find(|(_, held)| discriminant(*held) == discriminant(value))
        .or_else(|| properties().next())
        .map(|(name, _)| name.as_str())
}

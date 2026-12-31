use indexmap::{IndexMap, IndexSet};

use super::State;
use crate::history::{Appended, HistoryKey};
use crate::positioned;
use crate::splice::Splice;
use crate::value::{ObjectData, ObjectId, Value};

impl State {
    pub(crate) fn slot(&self, key: &HistoryKey) -> Option<&Value> {
        slot(&self.variables, &self.objects, key)
    }

    #[must_use]
    pub(crate) fn slot_index(&self, key: &HistoryKey) -> Option<usize> {
        let (values, name) = locate(&self.variables, &self.objects, key)?;
        values.get_index_of(name)
    }

    #[must_use]
    pub(crate) fn move_slot(&mut self, key: &HistoryKey, index: usize) -> Option<usize> {
        let (values, name) = locate_mut(&mut self.variables, &mut self.objects, key)?;
        positioned::relocate(values, name, index)
    }

    #[must_use]
    pub(crate) fn property_slots(&self, id: &ObjectId) -> Vec<HistoryKey> {
        let Some(data) = self.objects.get(id) else {
            return Vec::new();
        };
        data.properties
            .keys()
            .map(|property| HistoryKey::Property(id.clone(), property.clone()))
            .collect()
    }

    pub(crate) fn list(&self, key: &HistoryKey) -> &[Value] {
        match self.slot(key) {
            Some(Value::List(items)) => items,
            _ => &[],
        }
    }

    pub(super) fn current_version(&self, key: &HistoryKey) -> Option<usize> {
        self.histories.get(key)?.current()
    }

    pub(super) fn append_version(&mut self, key: &HistoryKey, value: &Value) -> Option<Appended> {
        let before = slot(&self.variables, &self.objects, key);
        if before.is_some_and(|before| before.same_value(value)) {
            return None;
        }
        let history = self.histories.entry(key.clone()).or_default();
        Some(history.push(before, value))
    }

    pub(super) fn splice_list(
        &mut self,
        key: &HistoryKey,
        splice: Splice<Value>,
    ) -> Option<Appended> {
        if splice.is_empty() {
            return None;
        }
        let (values, name) = locate_mut(&mut self.variables, &mut self.objects, key)?;
        let Some(Value::List(items)) = values.get_mut(name) else {
            return None;
        };
        let history = self.histories.entry(key.clone()).or_default();
        Some(history.splice(items, splice))
    }

    pub(crate) fn seal_unmatched(&mut self, slots: &IndexSet<HistoryKey>) {
        for key in slots {
            let Some(history) = self.histories.get_mut(key) else {
                continue;
            };
            let value = slot(&self.variables, &self.objects, key);
            if value.is_none_or(|value| !history.ends_with(value)) {
                history.seal();
            }
        }
    }

    pub(super) fn seal_histories(&mut self, id: &ObjectId) {
        for key in self.property_slots(id) {
            if let Some(history) = self.histories.get_mut(&key) {
                history.seal();
            }
        }
    }

    pub(super) fn stored_object_mut(&mut self, id: &ObjectId) -> Option<&mut ObjectData> {
        self.objects.get_mut(id)
    }
}

fn slot<'s>(
    variables: &'s IndexMap<String, Value>,
    objects: &'s IndexMap<ObjectId, ObjectData>,
    key: &HistoryKey,
) -> Option<&'s Value> {
    let (values, name) = locate(variables, objects, key)?;
    values.get(name)
}

fn locate<'s, 'k>(
    variables: &'s IndexMap<String, Value>,
    objects: &'s IndexMap<ObjectId, ObjectData>,
    key: &'k HistoryKey,
) -> Option<(&'s IndexMap<String, Value>, &'k str)> {
    match key {
        HistoryKey::Variable(name) => Some((variables, name)),
        HistoryKey::Property(id, property) => Some((&objects.get(id)?.properties, property)),
    }
}

fn locate_mut<'s, 'k>(
    variables: &'s mut IndexMap<String, Value>,
    objects: &'s mut IndexMap<ObjectId, ObjectData>,
    key: &'k HistoryKey,
) -> Option<(&'s mut IndexMap<String, Value>, &'k str)> {
    match key {
        HistoryKey::Variable(name) => Some((variables, name)),
        HistoryKey::Property(id, property) => {
            Some((&mut objects.get_mut(id)?.properties, property))
        }
    }
}

#[cfg(test)]
mod tests;

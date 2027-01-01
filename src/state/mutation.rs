use std::sync::Arc;

use super::ClassData;
use crate::error::{Error, Result};
use crate::graph::{NodeKey, ShapeKey};
use crate::history::{Appended, HistoryKey};
use crate::lang::ast::Function;
use crate::runtime::Runtime;
use crate::splice::Splice;
use crate::stack::Fact;
use crate::value::{ObjectData, ObjectId, Value};

/// Every write to the state.
///
/// Each operation records the before-image and performs the write together,
/// so callers cannot forget the undo entry needed by a later rollback.
///
/// Variables and properties use separate operations because their graph keys
/// differ.
impl Runtime {
    fn keep_held(&mut self, key: &HistoryKey) {
        let state = &self.state;
        self.held.keep(key, || state.slot(key).cloned());
    }

    fn append_version(&mut self, key: &HistoryKey, value: &Value) -> Option<Appended> {
        self.keep_held(key);
        self.state.append_version(key, value)
    }

    fn record_append(&mut self, key: &HistoryKey, appended: Option<Appended>) {
        if let Some(Appended { length, .. }) = appended {
            self.transaction.record_history_append(key, length);
        }
    }

    fn record_replaced(
        &mut self,
        key: &HistoryKey,
        before: Option<Value>,
        appended: Option<Appended>,
    ) {
        let version = appended.and_then(|appended| appended.base);
        self.transaction.record_slot(key, version, || before);
    }

    pub(crate) fn splice_list(&mut self, key: &HistoryKey, splice: Splice<Value>) -> bool {
        self.queue_spliced(key, &splice);
        self.keep_held(key);
        let state = &self.state;
        let version = state.current_version(key);
        self.transaction
            .record_slot(key, version, || state.slot(key).cloned());
        let appended = self.state.splice_list(key, splice);
        self.record_append(key, appended);
        appended.is_some()
    }

    fn remove_history(&mut self, key: HistoryKey) {
        if let Some(history) = self.state.histories.shift_remove(&key) {
            self.transaction.record_history_removal(key, history);
        }
    }

    pub(crate) fn assign(&mut self, name: &str, value: Value) -> bool {
        if let Some(before) = self.state.functions.get(name).cloned() {
            self.transaction.record_function(name, Some(before));
            self.state.functions.shift_remove(name);
        }

        let key = HistoryKey::Variable(name.to_string());
        self.queue_replaced(Fact::Variable(name), &key, &value);
        let appended = self.append_version(&key, &value);
        let before = self.state.variables.insert(name.to_string(), value);
        self.record_replaced(&key, before, appended);
        self.record_append(&key, appended);
        appended.is_some()
    }

    pub(crate) fn ensure_writable(&self, object: &ObjectId) -> Result<()> {
        if self.state.is_read_only(object) {
            return Err(Error::type_error("Enums are read-only"));
        }
        Ok(())
    }

    pub(crate) fn write_property(
        &mut self,
        object: &ObjectId,
        property: &str,
        value: Value,
    ) -> Result<()> {
        self.ensure_writable(object)?;
        let changed = self.assign_property(object, property, value);
        self.propagate_change(Fact::Property(object, property), changed)
    }

    pub(crate) fn assign_property(
        &mut self,
        object: &ObjectId,
        property: &str,
        value: Value,
    ) -> bool {
        debug_assert!(!self.state.is_read_only(object));
        if !self.state.objects.contains_key(object) {
            self.insert_object(object.clone(), ObjectData::new(None));
        }

        let key = HistoryKey::Property(object.clone(), property.to_string());
        self.queue_replaced(Fact::Property(object, property), &key, &value);
        let appended = self.append_version(&key, &value);
        let emptied = appended.is_some() && value.is_undefined();
        let before = self
            .state
            .stored_object_mut(object)
            .and_then(|data| data.properties.insert(property.to_string(), value));
        let added = before.is_none();
        if added {
            self.transaction.record_property_added(object, property);
        } else {
            self.record_replaced(&key, before, appended);
        }
        self.record_append(&key, appended);
        if added {
            self.queue_entries_change(object, Fact::Property(object, property));
        } else if emptied {
            self.queue_name_removal(object, property);
        }
        appended.is_some()
    }

    fn queue_entries_change(&mut self, object: &ObjectId, fact: Fact<'_>) {
        self.queue_shape_change(&ShapeKey::Entries(object.clone()), fact);
    }

    /// `state.delete` for a top-level name, reporting what was there.
    pub(crate) fn remove_variable(&mut self, name: &str) -> Option<Value> {
        let key = HistoryKey::Variable(name.to_string());
        self.keep_held(&key);
        let before = self.state.variables.get(name).cloned();
        self.transaction.record_variable(name, before.clone());
        self.state.variables.shift_remove(name);
        self.remove_history(key);
        self.queue_holding(Fact::Variable(name), before.as_ref(), None);
        before
    }

    /// `state.delete` for a property.
    pub(crate) fn remove_property(&mut self, object: &ObjectId, property: &str) -> Option<Value> {
        debug_assert!(!self.state.is_read_only(object));
        let key = HistoryKey::Property(object.clone(), property.to_string());
        self.keep_held(&key);
        let removed = self
            .state
            .stored_object_mut(object)
            .and_then(|data| data.properties.shift_remove_full(property));
        let before = if let Some((index, _, value)) = removed {
            self.transaction
                .record_property_removed(object, property, index, value.clone());
            self.queue_entries_change(object, Fact::Property(object, property));
            Some(value)
        } else {
            self.transaction.record_property(object, property, None);
            None
        };
        self.remove_history(key);
        self.queue_holding(Fact::Property(object, property), before.as_ref(), None);

        before
    }

    pub(crate) fn insert_object(&mut self, id: ObjectId, data: ObjectData) {
        if self.transaction.needs_object(&id) {
            let before = self.state.objects.get(&id).cloned();
            self.transaction.record_object(&id, before);
        }

        // Initial property maps (object literals and instance IDs) are writes
        // too. Reusing a named identity preserves surviving slots and removes
        // histories only for properties that actually cease to exist.
        let removed: Vec<String> = self.state.object(&id).map_or_else(Vec::new, |before| {
            before
                .properties
                .keys()
                .filter(|property| !data.properties.contains_key(*property))
                .cloned()
                .collect()
        });
        let added = data
            .properties
            .keys()
            .any(|property| self.state.property(&id, property).is_none());
        if added || !removed.is_empty() {
            self.queue_entries_change(&id, Fact::Instance(id.as_str()));
        }
        for property in removed {
            let key = HistoryKey::Property(id.clone(), property);
            self.keep_held(&key);
            self.remove_history(key);
        }
        for (property, value) in &data.properties {
            let key = HistoryKey::Property(id.clone(), property.clone());
            let appended = self.append_version(&key, value);
            self.record_append(&key, appended);
        }
        self.queue_contents(&id, &data);
        self.state.objects.insert(id, data);
    }

    pub(crate) fn remove_object(&mut self, id: &ObjectId) -> Option<ObjectData> {
        let before = self.state.objects.get(id).cloned();
        self.transaction.record_object(id, before.clone());
        self.state.objects.shift_remove(id);
        if let Some(data) = &before {
            for (property, value) in &data.properties {
                let key = HistoryKey::Property(id.clone(), property.clone());
                self.held.keep(&key, || Some(value.clone()));
                self.remove_history(key);
            }
            if !data.properties.is_empty() {
                self.queue_entries_change(id, Fact::Removed(&NodeKey::object(id)));
            }
        }
        before
    }

    pub(crate) fn insert_class(&mut self, name: &str, data: ClassData) {
        if self.transaction.needs_class(name) {
            let before = self.state.classes.get(name).cloned();
            self.transaction.record_class(name, before);
        }

        self.state.classes.insert(name.to_string(), data);
    }

    /// Changes a class in place â€” gaining an instance, or gaining a rule.
    pub(crate) fn update_class(&mut self, name: &str, update: impl FnOnce(&mut ClassData)) {
        if self.transaction.needs_class(name) {
            let before = self.state.classes.get(name).cloned();
            self.transaction.record_class(name, before);
        }

        if let Some(data) = self.state.classes.get_mut(name) {
            update(data);
        }
    }

    pub(crate) fn insert_function(&mut self, name: &str, function: Arc<Function>) {
        if self.state.has_variable(name) {
            self.remove_variable(name);
        }

        let before = self.state.functions.get(name).cloned();
        self.transaction.record_function(name, before);
        self.state.functions.insert(name.to_string(), function);
    }
}

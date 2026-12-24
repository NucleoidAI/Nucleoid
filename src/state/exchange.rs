use std::sync::Arc;

use super::{ClassData, State};
use crate::history::{History, HistoryKey};
use crate::lang::ast::Function;
use crate::positioned::{self, Restore};
use crate::value::{ObjectData, ObjectId, Value};

impl State {
    #[must_use]
    pub(crate) fn exchange_variable(
        &mut self,
        name: &str,
        image: Restore<Value>,
    ) -> Option<Restore<Value>> {
        positioned::exchange(&mut self.variables, name, image)
    }

    #[must_use]
    pub(crate) fn exchange_property(
        &mut self,
        object: &ObjectId,
        property: &str,
        image: Restore<Value>,
    ) -> Option<Restore<Value>> {
        let data = self.objects.get_mut(object)?;
        positioned::exchange(&mut data.properties, property, image)
    }

    #[must_use]
    pub(crate) fn exchange_object(
        &mut self,
        id: &ObjectId,
        image: Restore<ObjectData>,
    ) -> Option<Restore<ObjectData>> {
        positioned::exchange(&mut self.objects, id, image)
    }

    #[must_use]
    pub(crate) fn exchange_class(
        &mut self,
        name: &str,
        image: Restore<ClassData>,
    ) -> Option<Restore<ClassData>> {
        positioned::exchange(&mut self.classes, name, image)
    }

    #[must_use]
    pub(crate) fn exchange_function(
        &mut self,
        name: &str,
        image: Restore<Arc<Function>>,
    ) -> Option<Restore<Arc<Function>>> {
        positioned::exchange(&mut self.functions, name, image)
    }

    #[must_use]
    pub(crate) fn exchange_history(
        &mut self,
        key: &HistoryKey,
        image: Restore<History>,
    ) -> Option<Restore<History>> {
        positioned::exchange(&mut self.histories, key, image)
    }

    #[must_use]
    pub(crate) fn split_history(&mut self, key: &HistoryKey, length: usize) -> Vec<Value> {
        self.histories
            .get_mut(key)
            .map_or_else(Vec::new, |history| history.split_off(length))
    }

    #[must_use]
    pub(crate) fn extend_history(&mut self, key: &HistoryKey, values: Vec<Value>) -> Option<usize> {
        let history = self.histories.get_mut(key)?;
        let length = history.len();
        history.extend(values);
        Some(length)
    }

    #[must_use]
    pub(crate) fn unmark_read_only(&mut self, id: &ObjectId) -> Option<usize> {
        self.read_only.swap_remove_full(id).map(|(index, _)| index)
    }

    #[must_use]
    pub(crate) fn mark_read_only_at(&mut self, id: ObjectId, index: usize) -> bool {
        let (current, inserted) = self.read_only.insert_full(id);
        if inserted {
            self.read_only.swap_indices(index.min(current), current);
        }
        inserted
    }
}

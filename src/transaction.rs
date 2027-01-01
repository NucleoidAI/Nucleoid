mod disturbance;
mod image;
mod origin;
mod undo;

use indexmap::IndexSet;
use std::collections::HashMap;
use std::sync::Arc;

use crate::graph::{Graph, GraphNode, NodeKey, ShapeKey};
use crate::history::{History, HistoryKey};
use crate::lang::ast::Function;
use crate::runtime::Runtime;
use crate::stack::Stack;
use crate::state::{ClassData, State};
use crate::value::{ObjectData, ObjectId, Value};
pub(crate) use disturbance::Watch;
pub(crate) use origin::{Origin, Start};
use undo::{Slot, Undo, VersionRecord, apply};

/// A caught failure must undo its queued effects as well as its writes.
pub(crate) struct Savepoint {
    mark: usize,
    stack: Box<Stack>,
    deleted: IndexSet<NodeKey>,
}

#[derive(Debug)]
pub(crate) struct Recorded(IndexSet<Slot>);

/// An undo log for one `run`. Everything a statement touches is recorded so an
/// exception leaves the state exactly as it was before the run started.
///
/// State and graph writes are logged here. Runtime savepoints also preserve
/// pending propagation and temporary deletion tracking.
///
/// Only the first write to a slot is recorded, except that every addition and
/// removal of a property is recorded so rolling back also restores key order:
/// the first write holds the value the run began with, which is what rolling
/// back has to restore. Later overwrites of the same slot cost nothing, which
/// matters because a class is rewritten once per instance it gains.
#[derive(Debug, Clone, Default)]
pub struct Transaction {
    entries: Vec<Undo>,
    recorded: IndexSet<Slot>,
    active: bool,
    hypotheses: Vec<usize>,
    versions: HashMap<HistoryKey, usize>,
}

impl Transaction {
    #[must_use]
    pub fn new() -> Self {
        Transaction::default()
    }

    pub fn start(&mut self) {
        self.entries.clear();
        self.recorded.clear();
        self.versions.clear();
        self.active = true;
    }

    pub fn commit(&mut self) {
        self.entries.clear();
        self.recorded.clear();
        self.versions.clear();
        self.active = false;
    }

    #[must_use]
    pub(crate) fn commit_and_take(&mut self) -> Self {
        let entries = std::mem::take(&mut self.entries);
        self.commit();
        Transaction {
            entries,
            ..Transaction::default()
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether this slot still needs its before-image kept.
    fn first_write(&mut self, slot: Slot) -> bool {
        self.active && self.recorded.insert(slot)
    }

    /// Whether a before-image is still wanted, so a caller can avoid cloning one
    /// that would be thrown away.
    #[must_use]
    pub fn needs_class(&self, name: &str) -> bool {
        self.active && !self.recorded.contains(&Slot::Class(name.to_string()))
    }

    #[must_use]
    pub fn needs_node(&self, key: &NodeKey) -> bool {
        self.active && !self.recorded.contains(&Slot::Node(key.clone()))
    }

    #[must_use]
    pub fn needs_object(&self, id: &ObjectId) -> bool {
        self.active && !self.recorded.contains(&Slot::Object(id.clone()))
    }

    /// Opens a savepoint. What follows can be undone on its own, which is how a
    /// `try` puts back only what its body changed.
    ///
    /// Slots recorded before the mark are forgotten, so anything written inside
    /// is recorded again with the value it had here.
    pub fn mark(&mut self) -> usize {
        self.recorded = IndexSet::new();
        self.entries.len()
    }

    /// Undoes everything recorded since a mark, leaving earlier entries for the
    /// enclosing transaction.
    pub fn rollback_to(&mut self, mark: usize, state: &mut State, graph: &mut Graph) {
        let slots = self.named_slots(mark, state);
        self.undo_to(mark, state, graph);
        state.seal_unmatched(&slots);
    }

    fn named_slots(&self, mark: usize, state: &State) -> IndexSet<HistoryKey> {
        let entries = self.entries.iter().skip(mark);
        entries.flat_map(|entry| entry.slots(state)).collect()
    }

    fn undo_to(&mut self, mark: usize, state: &mut State, graph: &mut Graph) {
        debug_assert!(mark <= self.entries.len());
        while self.entries.len() > mark {
            let Some(entry) = self.entries.pop() else {
                break;
            };

            self.forget_version(&entry);
            apply(entry, mark, state, graph);
        }

        self.recorded.clear();
    }

    fn forget_version(&mut self, entry: &Undo) {
        if let Undo::Version(VersionRecord { key, earlier, .. }) = entry {
            match earlier {
                Some(earlier) => self.versions.insert(key.clone(), *earlier),
                None => self.versions.remove(key),
            };
        }
    }

    #[must_use]
    pub(crate) fn take_recorded(&mut self) -> Recorded {
        Recorded(std::mem::take(&mut self.recorded))
    }

    pub(crate) fn restore_recorded(&mut self, recorded: Recorded) {
        self.recorded = recorded.0;
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }

    fn begin_hypothesis(&mut self, mark: usize) {
        debug_assert!(mark <= self.entries.len());
        self.hypotheses.push(mark);
    }

    fn end_hypothesis(&mut self, mark: usize) {
        debug_assert_eq!(self.hypotheses.last(), Some(&mark));
        self.hypotheses.pop();
    }

    #[must_use]
    pub(crate) fn hypotheses(&self) -> &[usize] {
        &self.hypotheses
    }

    #[must_use]
    pub(crate) fn origin(&self) -> Option<Origin<'_>> {
        let &mark = self.hypotheses.last()?;
        debug_assert!(mark <= self.entries.len());
        let mut origin = Origin::default();
        for (index, entry) in self.entries.iter().enumerate().skip(mark) {
            origin.record(index, entry);
        }
        Some(origin.settle())
    }

    fn needs_copy(&self, key: &HistoryKey) -> bool {
        self.hypotheses
            .last()
            .is_some_and(|mark| self.versions.get(key).is_none_or(|at| at < mark))
    }

    pub(crate) fn record_slot(
        &mut self,
        key: &HistoryKey,
        version: Option<usize>,
        before: impl FnOnce() -> Option<Value>,
    ) {
        if !self.first_write(Slot::from(key)) {
            return;
        }
        let entry = match version {
            Some(version) => {
                let copy = if self.needs_copy(key) { before() } else { None };
                let earlier = self.versions.insert(key.clone(), self.entries.len());
                Undo::Version(VersionRecord {
                    key: key.clone(),
                    version,
                    copy,
                    earlier,
                })
            }
            None => match key {
                HistoryKey::Variable(name) => Undo::Variable {
                    name: name.clone(),
                    before: before(),
                },
                HistoryKey::Property(object, property) => Undo::Property {
                    object: object.clone(),
                    property: property.clone(),
                    before: before(),
                },
            },
        };
        self.entries.push(entry);
    }

    pub(crate) fn record_history_append(&mut self, key: &HistoryKey, length: usize) {
        if self.active {
            self.entries.push(Undo::HistoryLength {
                key: key.clone(),
                length,
            });
        }
    }

    pub(crate) fn record_history_removal(&mut self, key: HistoryKey, history: History) {
        if self.active {
            self.entries.push(Undo::HistoryRemoved { key, history });
        }
    }

    pub fn record_variable(&mut self, name: &str, before: Option<Value>) {
        if self.first_write(Slot::Variable(name.to_string())) {
            self.entries.push(Undo::Variable {
                name: name.to_string(),
                before,
            });
        }
    }

    pub fn record_property(&mut self, object: &ObjectId, property: &str, before: Option<Value>) {
        if self.first_write(Slot::Property(object.clone(), property.to_string())) {
            self.entries.push(Undo::Property {
                object: object.clone(),
                property: property.to_string(),
                before,
            });
        }
    }

    pub(crate) fn record_property_added(&mut self, object: &ObjectId, property: &str) {
        if self.active {
            self.recorded
                .insert(Slot::Property(object.clone(), property.to_string()));
            self.entries.push(Undo::Property {
                object: object.clone(),
                property: property.to_string(),
                before: None,
            });
        }
    }

    pub(crate) fn record_property_removed(
        &mut self,
        object: &ObjectId,
        property: &str,
        index: usize,
        before: Value,
    ) {
        if self.active {
            self.recorded
                .insert(Slot::Property(object.clone(), property.to_string()));
            self.entries.push(Undo::PropertyRemoved {
                object: object.clone(),
                property: property.to_string(),
                index,
                before,
            });
        }
    }

    pub fn record_object(&mut self, id: &ObjectId, before: Option<ObjectData>) {
        if self.first_write(Slot::Object(id.clone())) {
            self.entries.push(Undo::Object {
                id: id.clone(),
                before,
            });
        }
    }

    pub fn record_class(&mut self, name: &str, before: Option<ClassData>) {
        if self.first_write(Slot::Class(name.to_string())) {
            self.entries.push(Undo::Class {
                name: name.to_string(),
                before,
            });
        }
    }

    pub fn record_function(&mut self, name: &str, before: Option<Arc<Function>>) {
        if self.first_write(Slot::Function(name.to_string())) {
            self.entries.push(Undo::Function {
                name: name.to_string(),
                before,
            });
        }
    }

    /// Records an edge that was just added, so rollback can take it out again.
    pub fn record_dependent_added(&mut self, source: &NodeKey, dependent: &NodeKey) {
        if self.active {
            self.entries.push(Undo::DependentAdded {
                source: source.clone(),
                dependent: dependent.clone(),
            });
        }
    }

    /// Records an edge that was just removed.
    pub fn record_dependent_removed(&mut self, source: &NodeKey, dependent: &NodeKey) {
        if self.active {
            self.entries.push(Undo::DependentRemoved {
                source: source.clone(),
                dependent: dependent.clone(),
            });
        }
    }

    pub fn record_node(&mut self, key: &NodeKey, before: Option<GraphNode>) {
        if self.first_write(Slot::Node(key.clone())) {
            self.entries.push(Undo::Node {
                key: key.clone(),
                before,
            });
        }
    }

    pub(crate) fn record_shape_dependent_added(&mut self, source: &ShapeKey, dependent: &NodeKey) {
        if self.active {
            self.entries.push(Undo::ShapeDependentAdded {
                source: source.clone(),
                dependent: dependent.clone(),
            });
        }
    }

    pub(crate) fn record_shape_dependent_removed(
        &mut self,
        source: &ShapeKey,
        dependent: &NodeKey,
    ) {
        if self.active {
            self.entries.push(Undo::ShapeDependentRemoved {
                source: source.clone(),
                dependent: dependent.clone(),
            });
        }
    }

    pub fn rollback(&mut self, state: &mut State, graph: &mut Graph) {
        self.rollback_to(0, state, graph);
        debug_assert!(self.versions.is_empty());
        self.active = false;
    }
}

impl Runtime {
    pub(crate) fn savepoint(&mut self) -> Savepoint {
        Savepoint {
            mark: self.transaction.mark(),
            stack: Box::new(self.stack.clone()),
            deleted: self.deleted.clone(),
        }
    }

    #[must_use]
    pub(crate) fn has_changed_since(&self, savepoint: &Savepoint) -> bool {
        self.transaction.len() > savepoint.mark
    }

    pub(crate) fn rollback_to(&mut self, savepoint: Savepoint) {
        let mut stack = savepoint.stack;
        stack.keep_count_of(&self.stack);
        self.restore(savepoint.mark, *stack, savepoint.deleted);
    }

    fn restore(&mut self, mark: usize, stack: Stack, deleted: IndexSet<NodeKey>) {
        self.transaction
            .undo_to(mark, &mut self.state, &mut self.graph);
        self.stack = stack;
        self.deleted = deleted;
    }

    pub(crate) fn hypothesis_savepoint(&mut self) -> Savepoint {
        let savepoint = self.savepoint();
        self.transaction.begin_hypothesis(savepoint.mark);
        savepoint
    }

    pub(crate) fn rollback_hypothesis(&mut self, savepoint: Savepoint) {
        self.transaction.end_hypothesis(savepoint.mark);
        self.rollback_wholly(savepoint);
    }

    pub(crate) fn rollback_wholly(&mut self, savepoint: Savepoint) {
        self.restore(savepoint.mark, *savepoint.stack, savepoint.deleted);
    }
}

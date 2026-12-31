use std::sync::Arc;

use super::image::Image;
use crate::graph::{Graph, GraphNode, NodeKey, ShapeKey};
use crate::history::{History, HistoryKey};
use crate::lang::ast::{Function, VersionSelector};
use crate::state::{ClassData, State};
use crate::value::{ObjectData, ObjectId, Value};

/// The previous contents of one slot, recorded before it was overwritten.
#[derive(Debug, Clone)]
pub(super) enum Undo {
    Version(VersionRecord),
    /// An append needs only a length, not a copy of all retained values.
    HistoryLength {
        key: HistoryKey,
        length: usize,
    },
    /// Move deleted histories into the log, so delete/recreate and nested
    /// savepoints restore the original lifetime without copying its values.
    HistoryRemoved {
        key: HistoryKey,
        history: History,
    },
    Variable {
        name: String,
        before: Option<Value>,
    },
    Property {
        object: ObjectId,
        property: String,
        before: Option<Value>,
    },
    PropertyRemoved {
        object: ObjectId,
        property: String,
        index: usize,
        before: Value,
    },
    Object {
        id: ObjectId,
        before: Option<ObjectData>,
    },
    Class {
        name: String,
        before: Option<ClassData>,
    },
    Function {
        name: String,
        before: Option<Arc<Function>>,
    },
    Node {
        key: NodeKey,
        before: Option<GraphNode>,
    },
    /// One edge, undone on its own. Recording the whole node instead would copy
    /// its list of dependents, which is what a widely-read name accumulates.
    DependentAdded {
        source: NodeKey,
        dependent: NodeKey,
    },
    DependentRemoved {
        source: NodeKey,
        dependent: NodeKey,
    },
    ShapeDependentAdded {
        source: ShapeKey,
        dependent: NodeKey,
    },
    ShapeDependentRemoved {
        source: ShapeKey,
        dependent: NodeKey,
    },
    Image(Image),
}

#[derive(Debug, Clone)]
pub(super) struct VersionRecord {
    pub(super) key: HistoryKey,
    pub(super) version: usize,
    pub(super) copy: Option<Value>,
    pub(super) earlier: Option<usize>,
}

impl VersionRecord {
    pub(super) fn is_superseded(&self, mark: usize, state: &State) -> bool {
        self.earlier.is_some_and(|earlier| earlier >= mark) && state.slot(&self.key).is_some()
    }

    pub(super) fn into_slot(self, state: &State) -> Option<(HistoryKey, Value)> {
        let VersionRecord {
            key, version, copy, ..
        } = self;
        let before = copy
            .or_else(|| state.version(&key, VersionSelector::Index(version)))
            .or_else(|| state.slot(&key).cloned())?;
        Some((key, before))
    }
}

impl Undo {
    pub(super) fn slots(&self, state: &State) -> Vec<HistoryKey> {
        match self {
            Undo::Version(VersionRecord { key, .. })
            | Undo::HistoryLength { key, .. }
            | Undo::HistoryRemoved { key, .. } => vec![key.clone()],
            Undo::Variable { name, .. } => vec![HistoryKey::Variable(name.clone())],
            Undo::Property {
                object, property, ..
            }
            | Undo::PropertyRemoved {
                object, property, ..
            } => vec![HistoryKey::Property(object.clone(), property.clone())],
            Undo::Object { id, .. } => state.property_slots(id),
            Undo::Image(image) => image.slots(state),
            Undo::Class { .. }
            | Undo::Function { .. }
            | Undo::Node { .. }
            | Undo::DependentAdded { .. }
            | Undo::DependentRemoved { .. }
            | Undo::ShapeDependentAdded { .. }
            | Undo::ShapeDependentRemoved { .. } => Vec::new(),
        }
    }
}

/// Identifies one slot, so an overwritten slot is recorded once however often it is written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Slot {
    Variable(String),
    Property(ObjectId, String),
    Object(ObjectId),
    Class(String),
    Function(String),
    Node(NodeKey),
}

impl From<&HistoryKey> for Slot {
    fn from(key: &HistoryKey) -> Self {
        match key {
            HistoryKey::Variable(name) => Slot::Variable(name.clone()),
            HistoryKey::Property(id, property) => Slot::Property(id.clone(), property.clone()),
        }
    }
}

pub(super) fn apply(entry: Undo, mark: usize, state: &mut State, graph: &mut Graph) {
    match entry {
        Undo::Version(record) if record.is_superseded(mark, state) => {}
        Undo::Version(record) => {
            if let Some((key, before)) = record.into_slot(state) {
                state.restore_slot(key, before);
            }
        }
        Undo::HistoryLength { key, length } => state.truncate_history(&key, length),
        Undo::HistoryRemoved { key, history } => state.restore_history(key, history),
        Undo::Variable { name, before } => state.restore_variable(name, before),
        Undo::Property {
            object,
            property,
            before,
        } => state.restore_property(&object, property, before),
        Undo::PropertyRemoved {
            object,
            property,
            index,
            before,
        } => state.restore_removed_property(&object, property, index, before),
        Undo::Object { id, before } => state.restore_object(id, before),
        Undo::Class { name, before } => state.restore_class(name, before),
        Undo::Function { name, before } => state.restore_function(name, before),
        Undo::Node { key, before } => match before {
            Some(node) => {
                graph.insert(node);
            }
            None => {
                graph.remove(&key);
            }
        },
        Undo::DependentAdded { source, dependent } => {
            if let Some(node) = graph.get_mut(&source) {
                node.dependents.shift_remove(&dependent);
            }
        }
        Undo::DependentRemoved { source, dependent } => {
            if let Some(node) = graph.get_mut(&source) {
                node.dependents.insert(dependent);
            }
        }
        Undo::ShapeDependentAdded { source, dependent } => {
            graph.remove_shape_dependency(&source, &dependent);
        }
        Undo::ShapeDependentRemoved { source, dependent } => {
            graph.add_shape_dependency(&source, &dependent);
        }
        Undo::Image(image) => {
            let _: Option<Undo> = image.exchange(state, graph);
        }
    }
}

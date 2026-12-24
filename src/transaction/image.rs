use std::sync::Arc;

use super::Transaction;
use super::undo::Undo;
use crate::graph::{Graph, GraphNode, NodeKey, ShapeKey, ShapePlace};
use crate::history::{History, HistoryKey};
use crate::lang::ast::Function;
use crate::positioned::{Positioned, Restore};
use crate::state::{ClassData, State};
use crate::value::{ObjectData, ObjectId, Value};

#[derive(Debug, Clone)]
pub(super) enum Image {
    Variable {
        name: String,
        image: Restore<Value>,
    },
    Property {
        object: ObjectId,
        property: String,
        image: Restore<Value>,
    },
    Object {
        id: ObjectId,
        image: Restore<ObjectData>,
    },
    ReadOnly {
        id: ObjectId,
        index: usize,
    },
    Writable {
        id: ObjectId,
    },
    Class {
        name: String,
        image: Restore<ClassData>,
    },
    Function {
        name: String,
        image: Restore<Arc<Function>>,
    },
    History {
        key: HistoryKey,
        image: Restore<History>,
    },
    HistoryTail {
        key: HistoryKey,
        values: Vec<Value>,
    },
    Node(NodeImage),
    Dependent {
        source: NodeKey,
        dependent: NodeKey,
        index: usize,
    },
    ShapeDependent {
        source: ShapeKey,
        dependent: NodeKey,
        place: ShapePlace,
    },
}

#[derive(Debug, Clone)]
pub(super) enum NodeImage {
    Insert(GraphNode),
    Remove(NodeKey),
    Place(Positioned<GraphNode>),
}

impl NodeImage {
    fn new(key: NodeKey, image: Restore<GraphNode>) -> Self {
        match image {
            Restore::Insert(node) => NodeImage::Insert(node),
            Restore::Remove => NodeImage::Remove(key),
            Restore::Place(node) => NodeImage::Place(node),
        }
    }

    fn into_parts(self) -> (NodeKey, Restore<GraphNode>) {
        match self {
            NodeImage::Insert(node) => (node.key.clone(), Restore::Insert(node)),
            NodeImage::Remove(key) => (key, Restore::Remove),
            NodeImage::Place(node) => (node.value.key.clone(), Restore::Place(node)),
        }
    }
}

impl From<Image> for Undo {
    fn from(image: Image) -> Self {
        Undo::Image(image)
    }
}

impl Image {
    pub(super) fn exchange(self, state: &mut State, graph: &mut Graph) -> Option<Undo> {
        match self {
            Image::Variable { name, image } => put_variable(state, name, image),
            Image::Property {
                object,
                property,
                image,
            } => put_property(state, object, property, image),
            Image::Object { id, image } => put_object(state, id, image),
            Image::ReadOnly { id, index } => mark_read_only(state, id, index),
            Image::Writable { id } => unmark_read_only(state, id),
            Image::Class { name, image } => put_class(state, name, image),
            Image::Function { name, image } => put_function(state, name, image),
            Image::History { key, image } => put_history(state, key, image),
            Image::HistoryTail { key, values } => extend_history(state, key, values),
            Image::Node(image) => put_node(graph, image),
            Image::Dependent {
                source,
                dependent,
                index,
            } => place_dependent(graph, source, dependent, index),
            Image::ShapeDependent {
                source,
                dependent,
                place,
            } => place_shape_dependency(graph, source, dependent, place),
        }
    }
}

impl Transaction {
    #[must_use]
    pub fn rollback_undoable(&mut self, state: &mut State, graph: &mut Graph) -> Transaction {
        self.entries.shrink_to_fit();
        let mut undo = Transaction::default();
        undo.entries.reserve(self.entries.len());
        while let Some(entry) = self.entries.pop() {
            undo.exchange(entry, state, graph);
        }

        self.recorded.clear();
        self.active = false;
        undo
    }

    fn exchange(&mut self, entry: Undo, state: &mut State, graph: &mut Graph) {
        let inverse = match entry {
            Undo::Image(image) => image.exchange(state, graph),
            Undo::HistoryLength { key, length: 0 } => put_history(state, key, Restore::Remove),
            Undo::HistoryLength { key, length } => split_history(state, key, length),
            Undo::HistoryRemoved { key, history } => {
                put_history(state, key, Restore::Insert(history))
            }
            Undo::Variable { name, before } => put_variable(state, name, before.into()),
            Undo::Property {
                object,
                property,
                before,
            } => put_property(state, object, property, before.into()),
            Undo::PropertyRemoved {
                object,
                property,
                index,
                before,
            } => {
                let image = Restore::Place(Positioned {
                    index,
                    value: before,
                });
                put_property(state, object, property, image)
            }
            Undo::Object { id, before: None } => return self.remove_object(state, id),
            Undo::Object {
                id,
                before: Some(data),
            } => put_object(state, id, Restore::Insert(data)),
            Undo::Class { name, before } => put_class(state, name, before.into()),
            Undo::Function { name, before } => put_function(state, name, before.into()),
            Undo::Node { key, before: None } => return self.remove_node(graph, key),
            Undo::Node {
                before: Some(node), ..
            } => put_node(graph, NodeImage::Insert(node)),
            Undo::DependentAdded { source, dependent } => take_dependent(graph, source, dependent),
            Undo::DependentRemoved { source, dependent } => add_dependent(graph, source, dependent),
            Undo::ShapeDependentAdded { source, dependent } => {
                take_shape_dependency(graph, source, dependent)
            }
            Undo::ShapeDependentRemoved { source, dependent } => {
                add_shape_dependency(graph, source, dependent)
            }
        };
        self.entries.extend(inverse);
    }

    fn remove_object(&mut self, state: &mut State, id: ObjectId) {
        self.entries
            .extend(put_object(state, id.clone(), Restore::Remove));
        self.entries.extend(unmark_read_only(state, id));
    }

    fn remove_node(&mut self, graph: &mut Graph, key: NodeKey) {
        let sources: Vec<ShapeKey> = graph.shape_dependencies(&key).cloned().collect();
        for source in sources {
            self.entries
                .extend(take_shape_dependency(graph, source, key.clone()));
        }

        self.entries.extend(put_node(graph, NodeImage::Remove(key)));
    }
}

fn put_variable(state: &mut State, name: String, image: Restore<Value>) -> Option<Undo> {
    let inverse = state.exchange_variable(&name, image)?;
    Some(
        Image::Variable {
            name,
            image: inverse,
        }
        .into(),
    )
}

fn put_property(
    state: &mut State,
    object: ObjectId,
    property: String,
    image: Restore<Value>,
) -> Option<Undo> {
    let inverse = state.exchange_property(&object, &property, image)?;
    Some(
        Image::Property {
            object,
            property,
            image: inverse,
        }
        .into(),
    )
}

fn put_object(state: &mut State, id: ObjectId, image: Restore<ObjectData>) -> Option<Undo> {
    let inverse = state.exchange_object(&id, image)?;
    Some(Image::Object { id, image: inverse }.into())
}

fn mark_read_only(state: &mut State, id: ObjectId, index: usize) -> Option<Undo> {
    state
        .mark_read_only_at(id.clone(), index)
        .then(|| Image::Writable { id }.into())
}

fn unmark_read_only(state: &mut State, id: ObjectId) -> Option<Undo> {
    let index = state.unmark_read_only(&id)?;
    Some(Image::ReadOnly { id, index }.into())
}

fn put_class(state: &mut State, name: String, image: Restore<ClassData>) -> Option<Undo> {
    let inverse = state.exchange_class(&name, image)?;
    Some(
        Image::Class {
            name,
            image: inverse,
        }
        .into(),
    )
}

fn put_function(state: &mut State, name: String, image: Restore<Arc<Function>>) -> Option<Undo> {
    let inverse = state.exchange_function(&name, image)?;
    Some(
        Image::Function {
            name,
            image: inverse,
        }
        .into(),
    )
}

fn put_history(state: &mut State, key: HistoryKey, image: Restore<History>) -> Option<Undo> {
    let inverse = state.exchange_history(&key, image)?;
    Some(
        Image::History {
            key,
            image: inverse,
        }
        .into(),
    )
}

fn split_history(state: &mut State, key: HistoryKey, length: usize) -> Option<Undo> {
    let values = state.split_history(&key, length);
    (!values.is_empty()).then(|| Image::HistoryTail { key, values }.into())
}

fn extend_history(state: &mut State, key: HistoryKey, values: Vec<Value>) -> Option<Undo> {
    let length = state.extend_history(&key, values)?;
    debug_assert!(length > 0);
    Some(Undo::HistoryLength { key, length })
}

fn put_node(graph: &mut Graph, image: NodeImage) -> Option<Undo> {
    let (key, image) = image.into_parts();
    let inverse = graph.exchange_node(&key, image)?;
    Some(Image::Node(NodeImage::new(key, inverse)).into())
}

fn take_dependent(graph: &mut Graph, source: NodeKey, dependent: NodeKey) -> Option<Undo> {
    let index = graph.take_dependent(&source, &dependent)?;
    Some(
        Image::Dependent {
            source,
            dependent,
            index,
        }
        .into(),
    )
}

fn place_dependent(
    graph: &mut Graph,
    source: NodeKey,
    dependent: NodeKey,
    index: usize,
) -> Option<Undo> {
    graph
        .place_dependent(&source, dependent.clone(), index)
        .then(|| Undo::DependentAdded { source, dependent })
}

fn add_dependent(graph: &mut Graph, source: NodeKey, dependent: NodeKey) -> Option<Undo> {
    graph
        .add_dependent(&source, dependent.clone())
        .then(|| Undo::DependentAdded { source, dependent })
}

fn take_shape_dependency(graph: &mut Graph, source: ShapeKey, dependent: NodeKey) -> Option<Undo> {
    let place = graph.take_shape_dependency(&source, &dependent)?;
    Some(
        Image::ShapeDependent {
            source,
            dependent,
            place,
        }
        .into(),
    )
}

fn place_shape_dependency(
    graph: &mut Graph,
    source: ShapeKey,
    dependent: NodeKey,
    place: ShapePlace,
) -> Option<Undo> {
    graph
        .place_shape_dependency(&source, &dependent, place)
        .then(|| Undo::ShapeDependentAdded { source, dependent })
}

fn add_shape_dependency(graph: &mut Graph, source: ShapeKey, dependent: NodeKey) -> Option<Undo> {
    graph
        .add_shape_dependency(&source, &dependent)
        .then(|| Undo::ShapeDependentAdded { source, dependent })
}

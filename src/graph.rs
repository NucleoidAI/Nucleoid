mod assigners;
mod exchange;
mod reach;
mod ruled;
mod writes;

use indexmap::{IndexMap, IndexSet};
use std::collections::BTreeSet;
use std::fmt;

use crate::lang::ast::generator::generate_all;
use crate::lang::ast::{Expr, Stmt};
use crate::nuc::Nuc;
use crate::positioned::Removal;
use crate::value::ObjectId;
pub(crate) use assigners::{Assigners, Targets};
pub(crate) use exchange::ShapePlace;
pub(crate) use ruled::Ruled;
pub(crate) use writes::{Callee, Population, WHOLE_READS, Write, Writes};

const DEFINITION: &str = "def ";

/// The name a statement is filed under in the dependency graph.
///
/// Key formatting lives in the constructors below so that two spellings of
/// the same thing collapse onto one node.
///
/// Variables and functions use their own name, properties use
/// `<object id>.<property>`, a class uses `$<name>`, and control-flow
/// statements use their rendered source, numbered from the second rule that
/// renders alike and qualified by the instance whose rules they belong to.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeKey(String);

impl NodeKey {
    /// A top-level name: `a`.
    pub fn variable(name: impl Into<String>) -> Self {
        NodeKey(name.into())
    }

    /// A named function: `f`. The same shape as a variable, deliberately — a
    /// call depends on the name, however that name came to be defined.
    pub fn function(name: impl Into<String>) -> Self {
        NodeKey(name.into())
    }

    /// A property of one object: `person1.age`.
    #[must_use]
    pub fn property(object: &ObjectId, property: &str) -> Self {
        NodeKey(format!("{object}.{property}"))
    }

    /// A type: `$Person`. Reading the instances of a class depends on this, so
    /// creating or deleting an instance wakes whatever counted them.
    #[must_use]
    pub fn class(name: &str) -> Self {
        NodeKey(format!("${name}"))
    }

    /// One instance, under its own id.
    #[must_use]
    pub fn object(id: &ObjectId) -> Self {
        NodeKey(id.to_string())
    }

    /// A standing condition: `if(a>1)`, or `if(a>1)@person1` for the copy that
    /// belongs to one instance.
    #[must_use]
    pub fn conditional(condition: &Expr, instance: Option<&ObjectId>) -> Self {
        NodeKey(qualify(conditional_name(condition), instance))
    }

    #[must_use]
    pub(crate) fn event(condition: &Expr, instance: Option<&ObjectId>) -> Self {
        NodeKey(qualify(event_name(condition), instance))
    }

    #[must_use]
    pub(crate) fn numbered(name: &str, ordinal: usize, instance: Option<&ObjectId>) -> Self {
        NodeKey(qualify(numbered(name, ordinal), instance))
    }

    /// A standing block, keyed by the source of its statements.
    #[must_use]
    pub fn block(statements: &[Stmt], instance: Option<&ObjectId>) -> Self {
        NodeKey(qualify(
            format!("block({})", generate_all(statements)),
            instance,
        ))
    }

    #[must_use]
    pub(crate) fn from_name(name: &str) -> Self {
        NodeKey(name.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub(crate) fn property_name(&self) -> Option<&str> {
        self.0.rsplit_once('.').map(|(_, property)| property)
    }

    #[must_use]
    pub(crate) fn is_class(&self) -> bool {
        self.0.starts_with('$') && self.property_name().is_none()
    }

    pub(crate) fn owners(&self) -> impl Iterator<Item = NodeKey> {
        let ends = self.0.rmatch_indices('.').map(|(end, _)| end);
        ends.filter_map(|end| self.0.get(..end))
            .map(NodeKey::from_name)
    }
}

#[must_use]
pub(crate) fn conditional_name(condition: &Expr) -> String {
    format!("if({condition})")
}

#[must_use]
pub(crate) fn event_name(condition: &Expr) -> String {
    format!("when({condition})")
}

#[must_use]
pub(crate) fn numbered(name: &str, ordinal: usize) -> String {
    match ordinal {
        0 | 1 => name.to_owned(),
        _ => format!("{name}#{ordinal}"),
    }
}

/// A statement applied to every instance of a class needs one node per
/// instance, or they would overwrite each other.
fn qualify(key: String, instance: Option<&ObjectId>) -> String {
    match instance {
        Some(instance) => format!("{key}@{instance}"),
        None => key,
    }
}

impl fmt::Display for NodeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Graph structure observed by a reasoning expression, separately from values.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ShapeKey {
    /// A node's declaration, dependencies, dependents, or presence.
    Node(NodeKey),
    /// The membership of the model, excluding pending nodes and observers.
    Model,
    Entries(ObjectId),
}

impl ShapeKey {
    #[must_use]
    pub(crate) fn definition(name: &str) -> Self {
        ShapeKey::Node(NodeKey(format!("{DEFINITION}{name}")))
    }

    #[must_use]
    pub(crate) fn is_definition(&self) -> bool {
        matches!(self, ShapeKey::Node(NodeKey(key)) if key.starts_with(DEFINITION))
    }

    pub(crate) fn observes_graph(&self) -> bool {
        match self {
            ShapeKey::Node(_) => !self.is_definition(),
            ShapeKey::Model => true,
            ShapeKey::Entries(_) => false,
        }
    }
}

impl fmt::Display for ShapeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShapeKey::Node(key) => key.fmt(f),
            ShapeKey::Model => f.write_str("model"),
            ShapeKey::Entries(object) => write!(f, "{{...{object}}}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    /// A placeholder for something referenced before it was defined.
    Pending,
    Variable,
    Property,
    Object,
    Class,
    Function,
    If,
    Block,
    When,
}

impl NodeKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            NodeKind::Pending => "pending",
            NodeKind::Variable => "variable",
            NodeKind::Property => "property",
            NodeKind::Object => "object",
            NodeKind::Class => "class",
            NodeKind::Function => "function",
            NodeKind::If => "if",
            NodeKind::Block => "block",
            NodeKind::When => "when",
        }
    }
}

impl fmt::Display for NodeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A statement filed in the graph, together with the edges that decide when it
/// is re-evaluated.
///
/// `node` holds the runnable statement rather than its source, avoiding
/// recompilation on every propagation.
#[derive(Debug, Clone)]
pub struct GraphNode {
    pub key: NodeKey,
    pub kind: NodeKind,
    pub node: Option<Nuc>,
    /// The instance a class-level declaration was instantiated for.
    pub instance: Option<ObjectId>,
    pub dependencies: IndexSet<NodeKey>,
    pub dependents: IndexSet<NodeKey>,
    pub sequence: u64,
}

impl GraphNode {
    #[must_use]
    pub fn new(key: NodeKey, kind: NodeKind, sequence: u64) -> Self {
        GraphNode {
            key,
            kind,
            node: None,
            instance: None,
            dependencies: IndexSet::new(),
            dependents: IndexSet::new(),
            sequence,
        }
    }

    /// Whether this node's statement reads `source` only at fixed history
    /// positions of its own class receiver, so that edge is a fixed anchor.
    pub(crate) fn anchors_on(&self, source: &NodeKey) -> bool {
        self.node.as_ref().is_some_and(|nuc| nuc.anchors_on(source))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Graph {
    nodes: IndexMap<NodeKey, GraphNode>,
    shape_dependencies: IndexMap<NodeKey, IndexSet<ShapeKey>>,
    shape_dependents: IndexMap<ShapeKey, IndexSet<NodeKey>>,
    name_readers: IndexMap<ObjectId, IndexSet<u64>>,
    assigners: Option<Box<Assigners>>,
    placed: BTreeSet<ObjectId>,
    sequence: u64,
}

impl Graph {
    #[must_use]
    pub fn new() -> Self {
        Graph::default()
    }

    pub fn next_sequence(&mut self) -> u64 {
        self.sequence += 1;
        self.sequence
    }

    /// The node filed under a key, if there is one.
    #[must_use]
    pub fn retrieve(&self, key: &NodeKey) -> Option<&GraphNode> {
        self.nodes.get(key)
    }

    pub fn get_mut(&mut self, key: &NodeKey) -> Option<&mut GraphNode> {
        self.nodes.get_mut(key)
    }

    #[must_use]
    pub fn contains(&self, key: &NodeKey) -> bool {
        self.nodes.contains_key(key)
    }

    pub fn insert(&mut self, node: GraphNode) -> Option<GraphNode> {
        if let Some(assigners) = &mut self.assigners {
            if let Some(previous) = self.nodes.get(&node.key) {
                assigners.forget(previous);
            }
            assigners.note(&node);
        }
        self.refile(node)
    }

    pub(crate) fn refile(&mut self, node: GraphNode) -> Option<GraphNode> {
        self.nodes.insert(node.key.clone(), node)
    }

    pub(crate) fn assigners(&mut self) -> &Assigners {
        let nodes = self.nodes.values();
        self.assigners
            .get_or_insert_with(|| Box::new(Assigners::of(nodes)))
    }

    #[must_use]
    pub(crate) fn has_assigners(&self) -> bool {
        self.assigners.is_some()
    }

    pub(crate) fn mentioning(&self, name: &str) -> impl Iterator<Item = &NodeKey> {
        let assigners = self.assigners.iter();
        let statements = assigners.flat_map(move |assigners| assigners.mentioning(name));
        statements.filter(|statement| !self.is_observer(statement))
    }

    pub(crate) fn calling(&self, callee: &Callee) -> impl Iterator<Item = &NodeKey> {
        let assigners = self.assigners.iter();
        let statements = assigners.flat_map(move |assigners| assigners.calling(callee));
        statements.filter(|statement| !self.is_observer(statement))
    }

    pub(crate) fn may_assign(&self, key: &NodeKey) -> bool {
        let mut assigners = self.assigners.iter();
        assigners.any(|assigners| assigners.assigning(key).next().is_some())
            || self.may_assign_anything()
    }

    pub(crate) fn may_assign_anything(&self) -> bool {
        let mut assigners = self.assigners.iter();
        assigners.any(|assigners| assigners.anywhere().next().is_some())
    }

    pub(crate) fn observed_rules(&self) -> impl Iterator<Item = &ShapeKey> {
        self.shape_dependents
            .keys()
            .filter(|shape| shape.ruled().is_some())
    }

    pub fn remove(&mut self, key: &NodeKey) -> Option<GraphNode> {
        let sources: Vec<ShapeKey> = self.shape_dependencies(key).cloned().collect();
        for source in sources {
            self.remove_shape_dependency(&source, key);
        }
        self.forget_assigner(key);

        self.nodes.shift_remove(key)
    }

    /// Empties the graph, keeping the sequence counter so that keys filed after
    /// a clear still sort after the ones before it.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.shape_dependencies.clear();
        self.shape_dependents.clear();
        self.name_readers.clear();
        self.assigners = None;
        self.placed.clear();
    }

    fn forget_assigner(&mut self, key: &NodeKey) {
        if let (Some(assigners), Some(node)) = (&mut self.assigners, self.nodes.get(key)) {
            assigners.forget(node);
        }
    }

    pub fn keys(&self) -> impl Iterator<Item = &NodeKey> {
        self.nodes.keys()
    }

    /// Every statement filed in the graph, in the order the keys were first
    /// created. This is the logic graph: what the runtime knows, and what it
    /// will re-evaluate when something changes.
    pub fn nodes(&self) -> impl Iterator<Item = &GraphNode> {
        self.nodes.values()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Structural dependencies do not join the model's ordinary value edges.
    pub fn shape_dependencies(&self, key: &NodeKey) -> impl Iterator<Item = &ShapeKey> {
        self.shape_dependencies.get(key).into_iter().flatten()
    }

    pub(crate) fn shape_dependents(&self, source: &ShapeKey) -> impl Iterator<Item = &NodeKey> {
        self.shape_dependents.get(source).into_iter().flatten()
    }

    pub(crate) fn note_name_reader(&mut self, object: ObjectId, declaration: u64) {
        self.name_readers
            .entry(object)
            .or_default()
            .insert(declaration);
    }

    #[must_use]
    pub(crate) fn is_name_reader(&self, object: &ObjectId, key: &NodeKey) -> bool {
        self.name_readers
            .get(object)
            .zip(self.nodes.get(key))
            .is_some_and(|(declarations, node)| declarations.contains(&node.sequence))
    }

    pub(crate) fn add_shape_dependency(&mut self, source: &ShapeKey, target: &NodeKey) -> bool {
        let added = self
            .shape_dependents
            .entry(source.clone())
            .or_default()
            .insert(target.clone());

        if added {
            self.note_place(source);
            self.shape_dependencies
                .entry(target.clone())
                .or_default()
                .insert(source.clone());
        }

        added
    }

    pub(crate) fn remove_shape_dependency(&mut self, source: &ShapeKey, target: &NodeKey) -> bool {
        let removed = self
            .shape_dependents
            .get_mut(source)
            .is_some_and(|dependents| dependents.shift_remove(target));

        if removed {
            if self
                .shape_dependents
                .get(source)
                .is_some_and(IndexSet::is_empty)
            {
                match source.removal() {
                    Removal::Shift => self.shape_dependents.shift_remove(source),
                    Removal::Swap => self.shape_dependents.swap_remove(source),
                };
                self.forget_place(source);
            }

            if let Some(dependencies) = self.shape_dependencies.get_mut(target) {
                dependencies.shift_remove(source);
                if dependencies.is_empty() {
                    self.shape_dependencies.shift_remove(target);
                }
            }
        }

        removed
    }

    pub(crate) fn is_observer(&self, key: &NodeKey) -> bool {
        self.shape_dependencies
            .get(key)
            .is_some_and(|sources| sources.iter().any(ShapeKey::observes_graph))
            || self
                .nodes
                .get(key)
                .and_then(|node| node.node.as_ref())
                .is_some_and(crate::reasoning::is_reasoning)
    }
}

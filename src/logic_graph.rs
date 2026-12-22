use std::fmt::{self, Display, Formatter};

use indexmap::IndexSet;
use nucleoid::Runtime;
use nucleoid::graph::{Graph, NodeKey, ShapeKey};

const NAME: &str = "logic graph";

/// Prints what the runtime is holding: every statement it tracks and what each
/// one waits on.
pub(super) fn print(runtime: &Runtime) {
    let graph = &runtime.graph;
    println!("\nlogic graph ({} nodes)", graph.len());

    for node in graph.nodes() {
        println!("  {} [{}]", node.key, node.kind);

        if !node.dependencies.is_empty() {
            let names: Vec<String> = node.dependencies.iter().map(NodeKey::to_string).collect();
            println!("    reads    {}", names.join(", "));
        }

        let observations: Vec<String> = graph
            .shape_dependencies(&node.key)
            .map(ToString::to_string)
            .collect();
        if !observations.is_empty() {
            println!("    observes {}", observations.join(", "));
        }

        if !node.dependents.is_empty() {
            let names: Vec<String> = node.dependents.iter().map(NodeKey::to_string).collect();
            println!("    updates  {}", names.join(", "));
        }
    }
}

pub(super) fn print_dot(runtime: &Runtime) {
    println!("{}", dot(runtime));
}

#[must_use]
pub(super) fn dot(runtime: &Runtime) -> impl Display {
    Digraph::new(&runtime.graph)
}

#[derive(Debug)]
struct Digraph<'graph> {
    graph: &'graph Graph,
    extras: IndexSet<Extra<'graph>>,
    edges: Vec<Edge>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Extra<'graph> {
    Key(&'graph NodeKey),
    Shape(&'graph ShapeKey),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Id {
    Node(usize),
    Extra(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Relation {
    Updates,
    Observes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Edge {
    from: Id,
    to: Id,
    relation: Relation,
}

impl<'graph> Digraph<'graph> {
    #[must_use]
    fn new(graph: &'graph Graph) -> Self {
        let mut ids = Ids {
            nodes: graph.keys().collect(),
            extras: IndexSet::new(),
        };
        let mut edges = Vec::new();
        for (index, node) in graph.nodes().enumerate() {
            for shape in graph.shape_dependencies(&node.key) {
                edges.push(Edge {
                    from: ids.for_shape(shape),
                    to: Id::Node(index),
                    relation: Relation::Observes,
                });
            }
            for dependent in &node.dependents {
                edges.push(Edge {
                    from: Id::Node(index),
                    to: ids.for_key(dependent),
                    relation: Relation::Updates,
                });
            }
        }
        Self {
            graph,
            extras: ids.extras,
            edges,
        }
    }
}

#[derive(Debug)]
struct Ids<'graph> {
    nodes: IndexSet<&'graph NodeKey>,
    extras: IndexSet<Extra<'graph>>,
}

impl<'graph> Ids<'graph> {
    #[must_use]
    fn for_key(&mut self, key: &'graph NodeKey) -> Id {
        match self.nodes.get_index_of(key) {
            Some(index) => Id::Node(index),
            None => self.for_extra(Extra::Key(key)),
        }
    }

    #[must_use]
    fn for_shape(&mut self, shape: &'graph ShapeKey) -> Id {
        match shape {
            ShapeKey::Node(key) => self.for_key(key),
            ShapeKey::Model | ShapeKey::Entries(_) => self.for_extra(Extra::Shape(shape)),
        }
    }

    #[must_use]
    fn for_extra(&mut self, extra: Extra<'graph>) -> Id {
        Id::Extra(self.extras.insert_full(extra).0)
    }
}

impl Display for Digraph<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        use fmt::Write as _;

        writeln!(formatter, "digraph {} {{", Quoted(NAME))?;
        let mut label = String::new();
        for (index, node) in self.graph.nodes().enumerate() {
            label.clear();
            write!(label, "{} [{}]", node.key, node.kind)?;
            writeln!(
                formatter,
                "  {} [label={}]",
                Id::Node(index),
                Quoted(&label)
            )?;
        }
        for (index, extra) in self.extras.iter().enumerate() {
            label.clear();
            write!(label, "{extra}")?;
            writeln!(
                formatter,
                "  {} [label={}, style=dashed]",
                Id::Extra(index),
                Quoted(&label)
            )?;
        }
        for edge in &self.edges {
            write!(formatter, "  {} -> {}", edge.from, edge.to)?;
            match edge.relation {
                Relation::Updates => formatter.write_char('\n')?,
                Relation::Observes => formatter.write_str(" [style=dashed]\n")?,
            }
        }
        formatter.write_char('}')
    }
}

impl Display for Extra<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(key) => key.fmt(formatter),
            Self::Shape(shape) => shape.fmt(formatter),
        }
    }
}

impl Display for Id {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Node(index) => write!(formatter, "n{index}"),
            Self::Extra(index) => write!(formatter, "x{index}"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Quoted<'text>(&'text str);

impl Display for Quoted<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        use fmt::Write as _;

        formatter.write_char('"')?;
        let mut characters = self.0.chars();
        while let Some(character) = characters.next() {
            match escape(character, characters.as_str()) {
                Some(escaped) => formatter.write_str(escaped)?,
                None => formatter.write_char(character)?,
            }
        }
        formatter.write_char('"')
    }
}

#[must_use]
fn escape(character: char, rest: &str) -> Option<&'static str> {
    match character {
        '\\' => Some(r"\\"),
        '"' => Some(r#"\""#),
        '\n' => Some(r"\n"),
        '\r' => Some("&#13;"),
        '&' if begins_reference(rest) => Some("&amp;"),
        _ => None,
    }
}

#[must_use]
fn begins_reference(rest: &str) -> bool {
    let after = rest.trim_start_matches(|character: char| {
        character.is_ascii_alphanumeric() || character == '#'
    });
    after.len() < rest.len() && after.starts_with(';')
}

#[cfg(test)]
mod tests;

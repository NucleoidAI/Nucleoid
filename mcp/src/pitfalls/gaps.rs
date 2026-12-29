#[cfg(test)]
mod tests;

use std::collections::HashSet;

use indexmap::{IndexMap, IndexSet};
use nucleoid::graph::{Graph, GraphNode, NodeKey, NodeKind};
use nucleoid::state::State;
use nucleoid::{ObjectId, Value};

use super::listed;
use crate::difference::instances;
use crate::names::Names;

const ANONYMOUS: char = ':';
const CLASS: char = '$';
const WHY: &str = ".why`";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Read {
    name: NodeKey,
    reader: NodeKey,
    declaration: u64,
}

#[derive(Debug)]
pub(crate) struct Gaps {
    unset: IndexSet<Read>,
    null: IndexSet<Read>,
}

impl Gaps {
    #[must_use]
    pub(crate) fn of(graph: &Graph, state: &State) -> Self {
        let mut gaps = Self {
            unset: IndexSet::new(),
            null: IndexSet::new(),
        };
        for node in graph.nodes() {
            let readers = node.dependents.iter().filter_map(|key| graph.retrieve(key));
            match value_of(node, state) {
                Some(value) if value.is_nullish() => {
                    let readers = readers.filter(|reader| is_null(reader, state));
                    gaps.null.extend(readers.map(|reader| read(node, reader)));
                }
                None if node.kind == NodeKind::Pending => {
                    let readers = readers.filter(|reader| reads_unset(node, reader, state));
                    gaps.unset.extend(readers.map(|reader| read(node, reader)));
                }
                _ => {}
            }
        }
        gaps
    }

    #[must_use]
    pub(crate) fn unset_note(&self, before: &Self, state: &State) -> Option<String> {
        let names = Names::of(state);
        let mut groups: IndexMap<String, IndexSet<&str>> = IndexMap::new();
        let mut is_known = true;
        for read in self.unset.difference(&before.unset) {
            let path = read.name.as_str();
            is_known &= is_set_elsewhere(path, state);
            if let Some(general) = general_name(path, state, &names) {
                groups.entry(general).or_default().insert(path);
            }
        }
        let reads = groups.iter().map(|(general, paths)| shown(general, paths));
        let reads: Vec<String> = reads.collect();
        let mut note = format!(
            "Read, but not set: {}. A name that is not set reads as null, without an error.",
            listed(&reads)?
        );
        if reads.iter().any(|read| read.ends_with(WHY)) {
            note.push_str(" `why` stands in front of what it explains, as in `why hall.temp`.");
        } else if !is_known {
            note.push_str(" Check the spelling.");
        }
        Some(note)
    }

    #[must_use]
    pub(crate) fn null_note(&self, before: &Self, state: &State) -> Option<String> {
        let reads = listed(self.null_since(before, state))?;
        Some(format!(
            "Null, because a null was read: {reads}. A rule that reads null gives null. `??` puts a value in its place, as in `(r.temp ?? 0)` or `(p.parents ?? [])`."
        ))
    }

    fn null_since(&self, before: &Self, state: &State) -> Vec<String> {
        let names = Names::of(state);
        let unset = self.unset.difference(&before.unset);
        let null: Vec<&Read> = self.null.difference(&before.null).collect();
        if null
            .iter()
            .all(|read| owner(&read.name) == owner(&read.reader))
        {
            return Vec::new();
        }
        let explained: HashSet<&NodeKey> = unset
            .chain(null.iter().copied())
            .map(|read| &read.reader)
            .collect();
        let mut groups: IndexMap<_, [IndexSet<&str>; 2]> = IndexMap::new();
        for read in null {
            if explained.contains(&read.name) {
                continue;
            }
            let paths = [read.reader.as_str(), read.name.as_str()];
            let [Some(reader), Some(name)] = paths.map(|path| general_name(path, state, &names))
            else {
                continue;
            };
            let group = groups.entry([reader, name]).or_default();
            for (known, path) in group.iter_mut().zip(paths) {
                known.insert(path);
            }
        }
        groups
            .iter()
            .map(|([reader, name], [reader_paths, name_paths])| {
                let reader = shown(reader, reader_paths);
                let name = shown(name, name_paths);
                format!("{reader} reads {name}")
            })
            .collect()
    }
}

fn read(node: &GraphNode, reader: &GraphNode) -> Read {
    Read {
        name: node.key.clone(),
        reader: reader.key.clone(),
        declaration: reader.sequence,
    }
}

fn reads_unset(node: &GraphNode, reader: &GraphNode, state: &State) -> bool {
    let path = node.key.as_str();
    !path.starts_with(CLASS) && (path.contains('.') || is_null(reader, state))
}

fn is_set_elsewhere(path: &str, state: &State) -> bool {
    path.rsplit_once('.').is_some_and(|(_, property)| {
        instances(state).any(|(_, _, object)| object.properties.contains_key(property))
    })
}

fn owner(key: &NodeKey) -> &str {
    let path = key.as_str();
    path.rsplit_once('.').map_or(path, |(owner, _)| owner)
}

fn value_of<'state>(node: &GraphNode, state: &'state State) -> Option<&'state Value> {
    if !matches!(
        node.kind,
        NodeKind::Variable | NodeKind::Property | NodeKind::Pending
    ) {
        return None;
    }
    let path = node.key.as_str();
    match path.rsplit_once('.') {
        Some((owner, property)) => state.property(&ObjectId::from(owner), property),
        None => state.variable(path),
    }
}

fn is_null(node: &GraphNode, state: &State) -> bool {
    value_of(node, state).is_some_and(Value::is_nullish)
}

fn general_name(path: &str, state: &State, names: &Names<'_>) -> Option<String> {
    let Some((owner, property)) = path.rsplit_once('.') else {
        return Some(path.to_owned());
    };
    let owner = ObjectId::from(owner);
    let object = state.object(&owner)?;
    let name = object.class.as_deref().or_else(|| names.get(&owner));
    Some(format!("{}.{property}", name.unwrap_or_default()))
}

fn shown(general: &str, paths: &IndexSet<&str>) -> String {
    match paths.first() {
        Some(path) if paths.len() == 1 && !path.contains(ANONYMOUS) => format!("`{path}`"),
        _ => format!("`{general}`"),
    }
}

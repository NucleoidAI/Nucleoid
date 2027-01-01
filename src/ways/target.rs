use indexmap::IndexSet;

use crate::graph::NodeKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct Target(usize);

#[derive(Debug, Default)]
pub(super) struct Targets(IndexSet<Vec<NodeKey>>);

impl Targets {
    #[must_use]
    pub(super) fn of(&mut self, path: Vec<NodeKey>) -> Target {
        Target(self.0.insert_full(path).0)
    }

    #[must_use]
    pub(super) fn path(&self, target: Target) -> &[NodeKey] {
        self.0.get_index(target.0).map_or(&[], Vec::as_slice)
    }
}

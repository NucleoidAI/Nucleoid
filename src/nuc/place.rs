use indexmap::IndexMap;

use crate::graph::NodeKey;
use crate::lang::ast::{Expr, Stmt};
use crate::nuc::Nuc;
use crate::runtime::Runtime;
use crate::state::DeclarationKey;
use crate::value::ObjectId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Earlier {
    Restated,
    Superseded,
    Kept,
}

#[derive(Debug)]
pub(super) struct Placement {
    pub(super) key: NodeKey,
    pub(super) superseded: Vec<NodeKey>,
}

#[must_use]
pub(super) fn same_condition(one: &Expr, other: &Expr) -> bool {
    one == other || (holds_nan(one) && format!("{one:?}") == format!("{other:?}"))
}

fn holds_nan(condition: &Expr) -> bool {
    let itself = condition;
    condition != itself
}

impl Runtime {
    pub(super) fn find_place(
        &self,
        name: &str,
        instance: Option<&ObjectId>,
        judge: impl Fn(&Nuc) -> Earlier,
    ) -> Placement {
        let mut restated = None;
        let mut free = None;
        let mut superseded = Vec::new();
        let mut next = 1;
        for (key, rule) in self.places(name, instance) {
            match rule.map(&judge) {
                None => free = free.or(Some(key)),
                Some(Earlier::Restated) => restated = restated.or(Some(key)),
                Some(Earlier::Superseded) => {
                    superseded.push(key.clone());
                    free = free.or(Some(key));
                }
                Some(Earlier::Kept) => {}
            }
            next += 1;
        }
        let key = restated
            .or(free)
            .unwrap_or_else(|| NodeKey::numbered(name, next, instance));
        superseded.retain(|place| *place != key);
        Placement { key, superseded }
    }

    fn places<'r>(
        &'r self,
        name: &'r str,
        instance: Option<&'r ObjectId>,
    ) -> impl Iterator<Item = (NodeKey, Option<&'r Nuc>)> {
        (1..=self.graph.len()).map_while(move |ordinal| {
            let key = NodeKey::numbered(name, ordinal, instance);
            let node = self.graph.retrieve(&key)?;
            Some((key, node.node.as_ref()))
        })
    }

    pub(super) fn declaration_key(
        &self,
        class: &str,
        name: &str,
        holds: impl Fn(&Stmt) -> bool,
    ) -> DeclarationKey {
        let declared = self.state.class(class).map(|data| &data.declarations);
        let count = declared.map_or(0, IndexMap::len);
        for ordinal in 1..=count {
            let key = DeclarationKey::numbered(name, ordinal);
            let held = declared.and_then(|declarations| declarations.get(&key));
            if held.is_none_or(|declaration| holds(&declaration.statement)) {
                return key;
            }
        }
        DeclarationKey::numbered(name, count + 1)
    }
}

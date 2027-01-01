use std::collections::BTreeSet;

use super::{Graph, GraphNode, NodeKey, NodeKind, ShapeKey};
use crate::positioned::Removal;
use crate::value::ObjectId;

const AFTER_ALL_OTHERS: u64 = 1 << 63;
const ASKING: &str = "ways()";
const ANYWHERE: &str = "*";
const ANY_OBJECT: &str = "*.";
const STRUCTURE: &str = "graph()";
const PROPERTIES: &str = "properties()";
const ABSENT: &str = "absent()";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ruled<'k> {
    Slot(&'k str),
    Property(&'k str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reserved {
    Rules,
    Readers,
    Value,
    Place,
    Ways,
}

impl Reserved {
    #[must_use]
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "rules" => Some(Reserved::Rules),
            "readers" => Some(Reserved::Readers),
            "value" => Some(Reserved::Value),
            "place" => Some(Reserved::Place),
            "ways" => Some(Reserved::Ways),
            _ => None,
        }
    }

    #[must_use]
    fn as_str(self) -> &'static str {
        match self {
            Reserved::Rules => "rules",
            Reserved::Readers => "readers",
            Reserved::Value => "value",
            Reserved::Place => "place",
            Reserved::Ways => "ways",
        }
    }

    #[must_use]
    fn of(self, place: &str) -> ShapeKey {
        self.key("", place)
    }

    #[must_use]
    fn named(self, property: &str) -> ShapeKey {
        self.key(ANY_OBJECT, property)
    }

    #[must_use]
    fn key(self, owner: &str, name: &str) -> ShapeKey {
        ShapeKey::Node(NodeKey([self.as_str(), "(", owner, name, ")"].concat()))
    }
}

impl NodeKey {
    #[must_use]
    pub(crate) fn structure() -> Self {
        NodeKey(STRUCTURE.to_owned())
    }

    #[must_use]
    fn ground(ground: &str, object: Option<&ObjectId>) -> Self {
        let object = object.map_or(ANYWHERE, ObjectId::as_str);
        NodeKey(format!("{ground}{object}"))
    }

    #[must_use]
    pub(crate) fn properties_of(object: Option<&ObjectId>) -> Self {
        NodeKey::ground(PROPERTIES, object)
    }

    #[must_use]
    pub(crate) fn absent_from(object: Option<&ObjectId>) -> Self {
        NodeKey::ground(ABSENT, object)
    }

    #[must_use]
    pub(crate) fn absence(&self) -> Option<Self> {
        let object = self.0.strip_prefix(PROPERTIES)?;
        Some(NodeKey(format!("{ABSENT}{object}")))
    }

    #[must_use]
    pub(crate) fn is_ground(&self) -> bool {
        let mut grounds = [STRUCTURE, PROPERTIES, ABSENT].into_iter();
        grounds.any(|ground| self.0.starts_with(ground))
    }
}

impl ShapeKey {
    #[must_use]
    pub(crate) fn ground(&self) -> Option<NodeKey> {
        match self {
            ShapeKey::Entries(object) => Some(NodeKey::properties_of(Some(object))),
            ShapeKey::Node(_) | ShapeKey::Model => {
                let is_structure = self.reserved().is_none() && !self.is_definition();
                is_structure.then(NodeKey::structure)
            }
        }
    }

    #[must_use]
    pub(crate) fn rules_of(slot: &NodeKey) -> Self {
        Reserved::Rules.of(slot.as_str())
    }

    #[must_use]
    pub(crate) fn rules_named(property: &str) -> Self {
        Reserved::Rules.named(property)
    }

    #[must_use]
    pub(crate) fn rules_anywhere() -> Self {
        Reserved::Rules.of(ANYWHERE)
    }

    #[must_use]
    pub(crate) fn place_of(object: &ObjectId) -> Self {
        Reserved::Place.of(object.as_str())
    }

    #[must_use]
    pub(crate) fn value_of(slot: &NodeKey) -> Self {
        Reserved::Value.of(slot.as_str())
    }

    #[must_use]
    pub(crate) fn readers_of(slot: &NodeKey) -> Self {
        Reserved::Readers.of(slot.as_str())
    }

    #[must_use]
    pub(crate) fn readers_named(property: &str) -> Self {
        Reserved::Readers.named(property)
    }

    #[must_use]
    pub(crate) fn readers_anywhere() -> Self {
        Reserved::Readers.of(ANYWHERE)
    }

    #[must_use]
    pub(crate) fn asking() -> Self {
        ShapeKey::Node(NodeKey(ASKING.to_owned()))
    }

    #[must_use]
    pub(crate) fn first_query() -> Self {
        Reserved::Rules.of(ASKING)
    }

    #[must_use]
    pub(crate) fn ruled(&self) -> Option<Ruled<'_>> {
        let Some((Reserved::Rules, place)) = self.reserved() else {
            return None;
        };
        Some(match place.strip_prefix(ANY_OBJECT) {
            Some(property) => Ruled::Property(property),
            None => Ruled::Slot(place),
        })
    }

    #[must_use]
    fn placed(&self) -> Option<&str> {
        let Some((Reserved::Place, object)) = self.reserved() else {
            return None;
        };
        Some(object)
    }

    #[must_use]
    pub(super) fn slot(&self) -> Option<&str> {
        match self.reserved()? {
            (Reserved::Rules, place) => (!place.starts_with(ANY_OBJECT)).then_some(place),
            (Reserved::Readers | Reserved::Value, place) => Some(place),
            (Reserved::Place | Reserved::Ways, _) => None,
        }
    }

    #[must_use]
    pub(crate) fn place(&self) -> Option<&str> {
        match self {
            ShapeKey::Node(key) => {
                let place = self.slot().or_else(|| self.placed());
                Some(place.unwrap_or(key.as_str()))
            }
            ShapeKey::Entries(object) => Some(object.as_str()),
            ShapeKey::Model => None,
        }
    }

    #[must_use]
    pub(super) fn removal(&self) -> Removal {
        if self.reserved().is_some() {
            Removal::Swap
        } else {
            Removal::Shift
        }
    }

    #[must_use]
    fn reserved(&self) -> Option<(Reserved, &str)> {
        let ShapeKey::Node(NodeKey(text)) = self else {
            return None;
        };
        let (name, place) = text.strip_suffix(')')?.split_once('(')?;
        Some((Reserved::from_name(name)?, place))
    }
}

impl GraphNode {
    #[must_use]
    pub(crate) fn last_turn(&self) -> u64 {
        if self.kind == NodeKind::When {
            self.sequence | AFTER_ALL_OTHERS
        } else {
            self.sequence
        }
    }
}

impl Graph {
    pub(super) fn note_place(&mut self, source: &ShapeKey) {
        if let Some(object) = source.placed() {
            self.placed.insert(ObjectId::from(object));
        }
    }

    pub(super) fn forget_place(&mut self, source: &ShapeKey) {
        if let Some(object) = source.placed() {
            self.placed.remove(&ObjectId::from(object));
        }
    }

    pub(crate) fn placed(&self) -> &BTreeSet<ObjectId> {
        &self.placed
    }

    #[must_use]
    pub(crate) fn is_observed(&self, source: &ShapeKey) -> bool {
        self.shape_dependents(source).next().is_some()
    }

    #[must_use]
    pub(crate) fn has_queries(&self) -> bool {
        self.is_observed(&ShapeKey::asking())
    }

    #[must_use]
    pub(crate) fn turn_of(&self, statement: &NodeKey) -> Option<u64> {
        let node = self.nodes.get(statement)?;
        if self.has_assigners() && self.asks_ways(statement) {
            Some(node.sequence | AFTER_ALL_OTHERS)
        } else {
            Some(node.sequence)
        }
    }

    #[must_use]
    pub(crate) fn asks_ways(&self, statement: &NodeKey) -> bool {
        let sources = self.shape_dependencies.get(statement);
        sources.is_some_and(|sources| sources.contains(&ShapeKey::asking()))
    }
}

#[cfg(test)]
mod tests;

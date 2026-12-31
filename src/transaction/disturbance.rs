use super::Transaction;
use super::undo::{Undo, VersionRecord};
use crate::history::HistoryKey;
use crate::state::State;
use crate::value::{Newcomers, ObjectId};

#[derive(Debug, Clone, Copy)]
pub(crate) enum Disturbed<'t> {
    Named(&'t str),
    Object(&'t ObjectId),
    Property(&'t ObjectId, &'t str),
}

impl Disturbed<'_> {
    #[must_use]
    pub(crate) fn describe(self, state: &State) -> String {
        let known = |object| state.name_of(object).unwrap_or(object.as_str());
        match self {
            Disturbed::Named(name) => name.to_owned(),
            Disturbed::Object(object) => known(object).to_owned(),
            Disturbed::Property(object, property) => format!("{}.{property}", known(object)),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Watch {
    seen: usize,
    newcomers: Newcomers,
}

impl Watch {
    fn disturbed<'t>(&self, entry: &'t Undo) -> Option<Disturbed<'t>> {
        match entry {
            Undo::Version(VersionRecord { key, .. })
            | Undo::HistoryLength { key, .. }
            | Undo::HistoryRemoved { key, .. } => match key {
                HistoryKey::Variable(name) => Some(Disturbed::Named(name)),
                HistoryKey::Property(object, property) => self.property(object, property),
            },
            Undo::Property {
                object, property, ..
            }
            | Undo::PropertyRemoved {
                object, property, ..
            } => self.property(object, property),
            Undo::Object { id, .. } => {
                (!self.newcomers.include(id)).then_some(Disturbed::Object(id))
            }
            Undo::Variable { name, .. }
            | Undo::Class { name, .. }
            | Undo::Function { name, .. } => Some(Disturbed::Named(name)),
            Undo::Node { key, .. } => Some(Disturbed::Named(key.as_str())),
            Undo::DependentAdded { dependent, .. }
            | Undo::DependentRemoved { dependent, .. }
            | Undo::ShapeDependentAdded { dependent, .. }
            | Undo::ShapeDependentRemoved { dependent, .. } => {
                Some(Disturbed::Named(dependent.as_str()))
            }
            Undo::Image(_) => None,
        }
    }

    fn property<'t>(&self, object: &'t ObjectId, property: &'t str) -> Option<Disturbed<'t>> {
        (!self.newcomers.include(object)).then_some(Disturbed::Property(object, property))
    }
}

impl Transaction {
    #[must_use]
    pub(crate) fn watch(&mut self) -> Watch {
        Watch {
            seen: self.mark(),
            newcomers: Newcomers::from_now(),
        }
    }

    #[must_use]
    pub(crate) fn disturbance(&self, watch: &mut Watch) -> Option<Disturbed<'_>> {
        debug_assert!(watch.seen <= self.entries.len());
        let fresh = self.entries.get(watch.seen..).unwrap_or_default();
        watch.seen = self.entries.len();
        fresh.iter().find_map(|entry| watch.disturbed(entry))
    }
}

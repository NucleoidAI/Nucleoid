use std::borrow::Cow;

use crate::graph::{NodeKey, NodeKind};
use crate::state::State;
use crate::value::{ObjectId, Value};

#[derive(Debug, Clone, Copy)]
pub(crate) enum Fact<'name> {
    Variable(&'name str),
    Property(&'name ObjectId, &'name str),
    Instance(&'name str),
    Removed(&'name NodeKey),
    Unvalued(&'name NodeKey),
}

impl<'name> Fact<'name> {
    #[must_use]
    pub(crate) fn filed(
        key: &'name NodeKey,
        kind: NodeKind,
        instance: Option<&'name ObjectId>,
    ) -> Self {
        match kind {
            NodeKind::Variable => Fact::Variable(key.as_str()),
            NodeKind::Object => Fact::Instance(key.as_str()),
            NodeKind::Property => instance
                .and_then(|object| {
                    let name = key.as_str().strip_prefix(object.as_str())?;
                    Some(Fact::Property(object, name.strip_prefix('.')?))
                })
                .unwrap_or(Fact::Unvalued(key)),
            NodeKind::Pending
            | NodeKind::Class
            | NodeKind::Function
            | NodeKind::If
            | NodeKind::When
            | NodeKind::Block => Fact::Unvalued(key),
        }
    }

    #[must_use]
    pub(crate) fn node(self) -> NodeKey {
        match self {
            Fact::Variable(name) => NodeKey::variable(name),
            Fact::Property(object, name) => NodeKey::property(object, name),
            Fact::Instance(id) => NodeKey::object(&ObjectId::from(id)),
            Fact::Removed(key) | Fact::Unvalued(key) => key.clone(),
        }
    }

    #[must_use]
    pub(crate) fn value(self, state: &State) -> Option<Cow<'_, Value>> {
        match self {
            Fact::Variable(name) => Some(value_or_null(state.variable(name))),
            Fact::Property(object, name) => Some(value_or_null(state.property(object, name))),
            Fact::Instance(id) => Some(Cow::Owned(Value::Object(ObjectId::from(id)))),
            Fact::Removed(_) => Some(Cow::Owned(Value::Null)),
            Fact::Unvalued(_) => None,
        }
    }
}

#[must_use]
fn value_or_null(held: Option<&Value>) -> Cow<'_, Value> {
    held.map_or(Cow::Owned(Value::Null), Cow::Borrowed)
}

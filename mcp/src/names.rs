use std::collections::HashMap;

use nucleoid::state::State;
use nucleoid::{ObjectId, Value};

#[derive(Debug)]
pub(crate) struct Names<'state>(HashMap<&'state ObjectId, &'state str>);

impl<'state> Names<'state> {
    #[must_use]
    pub(crate) fn of(state: &'state State) -> Self {
        let mut names = HashMap::new();
        for (name, value) in state.variables() {
            if let Value::Object(id) = value
                && state
                    .object(id)
                    .is_some_and(|object| object.class.is_none())
            {
                names.entry(id).or_insert(name);
            }
        }
        Self(names)
    }

    #[must_use]
    pub(crate) fn get(&self, id: &ObjectId) -> Option<&'state str> {
        self.0.get(id).copied()
    }
}

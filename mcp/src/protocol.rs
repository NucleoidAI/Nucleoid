use std::borrow::Cow;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entry {
    pub(crate) code: String,
    pub(crate) time: u64,
    pub(crate) objects: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Request<'journal> {
    Rebuild(Cow<'journal, [Entry]>),
    Run(Run),
    State { world: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Run {
    pub(crate) world: String,
    pub(crate) new: bool,
    pub(crate) code: String,
    pub(crate) time: u64,
    pub(crate) twin: Option<String>,
    pub(crate) guided: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Reply {
    pub(crate) text: String,
    pub(crate) failed: bool,
    pub(crate) entry: Option<Entry>,
}

impl Reply {
    #[must_use]
    pub(crate) fn told(text: String) -> Self {
        Self {
            text,
            failed: false,
            entry: None,
        }
    }

    #[must_use]
    pub(crate) fn refused(text: String) -> Self {
        Self {
            text,
            failed: true,
            entry: None,
        }
    }
}

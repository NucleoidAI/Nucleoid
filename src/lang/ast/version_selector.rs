/// Literal, oldest-first selectors for an actual storage slot's history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionSelector {
    Index(usize),
    First,
    Last,
    Previous,
}

impl VersionSelector {
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "first" => Some(Self::First),
            "last" => Some(Self::Last),
            "previous" => Some(Self::Previous),
            _ => None,
        }
    }

    pub(crate) fn is_fixed(self) -> bool {
        matches!(self, Self::Index(_) | Self::First)
    }
}

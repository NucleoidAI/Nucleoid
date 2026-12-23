use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Maximize,
    Minimize,
}

impl Direction {
    pub(crate) const ALL: [Self; 2] = [Self::Maximize, Self::Minimize];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Direction::Maximize => "maximize",
            Direction::Minimize => "minimize",
        }
    }

    #[must_use]
    pub(crate) fn better(self) -> Ordering {
        match self {
            Direction::Maximize => Ordering::Greater,
            Direction::Minimize => Ordering::Less,
        }
    }
}

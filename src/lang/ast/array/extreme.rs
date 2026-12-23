use crate::lang::ast::Direction;
use crate::lang::ast::operator::compare;
use crate::value::Value;

#[must_use]
pub(super) fn is_unordered(key: &Value) -> bool {
    compare(key, key).is_none()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unordered;

#[derive(Debug)]
pub(crate) struct Extreme<T> {
    direction: Direction,
    kept: Option<(T, Value)>,
}

impl<T> Extreme<T> {
    #[must_use]
    pub(crate) fn new(direction: Direction) -> Self {
        Extreme {
            direction,
            kept: None,
        }
    }

    pub(crate) fn offer(&mut self, item: T, key: Value) -> Result<(), Unordered> {
        if is_unordered(&key) {
            return Err(Unordered);
        }
        let better = self.direction.better();
        if self
            .kept
            .as_ref()
            .is_none_or(|(_, kept)| compare(&key, kept) == Some(better))
        {
            self.kept = Some((item, key));
        }
        Ok(())
    }

    #[must_use]
    pub(crate) fn into_item(self) -> Option<T> {
        self.kept.map(|(item, _)| item)
    }
}

#[cfg(test)]
mod tests;

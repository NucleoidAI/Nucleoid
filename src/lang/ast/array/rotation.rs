use crate::error::{Error, Result};
use crate::number;
use crate::value::Value;

const DEFAULT_COUNT: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rotation {
    Left,
    Right,
}

impl Rotation {
    #[must_use]
    const fn count_error(self) -> &'static str {
        match self {
            Self::Left => "rotateLeft expects a whole number",
            Self::Right => "rotateRight expects a whole number",
        }
    }

    #[must_use]
    fn towards_front(self, count: f64) -> f64 {
        match self {
            Self::Left => count,
            Self::Right => -count,
        }
    }
}

pub(super) fn rotate_items(
    items: Vec<Value>,
    arguments: &[Value],
    rotation: Rotation,
) -> Result<Value> {
    let count = match arguments.first() {
        None => DEFAULT_COUNT,
        Some(Value::Number(count)) => *count,
        Some(_) => return Err(Error::type_error(rotation.count_error())),
    };
    let offset = number::rotation_offset(rotation.towards_front(count), items.len())
        .ok_or_else(|| Error::type_error(rotation.count_error()))?;
    debug_assert!(offset == 0 || offset < items.len());
    let mut rotated = items;
    rotated.rotate_left(offset);
    Ok(Value::List(rotated))
}

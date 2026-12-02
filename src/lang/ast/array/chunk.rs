use std::num::NonZeroUsize;

use crate::error::{Error, Result};
use crate::number;
use crate::value::Value;

const SIZE_ERROR: &str = "chunk expects a positive whole number";

fn chunk_size(size: Option<&Value>) -> Result<NonZeroUsize> {
    let whole = match size {
        Some(Value::Number(size)) => number::non_negative_integer(*size),
        _ => None,
    };
    whole
        .and_then(NonZeroUsize::new)
        .ok_or_else(|| Error::type_error(SIZE_ERROR))
}

pub(super) fn chunk_items(items: Vec<Value>, arguments: &[Value]) -> Result<Value> {
    let size = chunk_size(arguments.first())?.get();
    let count = items.len().div_ceil(size);
    let mut rest = items.into_iter();
    let rows = (0..count)
        .map(|_| Value::List(rest.by_ref().take(size).collect()))
        .collect();
    debug_assert_eq!(rest.len(), 0);
    Ok(Value::List(rows))
}

#[cfg(test)]
mod tests;

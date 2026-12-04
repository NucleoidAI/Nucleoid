use super::query::positive_whole_number;
use crate::error::Result;
use crate::value::Value;

const SIZE_ERROR: &str = "chunk expects a positive whole number";

pub(super) fn chunk_items(items: Vec<Value>, arguments: &[Value]) -> Result<Value> {
    let size = positive_whole_number(arguments.first(), SIZE_ERROR)?.get();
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

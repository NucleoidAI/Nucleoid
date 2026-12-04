use super::query::positive_whole_number;
use crate::error::Result;
use crate::value::Value;

const SIZE_ERROR: &str = "windows expects a positive whole number";

pub(super) fn window_items(items: &[Value], arguments: &[Value]) -> Result<Value> {
    let size = positive_whole_number(arguments.first(), SIZE_ERROR)?.get();
    let windows: Vec<Value> = items
        .windows(size)
        .map(|window| Value::List(window.to_vec()))
        .collect();
    debug_assert_eq!(windows.len(), items.len().saturating_sub(size - 1));
    Ok(Value::List(windows))
}

#[cfg(test)]
mod tests;

use std::vec::IntoIter;

use crate::error::{Error, Result};
use crate::value::Value;

const LIST_ROWS: &str = "a list of lists";
const EQUAL_ROWS: &str = "rows of equal length";

fn expects(receiver: &str, requirement: &str) -> Error {
    Error::type_error(format!("{receiver}.transpose expects {requirement}"))
}

fn next_column(rows: &mut [IntoIter<Value>]) -> Value {
    let mut column = Vec::with_capacity(rows.len());
    column.extend(rows.iter_mut().filter_map(Iterator::next));
    debug_assert_eq!(column.len(), rows.len());
    Value::List(column)
}

pub(super) fn transpose_items(items: Vec<Value>, receiver: &str) -> Result<Value> {
    let mut rows = Vec::with_capacity(items.len());
    let mut width = None;
    for item in items {
        let Value::List(row) = item else {
            return Err(expects(receiver, LIST_ROWS));
        };
        if *width.get_or_insert(row.len()) != row.len() {
            return Err(expects(receiver, EQUAL_ROWS));
        }
        rows.push(row.into_iter());
    }
    let columns = (0..width.unwrap_or(0))
        .map(|_| next_column(&mut rows))
        .collect();
    debug_assert!(rows.iter().all(|row| row.as_slice().is_empty()));
    Ok(Value::List(columns))
}

#[cfg(test)]
mod tests;

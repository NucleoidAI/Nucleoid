use crate::error::{Error, Result};
use crate::number;
use crate::value::Value;

const SIZE_ERROR: &str = "Repeated list is too large";

pub(super) fn repeat_items(items: Vec<Value>, arguments: &[Value]) -> Result<Value> {
    let count = number::repetitions(arguments.first().unwrap_or(&Value::Undefined).to_number());
    if items.is_empty() || count == 0 {
        return Ok(Value::List(Vec::new()));
    }
    let too_large = || Error::type_error(SIZE_ERROR);
    let length = items.len().checked_mul(count).ok_or_else(too_large)?;
    let mut repeated = Vec::new();
    repeated
        .try_reserve_exact(length)
        .map_err(|_| too_large())?;
    for _ in 1..count {
        repeated.extend_from_slice(&items);
    }
    repeated.extend(items);
    debug_assert_eq!(repeated.len(), length);
    Ok(Value::List(repeated))
}

#[cfg(test)]
mod tests;

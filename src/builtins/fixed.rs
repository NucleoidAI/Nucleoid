use crate::error::{Error, Result};
use crate::number;
use crate::value::{Value, format_number};

const MAX_DIGITS: usize = 100;
const DIGITS_ERROR: &str = "toFixed expects a whole number from 0 to 100";

pub(crate) fn to_fixed(number: f64, arguments: &[Value]) -> Result<Value> {
    let digits = digit_count(arguments.first())?;
    Ok(Value::String(fixed_text(number, digits)))
}

fn digit_count(argument: Option<&Value>) -> Result<usize> {
    match argument {
        None => Some(0),
        Some(Value::Number(count)) => number::non_negative_integer(*count),
        Some(_) => None,
    }
    .filter(|digits| *digits <= MAX_DIGITS)
    .ok_or_else(|| Error::type_error(DIGITS_ERROR))
}

fn fixed_text(number: f64, digits: usize) -> String {
    if !number.is_finite() {
        return format_number(number);
    }
    let magnitude = number.abs();
    let nearest = format!("{magnitude:.digits$}");
    let text = if is_halfway(magnitude, digits) {
        away_from_zero(magnitude, digits, nearest)
    } else {
        nearest
    };
    if number < 0.0 {
        format!("-{text}")
    } else {
        text
    }
}

fn is_halfway(magnitude: f64, digits: usize) -> bool {
    let scaled = (0..=digits).fold(magnitude, |value, _| value * 2.0);
    number::equal(scaled % 2.0, 1.0)
}

fn away_from_zero(magnitude: f64, digits: usize, mut nearest: String) -> String {
    let places = digits + 1;
    let exact = format!("{magnitude:.places$}");
    debug_assert!(exact.ends_with('5'));
    if exact.starts_with(&nearest) {
        debug_assert!(nearest.ends_with(['0', '2', '4', '6', '8']));
        let raised = nearest
            .pop()
            .and_then(|even| char::from_u32(u32::from(even) + 1));
        nearest.extend(raised);
    }
    nearest
}

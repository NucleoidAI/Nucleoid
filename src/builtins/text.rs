use super::size::size_query;
use crate::error::{Error, Result};
use crate::number;
use crate::value::Value;
use std::borrow::Cow;
use std::iter::FusedIterator;
use std::str::{Chars, Split};

/// `String.<name>(...)`
pub fn string(name: &str, arguments: &[Value]) -> Result<Value> {
    match name {
        "fromCharCode" => {
            let mut output = String::new();

            for argument in arguments {
                let code = number::to_i64(argument.to_number());
                if let Some(character) = u32::try_from(code).ok().and_then(char::from_u32) {
                    output.push(character);
                }
            }

            Ok(Value::String(output))
        }
        _ => Err(Error::type_error(format!(
            "String.{name} is not a function"
        ))),
    }
}

/// String instance methods.
pub fn string_method(receiver: &str, name: &str, arguments: &[Value]) -> Result<Value> {
    let first = arguments.first().unwrap_or(&Value::Undefined);

    if let Some(value) = string_query(receiver, name, first) {
        return Ok(value);
    }

    string_transform(receiver, name, first, arguments)?
        .ok_or_else(|| Error::type_error(format!("{receiver}.{name} is not a function")))
}

fn string_query(receiver: &str, name: &str, first: &Value) -> Option<Value> {
    Some(match name {
        "charAt" => {
            let index = number::to_usize(first.to_number());
            Value::String(
                receiver
                    .chars()
                    .nth(index)
                    .map(|c| c.to_string())
                    .unwrap_or_default(),
            )
        }
        "charCodeAt" => {
            let index = number::to_usize(first.to_number());
            match receiver.chars().nth(index) {
                Some(character) => Value::Number(f64::from(u32::from(character))),
                None => Value::Number(f64::NAN),
            }
        }
        "indexOf" | "find" => string_index_of(receiver, first, Side::Start),
        "lastIndexOf" => string_index_of(receiver, first, Side::End),
        "countMatches" => {
            let needle = needle_text(first);
            Value::Number(number::from_usize(match_count(receiver, &needle)))
        }
        "includes" | "contains" => Value::Bool(string_contains(receiver, first)),
        "startsWith" | "startswith" | "starts_with" | "hasPrefix" => {
            Value::Bool(receiver.starts_with(&first.to_string()))
        }
        "endsWith" | "endswith" | "ends_with" | "hasSuffix" => {
            Value::Bool(receiver.ends_with(&first.to_string()))
        }
        _ => return size_query(name, || receiver.chars().count()),
    })
}

fn string_transform(
    receiver: &str,
    name: &str,
    first: &Value,
    arguments: &[Value],
) -> Result<Option<Value>> {
    Ok(Some(match name {
        "lower" | "toLowerCase" | "lowercase" | "to_lowercase" | "lowercased" => {
            Value::String(receiver.to_lowercase())
        }
        "upper" | "toUpperCase" | "uppercase" | "to_uppercase" | "uppercased" => {
            Value::String(receiver.to_uppercase())
        }
        "trim" | "strip" | "Trim" => Value::String(receiver.trim().to_string()),
        "trimStart" if arguments.is_empty() => Value::String(receiver.trim_start().to_string()),
        "trimEnd" if arguments.is_empty() => Value::String(receiver.trim_end().to_string()),
        "reverse" | "reversed" => Value::String(receiver.chars().rev().collect()),
        "split" => Value::List(
            string_split(receiver, &first.to_string())
                .map(Value::string)
                .collect(),
        ),
        "chars" | "toCharArray" | "ToCharArray" if arguments.is_empty() => {
            Value::List(characters(receiver))
        }
        "replace" => {
            let from = first.to_string();
            let to = arguments.get(1).unwrap_or(&Value::Undefined).to_string();
            Value::String(receiver.replacen(from.as_str(), to.as_str(), 1))
        }
        "replaceAll" => {
            let from = first.to_string();
            let to = arguments.get(1).unwrap_or(&Value::Undefined).to_string();
            Value::String(string_replace_all(receiver, &from, &to)?)
        }
        "repeat" => Value::String(string_repeat(
            receiver,
            number::repetitions(first.to_number()),
        )?),
        "padStart" | "rjust" | "PadLeft" => {
            Value::String(string_pad(receiver, first, arguments.get(1), Side::Start)?)
        }
        "padEnd" | "ljust" | "PadRight" => {
            Value::String(string_pad(receiver, first, arguments.get(1), Side::End)?)
        }
        "substring" | "slice" | "substr" => {
            let end = arguments
                .get(1)
                .filter(|value| !value.is_nullish())
                .map(Value::to_number);
            Value::string(string_slice(receiver, first.to_number(), end))
        }
        "toString" => Value::String(receiver.to_string()),
        _ => return Ok(None),
    }))
}

#[must_use]
fn characters(receiver: &str) -> Vec<Value> {
    string_split(receiver, "").map(Value::string).collect()
}

pub(super) fn string_replace_all(
    receiver: &str,
    search: &str,
    replacement: &str,
) -> Result<String> {
    let matches = match_count(receiver, search);
    let mut output =
        string_replacement_buffer(receiver.len(), search.len(), replacement.len(), matches)?;
    let mut pieces = receiver.split(search);
    if let Some(piece) = pieces.next() {
        output.push_str(piece);
    }
    for piece in pieces {
        output.push_str(replacement);
        output.push_str(piece);
    }
    Ok(output)
}

#[must_use]
fn match_count(receiver: &str, needle: &str) -> usize {
    // str's literal matcher is non-overlapping; an empty pattern visits only
    // Unicode scalar boundaries, including the start and end exactly once.
    receiver.match_indices(needle).count()
}

/// Check the complete byte size before writing, so pushes cannot reallocate.
/// Keeping sizing and reservation together also permits safe boundary tests
/// without constructing enormous input strings or requesting huge allocations.
pub(super) fn string_replacement_buffer(
    receiver_len: usize,
    search_len: usize,
    replacement_len: usize,
    matches: usize,
) -> Result<String> {
    let capacity = matches
        .checked_mul(search_len)
        .zip(matches.checked_mul(replacement_len))
        .and_then(|(removed, inserted)| receiver_len.checked_sub(removed)?.checked_add(inserted));
    string_buffer(capacity, "Replaced string is too large")
}

fn string_repeat(receiver: &str, count: usize) -> Result<String> {
    if receiver.is_empty() || count == 0 {
        return Ok(String::new());
    }

    let mut output = string_buffer(
        receiver.len().checked_mul(count),
        "Repeated string is too large",
    )?;

    for _ in 0..count {
        output.push_str(receiver);
    }

    Ok(output)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Start,
    End,
}

#[must_use]
fn needle_text(needle: &Value) -> Cow<'_, str> {
    if let Value::String(text) = needle {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(needle.to_string())
    }
}

#[must_use]
fn string_index_of(receiver: &str, first: &Value, from: Side) -> Value {
    let needle = needle_text(first);
    let byte_offset = match from {
        Side::Start => receiver.find(&*needle),
        Side::End => receiver.rfind(&*needle),
    };
    match byte_offset.and_then(|offset| receiver.get(..offset)) {
        Some(prefix) => Value::Number(number::from_usize(prefix.chars().count())),
        None => Value::Number(-1.0),
    }
}

fn string_pad(receiver: &str, length: &Value, fill: Option<&Value>, side: Side) -> Result<String> {
    let missing =
        number::to_usize(length.to_number().max(0.0)).saturating_sub(receiver.chars().count());
    if missing == 0 {
        return Ok(receiver.to_string());
    }

    let fill = match fill {
        None | Some(Value::Undefined) => String::from(" "),
        Some(value) => value.to_string(),
    };
    let fill_length = fill.chars().count();
    if fill_length == 0 {
        return Ok(receiver.to_string());
    }

    let whole = missing / fill_length;
    let rest = missing % fill_length;
    let mut output = string_padding_buffer(receiver.len(), &fill, whole, rest)?;
    match side {
        Side::Start => {
            push_padding(&mut output, &fill, whole, rest);
            output.push_str(receiver);
        }
        Side::End => {
            output.push_str(receiver);
            push_padding(&mut output, &fill, whole, rest);
        }
    }

    Ok(output)
}

fn push_padding(output: &mut String, fill: &str, whole: usize, rest: usize) {
    for _ in 0..whole {
        output.push_str(fill);
    }
    output.extend(fill.chars().take(rest));
}

pub(super) fn string_padding_buffer(
    receiver_len: usize,
    fill: &str,
    whole: usize,
    rest: usize,
) -> Result<String> {
    let cut = fill
        .char_indices()
        .nth(rest)
        .map_or(fill.len(), |(offset, _)| offset);
    let capacity = whole
        .checked_mul(fill.len())
        .and_then(|bytes| bytes.checked_add(cut))
        .and_then(|bytes| bytes.checked_add(receiver_len));
    string_buffer(capacity, "Padded string is too large")
}

fn string_buffer(capacity: Option<usize>, message: &'static str) -> Result<String> {
    let too_large = || Error::type_error(message);
    let mut output = String::new();
    output
        .try_reserve_exact(capacity.ok_or_else(too_large)?)
        .map_err(|_| too_large())?;
    Ok(output)
}

pub(crate) fn string_contains(receiver: &str, needle: &Value) -> bool {
    receiver.contains(&needle.to_string())
}

/// Slices by Unicode scalar indices without allocating a character buffer.
#[must_use]
pub fn string_slice(text: &str, start: f64, end: Option<f64>) -> &str {
    let length = text.chars().count();
    let start = slice_index(start, length);
    let end = end
        .map_or(length, |end| slice_index(end, length))
        .max(start);

    let mut selected = text.chars();
    if start > 0 {
        let _: Option<char> = selected.nth(start - 1);
    }
    if end < length {
        let _: Option<char> = selected.nth_back(length - end - 1);
    }
    selected.as_str()
}

/// Resolves a possibly negative index against a length, the way slicing does.
#[must_use]
pub fn slice_index(index: f64, length: usize) -> usize {
    if index < 0.0 {
        let from_end = number::from_usize(length) + index;
        number::to_usize(from_end.max(0.0))
    } else {
        number::to_usize(index).min(length)
    }
}

#[derive(Debug, Clone)]
#[must_use]
pub struct StringSplit<'text, 'separator> {
    parts: Parts<'text, 'separator>,
}

#[derive(Debug, Clone)]
enum Parts<'text, 'separator> {
    Scalars(Chars<'text>),
    Separated(Split<'text, &'separator str>),
}

pub fn string_split<'text, 'separator>(
    text: &'text str,
    separator: &'separator str,
) -> StringSplit<'text, 'separator> {
    let parts = if separator.is_empty() {
        Parts::Scalars(text.chars())
    } else {
        Parts::Separated(text.split(separator))
    };
    StringSplit { parts }
}

impl<'text> Iterator for StringSplit<'text, '_> {
    type Item = &'text str;

    fn next(&mut self) -> Option<&'text str> {
        match &mut self.parts {
            Parts::Scalars(scalars) => {
                let rest = scalars.as_str();
                let scalar = scalars.next()?;
                rest.get(..scalar.len_utf8())
            }
            Parts::Separated(parts) => parts.next(),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match &self.parts {
            Parts::Scalars(scalars) => scalars.size_hint(),
            Parts::Separated(parts) => parts.size_hint(),
        }
    }
}

impl FusedIterator for StringSplit<'_, '_> {}

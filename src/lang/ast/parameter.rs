//! Formal binding metadata is data, not expressions or captured environments.

use std::fmt;

use super::Parameter;
use crate::value::Value;

impl fmt::Debug for Parameter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parameter = f.debug_struct("Parameter");
        parameter
            .field("name", &self.name)
            .field("type_name", &self.type_name);
        // Retain accepted AST debug seals for every legacy formal. New
        // metadata is visible when present, not an invented legacy field.
        if self.default.is_some() {
            parameter.field("default", &self.default);
        }
        if self.rest {
            parameter.field("rest", &self.rest);
        }
        parameter.finish()
    }
}

/// The immutable scalar literals permitted in a parenthesized formal list and
/// as enum member values.
/// The parser accepts only finite numbers, preserving their signed-zero bits.
#[derive(Debug, Clone)]
pub enum ParameterDefault {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
}

impl PartialEq for ParameterDefault {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(left), Self::Bool(right)) => left == right,
            (Self::Number(left), Self::Number(right)) => left.to_bits() == right.to_bits(),
            (Self::String(left), Self::String(right)) => left == right,
            _ => false,
        }
    }
}

const TRUE_NAME: &str = "True";
const FALSE_NAME: &str = "False";
const NIL_NAME: &str = "nil";

impl ParameterDefault {
    #[must_use]
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            TRUE_NAME => Some(Self::Bool(true)),
            FALSE_NAME => Some(Self::Bool(false)),
            NIL_NAME => Some(Self::Null),
            _ => None,
        }
    }

    pub(crate) fn value(&self) -> Value {
        match self {
            Self::Null => Value::Null,
            Self::Bool(value) => Value::Bool(*value),
            Self::Number(value) => Value::Number(*value),
            Self::String(value) => Value::String(value.clone()),
        }
    }
}

impl Parameter {
    /// Bind once before declaring the Scope slot, including its initial
    /// history entry. Named constructors supply holes only for fixed slots.
    pub(crate) fn bind_value(&self, arguments: &mut impl Iterator<Item = Option<Value>>) -> Value {
        if self.rest {
            Value::List(arguments.flatten().collect())
        } else {
            self.effective_value(arguments.next().flatten())
        }
    }

    /// Resolve omission before declaring the fresh Scope slot. Supplied Null,
    /// Undefined and falsy values are ordinary values, never omission markers.
    pub(crate) fn effective_value(&self, supplied: Option<Value>) -> Value {
        supplied.unwrap_or_else(|| {
            self.default
                .as_ref()
                .map_or(Value::Null, ParameterDefault::value)
        })
    }
}

impl fmt::Display for ParameterDefault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => f.write_str("null"),
            Self::Bool(value) => write!(f, "{value}"),
            Self::Number(value) if *value == 0.0 && value.is_sign_negative() => f.write_str("-0"),
            Self::Number(value) => f.write_str(&crate::value::format_number(*value)),
            Self::String(value) => {
                f.write_str("\"")?;
                for character in value.chars() {
                    // Use the existing quoted-string lexer's escapes, not
                    // JSON's unsupported Unicode escape spelling.
                    match character {
                        '"' => f.write_str("\\\"")?,
                        '\\' => f.write_str("\\\\")?,
                        '\n' => f.write_str("\\n")?,
                        '\r' => f.write_str("\\r")?,
                        '\t' => f.write_str("\\t")?,
                        '\0' => f.write_str("\\0")?,
                        other => write!(f, "{other}")?,
                    }
                }
                f.write_str("\"")
            }
        }
    }
}

impl fmt::Display for Parameter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.rest {
            f.write_str("...")?;
        }
        f.write_str(&self.name)?;
        if let Some(type_name) = &self.type_name {
            write!(f, ":{type_name}")?;
        }
        if let Some(default) = &self.default {
            write!(f, "={default}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

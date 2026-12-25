mod trace;

use crate::value::Value;
use std::fmt;
use thiserror::Error as ThisError;

pub(crate) use trace::{Trace, TraceEnd};
pub use trace::{TraceStep, TraceStepKind};

pub type Result<T> = std::result::Result<T, Error>;

/// A place in the source. Lines and columns are 1-based, and columns count
/// characters rather than bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Position {
    #[must_use]
    pub fn new(line: usize, column: usize) -> Self {
        Position { line, column }
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}, column {}", self.line, self.column)
    }
}

/// What went wrong, without regard to where. The rendering of each variant is
/// part of the language's observable behaviour: it is the value a `catch` sees.
#[derive(Debug, Clone, PartialEq, ThisError)]
enum Detail {
    #[error("SyntaxError: {0}")]
    Syntax(String),

    #[error("ReferenceError: {0}")]
    Reference(String),

    #[error("TypeError: {0}")]
    Type(String),

    #[error("{0}")]
    Thrown(Value),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    detail: Detail,
    position: Option<Position>,
    trace: Option<Box<Trace>>,
}

impl Error {
    fn new(detail: Detail) -> Self {
        Error {
            detail,
            position: None,
            trace: None,
        }
    }

    pub fn syntax(message: impl Into<String>) -> Self {
        Error::new(Detail::Syntax(message.into()))
    }

    pub fn reference(message: impl Into<String>) -> Self {
        Error::new(Detail::Reference(message.into()))
    }

    pub fn type_error(message: impl Into<String>) -> Self {
        Error::new(Detail::Type(message.into()))
    }

    pub fn not_defined(name: impl fmt::Display) -> Self {
        Error::reference(format!("{name} is not defined"))
    }

    pub(crate) fn not_a_collection(collection: impl fmt::Display) -> Self {
        Error::type_error(format!("{collection} is not a collection"))
    }

    pub(crate) fn not_a_quantifier(node: impl fmt::Display) -> Self {
        Error::type_error(format!("{node} is not a quantifier"))
    }

    #[must_use]
    pub fn thrown(value: Value) -> Self {
        Error::new(Detail::Thrown(value))
    }

    /// Places the error in the source, replacing any position it already had.
    #[must_use]
    pub fn at(mut self, position: Position) -> Self {
        self.position = Some(position);
        self
    }

    /// Places the error only if it is not already placed, so the innermost
    /// report wins.
    #[must_use]
    pub fn or_at(mut self, position: Position) -> Self {
        self.position = self.position.or(Some(position));
        self
    }

    #[must_use]
    pub fn position(&self) -> Option<Position> {
        self.position
    }

    #[must_use]
    pub fn trace(&self) -> &[TraceStep] {
        self.trace.as_ref().map_or(&[], |trace| &trace.steps)
    }

    #[must_use]
    pub(crate) fn take_trace(&mut self) -> Option<Trace> {
        self.trace.take().map(|trace| *trace)
    }

    #[must_use]
    pub(crate) fn with_trace(mut self, trace: Trace) -> Self {
        self.trace = Some(Box::new(trace));
        self
    }

    #[must_use]
    pub(crate) fn with_thrown(mut self, value: Value) -> Self {
        debug_assert!(self.thrown_value().is_some());
        self.detail = Detail::Thrown(value);
        self
    }

    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        match self.detail {
            Detail::Syntax(_) => ErrorKind::Syntax,
            Detail::Reference(_) => ErrorKind::Reference,
            Detail::Type(_) => ErrorKind::Type,
            Detail::Thrown(_) => ErrorKind::Thrown,
        }
    }

    #[must_use]
    pub fn message(&self) -> String {
        match &self.detail {
            Detail::Syntax(message) | Detail::Reference(message) | Detail::Type(message) => {
                message.clone()
            }
            Detail::Thrown(value) => value.to_string(),
        }
    }

    /// The value a `throw` raised, when that is what this is.
    #[must_use]
    pub fn thrown_value(&self) -> Option<&Value> {
        match &self.detail {
            Detail::Thrown(value) => Some(value),
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.detail)?;

        if let Some(position) = self.position {
            write!(f, " ({position})")?;
        }

        Ok(())
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Syntax,
    Reference,
    Type,
    Thrown,
}

impl ErrorKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorKind::Syntax => "SyntaxError",
            ErrorKind::Reference => "ReferenceError",
            ErrorKind::Type => "TypeError",
            ErrorKind::Thrown => "Thrown",
        }
    }
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

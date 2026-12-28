use std::collections::{BTreeMap, HashSet};
use std::fmt::{self, Display};
use std::iter;

use clap::ValueEnum;
use nucleoid::{AssertionFailure, Error, ErrorKind, Position, Runtime, TraceStep, Value};

use super::{Naming, Origin, ReadError};

mod session;

pub(super) use session::{InputError, Report};

const MAX_LINE_NESTING: usize = 127;
const MAX_VALUE_NESTING: usize = MAX_LINE_NESTING - 1;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, ValueEnum)]
pub(super) enum ErrorFormat {
    #[default]
    Human,
    Json,
}

impl ErrorFormat {
    #[must_use]
    pub(super) fn read(self, error: &ReadError<'_>) -> String {
        match self {
            Self::Human => error.to_string(),
            Self::Json => Record::read_error(error).to_string(),
        }
    }
}

impl Display for ErrorFormat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let possible = self.to_possible_value();
        debug_assert!(possible.is_some());
        possible.map_or(Ok(()), |value| formatter.write_str(value.get_name()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Diagnostics {
    naming: Naming,
    format: ErrorFormat,
}

impl Diagnostics {
    #[must_use]
    pub(super) fn new(naming: Naming, format: ErrorFormat) -> Self {
        Self { naming, format }
    }

    pub(super) fn read(self, error: &ReadError<'_>) {
        eprintln!("{}", self.format.read(error));
    }

    pub(super) fn compile(self, origin: Origin<'_>, error: &Error) {
        debug_assert!(error.thrown_value().is_none());
        match self.format {
            ErrorFormat::Human => self.naming.report(origin, error),
            ErrorFormat::Json => Record::error(origin, error).print(),
        }
    }

    pub(super) fn run(self, runtime: &Runtime, origin: Origin<'_>, error: &Error) {
        match self.format {
            ErrorFormat::Human => self.naming.report(origin, traced(error)),
            ErrorFormat::Json => Record::run_error(runtime, origin, error).print(),
        }
    }

    pub(super) fn render(self, origin: Origin<'_>, error: &Error) {
        match self.format {
            ErrorFormat::Human => self.naming.report(origin, error),
            ErrorFormat::Json => Record::render_error(origin, error).print(),
        }
    }

    pub(super) fn assertion(
        self,
        runtime: &Runtime,
        origin: Origin<'_>,
        failure: &AssertionFailure,
    ) {
        let comparison = Comparison(failure);
        match self.format {
            ErrorFormat::Human => self
                .naming
                .report(origin, format_args!("assertion failed: {comparison}")),
            ErrorFormat::Json => Record::assertion_failure(runtime, origin, failure).print(),
        }
    }
}

#[must_use]
fn traced(error: &Error) -> String {
    let steps = error.trace().iter().map(|step| format!("\n  {step}"));
    iter::once(error.to_string()).chain(steps).collect()
}

#[must_use]
fn trace_json(trace: &[TraceStep]) -> String {
    let steps: Vec<String> = trace.iter().map(step_json).collect();
    format!("[{}]", steps.join(","))
}

#[must_use]
fn step_json(step: &TraceStep) -> String {
    let mut record = Record(BTreeMap::from([
        ("node", json_string(step.node().as_str())),
        ("step", json_string(step.kind().as_str())),
    ]));
    if let Some(value) = step.value() {
        record.insert("holds", value.to_owned());
    }
    if let Some(rule) = step.rule() {
        record.insert("rule", json_string(rule));
    }
    record.to_string()
}

#[derive(Debug, Clone, Copy)]
struct Comparison<'failure>(&'failure AssertionFailure);

impl Display for Comparison<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "expected {}, got {}",
            self.0.expected, self.0.actual
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Read,
    Error(ErrorKind),
    Render,
    Assertion,
}

impl Kind {
    #[must_use]
    fn as_str(self) -> &'static str {
        match self {
            Self::Read => "ReadError",
            Self::Error(kind) => kind.as_str(),
            Self::Render => "RenderError",
            Self::Assertion => "AssertionFailure",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Record(BTreeMap<&'static str, String>);

impl Record {
    #[must_use]
    fn new(kind: Kind, source: impl Display, message: impl Display) -> Self {
        Self(BTreeMap::from([
            ("kind", json_string(kind.as_str())),
            ("message", json_string(&message.to_string())),
            ("source", json_string(&source.to_string())),
        ]))
    }

    #[must_use]
    fn read_error(error: &ReadError<'_>) -> Self {
        Self::new(Kind::Read, error.origin, &error.error)
    }

    #[must_use]
    fn error(source: impl Display, error: &Error) -> Self {
        Self::new(Kind::Error(error.kind()), source, error.message()).at(error.position())
    }

    #[must_use]
    fn run_error(runtime: &Runtime, source: impl Display, error: &Error) -> Self {
        let record = Self::error(source, error).with_trace(runtime, error);
        match error.thrown_value() {
            Some(value) => record.with("value", runtime, value),
            None => record,
        }
    }

    #[must_use]
    fn render_error(source: impl Display, error: &Error) -> Self {
        Self::new(Kind::Render, source, error.message()).at(error.position())
    }

    #[must_use]
    fn assertion_failure(
        runtime: &Runtime,
        source: impl Display,
        failure: &AssertionFailure,
    ) -> Self {
        Self::new(Kind::Assertion, source, Comparison(failure))
            .with("expected", runtime, &failure.expected)
            .with("actual", runtime, &failure.actual)
    }

    #[must_use]
    fn at(mut self, position: Option<Position>) -> Self {
        if let Some(position) = position {
            self.insert("line", position.line.to_string());
            self.insert("column", position.column.to_string());
        }
        self
    }

    #[must_use]
    fn with(mut self, name: &'static str, runtime: &Runtime, value: &Value) -> Self {
        if let Some(json) = serialize(runtime, value) {
            self.insert(name, json);
        }
        self
    }

    #[must_use]
    fn with_trace(mut self, runtime: &Runtime, error: &Error) -> Self {
        if runtime.error_traces() {
            self.insert("trace", trace_json(error.trace()));
        }
        self
    }

    fn insert(&mut self, name: &'static str, json: String) {
        let replaced = self.0.insert(name, json);
        debug_assert!(replaced.is_none());
    }

    fn print(&self) {
        eprintln!("{self}");
    }
}

impl Display for Record {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("{")?;
        for (index, (name, json)) in self.0.iter().enumerate() {
            if index > 0 {
                formatter.write_str(",")?;
            }
            write!(formatter, "{}:{json}", json_string(name))?;
        }
        formatter.write_str("}")
    }
}

#[must_use]
pub(super) fn json_string(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

#[must_use]
fn serialize(runtime: &Runtime, value: &Value) -> Option<String> {
    if !holds_every_object(runtime, value) {
        return None;
    }
    let json = runtime.serialize_json(value).ok()?;
    let parsed: serde_json::Value = serde_json::from_str(&json).ok()?;
    (nesting(&parsed) <= MAX_VALUE_NESTING).then_some(json)
}

#[must_use]
fn nesting(json: &serde_json::Value) -> usize {
    let mut deepest = 0;
    let mut pending = vec![(json, 0)];
    while let Some((current, depth)) = pending.pop() {
        match current {
            serde_json::Value::Array(items) => {
                deepest = deepest.max(depth + 1);
                pending.extend(items.iter().map(|item| (item, depth + 1)));
            }
            serde_json::Value::Object(members) => {
                deepest = deepest.max(depth + 1);
                pending.extend(members.values().map(|member| (member, depth + 1)));
            }
            serde_json::Value::Null
            | serde_json::Value::Bool(_)
            | serde_json::Value::Number(_)
            | serde_json::Value::String(_) => {}
        }
    }
    deepest
}

#[must_use]
fn holds_every_object(runtime: &Runtime, value: &Value) -> bool {
    let mut pending = vec![value];
    let mut visited = HashSet::new();
    while let Some(current) = pending.pop() {
        match current {
            Value::List(values) => pending.extend(values),
            Value::Object(id) => {
                if visited.insert(id) {
                    let Some(object) = runtime.state.object(id) else {
                        return false;
                    };
                    pending.extend(object.properties.values());
                }
            }
            Value::Undefined
            | Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Class(_)
            | Value::Date(_)
            | Value::Regex(_)
            | Value::Function(_) => {}
        }
    }
    true
}

#[cfg(test)]
mod tests;

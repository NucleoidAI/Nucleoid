use std::fmt::{self, Display, Formatter, Write};

use crate::graph::NodeKey;

const LINE_SEPARATOR: char = '\u{2028}';
const PARAGRAPH_SEPARATOR: char = '\u{2029}';

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Trace {
    pub(crate) steps: Vec<TraceStep>,
    pub(crate) end: TraceEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TraceEnd {
    Statement,
    RunningRule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TraceStepKind {
    Evaluation,
    Change,
}

impl TraceStepKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            TraceStepKind::Evaluation => "evaluation",
            TraceStepKind::Change => "change",
        }
    }
}

impl Display for TraceStepKind {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TraceStep {
    kind: TraceStepKind,
    node: NodeKey,
    value: Option<String>,
    rule: Option<String>,
}

impl TraceStep {
    #[must_use]
    pub(crate) fn evaluation(node: NodeKey, rule: String) -> Self {
        TraceStep {
            kind: TraceStepKind::Evaluation,
            node,
            value: None,
            rule: Some(rule),
        }
    }

    #[must_use]
    pub(crate) fn change(node: NodeKey, value: Option<String>, rule: Option<String>) -> Self {
        TraceStep {
            kind: TraceStepKind::Change,
            node,
            value,
            rule,
        }
    }

    #[must_use]
    pub fn kind(&self) -> TraceStepKind {
        self.kind
    }

    #[must_use]
    pub fn node(&self) -> &NodeKey {
        &self.node
    }

    #[must_use]
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }

    #[must_use]
    pub fn rule(&self) -> Option<&str> {
        self.rule.as_deref()
    }

    #[must_use]
    fn shown_rule(&self) -> Option<&str> {
        self.rule().filter(|rule| match self.kind {
            TraceStepKind::Evaluation => *rule != self.node.as_str(),
            TraceStepKind::Change => true,
        })
    }
}

impl Display for TraceStep {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let relation = match self.kind {
            TraceStepKind::Evaluation => "in",
            TraceStepKind::Change => "after",
        };
        write!(formatter, "{relation} {}", OneLine(self.node.as_str()))?;
        if let Some(value) = self.value() {
            write!(formatter, " = {}", OneLine(value))?;
        }
        match self.shown_rule() {
            Some(rule) => write!(formatter, " ({})", OneLine(rule)),
            None => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OneLine<'text>(&'text str);

impl Display for OneLine<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        for character in self.0.chars() {
            match character {
                '\u{8}' => formatter.write_str("\\b")?,
                '\t' => formatter.write_str("\\t")?,
                '\n' => formatter.write_str("\\n")?,
                '\u{c}' => formatter.write_str("\\f")?,
                '\r' => formatter.write_str("\\r")?,
                LINE_SEPARATOR | PARAGRAPH_SEPARATOR => escape(character, formatter)?,
                _ if character.is_control() => escape(character, formatter)?,
                _ => formatter.write_char(character)?,
            }
        }
        Ok(())
    }
}

fn escape(character: char, formatter: &mut Formatter<'_>) -> fmt::Result {
    write!(formatter, "\\u{:04x}", u32::from(character))
}

#[cfg(test)]
mod tests;

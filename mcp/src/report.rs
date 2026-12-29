use std::fmt::{self, Display, Formatter};

use indexmap::IndexMap;
use nucleoid::state::State;
use nucleoid::{AssertionFailure, Error, ErrorKind, Value};
use serde::Serialize;

use crate::difference::{Changes, Difference, instances, names_itself};
use crate::fault::{Fault, culprit};
use crate::hints::hint;
use crate::render::{Json, Renderer};

const MAX_CHARACTERS: usize = 16_000;
const MAX_ANSWER_CHARACTERS: usize = 10_000;

const NOTHING_KEPT: &str = "Nothing from this run was kept.";
const SYNTAX: &str = "The syntax is in nucleoid_guide.";
const UNREAD: &str =
    "Read nucleoid_guide before you go on, because the syntax only looks like Python.";
const REPEATED: &str = "This world has already run exactly this program. Nothing changed.";
const NOTHING_FOUND: &str = "Nothing has this name or position.";
const MISPLACED_ID: &str = "The id of the world belongs into the argument `world_id` and not into the code, where instances go by their own names, as in `hall.temp`.";
const CUT: &str = "The result is too long and was cut. Ask for less, for example with `.filter(…)`, `.map(.name)`, `.slice(0, 20)` or `.length`.";

#[derive(Debug, Serialize)]
pub(crate) struct Report<'run> {
    #[serde(skip_serializing_if = "Option::is_none")]
    world_id: Option<&'run str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<Json>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Problem>,
    #[serde(flatten)]
    changes: Changes,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    failed_assertions: Vec<FailedAssertion>,
    #[serde(skip_serializing_if = "String::is_empty")]
    note: String,
}

#[derive(Debug, Serialize)]
struct FailedAssertion {
    actual: Json,
    expected: Json,
}

#[derive(Debug, Serialize)]
pub(crate) struct Problem {
    kind: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    column: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    trace: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<&'static str>,
}

impl Problem {
    #[must_use]
    pub(crate) fn of(error: &Error, code: &str) -> Self {
        let culprit = culprit(error, code);
        let error = culprit.as_ref().unwrap_or(error);
        let fault = Fault::of(error, code);
        Self {
            kind: error.kind().as_str(),
            message: error.message(),
            line: fault.as_ref().map(|fault| fault.line),
            column: fault.as_ref().map(|fault| fault.column),
            source: fault.map(|fault| fault.source.to_owned()),
            trace: error.trace().iter().map(ToString::to_string).collect(),
            hint: hint(error, code),
        }
    }
}

impl<'run> Report<'run> {
    #[must_use]
    pub(crate) fn succeeded(
        state: &State,
        world_id: Option<&'run str>,
        value: &Value,
        difference: Difference<'_>,
        assertions: &[AssertionFailure],
    ) -> Self {
        let mut answers = Renderer::new(state, MAX_ANSWER_CHARACTERS);
        let answer = answers.answer(value);
        let mut facts = Renderer::new(state, MAX_CHARACTERS - MAX_ANSWER_CHARACTERS);
        let failed_assertions = failures(&mut facts, assertions);
        let changes = difference.render(&mut facts);
        let is_cut = answers.is_cut() || facts.is_cut();
        let report = Self {
            world_id,
            value: Some(answer),
            error: None,
            changes,
            failed_assertions,
            note: String::new(),
        };
        if is_cut { report.noting(CUT) } else { report }
    }

    #[must_use]
    pub(crate) fn failed(
        state: &State,
        world_id: Option<&'run str>,
        problem: Problem,
        assertions: &[AssertionFailure],
    ) -> Self {
        let mut facts = Renderer::new(state, MAX_CHARACTERS);
        Self {
            world_id,
            value: None,
            error: Some(problem),
            changes: Changes::default(),
            failed_assertions: failures(&mut facts, assertions),
            note: NOTHING_KEPT.to_owned(),
        }
    }

    #[must_use]
    pub(crate) fn with_notes(self, notes: &[String]) -> Self {
        notes.iter().fold(self, |report, note| report.noting(note))
    }

    #[must_use]
    pub(crate) fn with_guidance(self, is_read: bool) -> Self {
        let kind = self.error.as_ref().map(|problem| problem.kind);
        if kind == Some(ErrorKind::Thrown.as_str()) {
            self
        } else if !is_read {
            self.noting(UNREAD)
        } else if kind == Some(ErrorKind::Syntax.as_str()) {
            self.noting(SYNTAX)
        } else {
            self
        }
    }

    #[must_use]
    pub(crate) fn with_nothing_found(self) -> Self {
        self.noting(NOTHING_FOUND)
    }

    #[must_use]
    pub(crate) fn with_twin(self, world_id: &str) -> Self {
        self.noting(&format!(
            "The world `{world_id}` holds exactly this program already. To go on there, pass its id as `world_id`."
        ))
    }

    #[must_use]
    pub(crate) fn with_repetition(self) -> Self {
        self.noting(REPEATED)
    }

    #[must_use]
    pub(crate) fn with_misplaced_id(self) -> Self {
        self.noting(MISPLACED_ID)
    }

    fn noting(mut self, note: &str) -> Self {
        if !self.note.is_empty() {
            self.note.push(' ');
        }
        self.note.push_str(note);
        self
    }
}

fn failures(renderer: &mut Renderer<'_>, assertions: &[AssertionFailure]) -> Vec<FailedAssertion> {
    assertions
        .iter()
        .map(|failure| FailedAssertion {
            actual: renderer.fact("", &failure.actual),
            expected: renderer.fact("", &failure.expected),
        })
        .collect()
}

#[derive(Debug, Serialize)]
pub(crate) struct Overview<'run> {
    world_id: &'run str,
    variables: IndexMap<String, Json>,
    instances: IndexMap<String, Json>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'static str>,
}

impl<'run> Overview<'run> {
    #[must_use]
    pub(crate) fn of(state: &State, world_id: &'run str) -> Self {
        let mut renderer = Renderer::new(state, MAX_CHARACTERS);
        let variables: Vec<(String, &Value)> = state
            .variables()
            .filter(|(name, value)| !names_itself(name, value, state))
            .map(|(name, value)| (name.to_owned(), value))
            .collect();
        let mut classes: IndexMap<String, Vec<_>> = state
            .classes()
            .map(|class| (class.name.clone(), Vec::new()))
            .collect();
        for (class, id, object) in instances(state) {
            let known = classes.entry(class.to_owned()).or_default();
            known.push((id.as_str().to_owned(), object));
        }
        let variables = renderer.entries(variables, Renderer::fact);
        let instances = renderer.entries(classes, |renderer, _, instances| {
            Json::Object(renderer.entries(instances, Renderer::instance))
        });
        Self {
            world_id,
            variables,
            instances,
            note: renderer.is_cut().then_some(CUT),
        }
    }
}

impl Display for Report<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write_json(self, formatter)
    }
}

impl Display for Overview<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write_json(self, formatter)
    }
}

fn write_json(report: &impl Serialize, formatter: &mut Formatter<'_>) -> fmt::Result {
    let json = serde_json::to_string(report).map_err(|_| fmt::Error)?;
    formatter.write_str(&json)
}

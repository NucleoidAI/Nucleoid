use std::collections::HashSet;
use std::sync::Arc;

use super::extent::{self, MAX_VALUE_LENGTH};
use super::{Change, ErrorTraces, Evaluation, Reason, Rule};
use crate::error::{Error, Trace, TraceEnd, TraceStep, TraceStepKind};
use crate::graph::NodeKey;
use crate::runtime::Runtime;
use crate::value::Value;

impl ErrorTraces {
    #[must_use]
    fn is_current(&self, evaluation: &Arc<Evaluation>) -> bool {
        self.current
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, evaluation))
    }
}

impl Runtime {
    pub(super) fn explained(&self, mut error: Error, ended: &Arc<Evaluation>) -> Error {
        let trace = match error.take_trace() {
            None => self.walk_back(vec![evaluation_step(&ended.rule)], ended),
            Some(Trace {
                steps,
                end: TraceEnd::RunningRule,
            }) => self.walk_back(steps, ended),
            Some(finished) => finished,
        };
        error.with_trace(trace)
    }

    #[must_use]
    fn walk_back(&self, mut steps: Vec<TraceStep>, ended: &Arc<Evaluation>) -> Trace {
        let mut walk = Walk::after(&steps);
        let mut end = TraceEnd::Statement;
        let mut next = Some(ended);
        while let Some(evaluation) = next {
            next = match &evaluation.reason {
                None => None,
                Some(Reason::Change(change)) => {
                    walk.change(self, change);
                    change.maker.as_ref()
                }
                Some(Reason::Within(enclosing)) => {
                    walk.evaluation(&enclosing.rule);
                    Some(enclosing)
                }
            };
            if next.is_some_and(|reached| self.traces.is_current(reached)) {
                end = TraceEnd::RunningRule;
                break;
            }
        }
        let found = walk.found;
        steps.extend(found);
        Trace { steps, end }
    }

    #[must_use]
    pub(crate) fn faithful_json(&self, value: &Value) -> Option<String> {
        if !extent::fits(value, &self.state) {
            return None;
        }
        self.serialize_json(value)
            .ok()
            .filter(|json| json.chars().nth(MAX_VALUE_LENGTH).is_none())
    }
}

#[derive(Debug)]
struct Walk<'log> {
    found: Vec<TraceStep>,
    seen: HashSet<(TraceStepKind, &'log str, Option<&'log str>)>,
}

impl<'log> Walk<'log> {
    #[must_use]
    fn after(earlier: &'log [TraceStep]) -> Self {
        Walk {
            found: Vec::new(),
            seen: earlier
                .iter()
                .map(|step| (step.kind(), step.node().as_str(), step.rule()))
                .collect(),
        }
    }

    fn evaluation(&mut self, rule: &'log Rule) {
        if self
            .seen
            .insert((TraceStepKind::Evaluation, &rule.node, Some(&rule.text)))
        {
            self.found.push(evaluation_step(rule));
        }
    }

    fn change(&mut self, runtime: &Runtime, change: &'log Change) {
        let rule = change.maker.as_ref().map(|maker| &*maker.rule.text);
        if self
            .seen
            .insert((TraceStepKind::Change, &change.node, rule))
        {
            let value = change
                .value
                .as_ref()
                .and_then(|value| runtime.faithful_json(value));
            self.found.push(TraceStep::change(
                NodeKey::from_name(&change.node),
                value,
                rule.map(str::to_owned),
            ));
        }
    }
}

#[must_use]
fn evaluation_step(rule: &Rule) -> TraceStep {
    TraceStep::evaluation(NodeKey::from_name(&rule.node), rule.text.to_string())
}

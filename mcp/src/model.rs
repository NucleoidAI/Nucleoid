#[cfg(test)]
mod tests;

use std::num::NonZeroU64;
use std::time::{Duration, UNIX_EPOCH};

use nucleoid::state::State;
use nucleoid::transaction::Transaction;
use nucleoid::{ObjectId, Runtime, Value};

use crate::difference::Difference;
use crate::pitfalls::{self, Gaps, Loops, holds_plain_items};
use crate::protocol::{Entry, Reply, Request, Run};
use crate::questions::{last_question, only_asks};
use crate::report::{Overview, Problem, Report};

const MAX_STEPS: u64 = 2_000_000;
const MAX_TRIAL_STEPS: u64 = 100_000;
const TRIAL: &str = "nucleoid_question";

#[derive(Debug)]
pub(crate) struct Model {
    runtime: Runtime,
    last: Option<String>,
}

impl Model {
    #[must_use]
    pub(crate) fn new() -> Self {
        let mut runtime = Runtime::new();
        runtime.set_step_limit(NonZeroU64::new(MAX_STEPS));
        runtime.set_error_traces(true);
        Self {
            runtime,
            last: None,
        }
    }

    #[must_use]
    pub(crate) fn answer(&mut self, request: Request<'_>) -> Reply {
        match request {
            Request::Rebuild(entries) => match self.rebuild(&entries) {
                Ok(()) => Reply::told(String::new()),
                Err(problem) => Reply::refused(problem),
            },
            Request::Run(run) => self.run(run),
            Request::State { world } => {
                Reply::told(Overview::of(&self.runtime.state, &world).to_string())
            }
        }
    }

    fn rebuild(&mut self, entries: &[Entry]) -> Result<(), String> {
        for entry in entries {
            while next_object() < entry.objects {}
            self.set_time(entry.time);
            self.runtime
                .run(&entry.code)
                .map_err(|error| format!("`{}` now fails with {error}", entry.code))?;
            drop(self.runtime.take_assertions());
        }
        self.last = entries.last().map(|entry| entry.code.clone());
        Ok(())
    }

    fn run(&mut self, run: Run) -> Reply {
        let objects = next_object();
        self.set_time(run.time);
        let before = self.runtime.state.clone();
        let gaps = self.gaps();
        let outcome = self.runtime.run_undoable(&run.code);
        let assertions = self.runtime.take_assertions();
        let state = &self.runtime.state;
        let (value, transaction) = match outcome {
            Ok(outcome) => outcome,
            Err(error) => {
                let world = (!run.new).then_some(run.world.as_str());
                let problem = Problem::of(&error, &run.code);
                let report =
                    Report::failed(state, world, problem, &assertions).with_guidance(run.guided);
                return Reply::refused(finished(report, &run));
            }
        };
        let difference = Difference::between(&before, state);
        let unchanged = difference.is_empty();
        let repeated = unchanged && self.last.as_ref() == Some(&run.code);
        let asked = transaction.is_empty() || (unchanged && only_asks(&run.code));
        let kept = !asked && !repeated;
        let world = (kept || !run.new).then_some(run.world.as_str());
        let report = Report::succeeded(state, world, &value, difference, &assertions);
        let notes = self.notes(&run.code, &before, &gaps);
        let mut report = report.with_notes(&notes);
        if !notes.is_empty() {
            report = report.with_guidance(run.guided);
        } else if unchanged && value.is_undefined() {
            report = report.with_nothing_found();
        }
        if repeated {
            report = report.with_repetition();
        }
        if !kept {
            self.take_back(transaction);
        }
        let mut reply = Reply::told(finished(report, &run));
        if kept {
            self.last = Some(run.code.clone());
            reply.entry = Some(Entry {
                code: run.code,
                time: run.time,
                objects,
            });
        }
        reply
    }

    fn notes(&mut self, code: &str, before: &State, gaps: &Gaps) -> Vec<String> {
        let state = &self.runtime.state;
        let mut notes = pitfalls::notes(code, before, state);
        let null = self.gaps().null_note(gaps, state);
        notes.extend(Loops::of(code).note(|list| self.skips_items(list)));
        notes.extend(self.unset_note(gaps, code));
        notes.extend(null);
        notes
    }

    fn gaps(&self) -> Gaps {
        Gaps::of(&self.runtime.graph, &self.runtime.state)
    }

    fn unset_note(&mut self, before: &Gaps, code: &str) -> Option<String> {
        let question = last_question(code).map(|question| format!("{TRIAL} = {question}"));
        let trial = question.and_then(|rule| self.attempt(&rule));
        let note = self.gaps().unset_note(before, &self.runtime.state);
        if let Some((_, transaction)) = trial {
            self.take_back(transaction);
        }
        note
    }

    fn skips_items(&mut self, list: &str) -> bool {
        let Some((items, transaction)) = self.attempt(list) else {
            return false;
        };
        let skips = holds_plain_items(&items, &self.runtime.state);
        self.take_back(transaction);
        skips
    }

    fn attempt(&mut self, code: &str) -> Option<(Value, Transaction)> {
        self.runtime
            .set_step_limit(NonZeroU64::new(MAX_TRIAL_STEPS));
        let outcome = self.runtime.run_undoable(code);
        self.runtime.set_step_limit(NonZeroU64::new(MAX_STEPS));
        drop(self.runtime.take_assertions());
        outcome.ok()
    }

    fn take_back(&mut self, mut transaction: Transaction) {
        transaction.rollback(&mut self.runtime.state, &mut self.runtime.graph);
    }

    fn set_time(&mut self, time: u64) {
        let now = UNIX_EPOCH + Duration::from_millis(time);
        self.runtime.set_fixed_time(Some(now));
    }
}

fn finished(mut report: Report<'_>, run: &Run) -> String {
    if !run.new && run.code.contains(&run.world) {
        report = report.with_misplaced_id();
    }
    if let Some(twin) = &run.twin {
        report = report.with_twin(twin);
    }
    report.to_string()
}

fn next_object() -> u64 {
    ObjectId::anonymous()
        .as_str()
        .rsplit(':')
        .next()
        .and_then(|number| number.parse().ok())
        .unwrap_or(u64::MAX)
}

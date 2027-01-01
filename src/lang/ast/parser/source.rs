mod closing;
mod examples;
mod start;
mod theorems;
mod whens;

use super::braces::Origin;
use super::primary::ObjectValues;
use super::run::Run;
use super::searches::Header;
use super::{Parser, furthest};
use crate::error::{Error, Position, Result};
use crate::lang::ast::lexer::Token;
use crate::lang::ast::parser::list::ListSeparators;
use crate::reasoning::Stage;

pub(super) use theorems::Theorems;
pub(super) use whens::Whens;

const STAGE_RETRIES: &[&[Stage]] = &[
    &[Stage::Intermediates],
    &[Stage::Junctions],
    &[Stage::Frontier],
    &[Stage::Nearest, Stage::Farthest],
    &[Stage::Siblings],
    &[Stage::Ways],
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum StageReading {
    #[default]
    Absent,
    Encountered,
    Read,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct StageReadings([StageReading; STAGE_RETRIES.len()]);

impl StageReadings {
    pub(super) fn encounter(&mut self, name: &str) -> Option<Stage> {
        for (stages, reading) in STAGE_RETRIES.iter().zip(&mut self.0) {
            let Some(&stage) = stages.iter().find(|stage| stage.as_str() == name) else {
                continue;
            };
            if *reading == StageReading::Read {
                return Some(stage);
            }
            *reading = StageReading::Encountered;
            return None;
        }
        None
    }

    fn next_retry(mut self) -> Option<Self> {
        for reading in &mut self.0 {
            let previous = std::mem::replace(reading, StageReading::Read);
            if previous == StageReading::Encountered {
                return Some(self);
            }
        }
        None
    }
}

impl Parser {
    pub(super) fn from_source(source: &str) -> Result<Self> {
        Self::from_source_within(source, Origin::default())
    }

    pub(super) fn attempt<T>(&mut self, parse: impl Fn(&mut Self) -> Result<T>) -> Result<T> {
        let line_breaks = self.line_breaks.clone();
        let start = self.event_start();
        let accepted = match self.attempt_statements(&parse, &line_breaks) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        match start {
            Some(start) => self.attempt_events(&parse, &line_breaks, start, accepted),
            None => Err(accepted),
        }
    }

    fn attempt_statements<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
    ) -> Result<T> {
        let start = self.theorem_start();
        let accepted = match self.attempt_passes(parse, line_breaks) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        match start {
            Some(start) => self.attempt_theorems(parse, line_breaks, start, accepted),
            None => Err(accepted),
        }
    }

    fn attempt_passes<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
    ) -> Result<T> {
        let accepted = match self.attempt_staged(parse, line_breaks) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        if !self.marks_thens() {
            return Err(accepted);
        }
        *self = Parser {
            line_breaks: line_breaks.to_vec(),
            stage_readings: StageReadings::default(),
            solve_header: Header::Absent,
            ..self.renewed()
        };
        self.attempt_staged(parse, line_breaks)
            .map_err(|marked| self.thens.choose(accepted, marked))
    }

    fn attempt_staged<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
    ) -> Result<T> {
        let original = match self.attempt_sequence(parse, line_breaks) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        while let Some(stage_readings) = self.stage_readings.next_retry() {
            *self = Parser {
                line_breaks: line_breaks.to_vec(),
                stage_readings,
                solve_header: Header::Absent,
                ..self.renewed()
            };
            if let Ok(parsed) = self.attempt_sequence(parse, line_breaks) {
                return Ok(parsed);
            }
        }
        Err(original)
    }

    fn attempt_sequence<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
    ) -> Result<T> {
        let failed = match self.attempt_runs(parse, line_breaks) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        let failed = if self.mentions_nones() {
            match self.attempt_run(parse, line_breaks, Run::NEGATED) {
                Ok(parsed) => return Ok(parsed),
                Err(negated) => furthest(failed, negated),
            }
        } else {
            failed
        };
        let failed = if self.mentions_indexed() {
            match self.attempt_run(parse, line_breaks, Run::INDEXED) {
                Ok(parsed) => return Ok(parsed),
                Err(indexed) => furthest(failed, indexed),
            }
        } else {
            failed
        };
        self.attempt_final_runs(parse, line_breaks, failed)
    }

    fn attempt_final_runs<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        failed: Error,
    ) -> Result<T> {
        let failed = if self.mentions_double_stars() {
            match self.attempt_run(parse, line_breaks, Run::STARRED) {
                Ok(parsed) => return Ok(parsed),
                Err(starred) => furthest(failed, starred),
            }
        } else {
            failed
        };
        let failed = if self.mentions_descriptions() {
            match self.attempt_run(parse, line_breaks, Run::DESCRIBED) {
                Ok(parsed) => return Ok(parsed),
                Err(described) => furthest(failed, described),
            }
        } else {
            failed
        };
        let failed = if self.mentions_rows() {
            match self.attempt_run(parse, line_breaks, Run::ROWED) {
                Ok(parsed) => return Ok(parsed),
                Err(rowed) => furthest(failed, rowed),
            }
        } else {
            failed
        };
        let failed = if self.mentions_picks() {
            match self.attempt_run(parse, line_breaks, Run::PICKED) {
                Ok(parsed) => return Ok(parsed),
                Err(picked) => furthest(failed, picked),
            }
        } else {
            failed
        };
        let failed = if self.mentions_majorities() {
            match self.attempt_run(parse, line_breaks, Run::MAJORITY) {
                Ok(parsed) => return Ok(parsed),
                Err(majority) => furthest(failed, majority),
            }
        } else {
            failed
        };
        let failed = if self.mentions_throws() {
            match self.attempt_run(parse, line_breaks, Run::THROWN) {
                Ok(parsed) => return Ok(parsed),
                Err(thrown) => furthest(failed, thrown),
            }
        } else {
            failed
        };
        self.attempt_quantifier_runs(parse, line_breaks, failed)
    }

    fn attempt_quantifier_runs<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        failed: Error,
    ) -> Result<T> {
        let failed = if self.mentions_guards() {
            match self.attempt_run(parse, line_breaks, Run::GUARDED) {
                Ok(parsed) => return Ok(parsed),
                Err(guarded) => furthest(failed, guarded),
            }
        } else {
            failed
        };
        let failed = if self.mentions_binder_groups() {
            match self.attempt_run(parse, line_breaks, Run::GROUPED) {
                Ok(parsed) => return Ok(parsed),
                Err(grouped) => furthest(failed, grouped),
            }
        } else {
            failed
        };
        let failed = if self.mentions_return_values() {
            match self.attempt_run(parse, line_breaks, Run::RETURNED) {
                Ok(parsed) => return Ok(parsed),
                Err(returned) => furthest(failed, returned),
            }
        } else {
            failed
        };
        let failed = if self.mentions_distincts() {
            match self.attempt_run(parse, line_breaks, Run::DISTINCT) {
                Ok(parsed) => return Ok(parsed),
                Err(distinct) => furthest(failed, distinct),
            }
        } else {
            failed
        };
        let failed = if self.mentions_percentages() {
            match self.attempt_run(parse, line_breaks, Run::PERCENTAGE) {
                Ok(parsed) => return Ok(parsed),
                Err(percentage) => furthest(failed, percentage),
            }
        } else {
            failed
        };
        self.attempt_member_runs(parse, line_breaks, failed)
    }

    fn attempt_member_runs<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        failed: Error,
    ) -> Result<T> {
        let failed = if self.mentions_member_conditions() {
            match self.attempt_run(parse, line_breaks, Run::CONDITIONED) {
                Ok(parsed) => return Ok(parsed),
                Err(conditioned) => furthest(failed, conditioned),
            }
        } else {
            failed
        };
        let failed = if self.mentions_path_groups() {
            match self.attempt_run(parse, line_breaks, Run::PATH_GROUPED) {
                Ok(parsed) => return Ok(parsed),
                Err(grouped) => furthest(failed, grouped),
            }
        } else {
            failed
        };
        let failed = if self.mentions_plurals() {
            match self.attempt_run(parse, line_breaks, Run::PLURAL) {
                Ok(parsed) => return Ok(parsed),
                Err(plural) => furthest(failed, plural),
            }
        } else {
            failed
        };
        let failed = if self.mentions_argument_rows() {
            match self.attempt_run(parse, line_breaks, Run::ARGUMENT_ROWED) {
                Ok(parsed) => return Ok(parsed),
                Err(rowed) => furthest(failed, rowed),
            }
        } else {
            failed
        };
        self.attempt_closing_runs(parse, line_breaks, failed)
    }

    pub(super) fn attempt_accepted_runs<T>(
        &mut self,
        parse: impl Fn(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let line_breaks = self.line_breaks.clone();
        self.attempt_runs(&parse, &line_breaks)
    }

    fn attempt_runs<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
    ) -> Result<T> {
        let accepted = match self.attempt_stages(parse) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        let failed = if self.mentions_counting() {
            match self.attempt_run(parse, line_breaks, Run::COUNTED) {
                Ok(parsed) => return Ok(parsed),
                Err(counted) => furthest(accepted, counted),
            }
        } else {
            accepted
        };
        let failed = if self.mentions_paths() {
            match self.attempt_run(parse, line_breaks, Run::PATHED) {
                Ok(parsed) => return Ok(parsed),
                Err(pathed) => furthest(failed, pathed),
            }
        } else {
            failed
        };
        let failed = if self.mentions_axes() {
            match self.attempt_run(parse, line_breaks, Run::SUBSCRIPTED) {
                Ok(parsed) => return Ok(parsed),
                Err(subscripted) => furthest(failed, subscripted),
            }
        } else {
            failed
        };
        if !self.mentions_patterns() {
            return Err(failed);
        }
        self.attempt_run(parse, line_breaks, Run::DESTRUCTURED)
            .map_err(|destructured| furthest(failed, destructured))
    }

    fn attempt_run<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        run: Run,
    ) -> Result<T> {
        *self = Parser {
            line_breaks: line_breaks.to_vec(),
            run: run.with_theorems(self.run.theorems),
            ..self.renewed()
        };
        self.attempt_stages(parse)
    }

    fn attempt_stages<T>(&mut self, parse: &impl Fn(&mut Self) -> Result<T>) -> Result<T> {
        let accepted = match self.attempt_source(parse) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        let stage = Stage::Isolated;
        if !self.tokens.iter().any(|spanned| match &spanned.token {
            Token::Identifier(name) => name == stage.as_str(),
            token => token
                .template_text()
                .is_some_and(|raw| raw.contains(stage.as_str())),
        }) {
            return Err(accepted);
        }
        *self = Parser {
            line_breaks: std::mem::take(&mut self.line_breaks),
            additional_stage: Some(stage),
            run: self.run,
            ..self.renewed()
        };
        self.attempt_source(parse).map_err(|_| accepted)
    }

    fn attempt_source<T>(&mut self, parse: &impl Fn(&mut Self) -> Result<T>) -> Result<T> {
        let line_breaks = self.line_breaks.clone();
        let accepted = match self.attempt_complete(parse, &line_breaks) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        *self = Parser {
            line_breaks: line_breaks.clone(),
            object_values: ObjectValues::NumberLed,
            additional_stage: self.additional_stage,
            run: self.run,
            ..self.renewed()
        };
        self.attempt_complete(parse, &line_breaks)
            .map_err(|error| furthest(accepted, error))
    }

    fn attempt_complete<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
    ) -> Result<T> {
        self.attempt_lines(parse)
            .or_else(|accepted| self.attempt_ranges(parse, accepted, line_breaks))
    }

    pub(super) fn attempt_lines<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let accepted = match self.attempt_original(parse) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        if self.line_breaks.is_empty() && !self.mentions_templates() {
            return Err(accepted);
        }
        *self = Parser {
            list_separators: ListSeparators::PhysicalLines,
            ..self.restarted()
        };
        self.attempt_original(parse)
            .map_err(|error| furthest(accepted, error))
    }

    fn attempt_original<T>(&mut self, parse: &impl Fn(&mut Self) -> Result<T>) -> Result<T> {
        self.attempt_selves(parse)
            .or_else(|accepted| self.attempt_sections(parse, accepted))
    }

    pub(super) fn restarted(&mut self) -> Self {
        Parser {
            line_breaks: std::mem::take(&mut self.line_breaks),
            list_separators: self.list_separators,
            object_values: self.object_values,
            additional_stage: self.additional_stage,
            ranges: self.ranges,
            run: self.run,
            ..self.renewed()
        }
    }

    pub(super) fn rewound(&mut self) -> Self {
        Parser {
            selves: self.selves,
            sections: self.sections,
            ..self.restarted()
        }
    }
}

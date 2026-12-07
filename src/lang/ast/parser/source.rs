use super::axes::Axes;
use super::braces::Origin;
use super::counted::Counts;
use super::indexed::Indexed;
use super::nones::Nones;
use super::paths::Paths;
use super::patterns::Patterns;
use super::primary::ObjectValues;
use super::{Parser, furthest};
use crate::error::{Position, Result};
use crate::lang::ast::lexer::Token;
use crate::lang::ast::parser::list::ListSeparators;
use crate::reasoning::Stage;

impl Parser {
    pub(super) fn from_source(source: &str) -> Result<Self> {
        Self::from_source_within(source, Origin::default())
    }

    pub(super) fn attempt<T>(&mut self, parse: impl Fn(&mut Self) -> Result<T>) -> Result<T> {
        let line_breaks = self.line_breaks.clone();
        let failed = match self.attempt_runs(&parse, &line_breaks) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        let run = (Paths::Read, Axes::Read, Patterns::Read, Nones::Read);
        let failed = if self.mentions_nones() {
            match self.attempt_run(&parse, &line_breaks, run, Indexed::Accepted) {
                Ok(parsed) => return Ok(parsed),
                Err(negated) => furthest(failed, negated),
            }
        } else {
            failed
        };
        if !self.mentions_indexed() {
            return Err(failed);
        }
        self.attempt_run(&parse, &line_breaks, run, Indexed::Read)
            .map_err(|indexed| furthest(failed, indexed))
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
            let run = (
                Paths::Accepted,
                Axes::Accepted,
                Patterns::Accepted,
                Nones::Accepted,
            );
            match self.attempt_run(parse, line_breaks, run, Indexed::Accepted) {
                Ok(parsed) => return Ok(parsed),
                Err(counted) => furthest(accepted, counted),
            }
        } else {
            accepted
        };
        let failed = if self.mentions_paths() {
            let run = (
                Paths::Read,
                Axes::Accepted,
                Patterns::Accepted,
                Nones::Accepted,
            );
            match self.attempt_run(parse, line_breaks, run, Indexed::Accepted) {
                Ok(parsed) => return Ok(parsed),
                Err(pathed) => furthest(failed, pathed),
            }
        } else {
            failed
        };
        let failed = if self.mentions_axes() {
            let run = (Paths::Read, Axes::Read, Patterns::Accepted, Nones::Accepted);
            match self.attempt_run(parse, line_breaks, run, Indexed::Accepted) {
                Ok(parsed) => return Ok(parsed),
                Err(subscripted) => furthest(failed, subscripted),
            }
        } else {
            failed
        };
        if !self.mentions_patterns() {
            return Err(failed);
        }
        let run = (Paths::Read, Axes::Read, Patterns::Read, Nones::Accepted);
        self.attempt_run(parse, line_breaks, run, Indexed::Accepted)
            .map_err(|destructured| furthest(failed, destructured))
    }

    fn attempt_run<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        (paths, axes, patterns, nones): (Paths, Axes, Patterns, Nones),
        indexed: Indexed,
    ) -> Result<T> {
        *self = Parser {
            line_breaks: line_breaks.to_vec(),
            counts: Counts::Read,
            paths,
            axes,
            patterns,
            nones,
            indexed,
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
            counts: self.counts,
            paths: self.paths,
            axes: self.axes,
            patterns: self.patterns,
            nones: self.nones,
            indexed: self.indexed,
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
            counts: self.counts,
            paths: self.paths,
            axes: self.axes,
            patterns: self.patterns,
            nones: self.nones,
            indexed: self.indexed,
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
            counts: self.counts,
            paths: self.paths,
            axes: self.axes,
            patterns: self.patterns,
            nones: self.nones,
            indexed: self.indexed,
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

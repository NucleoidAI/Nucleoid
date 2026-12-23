use super::braces::Origin;
use super::primary::ObjectValues;
use super::run::Run;
use super::solves::Header;
use super::{Parser, furthest};
use crate::error::{Error, Position, Result};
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
        let failed = if self.mentions_nones() {
            match self.attempt_run(&parse, &line_breaks, Run::NEGATED) {
                Ok(parsed) => return Ok(parsed),
                Err(negated) => furthest(failed, negated),
            }
        } else {
            failed
        };
        let failed = if self.mentions_indexed() {
            match self.attempt_run(&parse, &line_breaks, Run::INDEXED) {
                Ok(parsed) => return Ok(parsed),
                Err(indexed) => furthest(failed, indexed),
            }
        } else {
            failed
        };
        self.attempt_final_runs(&parse, &line_breaks, failed)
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

    fn attempt_closing_runs<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        failed: Error,
    ) -> Result<T> {
        if self.mentions_assignment_values() {
            if let Ok(parsed) = self.attempt_run(parse, line_breaks, Run::ASSIGNED) {
                return Ok(parsed);
            }
        }
        let failed = if self.mentions_ordinals() {
            match self.attempt_run(parse, line_breaks, Run::ORDINAL) {
                Ok(parsed) => return Ok(parsed),
                Err(ordinal) => furthest(failed, ordinal),
            }
        } else {
            failed
        };
        let failed = if self.mentions_tallies() {
            match self.attempt_run(parse, line_breaks, Run::TALLIED) {
                Ok(parsed) => return Ok(parsed),
                Err(tallied) => furthest(failed, tallied),
            }
        } else {
            failed
        };
        if self.mentions_abbreviations() {
            if let Ok(parsed) = self.attempt_run(parse, line_breaks, Run::ABBREVIATED) {
                return Ok(parsed);
            }
        }
        self.attempt_operator_runs(parse, line_breaks, failed)
    }

    fn attempt_operator_runs<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        failed: Error,
    ) -> Result<T> {
        if self.mentions_operator_functions() {
            if let Some(parsed) =
                self.attempt_pair(parse, line_breaks, Run::OPERATED, Run::ROWED_OPERATED)
            {
                return Ok(parsed);
            }
        }
        self.attempt_uniqueness_runs(parse, line_breaks, failed)
    }

    fn attempt_uniqueness_runs<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        failed: Error,
    ) -> Result<T> {
        if self.mentions_uniqueness() {
            if let Some(parsed) =
                self.attempt_pair(parse, line_breaks, Run::UNIQUE, Run::ROWED_UNIQUE)
            {
                return Ok(parsed);
            }
        }
        self.attempt_equal_runs(parse, line_breaks, failed)
    }

    fn attempt_equal_runs<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        failed: Error,
    ) -> Result<T> {
        if self.mentions_equals() {
            if let Some(parsed) =
                self.attempt_pair(parse, line_breaks, Run::EQUAL, Run::ROWED_EQUAL)
            {
                return Ok(parsed);
            }
        }
        self.attempt_solve_runs(parse, line_breaks, failed)
    }

    fn attempt_solve_runs<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        failed: Error,
    ) -> Result<T> {
        if !self.mentions_solves() {
            return self.attempt_consecutive_runs(parse, line_breaks, failed);
        }
        let failed = match self.attempt_solve_run(parse, line_breaks, Run::SOLVED, failed) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        if !self.mentions_argument_rows() {
            return self.attempt_consecutive_runs(parse, line_breaks, failed);
        }
        self.attempt_solve_run(parse, line_breaks, Run::ROWED_SOLVED, failed)
            .or_else(|error| self.attempt_consecutive_runs(parse, line_breaks, error))
    }

    fn attempt_solve_run<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        run: Run,
        failed: Error,
    ) -> Result<T> {
        self.solve_header = Header::Absent;
        self.attempt_run(parse, line_breaks, run)
            .map_err(|solved| match self.solve_header {
                Header::Absent => failed,
                Header::Complete if solved.position().is_none() => solved,
                Header::Complete => furthest(failed, solved),
            })
    }

    fn attempt_consecutive_runs<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        failed: Error,
    ) -> Result<T> {
        if !self.mentions_consecutives() {
            return Err(failed);
        }
        self.attempt_pair(parse, line_breaks, Run::CONSECUTIVE, Run::ROWED_CONSECUTIVE)
            .ok_or(failed)
    }

    fn attempt_pair<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        run: Run,
        rowed: Run,
    ) -> Option<T> {
        if let Ok(parsed) = self.attempt_run(parse, line_breaks, run) {
            return Some(parsed);
        }
        if !self.mentions_argument_rows() {
            return None;
        }
        self.attempt_run(parse, line_breaks, rowed).ok()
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
            run,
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

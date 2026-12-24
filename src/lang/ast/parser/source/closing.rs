use crate::error::{Error, Position, Result};
use crate::lang::ast::parser::run::Run;
use crate::lang::ast::parser::searches::Header;
use crate::lang::ast::parser::solves::Solves;
use crate::lang::ast::parser::{Parser, furthest};

impl Parser {
    pub(super) fn attempt_closing_runs<T>(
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
        let failed = match self.attempt_paired_runs(parse, line_breaks, failed) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        self.attempt_membership_abbreviations(parse, line_breaks, failed)
    }

    fn attempt_membership_abbreviations<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        failed: Error,
    ) -> Result<T> {
        if !self.mentions_abbreviations() && !self.mentions_membership_abbreviations() {
            return Err(failed);
        }
        self.solve_header = Header::Absent;
        self.attempt_run(parse, line_breaks, Run::ABBREVIATED_MEMBERSHIPS)
            .map_err(|_| failed)
    }

    fn attempt_paired_runs<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        mut failed: Error,
    ) -> Result<T> {
        for (mentioned, pair) in [
            (
                self.mentions_operator_functions(),
                [Run::OPERATED, Run::ROWED_OPERATED],
            ),
            (self.mentions_uniqueness(), [Run::UNIQUE, Run::ROWED_UNIQUE]),
            (self.mentions_equals(), [Run::EQUAL, Run::ROWED_EQUAL]),
            (self.mentions_solves(), [Run::SOLVED, Run::ROWED_SOLVED]),
            (
                self.mentions_consecutives(),
                [Run::CONSECUTIVE, Run::ROWED_CONSECUTIVE],
            ),
            (
                self.mentions_optimizes(),
                [Run::OPTIMIZED, Run::ROWED_OPTIMIZED],
            ),
        ] {
            if !mentioned {
                continue;
            }
            match self.attempt_pair(parse, line_breaks, pair, failed) {
                Ok(parsed) => return Ok(parsed),
                Err(error) => failed = error,
            }
        }
        Err(failed)
    }

    fn attempt_pair<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        [run, rowed]: [Run; 2],
        failed: Error,
    ) -> Result<T> {
        let failed = match self.attempt_paired_run(parse, line_breaks, run, failed) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        if !self.mentions_argument_rows() {
            return Err(failed);
        }
        self.attempt_paired_run(parse, line_breaks, rowed, failed)
    }

    fn attempt_paired_run<T>(
        &mut self,
        parse: &impl Fn(&mut Self) -> Result<T>,
        line_breaks: &[Position],
        run: Run,
        failed: Error,
    ) -> Result<T> {
        self.solve_header = Header::Absent;
        let attempted = self.attempt_run(parse, line_breaks, run);
        debug_assert!(run.solves == Solves::Read || self.solve_header == Header::Absent);
        attempted.map_err(|error| match self.solve_header {
            Header::Absent => failed,
            Header::Complete if error.position().is_none() => error,
            Header::Complete => furthest(failed, error),
        })
    }
}

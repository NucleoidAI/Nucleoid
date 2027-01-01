use super::StageReadings;
use crate::error::Position;
use crate::lang::ast::lexer::Spanned;
use crate::lang::ast::parser::Parser;
use crate::lang::ast::parser::run::Run;
use crate::lang::ast::parser::searches::Header;
use crate::lang::ast::parser::thens::Thens;

#[derive(Debug)]
pub(super) struct Start {
    tokens: Vec<Spanned>,
    thens: Thens,
}

impl Start {
    pub(super) fn restarted(&self) -> Self {
        Start {
            tokens: self.tokens.clone(),
            thens: self.thens.restarted(),
        }
    }
}

impl Parser {
    pub(super) fn start(&self) -> Start {
        Start {
            tokens: self.tokens.clone(),
            thens: self.thens.restarted(),
        }
    }

    pub(super) fn restart(&mut self, start: Start, line_breaks: &[Position], run: Run) {
        *self = Parser {
            tokens: start.tokens,
            line_breaks: line_breaks.to_vec(),
            stage_readings: StageReadings::default(),
            solve_header: Header::Absent,
            thens: start.thens,
            run,
            ..self.renewed()
        };
    }
}

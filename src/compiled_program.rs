use crate::error::Result;
use crate::lang::ast::Program;
use crate::{facts, statement};

#[derive(Debug)]
pub struct CompiledProgram {
    program: Program,
}

impl CompiledProgram {
    pub fn new(source: &str) -> Result<Self> {
        let program = statement::compile(source)?;
        Ok(Self { program })
    }

    pub fn from_json(source: &str) -> Result<Self> {
        let program = facts::compile(source)?;
        Ok(Self { program })
    }

    #[must_use]
    pub fn to_source(&self) -> Option<String> {
        facts::program_text(&self.program.statements)
    }

    #[must_use]
    pub(crate) fn program(&self) -> &Program {
        &self.program
    }
}

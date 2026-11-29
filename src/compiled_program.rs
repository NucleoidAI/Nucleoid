use crate::error::Result;
use crate::lang::ast::Program;
use crate::statement;

#[derive(Debug)]
pub struct CompiledProgram {
    program: Program,
}

impl CompiledProgram {
    pub fn new(source: &str) -> Result<Self> {
        let program = statement::compile(source)?;
        Ok(Self { program })
    }

    #[must_use]
    pub(crate) fn program(&self) -> &Program {
        &self.program
    }
}

use std::fmt;

use crate::compiled_program::CompiledProgram;
use crate::error::{Error, Result};
use crate::runtime::Runtime;
use crate::transaction::Transaction;
use crate::value::Value;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub struct BatchError {
    program_index: Option<usize>,
    #[source]
    error: Error,
}

impl BatchError {
    #[must_use]
    pub fn program_index(&self) -> Option<usize> {
        self.program_index
    }

    #[must_use]
    pub fn error(&self) -> &Error {
        &self.error
    }

    #[must_use]
    pub fn into_error(self) -> Error {
        self.error
    }
}

impl fmt::Display for BatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.program_index {
            Some(index) => write!(f, "compiled batch failed at program index {index}"),
            None => f.write_str("compiled batch failed before execution"),
        }
    }
}

impl Runtime {
    pub fn run_compiled_batch(&mut self, programs: &[CompiledProgram]) -> Result<Vec<Value>> {
        self.run_compiled_batch_indexed(programs)
            .map_err(BatchError::into_error)
    }

    pub fn run_compiled_batch_indexed(
        &mut self,
        programs: &[CompiledProgram],
    ) -> std::result::Result<Vec<Value>, BatchError> {
        if programs.is_empty() {
            return Ok(Vec::new());
        }

        let results = self.execute_batch(programs)?;
        self.transaction.commit();
        Ok(results)
    }

    pub fn run_compiled_batch_undoable(
        &mut self,
        programs: &[CompiledProgram],
    ) -> Result<(Vec<Value>, Transaction)> {
        if programs.is_empty() {
            return Ok((Vec::new(), Transaction::new()));
        }

        let results = self
            .execute_batch(programs)
            .map_err(BatchError::into_error)?;
        Ok((results, self.transaction.commit_and_take()))
    }

    fn execute_batch(
        &mut self,
        programs: &[CompiledProgram],
    ) -> std::result::Result<Vec<Value>, BatchError> {
        debug_assert!(!programs.is_empty());
        let mut results = reserve_results(programs.len())?;

        self.execute_top_level(|runtime| {
            for (index, program) in programs.iter().enumerate() {
                let value = runtime
                    .execute_in_transaction(program.program())
                    .map_err(|error| BatchError {
                        program_index: Some(index),
                        error,
                    })?;
                results.push(value);
            }
            Ok(results)
        })
    }
}

fn reserve_results(count: usize) -> std::result::Result<Vec<Value>, BatchError> {
    let mut results = Vec::new();
    results.try_reserve_exact(count).map_err(|_| BatchError {
        program_index: None,
        error: Error::type_error("Cannot allocate compiled batch results"),
    })?;
    Ok(results)
}

#[cfg(test)]
mod tests;

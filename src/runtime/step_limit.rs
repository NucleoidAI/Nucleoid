use std::num::NonZeroU64;

use crate::error::{Error, Result};
use crate::runtime::Runtime;

impl Runtime {
    pub fn set_step_limit(&mut self, limit: Option<NonZeroU64>) {
        self.step_limit = limit;
    }

    #[must_use]
    pub fn step_limit(&self) -> Option<NonZeroU64> {
        self.step_limit
    }

    pub(crate) fn spend_step(&mut self) -> Result<()> {
        let Some(limit) = self.step_limit else {
            return Ok(());
        };
        self.steps = self.steps.saturating_add(1);
        if self.steps > limit.get() {
            return Err(Error::type_error("Step limit exceeded"));
        }
        Ok(())
    }

    #[must_use]
    pub(crate) fn step_limit_exceeded(&self) -> bool {
        self.step_limit
            .is_some_and(|limit| self.steps > limit.get())
    }
}

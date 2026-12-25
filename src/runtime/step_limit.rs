use std::num::NonZeroU64;

use crate::error::{Error, Result};
use crate::runtime::Runtime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StepUsage {
    limit: NonZeroU64,
    spent: u64,
    exceeded: bool,
}

impl StepUsage {
    pub(super) fn new(limit: NonZeroU64, attempts: u64) -> Self {
        Self {
            limit,
            spent: attempts.min(limit.get()),
            exceeded: attempts > limit.get(),
        }
    }

    #[must_use]
    pub fn limit(&self) -> NonZeroU64 {
        self.limit
    }

    #[must_use]
    pub fn spent(&self) -> u64 {
        self.spent
    }

    #[must_use]
    pub fn remaining(&self) -> u64 {
        self.limit.get() - self.spent
    }

    #[must_use]
    pub fn exceeded(&self) -> bool {
        self.exceeded
    }
}

impl Runtime {
    pub fn set_step_limit(&mut self, limit: Option<NonZeroU64>) {
        self.step_limit = limit;
    }

    #[must_use]
    pub fn step_limit(&self) -> Option<NonZeroU64> {
        self.step_limit
    }

    #[must_use]
    pub fn step_usage(&self) -> Option<StepUsage> {
        self.last_step_usage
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

use crate::error::{Error, Result};

const MAX_WAYS: usize = 1_000;
const MAX_BRANCHES: usize = 20_000;
const MAX_WORK: usize = 10_000_000;
const PER_UNIT: usize = 16;

#[derive(Debug, Default)]
pub(super) struct Work {
    units: usize,
    steps: usize,
}

impl Work {
    pub(super) fn spend(&mut self, units: usize) -> Result<()> {
        self.units = self.units.saturating_add(units);
        if self.units > MAX_WORK {
            return Err(Error::type_error(format!(
                "ways tries at most {MAX_WORK} combinations"
            )));
        }
        Ok(())
    }

    pub(super) fn spend_steps(&mut self, steps: usize) -> Result<()> {
        self.steps = self.steps.saturating_add(steps);
        let units = self.steps / PER_UNIT;
        self.steps %= PER_UNIT;
        self.spend(units)
    }
}

pub(super) fn check_branches(count: usize) -> Result<()> {
    at_most(count, MAX_BRANCHES)
}

pub(super) fn check_ways(count: usize) -> Result<()> {
    at_most(count, MAX_WAYS)
}

fn at_most(count: usize, limit: usize) -> Result<()> {
    if count > limit {
        return Err(Error::type_error(format!(
            "ways lists at most {MAX_WAYS} ways"
        )));
    }
    Ok(())
}

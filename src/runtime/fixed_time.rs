use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::builtins::date::Clock;
use crate::runtime::Runtime;

const NANOS_PER_MILLI: u128 = 1_000_000;

impl Runtime {
    pub fn set_fixed_time(&mut self, time: Option<SystemTime>) {
        self.fixed_time = time;
    }

    #[must_use]
    pub fn fixed_time(&self) -> Option<SystemTime> {
        self.fixed_time
    }

    #[must_use]
    pub(crate) fn clock(&self) -> Clock {
        self.fixed_time
            .map_or(Clock::System, |time| Clock::Fixed(epoch_millis(time)))
    }
}

#[must_use]
fn epoch_millis(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => millis_after(after),
        Err(before) => millis_before(before.duration()),
    }
}

#[must_use]
fn millis_after(elapsed: Duration) -> i64 {
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}

#[must_use]
fn millis_before(remaining: Duration) -> i64 {
    let millis = remaining.as_nanos().div_ceil(NANOS_PER_MILLI);
    i64::try_from(millis).map_or(i64::MIN, |whole| -whole)
}

#[cfg(test)]
mod tests;

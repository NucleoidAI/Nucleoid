use std::time::{SystemTime, UNIX_EPOCH};

use nucleoid::Runtime;

use crate::{TimeError, parse_time};

pub(crate) const NOW: &str = ".now";

const OFF: &str = "off";

const NANOS_PER_MILLI: u128 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Now {
    Report,
    Set(Option<SystemTime>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum NowError {
    #[error("Usage: .now [TIME|off]")]
    Usage,
}

impl Now {
    pub(crate) fn parse(command: &str) -> Result<Self, NowError> {
        match command.strip_prefix(NOW).ok_or(NowError::Usage)?.trim() {
            "" => Ok(Self::Report),
            OFF => Ok(Self::Set(None)),
            text => match parse_time(text) {
                Ok(time) => Ok(Self::Set(Some(time))),
                Err(TimeError::Invalid | TimeError::OutOfRange) => Err(NowError::Usage),
            },
        }
    }

    #[must_use]
    pub(crate) fn apply(self, runtime: &mut Runtime) -> String {
        if let Self::Set(time) = self {
            runtime.set_fixed_time(time);
        }
        reply(runtime.fixed_time())
    }
}

fn reply(time: Option<SystemTime>) -> String {
    match time {
        Some(time) => format!("now {}.", epoch_millis(time)),
        None => "now off.".to_owned(),
    }
}

fn epoch_millis(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(elapsed) => i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX),
        Err(before) => {
            let millis = before.duration().as_nanos().div_ceil(NANOS_PER_MILLI);
            i64::try_from(millis).map_or(i64::MIN, |whole| -whole)
        }
    }
}

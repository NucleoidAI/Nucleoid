use std::num::NonZeroU64;

use nucleoid::{Runtime, StepUsage};

pub(crate) const STEPS: &str = ".steps";

const OFF: &str = "off";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Steps {
    Report,
    Limit(Option<NonZeroU64>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum StepsError {
    #[error("Usage: .steps [N|off]")]
    Usage,
}

impl Steps {
    pub(crate) fn parse(command: &str) -> Result<Self, StepsError> {
        match command.strip_prefix(STEPS).ok_or(StepsError::Usage)?.trim() {
            "" => Ok(Self::Report),
            OFF => Ok(Self::Limit(None)),
            number => match number.parse::<NonZeroU64>() {
                Ok(limit) => Ok(Self::Limit(Some(limit))),
                Err(_) => Err(StepsError::Usage),
            },
        }
    }

    #[must_use]
    pub(crate) fn apply(self, runtime: &mut Runtime) -> String {
        match self {
            Self::Report => report(runtime.step_limit(), runtime.step_usage()),
            Self::Limit(limit) => {
                runtime.set_step_limit(limit);
                reply(runtime.step_limit())
            }
        }
    }
}

fn reply(limit: Option<NonZeroU64>) -> String {
    match limit {
        Some(limit) => format!("steps {limit}."),
        None => "steps off.".to_owned(),
    }
}

fn report(limit: Option<NonZeroU64>, usage: Option<StepUsage>) -> String {
    let current = reply(limit);
    let Some(usage) = usage else {
        return current;
    };
    let noun = if usage.limit().get() == 1 {
        "step"
    } else {
        "steps"
    };
    let ending = if usage.exceeded() { " and ran out" } else { "" };
    format!(
        "{current}\nLast run spent {} of {} {noun}{ending}.",
        usage.spent(),
        usage.limit()
    )
}

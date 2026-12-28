use std::fmt::{self, Display};
use std::path::Path;

use nucleoid::{AssertionFailure, Error, Runtime};

use super::{Comparison, ErrorFormat, Kind, Record, traced};
use crate::Origin;

const SESSION: &str = "session";

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub(crate) enum InputError {
    #[error(transparent)]
    Compile(Error),
    #[error(transparent)]
    Run(Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source<'path> {
    Session,
    File(&'path Path),
}

impl Display for Source<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Session => formatter.write_str(SESSION),
            Self::File(path) => Origin::File(path).fmt(formatter),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Report<'path> {
    format: ErrorFormat,
    source: Source<'path>,
}

impl<'path> Report<'path> {
    #[must_use]
    pub(crate) fn session(format: ErrorFormat) -> Self {
        Self {
            format,
            source: Source::Session,
        }
    }

    #[must_use]
    pub(crate) fn file(format: ErrorFormat, path: &'path Path) -> Self {
        Self {
            format,
            source: Source::File(path),
        }
    }

    #[must_use]
    pub(crate) fn failure(self, runtime: &Runtime, error: &InputError) -> String {
        match (self.format, error) {
            (ErrorFormat::Human, InputError::Compile(error) | InputError::Run(error)) => {
                traced(error)
            }
            (ErrorFormat::Json, InputError::Compile(error)) => {
                debug_assert!(error.thrown_value().is_none());
                Record::error(self.source, error).to_string()
            }
            (ErrorFormat::Json, InputError::Run(error)) => {
                Record::run_error(runtime, self.source, error).to_string()
            }
        }
    }

    #[must_use]
    pub(crate) fn render(self, error: &Error) -> String {
        match self.format {
            ErrorFormat::Human => error.to_string(),
            ErrorFormat::Json => Record::render_error(self.source, error).to_string(),
        }
    }

    #[must_use]
    pub(crate) fn unrenderable(self, message: impl Display) -> String {
        match self.format {
            ErrorFormat::Human => message.to_string(),
            ErrorFormat::Json => Record::new(Kind::Render, self.source, message).to_string(),
        }
    }

    #[must_use]
    pub(crate) fn assertion(self, runtime: &Runtime, failure: &AssertionFailure) -> String {
        match self.format {
            ErrorFormat::Human => format!("assertion failed: {}", Comparison(failure)),
            ErrorFormat::Json => {
                Record::assertion_failure(runtime, self.source, failure).to_string()
            }
        }
    }
}

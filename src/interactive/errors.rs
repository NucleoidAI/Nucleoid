use crate::diagnostics::ErrorFormat;

pub(crate) const ERRORS: &str = ".errors";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Errors {
    Report,
    Set(ErrorFormat),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ErrorsError {
    #[error("Usage: .errors [human|json]")]
    Usage,
}

impl Errors {
    pub(crate) fn parse(command: &str) -> Result<Self, ErrorsError> {
        let argument = command.strip_prefix(ERRORS).ok_or(ErrorsError::Usage)?;
        match argument.trim() {
            "" => Ok(Self::Report),
            format => <ErrorFormat as clap::ValueEnum>::from_str(format, false)
                .map(Self::Set)
                .map_err(|_| ErrorsError::Usage),
        }
    }

    #[must_use]
    pub(crate) fn apply(self, format: &mut ErrorFormat) -> String {
        if let Self::Set(chosen) = self {
            *format = chosen;
        }
        format!("errors {format}.")
    }
}

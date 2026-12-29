mod mistakes;
#[cfg(test)]
mod tests;

use nucleoid::{Error, ErrorKind};
use regex::Regex;

use crate::fault::{Fault, NOT_DEFINED};
use crate::tokens;
use mistakes::{CAPTURE, MISTAKES};

#[must_use]
pub(crate) fn hint(error: &Error, code: &str) -> Option<&'static str> {
    let message = error.message();
    if error.kind() == ErrorKind::Thrown {
        return None;
    }
    if let Some(name) = message.strip_suffix(NOT_DEFINED)
        && tokens::parameters(&tokens::of(code)).contains(name)
    {
        return Some(CAPTURE);
    }
    let source = Fault::of(error, code).map_or("", |fault| fault.source);
    MISTAKES
        .iter()
        .find(|mistake| matches(mistake.message, &message) && matches(mistake.line, source))
        .map(|mistake| mistake.hint)
}

fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(pattern).is_ok_and(|pattern| pattern.is_match(text))
}

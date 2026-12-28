use std::fmt::Display;

#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Flow {
    Continue,
    Reported,
    Exit,
}

pub(super) fn print_reply(reply: impl Display) -> Flow {
    println!("{reply}");
    Flow::Continue
}

pub(super) fn print_error(error: impl Display) -> Flow {
    eprintln!("{error}");
    Flow::Reported
}

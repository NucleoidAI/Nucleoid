use std::io;
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error(
        "There is no world with the id `{0}`. To start a new world, leave `world_id` out: the result then gives its id. Worlds last until this server stops, and beyond 64 the one used longest ago is dropped."
    )]
    UnknownWorld(String),
    #[error(
        "The code names the world `{0}`. Pass this id as the argument `world_id` and leave it out of the code."
    )]
    MisplacedId(String),
    #[error("The world `{0}` holds nothing that could be undone.")]
    NothingToUndo(String),
    #[error(
        "The run took longer than {} s and was stopped. Nothing from it was kept. Look for a loop that never ends, or do less in one run.",
        .0.as_secs()
    )]
    Timeout(Duration),
    #[error(
        "The run needed more than {0} MB of memory and was stopped. Nothing from it was kept. Build smaller lists and texts, or do less in one run."
    )]
    Memory(usize),
    #[error("The runtime stopped unexpectedly: {0}. Nothing from this run was kept.")]
    Crash(String),
    #[error(
        "The world `{world}` cannot be rebuilt: {reason} Undo its last change with nucleoid_undo, or start a new world."
    )]
    Rebuild { world: String, reason: String },
    #[error("The runtime cannot be started: {0}")]
    Start(#[from] io::Error),
}

impl Error {
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::UnknownWorld(_) => "UnknownWorld",
            Self::MisplacedId(_) => "MisplacedId",
            Self::NothingToUndo(_) => "NothingToUndo",
            Self::Timeout(_) => "Timeout",
            Self::Memory(_) => "MemoryLimit",
            Self::Crash(_) => "Crash",
            Self::Rebuild { .. } => "Rebuild",
            Self::Start(_) => "Start",
        }
    }
}

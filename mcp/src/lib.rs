#![warn(
    clippy::pedantic,
    clippy::debug_assert_with_mut_call,
    clippy::exit,
    clippy::expect_used,
    clippy::format_push_string,
    clippy::indexing_slicing,
    clippy::infinite_loop,
    clippy::let_underscore_must_use,
    clippy::let_underscore_untyped,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::shadow_unrelated,
    clippy::string_slice,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable,
    clippy::unused_result_ok,
    clippy::unwrap_used,
    missing_debug_implementations,
    rust_2018_idioms,
    single_use_lifetimes,
    trivial_casts,
    trivial_numeric_casts,
    unreachable_pub,
    unused_import_braces,
    unused_lifetimes,
    unused_qualifications
)]
#![allow(clippy::missing_errors_doc)]
#![cfg_attr(
    test,
    allow(
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::panic_in_result_fn,
        clippy::shadow_unrelated,
        clippy::string_slice,
        clippy::too_many_lines,
        clippy::unreachable,
        clippy::unwrap_used
    )
)]

mod difference;
mod docs;
mod error;
mod fault;
mod hints;
mod model;
mod names;
mod pitfalls;
mod process;
mod protocol;
mod questions;
mod render;
mod report;
mod server;
mod source;
mod tokens;
mod worker;
mod worlds;

pub use error::Error;
pub use process::Launcher;
pub use server::Server;
pub use worker::work;

pub const VERSION: &str = match option_env!("NUCLEOID_MCP_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

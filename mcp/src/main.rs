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

use std::alloc::System;
use std::env;
use std::error::Error;
use std::io::{self, IsTerminal};
use std::process::ExitCode;
use std::time::Duration;

use cap::Cap;
use clap::Parser;
use nucleoid_mcp::{Launcher, Server, VERSION, work};
use rmcp::ServiceExt;
use rmcp::transport::stdio;

const BYTES_PER_MEGABYTE: usize = 1024 * 1024;

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, usize::MAX);

#[derive(Debug, Parser)]
#[command(name = "nucleoid-mcp", version = VERSION, about)]
struct Cli {
    #[arg(
        long,
        value_name = "SECONDS",
        default_value_t = 10,
        value_parser = clap::value_parser!(u64).range(1..=86_400),
        help = "Stop a run that takes longer than this"
    )]
    timeout: u64,
    #[arg(
        long,
        value_name = "MB",
        default_value_t = 1024,
        value_parser = clap::value_parser!(u32).range(16..=1_048_576),
        help = "Stop a run that needs more memory than this"
    )]
    memory: u32,
    #[arg(long, hide = true)]
    worker: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let outcome = if cli.worker {
        be_worker(&cli)
    } else {
        serve(&cli)
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("nucleoid-mcp: {error}");
            ExitCode::FAILURE
        }
    }
}

fn be_worker(cli: &Cli) -> Result<(), Box<dyn Error>> {
    let bytes = usize::try_from(cli.memory)?.saturating_mul(BYTES_PER_MEGABYTE);
    ALLOCATOR
        .set_limit(bytes)
        .map_err(|()| "the memory limit is too low to start")?;
    Ok(work()?)
}

#[tokio::main(flavor = "current_thread")]
async fn serve(cli: &Cli) -> Result<(), Box<dyn Error>> {
    if io::stdin().is_terminal() {
        eprintln!(
            "This is an MCP server. Add it to an LLM client, which starts it and talks to it over standard input and output."
        );
    }
    let timeout = Duration::from_secs(cli.timeout);
    let launcher = Launcher::new(env::current_exe()?, timeout, usize::try_from(cli.memory)?);
    let service = Server::new(launcher).serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}

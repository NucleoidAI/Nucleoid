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

mod continuation;
mod diagnostics;
mod interactive;
mod listing;
mod terminal;

use std::borrow::Cow;
use std::fmt::{self, Display};
use std::io::{self, IsTerminal};
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use clap::{CommandFactory, Parser};
use nucleoid::builtins::date;
use nucleoid::graph::NodeKey;
use nucleoid::{AssertionFailure, CompiledProgram, Runtime, Value};

use diagnostics::{Diagnostics, ErrorFormat};

const REPL_TITLE: &str = "🌿 Nucleoid - Logic Language for World Models";
const REPL_TAGLINE: &str = "🌎 Inspired by Nature";
const INDENT: &str = "    ";

#[derive(Parser)]
#[command(
    name = "nucleoid",
    version,
    about = "Nucleoid declarative logic runtime"
)]
#[expect(clippy::struct_excessive_bools)]
struct Cli {
    /// A source file to run. Without one, statements are read from the terminal.
    file: Option<PathBuf>,

    #[arg(hide = true)]
    files: Vec<PathBuf>,

    /// Print the logic graph after running.
    #[arg(long)]
    graph: bool,

    #[arg(
        long,
        help = "Print the program's variables and instances after running"
    )]
    state: bool,

    /// Serialize the program's result as JSON.
    #[arg(long)]
    json: bool,

    /// Use the line-oriented REPL instead of the full-screen terminal workspace.
    #[arg(long)]
    plain: bool,

    /// Fail any run that takes more than N execution steps.
    #[arg(long, value_name = "N")]
    max_steps: Option<NonZeroU64>,

    #[arg(
        long,
        value_name = "TIME",
        allow_negative_numbers = true,
        value_parser = parse_time,
        help = "Fix the current time, in milliseconds since the Unix epoch or as a date"
    )]
    now: Option<SystemTime>,

    #[arg(long, help = "Check the file's syntax without running it")]
    check: bool,

    #[arg(long, help = "Read a program from standard input")]
    stdin: bool,

    #[arg(
        short = 'i',
        long,
        conflicts_with_all = ["check", "stdin"],
        help = "Open the interactive session after running the program"
    )]
    interactive: bool,

    #[arg(
        short = 'e',
        long = "eval",
        value_name = "CODE",
        allow_hyphen_values = true,
        hide = true
    )]
    eval: Vec<String>,

    #[arg(
        long,
        value_enum,
        value_name = "FORMAT",
        default_value_t,
        help_heading = "Diagnostics",
        help = "Print errors and failed assertions as text or as JSON lines"
    )]
    error_format: ErrorFormat,
}

impl Cli {
    fn parse_checked() -> Self {
        let cli = Self::parse();
        if (cli.check || cli.state) && cli.origins().next().is_none() {
            let mut command = Self::command();
            if cli.check {
                command = command.mut_arg("check", |arg| arg.requires("file"));
            }
            if cli.state {
                command = command.mut_arg("state", |arg| arg.requires("file"));
            }
            if let Err(error) = command.try_get_matches() {
                error.exit();
            }
        }
        cli
    }

    fn origins(&self) -> impl Iterator<Item = Origin<'_>> {
        let files = self
            .file
            .iter()
            .chain(&self.files)
            .map(|path| Origin::File(path));
        let stdin = self.stdin.then_some(Origin::Stdin);
        let inline = self
            .eval
            .iter()
            .zip(1..)
            .map(|(text, position)| Origin::Inline { position, text });
        files.chain(stdin).chain(inline)
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse_checked();
    let mut runtime = Runtime::new();
    runtime.set_step_limit(cli.max_steps);
    runtime.set_fixed_time(cli.now);

    let origins: Vec<Origin<'_>> = cli.origins().collect();
    if origins.is_empty() {
        debug_assert!(!cli.check && !cli.state);
        return session(&mut runtime, &cli, Vec::new());
    }

    let run = execute(&mut runtime, origins, &cli);
    if !cli.interactive {
        return run.code;
    }

    debug_assert!(!cli.check && !cli.stdin);
    let interaction = session(&mut runtime, &cli, run.opening);
    if run.code == ExitCode::SUCCESS {
        interaction
    } else {
        run.code
    }
}

#[derive(Debug)]
struct Run {
    code: ExitCode,
    opening: Vec<Arc<str>>,
}

impl From<ExitCode> for Run {
    fn from(code: ExitCode) -> Self {
        Self {
            code,
            opening: Vec::new(),
        }
    }
}

fn execute(runtime: &mut Runtime, origins: Vec<Origin<'_>>, cli: &Cli) -> Run {
    let diagnostics = Diagnostics::new(Naming::of(&origins), cli.error_format);
    let sources = match compile_all(origins, diagnostics, cli) {
        Ok(sources) => sources,
        Err(code) => return Run::from(code),
    };

    if cli.check {
        return Run::from(ExitCode::SUCCESS);
    }

    run_all(runtime, sources, diagnostics, cli)
}

fn session(runtime: &mut Runtime, cli: &Cli, opening: Vec<Arc<str>>) -> ExitCode {
    if !cli.plain && io::stdin().is_terminal() && io::stdout().is_terminal() {
        match terminal::run(runtime, cli.json, cli.graph, opening) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("nucleoid: terminal editor failed: {error}");
                ExitCode::FAILURE
            }
        }
    } else {
        interactive::repl(runtime, cli.json, cli.graph, opening)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Naming {
    Unnamed,
    Named,
}

impl Naming {
    fn of(origins: &[Origin<'_>]) -> Self {
        if origins.len() > 1 {
            Self::Named
        } else {
            Self::Unnamed
        }
    }

    fn report(self, origin: Origin<'_>, message: impl Display) {
        match self {
            Self::Unnamed => eprintln!("{message}"),
            Self::Named => eprintln!("{origin}: {message}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin<'input> {
    File(&'input Path),
    Stdin,
    Inline { position: usize, text: &'input str },
}

impl<'input> Origin<'input> {
    fn read(self) -> Result<Cow<'input, str>, ReadError<'input>> {
        match self {
            Self::File(path) => std::fs::read_to_string(path).map(Cow::Owned),
            Self::Stdin => io::read_to_string(io::stdin()).map(Cow::Owned),
            Self::Inline { text, .. } => Ok(Cow::Borrowed(text)),
        }
        .map_err(|error| ReadError {
            origin: self,
            error,
        })
    }
}

impl Display for Origin<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(path) => path.display().fmt(formatter),
            Self::Stdin => formatter.write_str("--stdin"),
            Self::Inline { position, .. } => write!(formatter, "-e {position}"),
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("nucleoid: cannot read {origin}: {error}")]
struct ReadError<'input> {
    origin: Origin<'input>,
    error: io::Error,
}

#[derive(Debug)]
struct Source<'input> {
    origin: Origin<'input>,
    program: CompiledProgram,
    text: Option<Arc<str>>,
}

fn compile_all<'input>(
    origins: Vec<Origin<'input>>,
    diagnostics: Diagnostics,
    cli: &Cli,
) -> Result<Vec<Source<'input>>, ExitCode> {
    let mut sources = Vec::with_capacity(origins.len());

    for origin in origins {
        let text = match origin.read() {
            Ok(text) => text,
            Err(error) => {
                diagnostics.read(&error);
                return Err(ExitCode::FAILURE);
            }
        };

        match CompiledProgram::new(&text) {
            Ok(program) => sources.push(Source {
                origin,
                program,
                text: cli.interactive.then(|| Arc::from(text)),
            }),
            Err(error) => {
                diagnostics.compile(origin, &error);
                return Err(ExitCode::FAILURE);
            }
        }
    }

    Ok(sources)
}

fn run_all(
    runtime: &mut Runtime,
    sources: Vec<Source<'_>>,
    diagnostics: Diagnostics,
    cli: &Cli,
) -> Run {
    debug_assert!(!sources.is_empty());
    let mut failures: Vec<(Origin<'_>, AssertionFailure)> = Vec::new();
    let mut last: Option<(Origin<'_>, Value)> = None;
    let mut opening = Vec::new();

    for source in sources {
        let origin = source.origin;
        match runtime.run_compiled(&source.program) {
            Ok(value) => {
                failures.extend(
                    runtime
                        .take_assertions()
                        .into_iter()
                        .map(|failure| (origin, failure)),
                );
                last = Some((origin, value));
                opening.extend(source.text);
            }
            Err(error) => {
                let _: Vec<AssertionFailure> = runtime.take_assertions();
                diagnostics.run(runtime, origin, &error);
                return Run {
                    code: ExitCode::FAILURE,
                    opening,
                };
            }
        }
    }

    let Some((origin, value)) = last else {
        return Run {
            code: ExitCode::SUCCESS,
            opening,
        };
    };

    let code = match render(runtime, &value, cli.json) {
        Ok(rendered) => {
            println!("{rendered}");
            if cli.graph {
                print_graph(runtime);
            }
            if cli.state {
                listing::print(runtime, cli.json);
            }
            report(runtime, &failures, diagnostics)
        }
        Err(error) => {
            diagnostics.render(origin, &error);
            ExitCode::FAILURE
        }
    };
    Run { code, opening }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
enum TimeError {
    #[error("expected milliseconds since the Unix epoch or a date")]
    Invalid,
    #[error("time is out of range")]
    OutOfRange,
}

fn parse_time(text: &str) -> Result<SystemTime, TimeError> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let millis = if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
        text.parse::<i64>().map_err(|_| TimeError::OutOfRange)?
    } else {
        date::parse(text).ok_or(TimeError::Invalid)?
    };
    let offset = Duration::from_millis(millis.unsigned_abs());
    let time = if millis < 0 {
        UNIX_EPOCH.checked_sub(offset)
    } else {
        UNIX_EPOCH.checked_add(offset)
    };
    time.ok_or(TimeError::OutOfRange)
}

fn render(runtime: &Runtime, value: &Value, json: bool) -> nucleoid::Result<String> {
    if json {
        runtime.serialize_json(value)
    } else {
        Ok(value.to_string())
    }
}

/// Prints what the runtime is holding: every statement it tracks and what each
/// one waits on.
fn print_graph(runtime: &Runtime) {
    let graph = &runtime.graph;
    println!("\nlogic graph ({} nodes)", graph.len());

    for node in graph.nodes() {
        println!("  {} [{}]", node.key, node.kind);

        if !node.dependencies.is_empty() {
            let names: Vec<String> = node.dependencies.iter().map(NodeKey::to_string).collect();
            println!("    reads    {}", names.join(", "));
        }

        let observations: Vec<String> = graph
            .shape_dependencies(&node.key)
            .map(ToString::to_string)
            .collect();
        if !observations.is_empty() {
            println!("    observes {}", observations.join(", "));
        }

        if !node.dependents.is_empty() {
            let names: Vec<String> = node.dependents.iter().map(NodeKey::to_string).collect();
            println!("    updates  {}", names.join(", "));
        }
    }
}

fn report(
    runtime: &Runtime,
    failures: &[(Origin<'_>, AssertionFailure)],
    diagnostics: Diagnostics,
) -> ExitCode {
    if failures.is_empty() {
        return ExitCode::SUCCESS;
    }

    for (origin, failure) in failures {
        diagnostics.assertion(runtime, *origin, failure);
    }

    ExitCode::FAILURE
}

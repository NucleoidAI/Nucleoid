mod errors;
mod now;
mod save;
mod steps;
mod undo_history;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use nucleoid::{Runtime, Value};
use rustyline::error::ReadlineError;
use rustyline::{Cmd, DefaultEditor, EventHandler, KeyCode, KeyEvent, Modifiers};

use super::continuation::Pending;
use super::diagnostics::{ErrorFormat, InputError, Report};
use super::{INDENT, Origin, REPL_TAGLINE, REPL_TITLE, ReadError, listing, logic_graph, render};
pub(super) use errors::{ERRORS, Errors};
pub(super) use now::{NOW, Now};
pub(super) use save::Save;
pub(super) use steps::{STEPS, Steps};
use undo_history::Input;
pub(super) use undo_history::UndoHistory;

pub(super) const CONTINUATION_PROMPT: &str = "..";

const MAX_UNDO_STEPS: usize = 50;

const MAX_UNDO_CHANGES: usize = 20_000;

const CLEAR: &str = ".clear";

const NOTHING_TO_UNDO: &str = "Nothing to undo.";

const LOAD: &str = ".load";

const TRACE: &str = ".trace";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Load {
    Usage,
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Loaded<'path> {
    pub(super) path: &'path Path,
    pub(super) text: String,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum LoadError<'input> {
    #[error("Usage: .load FILE")]
    Usage,
    #[error(transparent)]
    Read(ReadError<'input>),
}

impl LoadError<'_> {
    #[must_use]
    pub(super) fn report(&self, format: ErrorFormat) -> String {
        match self {
            Self::Usage => self.to_string(),
            Self::Read(error) => format.read(error),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Settings {
    json: bool,
    graph: bool,
    errors: ErrorFormat,
}

fn file_command<T>(
    command: &str,
    name: &str,
    usage: T,
    file: impl FnOnce(PathBuf) -> T,
) -> Option<T> {
    let argument = command.strip_prefix(name)?;
    if argument.starts_with(|character: char| !character.is_whitespace()) {
        return None;
    }
    let path = argument.trim();
    Some(if path.is_empty() {
        usage
    } else {
        file(PathBuf::from(path))
    })
}

impl Load {
    #[must_use]
    pub(super) fn parse(command: &str) -> Option<Self> {
        file_command(command, LOAD, Self::Usage, Self::File)
    }

    pub(super) fn read(&self) -> Result<Loaded<'_>, LoadError<'_>> {
        match self {
            Self::Usage => Err(LoadError::Usage),
            Self::File(path) => Origin::File(path)
                .read()
                .map(|text| Loaded {
                    path,
                    text: text.into_owned(),
                })
                .map_err(LoadError::Read),
        }
    }
}

pub(super) fn repl_editor() -> Result<DefaultEditor, ReadlineError> {
    let mut editor = DefaultEditor::new()?;
    let _: Option<EventHandler> = editor.bind_sequence(
        KeyEvent(KeyCode::Tab, Modifiers::NONE),
        Cmd::Insert(1, INDENT.into()),
    );
    Ok(editor)
}

pub(super) fn repl(
    runtime: &mut Runtime,
    json: bool,
    graph: bool,
    opening: Vec<Arc<str>>,
) -> ExitCode {
    let mut editor = match repl_editor() {
        Ok(editor) => editor,
        Err(error) => {
            eprintln!("nucleoid: cannot start interactive editor: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut pending = Pending::default();
    let mut undo = UndoHistory::new(opening);
    let mut settings = Settings {
        json,
        graph,
        errors: ErrorFormat::Human,
    };

    println!("{REPL_TITLE}");
    println!("{REPL_TAGLINE}");
    println!("Type .help for available commands.");

    loop {
        let prompt = if pending.source.is_empty() {
            "> "
        } else {
            CONTINUATION_PROMPT
        };
        let line = match editor.readline_with_initial(prompt, (&pending.indentation, "")) {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => {
                pending = Pending::default();
                println!("^C");
                continue;
            }
            Err(ReadlineError::Eof) => {
                if !pending.source.trim().is_empty() {
                    run_interactive(runtime, &mut undo, &pending.source, settings);
                }
                return ExitCode::SUCCESS;
            }
            Err(error) => {
                eprintln!("nucleoid: interactive input failed: {error}");
                return ExitCode::FAILURE;
            }
        };

        let trimmed = line.trim();

        if pending.source.is_empty() && trimmed.starts_with('.') {
            record_history(&mut editor, trimmed);
            if repl_command(trimmed, runtime, &mut undo, &mut settings) {
                return ExitCode::SUCCESS;
            }
            continue;
        }

        if let Some(source) = pending.accept(&line) {
            record_history(&mut editor, source.trim_end());
            run_interactive(runtime, &mut undo, &source, settings);
        }
    }
}

fn record_history(editor: &mut DefaultEditor, entry: &str) {
    if let Err(error) = editor.add_history_entry(entry) {
        eprintln!("nucleoid: cannot record history: {error}");
    }
}

fn repl_command(
    command: &str,
    runtime: &mut Runtime,
    undo: &mut UndoHistory,
    settings: &mut Settings,
) -> bool {
    match command {
        ".exit" | ".quit" => return true,
        ".help" => print_repl_help(),
        CLEAR => {
            undo.clear(runtime);
            println!("State cleared.");
        }
        ".undo" => println!("{}", undo.undo(runtime)),
        ".redo" => println!("{}", undo.redo(runtime)),
        ".state" => println!("{}", listing::render(runtime, settings.json)),
        ".dot" => logic_graph::print_dot(runtime),
        _ if command.starts_with(".json") => {
            update_repl_setting(command, ".json", &mut settings.json);
        }
        _ if command.starts_with(".graph") => {
            update_repl_setting(command, ".graph", &mut settings.graph);
        }
        _ if command.starts_with(TRACE) => update_trace_setting(command, runtime),
        _ if command.starts_with(STEPS) => update_step_limit(command, runtime),
        _ if command.starts_with(NOW) => update_fixed_time(command, runtime),
        _ if command.starts_with(ERRORS) => update_error_format(command, &mut settings.errors),
        _ => {
            if let Some(load) = Load::parse(command) {
                load_file(runtime, undo, command, &load, *settings);
            } else if let Some(save) = Save::parse(command) {
                match undo.save(&save) {
                    Ok(saved) => println!("{saved}"),
                    Err(error) => eprintln!("{error}"),
                }
            } else {
                eprintln!("Unknown command '{command}'. Type .help for commands.");
            }
        }
    }
    false
}

fn load_file(
    runtime: &mut Runtime,
    undo: &mut UndoHistory,
    command: &str,
    load: &Load,
    settings: Settings,
) {
    match load.read() {
        Ok(loaded) => {
            let result = undo.load(runtime, command, &loaded.text);
            let report = Report::file(settings.errors, loaded.path);
            print_outcome(runtime, result, settings, report);
        }
        Err(error) => eprintln!("{}", error.report(settings.errors)),
    }
}

fn run_interactive(
    runtime: &mut Runtime,
    undo: &mut UndoHistory,
    source: &str,
    settings: Settings,
) {
    let result = undo.run(runtime, source);
    print_outcome(runtime, result, settings, Report::session(settings.errors));
}

fn print_outcome(
    runtime: &mut Runtime,
    result: Result<Value, InputError>,
    settings: Settings,
    report: Report<'_>,
) {
    match result {
        Ok(value) => match render(runtime, &value, settings.json || contains_object(&value)) {
            Ok(rendered) => println!("{rendered}"),
            Err(error) => eprintln!("{}", report.render(&error)),
        },
        Err(error) => eprintln!("{}", report.failure(runtime, &error)),
    }

    if settings.graph {
        logic_graph::print(runtime);
    }

    for failure in runtime.take_assertions() {
        eprintln!("{}", report.assertion(runtime, &failure));
    }
}

#[must_use]
pub(super) fn contains_object(value: &Value) -> bool {
    let mut pending = vec![value];
    while let Some(current) = pending.pop() {
        match current {
            Value::Object(_) => return true,
            Value::List(values) => pending.extend(values),
            Value::Undefined
            | Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Class(_)
            | Value::Date(_)
            | Value::Regex(_)
            | Value::Function(_) => {}
        }
    }
    false
}

fn update_repl_setting(command: &str, name: &str, setting: &mut bool) {
    let argument = command.strip_prefix(name).unwrap_or_default().trim();

    match setting_value(argument, *setting) {
        Some(value) => {
            *setting = value;
            println!(
                "{} {}.",
                name.trim_start_matches('.'),
                if *setting { "on" } else { "off" }
            );
        }
        None => eprintln!("Usage: {name} [on|off]"),
    }
}

fn update_trace_setting(command: &str, runtime: &mut Runtime) {
    let mut traces = runtime.error_traces();
    update_repl_setting(command, TRACE, &mut traces);
    runtime.set_error_traces(traces);
}

fn update_step_limit(command: &str, runtime: &mut Runtime) {
    match Steps::parse(command) {
        Ok(steps) => println!("{}", steps.apply(runtime)),
        Err(error) => eprintln!("{error}"),
    }
}

fn update_fixed_time(command: &str, runtime: &mut Runtime) {
    match Now::parse(command) {
        Ok(now) => println!("{}", now.apply(runtime)),
        Err(error) => eprintln!("{error}"),
    }
}

fn update_error_format(command: &str, format: &mut ErrorFormat) {
    match Errors::parse(command) {
        Ok(errors) => println!("{}", errors.apply(format)),
        Err(error) => eprintln!("{error}"),
    }
}

pub(super) fn setting_value(argument: &str, current: bool) -> Option<bool> {
    match argument {
        "" => Some(!current),
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

fn print_repl_help() {
    println!(
        "\
.help            Show this help
.json [on|off]   Toggle JSON result output
.graph [on|off]  Toggle logic graph output
.trace [on|off]  Toggle error traces
.steps [N|off]   Set or show the step limit of each input
.now [TIME|off]  Set or show the fixed current time
.errors [FORMAT] Set or show the error format, human or json
.state           List the variables and instances in runtime state
.dot             Print the logic graph as a Graphviz DOT digraph
.save FILE       Save the inputs that changed runtime state to a file
.load FILE       Run a file in the session as one input
.clear           Clear runtime state and graph
.undo            Undo the last input that changed runtime state
.redo            Redo the last input that .undo took back
.exit, .quit     Exit the interactive CLI

Objects and lists containing objects show their contents as JSON by default.
Use Up/Down for history and Ctrl-C to cancel the current input.
Body indentation is filled in automatically. Tab inserts four spaces.
Use Backspace to dedent.
Enter a blank line to run a multiline indented block."
    );
}

#[cfg(test)]
mod tests;

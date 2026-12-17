use std::borrow::Cow;
use std::collections::VecDeque;
use std::mem;
use std::path::PathBuf;
use std::process::ExitCode;

use nucleoid::graph::Graph;
use nucleoid::state::State;
use nucleoid::transaction::Transaction;
use nucleoid::{Runtime, Value};
use rustyline::error::ReadlineError;
use rustyline::{Cmd, DefaultEditor, EventHandler, KeyCode, KeyEvent, Modifiers};

use super::continuation::Pending;
use super::{INDENT, Origin, REPL_TAGLINE, REPL_TITLE, ReadError, print_graph, render};

pub(super) const CONTINUATION_PROMPT: &str = "..";

const MAX_UNDO_STEPS: usize = 50;

const MAX_UNDO_CHANGES: usize = 20_000;

const CLEAR: &str = ".clear";

const NOTHING_TO_UNDO: &str = "Nothing to undo.";

const LOAD: &str = ".load";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Load {
    Usage,
    File(PathBuf),
}

#[derive(Debug, thiserror::Error)]
pub(super) enum LoadError<'input> {
    #[error("Usage: .load FILE")]
    Usage,
    #[error(transparent)]
    Read(ReadError<'input>),
}

impl Load {
    #[must_use]
    pub(super) fn parse(command: &str) -> Option<Self> {
        let argument = command.strip_prefix(LOAD)?;
        if argument.starts_with(|character: char| !character.is_whitespace()) {
            return None;
        }
        let path = argument.trim();
        Some(if path.is_empty() {
            Self::Usage
        } else {
            Self::File(PathBuf::from(path))
        })
    }

    pub(super) fn read(&self) -> Result<String, LoadError<'_>> {
        match self {
            Self::Usage => Err(LoadError::Usage),
            Self::File(path) => Origin::File(path)
                .read()
                .map(Cow::into_owned)
                .map_err(LoadError::Read),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct UndoHistory {
    steps: VecDeque<UndoStep>,
    changes: usize,
}

#[derive(Debug)]
struct UndoStep {
    input: String,
    changes: usize,
    restore: Restore,
}

#[derive(Debug)]
enum Restore {
    Rollback(Transaction),
    World(Box<World>),
}

#[derive(Debug)]
struct World {
    state: State,
    graph: Graph,
}

impl UndoHistory {
    pub(super) fn run(&mut self, runtime: &mut Runtime, source: &str) -> nucleoid::Result<Value> {
        self.run_step(runtime, source, || summary(source))
    }

    pub(super) fn load(
        &mut self,
        runtime: &mut Runtime,
        command: &str,
        source: &str,
    ) -> nucleoid::Result<Value> {
        self.run_step(runtime, source, || command.to_owned())
    }

    fn run_step(
        &mut self,
        runtime: &mut Runtime,
        source: &str,
        input: impl FnOnce() -> String,
    ) -> nucleoid::Result<Value> {
        let (value, transaction) = runtime.run_undoable(source)?;
        if !transaction.is_empty() {
            self.record(UndoStep {
                input: input(),
                changes: transaction.len(),
                restore: Restore::Rollback(transaction),
            });
        }
        Ok(value)
    }

    pub(super) fn clear(&mut self, runtime: &mut Runtime) {
        let graph = runtime.graph.clone();
        let state = mem::take(&mut runtime.state);
        runtime.clear();
        self.record(UndoStep {
            input: CLEAR.to_owned(),
            changes: graph.len(),
            restore: Restore::World(Box::new(World { state, graph })),
        });
    }

    pub(super) fn undo(&mut self, runtime: &mut Runtime) -> String {
        let Some(step) = self.steps.pop_back() else {
            return NOTHING_TO_UNDO.to_owned();
        };
        self.changes = self.changes.saturating_sub(step.changes);
        match step.restore {
            Restore::Rollback(mut transaction) => {
                transaction.rollback(&mut runtime.state, &mut runtime.graph);
            }
            Restore::World(world) => {
                runtime.state = world.state;
                runtime.graph = world.graph;
            }
        }
        format!("Undid '{}'.", step.input)
    }

    fn record(&mut self, step: UndoStep) {
        self.changes = self.changes.saturating_add(step.changes);
        self.steps.push_back(step);
        while self.steps.len() > 1
            && (self.steps.len() > MAX_UNDO_STEPS || self.changes > MAX_UNDO_CHANGES)
        {
            let Some(oldest) = self.steps.pop_front() else {
                break;
            };
            self.changes = self.changes.saturating_sub(oldest.changes);
        }
        debug_assert!(self.steps.len() <= MAX_UNDO_STEPS);
        debug_assert_eq!(
            self.changes,
            self.steps.iter().map(|kept| kept.changes).sum::<usize>()
        );
    }
}

fn summary(input: &str) -> String {
    let mut lines = input.lines().map(str::trim).filter(|line| !line.is_empty());
    let first = lines.next().unwrap_or_default();
    if lines.next().is_some() {
        format!("{first} ...")
    } else {
        first.to_owned()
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

pub(super) fn repl(runtime: &mut Runtime, mut json: bool, mut graph: bool) -> ExitCode {
    let mut editor = match repl_editor() {
        Ok(editor) => editor,
        Err(error) => {
            eprintln!("nucleoid: cannot start interactive editor: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut pending = Pending::default();
    let mut undo = UndoHistory::default();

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
                    run_interactive(runtime, &mut undo, &pending.source, json, graph);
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
            if repl_command(trimmed, runtime, &mut undo, &mut json, &mut graph) {
                return ExitCode::SUCCESS;
            }
            continue;
        }

        if let Some(source) = pending.accept(&line) {
            record_history(&mut editor, source.trim_end());
            run_interactive(runtime, &mut undo, &source, json, graph);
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
    json: &mut bool,
    graph: &mut bool,
) -> bool {
    match command {
        ".exit" | ".quit" => return true,
        ".help" => print_repl_help(),
        CLEAR => {
            undo.clear(runtime);
            println!("State cleared.");
        }
        ".undo" => println!("{}", undo.undo(runtime)),
        _ if command.starts_with(".json") => update_repl_setting(command, ".json", json),
        _ if command.starts_with(".graph") => update_repl_setting(command, ".graph", graph),
        _ => match Load::parse(command) {
            Some(load) => load_file(runtime, undo, command, &load, *json, *graph),
            None => eprintln!("Unknown command '{command}'. Type .help for commands."),
        },
    }
    false
}

fn load_file(
    runtime: &mut Runtime,
    undo: &mut UndoHistory,
    command: &str,
    load: &Load,
    json: bool,
    graph: bool,
) {
    match load.read() {
        Ok(source) => {
            let result = undo.load(runtime, command, &source);
            print_outcome(runtime, result, json, graph);
        }
        Err(error) => eprintln!("{error}"),
    }
}

fn run_interactive(
    runtime: &mut Runtime,
    undo: &mut UndoHistory,
    source: &str,
    json: bool,
    graph: bool,
) {
    let result = undo.run(runtime, source);
    print_outcome(runtime, result, json, graph);
}

fn print_outcome(runtime: &mut Runtime, result: nucleoid::Result<Value>, json: bool, graph: bool) {
    match result {
        Ok(value) => match render(runtime, &value, json || contains_object(&value)) {
            Ok(rendered) => println!("{rendered}"),
            Err(error) => eprintln!("{error}"),
        },
        Err(error) => eprintln!("{error}"),
    }

    if graph {
        print_graph(runtime);
    }

    for failure in runtime.take_assertions() {
        eprintln!(
            "assertion failed: expected {}, got {}",
            failure.expected, failure.actual
        );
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
.load FILE       Run a file in the session as one input
.clear           Clear runtime state and graph
.undo            Undo the last input that changed runtime state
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

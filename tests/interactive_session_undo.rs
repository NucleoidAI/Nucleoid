use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

use nucleoid::{Runtime, Value};

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const NOTHING: &str = "Nothing to undo.";
const MARKER: &str = "\"--- queries ---\"";
const MODEL: &str =
    "class Room\n$Room.area = $Room.width * $Room.depth\nr = Room(width=2, depth=3)\nr.area";
const INPUTS: &[&str] = &[
    "class Room",
    "$Room.area = $Room.width * $Room.depth",
    "r = Room(width=2, depth=3)",
    "r.width = 5",
    "total = r.area + 1",
    "delete total",
    "s = Room(width=1, depth=4)",
    "$Room.wide = $Room.width > 2",
    "if r.area > 10:\n    big = r.area\n    small = s.area\n",
];
const QUERIES: &str =
    "r.area\ns.area\ntotal\nbig\nsmall\nRoom.length\nr.wide\nRoom.map(room -> room.area)\nRoom\n";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-interactive-session-undo-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("model.nuc"), MODEL).unwrap();
        Self { root }
    }

    fn run(&self, arguments: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .current_dir(&self.root)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = input.as_bytes().to_vec();
        let writer = thread::spawn(move || {
            if let Err(error) = stdin.write_all(&input) {
                assert_eq!(error.kind(), ErrorKind::BrokenPipe, "{error}");
            }
        });
        let output = child.wait_with_output().unwrap();
        writer.join().unwrap();
        assert!(output.status.success(), "{output:?}");
        output
    }

    #[track_caller]
    fn session(&self, arguments: &[&str], input: &str) -> (String, String) {
        let output = self.run(arguments, input);
        let stdout = text(&output.stdout);
        let session = stdout
            .strip_prefix(BANNER)
            .unwrap_or_else(|| panic!("{stdout}"));
        (session.to_owned(), text(&output.stderr).to_owned())
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

fn after_marker(stdout: &str) -> &str {
    let (_, marked) = stdout
        .split_once(MARKER.trim_matches('"'))
        .unwrap_or_else(|| panic!("{stdout}"));
    let (_, queries) = marked
        .split_once('\n')
        .unwrap_or_else(|| panic!("{stdout}"));
    queries
}

fn graphs(stdout: &str) -> Vec<String> {
    let mut graphs: Vec<String> = Vec::new();
    for line in stdout.lines() {
        if line.starts_with("logic graph") {
            graphs.push(format!("{line}\n"));
        } else if let (Some(graph), true) = (graphs.last_mut(), line.starts_with("  ")) {
            graph.push_str(line);
            graph.push('\n');
        }
    }
    graphs
}

fn entered(inputs: &[&str]) -> String {
    inputs.iter().map(|input| format!("{input}\n")).collect()
}

#[test]
fn undoing_inputs_matches_a_session_that_never_entered_them() {
    let workspace = Workspace::new("replay");
    for options in [&[][..], &["--json"][..], &["--graph"][..]] {
        for undone in 0..=INPUTS.len() {
            let kept = INPUTS.len() - undone;
            let undo = format!(
                "{}{}{MARKER}\n{QUERIES}",
                entered(INPUTS),
                ".undo\n".repeat(undone)
            );
            let replay = format!("{}{MARKER}\n{QUERIES}", entered(&INPUTS[..kept]));
            let (undo_stdout, undo_stderr) = workspace.session(options, &undo);
            let (replay_stdout, replay_stderr) = workspace.session(options, &replay);
            let context = format!("{options:?} undone {undone}");
            assert_eq!(
                after_marker(&undo_stdout),
                after_marker(&replay_stdout),
                "{context}"
            );
            assert_eq!(undo_stderr, replay_stderr, "{context}");
            let messages: Vec<&str> = undo_stdout
                .lines()
                .filter(|line| line.starts_with("Undid '"))
                .collect();
            let expected: Vec<String> = INPUTS[kept..]
                .iter()
                .rev()
                .map(|input| match input.split_once('\n') {
                    Some((first, _)) => format!("Undid '{first} ...'."),
                    None => format!("Undid '{input}'."),
                })
                .collect();
            assert_eq!(messages, expected, "{context}");
        }
    }
}

#[test]
fn undo_steps_back_one_input_at_a_time_to_the_start_of_the_session() {
    let workspace = Workspace::new("steps");
    let (stdout, stderr) = workspace.session(
        &[],
        "a = 1\nb = a + 1\n.undo\nb\na\n.undo\na\n.undo\n.undo\n",
    );
    assert_eq!(
        stdout,
        format!("1\n2\nUndid 'b = a + 1'.\n1\nUndid 'a = 1'.\n{NOTHING}\n{NOTHING}\n")
    );
    assert_eq!(
        stderr,
        "ReferenceError: b is not defined (line 1, column 1)\nReferenceError: a is not defined (line 1, column 1)\n"
    );
}

#[test]
fn inputs_that_fail_or_change_nothing_are_not_steps() {
    let workspace = Workspace::new("no-steps");
    let (stdout, stderr) = workspace.session(
        &[],
        "a = 1\na + 1\nassert(a, 1)\nmissing\nx = [1,, 2]\nb = missing\n\"text\"\n.json\n.graph\n.graph\n.help\n.undo now\n.undo\na\n",
    );
    let undone: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("Undid") || *line == NOTHING)
        .collect();
    assert_eq!(undone, ["Undid 'a = 1'."]);
    assert!(stderr.ends_with("ReferenceError: a is not defined (line 1, column 1)\n"));
    assert_eq!(stderr.matches("ReferenceError").count(), 3, "{stderr}");
}

#[test]
fn an_input_with_a_failing_assertion_is_one_step_and_reports_the_failure_once() {
    let workspace = Workspace::new("assertions");
    let (stdout, stderr) = workspace.session(&[], "b = 2; assert(b, 3)\n.undo\nb\nb = 3\n");
    assert_eq!(stdout, "2\nUndid 'b = 2; assert(b, 3)'.\n3\n");
    assert_eq!(
        stderr,
        "assertion failed: expected 3, got 2\nReferenceError: b is not defined (line 1, column 1)\n"
    );
}

#[test]
fn clear_is_a_step_that_undo_reverses() {
    let workspace = Workspace::new("clear");
    let (stdout, stderr) = workspace.session(
        &[],
        "class Room\n$Room.area = $Room.width * $Room.depth\nr = Room(width=2, depth=3)\n.clear\nr.area\n.undo\nr.area\nr.width = 4\nr.area\n.undo\n.undo\nr\n",
    );
    assert_eq!(
        stdout,
        "null\nnull\n{\"area\":6.0,\"depth\":3.0,\"id\":\"r\",\"width\":2.0}\nState cleared.\nUndid '.clear'.\n6\n4\n12\nUndid 'r.width = 4'.\nUndid 'r = Room(width=2, depth=3)'.\n"
    );
    assert_eq!(
        stderr,
        "ReferenceError: r is not defined (line 1, column 1)\nReferenceError: r is not defined (line 1, column 1)\n"
    );
}

#[test]
fn a_multiline_input_is_one_step() {
    let workspace = Workspace::new("multiline");
    let (stdout, stderr) = workspace.session(
        &[],
        "a = 1\nif a > 0:\n    c = 3\n    d = 4\n\n.undo\nc\nd\na\n",
    );
    assert_eq!(stdout, "1\n4\nUndid 'if a > 0: ...'.\n1\n");
    assert_eq!(
        stderr,
        "ReferenceError: c is not defined (line 1, column 1)\nReferenceError: d is not defined (line 1, column 1)\n"
    );
}

#[test]
fn undo_restores_a_deleted_declaration_with_its_dependencies() {
    let workspace = Workspace::new("delete");
    let (stdout, stderr) =
        workspace.session(&[], "a = 1\nb = a + 1\ndelete b\n.undo\nb\na = 5\nb\n");
    assert_eq!(stdout, "1\n2\ntrue\nUndid 'delete b'.\n2\n5\n6\n");
    assert_eq!(stderr, "");
}

#[test]
fn undo_restores_the_dependencies_a_redefinition_replaced() {
    let workspace = Workspace::new("redefinition");
    let (stdout, stderr) = workspace.session(
        &[],
        "a = 1\nb = a + 1\nc = a + 2\nb = 5\n.undo\nb\na = 2\nb\nc\n",
    );
    assert_eq!(stdout, "1\n2\n3\n5\nUndid 'b = 5'.\n2\n2\n3\n4\n");
    assert_eq!(stderr, "");
}

#[test]
fn undo_restores_the_logic_graph_of_the_remaining_inputs() {
    let workspace = Workspace::new("graph");
    let (stdout, stderr) = workspace.session(
        &["--graph"],
        "a = 1\nb = a + 1\nc = a + 2\nb = c * 2\n.undo\n.undo\na\n",
    );
    let graphs = graphs(&stdout);
    assert_eq!(graphs.len(), 5, "{stdout}");
    assert_eq!(graphs[4], graphs[1]);
    assert_ne!(graphs[3], graphs[1]);
    assert_eq!(stderr, "");
}

#[test]
fn the_program_run_before_the_session_is_where_undo_stops() {
    let workspace = Workspace::new("run-first");
    let output = workspace.run(
        &["-i", "model.nuc"],
        ".undo\nr.width = 5\nr.area\n.undo\nr.area\n.undo\nr.area\n",
    );
    assert_eq!(
        text(&output.stdout),
        format!("6\n{BANNER}{NOTHING}\n5\n15\nUndid 'r.width = 5'.\n6\n{NOTHING}\n6\n")
    );
    assert_eq!(text(&output.stderr), "");

    let input = ".undo\n6 * 7\n.undo\n";
    let interactive = workspace.run(&["-i", "model.nuc"], input);
    let run = workspace.run(&["model.nuc"], input);
    let session = workspace.run(&[], input);
    assert_eq!(interactive.stdout, [run.stdout, session.stdout].concat());
    assert_eq!(interactive.stderr, [run.stderr, session.stderr].concat());
}

#[test]
fn undo_keeps_settings_and_prints_neither_json_nor_a_graph() {
    let workspace = Workspace::new("settings");
    let (stdout, stderr) = workspace.session(
        &[],
        ".json on\na = \"x\"\n.graph on\nb = 1\n.undo\n.undo\n\"text\"\n",
    );
    assert_eq!(
        stdout,
        "json on.\n\"x\"\ngraph on.\n1.0\n\nlogic graph (2 nodes)\n  a [variable]\n  b [variable]\nUndid 'b = 1'.\nUndid 'a = \"x\"'.\n\"text\"\n\nlogic graph (0 nodes)\n"
    );
    assert_eq!(stderr, "");
}

#[test]
fn undo_takes_no_argument() {
    let workspace = Workspace::new("arguments");
    let (stdout, stderr) = workspace.session(
        &[],
        "a = 1\n.undo now\n.undo 1\n.undox\n.Undo\n  .undo  \na\n",
    );
    assert_eq!(stdout, "1\nUndid 'a = 1'.\n");
    assert_eq!(
        stderr,
        "Unknown command '.undo now'. Type .help for commands.\nUnknown command '.undo 1'. Type .help for commands.\nUnknown command '.undox'. Type .help for commands.\nUnknown command '.Undo'. Type .help for commands.\nReferenceError: a is not defined (line 1, column 1)\n"
    );
}

#[test]
fn undo_restores_values_read_from_a_fixed_clock_without_reading_it() {
    let workspace = Workspace::new("clock");
    let (stdout, stderr) = workspace.session(
        &["--now", "1700000000000"],
        "stamp = Date.now()\n.undo\nstamp\nDate.now()\nstamp = Date.now()\n",
    );
    assert_eq!(
        stdout,
        "1700000000000\nUndid 'stamp = Date.now()'.\n1700000000000\n1700000000000\n"
    );
    assert_eq!(
        stderr,
        "ReferenceError: stamp is not defined (line 1, column 1)\n"
    );
}

#[test]
fn help_lists_undo_once() {
    let workspace = Workspace::new("help");
    let (stdout, stderr) = workspace.session(&[], ".help\n");
    let lines: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with(".undo"))
        .collect();
    assert_eq!(
        lines,
        [".undo            Undo the last input that changed runtime state"]
    );
    assert_eq!(stderr, "");
}

#[test]
fn the_history_keeps_only_the_most_recent_steps() {
    let workspace = Workspace::new("bound");
    let count = 300;
    let assignments: String = (1..=count)
        .map(|index| format!("v{index} = {index}\n"))
        .collect();
    let undos = ".undo\n".repeat(count);
    let queries: String = (1..=count).map(|index| format!("v{index}\n")).collect();
    let (stdout, stderr) =
        workspace.session(&[], &format!("{assignments}{undos}{MARKER}\n{queries}"));
    let undone: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("Undid '"))
        .collect();
    assert!(
        !undone.is_empty() && undone.len() < count,
        "{}",
        undone.len()
    );
    let kept = count - undone.len();
    let expected: Vec<String> = (kept + 1..=count)
        .rev()
        .map(|index| format!("Undid 'v{index} = {index}'."))
        .collect();
    assert_eq!(undone, expected);
    assert_eq!(
        stdout.lines().filter(|line| *line == NOTHING).count(),
        count - undone.len()
    );
    let values: String = (1..=kept).map(|index| format!("{index}\n")).collect();
    assert_eq!(after_marker(&stdout), values);
    let errors: String = (kept + 1..=count)
        .map(|index| format!("ReferenceError: v{index} is not defined (line 1, column 1)\n"))
        .collect();
    assert_eq!(stderr, errors);
}

fn world(runtime: &Runtime) -> String {
    format!(
        "{:?}\n{:?}",
        runtime.state,
        runtime.graph.nodes().collect::<Vec<_>>()
    )
}

#[test]
fn an_undoable_run_changes_the_runtime_as_a_plain_run_does() {
    let mut plain = Runtime::new();
    let mut undoable = Runtime::new();
    for input in INPUTS
        .iter()
        .chain(&["r.area", "Room.map(room -> room.area)", "missing"])
    {
        let expected = plain.run(input);
        let actual = undoable.run_undoable(input);
        match (expected, actual) {
            (Ok(expected), Ok((actual, _))) => assert_eq!(actual, expected, "{input}"),
            (Err(expected), Err(actual)) => {
                assert_eq!(actual.to_string(), expected.to_string(), "{input}");
            }
            (expected, actual) => panic!("{input}: {expected:?} {actual:?}"),
        }
        assert_eq!(world(&undoable), world(&plain), "{input}");
    }
}

#[test]
fn rolling_back_undoable_runs_in_reverse_restores_each_earlier_runtime() {
    let mut runtime = Runtime::new();
    let mut steps = Vec::new();
    for input in ["a = 1", "b = a + 1", "a + b", "a = 5", "c = [a, b]"] {
        let before = world(&runtime);
        let (_, transaction) = runtime.run_undoable(input).unwrap();
        assert_eq!(transaction.is_empty(), world(&runtime) == before, "{input}");
        steps.push((before, transaction));
    }
    assert_eq!(runtime.run("c").unwrap().to_string(), "5,6");
    for (before, mut transaction) in steps.into_iter().rev() {
        transaction.rollback(&mut runtime.state, &mut runtime.graph);
        assert_eq!(world(&runtime), before);
    }
    assert!(runtime.run("a").is_err());
}

#[test]
fn a_failed_undoable_run_leaves_the_runtime_unchanged() {
    let mut runtime = Runtime::new();
    runtime.run("a = 1\nb = a + 1").unwrap();
    let before = world(&runtime);
    let error = runtime.run_undoable("a = 2\nmissing").unwrap_err();
    assert_eq!(
        error.to_string(),
        "ReferenceError: missing is not defined (line 2, column 1)"
    );
    assert_eq!(world(&runtime), before);
    assert_eq!(runtime.run("b").unwrap(), Value::number(2));
}

#[test]
fn an_undoable_run_counts_the_changes_it_recorded() {
    let mut runtime = Runtime::new();
    let (_, one) = runtime.run_undoable("x = 1").unwrap();
    let (_, three) = runtime.run_undoable("p = 1\nq = 2\nr = 3").unwrap();
    let (_, query) = runtime.run_undoable("x + p + q + r").unwrap();
    assert!(!one.is_empty());
    assert!(three.len() > one.len());
    assert_eq!(query.len(), 0);
    assert!(query.is_empty());
}

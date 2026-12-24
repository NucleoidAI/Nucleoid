use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, SystemTime};

use nucleoid::transaction::Transaction;
use nucleoid::{Runtime, Value};

const STEPS: u64 = 2_000;
const CHAIN: usize = 3;
const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const NOTHING_TO_UNDO: &str = "Nothing to undo.";
const NOTHING_TO_REDO: &str = "Nothing to redo.";
const HELP_LINE: &str = ".redo            Redo the last input that .undo took back";
const MODEL: &str =
    "class Room\n$Room.area = $Room.width * $Room.depth\nr = Room(width=2, depth=3)\nr.area";
const INPUTS: &[&str] = &[
    "class Room",
    "$Room.area = $Room.width * $Room.depth",
    "r = Room(width=2, depth=3)",
    "x = 1; y = 2; delete x; x = 3",
    "count = Room.length",
    "r.width = 5",
    "total = r.area + 1",
    "s = Room(width=1, depth=4)",
    "delete total",
    "$Room.wide = $Room.width > 2",
    "enum Level: LOW = 1, HIGH = 10",
    "if r.area > 10:\n    big = r.area\n    small = s.area\n",
    "r.depth = 4",
];
const QUERIES: &str = "r.area\ns.area\ntotal\nbig\nsmall\ncount\nr.wide\nRoom.map(room -> room.area)\nx\ny\nLevel.HIGH\nr.width@first\nRoom\n.state\n.dot\n";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-interactive-session-redo-{label}-{}",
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

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.root.join(name)).unwrap()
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

fn entered(inputs: &[&str]) -> String {
    inputs.iter().map(|input| format!("{input}\n")).collect()
}

fn name(input: &str) -> String {
    let mut lines = input.lines().map(str::trim).filter(|line| !line.is_empty());
    let first = lines.next().unwrap();
    match lines.next() {
        Some(_) => format!("{first} ..."),
        None => first.to_owned(),
    }
}

fn marked(label: &str) -> String {
    format!(
        "\"--- {label} ---\"\nmark_{}\n{QUERIES}",
        label.replace(' ', "_")
    )
}

fn replies(stdout: &str) -> (Vec<&str>, String) {
    let mut replies = Vec::new();
    let mut shown = String::new();
    for line in stdout.lines() {
        if line.starts_with("Undid '") || line.starts_with("Redid '") {
            replies.push(line);
        } else {
            shown.push_str(line);
            shown.push('\n');
        }
    }
    (replies, shown)
}

fn sections(text: &str, label: impl Fn(&str) -> Option<String>) -> BTreeMap<String, String> {
    let mut sections = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        if let Some(label) = label(line) {
            sections.insert(label.clone(), String::new());
            current = Some(label);
        } else if let Some(section) = current.as_ref().and_then(|key| sections.get_mut(key)) {
            section.push_str(line);
            section.push('\n');
        }
    }
    sections
}

fn stdout_label(line: &str) -> Option<String> {
    let label = line.trim_matches('"').strip_prefix("--- ")?;
    Some(label.strip_suffix(" ---")?.replace(' ', "_"))
}

fn stderr_label(line: &str) -> Option<String> {
    let label = line.strip_prefix("ReferenceError: mark_")?;
    Some(label.split_once(" is not defined")?.0.to_owned())
}

#[test]
fn redoing_undone_inputs_shows_what_the_session_showed_before_the_undos() {
    let workspace = Workspace::new("twins");
    let mut session = entered(INPUTS);
    let mut twin = entered(INPUTS);
    let mut expected = Vec::new();
    for undone in 0..=INPUTS.len() {
        let undos = ".undo\n".repeat(undone);
        let redos = ".redo\n".repeat(undone);
        session.push_str(&format!(
            "{undos}{}{redos}{}{undos}{}{redos}",
            marked(&format!("undone {undone}")),
            marked(&format!("redone {undone}")),
            marked(&format!("undone again {undone}"))
        ));
        twin.push_str(&marked(&format!("redone {undone}")));
        let taken = &INPUTS[INPUTS.len() - undone..];
        for _ in 0..2 {
            expected.extend(
                taken
                    .iter()
                    .rev()
                    .map(|input| format!("Undid '{}'.", name(input))),
            );
            expected.extend(
                taken
                    .iter()
                    .map(|input| format!("Redid '{}'.", name(input))),
            );
        }
    }
    for options in [&[][..], &["--json"][..], &["--graph"][..]] {
        let (stdout, stderr) = workspace.session(options, &session);
        let (twin_stdout, twin_stderr) = workspace.session(options, &twin);
        let (replies, shown) = replies(&stdout);
        assert_eq!(replies, expected, "{options:?}");
        let shown = sections(&shown, stdout_label);
        let twin_shown = sections(&twin_stdout, stdout_label);
        let errors = sections(&stderr, stderr_label);
        let twin_errors = sections(&twin_stderr, stderr_label);
        assert_eq!(shown.len(), 3 * (INPUTS.len() + 1), "{options:?}");
        for undone in 0..=INPUTS.len() {
            let context = format!("{options:?} {undone}");
            for (session, twin) in [(&shown, &twin_shown), (&errors, &twin_errors)] {
                let redone = format!("redone_{undone}");
                assert_eq!(session.get(&redone), twin.get(&redone), "{context}");
                assert_eq!(
                    session.get(&format!("undone_again_{undone}")),
                    session.get(&format!("undone_{undone}")),
                    "{context}"
                );
            }
        }
        assert!(!stdout.contains(NOTHING_TO_UNDO) && !stdout.contains(NOTHING_TO_REDO));
    }
}

#[test]
fn redoing_every_input_saves_the_program_saved_before_the_undos() {
    let workspace = Workspace::new("save");
    let inputs = [
        "a = 1",
        "b = a + 1",
        ".clear",
        "class Room",
        "r = Room(width=2)",
        "r.width = 3",
    ];
    for options in [&[][..], &["-i", "model.nuc"][..]] {
        let all = inputs.len() + 1;
        workspace.run(
            options,
            &format!(
                "{}.save before.nuc\n{}{}.save after.nuc\n",
                entered(&inputs),
                ".undo\n".repeat(all),
                ".redo\n".repeat(all)
            ),
        );
        assert_eq!(
            workspace.read("after.nuc"),
            workspace.read("before.nuc"),
            "{options:?}"
        );
    }
    assert!(workspace.read("after.nuc").starts_with("class Room\n"));
}

#[test]
fn redo_brings_back_undone_inputs_in_order_until_a_new_input_forgets_them() {
    let workspace = Workspace::new("order");
    let (stdout, stderr) = workspace.session(
        &[],
        ".redo\na = 1\nb = a + 1\n.undo\n.undo\n.redo\n.redo\n.redo\nb\n.undo\nc = 3\n.redo\nb\n",
    );
    assert_eq!(
        stdout,
        format!(
            "{NOTHING_TO_REDO}\n1\n2\nUndid 'b = a + 1'.\nUndid 'a = 1'.\nRedid 'a = 1'.\nRedid 'b = a + 1'.\n{NOTHING_TO_REDO}\n2\nUndid 'b = a + 1'.\n3\n{NOTHING_TO_REDO}\n"
        )
    );
    assert_eq!(
        stderr,
        "ReferenceError: b is not defined (line 1, column 1)\n"
    );
}

#[test]
fn inputs_that_change_nothing_keep_what_can_be_redone() {
    let workspace = Workspace::new("no-steps");
    std::fs::write(workspace.root.join("query.nuc"), "a + 1").unwrap();
    let (stdout, stderr) = workspace.session(
        &[],
        "a = 1\nb = a + 1\n.undo\na + 1\nmissing\nz = 1; missing\nassert(a, 1)\n.json\n.json\n.graph\n.graph\n.state\n.dot\n.help\n.save s.nuc\n.load query.nuc\n.load missing.nuc\nif true:\n    x = 2\n.redo\n\n  .redo  \nb\n.save t.nuc\n",
    );
    let redone: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("Redid"))
        .collect();
    assert_eq!(redone, ["Redid 'b = a + 1'."]);
    assert!(
        stdout.ends_with("Redid 'b = a + 1'.\n2\nSaved 2 inputs to t.nuc.\n"),
        "{stdout}"
    );
    assert_eq!(workspace.read("s.nuc"), "a = 1\n");
    assert_eq!(workspace.read("t.nuc"), "a = 1\nb = a + 1\n");
    assert!(
        stderr
            .lines()
            .any(|line| line.starts_with("nucleoid: cannot read missing.nuc")),
        "{stderr}"
    );
}

#[test]
fn redo_brings_back_a_clear_and_undo_takes_it_back_again() {
    let workspace = Workspace::new("clear");
    let (stdout, stderr) = workspace.session(&[], "x = 1\n.clear\n.undo\n.redo\nx\n.undo\nx\n");
    assert_eq!(
        stdout,
        "1\nState cleared.\nUndid '.clear'.\nRedid '.clear'.\nUndid '.clear'.\n1\n"
    );
    assert_eq!(
        stderr,
        "ReferenceError: x is not defined (line 1, column 1)\n"
    );
}

#[test]
fn redoing_a_loaded_file_does_not_read_it_again() {
    let workspace = Workspace::new("load");
    std::fs::write(workspace.root.join("steps.nuc"), "a = 1\nb = a + 1\nb").unwrap();
    let (stdout, stderr) = workspace.session(
        &[],
        ".load steps.nuc\n.undo\n.save steps.nuc\n.redo\nb\n.save out.nuc\n",
    );
    assert_eq!(
        stdout,
        "2\nUndid '.load steps.nuc'.\nSaved 0 inputs to steps.nuc.\nRedid '.load steps.nuc'.\n2\nSaved 1 input to out.nuc.\n"
    );
    assert_eq!(stderr, "");
    assert_eq!(workspace.read("steps.nuc"), "");
    assert_eq!(workspace.read("out.nuc"), "a = 1\nb = a + 1\nb\n");
}

#[test]
fn redo_restores_values_and_object_names_without_running_the_input_again() {
    let workspace = Workspace::new("restore");
    let (stdout, stderr) = workspace.session(
        &[],
        "t = Date.now()\nclass Room\nRoom(width=1)\n.undo\n.undo\n.undo\n.redo\n.redo\n.redo\nt\nRoom(width=2)\nRoom.map(room -> room.id)\n",
    );
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 12, "{stdout}");
    assert_eq!(lines[9], lines[0]);
    assert_eq!(
        lines[1..9],
        [
            "null",
            "{\"id\":\"obj:0\",\"width\":1.0}",
            "Undid 'Room(width=1)'.",
            "Undid 'class Room'.",
            "Undid 't = Date.now()'.",
            "Redid 't = Date.now()'.",
            "Redid 'class Room'.",
            "Redid 'Room(width=1)'.",
        ]
    );
    assert_eq!(
        lines[10..],
        ["{\"id\":\"obj:1\",\"width\":2.0}", "obj:0,obj:1"]
    );
    assert_eq!(stderr, "");
}

#[test]
fn redo_keeps_settings_and_prints_neither_json_nor_a_graph() {
    let workspace = Workspace::new("settings");
    let (stdout, stderr) = workspace.session(
        &[],
        ".json on\na = \"x\"\n.graph on\nb = 1\n.undo\n.undo\n.redo\n.redo\n\"text\"\n",
    );
    assert_eq!(
        stdout,
        "json on.\n\"x\"\ngraph on.\n1.0\n\nlogic graph (2 nodes)\n  a [variable]\n  b [variable]\nUndid 'b = 1'.\nUndid 'a = \"x\"'.\nRedid 'a = \"x\"'.\nRedid 'b = 1'.\n\"text\"\n\nlogic graph (2 nodes)\n  a [variable]\n  b [variable]\n"
    );
    assert_eq!(stderr, "");
}

#[test]
fn the_program_run_before_the_session_is_not_redone() {
    let workspace = Workspace::new("run-first");
    let output = workspace.run(
        &["-i", "model.nuc"],
        ".redo\n.undo\nr.width = 5\n.undo\n.redo\nr.area\n",
    );
    assert_eq!(
        text(&output.stdout),
        format!(
            "6\n{BANNER}{NOTHING_TO_REDO}\n{NOTHING_TO_UNDO}\n5\nUndid 'r.width = 5'.\nRedid 'r.width = 5'.\n15\n"
        )
    );
    assert_eq!(text(&output.stderr), "");
}

#[test]
fn redo_brings_back_only_the_steps_the_history_kept() {
    let workspace = Workspace::new("bound");
    let count = 300;
    let assignments: String = (1..=count)
        .map(|index| format!("v{index} = {index}\n"))
        .collect();
    let queries: String = (1..=count).map(|index| format!("v{index}\n")).collect();
    let (stdout, stderr) = workspace.session(
        &[],
        &format!(
            "{assignments}{}{}\"--- queries ---\"\n{queries}.save all.nuc\n",
            ".undo\n".repeat(count),
            ".redo\n".repeat(count)
        ),
    );
    let undone: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("Undid '"))
        .collect();
    let redone: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("Redid '"))
        .collect();
    assert!(
        !undone.is_empty() && undone.len() < count,
        "{}",
        undone.len()
    );
    let kept = count - undone.len();
    let expected: Vec<String> = (kept + 1..=count)
        .map(|index| format!("Redid 'v{index} = {index}'."))
        .collect();
    assert_eq!(redone, expected);
    assert_eq!(
        stdout
            .lines()
            .filter(|line| *line == NOTHING_TO_REDO)
            .count(),
        kept
    );
    let values: String = (1..=count).map(|index| format!("{index}\n")).collect();
    let (_, shown) = stdout.split_once("--- queries ---\n").unwrap();
    assert_eq!(shown, format!("{values}Saved {count} inputs to all.nuc.\n"));
    assert_eq!(workspace.read("all.nuc"), assignments);
    assert_eq!(stderr, "");
}

#[test]
fn redo_messages_show_the_input_text_as_it_was_entered() {
    let workspace = Workspace::new("tab");
    let (stdout, stderr) = workspace.session(&[], "label = \"a\tb\"\n.undo\n.redo\n");
    assert_eq!(
        stdout,
        "a\tb\nUndid 'label = \"a\tb\"'.\nRedid 'label = \"a\tb\"'.\n"
    );
    assert_eq!(stderr, "");
}

#[test]
fn help_lists_redo_once_after_undo() {
    let workspace = Workspace::new("help");
    let (stdout, stderr) = workspace.session(&[], ".help\n");
    let lines: Vec<&str> = stdout.lines().collect();
    let redo: Vec<usize> = (0..lines.len())
        .filter(|&index| lines[index].starts_with(".redo"))
        .collect();
    assert_eq!(redo.len(), 1, "{stdout}");
    assert_eq!(lines[redo[0]], HELP_LINE);
    let undo = lines
        .iter()
        .position(|line| line.starts_with(".undo"))
        .unwrap();
    assert!(redo[0] > undo, "{stdout}");
    assert_eq!(stderr, "");
}

fn world(runtime: &Runtime) -> String {
    format!("{:?}\n{:?}", runtime.state, runtime.graph)
}

fn copy_of(runtime: &Runtime) -> Runtime {
    let mut copy = Runtime::new();
    copy.set_fixed_time(Some(
        SystemTime::UNIX_EPOCH + Duration::from_millis(1_700_000_000_000),
    ));
    copy.set_step_limit(NonZeroU64::new(STEPS));
    copy.state = runtime.state.clone();
    copy.graph = runtime.graph.clone();
    copy
}

fn spec_programs() -> Vec<String> {
    include_str!("../dataset/nucleoid.spec.jsonl")
        .lines()
        .map(|line| {
            let record: serde_json::Value = serde_json::from_str(line).unwrap();
            record["code"].as_str().unwrap().to_owned()
        })
        .collect()
}

#[test]
fn an_undoable_rollback_rolls_back_as_rollback_does_and_returns_its_exact_inverse() {
    let programs = spec_programs();
    let mut checked = 0;
    let mut runtime = copy_of(&Runtime::new());
    for (index, program) in programs.iter().enumerate() {
        if let Ok((_, mut log)) = runtime.run_undoable(program) {
            let after = world(&runtime);
            let mut plain = copy_of(&runtime);
            log.clone().rollback(&mut plain.state, &mut plain.graph);
            let before = world(&plain);
            let mut redo = log.rollback_undoable(&mut runtime.state, &mut runtime.graph);
            assert!(log.is_empty() && !log.is_active(), "{index}");
            assert_eq!(world(&runtime), before, "{index}");
            let mut undo = redo.rollback_undoable(&mut runtime.state, &mut runtime.graph);
            assert_eq!(world(&runtime), after, "{index}");
            let mut again = undo.rollback_undoable(&mut runtime.state, &mut runtime.graph);
            assert_eq!(world(&runtime), before, "{index}");
            again.rollback(&mut runtime.state, &mut runtime.graph);
            assert_eq!(world(&runtime), after, "{index}");
            checked += 1;
        }
        if index % CHAIN == CHAIN - 1 {
            runtime = copy_of(&Runtime::new());
        }
    }
    assert!(checked > programs.len() / 2, "{checked}");
}

#[test]
fn undoable_rollbacks_of_a_chain_redo_it_earliest_first() {
    let mut runtime = Runtime::new();
    let mut logs = Vec::new();
    for input in INPUTS {
        logs.push(runtime.run_undoable(input).unwrap().1);
    }
    let mut worlds = vec![world(&runtime)];
    let mut redos = Vec::new();
    while let Some(mut log) = logs.pop() {
        redos.push(log.rollback_undoable(&mut runtime.state, &mut runtime.graph));
        worlds.push(world(&runtime));
    }
    assert!(runtime.run("r").is_err());
    assert_eq!(worlds.pop(), Some(world(&runtime)));
    while let Some(mut redo) = redos.pop() {
        let undo: Transaction = redo.rollback_undoable(&mut runtime.state, &mut runtime.graph);
        assert!(!undo.is_empty());
        assert_eq!(Some(world(&runtime)), worlds.pop());
    }
    assert!(worlds.is_empty());
    assert_eq!(runtime.run("r.area").unwrap(), Value::number(20));
}

#[test]
fn a_redone_enum_stays_read_only() {
    let mut runtime = Runtime::new();
    let mut twin = Runtime::new();
    let enumeration = "enum Level: LOW = 1, HIGH = 10";
    twin.run(enumeration).unwrap();
    let (_, mut log) = runtime.run_undoable(enumeration).unwrap();
    let mut redo = log.rollback_undoable(&mut runtime.state, &mut runtime.graph);
    assert!(runtime.run("Level").is_err());
    let undo: Transaction = redo.rollback_undoable(&mut runtime.state, &mut runtime.graph);
    assert!(!undo.is_empty());
    let expected = twin.run("Level.HIGH = 5").unwrap_err().to_string();
    assert!(expected.contains("read-only"), "{expected}");
    assert_eq!(
        runtime.run("Level.HIGH = 5").unwrap_err().to_string(),
        expected
    );
    assert_eq!(runtime.run("Level.HIGH").unwrap(), Value::number(10));
}

#[test]
fn an_empty_log_rolls_back_to_an_empty_log() {
    let mut runtime = Runtime::new();
    runtime.run("a = 1").unwrap();
    let before = world(&runtime);
    let (_, mut query) = runtime.run_undoable("a + 1").unwrap();
    for log in [&mut Transaction::new(), &mut query] {
        let redo = log.rollback_undoable(&mut runtime.state, &mut runtime.graph);
        assert!(redo.is_empty());
        assert_eq!(world(&runtime), before);
    }
}

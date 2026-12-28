use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::thread;

use serde_json::{Map, Value};

const ERRORS_HELP: &str = ".errors [FORMAT] Set or show the error format, human or json";
const NOW_HELP: &str = ".now [TIME|off]  Set or show the fixed current time";
const FAILED: [&str; 5] = [
    "ReadError",
    "SyntaxError",
    "ReferenceError",
    "TypeError",
    "Thrown",
];
const X_RECORD: &str = r#"{"column":1,"kind":"ReferenceError","line":1,"message":"x is not defined","source":"session"}"#;
const X_TEXT: &str = "ReferenceError: x is not defined (line 1, column 1)";
const FOLDER: &str = "folder";
const FILES: [(&str, &str); 6] = [
    ("ok.nuc", "a = 1\nb = a + 1\n"),
    ("bad.nuc", "y = 1\nmissing\n"),
    ("assert.nuc", "assert(1, 2)\n\"done\"\n"),
    ("syntax.nuc", "a = (\n"),
    ("circular.nuc", "c = {}\nc.self = c\nc\n"),
    (
        "rooms.nuc",
        "class Room(this.temp)\nevery Room.hot = .temp > 30\nif any Room.hot: throw \"too hot\"\nlab = Room(25)\n",
    ),
];
const REPORTED: [&str; 36] = [
    "n = 5",
    "x",
    "1 +",
    "throw \"boom\"",
    "throw n",
    "assert(1, 2)",
    "assert(n == 6)",
    "if n > 1:\n    missing",
    "loop = {}",
    "loop.self = loop",
    "loop",
    "r = /(/",
    "\"ünïcødé ✓\" + undefinedName",
    "throw \"a\\tb\u{7f}c\u{85}d\"",
    ".load rooms.nuc",
    "lab.temp = 35",
    ".trace on",
    "lab.temp = 36",
    "x",
    "1 +",
    "assert(2, 3)",
    ".load bad.nuc",
    ".trace off",
    ".steps 10",
    "repeat 1000: n = 1",
    ".steps off",
    ".now 1700000000000",
    "throw Date.now()",
    ".now off",
    ".load ok.nuc",
    ".load assert.nuc",
    ".load syntax.nuc",
    ".load circular.nuc",
    ".load missing.nuc",
    ".load folder",
    "b",
];
const OPTIONS: [&[&str]; 4] = [
    &[],
    &["--error-trace"],
    &["-i", "ok.nuc", "--json", "--graph"],
    &[
        "--error-format",
        "json",
        "--max-steps",
        "100000",
        "--now",
        "5000",
    ],
];
const HISTORY: [&str; 14] = [
    "a = 1",
    "y = missing",
    "a = 2",
    ".undo",
    ".redo",
    ".clear",
    ".undo",
    "z = a +",
    "assert(a, 3)",
    ".undo",
    ".redo",
    "a",
    ".save saved.nuc",
    "w",
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Session {
    status: Option<i32>,
    stdout: Vec<String>,
    stderr: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    stdout: Vec<String>,
    stderr: Vec<String>,
}

struct Workspace(PathBuf);

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-interactive-json-diagnostics-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join(FOLDER)).unwrap();
        for (name, contents) in FILES {
            std::fs::write(root.join(name), contents).unwrap();
        }
        Self(root)
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nucleoid"));
        command
            .args(arguments)
            .current_dir(&self.0)
            .env_remove("TERM")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn run(&self, options: &[&str], inputs: &[&str]) -> Session {
        let mut child = self
            .command(&[&["--plain"][..], options].concat())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = feed(inputs);
        let writer = thread::spawn(move || {
            if let Err(error) = stdin.write_all(input.as_bytes()) {
                assert_eq!(error.kind(), ErrorKind::BrokenPipe, "{error}");
            }
        });
        let output = child.wait_with_output().unwrap();
        writer.join().unwrap();
        Session {
            status: output.status.code(),
            stdout: lines(&output.stdout),
            stderr: lines(&output.stderr),
        }
    }

    fn records(&self, arguments: &[&str]) -> Vec<String> {
        let output = self
            .command(&[&["--error-format", "json", "--json"][..], arguments].concat())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        lines(&output.stderr)
    }

    fn transcript(&self, options: &[&str], inputs: &[&str]) -> Vec<Shown> {
        let mut before = self.run(options, &[]);
        let mut entries = Vec::new();
        for count in 1..=inputs.len() {
            let session = self.run(options, &inputs[..count]);
            entries.push(Shown {
                stdout: rest(&session.stdout, &before.stdout),
                stderr: rest(&session.stderr, &before.stderr),
            });
            before = session;
        }
        entries
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("{} stays: {error}", self.0.display());
        }
    }
}

struct Oracle<'workspace> {
    workspace: &'workspace Workspace,
    traces: bool,
    steps: Option<String>,
    now: Option<String>,
    held: Vec<String>,
}

impl<'workspace> Oracle<'workspace> {
    fn new(workspace: &'workspace Workspace, options: &[&str]) -> Self {
        let value = |name: &str| {
            options
                .iter()
                .position(|option| *option == name)
                .map(|index| options[index + 1].to_owned())
        };
        let held = value("-i")
            .map(|name| workspace.read(&name))
            .into_iter()
            .collect();
        Self {
            workspace,
            traces: options.contains(&"--error-trace"),
            steps: value("--max-steps"),
            now: value("--now"),
            held,
        }
    }

    fn settings(&self) -> Vec<String> {
        let mut settings = Vec::new();
        if self.traces {
            settings.push("--error-trace".to_owned());
        }
        if let Some(steps) = &self.steps {
            settings.extend(["--max-steps".to_owned(), steps.clone()]);
        }
        if let Some(now) = &self.now {
            settings.extend(["--now".to_owned(), now.clone()]);
        }
        settings
    }

    fn apply(&mut self, command: &str) {
        let (name, argument) = command.split_once(' ').unwrap();
        let argument = (argument != "off").then(|| argument.to_owned());
        match name {
            ".trace" => self.traces = argument.is_some(),
            ".steps" => self.steps = argument,
            ".now" => self.now = argument,
            _ => panic!("{command} is no setting"),
        }
    }

    fn typed(&mut self, text: &str) -> Vec<String> {
        let mut arguments = self.settings();
        for held in self.held.iter().map(String::as_str).chain([text]) {
            arguments.extend(["-e".to_owned(), held.to_owned()]);
        }
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let last = format!(r#""source":"-e {}""#, self.held.len() + 1);
        let records: Vec<String> = self
            .workspace
            .records(&arguments)
            .into_iter()
            .filter(|line| line.contains(&last))
            .map(|line| line.replace(&last, r#""source":"session""#))
            .collect();
        self.hold(&records, text.to_owned());
        records
    }

    fn loaded(&mut self, path: &str) -> Vec<String> {
        let names: Vec<String> = (0..self.held.len())
            .map(|index| format!("held-{index}.nuc"))
            .collect();
        for (name, held) in names.iter().zip(&self.held) {
            std::fs::write(self.workspace.0.join(name), held).unwrap();
        }
        let mut arguments = self.settings();
        arguments.extend(names);
        arguments.push(path.to_owned());
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let records: Vec<String> = self
            .workspace
            .records(&arguments)
            .into_iter()
            .filter(|line| record(line)["source"] == path)
            .collect();
        if !records
            .iter()
            .any(|line| record(line)["kind"] == "ReadError")
        {
            self.hold(&records, self.workspace.read(path));
        }
        records
    }

    fn hold(&mut self, records: &[String], text: String) {
        if !records
            .iter()
            .any(|line| FAILED.contains(&record(line)["kind"].as_str().unwrap()))
        {
            self.held.push(text);
        }
    }

    fn expect(&mut self, input: &str) -> Option<Vec<String>> {
        if let Some(path) = input.strip_prefix(".load ") {
            Some(self.loaded(path))
        } else if input.starts_with('.') {
            self.apply(input);
            None
        } else {
            Some(self.typed(&format!("{input}\n")))
        }
    }
}

impl Workspace {
    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap()
    }
}

fn feed(inputs: &[&str]) -> String {
    let mut text = String::new();
    for input in inputs {
        text.push_str(input);
        text.push('\n');
        if input.contains('\n') {
            text.push('\n');
        }
    }
    text
}

fn lines(bytes: &[u8]) -> Vec<String> {
    std::str::from_utf8(bytes)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[track_caller]
fn rest(whole: &[String], prefix: &[String]) -> Vec<String> {
    assert!(whole.starts_with(prefix), "{whole:?}\n{prefix:?}");
    whole[prefix.len()..].to_vec()
}

fn record(line: &str) -> Map<String, Value> {
    match serde_json::from_str(line) {
        Ok(Value::Object(record)) => record,
        other => panic!("{line} is no record: {other:?}"),
    }
}

fn banner() -> &'static [String] {
    static BANNER: OnceLock<Vec<String>> = OnceLock::new();
    BANNER.get_or_init(|| {
        let workspace = Workspace::new("banner");
        let session = workspace.run(&[], &[]);
        assert_eq!(session.status, Some(0), "{session:?}");
        assert!(session.stderr.is_empty(), "{session:?}");
        session.stdout
    })
}

#[track_caller]
fn after_banner(stdout: &[String]) -> Vec<String> {
    let banner = banner();
    let start = stdout
        .windows(banner.len())
        .position(|window| window == banner)
        .unwrap_or_else(|| panic!("no banner in {stdout:?}"));
    stdout[start + banner.len()..].to_vec()
}

fn joined(entries: &[Shown]) -> (Vec<String>, Vec<String>) {
    let stdout = entries
        .iter()
        .flat_map(|entry| entry.stdout.iter().cloned())
        .collect();
    let stderr = entries
        .iter()
        .flat_map(|entry| entry.stderr.iter().cloned())
        .collect();
    (stdout, stderr)
}

fn reported(workspace: &Workspace, options: &[&str], inputs: &[&str]) -> Vec<Shown> {
    let mut entries = workspace.transcript(options, &[&[".errors json"][..], inputs].concat());
    let reply = entries.remove(0);
    assert_eq!(
        reply,
        Shown {
            stdout: vec!["errors json.".to_owned()],
            stderr: Vec::new(),
        }
    );
    entries
}

#[test]
fn errors_sets_and_shows_the_error_format() {
    let workspace = Workspace::new("replies");
    let session = workspace.run(
        &[],
        &[
            ".errors",
            ".errors json",
            ".errors",
            ".errors json",
            "  .errors   human  ",
            ".errors\tjson",
            ".errors human",
            ".errors",
        ],
    );
    assert_eq!(session.status, Some(0), "{session:?}");
    assert!(session.stderr.is_empty(), "{session:?}");
    assert_eq!(
        after_banner(&session.stdout),
        [
            "errors human.",
            "errors json.",
            "errors json.",
            "errors json.",
            "errors human.",
            "errors json.",
            "errors human.",
            "errors human.",
        ]
    );
}

#[test]
fn after_errors_json_each_report_is_the_record_that_a_run_prints() {
    let workspace = Workspace::new("oracle");
    for options in OPTIONS {
        let human = workspace.transcript(options, &REPORTED);
        let reported = reported(&workspace, options, &REPORTED);
        let mut oracle = Oracle::new(&workspace, options);
        let mut records = 0;
        for ((input, shown), text) in REPORTED.iter().zip(&reported).zip(&human) {
            assert_eq!(shown.stdout, text.stdout, "{input} {options:?}");
            match oracle.expect(input) {
                Some(expected) => {
                    assert_eq!(shown.stderr, expected, "{input} {options:?}");
                    assert_eq!(expected.is_empty(), text.stderr.is_empty(), "{input}");
                    records += expected.len();
                }
                None => assert_eq!(shown.stderr, text.stderr, "{input} {options:?}"),
            }
        }
        assert_eq!(records, 25, "{options:?}");
    }
}

#[test]
fn errors_applies_from_the_next_input_and_is_no_step() {
    let workspace = Workspace::new("history");
    let human = workspace.transcript(&[], &HISTORY);
    let saved = workspace.read("saved.nuc");
    let reported = reported(&workspace, &[], &HISTORY);
    assert_eq!(workspace.read("saved.nuc"), saved);
    assert!(!saved.contains(".errors"), "{saved}");
    assert_ne!(reported, human);
    for at in 0..=HISTORY.len() {
        let (before, after) = HISTORY.split_at(at);
        let session = workspace.run(&[], &[before, &[".errors json"][..], after].concat());
        let (human_stdout, human_stderr) = joined(&human[..at]);
        let (reported_stdout, reported_stderr) = joined(&reported[at..]);
        assert_eq!(
            after_banner(&session.stdout),
            [
                human_stdout,
                vec!["errors json.".to_owned()],
                reported_stdout
            ]
            .concat(),
            "json before input {at}"
        );
        assert_eq!(
            session.stderr,
            [human_stderr, reported_stderr].concat(),
            "json before input {at}"
        );
        let session = workspace.run(
            &[],
            &[
                &[".errors json"][..],
                before,
                &[".errors", ".errors human"][..],
                after,
            ]
            .concat(),
        );
        let (reported_stdout, reported_stderr) = joined(&reported[..at]);
        let (human_stdout, human_stderr) = joined(&human[at..]);
        assert_eq!(
            after_banner(&session.stdout),
            [
                vec!["errors json.".to_owned()],
                reported_stdout,
                vec!["errors json.".to_owned(), "errors human.".to_owned()],
                human_stdout,
            ]
            .concat(),
            "human before input {at}"
        );
        assert_eq!(
            session.stderr,
            [reported_stderr, human_stderr].concat(),
            "human before input {at}"
        );
        assert_eq!(workspace.read("saved.nuc"), saved);
    }
}

#[test]
fn a_block_pending_at_the_end_of_input_reports_its_record() {
    let workspace = Workspace::new("pending");
    let block = "if true:\n    missing";
    let mut input = feed(&[".errors json"]);
    input.push_str(block);
    input.push('\n');
    let mut child = workspace.command(&["--plain"]).spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let mut oracle = Oracle::new(&workspace, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(after_banner(&lines(&output.stdout)), ["errors json."]);
    let expected = oracle.typed(&format!("{block}\n"));
    assert_eq!(expected.len(), 1);
    assert_eq!(lines(&output.stderr), expected);
}

#[test]
fn a_load_that_cannot_read_reports_the_record_of_a_file_run() {
    let workspace = Workspace::new("unreadable");
    for path in ["missing.nuc", FOLDER] {
        let session = workspace.run(&[], &[".errors json", &format!(".load {path}")]);
        let run = workspace.records(&[path]);
        assert_eq!(run.len(), 1, "{run:?}");
        assert_eq!(session.stderr, run, "{path}");
        let record = record(&run[0]);
        assert_eq!(record["kind"], "ReadError");
        assert_eq!(record["source"], path);
        let text = workspace.run(&[], &[&format!(".load {path}")]).stderr;
        assert_eq!(
            text,
            [format!(
                "nucleoid: cannot read {path}: {}",
                record["message"].as_str().unwrap()
            )]
        );
    }
}

#[test]
fn every_session_starts_human_and_the_opening_run_follows_the_option() {
    let workspace = Workspace::new("opening");
    for options in [&[][..], &["--error-format", "json"][..]] {
        let fresh = workspace.run(options, &["x", ".errors", ".errors json", "x"]);
        assert_eq!(fresh.status, Some(0), "{fresh:?}");
        assert_eq!(
            after_banner(&fresh.stdout),
            ["errors human.", "errors json."]
        );
        assert_eq!(fresh.stderr, [X_TEXT, X_RECORD]);

        let opened = workspace.run(
            &[&["-i", "bad.nuc"][..], options].concat(),
            &["x", ".errors", ".errors json", "x"],
        );
        let run = workspace
            .command(&[&["bad.nuc"][..], options].concat())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(opened.status, run.status.code(), "{opened:?}");
        assert_eq!(
            after_banner(&opened.stdout),
            ["errors human.", "errors json."]
        );
        assert_eq!(
            opened.stderr,
            [
                lines(&run.stderr),
                vec![X_TEXT.to_owned(), X_RECORD.to_owned()]
            ]
            .concat()
        );
    }
}

#[test]
fn reports_that_no_run_pairs_with_keep_their_records() {
    let workspace = Workspace::new("unpaired");
    let session = workspace.run(
        &[],
        &[
            ".errors json",
            "{\"a\": missing}",
            "if true:\n    assert(1, 2)\n    missing",
            "item = {}",
            "item.self = item",
            "[assert(3, 4), item]",
        ],
    );
    assert_eq!(
        session.stderr,
        [
            r#"{"column":7,"kind":"SyntaxError","line":1,"message":"Unexpected ':'","source":"session"}"#,
            r#"{"column":1,"kind":"ReferenceError","line":1,"message":"missing is not defined","source":"session"}"#,
            r#"{"actual":1.0,"expected":2.0,"kind":"AssertionFailure","message":"expected 2, got 1","source":"session"}"#,
            r#"{"kind":"RenderError","message":"Converting circular structure to JSON","source":"session"}"#,
            r#"{"kind":"RenderError","message":"Converting circular structure to JSON","source":"session"}"#,
            r#"{"actual":3.0,"expected":4.0,"kind":"AssertionFailure","message":"expected 4, got 3","source":"session"}"#,
        ]
    );
    let text = workspace.run(
        &[],
        &[
            "{\"a\": missing}",
            "if true:\n    assert(1, 2)\n    missing",
        ],
    );
    assert_eq!(
        text.stderr,
        [
            "SyntaxError: Unexpected ':' (line 1, column 7)",
            "ReferenceError: missing is not defined (line 1, column 1)",
            "assertion failed: expected 2, got 1",
        ]
    );
}

#[test]
fn help_lists_errors_once_after_the_now_line() {
    let workspace = Workspace::new("help");
    let help = workspace.run(&[], &[".help"]).stdout;
    let now = help.iter().position(|line| line == NOW_HELP).unwrap();
    let errors = help.iter().position(|line| line == ERRORS_HELP).unwrap();
    let state = help
        .iter()
        .position(|line| line.starts_with(".state "))
        .unwrap();
    assert!(now < errors && errors < state, "{help:?}");
    assert_eq!(
        help.iter()
            .filter(|line| line.starts_with(".errors"))
            .count(),
        1
    );
}

#[test]
fn the_documents_show_what_the_binary_prints() {
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    assert!(specification.contains(&format!("`{ERRORS_HELP}`")));
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let sessions = typed_sessions(&reference);
    assert!(!sessions.is_empty());
    let workspace = Workspace::new("documents");
    for session in sessions {
        let inputs: Vec<&str> = session.iter().map(|(input, _)| input.as_str()).collect();
        let transcript = workspace.transcript(&[], &inputs);
        for ((input, documented), shown) in session.iter().zip(transcript) {
            assert_eq!(
                &[shown.stdout, shown.stderr].concat(),
                documented,
                "{input}"
            );
        }
    }
}

fn typed_sessions(document: &str) -> Vec<Vec<(String, Vec<String>)>> {
    let mut sessions = Vec::new();
    for block in document.split("```text\n").skip(1) {
        let (block, _) = block.split_once("```").unwrap();
        let (body, indent) = block.rsplit_once('\n').unwrap();
        let mut session: Vec<(String, Vec<String>)> = Vec::new();
        for line in body.lines() {
            let line = line.strip_prefix(indent).unwrap_or(line);
            if let Some(input) = line.strip_prefix("> ") {
                session.push((input.to_owned(), Vec::new()));
            } else if let Some((_, output)) = session.last_mut() {
                output.push(line.to_owned());
            }
        }
        if session
            .iter()
            .any(|(input, _)| input.starts_with(".errors"))
        {
            sessions.push(session);
        }
    }
    sessions
}

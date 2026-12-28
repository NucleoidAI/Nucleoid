use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

const FOLDER: &str = "folder";
const FILES: [(&str, &str); 9] = [
    ("ok.nuc", "a = 1\nb = a + 1\n"),
    ("fails.nuc", "y = 1\nmissing\n"),
    ("assert.nuc", "assert(1, 2)\n\"done\"\n"),
    ("syntax.nuc", "a = (\n"),
    ("circular.nuc", "c = {}\nc.self = c\nc\n"),
    ("throws.nuc", "t = 1\nthrow \"boom\"\n"),
    ("types.nuc", "1()\n"),
    ("steps.nuc", "repeat 100000: n = 1\n"),
    (
        "rooms.nuc",
        "class Room(this.temp)\nevery Room.hot = .temp > 30\nif any Room.hot: throw \"too hot\"\nlab = Room(25)\n",
    ),
];
const REPORTS: [&str; 27] = [
    "missing",
    "1 +",
    "1()",
    "throw \"boom\"",
    "assert(1, 2)",
    "assert(1, 2); assert(3, 4)",
    "loop = {}; loop.self = loop",
    "repeat 100000: n = 1",
    "if true:\n    missing",
    ".load missing.nuc",
    ".load syntax.nuc",
    ".load fails.nuc",
    ".load assert.nuc",
    ".load circular.nuc",
    ".load throws.nuc",
    ".load types.nuc",
    ".load steps.nuc",
    ".load folder",
    ".load",
    ".save folder",
    ".save",
    ".undox",
    ".json x",
    ".trace yes",
    ".steps 0",
    ".now x",
    ".errors on",
];
const QUIET: [&str; 19] = [
    "ok = 1",
    "[1, 2].map(v -> v * 2)",
    "# note",
    "if true:\n    block = 2",
    ".load ok.nuc",
    ".undo",
    ".redo",
    ".clear",
    ".state",
    ".dot",
    ".save saved.nuc",
    ".graph on",
    ".graph off",
    ".json on",
    ".json off",
    ".errors json",
    ".errors human",
    ".trace on",
    ".trace off",
];
const STATEFUL: [&str; 3] = ["ok + 1", "ok", "block"];
const BAILS: [&str; 3] = [".bail on", ".bail off", ".bail"];
const LIMIT: &str = ".steps 1000";
const OPTIONS: [&[&str]; 7] = [
    &[],
    &["--graph"],
    &["--json", "--error-trace"],
    &["--error-format", "json"],
    &["-i", "ok.nuc"],
    &["-i", "fails.nuc", "--graph"],
    &["-i", "syntax.nuc", "--max-steps", "100000"],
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

#[derive(Debug)]
struct Prediction {
    session: Session,
    stop: Option<usize>,
    reported: Vec<bool>,
}

struct Workspace(PathBuf);

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-interactive-bail-on-error-{label}-{}",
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

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap()
    }

    fn run(&self, options: &[&str], inputs: &[&str], pending: bool) -> Session {
        let mut child = self
            .command(&[&["--plain"][..], options].concat())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = feed(inputs, pending);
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

    fn transcript(&self, options: &[&str], inputs: &[&str]) -> Vec<Shown> {
        let mut before = self.run(options, &[], false);
        let mut entries = Vec::new();
        for count in 1..=inputs.len() {
            let session = self.run(options, &inputs[..count], false);
            entries.push(Shown {
                stdout: rest(&session.stdout, &before.stdout),
                stderr: rest(&session.stderr, &before.stderr),
            });
            before = session;
        }
        entries
    }

    fn predict(&self, options: &[&str], inputs: &[&str], pending: bool) -> Prediction {
        let kept: Vec<&str> = inputs
            .iter()
            .copied()
            .filter(|input| !bail(input))
            .collect();
        let pending = pending && inputs.last().is_some_and(|last| !bail(last));
        let mut before = self.run(options, &[], false);
        let mut stdout = before.stdout.clone();
        let mut stderr = before.stderr.clone();
        let mut on = false;
        let mut ran = 0;
        let mut reported = Vec::new();
        for (index, input) in inputs.iter().enumerate() {
            if bail(input) {
                on = match input.trim().strip_prefix(".bail").map(str::trim) {
                    Some("on") => true,
                    Some("off") => false,
                    Some("") => !on,
                    _ => panic!("{input:?} is not a specified .bail form"),
                };
                stdout.push(format!("bail {}.", if on { "on" } else { "off" }));
                reported.push(false);
                continue;
            }
            ran += 1;
            let session = self.run(options, &kept[..ran], pending && ran == kept.len());
            let error = rest(&session.stderr, &before.stderr);
            stdout.extend(rest(&session.stdout, &before.stdout));
            reported.push(!error.is_empty());
            stderr.extend(error);
            let stopped = on && reported.last() == Some(&true);
            if stopped || [".exit", ".quit"].contains(&input.trim()) {
                let status = if stopped { Some(1) } else { session.status };
                return Prediction {
                    session: Session {
                        status,
                        stdout,
                        stderr,
                    },
                    stop: stopped.then_some(index),
                    reported,
                };
            }
            before = session;
        }
        Prediction {
            session: Session {
                status: before.status,
                stdout,
                stderr,
            },
            stop: None,
            reported,
        }
    }

    #[track_caller]
    fn matches(&self, options: &[&str], inputs: &[&str], pending: bool) -> Prediction {
        let prediction = self.predict(options, inputs, pending);
        let session = self.run(options, inputs, pending);
        assert_eq!(session, prediction.session, "{options:?} {inputs:?}");
        prediction
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("{} stays: {error}", self.0.display());
        }
    }
}

struct Draw(u64);

impl Draw {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % (bound as u64)) as usize
    }

    fn pick(&mut self, pool: &[&'static str]) -> &'static str {
        pool[self.below(pool.len())]
    }

    fn some(&mut self, inputs: &mut Vec<&'static str>, pool: &[&'static str], most: usize) {
        for _ in 0..self.below(most + 1) {
            inputs.push(self.pick(pool));
        }
    }

    fn mixed(&mut self, inputs: &mut Vec<&'static str>, most: usize) {
        for _ in 0..self.below(most + 1) {
            let input = match self.below(4) {
                0 => self.pick(&BAILS),
                1 => self.pick(&REPORTS),
                2 => self.pick(&STATEFUL),
                _ => self.pick(&QUIET),
            };
            inputs.push(input);
        }
    }
}

fn bail(input: &str) -> bool {
    !input.contains('\n') && input.trim().starts_with(".bail")
}

fn feed(inputs: &[&str], pending: bool) -> String {
    let mut text = String::new();
    for (index, input) in inputs.iter().enumerate() {
        text.push_str(input);
        text.push('\n');
        let left_pending = pending && index + 1 == inputs.len();
        if input.contains('\n') && !left_pending {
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

fn generated(index: usize, draw: &mut Draw) -> (Vec<&'static str>, bool) {
    let kind = index % REPORTS.len();
    let on = if index % 3 == 0 { ".bail" } else { ".bail on" };
    let mut inputs = vec![LIMIT];
    if index < REPORTS.len() {
        inputs.push(REPORTS[(kind + 5) % REPORTS.len()]);
        draw.some(&mut inputs, &[&QUIET[..], &STATEFUL[..]].concat(), 2);
        inputs.push(on);
        draw.some(&mut inputs, &QUIET, 2);
        inputs.push(REPORTS[kind]);
        draw.mixed(&mut inputs, 4);
        return (inputs, false);
    }
    inputs.push(on);
    draw.some(&mut inputs, &QUIET, 2);
    inputs.push(if index % 2 == 0 { ".bail off" } else { ".bail" });
    inputs.push(REPORTS[kind]);
    match kind % 4 {
        0 => {
            draw.mixed(&mut inputs, 4);
            inputs.push(if kind % 8 == 0 {
                "if true:\n    missing"
            } else {
                "if true:\n    tail = 1"
            });
            return (inputs, true);
        }
        1 => draw.some(&mut inputs, &QUIET, 3),
        2 => {
            inputs.push(".bail on");
            draw.some(&mut inputs, &QUIET, 3);
        }
        _ => draw.mixed(&mut inputs, 5),
    }
    (inputs, false)
}

#[test]
fn bail_replies_with_the_setting_that_it_leaves() {
    let workspace = Workspace::new("replies");
    let inputs = [
        ".bail",
        ".bail",
        ".bail on",
        ".bail on",
        ".bail off",
        ".bail off",
        "  .bail   on  ",
        ".bail\toff",
        ".bail",
    ];
    let opening = workspace.run(&[], &[], false);
    let session = workspace.run(&[], &inputs, false);
    assert_eq!(session.status, Some(0), "{session:?}");
    assert_eq!(session.stderr, opening.stderr);
    assert_eq!(
        rest(&session.stdout, &opening.stdout),
        [
            "bail on.",
            "bail off.",
            "bail on.",
            "bail on.",
            "bail off.",
            "bail off.",
            "bail on.",
            "bail off.",
            "bail on.",
        ]
    );
}

#[test]
fn bail_on_stops_after_the_first_error_with_status_1() {
    let workspace = Workspace::new("first");
    let inputs = [".bail on", "x = 1", "missing", "x = 2", "x"];
    let prediction = workspace.matches(&[], &inputs, false);
    assert_eq!(prediction.stop, Some(2));
    assert_eq!(prediction.session.status, Some(1));
    assert_eq!(workspace.run(&[], &inputs[..3], false), prediction.session);
}

#[test]
fn every_report_stops_the_session_right_after_it_prints() {
    let workspace = Workspace::new("reports");
    for report in REPORTS {
        let inputs = [LIMIT, "ok = 1", ".bail on", report, "after = 1", "after"];
        let prediction = workspace.matches(&[], &inputs, false);
        assert_eq!(prediction.stop, Some(3), "{report}");
    }
    for block in ["if true:\n    missing", "if true:\n    1 +"] {
        let inputs = [".bail on", "p = 1", block];
        let prediction = workspace.matches(&[], &inputs, true);
        assert_eq!(prediction.stop, Some(2), "{block}");
    }
    let prediction = workspace.matches(&[], &[".bail on", "p = 1", "if true:\n    q = 2"], true);
    assert_eq!(prediction.stop, None);
    assert_eq!(prediction.session.status, Some(0));
}

#[test]
fn failed_assertions_stop_after_the_result_and_every_failure() {
    let workspace = Workspace::new("assertions");
    for options in [&[][..], &["--json"], &["--error-format", "json"]] {
        let inputs = [".bail on", "assert(1, 2); assert(3, 4)", "x"];
        let prediction = workspace.matches(options, &inputs, false);
        assert_eq!(prediction.stop, Some(1), "{options:?}");
        let opening = workspace.run(options, &[], false);
        assert_eq!(rest(&prediction.session.stderr, &opening.stderr).len(), 2);
        assert_eq!(rest(&prediction.session.stdout, &opening.stdout).len(), 2);
    }
}

#[test]
fn bail_off_lets_the_session_go_on_after_errors() {
    let workspace = Workspace::new("off");
    let inputs = [
        ".bail on",
        "ok = 1",
        ".bail off",
        "missing",
        "ok",
        ".bail",
        "ok",
        "assert(ok, 2)",
        "ok",
    ];
    assert_eq!(workspace.matches(&[], &inputs, false).stop, Some(7));
    let inputs = [
        ".bail on",
        ".bail off",
        "missing",
        "1 +",
        ".load fails.nuc",
        "ok = 1",
        "ok",
    ];
    let prediction = workspace.matches(&[], &inputs, false);
    assert_eq!(prediction.stop, None);
    assert_eq!(prediction.session.status, Some(0));
}

#[test]
fn errors_reported_before_bail_on_never_count() {
    let workspace = Workspace::new("before");
    for inputs in [
        &["missing", ".load fails.nuc", ".bail on", "ok = 1", "ok"][..],
        &["missing", ".bail on", "ok = 1", ".exit", "never"],
        &["throw 1", ".bail", "ok = 1", ".quit", "never"],
    ] {
        let prediction = workspace.matches(&[], inputs, false);
        assert_eq!(prediction.stop, None, "{inputs:?}");
        assert_eq!(prediction.session.status, Some(0), "{inputs:?}");
    }
}

#[test]
fn graph_lines_and_records_print_before_the_stop() {
    let workspace = Workspace::new("streams");
    let sessions: [(&[&str], &[&str]); 7] = [
        (&[], &[".graph on", ".bail on", "g = 1", "missing", "g"]),
        (
            &["--graph"],
            &[".bail on", "g = 1", ".load syntax.nuc", "g"],
        ),
        (&[], &[".errors json", ".bail on", "assert(1, 2)", "x"]),
        (&[], &[".errors json", ".bail on", ".load missing.nuc", "x"]),
        (
            &[],
            &[
                ".errors json",
                ".graph on",
                ".bail on",
                ".load fails.nuc",
                "x",
            ],
        ),
        (
            &["--json"],
            &[".trace on", ".bail on", "loop = {}; loop.self = loop", "x"],
        ),
        (
            &[],
            &[
                ".trace on",
                ".bail on",
                ".load rooms.nuc",
                "lab.temp = 35",
                "lab.temp",
            ],
        ),
    ];
    for (options, inputs) in sessions {
        let prediction = workspace.matches(options, inputs, false);
        assert_eq!(prediction.stop, Some(inputs.len() - 2), "{inputs:?}");
    }
}

#[test]
fn history_commands_keep_the_setting_and_take_no_step() {
    let workspace = Workspace::new("history");
    let inputs = [
        "a = 1",
        ".bail on",
        ".undo",
        ".redo",
        "b = 2",
        ".save saved.nuc",
        ".clear",
        ".undo",
        "a",
        ".clear",
        "a",
        "b",
    ];
    let prediction = workspace.predict(&[], &inputs, false);
    let saved = workspace.read("saved.nuc");
    std::fs::remove_file(workspace.0.join("saved.nuc")).unwrap();
    assert_eq!(workspace.run(&[], &inputs, false), prediction.session);
    assert_eq!(prediction.stop, Some(10));
    assert_eq!(workspace.read("saved.nuc"), saved);
    assert!(!saved.contains(".bail"), "{saved}");
}

#[test]
fn sessions_after_runs_start_off_and_keep_the_status_of_the_run() {
    let workspace = Workspace::new("runs");
    let sessions: [(&[&str], [Option<i32>; 3]); 3] = [
        (&["-i", "ok.nuc"], [Some(0), Some(0), Some(1)]),
        (&["-i", "fails.nuc"], [Some(1), Some(1), Some(1)]),
        (&["-i", "syntax.nuc"], [Some(1), Some(1), Some(1)]),
    ];
    for (options, statuses) in sessions {
        let inputs: [&[&str]; 3] = [
            &["missing", "p = 1", "p"],
            &[".bail on", "p = 1", "p"],
            &[".bail on", "p = 1", "missing", "p"],
        ];
        for (inputs, status) in inputs.into_iter().zip(statuses) {
            let prediction = workspace.matches(options, inputs, false);
            assert_eq!(prediction.session.status, status, "{options:?} {inputs:?}");
        }
    }
}

#[test]
fn generated_sessions_print_what_they_print_without_bail_lines() {
    let workspace = Workspace::new("generated");
    let mut draw = Draw(0x9E37_79B9_7F4A_7C15);
    let mut stops = [0; REPORTS.len()];
    let mut ignored = [0; REPORTS.len()];
    let mut finished_on = 0;
    for index in 0..2 * REPORTS.len() {
        let (inputs, pending) = generated(index, &mut draw);
        let options = OPTIONS[index % OPTIONS.len()];
        let prediction = workspace.matches(options, &inputs, pending);
        for (position, input) in inputs.iter().enumerate().take(prediction.reported.len()) {
            let Some(kind) = REPORTS.iter().position(|report| report == input) else {
                continue;
            };
            assert!(prediction.reported[position], "{input} reported nothing");
            if prediction.stop == Some(position) {
                stops[kind] += 1;
            } else {
                ignored[kind] += 1;
            }
        }
        if prediction.stop.is_none()
            && inputs.iter().rev().find(|input| bail(input)) == Some(&".bail on")
        {
            finished_on += 1;
        }
    }
    for (kind, report) in REPORTS.iter().enumerate() {
        assert!(stops[kind] > 0, "{report} never stopped a session");
        assert!(ignored[kind] > 0, "{report} never ran while off");
    }
    assert!(finished_on > 0);
}

#[test]
fn help_lists_bail_once_after_the_errors_line() {
    let workspace = Workspace::new("help");
    let session = workspace.run(&[], &[".help"], false);
    let bail: Vec<usize> = session
        .stdout
        .iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with(".bail"))
        .map(|(index, _)| index)
        .collect();
    let errors = session
        .stdout
        .iter()
        .position(|line| line.starts_with(".errors "))
        .unwrap();
    assert_eq!(bail.len(), 1, "{session:?}");
    assert!(bail[0] > errors, "{session:?}");
}

#[test]
fn the_documents_show_what_the_binary_prints() {
    let workspace = Workspace::new("documents");
    let help = workspace.run(&[], &[".help"], false);
    let line = help
        .stdout
        .iter()
        .find(|line| line.starts_with(".bail"))
        .unwrap();
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    assert!(specification.contains(&format!("`{line}`")), "{line}");
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let sessions = typed_sessions(&reference);
    assert!(!sessions.is_empty());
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
        let whole = workspace.run(&[], &inputs, false);
        assert_eq!(whole.status, Some(1), "{whole:?}");
        let longer: Vec<&str> = inputs.iter().copied().chain(["after = 1"]).collect();
        assert_eq!(workspace.run(&[], &longer, false), whole);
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
        if session.iter().any(|(input, _)| bail(input)) {
            sessions.push(session);
        }
    }
    sessions
}

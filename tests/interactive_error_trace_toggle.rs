use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

const TRACE_HELP: &str = ".trace [on|off]  Toggle error traces";
const MODEL: [&str; 4] = [
    "class Room(this.temp)",
    "every Room.hot = .temp > 30",
    "if any Room.hot: throw \"too hot\"",
    "lab = Room(25)",
];
const KINDS: [&str; 8] = [
    "lab.temp = 35",
    "lab.temp = 20",
    "x = [1,, 2]",
    "assert(lab.temp, 99)",
    "y = missing",
    "try:\n    lab.temp = 40\ncatch e:\n    e\n",
    "lab.temp",
    "lab.temp = 36",
];
const QUEUED: [&str; 12] = [
    "class Room(temp):\n    if temp > 30: throw \"too hot\"\n    this.temp = temp\n",
    "class Hall(this.seats)",
    "main = Hall(3)",
    "class Yard()",
    "every Yard.seats = 5",
    "limit = 10",
    "def low() => limit.value < 5",
    "lab = Room(20)",
    "def ask(steps):\n    if low(): throw \"asked\"\n    return steps.length\n",
    "known = ask(why lab)",
    "limit = 1",
    "lab = Room(35)",
];
const TOGGLES: [(&str, Start); 4] = [
    (".trace on", Start::Plain),
    (".trace", Start::Plain),
    (".trace off", Start::Traced),
    (".trace", Start::Traced),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    Plain,
    Traced,
}

#[derive(Debug, PartialEq, Eq)]
struct Session {
    status: Option<i32>,
    stdout: Vec<String>,
    stderr: Vec<String>,
}

struct Workspace(PathBuf);

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-interactive-error-trace-toggle-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let workspace = Self(root);
        workspace.file("rooms.nuc", &MODEL.join("\n"));
        workspace.file(
            "hot.nuc",
            &[&MODEL[..], &["lab.temp = 35"][..]].concat().join("\n"),
        );
        workspace
    }

    fn file(&self, name: &str, contents: &str) {
        std::fs::write(self.0.join(name), contents).unwrap();
    }

    fn lines(&self, name: &str) -> Vec<String> {
        lines(&std::fs::read(self.0.join(name)).unwrap())
    }

    fn run(&self, options: &[&str], inputs: &[&str]) -> Session {
        let input: String = inputs.iter().map(|text| format!("{text}\n")).collect();
        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .arg("--plain")
            .args(options)
            .current_dir(&self.0)
            .env_remove("TERM")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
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

    #[track_caller]
    fn toggles(&self, options: &[&str], inputs: &[&str], from: usize) {
        let traced = [options, &["--error-trace"]].concat();
        let uniform = [self.run(options, inputs), self.run(&traced, inputs)];
        assert_eq!(uniform[0].stdout, uniform[1].stdout, "{inputs:?}");
        assert_eq!(uniform[0].status, uniform[1].status, "{inputs:?}");
        assert_ne!(uniform[0].stderr, uniform[1].stderr, "{inputs:?}");
        for at in from..=inputs.len() {
            let (before, after) = inputs.split_at(at);
            let prefixes = [self.run(options, before), self.run(&traced, before)];
            for (toggle, start) in TOGGLES {
                let (first, then, started, reply) = match start {
                    Start::Plain => (0, 1, options, "trace on."),
                    Start::Traced => (1, 0, &traced[..], "trace off."),
                };
                let session = self.run(started, &[before, &[toggle][..], after].concat());
                let expected = Session {
                    status: uniform[0].status,
                    stdout: [
                        prefixes[first].stdout.clone(),
                        vec![reply.to_owned()],
                        rest(&uniform[then].stdout, &prefixes[then].stdout),
                    ]
                    .concat(),
                    stderr: [
                        prefixes[first].stderr.clone(),
                        rest(&uniform[then].stderr, &prefixes[then].stderr),
                    ]
                    .concat(),
                };
                assert_eq!(
                    session, expected,
                    "{toggle} before input {at} of {inputs:?} with {options:?}"
                );
            }
        }
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("{} stays: {error}", self.0.display());
        }
    }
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

fn printed(session: &Session, banner: &Session) -> Vec<String> {
    rest(&session.stdout, &banner.stdout)
}

#[test]
fn the_toggle_reports_what_the_option_reports_for_every_kind_of_input() {
    let workspace = Workspace::new("kinds");
    workspace.toggles(&[], &[&MODEL[..], &KINDS[..]].concat(), MODEL.len() - 1);
}

#[test]
fn a_rule_left_in_the_queue_is_reported_as_the_setting_stands_when_it_runs() {
    let workspace = Workspace::new("queued");
    for reaching in ["y = 1", "lab = Room(20)", "side = Hall(9)"] {
        let inputs = [&QUEUED[..], &[reaching][..]].concat();
        workspace.toggles(&[], &inputs, QUEUED.len() - 2);
    }
}

#[test]
fn clear_undo_redo_save_and_load_keep_the_setting() {
    let workspace = Workspace::new("commands");
    let commands = [
        "lab.temp = 35",
        "x = 1",
        ".undo",
        "lab.temp = 36",
        ".redo",
        "lab.temp = 37",
        ".save saved.nuc",
        ".clear",
        "lab.temp = 38",
        ".load saved.nuc",
        "lab.temp = 39",
        ".load hot.nuc",
        ".undo",
        "lab.temp = 40",
    ];
    workspace.toggles(&[], &[&MODEL[..], &commands[..]].concat(), MODEL.len());
}

#[test]
fn step_limits_inside_and_outside_rules_report_as_under_the_option() {
    let workspace = Workspace::new("steps");
    let inputs = [
        "n = 0",
        "if n > 0:\n    while true:\n        k = 1\n",
        "n = 1",
        "while true: pass",
        "m = 0",
        "if m > 0: assert(m, 0)",
        "m = 2",
        "n = 2",
    ];
    workspace.toggles(&["--max-steps", "50"], &inputs, 0);
}

#[test]
fn json_results_graphs_and_json_diagnostics_change_nothing() {
    let workspace = Workspace::new("formats");
    let inputs = [
        &MODEL[..],
        &["lab.temp = 35", "lab.temp = 20", "lab.temp = 36"][..],
    ]
    .concat();
    let options = ["--json", "--graph", "--error-format", "json"];
    workspace.toggles(&options, &inputs, MODEL.len());
}

#[test]
fn after_a_run_the_session_starts_with_the_setting_of_the_option() {
    let workspace = Workspace::new("after-run");
    workspace.toggles(
        &["-i", "rooms.nuc"],
        &["lab.temp = 35", "lab.temp = 20", "lab.temp = 36"],
        0,
    );
    workspace.toggles(
        &["-i", "hot.nuc"],
        &[&MODEL[..], &["lab.temp = 35"][..]].concat(),
        0,
    );
}

#[test]
fn on_off_and_a_bare_trace_reply_with_the_setting_they_leave() {
    let workspace = Workspace::new("replies");
    let banner = workspace.run(&[], &[]);
    let commands = [
        ".trace",
        ".trace",
        ".trace on",
        ".trace on",
        ".trace off",
        ".trace off",
    ];
    for (options, expected) in [
        (&[][..], ["on", "off", "on", "on", "off", "off"]),
        (
            &["--error-trace"][..],
            ["off", "on", "on", "on", "off", "off"],
        ),
    ] {
        let session = workspace.run(options, &commands);
        let expected: Vec<String> = expected
            .iter()
            .map(|value| format!("trace {value}."))
            .collect();
        assert_eq!(printed(&session, &banner), expected, "{options:?}");
        assert!(session.stderr.is_empty(), "{session:?}");
        assert_eq!(session.status, Some(0));
    }
}

#[test]
fn whitespace_around_the_command_and_its_argument_is_ignored() {
    let workspace = Workspace::new("whitespace");
    let spaced = [
        "  .trace   on  ",
        "lab.temp = 35",
        ".trace\toff",
        "lab.temp = 36",
        "  .trace  ",
        "lab.temp = 37",
    ];
    let plain = [
        ".trace on",
        "lab.temp = 35",
        ".trace off",
        "lab.temp = 36",
        ".trace",
        "lab.temp = 37",
    ];
    let spaced = workspace.run(&[], &[&MODEL[..], &spaced[..]].concat());
    let plain = workspace.run(&[], &[&MODEL[..], &plain[..]].concat());
    assert_eq!(spaced, plain);
    assert!(plain.stderr.iter().any(|line| line.starts_with("  in ")));
}

#[test]
fn the_toggle_is_no_step_and_adds_nothing_to_the_saved_program() {
    let toggled = Workspace::new("toggled");
    let untoggled = Workspace::new("untoggled");
    let inputs = [
        &MODEL[..],
        &[
            "x = 1",
            ".trace on",
            ".undo",
            ".trace",
            ".redo",
            ".trace on",
            ".undo",
            ".save first.nuc",
            ".trace off",
            ".clear",
            ".undo",
            ".save second.nuc",
            "lab.temp = 35",
        ][..],
    ]
    .concat();
    let kept: Vec<&str> = inputs
        .iter()
        .copied()
        .filter(|input| !input.starts_with(".trace"))
        .collect();
    let banner = toggled.run(&[], &[]);
    let with = toggled.run(&[], &inputs);
    let without = untoggled.run(&[], &kept);
    let messages: Vec<String> = printed(&with, &banner)
        .into_iter()
        .filter(|line| !line.starts_with("trace "))
        .collect();
    assert_eq!(messages, printed(&without, &banner));
    assert_eq!(with.stderr, without.stderr);
    assert_eq!(with.status, without.status);
    for name in ["first.nuc", "second.nuc"] {
        assert_eq!(toggled.lines(name), untoggled.lines(name), "{name}");
    }
}

#[test]
fn a_trace_line_inside_a_pending_block_is_block_source() {
    let workspace = Workspace::new("pending");
    let trace = workspace.run(
        &[],
        &[
            "if true:",
            "    a = 1",
            ".trace on",
            "",
            ".trace",
            "missing",
        ],
    );
    let undo = workspace.run(
        &[],
        &["if true:", "    a = 1", ".undo", "", ".trace", "missing"],
    );
    assert_eq!(trace, undo);
}

#[test]
fn help_lists_trace_once_after_the_graph_line() {
    let workspace = Workspace::new("help");
    let help = workspace.run(&[], &[".help"]).stdout;
    let trace = help.iter().position(|line| line == TRACE_HELP).unwrap();
    let graph = help
        .iter()
        .position(|line| line.starts_with(".graph "))
        .unwrap();
    assert!(graph < trace, "{help:?}");
    assert_eq!(
        help.iter()
            .filter(|line| line.starts_with(".trace"))
            .count(),
        1
    );
}

#[test]
fn the_documents_show_what_the_binary_prints() {
    let workspace = Workspace::new("documents");
    let help = workspace.run(&[], &[".help"]).stdout;
    let line = help
        .iter()
        .find(|line| line.starts_with(".trace "))
        .unwrap();
    let spec = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    assert!(spec.contains(&format!("`{line}`")), "{line}");

    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let examples = typed_sessions(&reference);
    assert!(!examples.is_empty());
    for example in examples {
        let inputs: Vec<&str> = example.iter().map(|(input, _)| input.as_str()).collect();
        let mut before = workspace.run(&[], &[]);
        for (count, (input, documented)) in example.iter().enumerate() {
            let session = workspace.run(&[], &inputs[..=count]);
            let output = [
                rest(&session.stdout, &before.stdout),
                rest(&session.stderr, &before.stderr),
            ]
            .concat();
            assert_eq!(&output, documented, "{input}");
            before = session;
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
        if session.iter().any(|(input, _)| input.starts_with(".trace")) {
            sessions.push(session);
        }
    }
    sessions
}

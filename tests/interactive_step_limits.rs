use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

const STEPS_HELP: &str = ".steps [N|off]   Set or show the step limit of each input";
const LIMIT_EXCEEDED: &str = "TypeError: Step limit exceeded";
const COUNTING_LOOP: &str = "while n < 100: n = n + 1";
const FILES: [(&str, &str); 6] = [
    ("ok.nuc", "a = 1\nb = a + 1\nb\n"),
    ("syntax.nuc", "a = (\n"),
    ("fails.nuc", "c = 1\nmissing\n"),
    ("loop.nuc", "n = 0\nwhile n < 100: n = n + 1\n"),
    (
        "rooms.nuc",
        "class Room(this.temp)\nevery Room.hot = .temp > 30\nif any Room.hot: throw \"too hot\"\nlab = Room(25)\n",
    ),
    (
        "hot.nuc",
        "class Room(this.temp)\nevery Room.hot = .temp > 30\nif any Room.hot: throw \"too hot\"\nlab = Room(25)\nlab.temp = 35\n",
    ),
];
const ROOMS: [&str; 4] = [
    "class Room(this.temp)",
    "every Room.hot = .temp > 30",
    "if any Room.hot: throw \"too hot\"",
    "lab = Room(25)",
];
const MEASURED: [&str; 7] = [
    "x = 1",
    "y = missing",
    "k = 0; repeat 3: k = k + 1",
    "try:\n    n = 0\n    while n < 5: n = n + 1\ncatch e:\n    e\n",
    ".load ok.nuc",
    ".load loop.nuc",
    ".load hot.nuc",
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Session {
    status: Option<i32>,
    stdout: Vec<String>,
    stderr: Vec<String>,
}

impl Session {
    fn ran_out(&self) -> bool {
        self.stdout
            .iter()
            .chain(&self.stderr)
            .any(|line| line.starts_with(LIMIT_EXCEEDED))
    }

    #[track_caller]
    fn report(&self) -> &[String] {
        let start = self.stdout.len().checked_sub(2).unwrap();
        &self.stdout[start..]
    }
}

struct Workspace(PathBuf);

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-interactive-step-limits-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        for (name, contents) in FILES {
            std::fs::write(root.join(name), contents).unwrap();
        }
        Self(root)
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(name)).ok()
    }

    fn command(&self, options: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nucleoid"));
        command
            .args(options)
            .current_dir(&self.0)
            .env_remove("TERM")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn run(&self, options: &[&str], inputs: &[&str]) -> Session {
        let input: String = inputs.iter().map(|text| format!("{text}\n")).collect();
        let mut child = self
            .command(&[&["--plain"][..], options].concat())
            .stdin(Stdio::piped())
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
        session(&output)
    }

    fn run_file(&self, options: &[&str]) -> Session {
        let output = self.command(options).stdin(Stdio::null()).output().unwrap();
        session(&output)
    }

    fn limited(&self, limit: u64, inputs: &[&str]) -> Session {
        self.run(&["--max-steps", &limit.to_string()], inputs)
    }

    fn transcript(&self, options: &[&str], inputs: &[&str]) -> Vec<Vec<String>> {
        let mut before = self.run(options, &[]);
        let mut entries = Vec::new();
        for count in 1..=inputs.len() {
            let session = self.run(options, &inputs[..count]);
            entries.push(
                [
                    rest(&session.stdout, &before.stdout),
                    rest(&session.stderr, &before.stderr),
                ]
                .concat(),
            );
            before = session;
        }
        entries
    }

    fn cost(&self, input: &str) -> u64 {
        smallest(|limit| !self.limited(limit, &[input]).ran_out())
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("{} stays: {error}", self.0.display());
        }
    }
}

fn session(output: &std::process::Output) -> Session {
    Session {
        status: output.status.code(),
        stdout: lines(&output.stdout),
        stderr: lines(&output.stderr),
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

fn smallest(fits: impl Fn(u64) -> bool) -> u64 {
    let mut high = 1;
    while !fits(high) {
        assert!(high < 1 << 20, "no limit up to {high} fits");
        high *= 2;
    }
    let mut low = high / 2 + 1;
    while low < high {
        let middle = low + (high - low) / 2;
        if fits(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    high
}

fn setting(limit: Option<u64>) -> String {
    limit.map_or_else(
        || "steps off.".to_owned(),
        |limit| format!("steps {limit}."),
    )
}

fn usage(limit: u64, cost: u64) -> String {
    let noun = if limit == 1 { "step" } else { "steps" };
    let ending = if cost > limit { " and ran out" } else { "" };
    format!(
        "Last run spent {} of {limit} {noun}{ending}.",
        cost.min(limit)
    )
}

fn strings(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

#[test]
fn steps_sets_the_limit_of_the_inputs_that_follow_and_off_lifts_it() {
    let workspace = Workspace::new("abstract");
    let inputs = [
        "n = 0",
        ".steps 50",
        COUNTING_LOOP,
        "n",
        ".steps off",
        COUNTING_LOOP,
        "n",
    ];
    for options in [&[][..], &["--max-steps", "5000"], &["--max-steps", "10"]] {
        let banner = workspace.run(options, &[]);
        let session = workspace.run(options, &inputs);
        assert_eq!(session.status, Some(0), "{options:?}");
        assert_eq!(
            rest(&session.stdout, &banner.stdout),
            strings(&["0", "steps 50.", "0", "steps off.", "null", "100"]),
            "{options:?}"
        );
        assert_eq!(
            session.stderr,
            strings(&["TypeError: Step limit exceeded (line 1, column 1)"]),
            "{options:?}"
        );
    }
}

#[test]
fn every_number_that_max_steps_takes_sets_that_limit() {
    let workspace = Workspace::new("numbers");
    let probes = [
        "k = 0",
        "repeat 1: k = k + 1",
        "repeat 2: k = k + 1",
        "repeat 3: k = k + 1",
        "k",
        ".steps",
    ];
    let banner = workspace.run(&[], &[]).stdout.len();
    let unlimited = workspace.run(&[], &probes[..5]);
    assert_ne!(workspace.limited(5, &probes[..5]), unlimited);
    for (number, held) in [
        ("5", "5"),
        ("+5", "5"),
        ("05", "5"),
        ("18446744073709551615", "18446744073709551615"),
    ] {
        let expected = workspace.run(&["--max-steps", number], &probes);
        for command in [
            format!(".steps {number}"),
            format!("  .steps   {number}  "),
            format!(".steps\t{number}"),
        ] {
            let session = workspace.run(&[], &[&[command.as_str()][..], &probes].concat());
            let mut stdout = expected.stdout.clone();
            stdout.insert(banner, format!("steps {held}."));
            assert_eq!(session.stdout, stdout, "{command:?}");
            assert_eq!(session.stderr, expected.stderr, "{command:?}");
            assert_eq!(session.status, expected.status, "{command:?}");
        }
    }
}

#[test]
fn a_bare_steps_reports_the_limit_and_the_last_run() {
    let workspace = Workspace::new("report");
    let assignment = workspace.cost("x = 2");
    let missing = workspace.cost("y = missing");
    let loaded = workspace.cost(".load ok.nuc");
    let failed = workspace.cost(".load fails.nuc");
    let counting = workspace.cost(&format!("n = 0; {COUNTING_LOOP}"));
    assert!(counting > 10);
    let ran_out = || Some(vec![setting(Some(10)), usage(10, counting)]);
    let script: Vec<(&str, Option<Vec<String>>)> = vec![
        (".steps", Some(vec![setting(None)])),
        ("x = 1", None),
        (".steps", Some(vec![setting(None)])),
        (".steps 50", None),
        (".steps", Some(vec![setting(Some(50))])),
        ("x = 2", None),
        (
            ".steps",
            Some(vec![setting(Some(50)), usage(50, assignment)]),
        ),
        (".steps 10", None),
        (
            ".steps",
            Some(vec![setting(Some(10)), usage(50, assignment)]),
        ),
        ("n = 0", None),
        (COUNTING_LOOP, None),
        (".steps", ran_out()),
        ("x = (", None),
        (".steps", ran_out()),
        ("y = missing", None),
        (".steps", Some(vec![setting(Some(10)), usage(10, missing)])),
        (".load ok.nuc", None),
        (".steps", Some(vec![setting(Some(10)), usage(10, loaded)])),
        (".load missing.nuc", None),
        (".steps", Some(vec![setting(Some(10)), usage(10, loaded)])),
        (".load syntax.nuc", None),
        (".steps", Some(vec![setting(Some(10)), usage(10, loaded)])),
        (".load fails.nuc", None),
        (".steps", Some(vec![setting(Some(10)), usage(10, failed)])),
        (".load loop.nuc", None),
        (".steps", ran_out()),
        (".state", None),
        (".steps", ran_out()),
        (".dot", None),
        (".steps", ran_out()),
        (".json on", None),
        (".steps", ran_out()),
        (".json off", None),
        (".help", None),
        (".steps", ran_out()),
        (".save saved.nuc", None),
        (".steps", ran_out()),
        (".clear", None),
        (".steps", ran_out()),
        (".undo", None),
        (".steps", ran_out()),
        (".redo", None),
        (".steps", ran_out()),
        (".steps off", None),
        (".steps", Some(vec![setting(None), usage(10, counting)])),
    ];
    let inputs: Vec<&str> = script.iter().map(|(input, _)| *input).collect();
    let transcript = workspace.transcript(&[], &inputs);
    let mut checked = 0;
    for ((input, expected), printed) in script.iter().zip(&transcript) {
        if let Some(report) = expected {
            assert_eq!(*input, ".steps");
            assert_eq!(printed, report, "{inputs:?}");
            checked += 1;
        }
    }
    assert_eq!(checked, 22);
}

#[test]
fn the_reported_usage_is_what_the_smallest_passing_limit_measures() {
    let workspace = Workspace::new("usage");
    for input in MEASURED {
        let cost = workspace.cost(input);
        let mut limits = vec![1, cost - 1, cost, cost + 1, 2 * cost];
        limits.retain(|limit| *limit > 0);
        limits.dedup();
        for limit in limits {
            let command = format!(".steps {limit}");
            let session = workspace.run(&[], &[&command, input, ".steps"]);
            assert_eq!(
                session.report(),
                [setting(Some(limit)), usage(limit, cost)],
                "{input:?} under {limit}"
            );
            let lifted = workspace.run(&[], &[&command, input, ".steps off", ".steps"]);
            assert_eq!(
                lifted.report(),
                [setting(None), usage(limit, cost)],
                "{input:?} under {limit}"
            );
        }
    }
}

#[test]
fn steps_is_no_step_of_the_history_and_writes_nothing_to_saved_files() {
    let workspace = Workspace::new("history");
    let inputs = [
        "x = 1",
        "x = 2",
        ".undo",
        ".redo",
        ".clear",
        ".undo",
        "y = x + 1",
        ".save first.nuc",
        ".load ok.nuc",
        ".undo",
        ".undo",
        ".redo",
        ".save second.nuc",
        "x",
    ];
    let reference = workspace.run(&[], &inputs);
    let saved = [workspace.read("first.nuc"), workspace.read("second.nuc")];
    assert!(saved.iter().all(Option::is_some));
    for (command, reply) in [(".steps 1000", "steps 1000."), (".steps off", "steps off.")] {
        for at in 0..=inputs.len() {
            let toggled = [&inputs[..at], &[command][..], &inputs[at..]].concat();
            let session = workspace.run(&[], &toggled);
            let mut stdout = session.stdout.clone();
            let position = stdout.iter().position(|line| line == reply).unwrap();
            stdout.remove(position);
            assert_eq!(stdout, reference.stdout, "{command} before input {at}");
            assert_eq!(
                session.stderr, reference.stderr,
                "{command} before input {at}"
            );
            assert_eq!(
                [workspace.read("first.nuc"), workspace.read("second.nuc")],
                saved,
                "{command} before input {at}"
            );
        }
    }
}

#[test]
fn redo_runs_nothing_so_a_lower_limit_does_not_refuse_it() {
    let workspace = Workspace::new("redo");
    let inputs = ["n = 0", COUNTING_LOOP, ".undo", ".steps 5", ".redo", "n"];
    assert!(workspace.limited(5, &inputs[..2]).ran_out());
    let transcript = workspace.transcript(&[], &inputs);
    assert_eq!(transcript[2], [format!("Undid '{COUNTING_LOOP}'.")]);
    assert_eq!(transcript[4], [format!("Redid '{COUNTING_LOOP}'.")]);
    assert_eq!(transcript[5], ["100"]);
}

#[test]
fn a_session_after_a_run_starts_with_the_limit_of_the_run() {
    let workspace = Workspace::new("after-run");
    let cost = smallest(|limit| {
        workspace
            .run_file(&["--max-steps", &limit.to_string(), "loop.nuc"])
            .status
            == Some(0)
    });
    let typed = [".steps", ".steps 50", "while n < 200: n = n + 1", "n"];
    let plain = workspace.run(&["-i", "loop.nuc"], &typed);
    let run = workspace.run_file(&["loop.nuc"]);
    assert_eq!(plain.status, Some(0));
    assert!(plain.stdout.starts_with(&run.stdout));
    assert_eq!(
        plain.stdout[plain.stdout.len() - 3..],
        strings(&["steps off.", "steps 50.", "100"])
    );
    assert_eq!(
        plain.stderr,
        strings(&["TypeError: Step limit exceeded (line 1, column 1)"])
    );
    let file_cost = |file: &str| {
        smallest(|limit| {
            !workspace
                .run_file(&["--max-steps", &limit.to_string(), file])
                .ran_out()
        })
    };
    for (files, report) in [
        (
            ["ok.nuc", "loop.nuc"],
            vec![setting(Some(1000)), usage(1000, cost)],
        ),
        (
            ["fails.nuc", "ok.nuc"],
            vec![setting(Some(1000)), usage(1000, file_cost("fails.nuc"))],
        ),
        (["ok.nuc", "syntax.nuc"], vec![setting(Some(1000))]),
    ] {
        let options = [&["--max-steps", "1000", "-i"][..], &files].concat();
        let session = workspace.run(&options, &[".steps"]);
        let run = workspace.run_file(&[&["--max-steps", "1000"][..], &files].concat());
        assert_eq!(session.status, run.status, "{files:?}");
        assert!(session.stdout.starts_with(&run.stdout), "{files:?}");
        assert!(session.stdout.ends_with(&report), "{files:?}");
    }
    for limit in [cost - 1, cost, cost + 1] {
        let option = limit.to_string();
        let session = workspace.run(
            &["--max-steps", option.as_str(), "-i", "loop.nuc"],
            &[".steps"],
        );
        let run = workspace.run_file(&["--max-steps", option.as_str(), "loop.nuc"]);
        assert_eq!(session.status, run.status, "{limit}");
        assert!(session.stdout.starts_with(&run.stdout), "{limit}");
        assert_eq!(session.stderr, run.stderr, "{limit}");
        assert_eq!(
            session.report(),
            [setting(Some(limit)), usage(limit, cost)],
            "{limit}"
        );
    }
}

#[test]
fn after_steps_each_input_prints_what_it_prints_under_max_steps() {
    let workspace = Workspace::new("oracle");
    let failing =
        "try:\n    n = 0\n    while n < 50: n = n + 1\n    done = true\ncatch e:\n    caught = e\n";
    let sessions: [Vec<&str>; 5] = [
        vec![
            "n = 0",
            COUNTING_LOOP,
            "n",
            "k = 0; repeat 3: k = k + 1",
            "k",
            ".steps",
        ],
        [
            &ROOMS[..],
            &[
                "lab.temp = 35",
                "lab.hot",
                "lab.temp = 20",
                "lab.hot",
                ".steps",
            ],
        ]
        .concat(),
        vec![
            "a = 1",
            "y = missing",
            "assert(a, 2)",
            "x = [1,, 2]",
            failing,
            "done",
            "caught",
            ".steps",
        ],
        vec![
            ".load loop.nuc",
            "n",
            ".load rooms.nuc",
            ".load hot.nuc",
            "lab.temp",
            ".load missing.nuc",
            ".load syntax.nuc",
            ".steps",
        ],
        vec![
            "a = 1",
            "b = a + 1",
            ".clear",
            ".undo",
            "b",
            ".redo",
            "a = 2",
            ".undo",
            ".state",
            ".dot",
            ".json on",
            ".json off",
            ".graph on",
            "n = 0",
            ".graph off",
            ".trace on",
            COUNTING_LOOP,
            ".trace off",
            ".load loop.nuc",
            "n",
            ".steps",
        ],
    ];
    let banner = workspace.run(&[], &[]).stdout.len();
    for inputs in &sessions {
        let unlimited = workspace.run(&[], inputs);
        let middle = inputs.len() / 2;
        let (before, after) = inputs.split_at(middle);
        let prefix = workspace.run(&[], before);
        let mut differs = false;
        let mut fitting = 0;
        for limit in [1, 2, 4, 5, 9, 50, 201, 202, 1000] {
            let option = limit.to_string();
            let options = ["--max-steps", option.as_str()];
            let command = format!(".steps {limit}");
            let reply = setting(Some(limit));
            let limited = workspace.run(&options, inputs);
            differs |= limited.stdout != unlimited.stdout || limited.stderr != unlimited.stderr;

            let set = workspace.run(&[], &[&[command.as_str()][..], inputs].concat());
            let mut stdout = limited.stdout.clone();
            stdout.insert(banner, reply.clone());
            assert_eq!(set.stdout, stdout, "{inputs:?} under {limit}");
            assert_eq!(set.stderr, limited.stderr, "{inputs:?} under {limit}");

            let lifted = workspace.run(&options, &[&[".steps off"][..], inputs].concat());
            let mut stdout = unlimited.stdout.clone();
            stdout.insert(banner, setting(None));
            assert_eq!(lifted.stdout, stdout, "{inputs:?} from {limit}");
            assert_eq!(lifted.stderr, unlimited.stderr, "{inputs:?} from {limit}");

            if workspace.run(&options, before) != prefix {
                continue;
            }
            fitting += 1;
            let changed = [before, &[command.as_str()][..], after].concat();
            let expected = Session {
                status: limited.status,
                stdout: [
                    prefix.stdout.clone(),
                    vec![reply.clone()],
                    rest(&limited.stdout, &prefix.stdout),
                ]
                .concat(),
                stderr: limited.stderr.clone(),
            };
            assert_eq!(
                workspace.run(&[], &changed),
                expected,
                "{inputs:?} at {middle} under {limit}"
            );
            let lifted = [before, &[".steps off"][..], after].concat();
            let expected = Session {
                status: unlimited.status,
                stdout: [
                    prefix.stdout.clone(),
                    vec![setting(None)],
                    rest(&unlimited.stdout, &prefix.stdout),
                ]
                .concat(),
                stderr: unlimited.stderr.clone(),
            };
            assert_eq!(
                workspace.run(&options, &lifted),
                expected,
                "{inputs:?} at {middle} from {limit}"
            );
        }
        assert!(differs, "{inputs:?}");
        assert!(fitting > 0, "{inputs:?}");
    }
}

#[test]
fn help_lists_steps_once_after_the_trace_line() {
    let workspace = Workspace::new("help");
    let help = workspace.run(&[], &[".help"]).stdout;
    let steps = help.iter().position(|line| line == STEPS_HELP).unwrap();
    let trace = help
        .iter()
        .position(|line| line.starts_with(".trace "))
        .unwrap();
    assert!(trace < steps, "{help:?}");
    assert_eq!(
        help.iter()
            .filter(|line| line.starts_with(".steps"))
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
        .find(|line| line.starts_with(".steps "))
        .unwrap();
    let spec = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    assert!(spec.contains(&format!("`{line}`")), "{line}");

    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let examples = typed_sessions(&reference);
    assert!(!examples.is_empty());
    for example in examples {
        let inputs: Vec<&str> = example.iter().map(|(input, _)| input.as_str()).collect();
        let transcript = workspace.transcript(&[], &inputs);
        for ((input, documented), printed) in example.iter().zip(transcript) {
            assert_eq!(&printed, documented, "{input}");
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
        if session.iter().any(|(input, _)| input.starts_with(".steps")) {
            sessions.push(session);
        }
    }
    sessions
}

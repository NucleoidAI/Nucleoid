use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const NOW_HELP: &str = ".now [TIME|off]  Set or show the fixed current time";
const STEPS_HELP: &str = ".steps [N|off]   Set or show the step limit of each input";
const CLEARED: &str = "State cleared.";
const FILES: [(&str, &str); 2] = [
    ("clock.nuc", "loaded = Date.now()\nwhen = Date()\n"),
    ("plain.nuc", "p = 1\nq = p + 1\n"),
];
const TIMES: [&str; 10] = [
    "1700000000000",
    "-1000",
    "+05",
    "2026",
    "2026-12-03T12:00:00Z",
    "2026-12-03 12:00:00",
    "2026-12-03T07:00:00-05:00",
    "1969-12-31T23:59:59.9995Z",
    "-11644473600000",
    "910692730085477",
];
const PREFIXES: [&[&str]; 3] = [
    &[],
    &["x = 1"],
    &[
        "x = 1",
        "y = missing",
        ".load plain.nuc",
        "q",
        "class Room(this.temp)",
    ],
];
const READINGS: [&str; 14] = [
    "Date.now()",
    "stamp = Date()",
    "new Date().getTime()",
    "Date.UTC(2020, 0, 1)",
    "calendar = Date",
    "calendar.now()",
    "base = 1",
    "t = Date.now() + base",
    "base = 2",
    "t",
    ".load clock.nuc",
    "loaded",
    "stamp",
    "Date.now() > 1796385600000",
];
const ORDERS: [&str; 2] = [
    "class Order(this.due)",
    "every Order.late = Date.now() > .due",
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Session {
    status: Option<i32>,
    stdout: Vec<String>,
    stderr: Vec<String>,
}

struct Workspace(PathBuf);

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-interactive-fixed-clock-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        for (name, contents) in FILES {
            std::fs::write(root.join(name), contents).unwrap();
        }
        Self(root)
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap()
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

fn checked_at_millis(millis: i64) -> Option<SystemTime> {
    let offset = Duration::from_millis(millis.unsigned_abs());
    if millis < 0 {
        UNIX_EPOCH.checked_sub(offset)
    } else {
        UNIX_EPOCH.checked_add(offset)
    }
}

fn system_millis() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(elapsed.as_millis()).unwrap()
}

fn reply(reading: &str) -> String {
    format!("now {reading}.")
}

#[test]
fn after_now_each_input_prints_what_it_prints_under_the_now_option() {
    let workspace = Workspace::new("oracle");
    let mut inputs: Vec<String> = Vec::new();
    let mut expected_stdout = Vec::new();
    let mut expected_stderr = Vec::new();
    for (index, time) in TIMES.iter().enumerate() {
        let prefix = PREFIXES[index % PREFIXES.len()];
        let fixed = workspace.run(&[&format!("--now={time}")], &[prefix, &READINGS].concat());
        assert_eq!(fixed.status, Some(0), "{time} {fixed:?}");
        expected_stdout.extend(after_banner(&fixed.stdout));
        expected_stdout.push(CLEARED.to_owned());
        expected_stderr.extend(fixed.stderr);
        inputs.extend(prefix.iter().map(|input| (*input).to_owned()));
        inputs.push(format!(".now {time}"));
        inputs.extend(READINGS.iter().map(|input| (*input).to_owned()));
        inputs.push(".clear".to_owned());
    }
    let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
    let typed = workspace.run(&["--now", "1234"], &inputs);
    assert_eq!(typed.status, Some(0), "{typed:?}");
    assert_eq!(typed.stderr, expected_stderr);
    let mut stdout = after_banner(&typed.stdout);
    for time in TIMES {
        let index = stdout
            .iter()
            .zip(&expected_stdout)
            .position(|(typed, fixed)| typed != fixed)
            .unwrap_or_else(|| panic!("no reply to .now {time} in {stdout:?}"));
        assert_eq!(stdout[index], reply(&expected_stdout[index]), "{time}");
        stdout.remove(index);
    }
    assert_eq!(stdout, expected_stdout);
}

#[test]
fn now_off_returns_the_inputs_that_follow_to_the_system_clock() {
    let workspace = Workspace::new("off");
    let before = system_millis();
    let session = workspace.run(
        &[],
        &[
            ".now",
            ".now 5000",
            "Date.now()",
            ".now off",
            "Date.now()",
            "Date.UTC(2020, 0, 1)",
            ".now off",
            ".now",
        ],
    );
    let after = system_millis();
    assert!(session.stderr.is_empty(), "{session:?}");
    let shown = after_banner(&session.stdout);
    assert_eq!(shown.len(), 8, "{shown:?}");
    assert_eq!(shown[0], "now off.");
    assert_eq!(shown[1], reply(&shown[2]));
    assert_eq!(shown[3], "now off.");
    for reading in &shown[4..6] {
        let millis: i64 = reading.parse().unwrap();
        assert!(
            (before..=after).contains(&millis),
            "{millis} outside {before}..={after}"
        );
    }
    assert_eq!(shown[6..], ["now off.", "now off."]);
}

#[test]
fn a_bare_now_shows_the_setting_that_the_session_started_with() {
    let workspace = Workspace::new("report");
    let started = workspace.run(&["--now=2026-12-03T12:00:00Z"], &[".now", "Date.now()"]);
    let shown = after_banner(&started.stdout);
    assert_eq!(shown, [reply(&shown[1]), shown[1].clone()]);

    let after_run = workspace.run(
        &["-i", "--now=2026-12-03T12:00:00Z", "clock.nuc"],
        &[".now", "loaded", ".now 5000", ".load clock.nuc", "loaded"],
    );
    assert_eq!(after_run.status, Some(0), "{after_run:?}");
    let shown = after_banner(&after_run.stdout);
    assert_eq!(shown.len(), 5, "{shown:?}");
    assert_eq!(shown[0], reply(&shown[1]));
    assert_eq!(shown[2], reply(&shown[4]));
    assert_ne!(shown[1], shown[4]);

    let without = workspace.run(&["-i", "clock.nuc"], &[".now"]);
    assert_eq!(without.status, Some(0), "{without:?}");
    assert_eq!(after_banner(&without.stdout), ["now off."]);
}

#[test]
fn now_is_no_step_of_the_history_and_a_saved_file_reads_the_clock_in_force() {
    let workspace = Workspace::new("history");
    let session = workspace.run(
        &["--now", "1700000000000"],
        &[
            "a = Date.now()",
            ".now 5000",
            ".undo",
            ".now",
            ".redo",
            "a",
            "b = Date.now()",
            ".clear",
            ".now",
            ".undo",
            "b",
            ".save saved.nuc",
        ],
    );
    assert!(session.stderr.is_empty(), "{session:?}");
    let shown = after_banner(&session.stdout);
    assert_eq!(shown.len(), 12, "{shown:?}");
    assert_eq!(shown[2], "Undid 'a = Date.now()'.");
    assert_eq!(shown[4], "Redid 'a = Date.now()'.");
    assert_eq!(shown[7], CLEARED);
    assert_eq!(shown[9], "Undid '.clear'.");
    assert_eq!(shown[11], "Saved 2 inputs to saved.nuc.");
    assert_eq!([&shown[3], &shown[8]], [&shown[1], &shown[1]]);
    assert_eq!(shown[1], reply(&shown[6]));
    assert_eq!(shown[5], shown[0]);
    assert_eq!(shown[10], shown[6]);
    assert_ne!(shown[0], shown[6]);
    assert_eq!(
        workspace.read("saved.nuc").lines().collect::<Vec<_>>(),
        ["a = Date.now()", "b = Date.now()"]
    );

    let replay = workspace.run(&["-i", "--now", "1700000000000", "saved.nuc"], &["a", "b"]);
    assert_eq!(replay.status, Some(0), "{replay:?}");
    assert_eq!(after_banner(&replay.stdout), vec![shown[0].as_str(); 2]);
}

#[test]
fn values_already_read_keep_their_time_and_reevaluated_ones_read_the_time_in_force() {
    let workspace = Workspace::new("reevaluation");
    let typed = workspace.run(
        &["--now=2026-12-03T12:00:00Z"],
        &[
            &ORDERS[..],
            &[
                "o = Order(1796385600000)",
                "o.late",
                "base = 1",
                "t = Date.now() + base",
                ".now 2026-12-05T00:00:00Z",
                "o.late",
                "t",
                "o.due = 1796385600001",
                "o.late",
                "base = 2",
                "t",
            ],
        ]
        .concat(),
    );
    let fixed = workspace.run(
        &["--now=2026-12-05T00:00:00Z"],
        &[
            &ORDERS[..],
            &[
                "o = Order(1796385600001)",
                "o.late",
                "base = 2",
                "t = Date.now() + base",
            ],
        ]
        .concat(),
    );
    assert!(
        typed.stderr.is_empty() && fixed.stderr.is_empty(),
        "{typed:?} {fixed:?}"
    );
    let typed = after_banner(&typed.stdout);
    let fixed = after_banner(&fixed.stdout);
    assert_eq!(typed.len(), 13, "{typed:?}");
    assert_eq!(fixed.len(), 6, "{fixed:?}");
    assert_eq!(typed[7], typed[3]);
    assert_eq!(typed[8], typed[5]);
    assert_eq!(typed[10], fixed[3]);
    assert_eq!(typed[12], fixed[5]);
    assert_ne!(typed[10], typed[3]);
    assert_ne!(typed[12], typed[5]);
}

#[test]
fn now_leaves_the_step_report_as_it_was() {
    let workspace = Workspace::new("steps");
    let session = workspace.run(
        &[],
        &[
            ".steps 50",
            "n = 0",
            "while n < 10: n = n + 1",
            ".steps",
            ".now 5000",
            ".steps",
            ".now off",
            ".steps",
        ],
    );
    assert!(session.stderr.is_empty(), "{session:?}");
    let shown = after_banner(&session.stdout);
    assert_eq!(shown.len(), 11, "{shown:?}");
    let report = &shown[3..5];
    assert!(report[1].starts_with("Last run spent "), "{report:?}");
    assert_eq!(&shown[6..8], report);
    assert_eq!(&shown[9..11], report);
}

#[test]
fn times_that_the_platform_holds_reply_exactly_and_others_change_nothing() {
    let workspace = Workspace::new("range");
    let times = [
        i64::MAX,
        i64::MIN,
        9_007_199_254_740_993,
        -11_644_473_600_001,
        910_692_730_085_478,
    ];
    let mut inputs = vec![".now".to_owned(), "Date.now()".to_owned()];
    for millis in times {
        inputs.extend([
            format!(".now {millis}"),
            "Date.now()".to_owned(),
            ".now".to_owned(),
        ]);
    }
    let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
    let session = workspace.run(&["--now", "1234"], &inputs);
    assert_eq!(session.status, Some(0), "{session:?}");
    let shown = after_banner(&session.stdout);
    let mut current = shown[0].clone();
    let mut reading = shown[1].clone();
    let mut cursor = 2;
    let mut refused = 0;
    for millis in times {
        if checked_at_millis(millis).is_some() {
            let exact = reply(&millis.to_string());
            assert_eq!(shown[cursor], exact, "{millis}");
            assert_eq!(shown[cursor + 2], exact, "{millis}");
            let read = &shown[cursor + 1];
            if millis.unsigned_abs() > 1 << 53 {
                let fixed = workspace.run(&[&format!("--now={millis}")], &["Date.now()"]);
                assert_eq!(after_banner(&fixed.stdout), [read.as_str()], "{millis}");
            } else {
                assert_eq!(exact, reply(read), "{millis}");
            }
            reading.clone_from(read);
            current = exact;
            cursor += 3;
        } else {
            assert_eq!(shown[cursor], reading, "{millis}");
            assert_eq!(shown[cursor + 1], current, "{millis}");
            cursor += 2;
            refused += 1;
        }
    }
    assert_eq!(cursor, shown.len(), "{shown:?}");
    if refused == 0 {
        assert!(session.stderr.is_empty(), "{session:?}");
    }
}

#[test]
fn help_lists_now_once_after_the_steps_line() {
    let workspace = Workspace::new("help");
    let help = workspace.run(&[], &[".help"]).stdout;
    let steps = help.iter().position(|line| line == STEPS_HELP).unwrap();
    let now = help.iter().position(|line| line == NOW_HELP).unwrap();
    assert!(steps < now, "{help:?}");
    assert_eq!(
        help.iter().filter(|line| line.starts_with(".now")).count(),
        1
    );
}

#[test]
fn the_documents_show_what_the_binary_prints() {
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    assert!(specification.contains(&format!("`{NOW_HELP}`")));
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let sessions = typed_sessions(&reference);
    assert!(!sessions.is_empty());
    let workspace = Workspace::new("documents");
    for session in sessions {
        let inputs: Vec<&str> = session.iter().map(|(input, _)| input.as_str()).collect();
        let expected: Vec<String> = session
            .iter()
            .flat_map(|(_, output)| output.iter().cloned())
            .collect();
        let shown = workspace.run(&[], &inputs);
        assert!(shown.stderr.is_empty(), "{inputs:?} {shown:?}");
        assert_eq!(after_banner(&shown.stdout), expected, "{inputs:?}");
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
        if session.iter().any(|(input, _)| input.starts_with(".now")) {
            sessions.push(session);
        }
    }
    sessions
}

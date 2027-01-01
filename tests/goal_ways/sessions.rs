use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

use super::LOAN;

struct Workspace(PathBuf);

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("nucleoid-goal-ways-{label}-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        Self(root)
    }

    fn run(&self, source: &str, options: &[&str]) -> Output {
        std::fs::write(self.0.join("model.nuc"), source).unwrap();
        self.session(&[options, &["model.nuc"]].concat(), "")
    }

    fn session(&self, arguments: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .current_dir(&self.0)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = input.as_bytes().to_vec();
        let writer = thread::spawn(move || drop(stdin.write_all(&input)));
        let output = child.wait_with_output().unwrap();
        writer.join().unwrap();
        output
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

const ASKED: &str = "[[\"loan.income>5000\",\"!loan.defaulted\"],[\"loan.guarantor\"]]";

#[test]
fn a_file_asks_and_leaves_its_model_as_it_was() {
    let workspace = Workspace::new("files");
    let query = "loan.approved |> ways";
    for options in [
        &["--graph"][..],
        &["--state"][..],
        &["--dot"][..],
        &["--check"][..],
        &["--json", "--state"][..],
    ] {
        let asked = workspace.run(&format!("{LOAN}\n{query}\n0"), options);
        let alone = workspace.run(&format!("{LOAN}\n0"), options);
        assert!(asked.status.success(), "{options:?} {asked:?}");
        assert_eq!(asked, alone, "{options:?}");
    }
    let json = workspace.run(&format!("{LOAN}\n{query}"), &["--json"]);
    assert_eq!(stdout_of(&json).trim_end(), ASKED);
    let plain = workspace.run(&format!("{LOAN}\n{query}"), &[]);
    assert_eq!(
        stdout_of(&plain).trim_end(),
        "loan.income>5000,!loan.defaulted,loan.guarantor"
    );
    let stored = workspace.run(&format!("{LOAN}\nneeds = {query}"), &["--graph"]);
    let graph = stdout_of(&stored);
    let lines: Vec<&str> = graph.lines().map(str::trim).collect();
    assert!(
        lines.contains(
            &"reads    loan, loan.approved, loan.eligible, loan.guarantor, loan.income, loan.defaulted"
        ),
        "{graph}"
    );
    let observes = lines
        .iter()
        .find_map(|line| line.strip_prefix("observes "))
        .unwrap();
    let observed: Vec<&str> = observes.trim().split(", ").collect();
    assert!(observed.contains(&"rules(loan.approved)"), "{graph}");
}

#[test]
fn the_step_limit_and_errors_end_a_file() {
    let workspace = Workspace::new("limits");
    let chain: Vec<String> = (1..50)
        .map(|index| format!("s{index} = s{}", index - 1))
        .collect();
    let model = format!("s0 = false\n{}\ns49 |> ways", chain.join("\n"));
    let enough = workspace.run(&model, &["--json", "--max-steps", "1000"]);
    assert_eq!(stdout_of(&enough).trim_end(), "[[\"s0\"]]");
    let short = workspace.run(&model, &["--json", "--max-steps", "70"]);
    assert_eq!(short.status.code(), Some(1));
    assert!(
        stderr_of(&short).contains("Step limit exceeded"),
        "{short:?}"
    );
    let unknown = workspace.run("missing |> ways", &["--error-format", "json"]);
    assert_eq!(unknown.status.code(), Some(1));
    assert!(
        stderr_of(&unknown).contains("missing is not defined"),
        "{unknown:?}"
    );
}

#[test]
fn a_typed_session_asks_changes_and_undoes() {
    let workspace = Workspace::new("typed");
    let session = "a = false
c = 3
b = a or c > 5
needs = b |> ways
needs
c = 9
needs
a = true
.undo
.undo
needs
if c > 1:
    a = c > 2

needs
ways = 1
ways
b |> ways
.undo
(not b |> ways)[0]
.exit
";
    for (options, expected) in [
        (
            &["--plain", "--json"][..],
            "false
3.0
false
[[\"a\"],[\"c>5\"]]
[[\"a\"],[\"c>5\"]]
9.0
[[]]
true
Undid 'a = true'.
Undid 'c = 9'.
[[\"a\"],[\"c>5\"]]
true
[[]]
1.0
1.0
Undid 'ways = 1'.
[\"c>1\",\"c<=2\"]
",
        ),
        (
            &["--plain"][..],
            "false
3
false
a,c>5
a,c>5
9

true
Undid 'a = true'.
Undid 'c = 9'.
a,c>5
true

1
1
Undid 'ways = 1'.
c>1,c<=2
",
        ),
    ] {
        for newline in ["\n", "\r\n"] {
            let output = workspace.session(options, &session.replace('\n', newline));
            assert!(output.status.success(), "{options:?} {output:?}");
            let stdout = stdout_of(&output);
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            assert_eq!(
                stderr_of(&output).trim_end(),
                "TypeError: ways is not an operation (line 1, column 1)",
                "{options:?}"
            );
        }
    }
}

#[test]
fn a_saved_session_replays_its_queries() {
    let workspace = Workspace::new("saved");
    let mut inputs: Vec<&str> = LOAN.lines().collect();
    inputs.extend([
        "needs = loan.approved |> ways",
        "every Loan.missing = .approved |> ways",
        "small = Loan(6000, true, false)",
        "first = (not loan.approved |> ways)[0]",
    ]);
    let query = "[needs, small.missing, first]";
    let saving = workspace.session(
        &["--plain", "--json"],
        &format!("{}\n{query}\n.save saved.nuc\n", inputs.join("\n")),
    );
    assert!(saving.status.success(), "{saving:?}");
    let expected = format!("[{ASKED},[[\"!small.defaulted\"],[\"small.guarantor\"]],[]]");
    let stdout = stdout_of(&saving);
    let mut last = stdout.lines().rev();
    assert_eq!(
        last.next(),
        Some(format!("Saved {} inputs to saved.nuc.", inputs.len()).as_str())
    );
    assert_eq!(last.next(), Some(expected.as_str()));
    let saved = std::fs::read_to_string(workspace.0.join("saved.nuc")).unwrap();
    assert_eq!(saved, format!("{}\n", inputs.join("\n")));
    let loaded = workspace.session(
        &["--plain", "--json"],
        &format!(".load saved.nuc\n{query}\n"),
    );
    assert_eq!(
        stdout_of(&loaded).lines().next_back(),
        Some(expected.as_str())
    );
    let run = workspace.run(&format!("{saved}{query}\n"), &["--json"]);
    assert_eq!(stdout_of(&run).trim_end(), expected);
}

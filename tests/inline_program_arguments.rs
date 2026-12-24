use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const MODEL: &str = "class Room\n$Room.area = $Room.width * $Room.depth";
const MISSING_FILE: &str = "the following required arguments were not provided:\n  <FILE>";
const OPTIONS: &str = "[OPTIONS] [FILE]";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-inline-program-arguments-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn file(&self, name: &str, source: &str) -> &Self {
        std::fs::write(self.root.join(name), source).unwrap();
        self
    }

    fn run(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .current_dir(&self.root)
            .args(arguments)
            .stdin(Stdio::null())
            .output()
            .unwrap()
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

fn usage(arguments: &str) -> String {
    let binary = Path::new(env!("CARGO_BIN_EXE_nucleoid"));
    let name = binary.file_name().and_then(|name| name.to_str()).unwrap();
    format!("Usage: {name} {arguments}")
}

fn usage_error(message: &str, arguments: &str) -> String {
    format!(
        "error: {message}\n\n{}\n\nFor more information, try '--help'.\n",
        usage(arguments)
    )
}

#[track_caller]
fn assert_output(output: &Output, code: i32, stdout: &str, stderr: &str) {
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    assert_eq!(text(&output.stdout), stdout, "{output:?}");
    assert_eq!(text(&output.stderr), stderr, "{output:?}");
}

#[test]
fn inline_texts_run_in_order_in_one_runtime_without_a_session() {
    let workspace = Workspace::new("order");
    assert_output(&workspace.run(&["-e", "1 + 1"]), 0, "2\n", "");
    assert_output(
        &workspace.run(&["-e", "x = 2", "-e", "x * 21"]),
        0,
        "42\n",
        "",
    );
    assert_output(
        &workspace.run(&["--eval", "x = 2", "--eval=x * 21"]),
        0,
        "42\n",
        "",
    );
    assert_output(
        &workspace.run(&["-e", "x * 21", "-e", "x = 2"]),
        1,
        "",
        "-e 1: ReferenceError: x is not defined (line 1, column 1)\n",
    );
}

#[test]
fn inline_texts_run_after_every_file() {
    let workspace = Workspace::new("files");
    workspace
        .file("model.nuc", MODEL)
        .file("scenario.nuc", "r = Room(width=2, depth=3)");
    assert_output(
        &workspace.run(&["model.nuc", "-e", "Room(width=2, depth=3).area"]),
        0,
        "6\n",
        "",
    );
    assert_output(
        &workspace.run(&["-e", "r.area", "model.nuc", "scenario.nuc"]),
        0,
        "6\n",
        "",
    );
    assert_output(
        &workspace.run(&[
            "-e",
            "r.area",
            "--json",
            "model.nuc",
            "-e",
            "r.area * 2",
            "scenario.nuc",
        ]),
        0,
        "12.0\n",
        "",
    );
    assert_output(
        &workspace.run(&["model.nuc", "-e", "Room(width=2, depth=3).area + missing"]),
        1,
        "",
        "-e 1: ReferenceError: missing is not defined (line 1, column 1)\n",
    );
    assert_output(
        &workspace.run(&["scenario.nuc", "-e", "1"]),
        1,
        "",
        "scenario.nuc: ReferenceError: Room is not defined (line 1, column 1)\n",
    );
}

#[test]
fn a_single_inline_text_reports_without_a_name() {
    let workspace = Workspace::new("single");
    assert_output(
        &workspace.run(&["-e", "missing"]),
        1,
        "",
        "ReferenceError: missing is not defined (line 1, column 1)\n",
    );
    assert_output(
        &workspace.run(&["-e", "x = 1\nassert(x, 2)\nx"]),
        1,
        "1\n",
        "assertion failed: expected 2, got 1\n",
    );
    assert_output(
        &workspace.run(&["-e", "x = [1,, 2]"]),
        1,
        "",
        "SyntaxError: Unexpected ',' (line 1, column 10)\n",
    );
}

#[test]
fn every_inline_text_compiles_before_any_runs() {
    let workspace = Workspace::new("compile-first");
    workspace
        .file("fails.nuc", "missing")
        .file("comma.nuc", "x = [1,, 2]");
    let comma = "-e 2: SyntaxError: Unexpected ',' (line 2, column 10)\n";
    for arguments in [
        &["-e", "missing", "-e", "a = 1\nx = [1,, 2]"][..],
        &[
            "--graph",
            "--json",
            "-e",
            "1",
            "-e",
            "a = 1\nx = [1,, 2]",
            "-e",
            "missing",
        ],
    ] {
        assert_output(&workspace.run(arguments), 1, "", comma);
    }
    assert_output(
        &workspace.run(&["fails.nuc", "-e", "a = 1\nx = [1,, 2]"]),
        1,
        "",
        comma.replace("-e 2", "-e 1").as_str(),
    );
    assert_output(
        &workspace.run(&["-e", "x = [1,, 2]", "comma.nuc"]),
        1,
        "",
        "comma.nuc: SyntaxError: Unexpected ',' (line 1, column 10)\n",
    );
    let output = workspace.run(&["-e", "x = [1,, 2]", "absent.nuc"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        text(&output.stderr).starts_with("nucleoid: cannot read absent.nuc: "),
        "{output:?}"
    );
}

#[test]
fn failed_assertions_follow_the_result_in_source_order() {
    let workspace = Workspace::new("assertions");
    workspace.file("first.nuc", "x = 1\nassert(x, 2)\nx");
    assert_output(
        &workspace.run(&[
            "-e",
            "y = x + 1\nassert(y, 5)\ny",
            "first.nuc",
            "-e",
            "assert(y, 3)\ny * 10",
        ]),
        1,
        "20\n",
        "first.nuc: assertion failed: expected 2, got 1\n-e 1: assertion failed: expected 5, got 2\n-e 2: assertion failed: expected 3, got 2\n",
    );
}

#[test]
fn each_inline_text_is_its_own_run() {
    let workspace = Workspace::new("runs");
    assert_output(
        &workspace.run(&["-e", "a = 1\nreturn a\na = 5", "-e", "a + 1"]),
        0,
        "2\n",
        "",
    );
    assert_output(
        &workspace.run(&[
            "--max-steps",
            "3",
            "-e",
            "x = 1\ny = x + 1\ny",
            "-e",
            "z = y + 1\nw = z + 1\nw",
        ]),
        0,
        "4\n",
        "",
    );
    assert_output(
        &workspace.run(&[
            "-e",
            "x = 1",
            "--max-steps",
            "2",
            "-e",
            "y = x + 1\nz = y + 1\nz",
        ]),
        1,
        "",
        "-e 2: TypeError: Step limit exceeded (line 3, column 1)\n",
    );
    assert_output(
        &workspace.run(&[
            "-e",
            "items = []",
            "-e",
            "items.push(1)",
            "-e",
            "items.push(1)\nitems.length",
        ]),
        0,
        "2\n",
        "",
    );
}

#[test]
fn inline_texts_print_the_graph_and_honour_the_clock() {
    let workspace = Workspace::new("graph");
    assert_output(
        &workspace.run(&["--graph", "-e", "x = 1", "-e", "y = x + 1\ny"]),
        0,
        "2\n\nlogic graph (2 nodes)\n  x [variable]\n    updates  y\n  y [variable]\n    reads    x\n",
        "",
    );
    assert_output(
        &workspace.run(&["--now", "1000", "-e", "Date.now()"]),
        0,
        "1000\n",
        "",
    );
}

#[test]
fn an_inline_text_may_begin_with_a_hyphen() {
    let workspace = Workspace::new("hyphen");
    assert_output(&workspace.run(&["-e", "-5 + 2"]), 0, "-3\n", "");
    assert_output(
        &workspace.run(&["-e", "-1", "-e", "--json"]),
        1,
        "",
        "-e 2: ReferenceError: json is not defined (line 1, column 1)\n",
    );
}

#[test]
fn check_takes_inline_texts_alone_or_with_files() {
    let workspace = Workspace::new("check");
    workspace
        .file("fails.nuc", "missing")
        .file("comma.nuc", "x = [1,, 2]");
    assert_output(&workspace.run(&["--check", "-e", "missing"]), 0, "", "");
    assert_output(
        &workspace.run(&["--check", "-e", "x = [1,, 2]"]),
        1,
        "",
        "SyntaxError: Unexpected ',' (line 1, column 10)\n",
    );
    assert_output(
        &workspace.run(&["-e", "missing", "--check", "-e", "x = [1,, 2]"]),
        1,
        "",
        "-e 2: SyntaxError: Unexpected ',' (line 1, column 10)\n",
    );
    assert_output(
        &workspace.run(&["--check", "fails.nuc", "-e", "x = [1,, 2]"]),
        1,
        "",
        "-e 1: SyntaxError: Unexpected ',' (line 1, column 10)\n",
    );
    assert_output(
        &workspace.run(&["--check", "-e", "x = [1,, 2]", "comma.nuc"]),
        1,
        "",
        "comma.nuc: SyntaxError: Unexpected ',' (line 1, column 10)\n",
    );
    assert_output(
        &workspace.run(&["--check", "fails.nuc", "-e", "missing"]),
        0,
        "",
        "",
    );
}

#[test]
fn check_without_a_source_keeps_its_accepted_usage_error() {
    let workspace = Workspace::new("check-usage");
    assert_output(
        &workspace.run(&["--check"]),
        2,
        "",
        &usage_error(MISSING_FILE, "--check <FILE>"),
    );
    assert_output(
        &workspace.run(&["--json", "--check"]),
        2,
        "",
        &usage_error(MISSING_FILE, "--json --check <FILE>"),
    );
}

#[test]
fn help_and_usage_keep_their_accepted_text() {
    let workspace = Workspace::new("help");
    let help = workspace.run(&["--help"]);
    assert!(help.status.success(), "{help:?}");
    let help = text(&help.stdout);
    assert!(help.contains(&usage(OPTIONS)), "{help}");
    assert!(!help.contains("eval"), "{help}");
    assert!(!help.contains("CODE"), "{help}");
    let output = workspace.run(&["-e"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        text(&output.stderr)
            .starts_with("error: a value is required for '--eval <CODE>' but none was supplied"),
        "{output:?}"
    );
}

#[test]
fn an_end_of_options_still_makes_a_hyphen_word_a_file() {
    let workspace = Workspace::new("end-of-options");
    workspace.file("-e", "x = 40\nx");
    assert_output(&workspace.run(&["--", "-e"]), 0, "40\n", "");
    assert_output(&workspace.run(&["-e", "x + 2", "--", "-e"]), 0, "42\n", "");
}

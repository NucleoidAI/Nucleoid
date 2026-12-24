use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MODEL: &str = "class Room\n$Room.area = $Room.width * $Room.depth";
const QUERY: &str = "r = Room(width=2, depth=3)\nr.area";
const OPTIONS: &str = "[OPTIONS] [FILE]";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-multi-file-runs-{label}-{}",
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

#[track_caller]
fn assert_output(output: &Output, code: i32, stdout: &str, stderr: &str) {
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    assert_eq!(text(&output.stdout), stdout, "{output:?}");
    assert_eq!(text(&output.stderr), stderr, "{output:?}");
}

#[test]
fn later_files_see_what_earlier_files_declared() {
    let workspace = Workspace::new("declared");
    workspace
        .file("model.nuc", MODEL)
        .file("scenario.nuc", "r = Room(width=2, depth=3)")
        .file("query.nuc", "r.area");
    assert_output(
        &workspace.run(&["model.nuc", "scenario.nuc", "query.nuc"]),
        0,
        "6\n",
        "",
    );
    assert_output(
        &workspace.run(&["--json", "model.nuc", "scenario.nuc", "query.nuc"]),
        0,
        "6.0\n",
        "",
    );
    assert_output(
        &workspace.run(&["query.nuc", "model.nuc"]),
        1,
        "",
        "query.nuc: ReferenceError: r is not defined (line 1, column 1)\n",
    );
}

#[test]
fn only_the_last_file_prints_its_result_then_the_graph() {
    let workspace = Workspace::new("graph");
    workspace
        .file("first.nuc", "x = 1\nx")
        .file("second.nuc", "y = x + 1\ny");
    assert_output(
        &workspace.run(&["--graph", "first.nuc", "second.nuc"]),
        0,
        "2\n\nlogic graph (2 nodes)\n  x [variable]\n    updates  y\n  y [variable]\n    reads    x\n",
        "",
    );
    assert_output(
        &workspace.run(&["second.nuc", "first.nuc"]),
        1,
        "",
        "second.nuc: ReferenceError: x is not defined (line 1, column 1)\n",
    );
}

#[test]
fn runtime_errors_name_their_file_and_its_own_line() {
    let workspace = Workspace::new("runtime-error");
    workspace
        .file("model.nuc", MODEL)
        .file("query.nuc", &format!("{QUERY} + missing"))
        .file("later.nuc", "x = 1\nassert(x, 2)\nx");
    assert_output(
        &workspace.run(&["model.nuc", "query.nuc", "later.nuc"]),
        1,
        "",
        "query.nuc: ReferenceError: missing is not defined (line 2, column 1)\n",
    );
    assert_output(
        &workspace.run(&["later.nuc", "model.nuc", "query.nuc"]),
        1,
        "",
        "query.nuc: ReferenceError: missing is not defined (line 2, column 1)\n",
    );
}

#[test]
fn every_file_compiles_before_any_runs() {
    let workspace = Workspace::new("compile-first");
    workspace
        .file("fails.nuc", "x = 1\nassert(x, 2)\nmissing")
        .file("comma.nuc", "a = 1\nx = [1,, 2]")
        .file("ok.nuc", "1");
    let comma = "comma.nuc: SyntaxError: Unexpected ',' (line 2, column 10)\n";
    for arguments in [
        &["fails.nuc", "comma.nuc"][..],
        &["ok.nuc", "fails.nuc", "comma.nuc"],
        &["comma.nuc", "fails.nuc"],
        &["--graph", "--json", "ok.nuc", "comma.nuc"],
    ] {
        assert_output(&workspace.run(arguments), 1, "", comma);
    }
    assert_output(
        &workspace.run(&["comma.nuc"]),
        1,
        "",
        "SyntaxError: Unexpected ',' (line 2, column 10)\n",
    );
}

#[test]
fn an_unreadable_file_fails_before_any_runs() {
    let workspace = Workspace::new("unreadable");
    workspace.file("fails.nuc", "missing").file("ok.nuc", "1");
    let output = workspace.run(&["fails.nuc", "absent.nuc", "ok.nuc"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        text(&output.stderr).starts_with("nucleoid: cannot read absent.nuc: "),
        "{output:?}"
    );
    assert_eq!(text(&output.stderr).lines().count(), 1, "{output:?}");
}

#[test]
fn a_top_level_return_ends_only_its_own_file() {
    let workspace = Workspace::new("return");
    workspace
        .file("first.nuc", "a = 1\nreturn a\na = 5")
        .file("second.nuc", "b = a + 1\nb");
    assert_output(&workspace.run(&["first.nuc", "second.nuc"]), 0, "2\n", "");
    assert_output(
        &workspace.run(&["second.nuc", "first.nuc"]),
        1,
        "",
        "second.nuc: ReferenceError: a is not defined (line 1, column 1)\n",
    );
}

#[test]
fn failed_assertions_follow_in_file_order_after_the_result() {
    let workspace = Workspace::new("assertions");
    workspace.file("first.nuc", "x = 1\nassert(x, 2)\nx").file(
        "second.nuc",
        "y = x + 1\nassert(y, 5)\nassert(y, 2)\nassert(y, 3)\ny",
    );
    assert_output(
        &workspace.run(&["first.nuc", "second.nuc"]),
        1,
        "2\n",
        "first.nuc: assertion failed: expected 2, got 1\nsecond.nuc: assertion failed: expected 5, got 2\nsecond.nuc: assertion failed: expected 3, got 2\n",
    );
    assert_output(
        &workspace.run(&["first.nuc"]),
        1,
        "1\n",
        "assertion failed: expected 2, got 1\n",
    );
}

#[test]
fn each_file_counts_its_own_steps() {
    let workspace = Workspace::new("steps");
    workspace
        .file("first.nuc", "x = 1\ny = x + 1\ny")
        .file("second.nuc", "z = y + 1\nw = z + 1\nw");
    assert_output(
        &workspace.run(&["--max-steps", "3", "first.nuc", "second.nuc"]),
        0,
        "4\n",
        "",
    );
    assert_output(
        &workspace.run(&["first.nuc", "--max-steps", "2", "second.nuc"]),
        1,
        "",
        "first.nuc: TypeError: Step limit exceeded (line 3, column 1)\n",
    );
}

#[test]
fn the_same_file_may_run_twice() {
    let workspace = Workspace::new("twice");
    workspace
        .file("start.nuc", "items = []")
        .file("count.nuc", "items.push(1)\nitems.length");
    assert_output(&workspace.run(&["start.nuc", "count.nuc"]), 0, "1\n", "");
    assert_output(
        &workspace.run(&["start.nuc", "count.nuc", "count.nuc", "count.nuc"]),
        0,
        "3\n",
        "",
    );
}

#[test]
fn check_takes_several_files_and_reports_the_first_failure() {
    let workspace = Workspace::new("check");
    workspace
        .file("fails.nuc", "missing")
        .file("comma.nuc", "x = [1,, 2]")
        .file("brace.nuc", "if (true) {");
    assert_output(
        &workspace.run(&["--check", "fails.nuc", "fails.nuc"]),
        0,
        "",
        "",
    );
    assert_output(
        &workspace.run(&["--check", "fails.nuc", "comma.nuc", "brace.nuc"]),
        1,
        "",
        "comma.nuc: SyntaxError: Unexpected ',' (line 1, column 10)\n",
    );
    assert_output(
        &workspace.run(&["fails.nuc", "--check", "comma.nuc"]),
        1,
        "",
        "comma.nuc: SyntaxError: Unexpected ',' (line 1, column 10)\n",
    );
    assert_output(
        &workspace.run(&["--check", "comma.nuc"]),
        1,
        "",
        "SyntaxError: Unexpected ',' (line 1, column 10)\n",
    );
}

#[test]
fn help_and_usage_keep_their_accepted_text() {
    let workspace = Workspace::new("help");
    let help = workspace.run(&["--help"]);
    assert!(help.status.success(), "{help:?}");
    let help = text(&help.stdout);
    assert!(help.contains(&usage(OPTIONS)), "{help}");
    assert!(!help.contains("FILES"), "{help}");
    let output = workspace.run(&["--unknown"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(text(&output.stderr).contains(&usage(OPTIONS)), "{output:?}");
}

#[test]
fn files_may_follow_the_end_of_options_and_unknown_options_stay_usage_errors() {
    let workspace = Workspace::new("options");
    workspace
        .file("first.nuc", "x = 1")
        .file("second.nuc", "x + 1");
    assert_output(
        &workspace.run(&["first.nuc", "--", "second.nuc"]),
        0,
        "2\n",
        "",
    );
    assert_output(
        &workspace.run(&["--json", "--", "first.nuc", "second.nuc"]),
        0,
        "2.0\n",
        "",
    );
    for arguments in [
        &["first.nuc", "second.nuc", "--unknown"][..],
        &["--unknown", "first.nuc", "second.nuc"],
    ] {
        let output = workspace.run(arguments);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        assert!(
            text(&output.stderr).starts_with("error: unexpected argument '--unknown' found"),
            "{output:?}"
        );
    }
}

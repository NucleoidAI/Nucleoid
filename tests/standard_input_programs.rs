use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const MODEL: &str = "class Room\n$Room.area = $Room.width * $Room.depth";
const OPTIONS: &str = "[OPTIONS] [FILE]";
const NONE: &[&str] = &[];
const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const GRAPH: &str =
    "2\n\nlogic graph (2 nodes)\n  x [variable]\n    updates  y\n  y [variable]\n    reads    x\n";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-standard-input-programs-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn file(&self, name: &str, source: impl AsRef<[u8]>) -> &Self {
        std::fs::write(self.root.join(name), source).unwrap();
        self
    }

    fn run(&self, arguments: &[&str], input: impl AsRef<[u8]>) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .current_dir(&self.root)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        if let Err(error) = stdin.write_all(input.as_ref()) {
            assert_eq!(error.kind(), ErrorKind::BrokenPipe, "{error}");
        }
        drop(stdin);
        child.wait_with_output().unwrap()
    }

    #[track_caller]
    fn run_like_a_file(&self, options: &[&str], source: impl AsRef<[u8]>) -> Output {
        self.file("program.nuc", &source);
        let from_file = self.run(&[options, &["program.nuc"]].concat(), "");
        let from_stdin = self.run(&[options, &["--stdin"]].concat(), &source);
        assert_eq!(
            from_stdin.status.code(),
            from_file.status.code(),
            "{options:?} {from_stdin:?} {from_file:?}"
        );
        assert_eq!(from_stdin.stdout, from_file.stdout, "{options:?}");
        assert_eq!(from_stdin.stderr, from_file.stderr, "{options:?}");
        from_stdin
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
fn standard_input_runs_as_a_file_holding_the_same_bytes() {
    let workspace = Workspace::new("file");
    for (source, code, stdout, stderr) in [
        ("x = 2\nx * 21\n", 0, "42\n", ""),
        (
            "missing",
            1,
            "",
            "ReferenceError: missing is not defined (line 1, column 1)\n",
        ),
        (
            "x = 1\nassert(x, 2)\nx",
            1,
            "1\n",
            "assertion failed: expected 2, got 1\n",
        ),
        (
            "y = 1\nx = [1,, 2]",
            1,
            "",
            "SyntaxError: Unexpected ',' (line 2, column 10)\n",
        ),
        ("a = 1\nreturn a\na = 5", 0, "1\n", ""),
        ("items = [1, 2]\nitems.push(3)\nitems", 0, "1,2,3\n", ""),
        ("name = \"héllo 🌿\"\nname", 0, "héllo 🌿\n", ""),
        ("text = \"a\u{0}b\"\ntext.length", 0, "3\n", ""),
    ] {
        assert_output(
            &workspace.run_like_a_file(&[], source),
            code,
            stdout,
            stderr,
        );
    }
    let filler = "# filler line\n".repeat(20_000);
    assert_output(
        &workspace.run_like_a_file(&[], format!("{filler}x = 2\nx * 21")),
        0,
        "42\n",
        "",
    );
}

#[test]
fn standard_input_honours_every_run_option() {
    let workspace = Workspace::new("options");
    let room = format!("{MODEL}\nr = Room(width=2, depth=3)\nr");
    let steps = "x = 1\ny = x + 1\nz = y + 1\nz";
    for (options, source, code, stdout, stderr) in [
        (NONE, room.as_str(), 0, "[object r]\n", ""),
        (
            &["--json"][..],
            room.as_str(),
            0,
            "{\"area\":6.0,\"depth\":3.0,\"id\":\"r\",\"width\":2.0}\n",
            "",
        ),
        (&["--json"][..], "x = 2\nx * 21", 0, "42.0\n", ""),
        (&["--graph"][..], "x = 1\ny = x + 1\ny", 0, GRAPH, ""),
        (&["--max-steps", "4"][..], steps, 0, "3\n", ""),
        (
            &["--max-steps", "3"][..],
            steps,
            1,
            "",
            "TypeError: Step limit exceeded (line 4, column 1)\n",
        ),
        (&["--now", "1000"][..], "Date.now()", 0, "1000\n", ""),
        (
            &["--now=2026-12-03T12:00:00Z"][..],
            "Date.now()",
            0,
            "1796299200000\n",
            "",
        ),
        (&["--plain"][..], "x = 2\nx * 21", 0, "42\n", ""),
        (
            &["--json", "--graph", "--max-steps", "1", "--now", "0"][..],
            "missing",
            1,
            "",
            "ReferenceError: missing is not defined (line 1, column 1)\n",
        ),
    ] {
        assert_output(
            &workspace.run_like_a_file(options, source),
            code,
            stdout,
            stderr,
        );
    }
}

#[test]
fn check_takes_standard_input() {
    let workspace = Workspace::new("check");
    for options in [&["--check"][..], &["--check", "--json", "--graph"]] {
        for source in ["x = 2\nx * 21", "missing", "x = 1\nassert(x, 2)"] {
            assert_output(&workspace.run_like_a_file(options, source), 0, "", "");
        }
        assert_output(
            &workspace.run_like_a_file(options, "y = 1\nx = [1,, 2]"),
            1,
            "",
            "SyntaxError: Unexpected ',' (line 2, column 10)\n",
        );
    }
    assert_output(
        &workspace.run(&["--stdin", "--check"], "x = [1,, 2]"),
        1,
        "",
        "SyntaxError: Unexpected ',' (line 1, column 10)\n",
    );
    assert_output(
        &workspace.run(&["--check"], "x = 1"),
        2,
        "",
        &usage_error(
            "the following required arguments were not provided:\n  <FILE>",
            "--check <FILE>",
        ),
    );
}

#[test]
fn standard_input_runs_after_the_files_and_before_the_inline_texts() {
    let workspace = Workspace::new("order");
    workspace.file("model.nuc", MODEL);
    let scenario = "r = Room(width=2, depth=3)";
    for arguments in [
        &["model.nuc", "--stdin", "-e", "r.area"][..],
        &["-e", "r.area", "--stdin", "model.nuc"],
        &["--stdin", "-e", "r.area", "model.nuc"],
    ] {
        assert_output(&workspace.run(arguments, scenario), 0, "6\n", "");
    }
    assert_output(
        &workspace.run(
            &["--json", "-e", "r.area * 2", "--stdin", "model.nuc"],
            scenario,
        ),
        0,
        "12.0\n",
        "",
    );
    assert_output(
        &workspace.run(&["--stdin", "model.nuc"], "Room(width=2, depth=3).area"),
        0,
        "6\n",
        "",
    );
    assert_output(
        &workspace.run(
            &["--stdin", "model.nuc", "-e", "r = Room(width=2, depth=3)"],
            "r.area",
        ),
        1,
        "",
        "--stdin: ReferenceError: r is not defined (line 1, column 1)\n",
    );
}

#[test]
fn standard_input_is_a_run_of_its_own() {
    let workspace = Workspace::new("runs");
    workspace.file("first.nuc", "x = 1");
    assert_output(
        &workspace.run(&["--stdin", "-e", "a + 1"], "a = 1\nreturn a\na = 5"),
        0,
        "2\n",
        "",
    );
    assert_output(
        &workspace.run(
            &[
                "--max-steps",
                "3",
                "--stdin",
                "-e",
                "z = y + 1\nw = z + 1\nw",
            ],
            "x = 1\ny = x + 1\ny",
        ),
        0,
        "4\n",
        "",
    );
    assert_output(
        &workspace.run(
            &["--max-steps", "2", "--stdin", "first.nuc"],
            "y = x + 1\nz = y + 1\nz",
        ),
        1,
        "",
        "--stdin: TypeError: Step limit exceeded (line 3, column 1)\n",
    );
    assert_output(
        &workspace.run(&["--graph", "--stdin", "-e", "y = x + 1\ny"], "x = 1"),
        0,
        GRAPH,
        "",
    );
    assert_output(
        &workspace.run(
            &["--now", "1000", "--stdin", "-e", "[stamp, Date.now()]"],
            "stamp = Date.now()",
        ),
        0,
        "1000,1000\n",
        "",
    );
}

#[test]
fn with_several_sources_standard_input_is_named_by_its_option() {
    let workspace = Workspace::new("names");
    workspace
        .file("model.nuc", MODEL)
        .file("first.nuc", "x = 1\nassert(x, 2)\nx")
        .file("fails.nuc", "missing");
    assert_output(
        &workspace.run(&["model.nuc", "--stdin"], "missing"),
        1,
        "",
        "--stdin: ReferenceError: missing is not defined (line 1, column 1)\n",
    );
    assert_output(
        &workspace.run(&["--stdin", "-e", "missing"], "x = 1"),
        1,
        "",
        "-e 1: ReferenceError: missing is not defined (line 1, column 1)\n",
    );
    assert_output(
        &workspace.run(
            &["-e", "assert(y, 3)\ny * 10", "first.nuc", "--stdin"],
            "y = x + 1\nassert(y, 5)\ny",
        ),
        1,
        "20\n",
        "first.nuc: assertion failed: expected 2, got 1\n--stdin: assertion failed: expected 5, got 2\n-e 1: assertion failed: expected 3, got 2\n",
    );
}

#[test]
fn every_source_compiles_before_any_runs() {
    let workspace = Workspace::new("compile-first");
    workspace.file("fails.nuc", "missing");
    let comma = "--stdin: SyntaxError: Unexpected ',' (line 2, column 10)\n";
    for arguments in [
        &["fails.nuc", "--stdin"][..],
        &["--stdin", "-e", "missing"],
        &["--graph", "--json", "-e", "1", "--stdin", "fails.nuc"],
        &["--check", "fails.nuc", "--stdin", "-e", "missing"],
    ] {
        assert_output(
            &workspace.run(arguments, "a = 1\nx = [1,, 2]"),
            1,
            "",
            comma,
        );
    }
    assert_output(
        &workspace.run(&["--check", "--stdin", "-e", "x = [1,, 2]"], "missing"),
        1,
        "",
        "-e 1: SyntaxError: Unexpected ',' (line 1, column 10)\n",
    );
    assert_output(
        &workspace.run(
            &["--check", "fails.nuc", "--stdin", "-e", "missing"],
            "missing",
        ),
        0,
        "",
        "",
    );
    let output = workspace.run(&["--stdin", "absent.nuc"], "x = [1,, 2]");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        text(&output.stderr).starts_with("nucleoid: cannot read absent.nuc: "),
        "{output:?}"
    );
}

#[test]
fn standard_input_is_decoded_as_a_file_is() {
    let workspace = Workspace::new("decoding");
    assert_output(&workspace.run_like_a_file(&[], ""), 0, "null\n", "");
    assert_output(
        &workspace.run_like_a_file(&["--json"], "\n\n"),
        0,
        "null\n",
        "",
    );
    assert_output(
        &workspace.run_like_a_file(&["--graph"], ""),
        0,
        "null\n\nlogic graph (0 nodes)\n",
        "",
    );
    assert_output(&workspace.run_like_a_file(&["--check"], ""), 0, "", "");
    assert_output(
        &workspace.run_like_a_file(&[], "x = 2\r\nif x > 1:\r\n    y = x * 21\r\ny\r\n"),
        0,
        "42\n",
        "",
    );
    assert_output(
        &workspace.run_like_a_file(&[], "\u{feff}x = 2\nx * 21"),
        1,
        "",
        "SyntaxError: Unexpected character '\u{feff}' (line 1, column 1)\n",
    );
    let invalid = b"x = \"\xff\"\n";
    workspace.file("invalid.nuc", invalid);
    for options in [NONE, &["--check"]] {
        assert_output(
            &workspace.run(&[options, &["invalid.nuc"]].concat(), ""),
            1,
            "",
            "nucleoid: cannot read invalid.nuc: stream did not contain valid UTF-8\n",
        );
        assert_output(
            &workspace.run(&[options, &["--stdin"]].concat(), invalid),
            1,
            "",
            "nucleoid: cannot read --stdin: stream did not contain valid UTF-8\n",
        );
    }
    assert_output(
        &workspace.run(&["-e", "1", "--stdin"], b"\xff"),
        1,
        "",
        "nucleoid: cannot read --stdin: stream did not contain valid UTF-8\n",
    );
}

#[test]
fn the_flag_takes_no_value_and_may_not_repeat() {
    let workspace = Workspace::new("repeat");
    assert_output(
        &workspace.run(&["--stdin", "--stdin"], "1"),
        2,
        "",
        &usage_error(
            "the argument '--stdin' cannot be used multiple times",
            OPTIONS,
        ),
    );
    let output = workspace.run(&["--stdin=1"], "1");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        text(&output.stderr)
            .starts_with("error: unexpected value '1' for '--stdin' found; no more were expected"),
        "{output:?}"
    );
}

#[test]
fn without_the_flag_a_pipe_still_opens_the_line_repl() {
    let workspace = Workspace::new("repl");
    let session = format!("{BANNER}2\n42\n");
    for arguments in [NONE, &["--plain"]] {
        assert_output(
            &workspace.run(arguments, "x = 2\nx * 21\n"),
            0,
            &session,
            "",
        );
    }
}

#[test]
fn a_hyphen_and_an_escaped_flag_still_name_files() {
    let workspace = Workspace::new("files");
    let output = workspace.run(&["-"], "x = 2\nx * 21");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        text(&output.stderr).starts_with("nucleoid: cannot read -: "),
        "{output:?}"
    );
    workspace.file("-", "y = 40\ny").file("--stdin", "z = 7\nz");
    assert_output(&workspace.run(&["-"], "x = 2\nx * 21"), 0, "40\n", "");
    assert_output(&workspace.run(&["--stdin", "-"], "y + 2"), 0, "42\n", "");
    assert_output(
        &workspace.run(&["--", "--stdin"], "x = 2\nx * 21"),
        0,
        "7\n",
        "",
    );
    assert_output(
        &workspace.run(&["--stdin", "--", "--stdin"], "z * 6"),
        0,
        "42\n",
        "",
    );
}

#[test]
fn help_lists_the_flag_after_check() {
    let workspace = Workspace::new("help");
    let help = workspace.run(&["--help"], "");
    assert!(help.status.success(), "{help:?}");
    let help = text(&help.stdout);
    assert!(help.contains(&usage(OPTIONS)), "{help}");
    let mut lines = help.lines().map(str::trim_start);
    assert!(lines.any(|line| line.starts_with("--check ")), "{help}");
    let (option, description) = lines
        .next()
        .and_then(|line| line.split_once(' '))
        .unwrap_or_else(|| panic!("{help}"));
    assert_eq!(option, "--stdin", "{help}");
    assert_eq!(
        description.trim_start(),
        "Read a program from standard input",
        "{help}"
    );
    assert!(help.lines().all(|line| !line.ends_with('.')), "{help}");
}

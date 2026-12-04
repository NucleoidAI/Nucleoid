use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use nucleoid::{ErrorKind, Runtime};

const HELP: &str = "Check the file's syntax without running it";
const FILE: &str = "{file}";
const COMMA: &str = "SyntaxError: Unexpected ',' (line 2, column 10)\n";
const REQUIRED: &str = "error: the following required arguments were not provided:\n  <FILE>\n";

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str, source: &[u8]) -> Self {
        let path = scratch(label);
        std::fs::write(&path, source).unwrap();
        Self(path)
    }

    fn write(&self, source: &str) {
        std::fs::write(&self.0, source).unwrap();
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for SourceFile {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).unwrap();
    }
}

fn scratch(label: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "nucleoid-command-line-syntax-check-{label}-{}.nuc",
        std::process::id()
    ))
}

fn nucleoid<I, S>(arguments: I) -> Output
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .args(arguments)
        .output()
        .unwrap()
}

fn arranged<'a>(arrangement: &[&'a str], path: &'a Path) -> Vec<&'a OsStr> {
    arrangement
        .iter()
        .map(|argument| {
            if *argument == FILE {
                path.as_os_str()
            } else {
                OsStr::new(*argument)
            }
        })
        .collect()
}

fn checked(path: &Path) -> Output {
    nucleoid([OsStr::new("--check"), path.as_os_str()])
}

fn ran(path: &Path) -> Output {
    nucleoid([path])
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[track_caller]
fn assert_silent(output: &Output, context: &str) {
    assert_eq!(output.status.code(), Some(0), "{context:?} {output:?}");
    assert!(output.stdout.is_empty(), "{context:?} {output:?}");
    assert!(output.stderr.is_empty(), "{context:?} {output:?}");
}

#[track_caller]
fn assert_fails(output: &Output, stderr: &str, context: &str) {
    assert_eq!(output.status.code(), Some(1), "{context:?} {output:?}");
    assert!(output.stdout.is_empty(), "{context:?} {output:?}");
    assert_eq!(text(&output.stderr), stderr, "{context:?}");
}

fn syntax_errors() -> Vec<(String, &'static str)> {
    let targets: Vec<String> = (0..130).map(|index| format!("t{index}")).collect();
    vec![
        ("x = 1\ny = [1,, 2]".into(), COMMA),
        ("x = 1\ny = [1,, 2]\nthrow 'never'".into(), COMMA),
        (
            "total = (1 +".into(),
            "SyntaxError: Unexpected end of input (line 1, column 13)\n",
        ),
        (
            "x = 1\ny = x )".into(),
            "SyntaxError: Unexpected ')' (line 2, column 8)\n",
        ),
        (
            "x = else".into(),
            "SyntaxError: Unexpected keyword 'else' (line 1, column 9)\n",
        ),
        (
            "f(1, 2".into(),
            "SyntaxError: Expected ')' but found end of input (line 1, column 7)\n",
        ),
        (
            "x = 'abc".into(),
            "SyntaxError: Unexpected character ''abc' (line 1, column 5)\n",
        ),
        (
            "x = 'abc\ny = 2".into(),
            "SyntaxError: Unexpected character ''abc\ny = 2' (line 1, column 5)\n",
        ),
        (
            "name = \"open".into(),
            "SyntaxError: Unexpected character '\"open' (line 1, column 8)\n",
        ),
        (
            "x = `open".into(),
            "SyntaxError: Unexpected character '`open' (line 1, column 5)\n",
        ),
        (
            "\u{feff}x = 1".into(),
            "SyntaxError: Unexpected character '\u{feff}' (line 1, column 1)\n",
        ),
        (
            "x = 1\n/* never closed".into(),
            "SyntaxError: Unterminated block comment (line 2, column 1)\n",
        ),
        (
            "function f() { return 1".into(),
            "SyntaxError: Unterminated block (line 1, column 24)\n",
        ),
        (
            "if true:\nx = 1".into(),
            "SyntaxError: Expected an indented block but found identifier 'x' (line 2, column 1)\n",
        ),
        (
            "for v in [1]:\ny = v".into(),
            "SyntaxError: Expected an indented block but found identifier 'y' (line 2, column 1)\n",
        ),
        (
            "if true:\n\tx = (1 +\n".into(),
            "SyntaxError: Unexpected the end of a block (line 3, column 1)\n",
        ),
        (
            format!("x = {}1{}", "(".repeat(65), ")".repeat(65)),
            "SyntaxError: Expressions are nested too deeply (line 1, column 67)\n",
        ),
        (
            format!("{}pass{}", "{ ".repeat(65), " }".repeat(65)),
            "SyntaxError: Statements are nested too deeply (line 1, column 129)\n",
        ),
        (
            format!("x = {}", ["1"; 200].join(" + ")),
            "SyntaxError: Expression has too many operands (line 1, column 521)\n",
        ),
        (
            format!("x = a{}", ".b".repeat(200)),
            "SyntaxError: Expression has too many parts (line 1, column 262)\n",
        ),
        (
            format!("{{{}}} = point", targets.join(", ")),
            "SyntaxError: Destructuring has too many targets (line 1, column 660)\n",
        ),
        (
            "x = f\"}\"".into(),
            "SyntaxError: Single '}' is not allowed in an f-string (line 1, column 7)\n",
        ),
        (
            "x = f\"{y\"".into(),
            "SyntaxError: Unterminated f-string expression (line 1, column 7)\n",
        ),
        (
            "a = 1\nx = \"${a b}\"".into(),
            "SyntaxError: Unexpected identifier 'b' in template expression (line 2, column 10)\n",
        ),
        (
            "x = 1\ny = x@foo".into(),
            "SyntaxError: Expected a non-negative integer, 'first', 'last', or 'previous' after '@' (line 2, column 7)\n",
        ),
        (
            "class Order(total):\n    this.total = total\nif every Order.total > 100:\n    all Order.vip = true".into(),
            "SyntaxError: Use all instead of every inside if (line 3, column 4)\n",
        ),
        (
            "enum Color: RED, RED".into(),
            "SyntaxError: Enum 'Color' already has member 'RED' (line 1, column 18)\n",
        ),
        (
            "def f(...a, b):\n    return a".into(),
            "SyntaxError: Rest parameter must be last (line 1, column 13)\n",
        ),
        (
            "assert: 1, 2, 3".into(),
            "SyntaxError: Assertion statements expect exactly two arguments (line 1, column 13)\n",
        ),
        (
            "1 += 2".into(),
            "SyntaxError: Invalid compound assignment target (line 1, column 3)\n",
        ),
        (
            "x = a.".into(),
            "SyntaxError: Expected a property but found end of input (line 1, column 7)\n",
        ),
        (
            "s = \"\u{e9}\u{e9}\"; t = [1,, 2]".into(),
            "SyntaxError: Unexpected ',' (line 1, column 20)\n",
        ),
        (
            "x = 1\ny = x |> foo".into(),
            "TypeError: foo is not an operation\n",
        ),
    ]
}

#[test]
fn files_that_parse_pass_silently_even_when_their_runs_fail() {
    let file = SourceFile::new("parses", b"");
    for (source, code, stdout, stderr) in [
        ("x = 1\ny = x + 1\ny", 0, "2\n", ""),
        ("", 0, "null\n", ""),
        (
            "# hash comment\n// line comment\n/* block\ncomment */\n",
            0,
            "null\n",
            "",
        ),
        (
            "x = 1\nmissing + 1",
            1,
            "",
            "ReferenceError: missing is not defined (line 2, column 1)\n",
        ),
        ("throw 'boom'", 1, "", "boom (line 1, column 1)\n"),
        (
            "x = 1\nassert(x, 2)\nx",
            1,
            "1\n",
            "assertion failed: expected 2, got 1\n",
        ),
        (
            "pair = [1, 2]\n[a, b] = pair",
            1,
            "",
            "SyntaxError: Cannot assign to [a,b] (line 2, column 1)\n",
        ),
        (
            "enum Status: PENDING",
            1,
            "",
            "ReferenceError: enum is not defined (line 1, column 1)\n",
        ),
        (
            "n = 0\nwhile true:\n    n = n + 1",
            1,
            "",
            "TypeError: Loop did not terminate (line 2, column 1)\n",
        ),
    ] {
        for newline in ["\n", "\r\n"] {
            let source = source.replace('\n', newline);
            file.write(&source);
            assert_eq!(Runtime::check(&source), Ok(()), "{source:?}");
            assert_silent(&checked(file.path()), &source);
            let output = ran(file.path());
            assert_eq!(output.status.code(), Some(code), "{source:?} {output:?}");
            assert_eq!(text(&output.stdout), stdout, "{source:?}");
            assert_eq!(text(&output.stderr), stderr, "{source:?}");
        }
    }
    file.write("r = /a(/");
    assert_silent(&checked(file.path()), "regex");
    let output = ran(file.path());
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        text(&output.stderr).starts_with("SyntaxError: Invalid regular expression: "),
        "{output:?}"
    );
}

#[test]
fn long_programs_are_checked_whole() {
    let mut source: String = (0..2_000)
        .map(|index| format!("v{index} = {index}\n"))
        .collect();
    let file = SourceFile::new("long", source.as_bytes());
    assert_eq!(Runtime::check(&source), Ok(()));
    assert_silent(&checked(file.path()), "long");
    source.push_str("v2000 = [1,, 2]\n");
    file.write(&source);
    let stderr = "SyntaxError: Unexpected ',' (line 2001, column 14)\n";
    assert_eq!(
        format!("{}\n", Runtime::check(&source).unwrap_err()),
        stderr
    );
    assert_fails(&checked(file.path()), stderr, "long");
    assert_fails(&ran(file.path()), stderr, "long");
}

#[test]
fn files_that_do_not_parse_fail_with_exactly_what_a_run_prints() {
    let file = SourceFile::new("errors", b"");
    for (source, stderr) in syntax_errors() {
        file.write(&source);
        let error = Runtime::check(&source).unwrap_err();
        assert_eq!(format!("{error}\n"), stderr, "{source:?}");
        assert!(stderr.starts_with(error.kind().as_str()), "{source:?}");
        assert_fails(&checked(file.path()), stderr, &source);
        assert_fails(&ran(file.path()), stderr, &source);
        let crlf = source.replace('\n', "\r\n");
        file.write(&crlf);
        let crlf_stderr = format!("{}\n", Runtime::check(&crlf).unwrap_err());
        assert_fails(&checked(file.path()), &crlf_stderr, &crlf);
        assert_fails(&ran(file.path()), &crlf_stderr, &crlf);
    }
    let error = Runtime::check("x = 1\ny = x |> foo").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.position(), None);
}

#[test]
fn unreadable_files_fail_exactly_as_a_run_does() {
    let missing = scratch("missing");
    assert!(!missing.exists(), "{missing:?}");
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let invalid = SourceFile::new("invalid-utf8", b"x = \xff\xfe\n");
    for path in [missing.as_path(), directory.as_path(), invalid.path()] {
        let output = ran(path);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        let prefix = format!("nucleoid: cannot read {}: ", path.display());
        assert!(text(&output.stderr).starts_with(&prefix), "{output:?}");
        assert_fails(&checked(path), text(&output.stderr), &prefix);
        assert_fails(
            &nucleoid([path.as_os_str(), OsStr::new("--check")]),
            text(&output.stderr),
            &prefix,
        );
    }
    assert_eq!(
        text(&checked(invalid.path()).stderr),
        format!(
            "nucleoid: cannot read {}: stream did not contain valid UTF-8\n",
            invalid.path().display()
        )
    );
}

#[test]
fn check_needs_a_file_and_never_opens_an_interpreter() {
    for options in [
        &["--check"][..],
        &["--check", "--plain"],
        &["--json", "--check"],
        &["--check", "--graph", "--max-steps", "1", "--now", "0"],
    ] {
        let output = nucleoid(options);
        assert_eq!(output.status.code(), Some(2), "{options:?} {output:?}");
        assert!(output.stdout.is_empty(), "{options:?} {output:?}");
        assert!(
            text(&output.stderr).starts_with(REQUIRED),
            "{options:?} {output:?}"
        );
    }
}

#[test]
fn check_goes_before_or_after_the_file_and_run_options_change_nothing() {
    let valid = SourceFile::new("valid", b"x = 1\ny = x + 1\ny");
    let invalid = SourceFile::new("invalid", b"x = 1\ny = [1,, 2]");
    for arrangement in [
        &["--check", FILE][..],
        &[FILE, "--check"],
        &["--check", "--json", FILE],
        &["--graph", "--check", FILE],
        &["--check", "--plain", FILE],
        &["--check", "--max-steps", "1", FILE],
        &[FILE, "--max-steps=1", "--check"],
        &["--now", "0", "--check", FILE],
        &["--check", "--now=2026-12-03T12:00:00Z", FILE],
        &[
            "--json",
            "--graph",
            "--plain",
            "--max-steps",
            "1",
            "--now",
            "-1000",
            "--check",
            FILE,
        ],
    ] {
        assert_silent(
            &nucleoid(arranged(arrangement, valid.path())),
            &format!("{arrangement:?}"),
        );
        assert_fails(
            &nucleoid(arranged(arrangement, invalid.path())),
            COMMA,
            &format!("{arrangement:?}"),
        );
    }
    let output = nucleoid(arranged(&["--max-steps", "1", FILE], valid.path()));
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        text(&output.stderr),
        "TypeError: Step limit exceeded (line 2, column 1)\n"
    );
    let output = nucleoid(arranged(&["--json", FILE], valid.path()));
    assert_eq!(text(&output.stdout), "2.0\n", "{output:?}");
    assert_fails(
        &nucleoid(arranged(&["--json", "--graph", FILE], invalid.path())),
        COMMA,
        "run",
    );
}

#[test]
fn invalid_command_lines_with_check_fail_with_usage_errors() {
    let file = SourceFile::new("usage", b"x = 1");
    for (arrangement, first_line) in [
        (
            &["--check", "--check", FILE][..],
            "error: the argument '--check' cannot be used multiple times",
        ),
        (
            &["--check=true", FILE][..],
            "error: unexpected value 'true' for '--check' found; no more were expected",
        ),
        (
            &["--check", "--max-steps", "0", FILE][..],
            "error: invalid value '0' for '--max-steps <N>': number would be zero for non-zero type",
        ),
        (
            &["--check", "--now", "soon", FILE][..],
            "error: invalid value 'soon' for '--now <TIME>': expected milliseconds since the Unix epoch or a date",
        ),
    ] {
        let output = nucleoid(arranged(arrangement, file.path()));
        assert_eq!(output.status.code(), Some(2), "{arrangement:?} {output:?}");
        assert!(output.stdout.is_empty(), "{arrangement:?} {output:?}");
        assert_eq!(
            text(&output.stderr).lines().next(),
            Some(first_line),
            "{arrangement:?}"
        );
    }
}

#[test]
fn help_lists_check_without_a_trailing_period() {
    let help = nucleoid(["--help"]);
    assert!(help.status.success(), "{help:?}");
    let help = text(&help.stdout);
    let mut lines = help.lines().map(str::trim_start);
    assert!(lines.any(|line| line.starts_with("--now <TIME>")), "{help}");
    let (option, description) = lines
        .next()
        .and_then(|line| line.split_once(' '))
        .unwrap_or_else(|| panic!("{help}"));
    assert_eq!(option, "--check", "{help}");
    assert_eq!(description.trim_start(), HELP, "{help}");
    assert!(help.lines().all(|line| !line.ends_with('.')), "{help}");
}

#[test]
fn help_and_version_keep_their_meaning_beside_check() {
    let file = SourceFile::new("help-version", b"x = [1,, 2]");
    let help = nucleoid(["--help"]);
    let version = nucleoid(["--version"]);
    for alone in [&help, &version] {
        assert_eq!(alone.status.code(), Some(0), "{alone:?}");
        assert!(!alone.stdout.is_empty(), "{alone:?}");
    }
    for (arrangement, alone) in [
        (&["--check", "--help"][..], &help),
        (&["--help", "--check"][..], &help),
        (&[FILE, "--check", "--help"][..], &help),
        (&["--check", "--version"][..], &version),
        (&["--version", "--check"][..], &version),
        (&[FILE, "--check", "--version"][..], &version),
    ] {
        let output = nucleoid(arranged(arrangement, file.path()));
        assert_eq!(output.status.code(), Some(0), "{arrangement:?} {output:?}");
        assert_eq!(output.stdout, alone.stdout, "{arrangement:?}");
        assert_eq!(output.stderr, alone.stderr, "{arrangement:?}");
    }
}

#[test]
fn nothing_runs_so_nothing_is_printed() {
    let file = SourceFile::new("prints", b"a = 1\nb = a + 1\nb");
    let output = nucleoid(arranged(&["--graph", FILE], file.path()));
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        text(&output.stdout),
        "2\n\nlogic graph (2 nodes)\n  a [variable]\n    updates  b\n  b [variable]\n    reads    a\n"
    );
    for arrangement in [
        &["--check", FILE][..],
        &["--check", "--graph", FILE],
        &["--check", "--json", "--graph", FILE],
    ] {
        assert_silent(
            &nucleoid(arranged(arrangement, file.path())),
            &format!("{arrangement:?}"),
        );
    }
}

#[test]
fn programs_whose_runs_would_take_hours_are_checked_at_once() {
    let source = "i = 0\nwhile i < 100000:\n    j = 0\n    while j < 100000:\n        j = j + 1\n    i = i + 1\ni";
    assert_eq!(Runtime::check(source), Ok(()));
    let file = SourceFile::new("hours", source.as_bytes());
    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .arg("--check")
        .arg(file.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("--check ran the program instead of only parsing it");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_silent(&child.wait_with_output().unwrap(), "hours");
}

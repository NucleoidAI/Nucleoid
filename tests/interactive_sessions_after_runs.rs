use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;

const OPTIONS: &str = "[OPTIONS] [FILE]";
const NONE: &[&str] = &[];
const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const HELP: &str = "Open the interactive session after running the program";
const MODEL: &str =
    "class Room\n$Room.area = $Room.width * $Room.depth\nr = Room(width=2, depth=3)\nr.area";
const QUERIES: &str = "6 * 7\n\"done\"\nundeclared\n.json\n[1, 2]\n.help\n";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-interactive-sessions-after-runs-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let workspace = Self { root };
        workspace
            .file("model.nuc", MODEL)
            .file("ok.nuc", "x = 41\nx + 1")
            .file("assert.nuc", "a = 1\nassert(a, 2)\na")
            .file("syntax.nuc", "y = 1\nx = [1,, 2]")
            .file("first.nuc", "total = 10\ntotal")
            .file("fails.nuc", "c = 3\nmissing")
            .file("leaks.nuc", "a = 1\nassert(a, 2)\nmissing")
            .file("circular.nuc", "item = {}\nitem.self = item\nitem")
            .file("steps.nuc", "a = 1\nb = 2\nc = 3\nd = 4")
            .file("limits.nuc", "a = 1\nassert(a, 2)\nb = 2\nc = 3\nd = 4");
        workspace
    }

    fn file(&self, name: &str, source: &str) -> &Self {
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
        let input = input.as_ref().to_vec();
        let writer = thread::spawn(move || {
            if let Err(error) = stdin.write_all(&input) {
                assert_eq!(error.kind(), ErrorKind::BrokenPipe, "{error}");
            }
        });
        let output = child.wait_with_output().unwrap();
        writer.join().unwrap();
        output
    }

    #[track_caller]
    fn run_then_session(&self, options: &[&str], sources: &[&str], input: &str) -> Output {
        let interactive = self.run(&[&["-i"], options, sources].concat(), input);
        let run = self.run(&[options, sources].concat(), input);
        let session = self.run(options, input);
        let code = if run.status.success() {
            session.status.code()
        } else {
            run.status.code()
        };
        let context = format!("{options:?} {sources:?} {interactive:?} {run:?} {session:?}");
        assert_eq!(interactive.status.code(), code, "{context}");
        assert_eq!(
            interactive.stdout,
            [run.stdout, session.stdout].concat(),
            "{context}"
        );
        assert_eq!(
            interactive.stderr,
            [run.stderr, session.stderr].concat(),
            "{context}"
        );
        interactive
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

fn unexpected(argument: &str) -> String {
    usage_error(
        &format!(
            "unexpected argument '{argument}' found\n\n  tip: to pass '{argument}' as a value, use '-- {argument}'"
        ),
        OPTIONS,
    )
}

#[track_caller]
fn assert_output(output: &Output, code: i32, stdout: &str, stderr: &str) {
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    assert_eq!(text(&output.stdout), stdout, "{output:?}");
    assert_eq!(text(&output.stderr), stderr, "{output:?}");
}

#[test]
fn the_session_reads_and_extends_the_programs_state() {
    let workspace = Workspace::new("state");
    let input = "r.area\nr.width = 5\nr.area\ns = Room(width=1, depth=4)\ns.area\n";
    let session = format!(
        "6\n{BANNER}6\n5\n15\n{{\"area\":4.0,\"depth\":4.0,\"id\":\"s\",\"width\":1.0}}\n4\n"
    );
    for arguments in [
        &["-i", "model.nuc"][..],
        &["model.nuc", "-i"],
        &["--interactive", "model.nuc"],
        &["model.nuc", "--interactive"],
        &["-i", "--plain", "model.nuc"],
    ] {
        assert_output(&workspace.run(arguments, input), 0, &session, "");
    }
}

#[test]
fn the_output_is_the_run_followed_by_the_session() {
    let workspace = Workspace::new("order");
    for (options, sources) in [
        (NONE, &["ok.nuc"][..]),
        (NONE, &["model.nuc", "ok.nuc"]),
        (&["--json"], &["model.nuc"]),
        (&["--plain"], &["ok.nuc"]),
        (&["--now", "0"], &["-e", "Date.now()"]),
        (&["--max-steps", "50"], &["model.nuc", "-e", "r.area * 2"]),
        (NONE, &["assert.nuc"]),
        (NONE, &["first.nuc", "assert.nuc"]),
        (NONE, &["syntax.nuc"]),
        (NONE, &["first.nuc", "syntax.nuc"]),
        (NONE, &["missing.nuc"]),
        (NONE, &["first.nuc", "fails.nuc", "-e", "1"]),
        (NONE, &["leaks.nuc"]),
        (NONE, &["assert.nuc", "leaks.nuc"]),
        (&["--json"], &["circular.nuc"]),
        (&["--json"], &["assert.nuc", "circular.nuc"]),
        (&["--max-steps", "3"], &["steps.nuc"]),
        (&["--max-steps", "3"], &["limits.nuc"]),
    ] {
        workspace.run_then_session(options, sources, QUERIES);
    }
    let output = workspace.run_then_session(NONE, &["ok.nuc"], QUERIES);
    let stdout = text(&output.stdout);
    assert!(
        stdout.starts_with(&format!("42\n{BANNER}42\ndone\njson on.\n")),
        "{stdout}"
    );
}

#[test]
fn every_source_kind_runs_before_the_session() {
    let workspace = Workspace::new("sources");
    workspace.file("bonus.nuc", "bonus = total + 5\nbonus");
    assert_output(
        &workspace.run(&["-i", "-e", "x = 2", "-e", "y = x * 3"], "x + y\n"),
        0,
        &format!("6\n{BANNER}8\n"),
        "",
    );
    assert_output(
        &workspace.run(&["-i", "first.nuc", "bonus.nuc"], "bonus * 2\n"),
        0,
        &format!("15\n{BANNER}30\n"),
        "",
    );
    assert_output(
        &workspace.run(
            &["-e", "bonus - total", "first.nuc", "-i", "bonus.nuc"],
            "total = 20\nbonus\nundeclared\n",
        ),
        0,
        &format!("5\n{BANNER}20\n25\n"),
        "ReferenceError: undeclared is not defined (line 1, column 1)\n",
    );
}

#[test]
fn a_failed_run_still_opens_the_session() {
    let workspace = Workspace::new("failures");
    assert_output(
        &workspace.run(&["-i", "assert.nuc"], "a + 1\n"),
        1,
        &format!("1\n{BANNER}2\n"),
        "assertion failed: expected 2, got 1\n",
    );
    assert_output(
        &workspace.run(&["-i", "--json", "circular.nuc"], "item.self == item\n"),
        1,
        &format!("{BANNER}true\n"),
        "TypeError: Converting circular structure to JSON\n",
    );
    assert_output(
        &workspace.run(
            &["-i", "first.nuc", "fails.nuc", "-e", "after = 1"],
            "total\nc\nafter\n",
        ),
        1,
        &format!("{BANNER}10\n"),
        "fails.nuc: ReferenceError: missing is not defined (line 2, column 1)\nReferenceError: c is not defined (line 1, column 1)\nReferenceError: after is not defined (line 1, column 1)\n",
    );
    assert_output(
        &workspace.run(&["-i", "first.nuc", "leaks.nuc"], "total\na\n6 * 7\n"),
        1,
        &format!("{BANNER}10\n42\n"),
        "leaks.nuc: ReferenceError: missing is not defined (line 3, column 1)\nReferenceError: a is not defined (line 1, column 1)\n",
    );
    assert_output(
        &workspace.run(
            &["-i", "--max-steps", "3", "first.nuc", "steps.nuc"],
            "total\na\n",
        ),
        1,
        &format!("{BANNER}10\n"),
        "steps.nuc: TypeError: Step limit exceeded (line 4, column 1)\nReferenceError: a is not defined (line 1, column 1)\n",
    );
    assert_output(
        &workspace.run(&["-i", "first.nuc", "syntax.nuc"], "total\n"),
        1,
        BANNER,
        "syntax.nuc: SyntaxError: Unexpected ',' (line 2, column 10)\nReferenceError: total is not defined (line 1, column 1)\n",
    );
    let output = workspace.run(&["-i", "first.nuc", "missing.nuc"], "total\n6 * 7\n");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(text(&output.stdout), format!("{BANNER}42\n"), "{output:?}");
    let stderr = text(&output.stderr);
    assert!(
        stderr.starts_with("nucleoid: cannot read missing.nuc: "),
        "{output:?}"
    );
    assert!(
        stderr.ends_with("\nReferenceError: total is not defined (line 1, column 1)\n"),
        "{output:?}"
    );
    assert_eq!(stderr.lines().count(), 2, "{output:?}");
}

#[test]
fn the_runs_failure_carries_through_the_sessions_end() {
    let workspace = Workspace::new("status");
    for (sources, input, code) in [
        (&["ok.nuc"][..], "", 0),
        (&["ok.nuc"], ".exit\n", 0),
        (&["ok.nuc"], ".quit\n", 0),
        (&["ok.nuc"], "undeclared\nx = (\n", 0),
        (&["assert.nuc"], "", 1),
        (&["assert.nuc"], ".exit\n", 1),
        (&["assert.nuc"], "assert(a, 1)\n.quit\n", 1),
        (&["fails.nuc"], ".exit\n", 1),
        (&["syntax.nuc"], ".exit\n", 1),
        (&["missing.nuc"], ".exit\n", 1),
    ] {
        let output = workspace.run(&[&["-i"], sources].concat(), input);
        assert_eq!(output.status.code(), Some(code), "{sources:?} {output:?}");
    }
    assert_output(
        &workspace.run(&["-i", "ok.nuc"], "1\n.exit\n2\n"),
        0,
        &format!("42\n{BANNER}1\n"),
        "",
    );
    assert_output(
        &workspace.run(&["-i", "ok.nuc"], b"x\n\xff\nx\n"),
        1,
        &format!("42\n{BANNER}41\n"),
        "nucleoid: interactive input failed: stream did not contain valid UTF-8\n",
    );
}

#[test]
fn the_session_starts_from_the_run_options() {
    let workspace = Workspace::new("options");
    assert_output(
        &workspace.run(&["-i", "--json", "ok.nuc"], "6 * 7\n.json\n6 * 7\n"),
        0,
        &format!("42.0\n{BANNER}42.0\njson off.\n42\n"),
        "",
    );
    assert_output(
        &workspace.run(
            &["-i", "--graph", "first.nuc"],
            "bonus = total + 5\n.graph\nbonus\n",
        ),
        0,
        &format!(
            "10\n\nlogic graph (1 nodes)\n  total [variable]\n{BANNER}15\n\nlogic graph (2 nodes)\n  total [variable]\n    updates  bonus\n  bonus [variable]\n    reads    total\ngraph off.\n15\n"
        ),
        "",
    );
    assert_output(
        &workspace.run(
            &["-i", "--max-steps", "2", "ok.nuc"],
            "n = 1\nm = n + 1; k = m + 1; j = k + 1\n.clear\nx\nv = 1; w = 2; z = 3\n",
        ),
        0,
        &format!("42\n{BANNER}1\nState cleared.\n"),
        "TypeError: Step limit exceeded (line 1, column 23)\nReferenceError: x is not defined (line 1, column 1)\nTypeError: Step limit exceeded (line 1, column 15)\n",
    );
    assert_output(
        &workspace.run(
            &["-i", "--now", "1000", "-e", "start = Date.now()"],
            "Date.now() - start\n",
        ),
        0,
        &format!("1000\n{BANNER}0\n"),
        "",
    );
}

#[test]
fn without_a_source_the_flag_opens_the_bare_session() {
    let workspace = Workspace::new("bare");
    let input = "x = 2\nx * 21\nundeclared\n.json\nx\n.graph\nx\n.help\n";
    for options in [
        NONE,
        &["--plain"],
        &["--json"],
        &["--graph"],
        &["--json", "--graph", "--plain"],
        &["--max-steps", "1"],
        &["--now", "0"],
    ] {
        let bare = workspace.run(options, input);
        assert!(text(&bare.stdout).starts_with(BANNER), "{bare:?}");
        for flag in ["-i", "--interactive"] {
            for arguments in [[&[flag], options].concat(), [options, &[flag]].concat()] {
                let output = workspace.run(&arguments, input);
                assert_eq!(output.status.code(), bare.status.code(), "{arguments:?}");
                assert_eq!(output.stdout, bare.stdout, "{arguments:?}");
                assert_eq!(output.stderr, bare.stderr, "{arguments:?}");
            }
        }
    }
}

#[test]
fn the_flag_conflicts_with_check_and_stdin() {
    let workspace = Workspace::new("conflicts");
    let conflict = |first: &str, second: &str, file: &str| {
        usage_error(
            &format!("the argument '{first}' cannot be used with '{second}'"),
            &format!("{first} {file}"),
        )
    };
    let input = "x = 1\nx\n";
    for (arguments, stderr) in [
        (
            &["-i", "--check", "ok.nuc"][..],
            conflict("--interactive", "--check", "<FILE>"),
        ),
        (
            &["--check", "ok.nuc", "--interactive"],
            conflict("--check", "--interactive", "<FILE>"),
        ),
        (
            &["-i", "--check"],
            conflict("--interactive", "--check", "[FILE]"),
        ),
        (
            &["-i", "--stdin"],
            conflict("--interactive", "--stdin", "[FILE]"),
        ),
        (
            &["--stdin", "-i"],
            conflict("--stdin", "--interactive", "[FILE]"),
        ),
        (
            &["-i", "--stdin", "-e", "x"],
            conflict("--interactive", "--stdin", "[FILE]"),
        ),
    ] {
        assert_output(&workspace.run(arguments, input), 2, "", &stderr);
    }
    let output = workspace.run(&["-i", "--stdin", "ok.nuc"], input);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        text(&output.stderr)
            .starts_with("error: the argument '--interactive' cannot be used with '--stdin'\n"),
        "{output:?}"
    );
    assert_output(
        &workspace.run(&["--check"], input),
        2,
        "",
        &usage_error(
            "the following required arguments were not provided:\n  <FILE>",
            "--check <FILE>",
        ),
    );
    assert_output(&workspace.run(&["--check", "--stdin"], input), 0, "", "");
    assert_output(&workspace.run(&["--stdin"], input), 0, "1\n", "");
}

#[test]
fn without_the_flag_every_reading_is_unchanged() {
    let workspace = Workspace::new("unchanged");
    workspace.file("-i", "z = 7\nz");
    assert_output(&workspace.run(&["ok.nuc"], "x\n"), 0, "42\n", "");
    assert_output(&workspace.run(&["-e", "x = 3"], "x\n"), 0, "3\n", "");
    assert_output(
        &workspace.run(NONE, "x = 2\nx * 21\n"),
        0,
        &format!("{BANNER}2\n42\n"),
        "",
    );
    assert_output(&workspace.run(&["--", "-i"], "x\n"), 0, "7\n", "");
    for arguments in [
        &["-e", "-i"][..],
        &["-ei"],
        &["--eval=-i"],
        &["--eval", "-i"],
    ] {
        assert_output(
            &workspace.run(arguments, "x\n"),
            1,
            "",
            "ReferenceError: i is not defined (line 1, column 1)\n",
        );
    }
    for argument in [
        "-I",
        "--interact",
        "--Interactive",
        "--interactiv",
        "--inter",
    ] {
        let output = workspace.run(&[argument, "ok.nuc"], "x\n");
        assert_output(&output, 2, "", &unexpected(argument));
    }
}

#[test]
fn the_flag_bundles_and_may_not_repeat() {
    let workspace = Workspace::new("bundles");
    let bundled = workspace.run(&["-ie", "x * 2", "ok.nuc"], "x\n");
    assert_output(&bundled, 0, &format!("82\n{BANNER}41\n"), "");
    let separate = workspace.run(&["-i", "-e", "x * 2", "ok.nuc"], "x\n");
    assert_eq!(bundled.stdout, separate.stdout);
    assert_eq!(bundled.stderr, separate.stderr);
    for arguments in [
        &["-i", "-i", "ok.nuc"][..],
        &["-ii", "ok.nuc"],
        &["--interactive", "ok.nuc", "-i"],
    ] {
        assert_output(
            &workspace.run(arguments, "x\n"),
            2,
            "",
            &usage_error(
                "the argument '--interactive' cannot be used multiple times",
                OPTIONS,
            ),
        );
    }
    let output = workspace.run(&["--interactive=yes", "ok.nuc"], "x\n");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        text(&output.stderr).starts_with(
            "error: unexpected value 'yes' for '--interactive' found; no more were expected"
        ),
        "{output:?}"
    );
    assert_output(
        &workspace.run(&["-interactive", "ok.nuc"], "x\n"),
        2,
        "",
        &unexpected("-n"),
    );
    let help = workspace.run(&["--help"], "");
    assert_eq!(workspace.run(&["-ih"], "").stdout, help.stdout);
    let version = workspace.run(&["--version"], "");
    assert_eq!(workspace.run(&["-iV"], "").stdout, version.stdout);
}

#[test]
fn help_lists_the_flag_after_stdin() {
    let workspace = Workspace::new("help");
    let output = workspace.run(&["--help"], "");
    assert!(output.status.success(), "{output:?}");
    assert_eq!(workspace.run(&["-h"], "").stdout, output.stdout);
    let help = text(&output.stdout);
    assert!(help.contains(&usage(OPTIONS)), "{help}");
    let mut lines = help.lines().map(str::trim_start);
    assert!(lines.any(|line| line.starts_with("--stdin ")), "{help}");
    let (option, description) = lines
        .next()
        .and_then(|line| line.split_once("  "))
        .unwrap_or_else(|| panic!("{help}"));
    assert_eq!(option, "-i, --interactive", "{help}");
    assert_eq!(description.trim_start(), HELP, "{help}");
    let column = |option: &str, description: &str| {
        help.lines()
            .find(|line| line.trim_start().starts_with(option))
            .and_then(|line| line.find(description))
            .unwrap_or_else(|| panic!("{help}"))
    };
    let interactive = column("-i, --interactive", HELP);
    assert_eq!(
        interactive,
        column("--stdin ", "Read a program from standard input"),
        "{help}"
    );
    assert_eq!(
        interactive,
        column("--max-steps <N>", "Fail any run that takes"),
        "{help}"
    );
    assert!(help.lines().all(|line| !line.ends_with('.')), "{help}");
}

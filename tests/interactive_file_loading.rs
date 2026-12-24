use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const MARKER: &str = "\"--- queries ---\"";
const NOTHING: &str = "Nothing to undo.";
const MODEL: &str =
    "class Room\n$Room.area = $Room.width * $Room.depth\nr = Room(width=2, depth=3)\nr.area\n";
const LOAD_HELP: &str = ".load FILE       Run a file in the session as one input";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-interactive-file-loading-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let workspace = Self { root };
        workspace.file("model.nuc", MODEL);
        workspace
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn file(&self, name: &str, contents: impl AsRef<[u8]>) {
        let path = self.path(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    fn run(&self, arguments: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .current_dir(&self.root)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = input.as_bytes().to_vec();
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
    fn session(&self, arguments: &[&str], input: &str) -> (String, String) {
        let output = self.run(arguments, input);
        assert!(output.status.success(), "{output:?}");
        let stdout = text(&output.stdout);
        let session = stdout
            .strip_prefix(BANNER)
            .unwrap_or_else(|| panic!("{stdout}"));
        (session.to_owned(), text(&output.stderr).to_owned())
    }

    fn command_line(&self, arguments: &[&str]) -> Output {
        self.run(arguments, "")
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

fn after_marker(stdout: &str) -> &str {
    let (_, marked) = stdout
        .split_once(MARKER.trim_matches('"'))
        .unwrap_or_else(|| panic!("{stdout}"));
    let (_, queries) = marked
        .split_once('\n')
        .unwrap_or_else(|| panic!("{stdout}"));
    queries
}

fn undo_messages(stdout: &str) -> Vec<&str> {
    stdout
        .lines()
        .filter(|line| line.starts_with("Undid '") || *line == NOTHING)
        .collect()
}

fn without_undo_messages(stdout: &str) -> String {
    stdout
        .lines()
        .filter(|line| !line.starts_with("Undid '"))
        .map(|line| format!("{line}\n"))
        .collect()
}

#[test]
fn a_loaded_file_joins_the_state_of_the_session_in_both_directions() {
    let workspace = Workspace::new("join");
    workspace.file(
        "items.nuc",
        "class Item\n$Item.cost = $Item.size * rate\nm = Item(size=5)\nm.cost\n",
    );
    let (stdout, stderr) = workspace.session(
        &[],
        "rate = 2\n.load items.nuc\nrate = 3\nm.cost\n$Item.double = $Item.cost * 2\nn = Item(size=1)\n[m.double, n.double]\n",
    );
    assert_eq!(
        stdout,
        "2\n10\n3\n15\nnull\n{\"cost\":3.0,\"double\":6.0,\"id\":\"n\",\"size\":1.0}\n30,6\n"
    );
    assert_eq!(stderr, "");
}

#[test]
fn loading_a_file_runs_it_as_one_input_holding_its_text() {
    let workspace = Workspace::new("as-input");
    let texts = [
        "a = 1; b = a + 1; assert(b, 3); b\n",
        "if true:\n    c = 5\n    d = c * 2\n    d\n",
        "class Room\n",
        "r = Room(width=2, depth=3)\n",
        "missing + 1\n",
        "x = [1,, 2]\n",
        "if true:\n    e = 1\n    missing\n",
        "Room.map(room -> room.width)\n",
    ];
    let queries = "a\nb\nc\nd\ne\nr\nRoom.length\n.undo\na\nc\nr\n";
    for options in [&[][..], &["--json"][..], &["--graph"][..]] {
        let mut typed = String::new();
        let mut loaded = String::new();
        for (index, source) in texts.iter().enumerate() {
            let name = format!("input-{index}.nuc");
            workspace.file(&name, source);
            typed.push_str(source);
            if source.contains(":\n") {
                typed.push('\n');
            }
            loaded.push_str(&format!(".load {name}\n"));
        }
        let typed = format!("{typed}{MARKER}\n{queries}");
        let loaded = format!("{loaded}{MARKER}\n{queries}");
        let (typed_stdout, typed_stderr) = workspace.session(options, &typed);
        let (loaded_stdout, loaded_stderr) = workspace.session(options, &loaded);
        assert_eq!(
            without_undo_messages(&loaded_stdout),
            without_undo_messages(&typed_stdout),
            "{options:?}"
        );
        assert_eq!(loaded_stderr, typed_stderr, "{options:?}");
        assert_eq!(
            undo_messages(&typed_stdout),
            ["Undid 'r = Room(width=2, depth=3)'."],
            "{options:?}"
        );
        assert_eq!(
            undo_messages(&loaded_stdout),
            ["Undid '.load input-3.nuc'."],
            "{options:?}"
        );
    }
}

#[test]
fn a_load_leaves_the_state_that_a_run_of_the_file_leaves() {
    let workspace = Workspace::new("as-run");
    workspace.file("scenario.nuc", "r.width = 5\nr.area\n");
    workspace.file("assertions.nuc", "s = 2\nassert(s, 3)\ns\n");
    workspace.file("failing.nuc", "t = 1\nassert(t, 2)\nmissing\n");
    workspace.file("object.nuc", "class Box\nbox = Box(side=2)\nbox\n");
    workspace.file(
        "flow.nuc",
        "x = 1\ndefer:\n    y = x + 1\nreturn x\nz = 3\n",
    );
    let queries = ".graph on\n0\n.graph off\nr.area\nRoom.length\ns\nt\nbox\nBox.length\nx\ny\nz\n";
    for files in [
        &["model.nuc"][..],
        &["model.nuc", "scenario.nuc"],
        &["assertions.nuc"],
        &["failing.nuc"],
        &["object.nuc"],
        &["flow.nuc"],
    ] {
        let mut arguments = vec!["-i"];
        arguments.extend(files);
        let interactive = workspace.run(&arguments, &format!("{MARKER}\n{queries}"));
        let run = workspace.command_line(files);
        let loads: String = files.iter().map(|file| format!(".load {file}\n")).collect();
        let (_, loads_stderr) = workspace.session(&[], &loads);
        let (loaded, loaded_stderr) =
            workspace.session(&[], &format!("{loads}{MARKER}\n{queries}"));
        assert_eq!(
            after_marker(&loaded),
            after_marker(text(&interactive.stdout)),
            "{files:?}"
        );
        assert!(after_marker(&loaded).contains("logic graph"), "{loaded}");
        assert_eq!(
            loaded_stderr.strip_prefix(&loads_stderr),
            text(&interactive.stderr).strip_prefix(text(&run.stderr)),
            "{files:?}"
        );
    }

    let (stdout, stderr) = workspace.session(&[], ".load flow.nuc\ny\nz\n");
    assert_eq!(text(&workspace.command_line(&["flow.nuc"]).stdout), "1\n");
    assert_eq!(stdout, "1\n2\n");
    assert_eq!(
        stderr,
        "ReferenceError: z is not defined (line 1, column 1)\n"
    );

    let (stdout, stderr) = workspace.session(&[], ".load model.nuc\n.load object.nuc\n");
    let run = workspace.command_line(&["model.nuc"]);
    assert_eq!(text(&run.stdout), "6\n");
    assert_eq!(stdout, "6\n{\"id\":\"box\",\"side\":2.0}\n");
    assert_eq!(
        text(&workspace.command_line(&["object.nuc"]).stdout),
        "[object box]\n"
    );
    assert_eq!(stderr, "");

    let failed = workspace.command_line(&["failing.nuc"]);
    assert_eq!(failed.status.code(), Some(1));
    assert_eq!(
        text(&failed.stderr),
        "ReferenceError: missing is not defined (line 3, column 1)\n"
    );
    let (stdout, stderr) = workspace.session(&[], ".load failing.nuc\nt\n");
    assert_eq!(stdout, "");
    assert_eq!(
        stderr,
        "ReferenceError: missing is not defined (line 3, column 1)\nassertion failed: expected 2, got 1\nReferenceError: t is not defined (line 1, column 1)\n"
    );
}

#[test]
fn errors_report_lines_of_the_file_and_roll_the_whole_load_back() {
    let workspace = Workspace::new("errors");
    workspace.file("syntax.nuc", "a = 1\nb = (\n");
    workspace.file("runtime.nuc", "a = 1\nb = a + 1\nmissing\n");
    workspace.file("bom.nuc", "\u{feff}a = 1\n");
    workspace.file("crlf.nuc", "a = 1\r\nb = a + 1\r\nb\r\n");
    let mut expected_stdout = String::new();
    let mut expected_stderr = String::new();
    for file in ["syntax.nuc", "runtime.nuc", "bom.nuc", "crlf.nuc"] {
        let run = workspace.command_line(&[file]);
        expected_stdout.push_str(text(&run.stdout));
        expected_stderr.push_str(text(&run.stderr));
    }
    assert_eq!(expected_stdout, "2\n");
    let (stdout, stderr) = workspace.session(
        &[],
        ".load syntax.nuc\n.load runtime.nuc\n.load bom.nuc\na\n.undo\n.load crlf.nuc\n",
    );
    assert_eq!(stdout, format!("{NOTHING}\n2\n"));
    assert_eq!(
        stderr,
        format!("{expected_stderr}ReferenceError: a is not defined (line 1, column 1)\n")
    );
    assert_eq!(
        expected_stderr,
        "SyntaxError: Unexpected end of input (line 3, column 1)\nReferenceError: missing is not defined (line 3, column 1)\nSyntaxError: Unexpected character '\u{feff}' (line 1, column 1)\n"
    );
}

#[test]
fn a_failing_assertion_is_reported_after_the_result_and_the_load_stays() {
    let workspace = Workspace::new("assertions");
    workspace.file("check.nuc", "b = 2\nassert(b, 3)\nb\n");
    let (stdout, stderr) = workspace.session(&[], ".load check.nuc\nb\n.undo\nb\n");
    assert_eq!(stdout, "2\n2\nUndid '.load check.nuc'.\n");
    assert_eq!(
        stderr,
        "assertion failed: expected 3, got 2\nReferenceError: b is not defined (line 1, column 1)\n"
    );
}

#[test]
fn json_and_graph_settings_print_a_load_as_they_print_an_input() {
    let workspace = Workspace::new("settings");
    workspace.file("values.nuc", "a = \"x\"\nb = 1\n");
    let (stdout, stderr) = workspace.session(&[], ".json on\n.graph on\n.load values.nuc\n");
    assert_eq!(
        stdout,
        "json on.\ngraph on.\n1.0\n\nlogic graph (2 nodes)\n  a [variable]\n  b [variable]\n"
    );
    assert_eq!(stderr, "");
}

#[test]
fn files_that_cannot_be_read_report_as_the_command_line_and_change_nothing() {
    let workspace = Workspace::new("unreadable");
    workspace.file("invalid.nuc", b"x = \xff\xfe\n");
    workspace.file("locked.nuc", "locked = 1\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let locked = workspace.path("locked.nuc");
        std::fs::set_permissions(locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    }
    for path in [
        "missing.nuc",
        "invalid.nuc",
        "model.nuc/inside.nuc",
        ".",
        "locked.nuc",
    ] {
        let run = workspace.command_line(&[path]);
        let (stdout, stderr) = workspace.session(&[], &format!("a = 1\n.load {path}\na\n.undo\n"));
        let context = format!("{path}: {run:?}");
        if run.status.success() {
            assert_eq!(
                stdout,
                format!("1\n{}1\nUndid '.load {path}'.\n", text(&run.stdout)),
                "{context}"
            );
        } else {
            assert!(
                text(&run.stderr).starts_with(&format!("nucleoid: cannot read {path}: ")),
                "{context}"
            );
            assert_eq!(stdout, "1\n1\nUndid 'a = 1'.\n", "{context}");
        }
        assert_eq!(stderr, text(&run.stderr), "{context}");
    }
    let (_, stderr) = workspace.session(&[], ".load invalid.nuc\n");
    assert_eq!(
        stderr,
        "nucleoid: cannot read invalid.nuc: stream did not contain valid UTF-8\n"
    );
}

#[test]
fn load_without_a_path_reports_its_usage() {
    let workspace = Workspace::new("usage");
    let (stdout, stderr) = workspace.session(&[], "a = 1\n.load\n  .load  \n.load\t\na\n");
    assert_eq!(stdout, "1\n1\n");
    assert_eq!(stderr, "Usage: .load FILE\n".repeat(3));
}

#[test]
fn near_misses_stay_unknown_commands_and_load_stays_a_name() {
    let workspace = Workspace::new("near-misses");
    let near = [
        ".loadx",
        ".Load model.nuc",
        ".LOAD model.nuc",
        ".load:model.nuc",
        ".loading model.nuc",
        ".load.nuc",
        ".lo",
    ];
    let input: String = near.iter().map(|line| format!("{line}\n")).collect();
    let (stdout, stderr) = workspace.session(&[], &format!("{input}load = 5\nload\nr\n"));
    assert_eq!(stdout, "5\n5\n");
    let unknown: String = near
        .iter()
        .map(|line| format!("Unknown command '{line}'. Type .help for commands.\n"))
        .collect();
    assert_eq!(
        stderr,
        format!("{unknown}ReferenceError: r is not defined (line 1, column 1)\n")
    );
}

#[test]
fn the_path_is_the_rest_of_the_line_relative_to_the_working_directory() {
    let workspace = Workspace::new("paths");
    workspace.file("sub/x.nuc", "x = 41\nx + 1\n");
    workspace.file("dir with space/my model.nuc", MODEL);
    let quoted = if cfg!(windows) {
        "'quoted'.nuc"
    } else {
        "\"quoted\".nuc"
    };
    workspace.file(quoted, "q = 7\n");
    let absolute = workspace.path("sub/x.nuc");
    let (stdout, stderr) = workspace.session(
        &[],
        &format!(
            ".load sub/x.nuc\n.load ./sub/../model.nuc\n.load {}\n   .load     sub/x.nuc   \n.load\tsub/x.nuc\n.load dir with space/my model.nuc\n.load {quoted}\n.load \"model.nuc\"\n",
            absolute.display()
        ),
    );
    assert_eq!(stdout, "42\n6\n42\n42\n42\n6\n7\n");
    assert_eq!(
        stderr,
        text(&workspace.command_line(&["\"model.nuc\""]).stderr)
    );
    assert!(stderr.starts_with("nucleoid: cannot read \"model.nuc\": "));
}

#[test]
fn a_load_line_inside_a_pending_block_belongs_to_the_block() {
    let workspace = Workspace::new("block");
    let (stdout, stderr) = workspace.session(
        &[],
        "if true:\n    a = 1\n.load model.nuc\n\na\nr\nif true:\n    .load model.nuc\n\nr\n",
    );
    assert_eq!(stdout, "");
    assert_eq!(
        stderr,
        "SyntaxError: Unexpected '.' (line 3, column 2)\nReferenceError: a is not defined (line 1, column 1)\nReferenceError: r is not defined (line 1, column 1)\nSyntaxError: Unexpected '.' (line 2, column 6)\nReferenceError: r is not defined (line 1, column 1)\n"
    );
}

#[test]
fn undo_takes_back_a_load_as_one_step_named_by_its_command_line() {
    let workspace = Workspace::new("undo");
    workspace.file("queries.nuc", "r.area\nRoom.length\n");
    workspace.file("increment.nuc", "n = n + 1\n");
    let (stdout, stderr) = workspace.session(
        &[],
        "n = 0\n  .load   model.nuc  \n.load queries.nuc\n.load increment.nuc\n.load increment.nuc\nn\n.undo\nn\n.undo\n.undo\nr\nn\n.undo\n.undo\n",
    );
    assert_eq!(
        stdout,
        format!(
            "0\n6\n1\n1\n2\n2\nUndid '.load increment.nuc'.\n1\nUndid '.load increment.nuc'.\nUndid '.load   model.nuc'.\n0\nUndid 'n = 0'.\n{NOTHING}\n"
        )
    );
    assert_eq!(
        stderr,
        "ReferenceError: r is not defined (line 1, column 1)\n"
    );
}

#[test]
fn a_session_opened_after_a_run_loads_into_the_state_the_run_left() {
    let workspace = Workspace::new("run-first");
    workspace.file("scenario.nuc", "r.width = 5\nr.area\n");
    let output = workspace.run(
        &["-i", "model.nuc"],
        ".load scenario.nuc\n.undo\nr.area\n.undo\n",
    );
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        text(&output.stdout),
        format!("6\n{BANNER}15\nUndid '.load scenario.nuc'.\n6\n{NOTHING}\n")
    );
    assert_eq!(text(&output.stderr), "");
}

#[test]
fn the_step_limit_and_the_fixed_clock_apply_to_a_load() {
    let workspace = Workspace::new("limits");
    workspace.file("clock.nuc", "stamp = Date.now()\nstamp\n");
    workspace.file("steps.nuc", "a = 1\n[1, 2, 3, 4, 5, 6, 7].map(v -> v)\n");
    let options = ["--max-steps", "5", "--now", "1700000000000"];
    let (stdout, stderr) = workspace.session(&options, ".load clock.nuc\n.load steps.nuc\na\n");
    assert_eq!(stdout, "1700000000000\n");
    let run = workspace.command_line(&[&options[..], &["steps.nuc"]].concat());
    assert_eq!(
        stderr,
        format!(
            "{}ReferenceError: a is not defined (line 1, column 1)\n",
            text(&run.stderr)
        )
    );
    assert!(text(&run.stderr).starts_with("TypeError: Step limit exceeded"));
}

#[test]
fn empty_and_comment_only_files_print_null_and_make_no_step() {
    let workspace = Workspace::new("empty");
    workspace.file("empty.nuc", "");
    workspace.file("comment.nuc", "# only a comment\n");
    let (stdout, stderr) =
        workspace.session(&[], "a = 1\n.load empty.nuc\n.load comment.nuc\n.undo\n");
    assert_eq!(stdout, "1\nnull\nnull\nUndid 'a = 1'.\n");
    assert_eq!(stderr, "");
    assert_eq!(
        text(&workspace.command_line(&["empty.nuc"]).stdout),
        "null\n"
    );
}

#[test]
fn help_lists_load_once_before_clear() {
    let workspace = Workspace::new("help");
    let (stdout, stderr) = workspace.session(&[], ".help\n");
    let lines: Vec<&str> = stdout.lines().collect();
    let position = lines.iter().position(|line| *line == LOAD_HELP).unwrap();
    assert!(lines[position + 1].starts_with(".clear "), "{stdout}");
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.starts_with(".load"))
            .count(),
        1
    );
    assert_eq!(stderr, "");
}

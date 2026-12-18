use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const SAVE_HELP: &str = ".save FILE       Save the inputs that changed runtime state to a file";
const LOAD_HELP: &str = ".load FILE       Run a file in the session as one input";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-interactive-session-saving-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn file(&self, name: &str, contents: impl AsRef<[u8]>) {
        std::fs::write(self.path(name), contents).unwrap();
    }

    fn bytes(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.path(name)).unwrap()
    }

    fn text(&self, name: &str) -> String {
        String::from_utf8(self.bytes(name)).unwrap()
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
        transcript(&output)
    }

    #[track_caller]
    fn replays(&self, saved: &str, query: &str) -> Vec<String> {
        self.file("query.nuc", query);
        let run = self.run(&[saved, "query.nuc"], "");
        let opened = self.run(&["-i", saved], &format!("{query}\n"));
        let loaded = self.run(&[], &format!(".load {saved}\n{query}\n"));
        [run, opened, loaded]
            .iter()
            .map(|output| {
                assert!(output.status.success(), "{output:?}");
                let (stdout, _) = transcript(output);
                stdout.lines().next_back().unwrap_or_default().to_owned()
            })
            .collect()
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

#[track_caller]
fn transcript(output: &Output) -> (String, String) {
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    let stderr = std::str::from_utf8(&output.stderr).unwrap();
    let opened = stdout.replacen(BANNER, "", 1);
    (opened, stderr.to_owned())
}

#[track_caller]
fn after_banner(output: &Output) -> String {
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    let (_, session) = stdout
        .split_once(BANNER)
        .unwrap_or_else(|| panic!("{stdout}"));
    session.to_owned()
}

#[test]
fn save_writes_the_text_of_every_input_that_changed_the_state() {
    let workspace = Workspace::new("inputs");
    let (stdout, stderr) = workspace.session(
        &[],
        "class Room\n$Room.area = $Room.width * $Room.depth\nr = Room(width=2, depth=3)\nx = missing\nr.area\nassert(r.area, 6)\nr.width = 3\n.json on\n.graph on\n.save model.nuc\n",
    );
    assert!(
        stdout.ends_with("json on.\ngraph on.\nSaved 4 inputs to model.nuc.\n"),
        "{stdout}"
    );
    assert_eq!(
        stderr,
        "ReferenceError: missing is not defined (line 1, column 1)\n"
    );
    assert_eq!(
        workspace.text("model.nuc"),
        "class Room\n$Room.area = $Room.width * $Room.depth\nr = Room(width=2, depth=3)\nr.width = 3\n"
    );
}

#[test]
fn a_saved_session_replays_with_a_file_run_with_i_and_with_load() {
    let workspace = Workspace::new("replays");
    let program = "class Room\n$Room.area = $Room.width * $Room.depth\nr = Room(width=2, depth=3)\ns = Room(width=1, depth=4)\ntotal = r.area + s.area\nspare = 1\ndelete spare\nr.width = 5\ndoubled = [1, 2, 3].map(v -> v * 2)\nlabel = \"room\"\nif total > 10:\n    big = true\n";
    let query = "[r.area, total, Room.length, doubled, label, big]";
    let (stdout, stderr) =
        workspace.session(&[], &format!("{program}\n{query}\n.save model.nuc\n"));
    assert_eq!(stderr, "");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.last(), Some(&"Saved 11 inputs to model.nuc."));
    let expected = lines[lines.len() - 2];
    assert_eq!(expected, "15,19,2,2,4,6,room,true");
    assert_eq!(workspace.text("model.nuc"), program);
    assert_eq!(workspace.replays("model.nuc", query), [expected; 3]);
}

#[test]
fn undo_and_clear_take_texts_out_and_put_them_back() {
    let workspace = Workspace::new("undo-clear");
    let (stdout, stderr) = workspace.session(
        &[],
        "a = 1\nb = 2\n.undo\n.save one.nuc\nb = 3\n.save two.nuc\n.undo\n.undo\n.clear\n.save three.nuc\nc = 3\n.save four.nuc\n.undo\n.undo\n.save five.nuc\n",
    );
    assert_eq!(
        stdout,
        "1\n2\nUndid 'b = 2'.\nSaved 1 input to one.nuc.\n3\nSaved 2 inputs to two.nuc.\nUndid 'b = 3'.\nUndid 'a = 1'.\nState cleared.\nSaved 0 inputs to three.nuc.\n3\nSaved 1 input to four.nuc.\nUndid 'c = 3'.\nUndid '.clear'.\nSaved 0 inputs to five.nuc.\n"
    );
    assert_eq!(stderr, "");
    assert_eq!(workspace.text("one.nuc"), "a = 1\n");
    assert_eq!(workspace.text("two.nuc"), "a = 1\nb = 3\n");
    assert_eq!(workspace.text("three.nuc"), "");
    assert_eq!(workspace.text("four.nuc"), "c = 3\n");
    assert_eq!(workspace.text("five.nuc"), "");

    let (stdout, _) = workspace.session(
        &[],
        "a = 1\nb = 2\n.clear\nc = 3\n.undo\n.undo\n.save restored.nuc\n.undo\n",
    );
    assert_eq!(
        stdout,
        "1\n2\nState cleared.\n3\nUndid 'c = 3'.\nUndid '.clear'.\nSaved 2 inputs to restored.nuc.\nUndid 'b = 2'.\n"
    );
    assert_eq!(workspace.text("restored.nuc"), "a = 1\nb = 2\n");
}

#[test]
fn the_bound_keeps_forgotten_steps_and_drops_a_forgotten_clear_for_good() {
    let workspace = Workspace::new("bound");
    let steps: String = (0..60)
        .map(|index| format!("v{index} = {index}\n"))
        .collect();
    let undos = ".undo\n".repeat(55);
    let (stdout, _) = workspace.session(&[], &format!("{steps}{undos}.save bound.nuc\n"));
    assert!(
        stdout.ends_with("Nothing to undo.\nSaved 10 inputs to bound.nuc.\n"),
        "{stdout}"
    );
    let kept: String = (0..10)
        .map(|index| format!("v{index} = {index}\n"))
        .collect();
    assert_eq!(workspace.text("bound.nuc"), kept);

    let later: String = (0..50)
        .map(|index| format!("w{index} = {index}\n"))
        .collect();
    let (stdout, stderr) = workspace.session(
        &[],
        &format!(
            "pre = 1\n.clear\n{later}{}.save after.nuc\npre\n.undo\n",
            ".undo\n".repeat(50)
        ),
    );
    assert!(
        stdout.ends_with("Undid 'w0 = 0'.\nSaved 0 inputs to after.nuc.\nNothing to undo.\n"),
        "{stdout}"
    );
    assert_eq!(
        stderr,
        "ReferenceError: pre is not defined (line 1, column 1)\n"
    );
    assert_eq!(workspace.text("after.nuc"), "");
}

#[test]
fn loads_add_the_text_they_read_and_never_their_command() {
    let workspace = Workspace::new("loads");
    workspace.file("model.nuc", "class Room\r\nr = Room(width=2)\r\n\r\n");
    workspace.file("query.nuc", "r.width\n");
    workspace.file("failing.nuc", "s = 1\nmissing\n");
    workspace.file("comments.nuc", "# only notes\n");
    let (stdout, stderr) = workspace.session(
        &[],
        ".load model.nuc\n.load query.nuc\n.load failing.nuc\n.load comments.nuc\n.load missing.nuc\nt = 1\n.save saved.nuc\n.undo\n.undo\n.save empty.nuc\n",
    );
    assert!(
        stdout.ends_with(
            "Saved 2 inputs to saved.nuc.\nUndid 't = 1'.\nUndid '.load model.nuc'.\nSaved 0 inputs to empty.nuc.\n"
        ),
        "{stdout}"
    );
    assert!(stderr.starts_with("ReferenceError: missing is not defined (line 2, column 1)\nnucleoid: cannot read missing.nuc: "));
    assert_eq!(
        workspace.bytes("saved.nuc"),
        b"class Room\r\nr = Room(width=2)\nt = 1\n"
    );
    assert_eq!(workspace.text("empty.nuc"), "");
}

#[test]
fn a_file_loaded_twice_is_saved_twice() {
    let workspace = Workspace::new("loaded-twice");
    workspace.file("add.nuc", "Item()\n");
    let (stdout, _) = workspace.session(
        &[],
        "class Item\n.load add.nuc\n.load add.nuc\nItem.length\n.save model.nuc\n",
    );
    assert!(
        stdout.ends_with("2\nSaved 3 inputs to model.nuc.\n"),
        "{stdout}"
    );
    assert_eq!(workspace.text("model.nuc"), "class Item\nItem()\nItem()\n");
    assert_eq!(workspace.replays("model.nuc", "Item.length"), ["2"; 3]);
}

#[test]
fn opening_sources_start_the_program_and_saving_over_the_opening_file_keeps_it() {
    let workspace = Workspace::new("opening");
    workspace.file(
        "base.nuc",
        "class Item\nitem = Item(n=1)\n# trailing note\n\n",
    );
    workspace.file("empty.nuc", "");
    let (stdout, stderr) = workspace.session(
        &[
            "-i",
            "base.nuc",
            "empty.nuc",
            "-e",
            "# notes",
            "-e",
            "n = 1",
        ],
        "m = n + item.n\n.save base.nuc\n",
    );
    assert_eq!(stdout, "1\n2\nSaved 4 inputs to base.nuc.\n");
    assert_eq!(stderr, "");
    let saved = "class Item\nitem = Item(n=1)\n# trailing note\n# notes\nn = 1\nm = n + item.n\n";
    assert_eq!(workspace.text("base.nuc"), saved);

    let (stdout, _) = workspace.session(&["-i", "base.nuc"], "m\n.save again.nuc\n");
    assert!(
        stdout.ends_with("2\nSaved 1 input to again.nuc.\n"),
        "{stdout}"
    );
    assert_eq!(workspace.text("again.nuc"), saved);

    let (stdout, _) = workspace.session(&["-i", "-e", "z = 1"], ".save inline.nuc\n");
    assert_eq!(stdout, "1\nSaved 1 input to inline.nuc.\n");
    assert_eq!(workspace.text("inline.nuc"), "z = 1\n");
}

#[test]
fn a_failing_source_and_the_sources_after_it_are_left_out() {
    let workspace = Workspace::new("failing-sources");
    workspace.file("a.nuc", "a = 1\n");
    workspace.file("b.nuc", "b = 2\nmissing\n");
    workspace.file("c.nuc", "c = 3\n");
    workspace.file("bad.nuc", "x = (\n");
    workspace.file("checked.nuc", "g = 1\nassert(g, 2)\n");

    let output = workspace.run(&["-i", "a.nuc", "b.nuc", "c.nuc"], "[a]\n.save abc.nuc\n");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(after_banner(&output), "1\nSaved 1 input to abc.nuc.\n");
    assert_eq!(workspace.text("abc.nuc"), "a = 1\n");

    let output = workspace.run(
        &["-i", "-e", "x = 1", "-e", "y = missing", "-e", "z = 3"],
        ".save inline.nuc\n",
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(after_banner(&output), "Saved 1 input to inline.nuc.\n");
    assert_eq!(workspace.text("inline.nuc"), "x = 1\n");

    let output = workspace.run(&["-i", "a.nuc", "bad.nuc"], ".save none.nuc\n");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(after_banner(&output), "Saved 0 inputs to none.nuc.\n");
    assert_eq!(workspace.text("none.nuc"), "");

    let output = workspace.run(
        &["-i", "checked.nuc"],
        "h = g + 1\n.save checked-saved.nuc\n",
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        after_banner(&output),
        "2\nSaved 2 inputs to checked-saved.nuc.\n"
    );
    assert_eq!(
        workspace.text("checked-saved.nuc"),
        "g = 1\nassert(g, 2)\nh = g + 1\n"
    );
}

#[test]
fn a_result_that_cannot_render_keeps_every_source_in_the_program() {
    let workspace = Workspace::new("render");
    workspace.file("cycle.nuc", "class N\na = N()\na.next = a\na\n");
    let output = workspace.run(&["--json", "-i", "cycle.nuc"], ".save model.nuc\n");
    assert_eq!(output.status.code(), Some(1));
    let (_, stderr) = transcript(&output);
    assert!(
        stderr.contains("TypeError: Converting circular structure to JSON"),
        "{stderr}"
    );
    assert_eq!(after_banner(&output), "Saved 1 input to model.nuc.\n");
    assert_eq!(
        workspace.text("model.nuc"),
        "class N\na = N()\na.next = a\na\n"
    );
}

#[test]
fn a_pending_block_is_one_input_and_a_save_line_inside_it_belongs_to_the_block() {
    let workspace = Workspace::new("pending");
    let (stdout, stderr) = workspace.session(
        &[],
        "if true:\n    p = 1\n    q = 2\n\nif true:\n.save inner.nuc\n\nr = 3\n.save outer.nuc\n",
    );
    assert_eq!(stdout, "2\n3\nSaved 2 inputs to outer.nuc.\n");
    assert!(stderr.starts_with("SyntaxError: "), "{stderr}");
    assert!(!workspace.path("inner.nuc").exists());
    assert_eq!(
        workspace.text("outer.nuc"),
        "if true:\n    p = 1\n    q = 2\nr = 3\n"
    );
}

#[test]
fn save_without_a_path_reports_its_usage_and_near_misses_stay_unknown() {
    let workspace = Workspace::new("usage");
    let (stdout, stderr) = workspace.session(
        &[],
        "a = 1\n.save\n.save   \n.savex\n.save:x.nuc\n.Save x.nuc\n.SAVE x.nuc\nsave = 3\nsave + 1\n",
    );
    assert_eq!(stdout, "1\n3\n4\n");
    assert_eq!(
        stderr,
        "Usage: .save FILE\nUsage: .save FILE\nUnknown command '.savex'. Type .help for commands.\nUnknown command '.save:x.nuc'. Type .help for commands.\nUnknown command '.Save x.nuc'. Type .help for commands.\nUnknown command '.SAVE x.nuc'. Type .help for commands.\n"
    );
    let created: Vec<_> = std::fs::read_dir(&workspace.root).unwrap().collect();
    assert!(created.is_empty(), "{created:?}");
}

#[test]
fn a_failed_write_reports_why_and_changes_nothing() {
    let workspace = Workspace::new("failed-write");
    let (stdout, stderr) = workspace.session(
        &[],
        "a = 1\n.save missing/model.nuc\n.save .\n.save model.nuc\n.undo\n",
    );
    assert_eq!(stdout, "1\nSaved 1 input to model.nuc.\nUndid 'a = 1'.\n");
    let lines: Vec<&str> = stderr.lines().collect();
    assert_eq!(lines.len(), 2, "{stderr}");
    for (line, path) in lines.iter().zip(["missing/model.nuc", "."]) {
        let prefix = format!("nucleoid: cannot write {path}: ");
        assert!(line.starts_with(&prefix), "{line}");
        assert!(line.len() > prefix.len(), "{line}");
    }
    assert!(!workspace.path("missing").exists());
    assert_eq!(workspace.text("model.nuc"), "a = 1\n");
}

#[test]
fn save_replaces_a_file_and_a_replayed_session_saves_the_same_bytes() {
    let workspace = Workspace::new("replace");
    workspace.file("model.nuc", "old = 1\nold2 = 2\nold3 = 3\n");
    let (stdout, _) = workspace.session(
        &[],
        "class Room:\n\nr = Room()\nn = 5\n.save model.nuc\n.save model.nuc\n.save copy.nuc\n",
    );
    assert!(
        stdout.ends_with("Saved 3 inputs to model.nuc.\nSaved 3 inputs to model.nuc.\nSaved 3 inputs to copy.nuc.\n"),
        "{stdout}"
    );
    let saved = workspace.bytes("model.nuc");
    assert_eq!(saved, b"class Room:\npass\nr = Room()\nn = 5\n");
    assert_eq!(workspace.bytes("copy.nuc"), saved);

    workspace.session(&["-i", "model.nuc"], ".save opened.nuc\n");
    assert_eq!(workspace.bytes("opened.nuc"), saved);
    let (stdout, _) = workspace.session(&[], ".load model.nuc\n.save loaded.nuc\n");
    assert_eq!(stdout, "5\nSaved 1 input to loaded.nuc.\n");
    assert_eq!(workspace.bytes("loaded.nuc"), saved);
}

#[test]
fn pass_closes_every_class_header_without_a_body() {
    let workspace = Workspace::new("headers");
    let query = "[Room.length, Base.length, r.id]";
    for header in [
        "class Room:",
        "class Room(width):",
        "class Room extends Base:",
        "class Room: Base",
        "class Room:;",
        "x = 1; class Room:",
        "if ready: class Room:",
        "class Room: # no body yet",
    ] {
        let (stdout, stderr) = workspace.session(
            &[],
            &format!(
                "ready = true\nclass Base\n{header}\n\nr = Room()\n{query}\n.save header.nuc\n"
            ),
        );
        assert_eq!(stderr, "", "{header}");
        let lines: Vec<&str> = stdout.lines().collect();
        let expected = lines[lines.len() - 2];
        assert_eq!(
            workspace.text("header.nuc"),
            format!("ready = true\nclass Base\n{header}\npass\nr = Room()\n"),
            "{header}"
        );
        assert_eq!(
            workspace.replays("header.nuc", query),
            [expected; 3],
            "{header}"
        );
    }
}

#[test]
fn pass_separates_only_texts_whose_layout_would_join() {
    let workspace = Workspace::new("layout");
    workspace.file("crlf.nuc", "class Room:\r\n");
    let (stdout, stderr) = workspace.session(
        &[],
        "label = \"class Room:\"\nnote = 1 # class Room:\ndef f():\n    return 1\n\n    g = f()\n.load crlf.nuc\n    size = 2\nr = Room()\n[label, note, g, size, Room.length]\n.save layout.nuc\n",
    );
    assert_eq!(stderr, "");
    let lines: Vec<&str> = stdout.lines().collect();
    let expected = lines[lines.len() - 2];
    assert_eq!(expected, "class Room:,1,1,2,1");
    assert_eq!(
        workspace.text("layout.nuc"),
        "label = \"class Room:\"\nnote = 1 # class Room:\ndef f():\n    return 1\npass\n    g = f()\nclass Room:\npass\n    size = 2\nr = Room()\n"
    );
    assert_eq!(
        workspace.replays("layout.nuc", "[label, note, g, size, Room.length]"),
        [expected; 3]
    );
}

#[test]
fn crlf_input_lines_run_and_save_as_lines() {
    let workspace = Workspace::new("crlf");
    let (stdout, stderr) = workspace.session(
        &[],
        "a = 1\r\nif true:\r\n    b = 2\r\n\r\n.save crlf.nuc\r\n",
    );
    assert_eq!(stdout, "1\n2\nSaved 2 inputs to crlf.nuc.\n");
    assert_eq!(stderr, "");
    assert_eq!(workspace.text("crlf.nuc"), "a = 1\nif true:\n    b = 2\n");
    assert_eq!(workspace.replays("crlf.nuc", "[a, b]"), ["1,2"; 3]);
}

#[test]
fn help_lists_save_once_right_before_load() {
    let workspace = Workspace::new("help");
    let (stdout, _) = workspace.session(&[], ".help\n");
    let help: Vec<&str> = stdout.lines().collect();
    let position = help.iter().position(|line| *line == SAVE_HELP).unwrap();
    assert_eq!(help[position + 1], LOAD_HELP);
    assert!(help[position + 2].starts_with(".clear "));
    assert_eq!(
        help.iter().filter(|line| line.starts_with(".save")).count(),
        1
    );
}

#[test]
fn a_top_level_return_ends_the_replayed_file() {
    let workspace = Workspace::new("return");
    let (stdout, _) = workspace.session(&[], "x = 1; return 7\ny = 2\n[x, y]\n.save model.nuc\n");
    assert!(
        stdout.ends_with("1,2\nSaved 2 inputs to model.nuc.\n"),
        "{stdout}"
    );
    assert_eq!(workspace.text("model.nuc"), "x = 1; return 7\ny = 2\n");
    let output = workspace.run(&["-i", "model.nuc"], "x\ny\n");
    assert_eq!(after_banner(&output), "1\n");
    assert_eq!(
        transcript(&output).1,
        "ReferenceError: y is not defined (line 1, column 1)\n"
    );
}

#[test]
fn a_top_level_defer_runs_at_the_end_of_the_replayed_file() {
    let workspace = Workspace::new("defer");
    let (stdout, _) = workspace.session(
        &[],
        "defer:\n    log = \"deferred\"\n\nlog = \"later\"\nlog\n.save model.nuc\n",
    );
    assert!(
        stdout.ends_with("later\nSaved 2 inputs to model.nuc.\n"),
        "{stdout}"
    );
    assert_eq!(workspace.replays("model.nuc", "log"), ["deferred"; 3]);

    workspace.session(&[], "defer:\n    w = 1\n\nz = w\n.save reads.nuc\n");
    let output = workspace.run(&["reads.nuc"], "");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        transcript(&output).1,
        "ReferenceError: w is not defined (line 3, column 1)\n"
    );
}

#[test]
fn the_replay_reads_the_clock_when_it_runs() {
    let workspace = Workspace::new("clock");
    let (stdout, _) = workspace.session(&["--now", "1000"], "t = Date.now()\n.save model.nuc\n");
    assert_eq!(stdout, "1000\nSaved 1 input to model.nuc.\n");
    for now in ["1000", "2000"] {
        let output = workspace.run(&["--now", now, "model.nuc"], "");
        assert_eq!(transcript(&output).0, format!("{now}\n"));
    }
}

#[test]
fn max_steps_counts_the_whole_replayed_file() {
    let workspace = Workspace::new("steps");
    let (stdout, _) = workspace.session(
        &["--max-steps", "4"],
        "a = [1, 2, 3].map(v -> v)\nb = [1, 2, 3].map(v -> v)\n.save model.nuc\n",
    );
    assert_eq!(stdout, "1,2,3\n1,2,3\nSaved 2 inputs to model.nuc.\n");
    let output = workspace.run(&["--max-steps", "4", "model.nuc"], "");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        transcript(&output).1,
        "TypeError: Step limit exceeded (line 2, column 1)\n"
    );
}

#[test]
fn a_failed_assertion_fails_the_replay_again() {
    let workspace = Workspace::new("assertion");
    let (stdout, stderr) = workspace.session(&[], "b = 2; assert(b, 3)\n.save model.nuc\n");
    assert_eq!(stdout, "2\nSaved 1 input to model.nuc.\n");
    assert_eq!(stderr, "assertion failed: expected 3, got 2\n");
    let output = workspace.run(&["model.nuc"], "");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(transcript(&output), ("2\n".to_owned(), stderr.clone()));
    let output = workspace.run(&["-i", "model.nuc"], "b\n");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(after_banner(&output), "2\n");
}

#[test]
fn generated_names_count_from_zero_in_the_replay() {
    let workspace = Workspace::new("names");
    let (stdout, _) = workspace.session(
        &[],
        "class T\nT(); missing\nT()\nT.map(t -> t.id)\n.save model.nuc\n",
    );
    assert!(
        stdout.ends_with("obj:1\nSaved 2 inputs to model.nuc.\n"),
        "{stdout}"
    );
    assert_eq!(workspace.text("model.nuc"), "class T\nT()\n");
    assert_eq!(
        workspace.replays("model.nuc", "T.map(t -> t.id)"),
        ["obj:0"; 3]
    );
}

#[test]
fn the_graph_can_list_updates_in_another_order_after_a_failed_input() {
    let workspace = Workspace::new("graph");
    let (stdout, _) = workspace.session(
        &[],
        "a = 1\nb = a + 1\nc = a + 2\nb = 5; missing\n.save model.nuc\n.graph on\na\n",
    );
    assert!(
        stdout.contains("  a [variable]\n    updates  c, b\n"),
        "{stdout}"
    );
    let output = workspace.run(&["--graph", "model.nuc"], "");
    assert!(output.status.success());
    assert!(
        transcript(&output)
            .0
            .contains("  a [variable]\n    updates  b, c\n"),
        "{output:?}"
    );
}

#[test]
fn a_nested_class_header_with_a_parent_fails_the_replay() {
    let workspace = Workspace::new("nested-parent");
    workspace.file(
        "nested.nuc",
        "class Base\n$Base.kind = \"base\"\nif true:\n    class Room: Base",
    );
    let (stdout, _) = workspace.session(
        &[],
        ".load nested.nuc\nr = Room()\nr.kind\n.save model.nuc\n",
    );
    assert!(
        stdout.ends_with("undefined\nSaved 2 inputs to model.nuc.\n"),
        "{stdout}"
    );
    let output = workspace.run(&["model.nuc"], "");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        transcript(&output)
            .1
            .starts_with("SyntaxError: Unexpected the end of a block"),
        "{output:?}"
    );
}

use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const STATE_HELP: &str = ".state           List the variables and instances in runtime state";
const EMPTY: &str = "state (0 variables, 0 classes)\n";
const EMPTY_JSON: &str = "{\"classes\":[],\"variables\":[]}\n";
const ONE: &str = "state (1 variable, 0 classes)\n  x = 1.0\n";
const ONE_JSON: &str = "{\"classes\":[],\"variables\":[{\"name\":\"x\",\"value\":1.0}]}\n";
const PEOPLE: &str = "class Person(this.name)
class Robot
ann = Person(\"Ann\")
Person(\"Bob\")
total = 2
";
const PEOPLE_TEXT: &str = "state (2 variables, 2 classes)
  ann = {\"id\":\"ann\",\"name\":\"Ann\"}
  total = 2.0
  class Person (2 instances)
    ann = {\"id\":\"ann\",\"name\":\"Ann\"}
    obj:0 = {\"id\":\"obj:0\",\"name\":\"Bob\"}
  class Robot (0 instances)
";
const PEOPLE_JSON: &str = "{\"classes\":[{\"instances\":[{\"id\":\"ann\",\"value\":{\"id\":\"ann\",\"name\":\"Ann\"}},{\"id\":\"obj:0\",\"value\":{\"id\":\"obj:0\",\"name\":\"Bob\"}}],\"name\":\"Person\"},{\"instances\":[],\"name\":\"Robot\"}],\"variables\":[{\"name\":\"ann\",\"value\":{\"id\":\"ann\",\"name\":\"Ann\"}},{\"name\":\"total\",\"value\":2.0}]}\n";
const PROGRAMS: [&str; 6] = [
    "a = 1\nb = a + 1\nb\n",
    "class Person(this.name)
class Robot
enum Status: OPEN, DONE
ann = Person(\"Ann\")
bob = Person(\"Bob\")
Person(\"Cy\")
ann.friend = bob
team = [ann, bob]
status = Status.OPEN
ratio = 0 / 0
item = {}
item.self = item
team.length
",
    "class Person(this.name)
ann = Person(\"Ann\")
bob = Person(\"Bob\")
ann.friend = bob
bob.friend = ann
\"linked\"
",
    "spare = 1\ndelete spare\nkept = [1, \"two\", null, true]\nkept.length\n",
    "class Room
$Room.area = $Room.width * $Room.depth
r = Room(width=2, depth=3)
Room(width=1, depth=1)
def twice(x) => x * 2
if r.area > 1:
    big = true

twice(r.area)
",
    "quote = \"say \\\"hi\\\"\\tnow\"\nnothing = null\nhuge = 1e300 * 1e300\nquote\n",
];

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-interactive-state-listing-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn file(&self, name: &str, contents: &str) {
        std::fs::write(self.root.join(name), contents).unwrap();
    }

    fn bytes(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.root.join(name)).unwrap()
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
    fn session(&self, arguments: &[&str], input: &str) -> String {
        let output = self.run(arguments, input);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(text(&output.stderr), "", "{input}");
        text(&output.stdout).replacen(BANNER, "", 1)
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

struct Session {
    code: Option<i32>,
    kept: String,
    stderr: String,
    saved: Vec<u8>,
    resaved: Vec<u8>,
    listings: usize,
}

#[test]
fn state_lists_the_session_as_text_and_as_json_while_json_is_on() {
    let workspace = Workspace::new("formats");
    workspace.file("people.nuc", PEOPLE);
    assert_eq!(
        workspace.session(
            &["-i", "people.nuc"],
            ".state\n.json\n.state\n.json off\n.state\n"
        ),
        format!("2\n{PEOPLE_TEXT}json on.\n{PEOPLE_JSON}json off.\n{PEOPLE_TEXT}")
    );
    assert_eq!(
        workspace.session(&["--plain", "--json"], "x = 1\n.state\n.json off\n.state\n"),
        format!("1.0\n{ONE_JSON}json off.\n{ONE}")
    );
}

#[test]
fn state_after_a_run_prints_the_listing_of_the_state_option() {
    let workspace = Workspace::new("runs");
    for program in PROGRAMS {
        workspace.file("program.nuc", program);
        for json in [false, true] {
            let options: &[&str] = if json { &["--json"] } else { &[] };
            let listed = workspace.run(&[&["--state", "program.nuc"], options].concat(), "");
            let session = workspace.run(&[&["-i", "program.nuc"], options].concat(), ".state\n");
            let twice = workspace.run(
                &[&["-i", "--state", "program.nuc"], options].concat(),
                ".state\n",
            );
            for output in [&listed, &session, &twice] {
                assert!(output.status.success(), "{program}\n{output:?}");
                assert_eq!(text(&output.stderr), "", "{program}");
            }
            let separator = if json { "" } else { "\n" };
            let opened = text(&session.stdout);
            assert!(opened.contains(BANNER), "{opened}");
            assert_eq!(
                text(&listed.stdout),
                opened.replacen(BANNER, separator, 1),
                "{program}"
            );
            let (_, listing) = opened.split_once(BANNER).unwrap();
            let heading = if json { "{\"classes\":" } else { "state (" };
            assert!(listing.starts_with(heading), "{listing}");
            assert_eq!(
                text(&twice.stdout),
                format!("{}{BANNER}{listing}", text(&listed.stdout)),
                "{program}"
            );
        }
    }
}

#[test]
fn state_changes_nothing_that_a_session_prints_or_saves() {
    let inputs = [
        ".json on",
        "class Room",
        "$Room.area = $Room.width * $Room.depth",
        "r = Room(width=2, depth=3)",
        "x = missing",
        "r.area",
        "r.width = 5",
        ".undo",
        ".graph on",
        "s = Room(width=1, depth=1)",
        ".graph off",
        "assert(s.area, 2)",
        ".clear",
        ".undo",
        ".load extra.nuc",
        ".save saved.nuc",
        ".undo",
        "[r.area, s.area, Room.length]",
        ".save resaved.nuc",
    ];
    let mut sessions = Vec::new();
    for listed in [false, true] {
        let workspace = Workspace::new(if listed { "listed" } else { "unlisted" });
        workspace.file("extra.nuc", "t = Room(width=3, depth=3)\nt.area\n");
        let mut input = String::new();
        for line in inputs {
            input.push_str(line);
            input.push('\n');
            if listed {
                input.push_str(".state\n");
            }
        }
        let output = workspace.run(&[], &input);
        let stdout = text(&output.stdout);
        let listings = stdout
            .lines()
            .filter(|line| line.starts_with("{\"classes\":"))
            .count();
        let kept: Vec<&str> = stdout
            .lines()
            .filter(|line| !line.starts_with("{\"classes\":"))
            .collect();
        sessions.push(Session {
            code: output.status.code(),
            kept: kept.join("\n"),
            stderr: text(&output.stderr).to_owned(),
            saved: workspace.bytes("saved.nuc"),
            resaved: workspace.bytes("resaved.nuc"),
            listings,
        });
    }
    let listed = sessions.pop().unwrap();
    let unlisted = sessions.pop().unwrap();
    assert_eq!(unlisted.listings, 0);
    assert_eq!(listed.listings, inputs.len());
    assert_eq!(listed.code, unlisted.code);
    assert_eq!(listed.kept, unlisted.kept);
    assert_eq!(listed.stderr, unlisted.stderr);
    assert_eq!(listed.saved, unlisted.saved);
    assert_eq!(listed.resaved, unlisted.resaved);
    assert!(
        listed.kept.contains("Undid 'r.width = 5'."),
        "{}",
        listed.kept
    );
}

#[test]
fn state_prints_no_graph_and_no_empty_line() {
    let workspace = Workspace::new("graph");
    let ran = workspace.session(&[], ".graph on\nx = 1\n");
    assert_eq!(
        workspace.session(&[], ".graph on\nx = 1\n.state\n"),
        format!("{ran}{ONE}")
    );
    assert_eq!(
        workspace.session(&[], ".graph on\nx = 1\n.json on\n.state\n"),
        format!("{ran}json on.\n{ONE_JSON}")
    );
}

#[test]
fn state_lists_an_empty_session_and_follows_clear_undo_and_load() {
    let workspace = Workspace::new("steps");
    workspace.file("extra.nuc", "z = x * 10\nz\n");
    assert_eq!(
        workspace.session(&[], ".state\n.json on\n.state\n"),
        format!("{EMPTY}json on.\n{EMPTY_JSON}")
    );
    assert_eq!(
        workspace.session(
            &[],
            "x = 1\n.clear\n.state\n.undo\n.state\n.load extra.nuc\n.state\n.undo\n.state\n"
        ),
        format!(
            "1\nState cleared.\n{EMPTY}Undid '.clear'.\n{ONE}10\nstate (2 variables, 0 classes)\n  x = 1.0\n  z = 10.0\nUndid '.load extra.nuc'.\n{ONE}"
        )
    );
}

#[test]
fn state_is_a_whole_command_line_around_which_whitespace_is_ignored() {
    let workspace = Workspace::new("whitespace");
    assert_eq!(
        workspace.session(&[], "x = 1\n  .state  \n\t.state\t\n.state\r\n"),
        format!("1\n{ONE}{ONE}{ONE}")
    );
}

#[test]
fn a_state_line_inside_a_pending_block_is_block_source() {
    let workspace = Workspace::new("pending");
    let state = workspace.run(&[], "if true:\n    a = 1\n.state\n\n.state\n");
    let undo = workspace.run(&[], "if true:\n    a = 1\n.undo\n\n.state\n");
    assert_eq!(state.status.code(), undo.status.code());
    assert_eq!(text(&state.stdout), text(&undo.stdout));
    assert_eq!(text(&state.stderr), text(&undo.stderr));
    assert_eq!(text(&state.stdout).replacen(BANNER, "", 1), EMPTY);
}

#[test]
fn help_lists_state_once_after_the_graph_line() {
    let workspace = Workspace::new("help");
    let stdout = workspace.session(&[], ".help\n");
    let help: Vec<&str> = stdout.lines().collect();
    let state = help.iter().position(|line| *line == STATE_HELP).unwrap();
    let graph = help
        .iter()
        .position(|line| line.starts_with(".graph "))
        .unwrap();
    assert!(graph < state, "{stdout}");
    assert_eq!(
        help.iter()
            .filter(|line| line.starts_with(".state"))
            .count(),
        1
    );
}

#[test]
fn the_reference_and_the_specification_document_the_command() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let spec = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    for (document, link) in [
        (&reference, "[NUC 242](nuc-0242.md)"),
        (&spec, "[NUC 242](docs/nuc-0242.md)"),
    ] {
        let (_, section) = document
            .split_once("\n## Interactive state listing\n")
            .expect("the document has a section on the state command");
        let section = section.split("\n## ").next().unwrap_or_default();
        assert!(section.contains(link), "{link}");
        assert!(section.contains("`\\u{7f}`"), "{link}");
    }
    assert!(spec.contains(&format!("`{STATE_HELP}`")));
    assert!(reference.contains("[Interactive state listing](#interactive-state-listing)"));
    assert!(spec.contains("[interactive state listing](#interactive-state-listing)"));
}

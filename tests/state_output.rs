use std::ffi::OsStr;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;

use nucleoid::{ObjectId, Runtime, Value};

const HELP: &str = "Print the program's variables and instances after running";
const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const OPTIONS: &str = "[OPTIONS] [FILE]";
const MISSING_FILE: &str = "the following required arguments were not provided:\n  <FILE>";
const CIRCULAR: &str = "TypeError: Converting circular structure to JSON";
const CIRCULAR_JSON: &str =
    r#"{"error":{"kind":"TypeError","message":"Converting circular structure to JSON"},"#;
const NONE: [&str; 0] = [];

const OK: &str = "a = 1\nb = a + 1\nb";
const MODEL: &str = "class Person(this.name)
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
team.length";
const FRIENDS: &str = "class Person(this.name)
ann = Person(\"Ann\")
bob = Person(\"Bob\")
ann.friend = bob
bob.friend = ann
\"linked\"";
const VALUES: &str = "class Person(this.name)
def twice(x) => x * 2
nan = 0 / 0
inf = 1 / 0
neg = -1 / 0
zero = -0
fn = twice
arrow = x -> x + 1
kind = Person
nothing = undefined
empty = null
today = Date()
stamp = Date.now()
pattern = /ab+c/
text = \"line\\n\\\"quoted\\\" é\"
flags = [true, false]
nested = {a: {b: [1, {c: 2}]}}
\"done\"";
const KINDS: &str = "class Item(this.n)
Item(1)
Item(2)
def setup(start):
    inner = start + 10
    return inner
setup(0)
for it in Item:
    seen = it.n
for each in [1, 2]:
    local = each
if true:
    flag = 3
k = 0
while k < 2:
    k = k + 1
try:
    kept = 4
catch e:
    never = 5
try:
    tried = 1
    throw \"stop\"
catch e:
    caught = 2
gone = 1
delete gone
ann = Item(5)
ann = 6
k";
const INSTANCES: &str = "class Person(this.name)
class Student(this.school) extends Person
class Address(this.city)
class Country(this.code)
ann = Person(\"Ann\")
sam = Student(\"Uni\")
ann.address = Address(\"Paris\")
$Person.country = Country(\"FR\")
team = [Person(\"A\"), Person(\"B\")]
[Person.length, Student.length, Address.length, Country.length]";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-state-output-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("folder.nuc")).unwrap();
        let workspace = Self { root };
        workspace
            .file("ok.nuc", OK)
            .file("model.nuc", MODEL)
            .file("friends.nuc", FRIENDS)
            .file("values.nuc", VALUES)
            .file("kinds.nuc", KINDS)
            .file("instances.nuc", INSTANCES)
            .file("assert.nuc", "a = 1\nassert(a, 2)\nb = a + 1\nb")
            .file("fails.nuc", "c = 3\nmissing")
            .file("syntax.nuc", "y = 1\nx = [1,, 2]")
            .file("circular.nuc", "item = {}\nitem.self = item\nitem")
            .file("steps.nuc", "a = 1\nb = 2\nc = 3\nd = 4")
            .file("empty.nuc", "")
            .file(
                "declarations.nuc",
                "class Person(this.name)\ndef twice(x) => x * 2",
            )
            .file("first.nuc", "total = 10\ntotal")
            .file("second.nuc", "share = total / 2\nshare")
            .file(
                "large.nuc",
                "long = 1..=10000\ndeep = (1..=100).reduce((acc, i) -> [acc], [])\nlong.length",
            );
        workspace
    }

    fn file(&self, name: impl AsRef<Path>, source: &str) -> &Self {
        std::fs::write(self.root.join(name), source).unwrap();
        self
    }

    fn run<S: AsRef<OsStr>>(&self, arguments: &[S], input: &str) -> Output {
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
    fn listing(&self, arguments: &[&str]) -> String {
        let fixed = [&["--now", "1700000000000"], arguments].concat();
        let output = self.run(&[&["--state"], &fixed[..]].concat(), "");
        let without = self.run(&fixed, "");
        assert_eq!(output.status.code(), without.status.code(), "{output:?}");
        assert_eq!(output.stderr, without.stderr, "{output:?}");
        let stdout = text(&output.stdout);
        let before = text(&without.stdout);
        assert!(stdout.starts_with(before), "{stdout}\n{before}");
        stdout[before.len()..].to_owned()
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

fn usage_error(message: &str, arguments: &str) -> String {
    let binary = Path::new(env!("CARGO_BIN_EXE_nucleoid"));
    let name = binary.file_name().and_then(|name| name.to_str()).unwrap();
    format!(
        "error: {message}\n\nUsage: {name} {arguments}\n\nFor more information, try '--help'.\n"
    )
}

#[track_caller]
fn assert_output(output: &Output, code: i32, stdout: &str, stderr: &str) {
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    assert_eq!(text(&output.stdout), stdout, "{output:?}");
    assert_eq!(text(&output.stderr), stderr, "{output:?}");
}

#[track_caller]
fn assert_same(listed: &Output, unlisted: &Output) {
    assert_eq!(listed.status.code(), unlisted.status.code(), "{listed:?}");
    assert_eq!(listed.stdout, unlisted.stdout, "{listed:?}");
    assert_eq!(listed.stderr, unlisted.stderr, "{listed:?}");
}

fn ran(source: &str) -> Runtime {
    let mut runtime = Runtime::new();
    runtime.run(source).unwrap();
    runtime
}

fn variables(runtime: &Runtime) -> Vec<(String, String)> {
    runtime
        .state
        .variables()
        .map(|(name, value)| (name.to_owned(), value.to_string()))
        .collect()
}

fn pairs<'a>(expected: &[(&'a str, &'a str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

#[test]
fn variables_keep_their_place_until_deleted_and_join_the_end_when_assigned_again() {
    let runtime = ran("a = 1\nb = 2\nc = 3\na = 4\ndelete b\nd = 5\nb = 6");
    assert_eq!(
        variables(&runtime),
        pairs(&[("a", "4"), ("c", "3"), ("d", "5"), ("b", "6")])
    );
}

#[test]
fn an_undone_run_leaves_variables_and_classes_as_they_were() {
    let mut runtime = ran("class Person(this.name)\na = 1\nb = 2");
    assert!(runtime.run("a = 10\nc = 3\nclass Robot\nmissing").is_err());
    assert_eq!(variables(&runtime), pairs(&[("a", "1"), ("b", "2")]));
    let classes: Vec<&str> = runtime
        .state
        .classes()
        .map(|class| class.name.as_str())
        .collect();
    assert_eq!(classes, ["Person"]);
}

#[test]
fn an_undone_statement_restores_reassigned_and_deleted_variables() {
    let runtime = ran(
        "x = 1\ny = 2\ntry:\n    x = 10\n    delete y\n    throw \"undo\"\ncatch e:\n    z = 3",
    );
    let mut listed = variables(&runtime);
    listed.sort();
    assert_eq!(listed, pairs(&[("x", "1"), ("y", "2"), ("z", "3")]));
    assert_eq!(
        runtime.state.variables().next().map(|(name, _)| name),
        Some("x")
    );
}

#[test]
fn classes_come_in_declaration_order_with_their_own_instances_in_creation_order() {
    let runtime = ran("class Shape
class Person(this.name)
class Student(this.school) extends Person
ann = Person(\"Ann\")
Person(\"Bob\")
sam = Student(\"Uni\")
class Person(this.name)");
    let classes: Vec<(&str, Vec<&str>)> = runtime
        .state
        .classes()
        .map(|class| {
            let instances = class.instances.iter().map(unnamed).collect();
            (class.name.as_str(), instances)
        })
        .collect();
    assert_eq!(
        classes,
        [
            ("Shape", vec![]),
            ("Person", vec!["ann", "obj:N"]),
            ("Student", vec!["sam"]),
        ]
    );
}

fn unnamed(id: &ObjectId) -> &str {
    if id.as_str().starts_with("obj:") {
        "obj:N"
    } else {
        id.as_str()
    }
}

#[test]
fn named_instances_are_variables_that_hold_their_instance() {
    let runtime = ran("class Person(this.name)\nann = Person(\"Ann\")\nPerson(\"Bob\")");
    let listed: Vec<(&str, &Value)> = runtime.state.variables().collect();
    assert!(
        matches!(listed.as_slice(), [("ann", Value::Object(id))] if id.as_str() == "ann"),
        "{listed:?}"
    );
}

#[test]
fn help_lists_the_option_after_graph() {
    let workspace = Workspace::new("help");
    for flag in ["--help", "-h"] {
        let output = workspace.run(&[flag], "");
        assert!(output.status.success(), "{output:?}");
        let help = text(&output.stdout);
        let lines: Vec<&str> = help.lines().collect();
        let graph = lines
            .iter()
            .position(|line| line.trim_start().starts_with("--graph "))
            .unwrap();
        let state = lines[graph + 1];
        assert!(state.trim_start().starts_with("--state "), "{help}");
        assert!(state.ends_with(HELP), "{help}");
        assert_eq!(state.find("Print"), lines[graph].find("Print"), "{help}");
        assert!(
            lines[graph + 2].trim_start().starts_with("--json "),
            "{help}"
        );
        assert_eq!(help.matches("--state").count(), 1, "{help}");
    }
}

#[test]
fn the_text_listing_follows_the_result() {
    let workspace = Workspace::new("text");
    assert_output(
        &workspace.run(&["--state", "ok.nuc"], ""),
        0,
        "2\n\nstate (2 variables, 0 classes)\n  a = 1.0\n  b = 2.0\n",
        "",
    );
}

#[test]
fn the_json_listing_is_one_line_after_the_result() {
    let workspace = Workspace::new("json");
    assert_output(
        &workspace.run(&["--json", "--state", "ok.nuc"], ""),
        0,
        "2.0\n{\"classes\":[],\"variables\":[{\"name\":\"a\",\"value\":1.0},{\"name\":\"b\",\"value\":2.0}]}\n",
        "",
    );
}

#[test]
fn the_listing_shows_objects_instances_and_classes() {
    let workspace = Workspace::new("model");
    let ann = r#"{"friend":{"id":"bob","name":"Bob"},"id":"ann","name":"Ann"}"#;
    let bob = r#"{"id":"bob","name":"Bob"}"#;
    let cy = r#"{"id":"obj:1","name":"Cy"}"#;
    let text_listing = format!(
        "2\n\nstate (7 variables, 2 classes)
  Status = {{\"DONE\":\"DONE\",\"OPEN\":\"OPEN\"}}
  ann = {ann}
  bob = {bob}
  team = [{ann},{bob}]
  status = \"OPEN\"
  ratio = null
  item ({CIRCULAR})
  class Person (3 instances)
    ann = {ann}
    bob = {bob}
    obj:1 = {cy}
  class Robot (0 instances)\n"
    );
    assert_output(
        &workspace.run(&["--state", "model.nuc"], ""),
        0,
        &text_listing,
        "",
    );
    let json_listing = format!(
        "2.0\n{{\"classes\":[{{\"instances\":[{{\"id\":\"ann\",\"value\":{ann}}},{{\"id\":\"bob\",\"value\":{bob}}},{{\"id\":\"obj:1\",\"value\":{cy}}}],\"name\":\"Person\"}},{{\"instances\":[],\"name\":\"Robot\"}}],\"variables\":[{{\"name\":\"Status\",\"value\":{{\"DONE\":\"DONE\",\"OPEN\":\"OPEN\"}}}},{{\"name\":\"ann\",\"value\":{ann}}},{{\"name\":\"bob\",\"value\":{bob}}},{{\"name\":\"team\",\"value\":[{ann},{bob}]}},{{\"name\":\"status\",\"value\":\"OPEN\"}},{{\"name\":\"ratio\",\"value\":null}},{CIRCULAR_JSON}\"name\":\"item\"}}]}}\n"
    );
    assert_output(
        &workspace.run(&["--json", "--state", "model.nuc"], ""),
        0,
        &json_listing,
        "",
    );
}

#[test]
fn every_value_appears_as_the_json_result_shows_it() {
    let workspace = Workspace::new("values");
    let output = workspace.run(&["--now", "1700000000000", "--state", "values.nuc"], "");
    assert_output(
        &output,
        0,
        "done\n\nstate (15 variables, 1 class)
  nan = null
  inf = null
  neg = null
  zero = -0.0
  fn = \"[function]\"
  arrow = \"[function]\"
  kind = \"Person\"
  nothing = null
  empty = null
  today = \"1700000000000\"
  stamp = 1700000000000.0
  pattern = \"ab+c\"
  text = \"line\\n\\\"quoted\\\" é\"
  flags = [true,false]
  nested = {\"a\":{\"b\":[1.0,{\"c\":2.0}]}}
  class Person (0 instances)\n",
        "",
    );
    for line in text(&output.stdout).lines().skip(3) {
        let Some((name, value)) = line.trim_start().split_once(" = ") else {
            continue;
        };
        let result = workspace.run(
            &["--now", "1700000000000", "--json", "values.nuc", "-e", name],
            "",
        );
        assert_output(&result, 0, &format!("{value}\n"), "");
    }
}

#[test]
fn values_that_refer_to_each_other_show_the_error_of_the_json_result() {
    let workspace = Workspace::new("friends");
    let failed = workspace.run(&["--json", "friends.nuc", "-e", "ann"], "");
    assert_output(&failed, 1, "", &format!("-e 1: {CIRCULAR}\n"));
    assert_output(
        &workspace.run(&["--state", "friends.nuc"], ""),
        0,
        &format!(
            "linked\n\nstate (2 variables, 1 class)
  ann ({CIRCULAR})
  bob ({CIRCULAR})
  class Person (2 instances)
    ann ({CIRCULAR})
    bob ({CIRCULAR})\n"
        ),
        "",
    );
    assert_output(
        &workspace.run(&["--json", "--state", "friends.nuc"], ""),
        0,
        &format!(
            "\"linked\"\n{{\"classes\":[{{\"instances\":[{CIRCULAR_JSON}\"id\":\"ann\"}},{CIRCULAR_JSON}\"id\":\"bob\"}}],\"name\":\"Person\"}}],\"variables\":[{CIRCULAR_JSON}\"name\":\"ann\"}},{CIRCULAR_JSON}\"name\":\"bob\"}}]}}\n"
        ),
        "",
    );
}

#[test]
fn the_listing_follows_whatever_the_command_line_prints() {
    let workspace = Workspace::new("prefix");
    let files = [
        "ok.nuc",
        "model.nuc",
        "friends.nuc",
        "values.nuc",
        "kinds.nuc",
        "instances.nuc",
        "assert.nuc",
        "empty.nuc",
        "declarations.nuc",
    ];
    let options: [&[&str]; 6] = [
        &[],
        &["--plain"],
        &["--graph"],
        &["--error-format", "json"],
        &["--max-steps", "100000"],
        &["--graph", "--error-format", "json"],
    ];
    for file in files {
        let text_listing = workspace.listing(&[file]);
        assert!(text_listing.starts_with("\nstate ("), "{text_listing}");
        assert!(text_listing.ends_with('\n'), "{text_listing}");
        let json_listing = workspace.listing(&["--json", file]);
        assert!(json_listing.starts_with("{\"classes\":["), "{json_listing}");
        assert_eq!(json_listing.lines().count(), 1, "{json_listing}");
        for option in options {
            let arguments = [option, &[file]].concat();
            assert_eq!(workspace.listing(&arguments), text_listing, "{arguments:?}");
            let arguments = [option, &["--json", file]].concat();
            assert_eq!(workspace.listing(&arguments), json_listing, "{arguments:?}");
        }
    }
}

#[test]
fn the_listing_comes_after_the_graph() {
    let workspace = Workspace::new("graph");
    let graph =
        "\nlogic graph (2 nodes)\n  a [variable]\n    updates  b\n  b [variable]\n    reads    a\n";
    assert_output(
        &workspace.run(&["--graph", "--state", "ok.nuc"], ""),
        0,
        &format!("2\n{graph}\nstate (2 variables, 0 classes)\n  a = 1.0\n  b = 2.0\n"),
        "",
    );
    assert_output(
        &workspace.run(&["--state", "--json", "--graph", "ok.nuc"], ""),
        0,
        &format!(
            "2.0\n{graph}{{\"classes\":[],\"variables\":[{{\"name\":\"a\",\"value\":1.0}},{{\"name\":\"b\",\"value\":2.0}}]}}\n"
        ),
        "",
    );
}

#[test]
fn failed_assertions_keep_the_listing() {
    let workspace = Workspace::new("assert");
    assert_output(
        &workspace.run(&["--state", "assert.nuc"], ""),
        1,
        "2\n\nstate (2 variables, 0 classes)\n  a = 1.0\n  b = 2.0\n",
        "assertion failed: expected 2, got 1\n",
    );
    let records = workspace.run(&["--error-format", "json", "assert.nuc"], "");
    let listed = workspace.run(&["--error-format", "json", "--state", "assert.nuc"], "");
    assert_eq!(listed.stderr, records.stderr, "{listed:?}");
    assert_eq!(listed.status.code(), Some(1), "{listed:?}");
}

#[test]
fn runs_that_end_in_an_error_print_no_listing() {
    let workspace = Workspace::new("errors");
    let cases: [&[&str]; 9] = [
        &["fails.nuc"],
        &["syntax.nuc"],
        &["folder.nuc"],
        &["missing.nuc"],
        &["--max-steps", "2", "steps.nuc"],
        &["--json", "circular.nuc"],
        &["ok.nuc", "fails.nuc"],
        &["--error-format", "json", "fails.nuc"],
        &["--graph", "--json", "circular.nuc"],
    ];
    for arguments in cases {
        let unlisted = workspace.run(arguments, "");
        assert_eq!(unlisted.status.code(), Some(1), "{unlisted:?}");
        let listed = workspace.run(&[&["--state"], arguments].concat(), "");
        assert_same(&listed, &unlisted);
        assert!(!text(&listed.stdout).contains("state ("), "{listed:?}");
    }
}

#[test]
fn a_check_runs_nothing_and_lists_nothing() {
    let workspace = Workspace::new("check");
    for arguments in [
        ["--check", "--state", "ok.nuc"],
        ["--state", "--check", "model.nuc"],
    ] {
        assert_output(&workspace.run(&arguments, ""), 0, "", "");
    }
    assert_output(
        &workspace.run(&["--check", "--state", "--json", "--graph", "ok.nuc"], ""),
        0,
        "",
        "",
    );
    let unlisted = workspace.run(&["--check", "syntax.nuc"], "");
    let listed = workspace.run(&["--check", "--state", "syntax.nuc"], "");
    assert_eq!(unlisted.status.code(), Some(1), "{unlisted:?}");
    assert_same(&listed, &unlisted);
}

#[test]
fn the_option_without_a_program_is_a_usage_error() {
    let workspace = Workspace::new("usage");
    let cases: [(&[&str], &str); 7] = [
        (&["--state"], "--state <FILE>"),
        (&["--state", "--json"], "--state --json <FILE>"),
        (&["--state", "-i"], "--state --interactive <FILE>"),
        (&["-i", "--state"], "--interactive --state <FILE>"),
        (&["--plain", "--state"], "--plain --state <FILE>"),
        (&["--check", "--state"], "--check --state <FILE>"),
        (&["--state", "--check"], "--state --check <FILE>"),
    ];
    for (arguments, usage) in cases {
        for input in ["", "x = 1\nx\n"] {
            assert_output(
                &workspace.run(arguments, input),
                2,
                "",
                &usage_error(MISSING_FILE, usage),
            );
        }
    }
}

#[test]
fn the_option_given_twice_is_a_usage_error_as_graph_is() {
    let workspace = Workspace::new("twice");
    for arguments in [
        &["--state", "--state", "ok.nuc"][..],
        &["--state", "--state"],
        &["--state", "ok.nuc", "--state"],
    ] {
        assert_output(
            &workspace.run(arguments, ""),
            2,
            "",
            &usage_error(
                "the argument '--state' cannot be used multiple times",
                OPTIONS,
            ),
        );
    }
    assert_output(
        &workspace.run(&["--graph", "--graph", "ok.nuc"], ""),
        2,
        "",
        &usage_error(
            "the argument '--graph' cannot be used multiple times",
            OPTIONS,
        ),
    );
}

#[test]
fn every_source_runs_before_one_listing() {
    let workspace = Workspace::new("sources");
    let output = workspace.run(
        &[
            "--state",
            "first.nuc",
            "second.nuc",
            "--stdin",
            "-e",
            "third = share + piped",
        ],
        "piped = 4\npiped",
    );
    assert_output(
        &output,
        0,
        "9\n\nstate (4 variables, 0 classes)\n  total = 10.0\n  share = 5.0\n  piped = 4.0\n  third = 9.0\n",
        "",
    );
    assert_output(
        &workspace.run(&["--json", "--state", "--stdin"], "a = 1\na"),
        0,
        "1.0\n{\"classes\":[],\"variables\":[{\"name\":\"a\",\"value\":1.0}]}\n",
        "",
    );
    assert_output(
        &workspace.run(&["--state", "-e", "x = 2", "-e", "x * 21"], ""),
        0,
        "42\n\nstate (1 variable, 0 classes)\n  x = 2.0\n",
        "",
    );
}

#[test]
fn the_session_after_a_run_opens_after_the_listing_and_never_lists() {
    let workspace = Workspace::new("session");
    let input = "a\nc = 3\n";
    let listing = "\nstate (2 variables, 0 classes)\n  a = 1.0\n  b = 2.0\n";
    assert_output(
        &workspace.run(&["-i", "--state", "assert.nuc"], input),
        1,
        &format!("2\n{listing}{BANNER}1\n3\n"),
        "assertion failed: expected 2, got 1\n",
    );
    assert_output(
        &workspace.run(&["--plain", "--json", "--state", "-i", "assert.nuc"], input),
        1,
        &format!(
            "2.0\n{{\"classes\":[],\"variables\":[{{\"name\":\"a\",\"value\":1.0}},{{\"name\":\"b\",\"value\":2.0}}]}}\n{BANNER}1.0\n3.0\n"
        ),
        "assertion failed: expected 2, got 1\n",
    );
    assert_output(
        &workspace.run(&["-i", "--state", "ok.nuc"], ".help\n"),
        0,
        &text(&workspace.run(&["-i", "ok.nuc"], ".help\n").stdout).replacen(
            "2\n",
            &format!("2\n{listing}"),
            1,
        ),
        "",
    );
}

#[test]
fn a_session_after_a_failed_run_opens_as_before_without_a_listing() {
    let workspace = Workspace::new("failed-session");
    for input in ["c\n", "missing\n.json\nc = 1\n"] {
        let unlisted = workspace.run(&["-i", "fails.nuc"], input);
        assert_eq!(unlisted.status.code(), Some(1), "{unlisted:?}");
        assert!(text(&unlisted.stdout).starts_with(BANNER), "{unlisted:?}");
        let listed = workspace.run(&["-i", "--state", "fails.nuc"], input);
        assert_same(&listed, &unlisted);
    }
}

#[test]
fn the_clock_and_the_step_limit_apply_to_the_run() {
    let workspace = Workspace::new("limits");
    workspace.file("clock.nuc", "today = Date()\nstamp = Date.now()\nstamp");
    assert_output(
        &workspace.run(&["--now", "1700000000000", "--state", "clock.nuc"], ""),
        0,
        "1700000000000\n\nstate (2 variables, 0 classes)\n  today = \"1700000000000\"\n  stamp = 1700000000000.0\n",
        "",
    );
    assert_output(
        &workspace.run(&["--max-steps", "100", "--state", "steps.nuc"], ""),
        0,
        "4\n\nstate (4 variables, 0 classes)\n  a = 1.0\n  b = 2.0\n  c = 3.0\n  d = 4.0\n",
        "",
    );
}

#[test]
fn empty_and_declaration_only_programs_list_what_they_hold() {
    let workspace = Workspace::new("declarations");
    assert_output(
        &workspace.run(&["--state", "empty.nuc"], ""),
        0,
        "null\n\nstate (0 variables, 0 classes)\n",
        "",
    );
    assert_output(
        &workspace.run(&["--json", "--state", "empty.nuc"], ""),
        0,
        "null\n{\"classes\":[],\"variables\":[]}\n",
        "",
    );
    assert_output(
        &workspace.run(&["--state", "declarations.nuc"], ""),
        0,
        "null\n\nstate (0 variables, 1 class)\n  class Person (0 instances)\n",
        "",
    );
    assert_output(
        &workspace.run(&["--json", "--state", "declarations.nuc"], ""),
        0,
        "null\n{\"classes\":[{\"instances\":[],\"name\":\"Person\"}],\"variables\":[]}\n",
        "",
    );
}

#[test]
fn variables_from_blocks_are_listed_while_locals_and_deleted_names_are_not() {
    let workspace = Workspace::new("kinds");
    assert_output(
        &workspace.run(&["--state", "kinds.nuc"], ""),
        0,
        "2\n\nstate (7 variables, 1 class)
  inner = 10.0
  seen = 2.0
  flag = 3.0
  k = 2.0
  kept = 4.0
  caught = 2.0
  ann = 6.0
  class Item (3 instances)
    obj:0 = {\"id\":\"obj:0\",\"n\":1.0}
    obj:1 = {\"id\":\"obj:1\",\"n\":2.0}
    ann = {\"id\":\"ann\",\"n\":5.0}\n",
        "",
    );
    for name in [
        "start", "it", "each", "local", "never", "tried", "e", "gone",
    ] {
        assert_output(
            &workspace.run(&["kinds.nuc", "-e", name], ""),
            1,
            "",
            &format!("-e 1: ReferenceError: {name} is not defined (line 1, column 1)\n"),
        );
    }
}

#[test]
fn nested_shared_and_subclass_instances_are_listed_under_their_own_class() {
    let workspace = Workspace::new("instances");
    let country = r#"{"code":"FR","id":"$Person.country"}"#;
    let address = r#"{"city":"Paris","id":"ann.address"}"#;
    let ann = format!(r#"{{"address":{address},"country":{country},"id":"ann","name":"Ann"}}"#);
    let sam = format!(r#"{{"country":{country},"id":"sam","school":"Uni"}}"#);
    let first = format!(r#"{{"country":{country},"id":"obj:0","name":"A"}}"#);
    let second = format!(r#"{{"country":{country},"id":"obj:1","name":"B"}}"#);
    assert_output(
        &workspace.run(&["--state", "instances.nuc"], ""),
        0,
        &format!(
            "3,1,1,1\n\nstate (3 variables, 4 classes)
  ann = {ann}
  sam = {sam}
  team = [{first},{second}]
  class Person (3 instances)
    ann = {ann}
    obj:0 = {first}
    obj:1 = {second}
  class Student (1 instance)
    sam = {sam}
  class Address (1 instance)
    ann.address = {address}
  class Country (1 instance)
    $Person.country = {country}\n"
        ),
        "",
    );
}

#[test]
fn large_values_are_listed_whole_as_the_json_result_shows_them() {
    let workspace = Workspace::new("large");
    let output = workspace.run(&["--state", "large.nuc"], "");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let stdout = text(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines[..3], ["10000", "", "state (2 variables, 0 classes)"]);
    for (line, name) in lines[3..].iter().zip(["long", "deep"]) {
        let result = workspace.run(&["--json", "large.nuc", "-e", name], "");
        assert!(result.status.success(), "{result:?}");
        let json = text(&result.stdout).trim_end();
        assert_eq!(*line, format!("  {name} = {json}"));
    }
    assert_eq!(lines.len(), 5);
    assert_eq!(lines[3].matches(',').count(), 9_999);
    assert!(lines[4].starts_with(&format!("  deep = {}", "[".repeat(101))));
}

#[test]
fn inline_texts_and_files_named_like_the_option_keep_running() {
    let workspace = Workspace::new("names");
    workspace.file("--state", "x = 7\nx");
    assert_output(&workspace.run(&["--", "--state"], ""), 0, "7\n", "");
    assert_output(
        &workspace.run(&["--state", "--", "--state"], ""),
        0,
        "7\n\nstate (1 variable, 0 classes)\n  x = 7.0\n",
        "",
    );
    for arguments in [["-e", "--state"], ["--eval", "--state"]] {
        assert_output(
            &workspace.run(&arguments, ""),
            1,
            "",
            "ReferenceError: state is not defined (line 1, column 1)\n",
        );
    }
    assert_output(
        &workspace.run(&["--eval=--state"], ""),
        1,
        "",
        "ReferenceError: state is not defined (line 1, column 1)\n",
    );
    assert_output(
        &workspace.run(&NONE, "1 + 1\n"),
        0,
        &format!("{BANNER}2\n"),
        "",
    );
}

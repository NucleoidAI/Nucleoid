use std::ffi::OsStr;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;

use serde_json::{Map, Value, json};

type Record = Map<String, Value>;

const JSON: [&str; 2] = ["--error-format", "json"];
const HUMAN: [&str; 2] = ["--error-format", "human"];
const NONE: [&str; 0] = [];
const HELP: &str = "Print errors and failed assertions as text or as JSON lines";
const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const SESSION: &str = "a\nmissing\nassert(1, 2)\nthrow \"x\"\n.json\n[1, 2]\n";
const MAX_VALUE_NESTING: usize = 126;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Naming {
    Unnamed,
    Named,
}

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-json-diagnostics-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("folder.nuc")).unwrap();
        let workspace = Self { root };
        workspace
            .file("ok.nuc", "x = 41\nx + 1")
            .file(
                "model.nuc",
                "class Room\n$Room.area = $Room.width * $Room.depth",
            )
            .file("assert.nuc", "a = 1\nassert(a, 2)\na")
            .file(
                "asserts.nuc",
                "b = a + 1\nassert(b, 5)\nassert(b, 2)\nassert(b, \"3\")\nb",
            )
            .file("reference.nuc", "c = 3\nmissing")
            .file("syntax.nuc", "y = 1\nx = [1,, 2]")
            .file("operation.nuc", "y = 1\nx = y |> foo")
            .file("throw.nuc", "c = 1\nthrow \"boom\"")
            .file("circular.nuc", "item = {}\nitem.self = item\nitem")
            .file("steps.nuc", "a = 1\nb = 2\nc = 3\nd = 4")
            .file("binary.nuc", b"x = 1\n\xff\n");
        workspace
    }

    fn file(&self, name: impl AsRef<Path>, source: impl AsRef<[u8]>) -> &Self {
        std::fs::write(self.root.join(name), source).unwrap();
        self
    }

    fn run<S: AsRef<OsStr>>(&self, arguments: &[S], input: impl AsRef<[u8]>) -> Output {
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
    fn diagnose<S: AsRef<OsStr>>(
        &self,
        arguments: &[S],
        input: &str,
        naming: Naming,
    ) -> Vec<Record> {
        let arguments: Vec<&OsStr> = arguments.iter().map(AsRef::as_ref).collect();
        let default = self.run(&arguments, input);
        let human = self.run(&[&options(HUMAN), &arguments[..]].concat(), input);
        let json = self.run(&[&options(JSON), &arguments[..]].concat(), input);
        let context = format!("{arguments:?}\n{human:?}\n{json:?}");
        assert_eq!(default.status.code(), human.status.code(), "{context}");
        assert_eq!(default.stdout, human.stdout, "{context}");
        assert_eq!(default.stderr, human.stderr, "{context}");
        assert_eq!(json.status.code(), human.status.code(), "{context}");
        assert_eq!(json.stdout, human.stdout, "{context}");
        let records = records(&json.stderr);
        assert_eq!(rendered(&records, naming), text(&human.stderr), "{context}");
        records
    }

    #[track_caller]
    fn json_of(&self, sources: &[&str]) -> Value {
        let mut arguments = vec!["--json"];
        arguments.extend(inline(sources));
        let output = self.run(&arguments, "");
        assert!(output.status.success(), "{sources:?} {output:?}");
        serde_json::from_str(text(&output.stdout)).unwrap()
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

fn options(option: [&'static str; 2]) -> Vec<&'static OsStr> {
    option.into_iter().map(OsStr::new).collect()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

fn inline<'source>(sources: &[&'source str]) -> Vec<&'source str> {
    sources.iter().flat_map(|source| ["-e", *source]).collect()
}

#[track_caller]
fn records(stderr: &[u8]) -> Vec<Record> {
    let stderr = text(stderr);
    assert!(stderr.is_empty() || stderr.ends_with('\n'), "{stderr}");
    let mut records = Vec::new();
    for line in stderr.split_terminator('\n') {
        let value: Value =
            serde_json::from_str(line).unwrap_or_else(|error| panic!("{error}: {line}"));
        check_canonical(line, &value);
        let Value::Object(record) = value else {
            panic!("{line}");
        };
        assert!(record.keys().is_sorted(), "{line}");
        check_schema(&record);
        records.push(record);
    }
    records
}

#[track_caller]
fn check_canonical(line: &str, value: &Value) {
    let (skeleton, numbers) = masked(line);
    assert_eq!(masked(&value.to_string()).0, skeleton, "{line}");
    for number in numbers {
        assert_eq!(canonical(number), number, "{line}");
    }
}

fn masked(json: &str) -> (String, Vec<&str>) {
    let mut skeleton = String::with_capacity(json.len());
    let mut numbers = Vec::new();
    let mut number_start = None;
    let mut in_string = false;
    let mut escaped = false;
    for (index, character) in json.char_indices() {
        if let Some(start) = number_start {
            if character.is_ascii_digit() || matches!(character, '+' | '-' | '.' | 'e' | 'E') {
                continue;
            }
            numbers.push(&json[start..index]);
            number_start = None;
        }
        if in_string {
            in_string = escaped || character != '"';
            escaped = !escaped && character == '\\';
        } else if character == '"' {
            in_string = true;
        } else if character == '-' || character.is_ascii_digit() {
            number_start = Some(index);
            skeleton.push('#');
            continue;
        }
        skeleton.push(character);
    }
    numbers.extend(number_start.map(|start| &json[start..]));
    (skeleton, numbers)
}

fn canonical(number: &str) -> String {
    if number.contains(['.', 'e', 'E']) {
        serde_json::to_string(&number.parse::<f64>().unwrap()).unwrap()
    } else {
        number.parse::<i64>().unwrap().to_string()
    }
}

#[track_caller]
fn check_schema(record: &Record) {
    const REQUIRED: [&str; 3] = ["kind", "message", "source"];
    for name in REQUIRED {
        assert!(record.get(name).is_some_and(Value::is_string), "{record:?}");
    }
    let optional: &[&str] = match string(record, "kind") {
        "ReadError" => &[],
        "SyntaxError" | "ReferenceError" | "TypeError" | "RenderError" => &["line", "column"],
        "Thrown" => &["line", "column", "value"],
        "AssertionFailure" => &["expected", "actual"],
        other => panic!("unknown kind {other}"),
    };
    for name in record.keys() {
        let name = name.as_str();
        assert!(
            REQUIRED.contains(&name) || optional.contains(&name),
            "{record:?}"
        );
    }
    assert_eq!(
        record.contains_key("line"),
        record.contains_key("column"),
        "{record:?}"
    );
    for name in ["line", "column"] {
        if let Some(number) = record.get(name) {
            assert!(
                number.as_u64().is_some_and(|number| number >= 1),
                "{record:?}"
            );
        }
    }
}

fn string<'record>(record: &'record Record, name: &str) -> &'record str {
    record[name].as_str().unwrap()
}

fn rendered(records: &[Record], naming: Naming) -> String {
    let mut text = String::new();
    for record in records {
        let source = string(record, "source");
        let kind = string(record, "kind");
        let message = string(record, "message");
        let prefix = match naming {
            Naming::Unnamed => String::new(),
            Naming::Named => format!("{source}: "),
        };
        let position = match (record.get("line"), record.get("column")) {
            (Some(line), Some(column)) => format!(" (line {line}, column {column})"),
            _ => String::new(),
        };
        let line = match kind {
            "ReadError" => format!("nucleoid: cannot read {source}: {message}"),
            "Thrown" => format!("{prefix}{message}{position}"),
            "RenderError" => format!("{prefix}TypeError: {message}{position}"),
            "AssertionFailure" => format!("{prefix}assertion failed: {message}"),
            _ => format!("{prefix}{kind}: {message}{position}"),
        };
        text.push_str(&line);
        text.push('\n');
    }
    text
}

fn record(members: Value) -> Record {
    let Value::Object(record) = members else {
        panic!("{members}");
    };
    record
}

fn kinds(records: &[Record]) -> Vec<&str> {
    records
        .iter()
        .map(|record| string(record, "kind"))
        .collect()
}

fn description_column(line: &str) -> Option<usize> {
    let (_, description) = line.trim_start().split_once("  ")?;
    Some(line.len() - description.trim_start().len())
}

#[test]
fn every_diagnostic_is_one_json_line() {
    let workspace = Workspace::new("kinds");
    for (arguments, expected) in [
        (
            &["syntax.nuc"][..],
            json!({"column": 10, "kind": "SyntaxError", "line": 2, "message": "Unexpected ','", "source": "syntax.nuc"}),
        ),
        (
            &["reference.nuc"],
            json!({"column": 1, "kind": "ReferenceError", "line": 2, "message": "missing is not defined", "source": "reference.nuc"}),
        ),
        (
            &["-e", "x = 1\nx()"],
            json!({"column": 1, "kind": "TypeError", "line": 2, "message": "x is not a function", "source": "-e 1"}),
        ),
        (
            &["--max-steps", "3", "steps.nuc"],
            json!({"column": 1, "kind": "TypeError", "line": 4, "message": "Step limit exceeded", "source": "steps.nuc"}),
        ),
        (
            &["-e", "[a, b] = [1, 2]"],
            json!({"column": 1, "kind": "SyntaxError", "line": 1, "message": "Cannot assign to [a,b]", "source": "-e 1"}),
        ),
        (
            &["throw.nuc"],
            json!({"column": 1, "kind": "Thrown", "line": 2, "message": "boom", "source": "throw.nuc", "value": "boom"}),
        ),
        (
            &["--json", "circular.nuc"],
            json!({"kind": "RenderError", "message": "Converting circular structure to JSON", "source": "circular.nuc"}),
        ),
        (
            &["assert.nuc"],
            json!({"actual": 1.0, "expected": 2.0, "kind": "AssertionFailure", "message": "expected 2, got 1", "source": "assert.nuc"}),
        ),
        (
            &["-e", "assert(\"2\", 2)"],
            json!({"actual": "2", "expected": 2.0, "kind": "AssertionFailure", "message": "expected 2, got 2", "source": "-e 1"}),
        ),
        (
            &["operation.nuc"],
            json!({"kind": "TypeError", "message": "foo is not an operation", "source": "operation.nuc"}),
        ),
    ] {
        let records = workspace.diagnose(arguments, "", Naming::Unnamed);
        assert_eq!(records, [record(expected)], "{arguments:?}");
    }
    for (source, reason) in [
        ("absent.nuc", None),
        ("folder.nuc", None),
        ("binary.nuc", Some("stream did not contain valid UTF-8")),
    ] {
        let records = workspace.diagnose(&[source], "", Naming::Unnamed);
        assert_eq!(kinds(&records), ["ReadError"], "{source}");
        assert_eq!(string(&records[0], "source"), source);
        if let Some(reason) = reason {
            assert_eq!(string(&records[0], "message"), reason);
        }
    }
}

#[test]
fn json_and_human_reports_agree_for_one_and_several_sources() {
    let workspace = Workspace::new("agree");
    for (arguments, naming, expected) in [
        (&["ok.nuc"][..], Naming::Unnamed, &[][..]),
        (
            &["assert.nuc", "asserts.nuc"],
            Naming::Named,
            &["AssertionFailure"; 3],
        ),
        (
            &["asserts.nuc", "assert.nuc"],
            Naming::Named,
            &["ReferenceError"],
        ),
        (
            &["assert.nuc", "reference.nuc", "throw.nuc"],
            Naming::Named,
            &["ReferenceError"],
        ),
        (
            &["ok.nuc", "throw.nuc", "-e", "after = 1"],
            Naming::Named,
            &["Thrown"],
        ),
        (
            &["ok.nuc", "syntax.nuc", "absent.nuc"],
            Naming::Named,
            &["SyntaxError"],
        ),
        (
            &["ok.nuc", "absent.nuc", "syntax.nuc"],
            Naming::Named,
            &["ReadError"],
        ),
        (
            &["assert.nuc", "--json", "circular.nuc"],
            Naming::Named,
            &["RenderError"],
        ),
        (
            &[
                "-e",
                "x = 2",
                "-e",
                "assert(x, 3)",
                "-e",
                "assert(x * 2, 5)\nx",
            ],
            Naming::Named,
            &["AssertionFailure"; 2],
        ),
        (
            &["-e", "assert(1, 2)\nassert(\"a\", \"b\")"],
            Naming::Unnamed,
            &["AssertionFailure"; 2],
        ),
        (
            &["model.nuc", "-e", "r = Room(width=2)", "-e", "r.width()"],
            Naming::Named,
            &["TypeError"],
        ),
        (
            &["--max-steps", "3", "ok.nuc", "steps.nuc"],
            Naming::Named,
            &["TypeError"],
        ),
        (
            &["--now", "0", "-e", "assert(Date.now(), 1)"],
            Naming::Unnamed,
            &["AssertionFailure"],
        ),
    ] {
        let records = workspace.diagnose(arguments, "", naming);
        assert_eq!(kinds(&records), expected, "{arguments:?}");
    }
    let records = workspace.diagnose(
        &["assert.nuc", "asserts.nuc", "-e", "assert(9, 8)"],
        "",
        Naming::Named,
    );
    let sources: Vec<&str> = records
        .iter()
        .map(|record| string(record, "source"))
        .collect();
    assert_eq!(
        sources,
        ["assert.nuc", "asserts.nuc", "asserts.nuc", "-e 1"]
    );
    let messages: Vec<&str> = records
        .iter()
        .map(|record| string(record, "message"))
        .collect();
    assert_eq!(
        messages,
        [
            "expected 2, got 1",
            "expected 5, got 2",
            "expected 3, got 2",
            "expected 8, got 9"
        ]
    );
    assert_eq!(records[1]["expected"], json!(5.0));
    assert_eq!(records[2]["expected"], json!("3"));
}

#[test]
fn the_option_may_stand_anywhere_and_names_every_source() {
    let workspace = Workspace::new("placement");
    let expected = workspace.run(&["--error-format", "json", "assert.nuc", "asserts.nuc"], "");
    assert_eq!(records(&expected.stderr).len(), 3, "{expected:?}");
    for arguments in [
        &["assert.nuc", "--error-format", "json", "asserts.nuc"][..],
        &["assert.nuc", "asserts.nuc", "--error-format", "json"],
        &["--error-format=json", "assert.nuc", "asserts.nuc"],
    ] {
        let output = workspace.run(arguments, "");
        assert_eq!(
            output.status.code(),
            expected.status.code(),
            "{arguments:?}"
        );
        assert_eq!(output.stdout, expected.stdout, "{arguments:?}");
        assert_eq!(output.stderr, expected.stderr, "{arguments:?}");
    }
    for (arguments, source) in [
        (&["reference.nuc"][..], "reference.nuc"),
        (&["-e", "missing"], "-e 1"),
        (&["--eval", "missing"], "-e 1"),
        (&["--eval=missing"], "-e 1"),
        (&["--stdin"], "--stdin"),
    ] {
        let records = workspace.diagnose(arguments, "missing", Naming::Unnamed);
        assert_eq!(kinds(&records), ["ReferenceError"], "{arguments:?}");
        assert_eq!(string(&records[0], "source"), source, "{arguments:?}");
    }
}

#[test]
fn standard_input_and_checks_report_in_json() {
    let workspace = Workspace::new("stdin-check");
    for (arguments, input, naming, expected) in [
        (
            &["--stdin"][..],
            "x = [1,, 2]",
            Naming::Unnamed,
            &["SyntaxError"][..],
        ),
        (
            &["--stdin"],
            "assert(1, 2)\nassert(3, 4)",
            Naming::Unnamed,
            &["AssertionFailure"; 2],
        ),
        (
            &["ok.nuc", "--stdin", "-e", "x"],
            "throw [x]",
            Naming::Named,
            &["Thrown"],
        ),
        (
            &["--stdin"],
            "\u{feff}x = 1",
            Naming::Unnamed,
            &["SyntaxError"],
        ),
        (
            &["--check", "syntax.nuc"],
            "",
            Naming::Unnamed,
            &["SyntaxError"],
        ),
        (
            &["--check", "reference.nuc", "throw.nuc", "assert.nuc"],
            "",
            Naming::Named,
            &[],
        ),
        (
            &["--check", "ok.nuc", "operation.nuc"],
            "",
            Naming::Named,
            &["TypeError"],
        ),
        (
            &["--check", "ok.nuc", "absent.nuc"],
            "",
            Naming::Named,
            &["ReadError"],
        ),
        (
            &["--check", "-e", "1", "-e", "x = (1"],
            "",
            Naming::Named,
            &["SyntaxError"],
        ),
        (
            &["--check", "--stdin"],
            "y = 1\nx = [1,, 2]",
            Naming::Unnamed,
            &["SyntaxError"],
        ),
        (
            &["--check", "ok.nuc", "--stdin"],
            "x = [1,, 2]",
            Naming::Named,
            &["SyntaxError"],
        ),
    ] {
        let records = workspace.diagnose(arguments, input, naming);
        assert_eq!(kinds(&records), expected, "{arguments:?} {input:?}");
    }
    let output = workspace.run(&["--error-format", "json", "--stdin"], b"x = 1\n\xff");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert_eq!(
        records(&output.stderr),
        [record(
            json!({"kind": "ReadError", "message": "stream did not contain valid UTF-8", "source": "--stdin"})
        )]
    );
}

#[test]
fn the_run_before_a_session_follows_the_option_and_the_session_stays_human() {
    let workspace = Workspace::new("session");
    for (sources, naming) in [
        (&["ok.nuc"][..], Naming::Unnamed),
        (&["assert.nuc"], Naming::Unnamed),
        (&["assert.nuc", "asserts.nuc"], Naming::Named),
        (&["assert.nuc", "reference.nuc"], Naming::Named),
        (&["throw.nuc"], Naming::Unnamed),
        (&["syntax.nuc"], Naming::Unnamed),
        (&["absent.nuc"], Naming::Unnamed),
        (&["--json", "circular.nuc"], Naming::Unnamed),
    ] {
        let human_run = workspace.run(sources, "");
        let json_run = workspace.run(&[&JSON[..], sources].concat(), "");
        let human = workspace.run(&[&["-i", "--plain"][..], sources].concat(), SESSION);
        let json = workspace.run(&[&JSON[..], &["-i", "--plain"], sources].concat(), SESSION);
        let context = format!("{sources:?}\n{human:?}\n{json:?}");
        assert_eq!(json.status.code(), human.status.code(), "{context}");
        assert_eq!(json.stdout, human.stdout, "{context}");
        assert!(text(&human.stdout).contains(BANNER), "{context}");
        let session = human.stderr.strip_prefix(&human_run.stderr[..]).unwrap();
        assert!(
            text(session).contains("ReferenceError: missing is not defined"),
            "{context}"
        );
        assert_eq!(
            json.stderr,
            [&json_run.stderr[..], session].concat(),
            "{context}"
        );
        assert_eq!(
            rendered(&records(&json_run.stderr), naming),
            text(&human_run.stderr),
            "{context}"
        );
    }
    for options in [&["-i", "--plain"][..], &["--plain"], &["-i"]] {
        let human = workspace.run(options, SESSION);
        let json = workspace.run(&[options, &JSON[..]].concat(), SESSION);
        assert_eq!(json.status.code(), human.status.code(), "{options:?}");
        assert_eq!(json.stdout, human.stdout, "{options:?}");
        assert_eq!(json.stderr, human.stderr, "{options:?}");
        assert!(text(&json.stdout).starts_with(BANNER), "{options:?}");
    }
}

#[test]
fn thrown_values_carry_their_json() {
    let workspace = Workspace::new("thrown");
    let lamp = "class Lamp\nlamp = Lamp(watts=60, tags=[\"desk\"])";
    let item = "item = {a: 1, b: {c: [1, \"d\"]}}";
    for (setup, thrown) in [
        (None, "\"text\""),
        (None, "\"\""),
        (None, "42"),
        (None, "-0.5"),
        (None, "1e300"),
        (None, "1 / 0"),
        (None, "true"),
        (None, "false"),
        (None, "null"),
        (None, "[]"),
        (None, "[1, \"two\", [3, [false, null]]]"),
        (Some(item), "item"),
        (Some(item), "[item, [item.b]]"),
        (Some(lamp), "lamp"),
        (Some(lamp), "Lamp"),
        (None, "Date(0)"),
        (None, "/a+b/"),
        (None, "(x) => x"),
    ] {
        let throw = format!("throw {thrown}");
        let thrown_sources: Vec<&str> = setup.into_iter().chain([throw.as_str()]).collect();
        let naming = match setup {
            Some(_) => Naming::Named,
            None => Naming::Unnamed,
        };
        let records = workspace.diagnose(&inline(&thrown_sources), "", naming);
        assert_eq!(kinds(&records), ["Thrown"], "{thrown}");
        let returned: Vec<&str> = setup.into_iter().chain([thrown]).collect();
        assert_eq!(
            records[0]["value"],
            workspace.json_of(&returned),
            "{thrown}"
        );
        assert_eq!(records[0]["line"], 1, "{thrown}");
    }
}

#[test]
fn values_without_a_faithful_json_are_left_out() {
    let workspace = Workspace::new("unserializable");
    for thrown in ["throw {a: 1}", "class Lamp\nthrow [1, Lamp(watts=60)]"] {
        let records = workspace.diagnose(&inline(&[thrown]), "", Naming::Unnamed);
        assert_eq!(kinds(&records), ["Thrown"], "{thrown}");
        assert!(!records[0].contains_key("value"), "{records:?}");
    }
    let records = workspace.diagnose(&inline(&["throw {a: 1}"]), "", Naming::Unnamed);
    assert!(
        string(&records[0], "message").starts_with("[object "),
        "{records:?}"
    );

    let circular = "loop = {}\nloop.self = loop";
    let records = workspace.diagnose(&inline(&[circular, "throw [loop]"]), "", Naming::Named);
    assert!(!records[0].contains_key("value"), "{records:?}");
    let records = workspace.diagnose(&inline(&[circular, "assert(loop, 1)"]), "", Naming::Named);
    assert!(!records[0].contains_key("actual"), "{records:?}");
    assert_eq!(records[0]["expected"], 1.0);

    let records = workspace.diagnose(
        &inline(&["item = {a: 1}", "item.a = 2\nitem.b = 3\nthrow item"]),
        "",
        Naming::Named,
    );
    assert_eq!(
        records[0]["value"],
        workspace.json_of(&["item = {a: 1}", "item"])
    );

    let nested = |depth: usize| format!("l = 1\nrepeat {depth}:\n    l = [l]\n");
    let deepest = nested(MAX_VALUE_NESTING);
    let records = workspace.diagnose(
        &inline(&[&format!("{deepest}throw l")]),
        "",
        Naming::Unnamed,
    );
    assert_eq!(
        records[0]["value"],
        workspace.json_of(&[&format!("{deepest}l")])
    );
    let deeper = nested(MAX_VALUE_NESTING + 1);
    let returned = workspace.run(&["--json", "-e", &format!("{deeper}l")], "");
    assert!(returned.status.success(), "{returned:?}");
    assert!(text(&returned.stdout).starts_with(&"[".repeat(MAX_VALUE_NESTING + 1)));
    let records = workspace.diagnose(&inline(&[&format!("{deeper}throw l")]), "", Naming::Unnamed);
    assert!(!records[0].contains_key("value"), "{records:?}");
    assert_eq!(string(&records[0], "message"), "1");
}

#[test]
fn failed_assertions_carry_expected_and_actual() {
    let workspace = Workspace::new("assertions");
    let setup = "class Lamp\nlamp = Lamp(watts=60)\nitem = {a: [1, {b: null}]}\nother = {a: 1}";
    for (actual, expected) in [
        ("1", "2"),
        ("\"a\"", "\"b\""),
        ("\"2\"", "2"),
        ("true", "false"),
        ("null", "0"),
        ("[1, [2, \"three\"]]", "[1]"),
        ("item", "other"),
        ("lamp", "Lamp(watts=75)"),
        ("lamp.watts", "lamp"),
        ("Date(0)", "Date(1)"),
        ("Lamp", "\"Lamp\""),
    ] {
        let assertion = format!("assert({actual}, {expected})");
        let records = workspace.diagnose(&inline(&[setup, &assertion]), "", Naming::Named);
        assert_eq!(kinds(&records), ["AssertionFailure"], "{assertion}");
        assert_eq!(
            records[0]["actual"],
            workspace.json_of(&[setup, actual]),
            "{assertion}"
        );
        assert_eq!(
            records[0]["expected"],
            workspace.json_of(&[setup, expected]),
            "{assertion}"
        );
    }
    let records = workspace.diagnose(
        &inline(&[
            "x = 1\nassert(x, 2)\nassert(x, 1)\nassert([x], [3])",
            "assert(\"y\", null)\nx",
        ]),
        "",
        Naming::Named,
    );
    let pairs: Vec<(&Value, &Value, &str)> = records
        .iter()
        .map(|record| {
            (
                &record["expected"],
                &record["actual"],
                string(record, "source"),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        [
            (&json!(2.0), &json!(1.0), "-e 1"),
            (&json!([3.0]), &json!([1.0]), "-e 1"),
            (&json!(null), &json!("y"), "-e 2"),
        ]
    );
}

#[test]
fn numbers_keep_the_digits_that_json_output_prints() {
    let workspace = Workspace::new("digits");
    for number in [
        "941.3004193968255",
        "240.66300012702501",
        "0.0009577312039639913",
    ] {
        let returned = workspace.run(&["--json", "-e", number], "");
        assert_eq!(
            text(&returned.stdout),
            format!("{number}\n"),
            "{returned:?}"
        );
        for (source, expected) in [
            (
                format!("throw {number}"),
                format!(
                    "{{\"column\":1,\"kind\":\"Thrown\",\"line\":1,\"message\":\"{number}\",\"source\":\"-e 1\",\"value\":{number}}}\n"
                ),
            ),
            (
                format!("assert({number}, 1)"),
                format!(
                    "{{\"actual\":{number},\"expected\":1.0,\"kind\":\"AssertionFailure\",\"message\":\"expected 1, got {number}\",\"source\":\"-e 1\"}}\n"
                ),
            ),
        ] {
            let human = workspace.run(&["-e", &source], "");
            let json = workspace.run(&["--error-format", "json", "-e", &source], "");
            assert_eq!(json.status.code(), human.status.code(), "{json:?}");
            assert_eq!(json.stdout, human.stdout, "{json:?}");
            assert_eq!(text(&json.stderr), expected, "{json:?}");
            let records = workspace.diagnose(&["-e", source.as_str()], "", Naming::Unnamed);
            assert_eq!(records.len(), 1, "{records:?}");
        }
    }
}

#[test]
fn messages_values_and_names_are_escaped() {
    let workspace = Workspace::new("escaping");
    let thrown = "tab\there \"quoted\" back\\slash\u{1}\u{1f}\r\nünïcødé ✓ 🌿\u{7f}";
    workspace.file(
        "controls.nuc",
        "x = 1\nthrow \"tab\\there \\\"quoted\\\" back\\\\slash\u{1}\u{1f}\\r\\nünïcødé ✓ 🌿\u{7f}\"",
    );
    let output = workspace.run(&["--error-format", "json", "controls.nuc"], "");
    let line = text(&output.stderr);
    for escaped in [
        "\\t",
        "\\\"quoted\\\"",
        "back\\\\slash",
        "\\u0001",
        "\\u001f",
        "\\r\\n",
        "ünïcødé ✓ 🌿\u{7f}",
    ] {
        assert!(line.contains(escaped), "{escaped} {line}");
    }
    assert_eq!(line.matches('\n').count(), 1, "{line}");
    assert!(line.ends_with('\n'), "{line}");
    assert!(
        line.trim_end_matches('\n')
            .chars()
            .all(|character| character >= ' '),
        "{line}"
    );
    let records = workspace.diagnose(&["controls.nuc"], "", Naming::Unnamed);
    assert_eq!(string(&records[0], "message"), thrown);
    assert_eq!(records[0]["value"], thrown);
    assert_eq!(records[0]["line"], 2);

    for (source, message) in [
        ("x = 1 ✓", "Unexpected character '✓'"),
        ("x = \"a\" \\ 2", "Unexpected character '\\'"),
        ("ünïcødé = 1", "Unexpected character 'ü'"),
        ("x = \"ünï", "Unexpected character '\"ünï'"),
    ] {
        let records = workspace.diagnose(&inline(&[source]), "", Naming::Unnamed);
        assert_eq!(kinds(&records), ["SyntaxError"], "{source}");
        assert!(
            string(&records[0], "message").starts_with(message),
            "{records:?}"
        );
    }

    let name = "it's ünïcødé ✓.nuc";
    workspace.file(name, "assert(\"é\", \"e\")");
    let records = workspace.diagnose(
        &[name, "assert.nuc", "it's absent ✓.nuc"],
        "",
        Naming::Named,
    );
    assert_eq!(kinds(&records), ["ReadError"]);
    assert_eq!(string(&records[0], "source"), "it's absent ✓.nuc");
    let records = workspace.diagnose(&[name, "assert.nuc"], "", Naming::Named);
    assert_eq!(string(&records[0], "source"), name);
    assert_eq!(records[0]["actual"], "é");
    assert_eq!(string(&records[1], "source"), "assert.nuc");
}

#[cfg(unix)]
#[test]
fn unix_file_names_are_named_as_displayed() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let workspace = Workspace::new("unix-names");
    let name = "quote\"back\\slash\ttab\nline.nuc";
    workspace.file(name, "missing");
    let records = workspace.diagnose(&[name, "ok.nuc"], "", Naming::Named);
    assert_eq!(string(&records[0], "source"), name);
    let records = workspace.diagnose(&[name], "", Naming::Unnamed);
    assert_eq!(string(&records[0], "source"), name);

    let invalid = OsString::from_vec(b"absent \xff.nuc".to_vec());
    let records = workspace.diagnose(
        &[invalid.as_os_str(), OsStr::new("ok.nuc")],
        "",
        Naming::Named,
    );
    assert_eq!(kinds(&records), ["ReadError"]);
    assert_eq!(
        string(&records[0], "source"),
        Path::new(&invalid).display().to_string()
    );
    assert_eq!(string(&records[0], "source"), "absent \u{fffd}.nuc");
}

#[test]
fn unknown_positions_are_left_out() {
    let workspace = Workspace::new("positions");
    for (arguments, kind) in [
        (&["operation.nuc"][..], "TypeError"),
        (&["--check", "operation.nuc"], "TypeError"),
        (&["absent.nuc"], "ReadError"),
        (&["--json", "circular.nuc"], "RenderError"),
        (&["assert.nuc"], "AssertionFailure"),
    ] {
        let records = workspace.diagnose(arguments, "", Naming::Unnamed);
        assert_eq!(kinds(&records), [kind], "{arguments:?}");
        assert!(
            !records[0].contains_key("line") && !records[0].contains_key("column"),
            "{records:?}"
        );
    }
    let records = workspace.diagnose(&["syntax.nuc"], "", Naming::Unnamed);
    assert_eq!(
        (&records[0]["line"], &records[0]["column"]),
        (&json!(2), &json!(10))
    );
}

#[test]
fn json_and_graph_output_stays_on_standard_output() {
    let workspace = Workspace::new("outputs");
    let graph = "\nlogic graph (1 nodes)\n  a [variable]\n";
    for (options, stdout) in [
        (&["--json"][..], "1.0\n".to_owned()),
        (&["--graph"], format!("1\n{graph}")),
        (&["--json", "--graph"], format!("1.0\n{graph}")),
    ] {
        let arguments = [options, &["assert.nuc"]].concat();
        let records = workspace.diagnose(&arguments, "", Naming::Unnamed);
        assert_eq!(kinds(&records), ["AssertionFailure"], "{options:?}");
        let output = workspace.run(&[&JSON[..], &arguments].concat(), "");
        assert_eq!(text(&output.stdout), stdout, "{options:?}");
        assert_eq!(output.status.code(), Some(1), "{options:?}");
    }
    let records = workspace.diagnose(
        &["--json", "--graph", "ok.nuc", "circular.nuc"],
        "",
        Naming::Named,
    );
    assert_eq!(kinds(&records), ["RenderError"]);
    assert_eq!(string(&records[0], "source"), "circular.nuc");
}

#[test]
fn the_default_and_human_formats_print_the_accepted_text() {
    let workspace = Workspace::new("human");
    for (arguments, code, stdout, stderr) in [
        (&["ok.nuc"][..], 0, "42\n", ""),
        (
            &["assert.nuc"],
            1,
            "1\n",
            "assertion failed: expected 2, got 1\n",
        ),
        (
            &["assert.nuc", "asserts.nuc"],
            1,
            "2\n",
            "assert.nuc: assertion failed: expected 2, got 1\nasserts.nuc: assertion failed: expected 5, got 2\nasserts.nuc: assertion failed: expected 3, got 2\n",
        ),
        (
            &["reference.nuc"],
            1,
            "",
            "ReferenceError: missing is not defined (line 2, column 1)\n",
        ),
        (
            &["ok.nuc", "-e", "missing"],
            1,
            "",
            "-e 1: ReferenceError: missing is not defined (line 1, column 1)\n",
        ),
        (
            &["syntax.nuc"],
            1,
            "",
            "SyntaxError: Unexpected ',' (line 2, column 10)\n",
        ),
        (
            &["--check", "ok.nuc", "operation.nuc"],
            1,
            "",
            "operation.nuc: TypeError: foo is not an operation\n",
        ),
        (&["throw.nuc"], 1, "", "boom (line 2, column 1)\n"),
        (
            &["-e", "throw \"a\nb\""],
            1,
            "",
            "a\nb (line 1, column 1)\n",
        ),
        (
            &["--json", "circular.nuc"],
            1,
            "",
            "TypeError: Converting circular structure to JSON\n",
        ),
        (
            &["binary.nuc"],
            1,
            "",
            "nucleoid: cannot read binary.nuc: stream did not contain valid UTF-8\n",
        ),
    ] {
        for format in [&NONE[..], &HUMAN[..]] {
            let output = workspace.run(&[format, arguments].concat(), "");
            let context = format!("{arguments:?} {output:?}");
            assert_eq!(output.status.code(), Some(code), "{context}");
            assert_eq!(text(&output.stdout), stdout, "{context}");
            assert_eq!(text(&output.stderr), stderr, "{context}");
        }
    }
    let output = workspace.run(&["--error-format", "human", "ok.nuc", "absent.nuc"], "");
    assert!(
        text(&output.stderr).starts_with("nucleoid: cannot read absent.nuc: "),
        "{output:?}"
    );
    assert_eq!(text(&output.stderr).lines().count(), 1, "{output:?}");
}

#[test]
fn an_invalid_format_is_a_usage_error() {
    let workspace = Workspace::new("usage");
    let missing = "error: a value is required for '--error-format <FORMAT>' but none was supplied\n  [possible values: human, json]\n";
    for (arguments, error) in [
        (
            &["--error-format", "xml", "ok.nuc"][..],
            "error: invalid value 'xml' for '--error-format <FORMAT>'\n  [possible values: human, json]\n",
        ),
        (
            &["--error-format", "JSON", "ok.nuc"],
            "error: invalid value 'JSON' for '--error-format <FORMAT>'\n  [possible values: human, json]\n",
        ),
        (&["--error-format=", "ok.nuc"], missing),
        (&["ok.nuc", "--error-format"], missing),
        (
            &[
                "--error-format",
                "json",
                "--error-format",
                "human",
                "ok.nuc",
            ],
            "error: the argument '--error-format <FORMAT>' cannot be used multiple times\n",
        ),
    ] {
        let output = workspace.run(arguments, "");
        assert_eq!(output.status.code(), Some(2), "{arguments:?} {output:?}");
        assert!(output.stdout.is_empty(), "{arguments:?} {output:?}");
        let stderr = text(&output.stderr);
        assert!(stderr.starts_with(error), "{arguments:?} {stderr}");
        assert!(
            stderr.ends_with("\nFor more information, try '--help'.\n"),
            "{stderr}"
        );
    }
}

#[test]
fn help_lists_the_option_under_its_own_heading() {
    let workspace = Workspace::new("help");
    let output = workspace.run(&["--help"], "");
    assert!(output.status.success(), "{output:?}");
    assert_eq!(workspace.run(&["-h"], "").stdout, output.stdout);
    let help = text(&output.stdout);
    let (accepted, diagnostics) = help
        .split_once("\n\nDiagnostics:\n")
        .unwrap_or_else(|| panic!("{help}"));
    assert!(!accepted.contains("error-format"), "{help}");
    assert_eq!(
        diagnostics,
        format!(
            "      --error-format <FORMAT>  {HELP} [default: human] [possible values: human, json]\n"
        ),
        "{help}"
    );
    let options: Vec<&str> = accepted
        .lines()
        .skip_while(|line| *line != "Options:")
        .skip(1)
        .collect();
    let widest = options
        .iter()
        .find(|line| line.trim_start().starts_with("--max-steps <N>  "))
        .unwrap_or_else(|| panic!("{help}"));
    let column = description_column(widest);
    assert_eq!(column, Some("      --max-steps <N>  ".len()), "{help}");
    assert!(options.len() > 5, "{help}");
    for line in options {
        assert_eq!(description_column(line), column, "{line}\n{help}");
    }
    assert!(help.lines().all(|line| !line.ends_with('.')), "{help}");
}

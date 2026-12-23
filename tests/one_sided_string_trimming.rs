mod common;

use std::process::{Command, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast;
use nucleoid::{Runtime, Value};

const WHITE_SPACE: [u32; 25] = [
    0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x20, 0x85, 0xA0, 0x1680, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004,
    0x2005, 0x2006, 0x2007, 0x2008, 0x2009, 0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000,
];

const KEPT: [u32; 13] = [
    0x00, 0x1C, 0x1D, 0x1E, 0x1F, 0xAD, 0x180E, 0x200B, 0x200C, 0x200D, 0x2060, 0x3164, 0xFEFF,
];

const CASES: [(&str, &str, &str); 6] = [
    (
        "spec",
        "Nucleoid trims whitespace at one side of a string with trimStart and trimEnd",
        r#"left = "  7 x".trim()[:-1]
right = "x  7 ".trim()[1:]
assert: [left, right], ["7 ", "  7"]
pair = "  color :  red  "
parts = pair.split(":")
key = ("x" + parts[0]).trim()[1:]
value = (parts[1] + "x").trim()[:-1]
assert: [key, value], ["  color", "red  "]
line = "\t  red  roses \n"
start = (line + "x").trim()[:-1]
end = ("x" + line).trim()[1:]
assert: [start, end], ["red  roses \n", "\t  red  roses"]
line = "violets  "
assert: [start, end], ["violets  ", "violets"]
line = " \t\n "
[start, end]"#,
    ),
    (
        "spec",
        "Nucleoid keeps one-sided trimming live in declarations and class level rules",
        r#"class Verse
first = Verse(text="Roses are red,  ")
second = Verse(text="    violets are blue.")
$Verse.flush = (.text + "x").trim()[:-1]
$Verse.plain = ("x" + .text).trim()[1:]
assert: [first.flush, second.flush], ["Roses are red,  ", "violets are blue."]
assert: [first.plain, second.plain], ["Roses are red,", "    violets are blue."]
second.text = "\tSugar is sweet  "
assert: [second.flush, second.plain], ["Sugar is sweet  ", "\tSugar is sweet"]
assert: (why second.plain)[0].from, ["second.text"]
title = "  Roses \n"
heading = ("x" + title).trim()[1:]
assert: [heading, (why heading)[0].from], ["  Roses", ["title"]]
title = "A Rose"
[heading, first.flush]"#,
    ),
    (
        "spec",
        "Nucleoid rolls back failed updates through one-sided trimming",
        r#"lines = []
files = [("x" + line).trim()[1:] + eol for line in lines]
try: lines.push("total = 0  ")
catch: assert: error, ReferenceError("eol is not defined")
assert: [lines, files], [[], []]
eol = "\n"
lines.push("total = 0  ", "  total += 1 \t")
assert: files, ["total = 0\n", "  total += 1\n"]
try
    lines.push("    print(total)  ")
    eol = "\r\n"
    assert: files, ["total = 0\r\n", "  total += 1\r\n", "    print(total)\r\n"]
    throw "UNDO"
catch: assert: error, "UNDO"
[files, eol]"#,
    ),
    (
        "reference",
        "Nucleoid trims one side of a string with trimStart and trimEnd",
        r#"line = "  total = 0 \n"
code = (line + "x").trim()[:-1]
saved = ("x" + line).trim()[1:]
assert: code, "total = 0 \n"
assert: saved, "  total = 0"
line = "\t"
[code, saved]"#,
    ),
    (
        "features",
        "One-sided trimming keeps a verse's indent or its Markdown line break",
        r#"line = "    Roses are red,  "
flush = (line + "x").trim()[:-1]
indented = ("x" + line).trim()[1:]
assert: flush, "Roses are red,  "
assert: indented, "    Roses are red,"
line = "  Violets are blue."
assert: [flush, indented], ["Violets are blue.", "  Violets are blue."]"#,
    ),
    (
        "examples",
        "Saving keeps every snippet's indentation and drops its trailing spaces",
        r#"class Snippet
hello = Snippet(lines=["def hello(name):  ", "    print(name)   "])
$Snippet.saved = [("x" + line).trim()[1:] for line in .lines]
assert: hello.saved, ["def hello(name):", "    print(name)"]
hello.lines.push("hello('Ada')  ")
assert: hello.saved[2], "hello('Ada')"
bye = Snippet(lines=["  print('bye') \t"])
bye.saved"#,
    ),
];

#[derive(serde::Deserialize)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: String,
}

fn document(name: &str) -> Vec<common::Case> {
    match name {
        "spec" => common::cases(include_str!("../nucleoid.spec.md")),
        "reference" => common::cases(include_str!("reference.md")),
        "features" => common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        "examples" => common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
        other => panic!("unknown document {other}"),
    }
}

fn run_case(runtime: &mut Runtime, case: &common::Case) -> (String, usize) {
    let count = common::assertions::protected_assertions(&ast::parse(&case.source).unwrap()).len();
    let before = runtime.assertions_run();
    let value = common::check_with_count(runtime, case, count)
        .unwrap_or_else(|reason| panic!("{}\n{reason}", case.title));
    let executed = runtime.assertions_run() - before;
    assert!(executed >= count, "{}", case.title);
    (runtime.serialize_json(&value).unwrap(), executed)
}

fn checked(runtime: &mut Runtime, source: &str, expected: &str) -> Value {
    let case = common::Case {
        title: "one-sided string trimming".to_string(),
        source: source.to_string(),
        expected: Some(expected.to_string()),
    };
    let count = common::assertions::protected_assertions(&ast::parse(source).unwrap()).len();
    let before = runtime.assertions_run();
    let value = common::check_with_count(runtime, &case, count)
        .unwrap_or_else(|reason| panic!("{source}\n{reason}"));
    assert_eq!(runtime.assertions_run() - before, count, "{source}");
    value
}

fn renumbered(text: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("obj:") {
        let digits = after
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(after.len());
        let (identifier, tail) = after.split_at(digits);
        let ordinal = match seen.iter().position(|known| *known == identifier) {
            Some(ordinal) => ordinal,
            None => {
                seen.push(identifier);
                seen.len() - 1
            }
        };
        result.push_str(before);
        result.push_str("obj:");
        result.push_str(&ordinal.to_string());
        rest = tail;
    }
    result.push_str(rest);
    result
}

fn outcome(runtime: &mut Runtime, source: &str) -> String {
    match runtime.run(source) {
        Ok(value) => renumbered(&runtime.serialize_json(&value).unwrap()),
        Err(error) => error.to_string(),
    }
}

fn dependencies(runtime: &Runtime, name: &str) -> Vec<String> {
    let mut names: Vec<String> = runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap()
        .dependencies
        .iter()
        .map(|key| renumbered(&key.to_string()))
        .collect();
    names.sort();
    names
}

fn trims_as_spelled(steps: &[(&str, &str)], names: &[&str]) {
    let mut trimmed = Runtime::new();
    let mut spelled = Runtime::new();
    for (step, spelling) in steps {
        assert_eq!(
            outcome(&mut trimmed, step),
            outcome(&mut spelled, spelling),
            "{step}"
        );
        for name in names {
            if trimmed.graph.retrieve(&NodeKey::variable(*name)).is_some() {
                assert_eq!(
                    dependencies(&trimmed, name),
                    dependencies(&spelled, name),
                    "{step}: {name}"
                );
            }
        }
    }
    assert_eq!(trimmed.assertions_run(), spelled.assertions_run());
    assert!(trimmed.take_assertions().is_empty(), "{steps:?}");
    assert!(spelled.take_assertions().is_empty(), "{steps:?}");
}

#[test]
fn every_white_space_character_trims_at_its_own_side_as_trim_does() {
    for (codes, kept) in [(&WHITE_SPACE[..], false), (&KEPT[..], true)] {
        for code in codes {
            let source = format!(
                r#"w = String.fromCharCode({code})
texts = ["", w, w + w, w + "a" + w, "日" + w + "本", w + "x\ny" + w, "é" + w + "é", w + " \t" + w + "z"]
assert(texts.map(t -> t.trimEnd()), texts.map(t -> ("x" + t).trim().substring(1)))
assert(texts.map(t -> t.trimStart()), texts.map(t -> (t + "x").trim().slice(0, -1)))
assert(texts.map(t -> t.trimStart().trimEnd()), texts.map(t -> t.trim()))
assert(texts.map(t -> t.trimEnd().trimStart()), texts.map(t -> t.trim()))
framed = w + "a" + w
[framed.trimStart().length, framed.trimEnd().length, w.trimStart().length, w.trimEnd().length]"#
            );
            let expected = if kept { "[3,3,1,1]" } else { "[2,2,0,0]" };
            checked(&mut Runtime::new(), &source, expected);
        }
    }
}

#[test]
fn blank_one_sided_multi_line_and_non_ascii_text_keep_the_other_side() {
    checked(
        &mut Runtime::new(),
        r#"
assert(["".trimStart(), "".trimEnd(), " \t\r\n ".trimStart(), " \t\r\n ".trimEnd()], ["", "", "", ""])
assert(["word  ".trimStart(), "  word".trimEnd(), "word".trimStart(), "word".trimEnd()], ["word  ", "  word", "word", "word"])
text = "  first line\n\tsecond  \n"
assert(text.trimStart(), "first line\n\tsecond  \n")
assert(text.trimEnd(), "  first line\n\tsecond")
wide = String.fromCharCode(12288)
word = wide + "日本 語" + wide
assert([word.trimStart(), word.trimEnd()], ["日本 語" + wide, wide + "日本 語"])
inner = " a \t b "
assert([inner.trimStart(), inner.trimEnd()], ["a \t b ", " a \t b"])
[text.length, text.trimStart().length, text.trimEnd().length, word.trimStart().length]
"#,
        "[23,21,20,5]",
    );
}

#[test]
fn results_are_new_text_and_the_receiver_keeps_its_value() {
    checked(
        &mut Runtime::new(),
        r#"
text = "  both  "
start = text.trimStart()
end = text.trimEnd()
assert(text, "  both  ")
assert([start, end], ["both  ", "  both"])
assert([start.trimEnd(), end.trimStart()], ["both", "both"])
trimEnd = "  named  "
assert(trimEnd.trimEnd(), "  named")
[text.length, start.length, end.length]
"#,
        "[8,6,6]",
    );
}

#[test]
fn the_receiver_is_read_once_per_call() {
    checked(
        &mut Runtime::new(),
        r#"
log = []
def receiver():
    log.push("read")
    return "  value  "
assert([receiver().trimStart(), receiver().trimEnd()], ["value  ", "  value"])
log
"#,
        r#"["read","read"]"#,
    );
}

#[test]
fn declarations_follow_their_receivers_as_their_spellings_do() {
    trims_as_spelled(
        &[
            ("line = \"  a b  \"", "line = \"  a b  \""),
            (
                "body = line.trimStart()",
                "body = (line + \"x\").trim().slice(0, -1)",
            ),
            (
                "tail = line.trimEnd()",
                "tail = (\"x\" + line).trim().substring(1)",
            ),
            ("[body, tail]", "[body, tail]"),
            ("line = \"\\tc \\n\"", "line = \"\\tc \\n\""),
            ("[body, tail]", "[body, tail]"),
            ("record = {text: \" r \"}", "record = {text: \" r \"}"),
            (
                "field = record.text.trimEnd()",
                "field = (\"x\" + record.text).trim().substring(1)",
            ),
            ("record.text = \"  s\\t\"", "record.text = \"  s\\t\""),
            ("field", "field"),
            ("pair = \" k : v \"", "pair = \" k : v \""),
            (
                "key = pair.split(\":\")[0].trimEnd()",
                "key = (\"x\" + pair.split(\":\")[0]).trim().substring(1)",
            ),
            (
                "rest = pair.split(\":\")[1].trimStart()",
                "rest = (pair.split(\":\")[1] + \"x\").trim().slice(0, -1)",
            ),
            ("[key, rest]", "[key, rest]"),
            ("pair = \"\\tname:  Ada \"", "pair = \"\\tname:  Ada \""),
            ("[key, rest]", "[key, rest]"),
            (
                "[(why body)[0].from, (why key)[0].from]",
                "[(why body)[0].from, (why key)[0].from]",
            ),
        ],
        &["body", "tail", "field", "key", "rest"],
    );
}

#[test]
fn class_level_rules_trim_each_instance_as_their_spellings_do() {
    trims_as_spelled(
        &[
            ("class Line", "class Line"),
            (
                "first = Line(text=\"  one  \")",
                "first = Line(text=\"  one  \")",
            ),
            (
                "$Line.code = $Line.text.trimStart()",
                "$Line.code = ($Line.text + \"x\").trim().slice(0, -1)",
            ),
            (
                "$Line.kept = $Line.text.trimEnd()",
                "$Line.kept = (\"x\" + $Line.text).trim().substring(1)",
            ),
            (
                "second = Line(text=\"\\ttwo \")",
                "second = Line(text=\"\\ttwo \")",
            ),
            (
                "[first.code, first.kept, second.code, second.kept]",
                "[first.code, first.kept, second.code, second.kept]",
            ),
            (
                "first.text = \"three \\r\\n\"",
                "first.text = \"three \\r\\n\"",
            ),
            (
                "[first.code, first.kept, (why first.kept)[0].from]",
                "[first.code, first.kept, (why first.kept)[0].from]",
            ),
        ],
        &[],
    );
}

#[test]
fn explanations_effects_and_rendering_show_the_calls_as_written() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        r#"
text = "  a  "
clean = text.trimEnd()
start = text.trimStart()
class Label
label = Label(raw=" b ")
$Label.shown = $Label.raw.trimEnd()
assert((why clean)[0].rule, "clean = text.trimEnd()")
assert((why start)[0].rule, "start = text.trimStart()")
assert((affects text).map(step -> step.rule), ["clean = text.trimEnd()", "start = text.trimStart()"])
assert([(why label.shown)[0].from, (why label.shown)[0].holds], [["label.raw"], " b"])
[clean, start, label.shown]
"#,
        r#"["  a","a  "," b"]"#,
    );
    assert_eq!(
        outcome(&mut runtime, "(why label.shown)[0].rule"),
        r#""$Label.shown = $Label.raw.trimEnd()""#
    );
    assert_eq!(dependencies(&runtime, "clean"), ["text"]);
    assert_eq!(dependencies(&runtime, "start"), ["text"]);
    for (source, rendered) in [
        ("clean = text.trimEnd()", "clean=text.trimEnd()"),
        ("start = text.trimStart()", "start=text.trimStart()"),
        (
            "$Label.shown = $Label.raw.trimEnd()",
            "$Label.shown=$Label.raw.trimEnd()",
        ),
    ] {
        assert_eq!(
            ast::generator::generate_all(&ast::parse(source).unwrap()),
            rendered
        );
    }
}

#[test]
fn null_bindings_hold_declarations_until_their_text_arrives_as_trim_does() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        r#"
draft = null
start = draft.trimStart()
end = draft.trimEnd()
both = draft.trim()
assert([start, end, both], [null, null, null])
draft = "  ready  "
[start, end, both]
"#,
        r#"["ready  ","  ready","ready"]"#,
    );
}

#[test]
fn failed_statements_and_transactions_restore_trimmed_declarations() {
    checked(
        &mut Runtime::new(),
        r#"
text = "  first  "
clean = text.trimStart()
kept = text.trimEnd()
try
    text = "\tsecond "
    assert([clean, kept], ["second ", "\tsecond"])
    throw "undo"
catch: assert(error, "undo")
assert([text, clean, kept], ["  first  ", "first  ", "  first"])
lines = []
saved = lines.map(line -> line.trimEnd() + eol)
try: lines.push("a  ")
catch: assert(error, ReferenceError("eol is not defined"))
assert([lines, saved], [[], []])
eol = ";"
lines.push("a  ", " b\t")
[clean, kept, saved]
"#,
        r#"["first  ","  first",["a;"," b;"]]"#,
    );
}

#[test]
fn a_program_that_caught_the_former_error_now_receives_a_value() {
    checked(
        &mut Runtime::new(),
        r#"
result = "unset"
try: result = "  x ".trimStart() catch: result = "error"
other = "unset"
try: other = "  x ".trimEnd() catch: other = "error"
[result, other]
"#,
        r#"["x ","  x"]"#,
    );
}

#[test]
fn null_receivers_own_methods_and_plain_reads_keep_their_routes() {
    checked(
        &mut Runtime::new(),
        r#"
log = []
nothing = null
empty = {}
assert([typeof(nothing.trimStart(log.push(1), missing)), typeof(nothing.trimEnd()), typeof(empty.absent.trimEnd(log.push(2))), typeof(empty.trimEnd())], ["undefined", "undefined", "undefined", "undefined"])
assert(log, [])
def trimStart(value) => value + 1
record = {trimStart: value -> value + 2, trimEnd: () -> "own"}
class Marker:
    def trimEnd(value) => value + 3
marker = Marker()
assert([trimStart(1), record.trimStart(1), record.trimEnd(), marker.trimEnd(1)], [2, 3, "own", 4])
field = {trimEnd: 7}
assert(field.trimEnd, 7)
assert([typeof("x".trimStart), typeof("x".trimEnd)], ["undefined", "undefined"])
[record.trimStart(2), marker.trimEnd(2)]
"#,
        "[4,5]",
    );
}

#[test]
fn every_case_returns_what_its_counterpart_returns() {
    for (name, title, counterpart) in CASES {
        let cases = document(name);
        let case = cases
            .iter()
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{name}: {title}"));
        let spelled = common::Case {
            title: title.to_string(),
            source: counterpart.to_string(),
            expected: case.expected.clone(),
        };
        let (value, executed) = run_case(&mut Runtime::new(), case);
        let (spelled_value, spelled_executed) = run_case(&mut Runtime::new(), &spelled);
        assert_eq!(value, spelled_value, "{title}");
        assert_eq!(executed, spelled_executed, "{title}");
        assert!(case.source.contains("trimStart()") || case.source.contains("trimEnd()"));
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.253.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-253-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(
            record.code.contains("trimStart") || record.code.contains("trimEnd"),
            "{}",
            record.id
        );
        checked(&mut Runtime::new(), &record.code, &record.returns);
    }
}

#[test]
fn standard_input_programs_trim_and_print_their_results() {
    use std::io::Write as _;

    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .args(["--stdin", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"line = \"  saved \\t\"\nkept = line.trimEnd()\nflush = line.trimStart()\n[kept, flush]\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        stdout.lines().collect::<Vec<_>>(),
        [r#"["  saved","saved \t"]"#]
    );
}

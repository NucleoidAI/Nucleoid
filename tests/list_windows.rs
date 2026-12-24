mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid lists every run of consecutive items of a list with windows",
    "Nucleoid lists consecutive instances of a class in population order with windows",
    "Nucleoid applies windows in a class level rule and rolls back a size that is not a positive whole number",
];
const REFERENCE_TITLE: &str = "Nucleoid finds the summits among consecutive heights with windows";
const README_TITLE: &str = "Windows keep a three-day average of temperatures live";
const EXAMPLES_TITLE: &str = "Windows keep the average of every three laps live";
const SIZE_ERROR: &str = "windows expects a positive whole number";

const CASE_CALLS: [(&str, &str, &str); 6] = [
    ("readings.windows(3)", "readings", "3"),
    ("Frame.windows(3)", "Frame", "3"),
    ("$Sensor.readings.windows(span)", "$Sensor.readings", "span"),
    ("heights.windows(3)", "heights", "3"),
    ("temps.windows(3)", "temps", "3"),
    ("Lap.windows(3)", "Lap", "3"),
];

const ITEM_KINDS: [&str; 5] = ["number", "string", "object", "list", "mixed"];

const INVALID_SIZES: [&str; 27] = [
    "",
    "0",
    "-0",
    "-1",
    "-2.5",
    "0.5",
    "1.5",
    "Math.sqrt(-1)",
    "1 / 0",
    "-1 / 0",
    "Number.POSITIVE_INFINITY",
    "\"2\"",
    "\"\"",
    "true",
    "false",
    "null",
    "undefined",
    "[2]",
    "[]",
    "{n: 2}",
    "seat",
    "Seat",
    "f",
    "x -> 2",
    "Date(2)",
    "/a/",
    "0, 2",
];

const NEAR_MISSES: [&str; 17] = [
    "windowed",
    "pairwise",
    "chunks",
    "chunked",
    "Chunk",
    "CHUNK",
    "chunk_by",
    "batched",
    "each_slice",
    "groupBy",
    "Windows",
    "WINDOWS",
    "window",
    "sliding",
    "aperture",
    "each_cons",
    "zipWithNext",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn documents() -> [(&'static str, Vec<common::Case>); 4] {
    [
        ("spec", common::cases(include_str!("../nucleoid.spec.md"))),
        ("reference", common::cases(include_str!("reference.md"))),
        (
            "readme",
            common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        ),
        (
            "examples",
            common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
        ),
    ]
}

fn own_titles() -> impl Iterator<Item = &'static str> {
    SPEC_TITLES
        .into_iter()
        .chain([REFERENCE_TITLE, README_TITLE, EXAMPLES_TITLE])
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn windows_calls(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("property: \"windows\" }, arguments: ")
        .count()
}

fn declares_windows_member(source: &str) -> bool {
    let written = format!("{:?}", tree(source));
    written.contains("name: Some(\"windows\")")
        || written.contains("(\"windows\", ")
        || written.contains("property: \"windows\" }, value: ")
}

fn calls_windows(source: &str) -> bool {
    windows_calls(source) > 0 && !declares_windows_member(source)
}

fn spelling(receiver: &str, size: &str) -> String {
    format!("[{receiver}[i:i + {size}] for i in 0..={receiver}.length - {size}]")
}

fn spelled_case(source: &str) -> String {
    let mut spelled = source.to_string();
    for (call, receiver, size) in CASE_CALLS {
        spelled = spelled.replace(call, &spelling(receiver, size));
    }
    spelled
}

fn written_and_spelled(template: &str) -> (String, String) {
    let mut written = String::new();
    let mut spelled = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once("{{") {
        let (call, tail) = after.split_once("}}").unwrap();
        let (receiver, size) = call.split_once('|').unwrap();
        written.push_str(before);
        written.push_str(&format!("{receiver}.windows({size})"));
        spelled.push_str(before);
        spelled.push_str(&spelling(receiver, size));
        rest = tail;
    }
    written.push_str(rest);
    spelled.push_str(rest);
    (written, spelled)
}

fn integral(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => json!(float as i64),
            _ => serde_json::Value::Number(number),
        },
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().map(integral).collect())
        }
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, integral(value)))
                .collect(),
        ),
        other => other,
    }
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

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => {
            let json = renumbered(&runtime.serialize_json(&value).unwrap());
            Ok(integral(serde_json::from_str(&json).unwrap()))
        }
        Err(error) => Err(error.to_string()),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn checked(source: &str) -> Result<serde_json::Value, String> {
    let mut runtime = Runtime::new();
    let result = outcome_in(&mut runtime, source);
    let count = common::assertions::protected_assertions(&tree(source)).len();
    assert_eq!(runtime.assertions_run(), count, "{source}");
    assert!(runtime.take_assertions().is_empty(), "{source}");
    result
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    let json = renumbered(&runtime.serialize_json(&value).unwrap());
    integral(serde_json::from_str(&json).unwrap())
}

fn failure_in(runtime: &mut Runtime, source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = runtime.run(source).expect_err(&format!("{source} raises"));
    (error.kind(), error.message(), error.position())
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    failure_in(&mut Runtime::new(), source)
}

fn dependencies(runtime: &Runtime, name: &str) -> String {
    let reads: Vec<String> = runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap_or_else(|| panic!("{name} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .collect();
    renumbered(&reads.join(","))
}

fn item(kind: &str, index: usize) -> String {
    match kind {
        "number" => ((index * 7) % 10).to_string(),
        "string" => format!("\"{}\"", ["a", "b", "c", "d"][index % 4]),
        "object" => format!("{{v: {index}}}"),
        "list" => format!("[{index}, {}]", index % 3),
        _ => ["null", "1", "\"x\"", "true", "[2]", "{w: 3}"][index % 6].to_string(),
    }
}

fn list(kind: &str, length: usize) -> String {
    let items: Vec<String> = (0..length).map(|index| item(kind, index)).collect();
    format!("[{}]", items.join(", "))
}

fn behaves_alike(steps: &[&str]) -> usize {
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    let mut compared = 0;
    let mut asserted = 0;
    for step in steps {
        let (windowed, longhand) = written_and_spelled(step);
        assert_eq!(
            outcome_in(&mut written, &windowed),
            outcome_in(&mut spelled, &longhand),
            "{windowed}"
        );
        asserted += common::assertions::protected_assertions(&tree(&windowed)).len();
        compared += 1;
    }
    for runtime in [&mut written, &mut spelled] {
        assert_eq!(runtime.assertions_run(), asserted, "{steps:?}");
        assert!(runtime.take_assertions().is_empty(), "{steps:?}");
    }
    compared
}

#[test]
fn only_the_new_cases_call_windows_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut calls = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(calls_windows(&case.source), new, "{}", case.title);
        assert!(!declares_windows_member(&case.source), "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        calls += windows_calls(&case.source);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        run_checked(case, count);
        assertions += count;
    }
    for title in own_titles() {
        let matching = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .filter(|case| case.title == title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    assert_eq!(written, 6);
    assert_eq!(calls, 6);
    assert_eq!(assertions, 9);
    assert_eq!(cases, 1789);
}

#[test]
fn the_audit_finds_every_windows_call_and_no_declared_member() {
    for source in [
        "xs.windows(3)",
        "Seat.windows(2)",
        "f(x).windows(2)",
        "$C.xs.windows($C.n)",
        "[1, 2].windows(1)",
        "`${xs.windows(2)} runs`",
        "f\"{xs.windows(2)} runs\"",
        "\"runs ${xs.windows(2)}\"",
        "t = c ? xs.windows(2) : 0",
        "ys.map(y -> y.xs.windows(2))",
        "xs.windows.length\nh.windows(2)",
        "xs.windows(2, 9)",
        "xs.reverse().windows(2)",
        "xs.windows(3).filter(w -> w[1] == w.max())",
    ] {
        assert!(calls_windows(source), "{source}");
    }
    for source in [
        "xs.chunk(2)",
        "xs.windows",
        "windows(xs, 2)",
        "windows = xs.length",
        "\"xs.windows(2)\"",
        "# xs.windows(2)\nx = 1",
        "xs.windowed(2)",
        "xs.Windows(2)",
        "x is windows",
        "class B:\n    def windows(n) => n\nB().windows(1)",
        "o = {windows: () => 1}\no.windows()",
        "o = {}\no.windows = x -> x\no.windows(2)",
        "def windows(g) => g\nwindows([1])",
    ] {
        assert!(!calls_windows(source), "{source}");
    }
    assert_eq!(
        windows_calls("[xs.windows(2), ys.windows(3), z.zip(xs)]"),
        2
    );
    assert_eq!(windows_calls("s.windows(3).windows(2)"), 2);
}

#[test]
fn every_new_case_gives_what_its_accepted_spelling_gives() {
    let documents = documents();
    let mut rewrites = 0;
    for title in own_titles() {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is in its document"));
        let spelled = spelled_case(&case.source);
        assert_eq!(windows_calls(&spelled), 0, "{title}");
        rewrites += windows_calls(&case.source);
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            assertions,
            common::assertions::protected_assertions(&tree(&spelled)),
            "{title}"
        );
        let original = common::Case {
            title: title.to_string(),
            source: spelled,
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions.len()),
            run_checked(&original, assertions.len()),
            "{title}"
        );
    }
    assert_eq!(rewrites, 6);
}

#[test]
fn the_new_cases_stand_after_nuc_190_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid rolls back a row that is not a list under a standing transpose",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid turns a grid a quarter clockwise with reverse and transpose",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Transposition keeps the months of a sales table live",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Transposition drops the empty columns of a sprite",
            "Counting quantifiers keep every room within its beds",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} is in its document"))
        };
        let positions: Vec<usize> = own.iter().map(|title| position(title)).collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "{}",
            own[0]
        );
        assert!(position(previous) < positions[0], "{}", own[0]);
        assert!(
            positions[positions.len() - 1] < position(following),
            "{}",
            own[0]
        );
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### List and population windows\n\n```\n")
        .expect("the language reference documents windows");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[[2,5,3],[3,4,1]]"));
    for line in [
        "items.windows(size)                    live windows of size consecutive items (NUC 192)",
        "`transpose()` ([NUC 190](nuc-0190.md)), `windows(size)` ([NUC 192](nuc-0192.md)),",
        "| `windows expects a positive whole number` |",
        "[list and population windows](../nucleoid.spec.md#list-and-population-windows)",
        "[NUC 192](nuc-0192.md) adds `windows(size)` to lists and class instance",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let transposition = reference.find("\n### List transposition\n").unwrap();
    let windows = reference
        .find("\n### List and population windows\n")
        .unwrap();
    let stepped = reference.find("\n### Stepped slices\n").unwrap();
    assert!(transposition < windows && windows < stepped);
    assert!(include_str!("../FEATURES.md").contains("[NUC 192](docs/nuc-0192.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 192](nuc-0192.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let transposition = specification.find("\n## List transposition\n").unwrap();
    let stepped = specification.find("\n## Stepped slices\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## List and population windows\n")
        .expect("the specification states windows");
    assert!(transposition < before.len() && before.len() < stepped);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 192](docs/nuc-0192.md)",
        "`TypeError(\"windows expects a positive whole number\")`",
        "`xs.windowed(...)`",
        "`tests/list_windows.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

#[test]
fn windows_give_what_the_accepted_spelling_gives_over_the_grid() {
    let mut programs = 0;
    for kind in ITEM_KINDS {
        for length in 0..=6 {
            let setup = format!("xs = {}\n", list(kind, length));
            for size in ["1", "2", "3", "5", "8"] {
                let longhand = spelling("xs", size);
                let mut forms = vec![
                    (format!("xs.windows({size})"), longhand.clone()),
                    (
                        format!("xs.windows({size}).map(w -> w.length)"),
                        format!("{longhand}.map(w -> w.length)"),
                    ),
                    (
                        format!("def ws() => xs.windows({size})\nws()"),
                        format!("def ws() => {longhand}\nws()"),
                    ),
                    (
                        format!("t = xs.windows({size})\nxs.push(0)\nt"),
                        format!("t = {longhand}\nxs.push(0)\nt"),
                    ),
                    (
                        format!("t = xs.windows({size})\nxs.shift()\nt"),
                        format!("t = {longhand}\nxs.shift()\nt"),
                    ),
                ];
                if size == "2" {
                    forms.push(("xs.windows(2)".to_string(), "xs.zip(xs[1:])".to_string()));
                }
                if size == "1" && kind != "mixed" {
                    forms.push(("xs.windows(1)".to_string(), "xs.map(x -> [x])".to_string()));
                }
                for (written, spelled) in forms {
                    let left = outcome(&format!("{setup}{written}"));
                    let right = outcome(&format!("{setup}{spelled}"));
                    assert!(left.is_ok(), "{setup}{written}: {left:?}");
                    assert_eq!(left, right, "{setup}{written}");
                    programs += 1;
                }
            }
        }
    }
    assert_eq!(programs, 5 * 7 * 5 * 5 + 5 * 7 + 4 * 7);
}

#[test]
fn every_length_and_size_gives_the_windows_that_start_at_each_position() {
    for length in 0..=8_usize {
        let items: Vec<usize> = (0..length).map(|index| (index * 7) % 10).collect();
        let literal: Vec<String> = items.iter().map(ToString::to_string).collect();
        for size in 1..=10_usize {
            let expected: Vec<Vec<usize>> = (0..(length + 1).saturating_sub(size))
                .map(|start| items[start..start + size].to_vec())
                .collect();
            let source = format!("[{}].windows({size})", literal.join(", "));
            assert_eq!(outcome(&source), Ok(json!(expected)), "{source}");
        }
    }
}

#[test]
fn windows_hold_the_items_themselves() {
    for (source, expected) in [
        ("t = [null, 1, 2].windows(2)\nt", json!([[null, 1], [1, 2]])),
        ("t = [null, 1].map(x -> [x])\nt", json!(null)),
        (
            "class P\na = P()\nb = P()\nw = [a, b, a].windows(2)\n[w[0][0] == a, w[1][1] == a, w[0][1] == w[1][0]]",
            json!([true, true, true]),
        ),
        (
            "inner = [1]\nw = [inner, [2]].windows(1)\ninner.push(3)\nw",
            json!([[[1, 3]], [[2]]]),
        ),
        ("xs = [1, 2, 3]\nws = xs.windows(2)\nxs", json!([1, 2, 3])),
        (
            "xs = [{v: 1}, {v: 2}]\nxs.windows(2)",
            json!([[{"v": 1}, {"v": 2}]]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn every_size_that_is_not_a_positive_whole_number_raises_one_type_error() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Empty\nclass Seat(n): this.n = n\nSeat(1)\nseat = Seat(2)\nxs = [1, 2, 3]\nf = x -> 2\nn = null")
        .unwrap();
    for receiver in [
        "[]",
        "[1, 2, 3]",
        "xs",
        "xs.value",
        "Empty",
        "Seat",
        "(1..=3)",
    ] {
        for size in INVALID_SIZES {
            let source = format!("{receiver}.windows({size})");
            let error = runtime.run(&source).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{source}");
            assert_eq!(error.message(), SIZE_ERROR, "{source}");
            assert_eq!(error.position(), Some(Position::new(1, 1)), "{source}");
        }
    }
    for (source, expected) in [
        ("[1, 2, 3].windows(1)", json!([[1], [2], [3]])),
        ("[1, 2, 3].windows(2.0)", json!([[1, 2], [2, 3]])),
        ("[1, 2, 3].windows(3)", json!([[1, 2, 3]])),
        ("[1, 2, 3].windows(4)", json!([])),
        ("[1, 2, 3].windows(1e300)", json!([])),
        ("[1, 2, 3].windows(Number.MAX_INTEGER)", json!([])),
        ("[1, 2, 3].windows(2, 9)", json!([[1, 2], [2, 3]])),
        (
            "[1, 2, 3].windows(2, \"x\", null, 0)",
            json!([[1, 2], [2, 3]]),
        ),
        ("[].windows(1)", json!([])),
        ("Empty.windows(3)", json!([])),
    ] {
        assert_eq!(outcome_in(&mut runtime, source), Ok(expected), "{source}");
    }
    for source in [
        "xs.windows(missing)",
        "xs.windows(0, missing)",
        "xs.windows(2, missing)",
        "Seat.windows(missing)",
    ] {
        let error = runtime.run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Reference, "{source}");
        assert_eq!(error.message(), "missing is not defined", "{source}");
    }
    assert_eq!(
        outcome_in(&mut runtime, "n.windows(missing)"),
        Ok(json!(null))
    );
    assert_eq!(
        outcome_in(&mut runtime, "try: xs.windows(0) catch: error"),
        Ok(json!(format!("TypeError: {SIZE_ERROR}")))
    );
}

#[test]
fn every_invalid_size_rolls_back_the_change_that_brings_it() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Seat(n): this.n = n\nseat = Seat(1)\nf = x -> 2\nxs = [1, 2, 3]\nw = 2\nt = xs.windows(w)\nclass Track\n$Track.legs = $Track.points.windows($Track.span)\ng = Track(points=[1, 2, 3], span=2)")
        .unwrap();
    for size in INVALID_SIZES
        .iter()
        .filter(|size| !size.is_empty() && !size.contains(','))
    {
        for change in [format!("w = {size}"), format!("g.span = {size}")] {
            let error = runtime.run(&change).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{change}");
            assert_eq!(error.message(), SIZE_ERROR, "{change}");
            assert_eq!(
                outcome_in(&mut runtime, "[w, t, g.span, g.legs]"),
                Ok(json!([2, [[1, 2], [2, 3]], 2, [[1, 2], [2, 3]]])),
                "{change}"
            );
        }
        let error = runtime
            .run(&format!("Track(points=[4], span={size})"))
            .unwrap_err();
        assert_eq!(error.message(), SIZE_ERROR, "{size}");
        assert_eq!(outcome_in(&mut runtime, "Track.length"), Ok(json!(1)));
    }
    let source = "log = []\ntry:\n    xs.push(4)\n    w = 0\ncatch error:\n    log.push(error)\nassert(log, [\"TypeError: windows expects a positive whole number\"])\n[xs, t, w]";
    let before = runtime.assertions_run();
    assert_eq!(
        outcome_in(&mut runtime, source),
        Ok(json!([[1, 2, 3], [[1, 2], [2, 3]], 2]))
    );
    assert_eq!(runtime.assertions_run() - before, 1);
    assert!(runtime.take_assertions().is_empty());
}

#[test]
fn declarations_and_class_level_rules_stay_live_and_roll_back_as_their_spelling() {
    let mut compared = 0;
    compared += behaves_alike(&[
        "xs = [1, 2, 3]",
        "w = 2",
        "t = {{xs|w}}",
        "t",
        "xs.push(4, 5)",
        "t",
        "w = 3",
        "t",
        "xs.shift()",
        "t",
        "xs = []",
        "t",
        "xs = [9]",
        "t",
        "xs.pop()",
        "t",
        "xs.push(1, 2, 3, 4)",
        "try: w = 2.5 catch: 1",
        "[w, t]",
        "w = 4",
        "t",
        "w = 9",
        "t",
    ]);
    compared += behaves_alike(&[
        "class Track",
        "a = Track(points=[1, 2, 3, 4], span=2)",
        "$Track.legs = {{$Track.points|$Track.span}}",
        "b = Track(points=[], span=3)",
        "[a.legs, b.legs]",
        "a.points.push(5)",
        "a.span = 3",
        "b.points = [7, 8, 9]",
        "[a.legs, b.legs]",
        "try: a.span = 1.5 catch: 1",
        "[a.legs, a.span]",
        "try: Track(points=[1], span=0.5) catch: 2",
        "Track.length",
    ]);
    compared += behaves_alike(&[
        "class Seat(n): this.n = n",
        "Seat(1)",
        "a = Seat(2)",
        "rows = {{Seat|2}}",
        "rows.map(r -> r.map(s -> s.n))",
        "Seat(3)",
        "rows.map(r -> r.map(s -> s.n))",
        "a.n = 20",
        "rows.map(r -> r.map(s -> s.n))",
        "Seat.remove(a)",
        "rows.map(r -> r.map(s -> s.n))",
        "size = 1",
        "per = {{Seat|size}}",
        "per.length",
        "try: size = 1.5 catch: 3",
        "[size, per.length]",
    ]);
    compared += behaves_alike(&[
        "top = 1",
        "ws = {{[top, 2, 3]|2}}",
        "top = 9",
        "ws",
        "o = {row: [1, 2, 3]}",
        "vs = {{o.row|2}}",
        "o.row = [4, 5]",
        "vs",
        "o.row.push(6)",
        "vs",
    ]);
    assert_eq!(compared, 23 + 13 + 16 + 10);
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2, 3]\nw = 2\nt = xs.windows(w)")
        .unwrap();
    let mut longhand = Runtime::new();
    longhand
        .run(&format!(
            "xs = [1, 2, 3]\nw = 2\nt = {}",
            spelling("xs", "w")
        ))
        .unwrap();
    assert_eq!(dependencies(&runtime, "t"), "xs,w");
    assert_eq!(dependencies(&runtime, "t"), dependencies(&longhand, "t"));
    assert_eq!(
        outcome("xs = [1, 2, 3]\ndef runs(n) => xs.windows(n)\nruns(2)"),
        Ok(json!([[1, 2], [2, 3]]))
    );
    assert_eq!(
        outcome(&format!(
            "xs = [1, 2, 3]\ndef runs(n) => {}\nruns(2)",
            spelling("xs", "n")
        )),
        Err("ReferenceError: n is not defined (line 3, column 1)".to_string())
    );
}

#[test]
fn value_suppose_why_and_affects_treat_windows_as_a_list_query() {
    let compared = behaves_alike(&[
        "xs = [4, 8, 15]",
        "snap = {{xs.value|2}}",
        "live = {{xs|2}}",
        "xs.push(16)",
        "[snap, live]",
        "whatif = suppose xs.push(23): {{xs|2}}",
        "[whatif, live, xs.length]",
        "suppose xs = []: assert: [{{xs|2}}, xs.length], [[], 0]",
        "[live, xs.length]",
    ]);
    assert_eq!(compared, 9);
    assert_eq!(
        outcome(
            "xs = [4, 8, 15]\nsnap = xs.value.windows(2)\nlive = xs.windows(2)\nxs.push(16)\n[snap, live]"
        ),
        Ok(json!([[[4, 8], [8, 15]], [[4, 8], [8, 15], [15, 16]]]))
    );
    assert_eq!(
        outcome(
            "xs = [4, 8, 15]\nlive = xs.windows(2)\nwhatif = suppose xs.push(23): xs.windows(2)\n[whatif, live, xs.length]"
        ),
        Ok(json!([[[4, 8], [8, 15], [15, 23]], [[4, 8], [8, 15]], 3]))
    );
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2, 3]\nw = 2\nt = xs.windows(w)")
        .unwrap();
    for (source, expected) in [
        ("(why t)[0].rule", json!("t = xs.windows(w)")),
        ("(why t)[0].from", json!(["xs", "w"])),
        ("t |> why |> nodes", json!(["t", "xs", "w"])),
        ("(affects xs)[0].rule", json!("t = xs.windows(w)")),
        ("(affects w)[0].rule", json!("t = xs.windows(w)")),
    ] {
        assert_eq!(outcome_in(&mut runtime, source), Ok(expected), "{source}");
    }
}

#[test]
fn a_class_population_is_a_receiver_and_its_instances_keep_their_members() {
    let inherited =
        "class Base:\n    def windows(n) => n\nclass Tool extends Base\nt = Tool()\nu = Tool()\n";
    let renamed =
        |reading: &str| outcome(&format!("{inherited}{reading}").replace("windows", "twice"));
    for (setup, own, expected) in [
        (
            "class Tool:\n    def windows(n) => n * 2\nt = Tool()\nu = Tool()\n",
            "t.windows(4)",
            Ok(json!(8)),
        ),
        (
            "class Tool:\n    function windows(n) { return n * 2 }\nt = Tool()\nu = Tool()\n",
            "t.windows(4)",
            Ok(json!(8)),
        ),
        (
            "class Tool:\n    this.windows = 3\nt = Tool()\nu = Tool()\n",
            "t.windows",
            Ok(json!(3)),
        ),
        (
            "class Tool\nt = Tool(windows=n -> n * 2)\nu = Tool(windows=1)\n",
            "t.windows(4)",
            Ok(json!(8)),
        ),
        (
            "class Tool\nt = Tool(windows=7)\nu = Tool()\n",
            "t.windows",
            Ok(json!(7)),
        ),
        (
            "class Tool\n$Tool.windows = 5\nt = Tool()\nu = Tool()\n",
            "t.windows",
            Ok(json!(5)),
        ),
        (
            "class Tool\n$Tool.windows = () -> 9\nt = Tool()\nu = Tool()\n",
            "t.windows()",
            Ok(json!(9)),
        ),
        (inherited, "t.windows(4)", renamed("t.windows(4)")),
    ] {
        for call in [
            "w = Tool.windows(2)",
            "w = $Tool.windows(2)",
            "k = Tool\nw = k.windows(2)",
        ] {
            let source = format!("{setup}{call}\n[w.length, w[0][0] == t, w[0][1] == u]");
            assert_eq!(outcome(&source), Ok(json!([1, true, true])), "{source}");
        }
        assert_eq!(
            outcome(&format!("{setup}Tool.windows(2)")),
            outcome(&format!("{setup}{}", spelling("Tool", "2"))),
            "{setup}"
        );
        assert_eq!(
            outcome(&format!("{setup}Tool.windows")),
            Ok(json!(null)),
            "{setup}"
        );
        assert_eq!(outcome(&format!("{setup}{own}")), expected, "{setup}{own}");
    }
    assert_eq!(
        outcome(&format!("{inherited}t.windows")),
        renamed("t.windows")
    );
    for (source, expected) in [
        ("class Empty\nEmpty.windows(1)", json!([])),
        ("class Empty\nkind = Empty\nkind.windows(2)", json!([])),
        (
            "class Tool\nTool.windows = () -> 1\nTool.windows(1)",
            json!([]),
        ),
        (
            "class Seat\nSeat()\nSeat.list().windows(1).length",
            json!(1),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    let mut runtime = Runtime::new();
    runtime.run("class E\nws = E.windows(1)").unwrap();
    assert_eq!(outcome_in(&mut runtime, "ws"), Ok(json!([])));
    assert_eq!(outcome_in(&mut runtime, "e = E()\nws.length"), Ok(json!(1)));
    assert_eq!(
        outcome_in(&mut runtime, "f = E()\n[ws.length, ws[1][0] == f]"),
        Ok(json!([2, true]))
    );
}

#[test]
fn arguments_are_evaluated_once_left_to_right_after_the_receiver_and_ignored() {
    for (source, expected) in [
        ("xs = [1, 2, 3]\nxs.windows(2, 1)", json!([[1, 2], [2, 3]])),
        (
            "xs = [1, 2, 3]\nxs.windows(2, \"x\", null)",
            json!([[1, 2], [2, 3]]),
        ),
        (
            "marks = []\nxs = [1, 2, 3]\n[xs.windows(2, marks.push(1), marks.push(2)), marks]",
            json!([[[1, 2], [2, 3]], [1, 2]]),
        ),
        (
            "marks = []\nxs = [1, 2, 3]\n[xs.windows(marks.push(1)), marks]",
            json!([[[1], [2], [3]], [1]]),
        ),
        (
            "xs = [1, 2, 3]\n[xs.windows(xs.push(4) - 2), xs]",
            json!([[[1, 2], [2, 3]], [1, 2, 3, 4]]),
        ),
        (
            "class P\nP()\nP()\n[P.windows([P(), 2][1]).length, P.length]",
            json!([1, 3]),
        ),
        (
            "marks = []\nn = null\nn.windows(marks.push(1))\nmarks.length",
            json!(0),
        ),
        ("n = null\nn.windows(2)", json!(null)),
        ("n = null\ntypeof n.windows(2)", json!("undefined")),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    for source in [
        "xs = [1, 2]\nxs.windows(missing)",
        "xs = [1, 2]\nxs.windows(0, missing)",
        "xs = []\nxs.windows(missing)",
        "class C\nC.windows(missing)",
    ] {
        assert_eq!(
            failure(source),
            (
                ErrorKind::Reference,
                "missing is not defined".to_string(),
                Some(Position::new(2, 1))
            ),
            "{source}"
        );
    }
    assert_eq!(outcome("n = null\nn.windows(missing)"), Ok(json!(null)));
}

#[test]
fn windows_stand_wherever_a_method_call_stands() {
    let setup = "xs = [1, 2, 3, 4]\nflag = 0\n";
    let threes = json!([[1, 2, 3], [2, 3, 4]]);
    for (source, expected) in [
        ("xs.windows(3)", threes.clone()),
        ("t = xs.windows(3)\nt", threes.clone()),
        ("[xs.windows(3), 1]", json!([[[1, 2, 3], [2, 3, 4]], 1])),
        ("p = {a: xs.windows(3)}\np.a", threes.clone()),
        ("def f(x) => x.length\nf(xs.windows(3))", json!(2)),
        ("c = true\nc ? xs.windows(3) : 0", threes.clone()),
        ("xs.windows(3).map(w -> w.sum())", json!([6, 9])),
        ("xs.windows(3)[1]", json!([2, 3, 4])),
        ("xs.windows(3)[1][2]", json!(4)),
        ("xs.windows(3).length", json!(2)),
        ("xs.windows(3).windows(2)", json!([[[1, 2, 3], [2, 3, 4]]])),
        ("xs.windows(2).flat()", json!([1, 2, 2, 3, 3, 4])),
        ("xs.reverse().windows(3)", json!([[4, 3, 2], [3, 2, 1]])),
        ("xs.windows(3).reverse()", json!([[2, 3, 4], [1, 2, 3]])),
        ("xs.windows(3).map(w -> w.max()).sum()", json!(7)),
        ("`${xs.windows(3).length} windows`", json!("2 windows")),
        ("f\"{xs.windows(3).length} windows\"", json!("2 windows")),
        ("def h() => xs.windows(3)\nh()", threes.clone()),
        ("def h():\n    return xs.windows(3)\nh()", threes.clone()),
        ("def h(ys) => ys.windows(3)\nh(xs)", threes.clone()),
        ("k = () -> xs.windows(3)\nk()", threes.clone()),
        (
            "[xs, xs].map(x -> x.windows(3)[0])",
            json!([[1, 2, 3], [1, 2, 3]]),
        ),
        (
            "class M:\n    def runs(self) => xs.windows(3)\nM().runs()",
            threes.clone(),
        ),
        (
            "class B\n$B.t = $B.xs.windows(3)\nB(xs=[1, 2, 3, 4]).t",
            threes.clone(),
        ),
        ("if xs.windows(3).length > 1: flag = 1\nflag", json!(1)),
        ("try: xs.windows(3) catch: 0", threes.clone()),
        ("assert(xs.windows(3), [[1, 2, 3], [2, 3, 4]])\n1", json!(1)),
        (
            "suppose xs.push(5): xs.windows(3)",
            json!([[1, 2, 3], [2, 3, 4], [3, 4, 5]]),
        ),
        ("xs.windows(3).some(w -> w.includes(4))", json!(true)),
        ("xs.windows(3).includes([2, 3, 4])", json!(true)),
        ("xs.windows(3).filter(w -> w[0] > 1)", json!([[2, 3, 4]])),
        ("xs.chunk(2).windows(2)", json!([[[1, 2], [3, 4]]])),
        ("(xs.windows(3))", threes.clone()),
    ] {
        assert_eq!(
            checked(&format!("{setup}{source}")),
            Ok(expected),
            "{source}"
        );
    }
}

#[test]
fn only_calls_on_lists_and_populations_change() {
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2]\no = {windows: x -> x + 1}\nclass A:\n    def windows(n) => n * 3\nA()\nA()\nclass B\nb = B()\nf = x -> x\nn = null\nd = Date(0)\nmarks = []\nobj = {a: 1}")
        .unwrap();
    for (source, expected) in [
        ("xs.windows", Ok(json!(null))),
        ("typeof xs.windows", Ok(json!("undefined"))),
        ("g = xs.windows\ng", Ok(json!(null))),
        (
            "xs[\"windows\"](2)",
            Err("TypeError: xs[\"windows\"] is not a function (line 1, column 1)"),
        ),
        ("o.windows(1)", Ok(json!(2))),
        ("A.windows(1).length", Ok(json!(2))),
        ("A.windows(2).map(w -> w.length)", Ok(json!([2]))),
        ("A().windows(2)", Ok(json!(6))),
        ("A.windows(2).map(w -> w.length)", Ok(json!([2, 2]))),
        ("b.windows(2)", Ok(json!(null))),
        ("typeof b.windows(2)", Ok(json!("undefined"))),
        ("typeof obj.windows(2)", Ok(json!("undefined"))),
        ("n.windows(marks.push(1))", Ok(json!(null))),
        ("typeof n.windows(2)", Ok(json!("undefined"))),
        ("marks.length", Ok(json!(0))),
        ("x = 1\nx is windows", Ok(json!("windows"))),
        (
            "\"abcd\".windows(2)",
            Err("TypeError: abcd.windows is not a function (line 1, column 1)"),
        ),
        (
            "(5).windows(2)",
            Err("TypeError: number.windows is not a function (line 1, column 1)"),
        ),
        (
            "true.windows(2)",
            Err("TypeError: boolean.windows is not a function (line 1, column 1)"),
        ),
        (
            "f.windows(2)",
            Err("TypeError: function.windows is not a function (line 1, column 1)"),
        ),
        (
            "d.windows(2)",
            Err("TypeError: Date.windows is not a function (line 1, column 1)"),
        ),
        (
            "Math.windows([1, 2], 1)",
            Err("TypeError: Math.windows is not a function (line 1, column 1)"),
        ),
        (
            "Number.windows(1)",
            Err("TypeError: Number.windows is not a function (line 1, column 1)"),
        ),
        (
            "windows([1, 2], 1)",
            Err("ReferenceError: windows is not defined (line 1, column 1)"),
        ),
        ("[1, 2].zip([3, 4])", Ok(json!([[1, 3], [2, 4]]))),
        ("[1, 2, 3, 4].chunk(2)", Ok(json!([[1, 2], [3, 4]]))),
        ("[[1, 2], [3, 4]].transpose()", Ok(json!([[1, 3], [2, 4]]))),
        ("ys = [1, 2, 3, 4]\nys[0:2]", Ok(json!([1, 2]))),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    for (source, expected) in [
        ("windows = 3\nwindows + 1", json!(4)),
        ("def windows(x) => x * 2\nwindows(4)", json!(8)),
        ("p = {windows: 5}\np.windows", json!(5)),
        ("q = {}\nq.windows = 2\nq.windows", json!(2)),
        (
            "windows = [1, 2, 3]\nwindows.windows(2)",
            json!([[1, 2], [2, 3]]),
        ),
        ("class C\nc = C(windows=1)\nc.windows", json!(1)),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    let syntax = Runtime::new().run("ys = [1]\nwindows of ys").unwrap_err();
    assert_eq!(syntax.kind(), ErrorKind::Syntax);
    assert_eq!(syntax.message(), "Unexpected keyword 'of'");
    for name in NEAR_MISSES {
        for (receiver, label) in [("xs", "xs"), ("A", "A"), ("[3]", "[3]")] {
            let error = runtime.run(&format!("{receiver}.{name}(2)")).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{receiver}.{name}");
            assert_eq!(
                error.message(),
                format!("{label}.{name} is not a function"),
                "{receiver}.{name}"
            );
        }
    }
    assert_eq!(
        tokenize("xs.windows(3)")
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect::<Vec<_>>(),
        vec![
            Token::Identifier("xs".to_string()),
            Token::Dot,
            Token::Identifier("windows".to_string()),
            Token::LeftParen,
            Token::Number(3.0),
            Token::RightParen,
            Token::Eof,
        ]
    );
}

#[test]
fn calls_render_as_written_and_read_back_as_the_same_tree() {
    for template in [
        "t = xs.windows(3)",
        "t = Seat.windows(n)",
        "$C.runs = $C.xs.windows($C.n)",
        "f(xs.windows(2), [ys.windows(3)])",
        "t = xs.windows(2, 9)",
        "t = xs.reverse().windows(3)",
    ] {
        let written = tree(template);
        let rendered = generate_all(&written);
        assert!(rendered.contains(".windows("), "{rendered}");
        assert_eq!(
            windows_calls(&rendered),
            windows_calls(template),
            "{template}"
        );
        assert_eq!(tree(&rendered), written, "{rendered}");
    }
    assert_eq!(
        generate_all(&tree("t = xs.windows(3).map(w -> w.sum())")),
        "t=xs.windows(3).map(function())"
    );
    assert_eq!(
        generate_all(&tree("if xs.windows(2).length > 1: flag = 1")),
        "if(xs.windows(2).length>1){flag=1}"
    );
    let statements = tree("xs.windows(3)");
    let [Stmt::Expression(Expr::Call { callee, arguments })] = statements.as_slice() else {
        panic!("windows parses as one call");
    };
    let Expr::Member { object, property } = callee.as_ref() else {
        panic!("windows is a member call");
    };
    assert_eq!(**object, Expr::Identifier("xs".to_string()));
    assert_eq!(property, "windows");
    assert_eq!(arguments.len(), 1);
    assert_eq!(
        outcome("xs = [1, 2]\nxs.windows(2)(1)"),
        Err("TypeError: xs.windows(2) is not a function (line 2, column 1)".to_string())
    );
}

#[test]
fn the_caller_programs_read_as_designed() {
    for (written, longhand) in [
        (
            "xs = [1, 2, 3, 4]\nxs.windows(2)",
            "xs = [1, 2, 3, 4]\nxs.zip(xs[1:])",
        ),
        (
            "xs = [1, 2, 3, 4]\nxs.windows(3)",
            "xs = [1, 2, 3, 4]\n[xs[i:i + 3] for i in 0..<xs.length - 2]",
        ),
        (
            "readings = [3, 6, 9, 12, 15]\nreadings.windows(3).map(w -> w.average())",
            "readings = [3, 6, 9, 12, 15]\n[readings[i:i + 3].average() for i in 0..<readings.length - 2]",
        ),
        (
            "xs = [1, 2, 3]\nxs.windows(3)",
            "xs = [1, 2, 3]\n[xs[i:i + 3] for i in 0..<xs.length - 2]",
        ),
        (
            "xs = [1, 2]\nxs.windows(5)",
            "xs = [1, 2]\n[xs[i:i + 5] for i in 0..<xs.length - 4]",
        ),
        (
            "xs = []\nxs.windows(2)",
            "xs = []\n[xs[i:i + 2] for i in 0..<xs.length - 1]",
        ),
        (
            "xs = [3, 1, 4]\nws = xs.windows(2)\nxs.push(9)\nws",
            "xs = [3, 1, 4]\nws = [xs[i:i + 2] for i in 0..<xs.length - 1]\nxs.push(9)\nws",
        ),
        (
            "xs = [1, 2, 3]\nxs.windows(1)",
            "xs = [1, 2, 3]\nxs.map(x -> [x])",
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\nItem(v=4)\nItem.windows(2).map(w -> w[0].v + w[1].v)",
            "class Item\nItem(v=1)\nItem(v=2)\nItem(v=4)\n[Item[i].v + Item[i + 1].v for i in 0..<Item.length - 1]",
        ),
        (
            "class Track\n$Track.steps = $Track.points.windows(3).length\nt = Track(points=[1, 2, 3, 4, 5])\nt.steps",
            "class Track\n$Track.steps = [$Track.points[i:i + 3] for i in 0..<$Track.points.length - 2].length\nt = Track(points=[1, 2, 3, 4, 5])\nt.steps",
        ),
        (
            "letters = [\"a\", \"b\", \"c\", \"d\"]\nletters.windows(3).map(w -> w.join(\"\"))",
            "letters = [\"a\", \"b\", \"c\", \"d\"]\n[letters[i:i + 3].join(\"\") for i in 0..<letters.length - 2]",
        ),
        (
            "n = 3\nxs = [5, 1, 4, 2]\nn = 2\nxs.windows(n).length",
            "n = 3\nxs = [5, 1, 4, 2]\nn = 2\n[xs[i:i + n] for i in 0..<xs.length - n + 1].length",
        ),
    ] {
        assert!(calls_windows(written), "{written}");
        let result = outcome(written);
        assert!(result.is_ok(), "{written}");
        assert_eq!(result, outcome(longhand), "{written}");
    }
    for (source, expected) in [
        ("xs = [1, 2, 3]\nxs.windows(0)", Err(SIZE_ERROR)),
        ("xs = [1, 2, 3]\nxs.windows(-1)", Err(SIZE_ERROR)),
        ("xs = [1, 2, 3]\nxs.windows(1.5)", Err(SIZE_ERROR)),
        ("xs = [1, 2, 3]\nxs.windows(\"2\")", Err(SIZE_ERROR)),
        ("xs = [1, 2, 3]\nxs.windows()", Err(SIZE_ERROR)),
        (
            "xs = [1, 2, 3]\nxs.windows(2, 9)",
            Ok(json!([[1, 2], [2, 3]])),
        ),
        ("xs = [1, 2, 3]\nxs.windows", Ok(json!(null))),
        (
            "s = \"abcd\"\ns.windows(2)",
            Err("abcd.windows is not a function"),
        ),
        ("xs = []\nxs.windows(0)", Err(SIZE_ERROR)),
        ("xs = [1, 2, 3]\nxs.windows(null)", Err(SIZE_ERROR)),
    ] {
        let result = outcome(source);
        match expected {
            Ok(value) => assert_eq!(result, Ok(value), "{source}"),
            Err(message) => assert_eq!(
                result,
                Err(format!("TypeError: {message} (line 2, column 1)")),
                "{source}"
            ),
        }
    }
    for (source, expected) in [
        ("windows = 3\nwindows + 1", Ok(json!(4))),
        ("def windows(x):\n  return x * 2\nwindows(4)", Ok(json!(8))),
        ("o = {windows: 5}\no.windows", Ok(json!(5))),
        ("x is windows\nx", Ok(json!("windows"))),
        (
            "windows([1, 2], 2)",
            Err("ReferenceError: windows is not defined (line 1, column 1)"),
        ),
        ("o = {windows: (n) -> n + 1}\no.windows(2)", Ok(json!(3))),
        (
            "xs = [1, 2, 3, 4, 5]\nxs.chunk(2)",
            Ok(json!([[1, 2], [3, 4], [5]])),
        ),
        (
            "xs = [1, 2, 3]\nxs.zip(xs[1:])",
            Ok(json!([[1, 2], [2, 3]])),
        ),
        (
            "g = [[1, 2], [3, 4]]\ng.transpose()",
            Ok(json!([[1, 3], [2, 4]])),
        ),
        ("class C\nc = C(windows=1)\nc.windows", Ok(json!(1))),
        (
            "xs = [1, 2, 3]\nxs.windowed(2)",
            Err("TypeError: xs.windowed is not a function (line 2, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nxs.pairwise()",
            Err("TypeError: xs.pairwise is not a function (line 2, column 1)"),
        ),
    ] {
        assert_eq!(
            outcome(source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
}

#[test]
fn large_lists_window_through_the_public_api() {
    let mut runtime = Runtime::new();
    runtime.run("xs = (0..<1000).map(x -> x)").unwrap();
    assert_eq!(
        outcome_in(
            &mut runtime,
            "ws = xs.windows(10)\n[ws.length, ws[0].length, ws[990][9]]"
        ),
        Ok(json!([991, 10, 999]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "xs.push(1000)\n[ws.length, ws[991][9]]"),
        Ok(json!([992, 1000]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "xs.windows(1000).length"),
        Ok(json!(2))
    );
    assert_eq!(
        outcome_in(&mut runtime, "xs.windows(1002).length"),
        Ok(json!(0))
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        Self(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-list-windows-{label}-{}.nuc",
            std::process::id()
        )))
    }

    fn run(&self, source: &str, options: &[&str]) -> Output {
        std::fs::write(&self.0, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .args(options)
            .arg(&self.0)
            .output()
            .unwrap()
    }
}

fn repl(source: &str, options: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .args(options)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn files_graphs_and_repl_sessions_run_windows() {
    let file = SourceFile::new("file");
    let program = "xs = [3, 1, 4, 1]\nt = xs.windows(3)\nxs.push(5)\nt";
    let spelled = program.replace("xs.windows(3)", &spelling("xs", "3"));
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "3,1,4,1,4,1,4,1,5\n"),
            (
                &["--json"][..],
                "[[3.0,1.0,4.0],[1.0,4.0,1.0],[4.0,1.0,5.0]]\n",
            ),
        ] {
            let written = file.run(&program.replace('\n', newline), options);
            let longhand = file.run(&spelled.replace('\n', newline), options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, longhand.stdout, "{options:?}");
            assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
        }
    }
    let standing = "xs = [1, 2]\nflag = 0\nif xs.windows(2).length > 1: flag = 1\nxs.push(3)\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(graph.contains("if(xs.windows(2).length>1) [if]"), "{graph}");
    }
    for source in ["[1, 2].windows(0)\n", "[1, 2].windows(\"2\")\n"] {
        let failed = file.run(source, &["--json"]);
        assert!(!failed.status.success(), "{failed:?}");
        assert_eq!(
            String::from_utf8(failed.stderr).unwrap(),
            format!("TypeError: {SIZE_ERROR} (line 1, column 1)\n")
        );
    }
    let session = "xs = [3, 1, 4, 1]\nt = xs.windows(3)\nxs.push(5)\nt\nt.map(w -> w.sum())\nclass Seat\n[Seat.windows(2).length]\n.exit\n";
    let spelled_session = session.replace("xs.windows(3)", &spelling("xs", "3"));
    let failing = "xs = [1]\n[1, 2].windows(0)\nxs.windows(1)\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let longhand = repl(&spelled_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, longhand.stdout, "{options:?}");
            assert_eq!(output.stderr, longhand.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "\n[[3.0,1.0,4.0],[1.0,4.0,1.0],[4.0,1.0,5.0]]\n[8.0,6.0,10.0]\n"
            } else {
                "\n3,1,4,1,4,1,4,1,5\n8,6,10\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
            let last = if options.contains(&"--json") {
                "\n[0.0]\n"
            } else {
                "\n0\n"
            };
            assert!(stdout.ends_with(last), "{options:?} {stdout}");
            let failed = repl(&failing.replace('\n', newline), options);
            assert!(failed.status.success(), "{options:?} {failed:?}");
            assert_eq!(
                String::from_utf8(failed.stderr).unwrap(),
                format!("TypeError: {SIZE_ERROR} (line 1, column 1)\n"),
                "{options:?}"
            );
            let answer = String::from_utf8(failed.stdout).unwrap();
            let windows = if options.contains(&"--json") {
                "\n[[1.0]]\n"
            } else {
                "\n1\n"
            };
            assert!(answer.ends_with(windows), "{options:?} {answer}");
        }
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.192.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-192-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(calls_windows(&record.code), "{}", record.id);
        calls += windows_calls(&record.code);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        let value = run_checked(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        );
        let expected: serde_json::Value =
            serde_json::from_str(record.returns.as_deref().unwrap()).unwrap();
        assert_eq!(value, integral(expected), "{}", record.id);
    }
    assert_eq!(calls, 12);
}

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
    "Nucleoid repeats the items of a list a live number of times with repeat",
    "Nucleoid repeats the instances of a class in population order with repeat",
    "Nucleoid applies repeat in a class level rule and rolls back a count too large to hold",
];
const REFERENCE_TITLE: &str = "Nucleoid tiles a grid across and down with repeat";
const README_TITLE: &str = "Repeat keeps a training plan live across its weeks";
const EXAMPLES_TITLE: &str = "Repeat keeps the turn order of every round live";
const STRING_TITLES: [&str; 2] = [
    "Nucleoid repeats strings with catchable allocation errors",
    "Nucleoid provides the built-in members the reference lists",
];
const SIZE_ERROR: &str = "Repeated list is too large";

const COUNTERPARTS: [(&str, &str, &str); 7] = [
    (
        SPEC_TITLES[0],
        "beat.repeat(times)",
        "(0..<times).flatMap(i -> beat)",
    ),
    (
        SPEC_TITLES[1],
        "Step.repeat(times)",
        "(0..<times).flatMap(i -> Step[:])",
    ),
    (
        SPEC_TITLES[2],
        "$Strip.pattern.repeat(times)",
        "(0..<times).flatMap(i -> .pattern)",
    ),
    (
        REFERENCE_TITLE,
        "[[1, 2], [3, 4]].repeat(k).map(row -> row.repeat(k))",
        "(0..<k).flatMap(i -> (0..<k).flatMap(j -> [[1, 2], [3, 4]].transpose()).transpose())",
    ),
    (
        README_TITLE,
        "week.repeat(weeks)",
        "(0..<weeks).flatMap(i -> week)",
    ),
    (
        EXAMPLES_TITLE,
        "Player.repeat(rounds)",
        "(0..<rounds).flatMap(i -> Player[:])",
    ),
    (EXAMPLES_TITLE, "turns.map(p -> p.name)", "turns.map(.name)"),
];

const ITEM_KINDS: [&str; 5] = ["number", "string", "object", "list", "mixed"];

const COUNTS: [(&str, usize); 34] = [
    ("", 0),
    ("0", 0),
    ("-0", 0),
    ("1", 1),
    ("2", 2),
    ("2.9", 2),
    ("0.5", 0),
    ("-1", 0),
    ("-2.5", 0),
    ("Math.sqrt(-1)", 0),
    ("-1 / 0", 0),
    ("Number.NEGATIVE_INFINITY", 0),
    ("Number.NaN", 0),
    ("\"2\"", 2),
    ("\" 3 \"", 3),
    ("\"\"", 0),
    ("\"x\"", 0),
    ("true", 1),
    ("false", 0),
    ("null", 0),
    ("undefined", 0),
    ("[3]", 3),
    ("[]", 0),
    ("[1, 2]", 0),
    ("[[2]]", 2),
    ("{n: 2}", 0),
    ("seat", 0),
    ("Seat", 0),
    ("f", 0),
    ("x -> 2", 0),
    ("Date(2)", 2),
    ("/a/", 0),
    ("2, 9", 2),
    ("0, 2", 0),
];

const TOO_LARGE: [&str; 7] = [
    "1 / 0",
    "Number.POSITIVE_INFINITY",
    "Number.MAX_VALUE",
    "1e18",
    "2 ** 63",
    "\"Infinity\"",
    "[1 / 0]",
];

const NEAR_MISSES: [&str; 12] = [
    "repeated",
    "times",
    "replicate",
    "tile",
    "cycle",
    "Repeat",
    "REPEAT",
    "repeatEach",
    "repeat_n",
    "cycled",
    "replicated",
    "duplicate",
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

fn repeat_calls(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("property: \"repeat\" }, arguments: ")
        .count()
}

fn declares_repeat_member(source: &str) -> bool {
    let written = format!("{:?}", tree(source));
    written.contains("name: Some(\"repeat\")")
        || written.contains("(\"repeat\", ")
        || written.contains("property: \"repeat\" }, value: ")
}

fn calls_repeat(source: &str) -> bool {
    repeat_calls(source) > 0 && !declares_repeat_member(source)
}

fn spelling(receiver: &str, count: &str) -> String {
    if receiver.starts_with(|character: char| character.is_ascii_uppercase()) {
        format!("(0..<{count}).flatMap(i -> {receiver}[:])")
    } else {
        format!("(0..<{count}).flatMap(i -> {receiver})")
    }
}

fn counterpart(title: &str, source: &str) -> String {
    let mut spelled = source.to_string();
    for (owner, written, accepted) in COUNTERPARTS {
        if owner == title {
            assert_eq!(spelled.matches(written).count(), 1, "{title}: {written}");
            spelled = spelled.replace(written, accepted);
        }
    }
    spelled
}

fn written_and_spelled(template: &str) -> (String, String) {
    let mut written = String::new();
    let mut spelled = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once("{{") {
        let (call, tail) = after.split_once("}}").unwrap();
        let (receiver, count) = call.split_once('|').unwrap();
        written.push_str(before);
        written.push_str(&format!("{receiver}.repeat({count})"));
        spelled.push_str(before);
        spelled.push_str(&spelling(receiver, count));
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
        let (repeated, longhand) = written_and_spelled(step);
        assert_eq!(
            outcome_in(&mut written, &repeated),
            outcome_in(&mut spelled, &longhand),
            "{repeated}"
        );
        asserted += common::assertions::protected_assertions(&tree(&repeated)).len();
        compared += 1;
    }
    for runtime in [&mut written, &mut spelled] {
        assert_eq!(runtime.assertions_run(), asserted, "{steps:?}");
        assert!(runtime.take_assertions().is_empty(), "{steps:?}");
    }
    compared
}

#[test]
fn only_the_new_cases_call_repeat_beside_the_string_cases_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut calls = 0;
    let mut strings = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        let string = STRING_TITLES.contains(&case.title.as_str());
        assert_eq!(calls_repeat(&case.source), new || string, "{}", case.title);
        assert!(!declares_repeat_member(&case.source), "{}", case.title);
        if string {
            strings += repeat_calls(&case.source);
        }
        if !new {
            continue;
        }
        written += 1;
        calls += repeat_calls(&case.source);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        run_checked(case, count);
        assertions += count;
    }
    for title in own_titles().chain(STRING_TITLES) {
        let matching = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .filter(|case| case.title == title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    assert_eq!(written, 6);
    assert_eq!(calls, 7);
    assert_eq!(strings, 15);
    assert_eq!(assertions, 10);
    assert_eq!(cases, 1759);
}

#[test]
fn the_audit_finds_every_repeat_call_and_no_declared_member() {
    for source in [
        "xs.repeat(3)",
        "Seat.repeat(2)",
        "f(x).repeat(2)",
        "$C.xs.repeat($C.n)",
        "[1, 2].repeat(1)",
        "\"ab\".repeat(2)",
        "`${xs.repeat(2)} items`",
        "f\"{xs.repeat(2)} items\"",
        "\"items ${xs.repeat(2)}\"",
        "t = c ? xs.repeat(2) : 0",
        "ys.map(y -> y.xs.repeat(2))",
        "xs.repeat.length\nh.repeat(2)",
        "xs.repeat(2, 9)",
        "xs.reverse().repeat(2)",
        "xs.repeat(3).filter(x -> x > 1)",
        "repeat 2: ys = xs.repeat(2)",
    ] {
        assert!(calls_repeat(source), "{source}");
    }
    for source in [
        "xs.windows(2)",
        "xs.repeat",
        "repeat(xs, 2)",
        "repeat = xs.length",
        "\"xs.repeat(2)\"",
        "# xs.repeat(2)\nx = 1",
        "xs.repeated(2)",
        "xs.Repeat(2)",
        "x is repeat",
        "repeat 3: x = 1",
        "repeat 3 as k: x = k",
        "repeat:\n    x = 1\nuntil x > 0",
        "class B:\n    def repeat(n) => n\nB().repeat(1)",
        "o = {repeat: () => 1}\no.repeat()",
        "o = {}\no.repeat = x -> x\no.repeat(2)",
        "def repeat(g) => g\nrepeat([1])",
    ] {
        assert!(!calls_repeat(source), "{source}");
    }
    assert_eq!(repeat_calls("[xs.repeat(2), ys.repeat(3), z.zip(xs)]"), 2);
    assert_eq!(repeat_calls("s.repeat(3).repeat(2)"), 2);
}

#[test]
fn every_new_case_gives_what_its_accepted_counterpart_gives() {
    let documents = documents();
    let mut rewrites = 0;
    for title in own_titles() {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is in its document"));
        let spelled = counterpart(title, &case.source);
        assert_eq!(repeat_calls(&spelled), 0, "{title}");
        rewrites += repeat_calls(&case.source);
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
    assert_eq!(rewrites, 7);
}

#[test]
fn the_new_cases_stand_after_nuc_195_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid carries a row and an offset across the passes of an indexed repeat loop in a function",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid builds linked steps with an indexed repeat loop and keeps the last index",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "An indexed repeat loop pairs every player with each one listed before",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "An indexed repeat loop pairs each closing bracket with its opening one",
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
        .split_once("### List and population repetition\n\n```\n")
        .expect("the language reference documents repeat");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected.as_deref(),
        Some(
            "[[1,2,1,2,1,2],[3,4,3,4,3,4],[1,2,1,2,1,2],[3,4,3,4,3,4],[1,2,1,2,1,2],[3,4,3,4,3,4]]"
        )
    );
    for line in [
        "items.repeat(n)  Name.repeat(n)        live items n times over, in receiver order (NUC 197)",
        "`windows(size)` ([NUC 192](nuc-0192.md)), `repeat(count)` ([NUC 197](nuc-0197.md)),",
        "| `Repeated list is too large` |",
        "[list and population repetition](../nucleoid.spec.md#list-and-population-repetition)",
        "[NUC 197](nuc-0197.md) adds `repeat(count)` to lists and class instance",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let windows = reference
        .find("\n### List and population windows\n")
        .unwrap();
    let repetition = reference
        .find("\n### List and population repetition\n")
        .unwrap();
    let stepped = reference.find("\n### Stepped slices\n").unwrap();
    assert!(windows < repetition && repetition < stepped);
    assert!(include_str!("../FEATURES.md").contains("[NUC 197](docs/nuc-0197.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 197](nuc-0197.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let windows = specification
        .find("\n## List and population windows\n")
        .unwrap();
    let stepped = specification.find("\n## Stepped slices\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## List and population repetition\n")
        .expect("the specification states repeat");
    assert!(windows < before.len() && before.len() < stepped);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 197](docs/nuc-0197.md)",
        "`TypeError(\"Repeated list is too large\")`",
        "`(0..<n).flatMap(i -> xs)`",
        "`xs.repeated(...)`",
        "`tests/list_repetition.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

#[test]
fn repeat_gives_what_the_accepted_spelling_gives_over_the_grid() {
    let mut programs = 0;
    for kind in ITEM_KINDS {
        for length in 0..=5 {
            let setup = format!("xs = {}\n", list(kind, length));
            for count in ["0", "1", "2", "3", "5"] {
                let longhand = spelling("xs", count);
                let mut forms = vec![
                    (format!("xs.repeat({count})"), longhand.clone()),
                    (
                        format!("xs.repeat({count}).length"),
                        format!("{longhand}.length"),
                    ),
                    (
                        format!("def rs() => xs.repeat({count})\nrs()"),
                        format!("def rs() => {longhand}\nrs()"),
                    ),
                    (
                        format!("t = xs.repeat({count})\nxs.push(0)\nt"),
                        format!("t = {longhand}\nxs.push(0)\nt"),
                    ),
                    (
                        format!("t = xs.repeat({count})\nxs.shift()\nt"),
                        format!("t = {longhand}\nxs.shift()\nt"),
                    ),
                ];
                match count {
                    "0" => forms.push(("xs.repeat(0)".to_string(), "[]".to_string())),
                    "1" => forms.push(("xs.repeat(1)".to_string(), "xs.slice()".to_string())),
                    "3" => {
                        forms.push(("xs.repeat(3)".to_string(), "xs.concat(xs, xs)".to_string()))
                    }
                    _ => {}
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
    assert_eq!(programs, 5 * 6 * 5 * 5 + 5 * 6 * 3);
}

#[test]
fn every_length_and_count_lists_the_items_count_times_in_order() {
    for length in 0..=6_usize {
        let items: Vec<usize> = (0..length).map(|index| (index * 7) % 10).collect();
        let literal: Vec<String> = items.iter().map(ToString::to_string).collect();
        for count in 0..=6_usize {
            let expected: Vec<usize> = (0..count).flat_map(|_| items.iter().copied()).collect();
            let source = format!("[{}].repeat({count})", literal.join(", "));
            assert_eq!(outcome(&source), Ok(json!(expected)), "{source}");
        }
    }
}

#[test]
fn repetitions_hold_the_items_themselves() {
    for (source, expected) in [
        ("[null, 1].repeat(2)", json!([null, 1, null, 1])),
        (
            "o = {}\n[o.missing, 1].repeat(2)",
            json!([null, 1, null, 1]),
        ),
        (
            "class P\na = P()\nb = P()\nw = [a, b].repeat(2)\n[w.length, w[0] == a, w[3] == b, w[2] == w[0]]",
            json!([4, true, true, true]),
        ),
        (
            "inner = [1]\nw = [inner, [2]].repeat(2)\ninner.push(3)\nw",
            json!([[1, 3], [2], [1, 3], [2]]),
        ),
        ("xs = [1, 2]\nys = xs.repeat(3)\nxs", json!([1, 2])),
        (
            "xs = [1]\nys = xs.repeat(1)\nys.push(2)\n[xs, ys]",
            json!([[1], [1, 2]]),
        ),
        (
            "xs = [{v: 1}, {v: 2}]\nxs.repeat(2)",
            json!([{"v": 1}, {"v": 2}, {"v": 1}, {"v": 2}]),
        ),
        (
            "grid = [[1, 2], [3, 4]]\ngrid.repeat(2)",
            json!([[1, 2], [3, 4], [1, 2], [3, 4]]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn the_count_converts_as_the_count_of_the_string_method() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Empty\nclass Seat(n): this.n = n\nseat = Seat(2)\nxs = [1, 2, 3]\nf = x -> 2")
        .unwrap();
    for (receiver, text, length) in [
        ("[7]", "\"a\"", 1),
        ("[1, 2]", "\"ab\"", 2),
        ("xs", "\"abc\"", 3),
        ("xs.value", "\"abc\"", 3),
        ("Seat", "\"a\"", 1),
        ("(1..=3)", "\"abc\"", 3),
        ("Empty", "\"\"", 0),
        ("[]", "\"\"", 0),
    ] {
        for (count, times) in COUNTS {
            let listed = outcome_in(&mut runtime, &format!("{receiver}.repeat({count}).length"));
            let joined = outcome_in(&mut runtime, &format!("{text}.repeat({count}).length"));
            assert_eq!(listed, Ok(json!(length * times)), "{receiver} {count}");
            assert_eq!(listed, joined, "{receiver} {count}");
        }
    }
    assert_eq!(
        outcome_in(&mut runtime, "[[7].repeat(2.9), [7, 8].repeat(\"2\")]"),
        Ok(json!([[7, 7], [7, 8, 7, 8]]))
    );
}

#[test]
fn a_result_too_large_to_hold_raises_one_type_error() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Empty\nclass Seat(n): this.n = n\nseat = Seat(2)\nxs = [1, 2, 3]")
        .unwrap();
    for count in TOO_LARGE {
        for receiver in ["[1]", "[1, 2]", "[[]]", "xs", "xs.value", "Seat", "(1..=3)"] {
            let source = format!("{receiver}.repeat({count})");
            assert_eq!(
                failure_in(&mut runtime, &source),
                (
                    ErrorKind::Type,
                    SIZE_ERROR.to_string(),
                    Some(Position::new(1, 1))
                ),
                "{source}"
            );
        }
        let text = runtime.run(&format!("\"a\".repeat({count})")).unwrap_err();
        assert_eq!(text.message(), "Repeated string is too large", "{count}");
        for receiver in ["[]", "Empty", "(1..<1)", "xs.filter(x -> x > 9)"] {
            let source = format!("{receiver}.repeat({count})");
            assert_eq!(outcome_in(&mut runtime, &source), Ok(json!([])), "{source}");
        }
        assert_eq!(
            outcome_in(&mut runtime, &format!("\"\".repeat({count})")),
            Ok(json!(""))
        );
    }
    assert_eq!(
        outcome_in(&mut runtime, "try: xs.repeat(1 / 0) catch: error"),
        Ok(json!(format!("TypeError: {SIZE_ERROR}")))
    );
    assert_eq!(
        outcome_in(&mut runtime, "[xs.repeat(100), xs]")
            .map(|value| value[0].as_array().map(Vec::len)),
        Ok(Some(300))
    );
    let error = runtime.run("[1].repeat(1 / 0, missing)").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
}

#[test]
fn a_count_too_large_rolls_back_the_change_that_brings_it() {
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2]\nn = 2\nt = xs.repeat(n)\nclass Strip\n$Strip.tiles = $Strip.pattern.repeat($Strip.times)\ng = Strip(pattern=[1], times=2)")
        .unwrap();
    for count in TOO_LARGE {
        for change in [format!("n = {count}"), format!("g.times = {count}")] {
            let error = runtime.run(&change).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{change}");
            assert_eq!(error.message(), SIZE_ERROR, "{change}");
            assert_eq!(
                outcome_in(&mut runtime, "[n, t, g.times, g.tiles]"),
                Ok(json!([2, [1, 2, 1, 2], 2, [1, 1]])),
                "{change}"
            );
        }
        let error = runtime
            .run(&format!("Strip(pattern=[4], times={count})"))
            .unwrap_err();
        assert_eq!(error.message(), SIZE_ERROR, "{count}");
        assert_eq!(outcome_in(&mut runtime, "Strip.length"), Ok(json!(1)));
        assert_eq!(
            outcome_in(
                &mut runtime,
                &format!("Strip(pattern=[], times={count}).tiles")
            ),
            Ok(json!([]))
        );
        assert_eq!(outcome_in(&mut runtime, "Strip.length"), Ok(json!(2)));
        let error = runtime.run("Strip[1].pattern.push(5)").unwrap_err();
        assert_eq!(error.message(), SIZE_ERROR, "{count}");
        assert_eq!(
            outcome_in(&mut runtime, "[Strip[1].pattern, Strip[1].tiles]"),
            Ok(json!([[], []]))
        );
        runtime.run("Strip.remove(Strip[1])").unwrap();
    }
    let source = "log = []\ntry:\n    xs.push(3)\n    n = 1 / 0\ncatch error:\n    log.push(error)\nassert(log, [\"TypeError: Repeated list is too large\"])\n[xs, t, n]";
    let before = runtime.assertions_run();
    assert_eq!(
        outcome_in(&mut runtime, source),
        Ok(json!([[1, 2], [1, 2, 1, 2], 2]))
    );
    assert_eq!(runtime.assertions_run() - before, 1);
    assert!(runtime.take_assertions().is_empty());
}

#[test]
fn declarations_and_class_level_rules_stay_live_and_roll_back_as_their_spelling() {
    let mut compared = 0;
    compared += behaves_alike(&[
        "xs = [1, 2, 3]",
        "n = 2",
        "t = {{xs|n}}",
        "t",
        "xs.push(4, 5)",
        "t",
        "n = 3",
        "t",
        "xs.shift()",
        "t",
        "xs = []",
        "t",
        "xs = [9]",
        "t",
        "xs.pop()",
        "t",
        "xs.push(1, 2)",
        "try: n = 1 / 0 catch: 1",
        "[n, t]",
        "n = 0",
        "t",
        "n = 1",
        "t",
    ]);
    compared += behaves_alike(&[
        "class Strip",
        "a = Strip(pattern=[1, 0], times=2)",
        "$Strip.tiles = {{$Strip.pattern|$Strip.times}}",
        "b = Strip(pattern=[], times=3)",
        "[a.tiles, b.tiles]",
        "a.pattern.push(5)",
        "a.times = 3",
        "b.pattern = [7]",
        "[a.tiles, b.tiles]",
        "try: a.times = 1 / 0 catch: 1",
        "[a.tiles, a.times]",
        "try: Strip(pattern=[1], times=1 / 0) catch: 2",
        "Strip.length",
    ]);
    compared += behaves_alike(&[
        "class Seat(n): this.n = n",
        "Seat(1)",
        "a = Seat(2)",
        "rows = {{Seat|2}}",
        "rows.map(s -> s.n)",
        "Seat(3)",
        "rows.map(s -> s.n)",
        "a.n = 20",
        "rows.map(s -> s.n)",
        "Seat.remove(a)",
        "rows.map(s -> s.n)",
        "k = 1",
        "per = {{Seat|k}}",
        "per.length",
        "try: k = 1 / 0 catch: 3",
        "[k, per.length]",
    ]);
    compared += behaves_alike(&[
        "top = 1",
        "rs = {{[top, 2]|2}}",
        "top = 9",
        "rs",
        "o = {row: [1, 2]}",
        "vs = {{o.row|2}}",
        "o.row = [4, 5]",
        "vs",
        "o.row.push(6)",
        "vs",
    ]);
    assert_eq!(compared, 23 + 13 + 16 + 10);
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2, 3]\nn = 2\nt = xs.repeat(n)")
        .unwrap();
    let mut longhand = Runtime::new();
    longhand
        .run(&format!(
            "xs = [1, 2, 3]\nn = 2\nt = {}",
            spelling("xs", "n")
        ))
        .unwrap();
    assert_eq!(dependencies(&runtime, "t"), "xs,n");
    let sorted = |runtime: &Runtime| {
        let mut names: Vec<String> = dependencies(runtime, "t")
            .split(',')
            .map(str::to_string)
            .collect();
        names.sort();
        names
    };
    assert_eq!(sorted(&runtime), sorted(&longhand));
    assert_eq!(
        outcome("xs = [1, 2, 3]\ndef twice(ys) => ys.repeat(2)\ntwice(xs)"),
        Ok(json!([1, 2, 3, 1, 2, 3]))
    );
    assert_eq!(
        outcome(&format!(
            "xs = [1, 2, 3]\ndef twice(ys) => {}\ntwice(xs)",
            spelling("ys", "2")
        )),
        Err("ReferenceError: ys is not defined (line 3, column 1)".to_string())
    );
}

#[test]
fn value_suppose_why_and_affects_treat_repeat_as_a_list_query() {
    let compared = behaves_alike(&[
        "xs = [4, 8]",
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
            "xs = [4, 8]\nsnap = xs.value.repeat(2)\nlive = xs.repeat(2)\nxs.push(16)\n[snap, live]"
        ),
        Ok(json!([[4, 8, 4, 8], [4, 8, 16, 4, 8, 16]]))
    );
    assert_eq!(
        outcome(
            "xs = [4, 8]\nlive = xs.repeat(2)\nwhatif = suppose xs.push(23): xs.repeat(2)\n[whatif, live, xs.length]"
        ),
        Ok(json!([[4, 8, 23, 4, 8, 23], [4, 8, 4, 8], 2]))
    );
    assert_eq!(
        outcome(
            "xs = [4, 8]\nn = 2\nlive = xs.repeat(n)\nwhatif = suppose n = 1: xs.repeat(n)\n[whatif, live, n]"
        ),
        Ok(json!([[4, 8], [4, 8, 4, 8], 2]))
    );
    let mut runtime = Runtime::new();
    runtime.run("xs = [1, 2]\nn = 2\nt = xs.repeat(n)").unwrap();
    for (source, expected) in [
        ("(why t)[0].rule", json!("t = xs.repeat(n)")),
        ("(why t)[0].from", json!(["xs", "n"])),
        ("t |> why |> nodes", json!(["t", "xs", "n"])),
        ("(affects xs)[0].rule", json!("t = xs.repeat(n)")),
        ("(affects n)[0].rule", json!("t = xs.repeat(n)")),
    ] {
        assert_eq!(outcome_in(&mut runtime, source), Ok(expected), "{source}");
    }
}

#[test]
fn a_class_population_is_a_receiver_and_its_instances_keep_their_members() {
    let inherited =
        "class Base:\n    def repeat(n) => n\nclass Tool extends Base\nt = Tool()\nu = Tool()\n";
    let renamed =
        |reading: &str| outcome(&format!("{inherited}{reading}").replace("repeat", "twice"));
    for (setup, own, expected) in [
        (
            "class Tool:\n    def repeat(n) => n * 2\nt = Tool()\nu = Tool()\n",
            "t.repeat(4)",
            Ok(json!(8)),
        ),
        (
            "class Tool:\n    function repeat(n) { return n * 2 }\nt = Tool()\nu = Tool()\n",
            "t.repeat(4)",
            Ok(json!(8)),
        ),
        (
            "class Tool:\n    this.repeat = 3\nt = Tool()\nu = Tool()\n",
            "t.repeat",
            Ok(json!(3)),
        ),
        (
            "class Tool\nt = Tool(repeat=n -> n * 2)\nu = Tool(repeat=1)\n",
            "t.repeat(4)",
            Ok(json!(8)),
        ),
        (
            "class Tool\nt = Tool(repeat=7)\nu = Tool()\n",
            "t.repeat",
            Ok(json!(7)),
        ),
        (
            "class Tool\n$Tool.repeat = 5\nt = Tool()\nu = Tool()\n",
            "t.repeat",
            Ok(json!(5)),
        ),
        (
            "class Tool\n$Tool.repeat = () -> 9\nt = Tool()\nu = Tool()\n",
            "t.repeat()",
            Ok(json!(9)),
        ),
        (inherited, "t.repeat(4)", renamed("t.repeat(4)")),
    ] {
        for call in [
            "w = Tool.repeat(2)",
            "w = $Tool.repeat(2)",
            "k = Tool\nw = k.repeat(2)",
        ] {
            let source =
                format!("{setup}{call}\n[w.length, w[0] == t, w[1] == u, w[2] == t, w[3] == u]");
            assert_eq!(
                outcome(&source),
                Ok(json!([4, true, true, true, true])),
                "{source}"
            );
        }
        assert_eq!(
            outcome(&format!("{setup}Tool.repeat(2)")),
            outcome(&format!("{setup}{}", spelling("Tool", "2"))),
            "{setup}"
        );
        assert_eq!(
            outcome(&format!("{setup}Tool.repeat")),
            Ok(json!(null)),
            "{setup}"
        );
        assert_eq!(outcome(&format!("{setup}{own}")), expected, "{setup}{own}");
    }
    assert_eq!(
        outcome(&format!("{inherited}t.repeat")),
        renamed("t.repeat")
    );
    for (source, expected) in [
        ("class Empty\nEmpty.repeat(3)", json!([])),
        ("class Empty\nkind = Empty\nkind.repeat(2)", json!([])),
        (
            "class Tool\nTool.repeat = () -> 1\nTool.repeat(1)",
            json!([]),
        ),
        ("class Seat\nSeat()\nSeat.list().repeat(2).length", json!(2)),
        ("class Seat\nSeat()\nSeat.all().repeat(3).length", json!(3)),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    let mut runtime = Runtime::new();
    runtime.run("class E\nws = E.repeat(2)").unwrap();
    assert_eq!(outcome_in(&mut runtime, "ws"), Ok(json!([])));
    assert_eq!(outcome_in(&mut runtime, "e = E()\nws.length"), Ok(json!(2)));
    assert_eq!(
        outcome_in(
            &mut runtime,
            "f = E()\n[ws.length, ws[1] == f, ws[2] == e, ws[3] == f]"
        ),
        Ok(json!([4, true, true, true]))
    );
    assert_eq!(
        outcome_in(
            &mut runtime,
            "E.remove(e)\n[ws.length, ws[0] == f, ws[1] == f]"
        ),
        Ok(json!([2, true, true]))
    );
}

#[test]
fn arguments_are_evaluated_once_left_to_right_after_the_receiver_and_ignored() {
    for (source, expected) in [
        ("xs = [1, 2]\nxs.repeat(2, 1)", json!([1, 2, 1, 2])),
        (
            "xs = [1, 2]\nxs.repeat(2, \"x\", null)",
            json!([1, 2, 1, 2]),
        ),
        (
            "marks = []\nxs = [1, 2]\n[xs.repeat(2, marks.push(1), marks.push(2)), marks]",
            json!([[1, 2, 1, 2], [1, 2]]),
        ),
        (
            "marks = []\nxs = [1, 2]\n[xs.repeat(marks.push(1)), marks]",
            json!([[1, 2], [1]]),
        ),
        (
            "xs = [1, 2]\n[xs.repeat(xs.push(3) - 1), xs]",
            json!([[1, 2, 1, 2], [1, 2, 3]]),
        ),
        (
            "class P\nP()\nP()\n[P.repeat([P(), 1][1]).length, P.length]",
            json!([2, 3]),
        ),
        (
            "marks = []\nn = null\nn.repeat(marks.push(1))\nmarks.length",
            json!(0),
        ),
        ("n = null\nn.repeat(2)", json!(null)),
        ("n = null\ntypeof n.repeat(2)", json!("undefined")),
        ("o = {}\no.xs.repeat(2)", json!(null)),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    for source in [
        "xs = [1, 2]\nxs.repeat(missing)",
        "xs = [1, 2]\nxs.repeat(0, missing)",
        "xs = [1, 2]\nxs.repeat(1 / 0, missing)",
        "xs = []\nxs.repeat(missing)",
        "class C\nC.repeat(missing)",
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
    assert_eq!(outcome("n = null\nn.repeat(missing)"), Ok(json!(null)));
}

#[test]
fn repeat_stands_wherever_a_method_call_stands() {
    let setup = "xs = [1, 2]\nflag = 0\n";
    let twice = json!([1, 2, 1, 2]);
    for (source, expected) in [
        ("xs.repeat(2)", twice.clone()),
        ("t = xs.repeat(2)\nt", twice.clone()),
        ("[xs.repeat(2), 1]", json!([[1, 2, 1, 2], 1])),
        ("p = {a: xs.repeat(2)}\np.a", twice.clone()),
        ("def f(x) => x.length\nf(xs.repeat(2))", json!(4)),
        ("c = true\nc ? xs.repeat(2) : 0", twice.clone()),
        ("xs.repeat(2).map(x -> x * 10)", json!([10, 20, 10, 20])),
        ("xs.repeat(2)[3]", json!(2)),
        ("xs.repeat(2).length", json!(4)),
        ("xs.repeat(2).repeat(2)", json!([1, 2, 1, 2, 1, 2, 1, 2])),
        ("[xs].repeat(2).flat()", twice.clone()),
        ("xs.reverse().repeat(2)", json!([2, 1, 2, 1])),
        ("xs.repeat(2).reverse()", json!([2, 1, 2, 1])),
        ("xs.repeat(3).sum()", json!(9)),
        ("`${xs.repeat(2).length} items`", json!("4 items")),
        ("f\"{xs.repeat(2).length} items\"", json!("4 items")),
        ("def h() => xs.repeat(2)\nh()", twice.clone()),
        ("def h():\n    return xs.repeat(2)\nh()", twice.clone()),
        ("def h(ys) => ys.repeat(2)\nh(xs)", twice.clone()),
        ("k = () -> xs.repeat(2)\nk()", twice.clone()),
        (
            "[xs, [3]].map(x -> x.repeat(2))",
            json!([[1, 2, 1, 2], [3, 3]]),
        ),
        (
            "class M:\n    def items(self) => xs.repeat(2)\nM().items()",
            twice.clone(),
        ),
        (
            "class B\n$B.t = $B.xs.repeat(2)\nB(xs=[1, 2]).t",
            twice.clone(),
        ),
        ("if xs.repeat(2).length > 3: flag = 1\nflag", json!(1)),
        ("try: xs.repeat(2) catch: 0", twice.clone()),
        ("assert(xs.repeat(2), [1, 2, 1, 2])\n1", json!(1)),
        (
            "suppose xs.push(3): xs.repeat(2)",
            json!([1, 2, 3, 1, 2, 3]),
        ),
        ("xs.repeat(2).some(x -> x == 2)", json!(true)),
        ("xs.repeat(2).includes(2)", json!(true)),
        ("xs.repeat(2).filter(x -> x > 1)", json!([2, 2])),
        ("xs.chunk(1).repeat(2)", json!([[1], [2], [1], [2]])),
        ("xs.windows(2).repeat(2)", json!([[1, 2], [1, 2]])),
        ("(0..<2).repeat(2)", json!([0, 1, 0, 1])),
        ("(xs.repeat(2))", twice.clone()),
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
        .run("xs = [1, 2]\no = {repeat: x -> x + 1}\nclass A:\n    def repeat(n) => n * 3\nA()\nA()\nclass B\nb = B()\nf = x -> x\nn = null\nd = Date(0)\nmarks = []\nobj = {a: 1}")
        .unwrap();
    for (source, expected) in [
        ("xs.repeat", Ok(json!(null))),
        ("typeof xs.repeat", Ok(json!("undefined"))),
        ("g = xs.repeat\ng", Ok(json!(null))),
        (
            "xs[\"repeat\"](2)",
            Err("TypeError: xs[\"repeat\"] is not a function (line 1, column 1)"),
        ),
        ("o.repeat(1)", Ok(json!(2))),
        ("A.repeat(1).length", Ok(json!(2))),
        ("A.repeat(2).length", Ok(json!(4))),
        ("A().repeat(2)", Ok(json!(6))),
        ("A.repeat(1).length", Ok(json!(3))),
        ("b.repeat(2)", Ok(json!(null))),
        ("typeof b.repeat(2)", Ok(json!("undefined"))),
        ("typeof obj.repeat(2)", Ok(json!("undefined"))),
        ("n.repeat(marks.push(1))", Ok(json!(null))),
        ("typeof n.repeat(2)", Ok(json!("undefined"))),
        ("marks.length", Ok(json!(0))),
        ("x = 1\nx is repeat", Ok(json!("repeat"))),
        ("\"ab\".repeat(2)", Ok(json!("abab"))),
        ("\"ab\".repeat(2.9)", Ok(json!("abab"))),
        (
            "(5).repeat(2)",
            Err("TypeError: number.repeat is not a function (line 1, column 1)"),
        ),
        (
            "true.repeat(2)",
            Err("TypeError: boolean.repeat is not a function (line 1, column 1)"),
        ),
        (
            "f.repeat(2)",
            Err("TypeError: function.repeat is not a function (line 1, column 1)"),
        ),
        (
            "d.repeat(2)",
            Err("TypeError: Date.repeat is not a function (line 1, column 1)"),
        ),
        (
            "Math.repeat([1, 2], 2)",
            Err("TypeError: Math.repeat is not a function (line 1, column 1)"),
        ),
        (
            "Number.repeat(1)",
            Err("TypeError: Number.repeat is not a function (line 1, column 1)"),
        ),
        (
            "repeat([1, 2], 2)",
            Err("ReferenceError: repeat is not defined (line 1, column 1)"),
        ),
        ("xs * 2", Ok(json!(null))),
        ("k = 0\nrepeat 3: k += 1\nk", Ok(json!(3))),
        (
            "out = []\nrepeat 3 as i: out.push(i)\nout",
            Ok(json!([0, 1, 2])),
        ),
        ("m = 0\nrepeat:\n    m += 1\nuntil m > 2\nm", Ok(json!(3))),
        ("[1, 2].concat([1, 2])", Ok(json!([1, 2, 1, 2]))),
        ("[1, 2, 3].windows(2)", Ok(json!([[1, 2], [2, 3]]))),
        ("[1, 2].zip([3, 4])", Ok(json!([[1, 3], [2, 4]]))),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    for (source, expected) in [
        ("repeat = 3\nrepeat + 1", json!(4)),
        ("def repeat(x) => x * 2\nrepeat(4)", json!(8)),
        ("p = {repeat: 5}\np.repeat", json!(5)),
        ("q = {}\nq.repeat = 2\nq.repeat", json!(2)),
        ("repeat = [1, 2]\nrepeat.repeat(2)", json!([1, 2, 1, 2])),
        ("class C\nc = C(repeat=1)\nc.repeat", json!(1)),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    let syntax = Runtime::new().run("ys = [1]\nrepeat of ys").unwrap_err();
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
        tokenize("xs.repeat(3)")
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect::<Vec<_>>(),
        vec![
            Token::Identifier("xs".to_string()),
            Token::Dot,
            Token::Identifier("repeat".to_string()),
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
        "t = xs.repeat(3)",
        "t = Seat.repeat(n)",
        "$C.tiles = $C.xs.repeat($C.n)",
        "f(xs.repeat(2), [ys.repeat(3)])",
        "t = xs.repeat(2, 9)",
        "t = xs.reverse().repeat(3)",
        "t = \"ab\".repeat(2)",
    ] {
        let written = tree(template);
        let rendered = generate_all(&written);
        assert!(rendered.contains(".repeat("), "{rendered}");
        assert_eq!(
            repeat_calls(&rendered),
            repeat_calls(template),
            "{template}"
        );
        assert_eq!(tree(&rendered), written, "{rendered}");
    }
    assert_eq!(
        generate_all(&tree("t = xs.repeat(3).map(x -> x * 2)")),
        "t=xs.repeat(3).map(function())"
    );
    assert_eq!(
        generate_all(&tree("if xs.repeat(2).length > 1: flag = 1")),
        "if(xs.repeat(2).length>1){flag=1}"
    );
    let statements = tree("xs.repeat(3)");
    let [Stmt::Expression(Expr::Call { callee, arguments })] = statements.as_slice() else {
        panic!("repeat parses as one call");
    };
    let Expr::Member { object, property } = callee.as_ref() else {
        panic!("repeat is a member call");
    };
    assert_eq!(**object, Expr::Identifier("xs".to_string()));
    assert_eq!(property, "repeat");
    assert_eq!(arguments.len(), 1);
    assert_eq!(
        outcome("xs = [1, 2]\nxs.repeat(2)(1)"),
        Err("TypeError: xs.repeat(2) is not a function (line 2, column 1)".to_string())
    );
}

#[test]
fn the_caller_programs_read_as_designed() {
    for (written, longhand) in [
        (
            "xs = [1, 2]\nxs.repeat(3)",
            "xs = [1, 2]\nxs.concat(xs, xs)",
        ),
        (
            "xs = [1, 2]\nxs.repeat(3)",
            "xs = [1, 2]\n(0..<3).flatMap(i -> xs)",
        ),
        ("xs = [1, 2]\nxs.repeat(1)", "xs = [1, 2]\nxs.slice()"),
        ("xs = [1, 2]\nxs.repeat(0)", "xs = [1, 2]\n[]"),
        ("xs = []\nxs.repeat(4)", "xs = []\n[]"),
        (
            "beat = [1, 0]\ntrack = beat.repeat(2)\nbeat.push(2)\ntrack",
            "beat = [1, 0]\ntrack = (0..<2).flatMap(i -> beat)\nbeat.push(2)\ntrack",
        ),
        (
            "grid = [[1, 2], [3, 4]]\ngrid.repeat(2)",
            "grid = [[1, 2], [3, 4]]\ngrid.concat(grid)",
        ),
        (
            "grid = [[1, 2], [3, 4]]\ngrid.map(row -> row.repeat(2))",
            "grid = [[1, 2], [3, 4]]\ngrid.map(row -> row.concat(row))",
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\nItem.repeat(2).map(i -> i.v)",
            "class Item\nItem(v=1)\nItem(v=2)\n(0..<2).flatMap(i -> Item[:]).map(i -> i.v)",
        ),
        (
            "class Strip\n$Strip.tiles = $Strip.pattern.repeat(2)\ns = Strip(pattern=[1, 0])\ns.tiles",
            "class Strip\n$Strip.tiles = $Strip.pattern.concat($Strip.pattern)\ns = Strip(pattern=[1, 0])\ns.tiles",
        ),
        (
            "n = 3\nxs = [5, 1]\nn = 2\nxs.repeat(n).length",
            "n = 3\nxs = [5, 1]\nn = 2\n(0..<n).flatMap(i -> xs).length",
        ),
        (
            "letters = [\"a\", \"b\"]\nletters.repeat(2).join(\"\")",
            "letters = [\"a\", \"b\"]\n\"ab\".repeat(2)",
        ),
    ] {
        assert!(calls_repeat(written), "{written}");
        let result = outcome(written);
        assert!(result.is_ok(), "{written}");
        assert_eq!(result, outcome(longhand), "{written}");
    }
    for (source, expected) in [
        ("xs = [1, 2]\nxs.repeat(1 / 0)", Err(SIZE_ERROR)),
        ("xs = [1, 2]\nxs.repeat(Number.MAX_VALUE)", Err(SIZE_ERROR)),
        ("xs = [1, 2]\nxs.repeat(-1)", Ok(json!([]))),
        ("xs = [1, 2]\nxs.repeat(2.5)", Ok(json!([1, 2, 1, 2]))),
        ("xs = [1, 2]\nxs.repeat(\"2\")", Ok(json!([1, 2, 1, 2]))),
        ("xs = [1, 2]\nxs.repeat()", Ok(json!([]))),
        ("xs = [1, 2]\nxs.repeat(null)", Ok(json!([]))),
        ("xs = [1, 2]\nxs.repeat(2, 9)", Ok(json!([1, 2, 1, 2]))),
        ("xs = [1, 2]\nxs.repeat", Ok(json!(null))),
        ("s = \"ab\"\ns.repeat(2)", Ok(json!("abab"))),
        ("xs = []\nxs.repeat(1 / 0)", Ok(json!([]))),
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
    for (count, message) in [
        ("2.5", "Range bounds must be integers"),
        ("null", "Range bounds must be integers"),
        ("\"2\"", "Range bounds must be integers"),
        ("true", "Range bounds must be integers"),
        ("[2]", "Range bounds must be integers"),
        ("0 / 0", "Range bounds must be integers"),
        ("100001", "Range is too large"),
    ] {
        assert_eq!(
            outcome(&format!("xs = [1]\n{}", spelling("xs", count))),
            Err(format!("TypeError: {message} (line 2, column 1)")),
            "{count}"
        );
        assert!(
            outcome(&format!("xs = [1]\nxs.repeat({count})")).is_ok(),
            "{count}"
        );
    }
    assert_eq!(
        outcome("n = 2\ngrid = [[1, 2], [3]]\ngrid.map(row -> row.repeat(n))"),
        Ok(json!([[1, 2, 1, 2], [3, 3]]))
    );
    assert_eq!(
        outcome("n = 2\ngrid = [[1, 2], [3]]\ngrid.map(row -> (0..<n).flatMap(i -> row))"),
        Err("ReferenceError: row is not defined (line 3, column 1)".to_string())
    );
}

#[test]
fn large_lists_repeat_through_the_public_api() {
    let mut runtime = Runtime::new();
    runtime.run("xs = (0..<1000).map(x -> x)").unwrap();
    assert_eq!(
        outcome_in(
            &mut runtime,
            "rs = xs.repeat(100)\n[rs.length, rs[0], rs[99999]]"
        ),
        Ok(json!([100_000, 0, 999]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "xs.push(1000)\n[rs.length, rs[100099]]"),
        Ok(json!([100_100, 1000]))
    );
    assert_eq!(
        outcome_in(
            &mut runtime,
            "[1].repeat(100000) == (0..<100000).flatMap(i -> [1])"
        ),
        Ok(json!(true))
    );
    assert_eq!(
        outcome_in(&mut runtime, "[1].repeat(100001).length"),
        Ok(json!(100_001))
    );
    assert_eq!(
        outcome_in(&mut runtime, "(0..<100001).flatMap(i -> [1])"),
        Err("TypeError: Range is too large (line 1, column 1)".to_string())
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-list-repetition-{label}-{}.nuc",
            std::process::id()
        ));
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        Self(path)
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

impl Drop for SourceFile {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).unwrap();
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
fn files_graphs_and_repl_sessions_run_repeat() {
    let file = SourceFile::new("file");
    let program = "xs = [3, 1]\nt = xs.repeat(2)\nxs.push(5)\nt";
    let spelled = program.replace("xs.repeat(2)", &spelling("xs", "2"));
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "3,1,5,3,1,5\n"),
            (&["--json"][..], "[3.0,1.0,5.0,3.0,1.0,5.0]\n"),
        ] {
            let written = file.run(&program.replace('\n', newline), options);
            let longhand = file.run(&spelled.replace('\n', newline), options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, longhand.stdout, "{options:?}");
            assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
        }
    }
    let standing = "xs = [1, 2]\nflag = 0\nif xs.repeat(2).length > 3: flag = 1\nxs.push(3)\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(graph.contains("if(xs.repeat(2).length>3) [if]"), "{graph}");
    }
    for source in ["[1, 2].repeat(1 / 0)\n", "[1].repeat(Number.MAX_VALUE)\n"] {
        let failed = file.run(source, &["--json"]);
        assert!(!failed.status.success(), "{failed:?}");
        assert_eq!(
            String::from_utf8(failed.stderr).unwrap(),
            format!("TypeError: {SIZE_ERROR} (line 1, column 1)\n")
        );
    }
    let session = "xs = [3, 1]\nt = xs.repeat(2)\nxs.push(5)\nt\nt.map(x -> x * 2)\nclass Seat\n[Seat.repeat(2).length]\n.exit\n";
    let spelled_session = session.replace("xs.repeat(2)", &spelling("xs", "2"));
    let failing = "xs = [1]\n[1, 2].repeat(1 / 0)\nxs.repeat(2)\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let longhand = repl(&spelled_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, longhand.stdout, "{options:?}");
            assert_eq!(output.stderr, longhand.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "\n[3.0,1.0,5.0,3.0,1.0,5.0]\n[6.0,2.0,10.0,6.0,2.0,10.0]\n"
            } else {
                "\n3,1,5,3,1,5\n6,2,10,6,2,10\n"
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
            let repeated = if options.contains(&"--json") {
                "\n[1.0,1.0]\n"
            } else {
                "\n1,1\n"
            };
            assert!(answer.ends_with(repeated), "{options:?} {answer}");
        }
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.197.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-197-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(calls_repeat(&record.code), "{}", record.id);
        calls += repeat_calls(&record.code);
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
    assert_eq!(calls, 13);
}

mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::{Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid turns a number a boolean and a list into text with toString ToString and to_string and keeps the text live",
    "Nucleoid labels the seats of a class with toString and ToString in class level rules and joins the labels with to_string",
    "Nucleoid measures text with ToString in a function keeps the error of a radix argument and rolls back a write that turns a held number into a date",
];
const REFERENCE_TITLE: &str =
    "Nucleoid keeps a scoreboard's text live with toString to_string and ToString";
const README_TITLE: &str = "Conversion names keep an order's quantity, total and basket text live";
const EXAMPLES_TITLE: &str =
    "Conversion names keep a board of meter readings and their digit counts live";

const NAMES: [&str; 3] = ["toString", "ToString", "to_string"];

const KIND_CHANGE: &str = "try: n = Date(0) catch: assert: [error, shown], [\"TypeError: Date.to_string is not a function\", \"42\"]\n";

const SETUP: &str = "n = 5\nf = 1.5\nflag = true\ns = \"hi\"\nxs = [1, [2, 3]]\nbox = {n: 7, xs: [4]}\nempty = []\nmixed = [null, \"a\", true, 2.5]\nclass Item(v): this.v = v\nit = Item(3)\nitems = [it]\ndef pick() => [7, 8]\nwords = \"a,b\"\n";

const RECEIVERS: [(&str, &str); 36] = [
    ("n", "5"),
    ("f", "1.5"),
    ("(0.1 + 0.2)", "0.30000000000000004"),
    ("(1 / 0)", "Infinity"),
    ("(-1 / 0)", "-Infinity"),
    ("(0 / 0)", "NaN"),
    ("(-0)", "0"),
    ("(1e21)", "1000000000000000000000"),
    ("(2 ** 53)", "9007199254740992"),
    ("(n * 2)", "10"),
    ("flag", "true"),
    ("false", "false"),
    ("(n > 3)", "true"),
    ("s", "hi"),
    ("\"\"", ""),
    ("\"a,b\"", "a,b"),
    ("words", "a,b"),
    ("xs", "1,2,3"),
    ("empty", ""),
    ("mixed", "null,a,true,2.5"),
    ("[1, [2, [3]]]", "1,2,3"),
    ("box.xs", "4"),
    ("box.n", "7"),
    ("xs[0]", "1"),
    ("xs[1]", "2,3"),
    ("xs[1:]", "2,3"),
    ("pick()", "7,8"),
    ("xs.map(x -> x)", "1,2,3"),
    ("words.split(\",\")", "a,b"),
    ("(1..=3)", "1,2,3"),
    ("n.value", "5"),
    ("xs.value", "1,2,3"),
    ("items", "[object it]"),
    ("it.v", "3"),
    ("Item.map(i -> i.v)", "3"),
    ("[it.v, \"x\"]", "3,x"),
];

const CONTEXTS: [&str; 7] = [
    "CALL",
    "t = CALL\nt",
    "def g() => CALL\ng()",
    "[CALL]",
    "'<${CALL}>'",
    "f'<{CALL}>'",
    "typeof CALL",
];

#[derive(Deserialize)]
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

fn own_case(title: &str) -> common::Case {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    spec.into_iter()
        .chain(reference)
        .chain(readme)
        .chain(examples)
        .find(|case| case.title == title)
        .unwrap_or_else(|| panic!("{title} is in its document"))
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn calls_matching(source: &str, ending: &str) -> usize {
    let written = format!("{:?}", tree(source));
    NAMES
        .iter()
        .map(|name| {
            written
                .matches(&format!("property: {name:?} }}, arguments: {ending}"))
                .count()
        })
        .sum()
}

fn conversion_calls(source: &str) -> usize {
    calls_matching(source, "")
}

fn bare_calls(source: &str) -> usize {
    calls_matching(source, "[] }")
}

fn group_start(bytes: &[u8], close: usize) -> usize {
    let mut depth = 0;
    let mut at = close;
    loop {
        match bytes[at] {
            b')' | b']' => depth += 1,
            b'(' | b'[' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return at;
        }
        at -= 1;
    }
}

fn receiver_start(text: &str, dot: usize) -> usize {
    let bytes = text.as_bytes();
    let mut at = dot;
    while at > 0 {
        match bytes[at - 1] {
            b')' | b']' => at = group_start(bytes, at - 1),
            b'"' => at = text[..at - 1].rfind('"').unwrap(),
            byte if byte.is_ascii_alphanumeric() || b"_$.@".contains(&byte) => at -= 1,
            _ => break,
        }
    }
    at
}

fn first_call(text: &str) -> Option<(usize, usize, usize)> {
    NAMES
        .iter()
        .filter_map(|name| {
            let call = format!(".{name}()");
            text.find(&call).map(|dot| (dot, dot + call.len()))
        })
        .min()
        .map(|(dot, end)| (receiver_start(text, dot), dot, end))
}

fn respelled(source: &str) -> String {
    let mut text = source.to_string();
    while let Some((start, dot, end)) = first_call(&text) {
        text = format!(
            "{}String({}){}",
            &text[..start],
            &text[start..dot],
            &text[end..]
        );
    }
    text
}

fn confusions(receiver: &str) -> [String; 3] {
    [
        format!("({receiver})"),
        "\"\"".to_string(),
        format!("(\"[\" + String({receiver}) + \"]\")"),
    ]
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

fn normalized(runtime: &Runtime, value: &Value) -> serde_json::Value {
    let json = renumbered(&runtime.serialize_json(value).unwrap());
    integral(serde_json::from_str(&json).unwrap())
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => Ok(normalized(runtime, &value)),
        Err(error) => Err(renumbered(&error.to_string())),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn gives_as_spelled(source: &str, expected: serde_json::Value) {
    let spelled = respelled(source);
    assert_eq!(bare_calls(&spelled), 0, "{spelled}");
    let result = outcome(source);
    assert_eq!(result, Ok(expected), "{source}");
    assert_eq!(result, outcome(&spelled), "{source}");
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    normalized(&runtime, &value)
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = Runtime::new()
        .run(source)
        .expect_err(&format!("{source} raises"));
    (error.kind(), renumbered(&error.message()), error.position())
}

fn raised(kind: ErrorKind, message: &str, line: usize) -> (ErrorKind, String, Option<Position>) {
    (kind, message.to_string(), Some(Position::new(line, 1)))
}

fn graph_shape(runtime: &Runtime) -> String {
    let nodes: Vec<String> = runtime
        .graph
        .nodes()
        .map(|node| {
            let reads: Vec<String> = node.dependencies.iter().map(ToString::to_string).collect();
            let updates: Vec<String> = node.dependents.iter().map(ToString::to_string).collect();
            format!("{} [{}] {reads:?} {updates:?}", node.key, node.kind)
        })
        .collect();
    renumbered(&nodes.join("\n"))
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

fn behaves_as_spelled(steps: &[&str]) -> usize {
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    let mut asserted = 0;
    for step in steps {
        let longhand = respelled(step);
        assert_eq!(bare_calls(&longhand), 0, "{longhand}");
        assert_eq!(
            outcome_in(&mut written, step).map(|value| respelled(&value.to_string())),
            outcome_in(&mut spelled, &longhand).map(|value| value.to_string()),
            "{step}"
        );
        assert_eq!(
            respelled(&graph_shape(&written)),
            graph_shape(&spelled),
            "{step}"
        );
        asserted += common::assertions::protected_assertions(&tree(step)).len();
    }
    for runtime in [&mut written, &mut spelled] {
        assert_eq!(runtime.assertions_run(), asserted, "{steps:?}");
        assert!(runtime.take_assertions().is_empty(), "{steps:?}");
    }
    steps.len()
}

#[test]
fn only_the_new_cases_call_the_conversion_names_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut calls = 0;
    let mut bare = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(conversion_calls(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        calls += conversion_calls(&case.source);
        bare += bare_calls(&case.source);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        assert!(case.expected.is_some(), "{} declares a return", case.title);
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
    let own: Vec<common::Case> = own_titles().map(own_case).collect();
    for (name, expected) in NAMES.into_iter().zip([5, 6, 6]) {
        let call = format!(".{name}()");
        let called = own
            .iter()
            .filter(|case| case.source.contains(&call))
            .count();
        assert_eq!(called, expected, "{name}");
    }
    for form in [
        "label = count.toString()",
        "status = ready.ToString().toUpperCase()",
        "listed = tags.to_string()",
        "tags.push(4.5)",
        "$Seat.code = $Seat.row.toString()",
        "$Seat.front = ($Seat.row < 3).ToString()",
        "chart = Seat.map(s -> s.label).to_string()",
        "Seat.find(s -> s.row == 2).row = 10",
        "def width(value): return value.ToString().length",
        "shown = n.to_string()",
        "try: n.toString(16) catch: assert: error, \"TypeError: number.toString is not a function\"",
        KIND_CHANGE.trim_end(),
        "line = [score.toString(), lives.to_string()]",
        "[line, (score > 5).ToString()]",
        "total = (qty * price).ToString()",
        "basket = [qty, price].to_string()",
        "$Meter.text = $Meter.reading.toString()",
        "$Meter.digits = $Meter.reading.to_string().length",
        "board = Meter.map(m -> m.text).ToString()",
    ] {
        assert!(own.iter().any(|case| case.source.contains(form)), "{form}");
    }
    assert_eq!(written, 6);
    assert_eq!(calls, 18);
    assert_eq!(bare, 17);
    assert_eq!(assertions, 8);
    assert_eq!(cases, 1813);
}

#[test]
fn the_audit_finds_every_conversion_call_and_nothing_else() {
    for source in [
        "n.toString()",
        "x.ToString()",
        "[1].to_string()",
        "$C.n.toString()",
        "f(x).ToString()",
        "(1 + 2).to_string()",
        "\"a\".toString()",
        "a.b.c.ToString()",
        "xs[0].to_string()",
        "xs@first.toString()",
        "t = n.value.ToString()",
    ] {
        assert_eq!(conversion_calls(source), 1, "{source}");
        assert_eq!(bare_calls(source), 1, "{source}");
        assert_eq!(bare_calls(&respelled(source)), 0, "{source}");
    }
    for source in ["n.toString(16)", "n.ToString(\"F2\")", "xs.to_string(1, 2)"] {
        assert_eq!(conversion_calls(source), 1, "{source}");
        assert_eq!(bare_calls(source), 0, "{source}");
        assert_eq!(respelled(source), source);
    }
    for source in [
        "toString()",
        "n.toString",
        "o = {toString: 1}",
        "\"n.toString()\"",
        "n.tostring()",
        "n.toStringX()",
        "def to_string(a) => a",
        "x is toString",
        "n.String()",
        "n.to_s()",
        "String(n)",
    ] {
        assert_eq!(conversion_calls(source), 0, "{source}");
    }
    for (source, spelled) in [
        ("n.toString()", "String(n)"),
        ("(score > 5).ToString()", "String((score > 5))"),
        (
            "board = Meter.map(m -> m.text).ToString()",
            "board = String(Meter.map(m -> m.text))",
        ),
        (
            "$Seat.label = $Seat.code + $Seat.letter.ToString()",
            "$Seat.label = $Seat.code + String($Seat.letter)",
        ),
        ("[qty, price].to_string()", "String([qty, price])"),
        ("\"a,b\".toString()", "String(\"a,b\")"),
        ("xs[1:].to_string()", "String(xs[1:])"),
        (
            "n.ToString().ToString().to_string()",
            "String(String(String(n)))",
        ),
        ("if(n.toString()==\"5\")", "if(String(n)==\"5\")"),
        ("'<${n.toString()}>'", "'<${String(n)}>'"),
    ] {
        assert_eq!(respelled(source), spelled, "{source}");
    }
}

#[test]
fn every_new_case_gives_what_string_gives() {
    let mut rewrites = 0;
    for title in own_titles() {
        let case = own_case(title);
        let source = case.source.replace(KIND_CHANGE, "");
        assert_eq!(
            source.len() < case.source.len(),
            title == SPEC_TITLES[2],
            "{title}"
        );
        let spelled = respelled(&source);
        assert_eq!(bare_calls(&spelled), 0, "{title}");
        rewrites += bare_calls(&source);
        let assertions = common::assertions::protected_assertions(&tree(&source));
        assert_eq!(
            assertions
                .iter()
                .map(|assertion| respelled(assertion))
                .collect::<Vec<_>>(),
            common::assertions::protected_assertions(&tree(&spelled)),
            "{title}"
        );
        let written = common::Case {
            title: title.to_string(),
            source,
            expected: case.expected.clone(),
        };
        let original = common::Case {
            title: title.to_string(),
            source: spelled,
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(&written, assertions.len()),
            run_checked(&original, assertions.len()),
            "{title}"
        );
    }
    assert_eq!(rewrites, 17);
}

#[test]
fn every_conversion_of_the_new_cases_is_told_from_its_likely_confusions() {
    let mut separated = 0;
    let mut calls = 0;
    for title in own_titles() {
        let case = own_case(title);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        let case_calls = conversion_calls(&case.source);
        for name in NAMES {
            let call = format!(".{name}()");
            for (dot, _) in case.source.match_indices(&call) {
                let start = receiver_start(&case.source, dot);
                let receiver = &case.source[start..dot];
                assert!(!receiver.is_empty(), "{title}: {name} at {dot}");
                calls += 1;
                for confused in confusions(receiver) {
                    let source = format!(
                        "{}{confused}{}",
                        &case.source[..start],
                        &case.source[dot + call.len()..]
                    );
                    assert_eq!(
                        conversion_calls(&source) + 1,
                        case_calls,
                        "{title}: {name} read as {confused}"
                    );
                    let mutant = common::Case {
                        title: title.to_string(),
                        source,
                        expected: case.expected.clone(),
                    };
                    assert!(
                        common::check_with_count(&mut Runtime::new(), &mutant, count).is_err(),
                        "{title}: {receiver}.{name}() read as {confused} still passes"
                    );
                    separated += 1;
                }
            }
        }
    }
    assert_eq!(calls, 17);
    assert_eq!(separated, 51);
}

#[test]
fn the_new_cases_stand_right_after_nuc_214_and_before_the_indexed_repeat_loops() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid uses the Kotlin list names in a class level rule and a function and rolls back a predicate that is not a function",
            "Nucleoid numbers instances with the index of a repeat loop and links each to the one before",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid keeps scores live with the Kotlin names subList joinToString indexOfFirst and indexOfLast",
            "Nucleoid builds linked steps with an indexed repeat loop and keeps the last index",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Kotlin list names keep a delivery route's next stop and its next legs live",
            "An indexed repeat loop pairs every player with each one listed before",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Kotlin list names keep a print queue's first big job and the documents before it live",
            "An indexed repeat loop pairs each closing bracket with its opening one",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} is in its document"))
        };
        let first = position(previous) + 1;
        for (offset, title) in own.iter().chain([&following]).enumerate() {
            assert_eq!(position(title), first + offset, "{title}");
        }
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### String conversion method aliases\n\n```\n")
        .expect("the language reference documents the conversion names");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected.as_deref(),
        Some("[[\"10\",\"1,1\"],\"true\"]")
    );
    for line in [
        "value.toString()  value.ToString()     JavaScript, Java, Kotlin and C# spellings: exactly String(value), on numbers, strings, booleans and lists, without an argument (NUC 219)",
        "value.to_string()                      Rust spelling: exactly String(value), on the same receivers, without an argument (NUC 219)",
        "instance `toString()`, `ToString()` and `to_string()`, exactly `String(value)` ([NUC 219](nuc-0219.md))",
        "instance `toString()`, `ToString()` and `to_string()`, exactly `String(number)` ([NUC 219](nuc-0219.md))",
        "and the conversions `toString()`, `ToString()` and `to_string()`, exactly `String(text)` ([NUC 219](nuc-0219.md))",
        "the string conversion aliases `toString()`, `ToString()` and `to_string()`, exactly `String(list)` without an argument ([NUC 219](nuc-0219.md))",
        "[root contract](../nucleoid.spec.md#string-conversion-method-aliases)",
        "[NUC 219](nuc-0219.md) adds the string conversion methods `toString()`",
        "`t = lives.to_string()`, the rule that `why` shows is",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let kotlin = reference
        .find("\n### Kotlin list method aliases\n")
        .unwrap();
    let conversion = reference
        .find("\n### String conversion method aliases\n")
        .unwrap();
    let padding = reference.find("\n### Reactive string padding\n").unwrap();
    assert!(kotlin < conversion && conversion < padding);
    for (document, link, contract) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 219](docs/nuc-0219.md)",
            "(nucleoid.spec.md#string-conversion-method-aliases)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 219](nuc-0219.md)",
            "(../nucleoid.spec.md#string-conversion-method-aliases)",
        ),
    ] {
        let document = document.replace("\r\n", "\n");
        assert!(document.contains(link), "{link}");
        assert!(document.contains(contract), "{contract}");
        let kotlin = document.find("\n## Kotlin list method aliases\n").unwrap();
        let conversion = document
            .find("\n## String conversion method aliases\n")
            .unwrap();
        let loops = document.find("\n## Indexed repeat loops\n").unwrap();
        assert!(kotlin < conversion && conversion < loops, "{link}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let kotlin = specification
        .find("\n## Kotlin list method aliases\n")
        .unwrap();
    let padding = specification
        .find("\n## Reactive string padding\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## String conversion method aliases\n")
        .expect("the specification states the conversion names");
    assert!(kotlin < before.len() && before.len() < padding);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 219](docs/nuc-0219.md)",
        "`TypeError(\"number.toString is not a function\")`",
        "`TypeError(\"Item.toString is not a function\")`",
        "`TypeError(\"Date.ToString is not a function\")`",
        "`TypeError(\"Date.to_string is not a function\")`",
        "`TypeError(\"function.ToString is not a function\")`",
        "`TypeError(\"Cannot assign 'toString' on number\")`",
        "`ReferenceError(\"toString is not defined\")`",
        "`TypeError(\"toString is not an operation\")`",
        "`ReferenceError(\"str is not defined\")`",
        "`t = xs.toString()`",
        "`tests/string_conversion_aliases.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

#[test]
fn each_name_converts_as_string_over_the_receiver_grid() {
    let mut agreed = 0;
    for (receiver, text) in RECEIVERS {
        for context in CONTEXTS {
            let spelled = format!(
                "{SETUP}{}",
                context.replace("CALL", &format!("String({receiver})"))
            );
            let expected = outcome(&spelled);
            assert!(expected.is_ok(), "{spelled}: {expected:?}");
            if context == "CALL" {
                assert_eq!(expected, Ok(json!(text)), "{receiver}");
            }
            for name in NAMES {
                let program = format!(
                    "{SETUP}{}",
                    context.replace("CALL", &format!("{receiver}.{name}()"))
                );
                assert_eq!(bare_calls(&program), 1, "{program}");
                assert_eq!(respelled(&program), spelled, "{program}");
                assert_eq!(outcome(&program), expected, "{program}");
                agreed += 1;
            }
        }
    }
    assert_eq!(agreed, 756);
}

#[test]
fn a_call_with_an_argument_keeps_its_accepted_reading() {
    for (source, expected) in [
        (
            "n = 255\nn.toString(16)",
            raised(ErrorKind::Type, "number.toString is not a function", 2),
        ),
        (
            "n = 2.5\nn.ToString(\"F2\")",
            raised(ErrorKind::Type, "number.ToString is not a function", 2),
        ),
        (
            "[1, 2].to_string(\", \")",
            raised(ErrorKind::Type, "[1,2].to_string is not a function", 1),
        ),
        (
            "true.toString(1)",
            raised(ErrorKind::Type, "boolean.toString is not a function", 1),
        ),
        (
            "\"hi\".ToString(1)",
            raised(ErrorKind::Type, "hi.ToString is not a function", 1),
        ),
        (
            "s = \"hi\"\ns.to_string(\"x\")",
            raised(ErrorKind::Type, "hi.to_string is not a function", 2),
        ),
        (
            "n = 5\nn.toString(missing)",
            raised(ErrorKind::Type, "number.toString is not a function", 2),
        ),
        (
            "xs = [1]\nxs.toString(missing)",
            raised(ErrorKind::Reference, "missing is not defined", 2),
        ),
        (
            "s = \"hi\"\ns.to_string(missing)",
            raised(ErrorKind::Reference, "missing is not defined", 2),
        ),
        (
            "n = 5\nn.toString()(1)",
            raised(ErrorKind::Type, "n.toString() is not a function", 2),
        ),
    ] {
        assert_eq!(failure(source), expected, "{source}");
    }
    for (source, expected) in [
        ("\"hi\".toString(16)", json!("hi")),
        (
            "marks = []\ns = \"hi\"\n[s.toString(marks.push(1)), marks.length]",
            json!(["hi", 1]),
        ),
        (
            "marks = []\nx = null\nx.toString(marks.push(1))\nx.ToString(marks.push(2))\nmarks.length",
            json!(0),
        ),
        (
            "marks = []\nn = 5\ntry: n.toString(marks.push(1)) catch: [error, marks.length]",
            json!(["TypeError: number.toString is not a function", 0]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn declarations_record_the_dependencies_of_string() {
    let mut steps = 0;
    for program in [
        &["n = 5", "t = n.toString()", "n = 6", "t"][..],
        &[
            "xs = [1]",
            "ys = [2]",
            "t = [xs, ys].to_string()",
            "ys.push(3)",
            "t",
        ][..],
        &["box = {n: 7}", "t = box.n.ToString()", "box.n = 8", "t"][..],
        &[
            "s = \"a,b\"",
            "t = s.split(\",\").to_string()",
            "s = \"c\"",
            "t",
        ][..],
        &[
            "class Item",
            "Item(v=1)",
            "t = Item.map(i -> i.v).ToString()",
            "Item(v=2)",
            "t",
        ][..],
        &[
            "class Item",
            "$Item.code = $Item.n.toString()",
            "Item(n=1)",
            "Item(n=2)",
            "Item.map(i -> i.code)",
        ][..],
        &[
            "flag = 0",
            "n = 4",
            "if n.toString() == \"5\": flag = 1",
            "n = 5",
            "flag",
        ][..],
        &[
            "n = 3",
            "t = (n > 2).ToString()",
            "n = 1",
            "assert: t, \"false\"",
        ][..],
    ] {
        steps += behaves_as_spelled(program);
    }
    assert_eq!(steps, 36);
    let mut runtime = Runtime::new();
    runtime
        .run("n = 5\nxs = [1]\nbox = {n: 7}\na = n.toString()\nb = [n, xs].ToString()\nc = box.n.to_string()")
        .unwrap();
    assert_eq!(dependencies(&runtime, "a"), "n");
    assert_eq!(dependencies(&runtime, "b"), "n,xs");
    assert_eq!(dependencies(&runtime, "c"), "box,obj:0.n");
}

#[test]
fn conversions_stay_live_roll_back_and_follow_instances_created_before_and_after() {
    for (source, expected) in [
        (
            "count = 7\nlabel = count.toString()\ncount = 12\nlabel",
            json!("12"),
        ),
        ("xs = [1]\nt = xs.to_string()\nxs.push(2)\nt", json!("1,2")),
        ("xs = [1, 2]\nt = xs.toString()\nxs = 7\nt", json!("7")),
        (
            "class Item\nItem(n=1)\n$Item.code = $Item.n.to_string()\nItem(n=2)\nItem.find(i -> i.n == 1).n = 11\nItem.map(i -> i.code)",
            json!(["11", "2"]),
        ),
        (
            "def label(x) => x.ToString() + \"!\"\n[label(1), label([1, 2]), label(true), label(\"a\")]",
            json!(["1!", "1,2!", "true!", "a!"]),
        ),
        (
            "xs = [3, 1, 2]\n[xs.filter(x -> x > 1).ToString(), xs.reduce((a, b) -> a + b, 0).to_string()]",
            json!(["3,2", "6"]),
        ),
        (
            "t = '${(1 + 1).toString()}-${[1, 2].ToString()}'\nt",
            json!("2-1,2"),
        ),
        ("n = 12\nn.to_string().split(\"\")", json!(["1", "2"])),
        ("[1, 2].toString() == String([1, 2])", json!(true)),
        ("5.toString()", json!("5")),
        ("(0..<3).to_string()", json!("0,1,2")),
    ] {
        gives_as_spelled(source, expected);
    }
    for name in NAMES {
        let source = format!("x = 5\nt = x.{name}()\ntry: x = y -> y catch: [error, x, t]");
        assert_eq!(
            outcome(&source),
            Ok(json!([
                format!("TypeError: function.{name} is not a function"),
                5,
                "5"
            ])),
            "{source}"
        );
        let mut runtime = Runtime::new();
        runtime.run(&format!("xs = [1]\nt = xs.{name}()")).unwrap();
        assert!(runtime.run("xs = d -> d").is_err());
        assert_eq!(outcome_in(&mut runtime, "[xs, t]"), Ok(json!([[1], "1"])));
    }
}

#[test]
fn snapshots_value_suppose_why_and_affects_treat_the_names_as_string() {
    for (source, expected) in [
        (
            "xs = [1, 2]\nfrozen := xs.toString()\nxs.push(3)\n[frozen, xs.toString()]",
            json!(["1,2", "1,2,3"]),
        ),
        ("n = 4\nt = n.value.ToString()\nn = 6\nt", json!("4")),
        (
            "n = 4\nlabel = n.toString()\nr = suppose n = 9: label\n[r, label]",
            json!(["9", "4"]),
        ),
        ("xs = [1, 2]\nxs.push(3)\nxs@first.toString()", json!("1,2")),
        ("n = 1\nn = 2\nn@first.ToString()", json!("1")),
    ] {
        gives_as_spelled(source, expected);
    }
    for (source, expected) in [
        (
            "xs = [1]\nt = xs.toString()\nwhy t",
            json!([
                {"from": ["xs"], "holds": "1", "node": "t", "rule": "t = xs.toString()", "state": "derived"},
                {"from": [], "holds": [1], "node": "xs", "rule": "xs = [1]", "state": "stated"}
            ]),
        ),
        (
            "n = 3\nt = n.ToString()\naffects n",
            json!([
                {"from": ["n"], "holds": "3", "node": "t", "rule": "t = n.ToString()", "state": "derived"}
            ]),
        ),
    ] {
        let written = outcome(source).unwrap();
        assert_eq!(written, expected, "{source}");
        let spelled = outcome(&respelled(source)).unwrap();
        assert_eq!(
            respelled(&written.to_string()),
            spelled.to_string(),
            "{source}"
        );
    }
}

#[test]
fn a_standing_call_reads_its_name_on_each_evaluation() {
    for name in NAMES {
        let standing = format!("x = 5\nt = x.{name}()\n");
        let (identifier, instance) = if name == "toString" {
            (json!("obj:0"), json!("x"))
        } else {
            (json!(null), json!(null))
        };
        for (written, expected) in [
            ("x = {a: 1}", identifier),
            ("class K\nx = K()", instance),
            ("x = [1, 2]", json!("1,2")),
            ("x = \"five\"", json!("five")),
            ("x = false", json!("false")),
            ("x = null", json!(null)),
        ] {
            let source = format!("{standing}{written}\nt");
            assert_eq!(outcome(&source), Ok(expected), "{source}");
        }
        let dated = format!("{standing}x = Date(0)\nt");
        if name == "toString" {
            assert_eq!(
                outcome(&dated),
                Ok(json!("Thu Jan 01 1970 00:00:00 GMT+0000"))
            );
        } else {
            assert_eq!(
                failure(&dated),
                raised(
                    ErrorKind::Type,
                    &format!("Date.{name} is not a function"),
                    3
                )
            );
            assert_eq!(
                outcome(&format!("{standing}try: x = Date(0) catch: [error, x, t]")),
                Ok(json!([
                    format!("TypeError: Date.{name} is not a function"),
                    5,
                    "5"
                ]))
            );
        }
    }
}

#[test]
fn other_receivers_keep_their_accepted_readings() {
    for (source, expected) in [
        (
            "box = {n: 7}\n[box.toString(), typeof box.ToString(), typeof box.to_string()]",
            Ok(json!(["obj:0", "undefined", "undefined"])),
        ),
        (
            "class Item\na = Item()\n[a.toString(), a.ToString(), a.to_string(), String(a), \"\" + a]",
            Ok(json!(["a", null, null, "[object a]", "[object a]"])),
        ),
        (
            "class Item\nItem()\nItem.toString()",
            Err("TypeError: Item.toString is not a function (line 3, column 1)"),
        ),
        (
            "class Item\nItem()\nItem.ToString()",
            Err("TypeError: Item.ToString is not a function (line 3, column 1)"),
        ),
        (
            "class Item\nItem()\nItem.to_string()",
            Err("TypeError: Item.to_string is not a function (line 3, column 1)"),
        ),
        (
            "class Item\nItem()\n[String(Item), String(Item.list())]",
            Ok(json!(["class Item", "[object obj:0]"])),
        ),
        (
            "d = Date(0)\n[d.toString(), String(d)]",
            Ok(json!([
                "Thu Jan 01 1970 00:00:00 GMT+0000",
                "Thu Jan 01 1970 00:00:00 GMT+0000"
            ])),
        ),
        (
            "d = Date(0)\nd.ToString()",
            Err("TypeError: Date.ToString is not a function (line 2, column 1)"),
        ),
        (
            "d = Date(0)\nd.to_string()",
            Err("TypeError: Date.to_string is not a function (line 2, column 1)"),
        ),
        (
            "g = x -> x\ng.toString()",
            Err("TypeError: function.toString is not a function (line 2, column 1)"),
        ),
        (
            "def h(x) => x\nh.to_string()",
            Err("TypeError: function.to_string is not a function (line 2, column 1)"),
        ),
        (
            "r = /a+/\nr.ToString()",
            Err("TypeError: ToString is not a function (line 2, column 1)"),
        ),
        (
            "Math.toString()",
            Err("TypeError: Math.toString is not a function (line 1, column 1)"),
        ),
        (
            "String.to_string()",
            Err("TypeError: String.to_string is not a function (line 1, column 1)"),
        ),
        (
            "Number.ToString()",
            Err("TypeError: Number.ToString is not a function (line 1, column 1)"),
        ),
        (
            "Date.toString()",
            Err("TypeError: Date.toString is not a function (line 1, column 1)"),
        ),
        (
            "class Math\nMath.toString()",
            Err("TypeError: Math.toString is not a function (line 2, column 1)"),
        ),
        (
            "Boolean.toString()",
            Err("ReferenceError: Boolean is not defined (line 1, column 1)"),
        ),
        (
            "List.ToString()",
            Err("ReferenceError: List is not defined (line 1, column 1)"),
        ),
        (
            "JSON.to_string()",
            Err("ReferenceError: JSON is not defined (line 1, column 1)"),
        ),
        (
            "x = null\n[x.toString(), x.ToString(), x.to_string()]",
            Ok(json!([null, null, null])),
        ),
        (
            "o = {}\n[o.missing.toString(), o.missing.to_string()]",
            Ok(json!([null, null])),
        ),
        ("undefined.ToString()", Ok(json!(null))),
        (
            "n = 5\n[typeof n.toString, typeof n.ToString, typeof n.to_string]",
            Ok(json!(["undefined", "undefined", "undefined"])),
        ),
        (
            "xs = [1]\n[xs.toString, xs.ToString, xs.to_string]",
            Ok(json!([null, null, null])),
        ),
        (
            "n = 5\nn.toString = 7",
            Err("TypeError: Cannot assign 'toString' on number (line 2, column 1)"),
        ),
        (
            "xs = [1]\nxs.to_string = 1",
            Err("TypeError: Cannot assign 'to_string' on list (line 2, column 1)"),
        ),
        (
            "toString(5)",
            Err("ReferenceError: toString is not defined (line 1, column 1)"),
        ),
        (
            "xs = [1]\nxs |> toString",
            Err("TypeError: toString is not an operation"),
        ),
        (
            "n = 5\nn.to_s()",
            Err("TypeError: number.to_s is not a function (line 2, column 1)"),
        ),
        (
            "n = 5\nn.String()",
            Err("TypeError: number.String is not a function (line 2, column 1)"),
        ),
        (
            "n = 5\nn.__str__()",
            Err("TypeError: number.__str__ is not a function (line 2, column 1)"),
        ),
        (
            "n = 5\nn.tostring()",
            Err("TypeError: number.tostring is not a function (line 2, column 1)"),
        ),
        (
            "n = 5\nn.Tostring()",
            Err("TypeError: number.Tostring is not a function (line 2, column 1)"),
        ),
        (
            "n = 5\nn.To_String()",
            Err("TypeError: number.To_String is not a function (line 2, column 1)"),
        ),
        ("n = 5\nn.description", Ok(json!(null))),
        (
            "str(5)",
            Err("ReferenceError: str is not defined (line 1, column 1)"),
        ),
        ("toString = 3\ntoString + 1", Ok(json!(4))),
        ("def to_string(a) => a + 1\nto_string(2)", Ok(json!(3))),
        ("ToString = x -> x * 2\nToString(4)", Ok(json!(8))),
        ("x = 1\nx is toString", Ok(json!("toString"))),
        (
            "o = {toString: 5}\no.toString()",
            Err("TypeError: obj:0.toString is not a function (line 2, column 1)"),
        ),
        ("o = {toString: 5}\no.toString", Ok(json!(5))),
        (
            "o = {ToString: () -> \"mine\"}\no.ToString()",
            Ok(json!("mine")),
        ),
        (
            "o = {to_string: s -> s + \"!\"}\no.to_string(\"a\")",
            Ok(json!("a!")),
        ),
        (
            "class Tool:\n    def ToString() => \"custom\"\nTool().ToString()",
            Ok(json!("custom")),
        ),
        (
            "class Tool:\n    def toString() => \"own\"\nt = Tool()\n[t.toString(), \"\" + t]",
            Ok(json!(["own", "[object t]"])),
        ),
        ("class C\nc = C(to_string=1)\nc.to_string", Ok(json!(1))),
        (
            "class A\nA(v=1)\n$A.w = $A.ToString()\nA.map(a -> a.w)",
            Ok(json!([null])),
        ),
        (
            "class A\nA(v=1)\n$A.w = $A.toString()\nA.map(a -> a.w)",
            Ok(json!(["obj:0"])),
        ),
        (
            "xs = [1]\nxs[\"toString\"]()",
            Err("TypeError: xs[\"toString\"] is not a function (line 2, column 1)"),
        ),
        ("o = {a: 1}\n\"\" + o", Ok(json!("[object obj:0]"))),
        (
            "def label(x) => x.ToString()\ntry: label(Date(0)) catch: error",
            Ok(json!("TypeError: Date.ToString is not a function")),
        ),
    ] {
        assert_eq!(
            outcome(source),
            expected.map_err(ToString::to_string),
            "{source}"
        );
    }
}

#[test]
fn the_public_runtime_returns_text() {
    let mut runtime = Runtime::new();
    for (source, text) in [
        ("(5).toString()", "5"),
        ("true.ToString()", "true"),
        ("[1, [2, 3]].to_string()", "1,2,3"),
        ("\"hi\".ToString()", "hi"),
        ("(1 / 4).to_string()", "0.25"),
    ] {
        assert_eq!(
            runtime.run(source).unwrap(),
            Value::String(text.to_string()),
            "{source}"
        );
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-string-conversion-aliases-{label}-{}.nuc",
            std::process::id()
        ));
        std::fs::File::create(&path).unwrap();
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
fn files_graphs_checks_and_repl_sessions_call_the_names() {
    let file = SourceFile::new("file");
    let program = "n = 42\nflag = n > 40\nxs = [n, [1, 2]]\nshown = [n.toString(), flag.ToString(), xs.to_string()]\nn = 7\n[shown, n.to_string().length]";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "7,false,7,1,2,1\n"),
            (&["--json"][..], "[[\"7\",\"false\",\"7,1,2\"],1.0]\n"),
        ] {
            let written = file.run(&program.replace('\n', newline), options);
            let spelled = file.run(&respelled(program).replace('\n', newline), options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, spelled.stdout, "{options:?}");
            assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
        }
        let checked = file.run(&program.replace('\n', newline), &["--check"]);
        assert!(checked.status.success(), "{checked:?}");
        assert!(checked.stdout.is_empty() && checked.stderr.is_empty());
    }
    let standing = "n = 4\nflag = 0\nif n.toString() == \"5\": flag = 1\nn = 5\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        let spelled = file.run(&respelled(standing), options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(spelled.status.success(), "{options:?} {spelled:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(graph.contains("if(n.toString()==\"5\") [if]"), "{graph}");
        assert_eq!(
            respelled(&graph),
            String::from_utf8(spelled.stdout).unwrap()
        );
    }
    let failed = file.run("xs = [1]\nxs.toString(16)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: xs.toString is not a function (line 2, column 1)\n"
    );
    let session = "n = 5\nt = n.toString()\nn = 6\nt\n[1, 2].ToString()\ntrue.to_string()\nn.toString(2)\n.exit\n";
    for (options, expected) in [
        (&["--plain"][..], "5\n5\n6\n6\n1,2\ntrue\n"),
        (
            &["--plain", "--json"][..],
            "5.0\n\"5\"\n6.0\n\"6\"\n\"1,2\"\n\"true\"\n",
        ),
    ] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let spelled = repl(&respelled(session).replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, spelled.stdout, "{options:?}");
            assert_eq!(output.stderr, spelled.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(stdout.contains(expected), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "TypeError: number.toString is not a function (line 1, column 1)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.219.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    let mut spelled_alike = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-219-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(conversion_calls(&record.code) > 0, "{}", record.id);
        calls += conversion_calls(&record.code);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        let written = run_checked(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        );
        let spelled = outcome(&respelled(&record.code));
        let keeps_reading = ["synth-219-0009", "synth-219-0011"].contains(&record.id.as_str());
        assert_eq!(spelled == Ok(written), !keeps_reading, "{}", record.id);
        spelled_alike += usize::from(!keeps_reading);
    }
    assert_eq!(calls, 20);
    assert_eq!(spelled_alike, 10);
}

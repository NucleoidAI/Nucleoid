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
    "Nucleoid splits a list into chunks of a given size with chunk",
    "Nucleoid chunks the instances of a class in population order with chunk",
    "Nucleoid applies chunk in a class level rule and rolls back a size that is not a positive whole number",
];
const REFERENCE_TITLE: &str = "Nucleoid totals readings in batches with chunk";
const README_TITLE: &str = "Chunks keep a cinema's seats in rows of three";
const EXAMPLES_TITLE: &str = "Chunks mirror every row of a flattened grid";
const SIZE_ERROR: &str = "chunk expects a positive whole number";

const CASE_CALLS: [(&str, &str, &str); 6] = [
    ("cells.chunk(w)", "cells", "w"),
    ("Seat.chunk(2)", "Seat", "2"),
    (
        "$Grid.cells.chunk($Grid.width)",
        "$Grid.cells",
        "$Grid.width",
    ),
    ("readings.chunk(2)", "readings", "2"),
    ("seats.chunk(3)", "seats", "3"),
    ("cells.chunk(3)", "cells", "3"),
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

fn chunk_calls(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("property: \"chunk\" }, arguments: ")
        .count()
}

fn declares_chunk_member(source: &str) -> bool {
    let written = format!("{:?}", tree(source));
    written.contains("name: Some(\"chunk\")")
        || written.contains("(\"chunk\", ")
        || written.contains("property: \"chunk\" }, value: ")
}

fn calls_chunk(source: &str) -> bool {
    chunk_calls(source) > 0 && !declares_chunk_member(source)
}

fn spelling(receiver: &str, size: &str) -> String {
    format!("(0..<{receiver}.length)[::{size}].map(i -> {receiver}[i:i + {size}])")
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
        written.push_str(&format!("{receiver}.chunk({size})"));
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

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    let json = renumbered(&runtime.serialize_json(&value).unwrap());
    integral(serde_json::from_str(&json).unwrap())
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
        "number" => ((index * 7) % 5).to_string(),
        "string" => format!("\"{}\"", ["a", "b", "c"][index % 3]),
        "object" => format!("{{v: {index}}}"),
        "list" => format!("[{index}, {}]", index % 2),
        _ => ["null", "1", "undefined", "\"x\"", "true", "[2]", "{w: 3}"][index % 7].to_string(),
    }
}

fn list(kind: &str, length: usize) -> String {
    let items: Vec<String> = (0..length).map(|index| item(kind, index)).collect();
    format!("[{}]", items.join(", "))
}

fn both_outcomes(written: &str, spelled: &str) -> Result<serde_json::Value, String> {
    let result = outcome(written);
    assert_eq!(result, outcome(spelled), "{written}");
    result
}

#[test]
fn only_the_new_cases_call_chunk_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut calls = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(calls_chunk(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        calls += chunk_calls(&case.source);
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
    assert_eq!(assertions, 8);
    assert_eq!(cases, 1789);
}

#[test]
fn the_audit_finds_every_chunk_call_and_no_declared_member() {
    for source in [
        "xs.chunk(2)",
        "Seat.chunk(2)",
        "f(x).chunk(1)",
        "$C.xs.chunk($C.n)",
        "[1, 2].chunk(1)",
        "`${xs.chunk(2)} rows`",
        "f\"{xs.chunk(2)} rows\"",
        "\"rows ${xs.chunk(2)}\"",
        "t = c ? xs.chunk(2) : 0",
        "xs.map(x -> x.items.chunk(2))",
        "xs.chunk.length\nys.chunk(1)",
        "xs.chunk()",
    ] {
        assert!(calls_chunk(source), "{source}");
    }
    for source in [
        "xs.slice(0, 2)",
        "xs.chunk",
        "chunk(xs, 2)",
        "chunk = xs.length",
        "\"xs.chunk(2)\"",
        "# xs.chunk(2)\nx = 1",
        "xs.chunks(2)",
        "xs.chunked(2)",
        "xs.Chunk(2)",
        "x is chunk",
        "class B:\n    def chunk(n) => n\nB().chunk(1)",
        "o = {chunk: () => 1}\no.chunk()",
        "o = {}\no.chunk = x -> x\no.chunk(2)",
        "def chunk(xs, n) => xs\nchunk([1], 1)",
    ] {
        assert!(!calls_chunk(source), "{source}");
    }
    assert_eq!(chunk_calls("[xs.chunk(1), ys.chunk(2), zs.zip(xs)]"), 2);
}

#[test]
fn every_new_case_gives_what_its_range_spelling_gives() {
    let documents = documents();
    let mut rewrites = 0;
    for title in own_titles() {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is in its document"));
        let spelled = spelled_case(&case.source);
        assert_eq!(chunk_calls(&spelled), 0, "{title}");
        rewrites += chunk_calls(&case.source);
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
fn the_new_cases_stand_after_nuc_183_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid names the original query in sumOf maxOf and minOf errors and rolls back a failed statement",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid totals a cart and bounds bids with the Kotlin names sumOf maxOf and minOf",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Kotlin aggregate names keep the revenue and the largest and smallest orders live",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Kotlin aggregate names keep the stock of every shelf live",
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
        .split_once("### List and population chunks\n\n```\n")
        .expect("the language reference documents chunk");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[12,20,65,7]"));
    for line in [
        "items.chunk(size)  Name.chunk(size)    live consecutive sublists of size items; the last may be shorter (NUC 184)",
        "`zip(other)` and `zip(other, combine)` ([NUC 129](nuc-0129.md)), `chunk(size)` ([NUC 184](nuc-0184.md)),",
        "| `chunk expects a positive whole number` |",
        "[list and population chunks](../nucleoid.spec.md#list-and-population-chunks)",
        "[NUC 184](nuc-0184.md) adds `chunk(size)` to lists and class instance",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let zipping = reference
        .find("\n### List and population zipping\n")
        .unwrap();
    let chunks = reference
        .find("\n### List and population chunks\n")
        .unwrap();
    let stepped = reference.find("\n### Stepped slices\n").unwrap();
    assert!(zipping < chunks && chunks < stepped);
    assert!(include_str!("../FEATURES.md").contains("[NUC 184](docs/nuc-0184.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 184](nuc-0184.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let zipping = specification
        .find("\n## List and population zipping\n")
        .unwrap();
    let stepped = specification.find("\n## Stepped slices\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## List and population chunks\n")
        .expect("the specification states chunk");
    assert!(zipping < before.len() && before.len() < stepped);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("[NUC 184](docs/nuc-0184.md)"));
    assert!(contract.contains(&format!("`TypeError(\"{SIZE_ERROR}\")`")));
}

#[test]
fn chunk_gives_what_its_range_spelling_gives_over_the_grid() {
    let mut programs = 0;
    let mut values = 0;
    for kind in ITEM_KINDS {
        for length in 0..=9 {
            let items = list(kind, length);
            for size in 1..=5 {
                let next = size % 5 + 1;
                let setup = format!("xs = {items}\nw = {size}\n");
                for template in [
                    "{{xs|w}}",
                    "t = {{xs|w}}\nt",
                    "t = {{xs|w}}\nxs.push(0)\nt",
                    "t = {{xs|w}}\nw = NEXT\nxs.pop()\nt",
                    "t = {{xs|w}}.map(r -> r.length)\nxs.shift()\nt",
                    "def rows() => {{xs|w}}\nrows()",
                    "{{LIST|SIZE}}",
                ] {
                    let template = template
                        .replace("NEXT", &next.to_string())
                        .replace("LIST", &items)
                        .replace("SIZE", &size.to_string());
                    let (written, spelled) = written_and_spelled(&template);
                    assert!(calls_chunk(&written), "{written}");
                    assert_eq!(chunk_calls(&spelled), 0, "{spelled}");
                    let result =
                        both_outcomes(&format!("{setup}{written}"), &format!("{setup}{spelled}"));
                    programs += 1;
                    values += usize::from(result.is_ok());
                }
            }
        }
    }
    for length in 0..=9 {
        let seats: String = (0..length).map(|n| format!("Seat({n})\n")).collect();
        for size in 1..=5 {
            for template in [
                "{{Seat|SIZE}}.map(r -> r.map(s -> s.n))",
                "t = {{Seat|SIZE}}\nSeat(99)\nt.map(r -> r.map(s -> s.n))",
                "kind = Seat\nt = {{kind|SIZE}}\nSeat(98)\nt.map(r -> r.length)",
                "t = {{$Seat|SIZE}}\nt.map(r -> r[0].n)",
            ] {
                let template = template.replace("SIZE", &size.to_string());
                let (written, spelled) = written_and_spelled(&template);
                let setup = format!("class Seat(n): this.n = n\n{seats}");
                let result =
                    both_outcomes(&format!("{setup}{written}"), &format!("{setup}{spelled}"));
                programs += 1;
                values += usize::from(result.is_ok());
            }
            let rule = format!(
                "class Box(xs, n):\n    this.xs = xs\n    this.n = n\n$Box.rows = {{{{$Box.xs|$Box.n}}}}\nb = Box({}, {size})\nc = Box([7, 8, 9], {})\nb.xs.push(0)\nc.n = {size}\n[b.rows, c.rows]",
                list("number", length),
                size % 3 + 1,
            );
            let (written, spelled) = written_and_spelled(&rule);
            let result = both_outcomes(&written, &spelled);
            programs += 1;
            values += usize::from(result.is_ok());
        }
    }
    assert_eq!(programs, 5 * 10 * 5 * 7 + 10 * 5 * 5);
    assert_eq!(values, programs);
}

fn behaves_alike(steps: &[&str]) -> usize {
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    let mut compared = 0;
    let mut asserted = 0;
    for step in steps {
        let (chunked, longhand) = written_and_spelled(step);
        assert_eq!(
            outcome_in(&mut written, &chunked),
            outcome_in(&mut spelled, &longhand),
            "{chunked}"
        );
        asserted += common::assertions::protected_assertions(&tree(&chunked)).len();
        compared += 1;
    }
    for runtime in [&mut written, &mut spelled] {
        assert_eq!(runtime.assertions_run(), asserted, "{steps:?}");
        assert!(runtime.take_assertions().is_empty(), "{steps:?}");
    }
    compared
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
        "try: w = 0 catch: 1",
        "[w, t]",
        "if t.length > 2: throw \"long\"",
        "try: w = 1 catch: 2",
        "[w, t]",
        "w = 4",
        "t",
    ]);
    compared += behaves_alike(&[
        "class Grid",
        "$Grid.rows = {{$Grid.cells|$Grid.width}}",
        "g = Grid(cells=[1, 2, 3, 4, 5], width=2)",
        "h = Grid(cells=[], width=3)",
        "[g.rows, h.rows]",
        "g.cells.push(6)",
        "g.width = 4",
        "h.cells = [7, 8, 9, 10]",
        "[g.rows, h.rows]",
        "try: g.width = 0 catch: 1",
        "[g.rows, g.width]",
        "try: Grid(cells=[1], width=0) catch: 2",
        "Grid.length",
        "g.cells[0] = 50",
        "g.rows",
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
        "try: size = 0 catch: 3",
        "[size, per.length]",
    ]);
    assert_eq!(compared, 24 + 15 + 16);
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2, 3]\nw = 2\nt = xs.chunk(w)")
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
        outcome("xs = [1, 2, 3]\ndef rows(n) => xs.chunk(n)\nrows(2)"),
        Ok(json!([[1, 2], [3]]))
    );
    assert_eq!(
        outcome(&format!(
            "xs = [1, 2, 3]\ndef rows(n) => {}\nrows(2)",
            spelling("xs", "n")
        )),
        Err("ReferenceError: n is not defined (line 3, column 1)".to_string())
    );
}

#[test]
fn every_invalid_size_rolls_back_the_change_that_brings_it() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Seat(n): this.n = n\nseat = Seat(1)\nf = x -> 2\nxs = [1, 2, 3]\nw = 2\nt = xs.chunk(w)\nclass Grid\n$Grid.rows = $Grid.cells.chunk($Grid.width)\ng = Grid(cells=[1, 2, 3], width=2)")
        .unwrap();
    for size in INVALID_SIZES
        .iter()
        .filter(|size| !size.is_empty() && !size.contains(','))
    {
        for change in [format!("w = {size}"), format!("g.width = {size}")] {
            let error = runtime.run(&change).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{change}");
            assert_eq!(error.message(), SIZE_ERROR, "{change}");
            assert_eq!(
                outcome_in(&mut runtime, "[w, t, g.width, g.rows]"),
                Ok(json!([2, [[1, 2], [3]], 2, [[1, 2], [3]]])),
                "{change}"
            );
        }
        let error = runtime
            .run(&format!("Grid(cells=[4], width={size})"))
            .unwrap_err();
        assert_eq!(error.message(), SIZE_ERROR, "{size}");
        assert_eq!(outcome_in(&mut runtime, "Grid.length"), Ok(json!(1)));
    }
    let source = "log = []\ntry:\n    xs.push(4)\n    w = 0\ncatch error:\n    log.push(error)\nassert(log, [\"TypeError: chunk expects a positive whole number\"])\n[xs, t]";
    let before = runtime.assertions_run();
    assert_eq!(
        outcome_in(&mut runtime, source),
        Ok(json!([[1, 2, 3], [[1, 2], [3]]]))
    );
    assert_eq!(runtime.assertions_run() - before, 1);
    assert!(runtime.take_assertions().is_empty());
}

#[test]
fn value_suppose_and_why_treat_chunk_as_a_list_query() {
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
            "xs = [4, 8, 15]\nsnap = xs.value.chunk(2)\nlive = xs.chunk(2)\nxs.push(16)\n[snap, live]"
        ),
        Ok(json!([[[4, 8], [15]], [[4, 8], [15, 16]]]))
    );
    assert_eq!(
        outcome(
            "xs = [4, 8, 15]\nlive = xs.chunk(2)\nwhatif = suppose xs.push(23): xs.chunk(2)\n[whatif, live, xs.length]"
        ),
        Ok(json!([[[4, 8], [15, 23]], [[4, 8], [15]], 3]))
    );
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2, 3]\nw = 2\nt = xs.chunk(w)")
        .unwrap();
    assert_eq!(
        outcome_in(&mut runtime, "(why t)[0].rule"),
        Ok(json!("t = xs.chunk(w)"))
    );
    assert_eq!(
        outcome_in(&mut runtime, "(why t)[0].from"),
        Ok(json!(["xs", "w"]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "t |> why |> nodes"),
        Ok(json!(["t", "xs", "w"]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "(affects xs)[0].rule"),
        Ok(json!("t = xs.chunk(w)"))
    );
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
            let source = format!("{receiver}.chunk({size})");
            let error = runtime.run(&source).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{source}");
            assert_eq!(error.message(), SIZE_ERROR, "{source}");
            assert_eq!(error.position(), Some(Position::new(1, 1)), "{source}");
        }
    }
    for (source, expected) in [
        ("[1, 2, 3].chunk(1)", json!([[1], [2], [3]])),
        ("[1, 2, 3].chunk(2.0)", json!([[1, 2], [3]])),
        ("[1, 2, 3].chunk(1e300)", json!([[1, 2, 3]])),
        ("[1, 2, 3].chunk(Number.MAX_INTEGER)", json!([[1, 2, 3]])),
        ("[1, 2, 3].chunk(2, 9)", json!([[1, 2], [3]])),
        ("[1, 2, 3].chunk(2, \"x\", null, 0)", json!([[1, 2], [3]])),
        ("[].chunk(1)", json!([])),
        ("Empty.chunk(3)", json!([])),
    ] {
        assert_eq!(outcome_in(&mut runtime, source), Ok(expected), "{source}");
    }
    for source in [
        "xs.chunk(missing)",
        "xs.chunk(0, missing)",
        "xs.chunk(2, missing)",
        "Seat.chunk(missing)",
    ] {
        let error = runtime.run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Reference, "{source}");
        assert_eq!(error.message(), "missing is not defined", "{source}");
    }
    assert_eq!(
        outcome_in(&mut runtime, "n.chunk(missing)"),
        Ok(json!(null))
    );
    assert_eq!(
        outcome_in(&mut runtime, "try: xs.chunk(0) catch: error"),
        Ok(json!(format!("TypeError: {SIZE_ERROR}")))
    );
}

#[test]
fn only_calls_on_lists_and_populations_change() {
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2]\no = {chunk: x -> x + 1, size: 4}\nclass A:\n    def chunk(n) => n * 3\nA()\nA()\nclass B\nb = B()\nf = x -> x\nn = null\nd = Date(0)\nmarks = []\nobj = {a: 1}")
        .unwrap();
    for (source, expected) in [
        ("xs.chunk", Ok(json!(null))),
        ("typeof xs.chunk", Ok(json!("undefined"))),
        ("g = xs.chunk\ng", Ok(json!(null))),
        (
            "xs[\"chunk\"](2)",
            Err("TypeError: xs[\"chunk\"] is not a function (line 1, column 1)"),
        ),
        ("o.chunk(1)", Ok(json!(2))),
        ("A.chunk(1).length", Ok(json!(2))),
        ("A.chunk(2).map(r -> r.length)", Ok(json!([2]))),
        ("A().chunk(2)", Ok(json!(6))),
        ("A.chunk(2).map(r -> r.length)", Ok(json!([2, 1]))),
        ("b.chunk(2)", Ok(json!(null))),
        ("typeof b.chunk(2)", Ok(json!("undefined"))),
        ("typeof obj.chunk(2)", Ok(json!("undefined"))),
        ("n.chunk(marks.push(1))", Ok(json!(null))),
        ("typeof n.chunk(2)", Ok(json!("undefined"))),
        ("marks.length", Ok(json!(0))),
        ("x = 1\nx is chunk", Ok(json!("chunk"))),
        (
            "\"abcd\".chunk(2)",
            Err("TypeError: abcd.chunk is not a function (line 1, column 1)"),
        ),
        (
            "(5).chunk(2)",
            Err("TypeError: number.chunk is not a function (line 1, column 1)"),
        ),
        (
            "true.chunk(2)",
            Err("TypeError: boolean.chunk is not a function (line 1, column 1)"),
        ),
        (
            "f.chunk(2)",
            Err("TypeError: function.chunk is not a function (line 1, column 1)"),
        ),
        (
            "d.chunk(2)",
            Err("TypeError: Date.chunk is not a function (line 1, column 1)"),
        ),
        (
            "Math.chunk([1, 2], 1)",
            Err("TypeError: Math.chunk is not a function (line 1, column 1)"),
        ),
        (
            "Number.chunk(1)",
            Err("TypeError: Number.chunk is not a function (line 1, column 1)"),
        ),
        (
            "chunk([1, 2], 1)",
            Err("ReferenceError: chunk is not defined (line 1, column 1)"),
        ),
        ("[1, 2].zip([3, 4])", Ok(json!([[1, 3], [2, 4]]))),
        ("[1, 2, 3].partition(x -> x > 1)", Ok(json!([[2, 3], [1]]))),
        ("ys = [1, 2, 3, 4]\nys[0:2]", Ok(json!([1, 2]))),
        ("(0..<4)[::2]", Ok(json!([0, 2]))),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    let syntax = runtime.run("ys = [1]\nchunk of ys").unwrap_err();
    assert_eq!(syntax.kind(), ErrorKind::Syntax);
    assert_eq!(syntax.message(), "Unexpected keyword 'of'");
    for name in [
        "chunks",
        "chunked",
        "Chunk",
        "CHUNK",
        "chunk_by",
        "windowed",
        "batched",
        "each_slice",
        "pairwise",
        "groupBy",
    ] {
        for (receiver, label) in [("xs", "xs"), ("A", "A"), ("[3]", "[3]")] {
            let error = runtime.run(&format!("{receiver}.{name}(2)")).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type);
            assert_eq!(error.message(), format!("{label}.{name} is not a function"));
        }
    }
    assert_eq!(
        tokenize("xs.chunk(2)")
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect::<Vec<_>>(),
        vec![
            Token::Identifier("xs".to_string()),
            Token::Dot,
            Token::Identifier("chunk".to_string()),
            Token::LeftParen,
            Token::Number(2.0),
            Token::RightParen,
            Token::Eof,
        ]
    );
}

#[test]
fn calls_render_as_written_and_read_back_as_the_same_tree() {
    for template in [
        "t = xs.chunk(2)",
        "t = Seat.chunk(n)",
        "$C.rows = $C.xs.chunk($C.n)",
        "f(xs.chunk(2), [ys.chunk(3)])",
        "t = xs.chunk(2, 9)",
    ] {
        let written = tree(template);
        let rendered = generate_all(&written);
        assert!(rendered.contains(".chunk("), "{rendered}");
        assert_eq!(chunk_calls(&rendered), chunk_calls(template), "{template}");
        assert_eq!(tree(&rendered), written, "{rendered}");
    }
    let rendered = generate_all(&tree("t = xs.chunk(2).map(r -> r.sum())"));
    assert_eq!(rendered, "t=xs.chunk(2).map(function())");
    let rendered = generate_all(&tree("if xs.chunk(2).length > 1: flag = 1"));
    assert_eq!(rendered, "if(xs.chunk(2).length>1){flag=1}");
    let statements = tree("xs.chunk(2)");
    let [Stmt::Expression(Expr::Call { callee, arguments })] = statements.as_slice() else {
        panic!("chunk parses as one call");
    };
    let Expr::Member { object, property } = callee.as_ref() else {
        panic!("chunk is a member call");
    };
    assert_eq!(**object, Expr::Identifier("xs".to_string()));
    assert_eq!(property, "chunk");
    assert_eq!(arguments.as_slice(), [Expr::Number(2.0)]);
}

#[test]
fn the_caller_programs_read_as_designed() {
    for (written, longhand) in [
        (
            "[1, 2, 3, 4, 5].chunk(2)",
            "xs = [1, 2, 3, 4, 5]\n(0..<xs.length)[::2].map(i -> xs[i:i + 2])",
        ),
        (
            "[1, 2, 3, 4].chunk(2)",
            "xs = [1, 2, 3, 4]\n(0..<xs.length)[::2].map(i -> xs[i:i + 2])",
        ),
        (
            "[1, 2].chunk(5)",
            "xs = [1, 2]\n(0..<xs.length)[::5].map(i -> xs[i:i + 5])",
        ),
        (
            "[].chunk(3)",
            "xs = []\n(0..<xs.length)[::3].map(i -> xs[i:i + 3])",
        ),
        (
            "[1, 2].chunk(1)",
            "xs = [1, 2]\n(0..<xs.length)[::1].map(i -> xs[i:i + 1])",
        ),
        (
            "class Seat(n):\n    this.n = n\nSeat(1)\nSeat(2)\nSeat(3)\nSeat.chunk(2).map(r -> r.map(s -> s.n))",
            "class Seat(n):\n    this.n = n\nSeat(1)\nSeat(2)\nSeat(3)\n(0..<Seat.length)[::2].map(i -> Seat[i:i + 2]).map(r -> r.map(s -> s.n))",
        ),
        (
            "xs = [1, 2, 3]\nrows = xs.chunk(2)\nxs.push(4)\nrows",
            "xs = [1, 2, 3]\nrows = (0..<xs.length)[::2].map(i -> xs[i:i + 2])\nxs.push(4)\nrows",
        ),
        (
            "w = 2\nxs = [1, 2, 3, 4]\nrows = xs.chunk(w)\nw = 3\nrows",
            "w = 2\nxs = [1, 2, 3, 4]\nrows = (0..<xs.length)[::w].map(i -> xs[i:i + w])\nw = 3\nrows",
        ),
        (
            "a = {v: 1}\nrows = [a, {v: 2}].chunk(1)\nrows[0][0] == a",
            "a = {v: 1}\nxs = [a, {v: 2}]\nrows = (0..<xs.length)[::1].map(i -> xs[i:i + 1])\nrows[0][0] == a",
        ),
        (
            "[\"a\", \"b\", \"c\"].chunk(2)",
            "xs = [\"a\", \"b\", \"c\"]\n(0..<xs.length)[::2].map(i -> xs[i:i + 2])",
        ),
        (
            "class Shelf(items):\n    this.items = items\n$Shelf.rows = $Shelf.items.chunk(2)\nShelf([1, 2, 3]).rows",
            "class Shelf(items):\n    this.items = items\n$Shelf.rows = (0..<$Shelf.items.length)[::2].map(i -> $Shelf.items[i:i + 2])\nShelf([1, 2, 3]).rows",
        ),
        (
            "[1, 2, 3, 4].chunk(2).map(r -> r.sum())",
            "xs = [1, 2, 3, 4]\n(0..<xs.length)[::2].map(i -> xs[i:i + 2]).map(r -> r.sum())",
        ),
        (
            "class Seat(n):\n    this.n = n\nSeat(1)\nSeat(2)\nSeat(3)\nrows = Seat.chunk(2)\nSeat(4)\nrows.map(r -> r.length)",
            "class Seat(n):\n    this.n = n\nSeat(1)\nSeat(2)\nSeat(3)\nrows = (0..<Seat.length)[::2].map(i -> Seat[i:i + 2])\nSeat(4)\nrows.map(r -> r.length)",
        ),
        (
            "xs = [4, 8]\ntry: xs.chunk(1).map(r -> r[0].y.z) catch: error",
            "xs = [4, 8]\ntry: (0..<xs.length)[::1].map(i -> xs[i:i + 1]).map(r -> r[0].y.z) catch: error",
        ),
    ] {
        assert!(calls_chunk(written), "{written}");
        let result = outcome(written);
        assert!(result.is_ok(), "{written}");
        assert_eq!(result, outcome(longhand), "{written}");
    }
    for (source, expected) in [
        ("[1, 2].chunk(0)", Err(SIZE_ERROR)),
        ("[1, 2].chunk(-1)", Err(SIZE_ERROR)),
        ("[1, 2].chunk(1.5)", Err(SIZE_ERROR)),
        ("[1, 2].chunk(\"2\")", Err(SIZE_ERROR)),
        ("[1, 2].chunk()", Err(SIZE_ERROR)),
        ("[1, 2].chunk(null)", Err(SIZE_ERROR)),
        ("[1, 2, 3].chunk(2, 9)", Ok(json!([[1, 2], [3]]))),
        ("[1, 2].chunk(Math.sqrt(-1))", Err(SIZE_ERROR)),
        ("[1, 2].chunk(1 / 0)", Err(SIZE_ERROR)),
        ("xs = [1, 2]\nxs.chunk", Ok(json!(null))),
        (
            "class Tool:\n    def chunk(n) => n * 2\nTool()\nTool.chunk(1)",
            Ok(json!([[{"id": "obj:0"}]])),
        ),
        (
            "xs = [1, 2, 3]\nt = xs.chunk(2)\n(why t)[0].rule",
            Ok(json!("t = xs.chunk(2)")),
        ),
        ("[1, 2].chunk(true)", Err(SIZE_ERROR)),
        ("[1, 2, 3].chunk(2.0)", Ok(json!([[1, 2], [3]]))),
    ] {
        let result = outcome(source);
        match expected {
            Ok(value) => assert_eq!(result, Ok(value), "{source}"),
            Err(message) => assert_eq!(
                result,
                Err(format!("TypeError: {message} (line 1, column 1)")),
                "{source}"
            ),
        }
    }
    for (source, expected) in [
        ("o = {chunk: x -> x + 1}\no.chunk(1)", Ok(json!(2))),
        (
            "class A:\n    def chunk(n) => n * 3\nA().chunk(2)",
            Ok(json!(6)),
        ),
        ("x = null\nx.chunk(2)", Ok(json!(null))),
        ("x = 1\nx is chunk", Ok(json!("chunk"))),
        (
            "\"abcd\".chunk(2)",
            Err("TypeError: abcd.chunk is not a function (line 1, column 1)"),
        ),
        ("[1, 2].zip([3, 4])", Ok(json!([[1, 3], [2, 4]]))),
        ("[1, 2, 3].partition(x -> x > 1)", Ok(json!([[2, 3], [1]]))),
        (
            "[1, 2].chunks(2)",
            Err("TypeError: [1,2].chunks is not a function (line 1, column 1)"),
        ),
        ("xs = [1, 2, 3, 4]\nxs[0:2]", Ok(json!([1, 2]))),
        ("(0..<4)[::2]", Ok(json!([0, 2]))),
    ] {
        assert_eq!(
            outcome(source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        Self(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-list-chunks-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_run_chunk() {
    let file = SourceFile::new("file");
    let (program, spelled) = written_and_spelled(
        "cells = [1, 2, 0, 0, 3, 4]\nwidth = 3\nrows = {{cells|width}}\ncells.push(5)\nwidth = 2\nrows",
    );
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "1,2,0,0,3,4,5\n"),
            (&["--json"][..], "[[1.0,2.0],[0.0,0.0],[3.0,4.0],[5.0]]\n"),
        ] {
            let written = file.run(&program.replace('\n', newline), options);
            let longhand = file.run(&spelled.replace('\n', newline), options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, longhand.stdout, "{options:?}");
            assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
        }
    }
    let standing =
        "xs = [1, 2, 3]\nflag = 0\nif xs.chunk(2).length > 2: flag = 1\nxs.push(4, 5)\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(graph.contains("if(xs.chunk(2).length>2) [if]"), "{graph}");
    }
    let failed = file.run("[1].chunk(0)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        format!("TypeError: {SIZE_ERROR} (line 1, column 1)\n")
    );
    let (session, spelled_session) = written_and_spelled(
        "xs = [3, 1, 4, 1, 5]\nt = {{xs|2}}\nxs.push(9)\nt\n{{xs|3}}\nclass Seat(n): this.n = n\nSeat(40)\n{{Seat|1}}.length\n.exit\n",
    );
    let failing = "xs = [1]\n[1].chunk(0)\nxs.chunk(1)\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let longhand = repl(&spelled_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, longhand.stdout, "{options:?}");
            assert_eq!(output.stderr, longhand.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "\n[[3.0,1.0],[4.0,1.0],[5.0,9.0]]\n[[3.0,1.0,4.0],[1.0,5.0,9.0]]\n"
            } else {
                "\n3,1,4,1,5,9\n3,1,4,1,5,9\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
            let last = if options.contains(&"--json") {
                "\n1.0\n"
            } else {
                "\n1\n"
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
            let rows = if options.contains(&"--json") {
                "\n[[1.0]]\n"
            } else {
                "\n1\n"
            };
            assert!(answer.ends_with(rows), "{options:?} {answer}");
        }
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.184.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-184-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(calls_chunk(&record.code), "{}", record.id);
        calls += chunk_calls(&record.code);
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
    assert_eq!(calls, 14);
}

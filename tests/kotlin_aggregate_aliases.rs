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
    "Nucleoid totals and bounds a list with the Kotlin names sumOf maxOf and minOf",
    "Nucleoid keeps sumOf maxOf and minOf live over class populations and class level rules",
    "Nucleoid names the original query in sumOf maxOf and minOf errors and rolls back a failed statement",
];
const REFERENCE_TITLE: &str =
    "Nucleoid totals a cart and bounds bids with the Kotlin names sumOf maxOf and minOf";
const README_TITLE: &str =
    "Kotlin aggregate names keep the revenue and the largest and smallest orders live";
const EXAMPLES_TITLE: &str = "Kotlin aggregate names keep the stock of every shelf live";

const ALIASES: [(&str, &str); 3] = [("sumOf", "sum"), ("maxOf", "max"), ("minOf", "min")];

const SETUP: &str = "xs = [3, 1, 2]\nbox = {xs: [5, 4]}\ndef double(x) => x * 2\nitems = [{v: 3}, {v: 1}]\nclass Item(v): this.v = v\nItem(4)\nItem(2)\nkind = Item\nclass Empty\n";

const NUMBER_RECEIVERS: [&str; 11] = [
    "[3, 1, 2]",
    "xs",
    "box.xs",
    "xs.filter(x -> x > 1)",
    "xs.value",
    "(1..=4)",
    "[]",
    "[1, null, \"4\", true]",
    "[2, undefined]",
    "[0, -0]",
    "[\"a\", 1]",
];

const NUMBER_ARGUMENTS: [&str; 8] = [
    "",
    "x -> x * 2",
    "x => x * 2",
    "lambda x: x * 2",
    "function (x) { return x * 2 }",
    "double",
    "> 1",
    "x -> x * 2, 99",
];

const OBJECT_RECEIVERS: [&str; 7] = [
    "[{v: 3}, {v: 1}]",
    "items",
    "Item",
    "kind",
    "Empty",
    "Item.list()",
    "Item.filter(p -> p.v > 2)",
];

const OBJECT_ARGUMENTS: [&str; 4] = [".v", "p -> p.v", "lambda p: p.v * 3", "p -> p.v > 2"];

const CONTEXTS: [&str; 5] = [
    "CALL",
    "t = CALL\nt",
    "def f() => CALL\nf()",
    "r = [CALL, true ? CALL : 0]\nr",
    "t = CALL\nxs.push(7)\nbox.xs.push(8)\nitems.push({v: 9})\nItem(9)\nt",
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

fn alias_calls(source: &str) -> usize {
    let written = format!("{:?}", tree(source));
    ALIASES
        .iter()
        .map(|(alias, _)| {
            written
                .matches(&format!("property: {alias:?} }}, arguments: "))
                .count()
        })
        .sum()
}

fn declares_alias_member(source: &str) -> bool {
    let written = format!("{:?}", tree(source));
    ALIASES.iter().any(|(alias, _)| {
        written.contains(&format!("name: Some({alias:?})"))
            || written.contains(&format!("({alias:?}, "))
            || written.contains(&format!("property: {alias:?} }}, value: "))
    })
}

fn calls_alias(source: &str) -> bool {
    alias_calls(source) > 0 && !declares_alias_member(source)
}

fn respelled(source: &str) -> String {
    let mut spelled = source.to_string();
    for (alias, original) in ALIASES {
        spelled = spelled.replace(&format!(".{alias}("), &format!(".{original}("));
    }
    spelled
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

fn spelled_with(template: &str, name: &str) -> String {
    template.replace("ALIAS", name)
}

#[test]
fn only_the_new_cases_call_the_aliases_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut calls = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(calls_alias(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        calls += alias_calls(&case.source);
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
    for (alias, _) in ALIASES {
        let called = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .filter(|case| own_titles().any(|title| title == case.title))
            .filter(|case| case.source.contains(&format!(".{alias}(")))
            .count();
        assert_eq!(called, 6, "{alias}");
    }
    assert_eq!(written, 6);
    assert_eq!(calls, 19);
    assert_eq!(assertions, 10);
    assert_eq!(cases, 1813);
}

#[test]
fn the_audit_finds_every_alias_call_and_no_declared_member() {
    for source in [
        "xs.sumOf()",
        "Order.maxOf(o -> o.total)",
        "f(x).minOf(1)",
        "$C.xs.sumOf(x -> x)",
        "[1].maxOf()",
        "`${xs.sumOf()} items`",
        "f\"{xs.minOf()} left\"",
        "\"total ${xs.sumOf()}\"",
        "t = c ? xs.maxOf() : 0",
        "xs.map(x -> x.items.sumOf())",
        "xs.sumOf.length\nys.minOf(1)",
    ] {
        assert!(calls_alias(source), "{source}");
    }
    for source in [
        "xs.sum()",
        "xs.max(x -> x)",
        "xs.sumOf",
        "sumOf(xs)",
        "sumOf = xs.sum()",
        "\"xs.sumOf()\"",
        "# xs.sumOf()\nx = 1",
        "xs.SumOf()",
        "xs.maxOfOrNull()",
        "xs.averageOf()",
        "x is sumOf",
        "class B:\n    def sumOf(xs) => xs.length\nB().sumOf([1])",
        "o = {minOf: () => 1}\no.minOf()",
        "o = {}\no.maxOf = x -> x\no.maxOf(2)",
    ] {
        assert!(!calls_alias(source), "{source}");
    }
    assert_eq!(
        alias_calls("[xs.sumOf(), xs.maxOf(), xs.minOf(), xs.sum()]"),
        3
    );
}

#[test]
fn every_new_case_gives_what_its_original_spelling_gives() {
    let documents = documents();
    let mut rewrites = 0;
    for title in own_titles() {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is in its document"));
        let spelled = respelled(&case.source);
        assert_eq!(alias_calls(&spelled), 0, "{title}");
        rewrites += alias_calls(&case.source);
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
    assert_eq!(rewrites, 19);
}

#[test]
fn the_new_cases_stand_after_nuc_182_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid applies a destructured list parameter in a class level rule and rolls back a failed statement",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid adds fractions with destructured list parameters",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Destructured list parameters score a league table",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Destructured list parameters multiply complex numbers",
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
        .split_once("### Kotlin aggregate method aliases\n\n```\n")
        .expect("the language reference documents the Kotlin aggregate aliases");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[20,65,25]"));
    for line in [
        "items.sumOf(f)  Name.maxOf(f)  minOf   Kotlin spellings: exactly items.sum(f), Name.max(f), min (NUC 183)",
        "and the Kotlin aggregate aliases `sumOf`, `maxOf` and `minOf` of `sum`, `max` and `min` ([NUC 183](nuc-0183.md))",
        "[Kotlin aggregate method aliases](../nucleoid.spec.md#kotlin-aggregate-method-aliases)",
        "[NUC 183](nuc-0183.md) adds Kotlin's `sumOf`, `maxOf` and `minOf` as",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let extremes = reference
        .find("\n### List and population extremes\n")
        .unwrap();
    let aliases = reference
        .find("\n### Kotlin aggregate method aliases\n")
        .unwrap();
    let distinct = reference
        .find("\n### List and population distinct values\n")
        .unwrap();
    assert!(extremes < aliases && aliases < distinct);
    assert!(include_str!("../FEATURES.md").contains("[NUC 183](docs/nuc-0183.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 183](nuc-0183.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let extremes = specification
        .find("\n## List and population extremes\n")
        .unwrap();
    let distinct = specification
        .find("\n## List and population distinct values\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Kotlin aggregate method aliases\n")
        .expect("the specification states the Kotlin aggregate aliases");
    assert!(extremes < before.len() && before.len() < distinct);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("[NUC 183](docs/nuc-0183.md)"));
}

#[test]
fn each_alias_runs_as_its_original_over_the_grid() {
    let mut programs = 0;
    let mut results = 0;
    let receivers = NUMBER_RECEIVERS
        .iter()
        .flat_map(|receiver| {
            NUMBER_ARGUMENTS
                .iter()
                .map(move |argument| (receiver, argument))
        })
        .chain(OBJECT_RECEIVERS.iter().flat_map(|receiver| {
            OBJECT_ARGUMENTS
                .iter()
                .map(move |argument| (receiver, argument))
        }));
    for (receiver, argument) in receivers {
        for context in CONTEXTS {
            for (alias, original) in ALIASES {
                let call = |name: &str| format!("{receiver}.{name}({argument})");
                let written = format!("{SETUP}{}", context.replace("CALL", &call(alias)));
                let spelled = format!("{SETUP}{}", context.replace("CALL", &call(original)));
                assert!(calls_alias(&written), "{written}");
                assert_eq!(alias_calls(&spelled), 0, "{spelled}");
                let result = outcome(&written);
                assert_eq!(result, outcome(&spelled), "{written}");
                programs += 1;
                results += usize::from(result.is_ok());
            }
        }
    }
    assert_eq!(programs, 1740);
    assert_eq!(results, 1740);
}

#[test]
fn declarations_record_the_dependencies_of_their_originals() {
    for (alias, original) in ALIASES {
        for (receiver, argument) in [
            ("xs", ""),
            ("xs", "x -> x * factor"),
            ("box.xs", "double"),
            ("items", ".v"),
            ("Item", "p -> p.v"),
            ("kind", ".v"),
            ("Item.filter(p -> p.v > limit)", ".v"),
            ("xs.value", ""),
            ("Empty", "p -> p.v * factor"),
        ] {
            let mut written = Runtime::new();
            let mut spelled = Runtime::new();
            for (runtime, name) in [(&mut written, alias), (&mut spelled, original)] {
                runtime
                    .run(&format!(
                        "{SETUP}factor = 3\nlimit = 2\nt = {receiver}.{name}({argument})"
                    ))
                    .unwrap();
            }
            assert_eq!(
                dependencies(&written, "t"),
                dependencies(&spelled, "t"),
                "{receiver}.{alias}({argument})"
            );
            assert_eq!(outcome_in(&mut written, "t"), outcome_in(&mut spelled, "t"));
        }
    }
    let mut runtime = Runtime::new();
    runtime
        .run(&format!("{SETUP}factor = 3\nt = xs.sumOf(x -> x * factor)"))
        .unwrap();
    assert_eq!(dependencies(&runtime, "t"), "xs,factor");
}

fn behaves_alike(steps: &[&str]) -> usize {
    let mut compared = 0;
    for (alias, original) in ALIASES {
        let mut written = Runtime::new();
        let mut spelled = Runtime::new();
        for step in steps {
            let alias_step = spelled_with(step, alias);
            let original_step = spelled_with(step, original);
            assert_eq!(
                outcome_in(&mut written, &alias_step),
                outcome_in(&mut spelled, &original_step),
                "{alias_step}"
            );
            assert_eq!(
                respelled(&graph_shape(&written)),
                graph_shape(&spelled),
                "{alias_step}"
            );
            compared += 1;
        }
        assert!(written.take_assertions().is_empty(), "{steps:?}");
        assert!(spelled.take_assertions().is_empty(), "{steps:?}");
    }
    compared
}

#[test]
fn declarations_and_class_level_rules_stay_live_and_roll_back_as_their_originals() {
    let mut compared = 0;
    compared += behaves_alike(&[
        "xs = [3, 1, 2]",
        "t = xs.ALIAS(x -> x * 2)",
        "xs.push(5)",
        "t",
        "xs = []",
        "t",
        "xs.push(4)",
        "if t > 100: throw \"big\"",
        "try: xs.push(60) catch: error",
        "[t, xs]",
        "xs.pop()",
        "t",
    ]);
    compared += behaves_alike(&[
        "class Crate",
        "$Crate.load = $Crate.boxes.ALIAS(x -> x.kg)",
        "a = Crate(boxes=[{kg: 3}, {kg: 5}])",
        "b = Crate(boxes=[{kg: 1}])",
        "heavy = Crate.ALIAS(c -> c.load)",
        "a.boxes.push({kg: 9})",
        "b.boxes = [{kg: 2}, {kg: 7}]",
        "a.boxes[0].kg = 20",
        "[a.load, b.load, heavy]",
        "Crate(boxes=[])",
        "heavy",
        "if a.load > 50: throw \"heavy\"",
        "try: a.boxes.push({kg: 40}) catch: error",
        "[a.load, a.boxes.length, heavy]",
    ]);
    compared += behaves_alike(&[
        "class Bid(amount): this.amount = amount",
        "top = Bid.ALIAS(b -> b.amount)",
        "Bid(10)",
        "x = Bid(30)",
        "top",
        "x.amount = 5",
        "top",
        "kind = Bid",
        "low = kind.ALIAS(b -> b.amount * 2)",
        "Bid(1)",
        "[top, low]",
        "def total(b) => b.amount + extra",
        "extra = 1",
        "sum2 = Bid.ALIAS(total)",
        "extra = 100",
        "sum2",
    ]);
    assert_eq!(compared, 3 * (12 + 14 + 16));
}

#[test]
fn value_suppose_and_why_treat_the_aliases_as_their_originals() {
    let compared = behaves_alike(&[
        "xs = [4, 8]",
        "snap = xs.value.ALIAS()",
        "live = xs.ALIAS()",
        "xs.push(1)",
        "[snap, live]",
        "whatif = suppose xs.push(100): xs.ALIAS()",
        "[whatif, live, xs.length]",
        "suppose xs = []: assert: [xs.ALIAS(), xs.length], [live, 0]",
        "[live, xs.length]",
    ]);
    assert_eq!(compared, 27);
    for (alias, original) in ALIASES {
        for (statement, rule) in [
            ("t = xs.ALIAS()", "t = xs.ALIAS()"),
            ("t = Item.ALIAS(.v)", "t = Item.ALIAS(.v)"),
            ("t = xs.ALIAS(double)", "t = xs.ALIAS(double)"),
        ] {
            let mut written = Runtime::new();
            let mut spelled = Runtime::new();
            for (runtime, name) in [(&mut written, alias), (&mut spelled, original)] {
                runtime
                    .run(&format!("{SETUP}{}", spelled_with(statement, name)))
                    .unwrap();
            }
            assert_eq!(
                outcome_in(&mut written, "(why t)[0].rule"),
                Ok(json!(spelled_with(rule, alias)))
            );
            assert_eq!(
                outcome_in(&mut spelled, "(why t)[0].rule"),
                Ok(json!(spelled_with(rule, original)))
            );
            let affected = outcome_in(&mut written, "(affects xs)").unwrap();
            let affected_original = outcome_in(&mut spelled, "(affects xs)").unwrap();
            assert_eq!(
                respelled(&affected.to_string()),
                affected_original.to_string()
            );
            assert_eq!(
                outcome_in(&mut written, "t |> why |> nodes"),
                outcome_in(&mut spelled, "t |> why |> nodes")
            );
        }
    }
}

#[test]
fn errors_name_the_original_query() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Empty\nclass Item(v): this.v = v\nItem(1)\nxs = [1, 2]")
        .unwrap();
    for (alias, original) in ALIASES {
        for receiver in ["[]", "xs", "Empty", "Item", "xs.value"] {
            for argument in ["5", "null", "\"x\"", "[1]", "{a: 1}", "true", "5, x -> x"] {
                for (name, label) in [(alias, original), (original, original)] {
                    let error = runtime
                        .run(&format!("{receiver}.{name}({argument})"))
                        .unwrap_err();
                    assert_eq!(error.kind(), ErrorKind::Type);
                    assert_eq!(
                        error.message(),
                        format!("{label} expects a function"),
                        "{receiver}.{name}({argument})"
                    );
                    assert_eq!(error.position(), Some(Position::new(1, 1)));
                }
            }
        }
        let error = runtime.run(&format!("xs.{alias}(missing)")).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Reference);
        assert_eq!(error.message(), "missing is not defined");
        let error = runtime
            .run(&format!("Item.{alias}(0, Math.random())"))
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type);
        assert_eq!(error.message(), "Math.random is not supported");
        for (body, thrown) in [
            (
                "x -> x.toUpperCase()",
                "number.toUpperCase is not a function",
            ),
            ("x -> [x].sumOf(5)", "sum expects a function"),
        ] {
            let error = runtime.run(&format!("xs.{alias}({body})")).unwrap_err();
            assert_eq!(error.message(), thrown, "{alias} {body}");
        }
        let source = format!(
            "log = []\ndef abort(x):\n    log.push(x)\n    throw \"ALIAS_ABORT\"\ntry:\n    xs.{alias}(abort)\ncatch error:\n    assert(error, \"ALIAS_ABORT\")\nassert(log, [])\nlog"
        );
        let before = runtime.assertions_run();
        assert_eq!(outcome_in(&mut runtime, &source), Ok(json!([])));
        assert_eq!(runtime.assertions_run() - before, 2);
        assert!(runtime.take_assertions().is_empty());
    }
}

#[test]
fn only_calls_change() {
    let mut runtime = Runtime::new();
    runtime
        .run(
            "xs = [1, 2]\no = {sumOf: x -> x + 1, minOf: 4}\nclass A:\n    def maxOf(x) => x * 3\n    def max(x) => x * 5\nA()\nA()\nclass B\nb = B()\nf = x -> x\nn = null\nd = Date(0)\nmarks = []\nobj = {a: 1}",
        )
        .unwrap();
    for (source, expected) in [
        ("xs.sumOf", Ok(json!(null))),
        ("typeof xs.maxOf", Ok(json!("undefined"))),
        ("g = xs.minOf\ng", Ok(json!(null))),
        (
            "xs[\"sumOf\"]()",
            Err("TypeError: xs[\"sumOf\"] is not a function (line 1, column 1)"),
        ),
        ("o.sumOf(1)", Ok(json!(2))),
        ("o.minOf", Ok(json!(4))),
        ("A.maxOf(a -> 7)", Ok(json!(7))),
        ("A.max(a -> 7)", Ok(json!(7))),
        ("A.sumOf(a -> 7)", Ok(json!(14))),
        ("A().maxOf(2)", Ok(json!(6))),
        ("A().max(2)", Ok(json!(10))),
        ("A.minOf(a -> a.maxOf(1))", Ok(json!(3))),
        ("b.sumOf()", Ok(json!(null))),
        ("typeof b.sumOf()", Ok(json!("undefined"))),
        ("typeof b.minOf(x -> x)", Ok(json!("undefined"))),
        ("typeof obj.maxOf()", Ok(json!("undefined"))),
        ("typeof o.maxOf(x -> x)", Ok(json!("undefined"))),
        ("n.maxOf(marks.push(1))", Ok(json!(null))),
        ("typeof n.sumOf()", Ok(json!("undefined"))),
        ("marks.length", Ok(json!(0))),
        ("x = 1\nx is sumOf", Ok(json!("sumOf"))),
        (
            "\"abc\".sumOf()",
            Err("TypeError: abc.sumOf is not a function (line 1, column 1)"),
        ),
        (
            "(1).maxOf(x -> x)",
            Err("TypeError: number.maxOf is not a function (line 1, column 1)"),
        ),
        (
            "true.minOf()",
            Err("TypeError: boolean.minOf is not a function (line 1, column 1)"),
        ),
        (
            "f.sumOf()",
            Err("TypeError: function.sumOf is not a function (line 1, column 1)"),
        ),
        (
            "d.maxOf()",
            Err("TypeError: Date.maxOf is not a function (line 1, column 1)"),
        ),
        (
            "Math.maxOf(1, 2)",
            Err("TypeError: Math.maxOf is not a function (line 1, column 1)"),
        ),
        ("Math.max(1, 2)", Ok(json!(2))),
        (
            "sumOf([1, 2])",
            Err("ReferenceError: sumOf is not defined (line 1, column 1)"),
        ),
        (
            "xs.sumOf { it * 2 }",
            Err("ReferenceError: it is not defined (line 1, column 10)"),
        ),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    for name in [
        "maxOfOrNull",
        "minOfOrNull",
        "averageOf",
        "productOf",
        "SumOf",
        "MAXOF",
        "minof",
        "sum_of",
        "sumOf2",
        "sumBy",
    ] {
        for (receiver, label) in [("xs", "xs"), ("A", "A"), ("[3]", "[3]")] {
            let error = runtime
                .run(&format!("{receiver}.{name}(x -> x)"))
                .unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type);
            assert_eq!(error.message(), format!("{label}.{name} is not a function"));
        }
    }
    assert_eq!(
        tokenize("sumOf maxOf minOf")
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect::<Vec<_>>(),
        vec![
            Token::Identifier("sumOf".to_string()),
            Token::Identifier("maxOf".to_string()),
            Token::Identifier("minOf".to_string()),
            Token::Eof,
        ]
    );
}

#[test]
fn calls_render_as_written_and_read_back_as_the_same_tree() {
    for (alias, original) in ALIASES {
        let mut read_back: Vec<&str> = Vec::new();
        for template in [
            "t = xs.ALIAS()",
            "t = xs.ALIAS(double)",
            "t = Item.ALIAS(.v)",
            "t = xs.ALIAS(> 1)",
            "if xs.ALIAS() > 3: flag = 1",
            "$C.r = $C.xs.ALIAS(double)",
            "t = xs.ALIAS(x -> x * 2)",
            "f(xs.ALIAS(), [ys.ALIAS(x -> x)])",
        ] {
            let written = tree(&spelled_with(template, alias));
            let spelled = tree(&spelled_with(template, original));
            let rendered = generate_all(&written);
            assert_eq!(respelled(&rendered), generate_all(&spelled), "{template}");
            assert!(rendered.contains(&format!(".{alias}(")), "{rendered}");
            assert!(
                format!("{written:?}").contains(&format!("property: {alias:?} }}, arguments: ")),
                "{template}"
            );
            let original_reads_back = parse(&generate_all(&spelled)).ok() == Some(spelled);
            if original_reads_back {
                assert_eq!(tree(&rendered), written, "{rendered}");
                read_back.push(template);
            }
        }
        let statements = tree(&format!("xs.{alias}(double)"));
        let [Stmt::Expression(Expr::Call { callee, arguments })] = statements.as_slice() else {
            panic!("{alias} parses as one call");
        };
        let Expr::Member { object, property } = callee.as_ref() else {
            panic!("{alias} is a member call");
        };
        assert_eq!(**object, Expr::Identifier("xs".to_string()));
        assert_eq!(property, alias);
        assert_eq!(
            arguments.as_slice(),
            [Expr::Identifier("double".to_string())]
        );
        assert_eq!(
            read_back,
            [
                "t = xs.ALIAS()",
                "t = xs.ALIAS(double)",
                "t = Item.ALIAS(.v)",
                "$C.r = $C.xs.ALIAS(double)",
            ],
            "{alias}"
        );
    }
}

#[test]
fn the_caller_programs_read_as_designed() {
    for (written, longhand) in [
        ("[1, 2, 3].sumOf(x -> x * 2)", "[1, 2, 3].sum(x -> x * 2)"),
        ("[3, 1, 2].maxOf(x -> -x)", "[3, 1, 2].max(x -> -x)"),
        ("[3, 1, 2].minOf(x -> x * 10)", "[3, 1, 2].min(x -> x * 10)"),
        (
            "orders = [{total: 3}, {total: 4}]\norders.sumOf(.total)",
            "orders = [{total: 3}, {total: 4}]\norders.sum(.total)",
        ),
        (
            "class Order(total):\n    this.total = total\nOrder(3)\nOrder(4)\n[Order.sumOf(.total), Order.maxOf(.total), Order.minOf(.total)]",
            "class Order(total):\n    this.total = total\nOrder(3)\nOrder(4)\n[Order.sum(.total), Order.max(.total), Order.min(.total)]",
        ),
        (
            "xs = [1, 2]\nt = xs.sumOf(x -> x * 10)\nxs.push(3)\nt",
            "xs = [1, 2]\nt = xs.sum(x -> x * 10)\nxs.push(3)\nt",
        ),
        (
            "[[].sumOf(x -> x), [].maxOf(x -> x), [].minOf(x -> x)]",
            "[[].sum(x -> x), [].max(x -> x), [].min(x -> x)]",
        ),
        ("[1, 2].sumOf()", "[1, 2].sum()"),
        ("[1].sumOf(5)", "[1].sum(5)"),
        (
            "class C(xs):\n    this.xs = xs\n$C.top = $C.xs.maxOf(x -> x)\nc = C([1, 5])\nc.xs.push(9)\nc.top",
            "class C(xs):\n    this.xs = xs\n$C.top = $C.xs.max(x -> x)\nc = C([1, 5])\nc.xs.push(9)\nc.top",
        ),
        (
            "[\"a\", \"bb\"].sumOf(s -> s.length)",
            "[\"a\", \"bb\"].sum(s -> s.length)",
        ),
        ("[1, undefined].maxOf()", "[1, undefined].max()"),
        ("[2, 9, 4].minOf()", "[2, 9, 4].min()"),
        ("[1].maxOf(5)", "[1].max(5)"),
        ("[1].minOf(5)", "[1].min(5)"),
        (
            "class Order(total):\n    this.total = total\nOrder(3)\nOrder(4)\ntop = Order.maxOf(.total)\nOrder(10)\ntop",
            "class Order(total):\n    this.total = total\nOrder(3)\nOrder(4)\ntop = Order.max(.total)\nOrder(10)\ntop",
        ),
        (
            "xs = [4, 8]\ntry: xs.sumOf(x -> x.y.z) catch: error",
            "xs = [4, 8]\ntry: xs.sum(x -> x.y.z) catch: error",
        ),
        ("[1, 2].sumOf(x -> x, 2)", "[1, 2].sum(x -> x, 2)"),
    ] {
        assert!(calls_alias(written), "{written}");
        assert_eq!(outcome(written), outcome(longhand), "{written}");
    }
    for (source, expected) in [
        ("o = {sumOf: x -> x + 1}\no.sumOf(1)", Ok(json!(2))),
        (
            "class A:\n    def maxOf(x) => x * 3\nA().maxOf(2)",
            Ok(json!(6)),
        ),
        ("x = null\nx.sumOf()", Ok(json!(null))),
        ("x = 1\nx is sumOf", Ok(json!("sumOf"))),
        ("[1, 2].sum(x -> x * 2)", Ok(json!(6))),
        ("[1, 2].collect(x -> x * 2)", Ok(json!([2, 4]))),
        (
            "\"abc\".sum()",
            Err("TypeError: abc.sum is not a function (line 1, column 1)"),
        ),
        ("Math.max(1, 2)", Ok(json!(2))),
        ("[3, 1].max()", Ok(json!(3))),
        ("o = {minOf: 4}\no.minOf", Ok(json!(4))),
        (
            "class B:\n    def sumOf(xs) => xs.length\nB().sumOf([1, 2, 3])",
            Ok(json!(3)),
        ),
        (
            "[1].sumOf2(x -> x)",
            Err("TypeError: [1].sumOf2 is not a function (line 1, column 1)"),
        ),
        ("[1, 2].sumOf", Ok(json!(null))),
        ("xs = [1]\ntypeof xs.maxOf", Ok(json!("undefined"))),
        (
            "\"ab\".sumOf(c -> 1)",
            Err("TypeError: ab.sumOf is not a function (line 1, column 1)"),
        ),
        (
            "[1].maxOfOrNull(x -> x)",
            Err("TypeError: [1].maxOfOrNull is not a function (line 1, column 1)"),
        ),
        (
            "[1].averageOf(x -> x)",
            Err("TypeError: [1].averageOf is not a function (line 1, column 1)"),
        ),
        (
            "xs = [1, 2]\nt = xs.sumOf()\n(why t)[0].rule",
            Ok(json!("t = xs.sumOf()")),
        ),
        (
            "[1].SumOf(x -> x)",
            Err("TypeError: [1].SumOf is not a function (line 1, column 1)"),
        ),
        (
            "class Order(total):\n    this.total = total\nOrder(3)\nOrder(4)\nOrder.minOf",
            Ok(json!(null)),
        ),
        (
            "xs = [1, 2]\nt = xs.maxOf(x -> x)\nxs.push(7)\nt |> why |> nodes",
            Ok(json!(["t", "xs"])),
        ),
        ("xs = [1, 2]\nf = xs.sumOf\nf", Ok(json!(null))),
        (
            "[1, 2].sumOf { it * 2 }",
            Err("ReferenceError: it is not defined (line 1, column 14)"),
        ),
        (
            "sumOf([1, 2])",
            Err("ReferenceError: sumOf is not defined (line 1, column 1)"),
        ),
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
            "nucleoid-kotlin-aggregate-aliases-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_call_the_aliases() {
    let file = SourceFile::new("file");
    let program = "orders = [{total: 30}, {total: 45}]\nrevenue = orders.sumOf(o -> o.total)\nlargest = orders.maxOf(o -> o.total)\nsmallest = orders.minOf(o -> o.total)\norders.push({total: 20})\n[revenue, largest, smallest]";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "95,45,20\n"),
            (&["--json"][..], "[95.0,45.0,20.0]\n"),
        ] {
            let written = file.run(&program.replace('\n', newline), options);
            let spelled = file.run(&respelled(program).replace('\n', newline), options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, spelled.stdout, "{options:?}");
            assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
        }
    }
    let standing = "xs = [1, 2]\nflag = 0\nif xs.sumOf() > 3: flag = 1\nxs.push(5)\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        let spelled = file.run(&respelled(standing), options);
        assert!(written.status.success(), "{options:?} {written:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(graph.contains("if(xs.sumOf()>3) [if]"), "{graph}");
        assert_eq!(
            respelled(&graph),
            String::from_utf8(spelled.stdout).unwrap()
        );
    }
    let failed = file.run("[1].maxOf(5)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: max expects a function (line 1, column 1)\n"
    );
    let session = "xs = [3, 1, 2]\nt = xs.sumOf(x -> x * 2)\nxs.push(4)\nt\nxs.maxOf()\n[1].minOf(5)\nclass Bid(amount): this.amount = amount\nBid(40)\nBid.minOf(b -> b.amount)\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let spelled = repl(&respelled(session).replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, spelled.stdout, "{options:?}");
            assert_eq!(output.stderr, spelled.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "\n[3.0,1.0,2.0]\n12.0\n4.0\n20.0\n4.0\nnull\n"
            } else {
                "\n3,1,2\n12\n4\n20\n4\nnull\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
            let last = if options.contains(&"--json") {
                "\n40.0\n"
            } else {
                "\n40\n"
            };
            assert!(stdout.ends_with(last), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "TypeError: min expects a function (line 1, column 1)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.183.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-183-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(calls_alias(&record.code), "{}", record.id);
        calls += alias_calls(&record.code);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        let written = run_checked(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        );
        let spelled = run_checked(
            &common::Case {
                title: record.id.clone(),
                source: respelled(&record.code),
                expected: record.returns.as_deref().map(respelled),
            },
            count,
        );
        assert_eq!(
            respelled(&written.to_string()),
            spelled.to_string(),
            "{}",
            record.id
        );
    }
    assert_eq!(calls, 17);
}

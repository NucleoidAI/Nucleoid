mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::builtins;
use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid tests string boundaries with the Swift names hasPrefix and hasSuffix",
    "Nucleoid tests lists and class populations with the Swift name allSatisfy",
    "Nucleoid rolls back a failed update through hasPrefix and hasSuffix rules and names every in allSatisfy errors",
];
const REFERENCE_TITLE: &str = "Nucleoid checks an image name and readings with the Swift names hasPrefix hasSuffix and allSatisfy";
const README_TITLE: &str = "Swift method names keep a release gate live";
const EXAMPLES_TITLE: &str =
    "Swift method names keep every order's express and shipping state live";

const ALIASES: [(&str, &str); 3] = [
    ("hasPrefix", "startsWith"),
    ("hasSuffix", "endsWith"),
    ("allSatisfy", "every"),
];
const BOUNDARIES: [(&str, &str); 2] = [("hasPrefix", "startsWith"), ("hasSuffix", "endsWith")];
const PREDICATE: [(&str, &str); 1] = [("allSatisfy", "every")];

const STRING_SETUP: &str = "text = \"swift\"\nbox = {text: \"swift\"}\nwords = [\"a\", \"swift\"]\ndef name() => \"swift\"\nprefix = \"sw\"\nother = 9\n";

const STRING_RECEIVERS: [&str; 10] = [
    "\"swift\"",
    "text",
    "box.text",
    "words[1]",
    "name()",
    "text.value",
    "\"\"",
    "\"café.csv\"",
    "\"12 notes\"",
    "\"null.csv\"",
];

const STRING_ARGUMENTS: [&str; 12] = [
    "",
    "\"sw\"",
    "\"ft\"",
    "\"\"",
    "1",
    "12",
    "null",
    "true",
    "[\"s\", \"w\"]",
    "\"sw\", 9",
    "prefix",
    "\"SW\"",
];

const STRING_CONTEXTS: [&str; 5] = [
    "CALL",
    "t = CALL\nt",
    "def f() => CALL\nf()",
    "r = [CALL, true ? CALL : 0]\nr",
    "t = CALL\ntext = \"ftsw\"\nbox.text = \"ft\"\nwords = [\"b\", \"ftsw\"]\nprefix = \"f\"\nt",
];

const LIST_SETUP: &str = "xs = [3, 1, 2]\nbox = {xs: [5, 4]}\ndef positive(x) => x > 0\nitems = [{v: 3}, {v: 1}]\nclass Item(v): this.v = v\nItem(4)\nItem(2)\nkind = Item\nclass Empty\nlimit = 1\n";

const NUMBER_RECEIVERS: [&str; 9] = [
    "[3, 1, 2]",
    "xs",
    "box.xs",
    "xs.filter(x -> x > 1)",
    "xs.value",
    "(1..=4)",
    "[]",
    "[0, null, \"4\", true]",
    "[2, undefined]",
];

const NUMBER_ARGUMENTS: [&str; 7] = [
    "x -> x > 1",
    "x => x > 0",
    "lambda x: x > 2",
    "function (x) { return x > 0 }",
    "positive",
    "> 1",
    "x -> x > 0, 99",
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

const OBJECT_ARGUMENTS: [&str; 4] = [".v", "p -> p.v > 2", "lambda p: p.v > limit", "p -> p.w"];

const LIST_CONTEXTS: [&str; 5] = [
    "CALL",
    "t = CALL\nt",
    "def f() => CALL\nf()",
    "r = [CALL, true ? CALL : 0]\nr",
    "t = CALL\nxs.push(0)\nbox.xs.push(-9)\nitems.push({v: 0})\nItem(0)\nlimit = 3\nt",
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

fn spelled_with(template: &str, name: &str) -> String {
    template.replace("ALIAS", name)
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
        Err(error) => Err(renumbered(&error.to_string())),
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

fn same_outcome(setup: &str, context: &str, call: &str, original: &str) -> bool {
    let written = format!("{setup}{}", context.replace("CALL", call));
    let spelled = format!("{setup}{}", context.replace("CALL", original));
    assert!(calls_alias(&written), "{written}");
    assert_eq!(alias_calls(&spelled), 0, "{spelled}");
    let result = outcome(&written);
    assert_eq!(result, outcome(&spelled), "{written}");
    result.is_ok()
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
    for ((alias, _), expected) in ALIASES.into_iter().zip([5, 4, 5]) {
        let called = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .filter(|case| own_titles().any(|title| title == case.title))
            .filter(|case| case.source.contains(&format!(".{alias}(")))
            .count();
        assert_eq!(called, expected, "{alias}");
    }
    assert_eq!(written, 6);
    assert_eq!(calls, 17);
    assert_eq!(assertions, 11);
    assert_eq!(cases, 1617);
}

#[test]
fn the_audit_finds_every_alias_call_and_no_declared_member() {
    for source in [
        "text.hasPrefix(\"a\")",
        "\"swift\".hasSuffix(\"ft\")",
        "Task.allSatisfy(t -> t.done)",
        "f(x).hasPrefix(1)",
        "$C.name.hasSuffix(\".csv\")",
        "[1].allSatisfy(x -> x)",
        "`${text.hasPrefix(\"s\")} starts`",
        "f\"{xs.allSatisfy(x -> x)} all\"",
        "\"start ${text.hasSuffix(suffix)}\"",
        "t = c ? text.hasPrefix(\"a\") : false",
        "xs.map(x -> x.name.hasSuffix(\"s\"))",
        "xs.allSatisfy.length\nys.allSatisfy(1)",
    ] {
        assert!(calls_alias(source), "{source}");
    }
    for source in [
        "text.startsWith(\"a\")",
        "xs.every(x -> x)",
        "text.hasPrefix",
        "hasPrefix(text)",
        "allSatisfy = xs.every(x -> x)",
        "\"text.hasPrefix(1)\"",
        "# xs.allSatisfy(x -> x)\nx = 1",
        "text.HasPrefix(\"a\")",
        "text.hasprefix(\"a\")",
        "xs.allsatisfy(x -> x)",
        "x is allSatisfy",
        "class B:\n    def hasSuffix(s) => s\nB().hasSuffix(\"a\")",
        "o = {allSatisfy: () => 1}\no.allSatisfy()",
        "o = {}\no.hasPrefix = x -> x\no.hasPrefix(2)",
    ] {
        assert!(!calls_alias(source), "{source}");
    }
    assert_eq!(
        alias_calls("[t.hasPrefix(1), t.hasSuffix(2), xs.allSatisfy(f), xs.every(f)]"),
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
            assertions
                .iter()
                .map(|assertion| respelled(assertion))
                .collect::<Vec<_>>(),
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
    assert_eq!(rewrites, 17);
}

fn only_assertion(source: &str, kept: usize) -> String {
    let mut seen = 0;
    let lines: Vec<String> = source
        .lines()
        .map(|line| match line.split_once("assert: ") {
            Some((head, rest)) => {
                seen += 1;
                if seen - 1 == kept {
                    line.to_string()
                } else {
                    format!("{head}ignore({rest})")
                }
            }
            None => line.to_string(),
        })
        .collect();
    format!("def ignore(actual, expected) => null\n{}", lines.join("\n"))
}

#[test]
fn every_assertion_of_the_new_cases_tells_an_alias_from_a_wrong_original() {
    let documents = documents();
    let wrong_originals = [
        ("hasPrefix", "endsWith"),
        ("hasSuffix", "startsWith"),
        ("allSatisfy", "some"),
    ];
    let both: &[&str] = &["hasPrefix", "hasSuffix"];
    let all: &[&str] = &["hasPrefix", "hasSuffix", "allSatisfy"];
    let expected: [(&str, &[&[&str]]); 6] = [
        (SPEC_TITLES[0], &[both, both, both]),
        (SPEC_TITLES[1], &[&["allSatisfy"], &["allSatisfy"]]),
        (SPEC_TITLES[2], &[both, both, &["hasPrefix", "allSatisfy"]]),
        (REFERENCE_TITLE, &[all]),
        (README_TITLE, &[all]),
        (EXAMPLES_TITLE, &[&["hasPrefix", "allSatisfy"]]),
    ];
    let mut checked = 0;
    for (title, separations) in expected {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is in its document"));
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert_eq!(separations.len(), count, "{title}");
        for (index, aliases) in separations.iter().enumerate() {
            assert!(!aliases.is_empty(), "{title} assertion {index}");
            let kept = only_assertion(&case.source, index);
            let mut runtime = Runtime::new();
            runtime
                .run(&kept)
                .unwrap_or_else(|error| panic!("{kept}\n{error}"));
            assert_eq!(runtime.assertions_run(), 1, "{kept}");
            assert!(runtime.take_assertions().is_empty(), "{kept}");
            let mut separating = Vec::new();
            for (alias, wrong) in wrong_originals {
                if !case.source.contains(&format!(".{alias}(")) {
                    continue;
                }
                let mutated = kept.replace(&format!(".{alias}("), &format!(".{wrong}("));
                let mut runtime = Runtime::new();
                let _: Result<Value, _> = runtime.run(&mutated);
                let failed = !runtime.take_assertions().is_empty();
                if failed || runtime.assertions_run() == 0 {
                    separating.push(alias);
                }
            }
            assert_eq!(separating, *aliases, "{title} assertion {index}");
            checked += 1;
        }
    }
    assert_eq!(checked, 11);
}

#[test]
fn the_new_cases_stand_after_nuc_184_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid applies chunk in a class level rule and rolls back a size that is not a positive whole number",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid totals readings in batches with chunk",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Chunks keep a cinema's seats in rows of three",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Chunks mirror every row of a flattened grid",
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
        .split_once("### Swift boundary and predicate method aliases\n\n```\n")
        .expect("the language reference documents the Swift aliases");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[[true,false],true]"));
    for line in [
        "text.hasPrefix(p)  text.hasSuffix(s)   Swift names: the same string boundary queries (NUC 186)",
        "items.allSatisfy(f)  Name.allSatisfy(f) Swift spelling: exactly items.every(f), Name.every(f); true when empty (NUC 186)",
        "Swift's `hasPrefix(prefix)` and `hasSuffix(suffix)` ([NUC 186](nuc-0186.md))",
        "the Swift alias `allSatisfy(predicate)` of `every(predicate)` ([NUC 186](nuc-0186.md))",
        "[root contract](../nucleoid.spec.md#swift-boundary-and-predicate-method-aliases)",
        "[NUC 186](nuc-0186.md) adds Swift's `hasPrefix(prefix)` and",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let rust = reference
        .find("\n### Rust string boundary method aliases\n")
        .unwrap();
    let swift = reference
        .find("\n### Swift boundary and predicate method aliases\n")
        .unwrap();
    let padding = reference.find("\n### Reactive string padding\n").unwrap();
    assert!(rust < swift && swift < padding);
    assert!(include_str!("../FEATURES.md").contains("[NUC 186](docs/nuc-0186.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 186](nuc-0186.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let rust = specification
        .find("\n## Rust string boundary method aliases\n")
        .unwrap();
    let padding = specification
        .find("\n## Reactive string padding\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Swift boundary and predicate method aliases\n")
        .expect("the specification states the Swift aliases");
    assert!(rust < before.len() && before.len() < padding);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("[NUC 186](docs/nuc-0186.md)"));
}

#[test]
fn each_alias_runs_as_its_original_over_the_grid() {
    let mut programs = 0;
    let mut results = 0;
    for receiver in STRING_RECEIVERS {
        for argument in STRING_ARGUMENTS {
            for context in STRING_CONTEXTS {
                for (alias, original) in BOUNDARIES {
                    let call = format!("{receiver}.{alias}({argument})");
                    let spelled = format!("{receiver}.{original}({argument})");
                    results += usize::from(same_outcome(STRING_SETUP, context, &call, &spelled));
                    programs += 1;
                }
            }
        }
    }
    let lists = NUMBER_RECEIVERS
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
    for (receiver, argument) in lists {
        for context in LIST_CONTEXTS {
            for (alias, original) in PREDICATE {
                let call = format!("{receiver}.{alias}({argument})");
                let spelled = format!("{receiver}.{original}({argument})");
                results += usize::from(same_outcome(LIST_SETUP, context, &call, &spelled));
                programs += 1;
            }
        }
    }
    assert_eq!(programs, 1655);
    assert_eq!(results, 1655);
}

fn run_both_spellings(template: &str, (alias, original): (&str, &str)) -> (Runtime, Runtime) {
    let run = |name: &str| {
        let mut runtime = Runtime::new();
        runtime.run(&spelled_with(template, name)).unwrap();
        runtime
    };
    (run(alias), run(original))
}

fn same_dependencies(
    setup: &str,
    (receiver, argument): (&str, &str),
    (alias, original): (&str, &str),
) {
    let (mut written, mut spelled) = run_both_spellings(
        &format!("{setup}t = {receiver}.ALIAS({argument})"),
        (alias, original),
    );
    assert_eq!(
        dependencies(&written, "t"),
        dependencies(&spelled, "t"),
        "{receiver}.{alias}({argument})"
    );
    assert_eq!(outcome_in(&mut written, "t"), outcome_in(&mut spelled, "t"));
}

#[test]
fn declarations_record_the_dependencies_of_their_originals() {
    for pair in BOUNDARIES {
        for declaration in [
            ("text", "prefix"),
            ("box.text", "\"s\""),
            ("words[1]", "prefix"),
            ("name()", "prefix"),
            ("text.value", "prefix"),
            ("text", "prefix, other"),
            ("\"swift\"", ""),
        ] {
            same_dependencies(STRING_SETUP, declaration, pair);
        }
    }
    for pair in PREDICATE {
        for declaration in [
            ("xs", "x -> x > limit"),
            ("box.xs", "positive"),
            ("items", ".v"),
            ("Item", "p -> p.v > limit"),
            ("kind", ".v"),
            ("Item.filter(p -> p.v > limit)", ".v"),
            ("xs.value", "positive"),
            ("Empty", "p -> p.v > limit"),
            ("[]", "x -> x > limit"),
        ] {
            same_dependencies(LIST_SETUP, declaration, pair);
        }
    }
    let mut runtime = Runtime::new();
    runtime
        .run(&format!(
            "{STRING_SETUP}{LIST_SETUP}s = text.hasPrefix(prefix)\nu = text.hasSuffix(prefix, other)\nt = xs.allSatisfy(x -> x > limit)"
        ))
        .unwrap();
    assert_eq!(dependencies(&runtime, "s"), "text,prefix");
    assert_eq!(dependencies(&runtime, "u"), "text,prefix,other");
    assert_eq!(dependencies(&runtime, "t"), "xs,limit");
}

fn behaves_alike(steps: &[&str], aliases: &[(&str, &str)]) -> usize {
    let mut compared = 0;
    for (alias, original) in aliases {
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
    compared += behaves_alike(
        &[
            "text = \"swift\"",
            "affix = \"sw\"",
            "t = text.ALIAS(affix)",
            "t",
            "text = \"ftsw\"",
            "t",
            "affix = \"ft\"",
            "t",
            "if t && text.length > 4: throw \"long\"",
            "try: text = \"ftswft\" catch: error",
            "[t, text]",
            "text = \"ft\"",
            "t",
        ],
        &BOUNDARIES,
    );
    compared += behaves_alike(
        &[
            "class Doc",
            "$Doc.flag = $Doc.name.ALIAS($Doc.mark)",
            "a = Doc(name=\"~a\", mark=\"~\")",
            "b = Doc(name=\"b~\", mark=\"~\")",
            "[a.flag, b.flag]",
            "a.name = \"a~\"",
            "b.mark = \"b\"",
            "[a.flag, b.flag]",
            "if b.flag && b.name == \"boom\": throw \"boom\"",
            "try: b.name = \"boom\" catch: error",
            "[b.flag, b.name]",
            "Doc(name=\"xyz\", mark=\"z\")",
            "Doc.map(d -> d.flag)",
        ],
        &BOUNDARIES,
    );
    compared += behaves_alike(
        &[
            "xs = [3, 1, 2]",
            "t = xs.ALIAS(x -> x > 0)",
            "xs.push(-5)",
            "t",
            "xs = []",
            "t",
            "xs.push(4)",
            "if !t: throw \"bad\"",
            "try: xs.push(-1) catch: error",
            "[t, xs]",
            "xs.pop()",
            "t",
        ],
        &PREDICATE,
    );
    compared += behaves_alike(
        &[
            "class Crate",
            "$Crate.light = $Crate.boxes.ALIAS(x -> x.kg < 5)",
            "a = Crate(boxes=[{kg: 3}, {kg: 4}])",
            "b = Crate(boxes=[{kg: 9}])",
            "fleet = Crate.ALIAS(c -> c.light)",
            "a.boxes.push({kg: 7})",
            "b.boxes = [{kg: 1}]",
            "[a.light, b.light, fleet]",
            "a.boxes.pop()",
            "Crate(boxes=[])",
            "fleet",
            "if !a.light: throw \"heavy\"",
            "try: a.boxes.push({kg: 40}) catch: error",
            "[a.light, a.boxes.length, fleet]",
        ],
        &PREDICATE,
    );
    compared += behaves_alike(
        &[
            "class Bid(amount): this.amount = amount",
            "open = Bid.ALIAS(b -> b.amount > 5)",
            "Bid(10)",
            "x = Bid(30)",
            "open",
            "x.amount = 5",
            "open",
            "kind = Bid",
            "high = kind.ALIAS(b -> b.amount > 2)",
            "Bid(1)",
            "[open, high]",
            "def large(b) => b.amount > floor",
            "floor = 0",
            "wide = Bid.ALIAS(large)",
            "floor = 100",
            "wide",
        ],
        &PREDICATE,
    );
    assert_eq!(compared, 2 * (13 + 13) + 12 + 14 + 16);
}

#[test]
fn value_suppose_and_why_treat_the_aliases_as_their_originals() {
    let mut compared = behaves_alike(
        &[
            "text = \"swift\"",
            "snap = text.value.ALIAS(\"sw\")",
            "live = text.ALIAS(\"sw\")",
            "text = \"ftsw\"",
            "[snap, live]",
            "whatif = suppose text = \"swim\": text.ALIAS(\"sw\")",
            "[whatif, live, text]",
            "suppose text = \"\": assert: text.ALIAS(\"\"), true",
            "[live, text]",
        ],
        &BOUNDARIES,
    );
    compared += behaves_alike(
        &[
            "xs = [4, 8]",
            "snap = xs.value.ALIAS(x -> x > 5)",
            "live = xs.ALIAS(x -> x > 3)",
            "xs.push(1)",
            "[snap, live]",
            "whatif = suppose xs.push(100): xs.ALIAS(x -> x > 3)",
            "[whatif, live, xs.length]",
            "suppose xs = []: assert: [xs.ALIAS(x -> false), xs.length], [true, 0]",
            "[live, xs.length]",
        ],
        &PREDICATE,
    );
    assert_eq!(compared, 27);
    for (alias, original, statement) in [
        ("hasPrefix", "startsWith", "t = text.ALIAS(\"sw\")"),
        ("hasSuffix", "endsWith", "t = text.ALIAS(prefix)"),
        ("allSatisfy", "every", "t = xs.ALIAS(positive)"),
        ("allSatisfy", "every", "t = Item.ALIAS(.v)"),
    ] {
        let (mut written, mut spelled) = run_both_spellings(
            &format!("{STRING_SETUP}{LIST_SETUP}{statement}"),
            (alias, original),
        );
        assert_eq!(
            outcome_in(&mut written, "(why t)[0].rule"),
            Ok(json!(spelled_with(statement, alias)))
        );
        assert_eq!(
            outcome_in(&mut spelled, "(why t)[0].rule"),
            Ok(json!(spelled_with(statement, original)))
        );
        let source = if alias == "allSatisfy" { "xs" } else { "text" };
        let affected = outcome_in(&mut written, &format!("(affects {source})")).unwrap();
        let affected_original = outcome_in(&mut spelled, &format!("(affects {source})")).unwrap();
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

#[test]
fn errors_name_the_original_query() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Empty\nclass Item(v): this.v = v\nItem(1)\nxs = [1, 2]")
        .unwrap();
    for receiver in ["[]", "xs", "Empty", "Item", "xs.value"] {
        for argument in [
            "",
            "5",
            "null",
            "\"x\"",
            "[1]",
            "{a: 1}",
            "true",
            "5, x -> x",
        ] {
            for name in ["allSatisfy", "every"] {
                let error = runtime
                    .run(&format!("{receiver}.{name}({argument})"))
                    .unwrap_err();
                assert_eq!(error.kind(), ErrorKind::Type);
                assert_eq!(
                    error.message(),
                    "every expects a function",
                    "{receiver}.{name}({argument})"
                );
                assert_eq!(error.position(), Some(Position::new(1, 1)));
            }
        }
    }
    for (source, kind, message) in [
        (
            "xs.ALIAS(missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Item.ALIAS(0, Math.random())",
            ErrorKind::Type,
            "Math.random is not supported",
        ),
        (
            "xs.ALIAS(x -> x.toUpperCase())",
            ErrorKind::Type,
            "number.toUpperCase is not a function",
        ),
        (
            "xs.ALIAS(x -> [x].allSatisfy(5))",
            ErrorKind::Type,
            "every expects a function",
        ),
    ] {
        for name in ["allSatisfy", "every"] {
            let error = runtime.run(&spelled_with(source, name)).unwrap_err();
            assert_eq!(error.kind(), kind, "{source}");
            assert_eq!(error.message(), message, "{source}");
        }
    }
    for (alias, original) in BOUNDARIES {
        for (source, kind, message) in [
            (
                "\"abc\".ALIAS(missing)",
                ErrorKind::Reference,
                "missing is not defined",
            ),
            (
                "\"abc\".ALIAS(\"c\", Math.random())",
                ErrorKind::Type,
                "Math.random is not supported",
            ),
        ] {
            for name in [alias, original] {
                let error = runtime.run(&spelled_with(source, name)).unwrap_err();
                assert_eq!(error.kind(), kind, "{source}");
                assert_eq!(error.message(), message, "{source}");
            }
        }
    }
    for name in ["allSatisfy", "every"] {
        let source = format!(
            "log = []\ndef abort(x):\n    log.push(x)\n    throw \"ALIAS_ABORT\"\ntry:\n    xs.{name}(abort)\ncatch error:\n    assert(error, \"ALIAS_ABORT\")\nassert(log, [])\nlog"
        );
        let before = runtime.assertions_run();
        assert_eq!(outcome_in(&mut runtime, &source), Ok(json!([])));
        assert_eq!(runtime.assertions_run() - before, 2);
        assert!(runtime.take_assertions().is_empty());
    }
}

#[test]
fn only_calls_change() {
    for (source, expected) in [
        (
            "xs = [1, 2]\nallSatisfy v in xs: v > 0",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 17)"),
        ),
        ("xs = [1, 2]\ntypeof xs.allSatisfy", Ok(json!("undefined"))),
        ("s = \"ab\"\ntypeof s.hasPrefix", Ok(json!("undefined"))),
        ("\"abc\".hasPrefix", Ok(json!(null))),
        ("xs = [1, 2]\nf = xs.allSatisfy\nf", Ok(json!(null))),
        (
            "xs = [1, 2]\nxs[\"allSatisfy\"](x -> true)",
            Err("TypeError: xs[\"allSatisfy\"] is not a function (line 2, column 1)"),
        ),
        (
            "allSatisfy([1, 2])",
            Err("ReferenceError: allSatisfy is not defined (line 1, column 1)"),
        ),
        ("x = 1\nx is allSatisfy", Ok(json!("allSatisfy"))),
        ("x = 1\nx is hasSuffix", Ok(json!("hasSuffix"))),
        ("x = 1\nx is hasPrefix", Ok(json!("hasPrefix"))),
        (
            "String.hasSuffix(\"a\")",
            Err("TypeError: String.hasSuffix is not a function (line 1, column 1)"),
        ),
        (
            "String.hasPrefix(\"a\")",
            Err("TypeError: String.hasPrefix is not a function (line 1, column 1)"),
        ),
        (
            "Math.allSatisfy(1)",
            Err("TypeError: Math.allSatisfy is not a function (line 1, column 1)"),
        ),
        (
            "true.hasPrefix(\"t\")",
            Err("TypeError: boolean.hasPrefix is not a function (line 1, column 1)"),
        ),
        (
            "d = Date(0)\nd.hasSuffix(\"1\")",
            Err("TypeError: Date.hasSuffix is not a function (line 2, column 1)"),
        ),
        (
            "f = x -> x\nf.allSatisfy(x -> x)",
            Err("TypeError: function.allSatisfy is not a function (line 2, column 1)"),
        ),
        ("o = {}\no.hasPrefix(\"a\")", Ok(json!(null))),
        ("o = {}\ntypeof o.hasPrefix(\"a\")", Ok(json!("undefined"))),
        ("class B\nb = B()\nb.allSatisfy(x -> x)", Ok(json!(null))),
        (
            "class B\nb = B()\ntypeof b.allSatisfy(x -> x)",
            Ok(json!("undefined")),
        ),
        (
            "marks = []\nx = null\nx.allSatisfy(marks.push(1))\nx.hasPrefix(marks.push(2))\nmarks.length",
            Ok(json!(0)),
        ),
        (
            "\"abc\".allSatisfy(c -> true)",
            Err("TypeError: abc.allSatisfy is not a function (line 1, column 1)"),
        ),
        (
            "[1].hasSuffix(1)",
            Err("TypeError: [1].hasSuffix is not a function (line 1, column 1)"),
        ),
        (
            "[1, 2].hasPrefix(1)",
            Err("TypeError: [1,2].hasPrefix is not a function (line 1, column 1)"),
        ),
        (
            "class Item\nItem()\nItem.hasSuffix(\"m\")",
            Err("TypeError: Item.hasSuffix is not a function (line 3, column 1)"),
        ),
        (
            "(5).allSatisfy(x -> x)",
            Err("TypeError: number.allSatisfy is not a function (line 1, column 1)"),
        ),
        (
            "(12).hasPrefix(\"1\")",
            Err("TypeError: number.hasPrefix is not a function (line 1, column 1)"),
        ),
        (
            "xs = [1, 2]\nxs.allSatisfy { $0 > 0 }",
            Err("SyntaxError: Unexpected character '$' (line 2, column 17)"),
        ),
        (
            "xs = [1, 2]\nxs.allSatisfy(where: x -> x > 0)",
            Err("SyntaxError: Expected ')' but found ':' (line 2, column 20)"),
        ),
        (
            "\"swift\".hasPrefix(prefix: \"sw\")",
            Err("SyntaxError: Expected ')' but found ':' (line 1, column 25)"),
        ),
        (
            "\"swift\".starts(with: \"sw\")",
            Err("SyntaxError: Expected ')' but found ':' (line 1, column 20)"),
        ),
        (
            "\"swift\".contains(where: c -> true)",
            Err("SyntaxError: Expected ')' but found ':' (line 1, column 23)"),
        ),
        (
            "xs = [1, 2]\nxs.allSatisfy = 1",
            Err("TypeError: Cannot assign 'allSatisfy' on list (line 2, column 1)"),
        ),
        (
            "s = \"ab\"\ns.hasSuffix = 1",
            Err("TypeError: Cannot assign 'hasSuffix' on string (line 2, column 1)"),
        ),
        (
            "s = \"ab\"\ns.hasPrefix = 1",
            Err("TypeError: Cannot assign 'hasPrefix' on string (line 2, column 1)"),
        ),
        (
            "class A(n):\n    this.n = n\nA(1)\nA.allSatisfy",
            Ok(json!(null)),
        ),
        (
            "/ab/.hasPrefix(\"a\")",
            Err("TypeError: hasPrefix is not a function (line 1, column 1)"),
        ),
        (
            "o = {hasSuffix: 3}\no.hasSuffix(\"x\")",
            Err("TypeError: obj:0.hasSuffix is not a function (line 2, column 1)"),
        ),
        (
            "o = {hasPrefix: s -> s + \"!\"}\no.hasPrefix(\"a\")",
            Ok(json!("a!")),
        ),
        ("o = {allSatisfy: 5}\no.allSatisfy", Ok(json!(5))),
        (
            "class Q:\n    def hasSuffix(s) => s + \"!\"\nq = Q()\nq.hasSuffix(\"a\")",
            Ok(json!("a!")),
        ),
        (
            "class Q:\n    def hasSuffix(s) => s + \"!\"\nQ()\nQ.hasSuffix(\"a\")",
            Err("TypeError: Q.hasSuffix is not a function (line 4, column 1)"),
        ),
        (
            "class T:\n    def allSatisfy(p) => 7\nT().allSatisfy(1)",
            Ok(json!(7)),
        ),
        (
            "class T:\n    def hasPrefix(p) => p * 2\nT().hasPrefix(3)",
            Ok(json!(6)),
        ),
        ("x = null\nx.hasPrefix(\"a\")", Ok(json!(null))),
        ("xs = [1, 2]\nevery v in xs: v > 0", Ok(json!(true))),
        ("xs = [1, 2]\nok = all v in xs: v > 0\nok", Ok(json!(true))),
        (
            "xs = [1, 2]\nxs.allSatisfy?(x -> true)\n",
            Err("SyntaxError: Expected ':' but found end of line (line 2, column 25)"),
        ),
        (
            "xs = [1, 2]\nxs?.allSatisfy(x -> true)",
            Err("SyntaxError: Unexpected '.' (line 2, column 5)"),
        ),
        ("xs = [1, 2]\ndelete xs.allSatisfy\nxs", Ok(json!([1, 2]))),
        (
            "class Item(n):\n    this.n = n\nItem(1)\nItem.all(x -> false).length",
            Ok(json!(1)),
        ),
        (
            "[1, 2].all(x -> x > 0)",
            Err("TypeError: [1,2].all is not a function (line 1, column 1)"),
        ),
    ] {
        assert_eq!(
            outcome(source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    for name in [
        "HasPrefix",
        "HASPREFIX",
        "hasprefix",
        "has_prefix",
        "HasSuffix",
        "hassuffix",
        "has_suffix",
        "AllSatisfy",
        "allsatisfy",
        "all_satisfy",
        "StartsWith",
        "EndsWith",
        "starts",
        "none",
        "allMatch",
    ] {
        for (receiver, label) in [
            ("\"swift\"", "swift"),
            ("[3]", "[3]"),
            ("xs", "xs"),
            ("Item", "Item"),
        ] {
            let error = Runtime::new()
                .run(&format!(
                    "xs = [1]\nclass Item\nItem()\n{receiver}.{name}(x -> x)"
                ))
                .unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{receiver}.{name}");
            assert_eq!(
                error.message(),
                format!("{label}.{name} is not a function"),
                "{receiver}.{name}"
            );
        }
    }
    assert_eq!(
        tokenize("hasPrefix hasSuffix allSatisfy")
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect::<Vec<_>>(),
        vec![
            Token::Identifier("hasPrefix".to_string()),
            Token::Identifier("hasSuffix".to_string()),
            Token::Identifier("allSatisfy".to_string()),
            Token::Eof,
        ]
    );
}

#[test]
fn other_receivers_keep_the_error_of_an_unknown_method() {
    let setup =
        "xs = [1]\nclass Item\nItem()\nkind = Item\nf = x -> x\nd = Date(0)\ntext = \"swift\"\n";
    let boundary_receivers = [
        ("[1]", "[1]."),
        ("xs", "xs."),
        ("Item", "Item."),
        ("kind", "Item."),
        ("(5)", "number."),
        ("true", "boolean."),
        ("f", "function."),
        ("d", "Date."),
        ("/ab/", ""),
        ("Math", "Math."),
        ("String", "String."),
        ("Number", "Number."),
    ];
    let predicate_receivers = [
        ("\"abc\"", "abc."),
        ("text", "swift."),
        ("(5)", "number."),
        ("true", "boolean."),
        ("f", "function."),
        ("d", "Date."),
        ("/ab/", ""),
        ("Math", "Math."),
        ("String", "String."),
    ];
    let mut checked = 0;
    let calls = BOUNDARIES
        .iter()
        .flat_map(|(alias, original)| [*alias, *original])
        .flat_map(|name| {
            boundary_receivers
                .iter()
                .map(move |receiver| (*receiver, name, "\"a\""))
        })
        .chain(["allSatisfy", "every"].into_iter().flat_map(|name| {
            predicate_receivers
                .iter()
                .map(move |receiver| (*receiver, name, "x -> x"))
        }));
    for ((receiver, label), name, argument) in calls {
        let source = format!("{setup}{receiver}.{name}({argument})");
        let error = Runtime::new().run(&source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(
            error.message(),
            format!("{label}{name} is not a function"),
            "{source}"
        );
        checked += 1;
    }
    assert_eq!(checked, 2 * 2 * 12 + 2 * 9);
}

#[test]
fn on_a_class_name_allsatisfy_is_the_population_query_and_instances_keep_their_method() {
    for (source, expected) in [
        (
            "class Tool:\n    def allSatisfy(p) => 7\nTool()\nTool.allSatisfy(t -> true)",
            json!(true),
        ),
        (
            "class Tool:\n    def allSatisfy(p) => 7\nTool()\nTool.every(t -> true)",
            json!(true),
        ),
        (
            "class Tool:\n    def allSatisfy(p) => 7\nt = Tool()\n[Tool.allSatisfy(x -> false), t.allSatisfy(1)]",
            json!([false, 7]),
        ),
        (
            "class Tool:\n    def allSatisfy(p) => 7\nTool.allSatisfy(x -> false)",
            json!(true),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn calls_render_as_written_and_read_back_as_the_same_tree() {
    for (templates, aliases, reads_back) in [
        (
            &[
                "t = text.ALIAS(\"sw\")",
                "t = text.ALIAS(prefix)",
                "t = text.ALIAS()",
                "t = \"abc\".ALIAS(1, 2)",
                "if text.ALIAS(\"s\"): flag = 1",
                "$C.r = $C.name.ALIAS(\"x\")",
                "f(text.ALIAS(\"a\"), [b.ALIAS(\"c\")])",
            ][..],
            &BOUNDARIES[..],
            &[
                "t = text.ALIAS(\"sw\")",
                "t = text.ALIAS(prefix)",
                "t = text.ALIAS()",
                "t = \"abc\".ALIAS(1, 2)",
                "$C.r = $C.name.ALIAS(\"x\")",
                "f(text.ALIAS(\"a\"), [b.ALIAS(\"c\")])",
            ][..],
        ),
        (
            &[
                "t = xs.ALIAS(positive)",
                "t = Item.ALIAS(.v)",
                "t = xs.ALIAS(> 1)",
                "if xs.ALIAS(positive): flag = 1",
                "$C.r = $C.xs.ALIAS(positive)",
                "t = xs.ALIAS(x -> x > 1)",
                "f(xs.ALIAS(positive), [ys.ALIAS(x -> x)])",
            ][..],
            &PREDICATE[..],
            &[
                "t = xs.ALIAS(positive)",
                "t = Item.ALIAS(.v)",
                "$C.r = $C.xs.ALIAS(positive)",
            ][..],
        ),
    ] {
        for (alias, original) in aliases {
            let mut read_back: Vec<&str> = Vec::new();
            for template in templates.iter().copied() {
                let written = tree(&spelled_with(template, alias));
                let spelled = tree(&spelled_with(template, original));
                let rendered = generate_all(&written);
                assert_eq!(respelled(&rendered), generate_all(&spelled), "{template}");
                assert!(rendered.contains(&format!(".{alias}(")), "{rendered}");
                assert!(
                    format!("{written:?}")
                        .contains(&format!("property: {alias:?} }}, arguments: ")),
                    "{template}"
                );
                let original_reads_back = parse(&generate_all(&spelled)).ok() == Some(spelled);
                if original_reads_back {
                    assert_eq!(tree(&rendered), written, "{rendered}");
                    read_back.push(template);
                }
            }
            assert_eq!(read_back, reads_back, "{alias}");
        }
    }
    for (alias, name) in [("hasPrefix", "prefix"), ("allSatisfy", "positive")] {
        let statements = tree(&format!("xs.{alias}({name})"));
        let [Stmt::Expression(Expr::Call { callee, arguments })] = statements.as_slice() else {
            panic!("{alias} parses as one call");
        };
        let Expr::Member { object, property } = callee.as_ref() else {
            panic!("{alias} is a member call");
        };
        assert_eq!(**object, Expr::Identifier("xs".to_string()));
        assert_eq!(property, alias);
        assert_eq!(arguments.as_slice(), [Expr::Identifier(name.to_string())]);
    }
}

#[test]
fn the_caller_programs_read_as_designed() {
    for (written, longhand) in [
        (
            "\"swift\".hasPrefix(\"sw\")",
            "\"swift\".startsWith(\"sw\")",
        ),
        ("\"swift\".hasSuffix(\"ft\")", "\"swift\".endsWith(\"ft\")"),
        (
            "[\"swift\".hasPrefix(\"ft\"), \"swift\".hasSuffix(\"sw\")]",
            "[\"swift\".startsWith(\"ft\"), \"swift\".endsWith(\"sw\")]",
        ),
        (
            "[\"\".hasPrefix(\"\"), \"abc\".hasSuffix(\"\")]",
            "[\"\".startsWith(\"\"), \"abc\".endsWith(\"\")]",
        ),
        (
            "[\"12\".hasPrefix(1), \"x12\".hasSuffix(12)]",
            "[\"12\".startsWith(1), \"x12\".endsWith(12)]",
        ),
        (
            "[\"null.csv\".hasPrefix(null), \"undefined\".hasSuffix()]",
            "[\"null.csv\".startsWith(null), \"undefined\".endsWith()]",
        ),
        (
            "name = \"report.csv\"\nok = name.hasSuffix(\".csv\")\nname = \"report.txt\"\nok",
            "name = \"report.csv\"\nok = name.endsWith(\".csv\")\nname = \"report.txt\"\nok",
        ),
        (
            "class File(name):\n    this.name = name\n$File.table = $File.name.hasSuffix(\".csv\")\nf = File(\"a.csv\")\nf.name = \"a.txt\"\nf.table",
            "class File(name):\n    this.name = name\n$File.table = $File.name.endsWith(\".csv\")\nf = File(\"a.csv\")\nf.name = \"a.txt\"\nf.table",
        ),
        (
            "[1, 2, 3].allSatisfy(x -> x > 0)",
            "[1, 2, 3].every(x -> x > 0)",
        ),
        (
            "[1, -2].allSatisfy(x -> x > 0)",
            "[1, -2].every(x -> x > 0)",
        ),
        ("[].allSatisfy(x -> false)", "[].every(x -> false)"),
        (
            "class Seat(n):\n    this.n = n\nSeat(1)\nSeat(2)\nSeat.allSatisfy(s -> s.n > 0)",
            "class Seat(n):\n    this.n = n\nSeat(1)\nSeat(2)\nSeat.every(s -> s.n > 0)",
        ),
        (
            "class Task(done):\n    this.done = done\nTask(true)\nTask(false)\nTask.allSatisfy(.done)",
            "class Task(done):\n    this.done = done\nTask(true)\nTask(false)\nTask.every(.done)",
        ),
        ("[2, 3].allSatisfy(> 1)", "[2, 3].every(> 1)"),
        (
            "xs = [1, 2]\nok = xs.allSatisfy(x -> x > 0)\nxs.push(-1)\nok",
            "xs = [1, 2]\nok = xs.every(x -> x > 0)\nxs.push(-1)\nok",
        ),
        (
            "try: [1].allSatisfy(5) catch: error",
            "try: [1].every(5) catch: error",
        ),
        (
            "[[1, 2].allSatisfy(lambda x: x > 0), [1, 2].allSatisfy(x => x > 1)]",
            "[[1, 2].every(lambda x: x > 0), [1, 2].every(x => x > 1)]",
        ),
        (
            "class Seat(n):\n    this.n = n\nSeat(1)\nSeat(2)\nok = Seat.allSatisfy(s -> s.n < 3)\nSeat(3)\nok",
            "class Seat(n):\n    this.n = n\nSeat(1)\nSeat(2)\nok = Seat.every(s -> s.n < 3)\nSeat(3)\nok",
        ),
    ] {
        assert!(calls_alias(written), "{written}");
        assert_eq!(outcome(written), outcome(longhand), "{written}");
    }
    for (source, expected) in [
        ("\"swift\".hasPrefix(\"sw\", 9)", Ok(json!(true))),
        ("\"swift\".hasPrefix(\"wi\", 1)", Ok(json!(false))),
        ("\"swift\".hasSuffix(\"sw\", 2)", Ok(json!(false))),
        ("\"swift\".hasPrefix()", Ok(json!(false))),
        (
            "\"Caf\u{e9} du Monde\".hasPrefix(\"Cafe\u{301}\")",
            Ok(json!(false)),
        ),
        ("\"s,w\".hasPrefix([\"s\", \"w\"])", Ok(json!(true))),
        (
            "[1, 2].allSatisfy()",
            Err("TypeError: every expects a function (line 1, column 1)"),
        ),
        ("[1, 2].allSatisfy(x -> x > 0, 9)", Ok(json!(true))),
        (
            "xs = [1, 2]\nok = xs.allSatisfy(x -> x > 0)\n(why ok)[0].rule",
            Ok(json!("ok = xs.allSatisfy(function())")),
        ),
        (
            "class Tool:\n    def allSatisfy(p) => 7\nTool()\nTool.allSatisfy(t -> true)",
            Ok(json!(true)),
        ),
        (
            "name = \"a.csv\"\nok = name.hasSuffix(\".csv\")\n(why ok)[0].rule",
            Ok(json!("ok = name.hasSuffix(\".csv\")")),
        ),
        (
            "x = 5\ntry:\n    x = \"q\".hasPrefix(missing.value)\ncatch:\n    x",
            Ok(json!(5)),
        ),
        ("\"e\u{301}x\".hasPrefix(\"e\")", Ok(json!(true))),
        (
            "[1, 2].allSatisfy(1)",
            Err("TypeError: every expects a function (line 1, column 1)"),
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
fn the_public_string_method_takes_the_swift_names() {
    let arguments: [Vec<Value>; 8] = [
        Vec::new(),
        vec![Value::String("sw".to_string())],
        vec![Value::String("ft".to_string())],
        vec![Value::String(String::new())],
        vec![Value::Number(1.0)],
        vec![Value::Null],
        vec![Value::Bool(true)],
        vec![Value::String("sw".to_string()), Value::Number(9.0)],
    ];
    let mut compared = 0;
    for (alias, original) in BOUNDARIES {
        for receiver in [
            "swift",
            "",
            "1sw",
            "nullft",
            "trueft",
            "undefined",
            "e\u{301}x",
        ] {
            for values in &arguments {
                assert_eq!(
                    builtins::string_method(receiver, alias, values).unwrap(),
                    builtins::string_method(receiver, original, values).unwrap(),
                    "{receiver}.{alias}({values:?})"
                );
                compared += 1;
            }
        }
    }
    assert_eq!(compared, 112);
    assert_eq!(
        builtins::string_method("swift", "hasPrefix", &[Value::String("sw".to_string())]).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(
        builtins::string_method("swift", "hasSuffix", &[Value::String("sw".to_string())]).unwrap(),
        Value::Bool(false)
    );
    for name in ["HasPrefix", "hassuffix", "allSatisfy"] {
        let error = builtins::string_method("swift", name, &[]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type);
        assert_eq!(error.message(), format!("swift.{name} is not a function"));
    }
    for name in ["hasPrefix", "hasSuffix"] {
        let error = builtins::string(name, &[]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type);
        assert_eq!(error.message(), format!("String.{name} is not a function"));
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-swift-method-aliases-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_call_the_aliases() {
    let file = SourceFile::new("file");
    let program = "branch = \"release/2.4\"\nbuild = \"app-2.4.zip\"\nchecks = [{ok: true}, {ok: false}]\ngate = [branch.hasPrefix(\"release/\"), build.hasSuffix(\".zip\"), checks.allSatisfy(c -> c.ok)]\nchecks.pop()\ngate";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "true,true,true\n"),
            (&["--json"][..], "[true,true,true]\n"),
        ] {
            let written = file.run(&program.replace('\n', newline), options);
            let spelled = file.run(&respelled(program).replace('\n', newline), options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, spelled.stdout, "{options:?}");
            assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
        }
    }
    for (standing, key) in [
        (
            "text = \"swift\"\nflag = 0\nif text.hasPrefix(\"s\"): flag = 1\ntext = \"ftsw\"\nflag",
            "if(text.hasPrefix(\"s\")) [if]",
        ),
        (
            "xs = [1, 2]\nflag = 0\nif xs.allSatisfy(x -> x > 0): flag = 1\nxs.push(5)\nflag",
            "if(xs.allSatisfy(function())) [if]",
        ),
    ] {
        for options in [&["--graph"][..], &["--json", "--graph"][..]] {
            let written = file.run(standing, options);
            let spelled = file.run(&respelled(standing), options);
            assert!(written.status.success(), "{options:?} {written:?}");
            let graph = String::from_utf8(written.stdout).unwrap();
            assert!(graph.contains(key), "{graph}");
            assert_eq!(
                respelled(&graph),
                String::from_utf8(spelled.stdout).unwrap()
            );
        }
    }
    let failed = file.run("[1].allSatisfy(5)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: every expects a function (line 1, column 1)\n"
    );
    let session = "text = \"swift\"\nt = text.hasPrefix(\"sw\")\ntext = \"ftsw\"\nt\ntext.hasSuffix(\"sw\")\n[1].allSatisfy(5)\nclass Seat(free): this.free = free\nSeat(true)\nSeat.allSatisfy(s -> s.free)\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let spelled = repl(&respelled(session).replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, spelled.stdout, "{options:?}");
            assert_eq!(output.stderr, spelled.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "\n\"swift\"\ntrue\n\"ftsw\"\nfalse\ntrue\nnull\n"
            } else {
                "\nswift\ntrue\nftsw\nfalse\ntrue\nnull\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
            assert!(stdout.ends_with("\ntrue\n"), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "TypeError: every expects a function (line 1, column 1)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.186.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-186-{:04}", index + 1));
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

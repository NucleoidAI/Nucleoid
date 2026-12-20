mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid copies a list with copy and toList and keeps the copies live",
    "Nucleoid copies the instances of a class with to_vec and clone and shares them with the class",
    "Nucleoid copies lists in a class level rule and a function and rolls back points that are not a list",
];
const REFERENCE_TITLE: &str =
    "Nucleoid keeps a live copy and a snapshot of readings with copy and toList";
const README_TITLE: &str = "Copies keep a game's move log live while a snapshot keeps the opening";
const EXAMPLES_TITLE: &str = "Copies of a class list share its instances and follow new ones";

const ALIASES: [&str; 4] = ["copy", "toList", "to_vec", "clone"];

const SETUP: &str = "xs = [3, 1, 2]\nbox = {xs: [5, 4]}\nnested = [[1, 2], [3]]\nitems = [{v: 3}, {v: 1}]\nclass Item(v): this.v = v\nItem(4)\nItem(2)\nkind = Item\nclass Empty\nlimit = 1\ndef pick() => [7, 8]\n";

const RECEIVERS: [&str; 19] = [
    "[3, 1, 2]",
    "xs",
    "box.xs",
    "nested",
    "items",
    "xs.filter(x -> x > 1)",
    "xs.value",
    "(1..=4)",
    "[]",
    "pick()",
    "xs[0:2]",
    "[\"b\", \"a\", \"b\"]",
    "[true, null, undefined]",
    "Item",
    "kind",
    "Empty",
    "Item.list()",
    "Item[0:1]",
    "Item.filter(i -> i.v > 3)",
];

const ARGUMENTS: [&str; 10] = [
    "", "1", "0, 2", "\"x\"", "null", "[1]", "x -> x", "limit", "-1", "xs, box",
];

const RAISING_ARGUMENTS: [(&str, ErrorKind, &str); 3] = [
    ("missing", ErrorKind::Reference, "missing is not defined"),
    (
        "Math.random()",
        ErrorKind::Type,
        "Math.random is not supported",
    ),
    (
        "1, missing.value",
        ErrorKind::Reference,
        "missing is not defined",
    ),
];

const CONTEXTS: [&str; 6] = [
    "CALL",
    "t = CALL\nt",
    "def f() => CALL\nf()",
    "r = [CALL, true ? CALL : 0]\nr",
    "t = CALL\nxs.push(0)\nbox.xs.push(-9)\nItem(0)\nlimit = 3\nt",
    "t = CALL.length\nxs.pop()\nItem(9)\nt",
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

fn alias_calls(source: &str) -> usize {
    let written = format!("{:?}", tree(source));
    ALIASES
        .iter()
        .map(|alias| {
            written
                .matches(&format!("property: {alias:?} }}, arguments: "))
                .count()
        })
        .sum()
}

fn spelled_with(template: &str, name: &str) -> String {
    template.replace("ALIAS", name)
}

fn respelled(source: &str) -> String {
    let mut spelled = source.to_string();
    for alias in ALIASES {
        spelled = spelled.replace(&format!(".{alias}("), ".slice(");
    }
    spelled
}

fn slice_spelling(receiver: &str, argument: &str) -> String {
    if argument.is_empty() {
        format!("{receiver}.slice()")
    } else {
        format!("[{receiver}.slice(), {argument}][0]")
    }
}

fn respelled_error(message: &str) -> String {
    let mut spelled = message.to_string();
    for alias in ALIASES {
        spelled = spelled.replace(&format!(".{alias} is not"), ".slice is not");
    }
    spelled
}

fn sliced(source: &str) -> String {
    let mut result = String::new();
    let mut rest = source;
    while let Some((at, alias)) = ALIASES
        .iter()
        .filter_map(|alias| rest.find(&format!(".{alias}(")).map(|at| (at, *alias)))
        .min()
    {
        let (before, call) = rest.split_at(at);
        let mut depth = 0_usize;
        let mut end = call.len();
        for (offset, character) in call.char_indices().skip(alias.len() + 1) {
            match character {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = offset + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        result.push_str(before);
        result.push_str(".slice()");
        rest = &call[end..];
    }
    result.push_str(rest);
    result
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

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = Runtime::new()
        .run(source)
        .expect_err(&format!("{source} raises"));
    (error.kind(), renumbered(&error.message()), error.position())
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

fn behaves_alike(steps: &[&str]) -> usize {
    let mut compared = 0;
    for alias in ALIASES {
        let mut written = Runtime::new();
        let mut spelled = Runtime::new();
        let mut asserted = 0;
        for step in steps {
            let alias_step = spelled_with(step, alias);
            let slice_step = spelled_with(step, "slice");
            assert_eq!(
                outcome_in(&mut written, &alias_step),
                outcome_in(&mut spelled, &slice_step),
                "{alias_step}"
            );
            assert_eq!(
                respelled(&graph_shape(&written)),
                graph_shape(&spelled),
                "{alias_step}"
            );
            asserted += common::assertions::protected_assertions(&tree(&alias_step)).len();
            compared += 1;
        }
        for runtime in [&mut written, &mut spelled] {
            assert_eq!(runtime.assertions_run(), asserted, "{steps:?}");
            assert!(runtime.take_assertions().is_empty(), "{steps:?}");
        }
    }
    compared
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
        assert_eq!(alias_calls(&case.source) > 0, new, "{}", case.title);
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
    for (alias, expected) in ALIASES.into_iter().zip([4, 3, 2, 2]) {
        let called = own_titles()
            .filter(|title| own_case(title).source.contains(&format!(".{alias}()")))
            .count();
        assert_eq!(called, expected, "{alias}");
    }
    assert_eq!(written, 6);
    assert_eq!(calls, 11);
    assert_eq!(assertions, 10);
    assert_eq!(cases, 1729);
}

#[test]
fn the_audit_finds_every_alias_call_and_nothing_else() {
    for source in [
        "xs.copy()",
        "Item.toList()",
        "f(x).to_vec(1)",
        "$C.xs.clone()",
        "[1].copy()",
        "`${xs.copy()} copied`",
        "f\"{xs.clone()} cloned\"",
        "t = c ? xs.toList() : []",
        "xs.map(x -> x.to_vec())",
        "class B:\n    def copy() => 1\nB().copy()",
        "o = {copy: () => 1}\no.copy()",
        "xs.copy\nys.clone(1)",
    ] {
        assert!(alias_calls(source) > 0, "{source}");
    }
    for source in [
        "xs.slice()",
        "xs.copy",
        "copy(xs)",
        "copy = xs.slice()",
        "\"xs.copy()\"",
        "# xs.copy()\nx = 1",
        "xs.Copy()",
        "xs.tolist()",
        "xs.toVec()",
        "xs.cloned()",
        "x is copy",
        "record = {copy: 1}\nrecord.copy",
        "$Item.copy = $Item.list[:]",
        "class B:\n    def clone() => 1",
    ] {
        assert_eq!(alias_calls(source), 0, "{source}");
    }
    assert_eq!(
        alias_calls("[a.copy(), b.toList(1), c.to_vec(), d.clone(), e.slice()]"),
        4
    );
}

#[test]
fn every_new_case_gives_what_its_slice_spelling_gives() {
    let mut rewrites = 0;
    for title in own_titles() {
        let case = own_case(title);
        for alias in ALIASES {
            assert_eq!(
                case.source.matches(&format!(".{alias}(")).count(),
                case.source.matches(&format!(".{alias}()")).count(),
                "{title} calls {alias} without arguments"
            );
        }
        let spelled = respelled(&case.source);
        assert_eq!(spelled, sliced(&case.source), "{title}");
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
            run_checked(&case, assertions.len()),
            run_checked(&original, assertions.len()),
            "{title}"
        );
    }
    assert_eq!(rewrites, 11);
}

#[test]
fn every_alias_of_the_new_cases_tells_a_copy_from_a_reversal() {
    let mut separated = 0;
    for title in own_titles() {
        let case = own_case(title);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        for alias in ALIASES {
            let call = format!(".{alias}(");
            if !case.source.contains(&call) {
                continue;
            }
            let reversed = common::Case {
                title: title.to_string(),
                source: case.source.replace(&call, ".reverse("),
                expected: case.expected.clone(),
            };
            let mut runtime = Runtime::new();
            assert!(
                common::check_with_count(&mut runtime, &reversed, count).is_err(),
                "{title}: {alias} read as reverse still passes"
            );
            separated += 1;
        }
    }
    assert_eq!(separated, 11);
}

#[test]
fn the_new_cases_stand_after_nuc_192_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid applies windows in a class level rule and rolls back a size that is not a positive whole number",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid finds the summits among consecutive heights with windows",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Windows keep a three-day average of temperatures live",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Windows keep the average of every three laps live",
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
        .split_once("### List copy method aliases\n\n```\n")
        .expect("the language reference documents the copy aliases");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected.as_deref(),
        Some("[[21,19,24,18],[18,19,21,24]]")
    );
    for line in [
        "items.copy()  items.toList()           Python and Kotlin spellings: exactly items.slice(), a new list of the same items (NUC 193)",
        "items.to_vec()  Name.clone()           Rust spellings: exactly items.slice(), Name.slice(); arguments are ignored (NUC 193)",
        "the copy aliases `copy()`, `toList()`, `to_vec()` and `clone()` of `slice()` ([NUC 193](nuc-0193.md))",
        "[root contract](../nucleoid.spec.md#list-copy-method-aliases)",
        "[NUC 193](nuc-0193.md) adds Python's `copy()`, Kotlin's `toList()` and",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let swift = reference
        .find("\n### Swift boundary and predicate method aliases\n")
        .unwrap();
    let copies = reference.find("\n### List copy method aliases\n").unwrap();
    let padding = reference.find("\n### Reactive string padding\n").unwrap();
    assert!(swift < copies && copies < padding);
    assert!(include_str!("../FEATURES.md").contains("[NUC 193](docs/nuc-0193.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 193](nuc-0193.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let swift = specification
        .find("\n## Swift boundary and predicate method aliases\n")
        .unwrap();
    let padding = specification
        .find("\n## Reactive string padding\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## List copy method aliases\n")
        .expect("the specification states the copy aliases");
    assert!(swift < before.len() && before.len() < padding);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 193](docs/nuc-0193.md)",
        "`xs.copy(1)` is `xs.slice()`, not\n  `xs.slice(1)`",
        "`TypeError(\"abc.copy is not a function\")`",
        "`tests/list_copy_aliases.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

fn same_outcome(context: &str, call: &str, spelled: &str) -> bool {
    let written = format!("{SETUP}{}", context.replace("CALL", call));
    let longhand = format!("{SETUP}{}", context.replace("CALL", spelled));
    assert!(alias_calls(&written) > 0, "{written}");
    assert_eq!(alias_calls(&longhand), 0, "{longhand}");
    let result = outcome(&written);
    let expected = outcome(&longhand).map_err(|message| respelled_error(&message));
    assert_eq!(
        result.clone().map_err(|message| respelled_error(&message)),
        expected,
        "{written}"
    );
    result.is_ok()
}

#[test]
fn each_alias_runs_as_slice_without_arguments_over_the_grid() {
    let mut programs = 0;
    let mut results = 0;
    for receiver in RECEIVERS {
        for context in CONTEXTS {
            for alias in ALIASES {
                for argument in ARGUMENTS {
                    let call = format!("{receiver}.{alias}({argument})");
                    let spelled = slice_spelling(receiver, argument);
                    results += usize::from(same_outcome(context, &call, &spelled));
                    programs += 1;
                }
                for (argument, _, _) in RAISING_ARGUMENTS {
                    let call = format!("{receiver}.{alias}({argument})");
                    let spelled = slice_spelling(receiver, argument);
                    assert!(!same_outcome(context, &call, &spelled), "{call}");
                    programs += 1;
                }
            }
        }
    }
    assert_eq!(programs, 19 * 6 * 4 * 13);
    assert_eq!(results, 19 * 6 * 4 * 10);
}

#[test]
fn arguments_are_evaluated_once_in_order_and_ignored() {
    for alias in ALIASES {
        for (receiver, length) in [("xs", 3), ("Item", 2), ("pick()", 2)] {
            let source = format!(
                "{SETUP}log = []\n[{receiver}.{alias}(log.push(\"a\"), log.push(\"b\"), log.length).length, log]"
            );
            assert_eq!(
                outcome(&source),
                Ok(json!([length, ["a", "b"]])),
                "{source}"
            );
        }
        assert_eq!(
            outcome(&format!(
                "log = []\ndef f():\n    log.push(\"receiver\")\n    return [1]\nf().{alias}(log.push(\"argument\"))\nlog"
            )),
            Ok(json!(["receiver", "argument"]))
        );
        assert_eq!(
            outcome(&format!("xs = [3, 1, 2]\n[xs.{alias}(xs.push(9)), xs]")),
            Ok(json!([[3, 1, 2], [3, 1, 2, 9]]))
        );
        assert_eq!(
            outcome(&format!(
                "class Item\nItem()\nItem()\n[Item.{alias}(Item()).length, Item.length]"
            )),
            Ok(json!([2, 3]))
        );
        for (argument, kind, message) in RAISING_ARGUMENTS {
            for receiver in ["xs", "Item", "[]"] {
                let source = format!("{SETUP}{receiver}.{alias}({argument})");
                let (found, text, position) = failure(&source);
                assert_eq!((found, text.as_str()), (kind, message), "{source}");
                assert_eq!(position, Some(Position::new(12, 1)), "{source}");
            }
        }
        let source =
            format!("xs = [1, 2]\nlog = []\nxs.{alias}(log.push(1), missing, log.push(2))");
        assert_eq!(
            failure(&source),
            (
                ErrorKind::Reference,
                "missing is not defined".to_string(),
                Some(Position::new(3, 1))
            )
        );
        let source = format!(
            "xs = [1, 2]\nlog = []\ntry: xs.{alias}(log.push(1), missing, log.push(2)) catch: log"
        );
        assert_eq!(outcome(&source), Ok(json!([])));
        for receiver in ["xs", "Item"] {
            let source = format!(
                "xs = [1, 2]\nclass Item\nItem()\nlog = []\n{receiver}.{alias}(log.push(1), log.length == 1 ? ran : skipped, missing)"
            );
            assert_eq!(
                failure(&source),
                (
                    ErrorKind::Reference,
                    "ran is not defined".to_string(),
                    Some(Position::new(5, 1))
                ),
                "{source}"
            );
        }
        let source = format!("xs = null\nlog = []\nxs.{alias}(log.push(1), missing)\nlog");
        assert_eq!(outcome(&source), Ok(json!([])), "{source}");
        assert_eq!(
            outcome(&format!(
                "xs = [4, 5, 6]\n[xs.{alias}(1), xs.slice(1), xs.{alias}(0, 1)]"
            )),
            Ok(json!([[4, 5, 6], [5, 6], [4, 5, 6]]))
        );
        for (call, expected) in [
            (format!("xs.value.{alias}(limit)"), json!([3, 1, 2, 0])),
            (
                "[xs.value.slice(), limit][0]".to_string(),
                json!([3, 1, 2, 0]),
            ),
            ("xs.value.reverse(limit)".to_string(), json!([0, 2, 1, 3])),
            (format!("xs.value.{alias}()"), json!([3, 1, 2])),
            ("xs.value.slice()".to_string(), json!([3, 1, 2])),
        ] {
            assert_eq!(
                outcome(&format!(
                    "xs = [3, 1, 2]\nlimit = 1\nt = {call}\nxs.push(0)\nlimit = 3\nt"
                )),
                Ok(expected),
                "{call}"
            );
        }
        assert_eq!(
            outcome(&format!(
                "xs = [3, 1, 2]\nlimit = 1\nt = xs.{alias}(limit)\n(why t)[0].from"
            )),
            Ok(json!(["xs", "limit"]))
        );
    }
}

#[test]
fn declarations_record_the_dependencies_of_the_slice_spelling() {
    for alias in ALIASES {
        for (receiver, argument) in [
            ("xs", ""),
            ("box.xs", ""),
            ("Item", ""),
            ("kind", ""),
            ("xs.value", ""),
            ("Item.filter(i -> i.v > limit)", ""),
            ("xs", "limit"),
            ("Item", "limit, box"),
            ("[]", ""),
        ] {
            let mut written = Runtime::new();
            let mut spelled = Runtime::new();
            written
                .run(&format!("{SETUP}t = {receiver}.{alias}({argument})"))
                .unwrap();
            spelled
                .run(&format!(
                    "{SETUP}t = {}",
                    slice_spelling(receiver, argument)
                ))
                .unwrap();
            assert_eq!(
                dependencies(&written, "t"),
                dependencies(&spelled, "t"),
                "{receiver}.{alias}({argument})"
            );
        }
    }
    let mut runtime = Runtime::new();
    runtime
        .run(&format!(
            "{SETUP}a = xs.copy()\nb = Item.toList()\nc = box.xs.to_vec(limit)\nd = xs.value.clone()"
        ))
        .unwrap();
    assert_eq!(dependencies(&runtime, "a"), "xs");
    assert_eq!(dependencies(&runtime, "b"), "$Item");
    assert_eq!(dependencies(&runtime, "c"), "box,obj:0.xs,limit");
    assert_eq!(dependencies(&runtime, "d"), "");
}

#[test]
fn copies_stay_live_roll_back_and_follow_instances_created_before_and_after() {
    let mut compared = 0;
    compared += behaves_alike(&[
        "queue = [3, 1, 2]",
        "spare = queue.ALIAS()",
        "spare.push(9)",
        "[queue, spare]",
        "queue.push(4)",
        "spare",
        "queue.pop()",
        "spare",
        "queue.sort((a, b) -> a - b)",
        "spare",
        "queue = [7]",
        "spare",
        "if spare.length > 2: throw \"long\"",
        "try: queue.push(1, 2) catch: queue",
        "[queue, spare]",
    ]);
    compared += behaves_alike(&[
        "class Seat",
        "a = Seat(row=2)",
        "seats = Seat.ALIAS()",
        "b = Seat(row=1)",
        "seats.map(s -> s.row)",
        "seats[1].row = 6",
        "b.row",
        "Seat.remove(a)",
        "seats.length",
        "kind = Seat",
        "more = kind.ALIAS(0)",
        "Seat(row=4)",
        "[seats.length, more.length]",
    ]);
    compared += behaves_alike(&[
        "class Track",
        "t1 = Track(points=[1, 2])",
        "$Track.saved = $Track.points.ALIAS()",
        "t2 = Track(points=[3])",
        "[t1.saved, t2.saved]",
        "t1.points.push(5)",
        "t1.saved",
        "try: t2.points = 7 catch: t2.points",
        "[t2.points, t2.saved]",
        "$Track.size = $Track.points.ALIAS().length",
        "Track(points=[])",
        "Track.map(t -> [t.saved, t.size])",
    ]);
    compared += behaves_alike(&[
        "xs = [3, 1, 2]",
        "flag = 0",
        "if xs.ALIAS().length > 3: flag = 1",
        "xs.push(5)",
        "flag",
        "xs.ALIAS().sort((a, b) -> a - b)",
        "xs",
        "[xs.ALIAS()[0], xs.ALIAS().map(x -> x + 1), xs.ALIAS().ALIAS().length]",
        "xs.ALIAS().filter(x -> x > 1).ALIAS().reverse()",
        "[xs.ALIAS().join(\"-\"), xs.ALIAS().includes(2)]",
    ]);
    compared += behaves_alike(&[
        "def doubled(list) => list.ALIAS().map(x -> x * 2)",
        "xs = [1, 2]",
        "d = doubled(xs)",
        "xs.push(3)",
        "d",
        "f = () -> xs.ALIAS()",
        "f()",
        "class Shelf:\n    def stock() => this.items.ALIAS()",
        "s = Shelf(items=[4, 5])",
        "s.stock()",
        "s.items.push(6)",
        "s.stock()",
        "def withZero(list):\n    copied = list.ALIAS()\n    copied.push(0)\n    return copied",
        "[withZero(xs), xs]",
    ]);
    assert_eq!(compared, 4 * (15 + 13 + 12 + 10 + 14));
}

#[test]
fn snapshots_value_suppose_why_and_affects_treat_the_aliases_as_slice() {
    let compared = behaves_alike(&[
        "readings = [21, 19]",
        "live = readings.ALIAS()",
        "before := readings.ALIAS()",
        "frozen = readings.value.ALIAS()",
        "readings.push(24)",
        "[live, before, frozen]",
        "whatif = suppose readings.push(30): readings.ALIAS().length",
        "[whatif, readings.length, live.length]",
        "suppose readings = []: assert: [readings.ALIAS(), live], [[], []]",
        "[live, readings]",
        "class Seat",
        "Seat(row=1)",
        "seated := Seat.ALIAS()",
        "Seat(row=2)",
        "[seated.length, Seat.length]",
    ]);
    assert_eq!(compared, 4 * 15);
    for alias in ALIASES {
        let mut written = Runtime::new();
        let mut spelled = Runtime::new();
        written
            .run(&format!("{SETUP}t = xs.{alias}()\nu = Item.{alias}(limit)"))
            .unwrap();
        spelled
            .run(&format!(
                "{SETUP}t = xs.slice()\nu = {}",
                slice_spelling("Item", "limit")
            ))
            .unwrap();
        assert_eq!(
            outcome_in(&mut written, "(why t)[0].rule"),
            Ok(json!(format!("t = xs.{alias}()")))
        );
        assert_eq!(
            outcome_in(&mut written, "(why u)[0].rule"),
            Ok(json!(format!("u = Item.{alias}(limit)")))
        );
        assert_eq!(
            outcome_in(&mut written, "(why t)[0].from"),
            Ok(json!(["xs"]))
        );
        assert_eq!(
            outcome_in(&mut written, "affects xs"),
            Ok(
                json!([{"from": ["xs"], "holds": [3, 1, 2], "node": "t", "rule": format!("t = xs.{alias}()"), "state": "derived"}])
            )
        );
        for query in [
            "affects xs",
            "why t",
            "t |> why |> nodes",
            "u |> why |> nodes",
            "(why u)[0].from",
            "(why u)[0].holds",
        ] {
            let alias_result = outcome_in(&mut written, query).unwrap();
            let slice_result = outcome_in(&mut spelled, query).unwrap();
            assert_eq!(
                respelled(&alias_result.to_string()),
                slice_result.to_string(),
                "{query}"
            );
        }
        assert_eq!(
            outcome_in(&mut written, "(why u)[0].from"),
            Ok(json!(["$Item", "limit"]))
        );
    }
}

#[test]
fn copies_hold_the_items_themselves() {
    for alias in ALIASES {
        for (source, expected) in [
            (
                "xs = [{v: 1}, {v: 2}]\nys = xs.ALIAS()\nys[0].v = 5\n[xs[0].v, ys[0].v, ys[1].v]",
                json!([5, 5, 2]),
            ),
            (
                "class Item\na = Item(v=1)\nb = Item(v=2)\nys = Item.ALIAS()\nys[1].v = 7\n[b.v, ys.length]",
                json!([7, 2]),
            ),
            (
                "xs = [[1], [2]]\nys = xs.ALIAS()\n[ys[0] == xs[0], ys == xs, ys.length]",
                json!([true, true, 2]),
            ),
            (
                "xs = [3, 1, 2]\nys = xs.ALIAS()\nys.push(9)\nys.sort((a, b) -> a - b)\n[xs, ys]",
                json!([[3, 1, 2], [1, 2, 3, 9]]),
            ),
            (
                "class Item\na = Item()\nys = Item.ALIAS()\nys.pop()\n[ys.length, Item.length]",
                json!([0, 1]),
            ),
            ("[].ALIAS()", json!([])),
            ("class Empty\nEmpty.ALIAS()", json!([])),
            ("[1, 1, 2].ALIAS()", json!([1, 1, 2])),
        ] {
            let written = spelled_with(source, alias);
            assert_eq!(outcome(&written), Ok(expected), "{written}");
            assert_eq!(outcome(&written), outcome(&spelled_with(source, "slice")));
        }
    }
}

#[test]
fn the_receivers_of_the_list_queries_take_the_aliases() {
    for alias in ALIASES {
        for (source, expected) in [
            ("xs = [1, 2]\nxs.ALIAS()", json!([1, 2])),
            ("box = {xs: [4]}\nbox.xs.ALIAS()", json!([4])),
            ("xs = [[1, 2]]\nxs[0].ALIAS()", json!([1, 2])),
            ("xs = [1, 2, 3]\nxs[1:].ALIAS()", json!([2, 3])),
            ("(1..=3).ALIAS()", json!([1, 2, 3])),
            ("xs = [1, 2]\nxs.value.ALIAS()", json!([1, 2])),
            ("xs = [1, 2]\nxs.push(3)\nxs@first.ALIAS()", json!([1, 2])),
            ("def f() => [5]\nf().ALIAS()", json!([5])),
            ("class Item\nItem(v=1)\nItem.ALIAS().length", json!(1)),
            (
                "class Item\nItem(v=1)\nkind = Item\nkind.ALIAS().length",
                json!(1),
            ),
            (
                "class Item\nItem(v=1)\ndef f(k) => k.ALIAS().length\nf(Item)",
                json!(1),
            ),
            (
                "class Item\nItem(v=1)\nItem(v=2)\n$Item.ALIAS().length",
                json!(2),
            ),
            (
                "class Item\nItem(v=1)\nItem(v=2)\nItem[1:].ALIAS().length",
                json!(1),
            ),
            (
                "class Item\nItem(v=1)\nItem.list().ALIAS().length",
                json!(1),
            ),
            (
                "class Tool:\n    def ALIAS() => 7\nt = Tool()\n[Tool.ALIAS().length, t.ALIAS()]",
                json!([1, 7]),
            ),
            ("class Tool:\n    def ALIAS() => 7\nTool.ALIAS()", json!([])),
        ] {
            let written = spelled_with(source, alias);
            assert_eq!(outcome(&written), Ok(expected), "{written}");
        }
    }
}

#[test]
fn a_standing_copy_reads_its_name_on_each_evaluation() {
    for alias in ALIASES {
        let source = format!("xs = [1, 2]\nys = xs.{alias}()\nxs = \"abc\"");
        assert_eq!(
            failure(&source),
            (
                ErrorKind::Type,
                format!("abc.{alias} is not a function"),
                Some(Position::new(3, 1))
            )
        );
        assert_eq!(
            outcome(&format!(
                "xs = [1, 2]\nys = xs.{alias}()\ntry: xs = \"abc\" catch: [xs, ys]"
            )),
            Ok(json!([[1, 2], [1, 2]]))
        );
        assert_eq!(
            outcome("xs = [1, 2]\nys = xs.slice()\nxs = \"abc\"\nys"),
            Ok(json!("abc"))
        );
        assert_eq!(
            failure(&format!("xs = [1, 2]\nys = xs.{alias}()\nxs = 5")),
            (
                ErrorKind::Type,
                format!("number.{alias} is not a function"),
                Some(Position::new(3, 1))
            )
        );
        assert_eq!(
            outcome(&format!(
                "xs = [1, 2]\nys = xs.{alias}()\nxs = {{{alias}: () -> 7}}\nys"
            )),
            Ok(json!(7))
        );
        assert_eq!(
            outcome(&format!(
                "xs = [1, 2]\nys = xs.{alias}()\nxs = {{a: 1}}\nys"
            )),
            Ok(json!(null))
        );
        assert_eq!(
            outcome(&format!("xs = [1, 2]\nys = xs.{alias}()\nxs = null\nys")),
            Ok(json!(null))
        );
    }
}

#[test]
fn errors_name_the_call_and_other_receivers_keep_their_errors() {
    for alias in ALIASES {
        assert_eq!(
            failure(&format!("xs = [1, 2]\nxs.{alias}()(1)")),
            (
                ErrorKind::Type,
                format!("xs.{alias}() is not a function"),
                Some(Position::new(2, 1))
            )
        );
        assert_eq!(
            failure("xs = [1, 2]\nxs.slice()(1)"),
            (
                ErrorKind::Type,
                "xs.slice() is not a function".to_string(),
                Some(Position::new(2, 1))
            )
        );
        for (receiver, label) in [
            ("\"ab\"", "ab."),
            ("text", "swift."),
            ("(5)", "number."),
            ("true", "boolean."),
            ("f", "function."),
            ("d", "Date."),
            ("/ab/", ""),
            ("Math", "Math."),
            ("Number", "Number."),
            ("String", "String."),
            ("Date", "Date."),
            ("o", "obj:0."),
        ] {
            let source = format!(
                "text = \"swift\"\nf = x -> x\nd = Date(0)\no = {{{alias}: 5}}\n{receiver}.{alias}()"
            );
            assert_eq!(
                failure(&source),
                (
                    ErrorKind::Type,
                    format!("{label}{alias} is not a function"),
                    Some(Position::new(5, 1))
                ),
                "{source}"
            );
        }
        for name in [
            "Boolean", "Class", "Object", "List", "Function", "JSON", "RegExp",
        ] {
            assert_eq!(
                failure(&format!("{name}.{alias}()")),
                (
                    ErrorKind::Reference,
                    format!("{name} is not defined"),
                    Some(Position::new(1, 1))
                )
            );
        }
        assert_eq!(
            failure(&format!("{alias}([1, 2])")),
            (
                ErrorKind::Reference,
                format!("{alias} is not defined"),
                Some(Position::new(1, 1))
            )
        );
        assert_eq!(
            failure(&format!("xs = [1, 2]\nxs.{alias} = 1")),
            (
                ErrorKind::Type,
                format!("Cannot assign '{alias}' on list"),
                Some(Position::new(2, 1))
            )
        );
    }
    for name in [
        "Copy",
        "COPY",
        "ToList",
        "tolist",
        "to_list",
        "toVec",
        "Clone",
        "toMutableList",
        "toArray",
        "dup",
        "cloned",
        "to_owned",
        "deepcopy",
        "copyOf",
    ] {
        for (receiver, label) in [("[3]", "[3]"), ("xs", "xs"), ("Item", "Item")] {
            let source = format!("xs = [1]\nclass Item\nItem()\n{receiver}.{name}()");
            assert_eq!(
                failure(&source),
                (
                    ErrorKind::Type,
                    format!("{label}.{name} is not a function"),
                    Some(Position::new(4, 1))
                ),
                "{source}"
            );
        }
    }
}

#[test]
fn only_calls_on_lists_and_populations_change() {
    for (source, expected) in [
        ("xs = [1, 2]\ntypeof xs.copy", Ok(json!("undefined"))),
        ("xs = [1, 2]\nxs.copy", Ok(json!(null))),
        ("xs = [1, 2]\nf = xs.clone\nf", Ok(json!(null))),
        ("xs = [1, 2]\ndelete xs.to_vec\nxs", Ok(json!([1, 2]))),
        ("class Item\nItem()\nItem.toList", Ok(json!(null))),
        ("o = {copy: n -> n + 1}\no.copy(2)", Ok(json!(3))),
        ("o = {toList: 5}\no.toList", Ok(json!(5))),
        ("o = {a: 1}\no.copy()", Ok(json!(null))),
        ("o = {a: 1}\no.clone()", Ok(json!(null))),
        ("class T:\n    def copy() => 7\nT().copy()", Ok(json!(7))),
        ("class C\nc = C(to_vec=1)\nc.to_vec", Ok(json!(1))),
        ("class A\na = A()\na.copy()", Ok(json!(null))),
        (
            "class A\nA(points=[1])\n$A.saved = $A.copy()\nA.map(a -> a.saved)",
            Ok(json!([null])),
        ),
        (
            "marks = []\nx = null\nx.copy(marks.push(1))\nx.toList(marks.push(2))\nmarks.length",
            Ok(json!(0)),
        ),
        ("undefined.clone()", Ok(json!(null))),
        ("copy = 3\ncopy + 1", Ok(json!(4))),
        ("def clone(x) => x * 2\nclone(4)", Ok(json!(8))),
        ("toList = [1]\ntoList.copy()", Ok(json!([1]))),
        ("x = 1\nx is copy", Ok(json!("copy"))),
        ("x = 1\nx is to_vec", Ok(json!("to_vec"))),
        (
            "xs = [1, 2, 3]\ncopy of xs",
            Err("SyntaxError: Unexpected keyword 'of' (line 2, column 9)"),
        ),
        (
            "xs = [1, 2, 3]\nxs |> copy",
            Err("TypeError: copy is not an operation"),
        ),
        (
            "\"ab\".copy()",
            Err("TypeError: ab.copy is not a function (line 1, column 1)"),
        ),
        (
            "n = 5\nn.clone()",
            Err("TypeError: number.clone is not a function (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nxs?.copy()",
            Err("SyntaxError: Unexpected '.' (line 2, column 5)"),
        ),
        ("xs = [1, 2, 3]\nxs.slice(1)", Ok(json!([2, 3]))),
        ("xs = [1, 2, 2]\nxs.distinct()", Ok(json!([1, 2]))),
        (
            "xs = [1, 2, 3]\n[xs.reverse(), xs.reversed()]",
            Ok(json!([[3, 2, 1], [3, 2, 1]])),
        ),
    ] {
        assert_eq!(
            outcome(source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    assert_eq!(
        tokenize("copy toList to_vec clone")
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect::<Vec<_>>(),
        vec![
            Token::Identifier("copy".to_string()),
            Token::Identifier("toList".to_string()),
            Token::Identifier("to_vec".to_string()),
            Token::Identifier("clone".to_string()),
            Token::Eof,
        ]
    );
}

#[test]
fn calls_render_as_written_and_read_back_as_the_same_tree() {
    let templates = [
        "t = xs.ALIAS()",
        "t = xs.ALIAS(1, limit)",
        "t = Item.ALIAS()",
        "if xs.ALIAS().length > 1: flag = 1",
        "$C.r = $C.xs.ALIAS()",
        "f(xs.ALIAS(), [ys.ALIAS()])",
        "t = xs.ALIAS().map(x -> x)",
        "t = xs.ALIAS()[0]",
    ];
    let reads_back = [
        "t = xs.ALIAS()",
        "t = xs.ALIAS(1, limit)",
        "t = Item.ALIAS()",
        "$C.r = $C.xs.ALIAS()",
        "f(xs.ALIAS(), [ys.ALIAS()])",
        "t = xs.ALIAS()[0]",
    ];
    for alias in ALIASES {
        let mut read_back: Vec<&str> = Vec::new();
        for template in templates {
            let written = tree(&spelled_with(template, alias));
            let spelled = tree(&spelled_with(template, "slice"));
            let rendered = generate_all(&written);
            assert_eq!(respelled(&rendered), generate_all(&spelled), "{template}");
            assert!(rendered.contains(&format!(".{alias}(")), "{rendered}");
            let original_reads_back = parse(&generate_all(&spelled)).ok() == Some(spelled);
            if original_reads_back {
                assert_eq!(tree(&rendered), written, "{rendered}");
                read_back.push(template);
            }
        }
        assert_eq!(read_back, reads_back, "{alias}");
        let statements = tree(&format!("xs.{alias}(n)"));
        let [Stmt::Expression(Expr::Call { callee, arguments })] = statements.as_slice() else {
            panic!("{alias} parses as one call");
        };
        let Expr::Member { object, property } = callee.as_ref() else {
            panic!("{alias} is a member call");
        };
        assert_eq!(**object, Expr::Identifier("xs".to_string()));
        assert_eq!(property, alias);
        assert_eq!(arguments.as_slice(), [Expr::Identifier("n".to_string())]);
    }
}

#[test]
fn the_caller_programs_read_as_designed() {
    for (written, longhand) in [
        ("xs = [1, 2, 3]\nxs.copy()", "xs = [1, 2, 3]\nxs.slice()"),
        ("xs = [1, 2, 3]\nxs.toList()", "xs = [1, 2, 3]\nxs.slice()"),
        ("xs = [1, 2, 3]\nxs.to_vec()", "xs = [1, 2, 3]\nxs.slice()"),
        ("xs = [1, 2, 3]\nxs.clone()", "xs = [1, 2, 3]\nxs.slice()"),
        (
            "class Item\nItem(v=1)\nItem(v=2)\nItem.copy().map(i -> i.v)",
            "class Item\nItem(v=1)\nItem(v=2)\nItem.slice().map(i -> i.v)",
        ),
        (
            "xs = [1, 2]\nys = xs.copy()\nxs.push(3)\nys",
            "xs = [1, 2]\nys = xs.slice()\nxs.push(3)\nys",
        ),
        (
            "xs = [1, 2]\nys := xs.toList()\nxs.push(3)\n[ys, xs]",
            "xs = [1, 2]\nys := xs.slice()\nxs.push(3)\n[ys, xs]",
        ),
        (
            "xs = [[1], [2]]\nys = xs.to_vec()\n[ys[0] == xs[0], ys.length]",
            "xs = [[1], [2]]\nys = xs.slice()\n[ys[0] == xs[0], ys.length]",
        ),
        ("xs = []\nxs.clone()", "xs = []\nxs.slice()"),
        (
            "class Track\n$Track.saved = $Track.points.copy()\nt = Track(points=[1, 2])\nt.saved",
            "class Track\n$Track.saved = $Track.points.slice()\nt = Track(points=[1, 2])\nt.saved",
        ),
        (
            "xs = [3, 1, 2]\nys = xs.copy()\nys.sort()\n[xs, ys]",
            "xs = [3, 1, 2]\nys = xs.slice()\nys.sort()\n[xs, ys]",
        ),
        ("xs = [1, 2, 3]\nxs.copy(1)", "xs = [1, 2, 3]\nxs.slice()"),
    ] {
        assert!(alias_calls(written) > 0, "{written}");
        assert_eq!(outcome(written), outcome(longhand), "{written}");
    }
    for (source, expected) in [
        ("o = {a: 1}\no.copy()", Ok(json!(null))),
        ("o = {a: 1}\no.clone()", Ok(json!(null))),
        (
            "s = \"ab\"\ns.copy()",
            Err("TypeError: ab.copy is not a function (line 2, column 1)"),
        ),
        ("xs = null\nxs.toList()", Ok(json!(null))),
        ("xs = [1, 2]\nxs.copy", Ok(json!(null))),
        (
            "xs = [1, 2]\nxs.to_vec(missing)",
            Err("ReferenceError: missing is not defined (line 2, column 1)"),
        ),
        (
            "n = 5\nn.clone()",
            Err("TypeError: number.clone is not a function (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nxs.copy()(1)",
            Err("TypeError: xs.copy() is not a function (line 2, column 1)"),
        ),
        ("class A\na = A()\na.copy()", Ok(json!(null))),
        (
            "xs = [1, 2]\nxs.Copy()",
            Err("TypeError: xs.Copy is not a function (line 2, column 1)"),
        ),
        ("copy = 3\ncopy + 1", Ok(json!(4))),
        ("def clone(x):\n  return x * 2\nclone(4)", Ok(json!(8))),
        ("o = {toList: 5}\no.toList", Ok(json!(5))),
        ("x is copy\nx", Ok(json!("copy"))),
        (
            "copy([1, 2])",
            Err("ReferenceError: copy is not defined (line 1, column 1)"),
        ),
        ("o = {copy: (n) -> n + 1}\no.copy(2)", Ok(json!(3))),
        ("class C\nc = C(to_vec=1)\nc.to_vec", Ok(json!(1))),
    ] {
        assert_eq!(
            outcome(source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
}

#[test]
fn the_public_runtime_returns_the_copy() {
    let mut runtime = Runtime::new();
    for alias in ALIASES {
        assert_eq!(
            runtime.run(&format!("[3, 1, 2].{alias}()")).unwrap(),
            Value::List(vec![
                Value::Number(3.0),
                Value::Number(1.0),
                Value::Number(2.0)
            ])
        );
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-list-copy-aliases-{label}-{}.nuc",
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
    let program = "moves = [\"e4\", \"e5\"]\nlog = moves.clone()\nopening = moves.value.copy()\nmoves.push(\"Nf3\")\nclass Seat\nSeat(row=1)\nseats = Seat.to_vec()\nSeat(row=2)\n[log, opening, seats.length, moves.toList(9)]";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "e4,e5,Nf3,e4,e5,2,e4,e5,Nf3\n"),
            (
                &["--json"][..],
                "[[\"e4\",\"e5\",\"Nf3\"],[\"e4\",\"e5\"],2.0,[\"e4\",\"e5\",\"Nf3\"]]\n",
            ),
        ] {
            let written = file.run(&program.replace('\n', newline), options);
            let spelled = file.run(&sliced(program).replace('\n', newline), options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, spelled.stdout, "{options:?}");
            assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
        }
    }
    let standing =
        "queue = [3, 1, 2]\nflag = 0\nif queue.copy().length > 3: flag = 1\nqueue.push(5)\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        let spelled = file.run(&respelled(standing), options);
        assert!(written.status.success(), "{options:?} {written:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(graph.contains("if(queue.copy().length>3) [if]"), "{graph}");
        assert_eq!(
            respelled(&graph),
            String::from_utf8(spelled.stdout).unwrap()
        );
    }
    let failed = file.run("xs = [1]\nxs.copy()(1)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: xs.copy() is not a function (line 2, column 1)\n"
    );
    let session = "xs = [3, 1]\nys = xs.copy()\nxs.push(2)\nys\nbefore := xs.toList()\nxs.push(9)\nbefore\nclass Seat\nSeat(row=1)\nSeat.clone().length\nxs.to_vec(missing)\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let spelled = repl(&respelled(session).replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, spelled.stdout, "{options:?}");
            assert_eq!(output.stderr, spelled.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[3.0,1.0,2.0]\n"
            } else {
                "3,1,2\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "ReferenceError: missing is not defined (line 1, column 1)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.193.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-193-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(alias_calls(&record.code) > 0, "{}", record.id);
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
                source: sliced(&record.code),
                expected: record.returns.clone(),
            },
            count,
        );
        assert_eq!(written, spelled, "{}", record.id);
    }
    assert_eq!(calls, 12);
}

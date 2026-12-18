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
    "Nucleoid finds the warm span of readings with the Kotlin names indexOfFirst indexOfLast subList and joinToString",
    "Nucleoid finds the waiting jobs of a class with the Kotlin list names and follows new and changed jobs",
    "Nucleoid uses the Kotlin list names in a class level rule and a function and rolls back a predicate that is not a function",
];
const REFERENCE_TITLE: &str = "Nucleoid keeps scores live with the Kotlin names subList joinToString indexOfFirst and indexOfLast";
const README_TITLE: &str =
    "Kotlin list names keep a delivery route's next stop and its next legs live";
const EXAMPLES_TITLE: &str =
    "Kotlin list names keep a print queue's first big job and the documents before it live";

const ALIASES: [(&str, &str); 4] = [
    ("indexOfFirst", "findIndex"),
    ("indexOfLast", "findLastIndex"),
    ("joinToString", "join"),
    ("subList", "slice"),
];

const UNMAPPED: &str = "Unmapped";

const SETUP: &str = "xs = [3, 1, 4, 1, 5]\nbox = {xs: [5, 4, 5]}\nnested = [[1, 2], [3]]\nwords = [\"b\", \"a\", \"b\"]\nitems = [{v: 3}, {v: 1}]\ncsv = \"a,b,a\"\nclass Item(v): this.v = v\nItem(4)\nItem(2)\nItem(4)\nkind = Item\nclass Empty\nclass Base\nclass Part extends Base\nPart(v=6)\nlimit = 1\ndef pick() => [7, 8, 7]\n";

const SETUP_LINES: usize = 17;

const RECEIVERS: [(&str, &str); 19] = [
    ("[3, 1, 4, 1]", "[3, 1, 4, 1]"),
    ("xs", "xs"),
    ("box.xs", "box.xs"),
    ("nested", "nested"),
    ("words", "words"),
    ("items", "items"),
    ("xs.value", "xs.value"),
    ("xs[1:]", "xs[1:]"),
    ("(1..=4)", "(1..=4)"),
    ("[]", "[]"),
    ("pick()", "pick()"),
    ("csv.split(\",\")", "csv.split(\",\")"),
    ("xs.subList(1, 4)", "xs.slice(1, 4)"),
    ("Item", "Item"),
    ("kind", "kind"),
    ("Empty", "Empty"),
    ("Base", "Base"),
    ("Part", "Part"),
    ("Item.subList(0, 2)", "Item.slice(0, 2)"),
];

const ARGUMENTS: [&str; 14] = [
    "",
    "x -> x",
    "x -> x > 2",
    "3",
    "\"-\"",
    "null",
    "[3]",
    "1, 3",
    "-2, 9",
    "\"a\", \"b\"",
    "3, 0, 2",
    "x -> x > 1, 9",
    "limit",
    "separator = \"+\"",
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

const CONTEXTS: [&str; 5] = [
    "CALL",
    "t = CALL\nt",
    "def f() => CALL\nf()",
    "r = [CALL, true ? CALL : 0]\nr",
    "t = CALL\nxs.push(0)\nbox.xs.push(-9)\nItem(0)\nPart(v=1)\nlimit = 3\nt",
];

const EXCLUDED: [&str; 31] = [
    "take",
    "drop",
    "takeLast",
    "dropLast",
    "elementAt",
    "getOrNull",
    "get",
    "firstOrNull",
    "lastOrNull",
    "none",
    "filterNot",
    "fold",
    "forEach",
    "joinTo",
    "toMutableList",
    "sortedBy",
    "flatten",
    "chunked",
    "windowed",
    "substring",
    "subSequence",
    "IndexOfFirst",
    "indexoffirst",
    "index_of_first",
    "IndexOfLast",
    "JoinToString",
    "jointostring",
    "sublist",
    "SubList",
    "sub_list",
    "SUBLIST",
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
        .map(|(alias, _)| {
            written
                .matches(&format!("property: {alias:?} }}, arguments: "))
                .count()
        })
        .sum()
}

fn split_arguments(text: &str) -> (Vec<String>, &str) {
    let mut depth = 0_usize;
    let mut quoted = false;
    let mut arguments = Vec::new();
    let mut current = String::new();
    let mut end = text.len();
    for (index, character) in text.char_indices() {
        match character {
            _ if quoted => quoted = character != '"',
            ')' | ']' | '}' if depth == 0 => {
                end = index;
                break;
            }
            ',' if depth == 0 => {
                arguments.push(current.trim().to_string());
                current.clear();
                continue;
            }
            '"' => quoted = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        current.push(character);
    }
    if !current.trim().is_empty() {
        arguments.push(current.trim().to_string());
    }
    (arguments, &text[end..])
}

fn written_arguments(arguments: &str) -> usize {
    split_arguments(arguments).0.len()
}

fn arity(alias: &str) -> Option<usize> {
    match alias {
        "joinToString" => Some(1),
        "subList" => Some(2),
        _ => None,
    }
}

fn maps(alias: &str, arguments: &str) -> bool {
    arity(alias).is_none_or(|count| written_arguments(arguments) == count)
}

fn call_and_twin(
    (receiver, spelled_receiver): (&str, &str),
    (alias, spelling): (&str, &str),
    argument: &str,
) -> (String, String) {
    let twin = if maps(alias, argument) {
        spelling
    } else {
        UNMAPPED
    };
    (
        format!("{receiver}.{alias}({argument})"),
        format!("{spelled_receiver}.{twin}({argument})"),
    )
}

fn restored(message: &str, alias: &str) -> String {
    message.replace(
        &format!(".{UNMAPPED} is not a function"),
        &format!(".{alias} is not a function"),
    )
}

fn spelled_with(template: &str, name: &str) -> String {
    template.replace("ALIAS", name)
}

fn respelled(source: &str) -> String {
    let mut spelled = source.to_string();
    for (alias, spelling) in ALIASES {
        let call = format!(".{alias}(");
        let mut result = String::new();
        let mut rest = spelled.as_str();
        while let Some(at) = rest.find(&call) {
            let inside = &rest[at + call.len()..];
            result.push_str(&rest[..at]);
            result.push('.');
            result.push_str(if maps(alias, inside) { spelling } else { alias });
            result.push('(');
            rest = inside;
        }
        result.push_str(rest);
        spelled = result;
    }
    spelled
}

fn split_call(rest: &str) -> (Vec<String>, &str) {
    let (arguments, closing) = split_arguments(rest);
    let after = closing
        .strip_prefix(')')
        .unwrap_or_else(|| panic!("{rest} closes its call"));
    (arguments, after)
}

fn confusions(alias: &str, arguments: &[String]) -> Vec<String> {
    match (alias, arguments) {
        ("indexOfFirst", _) => vec![format!("findLastIndex({})", arguments.join(", "))],
        ("indexOfLast", _) => vec![format!("findIndex({})", arguments.join(", "))],
        ("joinToString", [_]) => vec!["join()".to_string()],
        ("subList", [from, to]) => vec![
            format!("slice({from})"),
            format!("slice({to}, {from})"),
            format!("slice({from}, ({to}) + 1)"),
        ],
        _ => panic!("{alias} takes {} arguments here", arguments.len()),
    }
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

fn gives_as_spelled(source: &str, spelled: &str, expected: serde_json::Value) {
    let result = outcome(source);
    assert_eq!(result, Ok(expected), "{source}");
    assert_eq!(result, outcome(spelled), "{source}");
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
        assert_eq!(alias_calls(&longhand), 0, "{longhand}");
        assert_eq!(
            outcome_in(&mut written, step).map_err(|error| respelled(&error)),
            outcome_in(&mut spelled, &longhand),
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
    let own: Vec<common::Case> = own_titles().map(own_case).collect();
    for ((alias, _), expected) in ALIASES.into_iter().zip([6, 6, 6, 5]) {
        let call = format!(".{alias}(");
        let called = own
            .iter()
            .filter(|case| case.source.contains(&call))
            .count();
        assert_eq!(called, expected, "{alias}");
    }
    for form in [
        "readings.subList(firstWarm, lastWarm + 1)",
        "readings = [21, 19, 14, 22, 30, 12]",
        "Job.map(j -> j.name).joinToString(\", \")",
        "Job.find(j -> !j.ready).ready = true",
        "Job(name=\"ship\", ready=false)",
        "Job.subList(1, 3)",
        "$Train.late = $Train.stops.indexOfFirst(slow)",
        "def route(train): return train.stops.map(s -> s.name).joinToString(\" > \")",
        "t.stops.push(",
        "try: slow = 4 catch:",
        "\"TypeError: findIndex expects a function\"",
        "scores.subList(1, 4).joinToString(\" \")",
        "route.map(r -> r.stop).subList(next, next + 2).joinToString(\" > \")",
        "Print.map(p -> p.doc).subList(0, big).joinToString(\", \")",
    ] {
        assert!(own.iter().any(|case| case.source.contains(form)), "{form}");
    }
    assert!(
        own.iter().any(|case| case
            .expected
            .as_deref()
            .is_some_and(|value| value.starts_with("[-1,"))),
        "a search without a match gives -1"
    );
    assert_eq!(written, 6);
    assert_eq!(calls, 24);
    assert_eq!(assertions, 8);
    assert_eq!(cases, 1671);
}

#[test]
fn the_audit_finds_every_alias_call_and_nothing_else() {
    for source in [
        "xs.indexOfFirst(x -> x)",
        "Item.indexOfLast(i -> i)",
        "f(x).joinToString(1)",
        "$C.xs.subList(0, 1)",
        "[1].joinToString()",
        "[1].subList(1)",
        "xs.subList(0, 1, 2)",
        "`${xs.indexOfLast(x -> x)} last`",
        "f\"{xs.indexOfFirst(x -> x)} at\"",
        "t = c ? xs.subList(0, 1) : []",
        "xs.map(x -> x.joinToString(\"-\"))",
        "class B:\n    def subList(a, b) => 1\nB().subList(0, 1)",
        "o = {indexOfFirst: () => 1}\no.indexOfFirst()",
        "xs.subList\nys.joinToString(\"-\")",
        "xs.indexOfFirst { it > 1 }\nys.indexOfLast(f)",
    ] {
        assert!(alias_calls(source) > 0, "{source}");
    }
    for source in [
        "xs.findIndex(x -> x)",
        "xs.subList",
        "xs.indexOfFirst { it > 1 }",
        "subList(xs)",
        "subList = xs.slice(0, 1)",
        "\"xs.subList(0, 1)\"",
        "# xs.joinToString(\"-\")\nx = 1",
        "xs.IndexOfFirst(x -> x)",
        "xs.sublist(0, 1)",
        "xs.SubList(0, 1)",
        "xs.index_of_first(x -> x)",
        "xs.JoinToString(\"-\")",
        "xs.joinTo(\"-\")",
        "xs.indexOf(1)",
        "xs.FindIndex(x -> x)",
        "x is subList",
        "record = {joinToString: 1}\nrecord.joinToString",
        "class B:\n    def indexOfLast() => 1",
    ] {
        assert_eq!(alias_calls(source), 0, "{source}");
    }
    assert_eq!(
        alias_calls(
            "[a.indexOfFirst(f), b.joinToString(\"-\"), c.subList(1), d.subList(0, 1), e.findIndex(k)]"
        ),
        4
    );
    assert_eq!(
        respelled(
            "xs.joinToString()\nxs.joinToString(\"a, b\")\nxs.joinToString(f(1, 2))\nxs.joinToString(\"-\", \"[\")\nxs.joinToString(\"-\",)\nxs.subList(1)\nxs.subList(1, 2)\nxs.subList(f(1, 2), [3, 4])\nxs.subList(1, 2, 3)\nxs.subList(1, 2,)\nxs.indexOfFirst(1, 2)\nxs.indexOfLast()"
        ),
        "xs.joinToString()\nxs.join(\"a, b\")\nxs.join(f(1, 2))\nxs.joinToString(\"-\", \"[\")\nxs.join(\"-\",)\nxs.subList(1)\nxs.slice(1, 2)\nxs.slice(f(1, 2), [3, 4])\nxs.subList(1, 2, 3)\nxs.slice(1, 2,)\nxs.findIndex(1, 2)\nxs.findLastIndex()"
    );
    let (arguments, rest) = split_call("a, f(b, c), \"d, e\", [1, 2]) + 1");
    assert_eq!(arguments, ["a", "f(b, c)", "\"d, e\"", "[1, 2]"]);
    assert_eq!(rest, " + 1");
    assert_eq!(
        confusions("subList", &["a".to_string(), "b + 1".to_string()]),
        ["slice(a)", "slice(b + 1, a)", "slice(a, (b + 1) + 1)"]
    );
}

#[test]
fn every_new_case_gives_what_its_accepted_spelling_gives() {
    let mut rewrites = 0;
    for title in own_titles() {
        let case = own_case(title);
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
            run_checked(&case, assertions.len()),
            run_checked(&original, assertions.len()),
            "{title}"
        );
    }
    assert_eq!(rewrites, 24);
}

#[test]
fn every_alias_call_of_the_new_cases_is_told_from_its_likely_confusions() {
    let mut separated = 0;
    let mut calls = 0;
    for title in own_titles() {
        let case = own_case(title);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        let case_calls = alias_calls(&case.source);
        for (alias, _) in ALIASES {
            let call = format!(".{alias}(");
            for (at, _) in case.source.match_indices(&call) {
                let (arguments, rest) = split_call(&case.source[at + call.len()..]);
                calls += 1;
                for confused in confusions(alias, &arguments) {
                    let source = format!("{}.{confused}{rest}", &case.source[..at]);
                    assert_eq!(
                        alias_calls(&source) + 1,
                        case_calls,
                        "{title}: {alias} read as {confused} at {at}"
                    );
                    let mutant = common::Case {
                        title: title.to_string(),
                        source,
                        expected: case.expected.clone(),
                    };
                    let mut runtime = Runtime::new();
                    assert!(
                        common::check_with_count(&mut runtime, &mutant, count).is_err(),
                        "{title}: {alias} read as {confused} at {at} still passes"
                    );
                    separated += 1;
                }
            }
        }
    }
    assert_eq!(calls, 24);
    assert_eq!(separated, 34);
}

#[test]
fn the_new_cases_stand_after_nuc_213_and_before_nuc_195() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid uses the C# List names in a class level rule and a function and rolls back a predicate that is not a function",
            "Nucleoid numbers instances with the index of a repeat loop and links each to the one before",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid keeps readings live with the C# List names FindAll Exists FindIndex IndexOf and LastIndexOf",
            "Nucleoid builds linked steps with an indexed repeat loop and keeps the last index",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "C# List names keep a playlist's short tracks live and find its last short one",
            "An indexed repeat loop pairs every player with each one listed before",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "C# List names keep a hotel's free rooms live and book the last one",
            "An indexed repeat loop pairs each closing bracket with its opening one",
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
        .split_once("### Kotlin list method aliases\n\n```\n")
        .expect("the language reference documents the Kotlin list aliases");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[\"4 8 30\",0]"));
    for line in [
        "items.indexOfFirst(f)  indexOfLast(f)  Kotlin spellings: exactly items.findIndex(f), items.findLastIndex(f) (NUC 214)",
        "items.joinToString(sep)                Kotlin spelling: exactly items.join(sep), with one argument only (NUC 214)",
        "items.subList(from, to)                Kotlin and Java spelling: exactly items.slice(from, to), with two arguments only (NUC 214)",
        "the Kotlin list aliases `indexOfFirst` and `indexOfLast` of `findIndex` and `findLastIndex`, `joinToString` of `join` with one argument and `subList` of `slice` with two arguments ([NUC 214](nuc-0214.md))",
        "[root contract](../nucleoid.spec.md#kotlin-list-method-aliases)",
        "[NUC 214](nuc-0214.md) adds four methods of Kotlin's `List` to lists and",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let list = reference.find("\n### C# List method aliases\n").unwrap();
    let kotlin = reference
        .find("\n### Kotlin list method aliases\n")
        .unwrap();
    let padding = reference.find("\n### Reactive string padding\n").unwrap();
    assert!(list < kotlin && kotlin < padding);
    for (document, link) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 214](docs/nuc-0214.md)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 214](nuc-0214.md)",
        ),
    ] {
        let document = document.replace("\r\n", "\n");
        assert!(document.contains(link), "{link}");
        let list = document.find("\n## C# List method aliases\n").unwrap();
        let kotlin = document.find("\n## Kotlin list method aliases\n").unwrap();
        let loops = document.find("\n## Indexed repeat loops\n").unwrap();
        assert!(list < kotlin && kotlin < loops, "{link}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let list = specification.find("\n## C# List method aliases\n").unwrap();
    let padding = specification
        .find("\n## Reactive string padding\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Kotlin list method aliases\n")
        .expect("the specification states the Kotlin list aliases");
    assert!(list < before.len() && before.len() < padding);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 214](docs/nuc-0214.md)",
        "`TypeError(\"xs.joinToString is not a function\")`",
        "`TypeError(\"xs.subList is not a function\")`",
        "`TypeError(\"findIndex expects a function\")`",
        "`TypeError(\"findLastIndex expects a function\")`",
        "`TypeError(\"abc.subList is not a function\")`",
        "`next = xs.indexOfFirst(function())`",
        "`tests/kotlin_list_aliases.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

fn agreed_outcome(
    written: &mut Runtime,
    longhand: &mut Runtime,
    alias: &str,
    program: &str,
    twin: &str,
) -> Result<serde_json::Value, String> {
    let result = outcome_in(written, program).map_err(|error| respelled(&error));
    assert_eq!(
        result,
        outcome_in(longhand, twin).map_err(|error| restored(&error, alias)),
        "{program}"
    );
    result
}

fn same_outcome(context: &str, alias: &str, call: &str, twin: &str) -> bool {
    let written = format!("{SETUP}{}", context.replace("CALL", call));
    let longhand = format!("{SETUP}{}", context.replace("CALL", twin));
    assert!(alias_calls(&written) > 0, "{written}");
    assert_eq!(alias_calls(&longhand), 0, "{longhand}");
    agreed_outcome(
        &mut Runtime::new(),
        &mut Runtime::new(),
        alias,
        &written,
        &longhand,
    )
    .is_ok()
}

#[test]
fn each_alias_runs_as_its_accepted_spelling_over_the_grid() {
    let mut programs = 0;
    let mut results = 0;
    for receivers in RECEIVERS {
        for context in CONTEXTS {
            for names in ALIASES {
                for argument in ARGUMENTS {
                    let (call, twin) = call_and_twin(receivers, names, argument);
                    results += usize::from(same_outcome(context, names.0, &call, &twin));
                    programs += 1;
                }
                for (argument, _, _) in RAISING_ARGUMENTS {
                    let (call, twin) = call_and_twin(receivers, names, argument);
                    assert!(!same_outcome(context, names.0, &call, &twin), "{call}");
                    programs += 1;
                }
            }
        }
    }
    assert_eq!(programs, 19 * 5 * 4 * 17);
    assert_eq!(results, GRID_RESULTS);
}

const GRID_RESULTS: usize = 1710;

#[test]
fn join_to_string_and_sub_list_map_by_the_arguments_written() {
    for (source, expected) in [
        (
            "xs = [3, 1, 4, 1, 5]\n[xs.joinToString(\"-\"), xs.joinToString(\", \"), xs.joinToString(\"\")]",
            json!(["3-1-4-1-5", "3, 1, 4, 1, 5", "31415"]),
        ),
        (
            "xs = [3, 1, 4, 1, 5]\n[xs.subList(1, 3), xs.subList(-2, 5), xs.subList(3, 1), xs.subList(3, 9), xs.subList(0, 5)]",
            json!([[1, 4], [1, 5], [], [1, 5], [3, 1, 4, 1, 5]]),
        ),
        (
            "xs = [3, 1]\n[xs.joinToString(\"-\",), xs.subList(0, 1,)]",
            json!(["3-1", [3]]),
        ),
        (
            "xs = [null, 1, [2, 3], \"a\", true, 1.5]\nxs.joinToString(\"-\")",
            json!("null-1-2,3-a-true-1.5"),
        ),
        (
            "xs = [3, 1]\n[xs.joinToString(5), xs.joinToString(null), xs.joinToString(true), xs.joinToString(undefined)]",
            json!(["351", "3null1", "3true1", "3null1"]),
        ),
        (
            "xs = [3, 1, 4]\n[xs.subList(\"a\", \"b\"), xs.subList(1.5, 2.5), xs.subList(null, 2), xs.subList(1, null)]",
            json!([[], [1], [3, 1], []]),
        ),
        (
            "xs = [3, 1, 4]\n[xs.joinToString(separator = \"+\"), separator, xs.joinToString(prefix = \"[\")]",
            json!(["3+1+4", "+", "3[1[4"]),
        ),
        (
            "xs = [3, 1, 4]\n[xs.subList(fromIndex = 1, toIndex = 3), fromIndex, toIndex]",
            json!([[1, 4], 1, 3]),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\n[Item.map(i -> i.v).joinToString(\"+\"), Item.subList(1, 2).length, Item.subList(0, 9).length]",
            json!(["1+2", 1, 2]),
        ),
        (
            "class Empty\n[Empty.joinToString(\"-\"), Empty.subList(0, 1), [].joinToString(\"-\"), [].subList(0, 1)]",
            json!(["", [], "", []]),
        ),
    ] {
        gives_as_spelled(source, &respelled(source), expected);
    }
    for (call, label) in [
        ("xs.joinToString()", "xs.joinToString"),
        ("xs.joinToString(\"-\", \"[\")", "xs.joinToString"),
        ("xs.joinToString(\"-\", \"[\", \"]\")", "xs.joinToString"),
        (
            "xs.joinToString(\"a\", \"b\", \"c\", 4, \"e\")",
            "xs.joinToString",
        ),
        (
            "xs.joinToString(separator = \"-\", prefix = \"[\")",
            "xs.joinToString",
        ),
        ("xs.subList()", "xs.subList"),
        ("xs.subList(1)", "xs.subList"),
        ("xs.subList(0, 1, 2)", "xs.subList"),
        ("[3, 1, 4].subList(1)", "[3,1,4].subList"),
        ("xs.value.joinToString()", "xs.value.joinToString"),
        ("Item.joinToString()", "Item.joinToString"),
        ("Item.subList(0)", "Item.subList"),
        ("Empty.subList(0, 1, 2)", "Empty.subList"),
        ("Empty.joinToString(\"-\", \"[\")", "Empty.joinToString"),
    ] {
        let source = format!("xs = [3, 1, 4, 1]\nclass Item\nItem()\nclass Empty\n{call}");
        assert_eq!(
            failure(&source),
            raised(ErrorKind::Type, &format!("{label} is not a function"), 5),
            "{source}"
        );
        assert_eq!(
            outcome(&format!(
                "xs = [3, 1, 4, 1]\nclass Item\nItem()\nclass Empty\ntry: {call} catch: error"
            )),
            Ok(json!(format!("TypeError: {label} is not a function"))),
            "{call}"
        );
    }
    let mut mapped = 0;
    for (alias, count) in [("joinToString", 1), ("subList", 2)] {
        for argument in ARGUMENTS {
            let source = format!("limit = 1\nxs = [3, 1, 4, 1]\nxs.{alias}({argument})");
            if written_arguments(argument) == count {
                let result = outcome(&source);
                assert!(result.is_ok(), "{source}");
                assert_eq!(result, outcome(&respelled(&source)), "{source}");
                mapped += 1;
            } else {
                assert_eq!(
                    failure(&source),
                    raised(ErrorKind::Type, &format!("xs.{alias} is not a function"), 3),
                    "{source}"
                );
            }
        }
    }
    assert_eq!(mapped, 12);
}

#[test]
fn index_of_first_and_index_of_last_pass_their_arguments_through() {
    for (source, expected) in [
        (
            "xs = [3, 1, 4, 1, 5]\n[xs.indexOfFirst(x -> x > 3), xs.indexOfLast(x -> x > 3), xs.indexOfFirst(x -> x > 9), xs.indexOfLast(x -> x > 9)]",
            json!([2, 4, -1, -1]),
        ),
        (
            "xs = [3, 1, 4, 1]\n[xs.indexOfFirst(x -> x == 1, 3), xs.indexOfLast(x -> x == 1, 0, 9)]",
            json!([1, 3]),
        ),
        ("xs = [3, 1]\nxs.indexOfFirst(x -> x < 3,)", json!(1)),
        (
            "class Item\nItem(v=1)\nItem(v=5)\nItem(v=7)\n[Item.indexOfFirst(i -> i.v > 2), Item.indexOfLast(i -> i.v > 2)]",
            json!([1, 2]),
        ),
        (
            "class Empty\n[Empty.indexOfFirst(e -> e), Empty.indexOfLast(e -> e)]",
            json!([-1, -1]),
        ),
        (
            "xs = [5, 6]\n[xs.indexOfFirst((x, i) -> i == null), xs.indexOfLast((x, i) -> i == null)]",
            json!([0, 1]),
        ),
        (
            "xs = [3, 1, 4]\ndef big(x) => x > 2\n[xs.indexOfFirst(big), xs.indexOfLast(big)]",
            json!([0, 2]),
        ),
    ] {
        gives_as_spelled(source, &respelled(source), expected);
    }
    for (call, message) in [
        ("xs.indexOfFirst()", "findIndex expects a function"),
        ("xs.indexOfFirst(5)", "findIndex expects a function"),
        ("xs.indexOfFirst(2, x -> x)", "findIndex expects a function"),
        ("xs.indexOfLast()", "findLastIndex expects a function"),
        ("xs.indexOfLast(\"v\")", "findLastIndex expects a function"),
        (
            "xs.indexOfLast(null, x -> x)",
            "findLastIndex expects a function",
        ),
        ("[].indexOfFirst()", "findIndex expects a function"),
        ("Item.indexOfLast(1)", "findLastIndex expects a function"),
    ] {
        let source = format!("xs = [3, 1]\nclass Item\nItem()\n{call}");
        let error = failure(&source);
        assert_eq!(error, raised(ErrorKind::Type, message, 4), "{call}");
        assert_eq!(error, failure(&respelled(&source)), "{call}");
    }
}

#[test]
fn arguments_are_evaluated_once_in_order_after_the_receiver() {
    for (alias, _) in ALIASES {
        let (argument, logged) = if alias == "joinToString" {
            ("g(\"a\")", json!(["receiver", "a"]))
        } else {
            ("g(\"a\"), g(\"b\")", json!(["receiver", "a", "b"]))
        };
        assert_eq!(
            outcome(&format!(
                "log = []\ndef f():\n    log.push(\"receiver\")\n    return [1]\ndef g(name):\n    log.push(name)\n    return x -> x\nf().{alias}({argument})\nlog"
            )),
            Ok(logged),
            "{alias}"
        );
        for (argument, kind, message) in RAISING_ARGUMENTS {
            for receiver in ["xs", "Item", "[]", "Empty"] {
                let source = format!("{SETUP}{receiver}.{alias}({argument})");
                assert_eq!(
                    failure(&source),
                    raised(kind, message, SETUP_LINES + 1),
                    "{source}"
                );
            }
        }
        let source =
            format!("xs = [1, 2]\nlog = []\nxs.{alias}(log.push(1), missing, log.push(2))");
        assert_eq!(
            failure(&source),
            raised(ErrorKind::Reference, "missing is not defined", 3)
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
                raised(ErrorKind::Reference, "ran is not defined", 5),
                "{source}"
            );
        }
        let source = format!("xs = null\nlog = []\nxs.{alias}(log.push(1), missing)\nlog");
        assert_eq!(outcome(&source), Ok(json!([])), "{source}");
    }
}

#[test]
fn declarations_record_the_dependencies_of_the_accepted_spelling() {
    let mut compared = 0;
    for receivers in [
        ("xs", "xs"),
        ("box.xs", "box.xs"),
        ("Item", "Item"),
        ("kind", "kind"),
        ("xs.value", "xs.value"),
        ("Base", "Base"),
        ("[]", "[]"),
        ("Item.subList(0, limit)", "Item.slice(0, limit)"),
    ] {
        for names in ALIASES {
            for argument in ["", "x -> x", "limit", "limit, 3", "x -> x, limit, box"] {
                let (call, twin) = call_and_twin(receivers, names, argument);
                let mut written = Runtime::new();
                let mut longhand = Runtime::new();
                let result = agreed_outcome(
                    &mut written,
                    &mut longhand,
                    names.0,
                    &format!("{SETUP}t = {call}"),
                    &format!("{SETUP}t = {twin}"),
                );
                if result.is_ok() {
                    assert_eq!(
                        dependencies(&written, "t"),
                        dependencies(&longhand, "t"),
                        "{call}"
                    );
                    compared += 1;
                }
            }
        }
    }
    assert_eq!(compared, DEPENDENCY_RESULTS);
    let declared = format!(
        "{SETUP}a = xs.subList(limit, 3)\nb = Item.indexOfFirst(i -> i.v > 3)\nc = box.xs.joinToString(limit)\nd = xs.value.indexOfLast(x -> x)\ne = Item.map(i -> i.v).joinToString(\"+\")"
    );
    let mut runtime = Runtime::new();
    runtime.run(&declared).unwrap();
    let mut spelled = Runtime::new();
    spelled.run(&respelled(&declared)).unwrap();
    let reads: Vec<String> = ["a", "b", "c", "d", "e"]
        .into_iter()
        .map(|name| {
            assert_eq!(
                dependencies(&runtime, name),
                dependencies(&spelled, name),
                "{name}"
            );
            format!("{name}: {}", dependencies(&runtime, name))
        })
        .collect();
    assert_eq!(reads.join(" | "), DECLARED_READS);
}

const DECLARED_READS: &str = "a: xs,limit | b: $Item,obj:0.v | c: box,obj:0.xs,limit | d:  | e: $Item,obj:0.v,obj:1.v,obj:2.v";

const DEPENDENCY_RESULTS: usize = 56;

#[test]
fn queries_stay_live_roll_back_and_follow_instances_created_before_and_after() {
    let mut compared = 0;
    compared += behaves_as_spelled(&[
        "queue = [3, 1, 4, 1, 5]",
        "first = queue.indexOfFirst(x -> x > 3)",
        "last = queue.indexOfLast(x -> x < 2)",
        "label = queue.joinToString(\"-\")",
        "middle = queue.subList(1, 4)",
        "[first, last, label, middle]",
        "queue.push(0)",
        "[first, last, label, middle]",
        "queue.pop()",
        "label",
        "queue = [9]",
        "[first, last, label, middle]",
        "if middle.indexOfFirst(x -> x > 5) >= 0: throw \"big\"",
        "try: queue.push(5, 6) catch: queue",
        "[queue, middle]",
    ]);
    compared += behaves_as_spelled(&[
        "class Seat",
        "a = Seat(row=2)",
        "rows = Seat.map(s -> s.row).joinToString(\",\")",
        "front = Seat.indexOfFirst(s -> s.row < 3)",
        "b = Seat(row=1)",
        "[rows, front, Seat.indexOfLast(s -> s.row < 3), Seat.subList(0, 1).length]",
        "a.row = 6",
        "[rows, front, Seat.indexOfLast(s -> s.row > 1), Seat.subList(1, 2)[0].row]",
        "Seat.remove(a)",
        "[rows, front, Seat.subList(0, 9).length]",
        "kind = Seat",
        "more = kind.subList(0, 5)",
        "Seat(row=4)",
        "[rows, more.length, kind.indexOfLast(s -> s.row > 0), kind.indexOfFirst(s -> s == b)]",
    ]);
    compared += behaves_as_spelled(&[
        "class Track",
        "t1 = Track(points=[1, 2, 5])",
        "$Track.peak = $Track.points.indexOfFirst(p -> p > 1)",
        "$Track.head = $Track.points.subList(0, 2).joinToString(\"/\")",
        "t2 = Track(points=[3])",
        "[t1.peak, t2.peak, t1.head, t2.head]",
        "t1.points.push(7)",
        "[t1.peak, t1.head]",
        "try: t2.points = 7 catch: t2.points",
        "[t2.points, t2.peak]",
        "$Track.tail = $Track.points.indexOfLast(p -> p > 0)",
        "Track(points=[])",
        "Track.map(t -> [t.peak, t.head, t.tail])",
    ]);
    compared += behaves_as_spelled(&[
        "xs = [3, 1, 2]",
        "flag = 0",
        "if xs.indexOfLast(x -> x > 2) > 1: flag = 1",
        "xs.push(5)",
        "flag",
        "[xs.subList(1, 3).joinToString(\"+\"), xs.subList(0, xs.indexOfFirst(x -> x < 2))]",
        "[xs.indexOfLast(x -> x > 2), xs.joinToString(\",\").length, xs.subList(-2, 9)]",
        "xs.subList(1, 4).map(x -> x * 10).indexOfLast(x -> x > 10)",
    ]);
    compared += behaves_as_spelled(&[
        "def middle(list) => list.subList(1, list.length - 1).joinToString(\" \")",
        "xs = [1, 2, 3, 4]",
        "t = middle(xs)",
        "xs.push(5)",
        "t",
        "f = () => xs.indexOfLast(x -> x < 3)",
        "f()",
        "class Shelf:\n    def low() => this.items.indexOfFirst(i -> i < 5)",
        "s = Shelf(items=[6, 4, 3])",
        "s.low()",
        "s.items.push(1)",
        "s.low()",
        "def labeled(list):\n    shown = list.subList(0, 2)\n    shown.push(shown.joinToString(\"&\"))\n    return shown",
        "[labeled(xs), xs]",
    ]);
    assert_eq!(compared, 15 + 14 + 13 + 8 + 14);
}

#[test]
fn snapshots_value_suppose_why_and_affects_treat_the_aliases_as_their_spellings() {
    let compared = behaves_as_spelled(&[
        "readings = [21, 19, 24]",
        "live = readings.subList(0, 2)",
        "before := readings.subList(0, 2)",
        "frozen = readings.value.joinToString(\"/\")",
        "readings = [30, 31, 32]",
        "[live, before, frozen]",
        "whatif = suppose readings.push(40): readings.indexOfLast(r -> r > 35)",
        "[whatif, readings.indexOfLast(r -> r > 35), live.indexOfFirst(r -> r > 30)]",
        "suppose readings = []: assert: [readings.joinToString(\"-\"), live], [\"\", []]",
        "[live, readings]",
        "class Seat",
        "Seat(row=1)",
        "seated := Seat.subList(0, 5)",
        "Seat(row=2)",
        "[seated.length, Seat.subList(0, 5).length]",
    ]);
    assert_eq!(compared, 15);
    for (alias, held, held_rendered, argument, rendered) in [
        (
            "indexOfFirst",
            "x -> x",
            "function()",
            "i -> i.v > limit",
            "function()",
        ),
        (
            "indexOfLast",
            "x -> x",
            "function()",
            "i -> i.v > limit",
            "function()",
        ),
        ("joinToString", "\"-\"", "\"-\"", "limit", "limit"),
        ("subList", "1, 3", "1,3", "0, limit", "0,limit"),
    ] {
        let source = format!("{SETUP}t = xs.{alias}({held})\nu = Item.{alias}({argument})");
        let mut written = Runtime::new();
        let mut spelled = Runtime::new();
        written.run(&source).unwrap();
        spelled.run(&respelled(&source)).unwrap();
        assert_eq!(
            outcome_in(&mut written, "(why t)[0].rule"),
            Ok(json!(format!("t = xs.{alias}({held_rendered})")))
        );
        assert_eq!(
            outcome_in(&mut written, "(why u)[0].rule"),
            Ok(json!(format!("u = Item.{alias}({rendered})")))
        );
        assert_eq!(
            outcome_in(&mut written, "(why t)[0].from"),
            Ok(json!(["xs"]))
        );
        for query in [
            "affects xs",
            "why t",
            "t |> why |> nodes",
            "u |> why |> nodes",
            "(why u)[0].from",
            "(why u)[0].holds",
            "affects limit",
        ] {
            let alias_result = outcome_in(&mut written, query).unwrap();
            let spelled_result = outcome_in(&mut spelled, query).unwrap();
            assert_eq!(
                respelled(&alias_result.to_string()),
                spelled_result.to_string(),
                "{alias} {query}"
            );
        }
    }
}

#[test]
fn the_receivers_of_the_list_queries_take_the_aliases() {
    for (source, expected) in [
        ("[3, 1, 4].indexOfFirst(x -> x > 3)", json!(2)),
        (
            "box = {xs: [5, 4, 5]}\nbox.xs.indexOfLast(x -> x > 4)",
            json!(2),
        ),
        ("xs = [[1, 2]]\nxs[0].joinToString(\":\")", json!("1:2")),
        ("xs = [1, 2, 3]\nxs[1:].subList(0, 1)", json!([2])),
        ("(1..=4).subList(1, 3)", json!([2, 3])),
        ("xs = [1, 2]\nxs.value.joinToString(\"+\")", json!("1+2")),
        (
            "xs = [1, 2]\nxs.push(3)\nxs@first.subList(0, 1)",
            json!([1]),
        ),
        ("def f() => [5, 6]\nf().indexOfLast(x -> x > 4)", json!(1)),
        ("\"a,b,c\".split(\",\").joinToString(\"-\")", json!("a-b-c")),
        (
            "xs = [1, 2, 3]\nxs.filter(x -> x > 1).subList(0, 1)",
            json!([2]),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\nItem.subList(1, 2).length",
            json!(1),
        ),
        (
            "class Item\nItem(v=1)\nkind = Item\nkind.indexOfFirst(i -> i.v > 0)",
            json!(0),
        ),
        (
            "class Item\nItem(v=1)\ndef f(k) => k.indexOfLast(i -> i.v > 0)\nf(Item)",
            json!(0),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\n$Item.indexOfLast(i -> i.v > 0)",
            json!(1),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\nItem[1:].indexOfFirst(i -> i.v > 0)",
            json!(0),
        ),
        (
            "class Item\nItem(v=1)\nItem.list().subList(0, 1).length",
            json!(1),
        ),
        (
            "class Base\nclass Part extends Base\nPart(v=3)\n[Base.indexOfFirst(b -> b), Base.joinToString(\"-\"), Part.indexOfFirst(p -> p.v > 1), Part.subList(0, 1).length]",
            json!([-1, "", 0, 1]),
        ),
        (
            "class List\nList(v=1)\nList.indexOfFirst(m -> m.v > 0)",
            json!(0),
        ),
        (
            "class T\nT(v=1)\nT(v=2)\nT.subList(1, 2)[0].v = 7\nT.map(t -> t.v).joinToString(\",\")",
            json!("1,7"),
        ),
    ] {
        gives_as_spelled(source, &respelled(source), expected);
    }
    for (source, spelled, expected) in [
        (
            "class Tool:\n    def subList(a, b) => 7\nt = Tool()\n[Tool.subList(0, 1).length, t.subList(0, 1)]",
            "class Tool:\n    def subList(a, b) => 7\nt = Tool()\n[Tool.slice(0, 1).length, t.subList(0, 1)]",
            json!([1, 7]),
        ),
        (
            "class Tool:\n    def indexOfFirst() => 7\nt = Tool()\nTool()\n[Tool.indexOfFirst(x -> x == t), t.indexOfFirst(), Tool.indexOfLast(x -> true)]",
            "class Tool:\n    def indexOfFirst() => 7\nt = Tool()\nTool()\n[Tool.findIndex(x -> x == t), t.indexOfFirst(), Tool.findLastIndex(x -> true)]",
            json!([0, 7, 1]),
        ),
    ] {
        gives_as_spelled(source, spelled, expected);
    }
}

#[test]
fn a_standing_call_reads_its_name_on_each_evaluation() {
    for (alias, _) in ALIASES {
        let argument = match alias {
            "joinToString" => "\"-\"",
            "subList" => "0, 1",
            _ => "x -> x",
        };
        let standing = format!("xs = [1, 2]\nys = xs.{alias}({argument})\n");
        for (reassigned, receiver) in [("xs = \"abc\"", "abc"), ("xs = 5", "number")] {
            let source = format!("{standing}{reassigned}");
            assert_eq!(
                failure(&source),
                raised(
                    ErrorKind::Type,
                    &format!("{receiver}.{alias} is not a function"),
                    3
                ),
                "{source}"
            );
        }
        let held = outcome(&format!("{standing}[xs, ys]")).unwrap();
        assert_eq!(
            outcome(&format!("{standing}try: xs = \"abc\" catch: [xs, ys]")),
            Ok(held)
        );
        for (reassigned, expected) in [
            (format!("xs = {{{alias}: (a, b) -> 7}}"), json!(7)),
            ("xs = {a: 1}".to_string(), json!(null)),
            ("xs = null".to_string(), json!(null)),
        ] {
            let source = format!("{standing}{reassigned}\nys");
            assert_eq!(outcome(&source), Ok(expected), "{source}");
        }
    }
    assert_eq!(
        outcome("xs = [3, 1]\nn = xs.slice(0, 2)\nxs = \"abc\"\nn"),
        Ok(json!("ab"))
    );
}

#[test]
fn errors_name_the_accepted_spelling_and_other_receivers_keep_their_errors() {
    for (alias, spelling) in ALIASES {
        let (argument, rendered) = match alias {
            "joinToString" => ("\"-\"", "\"-\""),
            "subList" => ("0, 1", "0,1"),
            _ => ("x -> x", "function()"),
        };
        for name in [alias, spelling] {
            assert_eq!(
                failure(&format!("xs = [1, 2]\nxs.{name}({argument})(1)")),
                raised(
                    ErrorKind::Type,
                    &format!("xs.{name}({rendered}) is not a function"),
                    2
                )
            );
        }
        for (receiver, label) in [
            ("\"ab\"", "ab."),
            ("text", "kotlin."),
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
                "text = \"kotlin\"\nf = x -> x\nd = Date(0)\no = {{{alias}: 5}}\n{receiver}.{alias}({argument})"
            );
            assert_eq!(
                failure(&source),
                raised(
                    ErrorKind::Type,
                    &format!("{label}{alias} is not a function"),
                    5
                ),
                "{source}"
            );
        }
        for name in [
            "Boolean", "Class", "Object", "List", "Function", "JSON", "RegExp",
        ] {
            assert_eq!(
                failure(&format!("{name}.{alias}({argument})")),
                raised(ErrorKind::Reference, &format!("{name} is not defined"), 1)
            );
        }
        assert_eq!(
            failure(&format!("class Math\nMath(v=1)\nMath.{alias}({argument})")),
            raised(
                ErrorKind::Type,
                &format!("Math.{alias} is not a function"),
                3
            )
        );
        assert_eq!(
            failure(&format!("{alias}([1, 2])")),
            raised(ErrorKind::Reference, &format!("{alias} is not defined"), 1)
        );
        assert_eq!(
            failure(&format!("xs = [1, 2]\nxs.{alias} = 1")),
            raised(
                ErrorKind::Type,
                &format!("Cannot assign '{alias}' on list"),
                2
            )
        );
    }
    for name in EXCLUDED {
        for (receiver, label) in [("[3]", "[3]"), ("xs", "xs"), ("Item", "Item")] {
            let source = format!("xs = [1]\nclass Item\nItem()\n{receiver}.{name}(1, 2)");
            assert_eq!(
                failure(&source),
                raised(
                    ErrorKind::Type,
                    &format!("{label}.{name} is not a function"),
                    4
                ),
                "{source}"
            );
        }
    }
}

#[test]
fn only_calls_on_lists_and_populations_change() {
    for (source, expected) in [
        ("xs = [1, 2]\ntypeof xs.subList", Ok(json!("undefined"))),
        (
            "xs = [1, 2]\n[typeof xs.indexOfFirst, typeof xs.indexOfLast, typeof xs.joinToString]",
            Ok(json!(["undefined", "undefined", "undefined"])),
        ),
        (
            "xs = [1, 2]\n[xs.indexOfFirst, xs.indexOfLast, xs.joinToString, xs.subList, xs.size, xs.lastIndex, xs.indices]",
            Ok(json!([null, null, null, null, null, null, null])),
        ),
        ("xs = [1, 2]\nf = xs.joinToString\nf", Ok(json!(null))),
        ("xs = [1, 2]\ndelete xs.subList\nxs", Ok(json!([1, 2]))),
        ("class Item\nItem()\nItem.indexOfFirst", Ok(json!(null))),
        ("[1, 2].subList", Ok(json!(null))),
        (
            "o = {subList: (a, b) -> a + b, joinToString: s -> s + \"!\", indexOfFirst: f -> 7}\n[o.subList(1, 2), o.joinToString(\"x\"), o.indexOfFirst(5)]",
            Ok(json!([3, "x!", 7])),
        ),
        ("o = {subList: 5}\no.subList", Ok(json!(5))),
        (
            "o = {joinToString: 5}\no.joinToString(\"-\")",
            Err("TypeError: obj:0.joinToString is not a function (line 2, column 1)"),
        ),
        ("o = {a: 1}\ntypeof o.subList(0, 1)", Ok(json!("undefined"))),
        (
            "class Tool:\n    def subList(a, b) => 7\nTool().subList(0, 1)",
            Ok(json!(7)),
        ),
        (
            "class C\nc = C(joinToString=1)\nc.joinToString",
            Ok(json!(1)),
        ),
        ("class A\na = A()\na.indexOfFirst(x -> x)", Ok(json!(null))),
        (
            "class A:\n    def subList(a, b) => 4\nA()\n$A.top = $A.subList(0, 1)\nA.map(a -> a.top)",
            Ok(json!([4])),
        ),
        (
            "class A\nA(v=1)\n$A.w = $A.subList(0, 1)\nA.map(a -> a.w)",
            Ok(json!([null])),
        ),
        (
            "marks = []\nx = null\nx.subList(marks.push(1), 2)\nx.joinToString(marks.push(2))\nmarks.length",
            Ok(json!(0)),
        ),
        (
            "o = {}\nmarks = []\no.missing.indexOfLast(marks.push(1))\nmarks.length",
            Ok(json!(0)),
        ),
        ("undefined.indexOfFirst()", Ok(json!(null))),
        ("joinToString = 3\njoinToString + 1", Ok(json!(4))),
        ("def subList(a, b) => a + b\nsubList(2, 3)", Ok(json!(5))),
        ("x = 1\nx is subList", Ok(json!("subList"))),
        ("x = 1\nx is indexOfFirst", Ok(json!("indexOfFirst"))),
        (
            "xs = [1, 2]\nxs |> subList",
            Err("TypeError: subList is not an operation"),
        ),
        (
            "\"abc\".indexOfFirst(c -> c == \"b\")",
            Err("TypeError: abc.indexOfFirst is not a function (line 1, column 1)"),
        ),
        (
            "\"abc\".findIndex(c -> c == \"b\")",
            Err("TypeError: abc.findIndex is not a function (line 1, column 1)"),
        ),
        (
            "\"abcdef\".subList(0, 2)",
            Err("TypeError: abcdef.subList is not a function (line 1, column 1)"),
        ),
        (
            "[\"abcdef\".slice(0, 2), \"abcdef\".substring(0, 2)]",
            Ok(json!(["ab", "ab"])),
        ),
        (
            "\"-\".joinToString([1, 2])",
            Err("TypeError: -.joinToString is not a function (line 1, column 1)"),
        ),
        ("\"-\".join([1, 2])", Ok(json!("1-2"))),
        (
            "n = 5\nn.subList(0, 1)",
            Err("TypeError: number.subList is not a function (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nxs?.subList(0, 1)",
            Err("SyntaxError: Unexpected '.' (line 2, column 5)"),
        ),
        (
            "xs = [3, 1]\nxs.subList(...[0, 1])",
            Err("SyntaxError: Unexpected '.' (line 2, column 13)"),
        ),
        (
            "Math.subList(1, 2)",
            Err("TypeError: Math.subList is not a function (line 1, column 1)"),
        ),
        (
            "xs = [3, 1, 4]\nxs[\"subList\"](1, 3)",
            Err("TypeError: xs[\"subList\"] is not a function (line 2, column 1)"),
        ),
        (
            "it = 5\nxs = [3, 1]\nxs.indexOfFirst { it > 1 }",
            Ok(json!(true)),
        ),
        (
            "it = 0\nxs = [3, 1]\nxs.indexOfLast { it > 1 }",
            Ok(json!(false)),
        ),
        (
            "xs = [3, 1, 4, 1, 5]\n[xs.findIndex(x -> x > 3), xs.findLastIndex(x -> x > 3), xs.join(\"-\"), xs.join(), xs.join(\"-\", \"[\"), xs.slice(1, 3), xs.slice(1), xs.slice(1, 3, 9)]",
            Ok(json!([
                2,
                4,
                "3-1-4-1-5",
                "31415",
                "3-1-4-1-5",
                [1, 4],
                [1, 4, 1, 5],
                [1, 4]
            ])),
        ),
    ] {
        assert_eq!(
            outcome(source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    for source in [
        "xs = [3, 1]\nxs.joinToString { x -> x * 2 }",
        "xs = [3, 1]\nxs.subList { x -> x }",
        "xs = [3, 1]\nxs.joinToString(\"-\") { x -> x * 2 }",
        "xs = [3, 1]\nxs.join(\"-\") { x -> x * 2 }",
    ] {
        let value = Runtime::new().run(source).unwrap();
        assert!(matches!(value, Value::Function(_)), "{source}");
    }
    assert_eq!(
        failure("xs = [3, 1]\nxs.indexOfFirst() { x -> x > 1 }"),
        raised(ErrorKind::Type, "findIndex expects a function", 2)
    );
    let names: Vec<&str> = ALIASES.iter().map(|(alias, _)| *alias).collect();
    assert_eq!(
        tokenize(&names.join(" "))
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect::<Vec<_>>(),
        names
            .iter()
            .map(|name| Token::Identifier((*name).to_string()))
            .chain([Token::Eof])
            .collect::<Vec<_>>()
    );
}

#[test]
fn calls_render_as_written_and_read_back_as_the_same_tree() {
    let templates = [
        "t = xs.ALIAS()",
        "t = xs.ALIAS(x -> x)",
        "t = Item.ALIAS(limit, box)",
        "if xs.ALIAS(x -> x).length > 1: flag = 1",
        "$C.r = $C.xs.ALIAS(\"-\")",
        "f(xs.ALIAS(), [ys.ALIAS(1, 2)])",
        "t = xs.ALIAS(x -> x).map(x -> x)",
        "t = xs.ALIAS(1, 3)[0]",
    ];
    let reads_back = [
        "t = xs.ALIAS()",
        "t = Item.ALIAS(limit, box)",
        "$C.r = $C.xs.ALIAS(\"-\")",
        "f(xs.ALIAS(), [ys.ALIAS(1, 2)])",
        "t = xs.ALIAS(1, 3)[0]",
    ];
    for (alias, _) in ALIASES {
        let mut read_back: Vec<&str> = Vec::new();
        for template in templates {
            let source = spelled_with(template, alias);
            let written = tree(&source);
            let spelled = tree(&respelled(&source));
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
fn the_motivating_programs_read_as_designed() {
    for (source, expected) in [
        (
            "queue = [{ready: false}, {ready: true}, {ready: true}]\nqueue.indexOfFirst(j -> j.ready)",
            json!(1),
        ),
        (
            "readings = [3, 8, 2, 9]\nlimit = 5\nreadings.indexOfLast(r -> r > limit)",
            json!(3),
        ),
        (
            "names = [\"ann\", \"bo\", \"cy\"]\nnames.joinToString(\", \")",
            json!("ann, bo, cy"),
        ),
        (
            "items = [1, 2, 3, 4, 5]\nitems.subList(0, 3)",
            json!([1, 2, 3]),
        ),
        (
            "class Job\nnext = Job.indexOfFirst(j -> j.ready)\nJob(ready=false)\nJob(ready=true)\nnext",
            json!(1),
        ),
        (
            "[[].indexOfFirst(x -> true), [1, 2].indexOfLast(x -> x > 5), [].joinToString(\"-\"), [].subList(0, 1)]",
            json!([-1, -1, "", []]),
        ),
        (
            "xs = [3, 1]\nys = xs.subList(0, 2)\nys.push(9)\n[xs, ys]",
            json!([[3, 1], [3, 1, 9]]),
        ),
        (
            "xs = [3, 1, 4, 1, 5]\n[xs.subList(-2, 5), xs.subList(3, 9), xs.subList(3, 1)]",
            json!([[1, 5], [1, 5], []]),
        ),
        (
            "xs = [[2, 3], [4]]\nxs.joinToString(\" | \")",
            json!("2,3 | 4"),
        ),
    ] {
        assert!(alias_calls(source) > 0, "{source}");
        gives_as_spelled(source, &respelled(source), expected);
    }
}

#[test]
fn the_public_runtime_returns_the_query_results() {
    let mut runtime = Runtime::new();
    assert_eq!(
        runtime.run("[3, 1, 2, 1].indexOfLast(x -> x < 2)").unwrap(),
        Value::Number(3.0)
    );
    assert_eq!(
        runtime.run("[3, 1, 2].indexOfFirst(x -> x > 5)").unwrap(),
        Value::Number(-1.0)
    );
    assert_eq!(
        runtime.run("[3, 1, 2].joinToString(\"-\")").unwrap(),
        Value::String("3-1-2".to_string())
    );
    assert_eq!(
        runtime.run("[3, 1, 2].subList(1, 3)").unwrap(),
        Value::List(vec![Value::Number(1.0), Value::Number(2.0)])
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-kotlin-list-aliases-{label}-{}.nuc",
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
fn files_graphs_checks_and_repl_sessions_call_the_aliases() {
    let file = SourceFile::new("file");
    let program = "moves = [3, 8, 5, 8, 2]\nfirst = moves.indexOfFirst(m -> m > 4)\nshown = moves.subList(1, 3).joinToString(\"/\")\nmoves.push(9)\nclass Seat\nSeat(row=1)\nSeat(row=3)\nback = Seat.indexOfLast(s -> s.row > 2)\nSeat(row=5)\n[first, shown, back, moves.indexOfLast(m -> m > 4), moves.joinToString(\"-\"), moves.subList(4, 6), Seat.map(s -> s.row).joinToString(\"+\")]";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "1,8/5,2,5,3-8-5-8-2-9,2,9,1+3+5\n"),
            (
                &["--json"][..],
                "[1.0,\"8/5\",2.0,5.0,\"3-8-5-8-2-9\",[2.0,9.0],\"1+3+5\"]\n",
            ),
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
        let unmapped = file.run(
            &"xs = [3, 1]\nxs.subList(1)\nxs.joinToString()\n".replace('\n', newline),
            &["--check"],
        );
        assert!(unmapped.status.success(), "{unmapped:?}");
    }
    let standing = "queue = [3, 1, 2]\nflag = 0\nif queue.subList(0, 2).indexOfFirst(x -> x > 4) >= 0: flag = 1\nqueue.push(5)\nqueue = [5, 1]\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        let spelled = file.run(&respelled(standing), options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(spelled.status.success(), "{options:?} {spelled:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(
            graph.contains("if(queue.subList(0,2).indexOfFirst(function())>=0) [if]"),
            "{graph}"
        );
        assert_eq!(
            respelled(&graph),
            String::from_utf8(spelled.stdout).unwrap()
        );
    }
    let failed = file.run("xs = [1]\nxs.indexOfLast(5)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: findLastIndex expects a function (line 2, column 1)\n"
    );
    let unmapped = file.run("xs = [1]\nxs.joinToString()\n", &[]);
    assert!(!unmapped.status.success(), "{unmapped:?}");
    assert_eq!(
        String::from_utf8(unmapped.stderr).unwrap(),
        "TypeError: xs.joinToString is not a function (line 2, column 1)\n"
    );
    let session = "xs = [3, 1]\nys = xs.subList(1, 3)\nxs.push(2)\nys\nn = xs.indexOfLast(x -> x > 1)\nxs.push(9)\nn\nclass Seat\nSeat(row=1)\nSeat.map(s -> s.row).joinToString(\"-\")\nxs.indexOfFirst(missing)\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let spelled = repl(&respelled(session).replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, spelled.stdout, "{options:?}");
            assert_eq!(output.stderr, spelled.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[1.0,2.0]\n"
            } else {
                "1,2\n"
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
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.214.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-214-{:04}", index + 1));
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
                source: respelled(&record.code),
                expected: record.returns.clone(),
            },
            count,
        );
        assert_eq!(written, spelled, "{}", record.id);
    }
    assert_eq!(calls, SYNTH_CALLS);
}

const SYNTH_CALLS: usize = 18;

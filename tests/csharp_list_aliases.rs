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
    "Nucleoid finds readings and their positions with the C# List names Find FindLast FindIndex FindLastIndex IndexOf and LastIndexOf",
    "Nucleoid queries the tickets of a class with the C# List names and follows new and changed tickets",
    "Nucleoid uses the C# List names in a class level rule and a function and rolls back a predicate that is not a function",
];
const REFERENCE_TITLE: &str = "Nucleoid keeps readings live with the C# List names FindAll Exists FindIndex IndexOf and LastIndexOf";
const README_TITLE: &str =
    "C# List names keep a playlist's short tracks live and find its last short one";
const EXAMPLES_TITLE: &str = "C# List names keep a hotel's free rooms live and book the last one";

const ALIASES: [(&str, &str); 10] = [
    ("Find", "find"),
    ("FindLast", "findLast"),
    ("FindIndex", "findIndex"),
    ("FindLastIndex", "findLastIndex"),
    ("FindAll", "filter"),
    ("ConvertAll", "map"),
    ("Exists", "some"),
    ("TrueForAll", "every"),
    ("IndexOf", "indexOf"),
    ("LastIndexOf", "lastIndexOf"),
];

const CONFUSIONS: [(&str, &str); 10] = [
    ("Find", "findLast"),
    ("FindLast", "find"),
    ("FindIndex", "findLastIndex"),
    ("FindLastIndex", "findIndex"),
    ("FindAll", "map"),
    ("ConvertAll", "filter"),
    ("Exists", "every"),
    ("TrueForAll", "some"),
    ("IndexOf", "lastIndexOf"),
    ("LastIndexOf", "indexOf"),
];

const SEARCHES: [&str; 2] = ["IndexOf", "LastIndexOf"];

const UNMAPPED: &str = "Unmapped";

const SETUP: &str = "xs = [3, 1, 2, 3]\nbox = {xs: [5, 4]}\nnested = [[1, 2], [3]]\nwords = [\"b\", \"a\", \"b\"]\nitems = [{v: 3}, {v: 1}]\nclass Item(v): this.v = v\nItem(4)\nItem(2)\nkind = Item\nclass Empty\nclass Base\nclass Part extends Base\nPart(v=6)\nlimit = 1\ndef pick() => [7, 8, 7]\n";

const RECEIVERS: [(&str, &str); 17] = [
    ("[3, 1, 2]", "[3, 1, 2]"),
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
    ("xs.FindAll(x => x > 1)", "xs.filter(x => x > 1)"),
    ("Item", "Item"),
    ("kind", "kind"),
    ("Empty", "Empty"),
    ("Base", "Base"),
    ("Item.FindAll(i => i.v > 3)", "Item.filter(i => i.v > 3)"),
];

const ARGUMENTS: [&str; 12] = [
    "",
    "x => x",
    "x => x > 2",
    "3",
    "\"b\"",
    "null",
    "[3]",
    "{v: 1}",
    "3, 1",
    "3, 0, 2",
    "x => x, 9",
    "limit",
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

fn written_arguments(arguments: &str) -> usize {
    let mut depth = 0;
    let mut commas = 0;
    let mut quoted = false;
    let mut last = None;
    for character in arguments.chars() {
        if quoted {
            quoted = character != '"';
            continue;
        }
        if matches!(character, ')' | ']' | '}') && depth == 0 {
            break;
        }
        match character {
            '"' => quoted = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => commas += 1,
            _ => {}
        }
        if !character.is_whitespace() {
            last = Some(character);
        }
    }
    match last {
        None => 0,
        Some(',') => commas,
        Some(_) => commas + 1,
    }
}

fn maps(alias: &str, arguments: &str) -> bool {
    !SEARCHES.contains(&alias) || written_arguments(arguments) == 1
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
    let json = renumbered(&runtime.serialize_json(&value).unwrap());
    integral(serde_json::from_str(&json).unwrap())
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
    for ((alias, _), expected) in ALIASES.into_iter().zip([3, 3, 3, 2, 5, 4, 4, 3, 2, 2]) {
        let call = format!(".{alias}(");
        let called = own
            .iter()
            .filter(|case| case.source.contains(&call))
            .count();
        assert_eq!(called, expected, "{alias}");
    }
    for form in [
        ".Find(r => r > 20)",
        ".FindLast(r => r < 20)",
        ".FindAll(low)",
        ".Exists(low)",
        ".IndexOf(23)",
        ".LastIndexOf(19)",
        ".FindAll(t => t.open).ConvertAll(t => t.level)",
        "$Shelf.bins.FindAll(low).ConvertAll(b => b.name)",
        "Ticket.Find(t => t.level > 1).open = false",
        "Room.FindLast(r => r.free).free = false",
        "readings = [26, 31]",
        "readings.push(26)",
        "try: low = 4 catch:",
        "\"TypeError: filter expects a function\"",
    ] {
        assert!(own.iter().any(|case| case.source.contains(form)), "{form}");
    }
    assert!(
        own.iter().any(|case| case
            .expected
            .as_deref()
            .is_some_and(|value| value.contains("null"))),
        "a search without a match gives null"
    );
    assert_eq!(written, 6);
    assert_eq!(calls, 31);
    assert_eq!(assertions, 8);
    assert_eq!(cases, 1777);
}

#[test]
fn the_audit_finds_every_alias_call_and_nothing_else() {
    for source in [
        "xs.Find(x => x)",
        "Item.FindAll(i => i)",
        "f(x).ConvertAll(1)",
        "$C.xs.Exists(f)",
        "[1].IndexOf(1)",
        "[1].IndexOf(1, 2)",
        "xs.LastIndexOf()",
        "`${xs.FindLast(x => x)} last`",
        "f\"{xs.FindIndex(x => x)} at\"",
        "t = c ? xs.FindLastIndex(x => x) : -1",
        "xs.map(x => x.TrueForAll(y => y))",
        "class B:\n    def Find() => 1\nB().Find()",
        "o = {Exists: () => 1}\no.Exists()",
        "xs.Find\nys.IndexOf(1)",
    ] {
        assert!(alias_calls(source) > 0, "{source}");
    }
    for source in [
        "xs.find(x => x)",
        "xs.Find",
        "Find(xs)",
        "Find = xs.find(x => x)",
        "\"xs.Find(x)\"",
        "# xs.IndexOf(1)\nx = 1",
        "xs.findAll(x => x)",
        "xs.FINDALL(x => x)",
        "xs.find_all(x => x)",
        "xs.Finds(x => x)",
        "xs.FindAllBy(x => x)",
        "xs.indexOf(1)",
        "xs.Where(x => x)",
        "xs.Contains(1)",
        "x is Find",
        "record = {IndexOf: 1}\nrecord.IndexOf",
        "$Item.Find = $Item.list[:]",
        "class B:\n    def FindAll() => 1",
    ] {
        assert_eq!(alias_calls(source), 0, "{source}");
    }
    assert_eq!(
        alias_calls("[a.Find(f), b.FindAll(g), c.IndexOf(1), d.LastIndexOf(1, 2), e.find(k)]"),
        4
    );
    assert_eq!(
        respelled(
            "xs.IndexOf(1, 2)\nxs.IndexOf(f(1, 2))\nxs.LastIndexOf()\nxs.IndexOf(\"a, b\")\nxs.IndexOf([1, 2],)\nxs.Find(1, 2)"
        ),
        "xs.IndexOf(1, 2)\nxs.indexOf(f(1, 2))\nxs.LastIndexOf()\nxs.indexOf(\"a, b\")\nxs.indexOf([1, 2],)\nxs.find(1, 2)"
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
    assert_eq!(rewrites, 31);
}

#[test]
fn every_alias_call_of_the_new_cases_is_told_from_its_likely_confusion() {
    let mut separated = 0;
    for title in own_titles() {
        let case = own_case(title);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        for (alias, confused) in CONFUSIONS {
            let call = format!(".{alias}(");
            for (at, _) in case.source.match_indices(&call) {
                let rest = &case.source[at + call.len()..];
                let source = format!("{}.{confused}({rest}", &case.source[..at]);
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
    assert_eq!(separated, 31);
}

#[test]
fn the_new_cases_stand_after_nuc_212_and_before_nuc_195() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid uses the LINQ names in a class level rule and a function and rolls back a selector that is not a function",
            "Nucleoid numbers instances with the index of a repeat loop and links each to the one before",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid keeps readings live with the LINQ names Where Any Count and Average",
            "Nucleoid builds linked steps with an indexed repeat loop and keeps the last index",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "LINQ names keep a shopping cart's total and its big items live",
            "An indexed repeat loop pairs every player with each one listed before",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "LINQ names keep a fleet's free trucks and its lightest load live",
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
        .split_once("### C# List method aliases\n\n```\n")
        .expect("the language reference documents the C# List aliases");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[[21,24,26],true,3]"));
    for line in [
        "items.Find(f)  items.FindLast(f)       C# List spellings: exactly items.find(f), items.findLast(f); also FindIndex, FindLastIndex (NUC 213)",
        "items.FindAll(f)  Name.ConvertAll(f)   C# List spellings: exactly items.filter(f), Name.map(f) (NUC 213)",
        "items.Exists(f)  Name.TrueForAll(f)    C# List spellings: exactly items.some(f), Name.every(f); TrueForAll is true when empty (NUC 213)",
        "items.IndexOf(v)  items.LastIndexOf(v) C# List spellings: exactly items.indexOf(v), items.lastIndexOf(v), with one argument only (NUC 213)",
        "the C# List aliases `Find`, `FindLast`, `FindIndex` and `FindLastIndex` of the queries of the same lowercase names, `FindAll` of `filter`, `ConvertAll` of `map`, `Exists` of `some`, `TrueForAll` of `every`, and `IndexOf` and `LastIndexOf` of `indexOf` and `lastIndexOf` with one argument ([NUC 213](nuc-0213.md))",
        "[root contract](../nucleoid.spec.md#c-list-method-aliases)",
        "[NUC 213](nuc-0213.md) adds the query methods of C#'s `List<T>` to lists",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let linq = reference
        .find("\n### C# LINQ query method aliases\n")
        .unwrap();
    let list = reference.find("\n### C# List method aliases\n").unwrap();
    let padding = reference.find("\n### Reactive string padding\n").unwrap();
    assert!(linq < list && list < padding);
    for (document, link) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 213](docs/nuc-0213.md)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 213](nuc-0213.md)",
        ),
    ] {
        let document = document.replace("\r\n", "\n");
        assert!(document.contains(link), "{link}");
        let linq = document
            .find("\n## C# LINQ query method aliases\n")
            .unwrap();
        let list = document.find("\n## C# List method aliases\n").unwrap();
        let loops = document.find("\n## Indexed repeat loops\n").unwrap();
        assert!(linq < list && list < loops, "{link}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let linq = specification
        .find("\n## C# LINQ query method aliases\n")
        .unwrap();
    let padding = specification
        .find("\n## Reactive string padding\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## C# List method aliases\n")
        .expect("the specification states the C# List aliases");
    assert!(linq < before.len() && before.len() < padding);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 213](docs/nuc-0213.md)",
        "`TypeError(\"xs.IndexOf is not a function\")`",
        "`TypeError(\"findIndex expects a function\")`",
        "`TypeError(\"filter expects a function\")`",
        "`TypeError(\"abc.IndexOf is not a function\")`",
        "`late = xs.FindAll(function())`",
        "`tests/csharp_list_aliases.rs`",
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
    assert_eq!(programs, 17 * 5 * 10 * 15);
    assert_eq!(results, GRID_RESULTS);
}

const GRID_RESULTS: usize = 3400;

#[test]
fn index_of_and_last_index_of_take_exactly_one_argument() {
    for (source, expected) in [
        (
            "xs = [3, 1, 4, 1]\n[xs.IndexOf(1), xs.LastIndexOf(1), xs.IndexOf(9), xs.LastIndexOf(9)]",
            json!([1, 3, -1, -1]),
        ),
        (
            "xs = [3, null, 4]\n[xs.IndexOf(undefined), xs.IndexOf(null), xs.LastIndexOf(null)]",
            json!([1, 1, 1]),
        ),
        ("[[1, 2], [3]].LastIndexOf([3])", json!(1)),
        ("[{a: 1}].IndexOf({a: 1})", json!(0)),
        ("xs = [3, 1]\nxs.IndexOf(1,)", json!(1)),
        (
            "class Part\nPart(v=1)\nPart(v=2)\nPart.LastIndexOf(Part.Find(p => p.v > 1))",
            json!(1),
        ),
        (
            "class Empty\n[Empty.IndexOf(1), Empty.LastIndexOf(null)]",
            json!([-1, -1]),
        ),
        (
            "xs = [3, 1, 4, 1]\n[xs.indexOf(1, 2), xs.lastIndexOf(1, 2, 1), xs.indexOf(4, 0, 2), xs.indexOf()]",
            json!([1, 3, 2, -1]),
        ),
    ] {
        gives_as_spelled(source, &respelled(source), expected);
    }
    for (call, label) in [
        ("xs.IndexOf()", "xs.IndexOf"),
        ("xs.LastIndexOf()", "xs.LastIndexOf"),
        ("xs.IndexOf(1, 2)", "xs.IndexOf"),
        ("xs.LastIndexOf(1, 2)", "xs.LastIndexOf"),
        ("xs.IndexOf(4, 0, 2)", "xs.IndexOf"),
        ("xs.LastIndexOf(1, 2, 1)", "xs.LastIndexOf"),
        ("xs.IndexOf(1, x => x)", "xs.IndexOf"),
        ("[3, 1, 4, 1].IndexOf(1, 2)", "[3,1,4,1].IndexOf"),
        ("xs.value.LastIndexOf(1, 0)", "xs.value.LastIndexOf"),
        ("Item.IndexOf()", "Item.IndexOf"),
        ("Item.LastIndexOf(1, 0)", "Item.LastIndexOf"),
        ("Empty.IndexOf(1, 2, 3)", "Empty.IndexOf"),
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
    for search in SEARCHES {
        for argument in ARGUMENTS {
            let source = format!("limit = 1\nxs = [3, 1, 4, 1]\nxs.{search}({argument})");
            if written_arguments(argument) == 1 {
                let result = outcome(&source);
                assert!(result.is_ok(), "{source}");
                assert_eq!(result, outcome(&respelled(&source)), "{source}");
                mapped += 1;
            } else {
                assert_eq!(
                    failure(&source),
                    raised(
                        ErrorKind::Type,
                        &format!("xs.{search} is not a function"),
                        3
                    ),
                    "{source}"
                );
            }
        }
    }
    assert_eq!(mapped, 16);
}

#[test]
fn arguments_are_evaluated_once_in_order_after_the_receiver() {
    for (alias, _) in ALIASES {
        let (argument, logged) = if SEARCHES.contains(&alias) {
            ("g(\"a\")", json!(["receiver", "a"]))
        } else {
            ("g(\"a\"), g(\"b\")", json!(["receiver", "a", "b"]))
        };
        assert_eq!(
            outcome(&format!(
                "log = []\ndef f():\n    log.push(\"receiver\")\n    return [1]\ndef g(name):\n    log.push(name)\n    return x => x\nf().{alias}({argument})\nlog"
            )),
            Ok(logged),
            "{alias}"
        );
        for (argument, kind, message) in RAISING_ARGUMENTS {
            for receiver in ["xs", "Item", "[]", "Empty"] {
                let source = format!("{SETUP}{receiver}.{alias}({argument})");
                assert_eq!(failure(&source), raised(kind, message, 16), "{source}");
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
        (
            "Item.FindAll(i => i.v > limit)",
            "Item.filter(i => i.v > limit)",
        ),
    ] {
        for names in ALIASES {
            for argument in ["", "x => x", "limit", "x => x, limit, box"] {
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
        "{SETUP}a = xs.FindAll(x => x > 1)\nb = Item.Exists(i => i.v > 3)\nc = box.xs.IndexOf(limit)\nd = xs.value.FindLast(x => x)\ne = Item.ConvertAll(i => i.v)"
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

const DECLARED_READS: &str =
    "a: xs | b: $Item,obj:0.v | c: box,obj:0.xs,limit | d:  | e: $Item,obj:0.v,obj:1.v";

const DEPENDENCY_RESULTS: usize = 160;

#[test]
fn queries_stay_live_roll_back_and_follow_instances_created_before_and_after() {
    let mut compared = 0;
    compared += behaves_as_spelled(&[
        "queue = [3, 1, 2]",
        "big = queue.FindAll(x => x > 1)",
        "doubled = queue.ConvertAll(x => x * 2)",
        "found = [queue.Find(x => x > 1), queue.FindLast(x => x > 1), queue.FindIndex(x => x < 2), queue.FindLastIndex(x => x > 2), queue.IndexOf(2), queue.LastIndexOf(3)]",
        "flags = [queue.Exists(x => x > 3), queue.TrueForAll(x => x > 0)]",
        "[big, doubled, found, flags]",
        "queue.push(4)",
        "[big, doubled, found, flags]",
        "queue.pop()",
        "found",
        "queue = [7]",
        "[big, found, flags]",
        "if big.Exists(x => x > 5): throw \"many\"",
        "try: queue.push(5, 6) catch: queue",
        "[queue, big]",
    ]);
    compared += behaves_as_spelled(&[
        "class Seat",
        "a = Seat(row=2)",
        "rows = Seat.ConvertAll(s => s.row)",
        "front = Seat.Find(s => s.row < 3)",
        "b = Seat(row=1)",
        "[rows, front.row, Seat.FindIndex(s => s.row < 2), Seat.Exists(s => s.row > 1)]",
        "a.row = 6",
        "[rows, front.row, Seat.FindLast(s => s.row > 1).row, Seat.TrueForAll(s => s.row > 1)]",
        "Seat.remove(a)",
        "[rows, Seat.FindAll(s => s.row > 0).length, Seat.Exists(s => s.row > 5)]",
        "kind = Seat",
        "more = kind.FindAll(s => s.row > 0)",
        "Seat(row=4)",
        "[rows, more.length, kind.FindLastIndex(s => s.row > 0), kind.IndexOf(b)]",
    ]);
    compared += behaves_as_spelled(&[
        "class Track",
        "t1 = Track(points=[1, 2])",
        "$Track.best = $Track.points.Find(p => p > 1)",
        "$Track.long = $Track.points.FindAll(p => p > 1).ConvertAll(p => p * 10)",
        "t2 = Track(points=[3])",
        "[t1.best, t2.best, t1.long, t2.long]",
        "t1.points.push(5)",
        "[t1.best, t1.long]",
        "try: t2.points = 7 catch: t2.points",
        "[t2.points, t2.best]",
        "$Track.filled = $Track.points.Exists(p => p > 0)",
        "Track(points=[])",
        "Track.ConvertAll(t => [t.best, t.long, t.filled])",
    ]);
    compared += behaves_as_spelled(&[
        "xs = [3, 1, 2]",
        "flag = 0",
        "if xs.FindAll(x => x > 2).Exists(x => x > 4): flag = 1",
        "xs.push(5)",
        "flag",
        "[xs.FindAll(x => x > 1).ConvertAll(x => x * 10), xs.ConvertAll(x => [x, x]).FindLast(p => p[0] < 3)]",
        "[xs.TrueForAll(x => x > 0), xs.IndexOf(5), xs.Find(x => x > 2), xs.FindLastIndex(x => x < 3)]",
        "xs.FindAll(x => x > 1).ConvertAll(x => x + 1).LastIndexOf(6)",
    ]);
    compared += behaves_as_spelled(&[
        "def large(list) => list.FindAll(x => x > 1).ConvertAll(x => x * 2)",
        "xs = [1, 2, 3]",
        "t = large(xs)",
        "xs.push(4)",
        "t",
        "f = () => xs.FindIndex(x => x > 3)",
        "f()",
        "class Shelf:\n    def stock() => this.items.FindAll(i => i > 4).length",
        "s = Shelf(items=[4, 5, 6])",
        "s.stock()",
        "s.items.push(7)",
        "s.stock()",
        "def withFirst(list):\n    picked = list.ConvertAll(x => x * 2)\n    picked.push(picked.Find(x => x > 2))\n    return picked",
        "[withFirst(xs), xs]",
    ]);
    assert_eq!(compared, 15 + 14 + 13 + 8 + 14);
}

#[test]
fn snapshots_value_suppose_why_and_affects_treat_the_aliases_as_their_spellings() {
    let compared = behaves_as_spelled(&[
        "readings = [21, 19]",
        "live = readings.FindAll(r => r > 20)",
        "before := readings.FindAll(r => r > 20)",
        "frozen = readings.value.FindAll(r => r > 20)",
        "readings.push(24)",
        "[live, before, frozen]",
        "whatif = suppose readings.push(30): readings.FindLast(r => r > 20)",
        "[whatif, readings.FindLast(r => r > 20), live.IndexOf(24)]",
        "suppose readings = []: assert: [readings.Exists(r => r > 0), live], [false, []]",
        "[live, readings]",
        "class Seat",
        "Seat(row=1)",
        "seated := Seat.FindAll(s => s.row > 0)",
        "Seat(row=2)",
        "[seated.length, Seat.FindAll(s => s.row > 0).length]",
    ]);
    assert_eq!(compared, 15);
    for (alias, _) in ALIASES {
        let (argument, rendered) = if SEARCHES.contains(&alias) {
            ("limit", "limit")
        } else {
            ("i => i.v > limit", "function()")
        };
        let source = format!("{SETUP}t = xs.{alias}(x => x)\nu = Item.{alias}({argument})");
        let mut written = Runtime::new();
        let mut spelled = Runtime::new();
        written.run(&source).unwrap();
        spelled.run(&respelled(&source)).unwrap();
        assert_eq!(
            outcome_in(&mut written, "(why t)[0].rule"),
            Ok(json!(format!("t = xs.{alias}(function())")))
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
        ("[3, 1, 4].Find(x => x > 3)", json!(4)),
        ("box = {xs: [5, 4]}\nbox.xs.FindIndex(x => x < 5)", json!(1)),
        ("xs = [[1, 2]]\nxs[0].FindLast(x => x > 0)", json!(2)),
        ("xs = [1, 2, 3]\nxs[1:].IndexOf(3)", json!(1)),
        ("(1..=4).Find(x => x > 2)", json!(3)),
        ("xs = [1, 2]\nxs.value.LastIndexOf(2)", json!(1)),
        (
            "xs = [1, 2]\nxs.push(3)\nxs@first.Exists(x => x > 2)",
            json!(false),
        ),
        (
            "def f() => [5, 6]\nf().ConvertAll(x => x * 2)",
            json!([10, 12]),
        ),
        (
            "xs = [1, 2, 3]\nxs.filter(x => x > 1).FindLastIndex(x => x > 1)",
            json!(1),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\nItem.FindAll(i => i.v > 1).length",
            json!(1),
        ),
        (
            "class Item\nItem(v=1)\nkind = Item\nkind.TrueForAll(i => i.v > 0)",
            json!(true),
        ),
        (
            "class Item\nItem(v=1)\ndef f(k) => k.Exists(i => i.v > 0)\nf(Item)",
            json!(true),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\n$Item.FindLast(i => i.v > 0).v",
            json!(2),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\nItem[1:].ConvertAll(i => i.v)",
            json!([2]),
        ),
        (
            "class Item\nItem(v=1)\nItem.list().FindIndex(i => i.v > 0)",
            json!(0),
        ),
        (
            "class Base\nclass Part extends Base\nPart(v=3)\n[Base.Find(b => b), Base.FindAll(b => b).length, Part.Find(p => p).v, Part.IndexOf(Part.Find(p => p))]",
            json!([null, 0, 3, 0]),
        ),
        (
            "class Empty\n[Empty.Find(e => e), Empty.FindIndex(e => e), Empty.Exists(e => e), Empty.TrueForAll(e => e), Empty.IndexOf(1)]",
            json!([null, -1, false, true, -1]),
        ),
        ("class List\nList(v=1)\nList.Find(m => m).v", json!(1)),
        (
            "class T\nT(v=1)\nT(v=2)\nT.Find(t => t.v > 1).v = 7\nT.ConvertAll(t => t.v)",
            json!([1, 7]),
        ),
    ] {
        gives_as_spelled(source, &respelled(source), expected);
    }
    for (source, spelled, expected) in [
        (
            "class Tool:\n    def Exists() => 7\nt = Tool()\n[Tool.Exists(x => true), t.Exists()]",
            "class Tool:\n    def Exists() => 7\nt = Tool()\n[Tool.some(x => true), t.Exists()]",
            json!([true, 7]),
        ),
        (
            "class Tool:\n    def Find() => 7\nt = Tool()\nTool()\n[Tool.Find(x => true) == t, t.Find(), Tool.FindLastIndex(x => true)]",
            "class Tool:\n    def Find() => 7\nt = Tool()\nTool()\n[Tool.find(x => true) == t, t.Find(), Tool.findLastIndex(x => true)]",
            json!([true, 7, 1]),
        ),
    ] {
        gives_as_spelled(source, spelled, expected);
    }
}

#[test]
fn a_standing_call_reads_its_name_on_each_evaluation() {
    for (alias, _) in ALIASES {
        let argument = if SEARCHES.contains(&alias) {
            "1"
        } else {
            "x => x"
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
            (format!("xs = {{{alias}: v => 7}}"), json!(7)),
            ("xs = {a: 1}".to_string(), json!(null)),
            ("xs = null".to_string(), json!(null)),
        ] {
            let source = format!("{standing}{reassigned}\nys");
            assert_eq!(outcome(&source), Ok(expected), "{source}");
        }
    }
    assert_eq!(
        outcome("xs = [3, 1]\nn = xs.indexOf(\"b\")\nxs = \"abc\"\nn"),
        Ok(json!(1))
    );
}

#[test]
fn errors_name_the_accepted_spelling_and_other_receivers_keep_their_errors() {
    for (call, message) in [
        ("xs.Find(5)", "find expects a function"),
        ("xs.Find()", "find expects a function"),
        ("xs.FindLast(5)", "findLast expects a function"),
        ("xs.FindLast()", "findLast expects a function"),
        ("xs.FindIndex(5)", "findIndex expects a function"),
        ("xs.FindIndex()", "findIndex expects a function"),
        ("xs.FindIndex(2, x => x)", "findIndex expects a function"),
        ("xs.FindLastIndex(5)", "findLastIndex expects a function"),
        ("xs.FindLastIndex()", "findLastIndex expects a function"),
        (
            "xs.FindLastIndex(2, x => x)",
            "findLastIndex expects a function",
        ),
        ("xs.FindAll(5)", "filter expects a function"),
        ("xs.FindAll()", "filter expects a function"),
        ("xs.ConvertAll(5)", "map expects a function"),
        ("xs.ConvertAll()", "map expects a function"),
        ("xs.Exists(5)", "some expects a function"),
        ("xs.Exists()", "some expects a function"),
        ("xs.TrueForAll(5)", "every expects a function"),
        ("xs.TrueForAll()", "every expects a function"),
        ("Item.Find(\"v\")", "find expects a function"),
        ("Item.FindAll(\"v\")", "filter expects a function"),
        ("Item.TrueForAll(null)", "every expects a function"),
    ] {
        let source = format!("xs = [1, 2]\nclass Item\nItem(v=1)\n{call}");
        let error = failure(&source);
        assert_eq!(error, raised(ErrorKind::Type, message, 4), "{call}");
        assert_eq!(error, failure(&respelled(&source)), "{call}");
    }
    for (alias, spelling) in ALIASES {
        let (argument, rendered) = if SEARCHES.contains(&alias) {
            ("1", "1")
        } else {
            ("x => x", "function()")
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
                "text = \"swift\"\nf = x => x\nd = Date(0)\no = {{{alias}: 5}}\n{receiver}.{alias}({argument})"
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
    for name in [
        "Add",
        "AddRange",
        "Insert",
        "InsertRange",
        "Remove",
        "RemoveAt",
        "RemoveRange",
        "RemoveAll",
        "Clear",
        "Sort",
        "Reverse",
        "ForEach",
        "GetRange",
        "BinarySearch",
        "CopyTo",
        "ToArray",
        "Capacity",
        "findAll",
        "exists",
        "trueForAll",
        "convertAll",
        "findlast",
        "FINDALL",
        "FindAllBy",
        "find_all",
        "indexof",
        "LASTINDEXOF",
        "Finds",
    ] {
        for (receiver, label) in [("[3]", "[3]"), ("xs", "xs"), ("Item", "Item")] {
            let source = format!("xs = [1]\nclass Item\nItem()\n{receiver}.{name}(x => x)");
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
        ("xs = [1, 2]\ntypeof xs.Find", Ok(json!("undefined"))),
        (
            "xs = [1, 2]\n[xs.Find, xs.Count, xs.Capacity, xs.IndexOf]",
            Ok(json!([null, null, null, null])),
        ),
        ("xs = [1, 2]\nf = xs.FindAll\nf", Ok(json!(null))),
        ("xs = [1, 2]\ndelete xs.FindAll\nxs", Ok(json!([1, 2]))),
        ("class Item\nItem()\nItem.Exists", Ok(json!(null))),
        ("[1, 2].ConvertAll", Ok(json!(null))),
        ("o = {Find: n => n + 1}\no.Find(2)", Ok(json!(3))),
        ("o = {IndexOf: 5}\no.IndexOf", Ok(json!(5))),
        (
            "o = {Exists: 5}\no.Exists()",
            Err("TypeError: obj:0.Exists is not a function (line 2, column 1)"),
        ),
        ("o = {a: 1}\ntypeof o.Find(x => x)", Ok(json!("undefined"))),
        (
            "class Tool:\n    def FindAll() => 7\nTool().FindAll()",
            Ok(json!(7)),
        ),
        ("class C\nc = C(IndexOf=1)\nc.IndexOf", Ok(json!(1))),
        ("class A\na = A()\na.ConvertAll(x => x)", Ok(json!(null))),
        (
            "class A:\n    def Find() => 4\nA()\n$A.top = $A.Find()\nA.map(a => a.top)",
            Ok(json!([4])),
        ),
        (
            "class A\nA(points=[1])\n$A.top = $A.Find(x => x)\nA.map(a => a.top)",
            Ok(json!([null])),
        ),
        (
            "marks = []\nx = null\nx.Find(marks.push(1))\nx.IndexOf(marks.push(2))\nmarks.length",
            Ok(json!(0)),
        ),
        (
            "o = {}\nmarks = []\no.missing.FindAll(marks.push(1))\nmarks.length",
            Ok(json!(0)),
        ),
        ("undefined.Exists()", Ok(json!(null))),
        ("Exists = 3\nExists + 1", Ok(json!(4))),
        ("def ConvertAll(x) => x * 2\nConvertAll(4)", Ok(json!(8))),
        ("x = 1\nx is Exists", Ok(json!("Exists"))),
        ("x = 1\nx is IndexOf", Ok(json!("IndexOf"))),
        (
            "xs = [1, 2]\nxs |> FindAll",
            Err("TypeError: FindAll is not an operation"),
        ),
        (
            "\"abc\".IndexOf(\"b\")",
            Err("TypeError: abc.IndexOf is not a function (line 1, column 1)"),
        ),
        ("\"abc\".indexOf(\"b\")", Ok(json!(1))),
        (
            "\"abc\".Find(x => x)",
            Err("TypeError: abc.Find is not a function (line 1, column 1)"),
        ),
        (
            "n = 5\nn.Exists(x => x)",
            Err("TypeError: number.Exists is not a function (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nxs?.Find(x => x)",
            Err("SyntaxError: Unexpected '.' (line 2, column 5)"),
        ),
        (
            "xs = [3, 1]\nxs.IndexOf(1 2)",
            Err("SyntaxError: Expected ')' but found number 2 (line 2, column 14)"),
        ),
        (
            "xs = [3, 1]\nxs.IndexOf(...[1])",
            Err("SyntaxError: Unexpected '.' (line 2, column 13)"),
        ),
        (
            "Math.Find(1)",
            Err("TypeError: Math.Find is not a function (line 1, column 1)"),
        ),
        (
            "xs = [3, 1, 4, 1]\n[xs.find(x => x > 1), xs.findLast(x => x > 1), xs.findIndex(x => x < 3), xs.findLastIndex(x => x > 3), xs.filter(x => x > 1), xs.map(x => x * 2), xs.some(x => x > 3), xs.every(x => x > 0), xs.indexOf(1), xs.lastIndexOf(1)]",
            Ok(json!([3, 4, 1, 2, [3, 4], [6, 2, 8, 2], true, true, 1, 3])),
        ),
    ] {
        assert_eq!(
            outcome(source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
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
        "t = xs.ALIAS(x => x)",
        "t = Item.ALIAS(limit, box)",
        "if xs.ALIAS(x => x).length > 1: flag = 1",
        "$C.r = $C.xs.ALIAS()",
        "f(xs.ALIAS(), [ys.ALIAS(1)])",
        "t = xs.ALIAS(x => x).map(x => x)",
        "t = xs.ALIAS()[0]",
    ];
    let reads_back = [
        "t = xs.ALIAS()",
        "t = Item.ALIAS(limit, box)",
        "$C.r = $C.xs.ALIAS()",
        "f(xs.ALIAS(), [ys.ALIAS(1)])",
        "t = xs.ALIAS()[0]",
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
            "orders = [{Id: 4, Late: false}, {Id: 7, Late: true}, {Id: 9, Late: true}]\nid = 7\n[orders.Find(o => o.Id == id).Late, orders.FindAll(o => o.Late).length]",
            json!([true, 2]),
        ),
        (
            "readings = [3, 8]\nlimit = 5\nreadings.Exists(r => r > limit)",
            json!(true),
        ),
        (
            "tasks = [{Done: true}, {Done: false}]\ntasks.TrueForAll(t => t.Done)",
            json!(false),
        ),
        (
            "prices = [2, 4]\nprices.ConvertAll(p => p * 2)",
            json!([4, 8]),
        ),
        (
            "queue = [{Ready: false}, {Ready: true}]\nqueue.FindIndex(j => j.Ready)",
            json!(1),
        ),
        (
            "ids = [3, 7, 7]\n[ids.IndexOf(7), ids.LastIndexOf(7)]",
            json!([1, 2]),
        ),
        (
            "class Order\nlate = Order.FindAll(o => o.late)\nOrder(late=true)\nOrder(late=false)\nlate.length",
            json!(1),
        ),
        (
            "xs = [1, 2]\n[xs.Find(x => x > 5), xs.FindLast(x => x > 5), [].Find(x => true), xs.FindIndex(x => x > 5), xs.IndexOf(9)]",
            json!([null, null, null, -1, -1]),
        ),
        (
            "[[].TrueForAll(x => false), [].Exists(x => true), [].FindAll(x => true), [].ConvertAll(x => x)]",
            json!([true, false, [], []]),
        ),
        (
            "xs = [3, 4]\nxs.ConvertAll((x, i) => i)",
            json!([null, null]),
        ),
        (
            "xs = [5, 6]\n[xs.Find((x, i) => i == null), xs.FindIndex((x, i) => i == null), xs.TrueForAll((x, i) => i == null)]",
            json!([5, 0, true]),
        ),
        ("[{a: 1}, {a: 1}].LastIndexOf({a: 1})", json!(1)),
    ] {
        assert!(alias_calls(source) > 0, "{source}");
        gives_as_spelled(source, &respelled(source), expected);
    }
    let mut runtime = Runtime::new();
    let missing = runtime
        .run("xs = [1, 2]\n[xs.Find(x => x > 5), typeof xs.FindLast(x => x > 5)]")
        .unwrap();
    assert_eq!(
        missing,
        Value::List(vec![Value::Null, Value::String("null".to_string())])
    );
}

#[test]
fn the_public_runtime_returns_the_query_results() {
    let mut runtime = Runtime::new();
    assert_eq!(
        runtime.run("[3, 1, 2].FindAll(x => x > 1)").unwrap(),
        Value::List(vec![Value::Number(3.0), Value::Number(2.0)])
    );
    assert_eq!(
        runtime.run("[3, 1, 2].Find(x => x > 5)").unwrap(),
        Value::Null
    );
    assert_eq!(
        runtime.run("[3, 1, 2, 1].LastIndexOf(1)").unwrap(),
        Value::Number(3.0)
    );
    assert_eq!(
        runtime.run("[].TrueForAll(x => false)").unwrap(),
        Value::Bool(true)
    );
    assert_eq!(
        runtime.run("[1, 2].ConvertAll(x => x * 3)").unwrap(),
        Value::List(vec![Value::Number(3.0), Value::Number(6.0)])
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-csharp-list-aliases-{label}-{}.nuc",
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
    let program = "moves = [3, 8, 5]\nbig = moves.FindAll(m => m > 4)\nspot = moves.IndexOf(5)\nmoves.push(9)\nclass Seat\nSeat(row=1)\nfront = Seat.Find(s => s.row < 2)\nSeat(row=2)\n[big, spot, front.row, moves.Exists(m => m > 8), moves.TrueForAll(m => m > 2), moves.FindLast(m => m < 9), moves.FindIndex(m => m > 4), moves.FindLastIndex(m => m > 4), moves.LastIndexOf(9), moves.ConvertAll(m => m * 2)]";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "8,5,9,2,1,true,true,5,1,3,3,6,16,10,18\n"),
            (
                &["--json"][..],
                "[[8.0,5.0,9.0],2.0,1.0,true,true,5.0,1.0,3.0,3.0,[6.0,16.0,10.0,18.0]]\n",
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
            &"xs = [3, 1]\nxs.IndexOf(1, 0)\n".replace('\n', newline),
            &["--check"],
        );
        assert!(unmapped.status.success(), "{unmapped:?}");
    }
    let standing = "queue = [3, 1, 2]\nflag = 0\nif queue.FindAll(x => x > 1).Exists(x => x > 4): flag = 1\nqueue.push(5)\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        let spelled = file.run(&respelled(standing), options);
        assert!(written.status.success(), "{options:?} {written:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(
            graph.contains("if(queue.FindAll(function()).Exists(function())) [if]"),
            "{graph}"
        );
        assert_eq!(
            respelled(&graph),
            String::from_utf8(spelled.stdout).unwrap()
        );
    }
    let failed = file.run("xs = [1]\nxs.FindAll(5)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: filter expects a function (line 2, column 1)\n"
    );
    let unmapped = file.run("xs = [1]\nxs.IndexOf(1, 0)\n", &[]);
    assert!(!unmapped.status.success(), "{unmapped:?}");
    assert_eq!(
        String::from_utf8(unmapped.stderr).unwrap(),
        "TypeError: xs.IndexOf is not a function (line 2, column 1)\n"
    );
    let session = "xs = [3, 1]\nys = xs.FindAll(x => x > 1)\nxs.push(2)\nys\nn = xs.IndexOf(2)\nxs.push(9)\nn\nclass Seat\nSeat(row=1)\nSeat.Find(s => s.row > 0).row\nxs.Exists(missing)\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let spelled = repl(&respelled(session).replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, spelled.stdout, "{options:?}");
            assert_eq!(output.stderr, spelled.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[3.0,2.0]\n"
            } else {
                "3,2\n"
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
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.213.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-213-{:04}", index + 1));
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

const SYNTH_CALLS: usize = 21;

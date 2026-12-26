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
    "Nucleoid tags and ranks orders with the Ruby names flat_map uniq max_by min_by and sort_by and keeps them live",
    "Nucleoid searches the books of a class with the Ruby names detect find_index uniq and max_by and follows new and changed books",
    "Nucleoid uses the Ruby names in a class level rule and a function and rolls back a key that is not a function",
];
const REFERENCE_TITLE: &str = "Nucleoid keeps a leaderboard live with the Ruby names sort_by max_by min_by flat_map uniq find_index and detect";
const README_TITLE: &str = "Ruby names keep a playlist's moods and its longest track live";
const EXAMPLES_TITLE: &str =
    "Ruby names keep a support queue's oldest and newest tickets and its first urgent one live";

const ALIASES: [(&str, &str); 7] = [
    ("flat_map", "flatMap"),
    ("max_by", "maxBy"),
    ("min_by", "minBy"),
    ("sort_by", "sortBy"),
    ("find_index", "findIndex"),
    ("uniq", "distinct"),
    ("detect", "find"),
];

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
    ("xs.sort_by(x -> -x)", "xs.sortBy(x -> -x)"),
    ("Item", "Item"),
    ("kind", "kind"),
    ("Empty", "Empty"),
    ("Base", "Base"),
    ("Part", "Part"),
    ("Item.uniq()", "Item.distinct()"),
];

const ARGUMENTS: [&str; 13] = [
    "",
    "x -> x",
    "x -> x > 2",
    "x -> -x",
    "x -> [x, x]",
    "x -> x.v",
    "x -> x % 2",
    "(a, b) -> a - b",
    "3",
    "null",
    "x -> x > 1, 9",
    "limit",
    "chosen = x -> x",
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

const EXCLUDED: [&str; 40] = [
    "each_slice",
    "each_cons",
    "take_while",
    "drop_while",
    "skip_while",
    "find_all",
    "group_by",
    "each_with_index",
    "each_with_object",
    "filter_map",
    "minmax",
    "minmax_by",
    "inject",
    "tally",
    "each",
    "find_last",
    "max_by_key",
    "min_by_key",
    "sort_by_key",
    "sort_unstable_by",
    "position",
    "uniq_by",
    "uniqBy",
    "groupBy",
    "chunked",
    "windowed",
    "flatmap",
    "Flat_map",
    "FLAT_MAP",
    "maxby",
    "max_By",
    "Min_by",
    "sortby",
    "findindex",
    "find_Index",
    "Uniq",
    "UNIQ",
    "Detect",
    "detects",
    "flat__map",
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

fn call_and_twin(
    (receiver, spelled_receiver): (&str, &str),
    (alias, spelling): (&str, &str),
    argument: &str,
) -> (String, String) {
    (
        format!("{receiver}.{alias}({argument})"),
        format!("{spelled_receiver}.{spelling}({argument})"),
    )
}

fn spelled_with(template: &str, name: &str) -> String {
    template.replace("ALIAS", name)
}

fn respelled(source: &str) -> String {
    let mut spelled = source.to_string();
    for (alias, spelling) in ALIASES {
        spelled = spelled.replace(&format!(".{alias}("), &format!(".{spelling}("));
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
    let written = arguments.join(", ");
    match alias {
        "flat_map" => vec![format!("map({written})")],
        "max_by" => vec![format!("minBy({written})"), format!("max({written})")],
        "min_by" => vec![format!("maxBy({written})"), format!("min({written})")],
        "sort_by" => vec![
            "slice()".to_string(),
            format!("sortBy({written}).reverse()"),
        ],
        "find_index" => vec![
            format!("findLastIndex({written})"),
            format!("find({written})"),
        ],
        "uniq" if arguments.is_empty() => vec!["slice()".to_string()],
        "uniq" => vec![format!("map({written})")],
        "detect" => vec![format!("findLast({written})"), format!("filter({written})")],
        _ => panic!("{alias} is not an alias"),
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
    for ((alias, _), expected) in ALIASES.into_iter().zip([3, 6, 3, 4, 4, 4, 3]) {
        let call = format!(".{alias}(");
        let called = own
            .iter()
            .filter(|case| case.source.contains(&call))
            .count();
        assert_eq!(called, expected, "{alias}");
    }
    for form in [
        "orders.flat_map(o -> o.tags).uniq()",
        "orders.sort_by(o -> -o.total).map(o -> o.id)",
        "orders.push({id: 4, tags: [\"green\", \"big\"], total: 8})",
        "Book.detect(b -> b.genre == \"sf\").pages = 280",
        "genres = Book.uniq(b -> b.genre)",
        "Book(title=\"Odes\", pages=96, genre=\"poetry\")",
        "$Team.best = $Team.players.max_by(key).name",
        "def order(team): return team.players.sort_by(key).map(p -> p.name)",
        "try: key = 5 catch:",
        "\"TypeError: maxBy expects a function\"",
        "trailer = scores.min_by(s -> s.pts).who",
        "moods = Track.flat_map(t -> t.tags).uniq()",
        "Track.sort_by(t -> t.secs).map(t -> t.title)",
        "place = tickets.find_index(t -> t.urgent)",
        "tickets.shift()",
    ] {
        assert!(own.iter().any(|case| case.source.contains(form)), "{form}");
    }
    assert!(
        own.iter().any(|case| case
            .source
            .contains("[\"bob\", -1, [\"cy\", \"ann\", \"bob\"]]")),
        "a search without a match gives -1"
    );
    assert_eq!(written, 6);
    assert_eq!(calls, 29);
    assert_eq!(assertions, 7);
    assert_eq!(cases, 1819);
}

#[test]
fn the_audit_finds_every_alias_call_and_nothing_else() {
    for source in [
        "xs.flat_map(x -> x)",
        "Item.max_by(i -> i)",
        "f(x).min_by(1)",
        "$C.xs.sort_by(k)",
        "[1].find_index()",
        "[1].uniq()",
        "xs.detect(f, g, h)",
        "`${xs.uniq()} seen`",
        "f\"{xs.detect(x -> x)} at\"",
        "t = c ? xs.sort_by(f) : []",
        "xs.map(x -> x.uniq())",
        "class B:\n    def uniq() => 1\nB().uniq()",
        "o = {detect: () => 1}\no.detect()",
        "xs.uniq\nys.max_by(f)",
        "xs.sort_by { x -> x }\nys.min_by(f)",
    ] {
        assert!(alias_calls(source) > 0, "{source}");
    }
    for source in [
        "xs.flatMap(x -> x)",
        "xs.uniq",
        "xs.sort_by { x -> x }",
        "uniq(xs)",
        "detect = xs.find(x -> x)",
        "\"xs.uniq()\"",
        "# xs.max_by(f)\nx = 1",
        "xs.Uniq()",
        "xs.flatmap(f)",
        "xs.max_by_key(f)",
        "xs.find_all(f)",
        "xs.each_slice(2)",
        "xs.distinct()",
        "xs.find(f)",
        "x is uniq",
        "record = {detect: 1}\nrecord.detect",
        "class B:\n    def sort_by(f) => 1",
    ] {
        assert_eq!(alias_calls(source), 0, "{source}");
    }
    assert_eq!(
        alias_calls(
            "[a.flat_map(f), b.uniq(), c.max_by(k), d.min_by(k), e.sortBy(k), f.detect(p)]"
        ),
        5
    );
    assert_eq!(
        respelled(
            "xs.flat_map(f)\nxs.max_by(k)\nxs.min_by(k)\nxs.sort_by(k)\nxs.find_index(p)\nxs.uniq()\nxs.uniq(k)\nxs.detect(p)\nxs.uniq\nxs.detect_all(p)"
        ),
        "xs.flatMap(f)\nxs.maxBy(k)\nxs.minBy(k)\nxs.sortBy(k)\nxs.findIndex(p)\nxs.distinct()\nxs.distinct(k)\nxs.find(p)\nxs.uniq\nxs.detect_all(p)"
    );
    let (arguments, rest) = split_call("a, f(b, c), \"d, e\", [1, 2]) + 1");
    assert_eq!(arguments, ["a", "f(b, c)", "\"d, e\"", "[1, 2]"]);
    assert_eq!(rest, " + 1");
    assert_eq!(
        confusions("sort_by", &["k".to_string()]),
        ["slice()", "sortBy(k).reverse()"]
    );
    assert_eq!(confusions("uniq", &[]), ["slice()"]);
    assert_eq!(confusions("uniq", &["k".to_string()]), ["map(k)"]);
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
    assert_eq!(rewrites, 29);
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
    assert_eq!(calls, 29);
    assert_eq!(separated, 51);
}

#[test]
fn the_new_cases_stand_after_nuc_134_and_before_the_cases_that_followed_it() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid preserves collection alias errors and rollback",
            "Nucleoid computes floating point absolute values with fabs",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid collects and selects live collections with Ruby spellings",
            "Nucleoid keeps fabs absolute values live",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Copies keep a game's move log live while a snapshot keeps the opening",
            "LINQ names keep a shopping cart's total and its big items live",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Copies of a class list share its instances and follow new ones",
            "LINQ names keep a fleet's free trucks and its lightest load live",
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
        .split_once("### Ruby enumerable method aliases\n\n```\n")
        .expect("the language reference documents the Ruby enumerable aliases");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected.as_deref(),
        Some(
            "[[\"di\",\"bo\",\"ana\",\"cy\"],\"di\",\"ana\",[\"red\",\"blue\",\"green\"],1,\"ana\"]"
        )
    );
    for line in [
        "items.flat_map(f)  items.uniq()        Ruby spellings: exactly items.flatMap(f), items.distinct(); uniq(f) is distinct(f) (NUC 220)",
        "items.max_by(f)  Name.min_by(f)        Ruby spellings: exactly items.maxBy(f), Name.minBy(f); sort_by(f) is sortBy(f) (NUC 220)",
        "items.find_index(f)  items.detect(f)   Ruby spellings: exactly items.findIndex(f), items.find(f); -1 or null without a match (NUC 220)",
        "the Ruby enumerable aliases `flat_map`, `max_by`, `min_by`, `sort_by`, `find_index`, `uniq` and `detect` of `flatMap`, `maxBy`, `minBy`, `sortBy`, `findIndex`, `distinct` and `find` ([NUC 220](nuc-0220.md))",
        "[root contract](../nucleoid.spec.md#ruby-enumerable-method-aliases)",
        "[NUC 220](nuc-0220.md) adds seven methods of Ruby's `Enumerable` to lists",
        "`leader = scores.max_by(function()).who`",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let collection = reference
        .find("\n### Ruby collection method aliases\n")
        .unwrap();
    let enumerable = reference
        .find("\n### Ruby enumerable method aliases\n")
        .unwrap();
    let flat_mapping = reference.find("\n### Reactive flat mapping\n").unwrap();
    assert!(collection < enumerable && enumerable < flat_mapping);
    for (document, link, contract) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 220](docs/nuc-0220.md)",
            "[root contract](nucleoid.spec.md#ruby-enumerable-method-aliases)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 220](nuc-0220.md)",
            "[root contract](../nucleoid.spec.md#ruby-enumerable-method-aliases)",
        ),
    ] {
        let document = document.replace("\r\n", "\n");
        assert!(document.contains(link), "{link}");
        assert!(document.contains(contract), "{contract}");
        let copies = document.find("\n## List copy method aliases\n").unwrap();
        let enumerable = document
            .find("\n## Ruby enumerable method aliases\n")
            .unwrap();
        let linq = document
            .find("\n## C# LINQ query method aliases\n")
            .unwrap();
        assert!(copies < enumerable && enumerable < linq, "{link}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let collection = specification
        .find("\n## Ruby collection method aliases\n")
        .unwrap();
    let flat_mapping = specification.find("\n## Reactive flat mapping\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## Ruby enumerable method aliases\n")
        .expect("the specification states the Ruby enumerable aliases");
    assert!(collection < before.len() && before.len() < flat_mapping);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 220](docs/nuc-0220.md)",
        "`TypeError(\"findIndex expects a function\")`",
        "`TypeError(\"maxBy expects a function\")`",
        "`TypeError(\"find expects a function\")`",
        "`TypeError(\"distinct expects a function\")`",
        "`TypeError(\"abc.uniq is not a function\")`",
        "`TypeError(\"abc.detect is not a function\")`",
        "`top = xs.max_by(function())`",
        "`[3, 1, 2].uniq(x -> x % 2)` is `[1, 0]`",
        "`tests/ruby_enumerable_aliases.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

fn agreed_outcome(
    written: &mut Runtime,
    longhand: &mut Runtime,
    program: &str,
    twin: &str,
) -> Result<serde_json::Value, String> {
    let result = outcome_in(written, program).map_err(|error| respelled(&error));
    assert_eq!(result, outcome_in(longhand, twin), "{program}");
    result
}

fn same_outcome(context: &str, call: &str, twin: &str) -> bool {
    let written = format!("{SETUP}{}", context.replace("CALL", call));
    let longhand = format!("{SETUP}{}", context.replace("CALL", twin));
    assert!(alias_calls(&written) > 0, "{written}");
    assert_eq!(alias_calls(&longhand), 0, "{longhand}");
    agreed_outcome(
        &mut Runtime::new(),
        &mut Runtime::new(),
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
                    results += usize::from(same_outcome(context, &call, &twin));
                    programs += 1;
                }
                for (argument, _, _) in RAISING_ARGUMENTS {
                    let (call, twin) = call_and_twin(receivers, names, argument);
                    assert!(!same_outcome(context, &call, &twin), "{call}");
                    programs += 1;
                }
            }
        }
    }
    assert_eq!(programs, 19 * 5 * 7 * 16);
    assert_eq!(results, GRID_RESULTS);
}

const GRID_RESULTS: usize = 6080;

struct Generator(u64);

impl Generator {
    fn pick(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound
    }
}

const ITEMS: [&str; 18] = [
    "0", "-0", "1", "2", "-3", "2.5", "\"10\"", "\"9\"", "\"a\"", "\"b\"", "true", "false", "null",
    "[1]", "[]", "[2, 3]", "{v: 1}", "{v: -2}",
];

const SELECTORS: [&str; 12] = [
    "x -> x",
    "x -> -x",
    "x -> x.v",
    "x -> [x]",
    "x -> x > 1",
    "x -> x == null",
    "x -> typeof x",
    "x -> x + \"\"",
    "(a, b) -> a",
    "x -> 1",
    "3",
    "x -> nothing",
];

#[test]
fn generated_lists_give_what_the_accepted_spellings_give() {
    let mut generator = Generator(220);
    let mut compared = 0;
    let mut results = 0;
    for _ in 0..150 {
        let length = generator.pick(7);
        let items: Vec<&str> = (0..length)
            .map(|_| ITEMS[generator.pick(ITEMS.len())])
            .collect();
        let list = format!("[{}]", items.join(", "));
        for (alias, spelling) in ALIASES {
            for _ in 0..2 {
                let selector = SELECTORS[generator.pick(SELECTORS.len())];
                let argument = if alias == "uniq" && generator.pick(2) == 0 {
                    ""
                } else {
                    selector
                };
                let written =
                    format!("xs = {list}\nt = xs.{alias}({argument})\n[t, xs.{alias}({argument})]");
                let longhand = format!(
                    "xs = {list}\nt = xs.{spelling}({argument})\n[t, xs.{spelling}({argument})]"
                );
                let result = agreed_outcome(
                    &mut Runtime::new(),
                    &mut Runtime::new(),
                    &written,
                    &longhand,
                );
                results += usize::from(result.is_ok());
                compared += 1;
            }
        }
    }
    assert_eq!(compared, 150 * 7 * 2);
    assert_eq!(results, GENERATED_RESULTS);
}

const GENERATED_RESULTS: usize = 1781;

#[test]
fn ruby_and_rust_readings_follow_the_accepted_spellings() {
    for (source, expected) in [
        ("[3, 1, 2].uniq(x -> x % 2)", json!([1, 0])),
        (
            "xs = [3, 1, 2]\n[xs.uniq(x -> x % 2), xs.map(x -> x % 2).uniq()]",
            json!([[1, 0], [1, 0]]),
        ),
        ("[1, 1.0].uniq()", json!([1])),
        (
            "[[1], [1], {a: 1}, {a: 1}, \"1\", 1].uniq()",
            json!([[1], {"a": 1}, "1", 1]),
        ),
        (
            "xs = [{k: 1, n: \"a\"}, {k: 0, n: \"b\"}, {k: 1, n: \"c\"}]\n[xs.sort_by(x -> x.k).map(x -> x.n), xs.max_by(x -> x.k).n, xs.min_by(x -> -x.k).n]",
            json!([["b", "a", "c"], "a", "a"]),
        ),
        (
            "xs = [3, 1, 3]\n[xs.find_index(x -> x == 3), xs.indexOf(3), xs.find_index(x -> x > 5)]",
            json!([0, 0, -1]),
        ),
        (
            "xs = [3, 1, 3]\n[xs.detect(x -> x < 3, x -> 0), xs.detect(x -> x > 5, 0)]",
            json!([1, null]),
        ),
        ("[3, 1, 2].max_by(x -> x, 2)", json!(3)),
        (
            "m = [].max_by(x -> x)\nn = [].min_by(x -> x)\n[m, n, typeof [].max_by(x -> x)]",
            json!([null, null, "undefined"]),
        ),
        (
            "[[1, \"a\"].max_by(x -> x), [\"a\", 1].max_by(x -> x), [\"10\", \"9\"].max_by(x -> x)]",
            json!([1, "a", "9"]),
        ),
        (
            "[[2, null].max_by(x -> x), typeof [{v: 1}, 2].max_by(x -> x), typeof [3, 1].sort_by(x -> x.v / 0)]",
            json!([2, "undefined", "undefined"]),
        ),
        (
            "xs = [3, 1, 2]\n[xs.sort_by((a, b) -> a - b), xs.sort_by((a, b) -> b - a), xs.max_by((a, b) -> a - b)]",
            json!([[1, 2, 3], [3, 2, 1], 3]),
        ),
        (
            "xs = [{v: 3}, {v: 1}]\n[typeof xs.sort_by((a, b) -> a.v - b.v), typeof xs.max_by((a, b) -> a.v - b.v), xs.sort_by(a -> a.v).map(a -> a.v)]",
            json!(["undefined", "undefined", [1, 3]]),
        ),
        (
            "xs = [3, 1]\nys = xs.sort_by(x -> x)\nys.push(9)\n[xs, ys]",
            json!([[3, 1], [1, 3, 9]]),
        ),
        (
            "[[1, 2].flat_map(x -> x), [[1, [2]], [3]].flat_map(x -> x), [1, 2].flat_map(x -> [x, [x]])]",
            json!([[1, 2], [1, [2], 3], [1, [1], 2, [2]]]),
        ),
    ] {
        gives_as_spelled(source, &respelled(source), expected);
    }
    for (call, message) in [
        ("xs.find_index(3)", "findIndex expects a function"),
        (
            "xs.find_index(\"v\", x -> x)",
            "findIndex expects a function",
        ),
        ("xs.max_by(2)", "maxBy expects a function"),
        ("xs.min_by(2, x -> x)", "minBy expects a function"),
        ("xs.max_by()", "maxBy expects a function"),
        ("xs.sort_by(null)", "sortBy expects a function"),
        ("xs.flat_map()", "flatMap expects a function"),
        ("xs.detect()", "find expects a function"),
        ("xs.detect(1)", "find expects a function"),
        ("xs.uniq(5)", "distinct expects a function"),
        ("[].uniq(5)", "distinct expects a function"),
        ("[].min_by(1)", "minBy expects a function"),
        ("Item.find_index(1)", "findIndex expects a function"),
        ("Item.uniq(null)", "distinct expects a function"),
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
        assert_eq!(
            outcome(&format!(
                "log = []\ndef f():\n    log.push(\"receiver\")\n    return [1]\ndef g(name):\n    log.push(name)\n    return x -> x\nf().{alias}(g(\"a\"), g(\"b\"))\nlog"
            )),
            Ok(json!(["receiver", "a", "b"])),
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
        let source =
            format!("xs = [5, 6]\nseen = []\nxs.{alias}((x, i) -> seen.push([x, i]))\nseen");
        assert_eq!(outcome(&source), outcome(&respelled(&source)), "{source}");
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
            "Item.sort_by(i -> i.v > limit)",
            "Item.sortBy(i -> i.v > limit)",
        ),
    ] {
        for names in ALIASES {
            for argument in [
                "",
                "x -> x",
                "limit",
                "x -> x, limit, box",
                "x -> x.v > limit",
            ] {
                let (call, twin) = call_and_twin(receivers, names, argument);
                let mut written = Runtime::new();
                let mut longhand = Runtime::new();
                let result = agreed_outcome(
                    &mut written,
                    &mut longhand,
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
        "{SETUP}a = xs.sort_by(x -> x > limit)\nb = Item.detect(i -> i.v > 3)\nc = box.xs.uniq()\nd = xs.value.max_by(x -> x)\ne = Item.flat_map(i -> [i.v]).find_index(v -> v < 4)\nf = nested.flat_map(n -> n).min_by(n -> -n)"
    );
    let mut runtime = Runtime::new();
    runtime.run(&declared).unwrap();
    let mut spelled = Runtime::new();
    spelled.run(&respelled(&declared)).unwrap();
    let reads: Vec<String> = ["a", "b", "c", "d", "e", "f"]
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

const DECLARED_READS: &str = "a: xs,limit | b: $Item,obj:0.v | c: box,obj:0.xs | d:  | e: $Item,obj:0.v,obj:1.v,obj:2.v | f: nested";

const DEPENDENCY_RESULTS: usize = 176;

#[test]
fn queries_stay_live_roll_back_and_follow_instances_created_before_and_after() {
    let mut compared = 0;
    compared += behaves_as_spelled(&[
        "queue = [3, 1, 4, 1, 5]",
        "spread = queue.flat_map(x -> [x, -x])",
        "top = queue.max_by(x -> x)",
        "low = queue.min_by(x -> x)",
        "order = queue.sort_by(x -> -x)",
        "seen = queue.uniq()",
        "at = queue.find_index(x -> x > 3)",
        "hit = queue.detect(x -> x < 2)",
        "[spread, top, low, order, seen, at, hit]",
        "queue.push(9)",
        "[top, order, seen, at]",
        "queue.pop()",
        "queue = [2, 2]",
        "[spread, top, low, order, seen, at, hit]",
        "if order.find_index(x -> x > 5) >= 0: throw \"big\"",
        "try: queue.push(7, 8) catch: queue",
        "[queue, order]",
    ]);
    compared += behaves_as_spelled(&[
        "class Seat",
        "a = Seat(row=2, zone=\"east\")",
        "zones = Seat.uniq(s -> s.zone)",
        "front = Seat.min_by(s -> s.row)",
        "b = Seat(row=1, zone=\"west\")",
        "[zones, front.row, Seat.find_index(s -> s.row < 2), Seat.sort_by(s -> s.row).length]",
        "a.row = 0",
        "[zones, front.row, Seat.detect(s -> s.row > 0).zone, Seat.max_by(s -> s.row).row]",
        "Seat.remove(a)",
        "[zones, front.row, Seat.flat_map(s -> [s.row, s.zone])]",
        "kind = Seat",
        "more = kind.sort_by(s -> -s.row)",
        "Seat(row=4, zone=\"east\")",
        "[zones, more.length, kind.find_index(s -> s.row > 3), kind.detect(s -> s == b).zone]",
    ]);
    compared += behaves_as_spelled(&[
        "class Track",
        "t1 = Track(points=[1, 2, 5])",
        "$Track.peak = $Track.points.max_by(p -> p)",
        "$Track.order = $Track.points.sort_by(p -> -p)",
        "t2 = Track(points=[3])",
        "[t1.peak, t2.peak, t1.order, t2.order]",
        "t1.points.push(7)",
        "[t1.peak, t1.order]",
        "try: t2.points = 7 catch: t2.points",
        "[t2.points, t2.peak]",
        "$Track.first = $Track.points.find_index(p -> p > 1)",
        "Track(points=[])",
        "Track.map(t -> [t.peak, t.order, t.first])",
    ]);
    compared += behaves_as_spelled(&[
        "xs = [3, 1, 2]",
        "flag = 0",
        "if xs.sort_by(x -> -x).find_index(x -> x > 3) == 0: flag = 1",
        "xs.push(5)",
        "flag",
        "[xs.uniq().length, xs.flat_map(x -> [x]).detect(x -> x > 2)]",
        "[xs.max_by(x -> -x), xs.min_by(x -> -x), xs.sort_by(x -> x)]",
        "xs.sort_by(x -> x).map(x -> x * 10).find_index(x -> x > 10)",
    ]);
    compared += behaves_as_spelled(&[
        "def tops(list) => list.sort_by(x -> -x).flat_map(x -> [x])",
        "xs = [1, 2, 3, 4]",
        "t = tops(xs)",
        "xs.push(5)",
        "t",
        "f = () => xs.max_by(x -> x % 3)",
        "f()",
        "class Shelf:\n    def low() => this.items.detect(i -> i < 5)",
        "s = Shelf(items=[6, 4, 3])",
        "s.low()",
        "s.items.push(1)",
        "s.low()",
        "def labeled(list):\n    shown = list.uniq()\n    shown.push(shown.find_index(x -> x > 1))\n    return shown",
        "[labeled(xs), xs]",
    ]);
    assert_eq!(compared, 17 + 14 + 13 + 8 + 14);
}

#[test]
fn snapshots_value_suppose_why_and_affects_treat_the_aliases_as_their_spellings() {
    let compared = behaves_as_spelled(&[
        "readings = [21, 19, 24]",
        "live = readings.sort_by(r -> r)",
        "before := readings.sort_by(r -> r)",
        "frozen = readings.value.uniq()",
        "readings = [30, 31, 30]",
        "[live, before, frozen]",
        "whatif = suppose readings.push(40): readings.max_by(r -> r)",
        "[whatif, readings.max_by(r -> r), live.find_index(r -> r > 30)]",
        "suppose readings = []: assert: [readings.uniq(), live], [[], []]",
        "[live, readings]",
        "class Seat",
        "Seat(row=1)",
        "seated := Seat.sort_by(s -> s.row)",
        "Seat(row=2)",
        "[seated.length, Seat.sort_by(s -> s.row).length]",
    ]);
    assert_eq!(compared, 15);
    for (alias, _) in ALIASES {
        let source = format!("{SETUP}t = xs.{alias}(x -> x)\nu = Item.{alias}(i -> i.v > limit)");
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
            Ok(json!(format!("u = Item.{alias}(function())")))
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
        ("[3, 1, 4].find_index(x -> x > 3)", json!(2)),
        ("box = {xs: [5, 4, 5]}\nbox.xs.uniq()", json!([5, 4])),
        ("xs = [[1, 2]]\nxs[0].max_by(x -> -x)", json!(1)),
        ("xs = [1, 2, 3]\nxs[1:].min_by(x -> x)", json!(2)),
        ("(1..=4).sort_by(x -> -x)", json!([4, 3, 2, 1])),
        (
            "xs = [1, 2]\nxs.value.flat_map(x -> [x, x])",
            json!([1, 1, 2, 2]),
        ),
        (
            "xs = [1, 2]\nxs.push(3)\nxs@first.detect(x -> x > 1)",
            json!(2),
        ),
        ("def f() => [5, 6]\nf().find_index(x -> x > 5)", json!(1)),
        ("\"a,b,a\".split(\",\").uniq()", json!(["a", "b"])),
        (
            "xs = [1, 2, 3]\nxs.filter(x -> x > 1).sort_by(x -> -x)",
            json!([3, 2]),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\nItem.max_by(i -> i.v).v",
            json!(2),
        ),
        (
            "class Item\nItem(v=1)\nkind = Item\nkind.find_index(i -> i.v > 0)",
            json!(0),
        ),
        (
            "class Item\nItem(v=1)\ndef f(k) => k.detect(i -> i.v > 0).v\nf(Item)",
            json!(1),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\n$Item.min_by(i -> -i.v).v",
            json!(2),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\nItem[1:].find_index(i -> i.v > 0)",
            json!(0),
        ),
        (
            "class Item\nItem(v=1)\nItem.list().flat_map(i -> [i.v]).length",
            json!(1),
        ),
        (
            "class Base\nclass Part extends Base\nPart(v=3)\n[Base.find_index(b -> b), Base.uniq(), typeof Base.max_by(b -> b.v), Part.detect(p -> p.v > 1).v, Part.uniq(p -> p.v)]",
            json!([-1, [], "undefined", 3, [3]]),
        ),
        (
            "class List\nList(v=1)\nList.find_index(m -> m.v > 0)",
            json!(0),
        ),
        (
            "class T\nT(v=1)\nT(v=2)\nT.sort_by(t -> -t.v)[0].v = 7\nT.map(t -> t.v)",
            json!([1, 7]),
        ),
    ] {
        gives_as_spelled(source, &respelled(source), expected);
    }
    for (source, spelled, expected) in [
        (
            "class Tool:\n    def uniq() => 7\nt = Tool()\nTool()\n[Tool.uniq().length, t.uniq()]",
            "class Tool:\n    def uniq() => 7\nt = Tool()\nTool()\n[Tool.distinct().length, t.uniq()]",
            json!([2, 7]),
        ),
        (
            "class Tool:\n    def detect(f) => 7\nt = Tool()\nTool()\n[Tool.detect(x -> x == t) == t, t.detect(1), Tool.max_by(x -> 1) == t]",
            "class Tool:\n    def detect(f) => 7\nt = Tool()\nTool()\n[Tool.find(x -> x == t) == t, t.detect(1), Tool.maxBy(x -> 1) == t]",
            json!([true, 7, true]),
        ),
    ] {
        gives_as_spelled(source, spelled, expected);
    }
}

#[test]
fn a_standing_call_reads_its_name_on_each_evaluation() {
    for (alias, _) in ALIASES {
        let standing = format!("xs = [1, 2]\nys = xs.{alias}(x -> x)\n");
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
            (format!("xs = {{{alias}: f -> 7}}"), json!(7)),
            ("xs = {a: 1}".to_string(), json!(null)),
            ("xs = null".to_string(), json!(null)),
        ] {
            let source = format!("{standing}{reassigned}\nys");
            assert_eq!(outcome(&source), Ok(expected), "{source}");
        }
    }
    assert_eq!(
        outcome("xs = [3, 1]\nd = xs.find(x -> x > 2)\nxs = \"abc\"\nd"),
        Ok(json!(-1))
    );
    assert_eq!(
        outcome("xs = [3, 1, 3]\nn = xs.distinct()\ntry: xs = \"aba\" catch: [error, n]"),
        Ok(json!(["TypeError: aba.distinct is not a function", [3, 1]]))
    );
}

#[test]
fn errors_name_the_accepted_spelling_and_other_receivers_keep_their_errors() {
    for (alias, spelling) in ALIASES {
        for name in [alias, spelling] {
            assert_eq!(
                failure(&format!("xs = [1, 2]\nxs.{name}(x -> x)(1)")),
                raised(
                    ErrorKind::Type,
                    &format!("xs.{name}(function()) is not a function"),
                    2
                )
            );
        }
        for (receiver, label) in [
            ("\"ab\"", "ab."),
            ("text", "ruby."),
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
                "text = \"ruby\"\nf = x -> x\nd = Date(0)\no = {{{alias}: 5}}\n{receiver}.{alias}(x -> x)"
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
                failure(&format!("{name}.{alias}(x -> x)")),
                raised(ErrorKind::Reference, &format!("{name} is not defined"), 1)
            );
        }
        assert_eq!(
            failure(&format!("class Math\nMath(v=1)\nMath.{alias}(x -> x)")),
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
            let source = format!("xs = [1]\nclass Item\nItem()\n{receiver}.{name}(x -> x)");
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
        (
            "xs = [1, 2]\n[typeof xs.flat_map, typeof xs.max_by, typeof xs.min_by, typeof xs.sort_by, typeof xs.find_index, typeof xs.uniq, typeof xs.detect]",
            Ok(json!([
                "undefined",
                "undefined",
                "undefined",
                "undefined",
                "undefined",
                "undefined",
                "undefined"
            ])),
        ),
        (
            "xs = [1, 2]\n[xs.uniq, xs.detect, xs.sort_by]",
            Ok(json!([null, null, null])),
        ),
        ("xs = [1, 2]\nf = xs.uniq\nf", Ok(json!(null))),
        ("xs = [1, 2]\ndelete xs.uniq\nxs", Ok(json!([1, 2]))),
        ("class Item\nItem()\nItem.detect", Ok(json!(null))),
        ("[1, 2].max_by", Ok(json!(null))),
        (
            "o = {uniq: () -> \"own\", detect: f -> 7, flat_map: f -> f(2)}\n[o.uniq(), o.detect(5), o.flat_map(x -> x * 3)]",
            Ok(json!(["own", 7, 6])),
        ),
        ("o = {max_by: 5}\no.max_by", Ok(json!(5))),
        (
            "o = {max_by: 5}\no.max_by(x -> x)",
            Err("TypeError: obj:0.max_by is not a function (line 2, column 1)"),
        ),
        (
            "o = {a: 1}\ntypeof o.detect(x -> x)",
            Ok(json!("undefined")),
        ),
        (
            "class Tool:\n    def sort_by(f) => 7\nTool().sort_by(x -> x)",
            Ok(json!(7)),
        ),
        ("class C\nc = C(uniq=1)\nc.uniq", Ok(json!(1))),
        ("class A\na = A()\na.find_index(x -> x)", Ok(json!(null))),
        (
            "class A:\n    def uniq() => 4\nA()\n$A.top = $A.uniq()\nA.map(a -> a.top)",
            Ok(json!([4])),
        ),
        (
            "class A\nA(v=1)\n$A.w = $A.sort_by(x -> x)\nA.map(a -> a.w)",
            Ok(json!([null])),
        ),
        (
            "marks = []\nx = null\nx.flat_map(marks.push(1), 2)\nx.uniq(marks.push(2))\nmarks.length",
            Ok(json!(0)),
        ),
        (
            "o = {}\nmarks = []\no.missing.detect(marks.push(1))\nmarks.length",
            Ok(json!(0)),
        ),
        ("undefined.max_by()", Ok(json!(null))),
        ("uniq = 3\nuniq + 1", Ok(json!(4))),
        ("def detect(a, b) => a + b\ndetect(2, 3)", Ok(json!(5))),
        ("x = 1\nx is uniq", Ok(json!("uniq"))),
        ("x = 1\nx is sort_by", Ok(json!("sort_by"))),
        (
            "xs = [1, 2]\nxs |> uniq",
            Err("TypeError: uniq is not an operation"),
        ),
        (
            "\"abc\".detect(\"b\")",
            Err("TypeError: abc.detect is not a function (line 1, column 1)"),
        ),
        ("\"abc\".find(\"b\")", Ok(json!(1))),
        (
            "\"aba\".uniq()",
            Err("TypeError: aba.uniq is not a function (line 1, column 1)"),
        ),
        (
            "\"aba\".distinct()",
            Err("TypeError: aba.distinct is not a function (line 1, column 1)"),
        ),
        (
            "\"cab\".sort_by(c -> c)",
            Err("TypeError: cab.sort_by is not a function (line 1, column 1)"),
        ),
        (
            "n = 5\nn.max_by(x -> x)",
            Err("TypeError: number.max_by is not a function (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nxs?.uniq()",
            Err("SyntaxError: Unexpected '.' (line 2, column 5)"),
        ),
        (
            "Math.uniq()",
            Err("TypeError: Math.uniq is not a function (line 1, column 1)"),
        ),
        (
            "xs = [3, 1, 3]\nxs[\"uniq\"]()",
            Err("TypeError: xs[\"uniq\"] is not a function (line 2, column 1)"),
        ),
        (
            "xs = [3, 1]\nxs.sort_by { |x| -x }",
            Err("SyntaxError: Unexpected character '|' (line 2, column 14)"),
        ),
        (
            "xs = [3, 1]\nxs.max_by(&:size)",
            Err("SyntaxError: Unexpected character '&' (line 2, column 11)"),
        ),
        (
            "xs = [3, 1]\nxs.uniq!",
            Err("SyntaxError: Unexpected end of input (line 2, column 9)"),
        ),
        (
            "it = 5\nxs = [3, 1]\nxs.find_index { it > 1 }",
            Ok(json!(true)),
        ),
        (
            "xs = [3, 1, 4, 1, 5]\n[xs.flatMap(x -> [x]), xs.maxBy(x -> x), xs.minBy(x -> x), xs.sortBy(x -> x), xs.findIndex(x -> x > 3), xs.distinct(), xs.find(x -> x > 3)]",
            Ok(json!([
                [3, 1, 4, 1, 5],
                5,
                1,
                [1, 1, 3, 4, 5],
                2,
                [3, 1, 4, 5],
                4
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
        "xs = [3, 1]\nxs.sort_by { x -> -x }",
        "xs = [3, 1]\nxs.uniq { x -> x }",
        "xs = [3, 1, 3]\nxs.uniq() { x -> x }",
        "xs = [3, 1, 3]\nxs.distinct() { x -> x }",
    ] {
        let value = Runtime::new().run(source).unwrap();
        assert!(matches!(value, Value::Function(_)), "{source}");
    }
    assert_eq!(
        failure("xs = [3, 1]\nxs.max_by() { x -> x }"),
        raised(ErrorKind::Type, "maxBy expects a function", 2)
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
        "$C.r = $C.xs.ALIAS(key)",
        "f(xs.ALIAS(), [ys.ALIAS(1, 2)])",
        "t = xs.ALIAS(x -> x).map(x -> x)",
        "t = xs.ALIAS(key)[0]",
    ];
    let reads_back = [
        "t = xs.ALIAS()",
        "t = Item.ALIAS(limit, box)",
        "$C.r = $C.xs.ALIAS(key)",
        "f(xs.ALIAS(), [ys.ALIAS(1, 2)])",
        "t = xs.ALIAS(key)[0]",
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
        ("[[1], [2, 3]].flat_map(x => x)", json!([1, 2, 3])),
        ("[1, 1, 2].uniq()", json!([1, 2])),
        (
            "words = [\"kiwi\", \"fig\", \"banana\"]\nwords.max_by(w -> w.length)",
            json!("banana"),
        ),
        (
            "words = [\"kiwi\", \"fig\", \"banana\"]\nwords.min_by(w -> w.length)",
            json!("fig"),
        ),
        (
            "words = [\"kiwi\", \"fig\", \"banana\"]\nwords.sort_by(w -> w.length)",
            json!(["fig", "kiwi", "banana"]),
        ),
        (
            "scores = [55, 72, 91, 64]\n[scores.find_index(s -> s > 70), scores.detect(s -> s > 70)]",
            json!([1, 72]),
        ),
        (
            "class Job\nnext = Job.detect(j -> j.ready)\nJob(ready=false)\nJob(ready=true, name=\"ship\")\nnext.name",
            json!("ship"),
        ),
        (
            "[[].flat_map(x -> x), typeof [].max_by(x -> x), typeof [].min_by(x -> x), [].sort_by(x -> x), [].find_index(x -> true), [].uniq(), [].detect(x -> true)]",
            json!([[], "undefined", "undefined", [], -1, [], null]),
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
        runtime.run("[[1], [2, 3]].flat_map(x => x)").unwrap(),
        Value::List(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0)
        ])
    );
    assert_eq!(
        runtime.run("[3, 1, 3].uniq()").unwrap(),
        Value::List(vec![Value::Number(3.0), Value::Number(1.0)])
    );
    assert_eq!(
        runtime.run("[3, 1, 2].max_by(x -> -x)").unwrap(),
        Value::Number(1.0)
    );
    assert_eq!(
        runtime.run("[3, 1, 2].min_by(x -> -x)").unwrap(),
        Value::Number(3.0)
    );
    assert_eq!(
        runtime.run("[3, 1, 2].sort_by(x -> x)").unwrap(),
        Value::List(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0)
        ])
    );
    assert_eq!(
        runtime.run("[3, 1, 2].find_index(x -> x > 5)").unwrap(),
        Value::Number(-1.0)
    );
    assert_eq!(
        runtime.run("[3, 1, 2].detect(x -> x > 5)").unwrap(),
        Value::Null
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-ruby-enumerable-aliases-{label}-{}.nuc",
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
    let program = "laps = [62, 58, 61, 57]\nbest = laps.min_by(t -> t)\nfast = laps.find_index(t -> t < 60)\nlaps.push(55)\nclass Rider\nRider(name=\"ann\", team=\"red\")\nRider(name=\"bo\", team=\"blue\")\nteams = Rider.uniq(r -> r.team)\nRider(name=\"cy\", team=\"red\")\n[best, fast, teams, laps.sort_by(t -> -t), laps.max_by(t -> t), laps.detect(t -> t < 60), Rider.flat_map(r -> [r.name])]";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "55,1,red,blue,62,61,58,57,55,62,58,ann,bo,cy\n"),
            (
                &["--json"][..],
                "[55.0,1.0,[\"red\",\"blue\"],[62.0,61.0,58.0,57.0,55.0],62.0,58.0,[\"ann\",\"bo\",\"cy\"]]\n",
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
    }
    let standing = "queue = [3, 1, 2]\nflag = 0\nif queue.sort_by(x -> -x).find_index(x -> x > 4) == 0: flag = 1\nqueue.push(5)\nqueue = [5, 1]\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        let spelled = file.run(&respelled(standing), options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(spelled.status.success(), "{options:?} {spelled:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(
            graph.contains("if(queue.sort_by(function()).find_index(function())==0) [if]"),
            "{graph}"
        );
        assert_eq!(
            respelled(&graph),
            String::from_utf8(spelled.stdout).unwrap()
        );
    }
    let failed = file.run("xs = [1]\nxs.detect(5)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: find expects a function (line 2, column 1)\n"
    );
    let unknown = file.run("xs = [1]\nxs.each_slice(2)\n", &[]);
    assert!(!unknown.status.success(), "{unknown:?}");
    assert_eq!(
        String::from_utf8(unknown.stderr).unwrap(),
        "TypeError: xs.each_slice is not a function (line 2, column 1)\n"
    );
    let session = "xs = [3, 1, 3]\nu = xs.uniq()\nxs.push(2)\nu\nn = xs.max_by(x -> x)\nxs.push(9)\nn\nclass Seat\nSeat(row=1)\nSeat.sort_by(s -> s.row).length\nxs.find_index(missing)\n.exit\n";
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
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.220.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-220-{:04}", index + 1));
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

const SYNTH_CALLS: usize = 15;

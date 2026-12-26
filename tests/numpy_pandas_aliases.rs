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
    "Nucleoid averages multiplies and deduplicates lists with the NumPy and pandas names mean prod and unique and keeps them live",
    "Nucleoid queries the stages of a class with the NumPy and pandas names and follows new changed and deleted stages",
    "Nucleoid uses the NumPy and pandas names in a class level rule a method and a function and rolls back a selector that is not a function",
];
const REFERENCE_TITLE: &str = "Nucleoid keeps a portfolio's mean return growth and return levels live with the NumPy and pandas names mean prod and unique";
const FEATURES_TITLE: &str =
    "NumPy and pandas names keep a network's typical uptime, joint uptime and sites live";
const EXAMPLES_TITLE: &str =
    "NumPy and pandas names keep a production line's yield, typical rate and operators live";
const AVERAGES_TITLE: &str =
    "Nucleoid uses averages in functions methods and conditional expressions";

const ALIASES: [(&str, &str); 3] = [
    ("mean", "average"),
    ("prod", "product"),
    ("unique", "distinct"),
];

const INSTANCE_RECEIVERS: [&str; 3] = ["team", "red", "blue"];

const SETUP: &str = "xs = [3, 1, 4, 1, 5]\nbox = {xs: [5, 4, 5]}\nnested = [[1, 2], [3]]\nwords = [\"b\", \"a\", \"b\"]\nitems = [{v: 3}, {v: 1}]\ncsv = \"a,b,a\"\nclass Item(v): this.v = v\nItem(4)\nItem(2)\nItem(4)\nkind = Item\nclass Empty\nclass Base\nclass Part extends Base\nPart(v=6)\nclass Crew:\n    def mean() => \"own\"\n    def prod() => \"own\"\n    def unique() => \"own\"\nCrew(v=2)\nCrew(v=5)\nlimit = 1\ndef pick() => [7, 8, 7]\n";

const SETUP_LINES: usize = 23;

const RECEIVERS: [(&str, &str); 22] = [
    ("[3, 1, 4, 1]", "[3, 1, 4, 1]"),
    ("xs", "xs"),
    ("box.xs", "box.xs"),
    ("nested", "nested"),
    ("words", "words"),
    ("items", "items"),
    ("xs.value", "xs.value"),
    ("xs[1:]", "xs[1:]"),
    ("nested[0]", "nested[0]"),
    ("(1..=4)", "(1..=4)"),
    ("[]", "[]"),
    ("pick()", "pick()"),
    ("csv.split(\",\")", "csv.split(\",\")"),
    ("xs.filter(x -> x > 1)", "xs.filter(x -> x > 1)"),
    ("xs.unique()", "xs.distinct()"),
    ("Item", "Item"),
    ("kind", "kind"),
    ("Empty", "Empty"),
    ("Base", "Base"),
    ("Part", "Part"),
    ("Crew", "Crew"),
    ("Item.unique()", "Item.distinct()"),
];

const ARGUMENTS: [&str; 14] = [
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
    "x -> nothing",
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

const CONTEXTS: [&str; 8] = [
    "CALL",
    "t = CALL\nt",
    "def f() => CALL\nf()",
    "r = [CALL, true ? CALL : 0]\nr",
    "t = CALL\nxs.push(0)\nbox.xs.push(-9)\nItem(0)\nPart(v=1)\nCrew(v=9)\nlimit = 3\nt",
    "t = CALL\nitems[0].v = 9\nbox.xs = [2]\nItem.remove(Item.first())\nt",
    "class Holder\nHolder()\n$Holder.r = CALL\nHolder()\nxs.push(2)\nItem(7)\nHolder.map(h -> h.r)",
    "t = CALL\ntry: xs = \"ab\" catch: 0\n[t, xs]",
];

const EXCLUDED: [&str; 48] = [
    "Mean",
    "MEAN",
    "Prod",
    "PROD",
    "Unique",
    "UNIQUE",
    "means",
    "prods",
    "products",
    "uniques",
    "avg",
    "nunique",
    "cumprod",
    "argmax",
    "argmin",
    "var",
    "std",
    "tolist",
    "head",
    "tail",
    "nanmean",
    "nanprod",
    "nanstd",
    "meanBy",
    "mean_by",
    "prodBy",
    "uniqueBy",
    "unique_by",
    "drop_duplicates",
    "value_counts",
    "describe",
    "me",
    "mea",
    "pr",
    "pro",
    "un",
    "uni",
    "uniqu",
    "mean_",
    "_mean",
    "prod_",
    "unique_",
    "mean2",
    "gmean",
    "hmean",
    "geomean",
    "ptp",
    "ravel",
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

#[derive(Clone, Copy, Debug, PartialEq)]
enum Site {
    Query,
    Member,
}

fn documents() -> [(&'static str, Vec<common::Case>); 4] {
    [
        ("spec", common::cases(include_str!("../nucleoid.spec.md"))),
        ("reference", common::cases(include_str!("reference.md"))),
        (
            "features",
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
        .chain([REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE])
}

fn find_case(title: &str) -> common::Case {
    let [(_, spec), (_, reference), (_, features), (_, examples)] = documents();
    spec.into_iter()
        .chain(reference)
        .chain(features)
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

fn tokens(source: &str) -> Vec<Token> {
    tokenize(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .into_iter()
        .map(|spanned| spanned.token)
        .collect()
}

fn is_alias(name: &str) -> bool {
    ALIASES.iter().any(|(alias, _)| *alias == name)
}

fn token_calls(source: &str) -> usize {
    tokens(source)
        .windows(3)
        .filter(|window| {
            matches!(window, [Token::Dot, Token::Identifier(name), Token::LeftParen] if is_alias(name))
        })
        .count()
}

fn name_tokens(source: &str) -> usize {
    tokens(source)
        .iter()
        .filter(|token| matches!(token, Token::Identifier(name) if is_alias(name)))
        .count()
}

fn written_calls(source: &str) -> usize {
    ALIASES
        .iter()
        .map(|(alias, _)| source.matches(&format!(".{alias}(")).count())
        .sum()
}

fn held_by_instance(before: &str) -> bool {
    INSTANCE_RECEIVERS.iter().any(|name| {
        before.strip_suffix(name).is_some_and(|head| {
            !head.ends_with(|character: char| {
                character.is_alphanumeric() || character == '_' || character == '.'
            })
        })
    })
}

fn respelled(source: &str) -> String {
    let mut spelled = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(dot) = rest.find('.') {
        let (before, after) = rest.split_at(dot);
        spelled.push_str(before);
        let named = &after[1..];
        let alias = ALIASES.iter().find_map(|(alias, spelling)| {
            named
                .strip_prefix(alias)
                .filter(|tail| tail.starts_with('('))
                .map(|tail| (spelling, tail))
        });
        match alias {
            Some((spelling, tail)) if !held_by_instance(&spelled) => {
                spelled.push('.');
                spelled.push_str(spelling);
                rest = tail;
            }
            _ => {
                spelled.push('.');
                rest = named;
            }
        }
    }
    spelled.push_str(rest);
    spelled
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

fn split_call(rest: &str) -> (Vec<String>, &str) {
    let (arguments, closing) = split_arguments(rest);
    let after = closing
        .strip_prefix(')')
        .unwrap_or_else(|| panic!("{rest} closes its call"));
    (arguments, after)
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

fn confusions(alias: &str, arguments: &[String]) -> Vec<String> {
    let written = arguments.join(", ");
    match alias {
        "mean" => vec![format!("sum({written})"), format!("product({written})")],
        "prod" => vec![format!("sum({written})"), format!("average({written})")],
        "unique" if arguments.is_empty() => vec!["distinct().length".to_string()],
        "unique" => vec![
            format!("distinct({written}).length"),
            format!("filter({written})"),
        ],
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

fn passes(case: &common::Case, source: String, assertions: usize) -> bool {
    let variant = common::Case {
        title: case.title.clone(),
        source,
        expected: case.expected.clone(),
    };
    common::check_with_count(&mut Runtime::new(), &variant, assertions).is_ok()
}

fn sites(case: &common::Case) -> Vec<Site> {
    let assertions = common::assertions::protected_assertions(&tree(&case.source)).len();
    let mut found = Vec::new();
    for (alias, spelling) in ALIASES {
        let call = format!(".{alias}(");
        for (at, _) in case.source.match_indices(&call) {
            let head = &case.source[..at];
            let tail = &case.source[at + call.len()..];
            let spelled = passes(case, format!("{head}.{spelling}({tail}"), assertions);
            let needed = !passes(case, format!("{head}.nonesuch({tail}"), assertions);
            found.push(if spelled && needed {
                Site::Query
            } else {
                Site::Member
            });
        }
    }
    found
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
fn only_the_new_cases_call_the_names_on_lists_and_classes_and_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut queries = 0;
    let mut members = 0;
    let mut assertions = 0;
    let mut kept: Vec<(String, usize)> = Vec::new();
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let calls = alias_calls(&case.source);
        assert_eq!(token_calls(&case.source), calls, "{}", case.title);
        assert_eq!(written_calls(&case.source), calls, "{}", case.title);
        let new = own_titles().any(|title| title == case.title);
        if calls == 0 {
            assert!(!new, "{}", case.title);
            continue;
        }
        let found = sites(case);
        let query_sites = found.iter().filter(|site| **site == Site::Query).count();
        if !new {
            assert_eq!(query_sites, 0, "{}", case.title);
            kept.push((case.title.clone(), found.len()));
            continue;
        }
        written += 1;
        queries += query_sites;
        members += found.len() - query_sites;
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
    assert!(kept.contains(&(AVERAGES_TITLE.to_string(), 4)), "{kept:?}");
    let readme = common::snippets(include_str!("../README.md"), "README.md");
    assert!(!readme.is_empty());
    for block in &readme {
        assert_eq!(name_tokens(&block.source), 0, "{}", block.title);
    }
    assert_eq!(written, 6);
    assert_eq!(queries, 26);
    assert_eq!(members, 3);
    assert_eq!(assertions, 16);
    assert_eq!(cases, 1819);
}

#[test]
fn the_new_cases_use_each_name_and_form_they_document() {
    let own: Vec<common::Case> = own_titles().map(find_case).collect();
    for ((alias, _), expected) in ALIASES.into_iter().zip([6, 6, 6]) {
        let call = format!(".{alias}(");
        let called = own
            .iter()
            .filter(|case| case.source.contains(&call))
            .count();
        assert_eq!(called, expected, "{alias}");
    }
    for form in [
        "typical = sizes.mean()",
        "volume = sizes.prod()",
        "kinds = sizes.unique()",
        "scaled = sizes.prod(size -> size * factor)",
        "spend = orders.mean(order -> order.total)",
        "large = orders.unique(order -> order.total > 5)",
        "[Number.isNaN([].mean()), [].prod(), [].unique()]",
        "typical = Stage.mean(stage -> stage.odds)",
        "passes = Stage.prod(stage -> stage.odds)",
        "teams = Stage.unique(stage -> stage.team)",
        "delete extra",
        "def mean() => this.scores.mean()",
        "$Team.odds = $Team.scores.prod(chance)",
        "def levels(team) => team.scores.unique(score -> score > 4)",
        "league = Team.mean(team -> team.mean())",
        "TypeError(\"product expects a function\")",
        "growth = returns.prod(r -> 1 + r)",
        "sites = Link.unique(link -> link.site)",
        "line[1].rate = 0.5",
    ] {
        assert!(own.iter().any(|case| case.source.contains(form)), "{form}");
    }
    let [first, ..] = SPEC_TITLES;
    let case = find_case(first);
    let mut runtime = Runtime::new();
    let count = common::assertions::protected_assertions(&tree(&case.source)).len();
    common::check_with_count(&mut runtime, &case, count).unwrap();
    assert_eq!(
        outcome_in(&mut runtime, "[volume, scaled, large]"),
        Ok(json!([60, 960, [true, false]]))
    );
}

#[test]
fn the_audit_finds_every_call_of_the_names_and_nothing_else() {
    for source in [
        "xs.mean()",
        "Item.prod(i -> i)",
        "f(x).unique(1)",
        "$C.xs.mean(k)",
        "[1].prod()",
        "xs.unique(f, g, h)",
        "`${xs.unique()} seen`",
        "t = c ? xs.prod(f) : []",
        "xs.map(x -> x.mean())",
        "class B:\n    def mean() => 1\nB().mean()",
        "o = {unique: () => 1}\no.unique()",
        "xs.mean\nys.prod(f)",
    ] {
        assert!(alias_calls(source) > 0, "{source}");
    }
    for source in [
        "xs.average(x -> x)",
        "xs.mean",
        "mean(xs)",
        "mean = xs.average()",
        "\"xs.mean()\"",
        "# xs.prod(f)\nx = 1",
        "xs.Mean()",
        "xs.means()",
        "xs.nunique()",
        "xs.distinct()",
        "x is unique",
        "record = {prod: 1}\nrecord.prod",
        "class B:\n    def unique(f) => 1",
    ] {
        assert_eq!(alias_calls(source), 0, "{source}");
        assert_eq!(token_calls(source), 0, "{source}");
    }
    assert_eq!(
        alias_calls("[a.mean(f), b.unique(), c.prod(k), d.average(k), e.mean()]"),
        4
    );
    assert_eq!(
        name_tokens("mean = 1\nx is unique\nprod(2)\nxs.average()"),
        3
    );
    assert_eq!(
        respelled("xs.mean()\nxs.prod(k)\nxs.unique()\nxs.unique(k)\nxs.mean\nxs.means(p)"),
        "xs.average()\nxs.product(k)\nxs.distinct()\nxs.distinct(k)\nxs.mean\nxs.means(p)"
    );
    assert_eq!(
        respelled(
            "league = Team.mean(team -> team.mean())\nred.mean() + this.scores.mean()\nteam.scores.unique(f)"
        ),
        "league = Team.average(team -> team.mean())\nred.mean() + this.scores.average()\nteam.scores.distinct(f)"
    );
    let (arguments, rest) = split_call("a, f(b, c), \"d, e\", [1, 2]) + 1");
    assert_eq!(arguments, ["a", "f(b, c)", "\"d, e\"", "[1, 2]"]);
    assert_eq!(rest, " + 1");
    assert_eq!(confusions("unique", &[]), ["distinct().length"]);
    assert_eq!(
        confusions("prod", &["k".to_string()]),
        ["sum(k)", "average(k)"]
    );
    let case = common::Case {
        title: "sites".to_string(),
        source: "class Team:\n    def mean() => 7\nteam = Team()\nxs = [2, 4]\nassert: [xs.mean(), team.mean(), xs.unique()], [3, 7, [2, 4]]".to_string(),
        expected: None,
    };
    assert_eq!(sites(&case), [Site::Query, Site::Member, Site::Query]);
}

#[test]
fn the_averages_case_keeps_its_own_mean_method_and_its_exact_results() {
    let case = find_case(AVERAGES_TITLE);
    assert!(
        case.source
            .contains("def mean(): return this.scores.average()")
    );
    assert_eq!(alias_calls(&case.source), 4);
    assert_eq!(sites(&case), [Site::Member; 4]);
    let mut runtime = Runtime::new();
    common::check_with_count(&mut runtime, &case, 2).unwrap();
    assert_eq!(runtime.assertions_run(), 2);
    assert_eq!(
        outcome_in(
            &mut runtime,
            "[league, leader, spread, red.mean(), blue.mean(), Team.mean(team -> team.mean()), Team.average(team -> team.mean())]"
        ),
        Ok(json!([
            3.3333333333333335,
            "red",
            2.666666666666668,
            5,
            4,
            3.3333333333333335,
            3.3333333333333335
        ]))
    );
}

#[test]
fn every_new_case_gives_what_its_accepted_spelling_gives() {
    let mut rewrites = 0;
    for title in own_titles() {
        let case = find_case(title);
        let spelled = respelled(&case.source);
        rewrites += alias_calls(&case.source) - alias_calls(&spelled);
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
    assert_eq!(rewrites, 26);
}

#[test]
fn every_alias_call_of_the_new_cases_is_told_from_its_likely_confusions() {
    let mut separated = 0;
    let mut calls = 0;
    for title in own_titles() {
        let case = find_case(title);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        let case_calls = alias_calls(&case.source);
        for (alias, _) in ALIASES {
            let call = format!(".{alias}(");
            for (at, _) in case.source.match_indices(&call) {
                if held_by_instance(&case.source[..at]) {
                    continue;
                }
                let (arguments, rest) = split_call(&case.source[at + call.len()..]);
                calls += 1;
                for confused in confusions(alias, &arguments) {
                    let source = format!("{}.{confused}{rest}", &case.source[..at]);
                    assert_eq!(
                        alias_calls(&source) + 1,
                        case_calls,
                        "{title}: {alias} read as {confused} at {at}"
                    );
                    assert!(
                        !passes(&case, source, count),
                        "{title}: {alias} read as {confused} at {at} still passes"
                    );
                    separated += 1;
                }
            }
        }
    }
    assert_eq!(calls, 26);
    assert_eq!(separated, 48);
}

#[test]
fn the_new_cases_stand_after_nuc_132_and_before_the_cases_that_followed_it() {
    let [(_, spec), (_, reference), (_, features), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid keeps Rust boundary rules live and rolls back failed receiver updates",
            "Nucleoid collects and selects lists with Ruby method names",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid classifies live strings with Rust boundary names",
            "Nucleoid collects and selects live collections with Ruby spellings",
        ),
        (
            &features,
            &[FEATURES_TITLE][..],
            "Rust boundary methods keep file flags live",
            "Unknown constructor arguments become live properties",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Rust boundary methods keep a document desk's selection live",
            "Unknown constructor arguments describe a fleet's vehicles",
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
        .split_once("### NumPy and pandas method aliases\n\n```\n")
        .expect("the language reference documents the NumPy and pandas aliases");
    let (example, _) = section.split_once("```").unwrap();
    let case = find_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected.as_deref(),
        Some("[0.5625,5.625,[0.5,0.25,1]]")
    );
    for line in [
        "items.mean()  Name.mean(f)             NumPy and pandas spellings: exactly items.average(), Name.average(f) (NUC 239)",
        "items.prod(f)  items.unique()          NumPy and pandas spellings: exactly items.product(f), items.distinct(); unique(f) is distinct(f) (NUC 239)",
        "the NumPy and pandas aliases `mean`, `prod` and `unique` of `average`, `product` and `distinct` ([NUC 239](nuc-0239.md))",
        "[root contract](../nucleoid.spec.md#numpy-and-pandas-method-aliases)",
        "[NUC 239](nuc-0239.md) adds the method names `mean`, `prod` and `unique`",
        "`growth = returns.prod(function())`",
        "`TypeError(\"product expects a function\")`",
        "`TypeError(\"abc.unique is not a function\")`",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let characters = reference
        .find("\n### Character list method aliases\n")
        .unwrap();
    let aliases = reference
        .find("\n### NumPy and pandas method aliases\n")
        .unwrap();
    let flat_mapping = reference.find("\n### Reactive flat mapping\n").unwrap();
    assert!(characters < aliases && aliases < flat_mapping);
    let (_, members) = reference
        .split_once("\n| `List` | ")
        .expect("the member table lists the list methods");
    let (row, _) = members.split_once('\n').unwrap();
    let ruby = row.find("the Ruby enumerable aliases").unwrap();
    let numpy = row.find("the NumPy and pandas aliases").unwrap();
    assert!(ruby < numpy, "{row}");
    for (document, link, contract) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 239](docs/nuc-0239.md)",
            "[root contract](nucleoid.spec.md#numpy-and-pandas-method-aliases)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 239](nuc-0239.md)",
            "[root contract](../nucleoid.spec.md#numpy-and-pandas-method-aliases)",
        ),
    ] {
        let document = document.replace("\r\n", "\n");
        assert!(document.contains(link), "{link}");
        assert!(document.contains(contract), "{contract}");
        let boundaries = document
            .find("\n## Rust string boundary method aliases\n")
            .unwrap();
        let aliases = document
            .find("\n## NumPy and pandas method aliases\n")
            .unwrap();
        let unknown = document
            .find("\n## Unknown constructor arguments as properties\n")
            .unwrap();
        assert!(boundaries < aliases && aliases < unknown, "{link}");
    }
    let readme = include_str!("../README.md").replace("\r\n", "\n");
    assert!(!readme.contains("nuc-0239"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let characters = specification
        .find("\n## Character list method aliases\n")
        .unwrap();
    let flat_mapping = specification.find("\n## Reactive flat mapping\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## NumPy and pandas method aliases\n")
        .expect("the specification states the NumPy and pandas aliases");
    assert!(characters < before.len() && before.len() < flat_mapping);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 239](docs/nuc-0239.md)",
        "`TypeError(\"average expects a function\")`",
        "`TypeError(\"product expects a function\")`",
        "`TypeError(\"distinct expects a function\")`",
        "`TypeError(\"abc.mean is not a function\")`",
        "`TypeError(\"aba.unique is not a function\")`",
        "`TypeError(\"number.mean is not a function\")`",
        "`m = xs.mean(function())`",
        "`if(xs.mean()>2)`",
        "`[1, null, 3].mean()` is `1.3333333333333333`",
        "`tests/numpy_pandas_aliases.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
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
    assert_eq!(programs, 22 * 8 * 3 * 17);
    assert_eq!(results, GRID_RESULTS);
}

const GRID_RESULTS: usize = 5286;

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
    "0", "-0", "1", "2", "-3", "2.5", "\"10\"", "\"9\"", "\"a\"", "true", "false", "null", "[1]",
    "[]", "{v: 1}", "{v: -2}", "0 / 0", "1 / 0",
];

const SELECTORS: [&str; 13] = [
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
    "x -> x * 2",
    "3",
    "x -> nothing",
];

#[test]
fn generated_lists_give_what_the_accepted_spellings_give() {
    let mut generator = Generator(239);
    let mut compared = 0;
    let mut results = 0;
    for _ in 0..150 {
        let length = generator.pick(7);
        let items: Vec<&str> = (0..length)
            .map(|_| ITEMS[generator.pick(ITEMS.len())])
            .collect();
        let list = format!("[{}]", items.join(", "));
        for (alias, spelling) in ALIASES {
            for _ in 0..4 {
                let argument = if generator.pick(3) == 0 {
                    ""
                } else {
                    SELECTORS[generator.pick(SELECTORS.len())]
                };
                let written = format!(
                    "xs = {list}\nt = xs.{alias}({argument})\n[t, xs.{alias}({argument}), typeof t]"
                );
                let longhand = format!(
                    "xs = {list}\nt = xs.{spelling}({argument})\n[t, xs.{spelling}({argument}), typeof t]"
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
    assert_eq!(compared, 150 * 3 * 4);
    assert_eq!(results, GENERATED_RESULTS);
}

const GENERATED_RESULTS: usize = 1634;

#[test]
fn numpy_and_pandas_readings_follow_the_accepted_spellings() {
    for (source, expected) in [
        ("[2, 3, 2].mean()", json!(2.3333333333333335)),
        ("[2, 3, 2].prod()", json!(12)),
        ("[2, 3, 2].unique()", json!([2, 3])),
        ("[3, 1, 3, 2].unique()", json!([3, 1, 2])),
        ("[1, null, 3].mean()", json!(1.3333333333333333)),
        ("[true, false, true].mean()", json!(0.6666666666666666)),
        ("[\"1\", 2].mean()", json!(1.5)),
        ("[2, \"3\"].prod()", json!(6)),
        ("[1, 2].mean(x -> x, 9)", json!(1.5)),
        ("[1, 2].prod(x -> x * 10)", json!(200)),
        ("[{v: 2}, {v: 4}].mean(x -> x.v)", json!(3)),
        ("[1, 2].mean((a, b) -> b)", json!(0)),
        ("typeof [{v: 1}, {}].mean(x -> x.v)", json!("undefined")),
        ("typeof [{v: 1}, {}].prod(x -> x.v)", json!("undefined")),
        (
            "[Number.isNaN([].mean()), [].prod(), [].unique()]",
            json!([true, 1, []]),
        ),
        (
            "[Number.isNaN([1, 0 / 0].mean()), Number.isNaN([1, 0 / 0].prod()), [0 / 0, 0 / 0, 1].unique().length]",
            json!([true, true, 3]),
        ),
        ("[1, 1.0].unique()", json!([1])),
        (
            "[[1], [1], {a: 1}, {a: 1}, \"1\", 1].unique()",
            json!([[1], {"a": 1}, "1", 1]),
        ),
        ("[1, 2, 3].unique(x -> x % 2)", json!([1, 0])),
        (
            "xs = [3, 1, 2]\n[xs.unique(x -> x % 2), xs.map(x -> x % 2).unique()]",
            json!([[1, 0], [1, 0]]),
        ),
        (
            "[\"b\", \"a\", \"b\", \"c\", \"a\"].unique()",
            json!(["b", "a", "c"]),
        ),
        (
            "orders = [{total: 12}, {total: 30}, {total: 18}]\n[orders.mean(o -> o.total), orders.prod(o -> o.total / 6), orders.unique(o -> o.total > 15)]",
            json!([20, 30, [false, true]]),
        ),
        (
            "xs = [3, 1]\nys = xs.unique()\nys.push(9)\n[xs, ys]",
            json!([[3, 1], [3, 1, 9]]),
        ),
    ] {
        gives_as_spelled(source, &respelled(source), expected);
    }
    for (call, message) in [
        ("xs.mean(3)", "average expects a function"),
        ("xs.mean(0)", "average expects a function"),
        ("xs.prod(3)", "product expects a function"),
        ("xs.unique(5)", "distinct expects a function"),
        ("xs.unique(\"v\", x -> x)", "distinct expects a function"),
        ("xs.mean(null)", "average expects a function"),
        ("xs.mean(skipna=false)", "average expects a function"),
        ("xs.prod(axis=0)", "product expects a function"),
        ("[].mean(0)", "average expects a function"),
        ("[].prod(1)", "product expects a function"),
        ("[].unique(5)", "distinct expects a function"),
        ("Item.mean(1)", "average expects a function"),
        ("Item.prod(null)", "product expects a function"),
        ("Item.unique(2)", "distinct expects a function"),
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
            for receiver in ["xs", "Item", "[]", "Empty", "Crew"] {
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
        assert_eq!(
            outcome(&source),
            Ok(json!([[5, null], [6, null]])),
            "{source}"
        );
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
        ("Crew", "Crew"),
        ("[]", "[]"),
        (
            "Item.filter(i -> i.v > limit)",
            "Item.filter(i -> i.v > limit)",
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
        "{SETUP}a = xs.mean(x -> x > limit)\nb = Item.prod(i -> i.v)\nc = box.xs.unique()\nd = xs.value.mean()\ne = Item.unique(i -> i.v).prod()\nf = nested.flat().mean()"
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

const DECLARED_READS: &str = "a: xs,limit | b: $Item,obj:0.v,obj:1.v,obj:2.v | c: box,obj:0.xs | d:  | e: $Item,obj:0.v,obj:1.v,obj:2.v | f: nested";

const DEPENDENCY_RESULTS: usize = 108;

#[test]
fn queries_stay_live_roll_back_and_follow_instances_created_before_and_after() {
    let mut compared = 0;
    compared += behaves_as_spelled(&[
        "readings = [3, 1, 4, 1, 5]",
        "typical = readings.mean()",
        "scaled = readings.prod(x -> x * 2)",
        "seen = readings.unique()",
        "odd = readings.unique(x -> x % 2)",
        "[typical, scaled, seen, odd]",
        "readings.push(9)",
        "[typical, scaled, seen, odd]",
        "readings.pop()",
        "readings = [2, 2]",
        "[typical, scaled, seen, odd]",
        "if seen.mean() > 5: throw \"big\"",
        "try: readings.push(7, 8) catch: readings",
        "[readings, seen, typical]",
    ]);
    compared += behaves_as_spelled(&[
        "class Seat",
        "a = Seat(row=2, zone=\"east\")",
        "zones = Seat.unique(s -> s.zone)",
        "rows = Seat.mean(s -> s.row)",
        "b = Seat(row=1, zone=\"west\")",
        "[zones, rows, Seat.prod(s -> s.row)]",
        "a.row = 4",
        "[zones, rows, Seat.prod(s -> s.row)]",
        "Seat.remove(a)",
        "[zones, rows, Seat.unique().length]",
        "kind = Seat",
        "more = kind.mean(s -> -s.row)",
        "Seat(row=3, zone=\"east\")",
        "[zones, rows, more, kind.unique(s -> s.zone)]",
    ]);
    compared += behaves_as_spelled(&[
        "class Track",
        "t1 = Track(points=[1, 2, 6])",
        "$Track.level = $Track.points.mean()",
        "$Track.span = $Track.points.prod()",
        "t2 = Track(points=[3])",
        "[t1.level, t2.level, t1.span, t2.span]",
        "t1.points.push(3)",
        "[t1.level, t1.span]",
        "try: t2.points = 7 catch: t2.points",
        "[t2.points, t2.level]",
        "$Track.kinds = $Track.points.unique()",
        "Track(points=[])",
        "Track.map(t -> [t.level, t.span, t.kinds])",
    ]);
    compared += behaves_as_spelled(&[
        "xs = [3, 1, 2]",
        "flag = 0",
        "if xs.unique().mean() > 2: flag = 1",
        "xs.push(5)",
        "flag",
        "[xs.unique().length, xs.prod(x -> x), xs.mean(x -> x * 2)]",
        "xs.unique(x -> x > 2).map(x -> x ? 1 : 0)",
    ]);
    compared += behaves_as_spelled(&[
        "def summary(list) => [list.mean(), list.prod(), list.unique()]",
        "xs = [1, 2, 2, 4]",
        "s = summary(xs)",
        "xs.push(5)",
        "s",
        "f = () => xs.mean()",
        "f()",
        "class Shelf:\n    def kinds() => this.items.unique()",
        "shelf = Shelf(items=[6, 4, 6])",
        "shelf.kinds()",
        "shelf.items.push(1)",
        "shelf.kinds()",
    ]);
    assert_eq!(compared, 14 + 14 + 13 + 7 + 12);
}

#[test]
fn snapshots_value_suppose_why_and_affects_treat_the_aliases_as_their_spellings() {
    let compared = behaves_as_spelled(&[
        "readings = [21, 19, 24]",
        "live = readings.unique()",
        "before := readings.mean()",
        "frozen = readings.value.prod()",
        "readings = [30, 31, 30]",
        "[live, before, frozen]",
        "whatif = suppose readings.push(40): readings.mean()",
        "[whatif, readings.mean(), live]",
        "suppose readings = []: assert: [readings.unique(), readings.prod()], [[], 1]",
        "[live, readings]",
        "class Seat",
        "Seat(row=1)",
        "seated := Seat.mean(s -> s.row)",
        "Seat(row=2)",
        "[seated, Seat.mean(s -> s.row)]",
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
        ("[3, 1, 4].mean()", json!(2.6666666666666665)),
        ("box = {xs: [5, 4, 5]}\nbox.xs.unique()", json!([5, 4])),
        ("xs = [[1, 2]]\nxs[0].prod()", json!(2)),
        ("xs = [1, 2, 3]\nxs[1:].mean()", json!(2.5)),
        ("(1..=4).prod()", json!(24)),
        (
            "xs = [1, 2]\nxs.value.unique(x -> x > 1)",
            json!([false, true]),
        ),
        ("xs = [1, 2]\nxs.push(3)\nxs@first.mean()", json!(1.5)),
        ("def f() => [5, 6]\nf().prod()", json!(30)),
        ("\"a,b,a\".split(\",\").unique()", json!(["a", "b"])),
        ("xs = [1, 2, 3]\nxs.filter(x -> x > 1).mean()", json!(2.5)),
        ("Math = [1, 3]\nMath.mean()", json!(2)),
        (
            "class Item\nItem(v=1)\nItem(v=2)\nItem.mean(i -> i.v)",
            json!(1.5),
        ),
        (
            "class Item\nItem(v=1)\nkind = Item\nkind.prod(i -> i.v + 1)",
            json!(2),
        ),
        (
            "class Item\nItem(v=1)\ndef f(k) => k.unique(i -> i.v)\nf(Item)",
            json!([1]),
        ),
        (
            "def pick() => Item\nclass Item\nItem(v=4)\npick().mean(i -> i.v)",
            json!(4),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\n$Item.mean(i -> i.v)",
            json!(1.5),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\nItem[1:].prod(i -> i.v)",
            json!(2),
        ),
        (
            "class Item\nItem(v=1)\nItem.list().unique(i -> i.v)",
            json!([1]),
        ),
        (
            "class Base\nclass Part extends Base\nPart(v=3)\n[Number.isNaN(Base.mean(b -> b.v)), Base.prod(b -> b.v), Base.unique(), Part.mean(p -> p.v), Part.unique(p -> p.v)]",
            json!([true, 1, [], 3, [3]]),
        ),
        ("class List\nList(v=1)\nList.mean(m -> m.v)", json!(1)),
        (
            "class Empty\n[Number.isNaN(Empty.mean()), Empty.prod(), Empty.unique()]",
            json!([true, 1, []]),
        ),
        (
            "class T\nT(v=1)\nT(v=2)\nT.unique()[1].v = 7\nT.map(t -> t.v)",
            json!([1, 7]),
        ),
    ] {
        gives_as_spelled(source, &respelled(source), expected);
    }
    for (source, spelled, expected) in [
        (
            "class Crew:\n    def mean() => 7\n    def prod() => 8\n    def unique() => 9\nc = Crew(v=2)\nCrew(v=4)\n[Crew.mean(x -> x.v), Crew.prod(x -> x.v), Crew.unique(x -> x.v), c.mean(), c.prod(), c.unique()]",
            "class Crew:\n    def mean() => 7\n    def prod() => 8\n    def unique() => 9\nc = Crew(v=2)\nCrew(v=4)\n[Crew.average(x -> x.v), Crew.product(x -> x.v), Crew.distinct(x -> x.v), c.mean(), c.prod(), c.unique()]",
            json!([3, 8, [2, 4], 7, 8, 9]),
        ),
        (
            "class Crew:\n    def mean() => 7\nc = Crew()\nCrew()\n[Crew.mean(x -> x.mean()), Crew.unique().length, c.mean()]",
            "class Crew:\n    def mean() => 7\nc = Crew()\nCrew()\n[Crew.average(x -> x.mean()), Crew.distinct().length, c.mean()]",
            json!([7, 2, 7]),
        ),
    ] {
        gives_as_spelled(source, spelled, expected);
    }
}

#[test]
fn a_standing_call_reads_its_name_on_each_evaluation() {
    for (alias, spelling) in ALIASES {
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
            assert_eq!(
                failure(&respelled(&source)),
                raised(
                    ErrorKind::Type,
                    &format!("{receiver}.{spelling} is not a function"),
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
            (
                "xs = [4, 4]".to_string(),
                outcome(&format!("[4, 4].{spelling}(x -> x)")).unwrap(),
            ),
        ] {
            let source = format!("{standing}{reassigned}\nys");
            assert_eq!(outcome(&source), Ok(expected), "{source}");
        }
    }
    assert_eq!(
        outcome("xs = [3, 1, 3]\nn = xs.unique()\ntry: xs = \"aba\" catch: [error, n]"),
        Ok(json!(["TypeError: aba.unique is not a function", [3, 1]]))
    );
    for (later, expected) in [
        ("kind = [{v: 5}, {v: 7}]", json!(6)),
        ("kind = [5, 7]", json!(null)),
        ("Crew(v=4)", json!(3)),
    ] {
        let source =
            format!("class Crew\nCrew(v=2)\nkind = Crew\nm = kind.mean(c -> c.v)\n{later}\nm");
        assert_eq!(outcome(&source), Ok(expected), "{source}");
        assert_eq!(outcome(&source), outcome(&respelled(&source)), "{source}");
    }
    let source =
        "class Crew\nCrew(v=2)\nkind = [{v: 5}, {v: 7}]\nm = kind.mean(c -> c.v)\nkind = Crew\nm";
    assert_eq!(outcome(source), Ok(json!(2)));
    assert_eq!(outcome(source), outcome(&respelled(source)));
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
            ("text", "pandas."),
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
                "text = \"pandas\"\nf = x -> x\nd = Date(0)\no = {{{alias}: 5}}\n{receiver}.{alias}(x -> x)"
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
            "Boolean", "Class", "Object", "List", "Function", "JSON", "RegExp", "np", "pd",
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
        for (receiver, label) in [
            ("[3]", "[3]"),
            ("xs", "xs"),
            ("Item", "Item"),
            ("Crew", "Crew"),
        ] {
            let source = format!(
                "xs = [1]\nclass Item\nItem()\nclass Crew:\n    def mean() => 1\nCrew()\n{receiver}.{name}(x -> x)"
            );
            assert_eq!(
                failure(&source),
                raised(
                    ErrorKind::Type,
                    &format!("{label}.{name} is not a function"),
                    7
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
            "xs = [1, 2]\n[typeof xs.mean, typeof xs.prod, typeof xs.unique]",
            Ok(json!(["undefined", "undefined", "undefined"])),
        ),
        (
            "xs = [1, 2]\n[xs.mean, xs.prod, xs.unique]",
            Ok(json!([null, null, null])),
        ),
        ("xs = [1, 2]\nf = xs.mean\nf", Ok(json!(null))),
        ("xs = [1, 2]\ndelete xs.unique\nxs", Ok(json!([1, 2]))),
        ("class Item\nItem()\nItem.prod", Ok(json!(null))),
        ("[1, 2].mean", Ok(json!(null))),
        (
            "o = {mean: () -> \"own\", prod: f -> 7, unique: f -> f(2)}\n[o.mean(), o.prod(5), o.unique(x -> x * 3)]",
            Ok(json!(["own", 7, 6])),
        ),
        ("o = {mean: 5}\no.mean", Ok(json!(5))),
        (
            "o = {mean: 5}\no.mean(x -> x)",
            Err("TypeError: obj:0.mean is not a function (line 2, column 1)"),
        ),
        (
            "o = {a: 1}\ntypeof o.unique(x -> x)",
            Ok(json!("undefined")),
        ),
        (
            "o = {a: 1}\nclass A\na = A()\n[typeof o.mean(), typeof o.prod(), typeof o.unique(), typeof a.mean(x -> x), typeof a.prod(x -> x), typeof a.unique(x -> x)]",
            Ok(json!([
                "undefined",
                "undefined",
                "undefined",
                "undefined",
                "undefined",
                "undefined"
            ])),
        ),
        (
            "class Tool:\n    def prod(f) => 7\nTool().prod(x -> x)",
            Ok(json!(7)),
        ),
        ("class C\nc = C(mean=1)\nc.mean", Ok(json!(1))),
        ("class A\na = A()\na.unique(x -> x)", Ok(json!(null))),
        (
            "class A:\n    def mean() => 4\nA()\n$A.top = $A.mean()\nA.map(a -> a.top)",
            Ok(json!([4])),
        ),
        (
            "class A\nA(v=1)\n$A.w = $A.mean(x -> x)\nA.map(a -> a.w)",
            Ok(json!([null])),
        ),
        (
            "marks = []\nx = null\nx.mean(marks.push(1), 2)\nx.unique(marks.push(2))\nmarks.length",
            Ok(json!(0)),
        ),
        (
            "o = {}\nmarks = []\no.missing.prod(marks.push(1))\nmarks.length",
            Ok(json!(0)),
        ),
        ("undefined.mean()", Ok(json!(null))),
        ("mean = 3\nmean + 1", Ok(json!(4))),
        ("prod = 2\nunique = 1\n[prod, unique]", Ok(json!([2, 1]))),
        ("def prod(a, b) => a * b\nprod(2, 3)", Ok(json!(6))),
        ("def f(mean) => mean * 2\nf(4)", Ok(json!(8))),
        ("unique = k -> k + 1\nunique(2)", Ok(json!(3))),
        ("x = 1\nx is unique", Ok(json!("unique"))),
        ("x = 1\nx is mean", Ok(json!("mean"))),
        (
            "xs = [1, 2]\nxs |> mean",
            Err("TypeError: mean is not an operation"),
        ),
        (
            "xs = [1, 2]\nxs |> unique",
            Err("TypeError: unique is not an operation"),
        ),
        (
            "xs = [1]\nmean of xs",
            Err("SyntaxError: Unexpected keyword 'of' (line 2, column 9)"),
        ),
        (
            "\"abc\".unique()",
            Err("TypeError: abc.unique is not a function (line 1, column 1)"),
        ),
        (
            "\"aba\".distinct()",
            Err("TypeError: aba.distinct is not a function (line 1, column 1)"),
        ),
        (
            "n = 5\nn.prod()",
            Err("TypeError: number.prod is not a function (line 2, column 1)"),
        ),
        (
            "Math.mean([1, 2])",
            Err("TypeError: Math.mean is not a function (line 1, column 1)"),
        ),
        (
            "np.mean([1, 2])",
            Err("ReferenceError: np is not defined (line 1, column 1)"),
        ),
        (
            "xs = [1, 2]\nxs[\"mean\"]()",
            Err("TypeError: xs[\"mean\"] is not a function (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nxs?.mean()",
            Err("SyntaxError: Unexpected '.' (line 2, column 5)"),
        ),
        (
            "xs = [3, 1, 3]\n[xs.average(), xs.product(), xs.distinct(), xs.cumsum()]",
            Ok(json!([2.3333333333333335, 9, [3, 1], [3, 4, 7]])),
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
        tokens(&names.join(" ")),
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
        "if xs.ALIAS(x -> x) > 1: flag = 1",
        "$C.r = $C.xs.ALIAS(key)",
        "f(xs.ALIAS(), [ys.ALIAS(1, 2)])",
        "t = xs.ALIAS(x -> x) + 1",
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
            let source = template.replace("ALIAS", alias);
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
        ("[1, 2, 3].mean()", json!(2)),
        ("[2, 3, 2].mean()", json!(2.3333333333333335)),
        ("[2, 3, 2].prod()", json!(12)),
        ("[2, 3, 2].unique()", json!([2, 3])),
        (
            "readings = [21, 23, 22]\ntypical = readings.mean()\nreadings.push(26)\ntypical",
            json!(23),
        ),
        (
            "class Reading\nReading(temp=20)\nReading(temp=24)\nReading.mean(r -> r.temp)",
            json!(22),
        ),
        (
            "class Item\nItem(v=2)\nItem(v=5)\nItem.mean(i -> i.v)",
            json!(3.5),
        ),
        (
            "s = [\"b\", \"a\", \"b\"]\n[s.unique(), s.unique().length]",
            json!([["b", "a"], 2]),
        ),
    ] {
        assert!(alias_calls(source) > 0, "{source}");
        gives_as_spelled(source, &respelled(source), expected);
    }
}

#[test]
fn the_public_runtime_returns_the_query_results() {
    let mut runtime = Runtime::new();
    assert_eq!(runtime.run("[2, 4].mean()").unwrap(), Value::Number(3.0));
    assert_eq!(runtime.run("[2, 4].prod()").unwrap(), Value::Number(8.0));
    assert_eq!(
        runtime.run("[3, 1, 3].unique()").unwrap(),
        Value::List(vec![Value::Number(3.0), Value::Number(1.0)])
    );
    assert_eq!(
        runtime.run("[{v: 2}, {v: 3}].prod(x -> x.v)").unwrap(),
        Value::Number(6.0)
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-numpy-pandas-aliases-{label}-{}.nuc",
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
    let program = "laps = [6, 5, 6, 4]\ntypical = laps.mean()\nfast = laps.unique(t -> t < 6)\nlaps.push(4)\nclass Rider\nRider(name=\"ann\", team=\"red\")\nRider(name=\"bo\", team=\"blue\")\nteams = Rider.unique(r -> r.team)\nRider(name=\"cy\", team=\"red\")\n[typical, fast, teams, laps.prod(), Rider.mean(r -> r.name.length)]";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "5,false,true,red,blue,2880,2.3333333333333335\n"),
            (
                &["--json"][..],
                "[5.0,[false,true],[\"red\",\"blue\"],2880.0,2.3333333333333335]\n",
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
    let standing = "queue = [3, 1, 2]\nflag = 0\nif queue.mean() > 2: flag = 1\nqueue.push(5)\nqueue = [5, 1, 2]\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        let spelled = file.run(&respelled(standing), options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(spelled.status.success(), "{options:?} {spelled:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(graph.contains("if(queue.mean()>2) [if]"), "{graph}");
        assert_eq!(
            respelled(&graph),
            String::from_utf8(spelled.stdout).unwrap()
        );
    }
    let failed = file.run("xs = [1]\nxs.prod(5)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: product expects a function (line 2, column 1)\n"
    );
    let reported = file.run("xs = [1]\nxs.unique(5)\n", &["--error-format", "json"]);
    assert!(!reported.status.success(), "{reported:?}");
    let error: serde_json::Value =
        serde_json::from_str(String::from_utf8(reported.stderr).unwrap().trim()).unwrap();
    assert_eq!(
        [
            &error["kind"],
            &error["message"],
            &error["line"],
            &error["column"]
        ],
        [
            &json!("TypeError"),
            &json!("distinct expects a function"),
            &json!(2),
            &json!(1)
        ]
    );
    let unknown = file.run("xs = [1]\nxs.nunique()\n", &[]);
    assert!(!unknown.status.success(), "{unknown:?}");
    assert_eq!(
        String::from_utf8(unknown.stderr).unwrap(),
        "TypeError: xs.nunique is not a function (line 2, column 1)\n"
    );
    let session = "xs = [3, 1, 3]\nu = xs.unique()\nxs.push(2)\nu\nm = xs.mean()\nxs.push(9)\nm\nclass Seat\nSeat(row=1)\nSeat.prod(s -> s.row + 1)\nxs.mean(missing)\n.exit\n";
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
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.239.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    let mut kept = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-239-{:04}", index + 1));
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
        let spelled = outcome(&respelled(&record.code));
        if spelled == Ok(written.clone()) {
            continue;
        }
        kept += 1;
        assert_eq!(
            spelled,
            Ok(json!([null, null, "undefined"])),
            "{}",
            record.id
        );
    }
    assert_eq!(calls, 14);
    assert_eq!(kept, 1);
}

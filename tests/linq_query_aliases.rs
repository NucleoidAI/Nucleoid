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
    "Nucleoid filters projects and totals a list with the LINQ names Where Select Sum and Count",
    "Nucleoid queries the orders of a class with the LINQ names and follows new and changed orders",
    "Nucleoid uses the LINQ names in a class level rule and a function and rolls back a selector that is not a function",
];
const REFERENCE_TITLE: &str =
    "Nucleoid keeps readings live with the LINQ names Where Any Count and Average";
const README_TITLE: &str = "LINQ names keep a shopping cart's total and its big items live";
const EXAMPLES_TITLE: &str = "LINQ names keep a fleet's free trucks and its lightest load live";

const ALIASES: [(&str, &str, &str); 14] = [
    ("Where", "filter", "filter"),
    ("Select", "map", "map"),
    ("SelectMany", "flatMap", "flatMap"),
    ("All", "every", "every"),
    ("Any", "isNotEmpty", "some"),
    ("Count", "size", "count"),
    ("Sum", "sum", "sum"),
    ("Min", "min", "min"),
    ("Max", "max", "max"),
    ("Average", "average", "average"),
    ("First", "first", "first"),
    ("Last", "last", "last"),
    ("Distinct", "distinct", "distinct"),
    ("Contains", "contains", "contains"),
];

const CONFUSIONS: [(&str, &str, &str); 14] = [
    ("Where", "map", "map"),
    ("Select", "filter", "filter"),
    ("SelectMany", "map", "map"),
    ("All", "some", "some"),
    ("Any", "some", "isNotEmpty"),
    ("Count", "count", "size"),
    ("Sum", "max", "max"),
    ("Min", "max", "max"),
    ("Max", "min", "min"),
    ("Average", "sum", "sum"),
    ("First", "last", "last"),
    ("Last", "first", "first"),
    ("Distinct", "slice", "slice"),
    ("Contains", "indexOf", "indexOf"),
];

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
    ("xs.Where(x => x > 1)", "xs.filter(x => x > 1)"),
    ("Item", "Item"),
    ("kind", "kind"),
    ("Empty", "Empty"),
    ("Base", "Base"),
    ("Item.Where(i => i.v > 3)", "Item.filter(i => i.v > 3)"),
];

const ARGUMENTS: [&str; 8] = [
    "",
    "x => x",
    "x => x > 2",
    "5",
    "\"b\"",
    "null",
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
        .map(|(alias, _, _)| {
            written
                .matches(&format!("property: {alias:?} }}, arguments: "))
                .count()
        })
        .sum()
}

fn call_and_spelling(
    (receiver, spelled_receiver): (&str, &str),
    (alias, bare, called): (&str, &str, &str),
    argument: &str,
) -> (String, String) {
    let spelling = if argument.is_empty() { bare } else { called };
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
    for (alias, bare, called) in ALIASES {
        spelled = spelled.replace(&format!(".{alias}()"), &format!(".{bare}()"));
        spelled = spelled.replace(&format!(".{alias}("), &format!(".{called}("));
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
            outcome_in(&mut written, step),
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
    for ((alias, _, _), expected) in ALIASES
        .into_iter()
        .zip([5, 3, 1, 2, 3, 3, 2, 2, 1, 2, 2, 2, 1, 1])
    {
        let call = format!(".{alias}(");
        let called = own
            .iter()
            .filter(|case| case.source.contains(&call))
            .count();
        assert_eq!(called, expected, "{alias}");
    }
    for (alias, form) in [
        ("Any", ".Any()"),
        ("Any", ".Any(o =>"),
        ("Count", ".Count()"),
        ("Count", ".Count(p =>"),
        ("First", ".First()"),
        ("First", ".First(o =>"),
        ("Last", ".Last()"),
        ("Last", ".Last(i =>"),
        ("Sum", ".Sum()"),
        ("Sum", ".Sum(i =>"),
        ("Min", ".Min(o =>"),
        ("Average", ".Average()"),
    ] {
        assert!(
            own.iter().any(|case| case.source.contains(form)),
            "{alias} {form}"
        );
    }
    assert_eq!(written, 6);
    assert_eq!(calls, 37);
    assert_eq!(assertions, 8);
    assert_eq!(cases, 1841);
}

#[test]
fn the_audit_finds_every_alias_call_and_nothing_else() {
    for source in [
        "xs.Where(x => x)",
        "Item.Count()",
        "f(x).Sum(1)",
        "$C.xs.Any()",
        "[1].Contains(1)",
        "`${xs.First()} first`",
        "f\"{xs.Last()} last\"",
        "t = c ? xs.Distinct() : []",
        "xs.map(x => x.Select(y => y))",
        "class B:\n    def Max() => 1\nB().Max()",
        "o = {Min: () => 1}\no.Min()",
        "xs.Count\nys.Average(1)",
        "xs.SelectMany(x => x)",
        "xs.All(x => x)",
    ] {
        assert!(alias_calls(source) > 0, "{source}");
    }
    for source in [
        "xs.filter(x => x)",
        "xs.Where",
        "Where(xs)",
        "Where = xs.filter(x => x)",
        "\"xs.Where(x)\"",
        "# xs.Count()\nx = 1",
        "xs.where(x => x)",
        "xs.WHERE(x => x)",
        "xs.selectMany(x => x)",
        "xs.select(x => x)",
        "xs.Selected(x => x)",
        "xs.Counts()",
        "x is Where",
        "record = {Count: 1}\nrecord.Count",
        "$Item.Sum = $Item.list[:]",
        "class B:\n    def First() => 1",
    ] {
        assert_eq!(alias_calls(source), 0, "{source}");
    }
    assert_eq!(
        alias_calls("[a.Where(f), b.Select(g), c.Count(), d.SelectMany(h), e.filter(k)]"),
        4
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
    assert_eq!(rewrites, 37);
}

#[test]
fn every_alias_call_of_the_new_cases_is_told_from_its_likely_confusion() {
    let mut separated = 0;
    for title in own_titles() {
        let case = own_case(title);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        for (alias, bare, called) in CONFUSIONS {
            let call = format!(".{alias}(");
            for (at, _) in case.source.match_indices(&call) {
                let rest = &case.source[at + call.len()..];
                let confused = if rest.starts_with(')') { bare } else { called };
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
    assert_eq!(separated, 37);
}

#[test]
fn the_new_cases_stand_after_nuc_193_and_before_nuc_195() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid copies lists in a class level rule and a function and rolls back points that are not a list",
            "Nucleoid numbers instances with the index of a repeat loop and links each to the one before",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid keeps a live copy and a snapshot of readings with copy and toList",
            "Nucleoid builds linked steps with an indexed repeat loop and keeps the last index",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Copies keep a game's move log live while a snapshot keeps the opening",
            "An indexed repeat loop pairs every player with each one listed before",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Copies of a class list share its instances and follow new ones",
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
        .split_once("### C# LINQ query method aliases\n\n```\n")
        .expect("the language reference documents the LINQ aliases");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[[21,24,26],true,21.6]"));
    for line in [
        "items.Where(f)  items.Select(f)        C# LINQ spellings: exactly items.filter(f), items.map(f); SelectMany is flatMap (NUC 212)",
        "items.Any()  items.Count(f)            C# LINQ spellings: Any() is isNotEmpty(), Any(f) is some(f); Count() is size(), Count(f) is count(f) (NUC 212)",
        "Name.All(f)  Name.Sum(f)  First        C# LINQ spellings: every, sum, first; also Min, Max, Average, Last, Distinct, Contains (NUC 212)",
        "the C# LINQ aliases `Where`, `Select`, `SelectMany`, `All`, `Any`, `Count`, `Sum`, `Min`, `Max`, `Average`, `First`, `Last`, `Distinct` and `Contains` of `filter`, `map`, `flatMap`, `every`, `isNotEmpty()` or `some`, `size()` or `count`, and the queries of the same lowercase names ([NUC 212](nuc-0212.md))",
        "[root contract](../nucleoid.spec.md#c-linq-query-method-aliases)",
        "[NUC 212](nuc-0212.md) adds the names of C#'s LINQ query operators to",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let copies = reference.find("\n### List copy method aliases\n").unwrap();
    let linq = reference
        .find("\n### C# LINQ query method aliases\n")
        .unwrap();
    let padding = reference.find("\n### Reactive string padding\n").unwrap();
    assert!(copies < linq && linq < padding);
    for (document, link) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 212](docs/nuc-0212.md)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 212](nuc-0212.md)",
        ),
    ] {
        let document = document.replace("\r\n", "\n");
        assert!(document.contains(link), "{link}");
        let copies = document.find("\n## List copy method aliases\n").unwrap();
        let linq = document
            .find("\n## C# LINQ query method aliases\n")
            .unwrap();
        let loops = document.find("\n## Indexed repeat loops\n").unwrap();
        assert!(copies < linq && linq < loops, "{link}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let copies = specification
        .find("\n## List copy method aliases\n")
        .unwrap();
    let padding = specification
        .find("\n## Reactive string padding\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## C# LINQ query method aliases\n")
        .expect("the specification states the LINQ aliases");
    assert!(copies < before.len() && before.len() < padding);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 212](docs/nuc-0212.md)",
        "`xs.Any(undefined)` raises\n  `TypeError(\"some expects a function\")`",
        "`TypeError(\"filter expects a function\")`",
        "`TypeError(\"abc.Count is not a function\")`",
        "`big = xs.Where(function())`",
        "`tests/linq_query_aliases.rs`",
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
    assert_eq!(result, outcome(&longhand), "{written}");
    result.is_ok()
}

#[test]
fn each_alias_runs_as_its_accepted_spelling_over_the_grid() {
    let mut programs = 0;
    let mut results = 0;
    for receivers in RECEIVERS {
        for context in CONTEXTS {
            for names in ALIASES {
                for argument in ARGUMENTS {
                    let (call, spelled) = call_and_spelling(receivers, names, argument);
                    results += usize::from(same_outcome(context, &call, &spelled));
                    programs += 1;
                }
                for (argument, _, _) in RAISING_ARGUMENTS {
                    let (call, spelled) = call_and_spelling(receivers, names, argument);
                    assert!(!same_outcome(context, &call, &spelled), "{call}");
                    programs += 1;
                }
            }
        }
    }
    assert_eq!(programs, 17 * 5 * 14 * 11);
    assert_eq!(results, 4760);
}

#[test]
fn any_and_count_choose_their_spelling_by_the_arguments_written() {
    for (source, expected) in [
        ("xs = [3, 1, 2]\n[xs.Any(), xs.Count()]", json!([true, 3])),
        ("xs = []\n[xs.Any(), xs.Count()]", json!([false, 0])),
        (
            "xs = [3, 1, 2]\n[xs.Any(x => x > 2), xs.Any(x => x > 3), xs.Count(x => x > 1)]",
            json!([true, false, 2]),
        ),
        (
            "xs = [3, 1, 2]\n[xs.Any(x => x > 2, 9), xs.Count(x => x > 1, 9)]",
            json!([true, 2]),
        ),
        (
            "class Item\nItem(v=1)\n[Item.Any(), Item.Count(), Item.Any(i => i.v > 1), Item.Count(i => i.v > 0)]",
            json!([true, 1, false, 1]),
        ),
        (
            "class Empty\n[Empty.Any(), Empty.Count()]",
            json!([false, 0]),
        ),
        (
            "xs = [3, 1, 2]\n[xs.isNotEmpty(undefined), xs.size(undefined)]",
            json!([true, 3]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
        assert_eq!(outcome(source), outcome(&respelled(source)), "{source}");
    }
    for (source, message, line) in [
        ("xs = [1]\nxs.Any(undefined)", "some expects a function", 2),
        ("xs = [1]\nxs.Any(null)", "some expects a function", 2),
        ("xs = [1]\nxs.Any(5)", "some expects a function", 2),
        (
            "xs = [1]\nxs.Count(undefined)",
            "count expects a function",
            2,
        ),
        ("xs = [1]\nxs.Count(\"v\")", "count expects a function", 2),
        (
            "class Item\nItem()\nItem.Any(1)",
            "some expects a function",
            3,
        ),
        (
            "class Item\nItem()\nItem.Count(null)",
            "count expects a function",
            3,
        ),
    ] {
        assert_eq!(
            failure(source),
            raised(ErrorKind::Type, message, line),
            "{source}"
        );
    }
}

#[test]
fn arguments_are_evaluated_once_in_order_after_the_receiver() {
    for (alias, _, _) in ALIASES {
        assert_eq!(
            outcome(&format!(
                "log = []\ndef f():\n    log.push(\"receiver\")\n    return [1]\ndef g(name):\n    log.push(name)\n    return x => x\nf().{alias}(g(\"a\"), g(\"b\"))\nlog"
            )),
            Ok(json!(["receiver", "a", "b"])),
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
            "Item.Where(i => i.v > limit)",
            "Item.filter(i => i.v > limit)",
        ),
    ] {
        for names in ALIASES {
            for argument in ["", "x => x", "limit", "x => x, limit, box"] {
                let (call, spelled) = call_and_spelling(receivers, names, argument);
                let mut written = Runtime::new();
                let mut longhand = Runtime::new();
                let result = outcome_in(&mut written, &format!("{SETUP}t = {call}"));
                assert_eq!(
                    result,
                    outcome_in(&mut longhand, &format!("{SETUP}t = {spelled}")),
                    "{call}"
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
    assert_eq!(compared, 312);
    let mut runtime = Runtime::new();
    runtime
        .run(&format!(
            "{SETUP}a = xs.Where(x => x > 1)\nb = Item.Count()\nc = box.xs.Contains(limit)\nd = xs.value.Max()\ne = Item.Sum(i => i.v)"
        ))
        .unwrap();
    assert_eq!(dependencies(&runtime, "a"), "xs");
    assert_eq!(dependencies(&runtime, "b"), "$Item");
    assert_eq!(dependencies(&runtime, "c"), "box,obj:0.xs,limit");
    assert_eq!(dependencies(&runtime, "d"), "");
    assert_eq!(dependencies(&runtime, "e"), "$Item,obj:0.v,obj:1.v");
}

#[test]
fn queries_stay_live_roll_back_and_follow_instances_created_before_and_after() {
    let mut compared = 0;
    compared += behaves_as_spelled(&[
        "queue = [3, 1, 2]",
        "big = queue.Where(x => x > 1)",
        "doubled = queue.Select(x => x * 2)",
        "stats = [queue.Sum(), queue.Min(), queue.Max(), queue.Average(), queue.Count(), queue.Any()]",
        "[big, doubled, stats]",
        "queue.push(4)",
        "[big, doubled, stats]",
        "queue.pop()",
        "stats",
        "queue = [7]",
        "[big, stats, queue.First(), queue.Last()]",
        "if big.Count() > 1: throw \"many\"",
        "try: queue.push(5, 6) catch: queue",
        "[queue, big]",
    ]);
    compared += behaves_as_spelled(&[
        "class Seat",
        "a = Seat(row=2)",
        "rows = Seat.Select(s => s.row)",
        "front = Seat.First(s => s.row < 3)",
        "b = Seat(row=1)",
        "[rows, front.row, Seat.Count(), Seat.Count(s => s.row > 1)]",
        "a.row = 6",
        "[rows, front.row, Seat.Max(s => s.row)]",
        "Seat.remove(a)",
        "[rows, Seat.Count(), Seat.Any()]",
        "kind = Seat",
        "more = kind.Where(s => s.row > 0)",
        "Seat(row=4)",
        "[rows, more.Count(), kind.Last().row]",
    ]);
    compared += behaves_as_spelled(&[
        "class Track",
        "t1 = Track(points=[1, 2])",
        "$Track.best = $Track.points.Max()",
        "$Track.long = $Track.points.Count(p => p > 1)",
        "t2 = Track(points=[3])",
        "[t1.best, t2.best, t1.long, t2.long]",
        "t1.points.push(5)",
        "[t1.best, t1.long]",
        "try: t2.points = 7 catch: t2.points",
        "[t2.points, t2.best]",
        "$Track.filled = $Track.points.Any()",
        "Track(points=[])",
        "Track.Select(t => [t.best, t.long, t.filled])",
    ]);
    compared += behaves_as_spelled(&[
        "xs = [3, 1, 2]",
        "flag = 0",
        "if xs.Where(x => x > 2).Count() > 1: flag = 1",
        "xs.push(5)",
        "flag",
        "[xs.Where(x => x > 1).Select(x => x * 10).Sum(), xs.SelectMany(x => [x, x]).Distinct().Count()]",
        "[xs.All(x => x > 0), xs.Contains(5), xs.First(x => x > 2), xs.Last(x => x < 3)]",
        "xs.Where(x => x > 1).Select(x => x + 1).Max()",
    ]);
    compared += behaves_as_spelled(&[
        "def total(list) => list.Where(x => x > 1).Sum()",
        "xs = [1, 2, 3]",
        "t = total(xs)",
        "xs.push(4)",
        "t",
        "f = () => xs.Count()",
        "f()",
        "class Shelf:\n    def stock() => this.items.Where(i => i > 4).Count()",
        "s = Shelf(items=[4, 5, 6])",
        "s.stock()",
        "s.items.push(7)",
        "s.stock()",
        "def withTotal(list):\n    picked = list.Select(x => x * 2)\n    picked.push(picked.Sum())\n    return picked",
        "[withTotal(xs), xs]",
    ]);
    assert_eq!(compared, 14 + 14 + 13 + 8 + 14);
}

#[test]
fn snapshots_value_suppose_why_and_affects_treat_the_aliases_as_their_spellings() {
    let compared = behaves_as_spelled(&[
        "readings = [21, 19]",
        "live = readings.Where(r => r > 20)",
        "before := readings.Where(r => r > 20)",
        "frozen = readings.value.Where(r => r > 20)",
        "readings.push(24)",
        "[live, before, frozen]",
        "whatif = suppose readings.push(30): readings.Count()",
        "[whatif, readings.Count(), live.Count()]",
        "suppose readings = []: assert: [readings.Any(), live], [false, []]",
        "[live, readings]",
        "class Seat",
        "Seat(row=1)",
        "seated := Seat.Count()",
        "Seat(row=2)",
        "[seated, Seat.Count()]",
    ]);
    assert_eq!(compared, 15);
    for (alias, _, _) in ALIASES {
        let source = format!("{SETUP}t = xs.{alias}(x => x)\nu = Item.{alias}(i => i.v, limit)");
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
            Ok(json!(format!("u = Item.{alias}(function(),limit)")))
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
    for (alias, bare, _) in ALIASES {
        if matches!(bare, "filter" | "map" | "flatMap" | "every") {
            continue;
        }
        let mut runtime = Runtime::new();
        runtime
            .run(&format!("xs = [3, 1, 2]\nt = xs.{alias}()"))
            .unwrap();
        assert_eq!(
            outcome_in(&mut runtime, "(why t)[0].rule"),
            Ok(json!(format!("t = xs.{alias}()")))
        );
    }
}

#[test]
fn the_receivers_of_the_list_queries_take_the_aliases() {
    for (source, expected) in [
        ("xs = [1, 2]\nxs.Sum()", json!(3)),
        ("box = {xs: [4]}\nbox.xs.First()", json!(4)),
        ("xs = [[1, 2]]\nxs[0].Max()", json!(2)),
        ("xs = [1, 2, 3]\nxs[1:].Count()", json!(2)),
        ("(1..=3).Average()", json!(2)),
        ("xs = [1, 2]\nxs.value.Last()", json!(2)),
        ("xs = [1, 2]\nxs.push(3)\nxs@first.Count()", json!(2)),
        ("def f() => [5, 5]\nf().Distinct()", json!([5])),
        ("class Item\nItem(v=1)\nItem.Select(i => i.v)", json!([1])),
        (
            "class Item\nItem(v=1)\nkind = Item\nkind.Any()",
            json!(true),
        ),
        (
            "class Item\nItem(v=1)\ndef f(k) => k.Count()\nf(Item)",
            json!(1),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\n$Item.Where(i => i.v > 1).length",
            json!(1),
        ),
        (
            "class Item\nItem(v=1)\nItem(v=2)\nItem[1:].Sum(i => i.v)",
            json!(2),
        ),
        ("class Item\nItem(v=1)\nItem.list().Min(i => i.v)", json!(1)),
        (
            "class Tool:\n    def All() => 7\nTool.All(t => false)",
            json!(true),
        ),
        (
            "class Base\nclass Part extends Base\nPart(v=3)\n[Base.Count(), Part.Sum(p => p.v), Part.Count()]",
            json!([0, 3, 1]),
        ),
        ("xs = [1, 2]\nxs.Where(x => x > 1).Contains(2)", json!(true)),
        (
            "xs = [1, 2]\nxs.SelectMany(x => [x, x]).Distinct()",
            json!([1, 2]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
        assert_eq!(outcome(source), outcome(&respelled(source)), "{source}");
    }
    for (source, spelled, expected) in [
        (
            "class Tool:\n    def Count() => 7\nt = Tool()\n[Tool.Count(), t.Count()]",
            "class Tool:\n    def Count() => 7\nt = Tool()\n[Tool.size(), t.Count()]",
            json!([1, 7]),
        ),
        (
            "class Tool:\n    def First() => 7\nt = Tool()\nTool()\n[Tool.First() == t, t.First(), Tool.Count()]",
            "class Tool:\n    def First() => 7\nt = Tool()\nTool()\n[Tool.first() == t, t.First(), Tool.size()]",
            json!([true, 7, 2]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
        assert_eq!(outcome(source), outcome(spelled), "{source}");
    }
}

#[test]
fn a_standing_call_reads_its_name_on_each_evaluation() {
    for (alias, _, _) in ALIASES {
        let source = format!("xs = [1, 2]\nys = xs.{alias}(x => x)\nxs = \"abc\"");
        assert_eq!(
            failure(&source),
            raised(
                ErrorKind::Type,
                &format!("abc.{alias} is not a function"),
                3
            )
        );
        let held = outcome(&format!("xs = [1, 2]\nys = xs.{alias}(x => x)\n[xs, ys]")).unwrap();
        assert_eq!(
            outcome(&format!(
                "xs = [1, 2]\nys = xs.{alias}(x => x)\ntry: xs = \"abc\" catch: [xs, ys]"
            )),
            Ok(held)
        );
        assert_eq!(
            failure(&format!("xs = [1, 2]\nys = xs.{alias}(x => x)\nxs = 5")),
            raised(
                ErrorKind::Type,
                &format!("number.{alias} is not a function"),
                3
            )
        );
        assert_eq!(
            outcome(&format!(
                "xs = [1, 2]\nys = xs.{alias}(x => x)\nxs = {{{alias}: () => 7}}\nys"
            )),
            Ok(json!(7))
        );
        assert_eq!(
            outcome(&format!(
                "xs = [1, 2]\nys = xs.{alias}(x => x)\nxs = {{a: 1}}\nys"
            )),
            Ok(json!(null))
        );
        assert_eq!(
            outcome(&format!(
                "xs = [1, 2]\nys = xs.{alias}(x => x)\nxs = null\nys"
            )),
            Ok(json!(null))
        );
    }
    assert_eq!(
        outcome("xs = [1, 2]\nn = xs.size()\nxs = \"abc\"\nn"),
        Ok(json!(3))
    );
}

#[test]
fn errors_name_the_accepted_spelling_and_other_receivers_keep_their_errors() {
    for (call, message) in [
        ("xs.Where(5)", "filter expects a function"),
        ("xs.Where()", "filter expects a function"),
        ("xs.Select(5)", "map expects a function"),
        ("xs.Select()", "map expects a function"),
        ("xs.SelectMany(5)", "flatMap expects a function"),
        ("xs.SelectMany()", "flatMap expects a function"),
        ("xs.All(5)", "every expects a function"),
        ("xs.All()", "every expects a function"),
        ("xs.Any(5)", "some expects a function"),
        ("xs.Count(5)", "count expects a function"),
        ("xs.Sum(5)", "sum expects a function"),
        ("xs.Min(5)", "min expects a function"),
        ("xs.Max(5)", "max expects a function"),
        ("xs.Average(5)", "average expects a function"),
        ("xs.First(5)", "first expects a function"),
        ("xs.Last(5)", "last expects a function"),
        ("xs.Distinct(5)", "distinct expects a function"),
        ("Item.Where(\"v\")", "filter expects a function"),
        ("Item.Sum(\"v\")", "sum expects a function"),
    ] {
        let source = format!("xs = [1, 2]\nclass Item\nItem(v=1)\n{call}");
        assert_eq!(
            failure(&source),
            raised(ErrorKind::Type, message, 4),
            "{call}"
        );
        assert_eq!(failure(&source), failure(&respelled(&source)), "{call}");
    }
    for (alias, _, called) in ALIASES {
        for spelling in [alias, called] {
            assert_eq!(
                failure(&format!("xs = [1, 2]\nxs.{spelling}(x => x)(1)")),
                raised(
                    ErrorKind::Type,
                    &format!("xs.{spelling}(function()) is not a function"),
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
                "text = \"swift\"\nf = x => x\nd = Date(0)\no = {{{alias}: 5}}\n{receiver}.{alias}()"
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
                failure(&format!("{name}.{alias}()")),
                raised(ErrorKind::Reference, &format!("{name} is not defined"), 1)
            );
        }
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
        "ToList",
        "ToArray",
        "OrderBy",
        "OrderByDescending",
        "ThenBy",
        "Reverse",
        "Take",
        "Skip",
        "TakeWhile",
        "SkipWhile",
        "Aggregate",
        "Concat",
        "GroupBy",
        "Join",
        "Zip",
        "Union",
        "Intersect",
        "Except",
        "FirstOrDefault",
        "LastOrDefault",
        "Single",
        "SingleOrDefault",
        "ElementAt",
        "MinBy",
        "MaxBy",
        "DistinctBy",
        "LongCount",
        "where",
        "WHERE",
        "selectMany",
        "SELECT",
        "Selected",
        "Counts",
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
        ("xs = [1, 2]\ntypeof xs.Where", Ok(json!("undefined"))),
        ("xs = [1, 2]\nxs.Count", Ok(json!(null))),
        ("xs = [1, 2]\nf = xs.Select\nf", Ok(json!(null))),
        ("xs = [1, 2]\ndelete xs.Where\nxs", Ok(json!([1, 2]))),
        ("class Item\nItem()\nItem.Count", Ok(json!(null))),
        ("[1, 2].Where", Ok(json!(null))),
        ("o = {Where: n => n + 1}\no.Where(2)", Ok(json!(3))),
        ("o = {Count: 5}\no.Count", Ok(json!(5))),
        (
            "o = {Count: 5}\no.Count()",
            Err("TypeError: obj:0.Count is not a function (line 2, column 1)"),
        ),
        ("o = {a: 1}\no.Where(x => x)", Ok(json!(null))),
        ("class T:\n    def Count() => 9\nT().Count()", Ok(json!(9))),
        ("class C\nc = C(Sum=1)\nc.Sum", Ok(json!(1))),
        ("class A\na = A()\na.First()", Ok(json!(null))),
        (
            "class A\nA(points=[1])\n$A.top = $A.First()\nA.map(a => a.top)",
            Ok(json!([null])),
        ),
        (
            "class Order\nOrder(open=true)\n$Order.flag = $Order.Any()\nOrder.map(o => o.flag)",
            Ok(json!([null])),
        ),
        (
            "marks = []\nx = null\nx.Where(marks.push(1))\nx.Count(marks.push(2))\nmarks.length",
            Ok(json!(0)),
        ),
        ("undefined.Sum()", Ok(json!(null))),
        ("Where = 3\nWhere + 1", Ok(json!(4))),
        ("def Select(x) => x * 2\nSelect(4)", Ok(json!(8))),
        ("x = 1\nx is Where", Ok(json!("Where"))),
        ("x = 1\nx is Count", Ok(json!("Count"))),
        (
            "xs = [1, 2, 3]\nSum of xs",
            Err("SyntaxError: Unexpected keyword 'of' (line 2, column 8)"),
        ),
        (
            "xs = [1, 2, 3]\nxs |> Where",
            Err("TypeError: Where is not an operation"),
        ),
        (
            "\"ab\".Contains(\"a\")",
            Err("TypeError: ab.Contains is not a function (line 1, column 1)"),
        ),
        (
            "n = 5\nn.Sum()",
            Err("TypeError: number.Sum is not a function (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nxs?.Any()",
            Err("SyntaxError: Unexpected '.' (line 2, column 5)"),
        ),
        (
            "Math.Max(1, 2)",
            Err("TypeError: Math.Max is not a function (line 1, column 1)"),
        ),
        (
            "s = \"abc\"\n[s.length, s.size(), s.isNotEmpty(), s.contains(\"b\")]",
            Ok(json!([3, 3, true, true])),
        ),
        (
            "xs = [1, 2, 3]\n[xs.filter(x => x > 1), xs.select(x => x > 1), xs.any(x => x > 2), xs.count(x => x > 1), xs.first(), xs.size(), xs.isNotEmpty(), xs.every(x => x > 0)]",
            Ok(json!([[2, 3], [2, 3], true, 2, 1, 3, true, true])),
        ),
    ] {
        assert_eq!(
            outcome(source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    let names: Vec<&str> = ALIASES.iter().map(|(alias, _, _)| *alias).collect();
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
    for (alias, _, _) in ALIASES {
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
            "orders = [{Open: true, Total: 5}, {Open: false, Total: 7}, {Open: true, Total: 9}]\norders.Where(o => o.Open).Select(o => o.Total).Sum()",
            json!(14),
        ),
        (
            "readings = [3, 8]\nlimit = 5\nreadings.Any(r => r > limit)",
            json!(true),
        ),
        (
            "tasks = [{Done: true}, {Done: false}]\ntasks.All(t => t.Done)",
            json!(false),
        ),
        (
            "items = [{Low: true}, {Low: true}, {Low: false}]\nitems.Count(i => i.Low)",
            json!(2),
        ),
        ("prices = [2, 4]\nprices.Average()", json!(3)),
        ("queue = [5, 6]\nqueue.First()", json!(5)),
        (
            "class Order\nopen = Order.Where(o => o.open)\nOrder(open=true)\nOrder(open=false)\nopen.length",
            json!(1),
        ),
        (
            "xs = [3, 1, 2]\n[[].Min(), [].Max(), [].First(), [].Sum(), [].Count(), [].Any(), [].All(x => false)]",
            json!([null, null, null, 0, 0, false, true]),
        ),
        ("xs = [3, 4]\nxs.Select((x, i) => i)", json!([null, null])),
        (
            "xs = [1, 2, 3]\n[xs.Distinct(x => x % 2), xs.Max(x => x % 3)]",
            json!([[1, 0], 2]),
        ),
    ] {
        assert!(alias_calls(source) > 0, "{source}");
        assert_eq!(outcome(source), Ok(expected), "{source}");
        assert_eq!(outcome(source), outcome(&respelled(source)), "{source}");
    }
    let mut runtime = Runtime::new();
    let empty = runtime
        .run("[[].Min(), [].Max(), [].Average(), [].First()]")
        .unwrap();
    assert_eq!(
        runtime.serialize_json(&empty).unwrap(),
        "[null,null,null,null]"
    );
    let Value::List(items) = empty else {
        panic!("a list");
    };
    let [
        Value::Number(least),
        Value::Number(most),
        Value::Number(mean),
        Value::Undefined,
    ] = items.as_slice()
    else {
        panic!("Infinity, -Infinity, NaN and undefined");
    };
    assert!(least.is_infinite() && least.is_sign_positive());
    assert!(most.is_infinite() && most.is_sign_negative());
    assert!(mean.is_nan());
}

#[test]
fn the_public_runtime_returns_the_query_results() {
    let mut runtime = Runtime::new();
    assert_eq!(
        runtime.run("[3, 1, 2].Where(x => x > 1)").unwrap(),
        Value::List(vec![Value::Number(3.0), Value::Number(2.0)])
    );
    assert_eq!(
        runtime.run("[3, 1, 2].Count()").unwrap(),
        Value::Number(3.0)
    );
    assert_eq!(runtime.run("[].Any()").unwrap(), Value::Bool(false));
    assert_eq!(runtime.run("[1, 2].Average()").unwrap(), Value::Number(1.5));
    assert_eq!(
        runtime.run("[1, 1, 2].Distinct()").unwrap(),
        Value::List(vec![Value::Number(1.0), Value::Number(2.0)])
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-linq-query-aliases-{label}-{}.nuc",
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
    let program = "moves = [3, 8, 5]\nbig = moves.Where(m => m > 4)\ntotal = moves.Sum()\nmoves.push(9)\nclass Seat\nSeat(row=1)\nseats = Seat.Count()\nSeat(row=2)\n[big, total, seats, moves.Any(), moves.Count(m => m > 4), moves.First(), moves.Last(), moves.Average()]";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "8,5,9,25,2,true,3,3,9,6.25\n"),
            (
                &["--json"][..],
                "[[8.0,5.0,9.0],25.0,2.0,true,3.0,3.0,9.0,6.25]\n",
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
    let standing = "queue = [3, 1, 2]\nflag = 0\nif queue.Where(x => x > 1).Count() > 2: flag = 1\nqueue.push(5)\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        let spelled = file.run(&respelled(standing), options);
        assert!(written.status.success(), "{options:?} {written:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(
            graph.contains("if(queue.Where(function()).Count()>2) [if]"),
            "{graph}"
        );
        assert_eq!(
            respelled(&graph),
            String::from_utf8(spelled.stdout).unwrap()
        );
    }
    let failed = file.run("xs = [1]\nxs.Where(5)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: filter expects a function (line 2, column 1)\n"
    );
    let session = "xs = [3, 1]\nys = xs.Where(x => x > 1)\nxs.push(2)\nys\nn = xs.Count()\nxs.push(9)\nn\nclass Seat\nSeat(row=1)\nSeat.Count()\nxs.Any(missing)\n.exit\n";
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
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.212.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-212-{:04}", index + 1));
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
    assert_eq!(calls, 32);
}

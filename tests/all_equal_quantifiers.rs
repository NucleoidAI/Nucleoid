mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{
    BinaryOp, Expr, LogicalOp, Quantifier, Stmt, parse, parse_expression, parse_program,
};
use nucleoid::{Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid keeps all equal quantifiers live over a list and a class's instances",
    "Nucleoid reads an enclosing binder in the key of an all equal quantifier",
    "Nucleoid applies all equal quantifiers in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str = "Nucleoid states that every member gives the same key with all equal";
const FEATURES_TITLE: &str = "All-equal quantifiers tell when every die shows the same face";
const EXAMPLES_TITLE: &str = "All-equal quantifiers keep the one-color rows of a grid live";
const CONTROL: &str = "eqval";

struct Counterpart {
    document: usize,
    title: &'static str,
    lines: &'static [(&'static str, &'static str)],
    quantifiers: usize,
    assertions: usize,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        document: 0,
        title: SPEC_TITLES[0],
        lines: &[
            ("class Item", "class Item(this.currency)"),
            (
                "aligned = all equal v in xs: v % 5",
                "aligned = xs.distinct(% 5).length <= 1",
            ),
            (
                "mono = all equal i in Item: i.currency",
                "mono = Item.distinct(.currency).length <= 1",
            ),
            ("a = Item(currency=\"EUR\")", "a = Item(\"EUR\")"),
            ("Item(currency=\"USD\")", "Item(\"USD\")"),
            ("Item(currency=\"GBP\")", "Item(\"GBP\")"),
        ],
        quantifiers: 2,
        assertions: 3,
        before: 129,
        after: 126,
    },
    Counterpart {
        document: 0,
        title: SPEC_TITLES[1],
        lines: &[
            ("class Player", "class Player(this.answers)"),
            (
                "ann = Player(answers=[\"b\", \"c\"])",
                "ann = Player([\"b\", \"c\"])",
            ),
            ("Player(answers=[\"b\", \"d\"])", "Player([\"b\", \"d\"])"),
            (
                "unanimous = all q in asked: all equal p in Player: p.answers[q]",
                "unanimous = all q in asked: Player[:, \"answers\", q].distinct().length <= 1",
            ),
            ("Player(answers=[\"a\", \"d\"])", "Player([\"a\", \"d\"])"),
        ],
        quantifiers: 1,
        assertions: 3,
        before: 103,
        after: 100,
    },
    Counterpart {
        document: 0,
        title: SPEC_TITLES[2],
        lines: &[
            ("class Person", "class Person(this.zone)"),
            ("ann = Person(zone=1)", "ann = Person(1)"),
            ("bo = Person(zone=1)", "bo = Person(1)"),
            (
                "$Team.local = all equal m in $Team.members: m.zone",
                "$Team.local = .members.distinct(.zone).length <= 1",
            ),
            (
                "shared = all equal p in Person: p.zone",
                "shared = Person.distinct(.zone).length <= 1",
            ),
            ("Person(zone=3)", "Person(3)"),
        ],
        quantifiers: 2,
        assertions: 5,
        before: 190,
        after: 188,
    },
    Counterpart {
        document: 1,
        title: REFERENCE_TITLE,
        lines: &[(
            "shared = k -> all equal w in words: w[:k]",
            "shared = k -> words[:, :k].distinct().length <= 1",
        )],
        quantifiers: 1,
        assertions: 2,
        before: 83,
        after: 79,
    },
    Counterpart {
        document: 2,
        title: FEATURES_TITLE,
        lines: &[(
            "matched = all equal d in dice: d",
            "matched = dice.distinct().length <= 1",
        )],
        quantifiers: 1,
        assertions: 2,
        before: 50,
        after: 48,
    },
    Counterpart {
        document: 3,
        title: EXAMPLES_TITLE,
        lines: &[(
            "solid = grid.filter(row -> every equal c in row: c)",
            "solid = grid.filter(row -> row.distinct().length <= 1)",
        )],
        quantifiers: 1,
        assertions: 2,
        before: 81,
        after: 79,
    },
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

fn documents() -> [Vec<common::Case>; 4] {
    [
        common::cases(include_str!("../nucleoid.spec.md")),
        common::cases(include_str!("reference.md")),
        common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
    ]
}

fn lexer_tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn equal_nodes(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("Quantified { quantifier: Equal,")
        .count()
}

fn name(name: &str) -> Expr {
    Expr::Identifier(name.to_string())
}

fn number(value: f64) -> Expr {
    Expr::Number(value)
}

fn expression(source: &str) -> Expr {
    parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn quantified(quantifier: Quantifier, binder: &str, collection: Expr, condition: Expr) -> Expr {
    Expr::Quantified {
        quantifier,
        binder: binder.to_string(),
        collection: Box::new(collection),
        condition: Box::new(condition),
    }
}

fn binary(operator: BinaryOp, left: Expr, right: Expr) -> Expr {
    Expr::Binary {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn integral(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => json!(float as i64),
            _ => serde_json::Value::Number(number),
        },
        serde_json::Value::String(text) if text.starts_with("obj:") => json!("obj:#"),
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

fn json_of(runtime: &Runtime, value: &Value) -> serde_json::Value {
    integral(serde_json::from_str(&runtime.serialize_json(value).unwrap()).unwrap())
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => Ok(json_of(runtime, &value)),
        Err(error) => Err(error.to_string()),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn evaluate(source: &str) -> serde_json::Value {
    outcome(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn written(source: &str) -> serde_json::Value {
    assert!(equal_nodes(source) > 0, "{source}");
    evaluate(source)
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    json_of(&runtime, &value)
}

fn checked(runtime: &mut Runtime, source: &str) -> serde_json::Value {
    let count = common::assertions::protected_assertions(&tree(source)).len();
    let case = common::Case {
        title: "all equal quantifier".to_string(),
        source: source.to_string(),
        expected: None,
    };
    let before = runtime.assertions_run();
    let value = common::check_with_count(runtime, &case, count)
        .unwrap_or_else(|reason| panic!("{source}\n{reason}"));
    assert_eq!(runtime.assertions_run() - before, count, "{source}");
    json_of(runtime, &value)
}

fn dependency_set(runtime: &Runtime, key: &NodeKey) -> Vec<String> {
    let mut names: Vec<String> = runtime
        .graph
        .retrieve(key)
        .unwrap_or_else(|| panic!("{key:?} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .collect();
    names.sort();
    names
}

fn counted(collection: &str, binder: &str, key: &str) -> String {
    format!("{collection}.distinct({binder} -> {key}).length <= 1")
}

fn twinned(setup: &str, collection: &str, key: &str) -> (String, String) {
    (
        format!("{setup}all equal v in {collection}: {key}"),
        format!("{setup}{}", counted(collection, "v", key)),
    )
}

fn controlled(text: &str) -> String {
    text.replace(CONTROL, "equal")
}

fn accepted_reading(source: &str) {
    let control = source.replace("equal", CONTROL);
    let tokens = tokenize(source).map(|tokens| format!("{tokens:?}"));
    let control_tokens = tokenize(&control).map(|tokens| controlled(&format!("{tokens:?}")));
    assert_eq!(
        tokens.map_err(|error| error.to_string()),
        control_tokens.map_err(|error| controlled(&error.to_string())),
        "{source}"
    );
    let parsed = parse(source).map(|statements| format!("{statements:?}"));
    assert!(parsed.is_ok(), "{source}");
    let control_parsed = parse(&control).map(|statements| controlled(&format!("{statements:?}")));
    assert_eq!(
        parsed.map_err(|error| error.to_string()),
        control_parsed.map_err(|error| controlled(&error.to_string())),
        "{source}"
    );
    assert_eq!(
        format!("{:?}", outcome(source)),
        controlled(&format!("{:?}", outcome(&control))),
        "{source}"
    );
    let expression = parse_expression(source).map(|expression| format!("{expression:?}"));
    let control_expression =
        parse_expression(&control).map(|expression| controlled(&format!("{expression:?}")));
    assert_eq!(
        expression.map_err(|error| error.to_string()),
        control_expression.map_err(|error| controlled(&error.to_string())),
        "{source}"
    );
}

#[test]
fn every_new_case_runs_as_its_accepted_counterpart() {
    let documents = documents();
    for counterpart in &COUNTERPARTS {
        let case = documents[counterpart.document]
            .iter()
            .find(|case| case.title == counterpart.title)
            .unwrap_or_else(|| panic!("{} is in its document", counterpart.title));
        let mut lines: Vec<&str> = case.source.lines().collect();
        for (line, accepted) in counterpart.lines {
            let places: Vec<usize> = lines
                .iter()
                .enumerate()
                .filter(|(_, written)| *written == line)
                .map(|(index, _)| index)
                .collect();
            assert_eq!(places.len(), 1, "{line}");
            lines[places[0]] = accepted;
        }
        let spelling = lines.join("\n");
        assert_eq!(equal_nodes(&case.source), counterpart.quantifiers);
        assert_eq!(equal_nodes(&spelling), 0, "{}", counterpart.title);
        assert_eq!(lexer_tokens(&case.source), counterpart.after);
        assert_eq!(lexer_tokens(&spelling), counterpart.before);
        assert!(counterpart.after <= counterpart.before);
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(assertions.len(), counterpart.assertions, "{}", case.title);
        assert_eq!(
            common::assertions::protected_assertions(&tree(&spelling)),
            assertions,
            "{}",
            counterpart.title
        );
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        let accepted = common::Case {
            title: case.title.clone(),
            source: spelling,
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions.len()),
            run_checked(&accepted, assertions.len()),
            "{}",
            counterpart.title
        );
    }
}

#[test]
fn the_documents_state_all_equal_quantifiers() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### All-equal quantifiers\n\n```\n")
        .expect("the language reference documents all-equal quantifiers");
    let (example, _) = section.split_once("```").unwrap();
    let case = documents()[1]
        .iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .map(|case| case.source.clone())
        .expect("the reference case is in the executable reference");
    let (_, source) = case.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    for line in [
        "[NUC 250](nuc-0250.md)",
        "all equal name in coll: key           true when every member gives the same key (NUC 250)",
        "every equal name in coll: key         the same quantifier as all equal (NUC 250)",
        "[all-equal quantifiers](../nucleoid.spec.md#all-equal-quantifiers)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    assert!(include_str!("../FEATURES.md").contains("[NUC 250](docs/nuc-0250.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 250](nuc-0250.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## All-equal quantifiers\n")
        .expect("the specification states all-equal quantifiers");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for line in [
        format!("`{first}`"),
        format!("`{last}`"),
        "`tests/all_equal_quantifiers.rs`".to_string(),
        "[NUC 250](docs/nuc-0250.md)".to_string(),
        "`if all equal v in xs: v:`".to_string(),
        "`if (all equal v in xs: v)`".to_string(),
    ] {
        assert!(contract.contains(&line), "{line}");
    }
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    for line in [
        "allEqualQuantifier\n    ::= (ALL | EVERY) 'equal' name IN clauseExpression COLON expression ",
        "      | allEqualQuantifier ",
    ] {
        assert!(grammar.contains(line), "{line}");
    }
}

#[test]
fn an_all_equal_quantifier_builds_one_quantified_node_that_renders_grouped() {
    let expected = quantified(
        Quantifier::Equal,
        "v",
        name("xs"),
        binary(BinaryOp::Modulo, name("v"), number(5.0)),
    );
    assert_eq!(expression("(all equal v in xs: v % 5)"), expected);
    assert_eq!(expression("(every equal v in xs: v % 5)"), expected);
    assert_eq!(expression("(all equal v in xs:v%5)"), expected);
    assert_eq!(expected.to_string(), "(all equal v in xs:v%5)");
    assert_eq!(Quantifier::Equal.as_str(), "all equal");
    for (source, canonical) in [
        (
            "ok = all equal v in xs: v % 5",
            "ok=(all equal v in xs:v%5)",
        ),
        (
            "ok = every equal i in Item: i.currency",
            "ok=(all equal i in Item:i.currency)",
        ),
        (
            "ok = all q in asked: all equal p in Player: p.answers[q]",
            "ok=(all q in asked:(all equal p in Player:p.answers[q]))",
        ),
        (
            "$Team.local = all equal m in $Team.members: m.zone",
            "$Team.local=(all equal m in $Team.members:m.zone)",
        ),
        (
            "ok = (all equal v in xs: v) ? 1 : 2",
            "ok=((all equal v in xs:v)?1:2)",
        ),
        ("ok = !(all equal v in xs: v)", "ok=!(all equal v in xs:v)"),
        (
            "ok = all equal equal in xs: equal",
            "ok=(all equal equal in xs:equal)",
        ),
        (
            "ok = all equal s in why c |> stated: s.holds",
            "ok=(all equal s in c|>why|>stated:s.holds)",
        ),
    ] {
        let statements = tree(source);
        assert_eq!(generate_all(&statements), canonical, "{source}");
        assert_eq!(tree(canonical), statements, "{source}");
    }
    for (window, quantifier) in [
        ("all equal in", Some(Quantifier::All)),
        ("every equal in", Some(Quantifier::All)),
        ("all equal v", None),
        ("every equal v", None),
    ] {
        let tokens = tokenize(window).unwrap();
        assert_eq!(
            Quantifier::starting(&tokens[0].token, &tokens[1].token, &tokens[2].token),
            quantifier,
            "{window}"
        );
    }
}

#[test]
fn an_all_equal_quantifier_holds_when_every_key_matches_the_first() {
    for (setup, collection, key, expected) in [
        ("", "[1, 6, 11]", "v % 5", true),
        ("", "[1, 6, 11]", "v % 3", false),
        ("", "[]", "v", true),
        ("", "[7]", "v", true),
        ("", "[4, 4, 4]", "v", true),
        ("", "[4, 4, 5, 4]", "v", false),
        ("", "[1, \"1\"]", "v", false),
        ("", "[1, true]", "v", false),
        ("", "[\"go\", \"GO\"]", "v", false),
        ("", "[\"go\", \"go\"]", "v", true),
        ("", "[0, -0]", "v", true),
        ("", "[null, null]", "v", true),
        ("o = {}\n", "[null, o.k]", "v", true),
        ("n = 0 / 0\n", "[n, n]", "v", false),
        ("", "[[1, 2], [1, 2]]", "v", true),
        ("", "[[1, 2], [2, 1]]", "v", false),
        ("", "[{a: 1, b: 2}, {b: 2, a: 1}]", "v", true),
        ("", "[{a: 1}, {a: 1, b: 2}]", "v", false),
        ("", "[{a: 1}, {a: 2}]", "v.a > 0", true),
        ("f = x -> x\n", "[f, f]", "v", false),
        ("", "[/a/, /a/]", "v", false),
        ("class P\np = P(x=1)\nq = P(x=1)\n", "[p, q]", "v", false),
        ("class P\np = P(x=1)\nq = P(x=1)\n", "[p, p]", "v", true),
        ("class P\np = P(x=1)\nq = P(x=1)\n", "[p, q]", "v.x", true),
        ("class C\n", "C", "v.k", true),
        ("class C\nC(k=2)\n", "C", "v.k", true),
        ("class C\nC(k=2)\nC(k=2)\n", "C", "v.k", true),
        ("class C\nC(k=2)\nC(k=2)\nC(k=3)\n", "C", "v.k", false),
        (
            "class C\nC(k=2)\nC(k=3)\nC(k=2)\n",
            "C",
            "v.k % 2 == 0",
            false,
        ),
        ("xs = [1, 2, 3]\n", "xs.filter(v -> v > 1)", "v > 1", true),
    ] {
        let (written_source, counted_source) = twinned(setup, collection, key);
        assert_eq!(
            written(&written_source),
            json!(expected),
            "{written_source}"
        );
        assert_eq!(
            evaluate(&counted_source),
            json!(expected),
            "{counted_source}"
        );
    }
}

#[test]
fn short_collections_evaluate_no_key_and_the_first_mismatch_stops_the_walk() {
    let keyed = "calls = []\ndef k(v):\n    calls.push(v)\n    return v\n";
    for (collection, expected) in [
        ("[1, 2, 3]", json!([false, [1, 2]])),
        ("[5]", json!([true, []])),
        ("[]", json!([true, []])),
        ("[4, 4, 4]", json!([true, [4, 4, 4]])),
        ("[4, 4, 5, 4]", json!([false, [4, 4, 5]])),
    ] {
        let source = format!("{keyed}[all equal v in {collection}: k(v), calls]");
        assert_eq!(written(&source), expected, "{source}");
    }
    let population =
        format!("{keyed}class C\nC(k=2)\nC(k=1)\nC(k=1)\n[every equal c in C: k(c.k), calls]");
    assert_eq!(written(&population), json!([false, [2, 1]]));
    let thrown = "def boom(v):\n    if v == 9:\n        throw \"boom\"\n    return v\n";
    assert_eq!(
        written(&format!("{thrown}all equal v in [1, 2, 9]: boom(v)")),
        json!(false)
    );
    assert_eq!(
        written(&format!("{thrown}all equal v in [9]: boom(v)")),
        json!(true)
    );
    let raised = format!("{thrown}all equal v in [1, 9, 2]: boom(v)");
    assert!(equal_nodes(&raised) > 0);
    assert_eq!(
        outcome(&raised),
        outcome(&format!("{thrown}any v in [1, 9, 2]: boom(v) > 5"))
    );
    assert!(outcome(&raised).is_err());
}

#[test]
fn keys_that_change_objects_compare_as_they_stand_after_the_last_evaluation() {
    let world = |first: &str, second: &str, third: &str, change: &str| {
        format!(
            "o = {{k: {first}}}\np = {{k: {second}}}\nq = {{k: {third}}}\nxs = [0, 1, 2]\ndef key(i):\n    if i == 0:\n        return o\n    if i == 1:\n        return p\n    {change}\n    return q\n"
        )
    };
    for (setup, expected) in [
        (world("1", "1", "1", "p.k = 2"), json!([false, false])),
        (world("1", "1", "1", "p.k = 1"), json!([true, true])),
        (
            world("1", "1", "2", "o.k = 2\n    p.k = 2"),
            json!([true, true]),
        ),
        (world("1", "2", "1", "p.k = 1"), json!([false, true])),
        (world("1", "1", "3", "o.k = 3"), json!([false, false])),
    ] {
        let source = format!(
            "{setup}[all equal i in xs: key(i), {}]",
            counted("xs", "i", "key(i)")
        );
        assert_eq!(written(&source), expected, "{source}");
    }
    let listed = "o = {k: 1}\np = {k: 1}\nq = {k: 1}\nxs = [0, 1, 2]\ndef key(i):\n    if i == 0:\n        return [[o]]\n    if i == 1:\n        return [[p]]\n    p.k = 2\n    return [[q]]\n";
    assert_eq!(
        written(&format!(
            "{listed}[all equal i in xs: key(i), {}]",
            counted("xs", "i", "key(i)")
        )),
        json!([false, false])
    );
    let stored = "o = {k: 1}\np = {k: 1}\nq = {k: 1}\nxs = [0, 1, 2]\ndef key(i):\n    if i == 0:\n        return o\n    if i == 1:\n        return p\n    p.k = 2\n    return q\nr = all equal i in xs: key(i)\n[r, p.k]";
    assert_eq!(written(stored), json!([false, 2]));
}

#[test]
fn null_collections_store_null_and_other_values_are_not_collections() {
    for source in [
        "xs = null\nok = all equal v in xs: v\nok",
        "ok = every equal v in null: v\nok",
        "o = {}\nok = all equal v in o.items: v\nok",
    ] {
        assert_eq!(written(source), json!(null), "{source}");
    }
    for collection in ["5", "\"ab\"", "{a: 1}", "true"] {
        let source = format!("all equal v in {collection}: v");
        assert!(equal_nodes(&source) > 0, "{source}");
        let error = outcome(&source).unwrap_err();
        assert_eq!(
            Err(error.clone()),
            outcome(&format!("all v in {collection}: v")),
            "{source}"
        );
        assert!(error.starts_with("TypeError: "), "{error}");
        assert!(error.contains(" is not a collection"), "{error}");
    }
}

#[test]
fn skipped_keys_are_where_the_count_spelling_differs() {
    for (members, expected) in [
        ("[null]", json!([true, null])),
        ("[1, 2, null]", json!([false, null])),
        ("[null, null]", json!([null, null])),
        ("[1, null]", json!([null, null])),
        ("[2, 2]", json!([true, true])),
    ] {
        let source = format!(
            "xs = {members}\nok = all equal v in xs: v\nsp = {}\n[ok, sp]",
            counted("xs", "v", "v")
        );
        assert_eq!(written(&source), expected, "{source}");
    }
    let thrown = "def boom(v):\n    if v == 9:\n        throw \"boom\"\n    return v\n";
    for members in ["[1, 2, 9]", "[9]"] {
        let source = format!("{thrown}xs = {members}\nall equal v in xs: boom(v)");
        assert!(outcome(&source).is_ok(), "{source}");
        let spelling = format!("{thrown}xs = {members}\n{}", counted("xs", "v", "boom(v)"));
        assert!(outcome(&spelling).is_err(), "{spelling}");
    }
}

#[test]
fn over_two_members_all_equal_is_the_negation_of_all_distinct() {
    let pairs = "n = 0 / 0\nclass P\np = P(x=1)\nq = P(x=1)\nf = v -> v\npairs = [[1, 1], [1, 2], [n, n], [0, -0], [null, null], [[1], [1]], [{a: 1}, {a: 1}], [\"a\", \"A\"], [1, \"1\"], [p, q], [p, p], [f, f]]\n";
    let source = format!("{pairs}pairs.map(xs -> [all equal v in xs: v, all distinct v in xs: v])");
    let results = written(&source);
    let rows = results.as_array().unwrap();
    assert_eq!(rows.len(), 12);
    for row in rows {
        assert_eq!(row[0], json!(!row[1].as_bool().unwrap()), "{row}");
    }
    assert_eq!(
        rows.iter().map(|row| row[0].clone()).collect::<Vec<_>>(),
        [
            true, false, false, true, true, true, true, false, false, false, true, false
        ]
        .map(|value| json!(value))
    );
}

#[test]
fn keys_read_binders_parameters_this_and_class_level_instances() {
    for (source, expected) in [
        (
            "A = [[1, 1], [2, 3]]\n[all a in A: all equal b in a: b, any a in A: all equal b in a: b]",
            json!([false, true]),
        ),
        (
            "xs = [1, 2]\nys = [3, 5]\nall x in xs: all equal y in ys: y % x",
            json!(true),
        ),
        (
            "xs = [2, 3]\nys = [3, 5]\nall x in xs: all equal y in ys: y % x",
            json!(false),
        ),
        (
            "xs = [1, 2, 3]\nall equal x in xs: none y in xs: y > x + 5",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nall equal x in xs: exactly 1 y in xs: y > x",
            json!(false),
        ),
        (
            "A = [[1, 6], [2, 7]]\nall equal a in A: all equal v in a: v % 5",
            json!(true),
        ),
        (
            "def flat(xs, m) => all equal x in xs: x % m\n[flat([1, 4, 7], 3), flat([1, 2], 3), flat([], 3)]",
            json!([true, false, true]),
        ),
        (
            "class Box(m):\n    this.m = m\n    def flat(xs) => all equal x in xs: x % this.m\nb = Box(3)\n[b.flat([1, 4]), b.flat([1, 2])]",
            json!([true, false]),
        ),
        (
            "class Box(m):\n    self.m = m\n    def flat(self, xs): return all equal x in xs: x % self.m\nb = Box(3)\n[b.flat([1, 4]), b.flat([1, 2])]",
            json!([true, false]),
        ),
        (
            "groups = [[2, 4], [1, 2]]\ngroups.map(g -> all equal v in g: v % g.length)",
            json!([true, false]),
        ),
        (
            "def flat(xs):\n    m = 3\n    return all equal x in xs: x % m\nflat([1, 4])",
            json!(true),
        ),
        (
            "class Shape\na = Shape(size=2)\nb = Shape(size=4)\n$Shape.even = all equal other in Shape: other.size % $Shape.size\nc = Shape(size=6)\n[a.even, b.even, c.even]",
            json!([true, false, false]),
        ),
        (
            "class Order\n$Order.uniform = all equal i in $Order.items: i\no = Order(items=[1, 1])\np = Order(items=[1, 2])\n[o.uniform, p.uniform]",
            json!([true, false]),
        ),
        (
            "x = 7\nr = all equal x in [1, 1]: x\n[r, x]",
            json!([true, 7]),
        ),
        (
            "class Bidder\nBidder(bids=[3, 5])\nBidder(bids=[3, 4])\nr = [0, 1].map(k -> all equal b in Bidder: b.bids[k])\nr",
            json!([true, false]),
        ),
    ] {
        assert_eq!(written(source), expected, "{source}");
    }
    let unbound = "r = all equal x in [1, 2]: x\nx";
    assert!(equal_nodes(unbound) > 0);
    assert_eq!(outcome(unbound), outcome("r = all x in [1, 2]: x > 0\nx"));
    assert!(outcome(unbound).is_err());
    let hidden = "xs = [1, 2]\nf = v -> v > x\nr = all equal x in xs: f(x)\nr";
    assert!(equal_nodes(hidden) > 0);
    assert_eq!(
        outcome(hidden),
        outcome("xs = [1, 2]\nf = v -> v > x\nr = any x in xs: f(x)\nr")
    );
    assert!(outcome(hidden).is_err());
}

#[test]
fn all_equal_quantifiers_stay_live_and_explain_themselves() {
    let mut runtime = Runtime::new();
    let initial = "class Order\na = Order(code=1)\nb = Order(code=1)\nc = Order(code=1)\nxs = [1, 5, 9]\nsame = all equal o in Order: o.code\nflat = every equal x in xs: x % 4\n[same, flat]";
    assert_eq!(equal_nodes(initial), 2);
    assert_eq!(outcome_in(&mut runtime, initial), Ok(json!([true, true])));
    let same = NodeKey::variable("same");
    let flat = NodeKey::variable("flat");
    for (step, expected, reads) in [
        (
            "[same, flat]",
            json!([true, true]),
            &["$Order", "a.code", "b.code", "c.code"][..],
        ),
        (
            "b.code = 2\n[same, flat]",
            json!([false, true]),
            &["$Order", "a.code", "b.code"][..],
        ),
        (
            "xs = [1, 2, 5]\n[same, flat]",
            json!([false, false]),
            &["$Order", "a.code", "b.code"][..],
        ),
        (
            "d = Order(code=1)\n[same, flat]",
            json!([false, false]),
            &["$Order", "a.code", "b.code"][..],
        ),
        (
            "b.code = 1\n[same, flat]",
            json!([true, false]),
            &["$Order", "a.code", "b.code", "c.code", "d.code"][..],
        ),
        (
            "xs = [7]\n[same, flat]",
            json!([true, true]),
            &["$Order", "a.code", "b.code", "c.code", "d.code"][..],
        ),
        (
            "c.code = 3\n[same, flat]",
            json!([false, true]),
            &["$Order", "a.code", "b.code", "c.code"][..],
        ),
    ] {
        assert_eq!(outcome_in(&mut runtime, step), Ok(expected), "{step}");
        assert_eq!(dependency_set(&runtime, &same), reads, "{step}");
        assert_eq!(dependency_set(&runtime, &flat), ["xs"], "{step}");
    }
    for (probe, expected) in [
        (
            "(why same)[0].rule",
            json!("same = (all equal o in Order:o.code)"),
        ),
        (
            "(why flat)[0].rule",
            json!("flat = (all equal x in xs:x%4)"),
        ),
        (
            "(why same).map(s => s.node)",
            json!(["same", "$Order", "a.code", "b.code", "c.code"]),
        ),
        ("(affects a.code).map(s => s.node)", json!(["same"])),
        ("(affects d.code).map(s => s.node)", json!([])),
        ("(affects xs).map(s => s.node)", json!(["flat"])),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
}

#[test]
fn class_level_rules_validate_and_failed_statements_roll_back() {
    for (rule, spelled) in [
        (
            "$C.p = all equal x in C: x.k == missing",
            "$C.p = any x in C: x.k == missing",
        ),
        (
            "$C.p = all equal x in missing: x",
            "$C.p = any x in missing: x",
        ),
        ("$C.p = all equal x in C: x.p", "$C.p = any x in C: x.p"),
    ] {
        for population in ["", "C(k=1)\n", "C(k=1)\nC(k=2)\n"] {
            let source = format!("class C\n{population}{rule}");
            assert!(equal_nodes(&source) > 0, "{source}");
            assert_eq!(
                outcome(&source),
                outcome(&format!("class C\n{population}{spelled}")),
                "{source}"
            );
        }
    }
    for collection in ["[1]", "[1, 2]"] {
        let source =
            format!("class C\nC(k=1)\n$C.a = $C.b\n$C.b = all equal x in {collection}: $C.a");
        assert!(equal_nodes(&source) > 0, "{source}");
        assert_eq!(
            outcome(&source),
            outcome(&format!(
                "class C\nC(k=1)\n$C.a = $C.b\n$C.b = any x in {collection}: $C.a"
            )),
            "{source}"
        );
        assert!(outcome(&source).is_err(), "{source}");
    }
    let initial = "def check(value):\n    if value < 0:\n        throw \"NEGATIVE\"\n    return value % 3\nxs = [1, 4]\nflat = all equal x in xs: check(x)\nclass Item(qty):\n    this.qty = qty\nfirst = Item(1)\nitem = Item(4)\nsame = all equal i in Item: check(i.qty)\nassert(flat, true)\nassert(same, true)";
    let failing = [
        ("xs = [-1, 1]", "NEGATIVE"),
        ("xs = [1, 4, -1]", "NEGATIVE"),
        ("item.qty = -1", "NEGATIVE"),
        ("other = Item(-3)", "NEGATIVE"),
        ("mid = Item(7)\nthrow \"ROLLBACK\"", "ROLLBACK"),
    ];
    let mut actual = Runtime::new();
    checked(&mut actual, initial);
    let mut control = Runtime::new();
    checked(&mut control, initial);
    for (source, thrown) in failing {
        let error = actual.run(source).unwrap_err();
        assert_eq!(
            error.thrown_value(),
            Some(&Value::String(thrown.to_string())),
            "{source}"
        );
        runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    }
    let settled = "xs = [1, 2, -1]\nassert(flat, false)\nxs = [1, 4]\nassert(flat, true)\nmid = Item(7)\nassert(same, true)\nmid.qty = 5\nassert(same, false)\nfirst.qty = 2\nassert(same, false)\nmid.qty = -5\nassert(same, false)";
    checked(&mut actual, settled);
    let mut witness = Runtime::new();
    checked(&mut witness, initial);
    for (source, _) in failing {
        assert!(witness.run(source).is_err(), "{source}");
    }
    checked(&mut witness, settled);
    runtime_equivalence::assert_equivalent(&actual, None, &witness, None);
    let error = actual.run("item.qty = 2").unwrap_err();
    assert_eq!(
        error.thrown_value(),
        Some(&Value::String("NEGATIVE".to_string()))
    );
    runtime_equivalence::assert_equivalent(&actual, None, &witness, None);
    for (source, expected) in [
        (
            "class Seat\na = Seat(row=1)\nb = Seat(row=1)\ntogether = all equal s in Seat: s.row\ntry: b.row = 2; assert: together, false; throw 1 catch: assert: error, 1\n[together, b.row]",
            json!([true, 1]),
        ),
        (
            "class Part\nPart(tag=1)\nsame = all equal q in Part: q.tag\nlater = suppose: Part(tag=2); same\n[later, same, Part.length]",
            json!([false, true, 1]),
        ),
        (
            "limit = 5\nxs = [6, 7]\nr = all equal x in xs: x > limit.value\nlimit = 6\nkept = r.value\nxs.push(1)\n[kept, r]",
            json!([true, false]),
        ),
        (
            "xs = [1, 4]\ncap = 3\nr = all equal x in xs.value: x % cap\nxs.push(2)\nkept = r.value\ncap = 2\n[kept, r]",
            json!([true, false]),
        ),
    ] {
        let mut runtime = Runtime::new();
        assert!(equal_nodes(source) > 0, "{source}");
        assert_eq!(checked(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn all_equal_quantifiers_over_selections_are_reasoning_observers() {
    let mut runtime = Runtime::new();
    let program = "a = 1\nb = a + 2\nc = b * 2\nstep = all equal s in why c: s.holds\nplain = all equal v in [a, b]: v";
    assert_eq!(equal_nodes(program), 2);
    let _: Result<serde_json::Value, String> = outcome_in(&mut runtime, program);
    for (probe, expected) in [
        ("(affects a).map(s => s.node)", json!(["b", "plain", "c"])),
        ("(why step).length", json!(0)),
        ("(why plain).map(s => s.node)", json!(["plain", "a", "b"])),
        (
            "(why plain)[0].rule",
            json!("plain = (all equal v in [a,b]:v)"),
        ),
        ("[step, plain]", json!([false, false])),
        ("b = a + 0\n[step, plain]", json!([false, true])),
        ("c = 5\n[step, plain]", json!([true, true])),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
}

#[test]
fn all_equal_quantifiers_stand_wherever_all_distinct_stands() {
    let xs = "xs = [1, 6]\n";
    for (source, expected) in [
        ("r = all equal v in xs: v % 5\nr", json!(true)),
        (
            "assert: all equal v in xs: v % 5, true\n\"ok\"",
            json!("ok"),
        ),
        (
            "assert(all equal v in xs: v % 5, true)\n\"ok\"",
            json!("ok"),
        ),
        (
            "[all equal v in xs: v % 5, every equal v in xs: v]",
            json!([true, false]),
        ),
        ("r = {k: all equal v in xs: v % 5}\nr.k", json!(true)),
        ("r = [0, 1][all equal v in xs: v % 5 ? 1 : 0]\nr", json!(1)),
        (
            "r = (all equal v in xs: v % 5) ? \"a\" : \"b\"\nr",
            json!("a"),
        ),
        ("String(all equal v in xs: v % 5)", json!("true")),
        ("r = !(all equal v in xs: v % 5)\nr", json!(false)),
        ("r = (all equal v in xs:\n    v % 5)\nr", json!(true)),
        (
            "if all equal v in xs: v % 5:\n    r = 1\nelse:\n    r = 2\nr",
            json!(1),
        ),
        ("if all equal v in xs: v % 5\n    r = 1\nr", json!(1)),
        ("if (all equal v in xs: v % 5)\n    r = 1\nr", json!(1)),
        ("if every equal v in xs: v % 5: r = 1\nr", json!(1)),
        (
            "if false:\n    r = 1\nelse if all equal v in xs: v % 5\n    r = 2\nr",
            json!(2),
        ),
        (
            "if false:\n    r = 1\nelse every equal v in xs: v % 5\n    r = 2\nr",
            json!(2),
        ),
        (
            "if false:\n    r = 1\nelse every equal v in xs: v % 5:\n    r = 2\nr",
            json!(2),
        ),
        (
            "if false:\n    r = 1\nelif all equal v in xs: v % 5:\n    r = 2\nr",
            json!(2),
        ),
        (
            "while all equal v in xs: v % 5:\n    xs.push(xs.length)\nxs",
            json!([1, 6, 2]),
        ),
        (
            "while not all equal v in xs: v:\n    xs = [1, 1]\nxs",
            json!([1, 1]),
        ),
        ("`${(all equal v in xs: v % 5)}`", json!("true")),
        ("\"${(all equal v in xs: v % 5)}\"", json!("true")),
        ("f\"{(all equal v in xs: v % 5)}\"", json!("true")),
        (
            "r = [x for x in xs if all equal v in xs: v % 5]\nr",
            json!([1, 6]),
        ),
        ("f = () => all equal v in xs: v % 5\nf()", json!(true)),
        (
            "def g():\n    return all equal v in xs: v % 5\ng()",
            json!(true),
        ),
        ("r = all v in xs: all equal w in xs: w % 5\nr", json!(true)),
        ("r = any b in [all equal v in xs: v % 5]: b\nr", json!(true)),
        (
            "r = all equal v in [x for x in xs if x > 1]: v\nr",
            json!(true),
        ),
        ("not all equal v in xs: v", json!(true)),
        (
            "ys = [{a: 1, b: 5}, {a: 0, b: 1}]\nx = true\nx and all equal v in ys: v.a or v.b",
            json!(true),
        ),
        (
            "class Item\nItem(open=true, c=\"EUR\")\nItem(open=false, c=\"USD\")\nItem(open=true, c=\"EUR\")\nall equal i in Item.filter(.open): i.c",
            json!(true),
        ),
        (
            "class Foo\nFoo(c=1)\nr = all equal v in xs: v % 5\ns = all equal x in all Foo: c\n[r, s]",
            json!([true, true]),
        ),
        ("r = all equal v in xs: v % 5\ns = `${r}`\ns", json!("true")),
    ] {
        let program = format!("{xs}{source}");
        assert_eq!(written(&program), expected, "{program}");
    }
    for (source, expected) in [
        (
            "xs = [1, 6]\n(all equal v in xs: v) = 1",
            "SyntaxError: Cannot assign to (all equal v in xs:v) (line 2, column 1)",
        ),
        (
            "xs = [1, 6]\ndelete all equal x in xs: x",
            "SyntaxError: Cannot delete (all equal x in xs:x) (line 2, column 1)",
        ),
    ] {
        assert!(equal_nodes(source) > 0, "{source}");
        assert_eq!(outcome(source), Err(expected.to_string()), "{source}");
    }
    let program = parse_program("xs = [1, 6]\nr = (all equal v in xs: v)\nr").unwrap();
    assert_eq!(
        program.positions,
        [
            Position::new(1, 1),
            Position::new(2, 1),
            Position::new(3, 1)
        ]
    );
}

#[test]
fn every_parse_run_reads_all_equal_quantifiers_beside_its_own_forms() {
    for source in [
        "xs = [1, 1]\nr = all equal v in xs: v",
        "xs = [1, 1]\ng = (+)\nr = all equal v in xs: v\n[g(1, 2), r]",
        "xs = [1, 1]\nr = [one v in xs: v > 0, all equal v in xs: v]",
        "xs = [1, 1]\nr = [none v in xs: v > 5, all equal v in xs: v]",
        "xs = [1, 1]\ndef f(a, b) => [a, b]\nr = f(all equal v in xs: v; all equal v in xs: v + 1)",
        "xs = [1, 1]\ndef f(a, b) => [a, b]\nr = f(all equal v in xs: v; (+))",
        "xs = [1, 1]\nr = [the v in xs: v > 0, all equal v in xs: v, most v in xs: v > 0]",
        "xs = [1, 1]\nr = `${(all equal v in xs: v)} ${(one v in xs: v > 0)}`",
    ] {
        let twin = source.replace("all equal", "all distinct");
        assert!(equal_nodes(source) > 0, "{source}");
        assert_eq!(
            format!("{:?}", tree(source)).replace("quantifier: Equal", "quantifier: Distinct"),
            format!("{:?}", tree(&twin)),
            "{source}"
        );
        assert!(outcome(source).is_ok(), "{source}");
    }
}

#[test]
fn the_accepted_readings_of_the_words_stay() {
    for source in [
        "xs = [1, 1]\nall equal v in xs",
        "xs = [1, 1]\nr = all equal v in xs\nr",
        "xs = [1, 1]\nr = every equal v in xs\nr",
        "class equal\nxs = [1, 1]\nr = all equal v in xs\nr",
        "equal = 2\nxs = [1, 1]\nr = every equal v in xs\nr",
        "xs = [1, 1]\nr = all equal v in xs if v > 0: v",
        "class equal\nxs = [1, 1]\nr = all equal v in xs if v > 0: v\nr",
        "xs = [1, 1]\nr = all equal v xs: v\nr",
        "class equal\nxs = [1, 1]\nr = all equal v xs: v\nr",
        "xs = [1, 1]\nr = all equal v in lambda: v\nr",
        "xs = [1, 2]\nall equal in xs: equal > 0",
        "xs = [1, 2]\nr = every equal in xs: equal > 1\nr",
        "xs = [1, 2]\nr = all distinct equal in xs: equal\nr",
        "equal = 2\nequal + 1",
        "def equal(a, b) => a == b\nequal(1, 1)",
        "class equal\nequal()",
        "o = {equal: 1}\no.equal",
        "all = 7\nxs = [1, 1]\n`${all equal v in xs: v}`",
        "all = 7\nxs = [1, 1]\n`${every equal v in xs: v}`",
        "xs = [1, 1]\n\"{{all equal v in xs: v}}\"",
        "xs = [1, 1]\n\"{{(all equal v in xs: v)}}\"",
        "class Foo\nall equal x in all Foo: c",
    ] {
        accepted_reading(source);
    }
    assert_eq!(
        expression("all equal v in xs: v"),
        Expr::ClassRef("equal".to_string())
    );
    assert_eq!(
        expression("(all equal v in xs: v)"),
        quantified(Quantifier::Equal, "v", name("xs"), name("v"))
    );
    assert_eq!(
        evaluate("xs = [1, 1]\n[\"{{all equal v in xs: v}}\", \"{{(all equal v in xs: v)}}\"]"),
        json!(["{{all equal v in xs: v}}", "{{(all equal v in xs: v)}}"])
    );
    assert_eq!(
        evaluate("all = 7\nxs = [1, 1]\n[`${all equal v in xs: v}`, `${(all equal v in xs: v)}`]"),
        json!(["7", "true"])
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-all-equal-quantifiers-{label}-{}.nuc",
            std::process::id()
        ));
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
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

fn piped(source: &str, options: &[&str]) -> Output {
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

fn lines(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::to_string)
        .collect()
}

fn same_output(written: &Output, spelling: &Output, label: &str) {
    assert_eq!(written.status.code(), spelling.status.code(), "{label}");
    assert_eq!(lines(&written.stdout), lines(&spelling.stdout), "{label}");
    assert_eq!(lines(&written.stderr), lines(&spelling.stderr), "{label}");
}

#[test]
fn files_modes_and_piped_sessions_read_all_equal_quantifiers() {
    let file = SourceFile::new("file");
    for (setup, declaration, tail) in [
        ("xs = [1, 6, 11]\n", ("ok", "xs", "v % 5"), "xs.push(3)\nok"),
        (
            "class Item\na = Item(currency=\"EUR\")\n",
            ("mono", "Item", "v.currency"),
            "Item(currency=\"EUR\")\nmono",
        ),
        ("xs = [1, 6]\n", ("ok", "xs", "v.foo()"), "ok"),
    ] {
        let (variable, collection, key) = declaration;
        let written = format!("{setup}{variable} = all equal v in {collection}: {key}\n{tail}");
        let spelling = format!(
            "{setup}{variable} = {}\n{tail}",
            counted(collection, "v", key)
        );
        assert!(equal_nodes(&written) > 0, "{written}");
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--json", "--graph"][..],
            &["--state"][..],
            &["--dot"][..],
            &["--check"][..],
            &["--error-format", "json"][..],
            &["--now", "1700000000000"][..],
        ] {
            same_output(
                &file.run(&written, options),
                &file.run(&spelling, options),
                &format!("{options:?} {written}"),
            );
        }
        same_output(
            &piped(&written, &["--stdin"]),
            &piped(&spelling, &["--stdin"]),
            &written,
        );
    }
    let ran = file.run("xs = [1, 6, 11]\nok = all equal v in xs: v % 5\nok", &[]);
    assert!(ran.status.success(), "{ran:?}");
    assert_eq!(lines(&ran.stdout), ["true"]);
    let session = "xs = [1, 6, 11]\nok = EQUAL\nok\nxs.push(3)\nok\nxs.pop()\nif EQUAL:\n    state = \"colon\"\n\nstate\nif (EQUAL)\n    state = \"grouped\"\n\nstate\nif false\n    state = \"never\"\nelse if EQUAL:\n    state = \"else\"\n\nstate\nn = 0\nwhile EQUAL:\n    n = n + 1\n    xs.push(n + 1)\n\nn\nok\n.exit\n";
    let written = session.replace("EQUAL", "all equal v in xs: v % 5");
    let spelling = session.replace("EQUAL", &counted("xs", "v", "v % 5"));
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = piped(&written.replace('\n', newline), options);
            let accepted = piped(&spelling.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            same_output(&output, &accepted, &format!("{options:?}"));
            let printed = lines(&output.stdout);
            let expected = if options.contains(&"--json") {
                [
                    "[1.0,6.0,11.0]",
                    "true",
                    "true",
                    "4.0",
                    "false",
                    "3.0",
                    "\"colon\"",
                    "\"colon\"",
                    "\"grouped\"",
                    "\"grouped\"",
                    "\"else\"",
                    "\"else\"",
                    "0.0",
                    "null",
                    "1.0",
                    "false",
                ]
            } else {
                [
                    "1,6,11", "true", "true", "4", "false", "3", "colon", "colon", "grouped",
                    "grouped", "else", "else", "0", "null", "1", "false",
                ]
            };
            assert!(
                printed.ends_with(&expected.map(String::from)),
                "{options:?} {printed:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.250.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-250-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(equal_nodes(&record.code) > 0, "{}", record.id);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        assert!(count > 0, "{}", record.id);
        let case = common::Case {
            title: record.id.clone(),
            source: record.code.clone(),
            expected: record.returns.clone(),
        };
        let _: serde_json::Value = run_checked(&case, count);
    }
}

#[test]
fn parse_program_and_parse_expression_read_the_same_nodes() {
    let program = parse_program("r = all equal x in [1]: x").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: expression("(all equal x in [1]: x)"),
        }]
    );
    assert_eq!(
        expression("(all equal x in [1, 2]: x) && true"),
        Expr::Logical {
            operator: LogicalOp::And,
            left: Box::new(quantified(
                Quantifier::Equal,
                "x",
                Expr::List(vec![number(1.0), number(2.0)]),
                name("x")
            )),
            right: Box::new(Expr::Bool(true)),
        }
    );
    assert_eq!(
        expression("(all equal x in xs: x && true)"),
        quantified(Quantifier::Equal, "x", name("xs"), expression("x && true"))
    );
    assert_eq!(
        expression("[all equal x in xs: x, all distinct y in ys: y]"),
        Expr::List(vec![
            quantified(Quantifier::Equal, "x", name("xs"), name("x")),
            quantified(Quantifier::Distinct, "y", name("ys"), name("y")),
        ])
    );
    assert_eq!(
        parse_program("all equal x in xs: x").unwrap().statements,
        vec![Stmt::Expression(quantified(
            Quantifier::Equal,
            "x",
            name("xs"),
            name("x")
        ))]
    );
}

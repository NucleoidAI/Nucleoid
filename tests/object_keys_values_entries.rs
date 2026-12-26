mod common;

use std::fs;
use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::{NodeKey, ShapeKey};
use nucleoid::lang::ast::parse;
use nucleoid::{ErrorKind, ObjectId, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::{Value as Json, json};

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid keeps the names and values of an object live with Object keys and values",
    "Nucleoid lists the entries of each instance's own object in a class level rule and waits for one that is unknown",
    "Nucleoid lists an instance's id and derived properties but not the property that the rule declares",
    "Nucleoid refuses to list a value that is not an object and restores the object",
];
const REFERENCE_TITLE: &str =
    "Nucleoid lists ingredient swaps with Object keys, values, and entries";
const FEATURES_TITLE: &str = "Object.entries keeps the rows of a settings page live";
const EXAMPLES_TITLE: &str = "Object.values keeps each person's circle of friends live";
const OTHER_TITLES: [&str; 3] = [REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE];

const CALLS: [&str; 3] = ["Object.keys", "Object.values", "Object.entries"];

const STOCK: &str = "none = {}
stock = {oil: 2, rice: 1}
names = Object.keys(stock)
held = Object.values(stock)
rows = Object.entries(stock)";

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";

type Failure = (ErrorKind, String, Position);

fn documents() -> [Vec<common::Case>; 4] {
    [
        common::cases(include_str!("../nucleoid.spec.md")),
        common::cases(include_str!("reference.md")),
        common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
    ]
}

fn is_new(title: &str) -> bool {
    SPEC_TITLES.contains(&title) || OTHER_TITLES.contains(&title)
}

fn calls(source: &str) -> usize {
    CALLS
        .iter()
        .map(|call| source.matches(&format!("{call}(")).count())
        .sum()
}

fn assertion_count(source: &str) -> usize {
    let statements = parse(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    common::assertions::protected_assertions(&statements).len()
}

#[track_caller]
fn checked(runtime: &mut Runtime, source: &str) -> Value {
    let case = common::Case {
        title: "object entry lists".to_string(),
        source: source.to_string(),
        expected: None,
    };
    common::check_with_count(runtime, &case, assertion_count(source))
        .unwrap_or_else(|reason| panic!("{source}\n{reason}"))
}

#[track_caller]
fn run(source: &str) -> Runtime {
    let mut runtime = Runtime::new();
    checked(&mut runtime, source);
    runtime
}

fn integral(value: Json) -> Json {
    match value {
        Json::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => json!(float as i64),
            _ => Json::Number(number),
        },
        Json::Array(items) => Json::Array(items.into_iter().map(integral).collect()),
        Json::Object(fields) => Json::Object(
            fields
                .into_iter()
                .map(|(name, value)| (name, integral(value)))
                .collect(),
        ),
        other => other,
    }
}

#[track_caller]
fn evaluate(runtime: &mut Runtime, source: &str) -> Json {
    let value = checked(runtime, source);
    integral(serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap())
}

#[track_caller]
fn result(source: &str) -> Json {
    evaluate(&mut Runtime::new(), source)
}

#[track_caller]
fn failure_in(runtime: &mut Runtime, source: &str) -> Failure {
    let error = runtime
        .run(source)
        .expect_err(&format!("{source} must fail"));
    (
        error.kind(),
        error.message(),
        error.position().expect("errors are positioned"),
    )
}

#[track_caller]
fn failure(source: &str) -> Failure {
    failure_in(&mut Runtime::new(), source)
}

fn error(kind: ErrorKind, message: &str, line: usize, column: usize) -> Failure {
    (kind, message.to_string(), Position::new(line, column))
}

fn lists(object: &str) -> String {
    format!("[Object.keys({object}), Object.values({object}), Object.entries({object})]")
}

fn listing(rows: &Json) -> Json {
    let rows = rows.as_array().unwrap();
    let column =
        |index: usize| -> Vec<Json> { rows.iter().map(|row| row[index].clone()).collect() };
    json!([column(0), column(1), rows])
}

fn indented(source: &str) -> String {
    source.lines().map(|line| format!("    {line}\n")).collect()
}

fn object_id(runtime: &mut Runtime, name: &str) -> ObjectId {
    match runtime.run(name).unwrap() {
        Value::Object(id) => id,
        other => panic!("{name} is {other:?}"),
    }
}

fn sorted(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut items: Vec<String> = items.collect();
    items.sort();
    items
}

fn entry_observers(runtime: &Runtime) -> Vec<String> {
    sorted(runtime.graph.nodes().flat_map(|node| {
        runtime
            .graph
            .shape_dependencies(&node.key)
            .filter(|shape| matches!(shape, ShapeKey::Entries(_)))
            .map(move |shape| format!("{} {shape}", node.key))
    }))
}

fn graph_listing(runtime: &Runtime) -> Vec<String> {
    sorted(runtime.graph.nodes().map(|node| {
        let reads = sorted(node.dependencies.iter().map(ToString::to_string));
        let updates = sorted(node.dependents.iter().map(ToString::to_string));
        let observes = sorted(
            runtime
                .graph
                .shape_dependencies(&node.key)
                .map(ToString::to_string),
        );
        format!(
            "{} [{}] reads {reads:?} observes {observes:?} updates {updates:?}",
            node.key, node.kind
        )
    }))
}

fn reads(runtime: &mut Runtime, rule: &NodeKey, object: &str) -> Vec<String> {
    let id = object_id(runtime, object);
    let node = runtime
        .graph
        .retrieve(rule)
        .unwrap_or_else(|| panic!("{rule} is filed"));
    sorted(
        node.dependencies
            .iter()
            .map(|key| key.as_str().replace(id.as_str(), object)),
    )
}

struct Watch {
    runtime: Runtime,
    rules: Vec<&'static str>,
    runs: Vec<u64>,
}

impl Watch {
    #[track_caller]
    fn new(rules: &[&'static str], program: &str) -> Self {
        let mut runtime = Runtime::new();
        for rule in rules {
            checked(
                &mut runtime,
                &format!(
                    "ran_{rule} = []\ndef {rule}_of(o):\n    ran_{rule}.push(1)\n    return o"
                ),
            );
        }
        checked(&mut runtime, program);
        let mut watch = Self {
            runtime,
            rules: rules.to_vec(),
            runs: vec![0; rules.len()],
        };
        assert_eq!(
            watch.fresh(),
            rules,
            "each rule runs once when it is declared"
        );
        watch
    }

    #[track_caller]
    fn fresh(&mut self) -> Vec<&'static str> {
        let mut fresh = Vec::new();
        for (rule, runs) in self.rules.iter().zip(&mut self.runs) {
            let counted = evaluate(&mut self.runtime, &format!("ran_{rule}.length"))
                .as_u64()
                .unwrap();
            fresh.extend((*runs..counted).map(|_| *rule));
            *runs = counted;
        }
        fresh
    }

    #[track_caller]
    fn after(&mut self, change: &str) -> Vec<&'static str> {
        checked(&mut self.runtime, change);
        self.fresh()
    }
}

#[test]
fn every_document_case_runs_its_assertions_and_leaves_no_rule_that_lists() {
    let mut found = Vec::new();
    let mut assertions = 0;
    let mut written = 0;
    for case in documents().iter().flatten() {
        if !is_new(&case.title) {
            continue;
        }
        let count = assertion_count(&case.source);
        assert!(count > 0, "{} asserts its behavior", case.title);
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        let mut runtime = Runtime::new();
        common::check_with_count(&mut runtime, case, count)
            .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
        assert_eq!(runtime.assertions_run(), count, "{}", case.title);
        assert!(entry_observers(&runtime).is_empty(), "{}", case.title);
        assertions += count;
        written += calls(&case.source);
        found.push(case.title.clone());
    }
    assert_eq!(found[..4], SPEC_TITLES);
    assert_eq!(found[4..], OTHER_TITLES);
    assert_eq!(assertions, 14);
    assert_eq!(written, 13);
}

#[test]
fn the_document_cases_stand_between_the_equals_and_the_constructor_cases() {
    let [spec, reference, features, examples] = documents();
    let [first, second, third, fourth] = SPEC_TITLES;
    for (cases, titles) in [
        (
            spec,
            &[
                "Nucleoid uses equals in class level rules and lambdas and keeps a class's own equals method",
                first,
                second,
                third,
                fourth,
                "Nucleoid computes floating point absolute values with fabs",
            ][..],
        ),
        (
            reference,
            &[
                "Nucleoid keeps a login check live with equals and Equals",
                REFERENCE_TITLE,
                "Nucleoid initializes properties from constructor parameters",
            ],
        ),
        (
            features,
            &[
                "Equals names keep a sign-up form's password match and its chosen channels live",
                FEATURES_TITLE,
                "Constructor parameters can assign the properties they name",
            ],
        ),
        (
            examples,
            &[
                "Equals names keep a warehouse's arrived shipments and late orders live",
                EXAMPLES_TITLE,
                "Initializing parameters keep a fleet's service schedule live",
            ],
        ),
    ] {
        let places: Vec<usize> = titles
            .iter()
            .map(|title| {
                cases
                    .iter()
                    .position(|case| case.title == *title)
                    .unwrap_or_else(|| panic!("no case {title}"))
            })
            .collect();
        assert!(places.is_sorted(), "{titles:?} {places:?}");
    }
}

#[test]
fn the_documents_show_the_calls_and_link_their_contract() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Object keys, values, and entries\n\n```\n")
        .expect("the language reference documents the calls");
    let (example, rest) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case stands in its document");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    let (rest, _) = rest.split_once("\n### ").unwrap();
    for text in [
        case.expected.as_deref().unwrap(),
        "[NUC 268](nuc-0268.md)",
        "(../nucleoid.spec.md#object-keys-values-and-entries)",
    ] {
        assert!(rest.contains(text), "{text}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Object keys, values, and entries\n")
        .expect("the specification states the contract");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    for text in [
        "[NUC 268](docs/nuc-0268.md)",
        "`tests/object_keys_values_entries.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
    for (document, link) in [
        (
            include_str!("../FEATURES.md"),
            "(nucleoid.spec.md#object-keys-values-and-entries)",
        ),
        (
            include_str!("../docs/examples.md"),
            "(../nucleoid.spec.md#object-keys-values-and-entries)",
        ),
    ] {
        assert!(document.contains(link), "{link}");
    }
}

#[test]
fn each_call_lists_the_entries_that_a_spread_copies() {
    let mut runtime = run("class Order
$Order.double = $Order.price * 2
enum Color: RED, GREEN
order = Order(price=4)
stock = {oil: 2, rice: 1, salt: null}
shop = {name: \"Bo\", stock: stock}
shelf = Object()
shelf.top = \"jam\"
crates = [{a: 1}, {b: 2, c: 3}]
def halved(n) => {n, half: n / 2}");
    let stock = json!([["oil", 2], ["rice", 1], ["salt", null]]);
    let order = json!([["id", "order"], ["price", 4], ["double", 8]]);
    for (object, rows) in [
        ("{}", json!([])),
        ("Object()", json!([])),
        ("shelf", json!([["top", "jam"]])),
        ("stock", stock.clone()),
        ("shop.stock", stock.clone()),
        ("(stock)", stock.clone()),
        ("stock.value", stock.clone()),
        ("stock@0", stock.clone()),
        ("stock.none ?? stock", stock.clone()),
        ("stock.oil > 1 ? stock : 3", stock),
        (
            "{\"10\": 1, \"2\": 2, b: 3, \"x y\": 4, \"\": 5}",
            json!([["10", 1], ["2", 2], ["b", 3], ["x y", 4], ["", 5]]),
        ),
        (
            "{rice: 7, ...stock, oil: 9, tea: 5}",
            json!([["rice", 1], ["oil", 9], ["salt", null], ["tea", 5]]),
        ),
        ("order", order.clone()),
        ("Order[0]", order.clone()),
        ("Order[\"order\"]", order.clone()),
        ("Order.first()", order),
        (
            "order.{double, price}",
            json!([["double", 8], ["price", 4]]),
        ),
        ("Color", json!([["RED", "RED"], ["GREEN", "GREEN"]])),
        ("crates[1]", json!([["b", 2], ["c", 3]])),
        ("halved(6)", json!([["n", 6], ["half", 3]])),
    ] {
        assert_eq!(
            evaluate(&mut runtime, &lists(object)),
            listing(&rows),
            "{object}"
        );
        assert_eq!(
            evaluate(
                &mut runtime,
                &format!(
                    "seen = []\nfor name, entry of {{...({object})}}: seen.push([name, entry])\nseen"
                )
            ),
            rows,
            "{object}"
        );
    }
    assert_eq!(
        runtime.run("Object.keys({7: \"x\"})").unwrap(),
        Value::List(vec![Value::String("7".into())])
    );
}

#[test]
fn a_list_is_new_each_time_and_holds_the_stored_objects() {
    let mut runtime = run(
        "class Person\nana = Person(age=30)\nteam = {lead: ana, spare: {n: 1}, sizes: [1], done: x -> x + 1}",
    );
    assert_eq!(
        evaluate(
            &mut runtime,
            "[Object.values(team)[0] === ana, Object.entries(team)[1][1] === team.spare, Object.values(team)[3](4)]"
        ),
        json!([true, true, 5])
    );
    checked(
        &mut runtime,
        "Object.values(team)[0].age = 31
Object.entries(team)[1][1].n = 2
Object.keys(team).push(\"extra\")
Object.values(team).pop()
Object.values(team)[2].push(2)
Object.entries(team)[2].push(3)",
    );
    assert_eq!(
        evaluate(
            &mut runtime,
            "[ana.age, team.spare.n, team.sizes, Object.keys(team)]"
        ),
        json!([31, 2, [1], ["lead", "spare", "sizes", "done"]])
    );
}

#[test]
fn a_call_without_an_object_is_undefined_and_its_rule_waits_for_one() {
    for call in CALLS {
        for argument in [
            "",
            "null",
            "undefined",
            "shop.stock",
            "shop.stock.none",
            "Order.first()",
        ] {
            let source = format!("class Order\nshop = {{}}\ntypeof {call}({argument})");
            assert_eq!(result(&source), json!("undefined"), "{source}");
        }
    }
    let mut runtime = run("shop = {}
names = Object.keys(shop.stock)
total = Object.values(shop.stock).sum()
rows = Object.entries(shop.stock)");
    for (change, expected) in [
        ("shop.open = true", json!([null, null, null])),
        ("shop.stock = {oil: 2}", json!([["oil"], 2, [["oil", 2]]])),
        (
            "shop.stock.rice = 1",
            json!([["oil", "rice"], 3, [["oil", 2], ["rice", 1]]]),
        ),
        ("shop.stock = null", json!([null, null, null])),
        (
            "shop = {stock: {tea: 4}}",
            json!([["tea"], 4, [["tea", 4]]]),
        ),
        ("shop = null", json!([null, null, null])),
        ("shop = {stock: {}}", json!([[], 0, []])),
    ] {
        checked(&mut runtime, change);
        assert_eq!(
            evaluate(&mut runtime, "[names, total, rows]"),
            expected,
            "{change}"
        );
    }
}

#[test]
fn every_other_value_raises_the_error_of_a_spread() {
    let values = "class Order
def twice(x) => x * 2
half = x -> x / 2
n = 5
word = \"ab\"
flag = true
sizes = [1, 2]
box = {n: 5, sizes: [1]}
day = Date(0)
shape = /a/
";
    for (argument, shown) in [
        ("n", "n"),
        ("word", "word"),
        ("flag", "flag"),
        ("sizes", "sizes"),
        ("day", "day"),
        ("shape", "shape"),
        ("half", "half"),
        ("twice", "twice"),
        ("Order", "Order"),
        ("box.n", "box.n"),
        ("box.sizes", "box.sizes"),
        ("sizes[0]", "sizes[0]"),
        ("twice(n)", "twice(n)"),
        ("Object.keys(box)", "Object.keys(box)"),
        ("5", "5"),
        ("\"ab\"", "\"ab\""),
        ("false", "false"),
        ("[1, 2]", "[1,2]"),
    ] {
        let message = format!("{shown} is not an object");
        let expected = error(ErrorKind::Type, &message, 11, 1);
        assert_eq!(
            failure(&format!("{values}copy = {{...({argument})}}")),
            expected,
            "{argument}"
        );
        for call in CALLS {
            let source = format!("{call}({argument})");
            assert_eq!(failure(&format!("{values}{source}")), expected, "{source}");
        }
    }
    for owner in ["def Object(x) => 5", "class Object"] {
        for call in CALLS {
            let source = format!("{owner}\n{call}(3)");
            assert_eq!(
                failure(&source),
                error(ErrorKind::Type, "3 is not an object", 2, 1),
                "{source}"
            );
        }
    }
    for (program, line) in [
        ("def listed(o) => Object.keys(o)\n\nlisted(3)", 3),
        ("n = 1\nif n > 0:\n    n = 2\n    Object.values(n)", 2),
        ("rows = [{a: 1}, 3]\nrows.map(o -> Object.entries(o))", 2),
    ] {
        let (kind, message, position) = failure(program);
        assert_eq!(kind, ErrorKind::Type, "{program}");
        assert!(message.ends_with(" is not an object"), "{message}");
        assert_eq!(position, Position::new(line, 1), "{program}");
    }
}

#[test]
fn a_refused_change_restores_the_object_and_its_lists() {
    let mut runtime = run(STOCK);
    let graph = graph_listing(&runtime);
    for value in ["5", "\"ab\"", "[1, 2]", "true"] {
        assert_eq!(
            failure_in(&mut runtime, &format!("stock.tea = 7\nstock = {value}")),
            error(ErrorKind::Type, "stock is not an object", 2, 1)
        );
        assert_eq!(graph_listing(&runtime), graph, "{value}");
        assert_eq!(
            evaluate(&mut runtime, "[names, held, rows]"),
            listing(&json!([["oil", 2], ["rice", 1]])),
            "{value}"
        );
    }
    checked(&mut runtime, "stock.salt = 9");
    assert_eq!(
        evaluate(&mut runtime, "[names, held, rows]"),
        listing(&json!([["oil", 2], ["rice", 1], ["salt", 9]]))
    );
}

#[test]
fn arguments_are_evaluated_once_from_left_to_right_before_the_first_is_checked() {
    for call in CALLS {
        let mut runtime = run(
            "seen = []\ndef mark(n, value):\n    seen.push(n)\n    return value\ndef stop(): throw \"no\"",
        );
        assert_eq!(
            evaluate(
                &mut runtime,
                &format!("[{call}(mark(1, {{}}), mark(2, 5), mark(3, null)), seen]")
            ),
            json!([[], [1, 2, 3]]),
            "{call}"
        );
        assert_eq!(
            evaluate(&mut runtime, &format!("[{call}(null, mark(4, 5)), seen]")),
            json!([null, [1, 2, 3, 4]]),
            "{call}"
        );
        for arguments in ["missing", "missing, 5", "5, missing"] {
            assert_eq!(
                failure_in(&mut runtime, &format!("{call}({arguments})")),
                error(ErrorKind::Reference, "missing is not defined", 1, 1),
                "{call}({arguments})"
            );
        }
        let thrown = runtime
            .run(&format!("{call}(5, stop())"))
            .expect_err("the second argument throws");
        assert_eq!(thrown.thrown_value(), Some(&Value::String("no".into())));
        assert_eq!(
            failure_in(&mut runtime, &format!("{call}(5, {{a: 1}})")),
            error(ErrorKind::Type, "5 is not an object", 1, 1),
            "{call}"
        );
    }
}

#[test]
fn a_call_spends_the_steps_of_a_math_call() {
    let spent = |statement: &str| {
        let mut runtime = run("stock = {oil: 2, rice: 1, salt: 9}");
        runtime.set_step_limit(NonZeroU64::new(1_000));
        runtime.run(statement).unwrap();
        runtime.step_usage().unwrap().spent()
    };
    for call in CALLS {
        assert_eq!(
            spent(&format!("{call}(stock)")),
            spent("Math.max(stock)"),
            "{call}"
        );
        assert_eq!(
            spent(&format!("listed = {call}(stock)")),
            spent("listed = Math.max(stock)"),
            "{call}"
        );
    }
}

#[test]
fn the_calls_answer_under_object_where_max_answers_under_math() {
    for (template, listed, largest) in [
        ("OWNER.NAME(GIVEN)", json!(["b"]), json!(2)),
        (
            "def OWNER(x) => x + 1\n[OWNER.NAME(GIVEN), OWNER(4)]",
            json!([["b"], 5]),
            json!([2, 5]),
        ),
        ("class OWNER\nOWNER.NAME(GIVEN)", json!(["b"]), json!(2)),
        (
            "class OWNER:\n    def NAME(x) => \"own\"\nit = OWNER()\n[OWNER.NAME(GIVEN), it.NAME(1)]",
            json!([["b"], "own"]),
            json!([2, "own"]),
        ),
        (
            "OWNER = {NAME: x -> \"own\"}\nOWNER.NAME(GIVEN)",
            json!("own"),
            json!("own"),
        ),
        (
            "def read(OWNER) => OWNER.NAME(1)\n[read({NAME: x -> \"own\"}), OWNER.NAME(GIVEN)]",
            json!(["own", ["b"]]),
            json!(["own", 2]),
        ),
        (
            "[{NAME: x -> \"own\"}].map(OWNER -> OWNER.NAME(1))",
            json!(["own"]),
            json!(["own"]),
        ),
        (
            "def read(OWNER) => OWNER.NAME\nread({NAME: 7})",
            json!(7),
            json!(7),
        ),
        (
            "own = {NAME: x -> \"own\"}\ntry: throw own catch OWNER: OWNER.NAME(1)",
            json!("own"),
            json!("own"),
        ),
        (
            "class Own:\n    def NAME(x) => \"own\"\nit = Own()\nsaid = []\nfor OWNER of [it]: said.push(OWNER.NAME(1))\nsaid",
            json!(["own"]),
            json!(["own"]),
        ),
        ("OWNER = null\nOWNER.NAME(GIVEN)", json!(null), json!(null)),
        (
            "[OWNER.NAME, typeof OWNER.NAME, OWNER[\"NAME\"](GIVEN)]",
            json!([null, "undefined", null]),
            json!([null, "undefined", null]),
        ),
        ("same = OWNER.NAME\nsame(GIVEN)", json!(null), json!(null)),
    ] {
        let program = |owner: &str, name: &str, given: &str| {
            template
                .replace("OWNER", owner)
                .replace("NAME", name)
                .replace("GIVEN", given)
        };
        let source = program("Object", "keys", "{b: 1}");
        assert_eq!(result(&source), listed, "{source}");
        let source = program("Math", "max", "1, 2");
        assert_eq!(result(&source), largest, "{source}");
    }
    for value in ["5", "\"text\""] {
        for call in CALLS {
            let source = format!("Object = {value}\n{call}(1)");
            assert_eq!(
                Runtime::new().run(&source),
                Runtime::new().run(&source.replace("Object", "Shelf")),
                "{source}"
            );
        }
    }
}

#[test]
fn a_rule_keeps_the_calls_until_it_runs_again_under_a_new_variable() {
    let mut runtime = run(STOCK);
    checked(&mut runtime, "Object = {keys: x -> [\"own\"]}");
    assert_eq!(evaluate(&mut runtime, "names"), json!(["oil", "rice"]));
    checked(&mut runtime, "stock.salt = 9");
    assert_eq!(evaluate(&mut runtime, "names"), json!(["own"]));
}

#[test]
fn every_other_name_on_object_keeps_its_result_or_error() {
    for name in ["key", "value", "entry", "KEYS"] {
        let call = format!("Object.{name}(missing)");
        assert_eq!(
            failure(&call),
            error(ErrorKind::Reference, "Object is not defined", 1, 1),
            "{call}"
        );
        let call = format!("Object.{name}({{a: 1}})");
        assert_eq!(
            failure(&format!("class Object\n{call}")),
            error(
                ErrorKind::Type,
                &format!("Object.{name} is not a function"),
                2,
                1
            ),
            "{call}"
        );
        assert_eq!(
            failure(&format!("def Object(x) => x\n{call}")),
            error(
                ErrorKind::Type,
                &format!("function.{name} is not a function"),
                2,
                1
            ),
            "{call}"
        );
    }
    for call in CALLS {
        let (_, name) = call.split_once('.').unwrap();
        for owner in ["Math", "Number", "String", "Date"] {
            assert_eq!(
                failure(&format!("{owner}.{name}({{a: 1}})")),
                error(
                    ErrorKind::Type,
                    &format!("{owner}.{name} is not a function"),
                    1,
                    1
                )
            );
        }
        assert_eq!(
            failure(&format!("Shelf.{name}({{a: 1}})")),
            error(ErrorKind::Reference, "Shelf is not defined", 1, 1)
        );
    }
    assert_eq!(
        result(
            "stock = {rice: 1, keys: 7}\n[stock.keys, stock.values, stock.entries(), typeof Object.values, Object()]"
        ),
        json!([7, null, null, "undefined", {}])
    );
}

#[test]
fn a_rule_reads_the_slots_that_can_change_its_list() {
    let mut runtime = run("none = {}
stock = {oil: 2, rice: none.any, salt: null}
names = Object.keys(stock)
held = Object.values(stock)
rows = Object.entries(stock)
copy = {...stock}
still = Object.keys(stock.value)
once := Object.keys(stock)");
    let every = ["stock", "stock.oil", "stock.rice", "stock.salt"];
    let stock = object_id(&mut runtime, "stock");
    for (rule, expected) in [
        ("names", &["stock", "stock.rice"][..]),
        ("held", &every),
        ("rows", &every),
        ("copy", &every),
        ("still", &["stock.rice"]),
    ] {
        let rule = NodeKey::variable(rule);
        assert_eq!(reads(&mut runtime, &rule, "stock"), expected, "{rule}");
        let observed: Vec<ShapeKey> = runtime.graph.shape_dependencies(&rule).cloned().collect();
        assert_eq!(observed, [ShapeKey::Entries(stock.clone())], "{rule}");
    }
    let once = NodeKey::variable("once");
    assert!(reads(&mut runtime, &once, "stock").is_empty());
    assert_eq!(entry_observers(&runtime).len(), 5);

    let names = NodeKey::variable("names");
    for (change, expected) in [
        ("stock.rice = 5", &["stock"][..]),
        ("[stock.oil = none.any]", &["stock", "stock.oil"]),
        (
            "[stock.tea = none.any]",
            &["stock", "stock.oil", "stock.tea"],
        ),
        ("delete stock.oil", &["stock", "stock.tea"]),
        ("stock = {}", &["stock"]),
    ] {
        checked(&mut runtime, change);
        assert_eq!(reads(&mut runtime, &names, "stock"), expected, "{change}");
    }
}

#[test]
fn a_rule_runs_again_only_for_a_change_of_its_list() {
    let every = ["names", "held", "rows", "copy", "part"];
    let mut watch = Watch::new(
        &every,
        "none = {}
other = {oil: 0}
stock = {oil: 2, rice: 1}
names = Object.keys(names_of(stock))
held = Object.values(held_of(stock))
rows = Object.entries(rows_of(stock))
copy = {...copy_of(stock)}
part = {...part_of(stock), oil: 7}",
    );
    for (change, expected) in [
        ("stock.oil = 4", &["held", "rows", "copy"][..]),
        ("stock.rice = null", &["held", "rows", "copy", "part"]),
        ("stock.salt = 9", &every),
        ("delete stock.salt", &every),
        ("[stock.oil = none.any]", &["names", "held", "rows", "copy"]),
        ("stock.oil = 5", &["names", "held", "rows", "copy"]),
        ("[stock.tea = none.any]", &every),
        ("stock.tea = 3", &every),
        ("other.oil = 1\nother.rice = 1\ndelete other.oil", &[]),
        ("stock = {rice: 6, oil: 1}", &every),
        ("stock.rice = 2", &["held", "rows", "copy", "part"]),
    ] {
        assert_eq!(watch.after(change), expected, "{change}");
    }
    assert_eq!(
        evaluate(&mut watch.runtime, "[names, held, rows]"),
        listing(&json!([["rice", 2], ["oil", 1]]))
    );

    let mut watch = Watch::new(
        &["names"],
        "none = {}\nflag = 1\nstock = {oil: 2, rice: 1}\nnames = Object.keys(names_of(stock))",
    );
    assert_eq!(
        watch.after("emptied = []\nif flag > 0: emptied.push([stock.oil = none.any].length)"),
        ["names"]
    );
    assert!(watch.after("flag = 2").is_empty());
    assert_eq!(
        evaluate(&mut watch.runtime, "[emptied, names]"),
        json!([[1, 1], ["rice"]])
    );
}

#[test]
fn a_list_of_names_makes_no_other_rule_run_again() {
    for lines in [
        "",
        "Object.keys(stock)",
        "once := Object.keys(stock)",
        "names = Object.keys(stock)",
        "$Shelf.names = Object.keys($Shelf.stock)\nShelf(stock=stock)",
        "if stock.rice > 0:\n    names = Object.keys(stock)",
        "for n of \"ab\":\n    names = Object.keys(stock)",
        "def listed(o) => Object.keys(o)\nlisted(stock)",
        "try:\n    names = Object.keys(stock)\n    throw \"no\"\ncatch: 0",
        "try:\n    part = Object.keys(stock)\n    throw \"no\"\ncatch: 0",
        "seen = suppose:\n    part = Object.keys(stock)\n    part",
    ] {
        let mut watch = Watch::new(
            &["part"],
            &format!(
                "class Shelf\nnone = {{}}\nstock = {{oil: 2, rice: 1}}\npart = Object.keys(stock)\npart = {{...part_of(stock), oil: 7}}\n{lines}"
            ),
        );
        assert!(watch.after("[stock.oil = none.any]").is_empty(), "{lines}");
        assert_eq!(watch.after("stock.rice = 3"), ["part"], "{lines}");
        assert_eq!(
            evaluate(&mut watch.runtime, "part"),
            json!({"oil": 7, "rice": 3}),
            "{lines}"
        );
    }
    for opening in ["", "if stock.rice > 0: "] {
        let mut watch = Watch::new(
            &["part"],
            &format!(
                "none = {{}}\nstock = {{oil: 2, rice: 1}}\n{opening}{{\n    once := Object.keys(stock)\n    part = {{...part_of(stock), oil: 7}}\n}}"
            ),
        );
        assert!(
            watch.after("[stock.oil = none.any]").is_empty(),
            "{opening}"
        );
        assert_eq!(watch.after("stock.rice = 3"), ["part"], "{opening}");
    }
}

#[test]
fn a_rule_follows_the_object_and_the_form_that_its_last_run_read() {
    let copied = "{...part_of(stock), oil: 7}";
    for (first, then, ignored, followed) in [
        (
            "Object.values(part_of(stock))",
            copied,
            "[stock.oil = none.any]",
            "stock.rice = 3",
        ),
        (
            "Object.entries(part_of(stock))",
            copied,
            "[stock.oil = none.any]",
            "stock.salt = 1",
        ),
        (
            "Object.values(part_of(stock))",
            "Object.keys(part_of(stock))",
            "stock.oil = 3",
            "[stock.oil = none.any]",
        ),
        (
            "Object.keys(part_of(stock))",
            "Object.values(part_of(stock))",
            "other.tea = 3",
            "stock.oil = 3",
        ),
        (
            "Object.keys(part_of(stock))",
            "Object.keys(part_of(other))",
            "[stock.oil = none.any]\nstock.salt = 1\ndelete stock.rice",
            "[other.tea = none.any]",
        ),
    ] {
        let mut watch = Watch::new(
            &["part"],
            &format!(
                "none = {{}}\nflag = 1\nother = {{tea: 4}}\nstock = {{oil: 2, rice: 1}}\npart = flag > 1 ? {then} : {first}"
            ),
        );
        for (change, expected) in [
            ("flag = 2", &["part"][..]),
            (ignored, &[]),
            (followed, &["part"]),
        ] {
            assert_eq!(watch.after(change), expected, "{first}, {then}: {change}");
        }
    }
}

#[test]
fn a_rule_follows_the_names_of_every_object_that_it_lists() {
    for rule in [
        "[Object.keys(part_of(stock)), Object.keys(shelf)]",
        "[part_of(stock), shelf].map(o -> Object.keys(o))",
        "[shelf, stock, shelf, part_of(stock)].map(o -> Object.keys(o)).slice(1, 3)",
    ] {
        let mut watch = Watch::new(
            &["part"],
            &format!(
                "none = {{}}\nstock = {{oil: 2, rice: 1}}\nshelf = {{jam: 4, tea: 3}}\npart = {rule}"
            ),
        );
        for (change, names) in [
            ("[shelf.jam = none.any]", json!([["oil", "rice"], ["tea"]])),
            ("[stock.oil = none.any]", json!([["rice"], ["tea"]])),
            ("shelf.jam = 5", json!([["rice"], ["jam", "tea"]])),
            ("stock.oil = 6", json!([["oil", "rice"], ["jam", "tea"]])),
            ("[stock.rice = none.any]", json!([["oil"], ["jam", "tea"]])),
        ] {
            assert_eq!(watch.after(change), ["part"], "{rule}: {change}");
            assert_eq!(
                evaluate(&mut watch.runtime, "part"),
                names,
                "{rule}: {change}"
            );
        }
    }
}

#[test]
fn a_rule_that_lists_names_again_after_a_change_of_mind_still_follows_them() {
    for (lines, part) in [
        ("part = {...stock}\npart = Object.keys(stock)", "part"),
        (
            "part = Object.keys(stock)\nseen = suppose:\n    part = {...stock}\n    part",
            "part",
        ),
        (
            "part = Object.keys(stock)\ntry:\n    part = 5\n    throw \"no\"\ncatch: 0",
            "part",
        ),
        ("if stock.rice > 0:\n    part = Object.keys(stock)", "part"),
        ("{\n    part = Object.keys(stock)\n}", "part"),
        ("board = {}\nboard.part = Object.keys(stock)", "board.part"),
        (
            "class Shelf\n$Shelf.part = Object.keys($Shelf.stock)\nshelf = Shelf(stock=stock)",
            "shelf.part",
        ),
        (
            "def listed(o) => Object.keys(o)\npart = listed(stock)",
            "part",
        ),
        ("part = [stock].map(o -> Object.keys(o))[0]", "part"),
        (
            "part = (stock.rice > 0 ? [stock] : []).map(o -> Object.keys(o))[0]",
            "part",
        ),
    ] {
        let mut runtime = run(&format!(
            "none = {{}}\nstock = {{oil: 2, rice: 1}}\n{lines}"
        ));
        for (change, names) in [
            ("[stock.oil = none.any]", json!(["rice"])),
            ("stock.oil = 4", json!(["oil", "rice"])),
            ("[stock.oil = none.any]", json!(["rice"])),
        ] {
            checked(&mut runtime, change);
            assert_eq!(evaluate(&mut runtime, part), names, "{lines}\n{change}");
        }
    }
}

#[test]
fn a_slot_without_a_value_is_left_out_until_it_has_one() {
    let mut runtime = run(&STOCK.replace("rice: 1", "rice: none.any, salt: 9"));
    for (change, rows) in [
        ("", json!([["oil", 2], ["salt", 9]])),
        (
            "stock.rice = 5",
            json!([["oil", 2], ["rice", 5], ["salt", 9]]),
        ),
        ("[stock.oil = none.any]", json!([["rice", 5], ["salt", 9]])),
        ("[stock.tea = none.any]", json!([["rice", 5], ["salt", 9]])),
        (
            "stock.tea = 1",
            json!([["rice", 5], ["salt", 9], ["tea", 1]]),
        ),
        (
            "stock.oil = 3",
            json!([["oil", 3], ["rice", 5], ["salt", 9], ["tea", 1]]),
        ),
        (
            "[stock.salt = none.any]",
            json!([["oil", 3], ["rice", 5], ["tea", 1]]),
        ),
        (
            "delete stock.salt",
            json!([["oil", 3], ["rice", 5], ["tea", 1]]),
        ),
        (
            "stock.salt = null",
            json!([["oil", 3], ["rice", 5], ["tea", 1], ["salt", null]]),
        ),
        (
            "[stock.salt = none.any]",
            json!([["oil", 3], ["rice", 5], ["tea", 1]]),
        ),
        ("stock = {rice: none.any}", json!([])),
        ("stock.rice = 1", json!([["rice", 1]])),
        ("gate = [stock.rice = none.any]", json!([])),
        ("none.any = 6", json!([["rice", 6]])),
    ] {
        checked(&mut runtime, change);
        assert_eq!(
            evaluate(&mut runtime, "[names, held, rows]"),
            listing(&rows),
            "{change}"
        );
        assert_eq!(
            evaluate(&mut runtime, &lists("{...stock}")),
            listing(&rows),
            "{change}"
        );
    }
}

#[test]
fn undone_changes_leave_every_list_as_it_was() {
    let model = STOCK.replace("rice: 1", "rice: none.any");
    let before = json!([["oil", 2]]);
    for (change, inside) in [
        ("[stock.oil = none.any]", json!([])),
        ("stock.rice = 5", json!([["oil", 2], ["rice", 5]])),
        (
            "[stock.oil = none.any]\nstock.rice = 5",
            json!([["rice", 5]]),
        ),
        ("[stock.tea = none.any]", json!([["oil", 2]])),
        ("stock.oil = 7\nstock.oil = null", json!([["oil", null]])),
        (
            "delete stock.oil\nstock.salt = 1\nstock.oil = 3",
            json!([["salt", 1], ["oil", 3]]),
        ),
        ("stock = {tea: 1}", json!([["tea", 1]])),
        ("stock = null\nstock = {tea: 1}", json!([["tea", 1]])),
        (
            "names = 1\nheld = {...stock}\nrows = 2\nstock.oil = 8\nnames = Object.keys(stock)\nheld = Object.values(stock)\nrows = Object.entries(stock)",
            json!([["oil", 8]]),
        ),
    ] {
        let change = indented(change);
        for undone in [
            format!("seen = suppose:\n{change}    [names, held, rows]\nseen"),
            format!("seen = []\ntry:\n{change}    throw \"no\"\ncatch: 0"),
            format!("{{\n{change}    throw \"no\"\n}}"),
        ] {
            let mut runtime = run(&model);
            let graph = graph_listing(&runtime);
            match runtime.run(&undone) {
                Ok(_) if undone.contains("suppose") => assert_eq!(
                    evaluate(&mut runtime, "seen\nseen"),
                    listing(&inside),
                    "{undone}"
                ),
                Ok(_) => {}
                Err(error) => assert_eq!(
                    error.thrown_value(),
                    Some(&Value::String("no".into())),
                    "{undone}"
                ),
            }
            let after: Vec<String> = graph_listing(&runtime)
                .into_iter()
                .filter(|line| !line.starts_with("seen "))
                .collect();
            assert_eq!(after, graph, "{undone}");
            assert_eq!(
                evaluate(&mut runtime, "[names, held, rows]"),
                listing(&before),
                "{undone}"
            );
            for (next, rows) in [
                ("stock.rice = 1", json!([["oil", 2], ["rice", 1]])),
                ("[stock.oil = none.any]", json!([["rice", 1]])),
                ("stock.oil = 4", json!([["oil", 4], ["rice", 1]])),
            ] {
                checked(&mut runtime, next);
                assert_eq!(
                    evaluate(&mut runtime, "[names, held, rows]"),
                    listing(&rows),
                    "{undone}\n{next}"
                );
            }
        }
    }
}

#[test]
fn solve_tries_its_candidates_on_the_lists_and_keeps_the_chosen_one() {
    let mut runtime =
        run("plan = {oil: 1}\nnames = Object.keys(plan)\ntotal = Object.values(plan).sum()");
    checked(
        &mut runtime,
        "solve plan in [{oil: 5}, {tea: 1, rice: 2}, {salt: 1, jam: 9}]: names.length == 2 && total > 5",
    );
    assert_eq!(
        evaluate(&mut runtime, "[names, total]"),
        json!([["salt", "jam"], 10])
    );
    let graph = graph_listing(&runtime);
    assert_eq!(
        failure_in(
            &mut runtime,
            "solve plan in [{oil: 5}, {}]: names.length == 2"
        ),
        error(ErrorKind::Type, "solve found no value for plan", 1, 1)
    );
    assert_eq!(graph_listing(&runtime), graph);
    checked(&mut runtime, "solve plan.salt in [1, 2, 3]: total == 12");
    checked(&mut runtime, "delete plan.jam");
    assert_eq!(
        evaluate(&mut runtime, "[names, total]"),
        json!([["salt"], 3])
    );
}

#[test]
fn a_rule_leaves_out_the_property_that_it_declares() {
    for (program, expected) in [
        (
            "cart = {pen: 2, ink: 5}\ncart.size = Object.keys(cart).length\ncart.cap = 3\n[cart.size, Object.keys(cart)]",
            json!([3, ["pen", "ink", "size", "cap"]]),
        ),
        (
            "cart = {pen: 2, ink: 5}\ncart.total = Object.values(cart).sum()\ncart.cap = 3\ncart.pen = 4\n[cart.total, Object.values(cart)]",
            json!([12, [4, 5, 12, 3]]),
        ),
        (
            "cart = {pen: 2}\ncart.rows = Object.entries(cart)\ncart.ink = 5\ndelete cart.pen\ncart.rows",
            json!([["ink", 5]]),
        ),
        (
            "def size(o) => Object.keys(o).length\ncart = {pen: 2}\ncart.size = size(cart)\ncart.ink = 5\ncart.size",
            json!(2),
        ),
        (
            "class Cart:\n    def rows() => Object.entries(this)\ncart = Cart(pen=2)\ncart.shown = cart.rows()\ncart.ink = 5\ncart.shown",
            json!([["id", "cart"], ["pen", 2], ["ink", 5]]),
        ),
        (
            "cart = {pen: 2}\nif cart.pen > 0:\n    cart.size = Object.values(cart).length\ncart.ink = 5\ncart.size",
            json!(2),
        ),
        (
            "cart = {pen: 2}\n{\n    cart.size = Object.keys(cart).length\n}\ncart.ink = 5\ncart.size",
            json!(2),
        ),
        (
            "cart = {pen: 2}\n{\n    cart.size = Object.keys(cart).length\n}\ncart.ink = 5\ncart.size = 9\ncart.size",
            json!(9),
        ),
        (
            "cart = {pen: 2}\nif cart.pen > 0:\n    cart.size = Object.values(cart).length\ncart.ink = 5\ncart.size = 9\ncart.size",
            json!(9),
        ),
        (
            "cart = {pen: 2, box: {size: 1}}\ncart.size = Object.keys(cart.box).length\ncart.size",
            json!(1),
        ),
        (
            "cart = {pen: 2}\nsize = Object.keys(cart).length\ncart.size = 7\nsize",
            json!(2),
        ),
    ] {
        assert_eq!(result(program), expected, "{program}");
    }
    for rule in ["cart.pen + 1", "Object.keys(cart).length"] {
        let program = format!(
            "none = {{}}\ncart = {{pen: 2}}\ncart.size = {rule}\n[cart.size = none.any]\nseen := typeof cart.size\ncart.pen = 3\ncart.ink = 1\n[seen, typeof cart.size]"
        );
        assert_eq!(result(&program), json!(["undefined", "number"]), "{rule}");
    }
    let mut runtime = run("cart = {pen: 2, ink: 5}\ncart.rows = Object.entries(cart)");
    let cart = object_id(&mut runtime, "cart");
    let rule = NodeKey::property(&cart, "rows");
    assert_eq!(
        reads(&mut runtime, &rule, "cart"),
        ["cart", "cart.ink", "cart.pen"]
    );
}

#[test]
fn rules_on_one_object_settle_with_names_and_are_circular_with_values() {
    assert_eq!(
        result(
            "o = {a: 1}\no.n = Object.keys(o).length\no.m = Object.keys(o).length\no.b = 2\n[o.n, o.m]"
        ),
        json!([3, 3])
    );
    assert_eq!(
        result(
            "o = {a: 1}\no.n = Object.keys(o).length\no.total = Object.values(o).sum()\no.b = 5\n[o.n, o.total]"
        ),
        json!([3, 9])
    );
    assert_eq!(
        result(
            "class Table\n$Table.names = Object.keys($Table)\n$Table.size = $Table.names.length\nt = Table(legs=4)\nt.top = \"oak\"\n[t.names, t.size]"
        ),
        json!([["id", "legs", "size", "top"], 4])
    );
    for call in ["Object.values", "Object.entries"] {
        let mut runtime = run(&format!("o = {{a: 1}}\no.n = {call}(o).length"));
        let graph = graph_listing(&runtime);
        assert_eq!(
            failure_in(&mut runtime, &format!("o.m = {call}(o).length")),
            error(ErrorKind::Type, "Circular Dependency", 1, 1),
            "{call}"
        );
        assert_eq!(graph_listing(&runtime), graph, "{call}");
        checked(&mut runtime, "o.b = 2");
        assert_eq!(
            evaluate(&mut runtime, "[o.n, Object.keys(o)]"),
            json!([2, ["a", "n", "b"]]),
            "{call}"
        );
    }
}

#[test]
fn class_level_rules_list_each_instance_and_its_own_object() {
    let mut runtime = run("class Order
$Order.names = Object.keys($Order.lines)
$Order.total = Object.values($Order.lines).sum()
$Order.fields = Object.keys($Order).length
first = Order(lines={pen: 2, ink: 3})
second = Order(lines={cap: 1})
third = Order()");
    let shown = "Order.map(o -> [o.names, o.total, o.fields])";
    for (change, expected) in [
        (
            "",
            json!([[["pen", "ink"], 5, 4], [["cap"], 1, 4], [null, null, 3]]),
        ),
        (
            "second.lines.bag = 9\ndelete first.lines.ink",
            json!([[["pen"], 2, 4], [["cap", "bag"], 10, 4], [null, null, 3]]),
        ),
        (
            "third.lines = {}\nsecond.lines = first.lines\nfirst.lines.nib = 1\nthird.paid = true",
            json!([[["pen", "nib"], 3, 4], [["pen", "nib"], 3, 4], [[], 0, 5]]),
        ),
    ] {
        checked(&mut runtime, change);
        assert_eq!(evaluate(&mut runtime, shown), expected, "{change}");
    }

    let mut runtime = run("def summed(order):
    order.sums.push(1)
    return order.lines
def listed(order):
    order.lists.push(1)
    return order.lines
class Order
$Order.total = Object.values(summed($Order)).sum()
$Order.names = Object.keys(listed($Order))
(0..<200).map(i -> Order(n=i, lines={pen: i}, sums=[], lists=[]))");
    let runs = "[Order.map(o -> o.sums.length).sum(), Order.map(o -> o.lists.length).sum()]";
    assert_eq!(evaluate(&mut runtime, runs), json!([200, 200]));
    checked(&mut runtime, "Order[7].lines.ink = 5");
    assert_eq!(evaluate(&mut runtime, runs), json!([201, 201]));
    checked(&mut runtime, "Order[8].lines.pen = 5");
    assert_eq!(evaluate(&mut runtime, runs), json!([202, 201]));
    assert_eq!(
        evaluate(
            &mut runtime,
            "[Order[7].total, Order[7].names, Order[8].total, Order[9].total]"
        ),
        json!([12, ["pen", "ink"], 5, 9])
    );
}

#[test]
fn a_class_named_object_keeps_its_queries_and_its_rules_may_list() {
    let mut runtime = run("class Object
$Object.fields = Object.keys($Object)
$Object.cells = Object.values($Object.shape).sum()
a = Object(shape={top: 1, left: 2})
b = Object()
a.shape.right = 4
b.shape = {top: 9}");
    assert_eq!(
        evaluate(&mut runtime, "[a.fields, a.cells, b.fields, b.cells]"),
        json!([["id", "shape", "cells"], 7, ["id", "cells", "shape"], 9])
    );
    assert_eq!(
        evaluate(
            &mut runtime,
            "[Object.length, Object.map(o -> o.cells), Object.filter(o -> o.cells > 8).length, Object.first() === a, Object.keys({q: 1}), Object.values(b.shape)]"
        ),
        json!([2, [7, 9], 1, true, ["q"], [9]])
    );
}

#[test]
fn rules_follow_the_lists_that_functions_callbacks_conditions_and_blocks_read() {
    for (program, before, change, after) in [
        (
            "def lead(o) => Object.keys(o)[0]\nstock = {oil: 2}\nshown = lead(stock)",
            json!("oil"),
            "stock = {rice: 1}",
            json!("rice"),
        ),
        (
            "class Shop:\n    def names() => Object.keys(this.stock)\nshop = Shop(stock={oil: 2})\nshown = shop.names()",
            json!(["oil"]),
            "shop.stock.rice = 1",
            json!(["oil", "rice"]),
        ),
        (
            "rows = [{a: 1}, {b: 2, c: 3}]\nshown = rows.map(row -> Object.values(row).sum())",
            json!([1, 5]),
            "rows[0].z = 5",
            json!([6, 5]),
        ),
        (
            "stock = {oil: 2}\nshown = false\nif Object.values(stock).sum() > 2: shown = true",
            json!(false),
            "stock.rice = 1",
            json!(true),
        ),
        (
            "stock = {oil: 2}\nshown = 0\nif stock.oil > 0: shown = Object.keys(stock).length",
            json!(1),
            "stock.rice = 1",
            json!(2),
        ),
        (
            "stock = {oil: 2}\n{\n    shown = Object.entries(stock)\n}",
            json!([["oil", 2]]),
            "stock.oil = 3",
            json!([["oil", 3]]),
        ),
        (
            "stock = {oil: 2}\nshown = {names: Object.keys(stock), sum: Object.values(stock).sum()}",
            json!({"names": ["oil"], "sum": 2}),
            "stock.rice = 1",
            json!({"names": ["oil", "rice"], "sum": 3}),
        ),
        (
            "a = {n: 1}\nb = {n: 2}\nteam = {a: a, b: b}\nshown = Object.values(team).map(m -> m.n).sum()",
            json!(3),
            "a.n = 10\nteam.c = {n: 5}",
            json!(17),
        ),
    ] {
        let mut runtime = run(program);
        assert_eq!(evaluate(&mut runtime, "shown"), before, "{program}");
        checked(&mut runtime, change);
        assert_eq!(
            evaluate(&mut runtime, "shown"),
            after,
            "{program}\n{change}"
        );
    }
}

#[test]
fn the_lists_work_with_the_operations_of_every_list_and_stay_live() {
    for (value, before, after) in [
        (
            "Object.keys(votes).filter(n -> votes[n] > 3)",
            json!(["bo"]),
            json!(["bo", "dan"]),
        ),
        (
            "Object.values(votes).sort()",
            json!([1, 3, 5]),
            json!([3, 4, 5]),
        ),
        (
            "Object.values(votes).reduce((sum, n) -> sum + n)",
            json!(9),
            json!(12),
        ),
        (
            "Object.keys(votes).maxBy(n -> -votes[n])",
            json!("cy"),
            json!("ana"),
        ),
        (
            "Object.keys(votes).includes(\"dan\")",
            json!(false),
            json!(true),
        ),
        ("\"cy\" in Object.keys(votes)", json!(true), json!(false)),
        (
            "Object.entries(votes).map(([name, count]) -> name + count)",
            json!(["ana3", "bo5", "cy1"]),
            json!(["ana3", "bo5", "dan4"]),
        ),
        (
            "[name for name in Object.keys(votes) if votes[name] > 3]",
            json!(["bo"]),
            json!(["bo", "dan"]),
        ),
        (
            "every n in Object.values(votes): n > 1",
            json!(false),
            json!(true),
        ),
        (
            "`${Object.keys(votes).join(\"+\")}`",
            json!("ana+bo+cy"),
            json!("ana+bo+dan"),
        ),
        (
            "Object.entries(votes)[-1]",
            json!(["cy", 1]),
            json!(["dan", 4]),
        ),
        (
            "Object.entries(votes) == [[\"ana\", 3], [\"bo\", 5], [\"cy\", 1]]",
            json!(true),
            json!(false),
        ),
        (
            "Object.keys({...votes, eve: 2})",
            json!(["ana", "bo", "cy", "eve"]),
            json!(["ana", "bo", "dan", "eve"]),
        ),
    ] {
        let mut runtime = run(&format!(
            "votes = {{ana: 3, bo: 5, cy: 1}}\nshown = {value}"
        ));
        assert_eq!(evaluate(&mut runtime, "shown"), before, "{value}");
        checked(&mut runtime, "votes.dan = 4\ndelete votes.cy");
        assert_eq!(evaluate(&mut runtime, "shown"), after, "{value}");
    }
    assert_eq!(
        result("votes = {ana: 3, bo: 5}\nfirst, second = Object.keys(votes)\n[second, first]"),
        json!(["bo", "ana"])
    );
}

#[test]
fn a_loop_reads_the_object_itself_or_the_instances_in_a_list() {
    assert_eq!(
        result(
            "class Person\nana = Person(age=30)\nteam = {lead: ana, spare: {age: 1}, size: 2}\nseen = []\nfor name of Object.keys(team): seen.push(name)\nfor member of Object.values(team): seen.push(member.age)\nfor name, member of team: seen.push(name)\nseen"
        ),
        json!([30, "lead", "spare", "size"])
    );
}

#[test]
fn lists_follow_a_new_object_and_an_instance_that_is_declared_again() {
    let mut runtime = run("class Person
ana = Person(age=30)
team = {lead: ana}
names = Object.keys(ana)
rows = Object.entries(team.lead)");
    for (change, expected) in [
        (
            "ana.size = 3",
            json!([
                ["id", "age", "size"],
                [["id", "ana"], ["age", 30], ["size", 3]]
            ]),
        ),
        (
            "ana = Person(size=4, age=31)",
            json!([
                ["id", "size", "age"],
                [["id", "ana"], ["size", 4], ["age", 31]]
            ]),
        ),
        (
            "delete ana.size\nana.age = 32",
            json!([["id", "age"], [["id", "ana"], ["age", 32]]]),
        ),
        ("team.lead = {n: 1}", json!([["id", "age"], [["n", 1]]])),
        (
            "team.lead = null\nana.tall = true",
            json!([["id", "age", "tall"], null]),
        ),
    ] {
        checked(&mut runtime, change);
        assert_eq!(
            evaluate(&mut runtime, "[names, rows]"),
            expected,
            "{change}"
        );
    }
    assert_eq!(
        result("class Person\nana = Person()\nnames = Object.keys(ana)\ndelete ana\n[names]"),
        json!([null])
    );
}

#[test]
fn why_and_affects_name_what_a_list_reads() {
    let mut runtime = run("stock = {oil: 2}\nstock.rice = 1");
    checked(
        &mut runtime,
        "names = Object.keys(stock)\ntotal = Object.values(stock).sum()\ncopy = {...stock}",
    );
    let stock = object_id(&mut runtime, "stock");
    let slot = |name: &str| NodeKey::property(&stock, name).to_string();
    assert_eq!(
        evaluate(&mut runtime, "(why names)[0]"),
        json!({
            "node": "names",
            "holds": ["oil", "rice"],
            "state": "derived",
            "rule": "names = Object.keys(stock)",
            "from": ["stock"]
        })
    );
    assert_eq!(
        evaluate(&mut runtime, "(why total)[0].from"),
        json!(["stock", slot("oil"), slot("rice")])
    );
    assert_eq!(
        evaluate(&mut runtime, "(why total)[0].from"),
        evaluate(&mut runtime, "(why copy)[0].from")
    );
    assert_eq!(
        evaluate(&mut runtime, "(affects stock.rice).map(step -> step.node)"),
        json!(["total", "copy"])
    );
    assert_eq!(
        evaluate(&mut runtime, "(affects stock).map(step -> step.node)"),
        json!(["names", "total", "copy"])
    );
}

#[test]
fn an_error_trace_names_the_change_that_a_list_followed() {
    let mut runtime = Runtime::new();
    runtime.set_error_traces(true);
    checked(
        &mut runtime,
        "none = {}
stock = {oil: 2, rice: 1}
names = Object.keys(stock)
if names.length != 2: throw \"changed\"",
    );
    let stock = object_id(&mut runtime, "stock");
    let slot = |name: &str| NodeKey::property(&stock, name).to_string();
    for (change, names, made) in [
        (
            "[stock.oil = none.any]",
            "[\"rice\"]",
            format!("{} = null", slot("oil")),
        ),
        (
            "delete stock.oil",
            "[\"rice\"]",
            format!("{} = null", slot("oil")),
        ),
        (
            "stock.tea = 4",
            "[\"oil\",\"rice\",\"tea\"]",
            format!("{} = 4.0", slot("tea")),
        ),
        (
            "stock = {tea: 1}",
            "[\"tea\"]",
            "stock = {\"tea\":1.0}".to_string(),
        ),
    ] {
        let refused = runtime.run(change).unwrap_err();
        let steps: Vec<String> = refused.trace().iter().map(ToString::to_string).collect();
        assert_eq!(
            steps,
            [
                "in if(names.length!=2)".to_string(),
                format!("after names = {names} (names = Object.keys(stock))"),
                format!("after {made}"),
            ],
            "{change}"
        );
        assert_eq!(evaluate(&mut runtime, "names"), json!(["oil", "rice"]));
    }
}

#[test]
fn one_change_of_a_large_object_reads_it_once_for_each_rule() {
    let entries = 20_000;
    let added: String = (0..entries)
        .map(|index| format!("big.k{index} = {index}\n"))
        .collect();
    let every = ["names", "total", "rows"];
    let mut watch = Watch::new(
        &every,
        &format!(
            "big = Object()
{added}names = Object.keys(names_of(big))
total = Object.values(total_of(big)).sum()
rows = Object.entries(rows_of(big))"
        ),
    );
    assert_eq!(watch.after("big.k0 = -1"), ["total", "rows"]);
    assert_eq!(watch.after("big.last = 1"), every);
    assert_eq!(watch.after("delete big.k1"), every);
    assert_eq!(
        evaluate(
            &mut watch.runtime,
            "[names.length, total, rows[0], rows[1][0], rows[-1]]"
        ),
        json!([entries, 199_989_999, ["k0", -1], "k2", ["last", 1]])
    );
}

#[test]
fn calls_nested_too_deeply_are_refused_as_every_expression_is() {
    let nested = format!(
        "{}stock{}",
        "Object.values(".repeat(10_000),
        ")".repeat(10_000)
    );
    let refused = parse(&nested).unwrap_err();
    assert_eq!(refused.kind(), ErrorKind::Syntax);
    assert_eq!(refused.message(), "Expressions are nested too deeply");
}

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-object-keys-values-entries-{label}-{}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn file(&self, name: &str, text: &str) -> &Self {
        fs::write(self.root.join(name), text).unwrap();
        self
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nucleoid"));
        command
            .current_dir(&self.root)
            .args(arguments)
            .env_remove("TERM");
        command
    }

    #[track_caller]
    fn run(&self, arguments: &[&str]) -> String {
        let output = self.command(arguments).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        text(output.stdout)
    }

    fn session(&self, arguments: &[&str], input: &str) -> Output {
        let mut child = self
            .command(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap().replace("\r\n", "\n")
}

#[test]
fn files_print_the_lists_their_graph_and_their_state() {
    let workspace = Workspace::new("file");
    workspace.file(
        "names.nuc",
        "stock = {oil: 2, rice: 1}\nnames = Object.keys(stock)\nstock.salt = 9\nnames",
    );
    assert_eq!(
        workspace.run(&["--json", "--graph", "names.nuc"]),
        "[\"oil\",\"rice\",\"salt\"]

logic graph (3 nodes)
  stock [variable]
    updates  names
  names [variable]
    reads    stock
    observes {...obj:0}
  obj:0.salt [property]
"
    );
    assert_eq!(
        workspace.run(&["--state", "names.nuc"]),
        "oil,rice,salt

state (2 variables, 0 classes)
  stock = {\"oil\":2.0,\"rice\":1.0,\"salt\":9.0}
  names = [\"oil\",\"rice\",\"salt\"]
"
    );
    assert_eq!(workspace.run(&["--check", "names.nuc"]), "");

    let program = |value: &str| format!("stock = {{oil: 2, rice: 1}}\nheld = {value}\n1");
    workspace
        .file("listed.nuc", &program("Object.values(stock)"))
        .file("copied.nuc", &program("{...stock}"));
    for option in ["--graph", "--dot"] {
        let listed = workspace.run(&[option, "listed.nuc"]);
        assert!(listed.contains("{...obj:0}"), "{listed}");
        assert_eq!(listed, workspace.run(&[option, "copied.nuc"]), "{option}");
    }
}

#[test]
fn rules_list_the_facts_of_a_json_source() {
    let workspace = Workspace::new("facts");
    workspace
        .file(
            "facts.json",
            "{\"votes\": {\"ana\": 3, \"bo\": 5, \"cy\": 1}}",
        )
        .file(
            "model.nuc",
            "voters = Object.keys(votes)\ntotal = Object.values(votes).sum()\nleader = voters.maxBy(name -> votes[name])\n[voters, total, leader]",
        )
        .file("update.json", "{\"votes\": {\"dan\": 7, \"eve\": 1}}")
        .file("shown.nuc", "[voters, total, leader]");
    assert_eq!(
        workspace.run(&["--json", "facts.json", "model.nuc"]),
        "[[\"ana\",\"bo\",\"cy\"],9.0,\"bo\"]\n"
    );
    assert_eq!(
        workspace.run(&[
            "--json",
            "facts.json",
            "model.nuc",
            "update.json",
            "shown.nuc"
        ]),
        "[[\"dan\",\"eve\"],8.0,\"dan\"]\n"
    );
}

#[test]
fn a_session_lists_line_by_line_and_undoes_its_changes() {
    let workspace = Workspace::new("session");
    let output = workspace.session(
        &["--json"],
        "none = {}
stock = {oil: 2, rice: 1}
names = Object.keys(stock)
[stock.oil = none.any]
names
.undo
names
[stock.oil = none.any]
names
Object.keys(5)
stock = 5
names
",
    );
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        text(output.stdout),
        format!(
            "{BANNER}{{}}
{{\"oil\":2.0,\"rice\":1.0}}
[\"oil\",\"rice\"]
[null]
[\"rice\"]
Undid '[stock.oil = none.any]'.
[\"oil\",\"rice\"]
[null]
[\"rice\"]
[\"rice\"]
"
        )
    );
    assert_eq!(
        text(output.stderr),
        "TypeError: 5 is not an object (line 1, column 1)\nTypeError: stock is not an object (line 1, column 1)\n"
    );
}

#[derive(Deserialize)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

#[test]
fn every_synthesized_record_lists_an_object_and_gives_its_return() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.268.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-268-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(calls(&record.code) > 0, "{}", record.id);
        let count = assertion_count(&record.code);
        assert!(count > 0 || record.returns.is_some(), "{}", record.id);
        let case = common::Case {
            title: record.id.clone(),
            source: record.code.clone(),
            expected: record.returns.clone(),
        };
        common::check_with_assertions(&case, count)
            .unwrap_or_else(|reason| panic!("{}: {reason}", record.id));
    }
}

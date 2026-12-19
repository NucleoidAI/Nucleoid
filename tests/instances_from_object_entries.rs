mod common;

use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::{Expr, Stmt, parse, parse_expression};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid creates instances from the entries of records and binds the constructor parameter an entry names",
    "Nucleoid creates an instance of another class from the entries of an instance without its id",
    "Nucleoid keeps an instance from the entries of a record and rolls back the instances whose entries a class level rule rejects",
];
const REFERENCE_TITLE: &str =
    "Nucleoid creates an instance from the entries of the object a query finds";
const FEATURES_TITLE: &str = "A logged reading becomes an instance that converts its temperature";
const EXAMPLES_TITLE: &str = "An applicant's record becomes a candidate and then an employee";

const TWINS: [&str; 6] = [
    "class Reading(f): this.c = (f - 32) * 5 / 9\n$Reading.hot = $Reading.c > 30\nlog = [{sensor: \"a\" f: 95 at: 1}, {sensor: \"b\" f: 50 at: 2}]\nx = log.find(r -> r.f > 90)\npeak = Reading(sensor=x.sensor, f=x.f, at=x.at)\ny = log.find(r -> r.f < 60)\nlow = Reading(sensor=y.sensor, f=y.f, at=y.at)\n[peak, low]",
    "class Quote\n$Quote.total = $Quote.qty * $Quote.price\nclass Order\n$Order.tax = $Order.total / 10\nQuote(sku=\"pen\", qty=3, price=2)\nQuote(sku=\"ink\", qty=1, price=9)\nx = Quote.find(q -> q.total > 7)\norder = Order(sku=x.sku, qty=x.qty, price=x.price, total=x.total)",
    "class Line\n$Line.code = $Line.sku.toUpperCase()\n$Line.total = $Line.qty * $Line.price\nrows = [{sku: \"pen\" qty: 3 price: 2}, {sku: 7 qty: 5 price: 1}]\nx = rows.find(r -> r.qty > 2)\ntop = Line(sku=x.sku, qty=x.qty, price=x.price)\ntry: rows.map(r -> Line(sku=r.sku, qty=r.qty, price=r.price)) catch: assert: [error, Line.length], [\"TypeError: number.toUpperCase is not a function\", 1]\nrows[0].qty = 9\n[top, rows]",
    "class Order\n$Order.total = $Order.qty * $Order.price\nquotes = [{sku: \"pen\" qty: 3 price: 2}, {sku: \"ink\" qty: 1 price: 9}]\nx = quotes.find(q -> q.price > 5)\norder = Order(sku=x.sku, qty=x.qty, price=x.price)\nquotes[1].qty = 4\n[order, quotes[1]]",
    "class Reading(f): this.c = (f - 32) * 5 / 9\n$Reading.hot = $Reading.c > 30\nlog = [{room: \"attic\" f: 95 at: 9 by: \"a1\"}, {room: \"cellar\" f: 50 at: 9 by: \"c1\"}]\nx = log.find(r -> r.f > 90)\npeak = Reading(room=x.room, f=x.f, at=x.at, by=x.by)\nlog[0].f = 104\n[peak, log[0]]",
    "class Candidate\n$Candidate.score = $Candidate.test + $Candidate.talk\nclass Employee\n$Employee.level = $Employee.score > 150 ? \"senior\" : \"junior\"\napps = [{name: \"Ann\" test: 90 talk: 70}, {name: \"Bob\" test: 60 talk: 50}]\nx = apps.find(a -> a.test > 80)\nann = Candidate(name=x.name, test=x.test, talk=x.talk)\nhire = Employee(name=ann.name, test=ann.test, talk=ann.talk, score=ann.score)\n[ann, hire]",
];

const KEPT: [(&str, &str); 40] = [
    (
        "p = {from: x -> x * 2}\no = p.from(4)\np = {from: x -> x * 3}\no",
        "12",
    ),
    ("class Item\no = Item.from\no", "null"),
    (
        "class Item\no = Item.from\nItem(sku=1)\n[o, Item.length]",
        "[null,1]",
    ),
    (
        "K = {from: x -> x + 1}\no = K.from(1)\nK = {from: x -> x + 5}\no",
        "6",
    ),
    (
        "class Item\ndef f(Item) => Item.from(1)\nf({from: x -> x + 1})",
        "2",
    ),
    (
        "class Item\nItem = [1, 2]\nItem.from({sku: 1})",
        "TypeError: Item.from is not a function (line 3, column 1)",
    ),
    (
        "class Item\nItem = {from: x -> x * 2}\no = Item.from(4)\nItem = {from: x -> x * 3}\no",
        "12",
    ),
    (
        "class Math\no = Math.from(1)",
        "TypeError: Math.from is not a function (line 2, column 1)",
    ),
    (
        "class Math\nK = Math\nK.from({a: 1})",
        "TypeError: Math.from is not a function (line 3, column 1)",
    ),
    (
        "class Number\nNumber.from({a: 1})",
        "TypeError: Number.from is not a function (line 2, column 1)",
    ),
    (
        "class String\nString.from({a: 1})",
        "TypeError: String.from is not a function (line 2, column 1)",
    ),
    (
        "class Date\nDate.from({a: 1})",
        "TypeError: Date.from is not a function (line 2, column 1)",
    ),
    (
        "Math.from({a: 1})",
        "TypeError: Math.from is not a function (line 1, column 1)",
    ),
    (
        "Missing.from(missing)",
        "ReferenceError: Missing is not defined (line 1, column 1)",
    ),
    (
        "Object.from({x: missing})",
        "ReferenceError: Object is not defined (line 1, column 1)",
    ),
    (
        "Boolean.from({x: 1})",
        "ReferenceError: Boolean is not defined (line 1, column 1)",
    ),
    (
        "Class.from({x: 1})",
        "ReferenceError: Class is not defined (line 1, column 1)",
    ),
    (
        "List.from([1, 2])",
        "ReferenceError: List is not defined (line 1, column 1)",
    ),
    (
        "Function.from({x: 1})",
        "ReferenceError: Function is not defined (line 1, column 1)",
    ),
    (
        "JSON.from({x: 1})",
        "ReferenceError: JSON is not defined (line 1, column 1)",
    ),
    (
        "RegExp.from({x: 1})",
        "ReferenceError: RegExp is not defined (line 1, column 1)",
    ),
    (
        "Array.from([1, 2])",
        "ReferenceError: Array is not defined (line 1, column 1)",
    ),
    (
        "xs = [1, 2]\nxs.from(1)",
        "TypeError: xs.from is not a function (line 2, column 1)",
    ),
    (
        "[1, 2].from(1)",
        "TypeError: [1,2].from is not a function (line 1, column 1)",
    ),
    (
        "\"ab\".from(1)",
        "TypeError: ab.from is not a function (line 1, column 1)",
    ),
    ("d = {sku: 1}\nd.from(1)", "null"),
    (
        "class Item:\n  def from(x) => x * 2\ni = Item()\ni.from(2)",
        "4",
    ),
    ("class Item\ni = Item()\n[i.from, i.from(1)]", "[null,null]"),
    ("from = 5\nfrom", "5"),
    ("def f(from) => from + 1\nf(2)", "3"),
    ("class Item\ntypeof Item.from", "\"undefined\""),
    ("class Item\nItem[\"from\"]({sku: 1})", "null"),
    ("o = {from: 1}\no.from", "1"),
    (
        "class Order\nclass Item\nd = {sku: 1}\n$Order.item = Item.from(d)\nItem.length",
        "0",
    ),
    (
        "class Order\nclass Item\n$Order.item = Item.from(missing)",
        "ReferenceError: missing is not defined (line 3, column 1)",
    ),
    (
        "class Item\nd = {sku: 1}\nmissing + Item.from(d)",
        "ReferenceError: missing is not defined (line 3, column 1)",
    ),
    (
        "class Item\nf = Item.from\ntry: f({sku: 1}) catch: error",
        "null",
    ),
    (
        "class Item\nx = 1\nx.from({sku: 1})",
        "TypeError: number.from is not a function (line 3, column 1)",
    ),
    (
        "class Item\nf = x -> x\nf.from({sku: 1})",
        "TypeError: function.from is not a function (line 3, column 1)",
    ),
    (
        "o = Item.from({sku: 1})\nclass Item",
        "ReferenceError: Item is not defined (line 1, column 1)",
    ),
];

const CLASSES: [&str; 12] = [
    "class Item",
    "class Item(sku): pass",
    "class Item(sku): this.sku = sku + \"!\"",
    "class Item(this.sku, this.qty)",
    "class Item(sku, qty = 1): this.total = qty * 2",
    "class Item(sku, ...more): this.n = more.length",
    "class Item:\n  def __init__(self, sku):\n    self.sku = sku",
    "class Item:\n  def init(qty):\n    this.qty = qty * 10",
    "class Base(sku): this.sku = sku\nclass Item(qty) extends Base: this.qty = qty * 10",
    "class Item\n$Item.total = $Item.qty * 2",
    "class Item\nif ($Item.qty > 1): $Item.big = true",
    "class Item(sku):\n  if (sku == \"X\"): throw \"bad sku\"\n  this.sku = sku",
];

const SOURCES: [(&str, &str, &str, &str); 13] = [
    (
        "d = {sku: \"A\", qty: 2}",
        "d",
        "sku=d.sku, qty=d.qty",
        "d.qty = 9",
    ),
    ("", "{sku: \"B\", qty: 3}", "sku=\"B\", qty=3", "0"),
    (
        "class Rec\n$Rec.total = $Rec.qty * 2\nr = Rec(sku=\"C\", qty=4)",
        "r",
        "sku=r.sku, qty=r.qty, total=r.total",
        "r.qty = 8",
    ),
    (
        "d = {id: \"zz\", sku: \"D\"}",
        "d",
        "id=d.id, sku=d.sku",
        "d.sku = \"E\"",
    ),
    ("", "{}", "", "0"),
    (
        "d = {qty: 5, sku: \"X\"}",
        "d",
        "qty=d.qty, sku=d.sku",
        "d.sku = \"Y\"",
    ),
    (
        "d = {sku: \"F\", meta: {w: 1}}",
        "d",
        "sku=d.sku, meta=d.meta",
        "d.meta.w = 9",
    ),
    ("d = {value: 1}", "d", "value=d.value", "0"),
    (
        "d = {more: 1, sku: \"G\"}",
        "d",
        "more=d.more, sku=d.sku",
        "d.more = 2",
    ),
    (
        "d = {sku: null, qty: 1}",
        "d",
        "sku=d.sku, qty=d.qty",
        "d.qty = 4",
    ),
    (
        "items = [{sku: \"H\", qty: 7}]",
        "items[0]",
        "sku=items[0].sku, qty=items[0].qty",
        "items[0].qty = 8",
    ),
    (
        "enum Plan: FREE, PRO",
        "Plan",
        "FREE=Plan.FREE, PRO=Plan.PRO",
        "0",
    ),
    (
        "d = {sku: \"I\"}\nd.qty = 6",
        "d",
        "sku=d.sku, qty=d.qty",
        "d.sku = \"J\"",
    ),
];

const CONTEXTS: [(&str, &str); 19] = [
    ("CALL", "Item.length"),
    ("o = CALL", "o"),
    ("o := CALL", "o"),
    ("o is CALL", "o"),
    ("o = new CALL", "o"),
    ("o = (CALL)", "o"),
    ("box = {}\nbox.item = CALL", "box.item"),
    ("class Box\nb = Box()\nb.item = CALL", "b.item"),
    ("class Box: this.item = CALL\nb = Box()", "b.item"),
    ("xs = [CALL, CALL]", "xs"),
    ("x = {k: CALL}", "x.k"),
    ("xs = [1, 2].map(k -> CALL)", "xs"),
    ("def f() => CALL\nr = f()", "r"),
    ("def g():\n  t = CALL\n  return t\nr = g()", "r"),
    ("n = CALL.sku", "n"),
    ("r = suppose o = CALL: [o, Item.length]", "[r, Item.length]"),
    ("try: o = CALL catch: o = error", "o"),
    ("t = `${CALL.sku}!`", "t"),
    ("o = true ? CALL : 0", "o"),
];

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const STEP_LIMIT: &str = "Step limit exceeded";
const MAX_STEPS: u64 = 400;
const SELF_COPY: &str = "class Order\nclass Snap\n$Order.snap = Snap.from($Order)\no = Order(qty=1)\no.qty = 4\n[o.snap.qty, typeof o.snap.snap, Snap.length]";
const SELF_COPY_STEPS: u64 = 14;
const SYNTH_CALLS: usize = 12;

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

fn own_case(title: &str) -> common::Case {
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

fn from_calls(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("property: \"from\" }, arguments: ")
        .count()
}

fn rendered(source: &str) -> String {
    generate_all(&tree(source)).trim().to_string()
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

fn respelled_value(value: serde_json::Value, twin: &str, call: &str) -> serde_json::Value {
    match value {
        serde_json::Value::String(text) => serde_json::Value::String(text.replace(twin, call)),
        serde_json::Value::Array(items) => serde_json::Value::Array(
            items
                .into_iter()
                .map(|item| respelled_value(item, twin, call))
                .collect(),
        ),
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, respelled_value(value, twin, call)))
                .collect(),
        ),
        other => other,
    }
}

fn respelled(
    result: Result<serde_json::Value, String>,
    twin: &str,
    call: &str,
) -> Result<serde_json::Value, String> {
    match result {
        Ok(value) => Ok(respelled_value(value, twin, call)),
        Err(error) => Err(error.replace(twin, call)),
    }
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    normalized(&runtime, &value)
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    failure_in(&mut Runtime::new(), source)
}

fn failure_in(runtime: &mut Runtime, source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = runtime.run(source).expect_err(&format!("{source} raises"));
    (error.kind(), renumbered(&error.message()), error.position())
}

fn raised(kind: ErrorKind, message: &str, line: usize) -> (ErrorKind, String, Option<Position>) {
    (kind, message.to_string(), Some(Position::new(line, 1)))
}

fn graph_shape(runtime: &Runtime) -> String {
    shape_of(runtime, false, false)
}

fn shape_of(runtime: &Runtime, without_literal_reads: bool, sorted: bool) -> String {
    let keys: Vec<String> = runtime
        .graph
        .nodes()
        .map(|node| node.key.to_string())
        .collect();
    let skipped: Vec<String> = runtime
        .graph
        .nodes()
        .filter(|node| without_literal_reads && node.kind.to_string() == "pending")
        .map(|node| node.key.to_string())
        .filter(|key| {
            key.strip_prefix("obj:")
                .and_then(|rest| rest.split_once('.'))
                .is_some_and(|(owner, _)| !keys.contains(&format!("obj:{owner}")))
        })
        .collect();
    let listed = |keys: Vec<String>| {
        let mut kept: Vec<String> = keys
            .into_iter()
            .filter(|key| !skipped.contains(key))
            .collect();
        if sorted {
            kept.sort();
        }
        kept
    };
    let nodes: Vec<String> = runtime
        .graph
        .nodes()
        .filter(|node| !skipped.contains(&node.key.to_string()))
        .map(|node| {
            let reads = listed(node.dependencies.iter().map(ToString::to_string).collect());
            let updates = listed(node.dependents.iter().map(ToString::to_string).collect());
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

fn runs_as_twin(steps: &[String], call: &str, twin: &str, literal: bool) -> usize {
    let (shown, twin_shown) = (rendered(call), rendered(twin));
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    for step in steps {
        let source = step.replace("CALL", call);
        let expected = respelled(
            outcome_in(&mut spelled, &step.replace("CALL", twin)),
            &twin_shown,
            &shown,
        );
        assert_eq!(outcome_in(&mut written, &source), expected, "{source}");
        assert_eq!(
            shape_of(&written, literal, false),
            shape_of(&spelled, literal, false).replace(&twin_shown, &shown),
            "{source}"
        );
    }
    for runtime in [&mut written, &mut spelled] {
        assert_eq!(runtime.assertions_run(), 0);
    }
    steps.len()
}

fn limited(source: &str, steps: u64) -> Result<serde_json::Value, String> {
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(steps));
    outcome_in(&mut runtime, source)
}

fn steps_needed(source: &str) -> u64 {
    (1..=MAX_STEPS)
        .find(|steps| {
            let mut runtime = Runtime::new();
            runtime.set_step_limit(NonZeroU64::new(*steps));
            !matches!(runtime.run(source), Err(error) if error.message() == STEP_LIMIT)
        })
        .unwrap_or_else(|| panic!("{source} finishes within {MAX_STEPS} steps"))
}

fn keys_of(runtime: &mut Runtime, name: &str) -> Result<serde_json::Value, String> {
    outcome_in(
        runtime,
        &format!("keys = []\nfor key, value of {name}: keys.push(key)\nkeys"),
    )
}

fn on_large_stack(test: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn only_the_new_cases_call_from_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut calls = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(from_calls(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        calls += from_calls(&case.source);
        for (at, _) in case.source.match_indices(".from(") {
            let receiver: String = case.source[..at]
                .chars()
                .rev()
                .take_while(char::is_ascii_alphanumeric)
                .collect::<Vec<char>>()
                .into_iter()
                .rev()
                .collect();
            assert!(
                case.source.contains(&format!("class {receiver}")),
                "{}: {receiver}",
                case.title
            );
        }
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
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
    for form in [
        "peak = Reading.from(log.find(r -> r.f > 90))",
        "order = Order.from(Quote.find(q -> q.total > 7))",
        "top = Line.from(rows.find(r -> r.qty > 2))",
        "rows.map(r -> Line.from(r))",
        "order = Order.from(quotes.find(q -> q.price > 5))",
        "hire = Employee.from(ann)",
    ] {
        assert!(own.iter().any(|case| case.source.contains(form)), "{form}");
    }
    assert_eq!(written, 6);
    assert_eq!(calls, 9);
    assert_eq!(assertions, 1);
    assert_eq!(cases, 1710);
}

#[test]
fn the_audit_finds_every_from_call_and_nothing_else() {
    for source in [
        "Item.from(d)",
        "o = Item.from({sku: 1})",
        "$Item.from(d)",
        "K.from(d)",
        "x.c.from(d)",
        "pick().from(d)",
        "p.from(4)",
        "[Item.from(d)]",
        "rows.map(r -> Line.from(r))",
        "`${Item.from(d).sku} sold`",
        "f\"{Item.from(d).sku} sold\"",
        "t = c ? Item.from(d) : 0",
        "class Box: this.item = Part.from(d)",
        "$Order.item = Item.from(d)",
        "n = Item.from(d).qty",
        "try: Item.from(5) catch: e = error",
        "Item.from()",
        "Item.from(d, 1, 2)",
        "o = new Item.from(d)",
        "o is Item.from(d)",
    ] {
        assert!(from_calls(source) > 0, "{source}");
    }
    for source in [
        "Item.from",
        "o = Item.from",
        "typeof Item.from",
        "Item[\"from\"]({sku: 1})",
        "from = 5",
        "def f(from) => from + 1",
        "o = {from: 1}",
        "Item(from=1)",
        "\"Item.from(d)\"",
        "# Item.from(d)\nx = 1",
        "Item.From(d)",
        "Item.fromEntries(d)",
        "Item.frm(d)",
        "from(d)",
        "class Item:\n  def from(x) => x",
        "Item(**d)",
        "x = {...d}",
    ] {
        assert_eq!(from_calls(source), 0, "{source}");
    }
    assert_eq!(
        from_calls("[A.from(a), b.from(1), C(from=2), d.From(3), E.from(e).from(f)]"),
        4
    );
}

#[test]
fn every_new_case_gives_what_its_twin_gives() {
    for (title, twin) in own_titles().zip(TWINS) {
        let case = own_case(title);
        assert_eq!(from_calls(twin), 0, "{title}");
        for line in case.source.lines() {
            let line = line.trim_end();
            if line.is_empty() || line.starts_with('#') || line.contains(".from(") {
                continue;
            }
            assert!(twin.lines().any(|kept| kept == line), "{title}: {line}");
        }
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            assertions,
            common::assertions::protected_assertions(&tree(twin)),
            "{title}"
        );
        let spelled = common::Case {
            title: title.to_string(),
            source: twin.to_string(),
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(&case, assertions.len()),
            run_checked(&spelled, assertions.len()),
            "{title}"
        );
    }
}

#[test]
fn the_new_cases_stand_after_nuc_174_and_before_nuc_175() {
    let [(_, spec), (_, reference), (_, features), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid rolls back what a guarded loop changed when its statement fails",
            "Nucleoid reads several named arguments without commas between them",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid runs a guarded loop over the instances that meet its guard",
            "Nucleoid separates named arguments by spaces or line breaks",
        ),
        (
            &features,
            &[FEATURES_TITLE][..],
            "Guarded loops cool only the rooms above a limit",
            "Named arguments describe each room without commas",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Guarded loops keep only the digits of each phone number",
            "Named arguments keep a reading list without commas",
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
        .split_once("### Instances from object entries\n\n```\n")
        .expect("the language reference documents instances from object entries");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected.as_deref(),
        Some(
            "[{\"id\":\"order\",\"price\":9,\"qty\":1,\"sku\":\"ink\",\"total\":9},{\"price\":9,\"qty\":4,\"sku\":\"ink\"}]"
        )
    );
    for line in [
        "Name.from(source)                      create an instance from an object's entries, as Name(key=value, ...) does (NUC 218)",
        "- `Name.from(source)` creates one new instance of a class from an object's entries, as the constructor call with those entries as named arguments does; see [Instances from object entries](#instances-from-object-entries) ([NUC 218](nuc-0218.md)).",
        "| A `Name.from(source)` call on a declared class whose first argument is not an object, including a missing argument, `null`, undefined, a list, a string or a class | `from expects an object` |",
        "| A `Name.from(source)` entry whose key no named argument can spell, such as `\"first name\"`, `\"a.b\"` or `\"if\"` | `Cannot use '<key>' as a property` |",
        "[entries contract](../nucleoid.spec.md#instances-from-object-entries)",
        "`$Order.item = Item(sku=d.sku)` creates one shared instance",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let unknown = reference
        .find("\n### Unknown constructor arguments as properties\n")
        .unwrap();
    let entries = reference
        .find("\n### Instances from object entries\n")
        .unwrap();
    let comma_free = reference
        .find("\n### Comma-free named arguments\n")
        .unwrap();
    assert!(unknown < entries && entries < comma_free);
    for (document, link) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 218](docs/nuc-0218.md)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 218](nuc-0218.md)",
        ),
    ] {
        let document = document.replace("\r\n", "\n");
        assert!(document.contains(link), "{link}");
        let guarded = document.find("\n## Guarded for loops\n").unwrap();
        let entries = document
            .find("\n## Instances from object entries\n")
            .unwrap();
        let named = document.find("\n## Comma-free named arguments\n").unwrap();
        assert!(guarded < entries && entries < named, "{link}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let unknown = specification
        .find("\n## Unknown constructor arguments as properties\n")
        .unwrap();
    let comma_free = specification
        .find("\n## Comma-free named arguments\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Instances from object entries\n")
        .expect("the specification states instances from object entries");
    assert!(unknown < before.len() && before.len() < comma_free);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 218](docs/nuc-0218.md)",
        "`TypeError(\"from expects an object\")`",
        "`TypeError(\"Cannot use '<key>' as a property\")`",
        "`ReferenceError(\"<Name> is not defined\")`",
        "`TypeError(\"<Name>.from is not a function\")`",
        "`$Order.item = Item(sku=d.sku)` creates one shared instance",
        "`{...$Order}`",
        "`TypeError(\"Circular Dependency\")`",
        "`tests/instances_from_object_entries.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

#[test]
fn every_call_runs_as_its_twin_over_the_grid() {
    let mut compared = 0;
    for class in CLASSES {
        for (setup, source, arguments, mutation) in SOURCES {
            let call = format!("Item.from({source})");
            let twin = format!("Item({arguments})");
            for (context, probe) in CONTEXTS {
                let steps = [
                    format!("{class}\n{setup}"),
                    context.to_string(),
                    probe.to_string(),
                    format!("{mutation}\nItem(qty=1, sku=\"Z\")"),
                    probe.to_string(),
                    "[Item.length, Item.map(i -> i.id)]".to_string(),
                ];
                let literal = source.starts_with('{') && source != "{}";
                compared += runs_as_twin(&steps, &call, &twin, literal);
            }
        }
    }
    assert_eq!(compared, CLASSES.len() * SOURCES.len() * CONTEXTS.len() * 6);
}

#[test]
fn calls_spend_the_steps_of_their_twins() {
    let mut measured = 0;
    for class in CLASSES {
        for (setup, source, arguments, _) in [SOURCES[0], SOURCES[2], SOURCES[5], SOURCES[9]] {
            let call = format!("Item.from({source})");
            let twin = format!("Item({arguments})");
            let (shown, twin_shown) = (rendered(&call), rendered(&twin));
            for (context, probe) in [CONTEXTS[1], CONTEXTS[8], CONTEXTS[9], CONTEXTS[14]] {
                let program = format!("{class}\n{setup}\n{context}\n{probe}");
                let written = program.replace("CALL", &call);
                let spelled = program.replace("CALL", &twin);
                let steps = steps_needed(&spelled);
                assert_eq!(steps_needed(&written), steps, "{written}");
                for limit in [steps - 1, steps] {
                    if limit == 0 {
                        continue;
                    }
                    assert_eq!(
                        limited(&written, limit),
                        respelled(limited(&spelled, limit), &twin_shown, &shown),
                        "{written} with {limit} steps"
                    );
                }
                measured += 1;
            }
        }
    }
    assert_eq!(measured, CLASSES.len() * 16);
}

#[test]
fn an_object_literal_source_is_read_entry_by_entry_as_a_spread_reads_it() {
    let mut written = Runtime::new();
    let mut spread = Runtime::new();
    written
        .run("class Item\nxs = [Item.from({sku: \"B\", qty: 3})]")
        .unwrap();
    spread.run("xs = [{...{sku: \"B\", qty: 3}}]").unwrap();
    assert_eq!(dependencies(&written, "xs"), dependencies(&spread, "xs"));
    assert_eq!(dependencies(&written, "xs"), "obj:0.sku,obj:0.qty");
    let mut spelled = Runtime::new();
    spelled
        .run("class Item\nxs = [Item(sku=\"B\", qty=3)]")
        .unwrap();
    assert_eq!(dependencies(&spelled, "xs"), "");
    assert_eq!(shape_of(&written, true, false), graph_shape(&spelled));
    assert_eq!(
        outcome_in(&mut written, "xs"),
        outcome_in(&mut spelled, "xs")
    );
    let file = SourceFile::new("numbered");
    let numbered = "class Item\nxs = [CALL, Item(sku=\"C\")]\nxs.map(i -> i.id)";
    let written = file.run(
        &numbered.replace("CALL", "Item.from({sku: \"B\"})"),
        &["--json"],
    );
    let spelled = file.run(
        &numbered.replace("CALL", "Item(sku={sku: \"B\"}.sku)"),
        &["--json"],
    );
    assert_eq!(written.stdout, spelled.stdout);
    assert_eq!(
        String::from_utf8(written.stdout).unwrap(),
        "[\"obj:0\",\"obj:2\"]\n"
    );
}

#[test]
fn why_and_affects_explain_the_call_as_they_explain_its_twin() {
    let mut queried = 0;
    for (setup, call, twin, source) in [
        (
            "d = {sku: \"A\", qty: 2}",
            "Item.from(d)",
            "Item(sku=d.sku, qty=d.qty)",
            "d",
        ),
        (
            "class Rec\n$Rec.total = $Rec.qty * 2\nr = Rec(sku=\"C\", qty=4)",
            "Item.from(r)",
            "Item(sku=r.sku, qty=r.qty, total=r.total)",
            "r",
        ),
        (
            "items = [{sku: \"H\", qty: 7}]",
            "Item.from(items[0])",
            "Item(sku=items[0].sku, qty=items[0].qty)",
            "items",
        ),
    ] {
        let (shown, twin_shown) = (rendered(call), rendered(twin));
        let program = format!(
            "class Item(sku): this.sku = sku\n{setup}\nn = CALL.qty\nlabel = `${{CALL.sku}}!`\nflag = 0\nif CALL.qty > 1: flag = 1"
        );
        let mut written = Runtime::new();
        let mut spelled = Runtime::new();
        written.run(&program.replace("CALL", call)).unwrap();
        spelled.run(&program.replace("CALL", twin)).unwrap();
        assert_eq!(
            outcome_in(&mut written, "(why n)[0].rule"),
            Ok(json!(format!("n = {shown}.qty")))
        );
        for query in [
            "why n",
            "(why n)[0].from",
            "(why n)[0].holds",
            "n |> why |> nodes",
            "why label",
            "why flag",
            "label |> why |> nodes",
            &format!("affects {source}"),
            "[n, label, flag, Item.length]",
        ] {
            let expected = respelled(outcome_in(&mut spelled, query), &twin_shown, &shown);
            assert_eq!(outcome_in(&mut written, query), expected, "{call} {query}");
            queried += 1;
        }
        assert_eq!(
            graph_shape(&written),
            graph_shape(&spelled).replace(&twin_shown, &shown),
            "{call}"
        );
    }
    assert_eq!(queried, 27);
}

#[test]
fn every_other_from_keeps_its_accepted_reading() {
    for (source, expected) in KEPT {
        assert!(Runtime::check(source).is_ok(), "{source}");
        let mut runtime = Runtime::new();
        match runtime.run(source) {
            Ok(value) => assert_eq!(
                integral(serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap()),
                serde_json::from_str::<serde_json::Value>(expected).unwrap(),
                "{source}"
            ),
            Err(error) => assert_eq!(error.to_string(), expected, "{source}"),
        }
    }
}

#[test]
fn calls_on_a_declared_class_create_where_they_raised() {
    for (source, expected) in [
        (
            "class Item:\n  def from(x) => x * 2\no = Item.from({sku: 1})\n[o.sku, o.from(3), Item.length, o.id]",
            json!([1, 6, 1, "o"]),
        ),
        (
            "class Item\nItem.from = x -> x\no = Item.from({sku: 1})\n[o.sku, o.from(5), Item.length, o.id]",
            json!([1, 5, 1, "o"]),
        ),
        (
            "class Item\nd = {sku: 1}\ntry: o = Item.from(d) catch: o = error\n[o.id, o.sku]",
            json!(["o", 1]),
        ),
        (
            "class Item\nd = {sku: \"A\"}\n$Item.from(d)\nItem.map(i -> [i.id, i.sku])",
            json!([["obj:0", "A"]]),
        ),
        (
            "class Item\nclass Order\nd = {sku: 1}\n$Order.item = Item.from(d)\nOrder()\nItem.length",
            json!(1),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn every_kind_of_object_is_a_source_and_an_instance_keeps_its_own_id() {
    for (setup, call, twin, expected, keys) in [
        (
            "",
            "Item.from({sku: \"A\", qty: 2})",
            "Item(sku=\"A\", qty=2)",
            json!({"id": "o", "qty": 2, "sku": "A"}),
            json!(["id", "sku", "qty"]),
        ),
        (
            "d = {sku: \"A\", qty: 2}",
            "Item.from(d)",
            "Item(sku=d.sku, qty=d.qty)",
            json!({"id": "o", "qty": 2, "sku": "A"}),
            json!(["id", "sku", "qty"]),
        ),
        (
            "enum Plan: FREE, PRO",
            "Item.from(Plan)",
            "Item(FREE=Plan.FREE, PRO=Plan.PRO)",
            json!({"FREE": "FREE", "PRO": "PRO", "id": "o"}),
            json!(["id", "FREE", "PRO"]),
        ),
        (
            "class Quote\n$Quote.total = $Quote.qty * 2\nq = Quote(sku=\"A\", qty=2)",
            "Item.from(q)",
            "Item(sku=q.sku, qty=q.qty, total=q.total)",
            json!({"id": "o", "qty": 2, "sku": "A", "total": 4}),
            json!(["id", "sku", "qty", "total"]),
        ),
        (
            "q = Item(sku=\"A\", qty=2)",
            "Item.from(q)",
            "Item(sku=q.sku, qty=q.qty)",
            json!({"id": "o", "qty": 2, "sku": "A"}),
            json!(["id", "sku", "qty"]),
        ),
        (
            "def make() => {sku: \"A\"}",
            "Item.from(make())",
            "Item(sku=make().sku)",
            json!({"id": "o", "sku": "A"}),
            json!(["id", "sku"]),
        ),
        (
            "rows = [{sku: \"A\"}, {sku: \"B\"}]",
            "Item.from(rows[1])",
            "Item(sku=rows[1].sku)",
            json!({"id": "o", "sku": "B"}),
            json!(["id", "sku"]),
        ),
        (
            "d = {id: \"zz\", sku: \"A\"}",
            "Item.from(d)",
            "Item(id=d.id, sku=d.sku)",
            json!({"id": "zz", "sku": "A"}),
            json!(["id", "sku"]),
        ),
        (
            "d = {b: 1}\nd.a = 2\nd.b = 3",
            "Item.from(d)",
            "Item(b=d.b, a=d.a)",
            json!({"a": 2, "b": 3, "id": "o"}),
            json!(["id", "b", "a"]),
        ),
        (
            "d = {a: 1, c: null}",
            "Item.from(d)",
            "Item(a=d.a, c=d.c)",
            json!({"a": 1, "c": null, "id": "o"}),
            json!(["id", "a", "c"]),
        ),
        (
            "d = {meta: {w: 1}}",
            "Item.from(d)",
            "Item(meta=d.meta)",
            json!({"id": "o", "meta": {"w": 1}}),
            json!(["id", "meta"]),
        ),
        (
            "d = {}",
            "Item.from(d)",
            "Item()",
            json!({"id": "o"}),
            json!(["id"]),
        ),
    ] {
        let mut written = Runtime::new();
        let mut spelled = Runtime::new();
        for runtime in [&mut written, &mut spelled] {
            outcome_in(runtime, &format!("class Item\n{setup}")).unwrap();
        }
        let written_outcome = outcome_in(&mut written, &format!("o = {call}"));
        assert_eq!(written_outcome, Ok(expected), "{call}");
        assert_eq!(
            written_outcome,
            outcome_in(&mut spelled, &format!("o = {twin}")),
            "{call}"
        );
        assert_eq!(keys_of(&mut written, "o"), Ok(keys), "{call}");
        assert_eq!(
            keys_of(&mut written, "o"),
            keys_of(&mut spelled, "o"),
            "{call}"
        );
    }
    let mut runtime = Runtime::new();
    for (step, expected) in [
        (
            "class Item\nd = {meta: {w: 1}}\no = Item.from(d)\nd.meta.w = 9\nd.qty = 4\n[o.meta.w, o.qty, o.id]",
            json!([9, null, "o"]),
        ),
        (
            "q = Item(sku=\"A\")\nc = Item.from(q)\n[q.id, c.id, c.sku, Item.length]",
            json!(["q", "c", "A", 3]),
        ),
    ] {
        assert_eq!(outcome_in(&mut runtime, step), Ok(expected), "{step}");
    }
}

#[test]
fn keys_bind_parameters_or_become_properties_as_labels_do() {
    for (class, source, twin) in [
        (
            "class Item(sku): this.code = sku + \"!\"",
            "{qty: 2, sku: \"A\"}",
            "qty=2, sku=\"A\"",
        ),
        (
            "class Item(sku): pass",
            "{sku: \"A\", qty: 2}",
            "sku=\"A\", qty=2",
        ),
        (
            "class Item(sku, qty = 5): this.total = qty * 2",
            "{sku: \"A\"}",
            "sku=\"A\"",
        ),
        (
            "class Item(this.sku, this.qty)",
            "{qty: 2, w: 1}",
            "qty=2, w=1",
        ),
        (
            "class Item(sku, ...more): this.n = more.length",
            "{sku: \"A\", qty: 2}",
            "sku=\"A\", qty=2",
        ),
        (
            "class Item:\n  def __init__(self, sku):\n    self.sku = sku + \"?\"",
            "{sku: \"A\", qty: 2}",
            "sku=\"A\", qty=2",
        ),
        (
            "class Item:\n  def init(qty):\n    this.qty = qty * 10",
            "{qty: 2, sku: \"A\"}",
            "qty=2, sku=\"A\"",
        ),
        (
            "class Base(sku): this.sku = sku + \"!\"\nclass Item(qty) extends Base: this.qty = qty * 10",
            "{sku: \"A\", qty: 2}",
            "sku=\"A\", qty=2",
        ),
        (
            "class Item(sku): this.sku = sku\n$Item.total = $Item.qty * 2",
            "{qty: 3, sku: \"A\", total: 1}",
            "qty=3, sku=\"A\", total=1",
        ),
        (
            "class Item(from, Item, x1): this.sum = from + Item + x1",
            "{from: 1, Item: 2, x1: 3, is: 4, repeat: 5, Math: 6}",
            "from=1, Item=2, x1=3, is=4, repeat=5, Math=6",
        ),
    ] {
        let program = format!(
            "{class}\no = CALL\nkeys = []\nfor key, value of o: keys.push(key)\n[o, keys, Item.length]"
        );
        assert_eq!(
            outcome(&program.replace("CALL", &format!("Item.from({source})"))),
            outcome(&program.replace("CALL", &format!("Item({twin})"))),
            "{class} {source}"
        );
    }
    assert_eq!(
        outcome(
            "class Item(sku): this.code = sku + \"!\"\no = Item.from({qty: 2, sku: \"A\"})\nkeys = []\nfor key, value of o: keys.push(key)\n[o, keys]"
        ),
        Ok(json!([{"code": "A!", "id": "o", "qty": 2}, ["id", "code", "qty"]]))
    );
}

#[test]
fn identity_follows_the_twin_and_other_receivers_are_anonymous() {
    for (program, expected) in [
        (
            "class Item\nd = {sku: \"A\"}\no = Item.from(d)\n[o.id, Item.length]",
            json!(["o", 1]),
        ),
        (
            "class Item\nd = {sku: \"A\"}\no := Item.from(d)\nd.sku = \"B\"\n[o.id, o.sku, Item.length]",
            json!(["o", "A", 1]),
        ),
        (
            "class Item\nd = {sku: \"A\"}\no is Item.from(d)\n[o.id, Item.length]",
            json!(["o", 1]),
        ),
        (
            "class Item\nd = {sku: \"A\"}\no = new Item.from(d)\n[o.id, Item.length]",
            json!(["o", 1]),
        ),
        (
            "class Item\nclass Box\nd = {sku: \"A\"}\nb = Box()\nb.item = Item.from(d)\n[b.item.id, Item.length]",
            json!(["b.item", 1]),
        ),
        (
            "class Item\nd = {sku: \"A\"}\nbox = {}\nbox.item = Item.from(d)\n[box.item.id, Item.length]",
            json!(["obj:0.item", 1]),
        ),
        (
            "class Part\nd = {sku: \"A\"}\nclass Box: this.item = Part.from(d)\nb = Box()\n[b.item.id, Part.length]",
            json!(["b.item", 1]),
        ),
        (
            "class Item\ndef make(r):\n  t = Item.from(r)\n  return t\na = make({sku: \"A\"})\nb = make({sku: \"B\"})\n[a.id, b.id, b.sku, Item.length]",
            json!(["t", "t", "A", 1]),
        ),
        (
            "class Item\nK = Item\nd = {sku: \"A\"}\no = K.from(d)\n[o.id, Item.length]",
            json!(["o", 1]),
        ),
        (
            "class Item\ndef make(K, r):\n  t = K.from(r)\n  return t\no = make(Item, {sku: \"A\"})\n[o.id, o.sku]",
            json!(["t", "A"]),
        ),
        (
            "class Item\ndef make(K, r) => K.from(r)\no = make(Item, {sku: \"A\"})\n[o.id, o.sku]",
            json!(["obj:0", "A"]),
        ),
        (
            "class Item\nd = {sku: \"A\"}\no = $Item.from(d)\n[o.id, Item.length]",
            json!(["obj:0", 1]),
        ),
        (
            "class Item\nx = {c: Item}\nd = {sku: \"A\"}\no = x.c.from(d)\n[o.id, Item.length]",
            json!(["obj:0", 1]),
        ),
        (
            "class Item\ndef pick() => Item\nd = {sku: \"A\"}\no = pick().from(d)\n[o.id, Item.length]",
            json!(["obj:0", 1]),
        ),
        (
            "class Base\nclass Item extends Base\nd = {sku: \"A\"}\no = Item.from(d)\n[o.id, Item.length, Base.length]",
            json!(["o", 1, 0]),
        ),
        (
            "class Item\nd = {sku: \"A\"}\nr = suppose o = Item.from(d): [o.id, Item.length]\n[r, Item.length]",
            json!([["o", 1], 0]),
        ),
        (
            "class Item\nd = {qty: 2}\no = Item.from(d)\nd.qty = 7\n[o.qty, Item.length]",
            json!([2, 1]),
        ),
        (
            "class Item\nd = {qty: 2}\nn = Item.from(d).qty\nd.qty = 5\n[n, Item.length]",
            json!([5, 2]),
        ),
    ] {
        assert_eq!(outcome(program), Ok(expected), "{program}");
    }
    for (program, twin) in [
        ("$Item.from(d)", "$Item(sku=d.sku)"),
        ("K.from(d)", "K(sku=d.sku)"),
    ] {
        let setup = "class Item\nK = Item\nd = {sku: \"A\"}\n";
        assert!(
            outcome(&format!("{setup}o = {program}")).is_ok(),
            "{program}"
        );
        assert_eq!(
            outcome(&format!("{setup}o = {twin}")),
            Err(format!(
                "TypeError: {} is not a function (line 4, column 1)",
                twin.split('(').next().unwrap()
            ))
        );
    }
}

#[test]
fn a_standing_call_does_not_read_the_population() {
    let program = "class Item\nd = {qty: 2}\nn = CALL.qty\nm = Item.length";
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    written
        .run(&program.replace("CALL", "Item.from(d)"))
        .unwrap();
    spelled
        .run(&program.replace("CALL", "Item(qty=d.qty)"))
        .unwrap();
    let population = dependencies(&written, "m");
    assert_eq!(population, "$Item");
    assert_eq!(dependencies(&written, "n"), dependencies(&spelled, "n"));
    assert!(
        !dependencies(&written, "n")
            .split(',')
            .any(|key| key == population)
    );
    for step in [
        "Item(qty=5)",
        "Item(qty=6)",
        "Item.remove(Item.find(i -> i.qty == 5))",
        "Item.removeWhere(i -> i.qty == 6)",
        "Item(qty=7)",
        "[n, m, Item.length, Item.map(i -> i.qty)]",
    ] {
        assert_eq!(
            outcome_in(&mut written, step),
            outcome_in(&mut spelled, step),
            "{step}"
        );
        assert_eq!(graph_shape(&written), graph_shape(&spelled), "{step}");
    }
    assert_eq!(
        outcome_in(&mut written, "[n, m, Item.length, Item.map(i -> i.qty)]"),
        Ok(json!([2, 2, 2, [2, 7]]))
    );
}

#[test]
fn a_standing_call_reads_its_entries_its_source_and_its_receiver() {
    for (change, expected) in [
        ("d.qty = 5", json!([5, 2])),
        ("d = {qty: 7, sku: \"B\"}", json!([7, 2])),
        ("d.w = 1", json!([2, 1])),
        ("d.sku = \"C\"", json!([2, 2])),
        ("delete d.sku", json!([2, 2])),
    ] {
        let program = format!(
            "class Item\nd = {{qty: 2, sku: \"A\"}}\nn = CALL.qty\n{change}\n[n, Item.length]"
        );
        let written = outcome(&program.replace("CALL", "Item.from(d)"));
        assert_eq!(written, Ok(expected), "{change}");
        assert_eq!(
            written,
            outcome(&program.replace("CALL", "Item(qty=d.qty, sku=d.sku)")),
            "{change}"
        );
    }
    let deleted = "class Item\nd = {sku: \"A\", qty: 2}\ns = [CALL]\ndelete d.qty\nkeys = []\nfor key, value of s[0]: keys.push(key)\n[keys, s[0].qty, Item.length]";
    assert_eq!(
        outcome(&deleted.replace("CALL", "Item.from(d)")),
        Ok(json!([["id", "sku"], null, 2]))
    );
    assert_eq!(
        outcome(&deleted.replace("CALL", "Item(sku=d.sku, qty=d.qty)")),
        Ok(json!([["id", "sku", "qty"], null, 2]))
    );
    let undefined = "class Item\nd = {}\nr = {a: d.nope, b: 1}\no = CALL\nn = CALL.b\nr.a = 5\n[o, n, Item.length]";
    let written = outcome(&undefined.replace("CALL", "Item.from(r)"));
    assert_eq!(written, Ok(json!([{"b": 1, "id": "o"}, 1, 2])));
    assert_eq!(written, outcome(&undefined.replace("CALL", "Item(b=r.b)")));
    let mut runtime = Runtime::new();
    runtime
        .run("class Item\nclass Other\nK = Item\nd = {qty: 2}\nn = K.from(d).qty")
        .unwrap();
    assert_eq!(dependencies(&runtime, "n").split(',').next(), Some("K"));
    assert_eq!(
        outcome_in(&mut runtime, "K = Other\n[n, Item.length, Other.length]"),
        Ok(json!([2, 1, 1]))
    );
}

#[test]
fn arguments_are_evaluated_once_in_order_after_the_receiver() {
    let setup = "class Item(...rest): pass\ntrail = []\ndef note(tag, value):\n  trail.push(tag)\n  return value\ndef pick(tag):\n  trail.push(tag)\n  return Item\n";
    for (call, expected) in [
        (
            "o = pick(\"receiver\").from(note(\"source\", {sku: 1}), note(\"extra\", 2), note(\"more\", 3))\n[trail, o.sku, o.id, Item.length]",
            json!([["receiver", "source", "extra", "more"], 1, "obj:0", 1]),
        ),
        (
            "o = Item.from(note(\"source\", {sku: 1}), note(\"extra\", 2))\n[trail, o.id, Item.length]",
            json!([["source", "extra"], "o", 1]),
        ),
    ] {
        assert_eq!(outcome(&format!("{setup}{call}")), Ok(expected), "{call}");
    }
    let line = setup.lines().count() + 1;
    for (call, kind, message) in [
        (
            "Missing.from(missing)",
            ErrorKind::Reference,
            "Missing is not defined",
        ),
        (
            "pick(missing).from(also)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Item.from(missing, also)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Item.from({sku: 1}, missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Item.from(5, missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Item.from({\"a b\": 1}, missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Item.from({rest: 1}, missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Item.from({value: 1}, missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Item.from({rest: missing})",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Item(rest=missing)",
            ErrorKind::Type,
            "Rest parameter 'rest' cannot be a named constructor argument for Item",
        ),
        (
            "Item.from(note(\"source\", {rest: 1}), note(\"extra\", 2))",
            ErrorKind::Type,
            "Rest parameter 'rest' cannot be a named constructor argument for Item",
        ),
        (
            "Item.from(note(\"source\", 5), note(\"extra\", 2))",
            ErrorKind::Type,
            "from expects an object",
        ),
    ] {
        let source = format!("{setup}{call}");
        assert_eq!(failure(&source), raised(kind, message, line), "{call}");
        let mut runtime = Runtime::new();
        runtime.run(setup).unwrap();
        assert!(runtime.run(call).is_err(), "{call}");
        assert_eq!(
            outcome_in(&mut runtime, "[trail, Item.length]"),
            Ok(json!([[], 0])),
            "{call}"
        );
    }
}

#[test]
fn errors_have_their_messages_and_placement() {
    let type_error = ErrorKind::Type;
    for (source, kind, message, line) in [
        (
            "class Item\nItem.from()",
            type_error,
            "from expects an object",
            2,
        ),
        (
            "class Item\nItem.from(null)",
            type_error,
            "from expects an object",
            2,
        ),
        (
            "class Item\nd = {}\nItem.from(d.nope)",
            type_error,
            "from expects an object",
            3,
        ),
        (
            "class Item\nItem.from(1)",
            type_error,
            "from expects an object",
            2,
        ),
        (
            "class Item\nItem.from(\"ab\")",
            type_error,
            "from expects an object",
            2,
        ),
        (
            "class Item\nItem.from(true)",
            type_error,
            "from expects an object",
            2,
        ),
        (
            "class Item\nItem.from([{sku: 1}])",
            type_error,
            "from expects an object",
            2,
        ),
        (
            "class Item\nItem.from(x -> x)",
            type_error,
            "from expects an object",
            2,
        ),
        (
            "class Item\nItem.from(Item)",
            type_error,
            "from expects an object",
            2,
        ),
        (
            "class Item\nx = 1\ny = {}\nItem.from(x, y)",
            type_error,
            "from expects an object",
            4,
        ),
        (
            "class Item\nItem.from({\"first name\": 1})",
            type_error,
            "Cannot use 'first name' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"a.b\": 1})",
            type_error,
            "Cannot use 'a.b' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"7\": 1})",
            type_error,
            "Cannot use '7' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"\": 1})",
            type_error,
            "Cannot use '' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"if\": 1})",
            type_error,
            "Cannot use 'if' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"true\": 1})",
            type_error,
            "Cannot use 'true' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"None\": 1})",
            type_error,
            "Cannot use 'None' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"self\": 1})",
            type_error,
            "Cannot use 'self' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"new\": 1})",
            type_error,
            "Cannot use 'new' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\" sku\": 1})",
            type_error,
            "Cannot use ' sku' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"sku \": 1})",
            type_error,
            "Cannot use 'sku ' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"sku # note\": 1})",
            type_error,
            "Cannot use 'sku # note' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"it's\": 1})",
            type_error,
            "Cannot use 'it's' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"$x\": 1})",
            type_error,
            "Cannot use '$x' as a property",
            2,
        ),
        (
            "class Item\nItem.from({\"émile\": 1})",
            type_error,
            "Cannot use 'émile' as a property",
            2,
        ),
        (
            "class Item\nItem.from({sku: 1, \"x y\": 2, \"z w\": 3})",
            type_error,
            "Cannot use 'x y' as a property",
            2,
        ),
        (
            "class Item(...more)\nItem.from({more: 1})",
            type_error,
            "Rest parameter 'more' cannot be a named constructor argument for Item",
            2,
        ),
        (
            "class Item(...more)\nItem.from({more: 1, \"a b\": 2})",
            type_error,
            "Rest parameter 'more' cannot be a named constructor argument for Item",
            2,
        ),
        (
            "class Item(...more)\nItem.from({\"a b\": 2, more: 1})",
            type_error,
            "Cannot use 'a b' as a property",
            2,
        ),
        (
            "class Item\nItem.from({value: 1})",
            type_error,
            "Cannot use 'value' as a property",
            2,
        ),
        (
            "Missing.from(missing)",
            ErrorKind::Reference,
            "Missing is not defined",
            1,
        ),
        (
            "o = Item.from({sku: 1})\nclass Item",
            ErrorKind::Reference,
            "Item is not defined",
            1,
        ),
        (
            "class Item\nItem.from(missing)",
            ErrorKind::Reference,
            "missing is not defined",
            2,
        ),
        (
            "class Item(sku):\n  if (sku == \"X\"): throw \"bad sku\"\n  this.sku = sku\nItem.from({sku: \"X\"})",
            ErrorKind::Thrown,
            "bad sku",
            4,
        ),
        (
            "class Line\n$Line.code = $Line.sku.toUpperCase()\nLine.from({sku: 7})",
            type_error,
            "number.toUpperCase is not a function",
            3,
        ),
        (
            "class Math\nMath.from({a: 1})",
            type_error,
            "Math.from is not a function",
            2,
        ),
        (
            "xs = [1]\nxs.from(1)",
            type_error,
            "xs.from is not a function",
            2,
        ),
    ] {
        assert_eq!(failure(source), raised(kind, message, line), "{source}");
    }
    for (source, twin) in [
        (
            "class Item(...more)\nItem.from({more: 1})",
            "class Item(...more)\nItem(more=1)",
        ),
        (
            "class Item\nItem.from({value: 1})",
            "class Item\nItem(value=1)",
        ),
        (
            "class Item(sku):\n  if (sku == \"X\"): throw \"bad sku\"\n  this.sku = sku\nItem.from({sku: \"X\"})",
            "class Item(sku):\n  if (sku == \"X\"): throw \"bad sku\"\n  this.sku = sku\nItem(sku=\"X\")",
        ),
        (
            "class Line\n$Line.code = $Line.sku.toUpperCase()\nLine.from({sku: 7})",
            "class Line\n$Line.code = $Line.sku.toUpperCase()\nLine(sku=7)",
        ),
    ] {
        assert_eq!(failure(source), failure(twin), "{source}");
    }
}

#[test]
fn failures_roll_back_the_instance_and_everything_else() {
    for (setup, step, twin, probe) in [
        (
            "class Item\nd = {sku: \"A\"}",
            "o = [Item.from(d), missing]",
            "o = [Item(sku=d.sku), missing]",
            "[Item.length, d]",
        ),
        (
            "class Item\nd = {sku: \"A\"}\ndef make():\n  t = Item.from(d)\n  throw \"no\"",
            "make()",
            "make()",
            "Item.length",
        ),
        (
            "class Item(sku):\n  if (sku == \"X\"): throw \"bad sku\"\n  this.sku = sku\nd = {sku: \"A\"}\nn = Item.from(d).sku",
            "d.sku = \"X\"",
            "d.sku = \"X\"",
            "[n, d.sku, Item.length, Item.map(i -> i.sku)]",
        ),
        (
            "class Line\n$Line.code = $Line.sku.toUpperCase()\nrows = [{sku: \"a\"}, {sku: 7}]",
            "xs = rows.map(r -> Line.from(r))",
            "xs = rows.map(r -> Line(sku=r.sku))",
            "Line.length",
        ),
        (
            "class Item\nd = {sku: \"A\"}",
            "try: o = Item.from({value: 1}) catch: o = error",
            "try: o = Item(value=1) catch: o = error",
            "[o, Item.length]",
        ),
        (
            "class Item\nd = {sku: \"A\"}",
            "r = suppose Item.from(d): Item.length",
            "r = suppose Item(sku=d.sku): Item.length",
            "[r, Item.length]",
        ),
    ] {
        let mut written = Runtime::new();
        let mut spelled = Runtime::new();
        let setup_twin = setup.replace("Item.from(d)", "Item(sku=d.sku)");
        written.run(setup).unwrap();
        spelled.run(&setup_twin).unwrap();
        let before = graph_shape(&written);
        let written_outcome = outcome_in(&mut written, step);
        assert_eq!(written_outcome, outcome_in(&mut spelled, twin), "{step}");
        if written_outcome.is_err() {
            assert_eq!(graph_shape(&written), before, "{step}");
        }
        assert_eq!(
            outcome_in(&mut written, probe),
            outcome_in(&mut spelled, probe),
            "{step}"
        );
    }
}

#[test]
fn a_class_level_rule_gives_each_instance_its_own_and_replaces_it() {
    let mut runtime = Runtime::new();
    for (step, expected) in [
        (
            "class Item\nclass Order\nd = {sku: \"A\", qty: 1}\n$Order.item = Item.from(d)\nItem.length",
            json!(0),
        ),
        (
            "a = Order()\nb = Order()\n[a.item.id, b.item.id, a.item.sku, Item.length, a.item == b.item]",
            json!(["a.item", "b.item", "A", 2, false]),
        ),
        (
            "d.qty = 2\n[a.item.qty, b.item.qty, Item.length, Item.map(i -> i.id)]",
            json!([2, 2, 2, ["a.item", "b.item"]]),
        ),
        (
            "d.qty = 3\nd.qty = 4\nd = {sku: \"B\", qty: 5}\n[a.item.sku, a.item.qty, Item.length]",
            json!(["B", 5, 2]),
        ),
        (
            "c = Order()\n[c.item.id, c.item.qty, Item.length]",
            json!(["c.item", 5, 3]),
        ),
    ] {
        assert_eq!(outcome_in(&mut runtime, step), Ok(expected), "{step}");
    }
    let mut rolled = Runtime::new();
    rolled
        .run("class Item(qty):\n  if (qty > 9): throw \"big\"\n  this.qty = qty\nclass Order\nd = {qty: 2}\n$Order.item = Item.from(d)\no = Order()\np = Order()")
        .unwrap();
    let before = shape_of(&rolled, false, true);
    assert_eq!(
        failure_in(&mut rolled, "d.qty = 50"),
        raised(ErrorKind::Thrown, "big", 1)
    );
    assert_eq!(shape_of(&rolled, false, true), before);
    let mut refiled = Runtime::new();
    refiled
        .run("class Item(c):\n  if (c == 7): throw \"seven\"\n  this.c = c\nd = {code: \"a\"}\nx = d.code.toUpperCase()\ny = d.code.toUpperCase()")
        .unwrap();
    let (exact, unordered) = (graph_shape(&refiled), shape_of(&refiled, false, true));
    assert!(refiled.run("x = Item(c=7)").is_err());
    assert_eq!(shape_of(&refiled, false, true), unordered);
    assert_ne!(graph_shape(&refiled), exact);
    assert_eq!(
        outcome_in(
            &mut rolled,
            "[d.qty, Item.length, Item.map(i -> i.id), o.item.qty, p.item.qty]"
        ),
        Ok(json!([2, 2, ["o.item", "p.item"], 2, 2]))
    );
    let mut ruled = Runtime::new();
    ruled
        .run("class Item\n$Item.code = $Item.sku.toUpperCase()\nclass Order\nd = {sku: \"a\"}\n$Order.item = Item.from(d)\no = Order()")
        .unwrap();
    assert_eq!(
        failure_in(&mut ruled, "d.sku = 7"),
        raised(ErrorKind::Type, "number.toUpperCase is not a function", 1)
    );
    assert_eq!(
        outcome_in(&mut ruled, "[o.item.code, d.sku, Item.length]"),
        Ok(json!(["A", "a", 1]))
    );
    assert_eq!(
        outcome(
            "class Item\nclass Order\nd = {sku: \"A\"}\n$Order.item = Item(sku=d.sku)\nn := Item.length\na = Order()\nb = Order()\nd.sku = \"B\"\n[n, a.item.id, a.item == b.item, Item.length, a.item.sku]"
        ),
        Ok(json!([1, "$Order.item", true, 1, "A"]))
    );
}

#[test]
fn rule_sources_keep_null_entries_and_reject_what_is_not_an_object() {
    for (program, expected) in [
        (
            "class Item\nclass Order\nd = {sku: \"A\", qty: null}\n$Order.item = Item.from(d)\no = Order()\n[o.item, Item.length]",
            json!([{"id": "o.item", "qty": null, "sku": "A"}, 1]),
        ),
        (
            "class Item\nclass Order\n$Order.copy = Item.from($Order)\no = Order(sku=\"A\", qty=null)\n[o.copy, Item.length]",
            json!([{"id": "o.copy", "qty": null, "sku": "A"}, 1]),
        ),
        (
            "class Item\nclass Order\nd = {sku: null, qty: 1}\n$Order.item = Item.from(d)\nxs = [Order()]\nys = [1, Order().item.qty]\n[xs, ys, Item.length]",
            json!([[{"id": "obj:0", "item": {"id": "obj:0.item", "qty": 1, "sku": null}}], [1, 1], 2]),
        ),
        (
            "class Order\nd = {sku: null}\n$Order.q = d.sku\nxs = [Order()]\n[xs, Order.length]",
            json!([[{"id": "obj:0", "q": null}], 1]),
        ),
        (
            "class Item\nclass Order\nd = {sku: \"A\"}\n$Order.item = Item.from(d)\no = Order()\ntry: d = null catch: e = error\n[e, d, o.item.sku, Item.length]",
            json!(["TypeError: from expects an object", {"sku": "A"}, "A", 1]),
        ),
        (
            "class Item\nclass Order\nd = {sku: \"A\"}\n$Order.item = Item.from(d)\nd = null\n[d, Item.length]",
            json!([null, 0]),
        ),
        (
            "class Item\nclass Other\nclass Order\nK = Item\nd = {qty: 2}\n$Order.item = K.from(d)\na = Order()\nb = Order()\nK = Other\n[a.item.id, Item.length, Other.length, Item.map(i -> i.id), Other.map(i -> i.id)]",
            json!(["a.item", 2, 2, ["a.item", "b.item"], ["a.item", "b.item"]]),
        ),
        (
            "class Item\nclass Other\no = Item()\no = Other()\n[Item.length, Other.length, o.id]",
            json!([1, 1, "o"]),
        ),
        (
            "class Item\nclass Order\nd = {qty: 2}\n$Order.item = Item.from(d)\no = Order()\nd.sku = \"A\"\n[o.item, Item.length]",
            json!([{"id": "o.item", "qty": 2}, 1]),
        ),
        (
            "class Item\nclass Order\nd = {qty: 2, sku: \"A\"}\n$Order.item = Item.from(d)\no = Order()\ndelete d.qty\n[o.item, Item.length]",
            json!([{"id": "o.item", "sku": "A"}, 1]),
        ),
        (
            "class Order\nclass Item\no = Order(sku=\"A\")\np = Order(sku=\"B\")\n$Order.copy = Item.from($Order)\n[o.copy.sku, p.copy.sku, Item.length]",
            json!(["A", "B", 2]),
        ),
        (
            "class Order\nclass Item\n$Order.copy = new Item.from($Order)\no = Order(sku=\"A\")\n[o.copy.id, Item.length]",
            json!(["o.copy", 1]),
        ),
    ] {
        assert_eq!(outcome(program), Ok(expected), "{program}");
    }
    assert_eq!(
        failure(
            "class Item\nclass Order\nd = {sku: \"A\"}\n$Order.item = Item.from(d)\no = Order()\nd = null"
        ),
        raised(ErrorKind::Type, "from expects an object", 6)
    );
    for (source, message) in [
        ("d = {value: 1}", "Cannot use 'value' as a property"),
        ("d = 5", "from expects an object"),
    ] {
        let declared = format!("class Item\nclass Order\n{source}\n$Order.item = Item.from(d)");
        assert_eq!(
            failure(&format!("{declared}\no = Order()")),
            raised(ErrorKind::Type, message, 5)
        );
        let mut runtime = Runtime::new();
        runtime.run(&declared).unwrap();
        assert_eq!(
            failure_in(&mut runtime, "o = Order()"),
            raised(ErrorKind::Type, message, 1)
        );
        assert_eq!(
            outcome_in(&mut runtime, "[Order.length, Item.length]"),
            Ok(json!([0, 0]))
        );
    }
    assert_eq!(
        failure(
            "class Item\nclass Order\nd = {value: 1}\n$Order.item = Item(value=d.value)\no = Order()"
        ),
        raised(ErrorKind::Type, "Cannot use 'value' as a property", 4)
    );
}

#[test]
fn a_self_copy_skips_its_own_slot_and_terminates() {
    assert_eq!(outcome(SELF_COPY), Ok(json!([4, "undefined", 1])));
    assert_eq!(outcome(SELF_COPY), outcome(SELF_COPY));
    let mut first = Runtime::new();
    let mut second = Runtime::new();
    first.run(SELF_COPY).unwrap();
    second.run(SELF_COPY).unwrap();
    assert_eq!(graph_shape(&first), graph_shape(&second));
    assert_eq!(steps_needed(SELF_COPY), SELF_COPY_STEPS);
    assert_eq!(
        limited(SELF_COPY, SELF_COPY_STEPS),
        Ok(json!([4, "undefined", 1]))
    );
    assert_eq!(
        limited(SELF_COPY, SELF_COPY_STEPS - 1),
        Err("TypeError: Step limit exceeded (line 6, column 1)".to_string())
    );
    for (program, expected) in [
        (
            "class Order\nclass Item\n$Order.copy = Item.from($Order)\no = Order(sku=\"A\")\no.sku = \"B\"\n[o.copy, Item.length, Item.map(i -> i.id), o]",
            json!([{"id": "o.copy", "sku": "B"}, 1, ["o.copy"], {"copy": {"id": "o.copy", "sku": "B"}, "id": "o", "sku": "B"}]),
        ),
        (
            "class Order\n$Order.copy = {...$Order}\no = Order(sku=\"A\")\no.sku = \"B\"\n[o.copy.sku, typeof o.copy.copy, o.copy.id]",
            json!(["B", "undefined", "o"]),
        ),
        (
            "class Order\nclass Item\no = Order(qty=1)\no.copy = Item.from(o)\no.copy = Item.from(o)\n[o.copy, Item.length]",
            json!([{"id": "o.copy", "qty": 1}, 1]),
        ),
        (
            "class Order\no = Order(qty=1)\no.copy = {...o}\no.copy = {...o}\n[o.copy]",
            json!([{"id": "o", "qty": 1}]),
        ),
        (
            "class Order\nclass Item\no = Order(qty=1)\no.copy = Item.from(o)\no.other = Item.from(o)\n[o.other, Item.length]",
            json!([{"copy": {"id": "o.copy", "qty": 1}, "id": "o.other", "qty": 1}, 2]),
        ),
    ] {
        assert_eq!(outcome(program), Ok(expected), "{program}");
    }
    assert_eq!(
        failure(
            "class Order\nclass Item\n$Order.a = Item.from($Order)\n$Order.b = Item.from($Order)\no = Order(qty=1)\no.qty = 2"
        ),
        raised(ErrorKind::Type, "Circular Dependency", 6)
    );
    assert_eq!(
        failure(
            "class Order\n$Order.a = {...$Order}\n$Order.b = {...$Order}\no = Order(qty=1)\no.qty = 2"
        ),
        raised(ErrorKind::Type, "Circular Dependency", 4)
    );
    let mut indirect = Runtime::new();
    indirect
        .run("class Item\nclass Order\ndef prev(o) => {p: o.item}\n$Order.item = Item.from(prev($Order))\na = Order()")
        .unwrap();
    assert!(
        graph_shape(&indirect)
            .lines()
            .any(|line| line == "a.item [object] [\"prev\"] []")
    );
    let mut accepted = Runtime::new();
    accepted
        .run("class Order\ndef prev(o) => {p: o.n}\n$Order.n = prev($Order).p\na = Order()")
        .unwrap();
    assert!(
        graph_shape(&accepted)
            .lines()
            .any(|line| line == "a.n [property] [\"prev\", \"obj:0.p\"] []")
    );
}

#[test]
fn two_rules_on_one_class_give_the_copy_in_declaration_order() {
    for (rules, first) in [
        (
            "$Order.total = $Order.qty * 2\n$Order.copy = Item.from($Order)",
            json!(2),
        ),
        (
            "$Order.copy = Item.from($Order)\n$Order.total = $Order.qty * 2",
            json!(null),
        ),
    ] {
        for existing in [false, true] {
            let program = if existing {
                format!(
                    "class Order\nclass Item\no = Order(qty=1)\n{rules}\nfirst := o.copy.total\no.qty = 3\n[first, o.copy, Item.length]"
                )
            } else {
                format!(
                    "class Order\nclass Item\n{rules}\no = Order(qty=1)\nfirst := o.copy.total\no.qty = 3\n[first, o.copy, Item.length]"
                )
            };
            assert_eq!(
                outcome(&program),
                Ok(json!([first, {"id": "o.copy", "qty": 3, "total": 6}, 1])),
                "{program}"
            );
        }
    }
}

#[test]
fn calls_parse_render_and_check_as_written() {
    let expression = parse_expression("Item.from(d)").unwrap();
    let Expr::Call { callee, arguments } = &expression else {
        panic!("{expression:?} is a call");
    };
    let Expr::Member { object, property } = callee.as_ref() else {
        panic!("{callee:?} is a member");
    };
    assert_eq!(property, "from");
    assert!(matches!(object.as_ref(), Expr::Identifier(name) if name == "Item"));
    assert!(matches!(arguments.as_slice(), [Expr::Identifier(name)] if name == "d"));
    let mut read_back = 0;
    for (source, twin) in [
        ("o = Item.from(d)", "o = Item(sku=d.sku)"),
        (
            "n = Item.from({sku: \"A\", qty: 2}).qty",
            "n = Item(sku=\"A\", qty=2).qty",
        ),
        (
            "$Order.item = Item.from($Order)",
            "$Order.item = Item(sku=$Order.sku)",
        ),
        ("t = [Item.from(d), 1]", "t = [Item(sku=d.sku), 1]"),
        ("o = new Item.from(d)", "o = new Item(sku=d.sku)"),
        ("o is Item.from(d, 1)", "o is Item(sku=d.sku)"),
        (
            "if Item.from(d).qty > 1: flag = 1",
            "if Item(qty=d.qty).qty > 1: flag = 1",
        ),
        ("Item.from()", "Item()"),
    ] {
        let shown = rendered(source);
        assert!(shown.contains(".from("), "{shown}");
        let reads_back = parse(&shown).ok() == Some(tree(source));
        assert_eq!(
            reads_back,
            parse(&rendered(twin)).ok() == Some(tree(twin)),
            "{source}: {shown}"
        );
        if reads_back {
            read_back += 1;
        }
        assert!(Runtime::check(source).is_ok(), "{source}");
        assert!(
            Runtime::check(&format!("class Item\n{source}\r\n")).is_ok(),
            "{source}"
        );
    }
    assert!(read_back >= 6, "{read_back}");
    for source in [
        "Item.from(",
        "Item.from(d",
        "Item.from(d))",
        "Item.from({a: })",
        "Item.from({a: 1,, b: 2})",
        "Item.from(d,,)",
    ] {
        assert!(Runtime::check(source).is_err(), "{source}");
        assert_eq!(
            Runtime::check(source).unwrap_err().kind(),
            ErrorKind::Syntax,
            "{source}"
        );
    }
}

#[test]
fn deep_nesting_and_recursion_create_what_their_twins_create() {
    on_large_stack(|| {
        for depth in 55..=66 {
            let program = |call: &str| {
                format!(
                    "class Item\ndef f(k) => k == 0 ? {call} : f(k - 1)\n[f({depth}).v, Item.length]"
                )
            };
            assert_eq!(
                outcome(&program("Item.from({v: 0})")),
                outcome(&program("Item(v=0)")),
                "{depth}"
            );
        }
        for depth in [1, 10, 29, 30, 31, 32, 40] {
            let mut written = "0".to_string();
            let mut spelled = "0".to_string();
            for _ in 0..depth {
                written = format!("Item.from({{x: {written}}})");
                spelled = format!("Item(x={spelled})");
            }
            let written_outcome =
                outcome(&format!("class Item\no = {written}\n[o.id, Item.length]"));
            let spelled_outcome =
                outcome(&format!("class Item\no = {spelled}\n[o.id, Item.length]"));
            match (&written_outcome, &spelled_outcome) {
                (Ok(_), Ok(_)) => assert_eq!(written_outcome, spelled_outcome, "{depth}"),
                (Err(written_error), Err(spelled_error)) => {
                    assert!(
                        written_error.starts_with("SyntaxError: Expressions are nested too deeply"),
                        "{written_error}"
                    );
                    assert!(
                        spelled_error.starts_with("SyntaxError: Expressions are nested too deeply"),
                        "{spelled_error}"
                    );
                }
                _ => panic!("{depth}: {written_outcome:?} {spelled_outcome:?}"),
            }
        }
        let mut nested = "{n: 0}".to_string();
        for _ in 0..25 {
            nested = format!("{{n: {nested}}}");
        }
        let program =
            format!("class Item\nd = {nested}\no = CALL\n[o.id, o.n == d.n, Item.length]");
        assert_eq!(
            outcome(&program.replace("CALL", "Item.from(d)")),
            Ok(json!(["o", true, 1]))
        );
        assert_eq!(
            outcome(&program.replace("CALL", "Item.from(d)")),
            outcome(&program.replace("CALL", "Item(n=d.n)"))
        );
    });
}

#[test]
fn the_public_runtime_returns_the_created_instance() {
    let mut runtime = Runtime::new();
    let created = runtime
        .run("class Item(sku): this.sku = sku\nItem.from({sku: \"A\", qty: 2})")
        .unwrap();
    assert!(matches!(created, Value::Object(_)), "{created:?}");
    assert_eq!(
        renumbered(&runtime.serialize_json(&created).unwrap()),
        "{\"id\":\"obj:0\",\"qty\":2.0,\"sku\":\"A\"}"
    );
    assert_eq!(runtime.run("Item.length").unwrap(), Value::Number(1.0));
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-instances-from-object-entries-{label}-{}.nuc",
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
fn files_graphs_checks_and_repl_sessions_create_instances() {
    let file = SourceFile::new("file");
    let program = "class Item(sku): this.sku = sku\nd = {sku: \"A\", qty: 2}\no = CALL\nn = CALL.qty\nd.qty = 5\n[o, n, Item.length, o.qty]";
    let call = "Item.from(d)";
    let twin = "Item(sku=d.sku, qty=d.qty)";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "[object o],5,3,2\n"),
            (
                &["--json"][..],
                "[{\"id\":\"o\",\"qty\":2.0,\"sku\":\"A\"},5.0,3.0,2.0]\n",
            ),
        ] {
            let written = file.run(
                &program.replace("CALL", call).replace('\n', newline),
                options,
            );
            let spelled = file.run(
                &program.replace("CALL", twin).replace('\n', newline),
                options,
            );
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, spelled.stdout, "{options:?}");
            assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
        }
        let checked = file.run(
            &program.replace("CALL", call).replace('\n', newline),
            &["--check"],
        );
        assert!(checked.status.success(), "{checked:?}");
        assert!(checked.stdout.is_empty() && checked.stderr.is_empty());
        let unchecked = file.run(
            &"class Item\nItem.from(5)\n".replace('\n', newline),
            &["--check"],
        );
        assert!(unchecked.status.success(), "{unchecked:?}");
    }
    let standing = "class Item\nd = {qty: 2}\nflag = 0\nif CALL.qty > 1: flag = 1\nd.qty = 3\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(&standing.replace("CALL", "Item.from(d)"), options);
        let spelled = file.run(&standing.replace("CALL", "Item(qty=d.qty)"), options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(spelled.status.success(), "{options:?} {spelled:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(graph.contains("if(Item.from(d).qty>1) [if]"), "{graph}");
        assert_eq!(
            graph,
            String::from_utf8(spelled.stdout)
                .unwrap()
                .replace("Item(qty=d.qty)", "Item.from(d)")
        );
    }
    let failed = file.run("class Item\nItem.from(5)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: from expects an object (line 2, column 1)\n"
    );
    let limit = SELF_COPY_STEPS.to_string();
    let copied = file.run(SELF_COPY, &["--json", "--max-steps", &limit]);
    assert!(copied.status.success(), "{copied:?}");
    assert_eq!(
        String::from_utf8(copied.stdout).unwrap(),
        "[4.0,\"undefined\",1.0]\n"
    );
    let below = (SELF_COPY_STEPS - 1).to_string();
    let stopped = file.run(SELF_COPY, &["--json", "--max-steps", &below]);
    assert!(!stopped.status.success(), "{stopped:?}");
    assert_eq!(
        String::from_utf8(stopped.stderr).unwrap(),
        "TypeError: Step limit exceeded (line 6, column 1)\n"
    );
    let session = "class Item(sku): this.sku = sku\nd = {sku: \"A\", qty: 2}\no = CALL\no.qty\nn = CALL.sku\nd.sku = \"B\"\nn\nItem.length\nVALUE\n.exit\n";
    for (options, shown) in [
        (
            &["--plain"][..],
            "null\n{\"qty\":2.0,\"sku\":\"A\"}\n{\"id\":\"o\",\"qty\":2.0,\"sku\":\"A\"}\n2\nA\nB\nB\n3\n",
        ),
        (
            &["--plain", "--json"][..],
            "null\n{\"qty\":2.0,\"sku\":\"A\"}\n{\"id\":\"o\",\"qty\":2.0,\"sku\":\"A\"}\n2.0\n\"A\"\n\"B\"\n\"B\"\n3.0\n",
        ),
    ] {
        for newline in ["\n", "\r\n"] {
            let written = repl(
                &session
                    .replace("CALL", call)
                    .replace("VALUE", "Item.from({value: 1})")
                    .replace('\n', newline),
                options,
            );
            let spelled = repl(
                &session
                    .replace("CALL", twin)
                    .replace("VALUE", "Item(value=1)")
                    .replace('\n', newline),
                options,
            );
            assert!(written.status.success(), "{options:?} {written:?}");
            assert_eq!(written.stdout, spelled.stdout, "{options:?}");
            assert_eq!(written.stderr, spelled.stderr, "{options:?}");
            assert_eq!(
                String::from_utf8(written.stdout).unwrap(),
                format!("{BANNER}{shown}"),
                "{options:?}"
            );
            assert_eq!(
                String::from_utf8(written.stderr).unwrap(),
                "TypeError: Cannot use 'value' as a property (line 1, column 1)\n",
                "{options:?}"
            );
        }
    }
    for newline in ["\n", "\r\n"] {
        let errors = repl(
            &"class Item\nItem.from(5)\nItem.from({\"first name\": 1})\nItem.length\n.exit\n"
                .replace('\n', newline),
            &["--plain"],
        );
        assert!(errors.status.success(), "{errors:?}");
        assert_eq!(
            String::from_utf8(errors.stdout).unwrap(),
            format!("{BANNER}null\n0\n")
        );
        assert_eq!(
            String::from_utf8(errors.stderr).unwrap(),
            "TypeError: from expects an object (line 1, column 1)\nTypeError: Cannot use 'first name' as a property (line 1, column 1)\n"
        );
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.218.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-218-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(from_calls(&record.code) > 0, "{}", record.id);
        calls += from_calls(&record.code);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        run_checked(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        );
    }
    assert_eq!(calls, SYNTH_CALLS);
}

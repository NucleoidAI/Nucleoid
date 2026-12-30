mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::Arc;
use std::thread;

use nucleoid::graph::NodeKind;
use nucleoid::lang::ast::generator::generate;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, Function, FunctionBody, Stmt, parse};
use nucleoid::nuc::Nuc;
use nucleoid::scope::Scope;
use nucleoid::{CompiledProgram, ErrorKind, Runtime};
use serde::Deserialize;
use serde_json::{Value as Json, json};

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid carries out an event rule once each time its condition turns true",
    "Nucleoid lets the suite of an event rule start another event rule",
    "Nucleoid lets the laws follow each statement of an event rule",
    "Nucleoid undoes the whole change when an event rule throws",
];
const REFERENCE_TITLE: &str = "Nucleoid sends one reminder each time a loan runs late";
const FEATURES_TITLE: &str = "Event rules start a fan once each time a room gets too warm";
const EXAMPLES_TITLE: &str = "Event rules reorder products and write a letter when the debt grows";

const PLACE: &str = "An event rule can stand only at the top level";
const RETURN: &str = "Cannot use 'return' inside an event rule";
const EVERY: &str = "Use all instead of every inside when";
const NAME: &str = "wxyz";
const RULE: &str = "when tally > 99: tally = 0";

const PUMP: &str =
    "pump = false\nvalve = false\nalarms = 0\nwhen pump and not valve: alarms += 1\n";
const WORKSHOP: &str = "idle = true\nwaiting = 0\nstarted = 0\ndone = 0\n";
const TAKE: &str = "when idle and waiting > 0: idle = false; waiting -= 1; started += 1\n";
const FINISH: &str = "when not idle: done += 1; idle = true\n";

type Rows<'a> = &'a [(&'a str, Json)];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn documents() -> [(Vec<common::Case>, Vec<&'static str>); 4] {
    [
        (
            common::cases(include_str!("../nucleoid.spec.md")),
            SPEC_TITLES.to_vec(),
        ),
        (
            common::cases(include_str!("reference.md")),
            vec![REFERENCE_TITLE],
        ),
        (
            common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
            vec![FEATURES_TITLE],
        ),
        (
            common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
            vec![EXAMPLES_TITLE],
        ),
    ]
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn event_rules(source: &str) -> usize {
    tree(source)
        .iter()
        .filter(|statement| matches!(statement, Stmt::When { .. }))
        .count()
}

fn run_checked(case: &common::Case) {
    let assertions = common::assertions::protected_assertions(&tree(&case.source)).len();
    let mut runtime = Runtime::new();
    common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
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
                .map(|(key, value)| (key, integral(value)))
                .collect(),
        ),
        other => other,
    }
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<Json, String> {
    let value = runtime.run(source).map_err(|error| error.to_string())?;
    let text = runtime.serialize_json(&value).unwrap();
    Ok(integral(serde_json::from_str(&text).unwrap()))
}

fn outcome(source: &str) -> Result<Json, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn value_in(runtime: &mut Runtime, source: &str) -> Json {
    outcome_in(runtime, source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn after(source: &str) -> Runtime {
    let mut runtime = Runtime::new();
    value_in(&mut runtime, source);
    runtime
}

fn gives(rows: Rows) {
    for (source, expected) in rows {
        assert_eq!(outcome(source), Ok(expected.clone()), "{source}");
    }
}

fn refusal(source: &str) -> (ErrorKind, String, Option<(usize, usize)>) {
    let error = match parse(source) {
        Err(error) => error,
        Ok(statements) => panic!("{source}: {statements:?}"),
    };
    let place = error.position().map(|place| (place.line, place.column));
    (error.kind(), error.message(), place)
}

fn indented(text: &str) -> String {
    text.lines()
        .map(|line| format!("    {line}\n"))
        .collect::<String>()
}

fn on_a_stack(megabytes: usize, test: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .stack_size(megabytes * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn each_new_case_states_an_event_rule_and_gives_its_result() {
    for (cases, titles) in documents() {
        for title in titles {
            let matching: Vec<&common::Case> =
                cases.iter().filter(|case| case.title == title).collect();
            let [case] = matching[..] else {
                panic!("{title} stands once in its document");
            };
            assert!(event_rules(&case.source) > 0, "{title}");
            assert!(case.expected.is_some(), "{title}");
            run_checked(case);
        }
    }
}

#[test]
fn the_new_cases_keep_their_order_in_the_documents() {
    let title = |title: &str| format!("# {title}\n");
    let claim = |title: &str| format!("**{title}**\n");
    let [first, second, third, fourth] = SPEC_TITLES;
    let documents = [
        (
            include_str!("../nucleoid.spec.md"),
            vec![
                title("Nucleoid rounds the exact value and halves away from zero with toFixed"),
                title(first),
                title(second),
                title(third),
                title(fourth),
                title("Nucleoid computes floating point absolute values with fabs"),
            ],
        ),
        (
            include_str!("reference.md"),
            vec![
                title("Nucleoid shows the speed of a sprint to one decimal with toFixed"),
                title(REFERENCE_TITLE),
                title("Nucleoid initializes properties from constructor parameters"),
            ],
        ),
        (
            include_str!("../FEATURES.md"),
            vec![
                "\n## Reactive fixed-decimal number text\n".to_string(),
                claim(FEATURES_TITLE),
                "\n## Initializing constructor parameters\n".to_string(),
            ],
        ),
        (
            include_str!("../docs/examples.md"),
            vec![
                "\n## Reactive fixed-decimal number text\n".to_string(),
                claim(EXAMPLES_TITLE),
                "\n## Initializing constructor parameters\n".to_string(),
            ],
        ),
    ];
    for (document, texts) in documents {
        let document = document.replace("\r\n", "\n");
        let places: Vec<usize> = texts
            .iter()
            .map(|text| document.find(text).unwrap_or_else(|| panic!("{text}")))
            .collect();
        assert!(places.is_sorted(), "{texts:?} {places:?}");
    }
}

#[test]
fn the_documents_state_event_rules() {
    let (cases, _) = &documents()[1];
    let case = cases
        .iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .unwrap();
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("\n### Event rules\n")
        .expect("the language reference documents the statement");
    let (section, _) = section.split_once("\n### ").unwrap();
    let example = section.split("```").nth(1).unwrap();
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    let flowing = section.replace("\n  ", " ");
    for line in [
        &format!("returns `{}`", case.expected.as_ref().unwrap()),
        &format!("`{REFERENCE_TITLE}`"),
        "[NUC 289](nuc-0289.md)",
        "[event rules](../nucleoid.spec.md#event-rules)",
    ] {
        assert!(flowing.contains(line), "{line}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Event rules\n")
        .expect("the specification states the statement");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for line in [
        first,
        last,
        REFERENCE_TITLE,
        "[NUC 289](docs/nuc-0289.md)",
        "`tests/event_rules.rs`",
    ] {
        assert!(contract.contains(line), "{line}");
    }
    for (document, link) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 289](docs/nuc-0289.md)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 289](nuc-0289.md)",
        ),
        (include_str!("../docs/nucleoid.ebnf"), "whenStmt"),
    ] {
        assert!(document.contains(link), "{link}");
    }
}

#[test]
fn an_event_rule_acts_once_where_a_standing_branch_applies_again() {
    gives(&[
        (
            "class Account\nclass Payment\na = Account(balance=0)\n\
             when $Payment.amount > 0: $Payment.to.balance += $Payment.amount\n\
             p = Payment(to=a, amount=5)\nq = Payment(to=a, amount=7)\na.balance",
            json!(12),
        ),
        (
            "class Account\nclass Payment\na = Account(balance=0)\n\
             when $Payment.amount > 0: $Payment.to.balance += $Payment.amount\n\
             p = Payment(to=a, amount=5)\np.amount = 6\na.balance",
            json!(5),
        ),
        (
            "class Order\nstock = 10\nwhen $Order.paid: stock -= 1\n\
             a = Order(paid=true)\nb = Order(paid=true)\nstock",
            json!(8),
        ),
        (
            "class Order\nlog = []\nwhen $Order.paid: log.push($Order.id)\n\
             a = Order(paid=true)\nb = Order(paid=true)\nlog",
            json!(["a", "b"]),
        ),
        (
            "class Order\nstock = 10\nwhen $Order.paid: stock -= 1\n\
             a = Order(paid=true)\nstock = 20\nstock",
            json!(20),
        ),
        (
            "a = 1\nseen = 0\nwhen a > 5: seen = total\ntotal = a + 1\na = 6\n[seen, total]",
            json!([7, 7]),
        ),
        (
            "class Order\nclass Parcel(this.number)\no = Order(paid=true, number=\"A1\")\n\
             when $Order.paid: Parcel($Order.number)\no.number = \"A2\"\n\
             Parcel.map(p => p.number)",
            json!(["A1"]),
        ),
        (
            "temp = 0\nalerts = 0\nwhen temp > 30: alerts += 1\n\
             temp = 35\ntemp = 36\ntemp = 20\ntemp = 40\nalerts",
            json!(2),
        ),
    ]);
}

fn rises(states: impl Iterator<Item = bool>) -> usize {
    let mut held = false;
    states
        .filter(|&holds| {
            let rose = holds && !held;
            held = holds;
            rose
        })
        .count()
}

fn drawn(bits: usize, count: usize) -> Vec<bool> {
    (0..count).map(|bit| bits >> bit & 1 == 1).collect()
}

#[test]
fn a_suite_is_carried_out_once_for_each_rise_of_its_condition() {
    const COUNT: usize = 5;
    for bits in 0..1 << COUNT {
        let states = drawn(bits, COUNT);
        for stated in 0..=COUNT {
            let mut source = String::from("on = false\nn = 0\n");
            for (index, on) in states.iter().enumerate() {
                if index == stated {
                    source.push_str("when on: n += 1\n");
                }
                source.push_str(&format!("on = {on}\n"));
            }
            if stated == COUNT {
                source.push_str("when on: n += 1\n");
            }
            source.push('n');
            let before = stated.checked_sub(1).map(|last| states[last]);
            let seen = before.into_iter().chain(states[stated..].iter().copied());
            assert_eq!(outcome(&source), Ok(json!(rises(seen))), "{source}");
        }
    }
}

#[test]
fn each_instance_remembers_its_own_rises() {
    const COUNT: usize = 3;
    const RULE: &str = "when $Door.open: log.push($Door.id)\n";
    for bits in 0..1 << (2 * COUNT) {
        let states = drawn(bits, 2 * COUNT);
        let (front, back) = states.split_at(COUNT);
        for early in [true, false] {
            let mut source = String::from("class Door\nlog = []\n");
            if early {
                source.push_str(RULE);
            }
            source.push_str(&format!(
                "a = Door(open={})\nb = Door(open={})\n",
                front[0], back[0]
            ));
            if !early {
                source.push_str(RULE);
            }
            for (first, second) in front.iter().zip(back).skip(1) {
                source.push_str(&format!("a.open = {first}\nb.open = {second}\n"));
            }
            source.push_str("[log.count(id => id == \"a\"), log.count(id => id == \"b\")]");
            let expected = [front, back].map(|states| rises(states.iter().copied()));
            assert_eq!(outcome(&source), Ok(json!(expected)), "{source}");
        }
    }
}

#[test]
fn a_class_rule_stands_for_every_instance_present_and_future() {
    gives(&[
        (
            "class Order\nlog = []\na = Order(paid=true)\nb = Order(paid=false)\n\
             when $Order.paid: log.push($Order.id)\nc = Order(paid=true)\n\
             d = Order(paid=false)\nd.paid = true\nb.paid = true\nlog",
            json!(["a", "c", "d", "b"]),
        ),
        (
            "class Order\nn = 0\nready = false\na = Order(k=1)\nb = Order(k=2)\n\
             when ready: n += $Order.k\nready = true\nn",
            json!(3),
        ),
        (
            "class Animal\nclass Dog extends Animal\nlog = []\n\
             when $Animal.awake: log.push($Animal.id)\n\
             rex = Dog(awake=true)\ntom = Animal(awake=true)\nlog",
            json!(["rex", "tom"]),
        ),
        (
            "class Animal\nclass Dog extends Animal\nlog = []\n\
             when $Dog.awake: log.push($Dog.id)\n\
             rex = Dog(awake=true)\ntom = Animal(awake=true)\nlog",
            json!(["rex"]),
        ),
        (
            "class Order\nn = 0\na = Order(paid=true)\nwhen $Order.paid: n += 1\n\
             a = Order(paid=true)\nn",
            json!(2),
        ),
        (
            "class Order\ntotal = 0\nlimit = 5\no = Order()\np = Order()\n\
             when $Order.id == \"o\" and limit > 7: total += 1\n\
             when $Order.id == \"p\" and limit > 7: total += 10\n\
             delete o\nlimit = 8\ntotal",
            json!(10),
        ),
        (
            "class Order\nn = 0\na = Order()\nb = Order()\ngo = false\n\
             when go and $Order.id == \"a\": delete b; n += 1\n\
             when go and $Order.id == \"b\": n += 100\ngo = true\nn",
            json!(1),
        ),
        (
            "class Token\ngo = false\nt = Token()\nn = 0\n\
             when go and $Token.id == \"t\": delete t; n += 1\ngo = true\n[n, Token.length]",
            json!([1, 0]),
        ),
        (
            "class Order\nn = 0\nwhen $Order.paid: n += 1\nclass Order\nOrder(paid=true)\nn",
            json!(1),
        ),
        (
            "class Animal\nclass Dog extends Animal\nnight = false\nn = 0\n\
             when night: $Animal.fed = true; n += 1\nrex = Dog()\ntom = Dog()\ndelete rex\n\
             night = true\n[n, tom.fed]",
            json!([1, true]),
        ),
    ]);
    for rule in ["when $Order.paid: n = 1", "when go: $Order.n = 1"] {
        assert_eq!(
            outcome(&format!("go = true\n{rule}")),
            Err("ReferenceError: Order is not defined (line 2, column 1)".to_string())
        );
    }
}

#[test]
fn an_instance_made_anew_in_one_change_starts_its_rule_once() {
    let model = "class Order\nn = 0\no = Order()\nwhen $Order.paid: n += 1\ngo = false\n";
    let anew = "o.paid = true; delete o.paid; delete o; o = Order";
    for rule in ["when", "if"] {
        for (properties, paid) in [("(paid=true)", 1), ("()", 0)] {
            let source = format!("{model}{rule} go: {anew}{properties}\ngo = true\nn");
            assert_eq!(outcome(&source), Ok(json!(paid)), "{source}");
        }
    }
    let held = "class Part\nclass Machine\nn = 0\nm = Machine()\nm.part = Part()\n\
                when $Part.ready: n += 1\ngo = false\n";
    for rule in ["when", "if"] {
        for (change, ready) in [
            ("m.part.ready = true; m.part = Part(ready=true)", 1),
            ("m.part.ready = true; m.part = Part()", 0),
            ("m.part = Part(ready=true); m.part = Part(ready=true)", 1),
        ] {
            let source = format!("{held}{rule} go: {change}\ngo = true\nn");
            assert_eq!(outcome(&source), Ok(json!(ready)), "{source}");
        }
    }
    let keys = |source: &str| -> Vec<String> {
        after(source)
            .graph
            .nodes()
            .filter(|node| node.kind == NodeKind::When)
            .map(|node| node.key.to_string())
            .collect()
    };
    assert_eq!(keys(model), ["when($Order.paid)@o"]);
    assert_eq!(keys(&format!("{model}delete o")), Vec::<String>::new());
    assert_eq!(
        keys(&format!("{model}delete o\no = Order()\no = Order()")),
        ["when($Order.paid)@o"]
    );
}

#[test]
fn a_fact_starts_a_suite_exactly_when_if_takes_its_branch() {
    let mut taken = [0; 2];
    for value in [
        "true", "false", "null", "0", "1", "-1", "0.5", "\"\"", "\"a\"", "\"0\"", "[]", "[0]",
        "{a: 0}", "x => x", "0 / 0",
    ] {
        let program = |rule: &str| format!("fact = null\nn = 0\n{rule}\nfact = {value}\nn");
        let event = outcome(&program("when fact: n = 1"));
        assert_eq!(event, outcome(&program("if fact: n := 1")), "{value}");
        taken[usize::from(event == Ok(json!(1)))] += 1;
    }
    assert!(taken.iter().all(|&count| count > 3), "{taken:?}");
}

fn follow(setup: &str, condition: &str, changes: &[&str]) -> Vec<[bool; 2]> {
    let world = |rule: &str| after(&format!("{setup}hit = 0\ntick = 1\n{rule}"));
    let mut law = world(&format!("if tick and ({condition}): hit := 1"));
    let mut event = world(&format!("when {condition}: hit = 1"));
    let mut held = false;
    let mut steps = Vec::new();
    for change in ["tick"].iter().chain(changes) {
        let applied = outcome_in(&mut law, change);
        assert_eq!(
            outcome_in(&mut event, change),
            applied,
            "{setup}{condition} / {change}"
        );
        if applied.is_err() {
            break;
        }
        let holds = value_in(&mut law, "hit := 0\ntick += 1\nhit") == json!(1);
        let acts = value_in(&mut event, "acts := hit\nhit := 0\nacts") == json!(1);
        assert_eq!(acts, holds && !held, "{setup}{condition} / {change}");
        steps.push([held, holds]);
        held = holds;
    }
    steps
}

#[test]
fn a_condition_holds_exactly_when_if_takes_its_branch() {
    let mut seen = Vec::new();
    for value in ["0", "4"] {
        for condition in [
            "temp",
            "not temp",
            "temp > 3",
            "temp < 3",
            "temp >= 0",
            "temp == null",
            "temp != null",
            "temp is null",
            "(temp ?? 5) > 4",
            "not (temp > 3)",
            "temp > 3 or ready",
            "temp > 3 and ready",
            "temp in [4, 5]",
            "[temp].length == 1",
            "temp == temp@first",
        ] {
            let setup = format!("ready = true\ntemp = {value}\n");
            for changes in [
                &["delete temp", "temp = 4", "temp = 0"][..],
                &["temp = 5", "delete temp", "temp = 5"],
            ] {
                seen.extend(follow(&setup, condition, changes));
            }
        }
        for condition in [
            "$Door.temp",
            "not $Door.temp",
            "$Door.temp > 3",
            "$Door.temp < limit",
            "$Door.temp == null",
            "not $Door.wind",
            "$Door.temp > 3 or limit",
            "not limit",
            "$Door.id == \"d\" and not limit",
        ] {
            let setup = format!("class Door\nlimit = 9\nd = Door(temp={value})\n");
            for changes in [
                ["delete d.temp", "d.temp = 5", "limit = 0", "limit = 9"],
                ["delete limit", "d.temp = 0", "limit = 9", "delete d.temp"],
            ] {
                seen.extend(follow(&setup, condition, &changes));
            }
        }
    }
    for states in [[false, false], [false, true], [true, false], [true, true]] {
        let count = seen.iter().filter(|&&pair| pair == states).count();
        assert!(count > 3, "{states:?} {count}");
    }
}

#[test]
fn an_undefined_name_in_a_condition_raises_as_after_if() {
    for condition in [
        "missing > 5",
        "missing",
        "not missing",
        "true and missing",
        "missing.size > 1",
    ] {
        let event = outcome(&format!("n = 0\nwhen {condition}: n = 1"));
        assert_eq!(
            event,
            Err("ReferenceError: missing is not defined (line 2, column 1)".to_string()),
            "{condition}"
        );
        assert_eq!(event, outcome(&format!("n = 0\nif {condition}: n := 1")));
    }
    gives(&[
        (
            "door = {open: false}\nn = 0\nwhen not door.lock: n += 1\nn",
            json!(1),
        ),
        (
            "class Door\nd = Door()\nn = 0\nwhen not d.open: n += 1\nn",
            json!(1),
        ),
        (
            "class Door\nd = Door()\nn = 0\nwhen not $Door.open: n += 1\nd.open = false\nn",
            json!(1),
        ),
    ]);
}

#[test]
fn a_condition_reads_whatever_an_if_condition_reads() {
    gives(&[
        (
            "limit = 10\nx = 0\nn = 0\nwhen x > limit.value: n += 1\nlimit = 100\nx = 11\nn",
            json!(1),
        ),
        (
            "x = 1\nn = 0\nwhen x > x@0: n += 1\nx = 5\nx = 6\nx = 1\nx = 2\nn",
            json!(2),
        ),
        (
            "temp = 10\nrises = 0\nwhen temp > temp@previous: rises += 1\n\
             temp = 20\ntemp = 30\ntemp = 5\ntemp = 6\nrises",
            json!(2),
        ),
        (
            "temp = 10\nn = 0\nwhen temp != temp@first: n += 1\ntemp = 20\ntemp = 30\nn",
            json!(1),
        ),
        (
            "xs = []\nn = 0\nwhen xs.length > 0: n += 1\n\
             xs.push(1)\nxs.push(2)\nxs.pop()\nxs.pop()\nxs.push(3)\nn",
            json!(2),
        ),
        (
            "door = {open: false}\nn = 0\nwhen door.open: n += 1\n\
             door.open = true\ndoor.open = false\ndoor.open = true\nn",
            json!(2),
        ),
        (
            "def hot(t): return t > 30\ntemp = 0\nn = 0\nwhen hot(temp): n += 1\n\
             temp = 35\ntemp = 36\nn",
            json!(1),
        ),
        (
            "def hot(t): return t > 30\ntemp = 20\nn = 0\nwhen hot(temp): n += 1\n\
             def hot(t): return t > 10\nn",
            json!(1),
        ),
        (
            "class Order\nn = 0\nwhen Order.length > 1: n += 1\nOrder()\nOrder()\nOrder()\nn",
            json!(1),
        ),
        (
            "class Door\nd = Door()\nn = 0\nwhen Door.length == 0: n += 1\ndelete d\nn",
            json!(1),
        ),
        (
            "class Order\nlog = []\na = Order(paid=true)\nb = Order(paid=false)\n\
             when all Order.paid: log.push($Order.id)\nb.paid = true\nlog",
            json!(["a", "b"]),
        ),
        (
            "class Order\nn = 0\na = Order(paid=true)\nb = Order(paid=false)\n\
             when all o in Order: o.paid: n += 1\nbefore = n.value\nb.paid = true\n[before, n]",
            json!([0, 1]),
        ),
        (
            "class Order\nn = 0\nwhen all o in Order: o.paid: n += 1\nn",
            json!(1),
        ),
        (
            "class Order\nn = 0\nwhen Order.length > 0 and all o in Order: o.paid: n += 1\n\
             before = n.value\nOrder(paid=true)\n[before, n]",
            json!([0, 1]),
        ),
    ]);
}

#[test]
fn a_condition_may_call_a_function_that_changes_facts() {
    let model = "base = 1\nold = 5\nx = 0\nn = 0\n";
    for (body, condition, seen) in [("x > 3", "high()", 11), ("true", "x > 3 and high()", 2)] {
        let high = format!("def high():\n    seen = base + 1\n    return {body}\n");
        for rule in ["when CONDITION: n += 1", "if CONDITION: n := 1"] {
            let rule = rule.replace("CONDITION", condition);
            for change in ["x = 5", "repeat 1: x = 5"] {
                let source = format!("{model}{high}{rule}\n{change}\nx = 0\nbase = 10\n[n, seen]");
                assert_eq!(outcome(&source), Ok(json!([1, seen])), "{source}");
            }
        }
    }
    let high = "class Order\no = Order(open=true)\n\
                def high(v):\n    limit = v + base\n    if v > base: old := v\n    \
                return x > limit\n";
    for rule in [
        "when high(2): n += 1",
        "when $Order.open and high(2): n += 1",
        "if high(2): n := 1",
        "if $Order.open and high(2): n := 1",
    ] {
        let source = format!("{model}{high}{rule}\nx = 5\nbase = 2\nbase = 1\n[n, limit, old]");
        assert_eq!(outcome(&source), Ok(json!([1, 3, 2])), "{source}");
    }
    let clean = "def clean():\n    delete old\n    return true\n";
    for rule in [
        "when x > 3 and clean(): n += 1",
        "if x > 3 and clean(): n := 1",
    ] {
        let mut runtime = after(&format!("{model}{clean}{rule}"));
        assert_eq!(value_in(&mut runtime, "old"), json!(5));
        assert_eq!(
            outcome_in(&mut runtime, "x = 5\nold"),
            Err("ReferenceError: old is not defined (line 2, column 1)".to_string())
        );
        assert_eq!(value_in(&mut runtime, "[x, n]"), json!([0, 0]));
        assert_eq!(value_in(&mut runtime, "x = 5\n[x, n]"), json!([5, 1]));
    }
}

#[test]
fn no_condition_sees_a_fact_that_a_law_is_about_to_correct() {
    let law = "b = not a\n";
    for (before, behind) in [(law, ""), ("", law)] {
        let source = format!(
            "a = false\nb = true\nn = 0\n{before}when a and b: n += 1\n{behind}a = true\n\
             [n, a, b]"
        );
        assert_eq!(outcome(&source), Ok(json!([0, true, false])), "{source}");
    }
    gives(&[
        (
            "x = 1\nleft = x * 2\nright = x + x\nn = 0\nwhen left != right: n += 1\n\
             x = 5\nx = 7\nn",
            json!(0),
        ),
        (
            "class Item\n$Item.gross = $Item.net * 2\nseen = []\n\
             when $Item.net > 5: seen.push([$Item.name, $Item.gross])\n\
             Item(net=6, name=\"b\")\nseen",
            json!([["b", 12]]),
        ),
        (
            "class Item(net):\n    this.net = net\n    this.next = net + 1\nseen = []\n\
             when $Item.net > 5: seen.push([$Item.net, $Item.next])\nItem(6)\nseen",
            json!([[6, 7]]),
        ),
        (
            "x = 0\ny = 1\ndouble = y * 2\nseen = 0\nwhen x > 0: y = 6; seen = double\n\
             x = 1\n[y, seen]",
            json!([6, 12]),
        ),
        (
            "class Item\n$Item.gross = $Item.net * 2\nseen = 0\ni = Item(net=1)\n\
             when $Item.ready: $Item.net = 4; seen = $Item.gross\ni.ready = true\nseen",
            json!(8),
        ),
    ]);
}

#[test]
fn event_rules_act_after_each_statement_and_together_makes_one_change() {
    let rows = [
        (
            "def start():\n    pump = true\n    valve = true\nstart()\n",
            1,
        ),
        (
            "def start():\n    together:\n        pump = true\n        valve = true\nstart()\n",
            0,
        ),
        (
            "class Plant:\n    def start():\n        pump := true\n        valve := true\n\
             plant = Plant()\nplant.start()\n",
            1,
        ),
        ("repeat 1:\n    pump = true\n    valve = true\n", 1),
        (
            "repeat 1:\n    together:\n        pump = true\n        valve = true\n",
            0,
        ),
        (
            "try:\n    pump = true\n    valve = true\ncatch e: pass\n",
            1,
        ),
        ("pump, valve = [true, true]\n", 1),
        ("together:\n    pump, valve = [true, true]\n", 0),
        ("solve pump in [true], valve in [true]: pump and valve\n", 0),
    ];
    for (change, alarms) in rows {
        let source = format!("{PUMP}{change}[pump, valve, alarms]");
        assert_eq!(
            outcome(&source),
            Ok(json!([true, true, alarms])),
            "{source}"
        );
    }
    gives(&[
        (
            "x = 0\nn = 0\nwhen x > 0: n += 1\nrepeat 3 as i:\n    x = i + 1\n    x = 0\nn",
            json!(3),
        ),
        (
            "x = 0\nn = 0\nwhen x > 0: n += 1\ndef poke():\n    x := 1\n    x := 0\n\
             poke()\npoke()\nn",
            json!(2),
        ),
        (
            "class Door\nn = 0\nwhen $Door.open and not $Door.locked: n += 1\n\
             Door(open=true, locked=true)\nn",
            json!(0),
        ),
        (
            "class Door\na = Door()\nb = Door()\nn = 0\n\
             when Door.filter(d => d.open).length == 1: n += 1\n$Door.open = true\nn",
            json!(0),
        ),
        (
            "class Door\na = Door()\nb = Door()\nn = 0\n\
             when Door.filter(d => d.open).length == 1: n += 1\na.open = true\n\
             b.open = true\nn",
            json!(1),
        ),
    ]);
}

#[test]
fn an_expression_belongs_to_its_statement() {
    gives(&[
        (
            "class Door\nwhen $Door.locked: $Door.open = false\n[Door(locked=true).open]",
            json!([null]),
        ),
        (
            "class Door\nwhen $Door.locked: $Door.open = false\nd = Door(locked=true)\n[d.open]",
            json!([false]),
        ),
        (
            "xs = [1, 2]\nn = 0\nwhen xs.length > 2: n += 1\ny := [xs.push(3), n]\n[y, n]",
            json!([[3, 0], 1]),
        ),
        (
            "x = 0\nn = 0\nwhen x > 0: n += 1\ndef put(v):\n    x := v\n    return n\n\
             y = put(1)\n[y, n]",
            json!([1, 1]),
        ),
    ]);
}

#[test]
fn an_if_or_a_block_that_stands_as_a_rule_is_one_change() {
    let both = "pump = true; valve = true";
    let rules = [
        format!("if start: {both}\n"),
        format!("if not start: pass else: {both}\n"),
        "if start:\n    pump = true\n    valve = true\n".to_string(),
        "if start:\n    if pump is false:\n        pump = true\n        valve = true\n".to_string(),
        "if start:\n    repeat 1:\n        pump := true\n        valve := true\n".to_string(),
        "{ pump = start; valve = start }\n".to_string(),
        format!("try:\n    if start: {both}\ncatch e: pass\n"),
        format!("def go():\n    if start: {both}\ngo()\n"),
    ];
    for rule in &rules {
        for source in [
            format!("{PUMP}start = true\n{rule}[pump, valve, alarms]"),
            format!("{PUMP}start = false\n{rule}start = true\n[pump, valve, alarms]"),
        ] {
            assert_eq!(outcome(&source), Ok(json!([true, true, 0])), "{source}");
        }
    }
    let actions = [
        format!("repeat 1:\n    if start: {both}\n"),
        format!("def go():\n    if start: {both}\nrepeat 1: go()\n"),
        "repeat 1:\n    { pump = true; valve = true }\n".to_string(),
    ];
    for action in &actions {
        let source = format!("{PUMP}start = true\n{action}[pump, valve, alarms]");
        assert_eq!(outcome(&source), Ok(json!([true, true, 1])), "{source}");
    }
    let suite = format!("{PUMP}start = false\nwhen start: {both}\nstart = true\nalarms");
    assert_eq!(outcome(&suite), Ok(json!(0)));
    gives(&[(
        "class Room\nhall = Room()\nalarms = 0\n\
         when $Room.pump and not $Room.valve: alarms += 1\n\
         if $Room.start: $Room.pump = true; $Room.valve = true\nhall.start = true\n\
         lift = Room(start=true)\n[alarms, hall.valve, lift.valve]",
        json!([0, true, true]),
    )]);
}

#[test]
fn rules_act_in_the_order_in_which_they_were_stated() {
    gives(&[
        (
            "log = []\nx = 0\nwhen x > 1: log.push(\"first\")\nwhen x > 0: log.push(\"second\")\n\
             x = 5\nlog",
            json!(["first", "second"]),
        ),
        (
            "log = []\nx = 0\nwhen x > 0: log.push(\"first\")\nwhen x > 1: log.push(\"second\")\n\
             x = 5\nlog",
            json!(["first", "second"]),
        ),
        (
            "log = []\nx = 0\nwhen x > 1: log.push(\"first\")\nwhen x > 0: log.push(\"second\")\n\
             when x > 1: log.push(\"restated\")\nx = 5\nlog",
            json!(["second", "restated"]),
        ),
        (
            "class Order\nlog = []\ngo = false\na = Order()\nwhen go: log.push($Order.id)\n\
             when go and true: log.push(\"plain\")\nb = Order()\ngo = true\nlog",
            json!(["a", "plain", "b"]),
        ),
        (
            "class Order\nlog = []\ngo = false\na = Order()\nb = Order()\n\
             when go: log.push($Order.id)\nwhen go and true: log.push(\"plain\")\n\
             when go: log.push($Order.id + \"!\")\ngo = true\nlog",
            json!(["plain", "a!", "b!"]),
        ),
        (
            "stock = 1\na = 0\nb = 0\nwant = false\nwhen want and stock > 0: stock -= 1; a += 1\n\
             when stock > 0 and want: stock -= 1; b += 1\nwant = true\n[a, b]",
            json!([1, 0]),
        ),
        (
            "stock = 2\na = 0\nb = 0\nwant = false\nwhen want and stock > 0: stock -= 1; a += 1\n\
             when stock > 0 and want: stock -= 1; b += 1\nwant = true\n[a, b]",
            json!([1, 1]),
        ),
    ]);
}

#[test]
fn a_suite_can_start_other_rules_and_its_own_again() {
    for rules in [format!("{TAKE}{FINISH}"), format!("{FINISH}{TAKE}")] {
        let source = format!("{WORKSHOP}{rules}waiting = 3\n[started, done, waiting, idle]");
        assert_eq!(outcome(&source), Ok(json!([3, 3, 0, true])), "{source}");
    }
    gives(&[
        (
            "a = 0\nb = 0\nc = 0\nwhen b > 0: c += 1\nwhen a > 0: b += 1\na = 1\n[a, b, c]",
            json!([1, 1, 1]),
        ),
        (
            "class Tile\nc = Tile()\nb = Tile(next=c)\na = Tile(next=b)\n\
             when $Tile.down and $Tile.next: $Tile.next.down = true\na.down = true\n\
             [b.down, c.down]",
            json!([true, true]),
        ),
        (
            "class Cell(this.k)\nwhen $Cell.k < 5: Cell($Cell.k + 1)\nCell(1)\nCell.length",
            json!(5),
        ),
        (
            "debt = 0\nn = 0\nwhen debt > 100: debt += 5; n += 1\ndebt = 200\ndebt = 300\n\
             [debt, n]",
            json!([300, 1]),
        ),
        (
            "debt = 0\nn = 0\nwhen debt > 100: debt -= 90; n += 1\ndebt = 150\ndebt = 160\n\
             [debt, n]",
            json!([70, 2]),
        ),
        (
            "debt = 0\nn = 0\nwhen debt > 100: debt -= 90; n += 1\ndebt = 250\n[debt, n]",
            json!([160, 1]),
        ),
    ]);
}

#[test]
fn a_suite_that_uses_up_a_shared_fact_settles_its_instance() {
    let shop = |settled: &str| {
        format!(
            "class Order\nstock = 1\nsold = []\n\
             when $Order.wanted and stock > 0: stock -= 1; sold.push($Order.id){settled}\n\
             a = Order(wanted=true)\nb = Order(wanted=true)\nstock += 1\nsold"
        )
    };
    assert_eq!(outcome(&shop("")), Ok(json!(["a", "a"])));
    assert_eq!(
        outcome(&shop("; $Order.wanted = false")),
        Ok(json!(["a", "b"]))
    );
}

#[test]
fn each_statement_of_a_suite_acts_as_in_a_loop_body() {
    let rows = [
        ("a = 1", "b = a", "a = 2\nb", json!(1)),
        ("a = 1\nb = a + 1", "b += 5", "a = 10\nb", json!(11)),
        ("a = 1\nb = a + 1", "b := 7", "a = 10\nb", json!(11)),
        (
            "a = null\nb = 1",
            "a ??:= 4\nb &&:= 9",
            "[a, b]",
            json!([4, 9]),
        ),
        ("a = 2", "a *= 5\na -= 1", "a", json!(9)),
        ("", "p, q = [1, 2]", "[p, q]", json!([1, 2])),
        ("o = {p: 1, q: 2}", "{p, q} = o", "[p, q]", json!([1, 2])),
        (
            "a = 1\nb = 2",
            "together:\n    a = b\n    b = a",
            "[a, b]",
            json!([2, 1]),
        ),
        (
            "class Job(this.k)",
            "Job(1)\nj = Job(2)",
            "Job.map(v => v.k)",
            json!([1, 2]),
        ),
        (
            "class Job(this.k)\nj = Job(1)",
            "j.k = 4\nj.more = 5",
            "[j.k, j.more]",
            json!([4, 5]),
        ),
        ("class Job\nj = Job()", "delete j", "Job.length", json!(0)),
        (
            "class Job(this.k)\nj = Job(1)",
            "delete j.k",
            "j.k",
            json!(null),
        ),
        ("xs = []", "xs.push(1)\nxs.push(2)", "xs", json!([1, 2])),
        ("", "enum Color: red, green", "Color.red", json!("red")),
        (
            "",
            "def twice(n): return n * 2\ny = twice(4)",
            "y",
            json!(8),
        ),
        ("", "class Tool(this.k)\nt = Tool(3)", "t.k", json!(3)),
        ("a = 1", "f = v => v + a", "a = 10\nf(1)", json!(11)),
        ("x = 1\nn = 0", "if x > 3: n := n + 1", "x = 5\nn", json!(0)),
        (
            "a = 1\nb = 0",
            "if a > 3: b = 1\nelse if a > 0: b = 2\nelse: b = 3",
            "a = 5\nb",
            json!(2),
        ),
        ("a = 1\nb = 0", "{ b = a + 1 }", "a = 5\nb", json!(2)),
        ("n = 0", "for i in [1, 2]:\n    n = i", "n", json!(0)),
        (
            "class Room(this.temp)\nRoom(10)\nRoom(20)\na = 0",
            "for room in Room: a += room.temp",
            "a",
            json!(30),
        ),
        (
            "ages = {ann: 3, bob: 4}\ntotal = 0",
            "for name, age in ages: total += age",
            "total",
            json!(7),
        ),
        (
            "n = 0",
            "while n < 3: n += 1\nrepeat 2: n += 1\nrepeat:\n    n += 1\nuntil n > 6",
            "n",
            json!(7),
        ),
        ("n = 0", "repeat 3 as i: n += i", "n", json!(3)),
        ("n = 0", "defer:\n    n += 10\nn += 1", "n", json!(11)),
        (
            "n = 0",
            "try: throw \"a\"\ncatch e: n += 1\nfinally: n += 10",
            "n",
            json!(11),
        ),
        (
            "y = 0",
            "solve y in [0, 1, 2, 3]: y * 2 == 6",
            "y",
            json!(3),
        ),
        (
            "y = 0",
            "maximize y in [0, 1, 2]: y * 2 - y * y",
            "y",
            json!(1),
        ),
        ("y = 0", "minimize y in [3, 2, 4]: y", "y", json!(2)),
        (
            "y = 0",
            "seen = suppose:\n    y = 5\n    y",
            "[seen, y]",
            json!([5, 0]),
        ),
        (
            "n = 0",
            "theorem even: all x in [2, 4]: x % 2 == 0\nn += 1",
            "n",
            json!(1),
        ),
        ("a = 1", "assert(a, 1)\na += 1", "a", json!(2)),
        ("a = 1", "s = f\"a is {a}\"", "a = 2\ns", json!("a is 1")),
        ("a = 1", "a = 2\na = 3", "a@previous", json!(2)),
        ("a = 1", "a + 1\npass", "a", json!(1)),
    ];
    for (setup, suite, query, expected) in rows {
        let suite = indented(suite);
        for source in [
            format!("go = false\n{setup}\nwhen go:\n{suite}go = true\n{query}"),
            format!("{setup}\nwhen true:\n{suite}{query}"),
            format!("{setup}\nrepeat 1:\n{suite}{query}"),
        ] {
            assert_eq!(outcome(&source), Ok(expected.clone()), "{source}");
        }
    }
    for (suite, message) in [
        ("a = missing + 1", "ReferenceError: missing is not defined"),
        ("throw \"no\"", "no"),
        ("t.next.down = true", "ReferenceError: t is not defined"),
    ] {
        let suite = indented(suite);
        let [event, looped] = [
            format!("a = 0\ngo = false\nwhen go:\n{suite}go = true"),
            format!("a = 0\nrepeat 1:\n{suite}"),
        ]
        .map(|source| outcome(&source).unwrap_err());
        let text = |error: &str| error.split(" (line ").next().unwrap().to_string();
        assert_eq!(text(&event), text(&looped));
        assert!(event.starts_with(message), "{event}");
    }
}

#[test]
fn a_suite_of_a_class_rule_names_its_instance() {
    gives(&[
        (
            "class Job\nj = Job(k=2)\ngo = false\nwhen go: $Job.twice = $Job.k * 2\n\
             go = true\nj.k = 5\nj.twice",
            json!(4),
        ),
        (
            "class Room\nlog = []\nhall = Room(temp=35)\n\
             when $Room.temp > 30: .temp -= 3; .double = .temp * 2; log.push($Room.id)\n\
             [hall.temp, hall.double, log]",
            json!([32, 64, ["hall"]]),
        ),
        (
            "class Order\no = Order(k=7)\nwhen $Order.paid: this.closed = true\n\
             o.paid = true\no.closed",
            json!(true),
        ),
        (
            "class Order\nseen = []\no = Order(k=3)\n\
             when $Order.paid: f = v => $Order.k + v; seen.push(f(1))\no.paid = true\nseen",
            json!([4]),
        ),
        (
            "class Order\nclass Item\ni = Item(k=5)\no = Order()\n\
             when $Order.paid: $Order.seen = Item.map(item => item.k)\no.paid = true\no.seen",
            json!([5]),
        ),
        (
            "class Animal\nclass Dog extends Animal\nd = Dog()\ngo = false\n\
             when go: $Animal.x = 1\nwhen go: $Dog.y = 2\ngo = true\n[d.x, d.y]",
            json!([1, 2]),
        ),
        (
            "class Order\na = Order()\nb = Order()\ngo = false\nn = 0\nm = 0\nwhen go: n += 1\n\
             when go: $Order.x = 1; m += 1\ngo = true\n[n, m]",
            json!([1, 2]),
        ),
    ]);
}

#[test]
fn a_rule_depends_only_on_what_its_condition_reads() {
    let mut runtime = after(
        "class Order\nx = 0\ny = 1\nn = 0\nlimit = 5\nwhen x > 0: n = y; limit = n\n\
         o = Order(total=1)\nwhen $Order.total > limit: n += y\nx = 1\no.total = 9",
    );
    let mut rules: Vec<(String, Vec<String>)> = runtime
        .graph
        .nodes()
        .filter(|node| node.kind == NodeKind::When)
        .map(|node| {
            let mut reads: Vec<String> =
                node.dependencies.iter().map(ToString::to_string).collect();
            reads.sort();
            (node.key.to_string(), reads)
        })
        .collect();
    rules.sort();
    assert_eq!(
        rules,
        [
            (
                "when($Order.total>limit)@o".to_string(),
                vec!["limit".to_string(), "o.total".to_string()]
            ),
            ("when(x>0)".to_string(), vec!["x".to_string()]),
        ]
    );
    for name in ["n", "y"] {
        let node = runtime
            .graph
            .nodes()
            .find(|node| node.key.as_str() == name)
            .unwrap();
        assert!(node.dependencies.is_empty(), "{node:?}");
        assert!(node.dependents.is_empty(), "{node:?}");
    }
    assert_eq!(value_in(&mut runtime, "y = 100\nn"), json!(2));
    assert_eq!(NodeKind::When.as_str(), "when");
}

#[test]
fn a_statement_does_not_depend_on_what_its_event_rules_read() {
    let model = "class Order\nx = 0\nn = 0\nrate = 2\ncalls = 0\ngap = null\n\
                 when gap or x > Order.length + rate - 2: n = Order.length + rate; m = gap\n\
                 def put(v):\n    calls := calls + 1\n    x := v\n    return v\n";
    for statement in [
        "y = put(1) + 1",
        "y = suppose:\n    x = 1\n    put(1) + 1",
        "if put(1) > 0: y = 2",
    ] {
        let mut runtime = after(&format!("{model}{statement}"));
        assert_eq!(value_in(&mut runtime, "y"), json!(2), "{statement}");
        let calls = value_in(&mut runtime, "calls");
        for change in ["rate = 1", "Order()", "gap = 0"] {
            value_in(&mut runtime, change);
            assert_eq!(
                value_in(&mut runtime, "calls"),
                calls,
                "{statement}, {change}"
            );
        }
        for node in runtime.graph.nodes() {
            if node.kind == NodeKind::When {
                continue;
            }
            let reads: Vec<String> = node.dependencies.iter().map(ToString::to_string).collect();
            for name in ["rate", "gap", "Order"] {
                assert!(!reads.iter().any(|read| read == name), "{node:?}");
            }
            assert_eq!(
                runtime.graph.shape_dependencies(&node.key).count(),
                0,
                "{node:?}"
            );
        }
    }
}

#[test]
fn a_rule_with_the_same_condition_replaces_the_suite_and_keeps_the_memory() {
    gives(&[
        (
            "x = 0\na = 0\nb = 0\nwhen x > 3: a += 1\nwhen x > 3: b += 1\nx = 5\n[a, b]",
            json!([0, 1]),
        ),
        (
            "x = 5\na = 0\nb = 0\nwhen x > 3: a += 1\nwhen x > 3: b += 1\nbefore = b.value\n\
             x = 0\nx = 5\n[a, before, b]",
            json!([1, 0, 1]),
        ),
        (
            "x = 5\nn = 0\nwhen x > 3: pass\nwhen x > 3: n += 1\nbefore = n.value\nx = 0\n\
             x = 5\n[before, n]",
            json!([0, 1]),
        ),
        (
            "x = 0\nn = 0\nwhen x > 3: n += 1\nwhen x > 3: pass\nx = 5\nn",
            json!(0),
        ),
        (
            "class Order\nlog = []\na = Order(paid=true)\nb = Order()\n\
             when $Order.paid: log.push($Order.id)\nwhen $Order.paid: log.push($Order.id + \"!\")\n\
             b.paid = true\nc = Order(paid=true)\nlog",
            json!(["a", "b!", "c!"]),
        ),
        (
            "limit = 10\nn = 0\nx = 50\nwhen x > limit.value: n += 1\nlimit = 100\n\
             when x > limit.value: n += 1\nx = 0\nx = 60\nbefore = n.value\nx = 0\nx = 160\n\
             [before, n]",
            json!([1, 2]),
        ),
        (
            "a = 5\nb = 1\nc = 1\np = 0\nq = 0\nwhen a - (b - c) > 0: p += 1\n\
             when a - b - c > 0: q += 1\n[p, q]",
            json!([1, 1]),
        ),
        (
            "a = 0\nb = 1\nc = 1\nlog = []\nwhen a - (b - c) > 0: log.push(1)\n\
             when a - b - c > 0: log.push(2)\nwhen a - b - c > 0: log.push(3)\n\
             when a - (b - c) > 0: log.push(4)\na = 5\nlog",
            json!([3, 4]),
        ),
        (
            "class Order\na = 0\nb = 1\nc = 1\nlog = []\no = Order()\n\
             when a - (b - c) > 0: log.push($Order.id + \"1\")\n\
             when a - b - c > 0: log.push($Order.id + \"2\")\n\
             when a - b - c > 0: log.push($Order.id + \"3\")\np = Order()\na = 5\nlog",
            json!(["o1", "o3", "p1", "p3"]),
        ),
        (
            "xs = [1, 5]\nn = 0\nm = 0\nwhen xs.some(x => x > 3): n += 1\n\
             when xs.some(x => x > 4): m += 1\n[n, m]",
            json!([1, 1]),
        ),
        (
            "x = 0\nn = 0\nwhen x > 3: n += 1\nif x > 3: n := n + 10\nx = 5\nn",
            json!(11),
        ),
    ]);
}

#[test]
fn an_error_undoes_the_whole_change_with_what_the_rules_remember() {
    gives(&[
        (
            "x = 0\nn = 0\nm = 0\nwhen x > 0: n += 1; throw \"no\"\ntry: x = 1\n\
             catch e: m = e\n[m, x, n]",
            json!(["no", 0, 0]),
        ),
        (
            "x = 0\nn = 0\nbad = true\nwhen x > 0:\n    n += 1\n    if bad: throw \"no\"\n\
             try: x = 1\ncatch e: pass\nbad = false\nx = 1\n[x, n]",
            json!([1, 1]),
        ),
        (
            "x = 5\nn = 0\nwhen x > 3: n += 1\nwhen x == 0: throw \"never zero\"\ntry: x = 0\n\
             catch e: pass\nx = 7\n[x, n]",
            json!([7, 1]),
        ),
        (
            "x = 0\nn = 0\nwhen x > 0: throw \"no\"\ntry: x = 1\ncatch e: n += 1\n\
             finally: n += 10\n[x, n]",
            json!([0, 11]),
        ),
        (
            "x = 0\nn = 0\nwhen x > 0:\n    defer:\n        n += 10\n    throw \"no\"\n\
             try: x = 1\ncatch e: pass\n[x, n]",
            json!([0, 0]),
        ),
        (
            "x = 0\nn = 0\nwhen x > 0:\n    try: throw \"no\"\n    catch e: n += 1\nx = 1\n[x, n]",
            json!([1, 1]),
        ),
        (
            "def check(v):\n    if v > 3: throw \"bad\"\n    return false\nx = 0\nn = 0\n\
             when check(x): n += 1\ntry: x = 5\ncatch e: n = e\n[x, n]",
            json!([0, "bad"]),
        ),
        (
            "class Tile\nn = 0\nwhen $Tile.down: $Tile.next.down = true\nt = Tile()\n\
             try: t.down = true\ncatch e: n = 1\n[t.down, n]",
            json!([null, 1]),
        ),
    ]);
    for (change, message) in [
        ("x = 4", "low"),
        (
            "x = 2",
            "ReferenceError: missing is not defined (line 1, column 1)",
        ),
        ("Item(k=1)", "no item"),
        (
            "def f(p): x := p\nf(2)",
            "ReferenceError: missing is not defined (line 2, column 1)",
        ),
    ] {
        let model = after(
            "class Item\nx = 9\nn = 0\ndouble = x * 2\nwhen x < 5: n += 1\nwhen x == 4: throw \"low\"\n\
             when double == 4: n = missing\nwhen $Item.k: n = 1; throw \"no item\"",
        );
        let mut changed = model.clone();
        let error = outcome_in(&mut changed, change).unwrap_err();
        assert!(error.starts_with(message), "{change}: {error}");
        runtime_equivalence::assert_equivalent(&changed, None, &model, None);
        assert_eq!(value_in(&mut changed, "x = 3\nn"), json!(1), "{change}");
    }
}

#[test]
fn a_rule_that_is_due_acts_after_a_try_in_an_earlier_suite() {
    for (step, kept) in [("pass", 1), ("throw \"no\"", 0)] {
        let model = after(&format!(
            "a = 0\nx = 0\ny = 0\nstrict = true\n\
             when a > 0:\n    try: x += 1; {step}\n    catch e: pass\n\
             when a >= 1: y += 1\nwhen a > 0 and strict: throw \"strict\""
        ));
        let mut changed = model.clone();
        let error = outcome_in(&mut changed, "a = 1").unwrap_err();
        assert!(error.starts_with("strict"), "{step}: {error}");
        runtime_equivalence::assert_equivalent(&changed, None, &model, None);
        assert_eq!(
            value_in(&mut changed, "strict = false\na = 1\na = 2\n[x, y]"),
            json!([kept, 1]),
            "{step}"
        );
    }
}

#[test]
fn a_failed_change_leaves_no_work_behind() {
    let model = after(
        "x = 0\ny = 0\nn = 0\ngo = false\nxs = []\nys = []\n\
         def size(list): return list.length\ncount = size(xs)\n\
         def risky(v):\n    if v == 3: [xs.push(1), missing]\n    return false\n\
         when x == 1: throw \"no\"\nwhen x == 1 and true: n += 1\n\
         when x == 2: [xs.push(1), missing]\nwhen risky(x): pass\nwhen x > 2: n += 10\n\
         when ys.length > 5: pass\nif go: x = 9; throw \"no\"",
    );
    let needed = spent_in(&mut model.clone(), "y = 1\nn");
    for change in [
        "x = 1",
        "x = 2",
        "x = 3",
        "go = true",
        "[ys.push(1), missing]",
    ] {
        let mut failed = model.clone();
        failed.run(change).unwrap_err();
        assert_eq!(spent_in(&mut failed, "y = 1\nn"), needed, "{change}");
        assert_eq!(value_in(&mut failed, "x = 4\nn"), json!(10), "{change}");
    }
}

#[test]
fn a_parameter_of_the_function_that_made_the_change_is_not_visible() {
    assert_eq!(
        outcome("x = 0\nwhen x > 0: z = v + 1\ndef f(v):\n    x := v\nf(4)\nz"),
        Err("ReferenceError: v is not defined (line 5, column 1)".to_string())
    );
}

#[test]
fn rules_that_keep_starting_each_other_are_stopped_by_one_count_for_each_change() {
    let mut runtime = after(
        "on = false\nn = 0\nwhen on: on = false; n += 1\n\
         when not on and n < 17000: on = true",
    );
    assert_eq!(value_in(&mut runtime, "n"), json!(17_000));
    assert_eq!(value_in(&mut runtime, "n := 0\nn"), json!(17_000));
    let settled = runtime.clone();
    let error = runtime.run("echo = on\nn := 0").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "Propagation did not settle");
    runtime_equivalence::assert_equivalent(&runtime, None, &settled, None);
    assert_eq!(value_in(&mut runtime, "n := 16999\nn"), json!(17_000));
}

#[test]
fn conditions_that_keep_changing_each_other_are_stopped_by_the_same_count() {
    for held in ["true", "false"] {
        let mut runtime = after(&format!(
            "class Order\na = 0\nb = 0\n\
             def up(v):\n    a := a + 1\n    return {held}\n\
             def down(v):\n    b := b + 1\n    return {held}\n\
             when $Order.paid and up(b): pass\nwhen $Order.paid and down(a): pass"
        ));
        runtime.set_step_limit(NonZeroU64::new(1_000_000));
        let error = runtime.run("Order(paid=true)").unwrap_err();
        assert_eq!(error.message(), "Propagation did not settle", "{held}");
        assert_eq!(
            value_in(&mut runtime, "[a, b, Order.length]"),
            json!([0, 0, 0])
        );
    }
}

#[test]
fn a_change_counts_its_laws_and_its_tests_together_up_to_the_limit() {
    let (laws, rules, cycles) = (48, 2, 999);
    let (first_item, second_item) = (1, 2);
    let counted = first_item + cycles * 2 * (laws + rules) + second_item;
    let copies = |count: usize, name: &str| -> String {
        (0..count)
            .map(|index| format!("{name}{index} = {name}\n"))
            .collect()
    };
    let model = |undone: usize| {
        after(&format!(
            "class Item\non = false\nbegun = false\nwarm = 0\nn = 0\n{}{}{}\
             when Item.length == 0: pass\n\
             when $Item.ready:\n    on = true\n    try: begun = true; throw \"no\"\n    \
             catch e: pass\n\
             when on: on = false; n += 1; if n == 1: Item()\n\
             when not on and n > 0 and n < {cycles}: on = true",
            copies(laws, "on"),
            copies(undone, "begun"),
            copies(1, "warm"),
        ))
    };
    let undone = 100_000 - counted;
    let change = "warm := 1\nItem(ready=true)\nn";
    assert_eq!(value_in(&mut model(undone), change), json!(cycles));
    let error = model(undone + 1).run(change).unwrap_err();
    assert_eq!(error.message(), "Propagation did not settle");
}

#[test]
fn each_statement_of_a_standing_branch_counts_its_laws_alone_as_before() {
    let laws: String = (0..2_000)
        .map(|index| format!("law{index} = x\n"))
        .collect();
    let changes: Vec<String> = (1..=60).map(|value| format!("x := {value}")).collect();
    let changes = changes.join("; ");
    let source =
        format!("x = 0\nn = 0\ngo = true\n{laws}when x == 60: n += 1\nif go: {changes}\n[law7, n]");
    assert_eq!(outcome(&source), Ok(json!([60, 1])));
}

#[test]
fn a_hypothesis_leaves_the_count_of_the_change_around_it_alone() {
    let laws: String = (0..1_000)
        .map(|index| format!("law{index} = base\n"))
        .collect();
    let source = format!(
        "base = 0\nn = 0\n{laws}when n > 0:\n    repeat 101:\n        suppose:\n            \
         base = 1\n    n = 9\nn = 1\n[n, law7]"
    );
    assert_eq!(outcome(&source), Ok(json!([9, 0])));

    let mut runtime = after(
        "x = 0\nn = 0\non = false\nwhen on:\n    suppose:\n        x = 1\n    on = false\n\
         when not on and n > 0: on = true",
    );
    runtime.set_step_limit(NonZeroU64::new(1_000_000));
    let error = runtime.run("n = 1").unwrap_err();
    assert_eq!(error.message(), "Propagation did not settle");
}

#[test]
fn event_rules_act_in_a_hypothetical_world_and_leave_nothing_behind() {
    let model = "class Order\nstock = 10\npaid = false\nx = 0\nhits = 0\nwhen paid: stock -= 1\n\
                 when $Order.paid: stock -= 1\nwhen x > 3: hits += 1\n";
    let mut runtime = after(model);
    let untouched = runtime.clone();
    for (hypothesis, expected) in [
        ("suppose:\n    paid = true\n    stock", json!(9)),
        ("suppose paid = true: stock", json!(9)),
        (
            "suppose:\n    Order(paid=true)\n    [stock, Order.length]",
            json!([9, 1]),
        ),
        (
            "suppose:\n    paid = true\n    paid = false\n    paid = true\n    stock",
            json!(8),
        ),
        (
            "suppose:\n    x = 5\n    suppose:\n        x = 1\n        x = 6\n        hits",
            json!(2),
        ),
        (
            "suppose:\n    x = 5\n    theorem once: hits == 1\n    hits",
            json!(1),
        ),
    ] {
        assert_eq!(value_in(&mut runtime, hypothesis), expected, "{hypothesis}");
        runtime_equivalence::assert_equivalent(&runtime, None, &untouched, None);
    }
    assert_eq!(
        value_in(&mut runtime, "paid = true\nx = 9\n[stock, hits]"),
        json!([9, 1])
    );
    gives(&[
        (
            "x = 5\nn = 0\nwhen x > 3: n += 1\nseen = suppose:\n    x = 0\n    x = 5\n    n\n\
             first = n.value\nx = 0\nx = 5\n[seen, first, n]",
            json!([2, 1, 2]),
        ),
        (
            "a = 0\nn = 0\nx = 0\nseen = 0\nwhen a > 0: n += 1\nwhen x > 0:\n    \
             seen = suppose:\n        a = 1\n        n\nx = 1\n[seen, n]",
            json!([1, 0]),
        ),
        (
            "x = 0\nhits = 0\nwhen x > 3: hits += 1\nsolve x in [1, 2, 3, 4, 5]: hits == 1\n\
             [x, hits]",
            json!([4, 1]),
        ),
        (
            "x = 0\nhits = 0\nwhen x > 3: hits += 1\ntry: solve x in [1, 5]: hits == 7\n\
             catch e: pass\n[x, hits]",
            json!([0, 0]),
        ),
        (
            "x = 0\ny = 0\nn = 0\nwhen x > 0 and y == 0: n += 1\n\
             solve x in [1, 2], y in [1, 2]: x + y == 4\n[x, y, n]",
            json!([2, 2, 0]),
        ),
        (
            "a = 0\nb = 5\nhits = 0\nwhen a + b == 6: hits += 1\n\
             solve a in [1], b in [6]: hits == 0\n[a, b, hits]",
            json!([1, 6, 0]),
        ),
        (
            "x = 0\nn = 0\nwhen x > 2: n += 10\nmaximize x in [1, 2, 3]: n\n[x, n]",
            json!([3, 10]),
        ),
        (
            "x = 0\nn = 5\nwhen x > 2: n = 1\nminimize x in [1, 2, 3]: n\n[x, n]",
            json!([3, 1]),
        ),
        (
            "class Order(this.total)\nx = 0\nn = 0\ndef total(): return $Order.total\n\
             when x > 0: n += 1\no = Order(4)\nif $Order.total > 3:\n    left = suppose:\n        \
             x = 5\n        [n, total()]\n    $Order.seen = left\n[o.seen, n]",
            json!([[1, 4], 0]),
        ),
        (
            "class Order\no = Order()\nx = 0\ny = 0\nnote = 0\ndef put(v):\n    x := v\n    \
             return v\nwhen x > 0: note = o.missing\nwhen $Order.go:\n    seen = suppose:\n        \
             if put(1) > 0: y = 5\n        y\no.go = true\n[seen, x, y]",
            json!([5, 0, 0]),
        ),
    ]);
}

#[test]
fn undoing_a_change_takes_back_what_the_rules_remember() {
    let model = after(
        "class Order\nx = 0\nn = 0\no = Order()\nwhen x > 3: n += 1\nwhen $Order.paid: n += 10",
    );
    let undone = |input: &str| {
        let mut runtime = model.clone();
        let (_, mut change) = runtime.run_undoable(input).unwrap();
        change.rollback(&mut runtime.state, &mut runtime.graph);
        runtime
    };
    let fire = "x = 5\no.paid = true\nn";
    for input in [
        "x = 5",
        "o.paid = true",
        "o.paid = true\no.paid = false",
        "Order(paid=true)",
        "when x > 3: n += 2",
        "when x < 3: n += 3",
        "when $Order.paid: pass",
        "when $Order.late: n += 4",
    ] {
        let mut runtime = undone(input);
        runtime_equivalence::assert_equivalent(&runtime, None, &model, None);
        assert_eq!(value_in(&mut runtime, fire), json!(11), "{input}");
    }
    assert_eq!(value_in(&mut undone("delete o"), fire), json!(11));
}

#[test]
fn clones_programs_batches_and_facts_keep_the_memory_with_their_world() {
    let rule = CompiledProgram::new("when temp > 30: alerts += 1").unwrap();
    let mut first = after("temp = 0\nalerts = 0");
    first.run_compiled(&rule).unwrap();
    value_in(&mut first, "temp = 40");
    let mut second = first.clone();
    value_in(&mut first, "temp = 0");
    assert_eq!(value_in(&mut first, "temp = 50\nalerts"), json!(2));
    assert_eq!(value_in(&mut second, "temp = 50\nalerts"), json!(1));
    let mut third = after("temp = 40\nalerts = 0");
    third.run_compiled(&rule).unwrap();
    assert_eq!(value_in(&mut third, "alerts"), json!(1));

    let facts = |json: &str| CompiledProgram::from_json(json).unwrap();
    let mut fed = after("temp = 0\nalerts = 0\nwhen temp > 30: alerts += 1");
    for (json, alerts) in [
        (r#"{"temp": 35, "wind": 1}"#, 1),
        (r#"{"temp": 36}"#, 1),
        (r#"{"temp": 20}"#, 1),
        (r#"{"temp": 50}"#, 2),
    ] {
        fed.run_compiled(&facts(json)).unwrap();
        assert_eq!(value_in(&mut fed, "alerts"), json!(alerts), "{json}");
    }

    let batch = |texts: &[&str]| -> Vec<CompiledProgram> {
        texts
            .iter()
            .map(|text| CompiledProgram::new(text).unwrap())
            .collect()
    };
    let model =
        after("temp = 0\nalerts = 0\nwhen temp > 30: alerts += 1; if temp > 90: throw \"fire\"");
    let mut whole = model.clone();
    whole
        .run_compiled_batch(&batch(&["temp = 40", "temp = 10", "temp = 50"]))
        .unwrap();
    assert_eq!(value_in(&mut whole, "alerts"), json!(2));
    let mut failed = model.clone();
    let error = failed
        .run_compiled_batch(&batch(&["temp = 40", "temp = 10", "temp = 99"]))
        .unwrap_err();
    assert_eq!(error.to_string(), "fire (line 1, column 1)");
    runtime_equivalence::assert_equivalent(&failed, None, &model, None);
    assert_eq!(value_in(&mut failed, "temp = 40\nalerts"), json!(1));
}

fn spent_in(runtime: &mut Runtime, source: &str) -> u64 {
    runtime.set_step_limit(NonZeroU64::new(1_000_000));
    value_in(runtime, source);
    runtime.step_usage().unwrap().spent()
}

fn spent(source: &str) -> u64 {
    spent_in(&mut Runtime::new(), source)
}

#[test]
fn a_test_spends_what_the_evaluation_of_a_standing_branch_spends() {
    let model = "x = 0\nn = 0\n";
    let event = format!("{model}when x > 3: n += 1; n += 1\n");
    let law = format!("{model}if x > 3: n := 1; n := 2\n");
    let more = |program: &str, change: &str| spent(&format!("{program}{change}")) - spent(program);
    assert_eq!(spent(&event), spent(&law) + 1);
    for change in ["x = 1\n", "x = 4\n", "n = 5\n", "x = 1\nx = 2\n"] {
        assert_eq!(more(&event, change), more(&law, change), "{change}");
    }
    let held = format!("{event}x = 4\n");
    assert_eq!(more(&held, "x = 5\n"), more(&event, "x = 1\n"));
    let needed = spent(&held);
    for (limit, expected) in [(needed, true), (needed - 1, false)] {
        let mut runtime = Runtime::new();
        runtime.set_step_limit(NonZeroU64::new(limit));
        let result = runtime.run(&held);
        assert_eq!(result.is_ok(), expected);
        if let Err(error) = result {
            assert!(error.message().contains("Step limit exceeded"), "{error}");
        }
    }
}

#[test]
fn reasoning_reads_an_event_rule_as_a_standing_branch() {
    let model = "class Door\nx = 0\ny = 0\nd = Door(temp=5)\n";
    let event = "when x > 3: y = 7\nwhen $Door.temp > 3: y = 8\n";
    let law = "if x > 3: y := 7\nif $Door.temp > 3: y := 8\n";
    for query in [
        "affects x",
        "affects d.temp",
        "why y",
        "model |> why",
        "why x",
    ] {
        for change in ["", "x = 5\n"] {
            let [event, law] = [event, law]
                .map(|rules| outcome(&format!("{model}{rules}{change}{query}")).unwrap());
            let renamed = event.to_string().replace("\"when(", "\"if(");
            assert_eq!(renamed, law.to_string(), "{change}{query}");
        }
    }
    let affected = outcome(&format!("{model}{event}affects x")).unwrap();
    assert_eq!(affected[0]["node"], "when(x>3)");
}

const NAMED: [&str; 80] = [
    "when ready: fire; y = 1",
    "when = 5",
    "when = Date(5)",
    "when += 1",
    "when := 6",
    "when ??:= 6",
    "when.a = 6",
    "when, x = [1, 2]",
    "when.getTime()",
    "when.length",
    "when 5",
    "when 5 6",
    "when \"a\"",
    "when 3 == 3",
    "when x > 30",
    "when x > 30 { y = 1 }",
    "when x > 30\n    y = 1",
    "when x > 30 then y = 1",
    "when(5)",
    "when(x > 3)",
    "when(\n    5\n)",
    "when {\n    y = 1\n}",
    "when ? 1 : 2",
    "when(0) ? 1 : 2",
    "when 0 ? 1 : 2",
    "when is 5",
    "when is not 5",
    "when in xs",
    "when ?? 5",
    "when == 5",
    "when and x",
    "when |> why",
    "when => 5",
    "when[0]",
    "when[0:2]",
    "when[1:]",
    "when = [\n    1,\n    2\n]",
    "z = {when: when}",
    "[when, x]",
    "(when)",
    "x = when",
    "x = f\"{when}\"",
    "when; when",
    "when 5; y = 2",
    "when when: when",
    "when when when",
    "def when(a): return a",
    "def f(when): return when",
    "class when(this.k)",
    "enum when: x, y",
    "delete when",
    "throw when",
    "if a: when = 3",
    "if when: y = 1",
    "if when == 5 then y = 1",
    "for v in when: y = 1",
    "for when in xs: y = when",
    "while when: when = 0",
    "repeat 2 as when: y = when",
    "when repeat 2: y += 1",
    "when repeat:\n    y += 1\nuntil y > 5",
    "when repeat: y += 1; z += 1\nuntil y > 5",
    "when repeat: if y > 3 then y = 9 elif y > 1 then y = 3 else y += 1\nuntil y > 5",
    "when if x > 0: y = 3",
    "when if x > 0:\n    y = 3\nelse:\n    y = 4",
    "suppose when = 7: when",
    "when suppose: y = 1; y",
    "when suppose: if x > 3 then y = 1 elif x > 0: y = 2",
    "when suppose: [v => {\n    if v > 3 then y = 1 else y\n    then(v, 2)\n}]",
    "when suppose:\n    y = 1\n    y",
    "when suppose: def f(v) =>\n    v + 1",
    "theorem t: when == 5",
    "when lambda x: x * 2",
    "when all x in xs: x > 2",
    "when any r in Room: r.temp > 30",
    "when any Room.temp > 30",
    "when: int",
    "when x: int",
    "when ready: fire",
    "when assert: 1, 1",
];

const RULES: [&str; 27] = [
    "when x > 3: y = 1",
    "when (x > 3): y = 1",
    "when(x > 3): y = 1",
    "when not x: y = 1",
    "when -x > 3: y = 1",
    "when x: y += 1; z := 2",
    "when x:\n    y = 1\n\n    if y > 0:\n        z = 2\n    else: z = 3",
    "when ready: pass",
    "when ready: fire()",
    "when ready: count = 5",
    "when ready:\n    fire",
    "when x: 5",
    "when $Order.paid: stock -= 1",
    "when when > 3: when = 0",
    "when when: when()",
    "when [1, 2].length == 2: y = 1",
    "when \"a\" in names: y = 1",
    "when any r in Room: r.temp > 30: y = 1",
    "when all a in xs: any b in xs: a > b: y = 1",
    "when none x in xs: x > 5: y = 1",
    "when xs[0:2].length > 1 and {a: 1}.a == 1: y = 1",
    "when x > 3 ? true : false: y = 1",
    "when xs.some(lambda v: v > 2): y = 1",
    "when (lambda): y = 1",
    "when (x is null or\n    x > 3): y = 1",
    "when x: for v in xs: y = v",
    "when x: if x > 9 then y = 1 elif x > 4 then y = 2 else y = 3",
];

fn shown(statements: &[Stmt]) -> String {
    format!("{statements:?}")
}

#[test]
fn every_accepted_line_keeps_its_reading_beside_an_event_rule() {
    let rule = tree(RULE);
    for line in NAMED {
        let alone = tree(line);
        let named = shown(&alone);
        assert!(!named.contains("When {"), "{line}");
        let control = shown(&tree(&line.replace("when", NAME)));
        assert_eq!(
            named.replace("\"when\"", &format!("{NAME:?}")),
            control,
            "{line}"
        );
        for source in [
            format!("{RULE}\n{line}"),
            format!("{line}\n{RULE}"),
            format!("{RULE}\n{line}\n{RULE}"),
        ] {
            let mut read = tree(&source);
            read.retain(|statement| *statement != rule[0]);
            assert_eq!(read, alone, "{source}");
            assert_eq!(event_rules(&source), source.matches(RULE).count());
        }
    }
    let mut runtime = after("tally = 0\nwhen = [1, 2, 3]");
    assert_eq!(
        value_in(&mut runtime, &format!("{RULE}\nwhen[0:2]")),
        json!([1, 2])
    );
    assert_eq!(
        value_in(&mut runtime, &format!("when is 5\n{RULE}\nwhen")),
        json!(5)
    );
    let undefined = outcome(&format!("tally = 0\n{RULE}\n\nwhen 3 == 3")).unwrap_err();
    assert_eq!(
        undefined,
        "ReferenceError: when is not defined (line 4, column 1)"
    );
}

#[test]
fn a_header_with_its_colon_states_an_event_rule_alone_and_in_company() {
    for rule in RULES {
        let read = tree(rule);
        assert!(matches!(read[..], [Stmt::When { .. }]), "{rule}: {read:?}");
        for line in [
            "when = 5",
            "when: int",
            "x = 5",
            "if x: when = 2",
            "if x > 9 then y = 1 elif x > 4 then y = 2 else y = 3",
            "while x is Busy: x = 0",
            "suppose x is Busy: y = x",
            "when ready: fire",
        ] {
            let line_read = tree(line);
            assert_eq!(
                tree(&format!("{line}\n{rule}")),
                [&line_read[..], &read].concat()
            );
            assert_eq!(
                tree(&format!("{rule}\n{line}")),
                [&read[..], &line_read].concat()
            );
        }
        assert_eq!(event_rules(&format!("x = 5; {rule}")), 1, "{rule}");
        assert_eq!(
            tree(&format!("when ready: fire; {rule}")),
            [&tree("when ready: fire")[..], &read].concat()
        );
        assert_eq!(tree(&rule.replace('\n', "\r\n")), read, "{rule}");
        assert_eq!(tree(&format!("# note\n{rule} # note\n")), read, "{rule}");
    }
    let named = tree("when ready: fire");
    let rule = tree("when x > 3: y = 1; z = 2");
    assert_eq!(
        tree("when ready: fire; when x > 3: y = 1; z = 2"),
        [&named[..], &rule].concat()
    );
    for source in [
        "when x > 3: y = 1\nelse: y = 2",
        "when .paid: y = 1",
        "when x > 3:",
        "x = 5 when x > 3: y = 1",
        "x = then when x > 3: y = 1",
    ] {
        assert!(parse(source).is_err(), "{source}");
    }
}

#[test]
fn brackets_and_suites_keep_an_accepted_statement_whole_before_a_rule() {
    for line in [
        "when assert: [1, 2; 3, 4].length, 2",
        "when assert: f(1, 2; 3, 4), 0",
        "when assert: {a: 1; b: 2}.a, 1",
        "when assert: f(v => { y = 1; v }), 0",
        "when repeat: { y += 1; z += 1 }\nuntil y > 5",
        "when repeat:\n    y += 1; z += 1\nuntil y > 5",
        "xs.map(v => { when assert: 1, 1 })",
    ] {
        let alone = tree(line);
        assert_eq!(event_rules(line), 0, "{line}");
        for between in ["; ", "\n"] {
            assert_eq!(
                tree(&format!("{line}{between}{RULE}")),
                [&alone[..], &tree(RULE)].concat(),
                "{line}"
            );
        }
    }
}

#[test]
fn a_mistake_inside_a_rule_is_reported_as_inside_an_if() {
    for line in [
        " x > 3:",
        " x > 3: y = ",
        " x > 3: y = )",
        " x > 3: y = 1; z = (",
        " x > 3:\n    y = 1\n    z = ]",
        " x > 3: if y: z = ]",
        " x > 3: if y then z = 1 elif x z = 2",
        " x > 3: y = \"${x +}\"",
        " x > 3: y = x |> Frontier",
        " x |> Frontier: y = 1",
        " x > 3: y = 1\nz = )",
        " x > 3: y = 1\nz = x |> Frontier",
    ] {
        let event = refusal(&format!("when{line}"));
        let (kind, message, place) = refusal(&format!("if{line}"));
        let place = place.map(|(row, column)| (row, column + if row == 1 { 2 } else { 0 }));
        assert_eq!(event, (kind, message, place), "{line}");
    }
}

#[test]
fn a_rule_adds_no_token_and_a_program_without_one_keeps_its_error() {
    let tokens = |source: &str| -> Vec<Token> {
        tokenize(source)
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect()
    };
    let renamed: Vec<Token> = tokens("when x > 3: when += 1")
        .into_iter()
        .map(|token| match token {
            Token::Identifier(name) if name == "when" => Token::Identifier(NAME.into()),
            other => other,
        })
        .collect();
    assert_eq!(renamed, tokens("wxyz x > 3: wxyz += 1"));
    for source in [
        "when:",
        "when: int = 5",
        "when = ",
        "when )",
        "when x >: y = 1",
        "when = 5\nx = (",
        "x = 1\nwhen x\n  y = = 2",
        "if when:",
        "x = {when: }",
        "when.a: 5",
        "f\"{when x: 1}\"",
    ] {
        let control = source.replace("when", NAME);
        assert_eq!(refusal(source), refusal(&control), "{source}");
    }
}

#[test]
fn an_event_rule_stands_only_at_the_top_level() {
    let rule = "when x > 3: y = 1";
    for (before, width) in [
        ("if x > 0: ", 0),
        ("if x > 0:\n    ", 4),
        ("if x > 0: pass\nelse: ", 6),
        ("if x > 0 then ", 0),
        ("if x > 0 then pass else ", 0),
        ("for i in [1]: ", 0),
        ("while x > 0:\n    ", 4),
        ("repeat 2: ", 0),
        ("{ ", 0),
        ("def f(): ", 0),
        ("def f():\n    y = 1\n    ", 4),
        ("class A:\n    def m():\n        ", 8),
        ("class A:\n    ", 4),
        ("suppose:\n    ", 4),
        ("together:\n    ", 4),
        ("defer:\n    ", 4),
        ("try: ", 0),
        ("try: pass\ncatch e: ", 9),
        ("try: pass\ncatch e: pass\nfinally: ", 9),
        ("when x > 0: ", 0),
        ("when x > 0: y = 2; ", 0),
        ("when x > 0:\n    ", 4),
        ("f = () => { ", 0),
    ] {
        let line = before.matches('\n').count() + 1;
        let column = if width > 0 { width } else { before.len() } + 1;
        for (lead, lines) in [("", 0), ("when = 5\nwhen x > 9: pass\n", 2)] {
            let source = match before {
                "{ " | "f = () => { " => format!("{lead}{before}{rule} }}"),
                _ => format!("{lead}{before}{rule}"),
            };
            assert_eq!(
                refusal(&source),
                (
                    ErrorKind::Syntax,
                    PLACE.to_string(),
                    Some((line + lines, column))
                ),
                "{source}"
            );
        }
    }
}

#[test]
fn a_return_and_every_are_refused_inside_a_rule() {
    for (source, message, place) in [
        ("when x > 3: return 5", RETURN, (1, 13)),
        ("when x > 3:\n    y = 1\n    return", RETURN, (3, 5)),
        ("when x > 3:\n    if y:\n        return y", RETURN, (3, 9)),
        ("when x > 3: for v in xs: return v", RETURN, (1, 26)),
        (
            "when x > 3:\n    def f(v): return v\n    return f(x)",
            RETURN,
            (3, 5),
        ),
        ("when every Order.paid: y = 1", EVERY, (1, 6)),
        ("when x and every Order.paid: y = 1", EVERY, (1, 12)),
        ("when x: every Order.paid = true", EVERY, (1, 9)),
        (
            "when x:\n    y = 1\n    every Order.paid = true",
            EVERY,
            (3, 5),
        ),
        ("when every Order.paid: return 1", RETURN, (1, 24)),
    ] {
        for (lead, lines) in [("", 0), ("when = 5\nwhen x > 9: pass\n", 2)] {
            assert_eq!(
                refusal(&format!("{lead}{source}")),
                (
                    ErrorKind::Syntax,
                    message.to_string(),
                    Some((place.0 + lines, place.1))
                ),
                "{source}"
            );
        }
    }
    gives(&[
        (
            "x = 0\ny = 0\nwhen x > 3:\n    def f(): return 7\n    y = f()\nx = 4\ny",
            json!(7),
        ),
        (
            "x = 0\ny = 0\nwhen x > 3:\n    f = v => { return v + 1 }\n    y = f(6)\nx = 4\ny",
            json!(7),
        ),
        (
            "xs = [1, 2]\nn = 0\nwhen every x in xs: x > 0: n += 1\nn",
            json!(1),
        ),
    ]);
}

#[test]
fn the_first_refused_rule_is_reported_and_nothing_runs() {
    let source = "x = 5\nif x: when x > 1: y = 1\nwhen x: return 5\ny = (";
    assert_eq!(
        refusal(source),
        (ErrorKind::Syntax, PLACE.to_string(), Some((2, 7)))
    );
    let mut runtime = after("x = 1");
    let before = runtime.clone();
    let error = runtime.run("x = 7\nif x: when x > 1: y = 1").unwrap_err();
    assert_eq!(error.message(), PLACE);
    runtime_equivalence::assert_equivalent(&runtime, None, &before, None);
}

#[test]
fn a_rule_built_by_hand_inside_another_statement_is_refused_when_it_runs() {
    let body = || tree("when x > 3: n = 1");
    let condition = Expr::Bool(true);
    let count = Expr::Number(1.0);
    for (outer, message) in [
        (Stmt::Block(body()), PLACE),
        (
            Stmt::Repeat {
                count,
                body: body(),
            },
            PLACE,
        ),
        (
            Stmt::While {
                condition: condition.clone(),
                body: body(),
            },
            PLACE,
        ),
        (
            Stmt::If {
                condition,
                consequent: body(),
                alternate: None,
            },
            PLACE,
        ),
        (
            Stmt::Together(body()),
            "Cannot use an event rule inside together",
        ),
    ] {
        let mut runtime = after("x = 5\nn = 0");
        let mut scope = Scope::new();
        let error = Nuc::convert(&mut runtime, &mut scope, &outer)
            .and_then(|mut node| node.run(&mut runtime, &mut scope))
            .unwrap_err();
        assert_eq!(
            (error.kind(), error.message()),
            (ErrorKind::Syntax, message.to_string())
        );
        assert_eq!(
            value_in(&mut runtime, "x = 1\nx = 5\nn"),
            json!(0),
            "{outer:?}"
        );
    }
}

#[test]
fn a_rule_renders_as_a_while_loop_and_its_source_reads_back() {
    let Stmt::Assign {
        value: Expr::Function(holder),
        ..
    } = tree("f = (v = 1) => v").remove(0)
    else {
        panic!("a function with a default parameter shows its source");
    };
    let written = |statement: &Stmt| {
        let mut holder = Function::clone(&holder);
        holder.body = FunctionBody::Block(vec![statement.clone()]);
        [
            generate(statement),
            Expr::Function(Arc::new(holder)).to_string(),
        ]
    };
    for rule in [
        "when x > 3: n += 1",
        "when x > 3:\n    if y: n = 1\n    m = 2; k.push(x)",
    ] {
        let [event, looped] =
            [rule, &rule.replace("when", "while")].map(|text| tree(text).remove(0));
        let shown = written(&event);
        assert_eq!(
            shown,
            written(&looped).map(|text| text.replace("while", "when"))
        );
        let source: Vec<&str> = shown[1]
            .lines()
            .filter_map(|line| line.strip_prefix("    "))
            .collect();
        assert_eq!(tree(&source.join("\n")), [event], "{}", shown[1]);
    }
}

struct Workspace(PathBuf);

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-event-rules-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        Self(root)
    }

    fn run(&self, source: &str, options: &[&str]) -> Output {
        std::fs::write(self.0.join("model.nuc"), source).unwrap();
        self.session(&[options, &["model.nuc"]].concat(), "")
    }

    fn session(&self, arguments: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .current_dir(&self.0)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = input.as_bytes().to_vec();
        let writer = thread::spawn(move || drop(stdin.write_all(&input)));
        let output = child.wait_with_output().unwrap();
        writer.join().unwrap();
        output
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone())
        .unwrap()
        .replace("\r\n", "\n")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone())
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn files_show_rules_in_the_graph_and_name_them_in_a_trace() {
    let workspace = Workspace::new("files");
    let model = "class Door\ntemp = 0\nalarms = 0\nwhen temp > 30: alarms += 1\n\
                 hall = Door(open=true)\nwhen $Door.open and temp > 0: alarms += 10\n\
                 when temp - (temp - 1) > 5: pass\nwhen temp - temp - 1 > 5: pass\n\
                 temp = 40\nalarms";
    let run = |options: &[&str]| {
        let output = workspace.run(model, options);
        assert!(output.status.success(), "{options:?} {output:?}");
        stdout_of(&output)
    };
    assert_eq!(run(&["--json"]).trim_end(), "11.0");
    assert_eq!(run(&["--check"]), "");
    let graph = run(&["--graph"]);
    for lines in [
        "  when(temp>30) [when]\n    reads    temp\n",
        "  when($Door.open&&temp>0)@hall [when]\n    reads    hall.open, temp\n",
        "  when(temp-temp-1>5) [when]\n    reads    temp\n",
        "  when(temp-temp-1>5)#2 [when]\n    reads    temp\n",
        "  alarms [variable]\n  when",
    ] {
        assert!(graph.contains(lines), "{lines}\n{graph}");
    }
    let dot = run(&["--dot"]);
    assert!(dot.contains("[label=\"when(temp>30) [when]\"]"), "{dot}");
    let state = run(&["--state"]);
    assert!(state.contains("alarms = 11"), "{state}");
    assert!(!state.contains("when"), "{state}");

    let failing = "stock = 2\nlow = stock < 1\nwhen low: throw \"out of stock\"\nstock = 0";
    let traced = workspace.run(failing, &["--error-trace"]);
    assert_eq!(traced.status.code(), Some(1));
    assert_eq!(
        stderr_of(&traced),
        "out of stock (line 4, column 1)\n  in when(low)\n  after low = true (low = stock<1)\n  \
         after stock = 0.0\n"
    );
    let report = workspace.run(failing, &["--error-trace", "--error-format", "json"]);
    let report: Json = serde_json::from_str(stderr_of(&report).trim()).unwrap();
    assert_eq!(report["trace"][0]["node"], "when(low)");
    let refused = workspace.run("x = 1\nif x: when x > 3: y = 1", &["--check"]);
    assert_eq!(
        stderr_of(&refused).trim_end(),
        format!("SyntaxError: {PLACE} (line 2, column 7)")
    );
}

#[test]
fn a_trace_through_an_event_rule_reads_as_one_through_an_if() {
    let workspace = Workspace::new("traces");
    let refusal = "WORD $Order.total > 9: throw \"too much\"";
    for lines in [
        format!("{refusal}\nOrder(total=12)"),
        format!("hall = Order(total=12)\n{refusal}"),
        format!("{refusal}\nx = 1\nWORD x > 3: Order(total=x * 3)\nx = 5"),
        format!(
            "bonus = 0\n$Order.total = $Order.sum + bonus\nhall = Order(sum=2)\n{refusal}\n\
             bonus = 9"
        ),
    ] {
        let trace = |word: &str| {
            let model = format!("class Order\n{lines}").replace("WORD", word);
            let output = workspace.run(&model, &["--error-trace"]);
            assert_eq!(output.status.code(), Some(1), "{model}");
            stderr_of(&output).replace(&format!("{word}("), "rule(")
        };
        let traced = trace("when");
        assert!(traced.contains("\n  in rule($Order.total>9)@"), "{traced}");
        assert_eq!(traced, trace("if"), "{lines}");
    }
}

#[test]
fn a_session_holds_a_rule_until_its_suite_is_complete_and_undoes_what_it_did() {
    let workspace = Workspace::new("session");
    let session = "x = 0\nn = 0\nwhen x > 3:\n    n += 1\n\nx = 5\nn\n.undo\nn\nx = 6\nn\nx = 1\n\
                   .undo\nx = 7\nn\nwhen x > 5: n += 10\nn\n.undo\n.redo\nn\n.exit\n";
    for newline in ["\n", "\r\n"] {
        let output = workspace.session(&["--plain"], &session.replace('\n', newline));
        assert_eq!(stderr_of(&output), "");
        let shown = stdout_of(&output);
        let shown: Vec<&str> = shown.lines().collect();
        assert!(
            shown.ends_with(&[
                "0",
                "0",
                "null",
                "5",
                "1",
                "Undid 'x = 5'.",
                "0",
                "6",
                "1",
                "1",
                "Undid 'x = 1'.",
                "7",
                "1",
                "null",
                "11",
                "Undid 'when x > 5: n += 10'.",
                "Redid 'when x > 5: n += 10'.",
                "11"
            ]),
            "{shown:?}"
        );
    }
}

#[test]
fn a_session_traces_the_rule_that_refused_a_change() {
    let workspace = Workspace::new("traced");
    let session = "stock = 2\nlow = stock < 1\nwhen low: throw \"sold out\"\n.trace on\n\
                   stock = 0\nstock\n";
    let output = workspace.session(&["--plain"], session);
    assert_eq!(
        stderr_of(&output),
        "sold out (line 1, column 1)\n  in when(low)\n  after low = true (low = stock<1)\n  \
         after stock = 0.0\n"
    );
    assert_eq!(stdout_of(&output).lines().next_back(), Some("2"));
}

#[test]
fn a_saved_session_replays_its_events() {
    let workspace = Workspace::new("saved");
    let typed = "x = 0\nn = 0\nwhen x > 3:\n    n += 1\n\nx = 5\n.save saved.nuc\n";
    let saving = workspace.session(&["--plain"], typed);
    assert!(
        stdout_of(&saving).contains("Saved 4 inputs to saved.nuc."),
        "{saving:?}"
    );
    let loaded = workspace.session(
        &["--plain"],
        ".load saved.nuc\nn\nx = 6\nn\nx = 0\nx = 6\nn\n",
    );
    assert_eq!(stderr_of(&loaded), "");
    let shown = stdout_of(&loaded);
    let shown: Vec<&str> = shown.lines().collect();
    assert!(
        shown.ends_with(&["1", "6", "1", "0", "6", "2"]),
        "{shown:?}"
    );
}

#[test]
fn long_chains_and_deep_programs_stay_within_the_stack() {
    on_a_stack(2, || {
        const COUNT: usize = 2_000;
        let mut source = String::from("f0 = false\n");
        for index in 1..=COUNT {
            source.push_str(&format!(
                "f{index} = false\nwhen f{}: f{index} = true\n",
                index - 1
            ));
        }
        source.push_str(&format!("f0 = true\nf{COUNT}"));
        assert_eq!(outcome(&source), Ok(json!(true)));
        let tiles = "class Tile(this.next)\nlast = Tile(null)\nwhen $Tile.down and $Tile.next: \
                     $Tile.next.down = true\nfirst := last\nrepeat 1000: first := Tile(first)\n\
                     first.down = true\nTile.count(tile => tile.down)";
        assert_eq!(outcome(tiles), Ok(json!(1_001)));
    });
    on_a_stack(16, || {
        let supposing = "x = 0\ny = 0\nwhen x > 0:\n    y = suppose:\n        x = 0\n        \
                         x = 5\n        y\nx = 1";
        let error = outcome(supposing).unwrap_err();
        assert!(
            error.contains("Maximum expression depth exceeded"),
            "{error}"
        );
    });
    on_a_stack(2, || {
        for depth in [10, 5_000] {
            let nested = format!("when {}x{}: y = 1", "(".repeat(depth), ")".repeat(depth));
            let suite: String = (1..=depth)
                .map(|level| format!("{}if x:\n", " ".repeat(level)))
                .collect();
            let suite = format!("when x:\n{suite}{}y = 1", " ".repeat(depth + 1));
            for source in [nested, suite] {
                let read = parse(&source);
                assert_eq!(read.is_ok(), depth == 10, "{depth}");
                if let Err(error) = read {
                    assert_eq!(error.kind(), ErrorKind::Syntax);
                }
            }
        }
    });
}

#[test]
fn the_synthesized_records_state_event_rules_and_return() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.289.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.into_iter().enumerate() {
        assert_eq!(record.id, format!("synth-289-{:04}", index + 1));
        assert!(event_rules(&record.code) > 0, "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        run_checked(&common::Case {
            title: record.description,
            source: record.code,
            expected: record.returns,
        });
    }
}

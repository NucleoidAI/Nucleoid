mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::collections::HashMap;
use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

use nucleoid::graph::NodeKind;
use nucleoid::lang::ast::{Stmt, parse};
use nucleoid::{CompiledProgram, ErrorKind, Runtime};
use serde_json::{Value as Json, json};

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid keeps two if rules whose conditions differ only in parentheses",
    "Nucleoid keeps two limits whose conditions differ only inside an arrow function",
    "Nucleoid applies a rule for a class and one for its subclass with the same condition",
    "Nucleoid replaces an if rule when the same condition is stated again",
];
const REFERENCE_TITLE: &str = "Nucleoid lifts one of two limits that look alike";
const FEATURES_TITLE: &str = "Two limits keep wrong readings out of the log of a thermometer";

const LIMITS: &str = "xs = [1]\nlast = 0\nif xs.some(x -> x > 5): last = 1\n\
                      if xs.some(x -> x > 6): last = 2\nif xs.some(x -> x > 7): last = 3\n";
const FLEET: &str = "season = \"summer\"\nclass Vehicle\nclass Truck extends Vehicle\n\
                     class Tanker extends Truck\nclass Kite\n";

type Rows<'a> = &'a [(&'a str, Json)];
type Pair<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str);

const TWO_RULES: [Pair; 17] = [
    (
        "(n + 1) * 2 > 5",
        "n + 1 * 2 > 5",
        "n = -9",
        "n = 9",
        "n+1*2>5",
    ),
    (
        "n - (5 - 3) > 5",
        "n - 5 - 3 > 5",
        "n = -9",
        "n = 99",
        "n-5-3>5",
    ),
    (
        "n or n and n",
        "(n or n) and n",
        "n = 0",
        "n = 1",
        "n||n&&n",
    ),
    ("not (n < 5)", "(not n) < 5", "n = 0", "n = 9", "!n<5"),
    ("(n > 1) > 0", "n > (1 > 0)", "n = 0", "n = 3", "n>1>0"),
    (
        "xs.some(x -> x > 5)",
        "xs.some(x -> x > 6)",
        "xs = [1]",
        "xs = [9]",
        "xs.some(function())",
    ),
    (
        "xs.some(x -> x > 5)",
        "xs.some(y -> y > 5)",
        "xs = [1]",
        "xs = [9]",
        "xs.some(function())",
    ),
    (
        "xs.some(x -> (x + 1) * 2 > 5)",
        "xs.some(x -> x + 1 * 2 > 5)",
        "xs = [-9]",
        "xs = [9]",
        "xs.some(function())",
    ),
    (
        "xs.map(x -> x * 2).sum() > 9",
        "xs.map(x -> x * 3).sum() > 9",
        "xs = [1]",
        "xs = [9]",
        "xs.map(function()).sum()>9",
    ),
    (
        "xs.some(lambda x: x > 5)",
        "xs.some(lambda x: x > 6)",
        "xs = [1]",
        "xs = [9]",
        "xs.some(function())",
    ),
    (
        "[x for x in xs if x > 5].length > 0",
        "[x for x in xs if x > 6].length > 0",
        "xs = [1]",
        "xs = [9]",
        "xs.filter(function()).map(function()).length>0",
    ),
    (
        "xs.some(x -> { return x > 5 })",
        "xs.some(x -> { return x > 6 })",
        "xs = [1]",
        "xs = [9]",
        "xs.some(function())",
    ),
    (
        "xs.reduce((a, b) -> a + b) > 5",
        "xs.reduce((a, b) -> a - b) > 5",
        "xs = [1]",
        "xs = [9, 1]",
        "xs.reduce(function())>5",
    ),
    (
        "xs.reduce((+)) > 5",
        "xs.reduce((*)) > 5",
        "xs = [1]",
        "xs = [9, 1]",
        "xs.reduce(function())>5",
    ),
    (
        "xs.some(> 5)",
        "xs.some(> 6)",
        "xs = [1]",
        "xs = [9]",
        "xs.some(function())",
    ),
    (
        "xs.some(> 5)",
        "xs.some(x -> x > 5)",
        "xs = [1]",
        "xs = [9]",
        "xs.some(function())",
    ),
    (
        "xs.some(x -> x > 5) and n",
        "xs.some(x -> x > 6) and n",
        "xs = [9]; n = 0",
        "n = 1",
        "xs.some(function())&&n",
    ),
];

const ONE_RULE: [Pair; 7] = [
    (
        "xs.some(x -> x > 5)",
        "xs.some(lambda x: x > 5)",
        "xs = [1]",
        "xs = [9]",
        "xs.some(function())",
    ),
    (
        "xs.some(x -> x > 5)",
        "xs.some((x) => (x > (5)))",
        "xs = [1]",
        "xs = [9]",
        "xs.some(function())",
    ),
    ("n > 1.0", "n > 1", "n = 0", "n = 5", "n>1"),
    ("(n > 1)", "n > 1", "n = 0", "n = 5", "n>1"),
    ("(n) > (1)", "n > 1", "n = 0", "n = 5", "n>1"),
    (
        "(n - 5) - 3 > 5",
        "n - 5 - 3 > 5",
        "n = 0",
        "n = 99",
        "n-5-3>5",
    ),
    (
        "n > 1 and not on",
        "(n > 1) && !on",
        "n = 0; on = false",
        "n = 5",
        "n>1&&!on",
    ),
];

const FACTS: &str = r#"x = 1
n = 7
on = true
s = "abc"
xs = [1, 7]
ys = [2]
grid = [[1, 2], [3, 4]]
o = {a: 1, b: 2}
class Part
bolt = Part(size=1)
nut = Part(size=2, next=bolt)
gear = Part(size=3, next=nut, made=nut)
total = x + n
def twice(v): return v * 2
"#;

const CONDITIONS: &str = r#"x
not on
-x > 5
x + 1.5 > 5
x ** 2 % 3 > 5
x == null
on == true
x is not 5
x in xs
x not in xs
xs == [1..<3]
on and x > 5 or n
x ?? 5
x > 0 or throw "none"
(on ? x > 5 : x > 6)
1 < x < 5
x > 1 and < 5
x in [2, 3] or in [5]
typeof x == "number"
twice(x) > 5
s == "abc"
`${s}!` == "abc!"
"{{s}}!" == "abc!"
f"{s}!" == "abc!"
s.includes("b")
/b/.test(s)
x@0 > 5
total@previous > 5
xs[0] > 5
xs[0:1].length > 5
xs[::-1].length > 5
grid[0, 1] > 5
grid[:, 1].length > 5
[x if on, 2].length > 1
{...o, c: x}.c > 5
{a: x, b: 2}.a > 5
sum of xs > 5
xs.some(v -> v > 5)
xs.some(v => { return v > 5 })
xs.some(lambda v: v > 5)
xs.some(> 5)
xs.some((v, limit = 5) -> v > limit)
xs.map(.length).length > 1
xs.reduce((+)) > 5
[[1, 2], [3, 4]].some([a, b] -> a > x)
xs.map(v -> { w = v * 2; return w }).length > 9
[v for v in xs if v > 5].length > 0
all v in xs: v > 5
the v in xs: v > 5
count v in xs: v > 5
all distinct v in xs: v
all consecutive a, b in xs: a < b
at least 2 v in xs: v > 5
at most 50% v in xs: v > 0
any v in xs, w in ys: v > w
those v in xs: v > 5
exactly 2 v in xs: exactly 1 w in ys: v > w
Part.some(p -> p.size > 2 and p.next != null)
(if on then x > 5 else x > 6)
any p in Part: p.size > 2
gear.next.next == bolt
gear.next*.length > 1
gear.(next, made)+.length > 1
gear.{size}.size > 2
why total
affects x
(x |> path(total)).length > 0
(total |> why).some(step -> step.holds > 90)
total |> why |> except(x |> affects)
(total |> why |> union(x |> affects)).length > 0
(total |> why |> xor(x |> affects)).length > 0
(total |> why |> depth(1)).length > 0
(model |> nodes).length > 3"#;

fn documents() -> [(Vec<common::Case>, Vec<&'static str>); 3] {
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
    ]
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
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

fn rules_in(runtime: &Runtime) -> Vec<String> {
    runtime
        .graph
        .nodes()
        .filter(|node| matches!(node.kind, NodeKind::If | NodeKind::When) && node.node.is_some())
        .map(|node| node.key.to_string())
        .collect()
}

fn spent_in(runtime: &mut Runtime, source: &str) -> u64 {
    runtime.set_step_limit(NonZeroU64::new(1_000_000));
    value_in(runtime, source);
    runtime.step_usage().unwrap().spent()
}

#[test]
fn each_new_case_states_rules_that_look_alike_and_gives_its_result() {
    for (cases, titles) in documents() {
        for title in titles {
            let matching: Vec<&common::Case> =
                cases.iter().filter(|case| case.title == title).collect();
            let [case] = matching[..] else {
                panic!("{title} stands once in its document");
            };
            let mut looks: HashMap<String, usize> = HashMap::new();
            for statement in tree(&case.source) {
                if let Stmt::If { condition, .. } = statement {
                    *looks.entry(condition.to_string()).or_default() += 1;
                }
            }
            assert!(looks.values().any(|count| *count > 1), "{title}: {looks:?}");
            assert!(case.expected.is_some(), "{title}");
            let assertions = common::assertions::protected_assertions(&tree(&case.source)).len();
            let mut runtime = Runtime::new();
            common::check_with_count(&mut runtime, case, assertions)
                .unwrap_or_else(|reason| panic!("{title}: {reason}"));
        }
    }
}

#[test]
fn the_documents_state_when_a_rule_replaces_another() {
    let (cases, _) = &documents()[1];
    let case = cases
        .iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .unwrap();
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("\n### Look-alike if rules\n")
        .expect("the language reference documents the rules");
    let (section, _) = section.split_once("\n### ").unwrap();
    let example = section.split("```").nth(1).unwrap();
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    let flowing = section.replace("\n  ", " ");
    for line in [
        &format!("returns `{}`", case.expected.as_ref().unwrap()),
        &format!("`{REFERENCE_TITLE}`"),
        "[NUC 295](nuc-0295.md)",
        "[look-alike if rules](../nucleoid.spec.md#look-alike-if-rules)",
        "the rule `if on: pass` names no class, so the class keeps its own",
        "`if on: $Tank.valve` lifts it",
    ] {
        assert!(flowing.contains(line), "{line}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Look-alike if rules\n")
        .expect("the specification states the rules");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let contract = contract.split_whitespace().collect::<Vec<_>>().join(" ");
    let [first, .., last] = SPEC_TITLES;
    for line in [
        first,
        last,
        REFERENCE_TITLE,
        "[NUC 295](docs/nuc-0295.md)",
        "`tests/conditional_identity.rs`",
        "the statement `if on: pass` names no class",
        "`if on: $Vehicle.tires` retires the rule of the class",
    ] {
        assert!(contract.contains(line), "{line}");
    }
    assert!(include_str!("../FEATURES.md").contains("[NUC 295](docs/nuc-0295.md)"));
}

fn pair(word: &str, (first, second, before, change, _): Pair) -> (Json, Vec<String>) {
    let mut runtime = after(&format!(
        "b = 0\nc = 0\n{before}\n{word} {first}: b = 1\n{word} {second}: c = 1"
    ));
    let value = value_in(&mut runtime, &format!("{change}\n[b, c]"));
    (value, rules_in(&runtime))
}

#[test]
fn two_conditions_that_print_alike_are_two_rules() {
    for row in TWO_RULES {
        let (first, second, .., printed) = row;
        for word in ["if", "when"] {
            let (value, rules) = pair(word, row);
            assert_eq!(value, json!([1, 1]), "{word} {first} / {second}");
            assert_eq!(
                rules,
                [format!("{word}({printed})"), format!("{word}({printed})#2")],
                "{first} / {second}"
            );
        }
    }
}

#[test]
fn two_spellings_of_one_condition_are_one_rule() {
    for row in ONE_RULE {
        let (first, second, .., printed) = row;
        for word in ["if", "when"] {
            let (value, rules) = pair(word, row);
            assert_eq!(value, json!([0, 1]), "{word} {first} / {second}");
            assert_eq!(rules, [format!("{word}({printed})")], "{first} / {second}");
        }
    }
}

#[test]
fn a_text_that_reads_like_code_is_told_apart_from_the_code() {
    let source = "s = 'a'\np = 0\nq = 0\nif s == 'x' or s == 'y': p = 1\n\
                  if s == 'x\"||s==\"y': q = 1\n";
    let mut runtime = after(source);
    assert_eq!(
        rules_in(&runtime),
        [r#"if(s=="x"||s=="y")"#, r#"if(s=="x"||s=="y")#2"#]
    );
    assert_eq!(value_in(&mut runtime, "s = 'y'\n[p, q]"), json!([1, 0]));
    assert_eq!(
        value_in(&mut runtime, "s = 'x\"||s==\"y'\n[p, q]"),
        json!([1, 1])
    );
}

#[test]
fn a_condition_of_every_kind_finds_its_rule_when_it_is_stated_again() {
    let model = after(FACTS);
    for condition in CONDITIONS.lines() {
        let mut runtime = model.clone();
        value_in(&mut runtime, &format!("if {condition}: p = 1"));
        let stated = rules_in(&runtime);
        assert_eq!(stated.len(), 1, "{condition}: {stated:?}");
        value_in(&mut runtime, &format!("if {condition}: q = 1"));
        assert_eq!(rules_in(&runtime), stated, "{condition}");
    }
}

#[test]
fn restating_one_of_three_rules_that_look_alike_replaces_that_one() {
    let names = [
        "if(xs.some(function()))",
        "if(xs.some(function()))#2",
        "if(xs.some(function()))#3",
    ];
    for (limit, last_of_the_others) in [(5, 3), (6, 3), (7, 2)] {
        let mut runtime = after(LIMITS);
        assert_eq!(rules_in(&runtime), names);
        let again = format!("if xs.some(x -> x > {limit})");
        value_in(&mut runtime, &format!("{again}: last = 9"));
        assert_eq!(value_in(&mut runtime, "xs = [8]\nlast"), json!(9));
        value_in(&mut runtime, &format!("{again}: pass\nxs = [1]"));
        let mut found = rules_in(&runtime);
        found.sort();
        assert_eq!(found, names, "{limit}");
        assert_eq!(
            value_in(&mut runtime, "xs = [8]\nlast"),
            json!(last_of_the_others),
            "{limit}"
        );
    }
}

#[test]
fn a_rule_that_is_stated_again_takes_its_place_behind_the_others() {
    for (first, second) in [("x > 5", "x > 6"), ("(x + 1) * 2 > 5", "x + 1 * 2 > 5")] {
        let source = format!(
            "x = 0\nlast = 0\nif {first}: last = 1\nif {second}: last = 2\nif {first}: last = 3\n\
             x = 9\nlast"
        );
        assert_eq!(outcome(&source), Ok(json!(3)), "{source}");
    }
}

#[test]
fn graph_and_explanations_name_each_rule() {
    let mut runtime = after(
        "class Room\nif $Room.temps.some(t -> t > 30): $Room.fan = true\n\
         if $Room.temps.some(t -> t < 5): $Room.heater = true\nattic = Room(temps=[20])\n\
         a = 9\nif a - (5 - 3) > 0: p = 1\nif a - 5 - 3 > 0: q = 1",
    );
    let names = [
        "if($Room.temps.some(function()))@attic",
        "if($Room.temps.some(function()))#2@attic",
        "if(a-5-3>0)",
        "if(a-5-3>0)#2",
    ];
    assert_eq!(rules_in(&runtime), names);
    let rules = |runtime: &mut Runtime, query: &str| {
        value_in(runtime, &format!("({query}).map(step -> step.rule)"))
    };
    assert_eq!(
        rules(&mut runtime, "affects attic.temps"),
        json!(names[..2])
    );
    assert_eq!(rules(&mut runtime, "affects a"), json!(names[2..]));
    let steps = value_in(&mut runtime, "(model |> why).map(step -> step.rule)");
    for name in names {
        assert!(steps.as_array().unwrap().contains(&json!(name)), "{name}");
    }
    let reads: Vec<(String, Vec<String>)> = runtime
        .graph
        .nodes()
        .filter(|node| node.kind == NodeKind::If)
        .map(|node| {
            let reads = node.dependencies.iter().map(ToString::to_string).collect();
            (node.key.to_string(), reads)
        })
        .collect();
    let read = ["attic.temps", "attic.temps", "a", "a"];
    let expected: Vec<(String, Vec<String>)> = names
        .iter()
        .zip(read)
        .map(|(name, read)| (name.to_string(), vec![read.to_string()]))
        .collect();
    assert_eq!(reads, expected);
}

#[test]
fn rules_of_a_class_meet_instances_that_come_before_and_after() {
    let rules = [
        "if $Room.temps.some(t -> t > 30): $Room.fan = 1",
        "if $Room.temps.some(t -> t < 5): $Room.heater = 1",
        "if $Room.temps.some(t -> t > 90): throw \"fire\"",
    ];
    for place in 0..=rules.len() {
        let mut lines = vec!["class Room", "attic = Room(temps=[20])"];
        lines.extend(&rules[..place]);
        lines.push("hall = Room(temps=[20])");
        lines.extend(&rules[place..]);
        let mut runtime = after(&lines.join("\n"));
        for room in ["attic", "hall"] {
            let name = "if($Room.temps.some(function()))";
            let mut found: Vec<String> = rules_in(&runtime)
                .into_iter()
                .filter(|key| key.ends_with(room))
                .collect();
            found.sort();
            assert_eq!(
                found,
                [
                    format!("{name}#2@{room}"),
                    format!("{name}#3@{room}"),
                    format!("{name}@{room}")
                ]
            );
            assert_eq!(
                value_in(
                    &mut runtime,
                    &format!("{room}.temps = [2, 35]\n[{room}.fan, {room}.heater]")
                ),
                json!([1, 1]),
                "{place} {room}"
            );
            let refused = outcome_in(&mut runtime, &format!("{room}.temps = [95]"));
            assert!(refused.unwrap_err().starts_with("fire"), "{place} {room}");
            assert_eq!(
                value_in(&mut runtime, &format!("{room}.temps")),
                json!([2, 35])
            );
        }
    }
}

#[test]
fn a_class_and_its_subclasses_keep_a_rule_each() {
    let rules = "if season == \"winter\": $Vehicle.tires = \"winter\"\n\
                 if season == \"winter\": $Truck.chains = true\n\
                 if season == \"winter\": $Tanker.heating = true\n";
    let make = "car = Vehicle()\nvan = Truck()\nmilk = Tanker()\n";
    for source in [format!("{rules}{make}"), format!("{make}{rules}")] {
        let mut runtime = after(&format!("{FLEET}{source}"));
        let name = "if(season==\"winter\")";
        let mut found = rules_in(&runtime);
        found.sort();
        let mut expected: Vec<String> = [
            ("", "car"),
            ("", "van"),
            ("#2", "van"),
            ("", "milk"),
            ("#2", "milk"),
            ("#3", "milk"),
        ]
        .map(|(number, instance)| format!("{name}{number}@{instance}"))
        .to_vec();
        expected.sort();
        assert_eq!(found, expected, "{source}");
        assert_eq!(
            value_in(
                &mut runtime,
                "season = \"winter\"\n\
                 [car, van, milk].map(v -> [v.tires, v.chains, v.heating])"
            ),
            json!([
                ["winter", null, null],
                ["winter", true, null],
                ["winter", true, true]
            ]),
            "{source}"
        );
    }
}

#[test]
fn a_rule_for_one_class_is_stated_again_without_touching_the_other() {
    let rules = "if season == \"winter\": $Vehicle.tires = 1\n\
                 if season == \"winter\": $Truck.tires = 2\n";
    for (again, count, expected) in [
        ("if season == \"winter\": $Vehicle.tires = 3", 3, [3, 3]),
        ("if season == \"winter\": $Truck.tires = 3", 3, [1, 3]),
        ("if season == \"winter\": $Truck.other = 3", 3, [1, 1]),
        ("if season == \"winter\": $Vehicle.other = 3", 3, [0, 2]),
        ("if season == \"winter\": $Truck.tires", 3, [1, 1]),
        ("if season == \"winter\": $Vehicle.tires", 3, [0, 2]),
        ("if season == \"winter\": pass", 4, [1, 2]),
    ] {
        let mut runtime = after(&format!(
            "{FLEET}car = Vehicle(tires=0)\nvan = Truck(tires=0)\n{rules}{again}"
        ));
        assert_eq!(rules_in(&runtime).len(), count, "{again}");
        assert_eq!(
            value_in(&mut runtime, "season = \"winter\"\n[car.tires, van.tires]"),
            json!(expected),
            "{again}"
        );
    }
    for (rule, again, expected) in [
        ("if on: $Vehicle.tires = 1", "if on: pass", json!(1)),
        (
            "if on: $Vehicle.tires = 1",
            "if on: $Vehicle.tires",
            json!(null),
        ),
        (
            "if $Vehicle.on: $Vehicle.tires = 1",
            "if $Vehicle.on: pass",
            json!(null),
        ),
    ] {
        let make = "van = Vehicle(on=false)";
        for lines in [[rule, make, again], [rule, again, make]] {
            let source = format!(
                "on = false\nclass Vehicle\n{}\non = true\nvan.on = true\nvan.tires",
                lines.join("\n")
            );
            assert_eq!(outcome(&source), Ok(expected.clone()), "{source}");
        }
    }
}

#[test]
fn a_new_instance_takes_up_the_rules_of_the_upper_class_first() {
    let upper = "if season == \"winter\": $Vehicle.tires = \"any\"";
    let lower = "if season == \"winter\": $Truck.tires = \"wide\"";
    let make = "van = Truck()";
    for (lines, expected) in [
        ([upper, lower, make], "wide"),
        ([lower, upper, make], "wide"),
        ([make, upper, lower], "wide"),
        ([make, lower, upper], "any"),
        ([upper, make, lower], "wide"),
        ([lower, make, upper], "any"),
    ] {
        let source = format!(
            "{FLEET}{}\nseason = \"winter\"\nvan.tires",
            lines.join("\n")
        );
        assert_eq!(outcome(&source), Ok(json!(expected)), "{source}");
    }
}

#[test]
fn a_rule_for_a_class_and_one_for_the_model_are_two_rules() {
    let mut runtime = after(&format!(
        "{FLEET}salt = 0\nif season == \"winter\": $Truck.chains = true\n\
         if season == \"winter\": salt = 1\nvan = Truck()"
    ));
    assert_eq!(
        rules_in(&runtime),
        ["if(season==\"winter\")", "if(season==\"winter\")@van"]
    );
    assert_eq!(
        value_in(&mut runtime, "season = \"winter\"\n[van.chains, salt]"),
        json!([true, 1])
    );
}

#[test]
fn rules_for_a_class_that_is_not_defined_yet_belong_to_the_model() {
    let model = "season = \"summer\"\ntires = \"all\"\n";
    let made = "class Van\nclass Car\nv = Van()\nc = Car()\nseason = \"winter\"\n";
    let van = "if season == \"winter\": $Van.tires = \"winter\"\n";
    let car = "if season == \"winter\": $Car.chains = true\n";
    let own = "if season == \"winter\": tires = \"winter\"\n";
    let read = "[v.tires, c.chains, tires]";
    for (rules, expected) in [
        ([van, car], json!([null, true, "all"])),
        ([car, van], json!(["winter", null, "all"])),
        ([van, own], json!([null, null, "winter"])),
        ([own, van], json!(["winter", null, "all"])),
    ] {
        let source = format!("{model}{}{made}{read}", rules.concat());
        assert_eq!(outcome(&source), Ok(expected), "{source}");
    }
}

#[test]
fn a_class_that_only_a_kept_value_names_tells_two_rules_apart() {
    let mut runtime = after(&format!(
        "{FLEET}rate = 1\nif $Vehicle.level.value > 5: a = rate * 2\n\
         if $Truck.level.value > 5: b = rate * 3\nt = Truck(level=7)"
    ));
    let names = ["if(7>5)@t", "if(7>5)#2@t"];
    assert_eq!(rules_in(&runtime), names);
    assert_eq!(value_in(&mut runtime, "rate = 10\n[a, b]"), json!([20, 30]));
    for (again, expected) in [
        ("if $Truck.level.value > 5: b = rate * 4", json!([200, 400])),
        (
            "if $Vehicle.level.value > 5: a = rate * 5",
            json!([500, 300]),
        ),
    ] {
        let mut runtime = runtime.clone();
        value_in(&mut runtime, again);
        let mut found = rules_in(&runtime);
        found.sort_by_key(String::len);
        assert_eq!(found, names, "{again}");
        assert_eq!(
            value_in(&mut runtime, "rate = 100\n[a, b]"),
            expected,
            "{again}"
        );
    }
}

#[test]
fn a_rule_belongs_to_the_first_class_that_it_names_anywhere() {
    for rule in [
        "if season == \"winter\": pass\nelse: $Truck.awning = 1",
        "if season == \"winter\": pass\nelse if season == \"summer\": $Truck.awning = 1",
        "if season == \"winter\": $Truck.chains = 1\nelse: $Vehicle.awning = 1",
    ] {
        let mut runtime = after(&format!(
            "{FLEET}if season == \"winter\": $Vehicle.tires = 1\n{rule}\n\
             car = Vehicle()\nvan = Truck()"
        ));
        assert_eq!(
            rules_in(&runtime),
            [
                "if(season==\"winter\")@car",
                "if(season==\"winter\")@van",
                "if(season==\"winter\")#2@van"
            ],
            "{rule}"
        );
        assert_eq!(
            value_in(
                &mut runtime,
                "season = \"winter\"\nbus = Truck()\n\
                 [car, van, bus].map(v -> [v.tires, v.awning])"
            ),
            json!([[1, null], [1, 1], [1, null]]),
            "{rule}"
        );
    }
}

#[test]
fn a_value_that_is_kept_later_changes_the_condition_and_its_name() {
    let mut runtime =
        after("xs = [1]\nflag = false\nn = 0\nif flag and xs.value == 5: n = n.value + 1");
    assert_eq!(rules_in(&runtime), ["if(flag&&xs.value==5)"]);
    value_in(&mut runtime, "xs = 5\nflag = true");
    assert_eq!(
        rules_in(&runtime),
        ["if(flag&&xs.value==5)", "if(flag&&5==5)"]
    );
    assert_eq!(
        value_in(&mut runtime, "flag = false\nflag = true\nn"),
        json!(3)
    );
}

#[test]
fn a_kept_value_that_equals_nothing_is_found_again() {
    let mut runtime = after(
        "nothing = 0 / 0\nn = 0\na = 0\nb = 0\nif n > 5 or nothing.value > 5: a = 1\n\
         if n > 5 or nothing.value > 5: b = 1",
    );
    assert_eq!(rules_in(&runtime).len(), 1);
    assert_eq!(value_in(&mut runtime, "n = 7\n[a, b]"), json!([0, 1]));
    let mut limits = after(
        "nothing = 0 / 0\nxs = [1]\na = 0\nb = 0\n\
         if xs.some(x -> x > 5) or nothing.value > 5: a = 1\n\
         if xs.some(x -> x > 6) or nothing.value > 5: b = 1\n\
         if xs.some(x -> x > 5) or nothing.value > 5: a = 2",
    );
    assert_eq!(rules_in(&limits).len(), 2);
    assert_eq!(value_in(&mut limits, "xs = [9]\n[a, b]"), json!([2, 1]));
}

#[test]
fn a_changed_limit_is_another_condition_when_its_value_is_kept() {
    let model = "x = 0\nlimit = 5\nclass Tank\nt = Tank(level=0)\n";
    gives(&[
        (
            &format!(
                "{model}p = 0\nq = 0\nif x > limit.value: p = 1\nlimit = 7\n\
                 if x > limit.value: q = 1\nx = 9\n[p, q]"
            ),
            json!([1, 1]),
        ),
        (
            &format!(
                "{model}if $Tank.level > limit.value: $Tank.high = 1\nlimit = 7\n\
                 u = Tank(level=6)\nt.level = 6\n[t.high, u.high]"
            ),
            json!([1, null]),
        ),
        (
            &format!(
                "{model}other = 5\nif $Tank.level > limit.value: $Tank.a = 1\n\
                 if $Tank.level > other.value: $Tank.b = 1\nt.level = 9\n[t.a, t.b]"
            ),
            json!([null, 1]),
        ),
    ]);
}

#[test]
fn an_instance_that_is_created_again_drops_a_rule_of_its_former_class_for_one_that_looks_alike() {
    let rules = "if season == \"winter\": $Vehicle.tires = \"winter\"\n\
                 if season == \"winter\": $Truck.chains = true\n\
                 if season == \"winter\": $Tanker.heating = true\n\
                 if season == \"winter\": $Kite.tail = true\n";
    for (made, rules_of_t, expected) in [
        ("t = Truck()\nt = Kite()", 1, json!([null, null, true])),
        ("t = Vehicle()\nt = Kite()", 1, json!([null, null, true])),
        ("t = Kite()\nt = Truck()", 2, json!(["winter", true, null])),
        (
            "t = Truck()\nt = Vehicle()",
            1,
            json!(["winter", null, null]),
        ),
        (
            "t = Vehicle()\nt = Truck()",
            2,
            json!(["winter", true, null]),
        ),
        ("t = Truck()\nt = Truck()", 2, json!(["winter", true, null])),
        (
            "t = Truck()\nt = Kite()\nt = Truck()",
            2,
            json!(["winter", true, null]),
        ),
        (
            "t = Tanker()\nt = Kite()\nt = Truck()",
            2,
            json!(["winter", true, null]),
        ),
        (
            "t = Truck()\ndelete t\nt = Kite()",
            1,
            json!([null, null, true]),
        ),
    ] {
        let mut runtime = after(&format!("{FLEET}{rules}{made}"));
        let mut found = rules_in(&runtime);
        found.sort_by_key(String::len);
        let names = ["if(season==\"winter\")@t", "if(season==\"winter\")#2@t"];
        assert_eq!(found, names[..rules_of_t], "{made}");
        assert_eq!(
            value_in(
                &mut runtime,
                "season = \"winter\"\n[t.tires, t.chains, t.tail]"
            ),
            expected,
            "{made}"
        );
    }
}

#[test]
fn a_rule_that_is_refused_leaves_its_name_to_the_next_one() {
    let mut runtime = after("xs = [6]\nlast = 0\nif xs.some(x -> x > 7): last = 1");
    let settled = runtime.clone();
    let undefined = "ReferenceError: missing is not defined (line 1, column 1)";
    for (refused, error) in [
        (
            "if xs.some(x -> x > 5): throw \"no\"",
            "no (line 1, column 1)",
        ),
        ("if xs.some(x -> x > 5): missing.name = 1", undefined),
        ("if xs.some(x -> x > missing): last = 2", undefined),
        ("[xs.push(9), missing]", undefined),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, refused),
            Err(error.to_owned()),
            "{refused}"
        );
        runtime_equivalence::assert_equivalent(&runtime, None, &settled, None);
    }
    let another = "if xs.some(x -> x > 3): last = last.value + 4";
    let again = "if xs.some(x -> x > 7): last = 3";
    for (stated, reached) in [
        (another.to_owned(), 5),
        (again.to_owned(), 3),
        (format!("{again}\n    {another}"), 7),
    ] {
        for tried in [
            format!("try:\n    {stated}\n    xs = [8]\n    throw last\ncatch e: e"),
            format!("suppose:\n    {stated}\n    xs = [8]\n    last"),
        ] {
            assert_eq!(value_in(&mut runtime, &tried), json!(reached), "{tried}");
            assert_eq!(rules_in(&runtime), ["if(xs.some(function()))"], "{tried}");
            let held = value_in(&mut runtime.clone(), "xs = [9]\nlast");
            assert_eq!(held, json!(1), "{tried}");
        }
    }
    value_in(&mut runtime, "if xs.some(x -> x > 8): last = 2");
    assert_eq!(
        rules_in(&runtime),
        ["if(xs.some(function()))", "if(xs.some(function()))#2"]
    );
    assert_eq!(value_in(&mut runtime, "xs = [9]\nlast"), json!(2));
}

#[test]
fn an_if_in_a_loop_or_a_branch_replaces_no_rule() {
    let model = "xs = [1]\non = true\np = 0\nif xs.some(x -> x > 5): p = 1\n";
    for (inner, expected) in [
        ("repeat 2: if xs.some(x -> x > 5): p = 2", 1),
        ("repeat 2: if xs.some(x -> x > 6): p = 2", 1),
        ("if on:\n    if xs.some(x -> x > 5): p = 2", 2),
        ("if on:\n    if xs.some(x -> x > 6): p = 2", 2),
    ] {
        let mut runtime = after(&format!("{model}{inner}"));
        assert_eq!(rules_in(&runtime)[0], "if(xs.some(function()))", "{inner}");
        assert_eq!(
            value_in(&mut runtime, "xs = [9]\np"),
            json!(expected),
            "{inner}"
        );
        value_in(&mut runtime, "on = false\np = 0\nxs = [1]");
        assert_eq!(value_in(&mut runtime, "xs = [9]\np"), json!(1), "{inner}");
    }
}

#[test]
fn an_if_that_a_rule_of_a_class_carries_out_removes_no_rule_of_the_instance() {
    let model = "on = false\nclass Vehicle\nclass Truck extends Vehicle\n";
    let rules = "if on: $Vehicle.tires = 1\nif on: $Truck.chains = 1\n";
    let make = "t = Truck(size=2)\n";
    for (outer, lamp) in [
        (
            "if $Truck.size > 0:\n    if on: $Truck.lamp = 1\n",
            json!(1),
        ),
        (
            "if $Truck.size > 5: pass\nelse:\n    if on: $Truck.lamp = 1\n",
            json!(1),
        ),
        (
            "if $Truck.size > 5: pass\nelse if on: $Truck.lamp = 1\n",
            json!(1),
        ),
        ("{ $Truck.kept = 1; if on: $Truck.lamp = 1 }\n", json!(1)),
        (
            "{ $Truck.kept = 1; repeat 2: if on: $Truck.lamp = 1 }\n",
            json!(1),
        ),
        (
            "when $Truck.size > 0:\n    if on: $Truck.lamp = 1\n",
            json!(null),
        ),
    ] {
        for order in [
            [rules, outer, make],
            [outer, rules, make],
            [make, rules, outer],
        ] {
            let source = format!("{model}{}", order.concat());
            let mut runtime = after(&source);
            let found = rules_in(&runtime);
            for name in ["if(on)@t", "if(on)#2@t"] {
                assert!(found.iter().any(|rule| rule == name), "{source}{found:?}");
            }
            assert_eq!(
                value_in(&mut runtime, "on = true\n[t.tires, t.chains, t.lamp]"),
                json!([1, 1, lamp]),
                "{source}"
            );
        }
    }
}

#[test]
fn rules_stated_in_a_try_or_a_hypothesis_find_each_other() {
    gives(&[
        (
            "xs = [1]\np = 0\nq = 0\ntry:\n    if xs.some(x -> x > 5): p = 1\n    \
             if xs.some(x -> x > 6): q = 1\ncatch e: pass\nxs = [9]\n[p, q]",
            json!([1, 1]),
        ),
        (
            "xs = [1]\np = 0\nq = 0\nif xs.some(x -> x > 5): p = 1\ntry:\n    \
             if xs.some(x -> x > 5): p = 2\n    if xs.some(x -> x > 6): q = 2\n\
             catch e: pass\nxs = [9]\n[p, q]",
            json!([2, 2]),
        ),
        (
            "xs = [1]\np = 0\nq = 0\nif xs.some(x -> x > 5): p = 1\nseen = suppose:\n    \
             if xs.some(x -> x > 5): p = 2\n    if xs.some(x -> x > 6): q = 2\n    xs = [9]\n    \
             [p, q]\nheld = seen.value\nxs = [9]\n[held, p, q]",
            json!([[2, 2], 1, 0]),
        ),
    ]);
}

#[test]
fn undoing_a_statement_gives_each_rule_its_name_and_its_branch_back() {
    let model = after(&format!(
        "{FLEET}if season == \"winter\": $Vehicle.tires = true\n\
         if season == \"winter\": $Truck.chains = true\n\
         if season == \"winter\": $Kite.tail = true\nvan = Truck()\n{LIMITS}"
    ));
    let acts = |runtime: &Runtime| {
        let mut runtime = runtime.clone();
        [
            "last",
            "xs = [6]\nlast",
            "xs = [7]\nlast",
            "xs = [8]\nlast",
            "xs = [9]\nlast",
            "season = \"winter\"\n[van.tires, van.chains, van.tail]",
        ]
        .map(|change| value_in(&mut runtime, change))
    };
    let settled = json!([0, 1, 2, 3, 3, [true, true, null]]);
    for (input, changed) in [
        (
            "if xs.some(x -> x > 5): last = 4",
            json!([0, 4, 4, 4, 4, [true, true, null]]),
        ),
        (
            "if xs.some(x -> x > 6): pass",
            json!([0, 1, 1, 3, 3, [true, true, null]]),
        ),
        (
            "if xs.some(x -> x > 7): last = 4",
            json!([0, 1, 2, 4, 4, [true, true, null]]),
        ),
        (
            "if xs.some(x -> x > 8): last = 4",
            json!([0, 1, 2, 3, 4, [true, true, null]]),
        ),
        (
            "if xs.some(x -> x > 8): last = 4\nif xs.some(x -> x > 5): last = 5",
            json!([0, 5, 5, 5, 5, [true, true, null]]),
        ),
        (
            "if season == \"winter\": $Truck.chains = 1\n\
             if season == \"winter\": $Vehicle.tires = 1",
            json!([0, 1, 2, 3, 3, [1, 1, null]]),
        ),
        ("xs = [9]", json!([3, 1, 2, 3, 3, [true, true, null]])),
        ("van = Kite()", json!([0, 1, 2, 3, 3, [null, null, true]])),
    ] {
        let mut runtime = model.clone();
        let (_, mut change) = runtime.run_undoable(input).unwrap();
        assert_eq!(json!(acts(&runtime)), changed, "{input}");
        change.rollback(&mut runtime.state, &mut runtime.graph);
        runtime_equivalence::assert_equivalent(&runtime, None, &model, None);
        assert_eq!(json!(acts(&runtime)), settled, "{input}");
    }
}

#[test]
fn two_rules_that_look_alike_can_refuse_write_and_feed_each_other() {
    gives(&[
        (
            "xs = [1]\nif xs.some(x -> x > 5): throw \"limit\"\n\
             if xs.some(x -> x > 7): throw \"alarm\"\nsaid = 0\ntry: xs = [6]\n\
             catch e: said = e\n[xs[0], said]",
            json!([1, "limit"]),
        ),
        (
            "n = 0\nlow = false\nif n - (5 - 3) > 5: low = true\n\
             if n - 5 - 3 > 5: high = true\nn = 8\nlow",
            json!(true),
        ),
        (
            "xs = [1]\nlight = \"off\"\nif xs.some(x -> x > 5): light = \"yellow\"\n\
             if xs.some(x -> x > 7): light = \"red\"\nxs = [6]\nlight",
            json!("yellow"),
        ),
    ]);
    let mut runtime = after(
        "xs = [1]\na = 0\nb = 0\nif xs.some(x -> x > 5): a = b + 1\n\
         if xs.some(x -> x > 6): b = a + 1",
    );
    let settled = runtime.clone();
    let error = runtime.run("xs = [9]").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "Propagation did not settle");
    runtime_equivalence::assert_equivalent(&runtime, None, &settled, None);
}

#[test]
fn compiled_rules_and_clones_find_the_same_rule() {
    let high = CompiledProgram::new("if xs.some(x -> x > 5): p = 1").unwrap();
    let higher = CompiledProgram::new("if xs.some(x -> x > 6): q = 1").unwrap();
    let mut first = after("xs = [1]\np = 0\nq = 0");
    first.run_compiled(&high).unwrap();
    first.run_compiled(&higher).unwrap();
    let mut second = first.clone();
    first.run_compiled(&high).unwrap();
    assert_eq!(rules_in(&first).len(), 2);
    value_in(&mut second, "if xs.some(x -> x > 5): pass");
    assert_eq!(rules_in(&second).len(), 2);
    assert_eq!(value_in(&mut first, "xs = [9]\n[p, q]"), json!([1, 1]));
    assert_eq!(value_in(&mut second, "xs = [9]\n[p, q]"), json!([0, 1]));
}

#[test]
fn rules_that_look_alike_take_the_steps_of_rules_that_do_not() {
    let model = |rule: &dyn Fn(usize) -> String| {
        let rules: String = (0..40).map(rule).collect();
        format!("xs = [1]\nn = 0\n{rules}")
    };
    let alike = model(&|limit| format!("if xs.some(x -> x > {limit}): m{limit} = 1\n"));
    let apart =
        model(&|limit| format!("if xs.some(x -> x > {limit}) and {limit} >= 0: m{limit} = 1\n"));
    let [alike, apart] = [alike, apart].map(|source| {
        let mut runtime = Runtime::new();
        let stated = spent_in(&mut runtime, &source);
        assert_eq!(rules_in(&runtime).len(), 40);
        let unrelated = spent_in(&mut runtime, "n = 1");
        let changed = spent_in(&mut runtime, "xs = [99]");
        [stated, unrelated, changed]
    });
    assert_eq!(alike, apart);
}

struct Workspace(PathBuf);

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-conditional-identity-{label}-{}",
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

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn files_show_each_rule_with_its_number() {
    let workspace = Workspace::new("files");
    let model = "class Room\nif $Room.temps.some(t -> t > 30): $Room.fan = true\n\
                 if $Room.temps.some(t -> t < 5): $Room.heater = true\n\
                 attic = Room(temps=[2, 35])\n[attic.fan, attic.heater]";
    let run = |options: &[&str]| {
        let output = workspace.run(model, options);
        assert!(output.status.success(), "{options:?} {output:?}");
        text_of(&output.stdout)
    };
    assert_eq!(run(&["--json"]).trim_end(), "[true,true]");
    assert_eq!(run(&["--check"]), "");
    let name = "if($Room.temps.some(function()))";
    let graph = run(&["--graph"]);
    for lines in [
        format!("    updates  {name}@attic, {name}#2@attic\n"),
        format!("  {name}@attic [if]\n    reads    attic.temps\n"),
        format!("  {name}#2@attic [if]\n    reads    attic.temps\n"),
    ] {
        assert!(graph.contains(&lines), "{lines}\n{graph}");
    }
    let state = run(&["--state"]);
    assert!(state.contains("class Room (1 instance)"), "{state}");
    assert!(!state.contains("if("), "{state}");
    let dot = run(&["--dot"]);
    for label in [
        format!("[label=\"{name}@attic [if]\"]"),
        format!("[label=\"{name}#2@attic [if]\"]"),
    ] {
        assert!(dot.contains(&label), "{label}\n{dot}");
    }
}

#[test]
fn a_trace_names_the_rule_that_failed() {
    let workspace = Workspace::new("traces");
    let fan = "if $Room.temps.some(t -> t > 30) and extra: $Room.fan = true";
    let fire = "if $Room.temps.some(t -> t > 90) and extra: throw \"fire\"";
    let hot = "attic = Room(temps=[95])";
    let mild = "attic = Room(temps=[20])";
    let kept = |rule: &str| rule.replace("extra", "extra.value");
    let class = "if($Room.temps.some(function())&&extra)#2@attic";
    let value = "if($Room.temps.some(function())&&extra.value)#2@attic";
    let failing = "if $Room.temps.some(t -> t.missing()) and extra: $Room.fan = false";
    for (lines, name) in [
        (vec![fan, fire, hot], class.to_string()),
        (vec![hot, fan, fire], class.to_string()),
        (
            vec![mild, fan, fire, "attic.temps = [95]"],
            class.to_string(),
        ),
        (vec![fan, failing, hot], class.to_string()),
        (
            vec![&kept(fan), hot, "delete extra", &kept(fire)],
            value.to_string(),
        ),
        (
            vec![
                "temps = [20]",
                "if temps.some(t -> t > 30): fan = true",
                "if temps.some(t -> t > 90): throw \"fire\"",
                "temps = [95]",
            ],
            "if(temps.some(function()))#2".to_string(),
        ),
        (
            vec![
                "class Vehicle",
                "class Truck extends Vehicle",
                "van = Truck()",
                "if van.id and extra.value: $Vehicle.tires = 1",
                "delete extra",
                "if van.id and extra.value: $Truck.chains = 1",
            ],
            "if(van.id&&extra.value)#2@van".to_string(),
        ),
    ] {
        let model = format!("class Room\nextra = [1]\n{}", lines.join("\n"));
        let output = workspace.run(&model, &["--error-trace"]);
        assert_eq!(output.status.code(), Some(1), "{model}");
        let trace = text_of(&output.stderr);
        assert!(
            trace.contains(&format!("\n  in {name}\n")),
            "{model}\n{trace}"
        );
        let output = workspace.run(&model, &["--error-trace", "--error-format", "json"]);
        let report: Json = serde_json::from_str(text_of(&output.stderr).trim()).unwrap();
        assert_eq!(report["trace"][0]["node"], json!(name), "{model}");
    }
}

#[test]
fn a_session_undoes_and_redoes_rules_that_look_alike() {
    let workspace = Workspace::new("session");
    let session = "xs = [1]\np = 0\nq = 0\nif xs.some(x -> x > 5): p = 1\n\
                   if xs.some(x -> x > 6): q = 1\n.undo\n.redo\nif xs.some(x -> x > 5): p = 2\n\
                   if xs.some(x -> x > 0): throw \"no\"\nxs = [9]\n[p, q]\n.undo\n.undo\n\
                   xs = [9]\n[p, q]\n.undo\n.undo\nxs = [9]\n[p, q]\n.undo\n.redo\n[p, q]\n.exit\n";
    let output = workspace.session(&["--plain"], session);
    assert_eq!(text_of(&output.stderr), "no (line 1, column 1)\n");
    let shown = text_of(&output.stdout);
    let shown: Vec<&str> = shown
        .lines()
        .filter(|line| line.contains(',') || line.contains("did '"))
        .collect();
    assert_eq!(
        shown,
        [
            "Undid 'if xs.some(x -> x > 6): q = 1'.",
            "Redid 'if xs.some(x -> x > 6): q = 1'.",
            "2,1",
            "Undid 'xs = [9]'.",
            "Undid 'if xs.some(x -> x > 5): p = 2'.",
            "1,1",
            "Undid 'xs = [9]'.",
            "Undid 'if xs.some(x -> x > 6): q = 1'.",
            "1,0",
            "Undid 'xs = [9]'.",
            "Redid 'xs = [9]'.",
            "1,0",
        ]
    );
}

#[test]
fn a_saved_session_brings_both_rules_back() {
    let workspace = Workspace::new("saved");
    let typed = "xs = [1]\np = 0\nq = 0\nif xs.some(x -> x > 5): p = 1\n\
                 if xs.some(x -> x > 6): q = 1\nif xs.some(x -> x > 5): p = 2\n.save saved.nuc\n";
    let saving = workspace.session(&["--plain"], typed);
    assert!(
        text_of(&saving.stdout).contains("Saved 6 inputs to saved.nuc."),
        "{saving:?}"
    );
    let loaded = workspace.session(
        &["--plain"],
        ".load saved.nuc\nxs = [6]\n[p, q]\nxs = [9]\n[p, q]\n.graph\nxs\n",
    );
    assert_eq!(text_of(&loaded.stderr), "");
    let shown = text_of(&loaded.stdout);
    for name in [
        "\n  if(xs.some(function())) [if]\n",
        "\n  if(xs.some(function()))#2 [if]\n",
    ] {
        assert!(shown.contains(name), "{name}\n{shown}");
    }
    let pairs: Vec<&str> = shown.lines().filter(|line| line.len() == 3).collect();
    assert_eq!(pairs, ["2,0", "2,1"]);
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.roll(items.len())]
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.roll(100) < percent
    }
}

const CLASSES: [&str; 3] = ["Box", "Crate", "Bin"];
const SHARED: [&str; 11] = [
    "(x + 1) * 2 > 7",
    "x + 1 * 2 > 7",
    "x - (1 - 2) > 3",
    "x - 1 - 2 > 3",
    "xs.some(v -> v > 5)",
    "xs.some(v -> v < 2)",
    "xs.some(v -> v == 3)",
    "Box.some(v -> v.n > 5)",
    "Box.some(v -> v.n < 2)",
    "[v for v in xs if v > 3].length > 0",
    "on",
];
const OWNED: [&str; 7] = [
    "($C.n + 1) * 2 > 7",
    "$C.n + 1 * 2 > 7",
    "$C.l.some(v -> v > 5)",
    "$C.l.some(v -> v < 2)",
    "[v for v in $C.l if v > 3].length > 0",
    "[v for v in $C.l if v < 2].length > 0",
    "$C.n > 3",
];

#[derive(Clone)]
struct Rule {
    condition: String,
    class: Option<&'static str>,
}

#[derive(Default)]
struct Twin {
    plain: String,
    tagged: String,
    tags: HashMap<(String, Option<&'static str>), usize>,
    stated: Vec<Rule>,
    values: usize,
}

impl Twin {
    fn line(&mut self, text: &str) {
        self.plain.push_str(text);
        self.tagged.push_str(text);
    }

    fn body(&mut self, dice: &mut Dice, class: Option<&str>) -> String {
        self.values += 1;
        let value = self.values;
        let target = match class {
            Some(class) => format!("${class}.{}", dice.pick(&["p", "q"])),
            None => dice.pick(&["m0", "m1", "m2"]).to_string(),
        };
        match dice.roll(6) {
            0 => format!("{target} = {value} else: {target} = -{value}"),
            1 if class.is_none() => format!("throw \"law {value}\""),
            2 => format!("if on: {target} = {value}"),
            _ => format!("{target} = {value}"),
        }
    }

    fn rule(&mut self, dice: &mut Dice, indent: &str) {
        let rule = if !self.stated.is_empty() && dice.chance(35) {
            self.stated[dice.roll(self.stated.len())].clone()
        } else {
            let class = dice.chance(55).then(|| dice.pick(&CLASSES));
            let condition = match class {
                Some(class) if dice.chance(60) => {
                    dice.pick(&OWNED).replace("$C", &format!("${class}"))
                }
                _ => dice.pick(&SHARED).to_string(),
            };
            Rule { condition, class }
        };
        let next = self.tags.len();
        let tag = *self
            .tags
            .entry((rule.condition.clone(), rule.class))
            .or_insert(next);
        let body = self.body(dice, rule.class);
        let condition = &rule.condition;
        self.plain
            .push_str(&format!("{indent}if {condition}: {body}\n"));
        self.tagged.push_str(&format!(
            "{indent}if {condition} and tag{tag} == 1: {body}\n"
        ));
        self.stated.push(rule);
    }

    fn change(&mut self, dice: &mut Dice, indent: &str) {
        let number = dice.roll(10);
        let class = dice.pick(&CLASSES);
        let place = format!("{}{}", dice.pick(&["old", "new"]), class);
        let text = match dice.roll(8) {
            0 | 1 => format!("x = {number}"),
            2 | 3 => format!("xs = [{number}, {}]", dice.roll(10)),
            4 => format!("on = {}", dice.pick(&["true", "false"])),
            5 => format!("for it in {class}: it.n = {number}"),
            6 => format!("for it in {class}: it.l = [{number}]"),
            _ => format!("{place} = {class}(n={number}, l=[{number}], p=0, q=0)"),
        };
        self.line(&format!(
            "{indent}try: {text}\n{indent}catch problem: said = problem\n"
        ));
    }

    fn step(&mut self, dice: &mut Dice, number: usize) {
        match dice.roll(if number < 8 { 8 } else { 14 }) {
            0..=3 => {
                self.line("try:\n");
                self.rule(dice, "    ");
                self.line("catch problem: said = problem\n");
            }
            4 => {
                self.line("try:\n");
                self.rule(dice, "    ");
                self.change(dice, "    ");
                self.rule(dice, "    ");
                self.line("    throw \"no\"\ncatch problem: said = problem\n");
            }
            5 => {
                self.line("try:\n    seen = suppose:\n");
                self.rule(dice, "        ");
                self.change(dice, "        ");
                self.line("        [m0, m1, m2, x]\ncatch problem: said = problem\n");
            }
            6 => {
                self.line(&format!("def f{number}():\n"));
                self.rule(dice, "    ");
                self.line(&format!(
                    "try: f{number}()\ncatch problem: said = problem\n"
                ));
            }
            7 => {
                self.line("try:\n    repeat 2:\n");
                self.rule(dice, "        ");
                self.line("catch problem: said = problem\n");
            }
            _ => self.change(dice, ""),
        }
        self.line("trail := trail.concat([[m0, m1, m2, said, seen, Box.map(v -> [v.p, v.q])]])\n");
    }
}

#[test]
fn generated_rules_act_as_when_no_two_of_them_look_alike() {
    let mut alike = 0;
    let mut restated = 0;
    for seed in 1..=300 {
        let mut dice = Dice(u64::wrapping_mul(seed, 0x9E37_79B9_7F4A_7C15));
        let mut twin = Twin::default();
        for number in 0..18 + dice.roll(8) {
            twin.step(&mut dice, number);
        }
        let start = "class Box\nclass Crate extends Box\nclass Bin extends Crate\nx = 0\nxs = [2]\n\
                     on = false\nm0 = 0\nm1 = 0\nm2 = 0\nsaid = 0\nseen = 0\ntrail = []\n\
                     oldBox = Box(n=0, l=[2], p=0, q=0)\n\
                     oldCrate = Crate(n=0, l=[2], p=0, q=0)\n\
                     oldBin = Bin(n=0, l=[2], p=0, q=0)\n";
        let tags: String = (0..twin.tags.len())
            .map(|tag| format!("tag{tag} = 1\n"))
            .collect();
        let mut plain = after(start);
        let mut tagged = after(&format!("{start}{tags}"));
        let expected = value_in(&mut tagged, &format!("{}trail", twin.tagged));
        let found = value_in(&mut plain, &format!("{}trail", twin.plain));
        assert_eq!(found, expected, "seed {seed}\n{}", twin.plain);
        let rules = rules_in(&plain);
        assert_eq!(rules.len(), rules_in(&tagged).len(), "seed {seed}");
        alike += usize::from(rules.iter().any(|rule| rule.contains(")#")));
        restated += usize::from(twin.stated.len() > twin.tags.len());
    }
    assert!(alike > 150, "{alike} programs hold rules that look alike");
    assert!(restated > 150, "{restated} programs state a rule again");
}

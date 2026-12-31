mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;
use serde_json::{Value, json};

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid gathers touching cells into shapes with clusters",
    "Nucleoid finds the parts of a building that open doors connect with clusters",
    "Nucleoid gathers words by their first letter with clusters",
    "Nucleoid groups the pack sizes of each shop that fill each other with clusters in a class level rule",
];
const REFERENCE_TITLE: &str =
    "Nucleoid links people through parents and friends into circles with clusters";
const FEATURES_TITLE: &str = "Clusters join the flights that connect";
const EXAMPLES_TITLE: &str = "Clusters gather the words that compounds join";

const FUNCTION_ERROR: &str = "clusters expects a function";
const BANNER_END: &str = "Type .help for available commands.\n";

const TRUTHY: [&str; 6] = ["true", "1", "-1", "\"0\"", "[]", "{}"];
const FALSY: [&str; 5] = ["false", "0", "\"\"", "null", "0 / 0"];

const KINDS_OF_KEYS: [&[(&str, Option<usize>)]; 6] = [
    &[
        ("0", Some(0)),
        ("-0", Some(0)),
        ("5", Some(1)),
        ("Date(5)", Some(1)),
        ("2.5", Some(2)),
        ("0 / 0", None),
    ],
    &[
        ("\"\"", Some(0)),
        ("\"5\"", Some(1)),
        ("\"a\"", Some(2)),
        ("\"A\"", Some(3)),
    ],
    &[("true", Some(0)), ("false", Some(1))],
    &[("ann", Some(0)), ("bob", Some(1)), ("Item", Some(2))],
    &[
        ("[1, 2]", Some(0)),
        ("[2, 1]", Some(1)),
        ("[1, 2, 3]", Some(2)),
        ("[]", Some(3)),
    ],
    &[("null", Some(0)), ("o.missing", Some(0))],
];
const COMPARED_BY_CONTENT: [(&str, Option<usize>); 8] = [
    ("{a: 1}", Some(0)),
    ("{a: 2}", Some(1)),
    ("{}", Some(2)),
    ("[{a: 1}]", Some(3)),
    ("[{a: 2}]", Some(4)),
    ("[null]", Some(5)),
    ("[o.missing]", Some(5)),
    ("[0 / 0]", None),
];

type Outcome = Result<Value, (ErrorKind, String)>;

#[derive(Deserialize)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

struct Draws(u64);

impl Draws {
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.draw() % u64::try_from(limit).unwrap()).unwrap()
    }

    fn pick<T: Copy>(&mut self, choices: &[T]) -> T {
        choices[self.below(choices.len())]
    }
}

struct Relation {
    links: Vec<Vec<bool>>,
    table: String,
}

impl Relation {
    fn new(draws: &mut Draws, size: usize, odds: usize) -> Self {
        let links: Vec<Vec<bool>> = (0..size)
            .map(|_| (0..size).map(|_| draws.below(odds) == 0).collect())
            .collect();
        let rows: Vec<String> = links
            .iter()
            .map(|row| {
                let cells: Vec<&str> = row
                    .iter()
                    .map(|linked| draws.pick(if *linked { &TRUTHY[..] } else { &FALSY[..] }))
                    .collect();
                format!("[{}]", cells.join(", "))
            })
            .collect();
        Self {
            links,
            table: format!("[{}]", rows.join(", ")),
        }
    }
}

fn merged(count: usize, linked: impl Fn(usize, usize) -> bool) -> Vec<Vec<usize>> {
    let mut labels: Vec<usize> = (0..count).collect();
    for left in 0..count {
        for right in 0..count {
            if left != right && linked(left, right) {
                let kept = labels[left].min(labels[right]);
                let dropped = labels[left].max(labels[right]);
                for label in &mut labels {
                    if *label == dropped {
                        *label = kept;
                    }
                }
            }
        }
    }
    let mut clusters: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (item, label) in labels.into_iter().enumerate() {
        clusters.entry(label).or_default().push(item);
    }
    clusters.into_values().collect()
}

fn items_of(clusters: &[Vec<usize>], items: &[usize]) -> Vec<Vec<usize>> {
    clusters
        .iter()
        .map(|cluster| cluster.iter().map(|position| items[*position]).collect())
        .collect()
}

fn are_together(clusters: &[Vec<usize>], left: usize, right: usize) -> bool {
    clusters
        .iter()
        .any(|cluster| cluster.contains(&left) && cluster.contains(&right))
}

fn integral(value: Value) -> Value {
    match value {
        Value::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => json!(float as i64),
            _ => Value::Number(number),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(integral).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, integral(value)))
                .collect(),
        ),
        other => other,
    }
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Outcome {
    match runtime.run(source) {
        Ok(value) => {
            let text = runtime.serialize_json(&value).unwrap();
            Ok(integral(serde_json::from_str(&text).unwrap()))
        }
        Err(error) => Err((error.kind(), error.message())),
    }
}

fn evaluate(source: &str) -> Value {
    outcome_in(&mut Runtime::new(), source).unwrap_or_else(|error| panic!("{source}\n{error:?}"))
}

fn assert_values(rows: &[(&str, Value)]) {
    for (source, expected) in rows {
        assert_eq!(evaluate(source), *expected, "{source}");
    }
}

fn assert_error(source: &str, kind: ErrorKind, message: &str, line: usize) {
    let error = Runtime::new().run(source).expect_err(source);
    assert_eq!(error.kind(), kind, "{source}");
    assert_eq!(error.message(), message, "{source}");
    assert_eq!(error.position(), Some(Position::new(line, 1)), "{source}");
}

fn steps(source: &str) -> u64 {
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(u64::MAX));
    runtime.run(source).expect(source);
    runtime.step_usage().unwrap().spent()
}

fn numbers(count: usize) -> String {
    format!("{:?}", (0..count).collect::<Vec<usize>>())
}

fn documents() -> [Vec<common::Case>; 4] {
    [
        common::cases(include_str!("../nucleoid.spec.md")),
        common::cases(include_str!("reference.md")),
        common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
    ]
}

fn section(document: &str, heading: &str) -> String {
    let document = document.replace("\r\n", "\n");
    let (_, section) = document
        .split_once(&format!("\n{heading}\n"))
        .unwrap_or_else(|| panic!("{heading}"));
    let level = heading.split(' ').next().unwrap();
    let end = section
        .find(&format!("\n{level} "))
        .unwrap_or(section.len());
    section[..end].to_string()
}

fn contract() -> String {
    let section = section(
        include_str!("../nucleoid.spec.md"),
        "## List and population clusters",
    );
    section.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn a_relation_gives_the_groups_that_merging_its_links_gives() {
    let mut draws = Draws(291);
    let mut one_sided = 0;
    let mut carried = 0;
    for round in 0..600 {
        let values = 1 + draws.below(9);
        let relation = Relation::new(&mut draws, values, [2, 4, 8, 16, 32][round % 5]);
        let items: Vec<usize> = (0..draws.below(13)).map(|_| draws.below(values)).collect();
        let linked = |left: usize, right: usize| relation.links[items[left]][items[right]];
        let expected = merged(items.len(), linked);
        let forward = merged(items.len(), |left, right| {
            left < right && linked(left, right)
        });
        let backward = merged(items.len(), |left, right| {
            left > right && linked(left, right)
        });
        one_sided += usize::from(forward != expected && backward != expected);
        carried += usize::from(expected.iter().any(|cluster| {
            cluster.iter().any(|&left| {
                cluster
                    .iter()
                    .any(|&right| left != right && !linked(left, right) && !linked(right, left))
            })
        }));
        let source = format!(
            "table = {}\n{items:?}.clusters((a, b) -> table[a][b])",
            relation.table
        );
        let expected = json!(items_of(&expected, &items));
        assert_eq!(evaluate(&source), expected, "{source}");
    }
    assert!(one_sided > 50 && carried > 50, "{one_sided} {carried}");
}

#[test]
fn a_relation_is_asked_only_about_items_that_are_still_apart_and_once_in_each_order() {
    let mut draws = Draws(2912);
    for round in 0..200 {
        let count = draws.below(10);
        let relation = Relation::new(&mut draws, count, [2, 5, 12, 60][round % 4]);
        let source = format!(
            "table = {}\nlog = []\ndef link(a, b):\n    log.push([a, b])\n    return table[a][b]\n[{}.clusters(link), log]",
            relation.table,
            numbers(count)
        );
        let (clusters, calls): (Vec<Vec<usize>>, Vec<(usize, usize)>) =
            serde_json::from_value(evaluate(&source)).unwrap();
        let expected = merged(count, |left, right| relation.links[left][right]);
        assert_eq!(clusters, expected, "{source}");

        let mut asked = BTreeSet::new();
        let mut found = BTreeSet::new();
        for (left, right) in calls {
            let known = merged(count, |left, right| found.contains(&(left, right)));
            assert!(
                !are_together(&known, left, right),
                "{left} {right} {source}"
            );
            assert!(asked.insert((left, right)), "{left} {right} {source}");
            if relation.links[left][right] {
                found.insert((left, right));
            }
        }
        for left in 0..count {
            for right in 0..count {
                let is_open = !are_together(&expected, left, right);
                assert!(
                    !is_open || asked.contains(&(left, right)),
                    "{left} {right} {source}"
                );
            }
        }
    }
}

#[test]
fn a_key_is_read_once_for_every_item_in_order() {
    assert_values(&[
        (
            "log = []\ndef key(item):\n    log.push(item)\n    return item % 2\n[[3, 1, 2, 3].clusters(key), log]",
            json!([[[3, 1, 3], [2]], [3, 1, 2, 3]]),
        ),
        (
            "runs = 0\ndef same():\n    runs := runs + 1\n    return 0\n[[7, 8, 9].clusters(same), runs]",
            json!([[[7, 8, 9]], 3]),
        ),
    ]);
}

#[test]
fn a_key_costs_one_call_for_each_item_and_a_relation_one_for_each_ordered_pair() {
    let cost = |count: usize, function: &str| {
        let calls = steps(&format!("{}.clusters({function})", numbers(count)))
            - steps(&format!("{}.clusters({function})", numbers(0)));
        u32::try_from(calls).unwrap()
    };
    let key = cost(1, "x -> x");
    let relation = cost(2, "(a, b) -> false") / 2;
    assert!(key > 0 && relation > 0);
    assert_eq!(cost(1, "(a, b) -> false"), 0);
    for count in [3_u32, 10, 40] {
        let items = usize::try_from(count).unwrap();
        assert_eq!(cost(items, "x -> x"), key * count);
        assert_eq!(
            cost(items, "(a, b) -> false"),
            relation * count * (count - 1)
        );
    }
}

fn keyed_items(draws: &mut Draws, pool: &[(&str, Option<usize>)]) -> (String, Vec<Vec<usize>>) {
    let keys: Vec<(&str, Option<usize>)> = (0..draws.below(12)).map(|_| draws.pick(pool)).collect();
    let written: Vec<&str> = keys.iter().map(|(key, _)| *key).collect();
    let clusters = merged(keys.len(), |left, right| {
        keys[left].1.is_some() && keys[left].1 == keys[right].1
    });
    let source = format!(
        "class Item\nann = Item()\nbob = Item()\no = {{}}\nkeys = [{}]\nitems = {}\n",
        written.join(", "),
        numbers(keys.len())
    );
    (source, clusters)
}

#[test]
fn a_key_gives_the_clusters_of_the_relation_that_compares_it() {
    let mut draws = Draws(2914);
    for round in 0..300 {
        let pool = KINDS_OF_KEYS[round % KINDS_OF_KEYS.len()];
        let (start, clusters) = keyed_items(&mut draws, pool);
        let source = format!(
            "{start}[items.clusters(i -> keys[i]), items.clusters((i, j) -> keys[i] == keys[j])]"
        );
        assert_eq!(evaluate(&source), json!([clusters, clusters]), "{source}");
    }
}

#[test]
fn keys_of_every_kind_are_equal_exactly_where_distinct_calls_them_equal() {
    let mut pool = Vec::new();
    let mut classes = 0;
    for kind in KINDS_OF_KEYS.iter().chain(&[&COMPARED_BY_CONTENT[..]]) {
        pool.extend(
            kind.iter()
                .map(|(key, class)| (*key, class.map(|class| classes + class))),
        );
        classes += kind.len();
    }
    let mut draws = Draws(2915);
    for _ in 0..300 {
        let (start, clusters) = keyed_items(&mut draws, &pool);
        let source = format!(
            "{start}[items.clusters(i -> keys[i]), keys.clusters(k -> k).length, keys.distinct().length]"
        );
        assert_eq!(
            evaluate(&source),
            json!([clusters, clusters.len(), clusters.len()]),
            "{source}"
        );
    }
    assert_values(&[
        (
            "xs = [0, \"\", false]\n[xs.clusters(x -> x).length, xs.clusters((a, b) -> a == b).length]",
            json!([3, 1]),
        ),
        (
            "xs = [{a: 1}, {a: 1}]\n[xs.clusters(x -> x).length, xs.clusters((a, b) -> a == b).length]",
            json!([1, 2]),
        ),
        (
            "p = {n: 1}\nq = {n: 2}\ndef key(item):\n    if item == 3: q.n := 1\n    return item == 1 ? p : q\n[[1, 2, 3].clusters(key).length, [1, 2, 3].distinct(key).length]",
            json!([1, 1]),
        ),
        (
            "o = {}\nks = [{a: null}, {b: null}, {a: o.missing, b: null}]\n[ks.clusters(k -> k).map(g -> g.length), ks.distinct().length]",
            json!([[2, 1], 2]),
        ),
        (
            "a = {k: null, m: 1}\nb = {k: {}.none, m: 1, z: 5}\n[[a, b].clusters(k -> k).length, [b, a].clusters(k -> k).length, [a, b].distinct().length, [b, a].distinct().length]",
            json!([1, 2, 1, 2]),
        ),
        (
            "[[1, 1].clusters(n -> x -> x).length, [1, 1].clusters(n -> /a/).length]",
            json!([2, 2]),
        ),
    ]);
}

#[test]
fn a_function_that_can_take_two_items_is_a_relation() {
    for function in [
        "(a, b) -> a + 1 == b",
        "(a, b) => a + 1 == b",
        "lambda a, b: a + 1 == b",
        "function(a, b) { return a + 1 == b }",
        "next",
        "(a, b, c) -> c == null and a + 1 == b",
        "(a, b, c = 1) -> a + c == b",
        "(a, b = 9) -> a + 1 == b",
        "(a = 9, b = 9) -> a + 1 == b",
        "(...pair) -> pair.length == 2 and pair[0] + 1 == pair[1]",
        "(a, ...others) -> others.length == 1 and a + 1 == others[0]",
    ] {
        let source = format!("def next(a, b) => a + 1 == b\n[1, 5, 2].clusters({function})");
        assert_eq!(evaluate(&source), json!([[1, 2], [5]]), "{source}");
    }
    assert_values(&[
        ("[1, 2, 1].clusters((==))", json!([[1, 1], [2]])),
        (
            "[[1, 2], [5, 5], [2, 3]].clusters(([a, b], [c, d]) -> b == c)",
            json!([[[1, 2], [2, 3]], [[5, 5]]]),
        ),
    ]);
}

#[test]
fn a_function_of_one_item_or_none_gives_a_key() {
    for function in [
        "x -> x % 2",
        "(x) => x % 2",
        "lambda x: x % 2",
        "function(x) { return x % 2 }",
        "odd",
        "(x = 2) -> x % 2",
        "% 2",
    ] {
        let source = format!("def odd(x) => x % 2\n[1, 2, 3].clusters({function})");
        assert_eq!(evaluate(&source), json!([[1, 3], [2]]), "{source}");
    }
    assert_values(&[
        ("[1, 2, 3].clusters(() -> 0)", json!([[1, 2, 3]])),
        ("[1, 3, 2, 4].clusters(> 2)", json!([[1, 2], [3, 4]])),
        (
            "[[1, 2], [2, 2], [1, 3]].clusters(([a, b]) -> a)",
            json!([[[1, 2], [1, 3]], [[2, 2]]]),
        ),
        (
            "[{k: 1}, {k: 2}, {k: 1}].clusters(.k)",
            json!([[{"k": 1}, {"k": 1}], [{"k": 2}]]),
        ),
    ]);
}

#[test]
fn every_argument_that_is_not_a_function_raises_one_error_at_its_statement() {
    for argument in [
        "",
        "3",
        "0 / 0",
        "\"x\"",
        "\"\"",
        "true",
        "false",
        "null",
        "[x -> x]",
        "[]",
        "{}",
        "o",
        "o.missing",
        "item",
        "Item",
        "Date(2)",
        "/a/",
    ] {
        for receiver in ["[]", "[1]", "[1, 2]", "Item", "$Item", "Nobody"] {
            let source = format!(
                "class Item\nclass Nobody\nitem = Item()\no = {{}}\ngroups = {receiver}.clusters({argument})"
            );
            assert_error(&source, ErrorKind::Type, FUNCTION_ERROR, 5);
        }
    }
}

#[test]
fn the_receiver_comes_first_then_every_argument_then_the_calls() {
    let start = "log = []\ndef note(name, value):\n    log.push(name)\n    return value\ndef key(item):\n    log.push(item)\n    return item\nnothing = null\n";
    for (call, expected) in [
        (
            "note(\"list\", [2, 1]).clusters(note(\"function\", key), note(\"extra\", 3), note(\"more\", null))",
            json!([[[2], [1]], ["list", "function", "extra", "more", 2, 1]]),
        ),
        (
            "nothing.clusters(note(\"function\", key))",
            json!([null, []]),
        ),
        ("nothing.missing.clusters(missing)", json!([null, []])),
    ] {
        assert_eq!(
            evaluate(&format!("{start}[{call}, log]")),
            expected,
            "{call}"
        );
    }
    for (call, kind, message) in [
        (
            "gone.clusters(missing)",
            ErrorKind::Reference,
            "gone is not defined",
        ),
        (
            "[1].clusters(missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "[].clusters(3, missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        ("[].clusters(3, 4)", ErrorKind::Type, FUNCTION_ERROR),
    ] {
        assert_eq!(
            outcome_in(&mut Runtime::new(), call),
            Err((kind, message.to_string())),
            "{call}"
        );
    }
}

#[test]
fn an_error_inside_the_function_leaves_the_call() {
    for call in [
        "[1, 2].clusters((a, b) -> missing)",
        "[1, 2].clusters(x -> missing)",
        "[1].clusters(x -> missing)",
    ] {
        let source = format!("start = 1\ngroups = {call}");
        assert_error(&source, ErrorKind::Reference, "missing is not defined", 2);
    }
    assert_values(&[
        ("[1].clusters((a, b) -> missing)", json!([[1]])),
        ("[].clusters((a, b) -> missing)", json!([])),
        ("[].clusters(x -> missing)", json!([])),
        (
            "def bad(a, b):\n    throw \"no\"\ngroups = \"old\"\ntry: groups = [1, 2].clusters(bad)\ncatch reason: seen = reason\n[seen, groups]",
            json!(["no", "old"]),
        ),
    ]);
}

#[test]
fn a_list_answers_wherever_it_comes_from() {
    let halves = json!([[1, 3], [2]]);
    for receiver in [
        "[1, 2, 3]",
        "xs",
        "o.a.b",
        "o[\"a\"].b",
        "rows[1]",
        "rows[-1]",
        "[0, 1, 2, 3][1:]",
        "[1, 2, 3, 4].filter(x -> x < 4)",
        "[x + 1 for x in [0, 1, 2]]",
        "listed()",
        "xs.value",
        "box.items",
        "(xs)",
    ] {
        let source = format!(
            "xs = [1, 2, 3]\no = {{a: {{b: [1, 2, 3]}}}}\nrows = [[7], [1, 2, 3]]\ndef listed() => [1, 2, 3]\nclass Box(this.items)\nbox = Box([1, 2, 3])\n{receiver}.clusters(% 2)"
        );
        assert_eq!(evaluate(&source), halves, "{source}");
    }
    assert_values(&[
        (
            "class Box(this.items):\n    this.kinds = this.items.clusters(x -> x % 2)\n    def pairs(): return this.items.clusters((a, b) -> a + b == 5)\nbox = Box([1, 2, 3, 4])\nbox.items.push(5)\n[box.kinds, box.pairs()]",
            json!([[[1, 3, 5], [2, 4]], [[1, 4], [2, 3], [5]]]),
        ),
        (
            "rows = [[1, 2, 4], [7, 9, 8]]\nruns = rows.map(row -> row.clusters((a, b) -> a + 1 == b))\nrows.push([5, 6])\nruns",
            json!([[[1, 2], [4]], [[7, 9, 8]], [[5, 6]]]),
        ),
        (
            "xs = [1, 2, 3]\nxs .= clusters(x -> x % 2)\nxs",
            json!([[1, 3], [2]]),
        ),
        (
            "def runs(xs): return xs.clusters((a, b) -> a + 1 == b)\nxs = [1, 2, 4]\ngroups = runs(xs)\nxs.push(3)\ngroups",
            json!([[1, 2, 4, 3]]),
        ),
    ]);
}

#[test]
fn a_class_answers_with_the_clusters_of_its_instances() {
    assert_values(&[
        (
            "class A(this.x)\nA(1)\nA(2)\nA(1)\nkind = A\n[A.clusters(.x).map(.length), $A.clusters(.x).map(.length), kind.clusters(.x).map(.length)]",
            json!([[2, 1], [2, 1], [2, 1]]),
        ),
        (
            "class A(this.x)\nA(1)\nA(4)\nA(2)\nA.clusters((a, b) -> a.x + 1 == b.x).map(group -> group.map(.x))",
            json!([[1, 2], [4]]),
        ),
        (
            "class A\n[A.clusters(.x), A.clusters((a, b) -> true)]",
            json!([[], []]),
        ),
        (
            "class A(this.x):\n    def clusters(f): return \"own \" + f\na = A(1)\nA(1)\n[a.clusters(7), A.clusters(.x).map(.length), $A.clusters(.x).map(.length)]",
            json!(["own 7", [2], [2]]),
        ),
    ]);
}

#[test]
fn every_other_receiver_keeps_its_reading() {
    for (receiver, message) in [
        ("\"ab\"", "ab.clusters is not a function"),
        ("5", "number.clusters is not a function"),
        ("(0 / 0)", "number.clusters is not a function"),
        ("true", "boolean.clusters is not a function"),
        ("Date(5)", "Date.clusters is not a function"),
        ("/a/", "clusters is not a function"),
        ("(x -> x)", "function.clusters is not a function"),
        ("Math", "Math.clusters is not a function"),
    ] {
        for arguments in ["x -> x", "(a, b) -> true", "3", ""] {
            let source = format!("start = 1\n{receiver}.clusters({arguments})");
            assert_error(&source, ErrorKind::Type, message, 2);
        }
    }
    assert_values(&[
        (
            "class A\na = A()\no = {}\n[a.clusters(missing), o.clusters(missing), o.xs.clusters(missing), null.clusters(missing)]",
            json!([null, null, null, null]),
        ),
        (
            "o = {clusters: x -> \"mine \" + x}\no.clusters(4)",
            json!("mine 4"),
        ),
        (
            "def clusters(x) => \"free \" + x\n[clusters(4), [1].clusters(x -> x)]",
            json!(["free 4", [[1]]]),
        ),
        (
            "clusters = 3\n[clusters, [1].clusters(x -> clusters)]",
            json!([3, [[1]]]),
        ),
        (
            "class A\nxs = [1]\n[xs.clusters, typeof xs.clusters, A.clusters, [xs].map(.clusters)]",
            json!([null, "undefined", null, [null]]),
        ),
    ]);
    assert_eq!(
        outcome_in(&mut Runtime::new(), "xs = [1]\nxs.clusters = 5"),
        Err((
            ErrorKind::Type,
            "Cannot assign 'clusters' on list".to_string()
        ))
    );
}

#[test]
fn the_clusters_hold_the_items_themselves_and_the_receiver_stays() {
    assert_values(&[
        (
            "a = {k: 1}\ngroups = [a, {k: 1}].clusters(x -> 0)\n[groups[0][0] == a, groups[0][1] == a]",
            json!([true, false]),
        ),
        (
            "class A(this.x)\na = A(1)\nb = A(1)\ngroups = A.clusters((p, q) -> p.x == q.x)\n[groups[0][0] == a, groups[0][1] == b, groups[0][0] == b]",
            json!([true, true, false]),
        ),
        ("[3, 1, 3, 3].clusters(x -> x)", json!([[3, 3, 3], [1]])),
        (
            "[3, 1, 3].clusters((a, b) -> false)",
            json!([[3], [1], [3]]),
        ),
        (
            "groups = [null, 1, null].clusters(() -> 0)\ngroups",
            json!([[null, 1, null]]),
        ),
        (
            "groups = [null, 1, null].clusters((a, b) -> true)\ngroups",
            json!([[null, 1, null]]),
        ),
        (
            "[null, 1, null].clusters(x -> x)",
            json!([[null, null], [1]]),
        ),
        (
            "xs = [3, 1, 2]\n[xs.clusters(x -> 0)[0].sort(), xs.clusters((a, b) -> true)[0].push(4), xs]",
            json!([[1, 2, 3], 4, [3, 1, 2]]),
        ),
    ]);
}

#[test]
fn clusters_follow_the_items_and_what_the_function_reads() {
    let follow = |start: &str, writes: &[&str]| {
        let mut runtime = Runtime::new();
        let mut seen = vec![outcome_in(&mut runtime, &format!("{start}\ngroups")).unwrap()];
        for write in writes {
            outcome_in(&mut runtime, write).unwrap();
            seen.push(outcome_in(&mut runtime, "groups").unwrap());
        }
        json!(seen)
    };
    for (start, writes, expected) in [
        (
            "xs = [1, 2, 5]\ngroups = xs.clusters((a, b) -> a + 1 == b)",
            &[
                "xs.push(4)",
                "xs.push(3)",
                "xs.shift()",
                "xs.pop()",
                "xs.sort()",
                "xs := [6, 9, 5]",
            ][..],
            json!([
                [[1, 2], [5]],
                [[1, 2], [5, 4]],
                [[1, 2, 5, 4, 3]],
                [[2, 5, 4, 3]],
                [[2], [5, 4]],
                [[2], [4, 5]],
                [[6, 5], [9]]
            ]),
        ),
        (
            "xs = [1, 2, 4]\nreach = 1\ngroups = xs.clusters((a, b) -> Math.abs(a - b) <= reach)",
            &["reach = 0", "reach = 2"],
            json!([[[1, 2], [4]], [[1], [2], [4]], [[1, 2, 4]]]),
        ),
        (
            "xs = [1]\nreach = 1\ngroups = xs.clusters((a, b) -> Math.abs(a - b) <= reach)",
            &["reach = 0", "xs.push(3)", "reach = 2"],
            json!([[[1]], [[1]], [[1], [3]], [[1, 3]]]),
        ),
        (
            "xs = [3, 1, 2]\nby = (a, b) -> a + 1 == b\ngroups = xs.clusters(by)",
            &["by = (a, b) -> a + 2 == b", "by = x -> 0", "by = x -> x"],
            json!([[[3, 1, 2]], [[3, 1], [2]], [[3, 1, 2]], [[3], [1], [2]]]),
        ),
        (
            "xs = [3, 1, 2]\ndef by(a, b) => a + 1 == b\ngroups = xs.clusters(by)",
            &["def by(a, b) => a + 2 == b", "def by(a) => a % 2"],
            json!([[[3, 1, 2]], [[3, 1], [2]], [[3, 1], [2]]]),
        ),
        (
            "ps = [{at: 1}, {at: 2}, {at: 5}]\ngroups = ps.clusters((a, b) -> Math.abs(a.at - b.at) < 2).map(group -> group.map(.at))",
            &["ps[1].at = 4", "ps[1].at = 3"],
            json!([[[1, 2], [5]], [[1], [4, 5]], [[1], [3], [5]]]),
        ),
        (
            "class A\na = A(x=1)\nb = A(x=2)\ngroups = A.clusters(.x).map(.length)",
            &["c = A(x=1)", "b.x = 1", "delete a.x", "delete a"],
            json!([[1, 1], [2, 1], [3], [1, 2], [2]]),
        ),
        (
            "xs = [1, 2, 4]\n{\n  gap = 1\n  groups = xs.clusters((a, b) -> a + gap == b)\n}",
            &["xs.push(3)"],
            json!([[[1, 2], [4]], [[1, 2, 4, 3]]]),
        ),
        (
            "xs = [1, 2]\ngroups = xs.clusters(x -> x)",
            &["xs = null", "xs = [3]", "xs = {}", "xs = []"],
            json!([[[1], [2]], null, [[3]], null, []]),
        ),
    ] {
        assert_eq!(follow(start, writes), expected, "{start}");
    }
}

#[test]
fn snapshots_versions_questions_and_conditions_see_the_clusters_of_their_time() {
    assert_values(&[
        (
            "xs = [1]\ngroups = xs.clusters(x -> x)\nfirst = groups.value\nnow := xs.clusters(x -> x)\nxs.push(2)\nxs.push(1)\n[first, now, groups@first, groups@previous, groups]",
            json!([[[1]], [[1]], [[1]], [[1], [2]], [[1, 1], [2]]]),
        ),
        (
            "xs = [1, 2, 4]\nreach = 1\ngroups = xs.clusters((a, b) -> Math.abs(a - b) <= reach)\nwide = suppose reach = 2: groups\n[wide, groups, reach]",
            json!([[[1, 2, 4]], [[1, 2], [4]], 1]),
        ),
        (
            "xs = [1, 2, 4]\nif xs.clusters((a, b) -> a + 1 == b).length == 1: whole = true\nelse: whole = false\nfirst = whole.value\nxs.push(3)\n[first, whole]",
            json!([false, true]),
        ),
        (
            "xs = [1, 2, 4]\ngap = 1\nif xs.clusters((a, b) -> a + gap == b).length > 2: throw \"torn\"\ntry: gap = 5\ncatch reason: seen = reason\n[seen, gap]",
            json!(["torn", 1]),
        ),
    ]);
}

#[test]
fn random_writes_leave_the_clusters_of_the_latest_items_and_links() {
    let mut draws = Draws(2916);
    let mut changes = 0;
    for _ in 0..40 {
        let mut runtime = Runtime::new();
        runtime
            .run("items = []\nlinks = []\ngroups = items.clusters((a, b) -> [a, b] in links)")
            .unwrap();
        let mut items: Vec<usize> = Vec::new();
        let mut links: Vec<(usize, usize)> = Vec::new();
        let mut latest = json!([]);
        for _ in 0..30 {
            let (left, right) = (draws.below(8), draws.below(8));
            let write = match draws.below(8) {
                0..=2 if items.len() < 10 => {
                    items.push(left);
                    format!("items.push({left})")
                }
                3 | 4 => {
                    links.push((left, right));
                    format!("links.push([{left}, {right}])")
                }
                5 if !links.is_empty() => {
                    links.remove(0);
                    "links.shift()".to_string()
                }
                6 if !items.is_empty() => {
                    items.remove(0);
                    "items.shift()".to_string()
                }
                _ => {
                    items.reverse();
                    format!("items := {items:?}")
                }
            };
            runtime.run(&write).expect(&write);
            let clusters = merged(items.len(), |left, right| {
                links.contains(&(items[left], items[right]))
            });
            let expected = json!(items_of(&clusters, &items));
            let groups = outcome_in(&mut runtime, "groups").unwrap();
            assert_eq!(groups, expected, "{write} {items:?} {links:?}");
            changes += usize::from(expected != latest);
            latest = expected;
        }
    }
    assert!(changes > 400, "{changes}");
}

#[test]
fn random_facts_join_and_split_the_clusters_of_a_population() {
    let mut draws = Draws(2917);
    for _ in 0..40 {
        let mut runtime = Runtime::new();
        runtime
            .run("class Node\ngroups = Node.clusters((a, b) -> a.next == b).map(group -> group.map(.tag))")
            .unwrap();
        let mut next: Vec<Option<usize>> = Vec::new();
        for _ in 0..25 {
            let write = if next.is_empty() || (next.len() < 9 && draws.below(3) == 0) {
                next.push(None);
                let tag = next.len() - 1;
                format!("n{tag} = Node(tag={tag})")
            } else {
                let from = draws.below(next.len());
                let to = draws.below(next.len());
                if next[from].is_some() && draws.below(3) == 0 {
                    next[from] = None;
                    format!("delete n{from}.next")
                } else {
                    next[from] = Some(to);
                    format!("n{from}.next = n{to}")
                }
            };
            runtime.run(&write).expect(&write);
            let expected = merged(next.len(), |left, right| next[left] == Some(right));
            let groups = outcome_in(&mut runtime, "groups").unwrap();
            assert_eq!(groups, json!(expected), "{write} {next:?}");
        }
    }
}

#[test]
fn a_class_level_rule_keeps_the_clusters_of_every_instance() {
    assert_values(&[
        (
            "class Line\nearly = Line(gap=1, stops=[1, 2, 4])\n$Line.runs = $Line.stops.clusters((a, b) -> a + $Line.gap == b)\nlate = Line(gap=2, stops=[1, 2, 4])\nfirst = [early.runs, late.runs].value\nearly.stops.push(3)\nlate.gap = 3\n[first, early.runs, late.runs]",
            json!([
                [[[1, 2], [4]], [[1], [2, 4]]],
                [[1, 2, 4, 3]],
                [[1, 4], [2]]
            ]),
        ),
        (
            "class Item(this.kind)\n$Item.mates = Item.clusters(.kind).length\na = Item(1)\nb = Item(1)\nfirst = a.mates.value\nb.kind = 2\n[first, a.mates, b.mates]",
            json!([1, 2, 2]),
        ),
        (
            "xs = [1, 2]\nclass Step(this.size)\n$Step.groups = xs.clusters((a, b) -> a + $Step.size == b)\none = Step(1)\nxs.push(4)\ntwo = Step(2)\ntwo.size = 3\n[one.groups, two.groups]",
            json!([[[1, 2], [4]], [[1, 4], [2]]]),
        ),
    ]);
}

#[test]
fn only_a_fact_that_the_function_read_asks_it_again() {
    assert_values(&[
        (
            "class A(this.x, this.name)\na = A(1, \"a\")\nb = A(1, \"b\")\nruns = 0\ndef key(item):\n    runs := runs + 1\n    return item.x\ngroups = A.clusters(key).map(.length)\nstart = runs.value\na.name = \"z\"\nsame = runs.value\na.x = 2\n[start, same, runs, groups]",
            json!([2, 2, 4, [1, 1]]),
        ),
        (
            "k = {p: 1}\nxs = [{k: k}, {k: {p: 2}}]\nwhole = xs.clusters(.k).length\nread = xs.clusters(x -> x.k.p).length\nk.p = 2\n[whole, read]",
            json!([2, 1]),
        ),
    ]);
}

#[test]
fn a_write_that_makes_the_call_fail_is_rolled_back() {
    for (write, message) in [
        ("by = 3", "TypeError: clusters expects a function"),
        ("by = \"x\"", "TypeError: clusters expects a function"),
        ("by = (a, b) -> gone", "ReferenceError: gone is not defined"),
        ("xs = 5", "TypeError: number.clusters is not a function"),
        ("xs = \"ab\"", "TypeError: ab.clusters is not a function"),
        ("xs.push(9)", "nine"),
        ("together:\n    first = 7\n    xs = [1, 9]", "nine"),
    ] {
        let mut runtime = Runtime::new();
        let mut step = |source: &str| outcome_in(&mut runtime, source);
        let state = "[xs, first, groups, size, by(1, 2)]";
        step("def check(x):\n    if x == 9: throw \"nine\"\n    return true\nxs = [1, 2, 4]\nfirst = 0\nby = (a, b) -> check(b) and a + 1 == b\ngroups = xs.clusters(by)\nsize = xs.length").unwrap();
        let before = step(state).unwrap();
        assert_eq!(before, json!([[1, 2, 4], 0, [[1, 2], [4]], 3, true]));
        step(write).unwrap_err();
        assert_eq!(step(state).unwrap(), before, "{write}");
        let caught = format!(
            "try:\n    {}\ncatch reason: seen = reason\nseen",
            write.replace('\n', "\n    ")
        );
        assert_eq!(step(&caught).unwrap(), json!(message), "{write}");
        assert_eq!(step(state).unwrap(), before, "{write}");
        assert_eq!(
            step("xs.push(3)\ngroups").unwrap(),
            json!([[1, 2, 4, 3]]),
            "{write}"
        );
    }
}

#[test]
fn a_declaration_depends_on_what_the_calls_read_and_on_nothing_else() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Person\nlea = Person(age=1)\ntom = Person(age=2, parent=lea)\nages = [1, 2]\none = [1]\nreach = 1\nnear = (a, b) -> a + reach == b\npeers = Person.clusters((a, b) -> Math.abs(a.age - b.age) < 2)\nfamilies = Person.clusters(.parent)\nclose = ages.clusters(near)\nalone = one.clusters(near)")
        .unwrap();
    let reads = |name: &str| {
        let node = runtime
            .graph
            .nodes()
            .find(|node| node.key.as_str() == name)
            .unwrap_or_else(|| panic!("{name}"));
        let mut read: Vec<&str> = node.dependencies.iter().map(NodeKey::as_str).collect();
        read.sort_unstable();
        read
    };
    for (name, expected) in [
        ("peers", &["$Person", "lea.age", "tom.age"][..]),
        ("families", &["$Person", "lea.parent", "tom.parent"]),
        ("close", &["ages", "near", "reach"]),
        ("alone", &["near", "one"]),
    ] {
        assert_eq!(reads(name), expected, "{name}");
    }
}

#[test]
fn why_and_affects_show_the_call_as_every_function_call() {
    let program =
        "xs = [1, 2, 4]\nreach = 1\ngroups = xs.clusters((a, b) -> Math.abs(a - b) <= reach)\n";
    let groups = json!({"from": ["xs", "reach"], "holds": [[1, 2], [4]], "node": "groups", "rule": "groups = xs.clusters(function())", "state": "derived"});
    assert_eq!(
        evaluate(&format!("{program}why groups")),
        json!([
            groups,
            {"from": [], "holds": [1, 2, 4], "node": "xs", "rule": "xs = [1,2,4]", "state": "stated"},
            {"from": [], "holds": 1, "node": "reach", "rule": "reach = 1", "state": "stated"}
        ])
    );
    for name in ["xs", "reach"] {
        assert_eq!(
            evaluate(&format!("{program}affects {name}")),
            json!([groups])
        );
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-list-clusters-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn run(&self, options: &[&str], input: &str) -> (String, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .current_dir(&self.0)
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
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{options:?} {output:?}");
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (text(output.stdout), text(output.stderr))
    }

    fn session(&self, input: &str) -> (String, String) {
        let (values, errors) = self.run(&["--plain", "--json"], input);
        let (_, values) = values.split_once(BANNER_END).unwrap();
        (values.to_string(), errors)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("{} stays: {error}", self.0.display());
        }
    }
}

#[test]
fn a_file_prints_its_clusters_its_graph_and_its_state() {
    let folder = Folder::new("file");
    let program = "xs = [1, 2, 4]\ngap = 1\ngroups = xs.clusters((a, b) -> a + gap == b)\nif xs.clusters((a, b) -> a + gap == b).length == 1: whole = true\nxs.push(3)\ngroups";
    for newline in ["\n", "\r\n"] {
        std::fs::write(folder.0.join("groups.nuc"), program.replace('\n', newline)).unwrap();
        for (options, value, following) in [
            (&[][..], "1,2,4,3", &[][..]),
            (&["--json"], "[[1.0,2.0,4.0,3.0]]", &[]),
            (
                &["--graph"],
                "1,2,4,3",
                &[
                    "  groups [variable]",
                    "    reads    xs, gap",
                    "  if(xs.clusters(function()).length==1) [if]",
                ],
            ),
            (
                &["--state"],
                "1,2,4,3",
                &["  groups = [[1.0,2.0,4.0,3.0]]", "  whole = true"],
            ),
        ] {
            let (output, errors) = folder.run(&[options, &["groups.nuc"]].concat(), "");
            let lines: Vec<&str> = output.lines().collect();
            assert_eq!(lines.first(), Some(&value), "{options:?}");
            for line in following {
                assert!(lines.contains(line), "{line}\n{output}");
            }
            assert_eq!(errors, "", "{options:?}");
        }
        let checked = folder.run(&["--check", "groups.nuc"], "");
        assert_eq!(checked, (String::new(), String::new()));
    }
}

#[test]
fn a_typed_session_keeps_its_clusters_live_when_it_is_saved_and_loaded() {
    let folder = Folder::new("session");
    let (values, errors) = folder.session(
        "stops = [1, 2, 9]\ngap = 1\ngroups = stops.clusters((a, b) -> b - a == gap)\ngroups\nstops.push(8)\ngroups\nstops.clusters(gap)\ngap = 7\ngroups\n.save stops.nuc\n.exit\n",
    );
    assert!(
        values.starts_with(
            "[1.0,2.0,9.0]\n1.0\n[[1.0,2.0],[9.0]]\n[[1.0,2.0],[9.0]]\n4.0\n[[1.0,2.0],[9.0,8.0]]\n7.0\n[[1.0,8.0],[2.0,9.0]]\n"
        ),
        "{values}"
    );
    assert_eq!(
        errors,
        format!("TypeError: {FUNCTION_ERROR} (line 1, column 1)\n")
    );
    assert_eq!(
        folder.session(".load stops.nuc\ngroups\nstops.pop()\ngroups\ngap = 1\ngroups\n.exit\n"),
        (
            "7.0\n[[1.0,8.0],[2.0,9.0]]\n8.0\n[[1.0],[2.0,9.0]]\n1.0\n[[1.0,2.0],[9.0]]\n"
                .to_string(),
            String::new()
        )
    );
}

#[test]
fn a_long_list_groups_by_key_and_a_step_limit_stops_a_relation_over_it() {
    let mut runtime = Runtime::new();
    runtime
        .run(&format!("xs = {}\ngroups = \"old\"", numbers(20_000)))
        .unwrap();
    let sizes = outcome_in(
        &mut runtime,
        "blocks = xs.clusters(x -> x % 1000)\n[blocks.length, blocks.every(block -> block.length == 20), blocks[999][:2], blocks[0][19]]",
    );
    assert_eq!(sizes, Ok(json!([1000, true, [999, 1999], 19_000])));

    runtime.set_step_limit(NonZeroU64::new(50_000));
    assert_eq!(
        outcome_in(&mut runtime, "groups = xs.clusters((a, b) -> false)"),
        Err((ErrorKind::Type, "Step limit exceeded".to_string()))
    );
    assert_eq!(outcome_in(&mut runtime, "groups"), Ok(json!("old")));
    assert_eq!(
        outcome_in(
            &mut runtime,
            "groups = xs[:40].clusters((a, b) -> a + 1 == b)\ngroups.length"
        ),
        Ok(json!(1))
    );
}

#[test]
fn every_limit_of_the_contract_shows_in_a_program() {
    let contract = contract();
    for text in [
        "(a, b) -> Math.abs(a - b) < 3",
        "Person.clusters(person -> person.friends)",
        "(a, b) -> b in a.friends",
        "customer=null",
        "order -> order.customer ?? \"none\"",
        "item -> item.place.x",
    ] {
        assert!(contract.contains(&format!("`{text}`")), "{text}");
    }
    let orders = "class Order\nOrder(id=1, customer=\"Mia\")\nOrder(id=2, customer=null)\nOrder(id=3)\nOrder(id=4, customer=null)\n";
    for (call, expected) in [
        ("Order.clusters(.customer).map(.length)", json!([1, 3])),
        ("groups = Order.clusters(.customer)\ngroups", json!(null)),
        (
            "groups = Order.clusters(order -> order.customer ?? \"none\")\ngroups.map(.length)",
            json!([1, 3]),
        ),
    ] {
        let source = format!("{orders}{call}");
        assert_eq!(evaluate(&source), expected, "{source}");
    }
    assert_values(&[
        (
            "[1, 3, 5, 7].clusters((a, b) -> Math.abs(a - b) < 3)",
            json!([[1, 3, 5, 7]]),
        ),
        (
            "class Person\nann = Person(name=\"Ann\", friends=[])\nbob = Person(name=\"Bob\", friends=[ann])\ncid = Person(name=\"Cid\", friends=[ann])\ndan = Person(name=\"Dan\", friends=[cid])\nby = Person.clusters(person -> person.friends).map(group -> group.map(.name))\nlinked = Person.clusters((a, b) -> b in a.friends).map(group -> group.map(.name))\n[by, linked]",
            json!([
                [["Ann"], ["Bob", "Cid"], ["Dan"]],
                [["Ann", "Bob", "Cid", "Dan"]]
            ]),
        ),
        (
            "items = [{place: {x: 1}}, {place: {x: 2}}]\ngroups = items.clusters(item -> item.place.x).length\nitems[0].place.x = 2\ngroups",
            json!(1),
        ),
    ]);
}

#[test]
fn the_new_cases_call_it_and_run_every_assertion() {
    let own: Vec<&str> = SPEC_TITLES
        .into_iter()
        .chain([REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE])
        .collect();
    let documents = documents();
    let mut found = Vec::new();
    for case in documents.iter().flatten() {
        if own.contains(&case.title.as_str()) {
            assert!(case.source.contains(".clusters("), "{}", case.title);
            assert!(case.source.contains("assert:"), "{}", case.title);
            common::check(case).unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
            found.push(case.title.as_str());
        }
    }
    assert_eq!(found, own);
}

#[test]
fn the_new_cases_stand_between_the_fixed_decimal_and_the_constructor_cases() {
    let [spec, reference, features, examples] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid rounds the exact value and halves away from zero with toFixed",
            "Nucleoid computes floating point absolute values with fabs",
        ),
        (
            &reference,
            &[REFERENCE_TITLE],
            "Nucleoid shows the speed of a sprint to one decimal with toFixed",
            "Nucleoid initializes properties from constructor parameters",
        ),
        (
            &features,
            &[FEATURES_TITLE],
            "Fixed-decimal texts show the prices of 1, 6 and 12 cans",
            "Constructor parameters can assign the properties they name",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE],
            "Fixed-decimal texts show a temperature on both scales",
            "Initializing parameters keep a fleet's service schedule live",
        ),
    ] {
        let positions: Vec<usize> = [previous]
            .iter()
            .chain(own)
            .chain(&[following])
            .map(|title| {
                cases
                    .iter()
                    .position(|case| case.title == *title)
                    .unwrap_or_else(|| panic!("{title}"))
            })
            .collect();
        assert!(positions.is_sorted(), "{previous}: {positions:?}");
    }
}

#[test]
fn the_documents_show_the_reference_case_and_lead_to_the_contract() {
    let [_, reference, ..] = documents();
    let case = reference
        .iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .unwrap();
    let (_, source) = case.source.trim().split_once('\n').unwrap();
    let guide = include_str!("../docs/README.md");
    let explained = section(guide, "### List and population clusters");
    assert_eq!(explained.split("```").nth(1).unwrap().trim(), source.trim());
    assert!(explained.contains(&format!("`{REFERENCE_TITLE}`")));
    for (document, heading, nuc, contract) in [
        (
            guide,
            "### List and population clusters",
            "(nuc-0291.md)",
            "(../nucleoid.spec.md#list-and-population-clusters)",
        ),
        (
            include_str!("../FEATURES.md"),
            "## List and population clusters",
            "(docs/nuc-0291.md)",
            "(nucleoid.spec.md#list-and-population-clusters)",
        ),
        (
            include_str!("../docs/examples.md"),
            "## List and population clusters",
            "(nuc-0291.md)",
            "(../nucleoid.spec.md#list-and-population-clusters)",
        ),
    ] {
        let explained = section(document, heading);
        assert!(explained.contains(nuc), "{nuc}");
        assert!(explained.contains(contract), "{contract}");
    }
    for text in [SPEC_TITLES[0], SPEC_TITLES[3], "tests/list_clusters.rs"] {
        assert!(contract().contains(&format!("`{text}`")), "{text}");
    }
}

#[test]
fn every_synthesized_record_calls_it_and_gives_its_return() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.291.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.into_iter().enumerate() {
        assert_eq!(record.id, format!("synth-291-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.code.contains(".clusters("), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        common::check(&common::Case {
            title: record.id.clone(),
            source: record.code,
            expected: record.returns,
        })
        .unwrap_or_else(|reason| panic!("{}: {reason}", record.id));
    }
}

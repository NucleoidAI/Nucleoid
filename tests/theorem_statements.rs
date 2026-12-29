mod common;

use std::io::Write as _;
use std::num::NonZeroU64;
use std::process::{Command, Output, Stdio};
use std::thread;

use nucleoid::lang::ast::generator::generate;
use nucleoid::lang::ast::{Expr, Stmt, parse};
use nucleoid::{ErrorKind, Runtime, StepUsage, Value};
use serde::Deserialize;

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid proves a theorem over a finite domain and refutes another with its counterexample",
    "Nucleoid names every binder of a counterexample in a nested chain",
    "Nucleoid decides theorems in a hypothetical world that leaves nothing behind",
    "Nucleoid refutes a theorem over a class with the instance that breaks it",
];
const REFERENCE_TITLE: &str = "Nucleoid decides a theorem again whenever a standing branch runs";
const FEATURES_TITLE: &str =
    "Theorem statements check a discount over sample prices and name the price that breaks it";
const EXAMPLES_TITLE: &str = "Theorem statements find the two meetings of a day that overlap";

const CONTROL: &str = "lemmata";

fn documents() -> [Vec<common::Case>; 5] {
    [
        common::cases(include_str!("../nucleoid.spec.md")),
        common::cases(include_str!("reference.md")),
        common::snippets(include_str!("../README.md"), "README.md"),
        common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
    ]
}

fn own_titles() -> impl Iterator<Item = &'static str> {
    SPEC_TITLES
        .into_iter()
        .chain([REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE])
}

fn own_case(title: &str) -> common::Case {
    documents()
        .into_iter()
        .flatten()
        .find(|case| case.title == title)
        .unwrap_or_else(|| panic!("{title} is in its document"))
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn theorem_nodes(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("Theorem { name: ")
        .count()
}

fn protected(source: &str) -> Vec<String> {
    common::assertions::protected_assertions(&tree(source))
}

fn run_checked(case: &common::Case) {
    let assertions = protected(&case.source).len();
    let mut runtime = Runtime::new();
    common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
}

fn text(runtime: &Runtime, value: &Value) -> String {
    runtime.serialize_json(value).unwrap()
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<String, String> {
    match runtime.run(source) {
        Ok(value) => Ok(text(runtime, &value)),
        Err(error) => Err(error.to_string()),
    }
}

fn outcome(source: &str) -> Result<String, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn truthy(source: &str) -> bool {
    Runtime::new()
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .truthy()
}

fn refusal(source: &str) -> (ErrorKind, String) {
    let error = Runtime::new()
        .run(source)
        .expect_err("the program raises an error");
    (error.kind(), error.message())
}

fn listing(runtime: &Runtime, classes: impl Iterator<Item = String>) -> Vec<String> {
    let state = &runtime.state;
    let variables = state
        .variables()
        .map(|(name, value)| format!("{name} = {}", text(runtime, value)));
    let instances = state
        .classes()
        .flat_map(|class| &class.instances)
        .map(|id| format!("{id:?} {}", text(runtime, &Value::Object(id.clone()))));
    let mut entries: Vec<String> = variables.chain(classes).chain(instances).collect();
    entries.sort();
    entries
}

fn state_of(runtime: &Runtime) -> Vec<String> {
    listing(
        runtime,
        runtime.state.classes().map(|class| format!("{class:?}")),
    )
}

fn outline_of(runtime: &Runtime) -> Vec<String> {
    let classes = runtime.state.classes().map(|class| {
        let declarations: Vec<String> = class
            .declarations
            .keys()
            .map(|key| format!("{key:?}"))
            .collect();
        format!(
            "{} {:?} {:?} {declarations:?}",
            class.name, class.parent, class.instances
        )
    });
    listing(runtime, classes)
}

fn graph_of(runtime: &Runtime) -> Vec<String> {
    let graph = &runtime.graph;
    let mut nodes: Vec<String> = graph
        .nodes()
        .map(|node| {
            let mut dependencies: Vec<String> =
                node.dependencies.iter().map(ToString::to_string).collect();
            let mut dependents: Vec<String> =
                node.dependents.iter().map(ToString::to_string).collect();
            let mut shapes: Vec<String> = graph
                .shape_dependencies(&node.key)
                .map(|key| format!("{key:?}"))
                .collect();
            dependencies.sort();
            dependents.sort();
            shapes.sort();
            format!(
                "{} {:?} {dependencies:?} {dependents:?} {shapes:?}",
                node.key, node.kind
            )
        })
        .collect();
    nodes.sort();
    nodes
}

fn on_a_large_stack(test: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

fn renamed(text: &str) -> String {
    text.replace(CONTROL, "theorem")
}

fn control(source: &str) -> String {
    source.replace("theorem", CONTROL)
}

#[test]
fn only_the_new_cases_state_theorems_and_they_run_every_assertion() {
    let documents = documents();
    let mut written = 0;
    for (document, cases) in documents.iter().enumerate() {
        assert!(!cases.is_empty(), "document {document} has cases");
        for case in cases {
            let new = own_titles().any(|title| title == case.title);
            assert_eq!(theorem_nodes(&case.source) > 0, new, "{}", case.title);
            if !new {
                continue;
            }
            written += 1;
            assert!(case.expected.is_some(), "{} declares a return", case.title);
            assert!(
                !protected(&case.source).is_empty(),
                "{} asserts its behavior",
                case.title
            );
            run_checked(case);
        }
    }
    for title in own_titles() {
        let matching = documents
            .iter()
            .flatten()
            .filter(|case| case.title == title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    assert_eq!(written, 7);
}

#[test]
fn the_documents_state_theorem_statements() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("\n### Theorem statements\n")
        .expect("the language reference documents the statement");
    let (section, _) = section.split_once("\n### ").unwrap();
    let example = section.split("```").nth(1).unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    for line in [
        &format!("returns `{}`", case.expected.unwrap()),
        &format!("`{REFERENCE_TITLE}`"),
        "[NUC 287](nuc-0287.md)",
        "[theorem statements](../nucleoid.spec.md#theorem-statements)",
    ] {
        assert!(section.replace("\n  ", " ").contains(line), "{line}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Theorem statements\n")
        .expect("the specification states the statement");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for line in [
        &format!("`{first}`"),
        &format!("`{last}`"),
        &format!("`{REFERENCE_TITLE}`"),
        "[NUC 287](docs/nuc-0287.md)",
        "`tests/theorem_statements.rs`",
    ] {
        assert!(contract.contains(line), "{line}");
    }
    for (document, link) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 287](docs/nuc-0287.md)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 287](nuc-0287.md)",
        ),
    ] {
        assert!(document.contains(link), "{link}");
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    All,
    Every,
    No,
}

#[derive(Clone, Debug)]
struct Link {
    kind: Kind,
    binder: &'static str,
    items: Vec<u8>,
    guard: Option<&'static str>,
}

#[derive(Clone, Debug)]
struct Chain {
    links: Vec<Link>,
    condition: String,
}

fn list(items: &[u8]) -> String {
    let items: Vec<String> = items.iter().map(ToString::to_string).collect();
    format!("[{}]", items.join(", "))
}

fn holds(prelude: &str, bound: &[(&str, u8)], expression: &str) -> bool {
    let mut program = prelude.to_string();
    for (binder, member) in bound {
        program.push_str(&format!("{binder} = {member}\n"));
    }
    program.push_str(expression);
    truthy(&program)
}

impl Chain {
    fn source(&self) -> String {
        let mut source = String::new();
        for link in &self.links {
            let word = match link.kind {
                Kind::All => "all",
                Kind::Every => "every",
                Kind::No => "none",
            };
            source.push_str(&format!("{word} {} in {}", link.binder, list(&link.items)));
            if let Some(guard) = link.guard {
                source.push_str(&format!(" if {guard}"));
            }
            source.push_str(": ");
        }
        source.push_str(&self.condition);
        source
    }

    fn refutation(&self, prelude: &str) -> Option<Vec<(&'static str, u8)>> {
        self.refute(prelude, 0, &[])
    }

    fn refute(
        &self,
        prelude: &str,
        index: usize,
        bound: &[(&'static str, u8)],
    ) -> Option<Vec<(&'static str, u8)>> {
        let link = &self.links[index];
        for &member in &link.items {
            let mut tuple = bound.to_vec();
            tuple.push((link.binder, member));
            if let Some(guard) = link.guard {
                if !holds(prelude, &tuple, guard) {
                    continue;
                }
            }
            if link.kind == Kind::No {
                if holds(prelude, &tuple, &self.condition) {
                    return Some(tuple);
                }
                continue;
            }
            if index + 1 < self.links.len() {
                if let Some(found) = self.refute(prelude, index + 1, &tuple) {
                    return Some(found);
                }
            } else if !holds(prelude, &tuple, &self.condition) {
                return Some(tuple);
            }
        }
        None
    }
}

struct Draws(u64);

impl Draws {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as u64) as usize]
    }

    fn members(&mut self) -> Vec<u8> {
        let length = self.below(4);
        (0..length).map(|_| self.below(5) as u8).collect()
    }
}

const BINDERS: [&str; 3] = ["x", "y", "z"];
const CONDITIONS: [&[&str]; 3] = [
    &["x < 3", "x % 2 == 0", "x != 2", "x * x <= 6"],
    &[
        "x < y + 2",
        "(x + y) % 3 != 1",
        "x * y >= 2",
        "x != y",
        "x <= y or y == 0",
        "any w in [1, 3]: x + w > y",
    ],
    &["x + y >= z", "x != y or y != z", "(x * y + z) % 4 != 3"],
];
const GUARDS: [&str; 2] = ["x > 0", "x % 2 == 1"];

fn chain(draws: &mut Draws) -> Chain {
    let length = 1 + draws.below(3) as usize;
    let mut links = Vec::new();
    for (index, binder) in BINDERS.into_iter().enumerate().take(length) {
        let last = index + 1 == length;
        let kind = match draws.below(if last { 3 } else { 2 }) {
            0 => Kind::All,
            1 => Kind::Every,
            _ => Kind::No,
        };
        let guard =
            (index == 0 && kind != Kind::No && draws.below(3) == 0).then(|| draws.pick(&GUARDS));
        links.push(Link {
            kind,
            binder,
            items: draws.members(),
            guard,
        });
    }
    Chain {
        links,
        condition: draws.pick(CONDITIONS[length - 1]).to_string(),
    }
}

fn verdict(prelude: &str, chain: &Chain) -> Result<String, String> {
    let truth = Runtime::new()
        .run(&format!("{prelude}{}", chain.source()))
        .unwrap_or_else(|error| panic!("{}: {error}", chain.source()));
    match truth {
        Value::Bool(true) => Ok("null".to_string()),
        Value::Bool(false) => {
            let bindings = chain
                .refutation(prelude)
                .unwrap_or_else(|| panic!("{} has a counterexample", chain.source()));
            let bindings: Vec<String> = bindings
                .iter()
                .map(|(binder, member)| format!("{binder} = {member}.0"))
                .collect();
            Err(format!(
                "TypeError: theorem t is false for {} (line {}, column 1)",
                bindings.join(", "),
                prelude.lines().count() + 1
            ))
        }
        other => panic!("{} gives {other:?}", chain.source()),
    }
}

#[test]
fn a_universal_chain_is_proved_exactly_when_it_holds_and_names_its_first_rejected_tuple() {
    let mut draws = Draws(0x2870_0287);
    let mut refuted = 0;
    let mut proved = 0;
    for _ in 0..160 {
        let chain = chain(&mut draws);
        let expected = verdict("", &chain);
        let actual = outcome(&format!("theorem t: {}", chain.source()));
        assert_eq!(actual, expected, "{}", chain.source());
        if expected.is_ok() {
            proved += 1;
        } else {
            refuted += 1;
        }
    }
    assert!(proved > 20 && refuted > 20, "{proved} {refuted}");
}

#[test]
fn chains_over_a_population_name_the_instance_that_refutes_them() {
    let prelude = "class Item\na = Item(n=3)\nb = Item(n=0)\nc = Item(n=4)\n";
    for (chain, expected) in [
        (
            "all i in Item: i.n > 0",
            Some("i = {\"id\":\"b\",\"n\":0.0}"),
        ),
        ("all i in Item: i.n >= 0", None),
        (
            "all i in Item: all j in Item: i == j or i.n != j.n + 1",
            Some("i = {\"id\":\"c\",\"n\":4.0}, j = {\"id\":\"a\",\"n\":3.0}"),
        ),
        ("none i in Item: i.n > 4", None),
        (
            "none i in Item: i.n > 3",
            Some("i = {\"id\":\"c\",\"n\":4.0}"),
        ),
    ] {
        let truth = truthy(&format!("{prelude}{chain}"));
        assert_eq!(truth, expected.is_none(), "{chain}");
        let result = outcome(&format!("{prelude}theorem t: {chain}"));
        match expected {
            None => assert_eq!(result, outcome(prelude), "{chain}"),
            Some(bindings) => assert_eq!(
                result,
                Err(format!(
                    "TypeError: theorem t is false for {bindings} (line 5, column 1)"
                )),
                "{chain}"
            ),
        }
    }
}

#[test]
fn a_none_link_ends_the_chain_and_any_other_condition_is_tested_whole() {
    for (chain, inner, outer) in [
        (
            "none x in [1, 2]: all y in [5]: x < y",
            "all y in [5]: x < y",
            [1, 2],
        ),
        (
            "all x in [1, 2]: any y in [0]: x < y",
            "not (any y in [0]: x < y)",
            [1, 2],
        ),
        (
            "all x in [3, 1]: x > 2 and (all y in [0]: y > x)",
            "not (x > 2 and (all y in [0]: y > x))",
            [3, 1],
        ),
    ] {
        let first = outer
            .into_iter()
            .find(|member| truthy(&format!("x = {member}\n{inner}")))
            .expect("a member refutes the chain");
        assert_eq!(
            outcome(&format!("theorem t: {chain}")),
            Err(format!(
                "TypeError: theorem t is false for x = {first}.0 (line 1, column 1)"
            )),
            "{chain}"
        );
    }
}

#[test]
fn a_member_is_named_with_the_text_that_serializes_it_or_alone() {
    for member in [
        "\"a\\\"b\"",
        "[3, \"x\", [true, null]]",
        "{id: \"c\", n: 0}",
        "0 / 0",
        "-0",
        "1.5",
        "x => x",
        "Item",
        "item",
        "false",
    ] {
        let prelude = "class Item\nitem = Item(n=2)\n";
        let mut runtime = Runtime::new();
        let value = runtime
            .run(&format!("{prelude}v = {member}\nv"))
            .unwrap_or_else(|error| panic!("{member}: {error}"));
        let written = text(&runtime, &value);
        assert_eq!(
            outcome(&format!("{prelude}theorem t: all v in [{member}]: v == 7")),
            Err(format!(
                "TypeError: theorem t is false for v = {written} (line 3, column 1)"
            )),
            "{member}"
        );
    }
    for (prelude, member) in [
        ("o = {}\no.me = o\n", "o"),
        ("s = \"a\".repeat(10001)\n", "s"),
    ] {
        let line = prelude.lines().count() + 1;
        assert_eq!(
            outcome(&format!("{prelude}theorem t: all v in [{member}]: false")),
            Err(format!(
                "TypeError: theorem t is false for v (line {line}, column 1)"
            )),
            "{member}"
        );
    }
}

#[test]
fn only_true_proves_and_any_other_value_is_not_a_proposition() {
    let prelude = "class Item\no = {}\nxs = [1, 2]\n";
    for proposition in [
        "true",
        "false",
        "1 < 2",
        "2 < 1",
        "1",
        "0",
        "\"\"",
        "\"yes\"",
        "null",
        "o.missing",
        "[]",
        "({})",
        "x => x",
        "(Item)",
        "0 / 0",
        "xs.length",
        "all v in null: v > 0",
        "any v in xs: v > 1",
        "any v in xs: v > 5",
        "not (1 < 2)",
        "(o)",
    ] {
        let mut runtime = Runtime::new();
        let value = runtime
            .run(&format!("{prelude}{proposition}"))
            .unwrap_or_else(|error| panic!("{proposition}: {error}"));
        let expected = match value {
            Value::Bool(true) => outcome(prelude),
            Value::Bool(false) => {
                Err("TypeError: theorem t is false (line 4, column 1)".to_string())
            }
            _ => Err("TypeError: theorem t is not a proposition (line 4, column 1)".to_string()),
        };
        assert_eq!(
            outcome(&format!("{prelude}theorem t: {proposition}")),
            expected,
            "{proposition}"
        );
    }
}

#[test]
fn an_error_inside_a_proposition_is_the_error_of_the_expression() {
    let prelude = "def boom(n):\n    if n > 1: throw \"boom \" + n\n    return true\nclass Item\n";
    for proposition in [
        "limit > 0",
        "all n in [1, 2, 3]: boom(n)",
        "all n in [1, 2]: all m in [0, 3]: boom(m)",
        "none n in [3]: boom(n)",
        "all n in 5: n > 0",
        "all n in [1]: undefined_function(n)",
        "all n in [1, 2]: n()",
        "boom(2)",
    ] {
        let expected = outcome(&format!("{prelude}{proposition}"));
        assert!(expected.is_err(), "{proposition} raises");
        assert_eq!(
            outcome(&format!("{prelude}theorem t: {proposition}")),
            expected,
            "{proposition}"
        );
    }
    for thrown in ["\"boom\"", "7", "[1, \"two\"]", "{code: 7}", "null"] {
        let caught = |statement: &str| {
            outcome(&format!(
                "def boom():\n    throw {thrown}\ncaught = 0\ntry: {statement}\ncatch: caught = error\n[caught, error_free]"
            ))
        };
        let expected = caught("all n in [1]: boom()");
        assert!(expected.is_err(), "{thrown}: {expected:?}");
        assert_eq!(
            caught("theorem t: all n in [1]: boom()"),
            expected,
            "{thrown}"
        );
        let kept = |statement: &str| {
            outcome(&format!(
                "def boom():\n    throw {thrown}\ncaught = 0\ntry: {statement}\ncatch: caught = error\ncaught"
            ))
        };
        let expected = kept("all n in [1]: boom()");
        assert!(expected.is_ok(), "{thrown}: {expected:?}");
        assert_eq!(
            kept("theorem t: all n in [1]: boom()"),
            expected,
            "{thrown}"
        );
    }
}

fn without_theorems(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("theorem "))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_proved_theorem_changes_nothing_in_a_program() {
    for program in [
        "limit = 3\nx = 1\nseen = []\nif x > 0:\n    theorem small: x < limit\n    seen.push(x)\nx = 2\nlimit = 1\nlimit = 0\nx = 0\n[x, seen]",
        "class Item\nif $Item.price > 0:\n    theorem cheap: $Item.price < limit\n    $Item.tag = $Item.price * 2\nlimit = 100\na = Item(price=5)\nb = Item(price=7)\nlimit = 1\nItem.map(i -> i.tag)",
        "calls = 0\nlog = []\nclass Note\ndef touch(n):\n    calls = calls + 1\n    log.push(n)\n    Note(n=n)\n    return true\ntheorem touched: all n in [1, 2]: touch(n)\ntotal = calls + log.length\ncalls = 5\n[total, calls, log, Note.length]",
        "x = 1\ny = x * 2\n{\n    theorem positive: y > 0\n    z = y + 1\n}\nx = 4\n[y, z]",
        "def area(w, h):\n    theorem positive: w * h > 0\n    return w * h\nsize = 3\na = area(size, 2)\nsize = 4\n[a, area(size, 5)]",
        "xs = [1, 2]\ntotal = xs.length\ntheorem short: all v in xs: v < 3\nxs.push(5)\ntotal",
    ] {
        let mut with = Runtime::new();
        let mut without = Runtime::new();
        let bare = without_theorems(program);
        assert_ne!(bare, program);
        let proved = outcome_in(&mut with, program);
        assert!(proved.is_ok(), "{program}: {proved:?}");
        assert_eq!(proved, outcome_in(&mut without, &bare), "{program}");
        assert_eq!(outline_of(&with), outline_of(&without), "{program}");
        let mut graph = graph_of(&with);
        for line in program.lines().map(str::trim) {
            if !line.starts_with("theorem ") {
                continue;
            }
            let rendered = generate(&tree(line)[0]);
            for entry in &mut graph {
                *entry = entry
                    .replace(&format!("{rendered};"), "")
                    .replace(&format!(";{rendered}"), "");
            }
        }
        graph.sort();
        assert_eq!(graph, graph_of(&without), "{program}");
        assert_eq!(with.assertions_run(), without.assertions_run(), "{program}");
    }
}

#[test]
fn a_theorem_is_decided_each_time_its_statement_runs() {
    let collect = "refuted = []\n";
    for (program, expected) in [
        (
            "n = 0\nwhile n < 5:\n    n = n + 1\n    try: theorem small: n < 3\n    catch: refuted.push(n)\nrefuted",
            (1..=5).filter(|n| *n >= 3).collect::<Vec<i32>>(),
        ),
        (
            "repeat 4 as k:\n    try: theorem even: k % 2 == 0\n    catch: refuted.push(k)\nrefuted",
            (0..4).filter(|k| k % 2 != 0).collect(),
        ),
        (
            "def check(v):\n    theorem bounded: v <= 2\n    return v\nvalues = [3, 1, 4, 2]\ni = 0\nwhile i < 4:\n    try: check(values[i])\n    catch: refuted.push(values[i])\n    i = i + 1\nrefuted",
            [3, 1, 4, 2].into_iter().filter(|v| *v > 2).collect(),
        ),
        (
            "class Box(this.size):\n    theorem sized: this.size > 0\nsizes = [2, 0, 5, -1]\ni = 0\nwhile i < 4:\n    try: Box(sizes[i])\n    catch: refuted.push(sizes[i])\n    i = i + 1\n[refuted, Box.length]",
            [2, 0, 5, -1].into_iter().filter(|s| *s <= 0).collect(),
        ),
        (
            "level = 1\nif level > 0:\n    try: theorem low: level < 3\n    catch: refuted.push(level)\nlevel = 2\nlevel = 3\nlevel = 4\nrefuted",
            [3, 4].into(),
        ),
        (
            "{\n    a = 1\n    theorem one: a == 1; b = 2\n}\ntry: theorem two: b == 3\ncatch: refuted.push(b)\nrefuted",
            [2].into(),
        ),
    ] {
        let program = format!("{collect}{program}");
        let result = outcome(&program).unwrap_or_else(|error| panic!("{program}: {error}"));
        let listed: Vec<String> = expected.iter().map(|item| format!("{item}.0")).collect();
        let listed = format!("[{}]", listed.join(","));
        assert!(
            result == listed || result.starts_with(&format!("[{listed},")),
            "{program}: {result}"
        );
    }
}

#[test]
fn nested_hypotheticals_leave_nothing_and_decide_as_their_expressions() {
    let prelude = "x = 1\nclass Item\ndef probe(n):\n    r = suppose x = n: x > 2\n    return r\ndef inner(n):\n    theorem positive: n > 0\n    Item(n=n)\n    return n\n";
    for (statement, expression) in [
        (
            "suppose:\n    x = 5\n    theorem five: x == 5\n    y = x",
            "v = suppose:\n    x = 5\n    x == 5\nv",
        ),
        (
            "theorem probed: all n in [3, 4]: probe(n)",
            "all n in [3, 4]: probe(n)",
        ),
        (
            "theorem probed: all n in [3, 1, 0]: probe(n)",
            "all n in [3, 1, 0]: probe(n)",
        ),
        (
            "theorem outer: all n in [1, 2]: inner(n) > 0",
            "all n in [1, 2]: inner(n) > 0",
        ),
        (
            "theorem outer: all n in [1, -1]: inner(n) > 0",
            "all n in [1, -1]: inner(n) > 0",
        ),
    ] {
        let mut oracle = Runtime::new();
        oracle.run(prelude).unwrap();
        let decided = outcome_in(&mut oracle, expression);
        let mut runtime = Runtime::new();
        runtime.run(prelude).unwrap();
        let result = outcome_in(&mut runtime, statement);
        match &decided {
            Ok(value) if value == "true" => {
                assert_eq!(result, Ok("null".to_string()), "{statement}")
            }
            Ok(value) if value == "false" => {
                let error = result.expect_err("a refutation");
                assert!(
                    error.starts_with("TypeError: theorem probed is false for n = 1.0"),
                    "{error}"
                );
            }
            Ok(other) => panic!("{expression} gives {other}"),
            Err(error) => assert_eq!(
                result.as_ref().map_err(|error| error
                    .split(" (line")
                    .next()
                    .unwrap_or_default()
                    .to_string()),
                Err(error.split(" (line").next().unwrap_or_default().to_string()),
                "{statement}"
            ),
        }
        let mut control = Runtime::new();
        control.run(prelude).unwrap();
        assert_eq!(state_of(&runtime), state_of(&control), "{statement}");
    }
}

#[test]
fn assertions_in_a_proposition_count_and_record_as_in_a_suppose_block() {
    let prelude = "def checked(n):\n    assert(n, 1)\n    return true\n";
    for argument in ["1", "2"] {
        let mut theorem = Runtime::new();
        let decided = outcome_in(
            &mut theorem,
            &format!("{prelude}theorem t: checked({argument})"),
        );
        let mut supposed = Runtime::new();
        let control = outcome_in(
            &mut supposed,
            &format!("{prelude}suppose:\n    checked({argument})"),
        );
        assert!(decided.is_ok(), "{argument}: {decided:?}");
        assert!(control.is_ok(), "{argument}: {control:?}");
        assert_eq!(theorem.assertions_run(), 1, "{argument}");
        assert_eq!(
            theorem.assertions_run(),
            supposed.assertions_run(),
            "{argument}"
        );
        let recorded = theorem.take_assertions();
        assert_eq!(recorded.len(), usize::from(argument == "2"), "{argument}");
        assert_eq!(
            format!("{recorded:?}"),
            format!("{:?}", supposed.take_assertions()),
            "{argument}"
        );
    }
}

fn usage(source: &str, limit: u64) -> (Result<String, String>, Option<StepUsage>) {
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(limit));
    let result = outcome_in(&mut runtime, source);
    (result, runtime.step_usage())
}

#[test]
fn a_theorem_spends_the_steps_of_its_expression_statement() {
    let mut draws = Draws(0x0287_5e1f);
    let mut compared = 0;
    for round in 0..90 {
        let chain = chain(&mut draws);
        let binders: Vec<&str> = chain.links.iter().map(|link| link.binder).collect();
        let failing: Vec<String> = binders
            .iter()
            .map(|binder| format!("{binder} == {}", draws.below(5)))
            .collect();
        let prelude = if round % 2 == 0 {
            String::new()
        } else {
            format!(
                "def stop(v, {}):\n    if {}: throw \"stop\"\n    return v\n",
                binders.join(", "),
                failing.join(" and ")
            )
        };
        let condition = if round % 2 == 0 {
            chain.condition.clone()
        } else {
            format!("stop(({}), {})", chain.condition, binders.join(", "))
        };
        let chain = Chain { condition, ..chain };
        let expression = format!("{prelude}{}", chain.source());
        let statement = format!("{prelude}theorem t: {}", chain.source());
        let (expected, full) = usage(&expression, 1_000_000);
        let (decided, spent) = usage(&statement, 1_000_000);
        let full = full.expect("a step usage");
        assert_eq!(spent, Some(full), "{statement}");
        match expected {
            Ok(value) if value == "true" => assert_eq!(decided, Ok("null".to_string())),
            Ok(value) => {
                assert_eq!(value, "false", "{expression}");
                assert!(
                    decided.is_err_and(|error| error.starts_with("TypeError: theorem t is false"))
                );
            }
            Err(error) => assert_eq!(decided, Err(error), "{statement}"),
        }
        let stride = usize::try_from(full.spent() / 12).unwrap_or(1).max(1);
        for limit in (1..full.spent()).step_by(stride) {
            let (left, left_usage) = usage(&expression, limit);
            let (right, right_usage) = usage(&statement, limit);
            assert_eq!(left_usage, right_usage, "{statement} under {limit}");
            if left_usage.is_some_and(|usage| usage.exceeded()) {
                assert_eq!(left, right, "{statement} under {limit}");
            }
            compared += 1;
        }
    }
    assert!(compared > 100, "{compared}");
}

#[test]
fn the_depth_limit_stands_where_the_expression_statement_meets_it() {
    on_a_large_stack(|| {
        let prelude = "def r(n):\n    if n == 0: return true\n    return r(n - 1)\n";
        let mut met = false;
        for depth in (10..120).step_by(3) {
            let chain = format!("all v in [1]: all w in [2]: r({depth})");
            let expression = outcome(&format!("{prelude}{chain}"));
            let statement = outcome(&format!("{prelude}theorem deep: {chain}"));
            match expression {
                Ok(value) => {
                    assert_eq!(value, "true", "{depth}");
                    assert_eq!(statement, Ok("null".to_string()), "{depth}");
                }
                Err(error) => {
                    met = true;
                    assert!(error.contains("depth exceeded"), "{error}");
                    assert_eq!(statement, Err(error), "{depth}");
                }
            }
        }
        assert!(met, "the limit is reached");
    });
}

#[test]
fn readings_that_the_accepted_runs_give_stay() {
    for source in [
        "theorem = 3\ntheorem + 1",
        "def theorem(n): return n * 2\ntheorem(4)",
        "theorem = {x: 2}\ntheorem.x",
        "o = {theorem: 1}\no.theorem",
        "f = theorem => theorem + 1\nf(1)",
        "xs = [1, 2]\nall theorem in xs: theorem > 0",
        "xs = [1, 2]\n[theorem * 2 for theorem in xs]",
        "class theorem\ntheorem.length",
        "theorem t: int",
        "flag = true\ntheorem t: flag",
        "class Item\ntheorem t: Item",
        "theorem suppose: 1 < 2",
        "theorem lambda: 1 < 2",
        "theorem = 1\nsolve theorem in [1, 2, 3]: theorem > 2\ntheorem",
        "theorem = [5]\ntheorem[0]",
        "theorem t: flag; x = 1",
        "x = 1\nif x: theorem t: flag",
    ] {
        let tree = format!("{:?}", tree(source));
        let accepted = format!(
            "{:?}",
            parse(&control(source)).unwrap_or_else(|error| panic!("{source}: {error}"))
        );
        assert_eq!(tree, renamed(&accepted), "{source}");
        assert_eq!(theorem_nodes(source), 0, "{source}");
        let expected = outcome(&control(source))
            .map(|value| renamed(&value))
            .map_err(|error| renamed(&error));
        assert_eq!(outcome(source), expected, "{source}");
    }
}

#[test]
fn every_header_reads_as_a_statement_where_only_the_theorem_reading_reads_the_input() {
    let beside = "theorem other: 1 < 2\n";
    for (source, value) in [
        ("flag = false\ntheorem t: flag", "theorem t is false"),
        ("theorem t: int", "int is not defined"),
        ("flag = true\ntheorem t: (flag)", ""),
    ] {
        let result = outcome(&format!("{beside}{source}\n7"));
        if value.is_empty() {
            assert_eq!(result, Ok("7.0".to_string()), "{source}");
        } else {
            assert!(result.is_err_and(|error| error.contains(value)), "{source}");
        }
    }
}

#[test]
fn the_accepted_error_stays_unless_the_theorem_reading_fails_further_on() {
    for (source, expected) in [
        ("theorem t:\ny = 1", Some("x =\ny = 1")),
        ("theorem t:\n", Some("x =\n")),
        ("theorem t: 1 < 2\ny = )", Some("x = 1 < 2\ny = )")),
        ("theorem t: 1 <\nz = 2", Some("x = 1 <\nz = 2")),
        (
            "theorem t: 1 < 2; z = 1\nw = (",
            Some("x = 1 < 2; z = 1\nw = ("),
        ),
        ("theorem t:", None),
    ] {
        let reported = |source: &str| {
            let error = Runtime::new()
                .run(source)
                .expect_err("the source does not parse");
            assert_eq!(error.kind(), ErrorKind::Syntax, "{source}");
            let position = error.position().expect("a syntax error has a position");
            (error.message(), position.line, position.column)
        };
        let wanted = match expected {
            Some(expression) => reported(expression),
            None => {
                let (message, line, column) = reported(&control(source));
                (renamed(&message), line, column)
            }
        };
        assert_eq!(reported(source), wanted, "{source}");
    }
}

#[test]
fn the_theorem_reading_runs_every_pass_of_the_accepted_sequence() {
    let header = "theorem zz: 1 < 2";
    let stand_in = "assert(true, true)";
    let mut programs = vec![
        "x = 2\ny = if x > 1 then 10 else 20\ny".to_string(),
        "x = 2\nif x > 1 then y = 10 else y = 20\ny".to_string(),
    ];
    for stage in [
        "intermediates",
        "junctions",
        "frontier",
        "nearest",
        "farthest",
        "siblings",
        "isolated",
    ] {
        let program = format!("base = 3\ncost = base * 2\nends = model |> {stage} |> nodes\nends");
        let unknown = (
            ErrorKind::Type,
            format!("{stage} is not an operation"),
            None,
        );
        let failed = |source: &str| {
            let error = Runtime::check(source).expect_err("no pass reads the source");
            (error.kind(), error.message(), error.position())
        };
        assert_eq!(failed(&format!("{program}\n)")), unknown, "{stage}");
        let headed = format!("{header}\n{program}\n)");
        assert_eq!(failed(&headed), unknown, "{headed}");
        let (kind, _, position) = failed(&control(&headed));
        assert_eq!(kind, ErrorKind::Syntax, "{headed}");
        assert!(position.is_some(), "{headed}");
        programs.push(program);
    }
    for program in &programs {
        for source in [
            format!("{header}\n{program}"),
            format!("{program}\n{header}"),
        ] {
            let stood_in = source.replace(header, stand_in);
            assert_eq!(theorem_nodes(&source), 1, "{source}");
            let read = tree(&source);
            let accepted = tree(&stood_in);
            assert_eq!(read.len(), accepted.len(), "{source}");
            for (statement, kept) in read.iter().zip(&accepted) {
                if !matches!(statement, Stmt::Theorem { .. }) {
                    assert_eq!(format!("{statement:?}"), format!("{kept:?}"), "{source}");
                }
            }
            assert_eq!(outcome(&source), outcome(&stood_in), "{source}");
        }
    }
}

#[test]
fn a_theorem_renders_and_reads_back() {
    let mut round_trips = 0;
    for source in [
        "theorem t: x > 0",
        "theorem t: (flag)",
        "theorem nested: all a in xs: all b in ys: a < b",
        "theorem t: (x is 1)",
        "theorem guarded: all a in xs if a > 1: none b in ys: b == a",
        "theorem t: [1, 2].length == 2 and not flag",
    ] {
        let statements = tree(source);
        let [statement] = statements.as_slice() else {
            panic!("{source} is one statement");
        };
        let Stmt::Theorem { name, proposition } = statement else {
            panic!("{source} is a theorem");
        };
        let expression = generate(&Stmt::Expression(proposition.clone()));
        let expression = match proposition {
            Expr::Identifier(_) => format!("({expression})"),
            _ => expression,
        };
        let written = generate(statement);
        assert_eq!(written, format!("theorem {name}:{expression}"), "{source}");
        let reread = tree(&written);
        let [Stmt::Theorem { name: read, .. }] = reread.as_slice() else {
            panic!("{written} reads back as a theorem statement");
        };
        assert_eq!(read, name);
        let alone = generate(&Stmt::Expression(proposition.clone()));
        if tree(&alone) == [Stmt::Expression(proposition.clone())] {
            assert_eq!(tree(&written), statements, "{source}");
            round_trips += 1;
        }
    }
    assert!(round_trips >= 5, "{round_trips}");
}

#[test]
fn the_value_of_a_theorem_is_left_to_the_statements_around_it() {
    for (theorem, assertion) in [
        (
            "x = 5\nx\ntheorem t: x > 0",
            "x = 5\nx\nassert(x > 0, true)",
        ),
        (
            "def f():\n    x = 1\n    x + 1\n    theorem t: true\nf()",
            "def f():\n    x = 1\n    x + 1\n    assert(true, true)\nf()",
        ),
        (
            "{\n    y = 2\n    y * 3\n    theorem t: y > 1\n}",
            "{\n    y = 2\n    y * 3\n    assert(y > 1, true)\n}",
        ),
        ("theorem t: 1 < 2", "assert(1 < 2, true)"),
    ] {
        assert_eq!(outcome(theorem), outcome(assertion), "{theorem}");
    }
}

#[test]
fn a_refutation_rolls_back_the_statement_that_ran_it() {
    let (kind, message) = refusal("x = 1\nif x > 0:\n    theorem small: x < 3\nx = 5");
    assert_eq!(
        (kind, message.as_str()),
        (ErrorKind::Type, "theorem small is false")
    );
    assert_eq!(
        outcome("x = 1\nif x > 0:\n    theorem small: x < 3\ntry: x = 5\ncatch: pass\nx"),
        Ok("1.0".to_string())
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
fn the_synthesized_records_state_theorems_and_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.287.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.into_iter().enumerate() {
        assert_eq!(record.id, format!("synth-287-{:04}", index + 1));
        assert!(theorem_nodes(&record.code) > 0, "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        let case = common::Case {
            title: record.description,
            source: record.code,
            expected: record.returns,
        };
        run_checked(&case);
    }
}

fn piped(input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .arg("--plain")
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

#[test]
fn a_line_repl_shows_a_theorem_as_it_shows_an_assertion() {
    let session = "x = 1\ntheorem t: x > 0\nx\ntheorem u: x < 0\nx\n";
    let control = "x = 1\nassert(x > 0, true)\nx\nmissing_name\nx\n";
    for newline in ["\n", "\r\n"] {
        let decided = piped(&session.replace('\n', newline));
        let asserted = piped(&control.replace('\n', newline));
        assert!(decided.status.success(), "{decided:?}");
        let lines = |output: &[u8]| -> Vec<String> {
            String::from_utf8_lossy(output)
                .lines()
                .map(str::to_string)
                .collect()
        };
        assert_eq!(lines(&decided.stdout), lines(&asserted.stdout));
        assert_eq!(
            lines(&decided.stderr),
            ["TypeError: theorem u is false (line 1, column 1)"]
        );
    }
}

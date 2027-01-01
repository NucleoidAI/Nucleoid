mod common;

use std::num::NonZeroU64;
use std::process::{Command, Output, Stdio};
use std::thread;

use nucleoid::lang::ast::generator::generate;
use nucleoid::lang::ast::{Stmt, parse};
use nucleoid::{ErrorKind, Runtime, StepUsage, Value};
use serde::Deserialize;

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid proves an example over a finite domain and refutes another with its counterexample",
    "Nucleoid decides an example in a hypothetical world that leaves nothing behind",
    "Nucleoid refutes an example over a class with the instance that breaks it",
    "Nucleoid reads example with one bare name as a typed declaration beside example statements",
];
const REFERENCE_TITLE: &str = "Nucleoid checks worked examples of a function without naming them";
const FEATURES_TITLE: &str =
    "Example statements check worked examples of a grading rule without naming them";
const EXAMPLES_TITLE: &str = "Example statements find the time slot that ends before it starts";

const CONTROL: &str = "exemplar";
const STAND_IN: &str = "assert(true, true)";
const ALIGNED: &str = "example  :";
const THEOREM: &str = "theorem t:";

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

fn example_nodes(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("Example { proposition: ")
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
    runtime
        .serialize_json(value)
        .unwrap_or_else(|error| error.to_string())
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

fn as_example(result: Result<String, String>) -> Result<String, String> {
    result.map_err(|error| error.replace("theorem t ", "example "))
}

fn renamed(text: &str) -> String {
    text.replace(CONTROL, "example")
}

fn control(source: &str) -> String {
    source.replace("example", CONTROL)
}

fn on_a_large_stack(test: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn the_new_cases_state_examples_and_run_every_assertion() {
    let documents = documents();
    for title in own_titles() {
        let cases: Vec<&common::Case> = documents
            .iter()
            .flatten()
            .filter(|case| case.title == title)
            .collect();
        let [case] = cases.as_slice() else {
            panic!("{title} is one case");
        };
        assert!(example_nodes(&case.source) > 0, "{title} states an example");
        assert!(case.expected.is_some(), "{title} declares a return");
        assert!(!protected(&case.source).is_empty(), "{title} asserts");
        run_checked(case);
    }
}

#[test]
fn the_documents_state_example_statements() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("\n### Example statements\n")
        .expect("the language reference documents the statement");
    let (section, _) = section.split_once("\n### ").unwrap();
    let program = section.split("```").nth(1).unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(program.trim(), source.trim());
    for line in [
        &format!("returns `{}`", case.expected.unwrap()),
        &format!("`{REFERENCE_TITLE}`"),
        "[NUC 290](nuc-0290.md)",
        "[example statements](../nucleoid.spec.md#example-statements)",
    ] {
        assert!(section.replace("\n  ", " ").contains(line), "{line}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Example statements\n")
        .expect("the specification states the statement");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for line in [
        &format!("`{first}`"),
        &format!("`{last}`"),
        &format!("`{REFERENCE_TITLE}`"),
        "[NUC 290](docs/nuc-0290.md)",
        "`tests/example_statements.rs`",
    ] {
        assert!(contract.contains(line), "{line}");
    }
    for (document, link) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 290](docs/nuc-0290.md)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 290](nuc-0290.md)",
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
        Value::Bool(true) => outcome(prelude),
        Value::Bool(false) => {
            let bindings = chain
                .refutation(prelude)
                .unwrap_or_else(|| panic!("{} has a counterexample", chain.source()));
            let bindings: Vec<String> = bindings
                .iter()
                .map(|(binder, member)| format!("{binder} = {member}.0"))
                .collect();
            Err(format!(
                "TypeError: example is false for {} (line {}, column 1)",
                bindings.join(", "),
                prelude.lines().count() + 1
            ))
        }
        other => panic!("{} gives {other:?}", chain.source()),
    }
}

#[test]
fn an_example_is_proved_exactly_when_its_chain_holds_and_names_its_first_rejected_tuple() {
    let mut draws = Draws(0x2900_0290);
    let mut refuted = 0;
    let mut proved = 0;
    for round in 0..160 {
        let prelude = if round % 2 == 0 { "" } else { "base = 1\n" };
        let chain = chain(&mut draws);
        let expected = verdict(prelude, &chain);
        let actual = outcome(&format!("{prelude}example: {}", chain.source()));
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
fn an_example_decides_as_the_theorem_with_its_proposition() {
    let prelude = "def boom(n):\n    if n > 1: throw \"boom \" + n\n    return true\nclass Item\na = Item(n=3)\nb = Item(n=0)\nc = Item(n=4)\no = {}\no.me = o\nxs = [1, 2]\ndef touch(n):\n    xs.push(n)\n    Item(n=n)\n    return true\n";
    let mut draws = Draws(0x0290_e8a3);
    let mut propositions: Vec<String> = (0..60).map(|_| chain(&mut draws).source()).collect();
    propositions.extend(
        [
            "all v in [1, 5]: all w in [7, 3]: v < w",
            "all v in [1, 2, 3, 4] if v % 2 == 0: v < 4",
            "every v in [2, 4]: v % 2 == 0",
            "none v in [1, 2, 3]: v > 1",
            "all i in Item: i.n > 0",
            "all i in Item: i.n >= 0",
            "all i in Item: all j in Item: i == j or i.n != j.n + 1",
            "none i in Item: i.n > 3",
            "all v in [\"a\\\"b\", [3, null], {id: \"c\", n: 0}, 0 / 0, -0, 1.5]: v == 7",
            "all v in [o]: false",
            "all v in [Item]: false",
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
            "(o)",
            "0 / 0",
            "xs.length",
            "all v in null: v > 0",
            "any v in xs: v > 1",
            "any v in xs: v > 5",
            "not (1 < 2)",
            "(xs[0] is 1)",
            "limit > 0",
            "all n in [1, 2, 3]: boom(n)",
            "all n in [1, 2]: all m in [0, 3]: boom(m)",
            "none n in [3]: boom(n)",
            "all n in 5: n > 0",
            "all n in [1]: undefined_function(n)",
            "all n in [1, 2]: n()",
            "boom(2)",
            "touch(3)",
            "all n in [5, 6]: touch(n) and n < 6",
            "xs.push(9) > 0",
        ]
        .map(str::to_string),
    );
    for proposition in &propositions {
        for header in [ALIGNED, "example:"] {
            let mut theorem = Runtime::new();
            let stated = outcome_in(&mut theorem, &format!("{prelude}{THEOREM} {proposition}"));
            let mut runtime = Runtime::new();
            let decided = outcome_in(&mut runtime, &format!("{prelude}{header} {proposition}"));
            assert_eq!(decided, as_example(stated), "{header} {proposition}");
            assert_eq!(outline_of(&runtime), outline_of(&theorem), "{proposition}");
        }
    }
}

#[test]
fn an_error_inside_a_proposition_is_the_error_of_the_expression() {
    let prelude = "def boom(n):\n    if n > 1: throw \"boom \" + n\n    return true\nclass Item\n";
    for proposition in [
        "limit > 0",
        "all n in [1, 2, 3]: boom(n)",
        "none n in [3]: boom(n)",
        "all n in 5: n > 0",
        "all n in [1, 2]: n()",
    ] {
        let expected = outcome(&format!("{prelude}{proposition}"));
        assert!(expected.is_err(), "{proposition} raises");
        assert_eq!(
            outcome(&format!("{prelude}example: {proposition}")),
            expected,
            "{proposition}"
        );
    }
    for thrown in ["\"boom\"", "7", "[1, \"two\"]", "{code: 7}", "null"] {
        for ending in ["[caught, error_free]", "caught"] {
            let caught = |statement: &str| {
                outcome(&format!(
                    "def boom():\n    throw {thrown}\ncaught = 0\ntry: {statement}\ncatch: caught = error\n{ending}"
                ))
            };
            assert_eq!(
                caught("example: all n in [1]: boom()"),
                caught("all n in [1]: boom()"),
                "{thrown} {ending}"
            );
        }
    }
}

#[test]
fn only_true_proves_and_any_other_value_is_not_a_proposition() {
    let prelude = "class Item\no = {}\nxs = [1, 2]\n";
    for proposition in [
        "true",
        "2 < 1",
        "1",
        "\"yes\"",
        "null",
        "[]",
        "x => x",
        "(Item)",
        "any v in xs: v > 1",
    ] {
        let mut runtime = Runtime::new();
        let value = runtime
            .run(&format!("{prelude}{proposition}"))
            .unwrap_or_else(|error| panic!("{proposition}: {error}"));
        let expected = match value {
            Value::Bool(true) => outcome(prelude),
            Value::Bool(false) => Err("TypeError: example is false (line 4, column 1)".to_string()),
            _ => Err("TypeError: example is not a proposition (line 4, column 1)".to_string()),
        };
        assert_eq!(
            outcome(&format!("{prelude}example: {proposition}")),
            expected,
            "{proposition}"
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
fn an_example_spends_the_steps_of_its_expression_statement() {
    let mut draws = Draws(0x0290_57e9);
    let mut compared = 0;
    for _ in 0..60 {
        let chain = chain(&mut draws);
        let expression = chain.source();
        let statement = format!("example: {expression}");
        let (expected, full) = usage(&expression, 1_000_000);
        let (decided, spent) = usage(&statement, 1_000_000);
        let full = full.expect("a step usage");
        assert_eq!(spent, Some(full), "{statement}");
        match expected {
            Ok(value) if value == "true" => assert_eq!(decided, Ok("null".to_string())),
            Ok(value) => {
                assert_eq!(value, "false", "{expression}");
                assert!(
                    decided.is_err_and(|error| error.starts_with("TypeError: example is false"))
                );
            }
            Err(error) => assert_eq!(decided, Err(error), "{statement}"),
        }
        let stride = usize::try_from(full.spent() / 8).unwrap_or(1).max(1);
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
            let statement = outcome(&format!("{prelude}example: {chain}"));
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

fn without_examples(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("example:"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_proved_example_changes_nothing_in_a_program() {
    for program in [
        "limit = 3\nx = 1\nseen = []\nif x > 0:\n    example: x < limit\n    seen.push(x)\nx = 2\nlimit = 1\nlimit = 0\nx = 0\n[x, seen]",
        "class Item\nif $Item.price > 0:\n    example: $Item.price < limit\n    $Item.tag = $Item.price * 2\nlimit = 100\na = Item(price=5)\nb = Item(price=7)\nlimit = 1\nItem.map(i -> i.tag)",
        "calls = 0\nlog = []\nclass Note\ndef touch(n):\n    calls = calls + 1\n    log.push(n)\n    Note(n=n)\n    return true\nexample: all n in [1, 2]: touch(n)\ntotal = calls + log.length\ncalls = 5\n[total, calls, log, Note.length]",
        "x = 1\ny = x * 2\n{\n    example: y > 0\n    z = y + 1\n}\nx = 4\n[y, z]",
        "def area(w, h):\n    example: w * h > 0\n    return w * h\nsize = 3\na = area(size, 2)\nsize = 4\n[a, area(size, 5)]",
        "xs = [1, 2]\ntotal = xs.length\nexample: all v in xs: v < 3\nxs.push(5)\ntotal",
        "flag = 1 < 2\nexample: (flag)\nflag = 2 < 1\nflag",
    ] {
        let mut with = Runtime::new();
        let mut without = Runtime::new();
        let bare = without_examples(program);
        assert_ne!(bare, program);
        let proved = outcome_in(&mut with, program);
        assert!(proved.is_ok(), "{program}: {proved:?}");
        assert_eq!(proved, outcome_in(&mut without, &bare), "{program}");
        assert_eq!(outline_of(&with), outline_of(&without), "{program}");
        let mut graph = graph_of(&with);
        for line in program.lines().map(str::trim) {
            if !line.starts_with("example:") {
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
fn an_example_is_decided_each_time_its_statement_runs() {
    let collect = "refuted = []\n";
    for (program, expected) in [
        (
            "n = 0\nwhile n < 5:\n    n = n + 1\n    try: example: n < 3\n    catch: refuted.push(n)\nrefuted",
            (1..=5).filter(|n| *n >= 3).collect::<Vec<i32>>(),
        ),
        (
            "repeat 4 as k:\n    try: example: k % 2 == 0\n    catch: refuted.push(k)\nrefuted",
            (0..4).filter(|k| k % 2 != 0).collect(),
        ),
        (
            "def check(v):\n    example: v <= 2\n    return v\nvalues = [3, 1, 4, 2]\ni = 0\nwhile i < 4:\n    try: check(values[i])\n    catch: refuted.push(values[i])\n    i = i + 1\nrefuted",
            [3, 1, 4, 2].into_iter().filter(|v| *v > 2).collect(),
        ),
        (
            "class Box(this.size):\n    example: this.size > 0\nsizes = [2, 0, 5, -1]\ni = 0\nwhile i < 4:\n    try: Box(sizes[i])\n    catch: refuted.push(sizes[i])\n    i = i + 1\n[refuted, Box.length]",
            [2, 0, 5, -1].into_iter().filter(|s| *s <= 0).collect(),
        ),
        (
            "level = 1\nif level > 0:\n    try: example: level < 3\n    catch: refuted.push(level)\nlevel = 2\nlevel = 3\nlevel = 4\nrefuted",
            [3, 4].into(),
        ),
        (
            "{\n    a = 1\n    example: a == 1; b = 2\n}\ntry: example: b == 3\ncatch: refuted.push(b)\nrefuted",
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
    let prelude = "x = 1\nclass Item\ndef probe(n):\n    r = suppose x = n: x > 2\n    return r\ndef inner(n):\n    example: n > 0\n    Item(n=n)\n    return n\n";
    for (statement, expression) in [
        (
            "suppose:\n    x = 5\n    example: x == 5\n    y = x",
            "v = suppose:\n    x = 5\n    x == 5\nv",
        ),
        (
            "example: all n in [3, 4]: probe(n)",
            "all n in [3, 4]: probe(n)",
        ),
        (
            "example: all n in [3, 1, 0]: probe(n)",
            "all n in [3, 1, 0]: probe(n)",
        ),
        (
            "example: all n in [1, 2]: inner(n) > 0",
            "all n in [1, 2]: inner(n) > 0",
        ),
        (
            "example: all n in [1, -1]: inner(n) > 0",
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
                    error.starts_with("TypeError: example is false for n = 1.0"),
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
        let mut example = Runtime::new();
        let decided = outcome_in(
            &mut example,
            &format!("{prelude}example: checked({argument})"),
        );
        let mut supposed = Runtime::new();
        let control = outcome_in(
            &mut supposed,
            &format!("{prelude}suppose:\n    checked({argument})"),
        );
        assert!(decided.is_ok(), "{argument}: {decided:?}");
        assert!(control.is_ok(), "{argument}: {control:?}");
        assert_eq!(example.assertions_run(), 1, "{argument}");
        assert_eq!(
            example.assertions_run(),
            supposed.assertions_run(),
            "{argument}"
        );
        let recorded = example.take_assertions();
        assert_eq!(recorded.len(), usize::from(argument == "2"), "{argument}");
        assert_eq!(
            format!("{recorded:?}"),
            format!("{:?}", supposed.take_assertions()),
            "{argument}"
        );
    }
}

#[test]
fn a_refutation_rolls_back_the_statement_that_ran_it() {
    let error = Runtime::new()
        .run("x = 1\nif x > 0:\n    example: x < 3\nx = 5")
        .expect_err("the refutation raises");
    assert_eq!(
        (error.kind(), error.message().as_str()),
        (ErrorKind::Type, "example is false")
    );
    assert_eq!(
        outcome("x = 1\nif x > 0:\n    example: x < 3\ntry: x = 5\ncatch: pass\nx"),
        Ok("1.0".to_string())
    );
}

#[test]
fn the_value_of_an_example_is_left_to_the_statements_around_it() {
    for (example, assertion) in [
        ("x = 5\nx\nexample: x > 0", "x = 5\nx\nassert(x > 0, true)"),
        (
            "def f():\n    x = 1\n    x + 1\n    example: 1 < 2\nf()",
            "def f():\n    x = 1\n    x + 1\n    assert(1 < 2, true)\nf()",
        ),
        (
            "{\n    y = 2\n    y * 3\n    example: y > 1\n}",
            "{\n    y = 2\n    y * 3\n    assert(y > 1, true)\n}",
        ),
        ("example: 1 < 2", "assert(1 < 2, true)"),
        ("x = 4\nexample: x > 1; x", "x = 4\nassert(x > 1, true); x"),
    ] {
        assert_eq!(outcome(example), outcome(assertion), "{example}");
    }
}

fn replaced(source: &str, statement: &str, by: &str) -> String {
    source
        .lines()
        .map(|line| if line == statement { by } else { line })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_example_reading_runs_every_pass_of_the_accepted_sequence() {
    let header = "example: 1 < 2";
    let mut programs = vec![
        "x = 2\ny = if x > 1 then 10 else 20\ny".to_string(),
        "x = 2\nif x > 1 then y = 10 else y = 20\ny".to_string(),
        "xs = [[1, 2], [3, 4]]\nxs.map(.[0])".to_string(),
        "solve n in [1, 2, 3]: n * n > 3\nn".to_string(),
        "theorem small: 1 < 2\nflag = 2 < 3\ntheorem t: (flag)\nflag".to_string(),
        "x = 3\ny = x > 1 and < 5\ny".to_string(),
        "xs = []\nrepeat 3 as example: xs.push(example)\nxs".to_string(),
        "n = 0\nrepeat 2 as example:\n    n = n + example\nn".to_string(),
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
            let stood_in = replaced(&source, header, STAND_IN);
            assert_eq!(example_nodes(&source), 1, "{source}");
            let read = tree(&source);
            let accepted = tree(&stood_in);
            assert_eq!(read.len(), accepted.len(), "{source}");
            for (statement, kept) in read.iter().zip(&accepted) {
                if !matches!(statement, Stmt::Example { .. }) {
                    assert_eq!(format!("{statement:?}"), format!("{kept:?}"), "{source}");
                }
            }
            assert_eq!(outcome(&source), outcome(&stood_in), "{source}");
        }
    }
}

#[test]
fn examples_stand_where_a_statement_begins() {
    for (source, stood_in) in [
        (
            "n = 0\nwhile n < 3:\n    example: n < 3\n    n = n + 1\nn",
            "n = 0\nwhile n < 3:\n    assert(n < 3, true)\n    n = n + 1\nn",
        ),
        (
            "def f():\n    defer:\n        example: 1 < 2\n    return 1\nf()",
            "def f():\n    defer:\n        assert(1 < 2, true)\n    return 1\nf()",
        ),
        (
            "x = 1\nif x > 0: example: x > 0\nx",
            "x = 1\nif x > 0: assert(x > 0, true)\nx",
        ),
        (
            "x = 0\nif x > 0: y = 1\nelse: example: x == 0\nx",
            "x = 0\nif x > 0: y = 1\nelse: assert(x == 0, true)\nx",
        ),
        (
            "x = 1\nif x > 0 then example: x > 0\nx",
            "x = 1\nif x > 0 then assert(x > 0, true)\nx",
        ),
        (
            "x = 0\nif x > 0 then y = 1 else example: x == 0\nx",
            "x = 0\nif x > 0 then y = 1 else assert(x == 0, true)\nx",
        ),
        (
            "f = (n) -> {\n    example: n > 0\n    return n\n}\nf(2)",
            "f = (n) -> {\n    assert(n > 0, true)\n    return n\n}\nf(2)",
        ),
        (
            "class Item\nif $Item.p > 0:\n    example: $Item.p < 10\n    $Item.q = $Item.p * 2\na = Item(p=2)\na.q",
            "class Item\nif $Item.p > 0:\n    assert($Item.p < 10, true)\n    $Item.q = $Item.p * 2\na = Item(p=2)\na.q",
        ),
        ("x = 1; example: x > 0", "x = 1; assert(x > 0, true)"),
        (
            "s = `${((n) -> { example: n > 0; return n })(3)}`\ns",
            "s = `${((n) -> { assert(n > 0, true); return n })(3)}`\ns",
        ),
        (
            "s = f\"{((n) -> { example: n > 0; return n })(3)}\"\ns",
            "s = f\"{((n) -> { assert(n > 0, true); return n })(3)}\"\ns",
        ),
        ("{ example : 1 < 2 }\n5", "{ assert(1 < 2, true) }\n5"),
    ] {
        assert_eq!(example_nodes(source), 1, "{source}");
        assert_eq!(outcome(source), outcome(stood_in), "{source}");
    }
}

#[test]
fn readings_that_the_accepted_runs_give_stay() {
    for source in [
        "example = 3\nexample + 1",
        "def example(n): return n * 2\nexample(4)",
        "example = {x: 2}\nexample.x",
        "o = {example: 1}\no.example",
        "f = example => example + 1\nf(1)",
        "xs = [1, 2]\nall example in xs: example > 0",
        "xs = [1, 2]\n[example * 2 for example in xs]",
        "class example\nexample.length",
        "example: int",
        "flag = true\nexample: flag",
        "class Item\nexample: Item",
        "class Box:\n    example: int\nb = Box()\nb.example",
        "example := 1 < 2\nexample",
        "example = 1\nsolve example in [1, 2, 3]: example > 2\nexample",
        "example = [5]\nexample[0]",
        "example: flag; x = 1",
        "x = 1\nif x: example: flag",
        "theorem t: 1 + 1 == 2\nexample: int",
        "n = 3\ns = \"{{ ((n) -> { example: n > 0; return n })(3) }}\"\ns",
        "s = `for example: ${1 + 1}`\ns",
    ] {
        let read = format!("{:?}", tree(source));
        let accepted = format!(
            "{:?}",
            parse(&control(source)).unwrap_or_else(|error| panic!("{source}: {error}"))
        );
        assert_eq!(read, renamed(&accepted), "{source}");
        assert_eq!(example_nodes(source), 0, "{source}");
        let expected = outcome(&control(source))
            .map(|value| renamed(&value))
            .map_err(|error| renamed(&error));
        assert_eq!(outcome(source), expected, "{source}");
    }
}

#[test]
fn one_bare_name_after_example_stays_a_typed_declaration_beside_examples() {
    let beside = "example: 1 < 2\n";
    for (source, declared) in [
        ("example: int", true),
        ("flag = true\nexample: flag", true),
        ("class Item\nexample: Item", true),
        ("flag = true\nexample: flag; y = 1", true),
        ("flag = true\nexample: (flag)", false),
    ] {
        let program = format!("{beside}{source}\n7");
        let typed = tree(&program)
            .iter()
            .filter(|statement| matches!(statement, Stmt::Declaration { .. }))
            .count();
        assert_eq!(typed, usize::from(declared), "{source}");
        let result = outcome(&program);
        if declared {
            let alone = outcome(&format!("{source}\n7")).expect_err("the declaration raises");
            let (message, _) = alone.split_once(" (line").unwrap();
            let raised = result.expect_err("the declaration raises");
            assert!(raised.starts_with(message), "{source}: {raised}");
        } else {
            assert_eq!(result, Ok("7.0".to_string()), "{source}");
        }
    }
}

#[test]
fn a_complete_example_never_hides_a_later_error() {
    let reported = |source: &str| {
        let error = Runtime::check(source).expect_err("the source does not parse");
        (error.kind(), error.message(), error.position())
    };
    for rest in ["y = )", "z = 2\nw = (", "if x:\n    y = ]", "f(\ny = [1,"] {
        let source = format!("example: 1 < 2\n{rest}");
        let stood_in = format!("{STAND_IN}\n{rest}");
        assert_eq!(reported(&source), reported(&stood_in), "{source}");
    }
    for (source, aligned) in [
        ("example: 1 <\nz = 2", "x =      1 <\nz = 2"),
        ("example: (1 < 2\nz = 2", "x =      (1 < 2\nz = 2"),
        ("example: [1,\nx = 5\nx", "x =      [1,\nx = 5\nx"),
    ] {
        assert_eq!(reported(source), reported(aligned), "{source}");
    }
}

#[test]
fn an_example_renders_and_reads_back() {
    let mut round_trips = 0;
    for (prelude, statement) in [
        ("flag = true\n", "example: (flag)"),
        ("x = 2\n", "example: x > 1"),
        ("xs = [1, 2]\n", "example: all v in xs if v > 0: v < 3"),
        ("a = 1\n", "example: (a is 1) and a < 2"),
        ("", "example: none v in [1, 2]: v > 2"),
        ("o = {n: 1}\n", "example: o.n == 1"),
        ("", "example : [1, 2].length == 2"),
        ("flag = false\n", "example: (flag = true)"),
        ("flag = false\n", "example: (flag = true) and true"),
        ("o = {n: 1}\n", "example: (o.n = 2) == 2"),
    ] {
        let statements = tree(&format!("{prelude}{statement}"));
        let read = statements.last().unwrap();
        let Stmt::Example { proposition } = read else {
            panic!("{statement} is an example");
        };
        let expression = generate(&Stmt::Expression(proposition.clone()));
        let bare = format!("example:{expression}");
        let reads_bare = parse(&format!("{prelude}{bare}"))
            .is_ok_and(|read_back| matches!(read_back.last(), Some(Stmt::Example { .. })));
        let expected = if reads_bare {
            bare
        } else {
            format!("example:({expression})")
        };
        let rendered = generate(read);
        assert_eq!(rendered, expected, "{statement}");
        let read_back = tree(&format!("{prelude}{rendered}"));
        assert!(
            matches!(read_back.last(), Some(Stmt::Example { .. })),
            "{rendered}"
        );
        if tree(&expression) == [Stmt::Expression(proposition.clone())] {
            assert_eq!(read_back, statements, "{statement}");
            round_trips += 1;
        }
        assert_eq!(
            outcome(&format!("{prelude}{rendered}")),
            outcome(&format!("{prelude}{statement}")),
            "{rendered}"
        );
    }
    assert!(round_trips >= 5, "{round_trips}");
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
fn the_synthesized_records_state_examples_and_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.290.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.into_iter().enumerate() {
        assert_eq!(record.id, format!("synth-290-{:04}", index + 1));
        assert!(example_nodes(&record.code) > 0, "{}", record.id);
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
    use std::io::Write as _;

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
fn a_line_repl_shows_an_example_as_it_shows_an_assertion() {
    let session =
        "x = 1\nexample: x > 0\nx\nexample: x < 0\nx\nexample: all v in [1, 5]: v < x + 3\nx\n";
    let control = "x = 1\nassert(x > 0, true)\nx\nmissing_name\nx\nmissing_name\nx\n";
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
            [
                "TypeError: example is false (line 1, column 1)",
                "TypeError: example is false for v = 5.0 (line 1, column 1)",
            ]
        );
    }
}

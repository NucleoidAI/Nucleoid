mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use nucleoid::graph::{NodeKey, NodeKind};
use nucleoid::lang::ast::generator::{generate, generate_all};
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, Stmt, parse, parse_expression, parse_program};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid solves for the first value that meets a goal and raises when none does",
    "Nucleoid solves for an instance of a class and passes over the ones a rule refuses",
    "Nucleoid solves for two unknowns together with the first varying slowest",
];
const REFERENCE_TITLE: &str = "Nucleoid solves again whenever a standing condition turns true";
const FEATURES_TITLE: &str = "Solve statements find the price that reaches a profit";
const EXAMPLES_TITLE: &str = "Solve statements rebook a hall and a fee when demand grows";

struct Counterpart {
    title: &'static str,
    source: &'static str,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        source: "deposit = 0 months = 24 payment = (9600 - deposit) / months + 5 try: for i in \"0123\" if payment > 200: months := [12\n 36\n 40][i] ?? throw \"TypeError: solve found no value for months\" catch: assert: error, \"TypeError: solve found no value for months\" for i in \"012\" if payment > 200: deposit := [2400\n 6000\n 7200][i]\n[months\n deposit\n payment]",
        before: 73,
        after: 67,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        source: "class Van(this.capacity)\nVan(950) Van(540) Van(760) trip = {weight  500} spare = trip.van.capacity - trip.weight if spare > 300: throw \"too big\" for v in Van if spare < 100: try: trip.van := v catch: v assert: trip.van, Van[2]\n[760\n 720\n 620\n 500].find(w -> { trip.weight := w return spare >= 100 }) spare",
        before: 98,
        after: 94,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        source: "width = 10 length = 10 area = width * length fence = 2 * (width + length)\n[12\n 15\n 20].find(w -> { try: width := w; return [20\n 30\n 36].find(l -> { length := l return area >= 400 and fence <= 90 }) ?? missing catch: 0 }) assert: width@previous, 10\n[width\n length\n area\n fence]",
        before: 84,
        after: 70,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        source: "cost = 4 price = 7 profit = (price - cost) * (100 - price * 2) if profit < 700: price := [19\n 22\n 28].find(p -> { suppose price = p: return profit >= 750 }) cost = 10 assert: price@previous, 19 cost = 12\n[price\n profit]",
        before: 68,
        after: 65,
    },
    Counterpart {
        title: FEATURES_TITLE,
        source: "cost = 4 price = 7 profit = (price - cost) * (100 - price * 2) price := [9\n 12\n 28\n 35].find(p -> { suppose price = p: return profit >= 900 }) assert: price@previous, 7 cost = 10\n[price\n profit]",
        before: 61,
        after: 58,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        source: "class Hall\nHall(seats=100  rent=300) Hall(seats=250  rent=900) demand = 160 event = {} guests = demand - event.fee * 2 profit = guests * event.fee - event.hall.rent viable = guests <= event.hall.seats and profit >= 2800 def best(h): suppose event.hall = h: return [15\n 30\n 40].find(f -> { event.fee := f return viable }) if !viable: event.hall := Hall.find(best); event.fee := best(event.hall) assert: [event.hall.seats\n event.fee], [100\n 40] demand = 240\n[event.hall.seats\n event.fee\n guests\n profit]",
        before: 155,
        after: 136,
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

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn solve_nodes(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("Solve { unknowns: [")
        .count()
}

fn lexer_tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn protected(source: &str) -> Vec<String> {
    common::assertions::protected_assertions(&tree(source))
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

fn read(runtime: &mut Runtime, source: &str) -> serde_json::Value {
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    json_of(runtime, &value)
}

fn evaluate(source: &str) -> serde_json::Value {
    read(&mut Runtime::new(), source)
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

fn failure(source: &str) -> (ErrorKind, String) {
    let error = Runtime::new()
        .run(source)
        .expect_err("the program raises an error");
    (error.kind(), error.message())
}

fn syntax_error(source: &str) -> (String, usize, usize) {
    let error = parse(source).expect_err("the program does not parse");
    let position = error.position().expect("a syntax error has a position");
    (error.message(), position.line, position.column)
}

fn renamed(text: &str) -> String {
    text.replace("sulve", "solve").replace("Sulve", "Solve")
}

fn accepted_error(source: &str) -> (String, usize, usize) {
    let (message, line, column) = syntax_error(&source.replace("solve", "sulve"));
    (renamed(&message), line, column)
}

fn run_checked(case: &common::Case) -> serde_json::Value {
    let assertions = protected(&case.source).len();
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    json_of(&runtime, &value)
}

fn steps(source: &str) -> u64 {
    (1..=2_000)
        .find(|&limit| {
            let mut runtime = Runtime::new();
            runtime.set_step_limit(NonZeroU64::new(limit));
            runtime.run(source).is_ok()
        })
        .unwrap_or_else(|| panic!("{source} needs more than 2,000 steps"))
}

fn on_a_large_stack(test: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

fn sorted(items: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut items: Vec<String> = items.into_iter().collect();
    items.sort();
    items
}

fn dependencies(runtime: &Runtime, key: &str) -> Vec<String> {
    let node = runtime
        .graph
        .retrieve(&NodeKey::variable(key))
        .unwrap_or_else(|| panic!("{key} is filed"));
    sorted(node.dependencies.iter().map(ToString::to_string))
}

fn graph_of(runtime: &Runtime) -> Vec<String> {
    let graph = &runtime.graph;
    sorted(graph.nodes().map(|node| {
        format!(
            "{} {:?} {:?} {:?} {:?} {:?}",
            node.key,
            node.kind,
            node.node,
            sorted(node.dependencies.iter().map(ToString::to_string)),
            sorted(node.dependents.iter().map(ToString::to_string)),
            sorted(
                graph
                    .shape_dependencies(&node.key)
                    .map(|key| format!("{key:?}"))
            ),
        )
    }))
}

fn state_of(runtime: &Runtime) -> Vec<String> {
    let state = &runtime.state;
    let variables = state
        .variables()
        .map(|(name, value)| format!("{name} = {}", json_of(runtime, value)));
    let classes = state.classes().map(|class| format!("{class:?}"));
    let instances = state
        .classes()
        .flat_map(|class| &class.instances)
        .map(|id| format!("{id:?} {}", json_of(runtime, &Value::Object(id.clone()))));
    sorted(variables.chain(classes).chain(instances))
}

fn model_of(runtime: &Runtime) -> [Vec<String>; 2] {
    [state_of(runtime), graph_of(runtime)]
}

fn combinations(domains: &[&[&str]]) -> Vec<Vec<String>> {
    domains.iter().fold(vec![Vec::new()], |prefixes, domain| {
        prefixes
            .iter()
            .flat_map(|prefix| {
                domain.iter().map(move |candidate| {
                    let mut combination = prefix.clone();
                    combination.push((*candidate).to_string());
                    combination
                })
            })
            .collect()
    })
}

type Searched = Result<serde_json::Value, (ErrorKind, String)>;

fn solve_source(targets: &[&str], domains: &[&[&str]], goal: &str) -> String {
    let unknowns: Vec<String> = targets
        .iter()
        .zip(domains)
        .map(|(target, domain)| format!("{target} in [{}]", domain.join(", ")))
        .collect();
    format!("solve {}: {goal}", unknowns.join(", "))
}

fn solved(runtime: &mut Runtime, source: &str) -> Searched {
    match runtime.run(source) {
        Ok(value) => Ok(json_of(runtime, &value)),
        Err(error) => Err((error.kind(), error.message())),
    }
}

fn unrolled(runtime: &mut Runtime, targets: &[&str], domains: &[&[&str]], goal: &str) -> Searched {
    for combination in combinations(domains) {
        let assignments: Vec<String> = targets
            .iter()
            .zip(&combination)
            .map(|(target, candidate)| format!("{target} := {candidate}"))
            .collect();
        let trial = format!("suppose: {}; ({goal}) ? 1 : 0", assignments.join("; "));
        match runtime.run(&trial) {
            Ok(Value::Number(1.0)) => {
                let values: Vec<Value> = assignments
                    .iter()
                    .map(|assignment| runtime.run(assignment).unwrap())
                    .collect();
                let read: Vec<serde_json::Value> =
                    values.iter().map(|value| json_of(runtime, value)).collect();
                return Ok(match read.as_slice() {
                    [value] => value.clone(),
                    values => json!(values),
                });
            }
            Ok(_) => {}
            Err(error) if error.thrown_value().is_some() => {}
            Err(error) => return Err((error.kind(), error.message())),
        }
    }
    let plural = if targets.len() > 1 { "s" } else { "" };
    Err((
        ErrorKind::Type,
        format!("solve found no value{plural} for {}", targets.join(", ")),
    ))
}

fn assert_unrolled(
    model: &str,
    targets: &[&str],
    domains: &[&[&str]],
    goal: &str,
    after: &[&str],
) -> Searched {
    let source = solve_source(targets, domains, goal);
    let label = format!("{model}\n{source}");
    let mut solving = Runtime::new();
    let mut twin = Runtime::new();
    read(&mut solving, model);
    read(&mut twin, model);
    let searched = solved(&mut solving, &source);
    assert_eq!(
        searched,
        unrolled(&mut twin, targets, domains, goal),
        "{label}"
    );
    runtime_equivalence::assert_equivalent(&solving, None, &twin, None);
    for step in after {
        assert_eq!(
            outcome_in(&mut solving, step),
            outcome_in(&mut twin, step),
            "{label}\n{step}"
        );
    }
    searched
}

#[test]
fn only_the_new_cases_solve_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    for case in documents.iter().flatten() {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(solve_nodes(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        let count = protected(&case.source).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        run_checked(case);
        assertions += count;
    }
    for title in own_titles() {
        let matching = documents
            .iter()
            .flatten()
            .filter(|case| case.title == title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    assert_eq!(written, 6);
    assert_eq!(assertions, 6);
    assert_eq!(cases, 1841);
}

#[test]
fn every_new_case_runs_as_its_accepted_counterpart() {
    let documents = documents();
    for Counterpart {
        title,
        source,
        before,
        after,
    } in COUNTERPARTS
    {
        let case = documents
            .iter()
            .flatten()
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is in its document"));
        assert_eq!(solve_nodes(source), 0, "{title} is accepted syntax");
        assert_eq!(
            (lexer_tokens(&case.source), lexer_tokens(source)),
            (after, before),
            "{title}"
        );
        assert_eq!(protected(&case.source), protected(source), "{title}");
        let accepted = common::Case {
            title: case.title.clone(),
            source: source.to_string(),
            expected: case.expected.clone(),
        };
        assert_eq!(run_checked(case), run_checked(&accepted), "{title}");
    }
}

#[test]
fn the_new_cases_stand_in_order_between_the_assignments_and_the_sums() {
    let [spec, reference, _, features, examples] = documents();
    for (cases, own, earlier, later) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid writes truthy values with one-shot assignments",
            "Nucleoid keeps base ten exponentiation reactive",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid separates one-shot actions from standing laws",
            "Nucleoid totals lists and populations with sum",
        ),
        (
            &features,
            &[FEATURES_TITLE][..],
            "Value assignments take an action once while declarations stay live",
            "Sums keep totals live as instances change",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Value assignments lock deposit rates while interest stays live",
            "Sums keep room and building power loads live",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} is in its document"))
        };
        let places: Vec<usize> = [earlier]
            .into_iter()
            .chain(own.iter().copied())
            .chain([later])
            .map(position)
            .collect();
        assert!(places.is_sorted_by(|left, right| left < right), "{own:?}");
    }
}

#[test]
fn the_documents_state_solve_statements() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (before, section) = reference
        .split_once("\n### Solve statements\n")
        .expect("the language reference documents solve statements");
    assert!(reference.find("\n### Truthy value assignment\n").unwrap() < before.len());
    assert!(before.len() < reference.find("\n### Is assignments\n").unwrap());
    let (section, _) = section.split_once("\n### ").unwrap();
    let example = section.split("```").nth(1).unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    for line in [
        &format!("returns `{}`", case.expected.unwrap()),
        &format!("`{REFERENCE_TITLE}`"),
        "[NUC 249](nuc-0249.md)",
        "[solve statements](../nucleoid.spec.md#solve-statements)",
    ] {
        assert!(section.replace("\n  ", " ").contains(line), "{line}");
    }
    for line in [
        "\nsolve name in domain: goal             the first candidate for which goal holds, assigned once (NUC 249)\n",
        "\nsolve a in xs, b in ys: goal           the first combination, the first target varying slowest (NUC 249)\n",
        "`solve found no value for <target>`",
        "`solve found no values for <target>, <target>`",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (before, contract) = specification
        .split_once("\n## Solve statements\n")
        .expect("the specification states solve statements");
    assert!(
        specification
            .find("\n## Truthy value assignment\n")
            .unwrap()
            < before.len()
    );
    assert!(
        before.len()
            < specification
                .find("\n## List and population sums\n")
                .unwrap()
    );
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for line in [
        &format!("`{first}`"),
        &format!("`{last}`"),
        "[NUC 249](docs/nuc-0249.md)",
        "`tests/solve_statements.rs`",
    ] {
        assert!(contract.contains(line), "{line}");
    }
    assert!(!contract.contains("```"));
    assert!(include_str!("../FEATURES.md").contains("[NUC 249](docs/nuc-0249.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 249](nuc-0249.md)"));
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    for line in [
        "      | supposeStmt\n      | solveStmt ",
        "solveStmt\n    ::= 'solve' solveUnknown (COMMA solveUnknown)* COLON expression ",
        "solveUnknown\n    ::= solveTarget IN clauseExpression ",
        "'{{(() -> { solve x in xs: x > 1; return x })()}}' (NUC 249)",
    ] {
        assert!(grammar.contains(line), "{line}");
    }
}

fn parts(source: &str) -> (Vec<(Expr, Expr)>, Expr) {
    let statements = tree(source);
    let [Stmt::Solve { unknowns, goal }] = statements.as_slice() else {
        panic!("{source} is one solve statement");
    };
    let unknowns = unknowns
        .iter()
        .map(|unknown| (unknown.target.clone(), unknown.domain.clone()))
        .collect();
    (unknowns, goal.clone())
}

fn expression(source: &str) -> Expr {
    parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

#[test]
fn a_solve_statement_builds_one_node_that_renders_and_reads_back() {
    assert_eq!(
        parts("solve x in xs: x > 1"),
        (
            vec![(expression("x"), expression("xs"))],
            expression("x > 1")
        )
    );
    assert_eq!(
        parts("solve o.x in 1..=3, this.y in [1, 2], $C.z in C: o.x + 1 == this.y"),
        (
            vec![
                (
                    expression("o.x"),
                    parts("solve q in 1..=3: q").0[0].1.clone()
                ),
                (expression("this.y"), expression("[1, 2]")),
                (expression("$C.z"), expression("C")),
            ],
            expression("o.x + 1 == this.y")
        )
    );
    for (source, canonical) in [
        ("solve x in xs: x > 1", "solve x in xs:x>1"),
        (
            "solve x in xs, y in ys: x == y and x",
            "solve x in xs,y in ys:x==y&&x",
        ),
        ("solve o.p.q in xs: o.p.q", "solve o.p.q in xs:o.p.q"),
        ("solve self.x in xs: self.x", "solve this.x in xs:this.x"),
        (
            "solve $Order.van in Van: $Order.fits",
            "solve $Order.van in Van:$Order.fits",
        ),
        (
            "solve every Order.van in $Van: $Order.fits",
            "solve $Order.van in $Van:$Order.fits",
        ),
        ("solve x@first in xs: x", "solve x@first in xs:x"),
        ("solve x in (every Van): x", "solve x in $Van:x"),
        ("solve x in 1..<n: x > 1", "solve x in 1..<n:x>1"),
        ("solve x in a ? xs : ys: x > 1", "solve x in (a?xs:ys):x>1"),
        (
            "solve x in xs if a else ys: x > 1",
            "solve x in (a?xs:ys):x>1",
        ),
        ("solve x in xs ?? ys: x > 1", "solve x in (xs??ys):x>1"),
        ("solve x in model |> nodes: x", "solve x in model|>nodes:x"),
        ("solve x in xs[1:]: x", "solve x in xs[1:]:x"),
        ("solve x in (lambda): x > 1", "solve x in (lambda):x>1"),
        ("solve x in (o.lambda): x > 1", "solve x in (o.lambda):x>1"),
        (
            "solve x in (lambda), y in (a + lambda): x",
            "solve x in (lambda),y in (a+lambda):x",
        ),
        ("solve x in lambdas: x > 1", "solve x in lambdas:x>1"),
        ("solve x in mylambda: x > 1", "solve x in mylambda:x>1"),
        ("solve x in xs: (x is 3)", "solve x in xs:x==3"),
        (
            "solve x in xs: all v in vs: v > x",
            "solve x in xs:(all v in vs:v>x)",
        ),
        (
            "solve x in xs: one v in vs: v > x",
            "solve x in xs:(one v in vs:v>x)",
        ),
        (
            "solve x in xs: all equal v in vs: v % x",
            "solve x in xs:(all equal v in vs:v%x)",
        ),
        ("solve x in xs: x > 1 ? a : b", "solve x in xs:(x>1?a:b)"),
        ("solve x in xs: x = 3", "solve x in xs:x=3"),
        ("solve x in xs: {a: x}", "solve x in xs:{\"a\":x}"),
        ("solve x in xs: x in ys", "solve x in xs:(x in ys)"),
        ("{ solve x in xs: x; y = 2 }", "{solve x in xs:x;y=2}"),
        (
            "solve x in xs: x\nsolve y in ys: y",
            "solve x in xs:x;solve y in ys:y",
        ),
    ] {
        let statements = tree(source);
        assert!(solve_nodes(source) > 0, "{source}");
        assert_eq!(generate_all(&statements), canonical, "{source}");
        assert_eq!(
            generate_all(&tree(canonical)),
            canonical,
            "{source} reads back"
        );
        assert_eq!(tree(canonical), statements, "{source} reads back");
    }
    let declaration = "def f(a, b=1):\n    solve a in xs, c in [b]: a > c\n    return a";
    let [function] = tree(declaration).try_into().unwrap();
    assert_eq!(
        generate(&function),
        "def f(a,b=1):\n    solve a in xs,c in [b]:a>c\n    return a"
    );
    assert_eq!(tree(&generate(&function)), [function]);
}

#[test]
fn a_goal_ends_where_an_expression_statement_would() {
    for (source, count) in [
        ("solve x in xs: x > 1; y = 2", 2),
        ("solve x in xs: x > 1 y = 2", 2),
        ("solve x in xs: x y", 2),
        ("solve x in xs: x is 3", 3),
        ("solve x in xs: (\n    x > 1\n    and x < 3\n)", 1),
        ("solve x in [\n    1,\n    2\n]: x > 1", 1),
        ("solve x in xs: x\n\n\ny", 2),
    ] {
        let statements = tree(source);
        assert_eq!(statements.len(), count, "{source}");
        assert!(matches!(statements[0], Stmt::Solve { .. }), "{source}");
    }
    let program = parse_program("x = 0\nsolve x in [1]: x\nx").unwrap();
    assert_eq!(
        program.positions,
        [
            Position::new(1, 1),
            Position::new(2, 1),
            Position::new(3, 1)
        ]
    );
    assert_eq!(expression("solve x in xs: x"), expression("solve"));
    assert!(format!("{:?}", expression("(v) => { solve x in xs: x }")).contains("Solve {"));
}

#[test]
fn the_accepted_readings_of_the_word_stay() {
    for source in [
        "solve = 1\nx = 3\nxs = [3]\nsolve x in xs",
        "solve = 1\nx = 3\nxs = [3]\ny = 0\nsolve x in xs if x > 2: y = 7\ny",
        "solve = 1\nn = 0\nsolve for c in \"ab\": n = n + 1\nn",
        "solve = 1\nx = 3\nsolve x in lambda: x\n1",
        "solve = 1\nx = true\nvs = [1, 2]\nsolve x in all v in vs: v > 1",
        "solve = 1\nx = true\nvs = [1, 2]\nsolve x in all equal v in vs: v",
        "solve = 1\nx = 3\nclass Item\nevery = 2\nsolve x in every Item: free",
        "solve = 1\nx = 3\nxs = [3]\nis = 4\nys = 5\nsolve x in xs is ys: free",
        "solve: int",
        "solve = 1\nsolve x: int",
        "solve = 3\nsolve + 1",
        "def solve(v) => v * 2\nsolve(4)",
        "solve = v => v + 1\nx = 2\nsolve(x)",
        "o = {solve: 5}\no.solve",
        "solve = {x: 4}\nsolve.x",
        "xs = [1, 2]\nall solve in xs: solve > 0",
        "xs = [1, 2]\nr = xs.map(solve -> solve + 1)\nr",
        "n = 0\nfor solve in \"ab\": n = n + 1\nn",
        "solve = v => 1\nx = 1\nxs = [1]\ny = 3\na = 5\nsuppose solve (x) in xs: a",
        "solve = \"S\"\nx = 1\nxs = [1]\n`${solve x in xs: y}`",
        "solve = \"S\"\nx = 1\nxs = [1]\n\"${solve}\"",
        "x = 1\nxs = [1]\n\"{{solve x in xs: y}}\"",
        "\"solve x in xs: y\"",
        "class C(solve): this.solve = solve\nc = C(4)\nc.solve",
        "enum E: solve, other\nE.solve",
        "solve",
        "solve x in [1]",
        "solve x in [1], y: x",
        "solve (x) in [1]: x",
        "solve xs[0] in [1]: x",
        "solve f() in [1]: x",
        "solve this in [1]: x",
        "solve $C in [1]: x",
        "solve .x in [1]: x",
        "solve \"x\" in [1]: x",
        "solve 5 in [1]: x",
        "solve x, y in [1]: x",
        "solve x in: x",
        "solve x in [1",
        "Solve x in [1]: x",
        "resolve x in [1]: x",
        "y = solve x in [1]: x > 0",
        "(solve x in [1]: x > 0)",
        "f(solve x in [1]: x > 0)",
        "f = a => solve x in [1]: x > 0",
        "def f(): return solve x in [1]: x > 0",
        "if solve x in [1]: x > 0",
        "throw solve x in [1]: x > 0",
        "assert: solve x in [1]: x > 0, 1",
    ] {
        let control = source.replace("solve", "sulve").replace("Solve", "Sulve");
        assert_eq!(
            format!("{:?}", parse(source)),
            renamed(&format!("{:?}", parse(&control))),
            "{source}"
        );
        assert_eq!(
            format!("{:?}", outcome(source)),
            renamed(&format!("{:?}", outcome(&control))),
            "{source}"
        );
        assert_eq!(
            format!("{:?}", parse_expression(source)),
            renamed(&format!("{:?}", parse_expression(&control))),
            "{source}"
        );
    }
}

#[test]
fn a_line_keeps_the_reading_of_the_run_that_parses_its_program() {
    let line = "solve x in every Item: free";
    assert_eq!(solve_nodes(line), 0);
    assert_eq!(solve_nodes(&format!("{line}\nsolve y in [1]: y")), 2);
    for class in ["Item", "$Item", "(every Item)"] {
        assert_eq!(solve_nodes(&format!("solve x in {class}: free")), 1);
    }
}

#[test]
fn a_later_error_is_reported_only_after_a_complete_header() {
    for (source, message, line, column) in [
        ("solve x in xs:", "Unexpected end of input", 1, 15),
        ("solve x in xs:\n", "Unexpected end of line", 2, 1),
        ("solve x in xs:\n    x > 1", "Unexpected end of line", 2, 5),
        ("solve x in xs: )", "Unexpected ')'", 1, 17),
        ("solve x in xs: x >", "Unexpected end of input", 1, 19),
        (
            "solve x in xs: (x > 1",
            "Expected ')' but found end of input",
            1,
            22,
        ),
        ("solve x in xs: if x: y", "Unexpected keyword 'if'", 1, 19),
        ("solve x in xs, y in ys:", "Unexpected end of input", 1, 24),
        ("solve x in xs: x > 1\ny = )", "Unexpected ')'", 2, 6),
        ("solve x in xs: x > 1\ny = 1, = 2", "Unexpected '='", 2, 10),
        ("solve x in xs: x > 1, 3", "Unexpected ','", 1, 23),
        (
            "solve x in xs: x > 1 else: y",
            "Unexpected keyword 'else'",
            1,
            26,
        ),
        (
            "solve x in xs: x > 1\nsolve y, z in xs: y",
            "Unexpected ','",
            2,
            10,
        ),
        (
            "def f():\n    solve x in xs: x\n    return )",
            "Unexpected ')'",
            3,
            13,
        ),
        ("f(1; 2)\nsolve x in xs: x\ny = )", "Unexpected ')'", 3, 6),
        ("solve x in xs: x\nf(1; 2)\ny = )", "Unexpected ')'", 3, 6),
        ("zs = 1, 2\nsolve x in xs: x\ny = )", "Unexpected ')'", 3, 6),
        (
            "solve x in xs: x\nt = `${x}`\ny = )",
            "Unexpected ')'",
            3,
            6,
        ),
        (
            "solve x in xs: x\nb = a > 0 and < 9\ny = )",
            "Unexpected ')'",
            3,
            6,
        ),
        (
            "fs = [f\n(a, b)]\nsolve x in xs: x\ny = )",
            "Unexpected ')'",
            4,
            6,
        ),
        (
            "fs = [v\n=> v + 1]\nsolve x in xs: x\ny = )",
            "Unexpected ')'",
            4,
            6,
        ),
        (
            "solve x in xs: x\nzs = those v in vs: v\nf(1; 2)",
            "Expected ')' but found ';'",
            3,
            4,
        ),
        (
            "t = `${(v => { solve x in xs: return x })(0)}`",
            "Unexpected keyword 'return'",
            1,
            38,
        ),
        (
            "t = `${(v => { solve x in xs: x return x })(0)}`\ny = )",
            "Unexpected ')'",
            2,
            6,
        ),
        (
            "t = f\"{(v => { solve x in xs: x return x })(0)}\"\ny = )",
            "Unexpected ')'",
            2,
            6,
        ),
    ] {
        let accepted = accepted_error(source);
        assert!((accepted.1, accepted.2) < (line, column), "{source}");
        assert_eq!(
            syntax_error(source),
            (message.to_string(), line, column),
            "{source}"
        );
    }
    for source in [
        "y = )\nsolve x in xs: x > 1",
        "y = )\nsolve x in xs:",
        "solve x, y in xs: x\ny = )",
        "solve x in xs\ny = )",
        "solve (x) in xs: x\ny = )",
        "zs = those v in vs: v\nf(1; 2)\nsolve x in xs: x",
        "solve x in xs\nb = a > 0 and < 9\ny = )",
        "b = a > 0 and < 9\nsolve x, y in xs: x\ny = )",
        "t = \"{{(v => { solve x in xs: x return x })(0)}}\"\ny = )",
        "t = `${solve x in xs: }`\ny = )",
        "solve = )",
    ] {
        let kept = parse(source).expect_err("the program does not parse");
        let control = parse(&source.replace("solve", "sulve")).expect_err("the control neither");
        assert_eq!(kept.to_string(), renamed(&control.to_string()), "{source}");
    }
}

#[test]
fn an_error_without_a_position_is_reported_only_after_a_complete_header() {
    let rejected = |source: &str| {
        let error = parse(source).expect_err("the program does not parse");
        (error.to_string(), error.position())
    };
    let unknown = ("TypeError: nothing is not an operation".to_string(), None);
    let accepted = |source: &str| {
        let (message, position) = rejected(&source.replace("solve", "sulve"));
        (renamed(&message), position)
    };
    for source in [
        "solve x in xs: (model |> nothing).length > 1",
        "solve x in xs: x\nm = model |> nothing",
        "solve x in xs: x\nf(1; 2)\nm = model |> nothing",
        "solve x in xs: x\nm = model |> nothing\nf(1; 2)",
        "t = `${(v => { solve x in xs: x return x })(0)}`\nm = model |> nothing",
    ] {
        assert_ne!(accepted(source), unknown, "{source}");
        assert_eq!(rejected(source), unknown, "{source}");
    }
    for source in [
        "m = model |> nothing\nsolve x in xs: x > 1",
        "m = model |> nothing\nsolve x in xs: x > 1\ny = )",
        "solve x in (model |> nothing): x",
        "m = model |> nothing\ny = )",
        "solve = model |> nothing",
        "solve x in xs\nm = model |> nothing",
    ] {
        assert_eq!(accepted(source), unknown, "{source}");
        assert_eq!(rejected(source), unknown, "{source}");
    }
    for source in [
        "y = )\nm = model |> nothing\nsolve x in xs: x > 1",
        "solve x in xs\nb = a > 0 and < 9\nm = model |> nothing",
        "solve x, y in xs: x\nm = model |> nothing",
        "y = )\nm = model |> nothing",
    ] {
        assert_ne!(accepted(source), unknown, "{source}");
        assert_eq!(rejected(source), accepted(source), "{source}");
    }
}

#[test]
fn a_word_before_the_statement_reads_as_a_statement_of_its_own() {
    for (source, name) in [
        ("x = 0\nsuppose solve x in [1]: x > 0", "suppose"),
        ("x = 0\nwhile solve x in [1]: x > 0", "while"),
    ] {
        assert_eq!(
            failure(source),
            (ErrorKind::Reference, format!("{name} is not defined")),
            "{source}"
        );
    }
    assert_eq!(evaluate("x = 0 solve x in [1, 2]: x > 1 x"), json!(2));
}

#[test]
fn solve_statements_stand_wherever_statements_stand() {
    for (source, expected) in [
        ("x = 0\nsolve x in [1, 2, 3]: x > 1\nx", json!(2)),
        ("x = 0; solve x in [1, 2]: x > 1; x", json!(2)),
        ("x = 0\nif true: solve x in [1, 2]: x > 1\nx", json!(2)),
        ("x = 0\nif true:\n    solve x in [1, 2]: x > 1\nx", json!(2)),
        (
            "x = 0\nif false: x = 9\nelse: solve x in [1, 2]: x > 1\nx",
            json!(2),
        ),
        (
            "x = 0\nif false: x = 9\nelse if true: solve x in [1, 2]: x > 1\nx",
            json!(2),
        ),
        (
            "n = 0\nfor c in \"ab\": solve n in [1, 2, 3]: n > 2\nn",
            json!(3),
        ),
        ("x = 0\nwhile x < 2: solve x in [1, 2]: x > 1\nx", json!(2)),
        ("x = 0\nrepeat 2: solve x in [1, 2]: x > 1\nx", json!(2)),
        (
            "x = 0\nrepeat 3 as i: solve x in [1, 2, 3]: x > i\nx",
            json!(3),
        ),
        (
            "x = 0\nrepeat: solve x in [1, 2]: x > 1\nuntil x > 1\nx",
            json!(2),
        ),
        (
            "x = 0\ntry: solve x in [1, 2]: x > 1 catch: x = 9\nx",
            json!(2),
        ),
        (
            "x = 0\ntry: throw 1 catch: solve x in [1, 2]: x > 1\nx",
            json!(2),
        ),
        (
            "x = 0\ntry: x = 5 catch: pass\nfinally: solve x in [1, 2]: x > 1\nx",
            json!(2),
        ),
        (
            "x = 0\ndef f():\n    defer:\n        solve x in [1, 2]: x > 1\n    x = 5\nf()\nx",
            json!(2),
        ),
        ("x = 0\n{ solve x in [1, 2]: x > 1 }\nx", json!(2)),
        (
            "x = 0\nr = suppose: solve x in [1, 2]: x > 1; x\n[r, x]",
            json!([2, 0]),
        ),
        (
            "x = 0\ndef f(a): solve x in [1, 2, 3]: x > a\nf(2)\nx",
            json!(3),
        ),
        (
            "def f(a):\n    solve a in [1, 2, 3]: a > 2\n    return a\nf(0)",
            json!(3),
        ),
        (
            "f = a => { solve a in [1, 2]: a > 1 return a }\nf(0)",
            json!(2),
        ),
        (
            "class C(limit):\n    this.limit = limit\n    solve this.size in [1, 5, 9]: this.size > this.limit\n    def grow(): solve this.size in [6, 7, 8]: this.size > this.limit + 2\nc = C(4)\nd = C(7)\nc.grow()\n[c.size, d.size]",
            json!([7, 9]),
        ),
        (
            "x = 0\ns = `${(v => { solve x in [1, 2]: x > 1 return x })(0)}`\n[s, x]",
            json!(["2", 2]),
        ),
        (
            "x = 0\ns = \"${(v => { solve x in [1, 2]: x > 1 return x })(0)}\"\n[s, x]",
            json!(["2", 2]),
        ),
        (
            "x = 0\ns = f\"{(v => { solve x in [1, 2]: x > 1 return x })(0)}\"\n[s, x]",
            json!(["2", 2]),
        ),
        (
            "solve = \"S\"\nx = 0\nxs = [1, 2]\nsolve x in xs: x > 1\n[`${solve x in xs: x}`, \"{{solve x in xs: x}}\", \"{{((v) => { solve x in [1]: x; return x })(0)}}\"]",
            json!([
                "S",
                "{{solve x in xs: x}}",
                "{{((v) => { solve x in [1]: x; return x })(0)}}"
            ]),
        ),
        (
            "def double(v) => v * 2\nx = 0\nr = double(1; 2)\nsolve x in [1, 5]: x > r[1]\nx",
            json!(5),
        ),
        (
            "xs = 1, 2, 3\nx = 0\nsolve x in xs: x > 1 and < 3\nx",
            json!(2),
        ),
        ("x = 0\nsolve x in [1, 2, 3].filter(> 1): x\nx", json!(2)),
        ("x = 0\nsolve x in [1, 2]: lambda v: v > 1\nx", json!(1)),
        (
            "x = 0\nsolve x in [1, 2, 3]: x > 1 if x > 2 else x > 2\nx",
            json!(3),
        ),
    ] {
        assert!(solve_nodes(source) > 0, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn targets_are_those_of_value_assignments() {
    let model = "class Item\ni = Item(x=1)\no = {a: 1, q: {}}\nn = 5\nt = \"a\"\nl = [1]\nz = null\nx = 1\ny = x * 2\ndef f(): 1\n";
    let mut assigned = 0;
    for target in [
        "x",
        "y",
        "fresh",
        "o.a",
        "o.b",
        "o.q.r",
        "i.x",
        "i.new",
        "z",
        "l",
        "f",
        "Item",
        "$Item.x",
        "Item.x",
        "$Nope.x",
        "o.b.c",
        "gone.x",
        "n.x",
        "t.x",
        "l.x",
        "z.x",
        "f.x",
        "o.value",
        "x@previous",
        "x@0",
        "o.a@first",
        "this.x",
        "self.x",
        "Math.x",
    ] {
        let searched = assert_unrolled(
            model,
            &[target],
            &[&["7"]],
            "true",
            &["[x, y, n, o, z]", "x = 3", "[x, y]"],
        );
        assigned += usize::from(searched.is_ok());
    }
    assert_eq!(assigned, 12);
    for (source, kind, message) in [
        (
            "class C\nsolve $C.x in [1]: true",
            ErrorKind::Type,
            "Cannot use ':=' on a class-level property",
        ),
        (
            "o = {}\nsolve o.value in [1]: true",
            ErrorKind::Type,
            "Cannot use 'value' as a property",
        ),
        (
            "x = 1\nsolve x@previous in [1]: true",
            ErrorKind::Type,
            "State versions are read-only",
        ),
        (
            "solve o.x in [1]: true",
            ErrorKind::Reference,
            "o is not defined",
        ),
        (
            "o = {}\nsolve o.value in []: true",
            ErrorKind::Type,
            "solve found no value for o.value",
        ),
    ] {
        assert_eq!(failure(source), (kind, message.to_string()), "{source}");
    }
}

#[test]
fn a_target_path_and_a_candidate_have_the_accepted_depth_limits() {
    on_a_large_stack(|| {
        let chain = |links: usize| format!("solve a{} in [1]: true", ".b".repeat(links));
        assert_eq!(parts(&chain(127)).0.len(), 1);
        assert_eq!(syntax_error(&chain(128)), accepted_error(&chain(128)));
        for (depth, reaches) in [(150, true), (250, false)] {
            let model = format!("d = [1]\nrepeat {depth}: d := [d]\nx = 0\n");
            let outcomes = ["solve x in [d]: true", "x := d"]
                .map(|line| outcome(&format!("{model}{line}\n1")));
            assert_eq!(outcomes[0], outcomes[1], "{depth}");
            assert_eq!(outcomes[0].is_ok(), reaches, "{depth}: {outcomes:?}");
        }
    });
}

#[test]
fn a_combination_may_name_one_target_twice() {
    assert_eq!(
        evaluate("x = 0\nsolve x in [1, 2], x in [3, 4]: x > 3"),
        json!([1, 4])
    );
    assert_eq!(
        evaluate("x = 0\nsolve x in [1, 2], x in [3, 4]: x > 3\n[x, x@previous]"),
        json!([4, 1])
    );
    assert_eq!(
        failure("x = 0\nsolve x in [5], x in [3, 4]: x > 4"),
        (
            ErrorKind::Type,
            "solve found no values for x, x".to_string()
        )
    );
}

#[test]
fn domains_are_the_collections_of_quantifiers_read_once_before_the_trials() {
    let model = "class Van\nVan(size=3)\nVan(size=5)\nxs = [1, 2, 3]\na = 1\nb = a * 2\nready = false\nx = 0\n";
    for (domain, goal, expected) in [
        ("xs", "x > 1", json!(2)),
        ("[4, 5]", "x > 4", json!(5)),
        ("1..=9", "x > 6", json!(7)),
        ("1..<4", "x > 2", json!(3)),
        ("Van", "x.size > 3", json!({"id": "obj:#", "size": 5})),
        ("$Van", "x.size > 3", json!({"id": "obj:#", "size": 5})),
        (
            "Van.filter(v -> v.size > 3)",
            "x",
            json!({"id": "obj:#", "size": 5}),
        ),
        (
            "why b",
            "x.state == \"stated\"",
            json!({"from": [], "holds": 1, "node": "a", "rule": "a = 1", "state": "stated"}),
        ),
        ("(why b |> nodes)", "x == \"a\"", json!("a")),
        ("xs if ready else [8, 9]", "x > 8", json!(9)),
        ("ready ? xs : [8, 9]", "x > 8", json!(9)),
        ("xs.map(v -> v * 10)", "x > 10", json!(20)),
        ("[x, x + 1]", "x == 1", json!(1)),
        ("(those v in xs: v > 1)", "x > 2", json!(3)),
    ] {
        assert_eq!(
            evaluate(&format!("{model}solve x in {domain}: {goal}")),
            expected,
            "{domain}"
        );
    }
    for domain in ["[]", "null", "xs.none", "Van.filter(v -> v.size > 9)"] {
        assert_eq!(
            failure(&format!("{model}solve x in {domain}: true")),
            (ErrorKind::Type, "solve found no value for x".to_string()),
            "{domain}"
        );
        assert_eq!(
            failure(&format!("{model}solve a in [1], x in {domain}: true")),
            (
                ErrorKind::Type,
                "solve found no values for a, x".to_string()
            ),
            "{domain}"
        );
    }
    for (domain, message) in [
        ("5", "5 is not a collection"),
        ("a", "a is not a collection"),
        ("\"ab\"", "\"ab\" is not a collection"),
        ("true", "true is not a collection"),
        ("Van[0].size", "Van[0].size is not a collection"),
    ] {
        assert_eq!(
            failure(&format!("{model}solve x in {domain}: true")),
            (ErrorKind::Type, message.to_string()),
            "{domain}"
        );
        assert_eq!(
            failure(&format!("{model}any v in {domain}: true")).1,
            message,
            "{domain}"
        );
    }
    assert_eq!(
        evaluate(
            "log = []\ndef options(v):\n    log.push(v)\n    return [1, 2, 3]\nx = 0\ny = 0\nsolve x in options(1), y in options(2): x + y > 5\n[x, y, log]"
        ),
        json!([3, 3, [1, 2]])
    );
    assert_eq!(
        evaluate("x = 5\ny = 0\nsolve x in [1, 2], y in [x]: y > x\n[x, y]"),
        json!([1, 5])
    );
    assert_eq!(
        evaluate("xs = [1, 2]\nx = 0\nsolve x in xs: xs.push(x + 10) > 0 and x > 1\n[x, xs]"),
        json!([2, [1, 2]])
    );
}

#[test]
fn candidates_keep_their_kind_as_value_assignments_keep_it() {
    for (source, expected) in [
        (
            "f = 0\nsolve f in [v => v, v => v * 2]: f(3) == 6\nf(5)",
            json!(10),
        ),
        (
            "def once(v) => v\ndef twice(v) => v * 2\nf = 0\nsolve f in [once, twice]: f(3) == 6\nf(5)",
            json!(10),
        ),
        (
            "a = {n: 2}\no = 0\nsolve o in [{n: 1}, a]: o.n > 1\na.n = 7\no.n",
            json!(7),
        ),
        (
            "class Van\nv = Van(n=2)\no = 0\nsolve o in [{n: 1}, v]: o.n > 1\nv.n = 7\n[o.n, o == v]",
            json!([7, true]),
        ),
        (
            "a = [1, 2]\no = 0\nsolve o in [[1], a]: o.length > 1\na.push(3)\n[o, a]",
            json!([[1, 2], [1, 2, 3]]),
        ),
        ("o = 5\nsolve o in [1, null]: o == null\n[o]", json!([null])),
        (
            "o = 0\nsolve o in [\"a\", \"\", false, 0, null]: !o\n[o]",
            json!([""]),
        ),
        (
            "o = 0\nsolve o in [Date(0), Date(86400000)]: o.getTime() > 0\no.getTime()",
            json!(86400000),
        ),
        (
            "o = 0\nsolve o in [/a/, /b+/]: o.test(\"bb\")\no.test(\"b\")",
            json!(true),
        ),
        (
            "class A\nclass B\nB()\no = 0\nsolve o in [A, B]: o.length > 0\no.length",
            json!(1),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn combinations_run_in_order_with_the_first_target_varying_slowest() {
    let mut runtime = Runtime::new();
    read(
        &mut runtime,
        "def note(v):\n    assert(v, null)\n    return false\na = 0\nb = 0\nc = 0",
    );
    assert!(
        runtime
            .run("solve a in [1, 2], b in [3, 4, 5], c in [6, 7]: note(a * 100 + b * 10 + c)")
            .is_err()
    );
    let seen: Vec<Value> = runtime
        .take_assertions()
        .into_iter()
        .map(|failure| failure.actual)
        .collect();
    let expected: Vec<Value> = [136, 137, 146, 147, 156, 157, 236, 237, 246, 247, 256, 257]
        .into_iter()
        .map(|number| Value::Number(f64::from(number)))
        .collect();
    assert_eq!(seen, expected);
    assert_eq!(
        evaluate("a = 0\nb = 0\nsolve a in 1..=9, b in 1..=9: a + b == 10 and a * b == 24\n[a, b]"),
        json!([4, 6])
    );
    assert_eq!(
        evaluate("a = 0\nb = 0\nsolve b in 1..=9, a in 1..=9: a + b == 10 and a * b == 24\n[a, b]"),
        json!([6, 4])
    );
}

#[test]
fn a_thrown_value_refuses_a_candidate_and_every_other_error_ends_the_search() {
    for (source, expected) in [
        (
            "x = 0\nif x == 1: throw \"no\"\nsolve x in [1, 2]: x > 0\nx",
            json!(2),
        ),
        (
            "def check(v):\n    if v < 3: throw v\n    return true\nx = 0\nsolve x in [1, 2, 3]: check(x)\nx",
            json!(3),
        ),
        (
            "x = 0\nsolve x in [1, 2]: x > 1 ? true : throw \"no\"\nx",
            json!(2),
        ),
        (
            "x = 0\ny = x * 2\nif y == 2: throw {code: 1}\nsolve x in [1, 2]: true\n[x, y]",
            json!([2, 4]),
        ),
        (
            "a = 1\nb = 2\nif a > b: throw \"order\"\nsolve b in [6], a in [5]: a < b\n[a, b]",
            json!([5, 6]),
        ),
        (
            "x = 0\nif x == 1: throw null\nsolve x in [1, 2]: true\nx",
            json!(2),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
    for (source, kind, message) in [
        (
            "a = 1\nb = 2\nif a > b: throw \"order\"\nsolve a in [5], b in [6]: a < b",
            ErrorKind::Type,
            "solve found no values for a, b",
        ),
        (
            "x = 0\nif x > 0: throw \"no\"\nsolve x in [1, 2]: true",
            ErrorKind::Type,
            "solve found no value for x",
        ),
        (
            "x = 0\nsolve x in [1, 2]: missing",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "x = 0\nsolve x in [1, 2]: x > 1 or missing",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "x = 0\nif x > 0: y = missing\nsolve x in [1, 2]: true",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "x = 0\nsolve x in [1, 2]: x.foo()",
            ErrorKind::Type,
            "number.foo is not a function",
        ),
        (
            "x = 0\nsolve x in missing: true",
            ErrorKind::Reference,
            "missing is not defined",
        ),
    ] {
        assert_eq!(failure(source), (kind, message.to_string()), "{source}");
    }
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(40));
    let error = runtime.run("x = 0\nsolve x in 1..=100: x < 0").unwrap_err();
    assert_eq!(error.message(), "Step limit exceeded");
}

#[test]
fn a_search_without_an_answer_raises_and_leaves_the_model() {
    let model = "class Account\n$Account.rich = $Account.balance > 100\nacct = Account(balance=50)\ntotal = Account.sum(a -> a.balance)\na = 1\nb = a + 1\nlog = [1]\ntrace = why b\nif a > 2: high = b\n";
    let mut runtime = Runtime::new();
    read(&mut runtime, model);
    let unchanged = model_of(&runtime);
    for (source, message) in [
        ("solve a in [2, 3]: b > 9", "solve found no value for a"),
        (
            "solve acct.balance in [200, 300]: total < 0",
            "solve found no value for acct.balance",
        ),
        (
            "solve a in [2, 3], acct.balance in [5]: total < 0",
            "solve found no values for a, acct.balance",
        ),
        (
            "solve fresh in [2, 3]: false",
            "solve found no value for fresh",
        ),
        (
            "solve acct.extra in [2]: false",
            "solve found no value for acct.extra",
        ),
        (
            "solve b in [7]: trace.length > 3",
            "solve found no value for b",
        ),
        (
            "solve log in [[5]]: log.length > 1",
            "solve found no value for log",
        ),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, source),
            Err(format!("TypeError: {message} (line 1, column 1)")),
            "{source}"
        );
        assert_eq!(model_of(&runtime), unchanged, "{source}");
        assert_eq!(
            read(&mut runtime, &format!("try: {source} catch: error")),
            json!(format!("TypeError: {message}")),
            "{source}"
        );
        assert_eq!(model_of(&runtime), unchanged, "{source}");
    }
    assert_eq!(
        read(
            &mut runtime,
            "a = 5\n[b, trace[0].holds, high, acct.rich, total, log]"
        ),
        json!([6, 6, 6, false, 50, [1]])
    );
}

#[test]
fn trials_roll_back_every_effect_of_the_goal() {
    let model = "class Account\n$Account.rich = $Account.balance > 100\nacct = Account(balance=50)\ntotal = Account.sum(a -> a.balance)\na = 1\nb = a + 1\nlog = [1]\nbox = {n: 1, keys: [1]}\ntrace = why b\nprobe = 0\n";
    for effect in [
        "a = 7",
        "a := 7",
        "a ??:= 7",
        "acct.balance = 500",
        "acct.extra = 1",
        "Account(balance=9)",
        "named = Account(balance=9)",
        "$Account.rich = $Account.balance > 10",
        "class Temp(v): this.v = v\n    Temp(1)",
        "def helper(v) => v + a\n    helper(1)",
        "delete b",
        "delete acct.balance",
        "delete log",
        "log.push(5)",
        "log.pop()",
        "box.n = 2",
        "box.keys.push(2)",
        "delete box.n",
        "c = b * 2\n    seen = why c",
        "if probe > 0: d = probe",
        "for x in Account: x.balance = 3",
        "repeat 3 as k: a = k",
        "suppose a = 9: b",
        "solve a in [4, 5]: b > 5",
        "local = 3\n    local = local + 1",
        "defer:\n        a = 8",
        "enum Kind: One, Two",
    ] {
        let program = format!("{model}def effect():\n    {effect}\n    return false\n");
        let mut solving = Runtime::new();
        let mut twin = Runtime::new();
        read(&mut solving, &program);
        read(&mut twin, &program);
        let unchanged = model_of(&solving);
        assert_eq!(
            solved(&mut solving, "solve probe in [1, 2]: effect()"),
            Err((
                ErrorKind::Type,
                "solve found no value for probe".to_string()
            )),
            "{effect}"
        );
        assert_eq!(model_of(&solving), unchanged, "{effect}");
        for candidate in ["1", "2"] {
            read(
                &mut twin,
                &format!("suppose: probe := {candidate}; effect()"),
            );
        }
        runtime_equivalence::assert_equivalent(&solving, None, &twin, None);
        let after = "a = 3\nacct.balance = 120\n[a, b, total, acct.rich, log, box, trace[0].holds, probe, Account.length]";
        assert_eq!(
            read(&mut solving, after),
            json!([3, 4, 120, true, [1], {"keys": [1], "n": 1}, 4, 0, 1]),
            "{effect}"
        );
    }
}

#[test]
fn what_a_goal_assigns_acts_in_its_trial_and_leaves_with_it() {
    for (source, expected) in [
        ("a = 1\nsolve a in [2]: a = 3\na", json!(2)),
        (
            "a = 1\nb = 9\nsolve a in [1, 2]: b = a > 1\n[a, b]",
            json!([2, 9]),
        ),
        (
            "log = []\ndef ok(v):\n    log.push(v)\n    return v > 2\nx = 0\nsolve x in [1, 2, 3]: ok(x)\n[x, log]",
            json!([3, []]),
        ),
        (
            "x = 0\nxs = [3, 1, 2]\nsolve x in xs: xs.sort()[0] == x\n[x, xs]",
            json!([1, [3, 1, 2]]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
    let mut runtime = Runtime::new();
    read(&mut runtime, "x = 0");
    read(
        &mut runtime,
        "def seen(v):\n    assert(v, 2)\n    return v > 1\nsolve x in [1, 2, 3]: seen(x)",
    );
    assert_eq!(runtime.assertions_run(), 2);
    let failures = runtime.take_assertions();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].actual, Value::Number(1.0));
}

#[test]
fn trials_restore_local_bindings() {
    for (source, expected) in [
        (
            "def f(a):\n    try: solve a in [1, 2]: a > 9 catch: pass\n    return a\nf(7)",
            json!(7),
        ),
        (
            "def f(a, b):\n    solve a in [1, 2], b in [3, 4]: a + b == 6\n    return [a, b]\nf(0, 0)",
            json!([2, 4]),
        ),
        (
            "r = []\nfor c in \"ab\":\n    solve c in [1, 2]: c > 1\n    r.push(c)\nr",
            json!([2, 2]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn a_null_or_undefined_read_of_a_search_marks_nothing_around_it() {
    for unknown in [
        "x in [gone, 2]: x == 2",
        "x in [o.gone, 2]: x == 2",
        "x in gone ?? [1, 2]: x == 2",
        "x in [1, 2]: gone == null and x == 2",
        "x in [1, 2]: o.gone == null and x == 2",
        "o.y in [null, 2]: o.y == 2",
    ] {
        let model = format!(
            "gone = null\no = {{}}\nx = 0\nclass Order\na = Order(need=3)\ndef f(v):\n    solve {unknown}\n    return v\n"
        );
        for (reader, expected) in [
            ("y = f(3)\ny", json!(3)),
            ("a.seen = f(3)\na.seen", json!(3)),
            ("[f(3), null ?? f(4)]", json!([3, 4])),
            ("if f($Order.need) > 0: $Order.seen = 1\na.seen", json!(1)),
            (
                "if [$Order.gone, f($Order.need)].length > 1: $Order.seen = 1\na.seen",
                json!(null),
            ),
            ("y = [gone, f(3)].length\ny", json!(null)),
        ] {
            assert_eq!(
                evaluate(&format!("{model}{reader}")),
                expected,
                "{unknown}: {reader}"
            );
        }
    }
}

#[test]
fn the_answer_is_a_fact_that_replaces_what_the_target_held() {
    let mut runtime = Runtime::new();
    read(
        &mut runtime,
        "cost = 4\nbase = 3\nprice = base * 2\nprofit = price - cost",
    );
    assert_eq!(dependencies(&runtime, "price"), ["base"]);
    assert_eq!(
        read(&mut runtime, "solve price in [5, 8, 9]: profit > 3"),
        json!(8)
    );
    assert!(dependencies(&runtime, "price").is_empty());
    assert_eq!(dependencies(&runtime, "profit"), ["cost", "price"]);
    assert_eq!(
        read(&mut runtime, "base = 50\ncost = 1\n[price, profit]"),
        json!([8, 7])
    );
    assert_eq!(
        read(&mut runtime, "[(why price)[0].rule, (why price)[0].state]"),
        json!(["price = 8", "stated"])
    );
    assert_eq!(
        read(&mut runtime, "[price@previous, price@0]"),
        json!([6, 6])
    );
}

#[test]
fn a_solve_statement_records_no_dependency_for_anything_around_it() {
    let model = "class Van\nVan(size=3)\nxs = [1, 2, 3]\nlimit = 1\nready = true\nx = 0\n";
    let mut runtime = Runtime::new();
    read(
        &mut runtime,
        &format!(
            "{model}def pick(v):\n    solve x in xs: x > limit\n    return v\npicked = pick(ready)"
        ),
    );
    assert_eq!(dependencies(&runtime, "picked"), ["pick", "ready"]);
    for (statement, changes, kept, solved_again) in [
        (
            "if ready: solve x in xs: x > limit",
            "limit = 2\nxs = [7, 8]",
            json!(2),
            json!(7),
        ),
        (
            "if ready: solve x in xs: x > limit",
            "x = 0",
            json!(0),
            json!(2),
        ),
        (
            "{ ready solve x in xs: x > limit }",
            "limit = 2\nxs = [7, 8]\nx = 0",
            json!(0),
            json!(7),
        ),
        (
            "if ready: solve x in Van.map(v -> v.size): x > limit",
            "limit = 4\nVan(size=9)",
            json!(3),
            json!(9),
        ),
        (
            "if ready: solve x in Van: x.size > limit\nx := x.size",
            "limit = 4\nVan(size=9)\nx := 0",
            json!(0),
            json!({"id": "obj:#", "size": 9}),
        ),
        (
            "total = limit * 2\nif ready: solve x in (why total |> nodes): (why x).length == 1 and x != \"limit\"",
            "x = 0\ntotal = 5",
            json!(0),
            json!("total"),
        ),
    ] {
        let mut runtime = Runtime::new();
        read(&mut runtime, &format!("{model}{statement}"));
        let holders: Vec<&NodeKey> = runtime
            .graph
            .nodes()
            .filter(|node| matches!(node.kind, NodeKind::If | NodeKind::Block))
            .map(|node| &node.key)
            .collect();
        let [holder] = holders.as_slice() else {
            panic!("{statement} files one standing statement");
        };
        assert_eq!(
            dependencies(&runtime, holder.as_str()),
            ["ready"],
            "{statement}"
        );
        assert_eq!(
            runtime.graph.shape_dependencies(holder).count(),
            0,
            "{statement}"
        );
        read(&mut runtime, changes);
        assert_eq!(read(&mut runtime, "x"), kept, "{statement}");
        read(&mut runtime, "ready = 5");
        assert_eq!(read(&mut runtime, "x"), solved_again, "{statement}");
    }
}

#[test]
fn a_standing_condition_solves_again_only_when_it_turns_true() {
    let mut runtime = Runtime::new();
    read(
        &mut runtime,
        "cost = 4\nprice = 7\nprofit = (price - cost) * (100 - price * 2)\nif profit < 700: solve price in [19, 22, 28]: profit >= 750",
    );
    for (change, expected) in [
        ("cost = 4", json!([19, 930])),
        ("cost = 6", json!([19, 806])),
        ("cost = 10", json!([28, 792])),
        ("cost = 12", json!([28, 704])),
        ("cost = 2", json!([28, 1144])),
        ("price = 7", json!([19, 1054])),
    ] {
        read(&mut runtime, change);
        assert_eq!(read(&mut runtime, "[price, profit]"), expected, "{change}");
    }
    let unchanged = model_of(&runtime);
    assert_eq!(
        outcome_in(&mut runtime, "cost = 40"),
        Err("TypeError: solve found no value for price (line 1, column 1)".to_string())
    );
    assert_eq!(model_of(&runtime), unchanged);
    assert_eq!(
        read(
            &mut runtime,
            "try: cost = 40 catch: pass\n[cost, price, profit]"
        ),
        json!([2, 19, 1054])
    );
}

#[test]
fn a_class_level_rule_solves_for_each_instance() {
    let vans = "class Van\nVan(size=2)\nVan(size=5)\nVan(size=9)\nclass Order\n";
    let mut runtime = Runtime::new();
    read(
        &mut runtime,
        &format!(
            "{vans}a = Order(need=1)\nb = Order(need=4)\n$Order.fits = $Order.van.size >= $Order.need\nif !$Order.fits: solve $Order.van in Van: $Order.van.size >= $Order.need"
        ),
    );
    let sizes = "[a.van.size, b.van.size]";
    assert_eq!(read(&mut runtime, sizes), json!([2, 5]));
    for (change, expected) in [
        ("a.need = 3", json!([5, 5])),
        ("b.need = 6", json!([5, 9])),
        ("b.need = 1", json!([5, 9])),
        ("c = Order(need=9)", json!([5, 9])),
    ] {
        read(&mut runtime, change);
        assert_eq!(read(&mut runtime, sizes), expected, "{change}");
    }
    assert_eq!(read(&mut runtime, "c.van.size"), json!(9));
    assert_eq!(
        outcome_in(&mut runtime, "a.need = 10"),
        Err("TypeError: solve found no value for $Order.van (line 1, column 1)".to_string())
    );
    assert_eq!(
        read(&mut runtime, "[a.need, a.van.size, c.van.size]"),
        json!([3, 5, 9])
    );
    for (rule, expected) in [
        (
            "if $Order.need > 0: solve $Order.van in Van: $Order.van.size > $Order.need",
            json!([2, 5]),
        ),
        (
            "{ solve $Order.van in Van: $Order.van.size > $Order.need }",
            json!([2, 5]),
        ),
        (
            "{ solve found in Van: found.size > $Order.need; $Order.van := found }",
            json!([2, 5]),
        ),
        (
            "try: { solve found in Van: found.size > $Order.need; $Order.van = found } catch: found = error",
            json!([null, null]),
        ),
    ] {
        let mut runtime = Runtime::new();
        read(
            &mut runtime,
            &format!("{vans}found = 0\na = Order(need=1)\nb = Order(need=4)\n{rule}"),
        );
        assert_eq!(read(&mut runtime, sizes), expected, "{rule}");
    }
}

#[test]
fn every_part_of_a_statement_counts_for_the_class_level_rule_that_holds_it() {
    let model = "class Van\nv = Van(size=2)\nw = Van(size=5)\nclass Order\na = Order(need=1)\nb = Order(need=4)\nfound = Van[0]\nbest = 0\n";
    let tail = "\n[a.van.size, b.van.size, a.size, b.size, best]";
    let refused =
        "SyntaxError: Cannot define class declaration in non-class block (line 9, column 1)";
    for (solving, assigning, expected) in [
        (
            "{ solve $Order.van in [v, w]: true }",
            "{ $Order.van := v }",
            Err(refused),
        ),
        (
            "{ solve $Order.size in [1]: v.size > 1 }",
            "{ $Order.size := v.size > 1 ? 1 : 0 }",
            Err(refused),
        ),
        (
            "{ solve $Order.size in [1], v.size in [3]: true }",
            "{ $Order.size := 1; v.size := 3 }",
            Err(refused),
        ),
        (
            "{ { solve $Order.van in [v, w]: true } }",
            "{ { $Order.van := v } }",
            Err(refused),
        ),
        (
            "{ solve found in Van: found.size > $Order.need; $Order.van := found }",
            "{ found := Van.find(x -> x.size > $Order.need); $Order.van := found }",
            Ok(json!([2, 5, null, null, 0])),
        ),
        (
            "{ solve best in [$Order.need]: true }",
            "{ best := $Order.need }",
            Ok(json!([null, null, null, null, 4])),
        ),
        (
            "{ solve best in [1, 5]: best > $Order.need }",
            "{ best := [1, 5].find(x -> x > $Order.need) }",
            Ok(json!([null, null, null, null, 5])),
        ),
        (
            "if true: solve $Order.size in [3]: true",
            "if true: $Order.size := 3",
            Ok(json!([null, null, 3, 3, 0])),
        ),
        (
            "if true: solve best in $Van: true",
            "if true: best := any x in $Van: true",
            Err("TypeError: Van is not a collection (line 9, column 1)"),
        ),
        (
            "if true: solve best in [9], best in [$Order.need]: true",
            "if true: { best := 9; best := $Order.need }",
            Ok(json!([null, null, null, null, 4])),
        ),
    ] {
        let expected = expected.map_err(ToString::to_string);
        for statement in [solving, assigning] {
            assert_eq!(
                outcome(&format!("{model}{statement}{tail}")),
                expected,
                "{statement}"
            );
        }
    }
}

#[test]
fn solve_and_suppose_nest_in_one_another() {
    for (source, expected) in [
        (
            "x = 0\ny = x * 2\nr = suppose: solve x in [1, 2, 3]: y > 3; [x, y]\n[r, x, y]",
            json!([[2, 4], 0, 0]),
        ),
        (
            "limit = 5\nx = 0\nr = suppose limit = 2: solve x in [1, 2, 3]: x > limit; x\n[r, x]",
            json!([3, 0]),
        ),
        (
            "a = 1\nb = a * 2\ndef double(v): suppose a = v: return b\nx = 0\nsolve x in [1, 2, 3]: double(x) > 5\n[x, a, b]",
            json!([3, 1, 2]),
        ),
        (
            "a = 0\nb = 0\ndef partner():\n    solve b in [1, 2, 3]: a + b == 5\n    return true\nsolve a in [2, 3]: partner()\n[a, b]",
            json!([2, 0]),
        ),
        (
            "a = 1\nb = 1\nif a > 1: solve b in [2, 4]: b > a\nsolve a in [3, 0]: b == 4\n[a, b]",
            json!([3, 4]),
        ),
        (
            "a = 1\nb = 1\nif a > 1: try: solve b in [2]: b > a catch: throw \"none\"\nsolve a in [3, 0]: a == 0\n[a, b]",
            json!([0, 1]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
    assert_eq!(
        failure("a = 1\nb = 1\nif a > 1: solve b in [2]: b > a\nsolve a in [3, 0]: a == 0"),
        (ErrorKind::Type, "solve found no value for b".to_string())
    );
    assert_eq!(
        evaluate(
            "a = 1\nb = a * 2\nsolve a in [1, 2, 3]: (model |> diff).length == 2 and b > 2\n[a, b]"
        ),
        json!([2, 4])
    );
}

#[test]
fn every_search_of_a_grid_equals_its_unrolled_trials() {
    struct Model {
        source: &'static str,
        targets: &'static [(&'static str, &'static [&'static [&'static str]])],
        goals: &'static [&'static str],
        after: &'static [&'static str],
    }
    const NUMBERS: &[&[&str]] = &[
        &["1", "2", "3"],
        &["4", "null", "2"],
        &["0", "\"3\"", "5"],
        &["2"],
        &[],
    ];
    const MODELS: [Model; 6] = [
        Model {
            source: "a = 1\nb = 2\nc = a + b\nd = c * a",
            targets: &[("a", NUMBERS), ("b", NUMBERS)],
            goals: &[
                "c > 3",
                "d == 6",
                "d % 2 == 0",
                "a > 9",
                "missing > 1",
                "a@previous == 1",
            ],
            after: &["a = 4", "[a, b, c, d]", "why c", "[a@previous, b@previous]"],
        },
        Model {
            source: "a = 1\nb = 2\nif a > 2: throw \"high\"\nif b == 3: throw \"odd\"\nc = a * 10 + b",
            targets: &[("a", NUMBERS), ("b", NUMBERS)],
            goals: &["c > 12", "c == 24", "b > 3 && a == 2"],
            after: &["a = 2", "[a, b, c]", "a = 5"],
        },
        Model {
            source: "a = 1\nb = a * 2\nd = 0\nc = b + 1\nif c > 4: d = c",
            targets: &[("a", NUMBERS), ("d", NUMBERS)],
            goals: &["c > 5", "d > 3", "d == c", "c == 3"],
            after: &["a = 3", "[a, b, c, d]", "a = 1", "[a, b, c, d]"],
        },
        Model {
            source: "class Item\nx = Item(size=1)\ny = Item(size=5)\n$Item.big = $Item.size > 3\nn = Item.filter(i -> i.big).length\no = {item: x}\ns = o.item.size",
            targets: &[
                ("x.size", NUMBERS),
                ("y.size", NUMBERS),
                ("o.item", &[&["x", "y"], &["y", "x", "y"]]),
            ],
            goals: &["n == 2", "n == 0", "x.big", "s > 4", "s == 2 && n == 1"],
            after: &["x.size = 9", "[x.big, y.big, n, s]", "why n"],
        },
        Model {
            source: "log = []\na = 1\nb = 1\nif a > 1: log.push(a)\nc = log.length",
            targets: &[("a", NUMBERS), ("b", NUMBERS)],
            goals: &["c > 0", "b == 2 && c == 1", "log.length == 0"],
            after: &["a = 5", "[a, b, c, log]"],
        },
        Model {
            source: "a = 1\nb = a.value + 1\nc = b\nif c == 4: b = 0",
            targets: &[("a", NUMBERS), ("b", NUMBERS), ("c", NUMBERS)],
            goals: &["c == 5", "b > 3", "a == 2", "c == b"],
            after: &["a = 7", "[a, b, c]", "b = 3", "[a, b, c]"],
        },
    ];
    let mut searched = 0;
    let mut answered = 0;
    let mut check = |model: &Model, targets: &[&str], domains: &[&[&str]], goal: &str| {
        let found = assert_unrolled(model.source, targets, domains, goal, model.after);
        searched += 1;
        answered += usize::from(found.is_ok());
    };
    for model in &MODELS {
        for goal in model.goals {
            for (target, domains) in model.targets {
                for domain in *domains {
                    check(model, &[target], &[domain], goal);
                }
            }
            for (first, firsts) in model.targets {
                for (second, seconds) in model.targets {
                    for (left, right) in firsts.iter().zip(seconds.iter().rev()) {
                        check(model, &[first, second], &[left, right], goal);
                    }
                }
            }
        }
    }
    assert_eq!((searched, answered), (930, 264));
}

#[test]
fn a_search_gives_what_find_with_suppose_gives() {
    let model = "cost = 4\nprice = 7\nprofit = (price - cost) * (100 - price * 2)\nif price == 12: throw \"unlucky\"\n";
    for (candidates, goal) in [
        ("[9, 12, 28, 35]", "profit >= 900"),
        ("[9, 12, 28, 35]", "profit >= 600"),
        ("[9, 12, 28, 35]", "profit < 0 or price == 35"),
        ("8..=40", "profit > 1000"),
        ("8..=40", "profit % 50 == 0"),
        ("[12, 9]", "true"),
    ] {
        let written = format!("{model}solve price in {candidates}: {goal}\n");
        let spelled = format!(
            "{model}def fits(p): try: suppose price = p: return {goal} catch: p\nprice := first p in {candidates}: fits(p)\n"
        );
        for after in [
            "[price, profit]",
            "cost = 10\n[price, profit, price@previous]",
        ] {
            assert_eq!(
                evaluate(&format!("{written}{after}")),
                evaluate(&format!("{spelled}{after}")),
                "{candidates} {goal}"
            );
        }
    }
}

#[test]
fn each_trial_spends_one_step_beside_its_assignments() {
    for (targets, spent) in [("x in [1, 2, 3, 4]", 2), ("x in [1, 2, 3, 4], y in [1]", 3)] {
        let trials =
            |answer: usize| steps(&format!("x = 0\ny = 0\nsolve {targets}: x == {answer}"));
        for answer in 1..4 {
            assert_eq!(trials(answer + 1) - trials(answer), spent, "{targets}");
        }
    }
}

#[test]
fn a_run_tries_at_most_100000_combinations() {
    for (unknowns, goal, expected) in [
        (
            "x in 1..=100000",
            "x < 0",
            Err("solve found no value for x"),
        ),
        (
            "x in (1..=100000).concat([0])",
            "x < 0",
            Err("solve found no value for x in 100000 trials"),
        ),
        (
            "x in 1..=1000, y in 1..=101",
            "x == 991 and y == 10",
            Ok(json!([991, 10])),
        ),
        (
            "x in 1..=1000, y in 1..=101",
            "x == 991 and y == 11",
            Err("solve found no values for x, y in 100000 trials"),
        ),
    ] {
        let source =
            format!("def f(x, y):\n    solve {unknowns}: {goal}\n    return [x, y]\nf(0, 0)");
        assert_eq!(
            solved(&mut Runtime::new(), &source),
            expected.map_err(|message| (ErrorKind::Type, message.to_string())),
            "{unknowns}: {goal}"
        );
    }
}

#[test]
fn failed_headers_are_remembered_so_nested_ones_parse_quickly() {
    on_a_large_stack(|| {
        let mut domain = "[1]".to_string();
        for _ in 0..20 {
            domain = format!("(v => {{ solve x in {domain}; return [1] }})(0)");
        }
        let started = Instant::now();
        assert_eq!(
            solve_nodes(&format!("solve x in {domain}\nsolve y in [1]: y")),
            1
        );
        assert_eq!(
            syntax_error(&format!("solve x in {domain}\nsolve y in [1]: y\nz = )")),
            ("Unexpected ')'".to_string(), 3, 6)
        );
        assert!(started.elapsed() < Duration::from_secs(20));
    });
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-solve-statements-{label}-{}.nuc",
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

#[test]
fn files_graphs_and_repl_sessions_solve() {
    let file = SourceFile::new("file");
    let model = "cost = 4\nprice = 7\nprofit = price - cost\n";
    for (solving, assigning) in [
        ("solve price in [5, 9, 12]: profit > 4", "price := 9"),
        (
            "solve price in [5, 9], cost in [1, 2]: profit == 7",
            "price := 9\ncost := 2",
        ),
    ] {
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--dot"][..],
            &["--state"][..],
            &["--json", "--state"][..],
            &["--check"][..],
        ] {
            let solved = file.run(&format!("{model}{solving}\nprofit"), options);
            let assigned = file.run(&format!("{model}{assigning}\nprofit"), options);
            assert!(solved.status.success(), "{options:?} {solved:?}");
            assert_eq!(solved, assigned, "{options:?}");
        }
    }
    let unsolved = file.run(
        &format!("{model}solve price in [5]: profit > 4"),
        &["--error-format", "json"],
    );
    assert_eq!(unsolved.status.code(), Some(1));
    let stderr = String::from_utf8(unsolved.stderr).unwrap();
    assert!(
        stderr.contains("solve found no value for price"),
        "{stderr}"
    );
    let session = "x = 0\ny = x * 2\nsolve x in [1, 2, 3]: y > 3\ny\nif y > 9:\n    solve x in [1, 2]: y < 5\n\nx = 5\nx\nsolve x in [8, 9]: y < 0\nx\nsolve x in [1, 2]:\n    x > 1\n\nx\nsolve = 7\nsolve\n.undo\n.undo\nsolve x in [3]: true\n.undo\nx\n.exit\n";
    for (options, expected) in [
        (
            &["--plain"][..],
            "0\n0\n2\n4\nnull\n5\n1\n1\n1\n7\n7\nUndid 'solve = 7'.\nUndid 'x = 5'.\n3\nUndid 'solve x in [3]: true'.\n2\n",
        ),
        (
            &["--plain", "--json"][..],
            "0.0\n0.0\n2.0\n4.0\nnull\n5.0\n1.0\n1.0\n1.0\n7.0\n7.0\nUndid 'solve = 7'.\nUndid 'x = 5'.\n3.0\nUndid 'solve x in [3]: true'.\n2.0\n",
        ),
    ] {
        for newline in ["\n", "\r\n"] {
            let output = piped(&session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert_eq!(
                stderr.lines().collect::<Vec<_>>(),
                [
                    "TypeError: solve found no value for x (line 1, column 1)",
                    "SyntaxError: Unexpected end of line (line 2, column 5)",
                ],
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_solve_and_return() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.249.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.into_iter().enumerate() {
        assert_eq!(record.id, format!("synth-249-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(solve_nodes(&record.code) > 0, "{}", record.id);
        assert!(
            parse(&record.code.replace("solve ", "sulve ")).is_err(),
            "{} needs the statement",
            record.id
        );
        run_checked(&common::Case {
            title: record.id,
            source: record.code,
            expected: record.returns,
        });
    }
}

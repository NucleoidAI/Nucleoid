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
use nucleoid::lang::ast::{Direction, Expr, Stmt, parse, parse_expression, parse_program};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid maximizes and minimizes a value and keeps the first of equal candidates",
    "Nucleoid minimizes over two unknowns together with the first varying slowest",
    "Nucleoid refuses to compare an unknown value and leaves the model as it was",
];
const REFERENCE_TITLE: &str = "Nucleoid minimizes again whenever a standing condition turns true";
const FEATURES_TITLE: &str = "Maximize and minimize statements set the price that earns the most";
const EXAMPLES_TITLE: &str = "Maximize and minimize statements place a beach stand against a rival";

const WORDS: [&str; 2] = ["maximize", "minimize"];
const CONTROLS: [&str; 2] = ["maxumize", "minumize"];
const ITEM_QUERIES: [&str; 2] = ["maxBy", "minBy"];

struct Counterpart {
    title: &'static str,
    source: &'static str,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        source: "width = 12 area = width * (42 - width) if width % 3: throw \"panels are 3 wide\" r = 0..<999 solve k in r, width in [28\n 6\n 9\n 33]: area > 998 - k assert: width, 9 solve m in r, width in [24\n 27\n 28\n 15]: area < m\n[area@0\n width\n area]",
        before: 75,
        after: 67,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        source: "rooms = [10\n 12\n 9\n 8] left = 7 right = 1 thief = 7 distance = [left\n right].min(guard -> Math.abs(thief - guard)) r = 0..<99 if !distance: solve k in r, thief in rooms: distance > 98 - k solve m in r, left in rooms, right in rooms: distance < m\n[left\n right\n thief]",
        before: 84,
        after: 75,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        source: "class Stop\nstop = Stop(km=90) plan = Stop() gap = Math.abs(stop.km - 200) d = [null] repeat 2: try: solve m in 0..<999, stop in Stop, plan.km in d: gap <= m; gap ?? throw \"TypeError: gap is not comparable\" catch: assert: error, \"TypeError: gap is not comparable\"; d = [150\n 170\n 260]\n[stop@previous.km\n gap]",
        before: 89,
        after: 76,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        source: "shot = 9 keeper = 5 gap = Math.abs(shot - keeper) r = 0..<99 if gap > 1: solve m in r, keeper in [4.5\n 4.75\n 9.5]: gap * 4 <= m solve k in r, shot in [8\n 5\n 7\n 6]: gap > 98 - k assert: shot@1, 7 shot = 4\n[shot\n keeper\n gap]",
        before: 81,
        after: 71,
    },
    Counterpart {
        title: FEATURES_TITLE,
        source: "price = 9 income = price * (60 - price) price := [20\n 35\n 28\n 15].maxBy(t -> { suppose price = t: return income }) assert: income@previous, 459\n[price\n income]",
        before: 47,
        after: 42,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        source: "ours = 1 theirs = 40 share = ours < theirs ? ours + theirs : 100 - ours - theirs theirs = ours && [12.5\n 20.25\n 31.5].minBy(t -> { suppose theirs = t: return share }) ours := [27\n 10\n 24\n 14].maxBy(t -> { suppose ours = t: return share }) assert: ours@previous, 1\n[ours\n theirs\n share]",
        before: 81,
        after: 70,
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

fn optimize_nodes(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("Optimize { direction: ")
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

fn run_in(runtime: &mut Runtime, source: &str) -> nucleoid::Result<serde_json::Value> {
    let value = runtime.run(source)?;
    Ok(json_of(runtime, &value))
}

fn read(runtime: &mut Runtime, source: &str) -> serde_json::Value {
    run_in(runtime, source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn runtime_with(model: &str) -> Runtime {
    let mut runtime = Runtime::new();
    read(&mut runtime, model);
    runtime
}

fn evaluate(source: &str) -> serde_json::Value {
    read(&mut Runtime::new(), source)
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    run_in(runtime, source).map_err(|error| error.to_string())
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

type Searched = Result<serde_json::Value, (ErrorKind, String)>;

fn chosen(runtime: &mut Runtime, source: &str) -> Searched {
    run_in(runtime, source).map_err(|error| (error.kind(), error.message()))
}

fn failure(source: &str) -> (ErrorKind, String) {
    chosen(&mut Runtime::new(), source).expect_err("the program raises an error")
}

fn failed_values(runtime: &mut Runtime) -> Vec<Value> {
    runtime
        .take_assertions()
        .into_iter()
        .map(|failure| failure.actual)
        .collect()
}

#[track_caller]
fn assert_same_steps(left: &mut Runtime, right: &mut Runtime, steps: &[&str], label: &str) {
    for step in steps {
        assert_eq!(
            outcome_in(left, step),
            outcome_in(right, step),
            "{label}: {step}"
        );
    }
}

fn syntax_error(source: &str) -> (String, usize, usize) {
    let error = parse(source).expect_err("the program does not parse");
    let position = error.position().expect("a syntax error has a position");
    (error.message(), position.line, position.column)
}

fn respelled(text: &str, from: [&str; 2], to: [&str; 2]) -> String {
    from.into_iter()
        .zip(to)
        .fold(text.to_string(), |text, (from, to)| {
            let capital = |word: &str| format!("M{}", &word[1..]);
            text.replace(from, to).replace(&capital(from), &capital(to))
        })
}

fn control(source: &str) -> String {
    respelled(source, WORDS, CONTROLS)
}

fn renamed(text: &str) -> String {
    respelled(text, CONTROLS, WORDS)
}

fn accepted_error(source: &str) -> (String, usize, usize) {
    let (message, line, column) = syntax_error(&control(source));
    (renamed(&message), line, column)
}

fn turned(source: &str) -> String {
    renamed(&respelled(source, WORDS, [CONTROLS[1], CONTROLS[0]]))
}

fn in_both_words(source: &str) -> [String; 2] {
    [source.to_string(), turned(source)]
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

fn choice_source(word: &str, targets: &[&str], domains: &[&[&str]], value: &str) -> String {
    let unknowns: Vec<String> = targets
        .iter()
        .zip(domains)
        .map(|(target, domain)| format!("{target} in [{}]", domain.join(", ")))
        .collect();
    format!("{word} {}: {value}", unknowns.join(", "))
}

fn assignments(targets: &[&str], combination: &[String]) -> Vec<String> {
    targets
        .iter()
        .zip(combination)
        .map(|(target, candidate)| format!("{target} := {candidate}"))
        .collect()
}

fn best_of(word: &str, values: &[serde_json::Value]) -> usize {
    let query = respelled(word, WORDS, ITEM_QUERIES);
    let numbers: Vec<usize> = (0..values.len()).collect();
    let source = format!(
        "values = {}\n{numbers:?}.{query}(i -> values[i])",
        json!(values)
    );
    match Runtime::new().run(&source) {
        Ok(Value::Number(best)) => best as usize,
        other => panic!("{source}: {other:?}"),
    }
}

fn unrolled(
    runtime: &mut Runtime,
    oracle: &mut Runtime,
    word: &str,
    targets: &[&str],
    domains: &[&[&str]],
    value: &str,
) -> Searched {
    let mut tried = Vec::new();
    let mut values = Vec::new();
    for combination in combinations(domains) {
        let assigned = assignments(targets, &combination).join("; ");
        let tried_too = runtime.run(&format!("suppose: {assigned}; ({value}) ? 1 : 0"));
        let trial = format!(
            "suppose: {assigned}; settled = {value}; [settled, settled != null && [[settled]].maxBy(key -> key[0]) != null]"
        );
        let judged = oracle.run(&trial);
        assert_eq!(judged.is_ok(), tried_too.is_ok(), "{trial}");
        match judged {
            Ok(outcome) => {
                let read = json_of(oracle, &outcome);
                if read[1] != json!(true) {
                    let shown = expression(value).to_string();
                    return Err((ErrorKind::Type, format!("{shown} is not comparable")));
                }
                values.push(read[0].clone());
                tried.push(combination);
            }
            Err(error) if error.thrown_value().is_some() => {}
            Err(error) => return Err((error.kind(), error.message())),
        }
    }
    if tried.is_empty() {
        let plural = if targets.len() > 1 { "s" } else { "" };
        return Err((
            ErrorKind::Type,
            format!("{word} found no value{plural} for {}", targets.join(", ")),
        ));
    }
    let best = &tried[best_of(word, &values)];
    let assigned: Vec<Value> = assignments(targets, best)
        .iter()
        .map(|assignment| runtime.run(assignment).unwrap())
        .collect();
    let assigned: Vec<serde_json::Value> = assigned
        .iter()
        .map(|value| json_of(runtime, value))
        .collect();
    Ok(match assigned.as_slice() {
        [value] => value.clone(),
        values => json!(values),
    })
}

fn assert_unrolled(
    model: &str,
    word: &str,
    targets: &[&str],
    domains: &[&[&str]],
    value: &str,
    after: &[&str],
) -> Searched {
    let source = choice_source(word, targets, domains, value);
    let label = format!("{model}\n{source}");
    let [mut choosing, mut twin, mut oracle] = std::array::from_fn(|_| runtime_with(model));
    let searched = chosen(&mut choosing, &source);
    assert_eq!(
        searched,
        unrolled(&mut twin, &mut oracle, word, targets, domains, value),
        "{label}"
    );
    runtime_equivalence::assert_equivalent(&choosing, None, &twin, None);
    assert_same_steps(&mut choosing, &mut twin, after, &label);
    searched
}

fn parts(source: &str) -> (Direction, Vec<(Expr, Expr)>, Expr) {
    let statements = tree(source);
    let [
        Stmt::Optimize {
            direction,
            unknowns,
            value,
        },
    ] = statements.as_slice()
    else {
        panic!("{source} is one maximize or minimize statement");
    };
    let unknowns = unknowns
        .iter()
        .map(|unknown| (unknown.target.clone(), unknown.domain.clone()))
        .collect();
    (*direction, unknowns, value.clone())
}

fn expression(source: &str) -> Expr {
    parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

#[test]
fn only_the_new_cases_choose_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    for case in documents.iter().flatten() {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(optimize_nodes(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        run_checked(case);
        assertions += protected(&case.source).len();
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
    assert_eq!(assertions, 5);
    assert_eq!(cases, 1799);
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
        assert_eq!(optimize_nodes(source), 0, "{title} is accepted syntax");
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
fn the_new_cases_stand_in_order_between_the_solve_cases_and_the_sums() {
    let [spec, reference, _, features, examples] = documents();
    for (cases, own, earlier, later) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid solves for two unknowns together with the first varying slowest",
            "Nucleoid keeps base ten exponentiation reactive",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid solves again whenever a standing condition turns true",
            "Nucleoid totals lists and populations with sum",
        ),
        (
            &features,
            &[FEATURES_TITLE][..],
            "Solve statements find the price that reaches a profit",
            "Sums keep totals live as instances change",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Solve statements rebook a hall and a fee when demand grows",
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
fn the_documents_state_maximize_and_minimize_statements() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (before, section) = reference
        .split_once("\n### Maximize and minimize statements\n")
        .expect("the language reference documents the statements");
    assert!(reference.find("\n### Solve statements\n").unwrap() < before.len());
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
        "[NUC 252](nuc-0252.md)",
        "[maximize and minimize statements](../nucleoid.spec.md#maximize-and-minimize-statements)",
    ] {
        assert!(section.replace("\n  ", " ").contains(line), "{line}");
    }
    for line in [
        "\nmaximize name in domain: value         the candidate with the largest value, assigned once (NUC 252)\n",
        "\nminimize a in xs, b in ys: value       the combination with the smallest value, the first of equal ones (NUC 252)\n",
        "`<value> is not comparable`",
        "`maximize found no value for <target>`",
        "`maximize found no values for <target>, <target>`",
        "`maximize tries at most 100000 combinations`",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (before, contract) = specification
        .split_once("\n## Maximize and minimize statements\n")
        .expect("the specification states the statements");
    assert!(specification.find("\n## Solve statements\n").unwrap() < before.len());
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
        &format!("`{REFERENCE_TITLE}`"),
        "[NUC 252](docs/nuc-0252.md)",
        "`tests/maximize_statements.rs`",
    ] {
        assert!(contract.contains(line), "{line}");
    }
    assert!(!contract.contains("```"));
    assert!(include_str!("../FEATURES.md").contains("[NUC 252](docs/nuc-0252.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 252](nuc-0252.md)"));
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    for line in [
        "      | solveStmt                         /* in the solve runs (NUC 249) */\n      | optimizeStmt ",
        "optimizeStmt\n    ::= ('maximize' | 'minimize') solveUnknown (COMMA solveUnknown)* COLON expression ",
        "'{{(() -> { maximize x in xs: x; return x })()}}' (NUC 252)",
    ] {
        assert!(grammar.contains(line), "{line}");
    }
}

#[test]
fn a_statement_builds_one_node_that_renders_and_reads_back() {
    assert_eq!(
        parts("maximize x in xs: x * 2"),
        (
            Direction::Maximize,
            vec![(expression("x"), expression("xs"))],
            expression("x * 2")
        )
    );
    assert_eq!(
        parts("minimize o.x in 1..=3, this.y in [1, 2], $C.z in C: o.x + this.y"),
        (
            Direction::Minimize,
            vec![
                (
                    expression("o.x"),
                    parts("maximize q in 1..=3: q").1[0].1.clone()
                ),
                (expression("this.y"), expression("[1, 2]")),
                (expression("$C.z"), expression("C")),
            ],
            expression("o.x + this.y")
        )
    );
    for (word, direction) in WORDS
        .into_iter()
        .zip([Direction::Maximize, Direction::Minimize])
    {
        assert_eq!(direction.as_str(), word);
    }
    for (source, canonical) in [
        ("maximize x in xs: x + 1", "maximize x in xs:x+1"),
        (
            "maximize x in xs, y in ys: x * y",
            "maximize x in xs,y in ys:x*y",
        ),
        ("maximize o.p.q in xs: o.p.q", "maximize o.p.q in xs:o.p.q"),
        (
            "maximize self.x in xs: self.x",
            "maximize this.x in xs:this.x",
        ),
        (
            "maximize $Order.van in Van: $Order.fits",
            "maximize $Order.van in Van:$Order.fits",
        ),
        (
            "maximize every Order.van in $Van: $Order.fits",
            "maximize $Order.van in $Van:$Order.fits",
        ),
        ("maximize x@first in xs: x", "maximize x@first in xs:x"),
        ("maximize x in (every Van): x", "maximize x in $Van:x"),
        ("maximize x in 1..<n: x", "maximize x in 1..<n:x"),
        ("maximize x in a ? xs : ys: x", "maximize x in (a?xs:ys):x"),
        ("maximize x in xs ?? ys: x", "maximize x in (xs??ys):x"),
        (
            "maximize x in model |> nodes: x",
            "maximize x in model|>nodes:x",
        ),
        ("maximize x in xs[1:]: x", "maximize x in xs[1:]:x"),
        ("maximize x in (lambda): x", "maximize x in (lambda):x"),
        ("maximize x in lambdas: x", "maximize x in lambdas:x"),
        ("maximize x in xs: (x is 3)", "maximize x in xs:x==3"),
        (
            "maximize x in xs: count v in vs: v > x",
            "maximize x in xs:(count v in vs:v>x)",
        ),
        (
            "maximize x in xs: x > 1 ? a : b",
            "maximize x in xs:(x>1?a:b)",
        ),
        ("maximize x in xs: x ?? 0", "maximize x in xs:(x??0)"),
        ("maximize x in xs: x = 3", "maximize x in xs:x=3"),
        ("maximize x in xs: -x", "maximize x in xs:-x"),
        ("{ maximize x in xs: x; y = 2 }", "{maximize x in xs:x;y=2}"),
        (
            "maximize x in xs: x\nminimize y in ys: y\nsolve z in zs: z",
            "maximize x in xs:x;minimize y in ys:y;solve z in zs:z",
        ),
    ] {
        for (source, canonical) in in_both_words(source)
            .into_iter()
            .zip(in_both_words(canonical))
        {
            let statements = tree(&source);
            assert!(optimize_nodes(&source) > 0, "{source}");
            assert_eq!(generate_all(&statements), canonical, "{source}");
            assert_eq!(tree(&canonical), statements, "{source} reads back");
        }
    }
    let declaration = "def f(a, b=1):\n    maximize a in xs, c in [b]: a - c\n    return a";
    let [function] = tree(declaration).try_into().unwrap();
    assert_eq!(
        generate(&function),
        "def f(a,b=1):\n    maximize a in xs,c in [b]:a-c\n    return a"
    );
    assert_eq!(tree(&generate(&function)), [function]);
}

#[test]
fn a_value_ends_where_an_expression_statement_would() {
    for (source, count) in [
        ("maximize x in xs: x + 1; y = 2", 2),
        ("maximize x in xs: x + 1 y = 2", 2),
        ("maximize x in xs: x y", 2),
        ("maximize x in xs: x is 3", 3),
        ("maximize x in xs: (\n    x\n    + 1\n)", 1),
        ("maximize x in [\n    1,\n    2\n]: x", 1),
        ("maximize x in xs: x\n\n\ny", 2),
        ("maximize x in xs: x minimize y in ys: y", 2),
    ] {
        for source in in_both_words(source) {
            let statements = tree(&source);
            assert_eq!(statements.len(), count, "{source}");
            assert!(matches!(statements[0], Stmt::Optimize { .. }), "{source}");
        }
    }
    let program = parse_program("x = 0\nmaximize x in [1]: x\nx").unwrap();
    assert_eq!(
        program.positions,
        [
            Position::new(1, 1),
            Position::new(2, 1),
            Position::new(3, 1)
        ]
    );
    assert_eq!(expression("maximize x in xs: x"), expression("maximize"));
    assert!(
        format!("{:?}", expression("(v) => { maximize x in xs: x }"))
            .contains("Optimize { direction: Maximize")
    );
}

#[test]
fn the_accepted_readings_of_both_words_stay() {
    for source in [
        "maximize = 1\nx = 3\nxs = [3]\nmaximize x in xs",
        "maximize = 1\nx = 3\nxs = [3]\ny = 0\nmaximize x in xs if x > 2: y = 7\ny",
        "maximize = 1\nn = 0\nmaximize for c in \"ab\": n = n + 1\nn",
        "maximize = 1\nx = 3\nmaximize x in lambda: x\n1",
        "maximize = 1\nx = true\nvs = [1, 2]\nmaximize x in all v in vs: v > 1",
        "maximize = 1\nx = true\nvs = [1, 2]\nmaximize x in all equal v in vs: v",
        "maximize = 1\nx = true\nvs = [1, 2]\nmaximize x in all consecutive a, b in vs: b > a",
        "maximize = 1\nx = 3\nclass Item\nevery = 2\nmaximize x in every Item: free",
        "maximize = 1\nx = 3\nxs = [3]\nis = 4\nys = 5\nmaximize x in xs is ys: free",
        "maximize: int",
        "maximize = 1\nmaximize x: int",
        "maximize = 3\nmaximize + 1",
        "def maximize(v) => v * 2\nmaximize(4)",
        "maximize = v => v + 1\nx = 2\nmaximize(x)",
        "o = {maximize: 5}\no.maximize",
        "maximize = {x: 4}\nmaximize.x",
        "xs = [1, 2]\nall maximize in xs: maximize > 0",
        "xs = [1, 2]\nr = xs.map(maximize -> maximize + 1)\nr",
        "n = 0\nfor maximize in \"ab\": n = n + 1\nn",
        "maximize = \"S\"\nx = 1\nxs = [1]\n`${maximize x in xs: y}`",
        "maximize = \"S\"\nx = 1\nxs = [1]\n\"${maximize}\"",
        "x = 1\nxs = [1]\n\"{{maximize x in xs: y}}\"",
        "\"maximize x in xs: y\"",
        "class C(maximize): this.maximize = maximize\nc = C(4)\nc.maximize",
        "enum E: maximize, other\nE.maximize",
        "x = 0\nsolve x in [1, 2]: x > 1\nmaximize = x\nmaximize",
        "maximize",
        "maximize x in [1]",
        "maximize x in [1], y: x",
        "maximize (x) in [1]: x",
        "maximize xs[0] in [1]: x",
        "maximize f() in [1]: x",
        "maximize this in [1]: x",
        "maximize $C in [1]: x",
        "maximize .x in [1]: x",
        "maximize \"x\" in [1]: x",
        "maximize 5 in [1]: x",
        "maximize x, y in [1]: x",
        "maximize x in: x",
        "maximize x in [1",
        "Maximize x in [1]: x",
        "remaximize x in [1]: x",
        "maximizes x in [1]: x",
        "y = maximize x in [1]: x",
        "(maximize x in [1]: x)",
        "f(maximize x in [1]: x)",
        "[maximize x in [1]: x]",
        "f = a => maximize x in [1]: x",
        "def f(): return maximize x in [1]: x",
        "if maximize x in [1]: x",
        "throw maximize x in [1]: x",
        "assert: maximize x in [1]: x, 1",
        "best x in [1]: x",
        "maximize x in [1] of y: x",
        "maximize y over x in [1]",
    ] {
        for source in in_both_words(source) {
            let control = control(&source);
            assert_eq!(
                format!("{:?}", parse(&source)),
                renamed(&format!("{:?}", parse(&control))),
                "{source}"
            );
            assert_eq!(
                format!("{:?}", outcome(&source)),
                renamed(&format!("{:?}", outcome(&control))),
                "{source}"
            );
            assert_eq!(
                format!("{:?}", parse_expression(&source)),
                renamed(&format!("{:?}", parse_expression(&control))),
                "{source}"
            );
        }
    }
}

#[test]
fn a_line_keeps_the_reading_of_the_run_that_parses_its_program() {
    let line = "maximize x in every Item: free";
    assert_eq!(optimize_nodes(line), 0);
    assert_eq!(
        optimize_nodes(&format!("{line}\nsolve y in [1]: y")),
        0,
        "a solve run reads the program"
    );
    assert_eq!(optimize_nodes(&format!("{line}\nminimize y in [1]: y")), 2);
    for class in ["Item", "$Item", "(every Item)"] {
        assert_eq!(optimize_nodes(&format!("maximize x in {class}: free")), 1);
    }
    let forms = [
        "g = (+)",
        "ok = one v in xs: v",
        "same = all equal v in xs: v",
        "solve y in [1]: y",
        "up = all consecutive a, b in xs: b > a",
        "maximize y in [1]: y",
    ];
    for (own, opener) in [(1, "one"), (2, "all equal"), (3, "solve"), (5, "maximize")] {
        for (read_by, form) in forms.into_iter().enumerate() {
            let nodes = tree(&format!("{opener} x in every Item: free\n{form}"));
            assert_eq!(
                nodes
                    .iter()
                    .any(|node| matches!(node, Stmt::Declaration { .. })),
                read_by < own,
                "{opener} beside {form}"
            );
        }
    }
}

#[test]
fn a_later_error_is_reported_only_after_a_complete_header() {
    for (source, message, line, column) in [
        ("maximize x in xs:", "Unexpected end of input", 1, 18),
        ("maximize x in xs:\n", "Unexpected end of line", 2, 1),
        ("maximize x in xs:\n    x", "Unexpected end of line", 2, 5),
        ("maximize x in xs: )", "Unexpected ')'", 1, 20),
        ("minimize x in xs: x +", "Unexpected end of input", 1, 22),
        (
            "maximize x in xs: (x + 1",
            "Expected ')' but found end of input",
            1,
            25,
        ),
        (
            "maximize x in xs: if x: y",
            "Unexpected keyword 'if'",
            1,
            22,
        ),
        (
            "maximize x in xs: throw x",
            "Unexpected keyword 'throw'",
            1,
            25,
        ),
        (
            "maximize x in xs, y in ys:",
            "Unexpected end of input",
            1,
            27,
        ),
        ("f = a => { maximize x in xs: }", "Unexpected '}'", 1, 31),
        ("maximize x in xs: x, 3", "Unexpected ','", 1, 22),
        (
            "maximize x in xs: x else: y",
            "Unexpected keyword 'else'",
            1,
            25,
        ),
        ("maximize x in xs: x\ny = )", "Unexpected ')'", 2, 6),
        ("maximize x in xs: x\ny = 1, = 2", "Unexpected '='", 2, 10),
        (
            "maximize x in xs: x\nminimize y, z in xs: y",
            "Unexpected ','",
            2,
            13,
        ),
        (
            "maximize x in xs: x\nsolve y, z in xs: y",
            "Unexpected ','",
            2,
            10,
        ),
        (
            "def f():\n    minimize x in xs: x\n    return )",
            "Unexpected ')'",
            3,
            13,
        ),
        (
            "f(1; 2)\nmaximize x in xs: x\ny = )",
            "Unexpected ')'",
            3,
            6,
        ),
        (
            "maximize x in xs: x\nf(1; 2)\ny = )",
            "Unexpected ')'",
            3,
            6,
        ),
        (
            "zs = 1, 2\nmaximize x in xs: x\ny = )",
            "Unexpected ')'",
            3,
            6,
        ),
        (
            "maximize x in xs: x\nt = `${x}`\ny = )",
            "Unexpected ')'",
            3,
            6,
        ),
        (
            "maximize x in xs: x\nb = a > 0 and < 9\ny = )",
            "Unexpected ')'",
            3,
            6,
        ),
        (
            "maximize x in xs: x\nzs = those v in vs: v\nf(1; 2)",
            "Expected ')' but found ';'",
            3,
            4,
        ),
        (
            "t = `${(v => { maximize x in xs: return x })(0)}`",
            "Unexpected keyword 'return'",
            1,
            41,
        ),
        (
            "solve x in xs: x > 1\nmaximize y in ys:",
            "Unexpected end of input",
            2,
            18,
        ),
        (
            "solve x in xs: x > 1\nmaximize y in ys: y\nz = )",
            "Unexpected ')'",
            3,
            6,
        ),
        (
            "maximize y in ys: y\nsolve x in xs:",
            "Unexpected end of input",
            2,
            15,
        ),
        (
            "maximize x in xs: all consecutive a, b in ys: b > )",
            "Unexpected ')'",
            1,
            52,
        ),
    ] {
        let accepted = accepted_error(source);
        assert!((accepted.1, accepted.2) < (line, column), "{source}");
        for source in in_both_words(source) {
            assert_eq!(
                syntax_error(&source),
                (message.to_string(), line, column),
                "{source}"
            );
        }
    }
    for source in [
        "y = )\nmaximize x in xs: x",
        "y = )\nmaximize x in xs:",
        "maximize x, y in xs: x\ny = )",
        "maximize x in xs\ny = )",
        "maximize (x) in xs: x\ny = )",
        "zs = those v in vs: v\nf(1; 2)\nmaximize x in xs: x",
        "maximize x in xs\nb = a > 0 and < 9\ny = )",
        "b = a > 0 and < 9\nmaximize x, y in xs: x\ny = )",
        "t = \"{{(v => { maximize x in xs: x return x })(0)}}\"\ny = )",
        "t = `${maximize x in xs: }`\ny = )",
        "maximize = )",
        "solve x in xs: x > 1\nmaximize y, z in xs: y",
        "solve x in xs:\nmaximize y, z in xs: y",
        "solve x in xs: x\ny = )\nmaximize z in xs: z",
        "solve x in xs: all consecutive a, b in ys: b > )\nmaximize z",
        "solve x in xs: all consecutive a, b in ys: b > )\nmaximize z in xs: z",
    ] {
        for source in in_both_words(source) {
            let kept = parse(&source).expect_err("the program does not parse");
            let accepted = parse(&control(&source)).expect_err("the control neither");
            assert_eq!(kept.to_string(), renamed(&accepted.to_string()), "{source}");
        }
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
        let (message, position) = rejected(&control(source));
        (renamed(&message), position)
    };
    for source in [
        "maximize x in xs: (model |> nothing).length",
        "maximize x in xs: x\nm = model |> nothing",
        "maximize x in xs: x\nf(1; 2)\nm = model |> nothing",
        "maximize x in xs: x\nm = model |> nothing\nf(1; 2)",
        "t = `${(v => { maximize x in xs: x return x })(0)}`\nm = model |> nothing",
    ] {
        assert_ne!(accepted(source), unknown, "{source}");
        for source in in_both_words(source) {
            assert_eq!(rejected(&source), unknown, "{source}");
        }
    }
    for source in [
        "m = model |> nothing\nmaximize x in xs: x",
        "m = model |> nothing\nmaximize x in xs: x\ny = )",
        "maximize x in (model |> nothing): x",
        "maximize = model |> nothing",
        "maximize x in xs\nm = model |> nothing",
        "solve x in xs: x\nm = model |> nothing\nmaximize y in xs: y",
    ] {
        assert_eq!(accepted(source), unknown, "{source}");
        assert_eq!(rejected(source), unknown, "{source}");
    }
    for source in [
        "y = )\nm = model |> nothing\nmaximize x in xs: x",
        "maximize x in xs\nb = a > 0 and < 9\nm = model |> nothing",
        "maximize x, y in xs: x\nm = model |> nothing",
    ] {
        assert_ne!(accepted(source), unknown, "{source}");
        assert_eq!(rejected(source), accepted(source), "{source}");
    }
    for (source, column) in [
        ("maximize x in 1..=9: x\nm = model |> nothing", 18),
        ("solve x in 1..=9: x\nm = model |> nothing", 15),
        ("xs = 1..=9\nm = model |> nothing", 9),
    ] {
        assert_eq!(
            syntax_error(source),
            ("Expected a property but found '.'".to_string(), 1, column),
            "{source}"
        );
    }
}

#[test]
fn a_word_before_the_statement_reads_as_a_statement_of_its_own() {
    for (source, name) in [
        ("x = 0\nsuppose maximize x in [1]: x", "suppose"),
        ("x = 0\nwhile minimize x in [1]: x", "while"),
    ] {
        assert_eq!(
            failure(source),
            (ErrorKind::Reference, format!("{name} is not defined")),
            "{source}"
        );
    }
    assert_eq!(evaluate("x = 0 maximize x in [1, 2]: x x"), json!(2));
}

#[test]
fn the_statements_stand_wherever_statements_stand() {
    for (source, expected) in [
        ("x = 0\nmaximize x in [1, 3, 2]: x\nx", json!(3)),
        ("x = 0; minimize x in [2, 1, 3]: x; x", json!(1)),
        ("x = 0\nif true: maximize x in [1, 2]: x\nx", json!(2)),
        ("x = 0\nif true:\n    maximize x in [1, 2]: x\nx", json!(2)),
        (
            "x = 0\nif false: x = 9\nelse: maximize x in [1, 2]: x\nx",
            json!(2),
        ),
        (
            "x = 0\nif false: x = 9\nelse if true: minimize x in [2, 1]: x\nx",
            json!(1),
        ),
        (
            "n = 0\nfor c in \"ab\": maximize n in [1, 3, 2]: n\nn",
            json!(3),
        ),
        ("x = 0\nwhile x < 2: maximize x in [1, 2]: x\nx", json!(2)),
        ("x = 0\nrepeat 2: maximize x in [1, 2]: x\nx", json!(2)),
        (
            "x = 0\nrepeat 3 as i: minimize x in [1, 2, 3]: Math.abs(x - i)\nx",
            json!(2),
        ),
        (
            "x = 0\nrepeat: maximize x in [1, 2]: x\nuntil x > 1\nx",
            json!(2),
        ),
        (
            "x = 0\ntry: maximize x in [1, 2]: x catch: x = 9\nx",
            json!(2),
        ),
        (
            "x = 0\ntry: throw 1 catch: maximize x in [1, 2]: x\nx",
            json!(2),
        ),
        (
            "x = 0\ntry: x = 5 catch: pass\nfinally: maximize x in [1, 2]: x\nx",
            json!(2),
        ),
        (
            "x = 0\ndef f():\n    defer:\n        maximize x in [1, 2]: x\n    x = 5\nf()\nx",
            json!(2),
        ),
        ("x = 0\n{ maximize x in [1, 2]: x }\nx", json!(2)),
        (
            "x = 0\nr = suppose: maximize x in [1, 2]: x; x\n[r, x]",
            json!([2, 0]),
        ),
        (
            "x = 0\ndef f(a): minimize x in [1, 2, 3]: Math.abs(x - a)\nf(3)\nx",
            json!(3),
        ),
        (
            "def f(a):\n    maximize a in [1, 3, 2]: a\n    return a\nf(0)",
            json!(3),
        ),
        (
            "f = a => { maximize a in [1, 2]: a return a }\nf(0)",
            json!(2),
        ),
        (
            "class C(limit):\n    this.limit = limit\n    minimize this.size in [1, 5, 9]: Math.abs(this.size - this.limit)\n    def grow(): maximize this.size in [6, 8, 7]: this.size\nc = C(4)\nd = C(8)\nc.grow()\n[c.size, d.size]",
            json!([8, 9]),
        ),
        (
            "x = 0\ns = `${(v => { maximize x in [1, 2]: x return x })(0)}`\n[s, x]",
            json!(["2", 2]),
        ),
        (
            "x = 0\ns = \"${(v => { maximize x in [1, 2]: x return x })(0)}\"\n[s, x]",
            json!(["2", 2]),
        ),
        (
            "x = 0\ns = f\"{(v => { minimize x in [2, 1]: x return x })(0)}\"\n[s, x]",
            json!(["1", 1]),
        ),
        (
            "maximize = \"S\"\nx = 0\nxs = [1, 2]\nmaximize x in xs: x\n[`${maximize x in xs: x}`, \"{{maximize x in xs: x}}\", \"{{((v) => { maximize x in [1]: x; return x })(0)}}\"]",
            json!([
                "S",
                "{{maximize x in xs: x}}",
                "{{((v) => { maximize x in [1]: x; return x })(0)}}"
            ]),
        ),
        (
            "def double(v) => v * 2\nx = 0\nr = double(1; 2)\nmaximize x in [1, 5]: x * r[1]\nx",
            json!(5),
        ),
        (
            "xs = 1, 2, 3\nx = 0\nmaximize x in xs: x > 1 and < 3\nx",
            json!(2),
        ),
        ("x = 0\nmaximize x in [1, 2, 3].filter(< 3): x\nx", json!(2)),
        (
            "x = 0\nmaximize x in [1, 2, 3]: x > 1 if x > 2 else x > 2\nx",
            json!(3),
        ),
    ] {
        assert!(optimize_nodes(source) > 0, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn one_program_holds_every_search_and_an_all_equal_quantifier() {
    let program = "class Cup\nCup(size=2)\nCup(size=2)\ndef double(v) => v * 2\nx = 0\ny = 0\nz = 0\nsolve x in [1, 2, 3]: x > 1\nmaximize y in [4, 6, 5]: y - x\nminimize z in [9, 7, 8]: z + y\nsame = all equal c in Cup: c.size\nup = all consecutive a, b in [x, y, z]: b > a\n[x, y, z, same, up]";
    assert_eq!(evaluate(program), json!([2, 6, 7, true, true]));
    let rowed = program.replace("[x, y, z, same, up]", "[x, y, z, same, up, double(1; 2)]");
    assert_eq!(evaluate(&rowed), json!([2, 6, 7, true, true, [2, 4]]));
    let nested = "x = 0\ny = 0\nz = 0\ndef inner():\n    solve z in [1, 2, 3]: z > x\n    minimize y in [5, 4, 6]: y * z\n    return y * z\nmaximize x in [0, 2, 1]: inner()\n[x, y, z]";
    assert_eq!(evaluate(nested), json!([2, 0, 0]));
}

#[test]
fn targets_are_those_of_solve_statements() {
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
        for word in WORDS {
            let mut choosing = runtime_with(model);
            let mut solving = runtime_with(model);
            let found = chosen(&mut choosing, &format!("{word} {target} in [7]: 1"));
            assert_eq!(
                found,
                chosen(&mut solving, &format!("solve {target} in [7]: 1")),
                "{target}"
            );
            runtime_equivalence::assert_equivalent(&choosing, None, &solving, None);
            let steps = ["[x, y, n, o, z]", "x = 3", "[x, y]"];
            assert_same_steps(&mut choosing, &mut solving, &steps, target);
            assigned += usize::from(found.is_ok());
        }
    }
    assert_eq!(assigned, 24);
    for (source, kind, message) in [
        (
            "class C\nmaximize $C.x in [1]: 1",
            ErrorKind::Type,
            "Cannot use ':=' on a class-level property",
        ),
        (
            "o = {}\nminimize o.value in []: 1",
            ErrorKind::Type,
            "minimize found no value for o.value",
        ),
    ] {
        assert_eq!(failure(source), (kind, message.to_string()), "{source}");
    }
}

#[test]
fn a_target_path_and_a_candidate_have_the_depth_limits_of_solve_statements() {
    on_a_large_stack(|| {
        let chain = |links: usize| format!("maximize a{} in [1]: 1", ".b".repeat(links));
        assert_eq!(parts(&chain(127)).1.len(), 1);
        assert_eq!(syntax_error(&chain(128)), accepted_error(&chain(128)));
        for (depth, reaches) in [(150, true), (250, false)] {
            let model = format!("d = [1]\nrepeat {depth}: d := [d]\nx = 0\n");
            let outcomes = ["maximize x in [d]: 1", "x := d"]
                .map(|line| outcome(&format!("{model}{line}\n1")));
            assert_eq!(outcomes[0], outcomes[1], "{depth}");
            assert_eq!(outcomes[0].is_ok(), reaches, "{depth}: {outcomes:?}");
        }
    });
}

#[test]
fn a_combination_may_name_one_target_twice() {
    assert_eq!(
        evaluate("x = 0\nmaximize x in [1, 2], x in [4, 3]: x - x@previous\n[x, x@previous]"),
        json!([4, 1])
    );
    assert_eq!(
        failure("x = 0\nif x > 3: throw 0\nminimize x in [5], x in [3, 2]: x"),
        (
            ErrorKind::Type,
            "minimize found no values for x, x".to_string()
        )
    );
}

#[test]
fn domains_are_the_collections_of_quantifiers() {
    let model = "class Van\nVan(size=3)\nVan(size=5)\nxs = [1, 3, 2]\na = 1\nb = a * 2\nready = false\nx = 0\n";
    for (domain, value, expected) in [
        ("xs", "x", json!(3)),
        ("[4, 5]", "0 - x", json!(4)),
        ("1..=9", "x * (12 - x)", json!(6)),
        ("1..<4", "x", json!(3)),
        ("Van", "x.size", json!({"id": "obj:#", "size": 5})),
        ("$Van", "0 - x.size", json!({"id": "obj:#", "size": 3})),
        (
            "Van.filter(v -> v.size < 5)",
            "x.size",
            json!({"id": "obj:#", "size": 3}),
        ),
        ("(why b |> nodes)", "x", json!("b")),
        ("xs if ready else [8, 9]", "x", json!(9)),
        ("ready ? xs : [8, 9]", "0 - x", json!(8)),
        ("xs.map(v -> v * 10)", "x", json!(30)),
        ("[x, x + 1]", "x", json!(1)),
        ("(those v in xs: v < 3)", "x", json!(2)),
    ] {
        assert_eq!(
            evaluate(&format!("{model}maximize x in {domain}: {value}")),
            expected,
            "{domain}"
        );
    }
    for domain in ["[]", "null", "xs.none", "Van.filter(v -> v.size > 9)"] {
        for word in WORDS {
            assert_eq!(
                failure(&format!("{model}{word} x in {domain}: x")),
                (ErrorKind::Type, format!("{word} found no value for x")),
                "{domain}"
            );
            assert_eq!(
                failure(&format!("{model}{word} a in [1], x in {domain}: x")),
                (ErrorKind::Type, format!("{word} found no values for a, x")),
                "{domain}"
            );
        }
    }
    for domain in ["5", "a", "\"ab\"", "true", "Van[0].size", "missing"] {
        assert_eq!(
            failure(&format!("{model}maximize x in {domain}: x")),
            failure(&format!("{model}solve x in {domain}: x")),
            "{domain}"
        );
    }
}

#[test]
fn domains_are_evaluated_once_in_the_order_of_the_pairs_before_the_trials() {
    for (source, expected) in [
        (
            "log = []\ndef options(v):\n    log.push(v)\n    return [1, 3, 2]\nx = 0\ny = 0\nmaximize x in options(1), y in options(2): x + y\n[x, y, log]",
            json!([3, 3, [1, 2]]),
        ),
        (
            "x = 5\ny = 0\nmaximize x in [1, 2], y in [x]: y - x\n[x, y]",
            json!([1, 5]),
        ),
        (
            "xs = [1, 2]\nx = 0\nmaximize x in xs: xs.push(x + 10) + x\n[x, xs]",
            json!([2, [1, 2]]),
        ),
        (
            "rooms = [9, 7, 8]\nx = 0\ny = 0\nmaximize x in rooms.sort(), y in rooms: 1\n[x, y, rooms]",
            json!([7, 7, [7, 8, 9]]),
        ),
        (
            "rooms = [9, 7, 8]\nx = 0\ny = 0\nmaximize y in rooms, x in rooms.sort(): 1\n[x, y, rooms]",
            json!([7, 9, [7, 8, 9]]),
        ),
        (
            "rooms = [9, 7, 8]\nx = 0\nif x > 0: throw 0\ntry: minimize x in rooms.sort(): x catch: pass\n[x, rooms]",
            json!([0, [9, 7, 8]]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn candidates_keep_their_kind_as_value_assignments_keep_it() {
    for (source, expected) in [
        (
            "f = 0\nmaximize f in [v => v, v => v * 2]: f(3)\nf(5)",
            json!(10),
        ),
        (
            "a = {n: 2}\no = 0\nmaximize o in [{n: 1}, a]: o.n\na.n = 7\no.n",
            json!(7),
        ),
        (
            "class Van\nv = Van(n=2)\no = 0\nmaximize o in [{n: 1}, v]: o.n\nv.n = 7\n[o.n, o == v]",
            json!([7, true]),
        ),
        (
            "a = [1, 2]\no = 0\nmaximize o in [[1], a]: o.length\na.push(3)\n[o, a]",
            json!([[1, 2], [1, 2, 3]]),
        ),
        ("o = 5\nminimize o in [1, null]: o ?? 0\n[o]", json!([null])),
        (
            "o = 0\nmaximize o in [Date(0), Date(86400000)]: o.getTime()\no.getTime()",
            json!(86400000),
        ),
        (
            "class A\nclass B\nB()\no = 0\nmaximize o in [A, B]: o.length\no.length",
            json!(1),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn every_combination_is_compared_in_order_and_the_first_of_equal_values_wins() {
    for word in WORDS {
        let mut runtime =
            runtime_with("def note(v):\n    assert(v, null)\n    return 5\na = 0\nb = 0\nc = 0");
        assert_eq!(
            read(
                &mut runtime,
                &format!(
                    "{word} a in [1, 2], b in [3, 4, 5], c in [6, 7]: note(a * 100 + b * 10 + c)"
                )
            ),
            json!([1, 3, 6])
        );
        let expected: Vec<Value> = [136, 137, 146, 147, 156, 157, 236, 237, 246, 247, 256, 257]
            .into_iter()
            .map(|number| Value::Number(f64::from(number)))
            .collect();
        assert_eq!(failed_values(&mut runtime), expected, "{word}");
    }
    for (statement, expected) in [
        ("maximize a in 1..=9, b in 1..=9: a * b % 7", json!([1, 6])),
        ("maximize b in 1..=9, a in 1..=9: a * b % 7", json!([6, 1])),
        (
            "minimize a in 1..=9, b in 1..=9: Math.abs(a * b - 24)",
            json!([3, 8]),
        ),
        (
            "minimize b in 1..=9, a in 1..=9: Math.abs(a * b - 24)",
            json!([8, 3]),
        ),
        ("maximize a in [3, 1, 2], b in [0]: a % 2", json!([3, 0])),
        ("minimize a in [3, 1, 2], b in [0]: a > 9", json!([3, 0])),
    ] {
        assert_eq!(
            evaluate(&format!("a = 0\nb = 0\n{statement}\n[a, b]")),
            expected,
            "{statement}"
        );
    }
}

#[test]
fn what_the_targets_held_before_does_not_compete() {
    for (source, expected) in [
        (
            "x = 9\ny = x * 2\nmaximize x in [3, 5, 4]: y\n[x, y, y@previous]",
            json!([5, 10, 18]),
        ),
        (
            "x = 1\ny = x * 2\nminimize x in [3, 5, 4]: y\n[x, y, y@previous]",
            json!([3, 6, 2]),
        ),
        (
            "a = 9\nb = 9\nmaximize a in [1, 2], b in [4, 3]: a * b\n[a, b]",
            json!([2, 4]),
        ),
        (
            "a = 0\nb = 0\nminimize a in [2, 1], b in [4, 3]: a + b\n[a, b]",
            json!([1, 3]),
        ),
        (
            "x = 5\nmaximize x in [2]: x\nminimize x in [7]: x\n[x, x@previous, x@0]",
            json!([7, 2, 5]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn the_rules_follow_each_assignment_of_a_combination() {
    let model = "a = 1\nb = 1\ntrail = 0\nif a > 1: trail = b\nscore = trail * 10 + a + b\n";
    assert_eq!(
        evaluate(&format!(
            "{model}maximize a in [2, 3], b in [4, 5]: score\n[a, b, trail, score]"
        )),
        json!([3, 5, 5, 58])
    );
    let thief = "rooms = [10, 12, 9, 8]\nleft = 7\nright = 1\nthief = 7\ndistance = [left, right].min(guard -> Math.abs(thief - guard))\nif !distance: maximize thief in rooms: distance\n";
    for (pairs, expected) in [
        ("left in rooms, right in rooms", json!([12, 9, 8, 1])),
        ("right in rooms, left in rooms", json!([9, 12, 10, 1])),
        ("left in [12], right in [9]", json!([12, 9, 8, 1])),
        ("right in [9], left in [12]", json!([12, 9, 10, 1])),
        ("left in [9], right in [12]", json!([9, 12, 10, 1])),
    ] {
        assert_eq!(
            evaluate(&format!(
                "{thief}minimize {pairs}: distance\n[left, right, thief, distance]"
            )),
            expected,
            "{pairs}"
        );
    }
    for (pairs, spelled) in [
        ("left in [12], right in [9]", "left := 12\nright := 9"),
        ("right in [9], left in [12]", "right := 9\nleft := 12"),
        ("left in [8], right in [8]", "left := 8\nright := 8"),
        ("right in [12], left in [10]", "right := 12\nleft := 10"),
    ] {
        for word in WORDS {
            assert_eq!(
                evaluate(&format!(
                    "{thief}{word} {pairs}: distance\n[left, right, thief]"
                )),
                evaluate(&format!("{thief}{spelled}\n[left, right, thief]")),
                "{pairs}"
            );
        }
    }
}

#[test]
fn a_thrown_value_refuses_a_candidate_and_every_other_error_ends_the_search() {
    for (source, expected) in [
        (
            "x = 0\nif x == 9: throw \"no\"\nmaximize x in [1, 9, 2]: x\nx",
            json!(2),
        ),
        (
            "def worth(v):\n    if v > 5: throw v\n    return v\nx = 0\nmaximize x in [7, 3, 4, 6]: worth(x)\nx",
            json!(4),
        ),
        (
            "x = 0\nminimize x in [1, 2, 3]: x > 1 ? x : throw \"no\"\nx",
            json!(2),
        ),
        (
            "x = 0\ny = x * 2\nif y == 2: throw {code: 1}\nminimize x in [1, 2, 3]: y\n[x, y]",
            json!([2, 4]),
        ),
        (
            "x = 0\nif x == 1: throw null\nminimize x in [1, 2]: x\nx",
            json!(2),
        ),
        (
            "x = 0\nz = 0\nif x == 1: z = null\nif x == 1: throw \"gone\"\nminimize x in [1, 2]: z\n[x, z]",
            json!([2, 0]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
    let ordered = "a = 1\nb = 2\nif a > b: throw \"order\"\n";
    for (statement, expected) in [
        ("maximize b in [6, 7], a in [5]: a * b", json!([5, 7])),
        ("maximize a in [5, 2], b in [6, 7]: a * b", json!([2, 7])),
        ("minimize a in [2, 1], b in [1, 2]: b - a", json!([2, 2])),
        ("minimize b in [1, 2], a in [2, 1]: b - a", json!([1, 1])),
    ] {
        assert_eq!(
            evaluate(&format!("{ordered}{statement}\n[a, b]")),
            expected,
            "{statement}"
        );
    }
    for (source, kind, message) in [
        (
            "a = 1\nb = 2\nif a > b: throw \"order\"\nmaximize a in [5], b in [6]: a * b",
            ErrorKind::Type,
            "maximize found no values for a, b",
        ),
        (
            "x = 0\nif x > 0: throw \"no\"\nminimize x in [1, 2]: x",
            ErrorKind::Type,
            "minimize found no value for x",
        ),
        (
            "x = 0\nmaximize x in [1, 2]: missing",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "x = 0\nmaximize x in [1, 2]: x > 1 ? missing : x",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "x = 0\nif x > 1: y = missing\nmaximize x in [1, 2]: x",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "x = 0\nmaximize x in [1, 2]: x.foo()",
            ErrorKind::Type,
            "number.foo is not a function",
        ),
    ] {
        assert_eq!(failure(source), (kind, message.to_string()), "{source}");
    }
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(40));
    let error = runtime.run("x = 0\nmaximize x in 1..=100: x").unwrap_err();
    assert_eq!(error.message(), "Step limit exceeded");
}

#[test]
fn values_compare_as_the_keys_of_max_by_and_min_by() {
    let mut compared = 0;
    let mut mixed = 0;
    for keys in [
        "3, 1, 2",
        "1, 3, 3, 2",
        "-1, 0 - 0, 0",
        "0.1 + 0.2, 0.3",
        "\"b\", \"a\", \"c\"",
        "\"10\", \"9\", \"8\"",
        "\"10\", 9, \"8\"",
        "true, false, true",
        "false, 0, true",
        "[3], [2], 1",
        "[], [1]",
        "\"\", 0, \"0\"",
        "\"x\", 1, 2",
        "1, \"x\", 2",
        "2, \"x\", 1, \"a\"",
        "1 / 0, 5, -1 / 0",
        "Date(5), Date(3), Date(9)",
        "Date(5), 4, Date(9)",
    ] {
        for (word, query) in WORDS.into_iter().zip(ITEM_QUERIES) {
            let model = format!("keys = [{keys}]\nplaces = keys.map((k) -> 0)\nn = 0\npick = 0\n");
            let numbers = "places.cumsum(p -> 1).map(c -> c - 1)";
            let written = format!("{model}{word} pick in {numbers}: keys[pick]\npick");
            let spelled = format!("{model}pick := {numbers}.{query}(i -> keys[i])\npick");
            assert_eq!(evaluate(&written), evaluate(&spelled), "{word} {keys}");
            compared += 1;
            mixed += usize::from(evaluate(&written) != json!(0));
        }
    }
    assert_eq!((compared, mixed), (36, 21));
}

#[test]
fn a_value_that_cannot_be_compared_ends_the_statement_and_is_named() {
    let model = "class Van\nv = Van(size=3)\ngone = null\no = {}\nlist = [1, 2]\nx = 0\nb = x * o.gone\nmaybe = [1, null, 3]\ndef f(): 1\n";
    for (value, shown) in [
        ("null", "null"),
        ("gone", "gone"),
        ("o.gone", "o.gone"),
        ("o.gone.deep", "o.gone.deep"),
        ("b", "b"),
        ("x * o.gone", "x*o.gone"),
        ("gone + 1", "gone+1"),
        ("maybe[x]", "maybe[x]"),
        ("x % 0", "x%0"),
        ("\"a\" * 2", "\"a\"*2"),
        ("v", "v"),
        ("Van", "Van"),
        ("$Van", "Van"),
        ("f", "f"),
        ("o", "o"),
        ("{n: x}", "{\"n\":x}"),
        ("list", "list"),
        ("[x, 1]", "[x,1]"),
        ("(k) => k", "function()"),
        ("/a/", "/a/"),
    ] {
        for word in WORDS {
            assert_eq!(
                failure(&format!("{model}{word} x in [1, 2]: {value}")),
                (ErrorKind::Type, format!("{shown} is not comparable")),
                "{word} {value}"
            );
        }
    }
    let mut settled = 0;
    for value in [
        "x",
        "x * 2",
        "v.size - x",
        "list.length",
        "maybe[x]",
        "maybe[x] ?? 0",
        "maybe.length",
        "gone ?? x",
        "gone + 1",
        "(gone ?? 1) + x",
        "gone || x",
        "true || gone",
        "gone == null",
        "gone == null ? x : 0",
        "x > 0 ? x : gone",
        "!gone",
        "[gone, x].length",
        "x * o.gone",
        "o.gone == null",
        "(o.gone ?? 0) + x",
    ] {
        for word in WORDS {
            let spelled = outcome(&format!("{model}{word} x in [1, 2]: {value}\nx"));
            let ruled = outcome(&format!(
                "{model}best = {value}\n{word} x in [1, 2]: best\nx"
            ));
            let rule = evaluate(&format!("{model}best = {value}\nx = 1\n[best]"));
            if rule == json!([null]) {
                assert!(
                    spelled.is_err_and(|error| error.contains(" is not comparable")),
                    "{word} {value}"
                );
                assert!(
                    ruled.is_err_and(|error| error.contains("best is not comparable")),
                    "{word} {value}"
                );
            } else {
                assert_eq!(spelled, ruled, "{word} {value}");
                assert!(spelled.is_ok(), "{word} {value}: {spelled:?}");
                settled += 1;
            }
        }
    }
    assert_eq!(settled, 24);
    let stops = "class Stop\nStop(km=90)\nStop()\nStop(km=190)\nstop = Stop[0]\ngap = Math.abs(stop.km - 200)\n";
    assert_eq!(
        failure(&format!("{stops}minimize stop in Stop: gap")),
        (ErrorKind::Type, "gap is not comparable".to_string())
    );
    assert_eq!(
        evaluate(&format!(
            "{stops}[Stop.minBy(s -> {{ suppose stop = s: return gap }}).km]"
        )),
        json!([null])
    );
    for statement in [
        "minimize stop in Stop.filter(s -> s.km): gap",
        "if stop.km == null: throw \"no place\"\nminimize stop in Stop: gap",
        "minimize stop in Stop: gap ?? 999",
    ] {
        assert_eq!(
            evaluate(&format!("{stops}{statement}\n[stop.km, gap]")),
            json!([190, 10]),
            "{statement}"
        );
    }
}

#[test]
fn a_search_without_an_answer_raises_and_leaves_the_model() {
    let model = "class Account\n$Account.rich = $Account.balance > 100\nacct = Account(balance=50)\ntotal = Account.sum(a -> a.balance)\na = 1\nb = a + 1\nlog = [1]\ntrace = why b\nif a > 2: high = b\nif a > 6: throw \"over\"\n";
    let mut runtime = runtime_with(model);
    let unchanged = model_of(&runtime);
    for (source, error) in [
        (
            "maximize a in [7, 8]: b",
            "TypeError: maximize found no value for a",
        ),
        (
            "minimize a in []: b",
            "TypeError: minimize found no value for a",
        ),
        (
            "maximize acct.balance in [200, 300]: total > 0 ? throw 1 : 0",
            "TypeError: maximize found no value for acct.balance",
        ),
        (
            "minimize a in [7, 9], acct.balance in [5]: total",
            "TypeError: minimize found no values for a, acct.balance",
        ),
        (
            "maximize fresh in [2, 3]: fresh > 0 ? throw fresh : 0",
            "TypeError: maximize found no value for fresh",
        ),
        (
            "maximize a in [2, 3]: missing_value.x",
            "ReferenceError: missing_value is not defined",
        ),
        (
            "maximize a in [2, 3, 4], b in [1, null]: b",
            "TypeError: b is not comparable",
        ),
        (
            "minimize a in 1..=400, b in 1..=300: a",
            "TypeError: minimize tries at most 100000 combinations",
        ),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, source),
            Err(format!("{error} (line 1, column 1)")),
            "{source}"
        );
        assert_eq!(model_of(&runtime), unchanged, "{source}");
        assert_eq!(
            read(&mut runtime, &format!("try: {source} catch: error")),
            json!(error),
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
    assert_eq!(
        outcome(&format!("{model}log = [1, 2]\nmaximize a in [2, 3]: log")),
        Err("TypeError: log is not comparable (line 12, column 1)".to_string())
    );
}

#[test]
fn trials_roll_back_every_effect_of_the_value() {
    let model = "class Account\n$Account.rich = $Account.balance > 100\nacct = Account(balance=50)\ntotal = Account.sum(a -> a.balance)\na = 1\nb = a + 1\nlog = [1]\nbox = {n: 1, keys: [1]}\ntrace = why b\nprobe = 0\n";
    for effect in [
        "a = 7",
        "a := 7",
        "a ??:= 7",
        "a &&:= 7",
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
        "log.sort()",
        "box.n = 2",
        "box.keys.push(2)",
        "delete box.n",
        "c = b * 2\n    seen = why c",
        "if probe > 0: d = probe",
        "for x in Account: x.balance = 3",
        "repeat 3 as k: a = k",
        "suppose a = 9: b",
        "solve a in [4, 5]: b > 5",
        "maximize a in [4, 5]: b",
        "local = 3\n    local = local + 1",
        "defer:\n        a = 8",
        "enum Kind: One, Two",
    ] {
        let program = format!("{model}def effect():\n    {effect}\n    return probe\n");
        for (word, answer) in WORDS.into_iter().zip(["2", "1"]) {
            let mut choosing = runtime_with(&program);
            let mut twin = runtime_with(&program);
            assert_eq!(
                chosen(&mut choosing, &format!("{word} probe in [1, 2]: effect()")),
                chosen(&mut twin, &format!("probe := {answer}")),
                "{word}: {effect}"
            );
            assert_eq!(model_of(&choosing), model_of(&twin), "{word}: {effect}");
            for candidate in ["1", "2"] {
                read(
                    &mut twin,
                    &format!("suppose: probe := {candidate}; effect()"),
                );
            }
            let after = "a = 3\nacct.balance = 120\n[a, b, total, acct.rich, log, box, trace[0].holds, probe, Account.length]";
            assert_eq!(
                read(&mut choosing, after),
                read(&mut twin, after),
                "{word}: {effect}"
            );
        }
    }
}

#[test]
fn what_a_value_assigns_acts_in_its_trial_and_leaves_with_it() {
    for (source, expected) in [
        ("a = 1\nmaximize a in [2]: a = 3\na", json!(2)),
        (
            "a = 1\nb = 9\nmaximize a in [1, 2]: b = a\n[a, b]",
            json!([2, 9]),
        ),
        (
            "log = []\ndef worth(v):\n    log.push(v)\n    return log.length * v\nx = 0\nmaximize x in [1, 3, 2]: worth(x)\n[x, log]",
            json!([3, []]),
        ),
        (
            "x = 0\nxs = [3, 1, 2]\nmaximize x in xs: xs.sort()[0] == x\n[x, xs]",
            json!([1, [3, 1, 2]]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
    let mut runtime = runtime_with("x = 0\ndef seen(v):\n    assert(v, 2)\n    return v");
    read(&mut runtime, "maximize x in [1, 2, 3]: seen(x)");
    assert_eq!(runtime.assertions_run(), 3);
    assert_eq!(
        failed_values(&mut runtime),
        [Value::Number(1.0), Value::Number(3.0)]
    );
}

#[test]
fn trials_restore_local_bindings() {
    for (source, expected) in [
        (
            "def f(a):\n    try: maximize a in [1, 2]: a > 0 ? throw 1 : 0 catch: pass\n    return a\nf(7)",
            json!(7),
        ),
        (
            "def f(a, b):\n    minimize a in [1, 2], b in [3, 4]: Math.abs(a + b - 6)\n    return [a, b]\nf(0, 0)",
            json!([2, 4]),
        ),
        (
            "r = []\nfor c in \"ab\":\n    maximize c in [1, 2]: c\n    r.push(c)\nr",
            json!([2, 2]),
        ),
        (
            "def f(xs, bonus):\n    best = 0\n    maximize best in xs: best % 5 + bonus\n    return best\n[f([3, 9, 6], 1), f([5, 10], 0)]",
            json!([9, 5]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn a_null_or_undefined_read_of_a_search_marks_nothing_around_it() {
    for choice in [
        "maximize x in [gone, 2]: x ?? 0",
        "maximize x in [o.gone, 2]: x ?? 0",
        "maximize x in gone ?? [1, 2]: x",
        "minimize x in [1, 2]: (gone ?? 0) + x",
        "minimize o.y in [null, 2]: o.y ?? 9",
    ] {
        let model = format!(
            "gone = null\no = {{}}\nx = 0\nclass Order\na = Order(need=3)\ndef f(v):\n    {choice}\n    return v\n"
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
                "{choice}: {reader}"
            );
        }
    }
}

#[test]
fn the_answer_is_a_fact_that_replaces_what_the_target_held() {
    let mut runtime =
        runtime_with("cost = 4\nbase = 3\nprice = base * 2\nprofit = price * (20 - price) - cost");
    assert_eq!(dependencies(&runtime, "price"), ["base"]);
    assert_eq!(
        read(&mut runtime, "maximize price in [5, 8, 13]: profit"),
        json!(8)
    );
    assert!(dependencies(&runtime, "price").is_empty());
    assert_eq!(dependencies(&runtime, "profit"), ["cost", "price"]);
    assert_eq!(
        read(&mut runtime, "base = 50\ncost = 1\n[price, profit]"),
        json!([8, 95])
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
fn a_statement_records_no_dependency_for_anything_around_it() {
    let model = "class Van\nVan(size=3)\nxs = [1, 3, 2]\nlimit = 1\nready = true\nx = 0\n";
    let runtime = runtime_with(&format!(
        "{model}def pick(v):\n    maximize x in xs: x * limit\n    return v\npicked = pick(ready)"
    ));
    assert_eq!(dependencies(&runtime, "picked"), ["pick", "ready"]);
    for (statement, changes, kept, chosen_again) in [
        (
            "if ready: maximize x in xs: x * limit",
            "limit = 0 - 1\nxs = [7, 8]",
            json!(3),
            json!(7),
        ),
        (
            "if ready: minimize x in xs: x * limit",
            "x = 0",
            json!(0),
            json!(1),
        ),
        (
            "{ ready maximize x in xs: x * limit }",
            "xs = [7, 8]\nx = 0",
            json!(0),
            json!(8),
        ),
        (
            "if ready: maximize x in Van.map(v -> v.size): x",
            "Van(size=9)",
            json!(3),
            json!(9),
        ),
        (
            "if ready: maximize x in Van: x.size * limit\nx := x.size",
            "Van(size=9)\nx := 0",
            json!(0),
            json!({"id": "obj:#", "size": 9}),
        ),
    ] {
        let mut runtime = runtime_with(&format!("{model}{statement}"));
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
        assert_eq!(read(&mut runtime, "x"), chosen_again, "{statement}");
    }
}

#[test]
fn a_standing_condition_chooses_again_whenever_it_runs_and_settles_while_it_stays_true() {
    let mut runtime = runtime_with(
        "shot = 9\nkeeper = 5\ngap = Math.abs(shot - keeper)\nif gap > 1: minimize keeper in [4.5, 4.75, 9.5]: gap",
    );
    for (change, expected) in [
        ("shot = 9", json!([9.5, 0.5])),
        ("shot = 8", json!([9.5, 1.5])),
        ("shot = 6", json!([4.75, 1.25])),
        ("shot = 4", json!([4.75, 0.75])),
        ("shot = 0", json!([4.5, 4.5])),
        ("shot = 3", json!([4.5, 1.5])),
        ("shot = 20", json!([9.5, 10.5])),
    ] {
        read(&mut runtime, change);
        assert_eq!(read(&mut runtime, "[keeper, gap]"), expected, "{change}");
    }
    let always = "x = 1\ny = 5\nz = x * y\n";
    for (condition, target, domain, changes) in [
        ("y > 0", "x", "[3, 4]", ["y = 6", "y = 9"]),
        ("z > 0", "x", "[3, 4]", ["y = 7", "x = 9"]),
        ("z > 0", "x", "[4, 3, 4]", ["y = 7", "y = 0"]),
        ("x", "y", "[2, 1]", ["x = 8", "y = 3"]),
        ("x + y > 0", "y", "[2, 6, 6]", ["x = 8", "y = 3"]),
    ] {
        for (word, query) in WORDS.into_iter().zip(ITEM_QUERIES) {
            let mut choosing = runtime_with(&format!(
                "{always}if {condition}: {word} {target} in {domain}: z"
            ));
            let mut twin = runtime_with(&format!(
                "{always}if {condition}: {target} := {domain}.{query}(t -> {{ suppose {target} = t: return z }})"
            ));
            let label = format!("if {condition}: {word} {target} in {domain}");
            for change in changes {
                let steps = [
                    change,
                    "[x, y, z]",
                    "[x@first, x@previous, y@first, y@previous]",
                ];
                assert_same_steps(&mut choosing, &mut twin, &steps, &label);
            }
        }
    }
    let mut refusing = runtime_with(
        "limit = 1\nx = 0\nif x > limit: throw \"over\"\nif limit > 1: maximize x in [2, 3]: x",
    );
    read(&mut refusing, "limit = 3");
    let unchanged = model_of(&refusing);
    assert_eq!(
        outcome_in(&mut refusing, "x := 0\nlimit = 1.5"),
        Err("TypeError: maximize found no value for x (line 2, column 1)".to_string())
    );
    assert_eq!(model_of(&refusing), unchanged);
}

#[test]
fn a_class_level_rule_chooses_for_each_instance() {
    let vans = "class Van\nVan(size=5)\nVan(size=2)\nVan(size=9)\nclass Order\n";
    let mut runtime = runtime_with(&format!(
        "{vans}a = Order(need=1)\nb = Order(need=4)\n$Order.room = $Order.van.size - $Order.need\nif $Order.need > 0: minimize $Order.van in Van.filter(v -> v.size): Math.abs($Order.room - 1)"
    ));
    let sizes = "[a.van.size, b.van.size]";
    assert_eq!(read(&mut runtime, sizes), json!([2, 5]));
    for (change, expected) in [
        ("a.need = 3", json!([5, 5])),
        ("b.need = 8", json!([5, 9])),
        ("b.need = 0", json!([5, 9])),
        ("c = Order(need=7)", json!([5, 9])),
    ] {
        read(&mut runtime, change);
        assert_eq!(read(&mut runtime, sizes), expected, "{change}");
    }
    assert_eq!(read(&mut runtime, "c.van.size"), json!(9));
    assert_eq!(
        outcome_in(&mut runtime, "Van(tag=1)\na.need = 2"),
        Ok(json!(2)),
        "the filtered domain leaves out a van without a size"
    );
    for (rule, expected) in [
        (
            "if $Order.need > 0: maximize $Order.van in Van: $Order.van.size % ($Order.need + 2)",
            json!([5, 5]),
        ),
        (
            "{ maximize $Order.van in Van: $Order.van.size % ($Order.need + 2) }",
            json!([5, 5]),
        ),
        (
            "{ minimize found in Van: Math.abs(found.size - $Order.need); $Order.van := found }",
            json!([2, 5]),
        ),
    ] {
        let mut runtime = runtime_with(&format!(
            "{vans}found = 0\na = Order(need=1)\nb = Order(need=4)\n{rule}"
        ));
        assert_eq!(read(&mut runtime, sizes), expected, "{rule}");
    }
}

#[test]
fn every_part_of_a_statement_counts_for_the_class_level_rule_that_holds_it() {
    let model = "class Van\nv = Van(size=2)\nw = Van(size=5)\nclass Order\na = Order(need=1)\nb = Order(need=4)\nfound = Van[0]\nbest = 0\n";
    let tail = "\n[a.van.size, b.van.size, a.size, b.size, best]";
    for statement in [
        "{ solve $Order.van in [v, w]: 1 }",
        "{ solve $Order.size in [1]: v.size }",
        "{ solve $Order.size in [1], v.size in [3]: 1 }",
        "{ { solve $Order.van in [v, w]: 1 } }",
        "{ solve best in [$Order.need]: 1 }",
        "{ solve best in [1]: $Order.need }",
        "if true: solve $Order.size in [3]: 1",
        "if true: solve best in $Van: 1",
        "if true: solve best in [9], best in [$Order.need]: 1",
        "if true: solve best in [2]: $Order.need",
    ] {
        let solved = outcome(&format!("{model}{statement}{tail}"));
        for word in WORDS {
            assert_eq!(
                outcome(&format!(
                    "{model}{}{tail}",
                    statement.replace("solve", word)
                )),
                solved,
                "{word}: {statement}"
            );
        }
    }
    let rule = "$Order.van = found";
    assert_eq!(
        failure(&format!("{model}{{ {rule} }}")),
        (
            ErrorKind::Syntax,
            "Cannot define class declaration in non-class block".to_string()
        )
    );
    for (word, size) in WORDS.into_iter().zip([5, 2]) {
        assert_eq!(
            evaluate(&format!(
                "{model}{{ {word} found in Van: found.size; {rule} }}{tail}"
            )),
            json!([size, size, null, null, 0]),
            "{word}"
        );
    }
}

#[test]
fn searches_nest_in_one_another() {
    for (source, expected) in [
        (
            "x = 0\ny = x * 2\nr = suppose: maximize x in [1, 3, 2]: y; [x, y]\n[r, x, y]",
            json!([[3, 6], 0, 0]),
        ),
        (
            "a = 1\nb = a * 2\ndef double(v): suppose a = v: return b\nx = 0\nmaximize x in [1, 3, 2]: double(x)\n[x, a, b]",
            json!([3, 1, 2]),
        ),
        (
            "a = 0\nb = 0\ndef partner():\n    minimize b in [1, 2, 3]: Math.abs(a + b - 5)\n    return a * b\nmaximize a in [2, 4, 3]: partner()\n[a, b]",
            json!([2, 0]),
        ),
        (
            "a = 1\nb = 1\nif a > 1: maximize b in [4, 2]: b % a\nmaximize a in [3, 5, 0]: b\n[a, b]",
            json!([5, 4]),
        ),
        (
            "a = 1\nb = 1\nif a > 1: solve b in [2, 4]: b > a\nminimize a in [3, 0]: b\n[a, b]",
            json!([0, 1]),
        ),
        (
            "a = 0\nb = 0\nc = 0\ndef third(): { minimize c in [1, 2]: (a - b) * c; return (a - b) * c }\ndef second(): { maximize b in [0, 3]: third(); return third() }\nminimize a in [1, 4]: second()\n[a, b, c]",
            json!([1, 0, 0]),
        ),
        (
            "a = 1\nb = 1\nif a > 1: try: maximize b in []: b catch: throw \"none\"\nminimize a in [3, 0]: a\n[a, b]",
            json!([0, 1]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
    assert_eq!(
        failure("a = 1\nb = 1\nif a > 1: maximize b in []: b\nminimize a in [3, 0]: a"),
        (ErrorKind::Type, "maximize found no value for b".to_string())
    );
    assert_eq!(
        failure("a = 1\nb = 1\nif a > 1: maximize b in [null]: b\nminimize a in [3, 0]: a"),
        (ErrorKind::Type, "b is not comparable".to_string())
    );
}

struct Numbers(u64);

impl Numbers {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % bound
    }

    fn table(&mut self, rows: usize, columns: usize) -> Vec<Vec<u64>> {
        (0..rows)
            .map(|_| (0..columns).map(|_| self.below(6)).collect())
            .collect()
    }
}

fn first_best(word: &str, values: impl IntoIterator<Item = u64>) -> (usize, u64) {
    let mut best: Option<(usize, u64)> = None;
    for (index, value) in values.into_iter().enumerate() {
        let better = best.is_none_or(|(_, kept)| {
            if word == WORDS[0] {
                value > kept
            } else {
                value < kept
            }
        });
        if better {
            best = Some((index, value));
        }
    }
    best.unwrap()
}

#[test]
fn every_two_player_game_is_played_as_its_brute_force() {
    let mut numbers = Numbers(252);
    let mut games = 0;
    let mut foresight = 0;
    for round in 0..36 {
        let rows = 2 + round % 3;
        let columns = 2 + round / 3 % 3;
        let gains = numbers.table(rows, columns);
        let costs = numbers.table(rows, columns);
        let [mines, yours]: [Vec<usize>; 2] = [(0..rows).collect(), (0..columns).collect()];
        let model = format!(
            "gains = {gains:?}\ncosts = {costs:?}\nmine = 0\nyours = 0\ngain = gains[mine][yours]\ncost = costs[mine][yours]\n"
        );
        for (own, rival) in WORDS
            .into_iter()
            .flat_map(|own| WORDS.map(|rival| (own, rival)))
        {
            let replies: Vec<usize> = costs
                .iter()
                .map(|row| first_best(rival, row.iter().copied()).0)
                .collect();
            let outcomes = replies.iter().zip(&gains).map(|(&reply, row)| row[reply]);
            let (best, gain) = first_best(own, outcomes);
            let standing = format!(
                "{model}if mine >= 0: {rival} yours in {yours:?}: cost\n{own} mine in {mines:?}: gain\n[mine, yours, gain]"
            );
            assert_eq!(
                evaluate(&standing),
                json!([best, replies[best], gain]),
                "{standing}"
            );
            let called = format!(
                "{model}def reply():\n    {rival} yours in {yours:?}: cost\n    return gain\n{own} mine in {mines:?}: reply()\n[mine, yours, reply(), yours]"
            );
            assert_eq!(
                evaluate(&called),
                json!([best, 0, gain, replies[best]]),
                "{called}"
            );
            let blind = first_best(own, gains.iter().map(|row| row[0])).0;
            foresight += usize::from(blind != best);
            games += 1;
        }
    }
    assert_eq!((games, foresight), (144, 53));
}

#[test]
fn every_choice_of_a_grid_equals_its_unrolled_trials() {
    struct Model {
        source: &'static str,
        targets: &'static [(&'static str, &'static [&'static [&'static str]])],
        values: &'static [&'static str],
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
            values: &[
                "c",
                "d",
                "d % 2",
                "a > 1",
                "missing",
                "a@previous",
                "a ?? 0",
                "a * b",
            ],
            after: &["a = 4", "[a, b, c, d]", "why c", "[a@previous, b@previous]"],
        },
        Model {
            source: "a = 1\nb = 2\nif a > 2: throw \"high\"\nif b == 3: throw \"odd\"\nc = a * 10 + b",
            targets: &[("a", NUMBERS), ("b", NUMBERS)],
            values: &["c", "0 - c", "(a - b) % 3", "c > 12"],
            after: &["a = 2", "[a, b, c]", "a = 5"],
        },
        Model {
            source: "a = 1\nb = a * 2\nd = 0\nc = b + 1\nif c > 4: d = c",
            targets: &[("a", NUMBERS), ("d", NUMBERS)],
            values: &["c", "d", "c - d", "d == c"],
            after: &["a = 3", "[a, b, c, d]", "a = 1", "[a, b, c, d]"],
        },
        Model {
            source: "class Item\nx = Item(size=1)\ny = Item(size=5)\n$Item.big = $Item.size > 3\nn = Item.filter(i -> i.big).length\no = {item: x}\ns = o.item.size",
            targets: &[
                ("x.size", NUMBERS),
                ("y.size", NUMBERS),
                ("o.item", &[&["x", "y"], &["y", "x", "y"]]),
            ],
            values: &["n", "x.big", "s", "0 - s", "o.item", "s ?? n"],
            after: &["x.size = 9", "[x.big, y.big, n, s]", "why n"],
        },
        Model {
            source: "log = []\na = 1\nb = 1\nif a > 1: log.push(a)\nc = log.length",
            targets: &[("a", NUMBERS), ("b", NUMBERS)],
            values: &["c", "b - c", "log"],
            after: &["a = 5", "[a, b, c, log]"],
        },
        Model {
            source: "a = 1\nb = a.value + 1\nc = b\nif c == 4: b = 0",
            targets: &[("a", NUMBERS), ("b", NUMBERS), ("c", NUMBERS)],
            values: &["c", "b", "a - c", "c == b"],
            after: &["a = 7", "[a, b, c]", "b = 3", "[a, b, c]"],
        },
    ];
    let mut searched = 0;
    let mut answered = 0;
    let mut check =
        |model: &Model, word: &str, targets: &[&str], domains: &[&[&str]], value: &str| {
            let found = assert_unrolled(model.source, word, targets, domains, value, model.after);
            searched += 1;
            answered += usize::from(found.is_ok());
        };
    for model in &MODELS {
        for (index, value) in model.values.iter().enumerate() {
            for (target, domains) in model.targets {
                for domain in *domains {
                    for word in WORDS {
                        check(model, word, &[target], &[domain], value);
                    }
                }
            }
            for (first, firsts) in model.targets {
                for (second, seconds) in model.targets {
                    let word = WORDS[index % 2];
                    for (left, right) in firsts.iter().zip(seconds.iter().rev()) {
                        check(model, word, &[first, second], &[left, right], value);
                    }
                }
            }
        }
    }
    assert_eq!((searched, answered), (1384, 683));
}

#[test]
fn a_choice_gives_what_max_by_and_min_by_with_suppose_give() {
    let model = "cost = 4\nprice = 7\nprofit = (price - cost) * (100 - price * 2)\nif price == 28: throw \"unlucky\"\n";
    for (word, (query, refused)) in WORDS
        .into_iter()
        .zip(ITEM_QUERIES.into_iter().zip(["-99999", "99999"]))
    {
        for (candidates, value) in [
            ("[9, 12, 28, 35]", "profit"),
            ("[35, 28, 12, 9]", "profit"),
            ("[9, 12, 28, 35]", "0 - profit"),
            ("8..=40", "profit"),
            ("8..=40", "profit % 50"),
            ("8..=40", "Math.abs(profit - 900)"),
            ("[28, 9]", "1"),
        ] {
            let written = format!("{model}{word} price in {candidates}: {value}\n");
            let spelled = format!(
                "{model}def worth(p): try: suppose price = p: return {value} catch: return {refused}\nxs = {candidates}\nprice := xs.{query}(worth)\n"
            );
            for after in [
                "[price, profit]",
                "cost = 10\n[price, profit, price@previous]",
            ] {
                assert_eq!(
                    evaluate(&format!("{written}{after}")),
                    evaluate(&format!("{spelled}{after}")),
                    "{word} {candidates} {value}"
                );
            }
        }
    }
}

#[test]
fn every_combination_spends_one_step_beside_its_assignments() {
    for word in WORDS {
        let spent = |unknowns: &str| steps(&format!("x = 0\ny = 0\n{word} {unknowns}: x"));
        for (fewer, more, each) in [
            ("x in [1, 2, 3]", "x in [1, 2, 3, 4]", 2),
            ("x in [4, 3, 2]", "x in [4, 3, 2, 1]", 2),
            ("x in [1, 2], y in [1]", "x in [1, 2, 3], y in [1]", 3),
            ("x in [1, 2], y in [1, 2]", "x in [1, 2], y in [1, 2, 3]", 6),
        ] {
            assert_eq!(spent(more) - spent(fewer), each, "{word} {more}");
        }
        assert_eq!(spent("x in [1, 2, 3]"), spent("x in [3, 1, 2]"));
    }
}

#[test]
fn a_run_compares_at_most_100000_combinations() {
    let run = |unknowns: &str, value: &str| {
        let source = format!(
            "def f(x, y, z):\n    maximize {unknowns}: {value}\n    return [x, y, z]\nf(0, 0, 0)"
        );
        chosen(&mut Runtime::new(), &source)
    };
    assert_eq!(
        run("x in 1..=1000, y in 1..=100", "x * y"),
        Ok(json!([1000, 100, 0]))
    );
    let bounded = Err((
        ErrorKind::Type,
        "maximize tries at most 100000 combinations".to_string(),
    ));
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(50));
    for (unknowns, expected) in [
        ("x in (1..=100000).concat([0])", bounded.clone()),
        ("x in 1..=1000, y in 1..=101", bounded.clone()),
        (
            "x in 1..=60000, y in 1..=60000, z in 1..=60000",
            bounded.clone(),
        ),
        (
            "x in 1..=1000, y in 1..=1000, z in []",
            Err((
                ErrorKind::Type,
                "maximize found no values for x, y, z".to_string(),
            )),
        ),
        (
            "z in null, x in 1..=100000, y in 1..=2",
            Err((
                ErrorKind::Type,
                "maximize found no values for z, x, y".to_string(),
            )),
        ),
    ] {
        assert_eq!(
            chosen(
                &mut runtime,
                &format!("x = 0\ny = 0\nz = 0\nmaximize {unknowns}: missing")
            ),
            expected,
            "{unknowns}"
        );
    }
    assert_eq!(
        failure("x = 0\nminimize x in (1..=100000).concat([0]): x"),
        (
            ErrorKind::Type,
            "minimize tries at most 100000 combinations".to_string()
        )
    );
}

#[test]
fn failed_headers_are_remembered_so_nested_ones_parse_quickly() {
    on_a_large_stack(|| {
        let mut domain = "[1]".to_string();
        for _ in 0..20 {
            domain = format!("(v => {{ maximize x in {domain}; return [1] }})(0)");
        }
        let started = Instant::now();
        assert_eq!(
            optimize_nodes(&format!("maximize x in {domain}\nminimize y in [1]: y")),
            1
        );
        assert_eq!(
            syntax_error(&format!(
                "maximize x in {domain}\nminimize y in [1]: y\nz = )"
            )),
            ("Unexpected ')'".to_string(), 3, 6)
        );
        assert!(started.elapsed() < Duration::from_secs(20));
    });
}

struct Workspace(PathBuf);

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-maximize-statements-{label}-{}",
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
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn files_graphs_and_repl_sessions_choose() {
    let workspace = Workspace::new("files");
    let model = "cost = 4\nprice = 7\nprofit = price * (20 - price) - cost\n";
    for (choosing, assigning) in [
        ("maximize price in [5, 9, 12]: profit", "price := 9"),
        (
            "minimize price in [5, 9], cost in [1, 2]: profit",
            "price := 5\ncost := 2",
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
            let chosen = workspace.run(&format!("{model}{choosing}\nprofit"), options);
            let assigned = workspace.run(&format!("{model}{assigning}\nprofit"), options);
            assert!(chosen.status.success(), "{options:?} {chosen:?}");
            assert_eq!(chosen, assigned, "{options:?}");
        }
    }
    let graph = workspace.run(
        &format!("{model}{{ cost maximize price in [5, 9]: profit }}"),
        &["--graph"],
    );
    assert!(
        stdout_of(&graph).contains("maximize price in [5,9]:profit"),
        "{graph:?}"
    );
    let unknown = workspace.run(
        &format!("{model}maximize price in [5, null]: price"),
        &["--error-format", "json"],
    );
    assert_eq!(unknown.status.code(), Some(1));
    let stderr = String::from_utf8(unknown.stderr).unwrap();
    assert!(stderr.contains("price is not comparable"), "{stderr}");
    let session = "x = 0\ny = x * 2\nmaximize x in [1, 3, 2]: y\ny\nif y > 9:\n    minimize x in [2, 1]: y\n\nx = 5\nx\nminimize x in []: y\nx\nmaximize x in [1, 2]:\n    x\n\nx\nmaximize = 7\nmaximize\n.undo\n.undo\nminimize x in [3]: 1\n.undo\nx\n.exit\n";
    for (options, expected) in [
        (
            &["--plain"][..],
            "0\n0\n3\n6\nnull\n5\n1\n1\n1\n7\n7\nUndid 'maximize = 7'.\nUndid 'x = 5'.\n3\nUndid 'minimize x in [3]: 1'.\n3\n",
        ),
        (
            &["--plain", "--json"][..],
            "0.0\n0.0\n3.0\n6.0\nnull\n5.0\n1.0\n1.0\n1.0\n7.0\n7.0\nUndid 'maximize = 7'.\nUndid 'x = 5'.\n3.0\nUndid 'minimize x in [3]: 1'.\n3.0\n",
        ),
    ] {
        for newline in ["\n", "\r\n"] {
            let output = workspace.session(options, &session.replace('\n', newline));
            assert!(output.status.success(), "{options:?} {output:?}");
            let stdout = stdout_of(&output);
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert_eq!(
                stderr.lines().collect::<Vec<_>>(),
                [
                    "TypeError: minimize found no value for x (line 1, column 1)",
                    "SyntaxError: Unexpected end of line (line 2, column 5)",
                ],
                "{options:?}"
            );
        }
    }
}

#[test]
fn a_saved_session_replays_its_choices() {
    let workspace = Workspace::new("saved");
    let inputs = [
        "class Cup",
        "Cup(size=2)",
        "Cup(size=2)",
        "def double(v) => v * 2",
        "x = 0",
        "y = 0",
        "z = 0",
        "solve x in [1, 2, 3]: x > 1",
        "maximize y in [4, 6, 5]: y - x",
        "minimize z in [9, 7, 8]: z + y",
        "same = all equal c in Cup: c.size",
        "up = all consecutive a, b in [x, y, z]: b > a",
        "rows = double(1; 2)",
    ];
    let query = "[x, y, z, same, up, rows]";
    let saving = workspace.session(
        &["--plain"],
        &format!("{}\n{query}\n.save saved.nuc\n", inputs.join("\n")),
    );
    assert!(saving.status.success(), "{saving:?}");
    let expected = "2,6,7,true,true,2,4";
    let stdout = stdout_of(&saving);
    let mut last = stdout.lines().rev();
    assert_eq!(last.next(), Some("Saved 13 inputs to saved.nuc."));
    assert_eq!(last.next(), Some(expected));
    let saved = std::fs::read_to_string(workspace.0.join("saved.nuc")).unwrap();
    assert_eq!(saved, format!("{}\n", inputs.join("\n")));
    let loaded = workspace.session(&["--plain"], &format!(".load saved.nuc\n{query}\n"));
    assert_eq!(stdout_of(&loaded).lines().next_back(), Some(expected));
    let run = workspace.run(&format!("{saved}{query}\n"), &[]);
    assert_eq!(stdout_of(&run).trim_end(), expected);
}

#[test]
fn the_synthesized_records_choose_and_return() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.252.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.into_iter().enumerate() {
        assert_eq!(record.id, format!("synth-252-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(optimize_nodes(&record.code) > 0, "{}", record.id);
        assert!(
            parse(&control(&record.code)).is_err(),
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

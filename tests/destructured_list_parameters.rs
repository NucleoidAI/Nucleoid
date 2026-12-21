mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::Arc;

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{
    Expr, Function, FunctionBody, ListPattern, Stmt, parse, parse_expression, parse_program,
};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid lists the neighbors of grid cells with a destructured list parameter",
    "Nucleoid binds the names of a destructured list parameter as locals of each call",
    "Nucleoid applies a destructured list parameter in a class level rule and rolls back a failed statement",
];
const REFERENCE_TITLE: &str = "Nucleoid adds fractions with destructured list parameters";
const README_TITLE: &str = "Destructured list parameters score a league table";
const EXAMPLES_TITLE: &str = "Destructured list parameters multiply complex numbers";

struct Counterpart {
    title: &'static str,
    spelling: &'static str,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        spelling: "cells = [[1, 1]]\naround = cells.flatMap(p -> { r, c = p; return [[r - 1, c], [r + 1, c], [r, c - 1], [r, c + 1]] })\nassert: around, [[0, 1], [2, 1], [1, 0], [1, 2]]\ncells.push([3, 0])\naround",
        before: 104,
        after: 99,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        spelling: "home = \"Lions\"\nfunction points(s, win) { h, a = s; return h > a ? win : +(h == a) }\nassert: [points([2, 1], 3), points(\"10\", 2), points([1, 1]), points([0, 2])], [3, 2, 1, 0]\nhome",
        before: 84,
        after: 80,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        spelling: "class Room\ndef check(x):\n    if x <= 0: throw \"backwards\"\n    return x\n$Room.booked = $Room.slots.sum(s -> check(s[1] - s[0]))\nr = Room(slots=[[9, 11], [13, 14]])\ntry: r.slots.push([16, 15]) catch: assert: [error, r.booked], [\"backwards\", 3]\nr.slots.push([15, 17])\n[r.booked, Room(slots=[[8, 12]]).booked]",
        before: 135,
        after: 128,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        spelling: "cups = [[1, 2], [1, 3]]\ntotal = cups.reduce((p, q) -> { a, b = p; c, d = q; return [a * d + c * b, b * d] })\nassert: total, [5, 6]\ncups.push([1, 4])\ntotal",
        before: 80,
        after: 73,
    },
    Counterpart {
        title: README_TITLE,
        spelling: "scores = [[2, 1], [0, 0], [3, 1]]\npoints = scores.sum(s -> { h, a = s; return h > a ? 3 : h == a })\nassert: points, 7\nscores.push([1, 1])\npoints",
        before: 68,
        after: 63,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        spelling: "function times(p, q) { a, b = p; c, d = q; return [a * c - b * d, a * d + b * c] }\ni = [0, 1]\nassert: times(i, i), [-1, 0]\ntimes([1, 2], [3, 4])",
        before: 78,
        after: 72,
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

fn documents() -> [(&'static str, Vec<common::Case>); 4] {
    [
        ("spec", common::cases(include_str!("../nucleoid.spec.md"))),
        ("reference", common::cases(include_str!("reference.md"))),
        (
            "readme",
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
        .chain([REFERENCE_TITLE, README_TITLE, EXAMPLES_TITLE])
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn patterns_written(source: &str) -> usize {
    assert!(!source.contains("ListPattern"), "{source}");
    format!("{:?}", tree(source))
        .matches("ListPattern {")
        .count()
}

fn lexer_tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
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

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    json_of(&runtime, &value)
}

fn same_run(written: &str, spelled: &str) -> serde_json::Value {
    assert!(patterns_written(written) > 0, "{written}");
    assert_eq!(patterns_written(spelled), 0, "{spelled}");
    let result = outcome(written);
    assert_eq!(result, outcome(spelled), "{written}");
    result.unwrap_or_else(|error| panic!("{written}: {error}"))
}

fn dependency_set(runtime: &Runtime, name: &str) -> Vec<String> {
    let mut names: Vec<String> = runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap_or_else(|| panic!("{name} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .collect();
    names.sort();
    names
}

fn functions(statements: &[Stmt]) -> Vec<Arc<Function>> {
    let mut found = Vec::new();
    for statement in statements {
        match statement {
            Stmt::Assign {
                value: Expr::Function(function),
                ..
            }
            | Stmt::Expression(Expr::Function(function))
            | Stmt::Function(function) => found.push(function.clone()),
            Stmt::Class(class) => found.extend(class.methods.iter().cloned()),
            _ => {}
        }
    }
    found
}

fn patterns_of(function: &Function) -> (&[ListPattern], &FunctionBody) {
    let FunctionBody::Expression(expression) = &function.body else {
        return (&[], &function.body);
    };
    match expression.as_ref() {
        Expr::Destructured { patterns, body } => (patterns.as_slice(), body.as_ref()),
        _ => (&[], &function.body),
    }
}

fn only_function(source: &str) -> Arc<Function> {
    let found = functions(&tree(source));
    let [function] = found.as_slice() else {
        panic!("{source} declares one function");
    };
    function.clone()
}

fn syntax_errors(forms: &[(&str, &str, usize, usize)]) -> Vec<String> {
    let mut mismatches = Vec::new();
    for &(source, message, line, column) in forms {
        match Runtime::check(source) {
            Ok(()) => mismatches.push(format!("{source:?} parses")),
            Err(error) => {
                let found = (error.kind(), error.message().to_string(), error.position());
                let expected = (
                    ErrorKind::Syntax,
                    message.to_string(),
                    Some(Position::new(line, column)),
                );
                if found != expected {
                    mismatches.push(format!("{source:?}: {found:?}"));
                }
            }
        }
    }
    mismatches
}

#[test]
fn only_the_new_cases_write_list_patterns_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut patterns = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let found = patterns_written(&case.source);
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(found > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        patterns += found;
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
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
    assert_eq!(written, 6);
    assert_eq!(patterns, 8);
    assert_eq!(assertions, 6);
    assert_eq!(cases, 1747);
    for (source, count) in [
        ("f = [a, b] -> a", 1),
        ("f = ([a, b], [c, d]) -> a", 2),
        ("x = [a, b]", 0),
        ("f([a, b])", 0),
        ("f = (p) -> p[0]", 0),
        ("`${[[1, 2]].map([a, b] -> a)}`", 1),
        ("def f([a, b]) => a", 1),
        ("class P:\n    def m([a, b]) => a", 1),
    ] {
        assert_eq!(patterns_written(source), count, "{source}");
    }
}

#[test]
fn every_new_case_runs_as_its_accepted_counterpart() {
    let documents = documents();
    for counterpart in &COUNTERPARTS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == counterpart.title)
            .unwrap_or_else(|| panic!("{} is in its document", counterpart.title));
        assert!(patterns_written(&case.source) > 0, "{}", counterpart.title);
        assert_eq!(
            patterns_written(counterpart.spelling),
            0,
            "{}",
            counterpart.title
        );
        assert_eq!(
            lexer_tokens(&case.source),
            counterpart.after,
            "{}",
            counterpart.title
        );
        assert_eq!(
            lexer_tokens(counterpart.spelling),
            counterpart.before,
            "{}",
            counterpart.title
        );
        assert!(
            counterpart.after < counterpart.before,
            "{}",
            counterpart.title
        );
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            assertions,
            common::assertions::protected_assertions(&tree(counterpart.spelling)),
            "{}",
            counterpart.title
        );
        let spelled = common::Case {
            title: counterpart.title.to_string(),
            source: counterpart.spelling.to_string(),
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions.len()),
            run_checked(&spelled, assertions.len()),
            "{}",
            counterpart.title
        );
    }
}

#[test]
fn the_new_cases_stand_after_nuc_180_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid applies a multi-axis subscript in a class level rule and rolls back a failed statement",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid reads a column that a function parameter chooses with a multi-axis subscript",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Multi-axis subscripts read the down words of a crossword",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Multi-axis subscripts cut a picture into tiles",
            "Counting quantifiers keep every room within its beds",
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
        .split_once("### Destructured list parameters\n\n```\n")
        .expect("the language reference documents destructured list parameters");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[26,24]"));
    for line in [
        "[a, b] => a - b                        list pattern: a = argument[0], b = argument[1] (NUC 182)",
        "def name([a, b], c) => expression      list pattern beside other parameters (NUC 182)",
        "[destructured list parameters](../nucleoid.spec.md#destructured-list-parameters)",
        "Parenthesized scalar defaults, final rest parameters and destructured list parameters are specified separately below.",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let rest = reference.find("\n### Final rest parameters\n").unwrap();
    let patterns = reference
        .find("\n### Destructured list parameters\n")
        .unwrap();
    let bare = reference
        .find("\n### Bare multiple parameter named arrows\n")
        .unwrap();
    assert!(rest < patterns && patterns < bare);
    assert!(include_str!("../FEATURES.md").contains("[NUC 182](docs/nuc-0182.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 182](nuc-0182.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let rest = specification.find("\n## Final rest parameters\n").unwrap();
    let initializing = specification
        .find("\n## Initializing constructor parameters\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Destructured list parameters\n")
        .expect("the specification states destructured list parameters");
    assert!(rest < before.len() && before.len() < initializing);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/destructured_list_parameters.rs`"));
    assert!(contract.contains("[NUC 182](docs/nuc-0182.md)"));
}

#[test]
fn every_form_binds_the_items_that_its_index_spelling_reads() {
    for (written, spelled, expected) in [
        (
            "f = [a, b] -> a * 10 - b\n[f([5, 2]), f([1, 4])]",
            "f = p -> p[0] * 10 - p[1]\n[f([5, 2]), f([1, 4])]",
            json!([48, 6]),
        ),
        (
            "f = [a, b] => a * 10 - b\nf([5, 2])",
            "f = p => p[0] * 10 - p[1]\nf([5, 2])",
            json!(48),
        ),
        (
            "f = ([a, b]) -> a * 10 - b\nf([5, 2])",
            "f = (p) -> p[0] * 10 - p[1]\nf([5, 2])",
            json!(48),
        ),
        (
            "f = ([a, b], c) -> a * c - b\n[f([5, 2], 3), f([1, 4], 2)]",
            "f = (p, c) -> p[0] * c - p[1]\n[f([5, 2], 3), f([1, 4], 2)]",
            json!([13, -2]),
        ),
        (
            "f = (c, [a, b]) -> a * c - b\nf(3, [5, 2])",
            "f = (c, p) -> p[0] * c - p[1]\nf(3, [5, 2])",
            json!(13),
        ),
        (
            "f = ([a, b], [c, d]) -> a * d - b * c\nf([1, 2], [3, 4])",
            "f = (p, q) -> p[0] * q[1] - p[1] * q[0]\nf([1, 2], [3, 4])",
            json!(-2),
        ),
        (
            "f = [a, b, c] -> a * b - c\nf([2, 3, 4])",
            "f = p -> p[0] * p[1] - p[2]\nf([2, 3, 4])",
            json!(2),
        ),
        (
            "f = [a] -> a * 2\nf([7])",
            "f = p -> p[0] * 2\nf([7])",
            json!(14),
        ),
        (
            "f = function ([a, b]) { return b - a }\nf([3, 10])",
            "f = function (p) { return p[1] - p[0] }\nf([3, 10])",
            json!(7),
        ),
        (
            "def f([a, b]) => b - a\nf([3, 10])",
            "def f(p) => p[1] - p[0]\nf([3, 10])",
            json!(7),
        ),
        (
            "def f([a, b]):\n    c = b - a\n    return c * 2\n[f([3, 10]), c]",
            "def f(p):\n    c = p[1] - p[0]\n    return c * 2\n[f([3, 10]), c]",
            json!([14, 7]),
        ),
        (
            "function f([a, b]) { return b - a }\nf([3, 10])",
            "function f(p) { return p[1] - p[0] }\nf([3, 10])",
            json!(7),
        ),
        (
            "class P:\n    def m([a, b]) => b - a\nP().m([3, 10])",
            "class P:\n    def m(p) => p[1] - p[0]\nP().m([3, 10])",
            json!(7),
        ),
        (
            "class P:\n    def init(self, k):\n        self.k = k\n    def m(self, [a, b]) => b - a + self.k\nP(100).m([3, 10])",
            "class P:\n    def init(self, k):\n        self.k = k\n    def m(self, p) => p[1] - p[0] + self.k\nP(100).m([3, 10])",
            json!(107),
        ),
        (
            "f = ([a, b], ...rest) -> a - b + rest.length\nf([5, 2], 7, 8)",
            "f = (p, ...rest) -> p[0] - p[1] + rest.length\nf([5, 2], 7, 8)",
            json!(5),
        ),
        (
            "f = ([a, b], c = 10) -> (a - b) * c\n[f([5, 2]), f([5, 2], 2)]",
            "f = (p, c = 10) -> (p[0] - p[1]) * c\n[f([5, 2]), f([5, 2], 2)]",
            json!([30, 6]),
        ),
        (
            "f = (c: int, [a, b]) -> (a - b) * c\nf(3, [5, 2])",
            "f = (c: int, p) -> (p[0] - p[1]) * c\nf(3, [5, 2])",
            json!(9),
        ),
        (
            "f = [a, b] -> { c = a * b; return c - a }\n[f([3, 4]), c]",
            "f = p -> { c = p[0] * p[1]; return c - p[0] }\n[f([3, 4]), c]",
            json!([9, 12]),
        ),
        (
            "f = [a, b] -> `${b}/${a}`\nf([1, 2])",
            "f = p -> `${p[1]}/${p[0]}`\nf([1, 2])",
            json!("2/1"),
        ),
        (
            "[[1, 2], [3, 4]].reduce(([a, b], [c, d]) -> [a * c, b - d])",
            "[[1, 2], [3, 4]].reduce((p, q) -> [p[0] * q[0], p[1] - q[1]])",
            json!([3, -2]),
        ),
        (
            "[[1, 2], [3, 4]].zip([10, 20], ([a, b], w) -> a * w - b)",
            "[[1, 2], [3, 4]].zip([10, 20], (p, w) -> p[0] * w - p[1])",
            json!([8, 56]),
        ),
        (
            "[[2, 9], [1, 5]].sort(([a, b], [c, d]) -> a - c)",
            "[[2, 9], [1, 5]].sort((p, q) -> p[0] - q[0])",
            json!([[1, 5], [2, 9]]),
        ),
        (
            "([a, b] -> b - a)([3, 10])",
            "(p -> p[1] - p[0])([3, 10])",
            json!(7),
        ),
        (
            "[[a, b] -> b - a][0]([3, 10])",
            "[p -> p[1] - p[0]][0]([3, 10])",
            json!(7),
        ),
        (
            "f = [\n    a,\n    b\n] -> b - a\nf([3, 10])",
            "f = p -> p[1] - p[0]\nf([3, 10])",
            json!(7),
        ),
        (
            "f = [ a , b ] -> b - a\nf([3, 10])",
            "f = p -> p[1] - p[0]\nf([3, 10])",
            json!(7),
        ),
        (
            "f = [value, error] -> [error, value]\nf([1, 2])",
            "f = p -> [p[1], p[0]]\nf([1, 2])",
            json!([2, 1]),
        ),
        (
            "f = [is, every] -> every - is\nf([1, 3])",
            "f = p -> p[1] - p[0]\nf([1, 3])",
            json!(2),
        ),
        (
            "f = ([a, b],) -> a * 10 - b\nf([5, 2])",
            "f = (p,) -> p[0] * 10 - p[1]\nf([5, 2])",
            json!(48),
        ),
        (
            "class P:\n    function m([a, b]) { return b - a }\nP().m([3, 10])",
            "class P:\n    function m(p) { return p[1] - p[0] }\nP().m([3, 10])",
            json!(7),
        ),
        (
            "class P:\n    def __init__([a, b]) => b - a\nP().__init__([3, 10])",
            "class P:\n    def __init__(p) => p[1] - p[0]\nP().__init__([3, 10])",
            json!(7),
        ),
        (
            "f = true ? [a, b] -> a : [a, b] -> b\nf([1, 2])",
            "f = true ? p -> p[0] : p -> p[1]\nf([1, 2])",
            json!(1),
        ),
        (
            "o = {g: [a, b] -> a - b}\no.g([5, 2])",
            "o = {g: p -> p[0] - p[1]}\no.g([5, 2])",
            json!(3),
        ),
        (
            "def mk():\n    return [a, b] -> a - b\nmk()([5, 2])",
            "def mk():\n    return p -> p[0] - p[1]\nmk()([5, 2])",
            json!(3),
        ),
        (
            "class Box\nb = Box(f=[a, b] -> a - b)\nb.f([5, 2])",
            "class Box\nb = Box(f=p -> p[0] - p[1])\nb.f([5, 2])",
            json!(3),
        ),
    ] {
        assert_eq!(same_run(written, spelled), expected, "{written}");
    }
}

#[test]
fn a_pattern_is_a_hidden_parameter_and_a_wrapped_body() {
    let function = only_function("f = ([a, b], c, [d]) -> a + c + d");
    let names: Vec<&str> = function
        .parameters
        .iter()
        .map(|parameter| parameter.name.as_str())
        .collect();
    assert_eq!(names, ["[0]", "c", "[2]"]);
    assert!(function.parameters.iter().all(|parameter| {
        parameter.type_name.is_none() && parameter.default.is_none() && !parameter.rest
    }));
    let (patterns, body) = patterns_of(&function);
    let read: Vec<(usize, Vec<&str>)> = patterns
        .iter()
        .map(|pattern| {
            (
                pattern.parameter,
                pattern.names.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(read, [(0, vec!["a", "b"]), (2, vec!["d"])]);
    assert!(matches!(body, FunctionBody::Expression(_)));
    assert_eq!(patterns[0].to_string(), "[a,b]");
    assert_eq!(
        only_function("f = [a, b] -> a"),
        only_function("f = ([a, b]) -> a")
    );
    let block = only_function("def f([a, b]):\n    return a");
    assert!(matches!(patterns_of(&block).1, FunctionBody::Block(_)));
    assert_eq!(block, only_function("def f([a, b]) => a"));
    let plain = only_function("f = (p) -> p[0]");
    assert!(patterns_of(&plain).0.is_empty());
    assert!(matches!(plain.body, FunctionBody::Expression(_)));
}

struct Signature {
    written: &'static str,
    spelled: &'static str,
    reads: [&'static str; 4],
}

const SIGNATURES: [Signature; 14] = [
    Signature {
        written: "[a]",
        spelled: "q",
        reads: ["q[0]", "b", "c", "d"],
    },
    Signature {
        written: "[a, b]",
        spelled: "q",
        reads: ["q[0]", "q[1]", "c", "d"],
    },
    Signature {
        written: "[a, b, c]",
        spelled: "q",
        reads: ["q[0]", "q[1]", "q[2]", "d"],
    },
    Signature {
        written: "[a, b, c, d]",
        spelled: "q",
        reads: ["q[0]", "q[1]", "q[2]", "q[3]"],
    },
    Signature {
        written: "([a, b])",
        spelled: "(q)",
        reads: ["q[0]", "q[1]", "c", "d"],
    },
    Signature {
        written: "([a, b], c)",
        spelled: "(q, c)",
        reads: ["q[0]", "q[1]", "c", "d"],
    },
    Signature {
        written: "(c, [a, b])",
        spelled: "(c, q)",
        reads: ["q[0]", "q[1]", "c", "d"],
    },
    Signature {
        written: "([a], [b, c])",
        spelled: "(q, s)",
        reads: ["q[0]", "s[0]", "s[1]", "d"],
    },
    Signature {
        written: "(c: int, [a, b])",
        spelled: "(c: int, q)",
        reads: ["q[0]", "q[1]", "c", "d"],
    },
    Signature {
        written: "([a, b], c = 1)",
        spelled: "(q, c = 1)",
        reads: ["q[0]", "q[1]", "c", "d"],
    },
    Signature {
        written: "([a, b], ...c)",
        spelled: "(q, ...c)",
        reads: ["q[0]", "q[1]", "c", "d"],
    },
    Signature {
        written: "([a, b],)",
        spelled: "(q,)",
        reads: ["q[0]", "q[1]", "c", "d"],
    },
    Signature {
        written: "( [ a , b ] , c )",
        spelled: "(q, c)",
        reads: ["q[0]", "q[1]", "c", "d"],
    },
    Signature {
        written: "([\n    a,\n    b\n], c)",
        spelled: "(q, c)",
        reads: ["q[0]", "q[1]", "c", "d"],
    },
];

const BODIES: [&str; 5] = [
    "A0",
    "A0 * 10 - A1",
    "[A1, A0, A2, A3]",
    "A0 > A1 ? A0 : A2",
    "`${A0}-${A1}`",
];

const WRAPPERS: [(&str, bool); 21] = [
    ("f = SIG => BODY\nr = f([5, 2], 3)\nr", true),
    ("r = [[5, 2], [1, 4]].map(SIG -> BODY)\nr", true),
    ("r = [[5, 2], [1, 4]].reduce(SIG -> BODY)\nr", true),
    (
        "f = function PSIG { return BODY }\nr = f([5, 2], 3)\nr",
        true,
    ),
    ("def gPSIG => BODY\nr = g([5, 2], 3)\nr", true),
    ("def gPSIG:\n    return BODY\nr = g([5, 2], 3)\nr", true),
    ("function gPSIG { return BODY }\nr = g([5, 2], 3)\nr", true),
    (
        "class M:\n    def gPSIG => BODY\nr = M().g([5, 2], 3)\nr",
        true,
    ),
    (
        "class M:\n    def g(self, INNER) => BODY\nr = M().g([5, 2], 3)\nr",
        true,
    ),
    ("r = `${[[5, 2], [1, 4]].map(SIG -> BODY)}`\nr", true),
    (
        "class Seg\n$Seg.v = $Seg.ends.map(SIG -> BODY)\nr = Seg(ends=[[5, 2], [1, 4]]).v\nr",
        true,
    ),
    (
        "f = SIG -> { e = BODY; return e }\nr = f([5, 2], 3)\nr",
        true,
    ),
    ("r = [SIG -> BODY][0]([5, 2], 3)\nr", true),
    ("r = {g: SIG -> BODY}.g([5, 2], 3)\nr", true),
    ("f = true ? SIG -> BODY : null\nr = f([5, 2], 3)\nr", true),
    ("r = [[5, 2]].map(SIG -> BODY).length\nr", true),
    ("r = (SIG -> BODY)([5, 2], 3)\nr", false),
    ("r = (function PSIG { return BODY })([5, 2], 3)\nr", false),
    ("r = (SIG -> { e = BODY; return e })([5, 2], 3)\nr", false),
    ("r = (true ? SIG -> BODY : null)([5, 2], 3)\nr", false),
    (
        "r = 0\nif [[5, 2]].map(SIG -> BODY).length > 0: r = 1\nr",
        false,
    ),
];

fn parenthesized(signature: &str) -> String {
    if signature.starts_with('(') {
        signature.to_string()
    } else {
        format!("({signature})")
    }
}

fn inner(signature: &str) -> &str {
    signature
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(signature)
}

fn program(wrapper: &str, signature: &str, body: &str) -> String {
    wrapper
        .replace("PSIG", &parenthesized(signature))
        .replace("SIG", signature)
        .replace("INNER", inner(signature))
        .replace("BODY", body)
}

fn fill(body: &str, reads: [&str; 4]) -> String {
    let mut filled = body.to_string();
    for (index, read) in reads.iter().enumerate() {
        filled = filled.replace(&format!("A{index}"), read);
    }
    filled
}

fn settled(source: &str) -> Result<String, String> {
    match outcome(source) {
        Ok(value) => Ok(value.to_string()),
        Err(error) => Err(match error.find(" (line ") {
            Some(at) => error[..at].to_string(),
            None => error,
        }),
    }
}

fn rendered_program(statements: &[Stmt]) -> String {
    statements
        .iter()
        .map(generate)
        .collect::<Vec<String>>()
        .join("\n")
}

#[test]
fn every_pattern_reads_back_and_runs_as_its_index_spelling() {
    let mut covered = 0;
    let mut patterns = 0;
    let mut read_back = 0;
    let mut ran = 0;
    let mut settled_by_binding = 0;
    let mut failures = Vec::new();
    for signature in &SIGNATURES {
        for body in BODIES {
            for (wrapper, reads_back) in WRAPPERS {
                if body.contains('`') && wrapper.contains('`') {
                    continue;
                }
                let written = program(
                    wrapper,
                    signature.written,
                    &fill(body, ["a", "b", "c", "d"]),
                );
                let spelled = program(wrapper, signature.spelled, &fill(body, signature.reads));
                let statements = match parse(&written) {
                    Ok(statements) => statements,
                    Err(error) => {
                        failures.push(format!("{written:?}: {error}"));
                        continue;
                    }
                };
                patterns += patterns_written(&written);
                assert_eq!(patterns_written(&spelled), 0, "{spelled}");
                let result = settled(&written);
                if settled(&spelled) != result {
                    let unread_null_argument = signature.written == "([a], [b, c])"
                        && body == "A0"
                        && result == Ok("null".to_string());
                    if unread_null_argument {
                        settled_by_binding += 1;
                    } else {
                        failures.push(format!("{written:?} differs from {spelled:?}"));
                    }
                }
                if reads_back {
                    let rendered = rendered_program(&statements);
                    match parse(&rendered) {
                        Ok(read) if read == statements => {}
                        other => {
                            failures.push(format!("{written:?} renders {rendered:?}: {other:?}"));
                            continue;
                        }
                    }
                    if settled(&rendered) != result {
                        failures.push(format!("{written:?} runs differently as {rendered:?}"));
                    }
                    read_back += 1;
                }
                ran += usize::from(result.is_ok());
                covered += 1;
            }
        }
    }
    assert!(failures.is_empty(), "{}\n{failures:#?}", failures.len());
    assert_eq!(covered, 14 * 104);
    assert_eq!(patterns, 15 * 104);
    assert_eq!(read_back, 14 * 79);
    assert_eq!(settled_by_binding, 4);
    assert!(ran > covered / 2, "{ran} of {covered}");
}

#[test]
fn every_rendering_reads_back_as_the_same_tree() {
    for source in [
        "f = [a, b] -> a - b",
        "f = ([a, b], c) -> a * c - b",
        "f = (c, [a, b], ...rest) -> a",
        "f = ([a, b], c = 1) -> a",
        "f = ([a, b], [c, d]) -> a * d - b * c",
        "f = function ([a, b]) { return a - b }",
        "f = [a, b] -> { c = a; return c }",
        "def f([a, b]) => a - b",
        "def f([a, b]):\n    c = a + b\n    return c",
        "function f([a, b], c) { return a }",
        "class P:\n    def m([a, b]) => a * b",
        "x = [[1, 2]].map([a, b] -> a * 10 + b)",
        "r = [9, ([a, b]) -> a][1]([1, 2])",
    ] {
        for statement in tree(source) {
            let rendered = generate(&statement);
            assert!(!rendered.contains("[0]"), "{source}: {rendered}");
            assert_eq!(tree(&rendered), vec![statement], "{source}: {rendered}");
        }
    }
    assert_eq!(
        generate(&tree("f = ([a, b]) -> a - b")[0]),
        "f=([a,b])=>a-b"
    );
    assert_eq!(
        generate(&tree("def f([a, b], c) => a")[0]),
        "def f([a,b],c):\n    return a"
    );
    assert_eq!(generate(&tree("def f(a, b) => a")[0]), "def f");
    assert_eq!(generate(&tree("f = (a, b) -> a")[0]), "f=function()");
    for (source, rule) in [
        ("r = ([a, b] -> a * 2)([5, 2])", "r = ([a,b])=>a*2([5,2])"),
        ("r = ((a = 1) -> a * 2)(5)", "r = (a=1)=>a*2(5)"),
    ] {
        assert_eq!(
            evaluate(&format!("{source}\n[r, (why r)[0].rule]")),
            json!([10, rule]),
            "{source}"
        );
    }
}

#[test]
fn patterns_after_other_parameters_render_and_bind_where_they_stand() {
    for (source, rule) in [
        ("f = (c, [a, b]) -> a * c - b", "f = (c,[a,b])=>a*c-b"),
        (
            "f = ([a], c, [d, e]) -> a + c + d + e",
            "f = ([a],c,[d,e])=>a+c+d+e",
        ),
        (
            "f = function (c, [a, b], ...rest) { return a }",
            "f = function(c,[a,b],...rest){\n    return a\n}",
        ),
    ] {
        assert_eq!(
            evaluate(&format!("{source}\n(why f)[0].rule")),
            json!(rule),
            "{source}"
        );
    }
    assert_eq!(
        generate(&tree("def f(c, [a, b]) => a")[0]),
        "def f(c,[a,b]):\n    return a"
    );
    let function = only_function("f = (c, [a, b], [d]) -> [a, b, c, d]");
    let names: Vec<&str> = function
        .parameters
        .iter()
        .map(|parameter| parameter.name.as_str())
        .collect();
    assert_eq!(names, ["c", "[1]", "[2]"]);
    let positions: Vec<usize> = patterns_of(&function)
        .0
        .iter()
        .map(|pattern| pattern.parameter)
        .collect();
    assert_eq!(positions, [1, 2]);
    assert_eq!(
        evaluate("f = (c, [a, b], [d]) -> [a, b, c, d]\nf(1, [2, 3], [4])"),
        json!([2, 3, 1, 4])
    );
    assert_eq!(
        evaluate("class P:\n    def m(self, k, [a, b]) => a * k + b\nP().m(10, [1, 2])"),
        json!(12)
    );
}

#[test]
fn the_names_are_locals_of_each_call() {
    assert_eq!(
        evaluate("a = 100\nf = [a, b] -> a + b\n[f([1, 2]), a]"),
        json!([3, 100])
    );
    assert_eq!(
        outcome("f = [a, b] -> a\nf([1, 2])\ntypeof a"),
        Err("ReferenceError: a is not defined (line 3, column 1)".to_string())
    );
    assert_eq!(
        outcome("f = [a, b] -> [1].map(x -> x + a)\nf([1, 2])"),
        Err("ReferenceError: a is not defined (line 2, column 1)".to_string())
    );
    assert_eq!(
        outcome("f = [a, b] -> [x + a for x in [1]]\nf([1, 2])"),
        Err("ReferenceError: a is not defined (line 2, column 1)".to_string())
    );
    assert_eq!(
        evaluate("a = 100\nf = [a, b] -> { a = a + b; return a }\n[f([1, 2]), f([10, 20]), a]"),
        json!([3, 30, 100])
    );
    assert_eq!(
        evaluate(
            "def depth([n, rest]) => rest == null ? n : n + depth(rest)\ndepth([1, [2, [3, null]]])"
        ),
        json!(6)
    );
    assert_eq!(
        evaluate("f = (p) -> p\nf = [f, g] -> f + g\nf([1, 2])"),
        json!(3)
    );
    assert_eq!(
        evaluate("def g(p) => p * 2\nf = [g] -> g\n[f([5]), g(5)]"),
        json!([5, 10])
    );
}

#[test]
fn items_read_as_the_index_spelling_reads_them() {
    let prelude = "class P\nx = P()\ny = P()\nf = ([a, b]) -> [a, b]\ng = (p) -> [p[0], p[1]]\n";
    for argument in [
        "[1, 2]",
        "[1]",
        "[]",
        "[[1, 2], [3]]",
        "\"xy\"",
        "\"x\"",
        "\"\"",
        "{\"0\": 4, \"1\": 5}",
        "{\"1\": 5}",
        "{a: 1}",
        "null",
        "undefined",
        "5",
        "true",
        "P",
        "x",
        "f",
    ] {
        assert_eq!(
            outcome(&format!("{prelude}f({argument})")),
            outcome(&format!("{prelude}g({argument})")),
            "{argument}"
        );
    }
    assert_eq!(
        evaluate(&format!("{prelude}f(P)")),
        json!([{"id": "x"}, {"id": "y"}])
    );
    assert_eq!(evaluate(&format!("{prelude}f()")), json!([null, null]));
    assert_eq!(evaluate(&format!("{prelude}f(\"xy\")")), json!(["x", "y"]));
    assert_eq!(evaluate("f = ([a, b]) -> a\nf([1, 2], 3)"), json!(1));
    assert_eq!(
        evaluate("f = ([a, b]) -> a\n[f(p=[1, 2]), p]"),
        json!([1, [1, 2]])
    );
}

#[test]
fn duplicates_follow_the_parameter_rule_and_rest_names_must_differ() {
    assert_eq!(evaluate("f = ([a, a]) -> a\nf([1, 2])"), json!(2));
    assert_eq!(evaluate("f = ([a, b], a) -> a\nf([1, 2], 3)"), json!(3));
    assert_eq!(evaluate("f = (a, [a, b]) -> a\nf(9, [4, 5])"), json!(4));
    assert_eq!(
        evaluate("f = ([a, b], [b, c]) -> b\nf([1, 2], [3, 4])"),
        json!(3)
    );
    assert_eq!(evaluate("f = (a, a) -> a\nf(1, 2)"), json!(2));
    let mismatches = syntax_errors(&[
        (
            "f = ([a, b], ...a) -> a",
            "Rest parameter 'a' duplicates a fixed parameter",
            1,
            18,
        ),
        (
            "f = ([a, b], c, ...b) -> a",
            "Rest parameter 'b' duplicates a fixed parameter",
            1,
            21,
        ),
        (
            "f = (...rest, [a, b]) -> a",
            "Rest parameter must be last",
            1,
            15,
        ),
    ]);
    assert!(mismatches.is_empty(), "{mismatches:#?}");
    assert_eq!(
        evaluate("f = ([a, b], ...rest) -> [a, b, rest]\nf([1, 2], 3, 4)"),
        json!([1, 2, [3, 4]])
    );
}

#[test]
fn a_name_bound_to_a_null_item_settles_a_stored_declaration_as_a_null_parameter_does() {
    assert_eq!(
        evaluate("rows = [[null, 1]]\nr = rows.map([a, b] -> a)\nr"),
        json!(null)
    );
    assert_eq!(
        evaluate("rows = [[null, 1]]\nr = rows.map((a) -> a)\nr"),
        json!([[null, 1]])
    );
    assert_eq!(
        evaluate("rows = [null]\nr = rows.map((a) -> a)\nr"),
        json!(null)
    );
    assert_eq!(
        evaluate("rows = [[null, 1]]\nr = rows.map(p -> p[0])\nr"),
        json!([null])
    );
    assert_eq!(
        evaluate("rows = [[null, 1]]\nr = rows.map([a, b] -> b)\nr"),
        json!([1])
    );
    assert_eq!(
        evaluate("rows = [[null, 1]]\nrows.map([a, b] -> a)"),
        json!([null])
    );
    assert_eq!(
        evaluate("rows = [[1, 2], null]\nr = rows.map([a, b] -> b)\nr"),
        json!(null)
    );
    assert_eq!(
        evaluate("rows = [[1, 2], null]\nr = rows.map(p -> p[1])\nr"),
        json!(null)
    );
}

#[test]
fn binding_reads_every_item_once_when_the_function_is_called() {
    assert_eq!(
        evaluate("f = [a, b] -> 1\nr = [null].map(f)\nr"),
        json!(null)
    );
    assert_eq!(evaluate("g = p -> 1\nr = [null].map(g)\nr"), json!([1]));
    assert_eq!(evaluate("r = [null].map([a, b] -> 1)\nr"), json!(null));
    assert_eq!(evaluate("r = [null].map(p -> 1)\nr"), json!([1]));
    assert_eq!(evaluate("[null].map([a, b] -> 1)"), json!([1]));
    let mut runtime = Runtime::new();
    runtime
        .run("class P\no = P()\nf = [a, b] -> 7\ng = p -> 7\nh = p -> p[0]\nr = f(o)\ns = g(o)\nc = f(P)\nd = g(P)\ne = h(P)")
        .unwrap();
    assert_eq!(dependency_set(&runtime, "r"), ["f", "o", "o.0", "o.1"]);
    assert_eq!(dependency_set(&runtime, "s"), ["g", "o"]);
    assert_eq!(dependency_set(&runtime, "c"), ["$P", "f"]);
    assert_eq!(dependency_set(&runtime, "d"), ["g"]);
    assert_eq!(dependency_set(&runtime, "e"), ["$P", "h"]);
    let population = "class P\nx = P(n=1)\ny = P(n=2)\n";
    assert_eq!(
        evaluate(&format!(
            "{population}([a, b] -> {{ P.remove(x); return b.n }})(P)"
        )),
        json!(2)
    );
    assert_eq!(
        evaluate(&format!(
            "{population}(p -> {{ P.remove(x); return p[1] }})(P)"
        )),
        json!(null)
    );
    assert_eq!(
        evaluate(&format!(
            "{population}f = [a, b] -> {{ P.remove(x); return [a.n, b.n] }}\nf(P)"
        )),
        json!([null, 2])
    );
    assert_eq!(
        evaluate(&format!(
            "{population}g = p -> {{ P.remove(x); return [p[0].n, p[1]] }}\ng(P)"
        )),
        json!([2, null])
    );
    assert_eq!(
        evaluate(&format!(
            "{population}f = [a, b, c] -> {{ P(n=5); return c }}\nf(P)"
        )),
        json!(null)
    );
    assert_eq!(
        evaluate(&format!(
            "{population}g = p -> {{ P(n=5); return p[2].n }}\ng(P)"
        )),
        json!(5)
    );
    for (written, spelled) in [
        (
            "xs = [1, 2]\nf = [a, b] -> { xs.push(3); return [a, b, xs.length] }\nf(xs)",
            "xs = [1, 2]\nf = p -> { xs.push(3); return [p[0], p[1], xs.length] }\nf(xs)",
        ),
        (
            "xs = [1, 2]\nf = [a, b] -> { xs.pop(); return [a, b, xs.length] }\nf(xs)",
            "xs = [1, 2]\nf = p -> { xs.pop(); return [p[0], p[1], xs.length] }\nf(xs)",
        ),
        (
            "xs = [1, 2]\nf = [a, b] -> { xs = [7, 8]; return [a, b, xs] }\nf(xs)",
            "xs = [1, 2]\nf = p -> { xs = [7, 8]; return [p[0], p[1], xs] }\nf(xs)",
        ),
    ] {
        same_run(written, spelled);
    }
}

#[test]
fn declarations_and_class_level_rules_follow_what_the_call_reads() {
    assert_eq!(
        evaluate("pairs = [[1, 2]]\nr = pairs.map([a, b] -> a * 10 + b)\npairs.push([3, 4])\nr"),
        json!([12, 34])
    );
    assert_eq!(
        evaluate("k = 1\nr = [[1, 2]].map([a, b] -> a + b * k)\nk = 10\nr"),
        json!([21])
    );
    assert_eq!(
        evaluate("def g([a, b]) => a + b\nr = g([3, 4])\ndef g([a, b]) => a * b\nr"),
        json!(12)
    );
    assert_eq!(
        evaluate("f = [a, b] -> a + b\nr = f([3, 4])\nf = [a, b] -> a - b\nr"),
        json!(-1)
    );
    assert_eq!(
        evaluate(
            "o = {\"0\": 1, \"1\": 2}\nr = ([a, b] -> a * 10 + b)(o)\no = {\"0\": 3, \"1\": 4}\nr"
        ),
        json!(34)
    );
    let mut runtime = Runtime::new();
    runtime
        .run("a = 1\nr = [[5, 6]].map([a, b] -> a + b)\nb = 2")
        .unwrap();
    assert_eq!(outcome_in(&mut runtime, "a = 100\nr"), Ok(json!([11])));
    let names = dependency_set(&runtime, "r");
    assert!(!names.contains(&"a".to_string()), "{names:?}");
    assert!(!names.contains(&"b".to_string()), "{names:?}");
    assert_eq!(
        evaluate(
            "class Seg\n$Seg.len = $Seg.ends.map([a, b] -> b - a)\ns = Seg(ends=[[0, 4]])\nfirst := s.len\ns.ends = [[1, 3], [2, 9]]\n[first, s.len]"
        ),
        json!([[4], [2, 7]])
    );
    assert_eq!(
        evaluate(
            "class Seg\n$Seg.len = $Seg.ends.map([a, b] -> b - a + $Seg.offset)\ns = Seg(ends=[[0, 4]], offset=10)\ns.offset = 20\ns.len"
        ),
        json!([24])
    );
    assert_eq!(
        evaluate(
            "pairs = [[1, 2]]\nflag = 0\nif pairs.some([a, b] -> a > b): flag = 1\npairs.push([5, 3])\nflag"
        ),
        json!(1)
    );
    let class = "class P\nx = P(v=10)\n";
    for (written, spelled, expected) in [
        (
            "flag = 0\nif [[1, 2]].some([a, b] -> $P.v > a): flag = 1\nflag",
            "flag = 0\nif [[1, 2]].some(p -> $P.v > p[0]): flag = 1\nflag",
            json!(1),
        ),
        (
            "$P.w = [[1, 2]].map([a, b] -> $P.v + a)\nx.w",
            "$P.w = [[1, 2]].map(p -> $P.v + p[0])\nx.w",
            json!([11]),
        ),
        (
            "r = [[1, 2]].map([a, b] -> $P.v + a)\nr",
            "r = [[1, 2]].map(p -> $P.v + p[0])\nr",
            json!([null]),
        ),
    ] {
        assert_eq!(
            same_run(&format!("{class}{written}"), &format!("{class}{spelled}")),
            expected,
            "{written}"
        );
    }
}

#[test]
fn value_suppose_why_and_rollback_treat_them_as_functions() {
    assert_eq!(
        evaluate("p = [1, 2]\nf = [a, b] -> a + b\nr := f(p)\np.push(9)\np = [5, 5]\nr"),
        json!(3)
    );
    assert_eq!(
        evaluate("p = [1, 2]\nf = [a, b] -> a + b\nr = f(p.value)\np = [5, 5]\nr"),
        json!(3)
    );
    assert_eq!(
        evaluate("f = [a, b] -> a + b\nx = 1\ns = suppose x = 5: f([x, 2])\n[s, x]"),
        json!([7, 1])
    );
    assert_eq!(
        evaluate("p = [5, 2]\nr = [p].map([a, b] -> a - b)\n(why r).map(step -> step.rule)"),
        json!(["r = [p].map(([a,b])=>a-b)", "p = [5,2]"])
    );
    assert_eq!(
        evaluate("f = ([a, b]) -> a - b\n(why f)[0].rule"),
        json!("f = ([a,b])=>a-b")
    );
    assert_eq!(
        evaluate("f = function ([a, b], c) { return a - c }\n(why f)[0].rule"),
        json!("f = function([a,b],c){\n    return a-c\n}")
    );
    assert_eq!(
        evaluate("f = ([a, b], c = 1, ...rest) -> a\n(why f)[0].rule"),
        json!("f = ([a,b],c=1,...rest)=>a")
    );
    assert_eq!(
        evaluate("f = (a, b) -> a - b\n(why f)[0].rule"),
        json!("f = function()")
    );
    assert_eq!(
        evaluate(
            "f = [a, b] -> { if b < 0: throw \"neg\"\n return a }\nxs = [[1, 2]]\nr = xs.map(f)\ntry: xs.push([1, -1]) catch: [error, r, xs.length]"
        ),
        json!(["neg", [1], 1])
    );
    assert_eq!(
        evaluate(
            "def check([a, b]):\n    if b < a: throw \"backwards\"\n    return b - a\nr = 0\ntry: r = check([5, 1]) catch: [error, r]"
        ),
        json!(["backwards", 0])
    );
}

#[test]
fn hidden_names_never_surface() {
    for (source, expected) in [
        (
            "f = ([a, b]) -> a.x\n(why f)[0].rule",
            Ok(json!("f = ([a,b])=>a.x")),
        ),
        (
            "[([a, b]) -> a][0] = 5",
            Err("SyntaxError: Cannot assign to [([a,b])=>a][0] (line 1, column 1)".to_string()),
        ),
        (
            "f = [a, b] -> a()\nf([1, 2])",
            Err("TypeError: a is not a function (line 2, column 1)".to_string()),
        ),
        (
            "f = [a, b] -> [a, b]\ng = f\n(why g).map(step -> step.rule)",
            Ok(json!(["g = f", "f = ([a,b])=>[a,b]"])),
        ),
    ] {
        assert_eq!(outcome(source), expected, "{source}");
    }
    assert_eq!(only_function("f = ([a]) -> a.b").parameters[0].name, "[0]");
    assert_eq!(
        evaluate("xs = [[{b: 1}], [{b: 2}]]\nr = xs.map(([a]) -> a.b)\n[r, (why r)[0].rule]"),
        json!([[1, 2], "r = xs.map(([a])=>a.b)"])
    );
    assert_eq!(
        evaluate("xs = [{b: 1}, {b: 2}]\nr = xs.map(.b)\n[r, (why r)[0].rule]"),
        json!([[1, 2], "r = xs.map(.b)"])
    );
    let mut runtime = Runtime::new();
    let steps = outcome_in(
        &mut runtime,
        "p = [5, 2]\nf = [a, b] -> a - b\nr = f(p)\ns = [p].map(([a, b]) -> b)\n[why r, why s, p |> affects]",
    )
    .unwrap();
    assert!(!steps.to_string().contains("[0]"), "{steps}");
    assert!(steps.to_string().contains("([a,b])=>b"), "{steps}");
}

#[test]
fn excluded_forms_keep_their_accepted_errors() {
    let mismatches = syntax_errors(&[
        (
            "def f({x, y}) => x",
            "Expected a parameter but found '{'",
            1,
            8,
        ),
        (
            "f = ({x, y}) -> x",
            "Expected a parameter but found '{'",
            1,
            7,
        ),
        ("const [a, b] = pair", "Expected ']' but found ','", 1, 9),
        ("(a, b) = pair", "Expected ')' but found ','", 1, 3),
        ("a, *rest = p", "Unexpected ','", 1, 4),
        (
            "for [values]:\n    pass",
            "Expected a name but found '['",
            1,
            6,
        ),
        (
            "class P([a, b])",
            "Expected a parameter but found '['",
            1,
            10,
        ),
        (
            "class P([a, b]):\n    pass",
            "Expected a parameter but found '['",
            1,
            10,
        ),
        ("f = lambda [a, b]: a", "Expected ']' but found ','", 1, 14),
        ("def f [a, b] -> a", "Expected '(' but found '['", 1, 7),
        (
            "for [a, b] in [[1, 2]]:\n    x = a",
            "Expected a name but found '['",
            1,
            6,
        ),
        (
            "suppose [a, b] = [1, 2]: a",
            "Expected ']' but found ','",
            1,
            11,
        ),
        (
            "[a for [a, b] in [[1, 2]]]",
            "Expected a name but found '['",
            1,
            8,
        ),
        (
            "all [a, b] in [[1, 2]]: a",
            "Expected ']' but found ','",
            1,
            7,
        ),
        (
            "class P:\n    def init([a, b]):\n        this.a = a",
            "Expected a parameter but found '['",
            2,
            15,
        ),
        (
            "class P:\n    def __init__(self, [a, b]):\n        self.a = a",
            "Expected a parameter but found keyword 'this'",
            2,
            22,
        ),
        (
            "def f(self, [a, b]) => a + b",
            "Expected a parameter but found keyword 'this'",
            1,
            11,
        ),
        (
            "class P:\n    function init([a, b]) { this.a = a }",
            "Expected a parameter but found '['",
            2,
            20,
        ),
        ("f = [in, b] -> b", "Unexpected keyword 'in'", 1, 8),
        ("g = [[1, 2]]\nf = g[a, b] -> a", "Unexpected '->'", 2, 16),
        (
            "g = [[1, 2]]\nf = g [a, b] -> a",
            "Expected ']' but found ','",
            2,
            9,
        ),
    ]);
    assert!(mismatches.is_empty(), "{mismatches:#?}");
    assert_eq!(
        outcome("pair = [1, 2]\n[a, b] = pair"),
        Err("SyntaxError: Cannot assign to [a,b] (line 2, column 1)".to_string())
    );
}

#[test]
fn malformed_patterns_keep_the_accepted_error_or_report_the_further_one() {
    let kept = [
        ("f = ([]) -> 1", "Expected a parameter but found '['", 1, 7),
        (
            "f = ([a,]) -> a",
            "Expected a parameter but found '['",
            1,
            7,
        ),
        (
            "f = ([a, b,]) -> a",
            "Expected a parameter but found '['",
            1,
            7,
        ),
        (
            "f = ([a, [b, c]]) -> a",
            "Expected a parameter but found '['",
            1,
            7,
        ),
        (
            "f = ([a, b] = [1, 2]) -> a",
            "Expected a parameter but found '['",
            1,
            7,
        ),
        (
            "f = ([a, b]: T) -> a",
            "Expected a parameter but found '['",
            1,
            7,
        ),
        (
            "f = (...[a, b]) -> a",
            "Expected a parameter but found '['",
            1,
            10,
        ),
        (
            "f = ([a, ...b]) -> b",
            "Expected a parameter but found '['",
            1,
            7,
        ),
        (
            "f = ([a: T, b]) -> a",
            "Expected a parameter but found '['",
            1,
            7,
        ),
        (
            "f = ([1, b]) -> b",
            "Expected a parameter but found '['",
            1,
            7,
        ),
        (
            "f = ([a.b, c]) -> c",
            "Expected a parameter but found '['",
            1,
            7,
        ),
        (
            "f = ([this, b]) -> b",
            "Expected a parameter but found '['",
            1,
            7,
        ),
        (
            "f = ([self]) -> self",
            "Expected a parameter but found '['",
            1,
            7,
        ),
        (
            "f = ([a, b] c) -> a",
            "Expected a parameter but found '['",
            1,
            7,
        ),
        (
            "f = [a b] -> a",
            "Expected ']' but found identifier 'b'",
            1,
            8,
        ),
        ("f = [a, b]\n-> a", "Unexpected '->'", 2, 4),
        ("f = (p) -> p\nf([1, 2]) -> 3", "Unexpected '->'", 2, 14),
        ("x = [1, 2] => 3", "Unexpected '=>'", 1, 15),
        ("f = [a, b] ->", "Unexpected '->'", 1, 14),
        ("f = [a, b] =>", "Unexpected '=>'", 1, 14),
    ];
    let further = [
        ("f = [a, b] ->\n", "Unexpected end of line", 2, 1),
        ("f = [a, b] =>\n", "Unexpected end of line", 2, 1),
        ("f = ([a, b]) ->", "Unexpected end of input", 1, 16),
        ("def f([a, b]) =>", "Unexpected end of input", 1, 17),
        ("def f([a, b]):", "Unexpected end of input", 1, 15),
        (
            "f = ([a, b], [c, d],, e) -> a",
            "Expected a parameter but found ','",
            1,
            23,
        ),
        (
            "class P:\n    def m([a, b],, c) => a",
            "Expected a parameter but found ','",
            2,
            20,
        ),
        ("xs.map([a, b] ->)", "Unexpected ')'", 1, 18),
        (
            "xs.map([a, b] -> a",
            "Expected ')' but found end of input",
            1,
            19,
        ),
        ("x = ([a, b]) -> a )", "Unexpected ')'", 1, 20),
        (
            "f = ([a, b], c, ...b) -> a",
            "Rest parameter 'b' duplicates a fixed parameter",
            1,
            21,
        ),
        (
            "f = ([a, b],, c) -> a",
            "Expected a parameter but found ','",
            1,
            15,
        ),
        (
            "f = ([a, b] -> a",
            "Expected ')' but found end of input",
            1,
            17,
        ),
        (
            "f = ([a, b], ...a) -> a",
            "Rest parameter 'a' duplicates a fixed parameter",
            1,
            18,
        ),
    ];
    let mismatches: Vec<String> = syntax_errors(&kept)
        .into_iter()
        .chain(syntax_errors(&further))
        .collect();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

#[test]
fn only_the_final_run_reads_parameter_patterns() {
    let mismatches = syntax_errors(&[
        (
            "g = ([a, b]) -> a\nf(x.p+ ]",
            "Expected ')' but found ']'",
            2,
            8,
        ),
        (
            "f = ([a, b]) -> g(a.p+ ]",
            "Expected ')' but found ']'",
            1,
            24,
        ),
        (
            "def f([a, b]) => g(a.p+ ]",
            "Expected ')' but found ']'",
            1,
            25,
        ),
        ("f = (p) -> g(p.q+ ]", "Unexpected ']'", 1, 20),
    ]);
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

#[test]
fn every_parse_pass_reads_list_patterns() {
    for (written, spelled) in [
        (
            "class P:\n    def init(self, k):\n        self.k = k\n    def m(self, [a, b]) => a * b + self.k\nP(1).m([3, 4])",
            "class P:\n    def init(self, k):\n        self.k = k\n    def m(self, p) => p[0] * p[1] + self.k\nP(1).m([3, 4])",
        ),
        (
            "[[1, 5], [2, 9]].map([a, b] -> b - a).filter(> 4)",
            "[[1, 5], [2, 9]].map(p -> p[1] - p[0]).filter(> 4)",
        ),
        (
            "(0..<3).map(n -> [n, n * n]).map([a, b] -> b - a)",
            "(0..<3).map(n -> [n, n * n]).map(p -> p[1] - p[0])",
        ),
        (
            "class Seg\n$Seg.len = .ends.map([a, b] -> b - a)\nSeg(ends=[[2, 7]]).len",
            "class Seg\n$Seg.len = .ends.map(p -> p[1] - p[0])\nSeg(ends=[[2, 7]]).len",
        ),
        (
            "colors is [red, blue]\n[colors].map([a, b] -> b + a)",
            "colors is [red, blue]\n[colors].map(p -> p[1] + p[0])",
        ),
        (
            "[x * 2 for x in [[1, 2]].map([a, b] -> b - a)]",
            "[x * 2 for x in [[1, 2]].map(p -> p[1] - p[0])]",
        ),
        (
            "`${[[3, 1]].map([a, b] -> a - b)}`",
            "`${[[3, 1]].map(p -> p[0] - p[1])}`",
        ),
        (
            "f\"{[[3, 1]].map([a, b] -> a - b)}\"",
            "f\"{[[3, 1]].map(p -> p[0] - p[1])}\"",
        ),
        (
            "class T\nT(n=1)\nT(n=2)\n[exactly 1 t in T: t.n > 1, [[1, 2]].map([a, b] -> b)]",
            "class T\nT(n=1)\nT(n=2)\n[exactly 1 t in T: t.n > 1, [[1, 2]].map(p -> p[1])]",
        ),
        (
            "class N\nc = N()\nb = N(next=c)\n[b.next+, [[1, 2]].map([a, x] -> x)]",
            "class N\nc = N()\nb = N(next=c)\n[b.next+, [[1, 2]].map(p -> p[1])]",
        ),
        (
            "grid = [[1, 2], [3, 4]]\n[grid[:, 1], grid.map([a, b] -> b - a)]",
            "grid = [[1, 2], [3, 4]]\n[grid[:, 1], grid.map(p -> p[1] - p[0])]",
        ),
        (
            "xs = [1\n2]\nys = xs.map(n -> [n, n * n])\nys.map([a, b] -> b - a)",
            "xs = [1\n2]\nys = xs.map(n -> [n, n * n])\nys.map(p -> p[1] - p[0])",
        ),
        (
            "o = {a 1, b 2}\n[[o.a, o.b]].map([a, b] -> b - a)",
            "o = {a 1, b 2}\n[[o.a, o.b]].map(p -> p[1] - p[0])",
        ),
        (
            "price = 1\ntotal = price * 2\n[total |> isolated |> nodes, [[1, 2]].map([a, b] -> b)]",
            "price = 1\ntotal = price * 2\n[total |> isolated |> nodes, [[1, 2]].map(p -> p[1])]",
        ),
    ] {
        same_run(written, spelled);
    }
}

#[test]
fn programs_that_the_accepted_parser_reads_keep_their_results() {
    for (source, expected) in [
        ("f = (a = 1) -> a\nf()", Ok(json!(1))),
        ("a = 1\nb = 2\nf = (p) -> p\nf([a, b])", Ok(json!([1, 2]))),
        ("a = 1\nb = 2\n[a, b]", Ok(json!([1, 2]))),
        ("a = 1\nb = 2\n[a, b] == [1, 2]", Ok(json!(true))),
        ("pair = [1, 2]\na, b = pair\n[b, a]", Ok(json!([2, 1]))),
        ("[[1, 2]].map(p -> p[0])", Ok(json!([1]))),
        ("a = 3\n[a, a * 2].map(x -> x + 1)", Ok(json!([4, 7]))),
        ("f = (x) -> [x, x]\nf(2)", Ok(json!([2, 2]))),
        ("f = x -> [x, 1]\nf(5)", Ok(json!([5, 1]))),
        ("a = 1\nb = 2\nc = [a, b]\nc", Ok(json!([1, 2]))),
        (
            "xs = [3, 1, 2]\nxs.sort((a, b) -> a - b)",
            Ok(json!([1, 2, 3])),
        ),
        (
            "[[1, 2], [3, 4]].map((p, i) -> p[0] + i)",
            Ok(json!([1, 3])),
        ),
        (
            "def f(a, b = 2) => a + b\n[f(1), f(1, 5)]",
            Ok(json!([3, 6])),
        ),
        ("f = (a, b) -> [b, a]\nf(1, 2)", Ok(json!([2, 1]))),
        (
            "def f(xs) => xs.map(p -> p[1])\nf([[1, 2]])",
            Ok(json!([2])),
        ),
        ("f = lambda x: [x, x]\nf(3)", Ok(json!([3, 3]))),
        ("a = 1\nb = 2\ng = [[a, b]]\ng[0]", Ok(json!([1, 2]))),
        ("grid = [[1, 2], [3, 4]]\ngrid[1, 0]", Ok(json!(3))),
        (
            "def f(a, b):\n    return [a, b]\nf(1, 2)",
            Ok(json!([1, 2])),
        ),
        ("f = (a, a) -> a\nf(1, 2)", Ok(json!(2))),
        ("f = (...rest) -> rest\nf(1, 2)", Ok(json!([1, 2]))),
        ("[10, 20].map((x, i) -> i)", Ok(json!([null, null]))),
        (
            "a = 1\nb = 2\nx = [a, b]\n-> a",
            Err("SyntaxError: Unexpected '->' (line 4, column 4)".to_string()),
        ),
        (
            "f = (p) -> p\nf([1, 2]) -> 3",
            Err("SyntaxError: Unexpected '->' (line 2, column 14)".to_string()),
        ),
        (
            "x = [1, 2] => 3",
            Err("SyntaxError: Unexpected '=>' (line 1, column 15)".to_string()),
        ),
    ] {
        assert_eq!(outcome(source), expected, "{source}");
    }
}

#[test]
fn is_assignments_keep_names_inside_the_objects_of_comprehensions() {
    for (source, expected) in [
        (
            "xs = [1, 2]\np is [{k: x} for x in xs]\np",
            Ok(json!([{"k": 1}, {"k": 2}])),
        ),
        (
            "base = {j: 0}\nxs = [1, 2]\np is [{...base, k: x} for x in xs]\np",
            Ok(json!([{"j": 0, "k": 1}, {"j": 0, "k": 2}])),
        ),
        (
            "xs = [1, 2]\np is [{k: y} for x in xs]\np",
            Err("ReferenceError: y is not defined (line 2, column 1)".to_string()),
        ),
        (
            "base = {j: 0}\nxs = [1, 2]\np is [{...base, k: y} for x in xs]\np",
            Err("ReferenceError: y is not defined (line 3, column 1)".to_string()),
        ),
        (
            "pairs = [[1, 2]]\np is [{k: y} for a in pairs.map([a, b] -> b)]\np",
            Err("ReferenceError: y is not defined (line 2, column 1)".to_string()),
        ),
    ] {
        assert_eq!(outcome(source), expected, "{source}");
    }
}

#[test]
fn parse_program_and_parse_expression_read_the_same_nodes() {
    let program = parse_program("f = [a, b] -> a").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(program.statements, tree("f = ([a, b]) -> a"));
    assert_eq!(
        parse_expression("[a, b] -> a").unwrap(),
        Expr::List(vec![
            Expr::Identifier("a".to_string()),
            Expr::Identifier("b".to_string())
        ])
    );
    let Expr::Function(function) = parse_expression("([a, b]) -> a").unwrap() else {
        panic!("a function");
    };
    assert_eq!(patterns_of(&function).0.len(), 1);
    assert_eq!(
        parse_expression("([a, b]) -> a )").unwrap(),
        parse_expression("([a, b]) -> a").unwrap()
    );
    assert!(parse("([a, b]) -> a )").is_err());
    assert!(parse_expression("([a,]) -> a").is_err());
}

fn same_outcome(written: &str, spelled: &str) {
    assert!(patterns_written(written) > 0, "{written}");
    assert_eq!(patterns_written(spelled), 0, "{spelled}");
    assert_eq!(outcome(written), outcome(spelled), "{written}");
}

#[test]
fn the_caller_pairs_agree_and_the_edge_forms_read_as_designed() {
    for (written, spelled) in [
        (
            "pairs = [[1, 2], [3, 4]]\npairs.map([a, b] -> a * 10 + b)",
            "pairs = [[1, 2], [3, 4]]\npairs.map(p -> p[0] * 10 + p[1])",
        ),
        (
            "f = ([a, b]) -> a - b\n[f([5, 2]), f([1, 4])]",
            "f = (p) -> p[0] - p[1]\n[f([5, 2]), f([1, 4])]",
        ),
        (
            "[[1, 2], [3, 4]].map(([a, b], i) -> a * 10 + b + i * 100)",
            "[[1, 2], [3, 4]].map((p, i) -> p[0] * 10 + p[1] + i * 100)",
        ),
        (
            "def score([a, b]) => a * 10 + b\n[[1, 2], [3, 4]].map(score)",
            "def score(p) => p[0] * 10 + p[1]\n[[1, 2], [3, 4]].map(score)",
        ),
        (
            "function f([a, b]) { return a * b }\nf([3, 4])",
            "function f(p) { return p[0] * p[1] }\nf([3, 4])",
        ),
        (
            "def f([a, b]):\n    c = a + b\n    return c * 2\n[f([1, 2]), c]",
            "def f(p):\n    c = p[0] + p[1]\n    return c * 2\n[f([1, 2]), c]",
        ),
        (
            "[[1, 2], [3, 4]].map([a, b] => a + b * 2)",
            "[[1, 2], [3, 4]].map(p => p[0] + p[1] * 2)",
        ),
        (
            "[[1, 2, 3]].map([a, b, c] -> a * b + c)",
            "[[1, 2, 3]].map(p -> p[0] * p[1] + p[2])",
        ),
        ("[[7, 8]].map([a] -> a)", "[[7, 8]].map(p -> p[0])"),
        (
            "[[1]].map([a, b] -> [a, b])",
            "[[1]].map(p -> [p[0], p[1]])",
        ),
        (
            "[\"ab\", \"cd\"].map([x, y] -> y + x)",
            "[\"ab\", \"cd\"].map(s -> s[1] + s[0])",
        ),
        (
            "price = 10\nquantity = 3\nsubtotal = price * quantity\ntotal = subtotal + 1\n(total |> why |> edges).filter([input, node] -> node == \"subtotal\").map([input, node] -> input)",
            "price = 10\nquantity = 3\nsubtotal = price * quantity\ntotal = subtotal + 1\n(total |> why |> edges).filter(e -> e[1] == \"subtotal\").map(e -> e[0])",
        ),
        (
            "[1, 2].zip([\"a\", \"b\"]).map([n, s] -> s + n)",
            "[1, 2].zip([\"a\", \"b\"]).map(p -> p[1] + p[0])",
        ),
        (
            "class Seg:\n    pass\n$Seg.span = .ends.map([a, b] -> b - a)\ns = Seg()\ns.ends = [[0, 4], [4, 10]]\nfirst := s.span\ns.ends = [[1, 2]]\n[first, s.span]",
            "class Seg:\n    pass\n$Seg.span = .ends.map(p -> p[1] - p[0])\ns = Seg()\ns.ends = [[0, 4], [4, 10]]\nfirst := s.span\ns.ends = [[1, 2]]\n[first, s.span]",
        ),
        (
            "a = 100\nf = [a, b] -> a + b\n[f([1, 2]), a]",
            "a = 100\nf = p -> p[0] + p[1]\n[f([1, 2]), a]",
        ),
        (
            "class P:\n    def m([a, b]) => a * b\nP().m([3, 4])",
            "class P:\n    def m(p) => p[0] * p[1]\nP().m([3, 4])",
        ),
        (
            "f = ([a, b], ...more) -> a + b + more.length\nf([1, 2], 3, 4)",
            "f = (p, ...more) -> p[0] + p[1] + more.length\nf([1, 2], 3, 4)",
        ),
        (
            "f = ([a, b], [c, d]) -> a * d - b * c\nf([1, 2], [3, 4])",
            "f = (p, q) -> p[0] * q[1] - p[1] * q[0]\nf([1, 2], [3, 4])",
        ),
        (
            "f = [a, b] -> a + b\nf([1, 2])\ntypeof a",
            "f = p -> p[0] + p[1]\nf([1, 2])\ntypeof a",
        ),
        (
            "[[1, 2, 3, 4].partition(x -> x > 2)].map([big, small] -> big.length * 10 + small.length)",
            "[[1, 2, 3, 4].partition(x -> x > 2)].map(p -> p[0].length * 10 + p[1].length)",
        ),
        (
            "price = 10\ntotal = price * 2\n(total |> why |> entries).map([node, holds] -> node + \"=\" + holds)",
            "price = 10\ntotal = price * 2\n(total |> why |> entries).map(e -> e[0] + \"=\" + e[1])",
        ),
        (
            "[{\"0\": 5, \"1\": 6}].map([a, b] -> a * 10 + b)",
            "[{\"0\": 5, \"1\": 6}].map(o -> o[0] * 10 + o[1])",
        ),
        (
            "f = [a, b] -> [a, b]\nf(null)",
            "f = p -> [p[0], p[1]]\nf(null)",
        ),
        (
            "[[1, 2]].map([a, b] -> `${a}-${b}`)",
            "[[1, 2]].map(p -> `${p[0]}-${p[1]}`)",
        ),
        (
            "f = ([a, b]) -> { c = a * b; return c + 1 }\n[f([2, 3]), c]",
            "f = (p) -> { c = p[0] * p[1]; return c + 1 }\n[f([2, 3]), c]",
        ),
    ] {
        same_outcome(written, spelled);
    }
    for (source, expected) in [
        (
            "f = ([]) -> 1\nf([1])",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 7)"),
        ),
        (
            "f = ([a,]) -> a\nf([1])",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 7)"),
        ),
        ("f = ([a, a]) -> a\nf([1, 2])", Ok(json!(2))),
        ("f = ([a, b], a) -> a\nf([1, 2], 3)", Ok(json!(3))),
        (
            "f = ([a, [b, c]]) -> a\nf([1, [2, 3]])",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 7)"),
        ),
        (
            "f = ([a, b] = [1, 2]) -> a\nf()",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 7)"),
        ),
        (
            "f = (...[a, b]) -> a\nf(1, 2)",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 10)"),
        ),
        (
            "f = ([a, ...b]) -> b\nf([1, 2, 3])",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 7)"),
        ),
        (
            "f = ([a: int, b]) -> a\nf([1, 2])",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 7)"),
        ),
        (
            "f = ([a, b]: int) -> a\nf([1, 2])",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 7)"),
        ),
        (
            "f = ([1, b]) -> b\nf([1, 2])",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 7)"),
        ),
        (
            "f = ([a.b, c]) -> c\nf([1, 2])",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 7)"),
        ),
        (
            "f = [a, b] -> { a = a + 1; return a }\nf([1, 2])",
            Ok(json!(2)),
        ),
        (
            "f = [a, b] -> [1].map(x -> x + a)\nf([1, 2])",
            Err("ReferenceError: a is not defined (line 2, column 1)"),
        ),
        (
            "class P([a, b]):\n    pass\nP([1, 2])",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 10)"),
        ),
        (
            "f = lambda [a, b]: a + b\nf([1, 2])",
            Err("SyntaxError: Expected ']' but found ',' (line 1, column 14)"),
        ),
        (
            "def f [a, b] -> a\nf([1, 2])",
            Err("SyntaxError: Expected '(' but found '[' (line 1, column 7)"),
        ),
        (
            "for [a, b] in [[1, 2]]:\n    x = a\nx",
            Err("SyntaxError: Expected a name but found '[' (line 1, column 6)"),
        ),
        (
            "f = [a, b]\n-> a",
            Err("SyntaxError: Unexpected '->' (line 2, column 4)"),
        ),
        ("[a, b] -> a", Ok(json!("[function]"))),
        (
            "f = [a, b] ->\n",
            Err("SyntaxError: Unexpected end of line (line 2, column 1)"),
        ),
        (
            "f = [a b] -> a\nf([1, 2])",
            Err("SyntaxError: Expected ']' but found identifier 'b' (line 1, column 8)"),
        ),
        (
            "pairs = [[1, 2]]\npairs.map(([a, b]) => a + b)",
            Ok(json!([3])),
        ),
        ("f = ([a, b]) -> a\nf([1, 2], 3)", Ok(json!(1))),
        (
            "f = ({x, y}) -> x\nf({x: 1, y: 2})",
            Err("SyntaxError: Expected a parameter but found '{' (line 1, column 7)"),
        ),
        (
            "f = ([this, b]) -> b\nf([1, 2])",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 7)"),
        ),
        (
            "f = ([self]) -> self\nf([1])",
            Err("SyntaxError: Expected a parameter but found '[' (line 1, column 7)"),
        ),
        (
            "g = [[1, 2]]\nf = g[a, b] -> a",
            Err("SyntaxError: Unexpected '->' (line 2, column 16)"),
        ),
        ("f = ([a, b]) -> a + b\nf(\"xy\")", Ok(json!("xy"))),
        ("f = ([a, b]) -> a\nf(p=[1, 2])", Ok(json!(1))),
        (
            "f = ([a, b]) -> a\n(why f)[0].rule",
            Ok(json!("f = ([a,b])=>a")),
        ),
        (
            "suppose [a, b] = [1, 2]: a",
            Err("SyntaxError: Expected ']' but found ',' (line 1, column 11)"),
        ),
        ("f = [a, b] -> a + b\nf", Ok(json!("[function]"))),
        ("f = ([a, b]) -> a\nf()", Ok(json!(null))),
        (
            "def f([a, b]):\n    return [a, b]\nf([5, 6])",
            Ok(json!([5, 6])),
        ),
        ("f = [ a , b ] -> a * b\nf([2, 3])", Ok(json!(6))),
        ("f = [\n    a,\n    b\n] -> a * b\nf([2, 3])", Ok(json!(6))),
        (
            "xs = [[1, 2]]\nxs.map([a, b] -> a + b).length",
            Ok(json!(1)),
        ),
        (
            "def f(self, [a, b]) => a + b\nf(0, [1, 2])",
            Err("SyntaxError: Expected a parameter but found keyword 'this' (line 1, column 11)"),
        ),
        (
            "f = [value, error] -> [value, error]\nf([1, 2])",
            Ok(json!([1, 2])),
        ),
    ] {
        assert_eq!(
            outcome(source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        Self(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-destructured-list-parameters-{label}-{}.nuc",
            std::process::id()
        )))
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
fn files_graphs_and_repl_sessions_read_list_patterns() {
    let file = SourceFile::new("file");
    let program =
        "pairs = [[1, 2], [3, 4]]\nr = pairs.map([a, b] -> b - a * 10)\npairs.push([5, 6])\nr";
    let spelled =
        "pairs = [[1, 2], [3, 4]]\nr = pairs.map(p -> p[1] - p[0] * 10)\npairs.push([5, 6])\nr";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "-8,-26,-44\n"),
            (&["--json"][..], "[-8.0,-26.0,-44.0]\n"),
        ] {
            let written = file.run(&program.replace('\n', newline), options);
            let accepted = file.run(&spelled.replace('\n', newline), options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, accepted.stdout, "{options:?}");
            assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
        }
    }
    let standing = "pairs = [[1, 2]]\nflag = 0\nif pairs.some([a, b] -> a > b): flag = 1\npairs.push([5, 3])\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(
            graph.contains("if(pairs.some(([a,b])=>a>b)) [if]"),
            "{graph}"
        );
        assert!(!graph.contains("[0]"), "{graph}");
    }
    let failed = file.run("f = ([a, b],, c) -> a\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "SyntaxError: Expected a parameter but found ',' (line 1, column 15)\n"
    );
    let session = "pairs = [[1, 2], [3, 4]]\npairs.map([a, b] -> a * 10 + b)\ndef g([a, b]):\n    return b - a\n\ng([3, 10])\ndef h([a, b]) =>\n    a * b\n\nh([3, 4])\nf = ([a, b],, c) -> a\nf = ([a, b]) -> b\nf([1, 2])\n.exit\n";
    let accepted_session = "pairs = [[1, 2], [3, 4]]\npairs.map(p -> p[0] * 10 + p[1])\ndef g(p):\n    return p[1] - p[0]\n\ng([3, 10])\ndef h(p) =>\n    p[0] * p[1]\n\nh([3, 4])\nf = ([a, b],, c) -> a\nf = (p) -> p[1]\nf([1, 2])\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let (mapped, block, arrow, last) = if options.contains(&"--json") {
                ("\n[12.0,34.0]\n", "\n7.0\n", "\n12.0\n", "\n2.0\n")
            } else {
                ("\n12,34\n", "\n7\n", "\n12\n", "\n2\n")
            };
            for expected in [mapped, block, arrow] {
                assert!(stdout.contains(expected), "{options:?} {expected} {stdout}");
            }
            assert!(stdout.ends_with(last), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Expected a parameter but found ',' (line 1, column 15)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.182.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-182-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(patterns_written(&record.code) > 0, "{}", record.id);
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
}

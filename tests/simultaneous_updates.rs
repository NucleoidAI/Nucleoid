mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::collections::BTreeMap;
use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::{generate, generate_all};
use nucleoid::lang::ast::lexer::tokenize;
use nucleoid::lang::ast::{Expr, Stmt, parse, parse_program};
use nucleoid::nuc::Nuc;
use nucleoid::scope::Scope;
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid swaps two facts in one event under a rule that keeps them apart",
    "Nucleoid moves a population one step from its old states and lets a rule follow once",
    "Nucleoid refuses to assign one fact twice in one event",
];
const REFERENCE_TITLE: &str =
    "Nucleoid moves a robot diagonally past a wall and records each event once";
const FEATURES_TITLE: &str =
    "Simultaneous updates move money under a law that either half would break";
const EXAMPLES_TITLE: &str = "Simultaneous updates carry an epidemic from one day to the next";

const WORD: &str = "together";
const CONTROL: &str = "tagether";
const SWAP: &str = "together:\n    a = b\n    b = a";

const BANK: &str = "class Account\na = Account(balance=100)\nb = Account(balance=0)\nif a.balance + b.balance != 100: throw \"money lost\"\n";
const ITEMS: &str = "class Item\ni = Item(q=3)\nj = Item(q=4)\n";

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

fn suites(source: &str) -> usize {
    format!("{:?}", tree(source)).matches("Together([").count()
}

fn protected(source: &str) -> usize {
    common::assertions::protected_assertions(&tree(source)).len()
}

fn renamed(text: &str) -> String {
    text.replace(CONTROL, WORD)
}

fn control(source: &str) -> String {
    source.replace(WORD, CONTROL)
}

fn indented(text: &str, width: usize) -> String {
    text.split('\n')
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("{:width$}{line}", "")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn event(lines: &[&str]) -> String {
    format!("together:\n{}\n", indented(&lines.join("\n"), 4))
}

fn flattened(source: &str) -> String {
    let mut lines = Vec::new();
    let mut inside = None;
    for line in source.lines() {
        let width = line.len() - line.trim_start().len();
        if line.trim() == "together:" {
            inside = Some(width);
            continue;
        }
        if inside.is_some_and(|outer| width <= outer) {
            inside = None;
        }
        lines.push(if inside.is_some() { &line[4..] } else { line });
    }
    lines.join("\n")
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

fn run_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    let value = runtime
        .run(source)
        .map_err(|error| match error.position() {
            Some(_) => error
                .to_string()
                .rsplit_once(" (line ")
                .map_or_else(|| error.to_string(), |(message, _)| message.to_string()),
            None => error.to_string(),
        })?;
    let text = runtime
        .serialize_json(&value)
        .map_err(|error| error.to_string())?;
    Ok(integral(serde_json::from_str(&text).unwrap()))
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    run_in(&mut Runtime::new(), source)
}

#[track_caller]
fn evaluate(source: &str) -> serde_json::Value {
    outcome(source).unwrap_or_else(|error| panic!("{source}\n{error}"))
}

#[track_caller]
fn runtime_with(model: &str) -> Runtime {
    let mut runtime = Runtime::new();
    run_in(&mut runtime, model).unwrap_or_else(|error| panic!("{model}\n{error}"));
    runtime
}

#[track_caller]
fn failure(source: &str) -> String {
    match outcome(source) {
        Ok(value) => panic!("{source}\ngives {value}"),
        Err(error) => error,
    }
}

fn twice(fact: &str) -> String {
    format!("TypeError: Cannot assign '{fact}' twice inside together")
}

fn moved(name: &str) -> String {
    format!("TypeError: Cannot change '{name}' while together computes its values")
}

fn refused(name: &str) -> String {
    format!("Cannot use {name} inside together")
}

#[track_caller]
fn syntax_error(source: &str) -> (String, usize, usize) {
    let error = parse(source).expect_err(source);
    assert_eq!(error.kind(), ErrorKind::Syntax, "{source}");
    let position = error.position().expect("a syntax error has a position");
    (error.message(), position.line, position.column)
}

fn steps(source: &str) -> u64 {
    (1..=20_000)
        .find(|&limit| {
            let mut runtime = Runtime::new();
            runtime.set_step_limit(NonZeroU64::new(limit));
            runtime.run(source).is_ok()
        })
        .unwrap_or_else(|| panic!("{source} needs more than 20,000 steps"))
}

fn on_a_large_stack(test: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

fn dependencies(runtime: &Runtime, key: &str) -> Vec<String> {
    let node = runtime
        .graph
        .retrieve(&NodeKey::variable(key))
        .unwrap_or_else(|| panic!("{key} is filed"));
    node.dependencies.iter().map(ToString::to_string).collect()
}

#[track_caller]
fn assert_refused_whole(model: &str, source: &str, expected: &str) {
    let untouched = runtime_with(model);
    let mut runtime = untouched.clone();
    assert_eq!(
        run_in(&mut runtime, source),
        Err(expected.to_string()),
        "{source}"
    );
    runtime_equivalence::assert_equivalent(&runtime, None, &untouched, None);
    let caught = format!(
        "try:\n{}\ncatch e: pass",
        indented(source.trim_end_matches('\n'), 4)
    );
    run_in(&mut runtime, &caught).unwrap_or_else(|error| panic!("{caught}\n{error}"));
    runtime_equivalence::assert_equivalent(&runtime, None, &untouched, None);
}

#[test]
fn only_the_new_cases_hold_a_suite_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    for case in documents.iter().flatten() {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(suites(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        let count = protected(&case.source);
        let mut runtime = Runtime::new();
        common::check_with_count(&mut runtime, case, count)
            .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
        assert_eq!(runtime.assertions_run(), count, "{}", case.title);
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
    assert_eq!((written, assertions), (6, 4));
    assert_eq!(cases, 1922);
}

#[test]
fn without_the_word_every_new_case_ends_differently() {
    let belt = json!([
        [4, 2, 7],
        [9, 2, 7],
        [9, 9, 7],
        [9, 9, 9],
        [1, 9, 9],
        [1, 1, 9],
        [1, 1, 1]
    ]);
    for (title, expected) in [
        (SPEC_TITLES[0], Err("airlock breached".to_string())),
        (SPEC_TITLES[1], Ok(belt)),
        (SPEC_TITLES[2], Ok(json!(22))),
        (REFERENCE_TITLE, Err("wall".to_string())),
        (FEATURES_TITLE, Err("money lost".to_string())),
        (
            EXAMPLES_TITLE,
            Err("TypeError: Circular Dependency".to_string()),
        ),
    ] {
        let source = flattened(&own_case(title).source);
        assert_eq!(suites(&source), 0, "{title}");
        assert_eq!(outcome(&source), expected, "{title}");
    }
}

#[test]
fn the_new_cases_stand_in_order_between_the_choices_and_the_sums() {
    let [spec, reference, _, features, examples] = documents();
    for (cases, own, earlier, later) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid refuses to compare an unknown value and leaves the model as it was",
            "Nucleoid keeps base ten exponentiation reactive",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid minimizes again whenever a standing condition turns true",
            "Nucleoid totals lists and populations with sum",
        ),
        (
            &features,
            &[FEATURES_TITLE][..],
            "Maximize and minimize statements set the price that earns the most",
            "Sums keep totals live as instances change",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Maximize and minimize statements place a beach stand against a rival",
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
fn the_documents_state_simultaneous_updates() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (before, section) = reference
        .split_once("\n### Simultaneous updates\n")
        .expect("the language reference documents the statement");
    assert!(
        reference
            .find("\n### Maximize and minimize statements\n")
            .unwrap()
            < before.len()
    );
    assert!(before.len() < reference.find("\n### Is assignments\n").unwrap());
    let (section, _) = section.split_once("\n### ").unwrap();
    let example = section.split("```").nth(1).unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    for line in [
        &format!("returns `{}`", case.expected.unwrap()),
        &format!("`{REFERENCE_TITLE}`"),
        "[NUC 256](nuc-0256.md)",
        "[simultaneous updates](../nucleoid.spec.md#simultaneous-updates)",
    ] {
        assert!(section.replace("\n  ", " ").contains(line), "{line}");
    }
    for line in [
        "\ntogether:                              an indented suite whose assignments happen at once (NUC 256)\n",
        "`Cannot assign '<fact>' twice inside together`",
        "`Cannot change '<name>' while together computes its values`",
        "`Cannot declare a class-level rule inside together`",
        "`Cannot use <statement> inside together`",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (before, contract) = specification
        .split_once("\n## Simultaneous updates\n")
        .expect("the specification states the statement");
    assert!(
        specification
            .find("\n## Maximize and minimize statements\n")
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
        &format!("`{REFERENCE_TITLE}`"),
        "[NUC 256](docs/nuc-0256.md)",
        "`tests/simultaneous_updates.rs`",
    ] {
        assert!(contract.contains(line), "{line}");
    }
    assert!(!contract.contains("```"));
    assert!(include_str!("../FEATURES.md").contains("[NUC 256](docs/nuc-0256.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 256](nuc-0256.md)"));
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    for line in [
        "      | deferStmt\n      | togetherStmt\n",
        "togetherStmt\n    ::= TOGETHER COLON eventBlock ",
        "      | DEFER\n      | TOGETHER\n",
        "TOGETHER         ::= 'together'\n",
        "FINALLY | DEFER | TOGETHER\n",
    ] {
        assert!(grammar.contains(line), "{line}");
    }
}

#[test]
fn a_suite_builds_one_node_that_renders_and_reads_back() {
    let body = tree("a = b\nb = a");
    for source in [
        SWAP,
        "together :\n    a = b\n    b = a",
        "together: # at once\n    a = b\n    b = a",
        "together:\n\n# first\n    a = b\n\n    # second\n    b = a",
        "together:\n  a = b\n  b = a",
        "together:\r\n\ta = b\r\n\tb = a\r\n",
        "together:\n    a = b; b = a",
    ] {
        assert_eq!(tree(source), [Stmt::Together(body.clone())], "{source}");
    }
    let program = parse_program("together:\n    pass\ntogether:\n    a = 1\nb = 2").unwrap();
    assert_eq!(
        program.positions,
        [
            Position::new(1, 1),
            Position::new(3, 1),
            Position::new(5, 1)
        ]
    );
    for (lines, canonical) in [
        (&["a = b", "b = a"][..], "together{a=b;b=a}"),
        (&["pass"][..], "together{pass}"),
        (
            &["o.x += 1", "n := 2", "m ??:= 3", "k &&:= 4"][..],
            "together{o.x=o.x+1;n:=2;m??:=3;k&&:=4}",
        ),
        (
            &["if a > 1: b = 2", "else: c = 3"][..],
            "together{if(a>1){b=2}else{{c=3}}}",
        ),
        (
            &["repeat 2 as i: f(i)", "repeat 3: pass"][..],
            "together{repeat(2 as i){f(i)};repeat(3){pass}}",
        ),
        (
            &["assert: a, 1", "throw \"no\""][..],
            "together{assert(a,1);throw \"no\"}",
        ),
    ] {
        let statements = tree(&event(lines));
        assert_eq!(statements, [Stmt::Together(tree(&lines.join("\n")))]);
        assert_eq!(generate_all(&statements), canonical);
    }
    let declaration = "def f(a, b=1):\n    together:\n        x = a\n        if b:\n            y = b\n        for c in C:\n            c.n = a\n    return a";
    let [function] = tree(declaration).try_into().unwrap();
    let rendered = generate(&function);
    assert_eq!(
        rendered,
        "def f(a,b=1):\n    together:\n        x=a\n        if b:\n            y=b\n        for c of C:\n            c.n=a\n    return a"
    );
    assert_eq!(tree(&rendered), [function]);
}

const PLACES: [(&str, &str, &str); 24] = [
    ("top", "{0}", ""),
    ("after a statement", "x = 1\n{0}", ""),
    ("after a semicolon", "x = 1; {0}", ""),
    ("after a semicolon line", "x = 1;\n{0}", ""),
    ("if suite", "if true:\n{1}", ""),
    ("elif suite", "if false: x = 1\nelif true:\n{1}", ""),
    ("else suite", "if false: x = 1\nelse:\n{1}", ""),
    ("for suite", "for c in \"x\":\n{1}", ""),
    ("while suite", "while a == 1:\n{1}", ""),
    ("repeat suite", "repeat 1:\n{1}", ""),
    ("repeat as suite", "repeat 1 as i:\n{1}", ""),
    ("until suite", "repeat:\n{1}\nuntil true", ""),
    ("try suite", "try:\n{1}\ncatch e: pass", ""),
    ("catch suite", "try: throw 1\ncatch e:\n{1}", ""),
    (
        "finally suite",
        "try: pass\ncatch e: pass\nfinally:\n{1}",
        "",
    ),
    ("defer suite", "defer:\n{1}", ""),
    ("suppose suite", "r = suppose:\n{1}\n    [a, b]", "r"),
    ("def suite", "def f():\n{1}", "f()"),
    ("arrow block", "f = () => {\n{1}\n}", "f()"),
    ("braces", "{\n{1}\n}", ""),
    ("class body", "class A:\n{1}", "A()"),
    ("method", "class A:\n    def m():\n{2}\nx = A()", "x.m()"),
    ("constructor", "class A(n):\n{1}\n    this.n = n", "A(3)"),
    ("same line suite", "if true: {0}", ""),
];

fn placed(place: &str, suite: &str) -> String {
    place
        .replace("{0}", suite)
        .replace("{1}", &indented(suite, 4))
        .replace("{2}", &indented(suite, 8))
}

#[test]
fn a_suite_runs_wherever_a_statement_begins() {
    for (name, place, after) in PLACES {
        let source = placed(place, SWAP);
        assert_eq!(suites(&source), 1, "{name}");
        let mut runtime = runtime_with("a = 1\nb = 2");
        run_in(&mut runtime, &source).unwrap_or_else(|error| panic!("{name}: {error}"));
        let swapped = match after {
            "r" => run_in(&mut runtime, "r"),
            "" => run_in(&mut runtime, "[a, b]"),
            call => {
                run_in(&mut runtime, call).unwrap_or_else(|error| panic!("{name}: {error}"));
                run_in(&mut runtime, "[a, b]")
            }
        };
        assert_eq!(swapped, Ok(json!([2, 1])), "{name}");
        if after == "r" {
            assert_eq!(run_in(&mut runtime, "[a, b]"), Ok(json!([1, 2])), "{name}");
        }
    }
}

const OTHER_PLACES: [(&str, &str); 9] = [
    ("juxtaposed", "x = 1 {0}"),
    ("indented arrow", "f = x =>\n{1}"),
    ("after else", "if false: x = 1\nelse {0}"),
    ("in parentheses", "y = (\n{0})"),
    ("in a list", "y = [\n{0}]"),
    ("in an object", "y = {\n{0}}"),
    ("as a value", "y = {0}"),
    ("as an argument", "f({0})"),
    ("after a colon in a ternary", "y = true ? 1 : {0}"),
];

const SUITES: [&str; 3] = [
    "together:\n    a = 1",
    "together:\n    a = 1\n    b = 2",
    "together: # now\n\n  a := 1",
];

const OTHER_FORMS: [&str; 24] = [
    "together:",
    "together:\n",
    "together:\nx = 1",
    "together: a = 1",
    "together: a := 1; b = 2",
    "together: { a = 1 }",
    "together: int",
    "together: int\na = 1",
    "together: int\n    a = 1",
    "together { a = 1 }",
    "together\n    a = 1",
    "together",
    "together = 3",
    "together := 3",
    "together += 3",
    "together == 3",
    "together is 3",
    "together(1)",
    "together(1):\n    a = 1",
    "together.x",
    "together.x = 1",
    "together a:\n    a = 1",
    "all together:\n    a = 1",
    "\"together\":\n    a = 1",
];

#[test]
fn everywhere_else_the_word_reads_as_any_name() {
    let mut compared = 0;
    let mut accepted = 0;
    let places = PLACES
        .iter()
        .map(|(name, place, _)| (*name, *place, false))
        .chain([("braces on one line", "{ {0} }", false)])
        .chain(OTHER_PLACES.map(|(name, place)| (name, place, true)));
    for (name, place, with_suites) in places {
        let suites = if with_suites { &SUITES[..] } else { &[] };
        for form in OTHER_FORMS.iter().chain(suites) {
            if name == "braces on one line" && *form == "together:\n" {
                continue;
            }
            let source = placed(place, form);
            let ordinary = control(&source);
            let shown = |text: &str| format!("{:?}", parse_program(text));
            let read = shown(&source);
            assert_eq!(read, renamed(&shown(&ordinary)), "{name}: {source}");
            compared += 1;
            accepted += usize::from(read.starts_with("Ok"));
        }
    }
    assert_eq!(compared, 34 * OTHER_FORMS.len() + 9 * SUITES.len() - 1);
    assert!(accepted > 300, "{accepted}");
}

#[test]
fn the_accepted_readings_of_the_word_keep_tokens_trees_and_results() {
    for (source, expected) in [
        ("together = 3\ntogether", json!(3)),
        ("def together(x): return x + 1\ntogether(1)", json!(2)),
        (
            "together = true\na = 1\nif false: a = 2\nelse together:\n    a = 3\na",
            json!(3),
        ),
        ("together = true\nif together:\n    a = 2\na", json!(2)),
        (
            "together = 2\nwhile together:\n    together -= 1\ntogether",
            json!(0),
        ),
        (
            "together = \"ab\"\nfor c in together:\n    a = c\na",
            json!("b"),
        ),
        ("together = 2\nn = 0\nrepeat together: n += 1\nn", json!(2)),
        ("o = {together: 1, a: 2}\no.together", json!(1)),
        ("together = {x: 1}\ntogether.x", json!(1)),
        ("def f together:\n    return together\nf(4)", json!(4)),
        (
            "def f(together): return together * 2\nf(together=4)",
            json!(8),
        ),
        (
            "class Item:\n    together: int\ni = Item(together=3)\ni.together",
            json!(3),
        ),
        (
            "together = 1\ntogether { a = 2 }\n[a, together]",
            json!([2, 1]),
        ),
        (
            "together = 1\ntogether\n    a = 2\n[a, together]",
            json!([2, 1]),
        ),
        ("together is 3\ntogether", json!(3)),
        ("enum together: one, two\ntogether.two", json!("two")),
        ("together = 5\nMath.max(together, 2)", json!(5)),
        ("together = 5\ntrue ? together : 2", json!(5)),
        (
            "a = 1\nb = \"together: a = 2\"\nb",
            json!("together: a = 2"),
        ),
    ] {
        let ordinary = control(source);
        assert_eq!(
            format!("{:?}", tokenize(source)),
            renamed(&format!("{:?}", tokenize(&ordinary))),
            "{source}"
        );
        assert_eq!(tree(source).len(), tree(&ordinary).len(), "{source}");
        assert_eq!(
            generate_all(&tree(source)),
            renamed(&generate_all(&tree(&ordinary))),
            "{source}"
        );
        assert_eq!(evaluate(source), expected, "{source}");
        assert_eq!(suites(source), 0, "{source}");
    }
}

#[test]
fn mustache_groups_keep_a_suite_as_text_and_other_interpolations_read_it() {
    let function = "() => {\n    together:\n        y = 2\n    return x\n}";
    for group in [
        format!("{{{{{function}}}}}"),
        format!("{{{{({function})()}}}}"),
        format!("{{{{ [f'{{({function})()}}'] }}}}"),
    ] {
        let source = format!("x = 1\ny = 1\n\"a {group} b\"");
        assert_eq!(evaluate(&source), json!(format!("a {group} b")), "{source}");
    }
    let held =
        "x = 1\ny = 1\nf = () => {\n    together:\n        y = 2\n        x = y\n    return x\n}\n";
    for text in ["`${f()}`", "f\"{f()}\"", "\"${f()}\"", "\"{{f()}}\""] {
        assert_eq!(evaluate(&format!("{held}{text}")), json!("1"), "{text}");
    }
}

const REFUSED: [(&str, &str); 20] = [
    ("return 1", "'return'"),
    ("return", "'return'"),
    ("delete a", "'delete'"),
    ("delete p.x", "'delete'"),
    ("class K", "'class'"),
    ("def f(): return 1", "a function declaration"),
    ("while a > 9: a = 1", "'while'"),
    ("repeat:\n    a = 2\nuntil true", "a repeat-until loop"),
    ("try: a = 2\ncatch e: pass", "'try'"),
    ("try: a = 2\ncatch e: pass\nfinally: pass", "'try'"),
    ("defer:\n    a = 2", "'defer'"),
    ("suppose a = 2: a", "'suppose'"),
    ("b = suppose a = 2: a", "'suppose'"),
    ("solve a in [1, 2]: a > 1", "'solve'"),
    ("maximize a in [1, 2]: a", "'maximize'"),
    ("minimize a in [1, 2]: a", "'minimize'"),
    ("{ a = 2 }", "a block"),
    ("enum Color: red, green", "'enum'"),
    ("z: int", "a typed declaration"),
    ("together:\n    a = 2", "'together'"),
];

#[test]
fn a_statement_that_a_suite_cannot_hold_is_named_where_it_stands() {
    let nests: [(&str, usize, usize); 9] = [
        ("together:\n    b = 2\n{1}", 3, 5),
        ("together:\n{1}\n    b = 2", 2, 5),
        ("together:\n    if a > 0:\n{2}", 3, 9),
        ("together:\n    if a > 0: b = 2\n    else:\n{2}", 4, 9),
        ("together:\n    if a > 0: b = 2\n    elif a > 1:\n{2}", 4, 9),
        ("together:\n    for c in \"x\":\n{2}", 3, 9),
        ("together:\n    for k, v in p:\n{2}", 3, 9),
        ("together:\n    repeat 2:\n{2}", 3, 9),
        ("together:\n    repeat 2 as n:\n{2}", 3, 9),
    ];
    for (statement, name) in REFUSED {
        assert!(parse(statement).is_ok(), "{statement}");
        for (nest, line, column) in nests {
            let source = format!("{}\nc = 3", placed(nest, statement));
            assert_eq!(
                syntax_error(&source),
                (refused(name), line, column),
                "{source}"
            );
            let error = Runtime::check(&source).unwrap_err();
            assert_eq!(error.message(), refused(name), "{source}");
        }
    }
}

#[test]
fn of_several_mistakes_in_a_suite_the_first_in_the_text_is_reported() {
    for (source, expected) in [
        (
            "together:\n    a = 1\n    while a: pass\n    return 1",
            (refused("'while'"), 3, 5),
        ),
        (
            "together:\n    while a:\n        return 1\n    class K",
            (refused("'while'"), 2, 5),
        ),
        (
            "together:\n    while a: return 1",
            (refused("'while'"), 2, 5),
        ),
        (
            "together:\n    together:\n        return 1",
            (refused("'together'"), 2, 5),
        ),
        (
            "together:\n    f = () => {\n        together:\n            return 1\n    }",
            (refused("'return'"), 4, 13),
        ),
        (
            "together:\n    f = () => {\n        together:\n            a = 1\n        return 1\n    }\n    delete b",
            (refused("'delete'"), 7, 5),
        ),
        (
            "together:\n    if a:\n        return 1\n    delete b",
            (refused("'return'"), 3, 9),
        ),
        (
            "together:\n    delete b\n    together:\n        a = 1",
            (refused("'delete'"), 2, 5),
        ),
        (
            "together:\n    delete b\n    solve a in [1]: a",
            (refused("'delete'"), 2, 5),
        ),
        (
            "together:\n    delete b\n    a = )",
            (refused("'delete'"), 2, 5),
        ),
        (
            "together:\n    a = )\n    return 1",
            ("Unexpected ')'".to_string(), 2, 9),
        ),
        (
            "together:\n    while a: )\n    return 1",
            ("Unexpected ')'".to_string(), 2, 14),
        ),
        (
            "together:\n    a = 1\nb = )\nc = 1",
            ("Unexpected ')'".to_string(), 3, 5),
        ),
        (
            "together:\n    a = 1\n    b =",
            ("Unexpected the end of a block".to_string(), 3, 8),
        ),
        (
            "together:\n    xs[0] := 1",
            ("Invalid value assignment target".to_string(), 2, 11),
        ),
        (
            "together:\n    f() := 1",
            ("Invalid value assignment target".to_string(), 2, 9),
        ),
        (
            "{ together:\n    a = 1 }\nb = 1",
            ("Unexpected '}'".to_string(), 2, 11),
        ),
        (
            "x = 3\ny = x > 1 and < 5\ntogether:\n    return 1",
            ("Unexpected '<'".to_string(), 2, 17),
        ),
        (
            "x = 3\ntogether:\n    return 1\n    y = x > 1 and < 5",
            (refused("'return'"), 3, 5),
        ),
        (
            "xs = [1]\nsolve x in xs: x > 0\ntogether:\n    return 1",
            (refused("'return'"), 4, 5),
        ),
    ] {
        assert_eq!(syntax_error(source), expected, "{source}");
    }
}

#[test]
fn a_search_word_without_a_header_stays_a_name_in_a_suite() {
    for word in ["solve", "maximize", "minimize"] {
        let source = format!(
            "{word} = 4\nxs = [1]\nx = 1\ntogether:\n    a = {word}\n    {word} = 5\n    {word} x in xs\n[a, {word}]"
        );
        assert_eq!(evaluate(&source), json!([4, 5]), "{source}");
    }
}

#[test]
fn a_function_in_a_value_holds_statements_of_every_kind() {
    for (lines, query, expected) in [
        (
            "f = (x) => { while x < 3: x = x + 1; return x }",
            "f(1)",
            json!(2),
        ),
        (
            "f = () => {\n    try: throw 1\n    catch e: return e\n}",
            "f()",
            json!(1),
        ),
        (
            "f = () => {\n    together:\n        a = b\n        b = a\n    return [a, b]\n}",
            "f()",
            json!([2, 1]),
        ),
        (
            "if a: f = (n) => { return n }\nelse: g = () => { delete b }",
            "f(5)",
            json!(5),
        ),
    ] {
        let source = format!(
            "a = 1\nb = 2\ntogether:\n{}\n    c = 9\n{query}",
            indented(lines, 4)
        );
        assert_eq!(evaluate(&source), expected, "{source}");
    }
}

#[test]
fn a_function_body_inherits_neither_the_receiver_nor_the_class_around_it() {
    for line in [
        "g = () => { return .x }",
        "g = () => .x",
        "def g(): return .x",
    ] {
        let source = format!("class Cell:\n    def m():\n        {line}\n        return g()\n");
        let (message, line, _) = syntax_error(&source);
        assert_eq!((message.as_str(), line), ("Unexpected '.'", 3), "{source}");
    }
    let clause = "f = (n) => { return n }\n.x = .y";
    for (body, expected) in [
        (clause.to_string(), json!([2, 2])),
        (event(&[clause, ".y = .x"]), json!([2, 1])),
    ] {
        let source = format!(
            "class Cell\na = Cell(x=1, y=2, go=false)\nif $Cell.go:\n{}\na.go = true\n[a.x, a.y]",
            indented(&body, 4)
        );
        assert_eq!(evaluate(&source), expected, "{source}");
    }
}

fn hand_built(statement: Stmt) -> Vec<Stmt> {
    let truth = Expr::Bool(true);
    let text = Expr::String("x".to_string());
    let one = Expr::Number(1.0);
    let object = Expr::Identifier("p".to_string());
    let body = vec![statement.clone()];
    vec![
        statement.clone(),
        Stmt::If {
            condition: truth.clone(),
            consequent: body.clone(),
            alternate: None,
        },
        Stmt::If {
            condition: Expr::Bool(false),
            consequent: vec![Stmt::Pass],
            alternate: Some(Box::new(Stmt::Block(body.clone()))),
        },
        Stmt::For {
            variable: "c".to_string(),
            iterable: text,
            body: body.clone(),
        },
        Stmt::ForEntries {
            key: "k".to_string(),
            value: "v".to_string(),
            iterable: object,
            body: body.clone(),
        },
        Stmt::Repeat {
            count: one.clone(),
            body: body.clone(),
        },
        Stmt::RepeatAs {
            count: one,
            name: "n".to_string(),
            body,
        },
    ]
}

fn carry_out(runtime: &mut Runtime, statement: &Stmt) -> nucleoid::Result<()> {
    let mut scope = Scope::new();
    let mut node = Nuc::convert(runtime, &mut scope, statement)?;
    node.run(runtime, &mut scope).map(|_| ())
}

#[test]
fn a_tree_built_by_hand_is_refused_as_the_text_is() {
    let model = "a = 1\np = {x: 1}";
    for (statement, name) in REFUSED {
        let [parsed] = tree(statement).try_into().unwrap();
        for nested in hand_built(parsed) {
            let mut runtime = runtime_with(model);
            let untouched = runtime.clone();
            let suite = Stmt::Together(vec![nested.clone()]);
            let error = carry_out(&mut runtime, &suite).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Syntax, "{nested:?}");
            assert_eq!(error.message(), refused(name), "{nested:?}");
            runtime_equivalence::assert_equivalent(&runtime, None, &untouched, None);
        }
    }
    let [assignment] = tree("a = a + 1").try_into().unwrap();
    for nested in hand_built(assignment) {
        let mut runtime = runtime_with(model);
        carry_out(&mut runtime, &Stmt::Together(vec![nested.clone()])).unwrap();
        assert_eq!(run_in(&mut runtime, "a"), Ok(json!(2)), "{nested:?}");
    }
    let mut runtime = runtime_with(model);
    let branch = Stmt::If {
        condition: Expr::Bool(false),
        consequent: vec![Stmt::Pass],
        alternate: Some(Box::new(tree("while a: pass").remove(0))),
    };
    let error = carry_out(&mut runtime, &Stmt::Together(vec![branch])).unwrap_err();
    assert_eq!(error.message(), refused("'while'"));
}

#[test]
fn every_value_reads_the_world_from_before_the_suite() {
    let pair = "a = 1\nb = 2\n";
    for (model, lines, query, expected) in [
        (pair, &["a = b", "b = a"][..], "[a, b]", json!([2, 1])),
        (pair, &["a := b", "b := a"][..], "[a, b]", json!([2, 1])),
        (pair, &["a, b = [b, a]"][..], "[a, b]", json!([2, 1])),
        (pair, &["a += b", "b += a"][..], "[a, b]", json!([3, 3])),
        (
            pair,
            &["a -= b", "b *= a + 4"][..],
            "[a, b]",
            json!([-1, 10]),
        ),
        (pair, &["a is b", "b is a"][..], "[a, b]", json!([2, 1])),
        (
            pair,
            &["a = b, a", "b = 1"][..],
            "[a, b]",
            json!([[2, 1], 1]),
        ),
        (
            "a = 1\nb = 2\nc = 3\n",
            &["a = b", "b = c", "c = a"][..],
            "[a, b, c]",
            json!([2, 3, 1]),
        ),
        (
            "p = {x: 1, y: 2}\n",
            &["p.x = p.y", "p.y = p.x"][..],
            "p",
            json!({"x": 2, "y": 1}),
        ),
        (
            "p = {x: 1, y: 2}\n",
            &["{x, y} = p", "p.x = 9"][..],
            "[x, y, p.x]",
            json!([1, 2, 9]),
        ),
        (
            "a = 2\ndouble = a * 2\n",
            &["a = double", "c = double + 1"][..],
            "[a, double, c]",
            json!([4, 8, 5]),
        ),
        (
            pair,
            &["a = 5", "if a > 3: b = 9", "else: b = 7"][..],
            "[a, b]",
            json!([5, 7]),
        ),
        (
            "m = null\nn = 3\nz = 0\n",
            &["m ??:= n", "n ??:= 9", "z &&:= 5", "k = m"][..],
            "[m, n, z, k]",
            json!([3, 3, 0, null]),
        ),
        (
            "o = {x: 1}\n",
            &["a = o.none", "b = o.x + o.none", "c = [o.none]"][..],
            "[a, b, c]",
            json!([null, null, [null]]),
        ),
        (
            "a = 2\nb = a * 3\n",
            &["a = b.value", "c = b.value + a.value"][..],
            "[a, b, c]",
            json!([6, 18, 8]),
        ),
        (
            "x = 1\nx := 2\n",
            &["x = 3", "y = x@previous", "z = x@first"][..],
            "[x, y, z, x@previous]",
            json!([3, 1, 1, 2]),
        ),
        (
            "xs = [1, 2, 3]\n",
            &["xs = xs.map(x -> x * 2)", "n = xs.sum()"][..],
            "[xs, n]",
            json!([[2, 4, 6], 6]),
        ),
        (
            "a = {v: 1}\nb = {v: 2}\np = a\n",
            &["p = b", "p.v = 9"][..],
            "[a.v, b.v, p.v]",
            json!([9, 2, 2]),
        ),
    ] {
        let source = format!("{model}{}{query}", event(lines));
        assert_eq!(evaluate(&source), expected, "{source}");
        let reversed: Vec<&str> = lines.iter().rev().copied().collect();
        if !lines.iter().any(|line| line.starts_with("else")) {
            let source = format!("{model}{}{query}", event(&reversed));
            assert_eq!(evaluate(&source), expected, "{source}");
        }
    }
    assert_eq!(
        failure(&event(&["q = 1", "r = q"])),
        "ReferenceError: q is not defined"
    );
}

#[test]
fn an_assignment_is_carried_out_once_and_leaves_no_rule() {
    for (lines, change, query, expected) in [
        (&["a = b"][..], "b := 9", "[a, b]", json!([2, 9])),
        (&["a = b + 1"][..], "b := 9", "[a, b]", json!([3, 9])),
        (&["a += b"][..], "b := 9", "[a, b]", json!([3, 9])),
        (&["o.x = b"][..], "b := 9", "[o.x, b]", json!([2, 9])),
        (&["if b > 1: a = b"][..], "b := 9", "[a, b]", json!([2, 9])),
        (&["a, c = [b, a]"][..], "b := 9", "[a, c]", json!([2, 1])),
        (&["f = (n -> n + b)"][..], "b := 9", "f(1)", json!(10)),
    ] {
        let source = format!(
            "a = 1\nb = 2\no = {{x: 0}}\n{}{change}\n{query}",
            event(lines)
        );
        assert_eq!(evaluate(&source), expected, "{source}");
    }
    let mut runtime = runtime_with("a = 1");
    run_in(&mut runtime, &event(&["second = 1", "a = 2", "first = 3"])).unwrap();
    let names: Vec<&str> = runtime.state.variables().map(|(name, _)| name).collect();
    assert_eq!(names, ["a", "second", "first"]);
}

#[test]
fn loops_and_branches_of_every_spelling_stand_in_a_suite() {
    let model = "class Cell\nu = Cell(n=1)\nv = Cell(n=2)\nw = Cell(n=3)\no = {p: u, q: v}\nk = 0\nflag = true\nit = 5\ni = 7\n";
    for (lines, expected) in [
        ("for c in Cell: c.n = c.n * 2", json!([2, 4, 6, 0])),
        ("for c of Cell:\n    c.n = c.n * 2", json!([2, 4, 6, 0])),
        ("for Cell:\n    it.n = it.n * 2", json!([2, 4, 6, 0])),
        ("for c in Cell if c.n > 1: c.n = 0", json!([1, 0, 0, 0])),
        ("for c in [w, u]: c.n = k", json!([0, 2, 0, 0])),
        ("for name, c in o: c.n = c.n + 1", json!([2, 3, 3, 0])),
        (
            "for c in \"ab\":\n    if c == \"b\": k = c",
            json!([1, 2, 3, "b"]),
        ),
        ("repeat 1: k = k + 1", json!([1, 2, 3, 1])),
        ("repeat 3 as i: Cell[i].n = i * 10", json!([0, 10, 20, 0])),
        ("repeat 0: k = 9", json!([1, 2, 3, 0])),
        ("if flag: k = 1\nelse: k = 2", json!([1, 2, 3, 1])),
        ("if (!flag): k = 1\nelse: k = 2", json!([1, 2, 3, 2])),
        (
            "if k > 1:\n    k = 1\nelif k > 0:\n    k = 2\nelif k == 0:\n    k = 3\nelse:\n    k = 4",
            json!([1, 2, 3, 3]),
        ),
        ("if k > 1: k = 1\nelse if flag: k = 5", json!([1, 2, 3, 5])),
        ("if flag\n    k = 6", json!([1, 2, 3, 6])),
        ("if (flag): k = 7", json!([1, 2, 3, 7])),
        (
            "for c in Cell:\n    if c.n > 1:\n        repeat 1 as i: c.n = i",
            json!([1, 0, 0, 0]),
        ),
        (";", json!([1, 2, 3, 0])),
        ("if !flag: k = 1\nelse:\n    ;", json!([1, 2, 3, 0])),
        ("if flag:\n    ;\nelse: k = 1", json!([1, 2, 3, 0])),
        ("for c in Cell:\n    ;\nk = 8", json!([1, 2, 3, 8])),
    ] {
        let source = format!(
            "{model}together:\n{}\n[u.n, v.n, w.n, k, it, i]",
            indented(lines, 4)
        );
        let mut expected = expected.as_array().unwrap().clone();
        expected.extend([json!(5), json!(7)]);
        assert_eq!(evaluate(&source), json!(expected), "{source}");
    }
    for (lines, error) in [
        ("for c in 5: pass", "TypeError: 5 is not iterable"),
        ("for k, v in 5: pass", "TypeError: 5 is not an object"),
        (
            "repeat 100001: pass",
            "TypeError: Repeat count is too large",
        ),
    ] {
        let source = format!("together:\n{}", indented(lines, 4));
        assert_eq!(failure(&source), error, "{source}");
        assert_eq!(failure(lines), error, "{lines}");
    }
    for (line, error) in [
        (
            "k = 0 ? missing.value : 1",
            "ReferenceError: missing is not defined",
        ),
        (
            "u.n = 0 ? missing.value : 1",
            "ReferenceError: missing is not defined",
        ),
        (
            "if 0 ? missing.value : 1: pass",
            "ReferenceError: missing is not defined",
        ),
        ("u.value = 5", "TypeError: Cannot use 'value' as a property"),
    ] {
        for source in [line.to_string(), event(&[line])] {
            assert_eq!(failure(&format!("{model}{source}")), error, "{source}");
        }
    }
}

#[test]
fn a_population_steps_from_its_old_states() {
    let model = "class Cell\nc1 = Cell(sick=true)\nc2 = Cell(sick=false, left=c1)\nc3 = Cell(sick=false, left=c2)\nc4 = Cell(sick=false, left=c3)\n";
    let step = "for c in Cell:\n    if c.left and c.left.sick: c.sick = true\n";
    let query = "Cell.map(c -> c.sick)";
    assert_eq!(
        evaluate(&format!("{model}{step}{query}")),
        json!([true, true, true, true])
    );
    let event = format!("together:\n{}", indented(step, 4));
    assert_eq!(
        evaluate(&format!("{model}{event}{query}")),
        json!([true, true, false, false])
    );
    assert_eq!(
        evaluate(&format!("{model}repeat 2:\n{}{query}", indented(&event, 4))),
        json!([true, true, true, false])
    );
}

#[test]
fn a_law_and_its_input_change_in_one_event() {
    let model = "price = 2\ntotal = price * 2\nagain = total + price\n";
    let query = "[price, total, again]";
    for lines in [["price = 10", "total = 5"], ["total = 5", "price = 10"]] {
        let suite = event(&lines);
        let mut runtime = runtime_with(&format!("{model}{suite}"));
        assert_eq!(run_in(&mut runtime, query), Ok(json!([10, 5, 15])));
        run_in(&mut runtime, "price := 11").unwrap();
        assert_eq!(run_in(&mut runtime, query), Ok(json!([11, 5, 16])));
        for place in [
            "for c in \"x\":\n{1}",
            "repeat 1:\n{1}",
            "{\n{1}\n}",
            "if true:\n{1}",
            "def act():\n    for c in \"x\":\n{2}\nact()",
        ] {
            let mut runtime = runtime_with(model);
            run_in(&mut runtime, &placed(place, suite.trim_end())).unwrap();
            assert_eq!(
                run_in(&mut runtime, query),
                Ok(json!([10, 20, 30])),
                "{place}"
            );
            run_in(&mut runtime, "price := 11").unwrap();
            assert_eq!(
                run_in(&mut runtime, query),
                Ok(json!([11, 22, 33])),
                "{place}"
            );
        }
        for place in [
            "def act():\n{1}\nact()",
            "try:\n{1}\ncatch e: pass",
            "try: throw 1\ncatch e:\n{1}",
            "try: pass\ncatch e: pass\nfinally:\n{1}",
            "defer:\n{1}",
            "class Actor:\n{1}\nActor()",
        ] {
            let mut runtime = runtime_with(model);
            run_in(&mut runtime, &placed(place, suite.trim_end())).unwrap();
            run_in(&mut runtime, "price := 11").unwrap();
            assert_eq!(
                run_in(&mut runtime, query),
                Ok(json!([11, 5, 16])),
                "{place}"
            );
        }
    }
    assert_eq!(
        evaluate(&format!(
            "{model}for c in \"x\":\n    price := 10\n    total := 5\n{query}"
        )),
        json!([10, 5, 15])
    );
}

#[test]
fn a_rule_that_relates_the_facts_sees_only_the_whole_event() {
    for lines in [
        ["a.balance -= 30", "b.balance += 30"],
        ["b.balance += 30", "a.balance -= 30"],
        ["a.balance := 70", "b.balance := 30"],
    ] {
        let query = "[a.balance, b.balance]";
        let source = format!("{BANK}{}{query}", event(&lines));
        assert_eq!(evaluate(&source), json!([70, 30]), "{source}");
        assert_eq!(failure(&flattened(&source)), "money lost", "{source}");
    }
    let losing = event(&["a.balance -= 30", "b.balance += 20"]);
    assert_refused_whole(BANK, &losing, "money lost");
    assert_eq!(
        evaluate(&format!(
            "{BANK}def pay(n):\n    together:\n        a.balance -= n\n        b.balance += n\n    return a.balance\nleft = pay(30)\n[left, b.balance]"
        )),
        json!([70, 30])
    );
    let wall = "p = {x: 1, y: 1}\nif p.x == 2 and p.y == 1: throw \"wall\"\n";
    assert_eq!(
        evaluate(&format!("{wall}{}p", event(&["p.x += 1", "p.y += 1"]))),
        json!({"x": 2, "y": 2})
    );
    assert_refused_whole(wall, &event(&["p.x += 1", "p.y = 1"]), "wall");
}

#[test]
fn every_rule_runs_once_and_in_the_order_of_its_declaration() {
    let model = "a = 1\nb = 1\nruns = 0\nsum = a + b\nif sum > 0: runs += 1\nseen = []\nif a + b > 0: seen := seen.concat([a * 10 + b])\n";
    for (lines, expected) in [
        (&["a = 2", "b = 2"][..], json!([4, 2, [11, 22]])),
        (&["b = 2", "a = 2"][..], json!([4, 2, [11, 22]])),
        (&["a = 0", "b = 2"][..], json!([2, 1, [11, 2]])),
        (&["a = 1", "b = 1"][..], json!([2, 1, [11, 11]])),
    ] {
        let source = format!("{model}{}[sum, runs, seen]", event(lines));
        assert_eq!(evaluate(&source), expected, "{source}");
    }
    assert_eq!(
        evaluate(&format!("{model}a := 2\nb := 2\n[sum, runs, seen]")),
        json!([4, 3, [11, 21, 22]])
    );
    let log = "a = 1\nb = 1\nlog = \"\"\nif b > 0: log := log + \"b\"\nif a > 0: log := log + \"a\"\nlog = \"\"\n";
    for lines in [["a = 2", "b = 2"], ["b = 2", "a = 2"]] {
        assert_eq!(evaluate(&format!("{log}{}log", event(&lines))), json!("ba"));
    }
    assert_eq!(evaluate(&format!("{log}a := 2\nb := 2\nlog")), json!("ab"));
    assert_eq!(
        evaluate(&format!(
            "a = 1\nb = 0\nc = 0\nif a > 1: b = a\nif b > 1: c = b\n{}[a, b, c]",
            event(&["a = 5"])
        )),
        json!([5, 5, 5])
    );
}

const LOGGED: &str = "log = \"\"\ndef note(mark, value):\n    log := log + mark\n    return value\ns = 0\nt = 0\nu = 0\nw = 0\nclass T\ni = T(on=1)\n";

const WAITING: [(&str, &str, &str); 8] = [
    (
        "$T.a = w + 1\nif i.a + s > 5: log := log + \"X\"\nif s > 0: T.a = 7\nw = note(\"w\", s)\n",
        "s",
        "Xw",
    ),
    (
        "d = w + 1\nif s > 5 or d > 9 or s > 0: log := log + \"X\"\nif s > 0: delete d\nw = note(\"w\", s)\n",
        "s",
        "Xw",
    ),
    (
        "$T.a = w + 1\nif s > 0 or T.sum(t -> t.a) > 9: log := log + \"X\"\nif s > 0: T.remove(i)\nw = note(\"w\", s)\n",
        "s",
        "Xw",
    ),
    (
        "$T.a = w + 1\nif i.a + s > 1: log := log + \"X\"\nif s > 0:\n    try:\n        T.a = 7\n        throw 1\n    catch e: log := log + \"c\"\nw = note(\"w\", s)\n",
        "s",
        "cwX",
    ),
    (
        "def trial(n):\n    suppose s = n: return log\n$T.a = w + 0 * note(\"(\" + trial(t) + \")\", t)\nif i.a + s > 5: log := log + \"X\"\nif s > 0: T.a = 7\nw = note(\"w\", s)\n",
        "t",
        "(Xw)",
    ),
    (
        "$T.b = 0\n$T.a = note(\"a\", ($T.b@first ?? 0) + s)\n$T.b = note(\"b\", ($T.a@first ?? 0) + s)\nx = note(\"x\", i.a + i.b)\ny = note(\"y\", x + s)\nz = note(\"z\", s)\n",
        "s",
        "zabaxy",
    ),
    (
        "d = w + 1\nm = note(\"m\", (model |> why).length)\nif s > 0: delete d\nw = note(\"w\", s)\n",
        "s",
        "mwm",
    ),
    (
        "if s > 0: T.a = note(\"r\", s)\n$T.a = note(\"a\", s)\ny = note(\"y\", s)\n",
        "s",
        "ryr",
    ),
];

#[test]
fn rules_that_wait_for_each_other_keep_their_accepted_order() {
    for (rules, fact, expected) in WAITING {
        let one = format!("{fact} := 1\n");
        let suite = event(&["u = 1", &format!("{fact} = 1")]);
        let rule = |body: &str| format!("if go:\n{}", indented(body, 4));
        for (standing, change) in [
            (String::new(), one.as_str()),
            (String::new(), suite.as_str()),
            (rule(&one), "go = true\n"),
            (rule(&suite), "go = true\n"),
        ] {
            let source = format!("{LOGGED}go = false\n{rules}{standing}log := \"\"\n{change}log");
            assert_eq!(evaluate(&source), json!(expected), "{source}");
        }
    }
    let mut runtime = runtime_with(&format!(
        "{LOGGED}d = w + 1\nif s > 5 or d > 9 or s > 0: log := log + \"X\"\nif s > 5: throw \"stop\"\nif s > 0: delete d\nw = note(\"w\", s)\nlog := \"\""
    ));
    for failing in ["s := 9".to_string(), event(&["u = 1", "s = 9"])] {
        assert_eq!(run_in(&mut runtime, &failing), Err("stop".to_string()));
    }
    assert_eq!(run_in(&mut runtime, "s := 1\nlog"), Ok(json!("Xw")));
}

#[test]
fn a_fact_is_assigned_once_whatever_leads_to_it() {
    let model = format!(
        "{ITEMS}n = 0\nm = null\np = {{x: 1}}\nq = p\nk = i\nItem(q=5)\nbox = Item(pos={{x: 1}})\n"
    );
    for (lines, fact) in [
        (&["n = 2", "n = 3"][..], "n"),
        (&["n = 2", "n = 2"][..], "n"),
        (&["n := 2", "n += 3"][..], "n"),
        (&["n, n = [1, 2]"][..], "n"),
        (&["{x, y} = p", "x = 1"][..], "x"),
        (&["m ??:= 5", "m ??:= 6"][..], "m"),
        (&["repeat 2: n += 1"][..], "n"),
        (&["for e in Item: n += e.q"][..], "n"),
        (&["if true: n = 1", "n = 1"][..], "n"),
        (&["p.x = 2", "q.x = 3"][..], "p.x"),
        (&["i.q = 2", "k.q = 3"][..], "i.q"),
        (&["for e in Item: e.q = 1", "j.q = 2"][..], "j.q"),
        (&["for e in [i, j, i]: e.q = 1"][..], "i.q"),
        (&["for e in Item:", "    e.q = 1", "    e.q = 2"][..], "i.q"),
        (&["Item[2].q = 1", "Item[2].q = 2"][..], "Item[2].q"),
        (&["box.pos.x = 2", "box.pos.x = 3"][..], "box.pos.x"),
        (&["box.pos.x := 2", "box.pos.x := 3"][..], "box.pos.x"),
        (&["box.pos.x &&:= 2", "box.pos.x &&:= 3"][..], "box.pos.x"),
        (&["box.pos.y ??:= 2", "box.pos.y ??:= 3"][..], "box.pos.y"),
    ] {
        assert_refused_whole(&model, &event(lines), &twice(fact));
    }
    for (lines, query, expected) in [
        (&["n ??:= 5", "n = 2"][..], "n", json!(2)),
        (&["n &&:= 5", "n = 2"][..], "n", json!(2)),
        (&["m ??:= 5", "n = 2"][..], "[m, n]", json!([5, 2])),
        (&["p = {x: 5}", "p.x = 9"][..], "[p.x, q.x]", json!([5, 5])),
        (&["p.x = 2", "i.x = 3"][..], "[p.x, i.x]", json!([2, 3])),
        (&["i.q = 2", "j.q = 3"][..], "[i.q, j.q]", json!([2, 3])),
        (&["n += Item.sum(e -> e.q ?? 0)"][..], "n", json!(12)),
    ] {
        let source = format!("{model}{}{query}", event(lines));
        assert_eq!(evaluate(&source), expected, "{source}");
    }
    assert_eq!(
        evaluate(&format!(
            "p = {{x: 1}}\nq := p\n{}[p.x, q.x]",
            event(&["p = {x: 5}", "p.x = 9"])
        )),
        json!([5, 9])
    );
    let renamed = format!("{ITEMS}old := i\ni := 5\n");
    let twice_through_the_old_name = event(&["old.q = 1", "old.q = 2"]);
    assert_refused_whole(&renamed, &twice_through_the_old_name, &twice("i.q"));
}

#[test]
fn a_target_reached_through_a_name_that_the_suite_assigns_is_the_old_one() {
    let model = "class Team\nred = Team(points=1)\nblue = Team(points=2)\nleader = red\n";
    for lines in [
        ["leader = blue", "leader.points = 9"],
        ["leader.points = 9", "leader = blue"],
    ] {
        assert_eq!(
            evaluate(&format!(
                "{model}{}[red.points, blue.points, leader.points]",
                event(&lines)
            )),
            json!([9, 2, 2]),
            "{lines:?}"
        );
    }
    assert_eq!(
        failure(&format!(
            "{model}{}",
            event(&["leader = blue", "leader.points = 9", "red.points = 3"])
        )),
        twice("red.points")
    );
}

#[test]
fn local_names_change_at_once_and_facts_do_not() {
    let model = "class Box\nBox(w=2)\nBox(w=3)\nsum = 0\nn = 1\ni = 50\n";
    for (source, expected) in [
        (
            "def weigh(total):\n    together:\n        for b in Box: total += b.w\n        sum = total\n    return total\n[weigh(10), sum]",
            Ok(json!([15, 15])),
        ),
        (
            "def twice(v):\n    together:\n        v = v + 1\n        v = v + 1\n        n = v\n    return v\n[twice(5), n]",
            Ok(json!([7, 7])),
        ),
        (
            "together:\n    for b in Box:\n        w = b.w\n        b = 5\n        b.w\n1",
            Err(twice("w")),
        ),
        (
            "together:\n    for b in Box:\n        b.w = b.w + 1\n        b = 5\nBox.map(b -> b.w)",
            Ok(json!([3, 4])),
        ),
        (
            "together:\n    repeat 2 as i: Box[i].w = i\n    n = i\n[Box.map(b -> b.w), n, i]",
            Ok(json!([[0, 1], 50, 50])),
        ),
        (
            "def pick(i):\n    together:\n        repeat 3 as i: pass\n        n = i\n    return i\n[pick(9), n, i]",
            Ok(json!([2, 2, 50])),
        ),
        (
            "together:\n    repeat 2 as fresh: pass\nfresh",
            Err("ReferenceError: fresh is not defined".to_string()),
        ),
        ("together:\n    n = sum = 7\n[n, sum]", Ok(json!([7, 7]))),
    ] {
        let source = format!("{model}{source}");
        assert_eq!(outcome(&source), expected, "{source}");
    }
    let mut runtime = runtime_with(&format!("{model}double = sum * 2\n"));
    let chained = "together:\n    n = sum = 7\n[n, sum, double]";
    let plain = "n := sum = 7\n[n, sum, double]";
    let mut other = runtime.clone();
    assert_eq!(run_in(&mut runtime, chained), Ok(json!([7, 7, 0])));
    assert_eq!(run_in(&mut other, plain), Ok(json!([7, 7, 0])));
    assert_eq!(run_in(&mut runtime, "sum"), Ok(json!(0)));
}

const WORLD: &str = "n = 1\nm = null\nxs = [3, 1, 2]\no = {x: 1, list: [2, 1]}\nclass Box\na = Box(w=1, h=2)\nb = Box(w=3, h=4)\na.next = b\n$Box.area = $Box.w * $Box.h\ndouble = n * 2\ncount = 0\nif n > 0: count += 1\ntry: throw {x: 1}\ncatch e: ghost = e\nclass Shape:\n    this.kind = \"shape\"\ndef pure(v): return v\nclass Bare\nbare = Bare()\n";

const DISTURBANCES: [(&str, &str); 60] = [
    ("n = 5", "n"),
    ("n := 5", "n"),
    ("n := 1", "n"),
    ("n += 1", "n"),
    ("m ??:= 1", "m"),
    ("n &&:= 1", "n"),
    ("brand := 1", "brand"),
    ("n := 5\nn := 1", "n"),
    ("brand := 1\ndelete brand", "brand"),
    ("n is 5", "n"),
    ("p, q = [1, 2]", "p"),
    ("a.w = 5", "a.w"),
    ("a.w := 1", "a.w"),
    ("a.d := 1", "a.d"),
    ("o.x := 5", "o.x"),
    ("o.z := 5", "o.z"),
    ("a.next.w := 9", "b.w"),
    ("ghost.x := 5", "ghost"),
    ("pure(o.x = 5)", "o.x"),
    ("xs.push(4)", "xs"),
    ("xs.append(4)", "xs"),
    ("xs.pop()", "xs"),
    ("xs.shift()", "xs"),
    ("xs.sort()", "xs"),
    ("o.list.push(4)", "o.list"),
    ("Box(w=1)", "Box"),
    ("c = Box(w=1)", "Box"),
    ("a.inner = Box(w=1)", "a.inner"),
    ("Box.from({w: 1})", "Box"),
    ("Box.findOrCreate({w: 77})", "Box"),
    ("Shape()", "Shape"),
    ("Box.remove(a)", "a.area"),
    ("Box.removeWhere(k -> k.w == 1)", "a.area"),
    ("Box.clear()", "a.area"),
    ("Bare.remove(bare)", "Bare"),
    ("Bare.clear()", "Bare"),
    ("delete n", "n"),
    ("delete a.w", "a.w"),
    ("pure(delete o.x)", "o.x"),
    ("class Other", "Other"),
    ("def helper(): return 1", "helper"),
    ("def pure(v): return 2", "pure"),
    ("enum Color: RED, GREEN", "Color"),
    ("$Box.depth = 1", "Box"),
    ("if $Box.w > 100: x = 1", "Box"),
    ("{ $Box.depth = $Box.w }", "Box"),
    ("delete $Box.area", "Box"),
    ("solve n in [4, 5]: n > 4", "n"),
    ("maximize n in [4, 5]: n", "n"),
    ("minimize n in [4, 5]: n", "n"),
    ("together:\n    n = 7", "n"),
    ("together:\n    n = 1", "n"),
    ("r = suppose n = 5: n", "r"),
    ("repeat 2 as i: pass", "i"),
    ("for k in Box: k.w := 1", "a.w"),
    ("try: n := 5\ncatch e: pass", "n"),
    ("try: throw 1\ncatch e: n := 5", "n"),
    ("try: pass\ncatch e: pass\nfinally: n := 5", "n"),
    ("defer:\n    n := 5", "n"),
    ("o.inner := {y: 1}", "o.inner"),
];

const HARMLESS: [&str; 22] = [
    "pass",
    "v = 5\nv += 1",
    "for k in Box: k = 1",
    "v = {x: 1}\nv.y = 2\nv.x := 3",
    "v = {x: 1}\ndelete v.x",
    "v = {x: [1]}\nv.x.push(2)",
    "v = {x: {y: 1}}\nv.x.y := 2",
    "v = [3, 1]\nv.push(2)\nv.sort()",
    "v = xs.slice(0).sort()",
    "v = {**o, x: 5}",
    "Box.findOrCreate({w: 1})",
    "suppose n = 5: double",
    "suppose: Box(w=9)",
    "try:\n    n := 5\n    throw \"undo\"\ncatch e: pass",
    "try:\n    Box(w=9)\n    throw \"undo\"\ncatch e: pass",
    "v = why double",
    "v = n@first",
    "if n > 0: v = 2",
    "{ v = 2 }",
    "while v < 3: v += 1",
    "assert(n, 1)",
    "v = () => { n := 5 }",
];

const COMPUTED: [&str; 7] = [
    "y = 1\nr = act(0)",
    "act(0)\ny = 1",
    "if act(0) == 1: y = 1",
    "owner(0).fresh = 1",
    "for k in [act(0)]: y = 1",
    "repeat act(0): y = 1",
    "throw fail(0)",
];

fn acting(body: &str) -> String {
    format!(
        "def act(v):\n{}\n    return 1\ndef owner(v):\n    act(v)\n    return o\ndef fail(v):\n    act(v)\n    return \"F\"\n",
        indented(body, 4)
    )
}

#[test]
fn nothing_may_change_while_the_values_are_computed() {
    for (body, name) in DISTURBANCES {
        let mut runtime = runtime_with(&format!("{WORLD}{}", acting(body)));
        let mut rolled_back = runtime.clone();
        let failing = "try:\n    act(0)\n    throw 1\ncatch e: pass";
        run_in(&mut rolled_back, failing).unwrap_or_else(|error| panic!("{body}\n{error}"));
        for computed in COMPUTED {
            let suite = event(&[computed]);
            assert_eq!(
                run_in(&mut runtime, &suite),
                Err(moved(name)),
                "{body}\n{suite}"
            );
        }
        runtime_equivalence::assert_equivalent(&runtime, None, &rolled_back, None);
        let in_one_run = format!("{WORLD}{}{}", acting(body), event(&["y = act(0)"]));
        assert_eq!(outcome(&in_one_run), Err(moved(name)), "{in_one_run}");
    }
}

#[test]
fn what_leaves_the_world_as_it_was_may_be_computed() {
    for body in HARMLESS {
        for computed in COMPUTED {
            let source = format!("{WORLD}{}{}", acting(body), event(&[computed]));
            match outcome(&source) {
                Err(error) => assert_eq!(
                    (error.as_str(), computed),
                    ("F", "throw fail(0)"),
                    "{source}"
                ),
                Ok(_) => assert_ne!(computed, "throw fail(0)", "{source}"),
            }
        }
    }
    let guarded = format!(
        "{WORLD}if n > 3: throw \"big\"\ndef act(v):\n    try: n := 5\n    catch e: return e\n{}r",
        event(&["r = act(0)"])
    );
    assert_eq!(evaluate(&guarded), json!("big"));
}

#[test]
fn the_first_change_is_named_in_place_of_a_later_error() {
    let model = "n = 1\na = 1\ndef act(v):\n    a := v\n    n := v\n    return v\n";
    for (lines, expected) in [
        (&["r = act(5) + missing"][..], moved("a")),
        (&["r = act(5)", "s = missing"][..], moved("a")),
        (
            &["r = missing", "s = act(5)"][..],
            "ReferenceError: missing is not defined".to_string(),
        ),
        (&["throw act(5)"][..], moved("a")),
        (&["if act(5) > 1: throw \"no\""][..], moved("a")),
        (&["a = 2", "a = act(3)"][..], twice("a")),
        (&["a = 2", "n = act(3)"][..], moved("a")),
    ] {
        assert_refused_whole(model, &event(lines), &expected);
    }
    let mut runtime = runtime_with(model);
    let untouched = runtime.clone();
    runtime.set_step_limit(NonZeroU64::new(5));
    assert_eq!(
        run_in(&mut runtime, &event(&["r = act(5)", "repeat 9: pass"])),
        Err("TypeError: Step limit exceeded".to_string())
    );
    runtime.set_step_limit(None);
    runtime_equivalence::assert_equivalent(&runtime, None, &untouched, None);
}

#[test]
fn an_object_is_new_only_when_the_suite_made_it() {
    let writer = "def write(target):\n    target.x := 5\n    return target\n";
    for (model, line, name) in [
        ("old = {x: 1}\n", "r = write(old)", "old.x"),
        (
            "try: throw {x: 1}\ncatch e: old = e\n",
            "r = write(old)",
            "old",
        ),
        (
            "before = {x: 1}\ntry:\n    made = {x: 2}\n    throw made\ncatch e: old = e\nafter = {x: 3}\n",
            "r = write(old)",
            "old",
        ),
        (
            "try: throw 1\ncatch e: pass\nafter = {x: 3}\n",
            "r = write(after)",
            "after.x",
        ),
        (
            "class P\np = P(id=\"obj:999999\", x=1)\n",
            "r = write(p)",
            "p.x",
        ),
        ("p = {id: \"obj:999999\", x: 1}\n", "r = write(p)", "p.x"),
        ("old = {x: 1}\n", "r = write({inner: old}.inner)", "old.x"),
    ] {
        assert_refused_whole(&format!("{model}{writer}"), &event(&[line]), &moved(name));
    }
    for (lines, query, expected) in [
        (&["r = write({x: 1})"][..], "r.x", json!(5)),
        (
            &["r = write({x: 1})", "s = write({x: 2})"][..],
            "[r.x, s.x]",
            json!([5, 5]),
        ),
        (
            &["r = [1, 2].map(n -> write({n: n}))"][..],
            "r",
            json!([{"n": 1, "x": 5}, {"n": 2, "x": 5}]),
        ),
        (&["r = attempt(0)"][..], "r", json!({"x": 5})),
    ] {
        let attempt = "def attempt(v):\n    try: throw {x: 1}\n    catch e: return write(e)\n";
        let source = format!("{writer}{attempt}{}{query}", event(lines));
        assert_eq!(evaluate(&source), expected, "{source}");
    }
    let mut runtime = runtime_with(&format!(
        "class P\nP(id=\"obj:999999\", x=1)\nP(x=2)\n{writer}"
    ));
    let error = run_in(&mut runtime, &event(&["for p in P: write(p)"])).unwrap_err();
    assert!(
        error.starts_with("TypeError: Cannot change 'obj:")
            && error.ends_with(".x' while together computes its values"),
        "{error}"
    );
}

fn property_of_a_new_object(error: &str) -> Option<&str> {
    let name = error.strip_prefix("TypeError: Cannot change 'obj:")?;
    let name = name.strip_suffix("' while together computes its values")?;
    let (number, property) = name.split_once('.')?;
    number.parse::<u64>().is_ok().then_some(property)
}

#[test]
fn a_new_instance_goes_by_the_property_that_a_function_gives_it() {
    let classes = "class A
class Place(this.city)
class Home(this.city) extends Place
class Built(city):
    this.city = city
class Ruled(this.city)
$Ruled.far = $Ruled.city > 3
if $Ruled.far: $Ruled.road = 1
def make(v): return Place(v)
";
    let failed = |body: &str| {
        let function = format!("def f(o):\n{}\n", indented(body, 4));
        failure(&format!("{classes}{function}{}", event(&["x = f({})"])))
    };
    for body in [
        "o.p = A()",
        "o.p = Place()",
        "o.p = Place(1)",
        "o.p = Place(city=1)",
        "o.p = new Place(1)",
        "o.p = Place.from({city: 1})",
        "o.p := Place(1)",
        "o.p = Home(1)",
        "o.p = Built(1)",
        "o.p = Ruled(5)",
        "if true: o.p = Place(1)",
        "if false: o.p = 1\nelse: o.p = Place(1)",
        "repeat 1: o.p = Place(1)",
        "try: o.p = Place(1)\ncatch e: pass",
        "o.x = 1\no.p = Place(1)",
        "o.q = {r: 1}\no.q.p = Place(1)",
        "o.p = Place(1)\no.q = Place(2)",
    ] {
        let error = failed(body);
        assert_eq!(
            property_of_a_new_object(&error),
            Some("p"),
            "{body}\n{error}"
        );
    }
    for body in [
        "o.p = o.x ? 1 : Place(1)",
        "o.p = make(1)",
        "o.p = [Place(1)]",
        "o.p = {q: Place(1)}",
        "o.p = Place.findOrCreate({city: 1})",
        "home = Place(1)\no.p = home",
    ] {
        assert_eq!(failed(body), moved("Place"), "{body}");
    }
    let told = "class Address(this.street)
def fill(o): o.address = Address(\"Main\")
def kind(e): return e.message.includes(\"Address\") ? \"class\" : \"property\"
try:
    together:
        a = fill({})
catch e: r = kind(e)
r";
    assert_eq!(evaluate(told), json!("property"));
}

#[test]
fn a_suite_that_fails_at_any_stage_changes_nothing() {
    let model = "a = 1\nb = 1\nruns = 0\ntrail = []\nif a: trail.push([a, b])\nif a + b > 0: runs += 1\nif a > 8: throw \"too big\"\n";
    let nested = "deep = 1\nrepeat 200: deep := [deep]\n";
    for (lines, expected) in [
        (
            &["a = 5", "b = missing"][..],
            "ReferenceError: missing is not defined",
        ),
        (&["a = 5", "throw \"stop\""][..], "stop"),
        (
            &["a = 5", "missing.x = 1"][..],
            "ReferenceError: missing is not defined",
        ),
        (&["b = 7", "a = 9"][..], "too big"),
        (
            &["a = 5", "a@previous = 1"][..],
            "TypeError: State versions are read-only",
        ),
        (
            &["a = 5", "a.x = 1"][..],
            "TypeError: Cannot assign 'x' on number",
        ),
        (
            &["a = 5", "b = deep"][..],
            "TypeError: Maximum expression depth exceeded",
        ),
    ] {
        assert_refused_whole(&format!("{model}{nested}"), &event(lines), expected);
    }
    let kept = format!(
        "{model}{nested}for c in \"x\":\n{}",
        indented(&event(&["a = 5", "b = deep"]), 4)
    );
    let mut runtime = runtime_with(&kept);
    assert_eq!(run_in(&mut runtime, "a"), Ok(json!(5)));
}

#[test]
fn a_parameter_keeps_its_value_after_a_failed_suite_as_after_a_failed_try() {
    for (body, expected) in [
        ("together:\n            n = 5\n            a = missing", 5),
        ("n = 5\n        throw 1", 5),
        ("together:\n            a = missing\n            n = 5", 1),
    ] {
        let source = format!(
            "a = 0\ndef f(n):\n    try:\n        {body}\n    catch e: pass\n    return n\n[f(1), a]"
        );
        assert_eq!(evaluate(&source), json!([expected, 0]), "{source}");
    }
}

#[test]
fn each_changed_fact_gains_one_version() {
    let model = "x = 1\ny = 1\nk = 5\n";
    let mut runtime = runtime_with(model);
    run_in(&mut runtime, &event(&["x = 2", "y = 2", "k = 5"])).unwrap();
    run_in(&mut runtime, &event(&["x = 3", "y = 3"])).unwrap();
    let query = "[x@0, x@1, x@2, y@1, y@2, x@previous, k@first]";
    assert_eq!(
        run_in(&mut runtime, query),
        Ok(json!([1, 2, 3, 2, 3, 2, 5]))
    );
    let mut other = runtime_with(model);
    for source in ["x := 2", "y := 2", "k := 5", "x := 3", "y := 3"] {
        run_in(&mut other, source).unwrap();
    }
    assert_eq!(run_in(&mut other, query), Ok(json!([1, 2, 3, 2, 3, 2, 5])));
    for name in ["x", "y", "k"] {
        for version in ["@previous", "@3", "@2", "@1"] {
            let query = format!("{name}{version}");
            assert_eq!(
                run_in(&mut runtime, &query),
                run_in(&mut other, &query),
                "{query}"
            );
        }
    }
}

#[test]
fn the_value_is_that_of_the_last_statement() {
    let model = format!("{ITEMS}a = 1\nm = 2\n");
    for (lines, expected) in [
        (&["a = 5"][..], json!(5)),
        (&["a = 5", "m = 6"][..], json!(6)),
        (&["a = 5", "assert(a, 1)"][..], json!(5)),
        (&["a + 1"][..], json!(2)),
        (&["pass"][..], json!(null)),
        (&["a = 5", "pass"][..], json!(null)),
        (&["if a > 0: a = 5", "else: a = 6"][..], json!(5)),
        (&["a = 5", "if a > 3: a = 6"][..], json!(null)),
        (&["a = 5", "for x in Item: x.q = 1"][..], json!(null)),
        (&["a = 5", "repeat 2: pass"][..], json!(null)),
        (&["a = 5", "m ??:= 1"][..], json!(null)),
        (&["a = i"][..], json!({"id": "i", "q": 3})),
    ] {
        assert_eq!(
            evaluate(&format!("{model}{}", event(lines))),
            expected,
            "{lines:?}"
        );
    }
}

#[test]
fn a_suite_costs_one_step_more_than_its_statements_and_its_changes_cost_none() {
    let model = "class Cell\nrepeat 3 as i: Cell(x=i)\na = 1\nb = 2\ndef same(v): return v\n";
    let base = steps(model);
    for (lines, cost) in [
        ("pass", 1),
        ("a = 5", 1),
        ("a = 5\nb = 6", 2),
        ("a, b = [b, a]", 2),
        ("a = same(5)", 3),
        ("if a > 0: b = 5", 2),
        ("if a > 1:\n    b = 5\nelif a > 0:\n    b = 6", 3),
        ("for c in Cell: c.x = 1", 7),
        ("repeat 3: a", 7),
        ("repeat 3 as i: Cell[i].x = 1", 7),
        ("assert(a, 1)", 1),
    ] {
        let suite = format!("together:\n{}", indented(lines, 4));
        assert_eq!(
            steps(&format!("{model}{suite}")) - base,
            cost + 1,
            "{lines}"
        );
    }
    let ruled = "a = 1\nb = 1\nsum = a + b\nif sum > 0: a\n";
    let base = steps(ruled);
    assert_eq!(steps(&format!("{ruled}a := 2\nb := 2")) - base, 8);
    let pair = event(&["a := 2", "b := 2"]);
    assert_eq!(steps(&format!("{ruled}{pair}")) - base, 6);
    let law = "a = 1\ntwice = a * 2\n";
    for (lines, cost) in [
        (["a = 5", "twice = 7"], 3),
        (["twice = 7", "a = 5"], 3),
        (["a = 5", "b = 7"], 4),
    ] {
        let source = format!("{law}{}", event(&lines));
        assert_eq!(steps(&source) - steps(law), cost, "{source}");
    }
    let total = |count: usize| {
        let model = format!(
            "class Cell\nrepeat {count} as i: Cell(x=i)\n$Cell.y = $Cell.x * 2\ntotal = Cell.sum(c -> c.y)\n"
        );
        steps(&format!(
            "{model}together:\n    for c in Cell: c.x = c.x + 1"
        )) - steps(&model)
    };
    let [ten, twenty, forty] = [10, 20, 40].map(total);
    assert_eq!(forty - twenty, 2 * (twenty - ten));
    assert_eq!(twenty - ten, 4 * 10);
}

#[test]
fn a_suite_records_no_dependency_for_anything_that_runs_it() {
    let model = "go = 1\nshown = 0\nx = 1\ny = 2\no = {v: 3}\ndef act(n):\n    together:\n        x = y\n        o.v = y\n    return n\n";
    for (statement, key, expected) in [
        (
            "if go:\n    together:\n        x = y\n        if o.v > 1: shown = y",
            "if(go)",
            &["go"][..],
        ),
        ("r = act(go)", "r", &["act", "go"][..]),
    ] {
        let mut runtime = runtime_with(model);
        run_in(&mut runtime, statement).unwrap();
        assert_eq!(dependencies(&runtime, key), expected, "{statement}");
        let filed = NodeKey::variable(key);
        let observed = runtime.graph.shape_dependencies(&filed).count();
        assert_eq!(observed, 0, "{statement}");
        run_in(&mut runtime, "y := 7").unwrap();
        assert_eq!(run_in(&mut runtime, "[x, y]"), Ok(json!([2, 7])));
    }
    let mut runtime = runtime_with(model);
    run_in(
        &mut runtime,
        "{\n    together:\n        x = y\n        o.v = 1\n}",
    )
    .unwrap();
    assert_eq!(
        dependencies(&runtime, "block(together{x=y;o.v=1})"),
        [""; 0]
    );
    run_in(&mut runtime, SWAP.replace(['a', 'b'], "x").as_str()).unwrap_err();
    for name in ["x", "y", "shown"] {
        assert_eq!(dependencies(&runtime, name), [""; 0], "{name}");
    }
    let rules = run_in(&mut runtime, "(why x).map(s -> [s.node, s.state])");
    assert_eq!(rules, Ok(json!([["x", "stated"]])));
}

#[test]
fn a_suite_in_a_cascade_joins_it() {
    let model = "go = 0\na = 1\nb = 2\nsum = a + b\nlate = 0\nseen = \"\"\nif sum > 0: seen := seen + \"s\"\n";
    for (body, late) in [
        ("together:\n        a = 10\n        b = 20", 3),
        ("a := 10\n    b := 20", 3),
    ] {
        let source = format!(
            "{model}if go > 0:\n    {body}\n    late := sum\n    early = a\ngo = 1\n[sum, late, early, seen]"
        );
        assert_eq!(evaluate(&source), json!([30, late, 10, "ss"]), "{source}");
    }
    let outside = format!(
        "{model}{}late := sum\n[sum, late, seen]",
        event(&["a = 10", "b = 20"])
    );
    assert_eq!(evaluate(&outside), json!([30, 30, "ss"]));
    let function = format!(
        "{model}def act():\n    together:\n        a = 10\n        b = 20\n    return sum\nact()"
    );
    assert_eq!(evaluate(&function), json!(30));
    let looped = format!(
        "{model}for c in \"xy\":\n    together:\n        a = b\n        b = a + b\n    late := sum\n[a, b, late]"
    );
    assert_eq!(evaluate(&looped), json!([3, 5, 8]));
}

#[test]
fn an_unchanged_fact_wakes_its_rules_only_outside_a_cascade() {
    for fact in ["a", "p.x"] {
        let same = format!("{fact} = 1");
        let model = format!(
            "a = 1\np = {{x: 1}}\nb = 1\nruns = 0\ngo = false\nif {fact} + b > 0: runs += 1\n"
        );
        let suite = event(&[&same]);
        let within = |body: &str| format!("if go:\n{}go = true\n", indented(body, 4));
        for (change, expected) in [
            (suite.clone(), 2),
            (event(&[&same, "b = 1"]), 2),
            (format!("for c in \"xy\":\n{}", indented(&suite, 4)), 3),
            (within(&suite), 1),
            (within(&event(&[&same, "b = 2"])), 2),
            (within(&event(&[&format!("{fact} = 5")])), 2),
            (within(&format!("{fact} := 1\n")), 1),
        ] {
            let source = format!("{model}{change}runs");
            assert_eq!(evaluate(&source), json!(expected), "{source}");
        }
    }
    let reader = "class Cell\na = Cell(go=false)\nruns = 0\nif !a.k: runs += 1\n";
    for body in [
        "together:\n    $Cell.k = $Cell.k@first",
        "$Cell.k := $Cell.k@first",
    ] {
        let source = format!(
            "{reader}if $Cell.go:\n{}\na.go = true\nruns",
            indented(body, 4)
        );
        assert_eq!(evaluate(&source), json!(1), "{source}");
    }
}

#[test]
fn a_class_level_rule_carries_out_an_event_for_each_instance() {
    let model = "class Light\nl = Light(on=true, t=1)\nm = Light(on=true, t=1)\nif $Light.on and $Light.t == 0: throw \"dark\"\n";
    let rule =
        "if $Light.t > 5:\n    together:\n        $Light.t = 0\n        $Light.on = $Light.t < 5\n";
    assert_eq!(
        evaluate(&format!("{model}{rule}l.t = 6\n[l.on, l.t, m.on, m.t]")),
        json!([false, 0, true, 1])
    );
    let mentioned = "class Cell\nready = false\nif ready:\n    together:\n        $Cell.x = $Cell.y\n        $Cell.y = $Cell.x\na = Cell(x=1, y=2)\nb = Cell(x=3, y=4)\nready := true\n[a.x, a.y, b.x, b.y]";
    assert_eq!(evaluate(mentioned), json!([2, 1, 4, 3]));
    let block = "class Cell\na = Cell(n=3)\n{\n    together:\n        $Cell.x = $Cell.n\n        $Cell.y = $Cell.n + 1\n}\nb = Cell(n=5)\n[a.x, a.y, b.x, b.y]";
    assert_eq!(evaluate(block), json!([3, 4, 5, 6]));
    let reading = |body: &str| {
        format!(
            "class Cell\na = Cell(n=3)\nb = Cell(n=5)\ns = 0\n{{\n    together:\n{}\n}}\n[b.x, s]",
            indented(body, 8)
        )
    };
    for body in [
        "$Cell.x = a.n",
        "$Cell.x = 1\ns = a.n",
        "if a.n > 1: $Cell.x = 1",
    ] {
        assert_eq!(
            failure(&reading(body)),
            "SyntaxError: Cannot define class declaration in non-class block",
            "{body}"
        );
    }
    assert_eq!(evaluate(&reading("s = a.n + $Cell.n")), json!([null, 8]));
    assert_eq!(
        evaluate(&reading("a = $Cell.n\n$Cell.x = a")),
        json!([3, 0])
    );
    let waiting = "class Cell\na = Cell(go=false)\nif $Cell.go:\n    together:\n        $Cell.k = $Cell.k@first\n        $Cell.n = 1\na.go = true\na.k := 5\n[a.k, a.k@first, a.n]";
    assert_eq!(evaluate(waiting), json!([5, 5, 1]));
    for lines in [
        ["$Cell.k = $Cell.k@first", "$Cell.k = 5"],
        ["$Cell.k = 5", "$Cell.k = $Cell.k@first"],
    ] {
        let source = format!(
            "class Cell\na = Cell(go=false)\nif $Cell.go:\n{}a.go = true",
            indented(&event(&lines), 4)
        );
        assert_eq!(failure(&source), twice("a.k"), "{source}");
    }
    let implicit = "class Cell\na = Cell(x=1, y=2, go=false)\nif $Cell.go:\n    together:\n        .x = .y\n        .y = .x\na.go = true\n[a.x, a.y]";
    assert_eq!(evaluate(implicit), json!([2, 1]));
    let method = "class Point:\n    def flip():\n        together:\n            this.x = this.y\n            this.y = this.x\np = Point(x=1, y=2)\np.flip()\n[p.x, p.y]";
    assert_eq!(evaluate(method), json!([2, 1]));
    let declared = "TypeError: Cannot declare a class-level rule inside together";
    let assigned = "TypeError: Cannot use ':=' on a class-level property";
    for (line, error) in [
        ("$Item.q = 5", declared),
        ("Item.q = 5", declared),
        ("if $Item.q > 1: a = 5", declared),
        ("if a: $Item.q = 5", declared),
        ("$Item.q := 5", assigned),
        ("$Item.q ??:= 5", assigned),
        ("$Item.q &&:= 5", assigned),
    ] {
        assert_refused_whole(&format!("{ITEMS}a = 1\n"), &event(&["a = 2", line]), error);
    }
    let overridden = "class Item\n$Item.q = $Item.p * 2\ni = Item(p=1)\ni.q = 9\nif $Item.p > 5:\n    together:\n        $Item.q = 0\n        $Item.r = 1\ni.p = 6\n[i.q, i.r]";
    let plain = overridden.replace(
        "    together:\n        $Item.q = 0\n        $Item.r = 1",
        "    $Item.q = 0\n    $Item.r = 1",
    );
    assert_eq!(evaluate(overridden), evaluate(&plain));
}

#[test]
fn one_assignment_in_a_suite_is_a_value_assignment_in_its_place() {
    let model = "class Thing\nprice = 2\nv = 3\nruns = 0\nseen = 0\ntotal = price * 2\ntwice = total * 2\nta = Thing(x=6, y=1)\ntb = Thing(x=2, y=2)\n$Thing.s = $Thing.x + $Thing.y\nta.x = price * 3\nbox = {w: 1, h: 2}\nif v > 0: runs += 1\nif twice > 0: seen += 1\n";
    let follow = "price := 10\nv := 8\ntb.x := 9";
    for (target, value) in [
        ("total", "5"),
        ("total", "price + v"),
        ("v", "v + 1"),
        ("v", "3"),
        ("v", "twice"),
        ("price", "price + 1"),
        ("v", "null"),
        ("v", "box.none"),
        ("v", "[price, v]"),
        ("v", "tb"),
        ("v", "(n -> n + 1)"),
        ("tb.x", "tb.x + v"),
        ("ta.x", "1"),
        ("box.w", "box.h"),
        ("tb.z", "price"),
        ("ta.s", "100"),
        ("fresh", "price * 2"),
        ("v", "missing"),
        ("missing.x", "1"),
        ("tb.y", "tb.y@previous"),
        ("tb.k", "tb.k@first"),
    ] {
        for place in [
            "{0}",
            "for c in \"xy\":\n{1}",
            "repeat 2:\n{1}",
            "try:\n{1}\ncatch e: pass",
            "try: throw 1\ncatch e:\n{1}",
            "defer:\n{1}\nw = 1",
            "suppose price = 7:\n{1}\n    q = 1",
        ] {
            let mut suite = runtime_with(model);
            let mut plain = suite.clone();
            let held = placed(place, &format!("together:\n    {target} = {value}"));
            let assigned = placed(place, &format!("{target} := {value}"));
            assert_eq!(
                run_in(&mut suite, &held),
                run_in(&mut plain, &assigned),
                "{held}"
            );
            runtime_equivalence::assert_equivalent(&suite, None, &plain, None);
            assert_eq!(
                run_in(&mut suite, follow),
                run_in(&mut plain, follow),
                "{held}"
            );
            runtime_equivalence::assert_equivalent(&suite, None, &plain, None);
        }
    }
}

#[test]
fn nesting_and_recursion_end_in_a_value_or_a_typed_error() {
    on_a_large_stack(|| {
        let limits = [
            "TypeError: Maximum expression depth exceeded",
            "TypeError: Maximum statement depth exceeded",
            "SyntaxError: Expressions are nested too deeply",
            "SyntaxError: Statements are nested too deeply",
        ];
        let nest = |header: &str, count: usize| {
            let mut lines = vec!["a = 1".to_string(), "together:".to_string()];
            for level in 0..count {
                let header = header.replace('#', &level.to_string());
                lines.push(format!("{:width$}{header}", "", width = 4 * (level + 1)));
            }
            lines.push(format!("{:width$}a = 2", "", width = 4 * (count + 1)));
            lines.push("a".to_string());
            lines.join("\n")
        };
        for header in [
            "if a > 0:",
            "for c# in \"x\":",
            "repeat 1:",
            "repeat 1 as i#:",
        ] {
            for count in [1, 10, 40, 58, 60, 62, 64, 100] {
                match outcome(&nest(header, count)) {
                    Ok(value) => assert_eq!(value, json!(2), "{header} {count}"),
                    Err(error) => {
                        assert!(count > 40, "{header} {count}: {error}");
                        assert!(
                            limits.contains(&error.as_str()),
                            "{header} {count}: {error}"
                        );
                    }
                }
            }
        }
        for body in [
            "    together:\n        n = f(n - 1) + 1 if n > 0 else 0\n    return n",
            "    together:\n        if n > 0:\n            n = f(n - 1) + 1\n    return n",
            "    together:\n        for c in \"x\":\n            if n > 0: n = f(n - 1) + 1\n    return n",
            "    together:\n        repeat 1 as k:\n            if n > 0: n = f(n - 1) + 1\n    return n",
            "    together:\n        n = [n].map(m -> f(m - 1) + 1 if m > 0 else 0)[0]\n    return n",
        ] {
            for count in [0, 5, 20, 30, 60, 100, 190, 500, 5_000] {
                let source = format!("def f(n):\n{body}\nf({count})");
                match outcome(&source) {
                    Ok(value) => assert_eq!(value, json!(count), "{source}"),
                    Err(error) => {
                        assert!(count > 20, "{source}\n{error}");
                        assert!(limits.contains(&error.as_str()), "{source}\n{error}");
                    }
                }
            }
        }
        let rules = |count: usize| {
            let mut source: String = (0..=count).map(|index| format!("v{index} = 0\n")).collect();
            for index in 0..count {
                let next = index + 1;
                source.push_str(&format!(
                    "if v{index} > 0:\n    together:\n        v{next} = v{index}\n"
                ));
            }
            format!("{source}v0 = 1\nv{count}")
        };
        for count in [5, 100, 400] {
            assert_eq!(outcome(&rules(count)), Ok(json!(1)), "{count}");
        }
        let first_refused = |inner: Stmt| {
            (1..400)
                .find_map(|depth| {
                    let nested = (0..depth).fold(inner.clone(), |body, _| Stmt::Block(vec![body]));
                    let error = carry_out(&mut Runtime::new(), &nested).err()?;
                    Some((depth, error.to_string()))
                })
                .expect("nesting is bounded")
        };
        let (depth, error) = first_refused(Stmt::Pass);
        assert_eq!(error, "TypeError: Maximum statement depth exceeded");
        assert_eq!(
            first_refused(Stmt::Together(vec![Stmt::Pass])),
            (depth - 1, error)
        );
    });
}

struct Generator(u64);

impl Generator {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len() as u64) as usize]
    }
}

type World = BTreeMap<String, i64>;

#[derive(Clone)]
enum Term {
    Number(i64),
    Fact(String),
    Member(&'static str),
    Sum(Box<Term>, Box<Term>),
    Difference(Box<Term>, Box<Term>),
}

impl Term {
    fn grown(random: &mut Generator, facts: &[&str], in_loop: bool, depth: u32) -> Self {
        match random.below(if depth == 0 { 3 } else { 6 }) {
            0 => Term::Number(random.below(9) as i64 - 3),
            1 if in_loop => Term::Member(random.pick(&["x", "y"])),
            1 | 2 => Term::Fact(random.pick(facts).to_string()),
            3 | 4 => Term::Sum(
                Box::new(Term::grown(random, facts, in_loop, depth - 1)),
                Box::new(Term::grown(random, facts, in_loop, depth - 1)),
            ),
            _ => Term::Difference(
                Box::new(Term::grown(random, facts, in_loop, depth - 1)),
                Box::new(Term::grown(random, facts, in_loop, depth - 1)),
            ),
        }
    }

    fn source(&self) -> String {
        match self {
            Term::Number(number) if *number < 0 => format!("(0 - {})", -number),
            Term::Number(number) => number.to_string(),
            Term::Fact(name) => name.clone(),
            Term::Member(name) => format!("it.{name}"),
            Term::Sum(left, right) => format!("({} + {})", left.source(), right.source()),
            Term::Difference(left, right) => format!("({} - {})", left.source(), right.source()),
        }
    }

    fn value(&self, world: &World, member: Option<&str>) -> i64 {
        match self {
            Term::Number(number) => *number,
            Term::Fact(name) => world[name],
            Term::Member(name) => world[&format!("{}.{name}", member.unwrap())],
            Term::Sum(left, right) => left.value(world, member) + right.value(world, member),
            Term::Difference(left, right) => left.value(world, member) - right.value(world, member),
        }
    }
}

enum Line {
    Assign(String, &'static str, Term),
    Branch(Term, Vec<Line>, Vec<Line>),
    Members(&'static str, Term),
}

const FACTS: [&str; 7] = ["a", "b", "c", "p.x", "p.y", "q.x", "q.y"];
const READS: [&str; 9] = ["a", "b", "c", "p.x", "p.y", "q.x", "q.y", "sum", "wide"];

fn derived(mut world: World) -> World {
    let sum = world["a"] + world["b"] * 2;
    let wide = sum - world["p.x"];
    world.insert("sum".to_string(), sum);
    world.insert("wide".to_string(), wide);
    world
}

fn grown(random: &mut Generator, depth: u32) -> Vec<Line> {
    (0..=random.below(3))
        .map(|_| match random.below(if depth == 0 { 4 } else { 7 }) {
            0..=3 => Line::Assign(
                random.pick(&FACTS).to_string(),
                match random.below(4) {
                    0 | 1 => "=",
                    2 => "+=",
                    _ => ":=",
                },
                Term::grown(random, &READS, false, 2),
            ),
            4 | 5 => Line::Branch(
                Term::grown(random, &READS, false, 1),
                grown(random, depth - 1),
                grown(random, depth - 1),
            ),
            _ => Line::Members(
                if random.below(2) == 0 { "x" } else { "y" },
                Term::grown(random, &READS, true, 2),
            ),
        })
        .collect()
}

fn written(lines: &[Line], width: usize, out: &mut Vec<String>) {
    let pad = " ".repeat(width);
    for line in lines {
        match line {
            Line::Assign(fact, operator, term) => {
                out.push(format!("{pad}{fact} {operator} {}", term.source()));
            }
            Line::Branch(term, then, other) => {
                out.push(format!("{pad}if {} > 0:", term.source()));
                written(then, width + 4, out);
                out.push(format!("{pad}else:"));
                written(other, width + 4, out);
            }
            Line::Members(name, term) => {
                out.push(format!(
                    "{pad}for it in Point: it.{name} = {}",
                    term.source()
                ));
            }
        }
    }
}

fn keep(changes: &mut World, fact: String, value: i64) -> Result<(), String> {
    match changes.insert(fact.clone(), value) {
        Some(_) => Err(fact),
        None => Ok(()),
    }
}

fn computed(lines: &[Line], old: &World, changes: &mut World) -> Result<(), String> {
    for line in lines {
        match line {
            Line::Assign(fact, operator, term) => {
                let start = if *operator == "+=" { old[fact] } else { 0 };
                keep(changes, fact.clone(), start + term.value(old, None))?;
            }
            Line::Members(name, term) => {
                for member in ["p", "q"] {
                    let value = term.value(old, Some(member));
                    keep(changes, format!("{member}.{name}"), value)?;
                }
            }
            Line::Branch(term, then, other) => {
                let taken = if term.value(old, None) > 0 {
                    then
                } else {
                    other
                };
                computed(taken, old, changes)?;
            }
        }
    }
    Ok(())
}

#[test]
fn generated_events_end_as_a_model_of_their_own_says() {
    let mut random = Generator(0x9E37_79B9_7F4A_7C15);
    let mut kinds = [0; 3];
    for number in 0..600 {
        let mut world: World = FACTS
            .iter()
            .map(|fact| (fact.to_string(), random.below(12) as i64 - 4))
            .collect();
        world = derived(world);
        let lines = grown(&mut random, 2);
        let mut text = Vec::new();
        written(&lines, 4, &mut text);
        let bound = world["wide"] + random.below(12) as i64;
        let model = format!(
            "class Point\na = {}\nb = {}\nc = {}\np = Point(x={}, y={})\nq = Point(x={}, y={})\nsum = a + b * 2\nwide = sum - p.x\nruns = 0\nif sum > 0 - 1000: runs += 1\nif wide > {bound}: throw \"too wide\"\n",
            world["a"], world["b"], world["c"], world["p.x"], world["p.y"], world["q.x"], world["q.y"]
        )
        .replace("=-", "=0 - ")
        .replace("= -", "= 0 - ")
        .replace("> -", "> 0 - ");
        let suite = format!("together:\n{}\n", text.join("\n"));
        let query = "[a, b, c, p.x, p.y, q.x, q.y, sum, wide, runs]";
        let mut changes = World::new();
        let result = computed(&lines, &world, &mut changes);
        let mut after = world.clone();
        after.extend(changes);
        let after = derived(after);
        let mut runtime = runtime_with(&model);
        let untouched = runtime.clone();
        let answer = run_in(&mut runtime, &suite);
        match result {
            Err(fact) => {
                kinds[0] += 1;
                assert_eq!(answer, Err(twice(&fact)), "{number}\n{model}{suite}");
            }
            Ok(()) if after["wide"] > bound => {
                kinds[1] += 1;
                assert_eq!(
                    answer,
                    Err("too wide".to_string()),
                    "{number}\n{model}{suite}"
                );
            }
            Ok(()) => {
                kinds[2] += 1;
                assert!(answer.is_ok(), "{number}\n{model}{suite}{answer:?}");
                let runs = 1 + i64::from(after["sum"] != world["sum"]);
                let expected: Vec<i64> = READS
                    .iter()
                    .map(|fact| after[*fact])
                    .chain([runs])
                    .collect();
                assert_eq!(
                    run_in(&mut runtime, query),
                    Ok(json!(expected)),
                    "{number}\n{model}{suite}"
                );
                continue;
            }
        }
        runtime_equivalence::assert_equivalent(&runtime, None, &untouched, None);
    }
    assert!(kinds.iter().all(|count| *count > 40), "{kinds:?}");
}

struct Workspace(PathBuf);

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-simultaneous-updates-{label}-{}",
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

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn files_run_events_in_every_mode() {
    let workspace = Workspace::new("files");
    let model = "a = 1\nb = 2\nsum = a + b\n";
    for options in [
        &[][..],
        &["--json"][..],
        &["--graph"][..],
        &["--dot"][..],
        &["--state"][..],
        &["--json", "--state"][..],
        &["--check"][..],
    ] {
        let together = workspace.run(&format!("{model}{SWAP}\nsum"), options);
        let stated = workspace.run(&format!("{model}a := 2\nb := 1\nsum"), options);
        assert!(together.status.success(), "{options:?} {together:?}");
        assert_eq!(stdout_of(&together), stdout_of(&stated), "{options:?}");
    }
    let graph = workspace.run(
        &format!("{model}{{\n    together:\n        a = b\n        b = sum\n}}"),
        &["--graph"],
    );
    assert!(
        stdout_of(&graph).contains("block(together{a=b;b=sum})"),
        "{graph:?}"
    );
    let failing = format!("{model}together:\n    a = 5\n    a = 6");
    let error = workspace.run(&failing, &[]);
    assert_eq!(error.status.code(), Some(1));
    assert_eq!(
        stderr_of(&error).trim_end(),
        "TypeError: Cannot assign 'a' twice inside together (line 4, column 1)"
    );
    let error = workspace.run(&failing, &["--error-format", "json"]);
    let report: serde_json::Value = serde_json::from_str(stderr_of(&error).trim()).unwrap();
    assert_eq!(report["message"], "Cannot assign 'a' twice inside together");
    assert_eq!(report["kind"], "TypeError");
    assert_eq!((&report["line"], &report["column"]), (&json!(4), &json!(1)));
    let refused = workspace.run(
        &format!("{model}together:\n    a = 5\n    if b:\n        return a"),
        &["--check", "--error-format", "json"],
    );
    let report: serde_json::Value = serde_json::from_str(stderr_of(&refused).trim()).unwrap();
    assert_eq!(report["message"], "Cannot use 'return' inside together");
    assert_eq!(report["kind"], "SyntaxError");
    assert_eq!((&report["line"], &report["column"]), (&json!(7), &json!(9)));
    let program = format!("{model}{SWAP}\nsum");
    let needed = steps(&program);
    let enough = workspace.run(&program, &["--max-steps", &needed.to_string()]);
    assert!(enough.status.success(), "{enough:?}");
    let short = workspace.run(&program, &["--max-steps", &(needed - 1).to_string()]);
    assert!(
        stderr_of(&short).contains("TypeError: Step limit exceeded"),
        "{short:?}"
    );
}

#[test]
fn a_session_holds_a_suite_until_it_is_complete_and_undoes_it_as_one_input() {
    let workspace = Workspace::new("session");
    let session = "a = 1\nb = 2\nsum = a * 10 + b\ntogether:\n    a = b\n    b = a\n\nsum\n.undo\nsum\ntogether:\n    a = 5\n    a = 6\n\nsum\nfor c in \"x\":\n    together:\n        a = b\n        b = a\n\nsum\ntogether = 3\ntogether\n.exit\n";
    for newline in ["\n", "\r\n"] {
        let output = workspace.session(&["--plain"], &session.replace('\n', newline));
        assert!(output.status.success(), "{output:?}");
        assert!(
            stdout_of(&output)
                .ends_with("1\n2\n12\n1\n21\nUndid 'together: ...'.\n12\n12\nnull\n21\n3\n3\n"),
            "{}",
            stdout_of(&output)
        );
        assert_eq!(
            stderr_of(&output).trim_end(),
            "TypeError: Cannot assign 'a' twice inside together (line 1, column 1)"
        );
    }
}

#[test]
fn a_saved_session_replays_its_events() {
    let workspace = Workspace::new("saved");
    let inputs = [
        "a = 1",
        "b = 2",
        "seen = []",
        "if a: seen.push([a, b])",
        "together:\n    a = b\n    b = a",
        "together:\n    a = 9\n    if b > 0: b = 8",
    ];
    let query = "seen";
    let typed: String = inputs
        .iter()
        .map(|input| {
            if input.contains('\n') {
                format!("{input}\n\n")
            } else {
                format!("{input}\n")
            }
        })
        .collect();
    let saving = workspace.session(
        &["--plain", "--json"],
        &format!("{typed}{query}\n.save saved.nuc\n.state\n.dot\n"),
    );
    assert!(saving.status.success(), "{saving:?}");
    let stdout = stdout_of(&saving);
    let expected = "[[1.0,2.0],[2.0,1.0],[9.0,8.0]]";
    assert!(stdout.contains(&format!("\n{expected}\n")), "{stdout}");
    assert!(stdout.contains("Saved 6 inputs to saved.nuc."), "{stdout}");
    assert!(stdout.contains("digraph \"logic graph\""), "{stdout}");
    let saved = std::fs::read_to_string(workspace.0.join("saved.nuc")).unwrap();
    assert_eq!(saved, format!("{}\n", inputs.join("\n")));
    let loaded = workspace.session(
        &["--plain", "--json"],
        &format!(".load saved.nuc\n{query}\n"),
    );
    assert_eq!(stdout_of(&loaded).lines().next_back(), Some(expected));
    let run = workspace.run(&format!("{saved}{query}\n"), &["--json"]);
    assert_eq!(stdout_of(&run).trim_end(), expected);
}

#[test]
fn the_synthesized_records_hold_events_and_return() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.256.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.into_iter().enumerate() {
        assert_eq!(record.id, format!("synth-256-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(suites(&record.code) > 0, "{}", record.id);
        assert!(
            parse(&control(&record.code)).is_err(),
            "{} needs the statement",
            record.id
        );
        let returns = record.returns.expect("a record returns");
        let expected: serde_json::Value = serde_json::from_str(&returns).unwrap();
        assert_eq!(evaluate(&record.code), expected, "{}", record.id);
        assert_ne!(
            outcome(&flattened(&record.code)),
            Ok(expected),
            "{} needs the event",
            record.id
        );
    }
}

#[test]
fn values_of_every_kind_are_held_as_facts() {
    let mut runtime = runtime_with(&format!("{ITEMS}o = {{x: 1}}\n"));
    run_in(
        &mut runtime,
        &event(&[
            "text = \"t\"",
            "truth = true",
            "none = null",
            "list = [1, [2]]",
            "object = o",
            "thing = i",
            "kind = Item",
            "date = Date(5)",
        ]),
    )
    .unwrap();
    for (name, expected) in [
        ("text", json!("t")),
        ("truth", json!(true)),
        ("none", json!(null)),
        ("list", json!([1, [2]])),
        ("object", json!({"x": 1})),
        ("thing.q", json!(3)),
        ("kind.length", json!(2)),
    ] {
        assert_eq!(run_in(&mut runtime, name), Ok(expected), "{name}");
        let root = name.split('.').next().unwrap();
        assert!(runtime.graph.contains(&NodeKey::variable(root)), "{root}");
        assert_eq!(dependencies(&runtime, root), [""; 0], "{root}");
    }
    assert_eq!(
        runtime.state.variable("date").map(ToString::to_string),
        Some(Value::Date(5).to_string())
    );
    run_in(&mut runtime, "o.x := 9\ni.q := 8").unwrap();
    assert_eq!(
        run_in(&mut runtime, "[object.x, thing.q]"),
        Ok(json!([9, 8]))
    );
}

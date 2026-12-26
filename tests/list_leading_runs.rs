mod common;

use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid splits a list at the first item a predicate rejects with takeWhile and dropWhile",
    "Nucleoid takes the leading run of a class population in population order with takeWhile",
    "Nucleoid applies dropWhile in a class level rule and rolls back a receiver that is not a list",
];
const REFERENCE_TITLE: &str =
    "Nucleoid strips the leading zeros of every row of a grid with dropWhile";
const README_TITLE: &str = "TakeWhile keeps the readings before the first fault live";
const EXAMPLES_TITLE: &str = "DropWhile keeps the tasks waiting behind a blocked task live";
const NAMES: [&str; 2] = ["takeWhile", "dropWhile"];

const COUNTERPARTS: [(&str, &str, &str); 6] = [
    (
        SPEC_TITLES[0],
        "cool = temps.takeWhile(t -> t < limit)\nrest = temps.dropWhile(t -> t < limit)",
        "cut = temps.map(t -> t < limit).concat(false).indexOf(false)\ncool = temps[:cut]\nrest = temps[cut:]",
    ),
    (
        SPEC_TITLES[1],
        "Step.takeWhile(s -> s.done)",
        "Step[:Step.map(s -> !s.done).concat(true).indexOf(true)]",
    ),
    (
        SPEC_TITLES[2],
        "$Log.lines.dropWhile(n -> n == 0)",
        ".lines[.lines.map(n -> n == 0).concat(false).indexOf(false):]",
    ),
    (
        REFERENCE_TITLE,
        "row.dropWhile(c -> c == 0)",
        "row[row.map(c -> c == 0).concat(false).indexOf(false):]",
    ),
    (
        README_TITLE,
        "readings.takeWhile(r -> r < 50)",
        "readings[:readings.map(r -> r < 50).concat(false).indexOf(false)]",
    ),
    (
        EXAMPLES_TITLE,
        "Task.dropWhile(t -> t.ready).map(t -> t.hours)",
        "Task[Task.map(t -> !t.ready).concat(true).indexOf(true):].map(.hours)",
    ),
];

const TOKENS: [(&str, usize, usize); 6] = [
    (SPEC_TITLES[0], 104, 117),
    (SPEC_TITLES[1], 64, 79),
    (SPEC_TITLES[2], 112, 126),
    (REFERENCE_TITLE, 75, 89),
    (README_TITLE, 42, 56),
    (EXAMPLES_TITLE, 77, 89),
];

const ITEMS: [&str; 16] = [
    "0",
    "1",
    "-2.5",
    "0 / 0",
    "null",
    "true",
    "false",
    "\"\"",
    "\"x\"",
    "\"0\"",
    "[]",
    "[0]",
    "{}",
    "{a: 1}",
    "o.missing",
    "Date(7)",
];

const PREDICATES: [&str; 6] = [
    "x -> x",
    "x -> !x",
    "x -> x == 0",
    "x -> typeof x == \"number\"",
    "x -> x != null",
    "x -> true",
];

const NEAR_MISSES: [&str; 10] = [
    "takewhile",
    "TakeWhile",
    "take_while",
    "dropwhile",
    "drop_while",
    "skipWhile",
    "skip_while",
    "prefix",
    "takeUntil",
    "span",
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

fn run_calls(source: &str) -> usize {
    let written = format!("{:?}", tree(source));
    NAMES
        .iter()
        .map(|name| {
            written
                .matches(&format!("property: \"{name}\" }}, arguments: "))
                .count()
        })
        .sum()
}

fn declares_run_member(source: &str) -> bool {
    let written = format!("{:?}", tree(source));
    NAMES.iter().any(|name| {
        written.contains(&format!("name: Some(\"{name}\")"))
            || written.contains(&format!("(\"{name}\", "))
            || written.contains(&format!("property: \"{name}\" }}, value: "))
    })
}

fn calls_runs(source: &str) -> bool {
    run_calls(source) > 0 && !declares_run_member(source)
}

fn counterpart(title: &str, source: &str) -> String {
    let mut spelled = source.to_string();
    for (owner, written, accepted) in COUNTERPARTS {
        if owner == title {
            assert_eq!(spelled.matches(written).count(), 1, "{title}: {written}");
            spelled = spelled.replace(written, accepted);
        }
    }
    spelled
}

fn tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap()
        .into_iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn program(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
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

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => {
            let json = runtime.serialize_json(&value).unwrap();
            Ok(integral(serde_json::from_str(&json).unwrap()))
        }
        Err(error) => Err(error.to_string()),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    let json = runtime.serialize_json(&value).unwrap();
    integral(serde_json::from_str(&json).unwrap())
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = Runtime::new()
        .run(source)
        .expect_err(&format!("{source} raises"));
    (error.kind(), error.message(), error.position())
}

#[test]
fn only_the_new_cases_call_leading_runs_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut calls = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(calls_runs(&case.source), new, "{}", case.title);
        assert!(!declares_run_member(&case.source), "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        calls += run_calls(&case.source);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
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
    assert_eq!(calls, 7);
    assert_eq!(assertions, 9);
    assert_eq!(cases, 1841);
}

#[test]
fn the_audit_finds_every_leading_run_call_and_no_declared_member() {
    for source in [
        "xs.takeWhile(f)",
        "xs.dropWhile(f)",
        "Step.takeWhile(s -> s.done)",
        "f(x).dropWhile(g)",
        "$C.xs.takeWhile(p)",
        "[1, 2].dropWhile(p)",
        "`${xs.takeWhile(p)} run`",
        "t = c ? xs.takeWhile(p) : 0",
        "ys.map(y -> y.xs.dropWhile(p))",
        "xs.takeWhile.length\nh.takeWhile(p)",
        "xs.takeWhile(f, 9)",
        "xs.reverse().dropWhile(p)",
    ] {
        assert!(calls_runs(source), "{source}");
    }
    for source in [
        "xs.filter(p)",
        "xs.takeWhile",
        "takeWhile(xs)",
        "dropWhile = xs.length",
        "\"xs.takeWhile(p)\"",
        "# xs.dropWhile(p)\nx = 1",
        "xs.take_while(p)",
        "xs.TakeWhile(p)",
        "class B:\n    def takeWhile() => 1\nB().takeWhile()",
        "o = {dropWhile: () => 1}\no.dropWhile()",
        "o = {}\no.takeWhile = x -> x\no.takeWhile(2)",
        "def dropWhile(g) => g\ndropWhile([1])",
    ] {
        assert!(!calls_runs(source), "{source}");
    }
    assert_eq!(
        run_calls("[xs.takeWhile(p), ys.dropWhile(q), z.zip(xs)]"),
        2
    );
    assert_eq!(run_calls("xs.takeWhile(p).dropWhile(q)"), 2);
}

#[test]
fn every_new_case_gives_what_its_accepted_counterpart_gives() {
    let documents = documents();
    let mut rewrites = 0;
    for (title, case_tokens, accepted_tokens) in TOKENS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is in its document"));
        let spelled = counterpart(title, &case.source);
        assert_eq!(run_calls(&spelled), 0, "{title}");
        rewrites += run_calls(&case.source);
        assert_eq!(
            (tokens(&program(&case.source)), tokens(&program(&spelled))),
            (case_tokens, accepted_tokens),
            "{title}"
        );
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            assertions,
            common::assertions::protected_assertions(&tree(&spelled)),
            "{title}"
        );
        let original = common::Case {
            title: title.to_string(),
            source: spelled,
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions.len()),
            run_checked(&original, assertions.len()),
            "{title}"
        );
    }
    assert_eq!(rewrites, 7);
}

#[test]
fn the_new_cases_stand_after_nuc_206_and_before_nuc_207() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid applies guarded quantifiers in class level rules and rolls back a failed statement",
            "Nucleoid quantifies all and any over pairs of members with binder groups",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid restricts a quantifier to the members that pass its guard",
            "Nucleoid quantifies over several binder groups at once",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Guarded quantifiers stop a locked door from standing open",
            "Binder groups stop a moving sensor in an armed zone",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Guarded quantifiers find the teams whose every starter is fit",
            "Binder groups find the teams whose members can work every shift",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} is in its document"))
        };
        let positions: Vec<usize> = own.iter().map(|title| position(title)).collect();
        assert!(positions.windows(2).all(|pair| pair[0] + 1 == pair[1]));
        assert_eq!(position(previous) + 1, positions[0], "{}", own[0]);
        assert_eq!(positions[positions.len() - 1] + 1, position(following));
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### List and population leading runs\n\n```\n")
        .expect("the language reference documents takeWhile and dropWhile");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[[3,0],[5],[],[7]]"));
    for line in [
        "items.takeWhile(p)  Name.dropWhile(p)  live leading run p accepts, and the rest from the first item it rejects (NUC 209)",
        "`takeWhile(predicate)` and `dropWhile(predicate)` ([NUC 209](nuc-0209.md)),",
        "[list and population leading runs](../nucleoid.spec.md#list-and-population-leading-runs)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let repetition = reference
        .find("\n### List and population repetition\n")
        .unwrap();
    let leading = reference
        .find("\n### List and population leading runs\n")
        .unwrap();
    let running = reference
        .find("\n### List and population running sums\n")
        .unwrap();
    assert!(repetition < leading && leading < running);
    assert!(include_str!("../FEATURES.md").contains("[NUC 209](docs/nuc-0209.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 209](nuc-0209.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (before, contract) = specification
        .split_once("\n## List and population leading runs\n")
        .expect("the specification states takeWhile and dropWhile");
    assert!(before.contains("\n## List and population repetition\n"));
    let (contract, after) = contract.split_once("\n## ").unwrap();
    assert!(after.starts_with("List and population running sums\n"));
    for title in [SPEC_TITLES[0], SPEC_TITLES[2]] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 209](docs/nuc-0209.md)",
        "`TypeError(\"takeWhile expects a function\")`",
        "`TypeError(\"dropWhile expects a function\")`",
        "`xs[:xs.map(x -> !p(x)).concat(true).indexOf(true)]`",
        "`xs.skipWhile(...)`",
        "`tests/list_leading_runs.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

#[test]
fn runs_partition_the_receiver_as_the_accepted_spelling_does() {
    let mut checked = 0;
    for predicate in PREDICATES {
        for first in ITEMS {
            for second in ITEMS {
                for third in ["0", "1", "null"] {
                    let source = format!(
                        "o = {{}}\np = {predicate}\nxs = [{first}, {second}, {third}]\n[xs.takeWhile(p), xs.dropWhile(p), xs[:xs.map(x -> !p(x)).concat(true).indexOf(true)], xs[xs.map(x -> !p(x)).concat(true).indexOf(true):], xs.takeWhile(p).concat(xs.dropWhile(p)), xs]"
                    );
                    let value =
                        outcome(&source).unwrap_or_else(|error| panic!("{source}: {error}"));
                    let parts = value.as_array().unwrap();
                    assert_eq!(parts[0], parts[2], "{source}");
                    assert_eq!(parts[1], parts[3], "{source}");
                    assert_eq!(parts[4], parts[5], "{source}");
                    checked += 1;
                }
            }
        }
    }
    assert_eq!(checked, PREDICATES.len() * ITEMS.len() * ITEMS.len() * 3);
}

#[test]
fn the_predicate_sees_only_the_item_and_stops_at_the_first_rejection() {
    for (source, expected) in [
        ("[2, 4, 5, 6].takeWhile(x -> x % 2 == 0)", json!([2, 4])),
        ("[2, 4, 5, 6].dropWhile(x -> x % 2 == 0)", json!([5, 6])),
        ("[1, 2].takeWhile(x -> true)", json!([1, 2])),
        ("[1, 2].dropWhile(x -> true)", json!([])),
        ("[1, 2].takeWhile(x -> false)", json!([])),
        ("[1, 2].dropWhile(x -> false)", json!([1, 2])),
        (
            "[[].takeWhile(x -> true), [].dropWhile(x -> true)]",
            json!([[], []]),
        ),
        (
            "[[], {}, \"a\", 0, 1].takeWhile(x -> x)",
            json!([[], {}, "a"]),
        ),
        ("[1, 0 / 0, 2].takeWhile(x -> x)", json!([1])),
        ("o = {}\n[1, 2].takeWhile(x -> o.missing)", json!([])),
        ("[1, 2].takeWhile((x, i) -> i == null)", json!([1, 2])),
        (
            "seen = []\n[1, 5, 2, 7].takeWhile(x -> seen.push(x) and x < 3)\nseen",
            json!([1, 5]),
        ),
        (
            "seen = []\n[1, 5, 2, 7].dropWhile(x -> seen.push(x) and x < 3)\nseen",
            json!([1, 5]),
        ),
        (
            "def checked(x):\n    if x > 9: throw \"BIG\"\n    return x < 3\n[1, 5, 50].takeWhile(checked)",
            json!([1]),
        ),
        (
            "xs = [1, 2, 3]\nys = xs.takeWhile(x -> true)\nys.push(4)\nxs",
            json!([1, 2, 3]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    assert_eq!(
        outcome(
            "def checked(x):\n    if x > 9: throw \"BIG\"\n    return x < 3\n[1, 50].takeWhile(x -> x < 99 and checked(x))"
        ),
        Err("BIG (line 4, column 1)".to_string())
    );
}

#[test]
fn a_missing_or_non_function_predicate_raises_even_on_an_empty_receiver() {
    for name in NAMES {
        for argument in ["", "5", "null", "\"x\"", "[1]", "{}"] {
            for receiver in ["[]", "[1, 2]", "C"] {
                let source = format!("class C\nmarks = []\n{receiver}.{name}({argument})");
                assert_eq!(
                    failure(&source),
                    (
                        ErrorKind::Type,
                        format!("{name} expects a function"),
                        Some(Position::new(3, 1))
                    ),
                    "{source}"
                );
            }
        }
    }
}

#[test]
fn arguments_are_evaluated_once_left_to_right_after_the_receiver_and_ignored() {
    for (source, expected) in [
        (
            "marks = []\nxs = [1, 2]\n[xs.takeWhile(v -> v < 2, marks.push(1), marks.push(2)), marks]",
            json!([[1], [1, 2]]),
        ),
        (
            "marks = []\nxs = [1, 2]\n[xs.dropWhile(v -> marks.push(v) and v < 2, marks.push(0)), marks]",
            json!([[2], [0, 1, 2]]),
        ),
        (
            "marks = []\nn = null\nn.takeWhile(marks.push(1))\nmarks.length",
            json!(0),
        ),
        ("n = null\nn.dropWhile()", json!(null)),
        ("n = null\ntypeof n.takeWhile()", json!("undefined")),
        ("o = {}\no.xs.dropWhile(x -> x)", json!(null)),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    for source in [
        "xs = [1, 2]\nxs.takeWhile(missing)",
        "xs = []\nxs.dropWhile(v -> v, missing)",
        "class C\nC.takeWhile(missing)",
    ] {
        assert_eq!(
            failure(source),
            (
                ErrorKind::Reference,
                "missing is not defined".to_string(),
                Some(Position::new(2, 1))
            ),
            "{source}"
        );
    }
}

#[test]
fn declarations_and_class_level_rules_stay_live_and_roll_back() {
    for (source, expected) in [
        (
            "xs = [1, 2, 5]\nt = xs.takeWhile(x -> x < 3)\nxs.shift()\nxs.shift()\nxs.push(0)\nt",
            json!([]),
        ),
        (
            "k = 2\nxs = [1, 2, 3]\nt = xs.takeWhile(v -> v < k)\nk = 10\nt",
            json!([1, 2, 3]),
        ),
        (
            "class P\na = P(v=1)\nP(v=2)\nt = P.dropWhile(p -> p.v < 2).length\na.v = 5\nP(v=1)\nt",
            json!(3),
        ),
        (
            "class Row\n$Row.head = $Row.cells.takeWhile(c -> c > 0)\nr = Row(cells=[1, 0, 2])\nr.cells.shift()\nr.head",
            json!([]),
        ),
        (
            "class Row\nRow(cells=[1, 2, 0])\n$Row.size = $Row.cells.takeWhile(c -> c > 0).length\nRow(cells=[0])\nRow.map(r -> r.size)",
            json!([2, 0]),
        ),
        (
            "def checked(v):\n    if v > 9: throw \"BIG\"\n    return v < 9\nxs = [1, 2]\nt = xs.takeWhile(checked)\ntry: xs.push(50) catch e: e\n[xs, t]",
            json!([[1, 2], [1, 2]]),
        ),
        (
            "class A\nb = A(moves=[3])\n$A.rest = $A.moves.dropWhile(m -> m > 5)\ntry: b.moves = 4 catch: 0\n[b.moves, b.rest]",
            json!([[3], [3]]),
        ),
        (
            "xs = [4, 8]\nsnap = xs.value.takeWhile(x -> x < 9)\nlive = xs.takeWhile(x -> x < 9)\nxs.push(5)\n[snap, live]",
            json!([[4, 8], [4, 8, 5]]),
        ),
        (
            "xs = [4, 8]\nlive = xs.dropWhile(x -> x < 5)\nwhatif = suppose xs.push(1): xs.dropWhile(x -> x < 5)\n[whatif, live, xs.length]",
            json!([[8, 1], [8], 2]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2]\nt = xs.takeWhile(x -> x < 2)")
        .unwrap();
    for (source, expected) in [
        ("(why t)[0].rule", json!("t = xs.takeWhile(function())")),
        ("(why t)[0].from", json!(["xs"])),
        (
            "(affects xs)[0].rule",
            json!("t = xs.takeWhile(function())"),
        ),
    ] {
        assert_eq!(outcome_in(&mut runtime, source), Ok(expected), "{source}");
    }
}

#[test]
fn a_class_population_is_a_receiver_and_its_instances_keep_their_members() {
    for (source, expected) in [
        (
            "class C\n[C.takeWhile(c -> true), C.dropWhile(c -> true)]",
            json!([[], []]),
        ),
        (
            "class C:\n    def takeWhile() => 7\nC(v=1)\nC(v=2)\n[C.takeWhile(c -> c.v < 2).length, C().takeWhile()]",
            json!([1, 7]),
        ),
        (
            "class C\nC(v=4)\nC(v=1)\nk = C\nk.dropWhile(c -> c.v > 3).map(c -> c.v)",
            json!([1]),
        ),
        (
            "class C\nC(v=4)\nC(v=1)\nC(v=2)\nC[1:].takeWhile(c -> c.v < 2).length",
            json!(1),
        ),
        ("class C\nc = C(dropWhile=3)\nc.dropWhile", json!(3)),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn only_calls_on_lists_and_populations_change() {
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2]\no = {takeWhile: x -> x + 1}\nclass B\nb = B()\nf = x -> x\nd = Date(0)\nobj = {a: 1}")
        .unwrap();
    for (source, expected) in [
        ("xs.takeWhile", Ok(json!(null))),
        ("typeof xs.dropWhile", Ok(json!("undefined"))),
        (
            "xs[\"takeWhile\"](x -> true)",
            Err("TypeError: xs[\"takeWhile\"] is not a function (line 1, column 1)"),
        ),
        ("o.takeWhile(1)", Ok(json!(2))),
        ("typeof b.takeWhile(x -> true)", Ok(json!("undefined"))),
        ("typeof obj.dropWhile(x -> true)", Ok(json!("undefined"))),
        ("x = 1\nx is takeWhile", Ok(json!("takeWhile"))),
        (
            "\"ab\".takeWhile(x -> true)",
            Err("TypeError: ab.takeWhile is not a function (line 1, column 1)"),
        ),
        (
            "(5).dropWhile(x -> true)",
            Err("TypeError: number.dropWhile is not a function (line 1, column 1)"),
        ),
        (
            "true.takeWhile(x -> true)",
            Err("TypeError: boolean.takeWhile is not a function (line 1, column 1)"),
        ),
        (
            "f.dropWhile(x -> true)",
            Err("TypeError: function.dropWhile is not a function (line 1, column 1)"),
        ),
        (
            "d.takeWhile(x -> true)",
            Err("TypeError: Date.takeWhile is not a function (line 1, column 1)"),
        ),
        (
            "Math.takeWhile([1, 2])",
            Err("TypeError: Math.takeWhile is not a function (line 1, column 1)"),
        ),
        (
            "dropWhile([1, 2])",
            Err("ReferenceError: dropWhile is not defined (line 1, column 1)"),
        ),
        ("xs.filter(x -> x < 2)", Ok(json!([1]))),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    for (source, expected) in [
        ("takeWhile = 3\ntakeWhile + 1", json!(4)),
        ("def dropWhile(x) => x * 2\ndropWhile(4)", json!(8)),
        ("p = {dropWhile: 5}\np.dropWhile", json!(5)),
        ("q = {}\nq.takeWhile = 2\nq.takeWhile", json!(2)),
        (
            "takeWhile = [1, 2]\ntakeWhile.takeWhile(x -> x < 2)",
            json!([1]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    for name in NEAR_MISSES {
        for (receiver, label) in [("xs", "xs"), ("B", "B"), ("[3]", "[3]")] {
            let error = runtime
                .run(&format!("{receiver}.{name}(x -> true)"))
                .unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{receiver}.{name}");
            assert_eq!(
                error.message(),
                format!("{label}.{name} is not a function"),
                "{receiver}.{name}"
            );
        }
    }
}

#[test]
fn calls_render_as_written_and_read_back_as_the_same_tree() {
    for template in [
        "t = xs.takeWhile(p)",
        "t = Step.dropWhile(.done)",
        "$C.head = $C.xs.takeWhile(p)",
        "f(xs.takeWhile(p), [ys.dropWhile(q)])",
        "t = xs.reverse().dropWhile(p)",
    ] {
        let written = tree(template);
        let rendered = generate_all(&written);
        assert!(rendered.contains("While("), "{rendered}");
        assert_eq!(run_calls(&rendered), run_calls(template), "{template}");
        assert_eq!(tree(&rendered), written, "{rendered}");
    }
    assert_eq!(
        generate_all(&tree("t = Step.takeWhile(s -> s.done)")),
        "t=Step.takeWhile(function())"
    );
    let statements = tree("xs.dropWhile(p)");
    let [Stmt::Expression(Expr::Call { callee, arguments })] = statements.as_slice() else {
        panic!("dropWhile parses as one call");
    };
    let Expr::Member { object, property } = callee.as_ref() else {
        panic!("dropWhile is a member call");
    };
    assert_eq!(**object, Expr::Identifier("xs".to_string()));
    assert_eq!(property, "dropWhile");
    assert_eq!(arguments.len(), 1);
    assert_eq!(
        tokenize("xs.takeWhile(p)")
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect::<Vec<_>>(),
        vec![
            Token::Identifier("xs".to_string()),
            Token::Dot,
            Token::Identifier("takeWhile".to_string()),
            Token::LeftParen,
            Token::Identifier("p".to_string()),
            Token::RightParen,
            Token::Eof,
        ]
    );
}

#[test]
fn large_lists_split_through_the_public_api() {
    let source = "xs = [1, 1, 1, 1, 1, 1, 0].repeat(2000)\nt = xs.takeWhile(x -> x > 0)\nr = xs.dropWhile(x -> x > 0)\nall = [1].repeat(14000)\n[t.length, r.length, all.takeWhile(x -> x > 0).length, all.dropWhile(x -> x > 0).length]";
    assert_eq!(outcome(source), Ok(json!([6, 13994, 14000, 0])));
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.209.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-209-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(calls_runs(&record.code), "{}", record.id);
        calls += run_calls(&record.code);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        let value = run_checked(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        );
        let expected: serde_json::Value =
            serde_json::from_str(record.returns.as_deref().unwrap()).unwrap();
        assert_eq!(value, integral(expected), "{}", record.id);
    }
    assert_eq!(calls, 14);
}

mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Spanned, Token, tokenize};
use nucleoid::lang::ast::{
    Counting, Expr, LogicalOp, Stmt, parse, parse_expression, parse_program,
};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid counts related instances with exactly in a nested quantifier",
    "Nucleoid applies exactly in class level rules and rolls back a failed statement",
    "Nucleoid counts list items with at least and follows a changed count",
    "Nucleoid keeps an at most count live as members and the population change",
];
const REFERENCE_TITLE: &str = "Nucleoid states how many instances meet a condition with at least";
const README_TITLE: &str = "Counting quantifiers keep every match to two players";
const EXAMPLES_TITLE: &str = "Counting quantifiers keep every room within its beds";

const NOTE: &str = "log = []\ndef note(x):\n    log.push(x)\n    return x\n";

struct Counterpart {
    title: &'static str,
    line: &'static str,
    spelling: &'static str,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 7] = [
    Counterpart {
        title: SPEC_TITLES[0],
        line: "staffed = all t in Team: exactly 1 w in Worker: w.team == t && w.lead",
        spelling: "$Team.ok = Worker.count(w -> w.team == $Team && w.lead) == 1\nstaffed = Team.every(.ok)",
        before: 92,
        after: 82,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        line: "$Car.ready = exactly 1 d in Driver: d.car == $Car",
        spelling: "$Car.ready = Driver.count(d -> d.car == $Car) == 1",
        before: 114,
        after: 111,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        line: "alarmed = any s in Sensor: at least limit r in s.readings: r > s.max",
        spelling: "$Sensor.hot = .readings.count(> .max) >= limit\nalarmed = Sensor.some(.hot)",
        before: 86,
        after: 82,
    },
    Counterpart {
        title: SPEC_TITLES[3],
        line: "allowed = all m in Member: at most 2 l in Loan: l.member == m",
        spelling: "$Member.ok = Loan.count(l -> l.member == $Member) <= 2\nallowed = Member.every(.ok)",
        before: 103,
        after: 94,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        line: "covered = all s in Shift: at least 2 n in Nurse: n.shift == s",
        spelling: "$Shift.ok = Nurse.count(n -> n.shift == $Shift) >= 2\ncovered = Shift.every(.ok)",
        before: 96,
        after: 87,
    },
    Counterpart {
        title: README_TITLE,
        line: "fair = all m in Match: exactly 2 p in Player: p.match == m",
        spelling: "$Match.ok = Player.count(p -> p.match == $Match) == 2\nfair = Match.every(.ok)",
        before: 95,
        after: 85,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        line: "fits = all r in Room: at most r.beds g in Guest: g.room == r",
        spelling: "$Room.ok = Guest.count(g -> g.room == $Room) <= .beds\nfits = Room.every(.ok)",
        before: 102,
        after: 94,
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

fn interpolations(raw: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut start = 0;
    while let Some(open) = raw[start..].find("${") {
        let begin = start + open + 2;
        let mut depth = 0_usize;
        let mut end = raw.len();
        for (index, character) in raw[begin..].char_indices() {
            match character {
                '{' => depth += 1,
                '}' if depth == 0 => {
                    end = begin + index;
                    break;
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        found.push(&raw[begin..end]);
        start = (end + 1).min(raw.len());
    }
    found
}

fn spanned(source: &str) -> Vec<Spanned> {
    tokenize(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn counting_prefixes(source: &str) -> usize {
    let tokens = spanned(source);
    let mut found = 0;
    for (index, token) in tokens.iter().enumerate() {
        if Counting::starting(&tokens[index..]).is_some() {
            found += 1;
        }
        if let Token::Template(raw) = &token.token {
            for interpolation in interpolations(raw) {
                found += counting_prefixes(interpolation);
            }
        }
    }
    found
}

fn writes_counting(source: &str) -> bool {
    counting_prefixes(source) > 0
}

fn lexer_tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn counted_nodes(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("Counted { counting: ")
        .count()
}

fn name(name: &str) -> Expr {
    Expr::Identifier(name.to_string())
}

fn number(value: f64) -> Expr {
    Expr::Number(value)
}

fn expression(source: &str) -> Expr {
    parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn counted(
    counting: Counting,
    count: Expr,
    binder: &str,
    collection: Expr,
    condition: Expr,
) -> Expr {
    Expr::Counted {
        counting,
        count: Box::new(count),
        binder: binder.to_string(),
        collection: Box::new(collection),
        condition: Box::new(condition),
    }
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

fn failure(source: &str) -> String {
    Runtime::new()
        .run(source)
        .expect_err("the program raises an error")
        .to_string()
}

fn syntax_error(source: &str) -> String {
    parse(source)
        .expect_err("the program does not parse")
        .to_string()
}

fn checked(runtime: &mut Runtime, source: &str) -> serde_json::Value {
    let count = common::assertions::protected_assertions(&tree(source)).len();
    let before = runtime.assertions_run();
    let value = common::check_with_count(
        runtime,
        &common::Case {
            title: "counting quantifier".to_string(),
            source: source.to_string(),
            expected: None,
        },
        count,
    )
    .unwrap_or_else(|reason| panic!("{source}\n{reason}"));
    assert_eq!(runtime.assertions_run() - before, count, "{source}");
    json_of(runtime, &value)
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    json_of(&runtime, &value)
}

fn same_run(counting: &str, spelled: &str) -> serde_json::Value {
    assert!(writes_counting(counting), "{counting}");
    assert!(counted_nodes(counting) > 0, "{counting}");
    assert!(!writes_counting(spelled), "{spelled}");
    let written = outcome(counting);
    assert_eq!(written, outcome(spelled), "{counting}");
    written.unwrap_or_else(|error| panic!("{counting}: {error}"))
}

fn dependencies(runtime: &Runtime, key: &NodeKey) -> Vec<String> {
    runtime
        .graph
        .retrieve(key)
        .unwrap_or_else(|| panic!("{key:?} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn dependency_set(runtime: &Runtime, key: &NodeKey) -> Vec<String> {
    let mut names: Vec<String> = dependencies(runtime, key)
        .into_iter()
        .map(|name| match name.strip_prefix("obj:") {
            Some(tail) => {
                let digits = tail.chars().take_while(char::is_ascii_digit).count();
                format!("obj:#{}", &tail[digits..])
            }
            None => name,
        })
        .collect();
    names.sort();
    names
}

fn assert_parity(counting: &str, spelled: &str, steps: &[&str], names: &[&str], probe: &str) {
    assert!(writes_counting(counting), "{counting}");
    assert!(!writes_counting(spelled), "{spelled}");
    let mut left = Runtime::new();
    let mut right = Runtime::new();
    assert_eq!(
        outcome_in(&mut left, counting),
        outcome_in(&mut right, spelled),
        "{counting}"
    );
    for step in std::iter::once(None).chain(steps.iter().map(Some)) {
        if let Some(step) = step {
            assert_eq!(
                outcome_in(&mut left, step),
                outcome_in(&mut right, step),
                "{step}"
            );
        }
        assert_eq!(
            outcome_in(&mut left, probe),
            outcome_in(&mut right, probe),
            "{step:?}"
        );
        for name in names {
            let key = NodeKey::variable(*name);
            assert_eq!(
                dependency_set(&left, &key),
                dependency_set(&right, &key),
                "{name} after {step:?}"
            );
        }
    }
}

#[test]
fn only_the_new_cases_write_counting_quantifiers_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_counting(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        assert_eq!(
            counted_nodes(&case.source),
            counting_prefixes(&case.source),
            "{}",
            case.title
        );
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
    assert_eq!(written, 7);
    assert_eq!(assertions, 16);
    assert_eq!(cases, 1623);
}

#[test]
fn every_new_case_runs_as_its_accepted_counterpart() {
    let documents = documents();
    let mut forms = Vec::new();
    for counterpart in &COUNTERPARTS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == counterpart.title)
            .unwrap_or_else(|| panic!("{} is in its document", counterpart.title));
        assert_eq!(
            case.source.matches(counterpart.line).count(),
            1,
            "{}",
            counterpart.title
        );
        let spelled = case.source.replace(counterpart.line, counterpart.spelling);
        assert!(!writes_counting(&spelled), "{}", counterpart.title);
        assert_eq!(
            lexer_tokens(&case.source),
            counterpart.after,
            "{}",
            counterpart.title
        );
        assert_eq!(
            lexer_tokens(&spelled),
            counterpart.before,
            "{}",
            counterpart.title
        );
        let assertions = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert_eq!(
            common::assertions::protected_assertions(&tree(&spelled)),
            common::assertions::protected_assertions(&tree(&case.source)),
            "{}",
            counterpart.title
        );
        let accepted = common::Case {
            title: case.title.clone(),
            source: spelled,
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions),
            run_checked(&accepted, assertions),
            "{}",
            counterpart.title
        );
        let line = expression(&format!(
            "({})",
            counterpart.line.split_once(" = ").unwrap().1
        ));
        forms.push(line.to_string());
    }
    assert!(forms.iter().any(|form| form.contains("(exactly ")));
    assert!(forms.iter().any(|form| form.contains("(at least ")));
    assert!(forms.iter().any(|form| form.contains("(at most ")));
}

#[test]
fn the_new_cases_stand_after_nuc_175_and_before_nuc_157() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid rolls back an instance built with named arguments when a label repeats",
            "Nucleoid pads strings with Python's and Ruby's rjust and ljust",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid separates named arguments by spaces or line breaks",
            "Nucleoid pads strings with rjust, ljust, PadLeft and PadRight",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Named arguments describe each room without commas",
            "Padding aliases keep a help desk's ticket board aligned",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Named arguments keep a reading list without commas",
            "Padding aliases keep every order's receipt line aligned",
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
        .split_once("### Counting quantifiers\n\n```\n")
        .expect("the language reference documents counting quantifiers");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("false"));
    for line in [
        "[NUC 176](nuc-0176.md)",
        "exactly n name in collection: cond    true when cond holds for exactly n members (NUC 176)",
        "at least n name in collection: cond   true when cond holds for n or more members (NUC 176)",
        "at most n name in collection: cond    true when cond holds for n or fewer members (NUC 176)",
        "[counting quantifiers](../nucleoid.spec.md#counting-quantifiers)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let quantifiers = reference.find("\n### Quantifiers\n").unwrap();
    let counting = reference.find("\n### Counting quantifiers\n").unwrap();
    let hypotheticals = reference.find("\n### Hypotheticals\n").unwrap();
    assert!(quantifiers < counting && counting < hypotheticals);
    assert!(include_str!("../FEATURES.md").contains("[NUC 176](docs/nuc-0176.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 176](nuc-0176.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let any_all = specification
        .find("\n## Any and all class references\n")
        .unwrap();
    let membership = specification.find("\n## Membership tests\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## Counting quantifiers\n")
        .expect("the specification states counting quantifiers");
    assert!(any_all < before.len() && before.len() < membership);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/counting_quantifiers.rs`"));
    assert!(contract.contains("[NUC 176](docs/nuc-0176.md)"));
}

#[test]
fn each_form_builds_one_node_that_renders_grouped() {
    for (source, counting, rendered) in [
        (
            "(exactly 1 w in xs: w > 2)",
            Counting::Exactly,
            "(exactly 1 w in xs:w>2)",
        ),
        (
            "(at least 1 w in xs: w > 2)",
            Counting::AtLeast,
            "(at least 1 w in xs:w>2)",
        ),
        (
            "(at most 1 w in xs: w > 2)",
            Counting::AtMost,
            "(at most 1 w in xs:w>2)",
        ),
    ] {
        let parsed = expression(source);
        assert_eq!(
            parsed,
            counted(counting, number(1.0), "w", name("xs"), expression("w > 2")),
            "{source}"
        );
        assert_eq!(parsed.to_string(), rendered, "{source}");
        assert_eq!(expression(rendered), parsed, "{rendered}");
        assert_eq!(counting.as_str(), &rendered[1..rendered.len() - 15]);
    }
    assert_eq!(
        tree("staffed = all t in Team: exactly 1 w in Worker: w.team == t && w.lead"),
        vec![Stmt::Assign {
            target: name("staffed"),
            value: expression("(all t in Team: (exactly 1 w in Worker: w.team == t && w.lead))"),
        }]
    );
    assert_eq!(
        generate_all(&tree(
            "staffed = all t in Team: exactly 1 w in Worker: w.team == t && w.lead"
        )),
        "staffed=(all t in Team:(exactly 1 w in Worker:w.team==t&&w.lead))"
    );
    assert_eq!(
        generate_all(&tree("$Car.ready = exactly 1 d in Driver: d.car == $Car")),
        "$Car.ready=(exactly 1 d in Driver:d.car==$Car)"
    );
    for (source, rendered) in [
        ("(exactly (n + 1) x in xs: x)", "(exactly (n+1) x in xs:x)"),
        (
            "(at least (2 ** k) x in xs: x)",
            "(at least (2**k) x in xs:x)",
        ),
        (
            "(at most (a && b) x in xs: x)",
            "(at most (a&&b) x in xs:x)",
        ),
        (
            "(exactly (n ?? 1) x in xs: x)",
            "(exactly (n??1) x in xs:x)",
        ),
        (
            "(exactly (c ? 1 : 2) x in xs: x)",
            "(exactly (c?1:2) x in xs:x)",
        ),
        (
            "(exactly (why n) x in xs: x)",
            "(exactly (n|>why) x in xs:x)",
        ),
        ("(exactly (is) x in xs: x)", "(exactly (is) x in xs:x)"),
        ("(exactly (all) x in xs: x)", "(exactly (all) x in xs:x)"),
        (
            "(exactly (at) least in xs: least)",
            "(exactly (at) least in xs:least)",
        ),
        ("(exactly at x in xs: x)", "(exactly at x in xs:x)"),
        ("(exactly -n x in xs: x)", "(exactly -n x in xs:x)"),
        (
            "(exactly -(n + 1) x in xs: x)",
            "(exactly (-n+1) x in xs:x)",
        ),
        (
            "(exactly (exactly) .k x in xs: x)",
            "(exactly (exactly.k) x in xs:x)",
        ),
        (
            "(exactly sum of ns x in xs: x)",
            "(exactly sum of ns x in xs:x)",
        ),
        (
            "(exactly ({a: 1}) x in xs: x)",
            "(exactly ({\"a\":1}) x in xs:x)",
        ),
        (
            "(exactly o.k[0](1) x in xs: x)",
            "(exactly o.k[0](1) x in xs:x)",
        ),
        (
            "(exactly n@previous x in xs: x)",
            "(exactly n@previous x in xs:x)",
        ),
        (
            "(exactly sum of (all) x in xs: x)",
            "(exactly (sum of all) x in xs:x)",
        ),
        (
            "(exactly sum of (exactly) x in xs: x)",
            "(exactly (sum of exactly) x in xs:x)",
        ),
        (
            "(exactly max of (is) x in xs: x)",
            "(exactly (max of is) x in xs:x)",
        ),
        (
            "(exactly sum of (n + 1) x in xs: x)",
            "(exactly sum of (n+1) x in xs:x)",
        ),
        ("(exactly (why) x in xs: x)", "(exactly (why) x in xs:x)"),
        ("(exactly -(why) x in xs: x)", "(exactly (-why) x in xs:x)"),
        ("(exactly -(all) x in xs: x)", "(exactly (-all) x in xs:x)"),
        ("(exactly (all).k x in xs: x)", "(exactly all.k x in xs:x)"),
        ("(exactly (why).k x in xs: x)", "(exactly why.k x in xs:x)"),
    ] {
        let parsed = expression(source);
        assert!(matches!(parsed, Expr::Counted { .. }), "{source}");
        assert_eq!(parsed.to_string(), rendered, "{source}");
        assert!(
            matches!(expression(rendered), Expr::Counted { .. }),
            "{rendered}"
        );
    }
    assert_eq!(
        generate_all(&tree("ok = at most (n + 1) x in xs.value: x.y.z")),
        "ok=(at most (n+1) x in xs.value:x.y.z)"
    );
    assert_eq!(
        evaluate(
            "xs = [1, 3, 5]\n[exactly 2 x in xs: x > 2, at least 2 x in xs: x > 2, at most 1 x in xs: x > 2, exactly 0 x in xs: x > 9]"
        ),
        json!([true, true, false, true])
    );
    assert_eq!(
        evaluate(
            "xs = [1, 3, 5]\n[xs.count(x -> x > 2) == 2, xs.count(x -> x > 2) >= 2, xs.count(x -> x > 2) <= 1, xs.count(x -> x > 9) == 0]"
        ),
        json!([true, true, false, true])
    );
}

const ROUND_TRIP_PRELUDE: &str =
    "n = 2\no = {k: 1, j: [3]}\nns = [1, 2]\nxs = [1, 2, 3]\na = true\nc = false\nclass C\n";

fn assigned_value(statements: &[Stmt]) -> Option<Expr> {
    statements
        .iter()
        .rev()
        .find_map(|statement| match statement {
            Stmt::Assign {
                target: Expr::Identifier(target),
                value,
            } if target == "r" => Some(value.clone()),
            _ => None,
        })
}

fn settled(source: &str) -> Result<serde_json::Value, String> {
    outcome(source).map_err(|error| match error.find(" (line ") {
        Some(at) => error[..at].to_string(),
        None => error,
    })
}

fn round_trip_counts() -> Vec<String> {
    let names = [
        "is", "lambda", "exactly", "at", "all", "any", "every", "why", "affects", "stated",
        "derived", "sum", "max", "min", "mode", "least", "most",
    ];
    let primaries: Vec<String> = [
        "n",
        "o",
        "ns",
        "this",
        "$C",
        "true",
        "null",
        "\"2\"",
        "`2`",
        "[1, 2]",
        "(n ?? 1)",
        "(a ? 1 : 2)",
        "(1 in ns)",
        "(all z in xs: z)",
        "(exactly 1 z in xs: z)",
        "({k: 1})",
    ]
    .into_iter()
    .map(String::from)
    .chain(names.iter().map(|name| format!("({name})")))
    .collect();
    let operands: Vec<String> = ["1", "2.5", "(n ** 2)", "(delete o.j)", "(/r/)"]
        .into_iter()
        .map(String::from)
        .chain(primaries.iter().cloned())
        .chain(primaries.iter().flat_map(|base| {
            [".k", ".in", "[0]", "(1)", "@previous", "@1", ".k.j"]
                .into_iter()
                .map(move |suffix| format!("{base}{suffix}"))
        }))
        .collect();
    let mut counts = operands.clone();
    for prefix in [
        "-", "+", "!", "not ", "typeof ", "sum of ", "max of ", "min of ", "mode of ",
    ] {
        counts.extend(operands.iter().map(|operand| format!("{prefix}{operand}")));
    }
    for operand in [
        "(n + 1)", "(a && c)", "(a || c)", "(n = 2)", "(why n)", "(n is 2)",
    ] {
        counts.push(operand.to_string());
        counts.extend(["sum of ", "max of "].map(|prefix| format!("{prefix}{operand}")));
    }
    for stage in ["why", "affects", "stated", "derived"] {
        counts.extend(["n", "o", "ns", "$C"].map(|operand| format!("{stage} {operand}")));
    }
    for outer in ["-", "!", "not ", "typeof ", "sum of "] {
        for inner in [
            "-n",
            "!a",
            "typeof n",
            "sum of ns",
            "(is)",
            "(all)",
            "(why)",
            "(exactly).k",
            "sum of (all)",
        ] {
            counts.push(format!("{outer}{inner}"));
        }
    }
    counts
}

#[test]
fn every_count_reads_back_as_the_same_count() {
    let counts = round_trip_counts();
    let mut covered = 0;
    let mut failures = Vec::new();
    for count in &counts {
        for words in ["exactly", "at least", "at most"] {
            for binder in ["x", "least", "most"] {
                let source = format!(
                    "{ROUND_TRIP_PRELUDE}r = {words} {count} {binder} in xs: {binder} > 1\nr"
                );
                let written = match parse(&source).map(|statements| assigned_value(&statements)) {
                    Ok(Some(written @ Expr::Counted { .. })) => written,
                    other => {
                        failures.push(format!("not a count: {source:?} {other:?}"));
                        continue;
                    }
                };
                let rendered = written.to_string();
                let again = format!("{ROUND_TRIP_PRELUDE}r = {rendered}\nr");
                match parse(&again).map(|statements| assigned_value(&statements)) {
                    Ok(Some(read)) if read == written => {}
                    other => {
                        failures.push(format!(
                            "{count:?} with {binder} renders {rendered:?}: {other:?}"
                        ));
                        continue;
                    }
                }
                if binder == "x" && settled(&again) != settled(&source) {
                    failures.push(format!("{count:?} runs differently as {rendered:?}"));
                }
                covered += 1;
            }
        }
    }
    assert!(failures.is_empty(), "{}\n{failures:#?}", failures.len());
    assert_eq!((counts.len(), covered), (2769, 24921));
}

#[test]
fn counts_render_their_parts_as_every_expression_renders_them() {
    for (part, canonical, count) in [
        ("(x => x)", "function()", "(exactly (function()) x in xs:x)"),
        ("-(n + 1)", "-n+1", "(exactly (-n+1) x in xs:x)"),
        ("((-n) + 1)", "-n+1", "(exactly (-n+1) x in xs:x)"),
        ("\"a\\\"b\"", "\"a\"b\"", "(exactly \"a\"b\" x in xs:x)"),
    ] {
        assert_eq!(
            expression(&format!("[{part}]")).to_string(),
            format!("[{canonical}]"),
            "{part}"
        );
        assert_eq!(
            expression(&format!("(all v in {part}: v)")).to_string(),
            format!("(all v in {canonical}:v)"),
            "{part}"
        );
        assert_eq!(
            expression(&format!("(exactly {part} x in xs: x)")).to_string(),
            count,
            "{part}"
        );
    }
}

#[test]
fn counts_that_share_a_rendering_keep_their_own_results() {
    let negated = "exactly -(n + 1) x in xs: x > 1";
    let shifted = "exactly ((-n) + 1) x in xs: x > 1";
    let (first, second) = (
        expression(&format!("({negated})")),
        expression(&format!("({shifted})")),
    );
    assert_ne!(first, second);
    assert_eq!(first.to_string(), second.to_string());
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(
            &mut runtime,
            &format!(
                "n = 1\nxs = [1, 2, 3]\nclass P\np = P()\na = {negated}\nb = {shifted}\n$P.a = {negated}\n$P.b = {shifted}\n[a, b, p.a, p.b]"
            )
        ),
        Ok(json!([false, false, false, false]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "n = -3\n[a, b, p.a, p.b]"),
        Ok(json!([true, false, true, false]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "n = -1\n[a, b, p.a, p.b]"),
        Ok(json!([false, true, false, true]))
    );
}

#[test]
fn counts_are_one_operand_read_once_before_the_collection() {
    for (counting, spelled) in [
        (
            "n = 2\nxs = [1, 2, 3]\nexactly n x in xs: x > 1",
            "n = 2\nxs = [1, 2, 3]\nxs.count(x -> x > 1) == n",
        ),
        (
            "o = {k: {n: 2}}\nat least o.k.n x in [1, 2, 3]: x > 1",
            "o = {k: {n: 2}}\n[1, 2, 3].count(x -> x > 1) >= o.k.n",
        ),
        (
            "f = () => 1\nat most f() x in [1, 2, 3]: x > 2",
            "f = () => 1\n[1, 2, 3].count(x -> x > 2) <= f()",
        ),
        (
            "ns = [0, 2]\nexactly ns[1] x in [1, 2, 3]: x > 1",
            "ns = [0, 2]\n[1, 2, 3].count(x -> x > 1) == ns[1]",
        ),
        (
            "n = 1\nn = 2\nexactly n@previous x in [1, 2]: x > 1",
            "n = 1\nn = 2\n[1, 2].count(x -> x > 1) == n@previous",
        ),
        (
            "n = 1\nexactly (n + 1) x in [1, 2, 3]: x > 1",
            "n = 1\n[1, 2, 3].count(x -> x > 1) == n + 1",
        ),
        (
            "at least (2 ** 1) x in [1, 2, 3]: x > 1",
            "[1, 2, 3].count(x -> x > 1) >= 2 ** 1",
        ),
        ("exactly -1 x in [1]: x", "[1].count(x -> x) == -1"),
        (
            "at most +1 x in [1, 2]: x > 1",
            "[1, 2].count(x -> x > 1) <= +1",
        ),
        ("exactly !0 x in [1, 0]: x", "[1, 0].count(x -> x) == !0"),
        (
            "exactly not 0 x in [1, 0]: x",
            "[1, 0].count(x -> x) == not 0",
        ),
        (
            "exactly typeof 1 x in [\"number\"]: x == \"number\"",
            "[\"number\"].count(x -> x == \"number\") == typeof 1",
        ),
        (
            "ws = [1, 1]\nexactly sum of ws x in [1, 2, 3]: x > 1",
            "ws = [1, 1]\n[1, 2, 3].count(x -> x > 1) == sum of ws",
        ),
        (
            "exactly [2].length x in [1, 2, 3]: x > 1",
            "[1, 2, 3].count(x -> x > 1) == [2].length",
        ),
        (
            "exactly \"2\" x in [1, 2]: x",
            "[1, 2].count(x -> x) == \"2\"",
        ),
        ("at least \"a\" x in [1]: x", "[1].count(x -> x) >= \"a\""),
        ("exactly true x in [1]: x", "[1].count(x -> x) == true"),
        ("at most null x in [0]: x", "[0].count(x -> x) <= null"),
        (
            "class C\nC()\nexactly C.length x in [1]: x",
            "class C\nC()\n[1].count(x -> x) == C.length",
        ),
        (
            "class Box(size):\n    this.size = size\n    this.items = [1, 2, 3]\n    def full() => at least this.size x in this.items: x > 1\nBox(2).full()",
            "class Box(size):\n    this.size = size\n    this.items = [1, 2, 3]\n    def full() => this.items.count(x -> x > 1) >= this.size\nBox(2).full()",
        ),
    ] {
        same_run(counting, spelled);
    }
    assert_eq!(
        evaluate(&format!(
            "{NOTE}xs = [1, 2, 3]\nr = exactly note(2) x in note(xs): note(x) > 1\n[r, log]"
        )),
        json!([true, [2, [1, 2, 3], 1, 2, 3]])
    );
    assert_eq!(
        evaluate(&format!(
            "{NOTE}xs = [1, 2, 3]\nr = at most note(0) x in xs: note(x) > 1\n[r, log]"
        )),
        json!([false, [0, 1, 2, 3]])
    );
    assert_eq!(
        evaluate(&format!(
            "{NOTE}xs = [1, 2, 3]\nr = at least note(1) x in xs: note(x) > 0\n[r, log]"
        )),
        json!([true, [1, 1, 2, 3]])
    );
    assert_eq!(
        evaluate(&format!(
            "{NOTE}r = exactly note(1) x in note(null): note(x)\n[r, log]"
        )),
        json!([null, [1, null]])
    );
}

#[test]
fn collections_and_conditions_read_as_in_all_and_any() {
    assert_parity(
        "class Check\nok = exactly 1 c in Check: c.passed\nmost = at most 1 c in Check: c.failed",
        "class Check\nok = Check.count(c -> c.passed) == 1\nmost = Check.count(c -> c.failed) <= 1",
        &[
            "first = Check()",
            "first.passed = true",
            "second = Check()",
            "second.passed = true",
            "second.failed = true",
            "first.failed = true",
            "first.passed = null",
            "delete second.failed",
        ],
        &["ok", "most"],
        "[ok, most]",
    );
    assert_parity(
        "numbers = [3, 5, 8]\nlimit = 4\nk = 2\nlarge = at least k n in numbers: n > limit",
        "numbers = [3, 5, 8]\nlimit = 4\nk = 2\nlarge = numbers.count(n -> n > limit) >= k",
        &[
            "limit = 6",
            "k = 1",
            "numbers = [9, 9]",
            "numbers.push(1)",
            "numbers = []",
            "numbers = null",
            "numbers = [null, 7]",
            "k = null",
            "k = 0",
        ],
        &["large"],
        "large",
    );
    let mut ordered = Runtime::new();
    let _: serde_json::Value = evaluate_in_order(
        &mut ordered,
        "numbers = [3, 5, 8]\nlimit = 4\nk = 2\nlarge = at least k n in numbers: n > limit\nspelled = numbers.count(n -> n > limit) >= k",
    );
    assert_eq!(
        dependencies(&ordered, &NodeKey::variable("large")),
        ["k", "numbers", "limit"]
    );
    assert_eq!(
        dependencies(&ordered, &NodeKey::variable("spelled")),
        ["numbers", "limit", "k"]
    );
    assert_parity(
        "class Order\norder = Order()\norder.lines = []\nkind = Order\nfilled = exactly 2 l in order.lines: l\nrushed = at most 0 o in kind: o.rush",
        "class Order\norder = Order()\norder.lines = []\nkind = Order\nfilled = order.lines.count(l -> l) == 2\nrushed = kind.count(o -> o.rush) <= 0",
        &[
            "order.lines = [1, 2]",
            "order.lines = [1, 0]",
            "order.rush = true",
            "other = Order()",
            "order.rush = false",
        ],
        &["filled", "rushed"],
        "[filled, rushed]",
    );
    assert_parity(
        "a = 1\nb = a + 2\nc = b * 2\nfew = at most 2 s in why c: s.holds > 0\nnamed = exactly 1 s in c |> why: s.node == \"b\"",
        "a = 1\nb = a + 2\nc = b * 2\nfew = (why c).count(s -> s.holds > 0) <= 2\nnamed = (c |> why).count(s -> s.node == \"b\") == 1",
        &["d = -5", "b = a + d", "d = 5", "b = 2"],
        &["few", "named"],
        "[few, named]",
    );
    for (counting, spelled) in [
        (
            "flag = true\nclass Order\nOrder(total=3)\nexactly 1 o in flag ? Order : []: o.total > 0",
            "flag = true\nclass Order\nOrder(total=3)\n(flag ? Order : []).count(o -> o.total > 0) == 1",
        ),
        (
            "xs = [1]\nys = [2, 3]\nat least 2 v in xs.concat(ys): v > 1",
            "xs = [1]\nys = [2, 3]\nxs.concat(ys).count(v -> v > 1) >= 2",
        ),
        (
            "xs = null\nat most 1 v in xs ?? [1, 2]: v",
            "xs = null\n(xs ?? [1, 2]).count(v -> v) <= 1",
        ),
    ] {
        same_run(counting, spelled);
    }
    assert_eq!(
        evaluate(
            "class Order\norder = Order()\nfilled = exactly 2 l in order.lines: l\nspelled = order.lines.count(l -> l) == 2\nopen = exactly 2 l in null: l\n[filled, spelled, open]"
        ),
        json!([null, false, null])
    );
    let mut runtime = Runtime::new();
    for (source, expected) in [
        (
            "pending = null\nok = exactly 1 x in pending: x\nok",
            json!(null),
        ),
        ("pending = [1]\nok", json!(true)),
        ("open = at least 1 x in undefined: x\nopen", json!(null)),
        (
            "class C\nc = C()\nfew = at most 1 x in c.items: x\nfew",
            json!(null),
        ),
        ("c.items = [1, 1]\nfew", json!(false)),
        ("n = null\nhit = exactly n x in [1]: x\nhit", json!(null)),
        ("n = 1\nhit", json!(true)),
        (
            "class P\np = P()\nmet = at least p.min x in [1, 2]: x\nmet",
            json!(false),
        ),
        ("p.min = 2\nmet", json!(true)),
        ("p.min = 3\nmet", json!(false)),
        ("p.min = null\nmet", json!(null)),
    ] {
        assert_eq!(
            evaluate_in_order(&mut runtime, source),
            expected,
            "{source}"
        );
    }
    assert_parity(
        "class P\np = P()\nmet = at least p.min x in [1, 2]: x\nn = null\nhit = exactly n x in [1]: x",
        "class P\np = P()\nmet = [1, 2].count(x -> x) >= p.min\nn = null\nhit = [1].count(x -> x) == n",
        &["p.min = 2", "n = 1", "p.min = null", "n = 0"],
        &["met", "hit"],
        "[met, hit]",
    );
    assert_eq!(
        Runtime::new().run("exactly 1 x in null: x").unwrap(),
        Value::Undefined
    );
    for (source, message, line) in [
        (
            "x = 5\nok = exactly 1 v in x: v",
            "x is not a collection",
            2,
        ),
        (
            "ok = at least 1 v in \"abc\": v",
            "\"abc\" is not a collection",
            1,
        ),
        ("ok = at most 1 v in true: v", "true is not a collection", 1),
        (
            "o = {a: 1}\nok = exactly 1 v in o: v",
            "o is not a collection",
            2,
        ),
        ("ok = exactly 1 v in 1 + 2: v", "1+2 is not a collection", 1),
        (
            "class Order\no = Order()\no.lines = 3\n$Order.ok = exactly 1 l in $Order.lines: l",
            "Order.lines is not a collection",
            4,
        ),
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(
            (error.kind(), error.message(), error.position()),
            (
                ErrorKind::Type,
                message.to_string(),
                Some(Position::new(line, 1))
            ),
            "{source}"
        );
    }
}

fn evaluate_in_order(runtime: &mut Runtime, source: &str) -> serde_json::Value {
    outcome_in(runtime, source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

#[test]
fn every_member_is_tested_and_compared_as_the_operators_compare() {
    let mut runtime = Runtime::new();
    let _: serde_json::Value = evaluate_in_order(&mut runtime, NOTE);
    for (source, result, calls) in [
        (
            "exactly 1 v in [3, 1, 5]: note(v) > 1",
            json!(false),
            json!([3, 1, 5]),
        ),
        (
            "exactly 1 v in [3, 5, 1]: note(v) > 1",
            json!(false),
            json!([3, 5, 1]),
        ),
        (
            "at least 1 v in [3, 1, 5]: note(v) > 1",
            json!(true),
            json!([3, 1, 5]),
        ),
        (
            "at most 0 v in [3, 1, 5]: note(v) > 1",
            json!(false),
            json!([3, 1, 5]),
        ),
        ("exactly 0 v in []: note(v)", json!(true), json!([])),
        ("at least 1 v in []: note(v)", json!(false), json!([])),
        ("at most 0 v in []: note(v)", json!(true), json!([])),
    ] {
        let _: serde_json::Value = evaluate_in_order(&mut runtime, "log = []");
        assert_eq!(evaluate_in_order(&mut runtime, source), result, "{source}");
        assert_eq!(evaluate_in_order(&mut runtime, "log"), calls, "{source}");
    }
    for count in [1, 2, 3] {
        let source = format!(
            "xs = [1, 2, 3]\n[exactly {count} x in xs: x <= {count}, at least {count} x in xs: x <= {count}, at most {count} x in xs: x <= {count}, exactly {count} x in xs: x < {count}, at least {count} x in xs: x < {count}, at most {count} x in xs: x < {count}, exactly {count} x in xs: x <= {count} + 1, at least {count} x in xs: x < {count} + 1, at most {count} x in xs: x < {count} + 1]"
        );
        let spelled = format!(
            "xs = [1, 2, 3]\n[xs.count(x -> x <= {count}) == {count}, xs.count(x -> x <= {count}) >= {count}, xs.count(x -> x <= {count}) <= {count}, xs.count(x -> x < {count}) == {count}, xs.count(x -> x < {count}) >= {count}, xs.count(x -> x < {count}) <= {count}, xs.count(x -> x <= {count} + 1) == {count}, xs.count(x -> x < {count} + 1) >= {count}, xs.count(x -> x < {count} + 1) <= {count}]"
        );
        let above = count < 3;
        assert_eq!(
            same_run(&source, &spelled),
            json!([true, true, true, false, false, true, !above, true, true]),
            "{count}"
        );
    }
    assert_eq!(
        same_run(
            "xs = [1, 0, \"\", null, \"a\", [], {}]\n[exactly 4 x in xs: x, at least 5 x in xs: x, at most 3 x in xs: x, at least 4 x in xs: x, at most 4 x in xs: x]",
            "xs = [1, 0, \"\", null, \"a\", [], {}]\n[xs.count(x -> x) == 4, xs.count(x -> x) >= 5, xs.count(x -> x) <= 3, xs.count(x -> x) >= 4, xs.count(x -> x) <= 4]"
        ),
        json!([true, false, false, true, true])
    );
    assert_eq!(
        evaluate("[exactly 1.5 x in [1]: x, at least 0.5 x in [1]: x, at most 0.5 x in [1]: x]"),
        json!([false, true, false])
    );
}

#[test]
fn conditions_read_binders_parameters_this_and_class_level_instances() {
    for (source, expected) in [
        (
            "xs = [1, 2]\nys = [2, 3]\nok = all x in xs: exactly 1 y in ys: y == x + 1\nok",
            json!(true),
        ),
        (
            "xs = [1, 2]\nys = [2, 3]\nok = any x in xs: at least 2 y in ys: y > x\nok",
            json!(true),
        ),
        (
            "grid = [[1, 2], [3]]\nok = all row in grid: at most 1 v in row: v > row.length\nok",
            json!(true),
        ),
        (
            "ok = exactly 2 x in [1, 2, 3]: exactly 1 y in [2, 3, 4]: y == x + 1 && y < 4\nok",
            json!(true),
        ),
        (
            "ok = at least 1 x in [1, 2]: at least x y in [5, 6]: y > 0\nok",
            json!(true),
        ),
        (
            "ok = exactly 1 x in [[1], [2, 3]]: at least 2 y in x: y\nok",
            json!(true),
        ),
        (
            "def f(k) => exactly 1 x in [1, 2, 3]: x == k\n[f(2), f(5)]",
            json!([true, false]),
        ),
        (
            "def g(k):\n    m = 2\n    return at least m x in [1, 2, 3]: x >= k\n[g(2), g(3)]",
            json!([true, false]),
        ),
        (
            "f = lambda k: at most 1 x in [1, 2, 3]: x > k\n[f(1), f(2)]",
            json!([false, true]),
        ),
        (
            "f = k -> exactly k x in [1, 2, 3]: x > 1\n[f(2), f(1)]",
            json!([true, false]),
        ),
        (
            "class Team(min):\n    this.min = min\n    this.scores = [3, 4]\n    def ok() => exactly 1 s in this.scores: s > this.min\nteam = Team(3)\nteam.ok()",
            json!(true),
        ),
        (
            "class Team(min):\n    this.min = min\n    this.scores = [3, 4]\n    def ok(self) => at least 2 s in self.scores: s >= self.min\nTeam(3).ok()",
            json!(true),
        ),
        (
            "x = 100\nr = exactly 1 x in [1, 2]: x < 2\n[r, x]",
            json!([true, 100]),
        ),
        (
            "v = 1\nr = exactly 1 v in [5]: exactly 1 v in [7]: v == 7\n[r, v]",
            json!([true, 1]),
        ),
        (
            "xs = [1, 2]\nok = at least 1 v in xs: v = 0\nxs",
            json!([1, 2]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
    let mut runtime = Runtime::new();
    let _: serde_json::Value = evaluate_in_order(
        &mut runtime,
        "xs = [1, 2]\nx = 100\nr = exactly 1 x in xs: x < 2",
    );
    assert_eq!(dependencies(&runtime, &NodeKey::variable("r")), ["xs"]);
    let _: serde_json::Value = evaluate_in_order(&mut runtime, "x = 0");
    assert_eq!(evaluate_in_order(&mut runtime, "r"), json!(true));
    for (source, message) in [
        ("r = exactly 1 x in [1]: x > 0\nx", "x is not defined"),
        (
            "ok = at least 1 x in [1, 2]: [5].some(y => y > x)",
            "x is not defined",
        ),
        (
            "def f(y) => y > x\nok = at most 1 x in [1]: f(x)",
            "x is not defined",
        ),
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(
            (error.kind(), error.message().as_str()),
            (ErrorKind::Reference, message),
            "{source}"
        );
    }
    assert_eq!(
        failure(
            "class Team\nclass Worker\nWorker(team=Team(), lead=true)\nok = all t in Team: Worker.count(w -> w.team == t && w.lead) == 1"
        ),
        "ReferenceError: t is not defined (line 4, column 1)"
    );
    assert_eq!(
        failure(
            "class Box(size):\n    this.size = size\n    def m() => [1, 2, 3].count(x -> x > this.size) == 1\nBox(2).m()"
        ),
        "ReferenceError: this is not defined (line 4, column 1)"
    );
    assert_eq!(
        evaluate(
            "class Box(size):\n    this.size = size\n    def m() => exactly 1 x in [1, 2, 3]: x > this.size\nBox(2).m()"
        ),
        json!(true)
    );
}

#[test]
fn class_level_rules_bind_the_binder_and_check_everything_else() {
    let mut runtime = Runtime::new();
    let _: serde_json::Value = evaluate_in_order(&mut runtime, "class Order\norder = Order()");
    for source in [
        "$Order.ok = exactly 1 l in $Order.lines: l.sent and vip",
        "$Order.ok = at least 1 l in missing: l",
        "$Order.ok = at most other l in $Order.lines: l",
        "$Order.ok = exactly 1 l in $Order.lines: other.ready",
    ] {
        let error = runtime.run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Reference, "{source}");
        assert!(error.message().ends_with(" is not defined"), "{source}");
    }
    let _: serde_json::Value = evaluate_in_order(
        &mut runtime,
        "$Order.ready = exactly 1 l in $Order.lines: l.sent\n$Order.cap = at most $Order.room l in $Order.lines: l.size < $Order.limit",
    );
    for source in [
        "$Order.limit = at least 1 l in $Order.lines: l.ok and $Order.cap",
        "$Order.room = exactly 1 l in $Order.lines: $Order.cap",
        "$Order.total = at least $Order.total l in $Order.lines: l",
    ] {
        let error = runtime.run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), "Circular Dependency", "{source}");
    }
    checked(
        &mut runtime,
        "class Line(sent):\n    this.sent = sent\na = Line(true)\nb = Line(false)\norder.lines = [a]\nother = Order()\nother.lines = [a, b]\nassert(order.ready, true)\nassert(other.ready, true)\nb.sent = true\nassert(other.ready, false)",
    );
    assert_parity(
        "class Car\nclass Driver\nvan = Car()\ncab = Car()\n$Car.ready = exactly 1 d in Driver: d.car == $Car\nready = [van.ready, cab.ready]",
        "class Car\nclass Driver\nvan = Car()\ncab = Car()\n$Car.ready = Driver.count(d -> d.car == $Car) == 1\nready = [van.ready, cab.ready]",
        &[
            "Driver(car=van)",
            "Driver(car=cab)",
            "Driver(car=van)",
            "bus = Car()",
            "Driver(car=bus)",
        ],
        &[],
        "[van.ready, cab.ready, Car.filter(c -> c.ready).length]",
    );
}

#[test]
fn counting_quantifiers_stay_live_and_roll_back_failed_updates() {
    let initial = r#"
def check(value):
    if value < 0:
        throw "NEGATIVE"
    return value > 0
xs = [1]
listed = exactly 1 x in xs: check(x)
class Item(qty):
    this.qty = qty
item = Item(2)
valid = at least 1 i in Item: check(i.qty)
few = at most 1 i in Item: i.qty > 5
assert(listed, true)
assert(valid, true)
"#;
    let mut actual = Runtime::new();
    checked(&mut actual, initial);
    let mut control = Runtime::new();
    checked(&mut control, initial);
    for (source, thrown) in [
        ("xs = [1, -1]", "NEGATIVE"),
        ("item.qty = -1", "NEGATIVE"),
        ("other = Item(-3)", "NEGATIVE"),
        ("mid = Item(9)\nthrow \"ROLLBACK\"", "ROLLBACK"),
    ] {
        let error = actual.run(source).unwrap_err();
        assert_eq!(
            error.thrown_value(),
            Some(&Value::String(thrown.to_string())),
            "{source}"
        );
        runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    }
    let error = actual
        .run("broken = exactly 1 x in missing: x")
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    checked(
        &mut actual,
        "mid = Item(9)\nassert(few, true)\nItem(7)\nassert(few, false)\nitem.qty = 0\nassert(valid, true)",
    );
    for (source, expected) in [
        (
            "class Car\nclass Driver\nvan = Car()\n$Car.ready = exactly 1 d in Driver: d.car == $Car\nDriver(car=van)\ntry: Driver(car=van); assert: van.ready, false; throw 1 catch: assert: error, 1\n[van.ready, Driver.length]",
            json!([true, 1]),
        ),
        (
            "class Part\nPart(qty=2)\nenough = at least 2 p in Part: p.qty > 1\nmore = suppose: Part(qty=3); enough\n[more, enough, Part.length]",
            json!([true, false, 1]),
        ),
        (
            "xs = [1, 2]\nr = suppose: xs.push(3); exactly 3 x in xs: x\n[r, exactly 3 x in xs: x]",
            json!([true, false]),
        ),
    ] {
        let mut runtime = Runtime::new();
        assert_eq!(checked(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn counting_quantifiers_over_selections_are_reasoning_observers() {
    let mut runtime = Runtime::new();
    let _: serde_json::Value = evaluate_in_order(
        &mut runtime,
        "a = 1\nb = a + 2\nc = b * 2\npositive = at least 2 s in why c: s.holds > 0\nplain = exactly 2 v in [a, b]: v > 0",
    );
    assert_eq!(
        evaluate_in_order(&mut runtime, "(affects a).map(s => s.node)"),
        json!(["b", "plain", "c"])
    );
    assert_eq!(
        evaluate_in_order(&mut runtime, "(why positive).length"),
        json!(0)
    );
    assert_eq!(
        evaluate_in_order(&mut runtime, "(why plain).map(s => s.node)"),
        json!(["plain", "a", "b"])
    );
    assert_eq!(
        evaluate_in_order(&mut runtime, "(model |> stated).map(s => s.node)"),
        json!(["a"])
    );
    assert_eq!(
        evaluate_in_order(&mut runtime, "(why plain)[0].rule"),
        json!("plain = (exactly 2 v in [a,b]:v>0)")
    );
    assert_eq!(
        evaluate_in_order(&mut runtime, "[positive, plain]"),
        json!([true, true])
    );
    let _: serde_json::Value = evaluate_in_order(&mut runtime, "d = -5\nb = a + d");
    assert_eq!(
        evaluate_in_order(&mut runtime, "[positive, plain]"),
        json!([false, false])
    );
    assert_eq!(
        evaluate_in_order(&mut runtime, "(why c).map(s => s.node)"),
        json!(["c", "b", "a", "d"])
    );
    let setup = "class Check\nc1 = Check()\nc1.passed = true\nc2 = Check()\nc2.passed = false\n";
    let mut counting = Runtime::new();
    let _: serde_json::Value = evaluate_in_order(
        &mut counting,
        &format!(
            "{setup}ready = exactly 1 c in Check: c.passed\nmost = at most 1 c in Check: c.passed"
        ),
    );
    let mut spelled = Runtime::new();
    let _: serde_json::Value = evaluate_in_order(
        &mut spelled,
        &format!(
            "{setup}ready = Check.count(c -> c.passed) == 1\nmost = Check.count(c -> c.passed) <= 1"
        ),
    );
    for probe in [
        "(why ready).map(s => [s.node, s.holds, s.state, s.from])",
        "(why most).map(s => [s.node, s.holds, s.state, s.from])",
        "(affects c1.passed).map(s => s.node)",
        "(affects c2.passed).map(s => s.node)",
        "(model |> derived).map(s => s.node)",
    ] {
        assert_eq!(
            evaluate_in_order(&mut counting, probe),
            evaluate_in_order(&mut spelled, probe),
            "{probe}"
        );
    }
    assert_eq!(
        evaluate_in_order(&mut counting, "[(why ready)[0].rule, (why most)[0].rule]"),
        json!([
            "ready = (exactly 1 c in Check:c.passed)",
            "most = (at most 1 c in Check:c.passed)"
        ])
    );
}

#[test]
fn counting_quantifiers_stand_wherever_quantifiers_stand() {
    for (counting, spelled, expected) in [
        (
            "xs = [1, 2]\nif exactly 1 v in xs: v > 1:\n    state = \"one\"\nelse:\n    state = \"other\"\nxs = [2, 3]\nstate",
            "xs = [1, 2]\nif xs.count(v -> v > 1) == 1:\n    state = \"one\"\nelse:\n    state = \"other\"\nxs = [2, 3]\nstate",
            json!("other"),
        ),
        (
            "ys = [1, -2]\nif at least 2 v in ys: v > 0\n    shape = \"positive\"\nelse\n    shape = \"mixed\"\nfirst := shape\nys = [3, 4]\n[first, shape]",
            "ys = [1, -2]\nif ys.count(v -> v > 0) >= 2\n    shape = \"positive\"\nelse\n    shape = \"mixed\"\nfirst := shape\nys = [3, 4]\n[first, shape]",
            json!(["mixed", "positive"]),
        ),
        (
            "zs = [3]\nif false:\n    pick = \"none\"\nelse if at most 1 v in zs: v > 2:\n    pick = \"else if\"\nelse:\n    pick = \"other\"\npick",
            "zs = [3]\nif false:\n    pick = \"none\"\nelse if zs.count(v -> v > 2) <= 1:\n    pick = \"else if\"\nelse:\n    pick = \"other\"\npick",
            json!("else if"),
        ),
        (
            "zs = [3]\nif false:\n    direct = \"none\"\nelse exactly 1 v in zs: v > 2:\n    direct = \"direct\"\nelse:\n    direct = \"other\"\ndirect",
            "zs = [3]\nif false:\n    direct = \"none\"\nelse zs.count(v -> v > 2) == 1:\n    direct = \"direct\"\nelse:\n    direct = \"other\"\ndirect",
            json!("direct"),
        ),
        (
            "zs = [3]\nif false:\n    bare = \"none\"\nelif at least 1 v in zs: v > 2\n    bare = \"elif\"\nelse\n    bare = \"other\"\nbare",
            "zs = [3]\nif false:\n    bare = \"none\"\nelif zs.count(v -> v > 2) >= 1\n    bare = \"elif\"\nelse\n    bare = \"other\"\nbare",
            json!("elif"),
        ),
        (
            "zs = [3]\nif false:\n    open = \"none\"\nelse exactly 1 v in zs: v > 2\n    open = \"open\"\nopen",
            "zs = [3]\nif false:\n    open = \"none\"\nelse zs.count(v -> v > 2) == 1\n    open = \"open\"\nopen",
            json!("open"),
        ),
        (
            "zs = [3]\nif exactly 1 v in zs: v > 2: same = \"same line\"\nsame",
            "zs = [3]\nif zs.count(v -> v > 2) == 1: same = \"same line\"\nsame",
            json!("same line"),
        ),
        (
            "zs = [3]\nif exactly 1 v in zs: v > 2 ? true : false:\n    pair = \"paired\"\npair",
            "zs = [3]\nif zs.count(v -> v > 2 ? true : false) == 1:\n    pair = \"paired\"\npair",
            json!("paired"),
        ),
        (
            "zs = [3]\nassert: exactly 1 v in zs: v > 2, true\nzs",
            "zs = [3]\nassert: zs.count(v -> v > 2) == 1, true\nzs",
            json!([3]),
        ),
        (
            "zs = [3]\nf = x -> x\nf(at least 1 v in zs: v > 2)",
            "zs = [3]\nf = x -> x\nf(zs.count(v -> v > 2) >= 1)",
            json!(true),
        ),
        (
            "zs = [3]\n[exactly 1 v in zs: v > 2, at most 0 v in zs: v > 2]",
            "zs = [3]\n[zs.count(v -> v > 2) == 1, zs.count(v -> v > 2) <= 0]",
            json!([true, false]),
        ),
        (
            "zs = [3]\no = {one: exactly 1 v in zs: v > 2, none: at most 0 v in zs: v}\n[o.one, o.none]",
            "zs = [3]\no = {one: zs.count(v -> v > 2) == 1, none: zs.count(v -> v) <= 0}\n[o.one, o.none]",
            json!([true, false]),
        ),
        (
            "zs = [3]\no = {one: exactly 1 v in zs: v > 2 none: at most 0 v in zs: v}\n[o.one, o.none]",
            "zs = [3]\no = {one: zs.count(v -> v > 2) == 1 none: zs.count(v -> v) <= 0}\n[o.one, o.none]",
            json!([true, false]),
        ),
        (
            "zs = [3]\nmarks = {\"true\": \"held\", \"false\": \"not\"}\nmarks[exactly 1 v in zs: v > 2]",
            "zs = [3]\nmarks = {\"true\": \"held\", \"false\": \"not\"}\nmarks[zs.count(v -> v > 2) == 1]",
            json!("held"),
        ),
        (
            "zs = [3]\n(exactly 1 v in zs: v > 2) ? \"held\" : \"not\"",
            "zs = [3]\n(zs.count(v -> v > 2) == 1) ? \"held\" : \"not\"",
            json!("held"),
        ),
        (
            "zs = [3]\nflag = true\nflag ? at least 1 v in zs: v > 2 : false",
            "zs = [3]\nflag = true\nflag ? zs.count(v -> v > 2) >= 1 : false",
            json!(true),
        ),
        (
            "zs = [3]\ndef g():\n    return at least 1 v in zs: v > 2\ng()",
            "zs = [3]\ndef g():\n    return zs.count(v -> v > 2) >= 1\ng()",
            json!(true),
        ),
        (
            "zs = [3]\ndef h() => at most 1 v in zs: v > 2\nh()",
            "zs = [3]\ndef h() => zs.count(v -> v > 2) <= 1\nh()",
            json!(true),
        ),
        (
            "zs = [3]\nfunction k() { return exactly 1 v in zs: v > 2 }\nk()",
            "zs = [3]\nfunction k() { return zs.count(v -> v > 2) == 1 }\nk()",
            json!(true),
        ),
        (
            "zs = [3]\nclass Q\n$Q.one = exactly 1 v in zs: v > 2\nQ().one",
            "zs = [3]\nclass Q\n$Q.one = zs.count(v -> v > 2) == 1\nQ().one",
            json!(true),
        ),
        (
            "pairs = [[1, 2], [3]]\npairs.filter(p -> exactly 1 v in p: v > 1).length",
            "pairs = [[1, 2], [3]]\npairs.filter(p -> p.count(v -> v > 1) == 1).length",
            json!(2),
        ),
        (
            "zs = [3]\nt = `${(exactly 1 v in zs: v > 2)}`\nt",
            "zs = [3]\nt = `${(zs.count(v -> v > 2) == 1)}`\nt",
            json!("true"),
        ),
        (
            "zs = [3]\nu = `${[at least 1 v in zs: v > 2]}`\nu",
            "zs = [3]\nu = `${[zs.count(v -> v > 2) >= 1]}`\nu",
            json!("true"),
        ),
        (
            "n = 1\nwhile exactly 1 v in [n]: v < 3:\n    n = n + 1\nn",
            "n = 1\nwhile [n].count(v -> v < 3) == 1:\n    n = n + 1\nn",
            json!(3),
        ),
        (
            "m = exactly 1 v in [1,\n    2]: v > 1\nm",
            "m = [1,\n    2].count(v -> v > 1) == 1\nm",
            json!(true),
        ),
        (
            "m = (exactly 1 v in [1, 2]:\n    v > 1)\nm",
            "m = ([1, 2].count(v ->\n    v > 1) == 1)\nm",
            json!(true),
        ),
    ] {
        assert_eq!(same_run(counting, spelled), expected, "{counting}");
    }
}

#[test]
fn is_assignment_values_read_item_words_in_counting_quantifiers() {
    for (source, expected) in [
        (
            "A = 1\np is exactly 1 x in [A, B]: x == A\np",
            Ok(json!(true)),
        ),
        ("A = 1\np is all x in [A, B]: x == A\np", Ok(json!(false))),
        (
            "A = 1\np is [exactly 1 x in [A, B]: x == A, B]\np",
            Ok(json!([true, "B"])),
        ),
        (
            "A = 1\np is at least [A, B].length x in [A, B]: x\np",
            Ok(json!(true)),
        ),
        (
            "A = 1\np = exactly 1 x in [A, B]: x == A\np",
            Err("ReferenceError: B is not defined (line 2, column 1)".to_string()),
        ),
        (
            "A = 1\nq = 2\n(q is exactly 1 x in [A, B]: x == A)",
            Err("ReferenceError: B is not defined (line 3, column 1)".to_string()),
        ),
        (
            "p is [exactly 1 x in [A]: x == \"A\"]\np",
            Ok(json!([true])),
        ),
        (
            "p is [exactly 1 x in [A]: x == \"A\" for n in [1]]\np",
            Err("ReferenceError: A is not defined (line 1, column 1)".to_string()),
        ),
        (
            "p is [all x in [A]: x == \"A\" for n in [1]]\np",
            Err("ReferenceError: A is not defined (line 1, column 1)".to_string()),
        ),
        (
            "p is [exactly [A].length x in [1]: x]\np",
            Ok(json!([true])),
        ),
        (
            "p is [exactly [A].length x in [1]: x for n in [1]]\np",
            Err("ReferenceError: A is not defined (line 1, column 1)".to_string()),
        ),
    ] {
        assert_eq!(outcome(source), expected, "{source}");
    }
}

#[test]
fn every_parse_pass_reads_counting_quantifiers() {
    for (counting, spelled) in [
        (
            "n = 1\nok = (n is 1)\nr = exactly 1 x in [1, 2]: x > n\n[ok, r]",
            "n = 1\nok = (n is 1)\nr = [1, 2].count(x -> x > n) == 1\n[ok, r]",
        ),
        (
            "xs = [n for n in [1, 2]]\nr = at least 2 x in xs: x > 0\nr",
            "xs = [n for n in [1, 2]]\nr = xs.count(x -> x > 0) >= 2\nr",
        ),
        (
            "o = {q: 1, ys: [1, 2]}\no.p = .q + 1\nr = at most 1 y in o.ys: y > o.p - 1\n[o.p, r]",
            "o = {q: 1, ys: [1, 2]}\no.p = .q + 1\nr = o.ys.count(y -> y > o.p - 1) <= 1\n[o.p, r]",
        ),
        (
            "class K:\n    def m(self): return exactly 1 x in [1, 2]: x > 1\nK().m()",
            "class K:\n    def m(self): return [1, 2].count(x -> x > 1) == 1\nK().m()",
        ),
        (
            "ys = [1, 2].filter(> 1)\nr = exactly 1 y in ys: y\n[ys, r]",
            "ys = [1, 2].filter(> 1)\nr = ys.count(y -> y) == 1\n[ys, r]",
        ),
        (
            "xs = [1\n2]\nr = at least 2 x in xs: x\nr",
            "xs = [1\n2]\nr = xs.count(x -> x) >= 2\nr",
        ),
        (
            "xs = 1..<4\nr = exactly 2 x in xs: x > 1\nr",
            "xs = 1..<4\nr = xs.count(x -> x > 1) == 2\nr",
        ),
        (
            "o = {w 3}\nr = at most 1 x in [o.w]: x > 2\nr",
            "o = {w 3}\nr = [o.w].count(x -> x > 2) <= 1\nr",
        ),
        (
            "n = 1\nt = `${n is 1}`\nr = exactly 1 x in [1]: x\n[t, r]",
            "n = 1\nt = `${n is 1}`\nr = [1].count(x -> x) == 1\n[t, r]",
        ),
        (
            "a = 1\nb = a + 1\nr = at least 1 s in b |> why |> isolated: s\nr",
            "a = 1\nb = a + 1\nr = (b |> why |> isolated).count(s -> s) >= 1\nr",
        ),
        (
            "class P\nP(a=1 b=2)\nr = exactly 1 p in P: p.b == 2\nr",
            "class P\nP(a=1 b=2)\nr = P.count(p -> p.b == 2) == 1\nr",
        ),
    ] {
        same_run(counting, spelled);
    }
}

#[test]
fn the_accepted_readings_of_the_words_stay() {
    for (source, expected) in [
        ("exactly = 1\no = 2\nexactly 1 o in [2]", json!(true)),
        ("at = 1\nleast = 2\no = 3\nat least 2 o in [3]", json!(true)),
        ("exactly = x -> x * 2\nexactly(4)", json!(8)),
        ("xs = [5, 6]\nxs.at(1)", json!(6)),
        (
            "exactly = \"e\"\no = 1\nt = `${exactly 1 o in [1]: o}`\nt",
            json!("e"),
        ),
        ("most = 3\nleast = 1\n[most, least]", json!([3, 1])),
        (
            "exactly = 1\no = 1\nexactly 1 o in [1] ? \"y\" : \"n\"",
            json!("y"),
        ),
        ("at = {least: 4}\nat.least", json!(4)),
        ("at = 1\nleast = 2\nx = at least\nx", json!(1)),
        (
            "exactly = 2\nmost = 5\nat = 3\n[exactly, most, at]",
            json!([2, 5, 3]),
        ),
        (
            "at = 1\nmost = 4\no = 2\nat most 1 o in [2] ? 7 : 8",
            json!(7),
        ),
        (
            "o = {exactly: 1, least: 2}\n[o.exactly, o.least]",
            json!([1, 2]),
        ),
        (
            "exactly = 1\nx = 2\nall = [2]\nexactly 1 x in all suppose: 3",
            json!(3),
        ),
        (
            "exactly = 1\nx = 1\nys = [1]\nexactly 1 x in ys assert: 1, 1",
            json!(true),
        ),
        (
            "exactly = 1\nx = 1\nxs = [1]\nif exactly is x in xs: r = 5\nr",
            json!(5),
        ),
        ("def exactly(n) => n + 1\nexactly(1)", json!(2)),
    ] {
        assert!(
            !writes_counting(source) || counted_nodes(source) == 0,
            "{source}"
        );
        assert_eq!(evaluate(source), expected, "{source}");
    }
    for (source, error) in [
        (
            "class Order\nexactly 1 o in Order",
            "ReferenceError: exactly is not defined (line 2, column 1)",
        ),
        (
            "x = exactly 1 v in [1]\nx",
            "ReferenceError: exactly is not defined (line 1, column 1)",
        ),
        (
            "exactly 1 x in lambda: x",
            "ReferenceError: exactly is not defined (line 1, column 1)",
        ),
        (
            "exactly = 1\nx = 1\nexactly 1 x in lambda: x",
            "TypeError: function() is not a collection (line 3, column 11)",
        ),
        (
            "exactly 1 x in all Foo: c",
            "ReferenceError: exactly is not defined (line 1, column 1)",
        ),
        (
            "exactly 1 x in ys is T: c",
            "ReferenceError: exactly is not defined (line 1, column 1)",
        ),
        (
            "exactly 1 x in all Foo: lambda",
            "ReferenceError: exactly is not defined (line 1, column 1)",
        ),
        (
            "at least",
            "ReferenceError: at is not defined (line 1, column 1)",
        ),
        (
            "t = `${exactly 1 o in [1]: o}`",
            "ReferenceError: exactly is not defined (line 1, column 1)",
        ),
    ] {
        assert_eq!(failure(source), error, "{source}");
        assert_eq!(counted_nodes(source), 0, "{source}");
    }
    for (source, separated) in [
        ("exactly 1 o in Order", "exactly\n1\no in Order"),
        ("at least 2 o in Order", "at\nleast\n2\no in Order"),
        ("exactly 1 x in lambda: x", "exactly\n1\nx in lambda: x"),
        ("exactly 1 x in all Foo: c", "exactly\n1\nx in all\nFoo: c"),
        (
            "at most 1 o in [2] ? 7 : 8",
            "at\nmost\n1\no in [2] ? 7 : 8",
        ),
    ] {
        assert_eq!(tree(source), tree(separated), "{source}");
    }
    assert_eq!(expression("exactly 1 x in xs: x"), name("exactly"));
    assert_eq!(expression("at least 1 x in xs: x"), name("at"));
    assert_eq!(
        expression("exactly(1)"),
        Expr::Call {
            callee: Box::new(name("exactly")),
            arguments: vec![number(1.0)],
        }
    );
    assert_eq!(
        expression("`${exactly 1 o in [1]: o}`"),
        expression("`${exactly}`")
    );
}

#[test]
fn a_program_that_needs_the_counting_run_reads_every_line_in_it() {
    let program = "class Foo\nFoo()\nc = true\nr = exactly 1 x in all Foo: c\ns = (at least 1 y in [1]: y)\n[r, s]";
    let statements = tree(program);
    assert_eq!(
        statements[3],
        Stmt::Assign {
            target: name("r"),
            value: counted(
                Counting::Exactly,
                number(1.0),
                "x",
                Expr::ClassRef("Foo".to_string()),
                name("c")
            ),
        }
    );
    assert_eq!(evaluate(program), json!([true, true]));
    assert_eq!(
        tree("class Foo\nFoo()\nc = true\nr = exactly 1 x in all Foo: c").len(),
        tree("class Foo\nFoo()\nc = true\nr = exactly\n1\nx in all\nFoo: c").len()
    );
    assert_eq!(
        tree("x = 1\nexactly 1 o in Order\ny = (exactly 1 v in [1]: v)"),
        tree("x = 1\nexactly\n1\no in Order\ny = (exactly 1 v in [1]: v)")
    );
    for (source, expected) in [
        (
            "exactly = \"e\"\no = 1\nt = `${exactly 1 o in [1]: o}`\nr = (exactly 1 v in [1]: v)\n[t, r]",
            json!(["e", true]),
        ),
        (
            "exactly = 1\no = 2\nj = exactly 1 o in [2]\nr = (exactly 1 v in [1]: v)\n[j, r]",
            json!([1, true]),
        ),
        (
            "at = 1\nleast = 2\nk = at least\nr = (at least 1 v in [1]: v)\n[k, r]",
            json!([1, true]),
        ),
    ] {
        assert!(counted_nodes(source) > 0, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    let lambda = "exactly = 1\nx = 1\nf = exactly 1 x in lambda: x\nr = (exactly 1 v in [1]: v)\nr";
    assert_eq!(counted_nodes(lambda), 1);
    assert_eq!(
        failure(lambda),
        "TypeError: function() is not a collection (line 3, column 15)"
    );
}

#[test]
fn a_prefix_that_falls_back_leaves_no_at_variable_behind() {
    let program = "exactly = 0\nv = 1\na = [1]\nis = {k: 1}\nis = {k: 2}\nn = 1\nok = (n is 1)\nr = exactly 1 x in [1]: x\nexactly 1 v in a is@previous.k = 5\n[ok, r, is.k, is@previous.k]";
    let separated = program.replace(
        "exactly 1 v in a is@previous",
        "exactly\n1\nv in a\nis@previous",
    );
    assert_eq!(counted_nodes(program), 1);
    assert_eq!(tree(program), tree(&separated));
    assert_eq!(evaluate(program), json!([true, true, 2, 5]));
    assert_eq!(outcome(&separated), outcome(program));
}

#[test]
fn the_further_error_wins_and_a_tie_keeps_the_accepted_one() {
    for (source, error) in [
        (
            "exactly 1 x in all Foo:",
            "SyntaxError: Unexpected ':' (line 1, column 24)",
        ),
        (
            "class Foo\nexactly 1 x in all Foo:",
            "SyntaxError: Unexpected ':' (line 2, column 24)",
        ),
        (
            "y = (exactly 1 z in [1]: z)\nexactly 1 x in all Foo:",
            "SyntaxError: Unexpected end of input (line 2, column 24)",
        ),
        (
            "exactly 1 x in all Foo:\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "exactly 1 x in [1]:",
            "SyntaxError: Unexpected end of input (line 1, column 20)",
        ),
        (
            "exactly 1 x in [1]: x\ny = )",
            "SyntaxError: Unexpected ')' (line 2, column 6)",
        ),
        (
            "exactly (1 x in [1]: x",
            "SyntaxError: Expected ')' but found identifier 'x' (line 1, column 12)",
        ),
        (
            "at least x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 15)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
    }
}

#[test]
fn malformed_counting_quantifiers_report_where_the_parser_stops() {
    for (source, error) in [
        (
            "exactly 1 x in [1]:",
            "SyntaxError: Unexpected end of input (line 1, column 20)",
        ),
        (
            "exactly 1 x in [1]:\nx",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "y = [exactly 1 x in [1]: ]",
            "SyntaxError: Unexpected ']' (line 1, column 27)",
        ),
        (
            "f = x -> x\nf(exactly 1 x in [1]:)",
            "SyntaxError: Unexpected ')' (line 2, column 23)",
        ),
        (
            "[at least 1 x in [1]: ]",
            "SyntaxError: Unexpected ']' (line 1, column 24)",
        ),
        (
            "r = all t in [1]: exactly 1 x in [t]:",
            "SyntaxError: Unexpected end of input (line 1, column 38)",
        ),
        (
            "exactly 1 x in [1]: )",
            "SyntaxError: Unexpected ')' (line 1, column 22)",
        ),
        (
            "exactly 1 x in [1]: x: 2",
            "SyntaxError: Unexpected ':' (line 1, column 24)",
        ),
        (
            "if exactly 1 x in [1]:\n    r = 1",
            "SyntaxError: Unexpected end of line (line 2, column 5)",
        ),
        (
            "r = exactly 1 x in [1]:\n    x > 0",
            "SyntaxError: Unexpected end of line (line 2, column 5)",
        ),
        (
            "at least x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 15)",
        ),
        (
            "exactly 1 in [1]: 1",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 14)",
        ),
        (
            "exactly 1 x of [1]: x",
            "SyntaxError: Unexpected keyword 'of' (line 1, column 16)",
        ),
        (
            "exactly 1 x in : x",
            "SyntaxError: Unexpected ':' (line 1, column 18)",
        ),
        (
            "exactly (1 +) x in [1]: x",
            "SyntaxError: Unexpected ')' (line 1, column 15)",
        ),
        (
            "exactly 1 + 1 x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 20)",
        ),
        (
            "exactly 2 ** 1 x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 21)",
        ),
        (
            "at most x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 14)",
        ),
        (
            "exactly 1 x in",
            "SyntaxError: Unexpected end of input (line 1, column 15)",
        ),
        (
            "at least most 1 x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 22)",
        ),
        (
            "exactly is x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 17)",
        ),
        (
            "exactly lambda x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 21)",
        ),
        (
            "exactly n => n x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 21)",
        ),
        (
            "exactly 1 x, y in [1]: x",
            "SyntaxError: Unexpected ',' (line 1, column 14)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
    }
    assert_eq!(
        failure("(exactly 1 x in [1]: x) = 2"),
        "SyntaxError: Cannot assign to (exactly 1 x in [1]:x) (line 1, column 1)"
    );
    let nested = format!("ok = {}true", "exactly 1 v in xs: ".repeat(200));
    assert_eq!(
        syntax_error(&nested),
        "SyntaxError: Unexpected keyword 'in' (line 1, column 1180)"
    );
    let quantified = format!("ok = {}true", "all v in xs: ".repeat(200));
    assert_eq!(
        syntax_error(&quantified),
        "SyntaxError: Expressions are nested too deeply (line 1, column 808)"
    );
    let fitting = format!(
        "xs = [1]\nok = {}true\nok",
        "exactly 1 v in xs: ".repeat(40)
    );
    assert_eq!(evaluate(&fitting), json!(true));
}

#[test]
fn deep_nesting_stays_fast_and_bounded() {
    let nest = |depth: usize, inner: &str, tail: &str| {
        let mut source = inner.to_string();
        for _ in 0..depth {
            source = format!("exactly ({source}) x in xs{tail}");
        }
        format!("xs = [1]\nr = {source}\nr")
    };
    let started = Instant::now();
    for depth in [8, 16, 24, 32] {
        let _: String = failure(&nest(depth, "1", ""));
        let _: String = failure(&nest(depth, "1 +", ": x"));
        let _: Result<serde_json::Value, String> = outcome(&nest(depth, "1", ": x"));
    }
    assert_eq!(evaluate(&nest(16, "1", ": x")), json!(true));
    assert_eq!(evaluate(&nest(30, "1", ": x")), json!(true));
    assert_eq!(
        failure(&nest(31, "1", ": x")),
        "SyntaxError: Unexpected keyword 'in' (line 2, column 652)"
    );
    assert_eq!(
        failure(&nest(32, "1", ": x")),
        "SyntaxError: Expected ')' but found identifier 'x' (line 2, column 644)"
    );
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn header_scans_take_the_prefix_the_parser_reads() {
    let counts = [
        "1",
        "n",
        "-1",
        "+n",
        "!n",
        "not n",
        "typeof n",
        "o.k",
        "o.k.m",
        "f()",
        "f(1, 2)",
        "ns[0]",
        "n@previous",
        "(n + 1)",
        "[1].length",
        "\"2\"",
        "true",
        "null",
        "this",
        "$C",
        "sum of ns",
        "why n",
        "o.in",
        "f(o)[0].k",
    ];
    for words in ["exactly", "at least", "at most"] {
        for count in counts {
            let form = format!("{words} {count} x in xs: x");
            let starts = Counting::starting(&spanned(&form)).is_some();
            assert!(starts, "{form}");
            let parsed = expression(&format!("({form})"));
            assert!(matches!(parsed, Expr::Counted { .. }), "{form}");
            assert_eq!(
                parsed.to_string(),
                expression(&parsed.to_string()).to_string(),
                "{form}"
            );
        }
    }
    for count in [
        "is",
        "lambda",
        "exactly",
        "at least",
        "all C",
        "any C",
        "every C",
        "n => n",
        "n -> n",
        "1 + 1",
        "n * 2",
        "2 ** 1",
        "a ? 1 : 2",
        "",
        "in",
    ] {
        let form = format!("exactly {count} x in xs: x");
        assert!(Counting::starting(&spanned(&form)).is_none(), "{form}");
        assert!(
            parse_expression(&format!("({form})"))
                .map_or(true, |parsed| !matches!(parsed, Expr::Counted { .. })),
            "{form}"
        );
    }
    for form in [
        "exactly 1 x",
        "exactly 1 x of xs",
        "exactly 1 1 in xs",
        "at 1 x in xs",
        "at\nleast 1 x in xs",
        "most 1 x in xs",
        "least 1 x in xs",
        "Exactly 1 x in xs",
    ] {
        assert!(Counting::starting(&spanned(form)).is_none(), "{form}");
    }
    for form in [
        "exactly 1 x in",
        "at /* c */ least 1 x in",
        "at least (1\n+ 1) x in",
        "at most [1,\n2].length x in",
    ] {
        assert!(Counting::starting(&spanned(form)).is_some(), "{form}");
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "nucleoid-counting-quantifiers-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_read_counting_quantifiers() {
    let file = SourceFile::new("file");
    for (program, spelled, expected) in [
        (
            "xs = [1, 2]\nok = exactly 1 x in xs: x > 1\nxs.push(3)\nok",
            "xs = [1, 2]\nok = xs.count(x -> x > 1) == 1\nxs.push(3)\nok",
            "false\n",
        ),
        (
            "class Team\nclass Worker\nred = Team()\nWorker(team=red, lead=true)\nana = Worker(team=Team())\nstaffed = all t in Team: exactly 1 w in Worker: w.team == t && w.lead\nana.lead = true\nstaffed",
            "class Team\nclass Worker\nred = Team()\nWorker(team=red, lead=true)\nana = Worker(team=Team())\n$Team.ok = Worker.count(w -> w.team == $Team && w.lead) == 1\nstaffed = Team.every(.ok)\nana.lead = true\nstaffed",
            "true\n",
        ),
    ] {
        for options in [&[][..], &["--json"][..]] {
            let written = file.run(program, options);
            let accepted = file.run(spelled, options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, accepted.stdout, "{options:?}");
        }
        assert_eq!(
            String::from_utf8(file.run(program, &["--json"]).stdout).unwrap(),
            expected
        );
    }
    let program = "xs = [1, 2]\nok = exactly 1 x in xs: x > 1\nxs.push(3)\nok";
    let spelled = "xs = [1, 2]\nok = xs.count(x -> x > 1) == 1\nxs.push(3)\nok";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(program, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert_eq!(
            written.stdout,
            file.run(spelled, options).stdout,
            "{options:?}"
        );
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(
            graph.contains("  ok [variable]\n    reads    xs\n"),
            "{graph}"
        );
    }
    let failed = file.run("ok = exactly 1 v in [1]:\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "SyntaxError: Unexpected end of line (line 2, column 1)\n"
    );
    let session = "xs = [1, 2, 3]\nok = exactly 2 x in xs: x > 1\nok\nxs.push(4)\nok\nif at least 3 x in xs: x > 1\n    state = \"many\"\n\nstate\nif false\n    state = \"none\"\nelse at most 1 x in xs: x > 3\n    state = \"few\"\n\nstate\nexactly 1 x in xs: )\nok\n.exit\n";
    let accepted_session = "xs = [1, 2, 3]\nok = xs.count(x -> x > 1) == 2\nok\nxs.push(4)\nok\nif xs.count(x -> x > 1) >= 3\n    state = \"many\"\n\nstate\nif false\n    state = \"none\"\nelse xs.count(x -> x > 3) <= 1\n    state = \"few\"\n\nstate\nxs.count(x -> x) == )\nok\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[1.0,2.0,3.0]\ntrue\ntrue\n4.0\nfalse\n\"many\"\n\"many\"\n\"few\"\n\"few\"\nfalse\n"
            } else {
                "1,2,3\ntrue\ntrue\n4\nfalse\nmany\nmany\nfew\nfew\nfalse\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Unexpected ')' (line 1, column 20)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.176.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-176-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(counted_nodes(&record.code) > 0, "{}", record.id);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        assert!(count > 0, "{}", record.id);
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

#[test]
fn parse_program_and_parse_expression_read_the_same_nodes() {
    let program = parse_program("r = exactly 1 x in [1]: x").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: expression("(exactly 1 x in [1]: x)"),
        }]
    );
    assert_eq!(
        expression("(at least 2 x in [1, 2]: x) && true"),
        Expr::Logical {
            operator: LogicalOp::And,
            left: Box::new(counted(
                Counting::AtLeast,
                number(2.0),
                "x",
                Expr::List(vec![number(1.0), number(2.0)]),
                name("x")
            )),
            right: Box::new(Expr::Bool(true)),
        }
    );
    assert_eq!(
        expression("(exactly 1 x in xs: x && true)"),
        counted(
            Counting::Exactly,
            number(1.0),
            "x",
            name("xs"),
            expression("x && true")
        )
    );
    assert_eq!(
        expression("[exactly 1 x in xs: x, at most 0 y in ys: y]"),
        Expr::List(vec![
            counted(Counting::Exactly, number(1.0), "x", name("xs"), name("x")),
            counted(Counting::AtMost, number(0.0), "y", name("ys"), name("y")),
        ])
    );
}

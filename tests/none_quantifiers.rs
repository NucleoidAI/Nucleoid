mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token, tokenize};
use nucleoid::lang::ast::{
    BinaryOp, Counting, Expr, LogicalOp, Quantifier, Stmt, parse, parse_expression, parse_program,
};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid states that no instance meets a condition with none",
    "Nucleoid applies none to explanation steps and list items in functions",
    "Nucleoid marks objects with none in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str =
    "Nucleoid states that no open team lacks a lead with nested none quantifiers";
const README_TITLE: &str = "None quantifiers keep recalled products off the shelf";
const EXAMPLES_TITLE: &str = "None quantifiers keep the rooms without a loud guest";

struct Counterpart {
    title: &'static str,
    lines: [(&'static str, &'static str); 2],
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        lines: [
            (
                "safe = none m in Machine: m.hot && m.running",
                "safe = !any m in Machine: m.hot && m.running",
            ),
            (
                "idle = none m in Machine: m.running && m.loaded",
                "idle = !any m in Machine: m.running && m.loaded",
            ),
        ],
        before: 100,
        after: 98,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        lines: [
            (
                "def avoids(names) => none s in why total: s.node in names",
                "def avoids(names) => !any s in why total: s.node in names",
            ),
            (
                "def clean(words) => none w in words: w in [\"spam\", \"ad\"]",
                "def clean(words) => !any w in words: w in [\"spam\", \"ad\"]",
            ),
        ],
        before: 105,
        after: 103,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        lines: [
            (
                "if none other in Object: other.shown && other.volume > $Object.volume:",
                "if !any other in Object: other.shown && other.volume > $Object.volume:",
            ),
            (
                "$Object.leftmost = none other in Object: other.shown && other.x < $Object.x",
                "$Object.leftmost = !any other in Object: other.shown && other.x < $Object.x",
            ),
        ],
        before: 181,
        after: 179,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        lines: [
            (
                "staffed = none t in Team: t.open && none w in Worker: w.team == t && w.lead",
                "staffed = all t in Team: !t.open || any w in Worker: w.team == t && w.lead",
            ),
            (
                "present = none w in Worker: w.lead && w.leave",
                "present = !any w in Worker: w.lead && w.leave",
            ),
        ],
        before: 135,
        after: 133,
    },
    Counterpart {
        title: README_TITLE,
        lines: [
            (
                "safe = none p in Product: p.recalled && p.listed",
                "safe = !any p in Product: p.recalled && p.listed",
            ),
            (
                "stocked = none p in Product: p.listed && p.empty",
                "stocked = !any p in Product: p.listed && p.empty",
            ),
        ],
        before: 100,
        after: 98,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        lines: [
            (
                "calm = Room.filter(r -> none g in Guest: g.room == r && g.loud)",
                "calm = Room.filter(r -> !any g in Guest: g.room == r && g.loud)",
            ),
            (
                "settled = none g in Guest: g.loud && g.late",
                "settled = !any g in Guest: g.loud && g.late",
            ),
        ],
        before: 129,
        after: 127,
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

fn opens_none(window: &[Spanned]) -> bool {
    matches!(
        window,
        [word, binder, keyword, ..]
            if word.token == Token::Identifier("none".to_string())
                && matches!(binder.token, Token::Identifier(_))
                && keyword.token == Token::Keyword(Keyword::In)
    )
}

fn none_prefixes(source: &str) -> usize {
    let tokens = spanned(source);
    let mut found = 0;
    for (index, token) in tokens.iter().enumerate() {
        if opens_none(&tokens[index..]) {
            found += 1;
        }
        if let Token::Template(raw) = &token.token {
            for interpolation in interpolations(raw) {
                found += none_prefixes(interpolation);
            }
        }
    }
    found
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

fn none_nodes(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("Quantified { quantifier: None,")
        .count()
}

fn writes_none(source: &str) -> bool {
    none_nodes(source) > 0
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

fn quantified(quantifier: Quantifier, binder: &str, collection: Expr, condition: Expr) -> Expr {
    Expr::Quantified {
        quantifier,
        binder: binder.to_string(),
        collection: Box::new(collection),
        condition: Box::new(condition),
    }
}

fn binary(operator: BinaryOp, left: Expr, right: Expr) -> Expr {
    Expr::Binary {
        operator,
        left: Box::new(left),
        right: Box::new(right),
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
            title: "none quantifier".to_string(),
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

fn steps(source: &str) -> u64 {
    (1..=1_000)
        .find(|&limit| {
            let mut runtime = Runtime::new();
            runtime.set_step_limit(NonZeroU64::new(limit));
            runtime.run(source).is_ok()
        })
        .unwrap_or_else(|| panic!("{source} needs more than 1,000 steps"))
}

fn same_run(written: &str, spelled: &str) -> Result<serde_json::Value, String> {
    assert!(writes_none(written), "{written}");
    assert!(!writes_none(spelled), "{spelled}");
    let result = outcome(written);
    assert_eq!(result, outcome(spelled), "{written}");
    result
}

fn dependency_set(runtime: &Runtime, key: &NodeKey) -> Vec<String> {
    let mut names: Vec<String> = runtime
        .graph
        .retrieve(key)
        .unwrap_or_else(|| panic!("{key:?} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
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

#[test]
fn only_the_new_cases_write_none_quantifiers_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_none(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        assert_eq!(
            none_nodes(&case.source),
            none_prefixes(&case.source),
            "{}",
            case.title
        );
        assert!(none_nodes(&case.source) >= 2, "{}", case.title);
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
    assert_eq!(assertions, 16);
    assert_eq!(cases, 1813);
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
        let mut spelled = case.source.clone();
        for (line, spelling) in counterpart.lines {
            assert_eq!(case.source.matches(line).count(), 1, "{line}");
            spelled = spelled.replace(line, spelling);
        }
        assert!(!writes_none(&spelled), "{}", counterpart.title);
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
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            common::assertions::protected_assertions(&tree(&spelled)),
            assertions,
            "{}",
            counterpart.title
        );
        let accepted = common::Case {
            title: case.title.clone(),
            source: spelled,
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions.len()),
            run_checked(&accepted, assertions.len()),
            "{}",
            counterpart.title
        );
    }
}

#[test]
fn the_new_cases_stand_after_nuc_188_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid reads the class in an is value that starts with a dot after an implicit target",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid writes the properties a class level conditional sets with a leading dot",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Implicit targets state an order's perks once",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Implicit targets keep every item's reorder state",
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
        .split_once("### None quantifiers\n\n```\n")
        .expect("the language reference documents none quantifiers");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("false"));
    for line in [
        "[NUC 189](nuc-0189.md)",
        "none name in collection: condition    true when the condition holds for no member (NUC 189)",
        "[none quantifiers](../nucleoid.spec.md#none-quantifiers)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let counting = reference.find("\n### Counting quantifiers\n").unwrap();
    let none = reference.find("\n### None quantifiers\n").unwrap();
    let hypotheticals = reference.find("\n### Hypotheticals\n").unwrap();
    assert!(counting < none && none < hypotheticals);
    let summary = reference
        .find("\nnone name in collection: condition ")
        .unwrap();
    let at_most = reference
        .find("\nat most n name in collection: cond ")
        .unwrap();
    let grouped = reference
        .find("\n(all name in collection: condition) ")
        .unwrap();
    assert!(at_most < summary && summary < grouped);
    assert!(include_str!("../FEATURES.md").contains("[NUC 189](docs/nuc-0189.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 189](nuc-0189.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let counting = specification.find("\n## Counting quantifiers\n").unwrap();
    let paths = specification
        .find("\n## Transitive property paths\n")
        .unwrap();
    let hypotheticals = specification.find("\n## Hypotheticals\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## None quantifiers\n")
        .expect("the specification states none quantifiers");
    assert!(counting < before.len() && before.len() < paths && paths < hypotheticals);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/none_quantifiers.rs`"));
    assert!(contract.contains("[NUC 189](docs/nuc-0189.md)"));
    assert!(!contract.contains("```"));
}

#[test]
fn none_builds_one_quantified_node_that_renders_grouped() {
    let expected = quantified(
        Quantifier::None,
        "v",
        name("xs"),
        binary(BinaryOp::Greater, name("v"), number(0.0)),
    );
    assert_eq!(expression("(none v in xs: v > 0)"), expected);
    assert_eq!(expression("(none v in xs:v>0)"), expected);
    assert_eq!(expected.to_string(), "(none v in xs:v>0)");
    assert_eq!(Quantifier::None.as_str(), "none");
    for (source, canonical) in [
        ("ok = none v in xs: v > 0", "ok=(none v in xs:v>0)"),
        (
            "ok = none o in Order: o.late && o.paid",
            "ok=(none o in Order:o.late&&o.paid)",
        ),
        (
            "ok = none t in Team: t.open && none w in Worker: w.team == t",
            "ok=(none t in Team:t.open&&(none w in Worker:w.team==t))",
        ),
        (
            "ok = all t in Team: none w in Worker: w.team == t",
            "ok=(all t in Team:(none w in Worker:w.team==t))",
        ),
        (
            "ok = none s in why c |> stated: s.holds < 0",
            "ok=(none s in c|>why|>stated:s.holds<0)",
        ),
        (
            "ok = (none v in xs: v > 0) ? 1 : 2",
            "ok=((none v in xs:v>0)?1:2)",
        ),
        ("ok = !(none v in xs: v)", "ok=!(none v in xs:v)"),
    ] {
        let statements = tree(source);
        assert_eq!(generate_all(&statements), canonical, "{source}");
        assert_eq!(tree(canonical), statements, "{source}");
    }
    for window in ["none x in xs", "none none in xs", "none Order in xs"] {
        let tokens = spanned(window);
        assert_eq!(
            Quantifier::starting(&tokens[0].token, &tokens[1].token, &tokens[2].token),
            None,
            "{window}"
        );
        assert!(Counting::starting(&tokens).is_none(), "{window}");
    }
    for (window, quantifier) in [
        ("all x in xs", Quantifier::All),
        ("every x in xs", Quantifier::All),
        ("any x in xs", Quantifier::Any),
    ] {
        let tokens = spanned(window);
        assert_eq!(
            Quantifier::starting(&tokens[0].token, &tokens[1].token, &tokens[2].token),
            Some(quantifier),
            "{window}"
        );
    }
}

#[test]
fn none_is_the_negation_of_any_for_every_member_order_and_collection() {
    for (written, spelled, expected) in [
        (
            "xs = [1, 2, 3]\nnone x in xs: x > 2",
            "xs = [1, 2, 3]\n!any x in xs: x > 2",
            json!(false),
        ),
        (
            "xs = [1, 2, 3]\nnone x in xs: x > 5",
            "xs = [1, 2, 3]\n!any x in xs: x > 5",
            json!(true),
        ),
        ("none x in []: x", "!any x in []: x", json!(true)),
        (
            "none x in [0, \"\", null, false]: x",
            "!any x in [0, \"\", null, false]: x",
            json!(true),
        ),
        (
            "none x in [0, \"a\"]: x",
            "!any x in [0, \"a\"]: x",
            json!(false),
        ),
        (
            "class C\nC(k=1)\nC(k=2)\nnone c in C: c.k > 1",
            "class C\nC(k=1)\nC(k=2)\n!any c in C: c.k > 1",
            json!(false),
        ),
        (
            "class C\nnone c in C: c.k",
            "class C\n!any c in C: c.k",
            json!(true),
        ),
        (
            "class C\nC(k=1)\ncs = C\nnone c in cs: c.k == 1",
            "class C\nC(k=1)\ncs = C\n!any c in cs: c.k == 1",
            json!(false),
        ),
        (
            "a = 1\nb = a + 2\nnone s in why b: s.holds > 2",
            "a = 1\nb = a + 2\n!any s in why b: s.holds > 2",
            json!(false),
        ),
        (
            "a = 1\nb = a + 2\nnone s in b |> why |> stated: s.holds > 2",
            "a = 1\nb = a + 2\n!any s in b |> why |> stated: s.holds > 2",
            json!(true),
        ),
        (
            "xs = [1, 2]\nnone x in xs: x > 1 ? \"a\" : \"\"",
            "xs = [1, 2]\n!any x in xs: x > 1 ? \"a\" : \"\"",
            json!(false),
        ),
        (
            "x = 9\nxs = [1, 2]\nr = none x in xs: x > 5\n[r, x]",
            "x = 9\nxs = [1, 2]\nr = !any x in xs: x > 5\n[r, x]",
            json!([true, 9]),
        ),
    ] {
        assert_eq!(same_run(written, spelled), Ok(expected), "{written}");
    }
    let log = "log = []\ndef note(x):\n    log.push(x)\n    return x > 1\n";
    for (collection, expected) in [
        ("[1, 2, 3]", json!([false, [1, 2]])),
        ("[0, 1]", json!([true, [0, 1]])),
    ] {
        let written = format!("{log}r = none x in {collection}: note(x)\n[r, log]");
        let spelled = format!("{log}r = !any x in {collection}: note(x)\n[r, log]");
        assert_eq!(same_run(&written, &spelled), Ok(expected), "{written}");
    }
    for (written, any) in [
        (
            "xs = null\nr = none x in xs: x\nr",
            "xs = null\nr = any x in xs: x\nr",
        ),
        (
            "r = none x in undefined: x\nr",
            "r = any x in undefined: x\nr",
        ),
        (
            "o = {}\nr = none x in o.missing: x\nr",
            "o = {}\nr = any x in o.missing: x\nr",
        ),
    ] {
        assert!(writes_none(written), "{written}");
        assert_eq!(outcome(written), Ok(serde_json::Value::Null), "{written}");
        assert_eq!(outcome(any), Ok(serde_json::Value::Null), "{any}");
    }
    for (written, any) in [
        ("r = none x in 5: x", "r = any x in 5: x"),
        ("r = none x in \"ab\": x", "r = any x in \"ab\": x"),
        (
            "o = {a: 1}\nr = none x in o: x",
            "o = {a: 1}\nr = any x in o: x",
        ),
        ("r = none o in Ghost: o.late", "r = any o in Ghost: o.late"),
        (
            "r = none x in [1, \"a\"]: x.foo()",
            "r = any x in [1, \"a\"]: x.foo()",
        ),
        ("r = none x in [1]: missing", "r = any x in [1]: missing"),
        ("r = none x in [1]: x > 5\nx", "r = any x in [1]: x > 5\nx"),
    ] {
        assert!(writes_none(written), "{written}");
        assert_eq!(failure(written), failure(any), "{written}");
    }
    assert_eq!(
        failure("r = none x in 5: x"),
        "TypeError: 5 is not a collection (line 1, column 1)"
    );
    assert_eq!(
        failure("r = none o in Ghost: o.late"),
        "ReferenceError: Ghost is not defined (line 1, column 1)"
    );
    assert_eq!(
        evaluate("r = none x in [1, \"a\"]: x == 1 || x.foo()\nr"),
        json!(false)
    );
}

#[test]
fn none_reads_depends_and_visits_members_as_any_does() {
    let setup = "class Order\na = Order(late=false)\nb = Order(late=true)\nc = Order(late=false)\nxs = [1, 5, 2]\n";
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    let _: serde_json::Value = checked(
        &mut written,
        &format!("{setup}quiet = none o in Order: o.late\nsmall = none x in xs: x > 4"),
    );
    let _: serde_json::Value = checked(
        &mut spelled,
        &format!("{setup}quiet = !any o in Order: o.late\nsmall = !any x in xs: x > 4"),
    );
    for step in [
        "[quiet, small]",
        "b.late = false",
        "[quiet, small]",
        "c.late = true",
        "[quiet, small]",
        "xs = [1, 2]",
        "[quiet, small]",
        "Order(late=true)",
        "[quiet, small]",
    ] {
        assert_eq!(
            outcome_in(&mut written, step),
            outcome_in(&mut spelled, step),
            "{step}"
        );
        for name in ["quiet", "small"] {
            let key = NodeKey::variable(name);
            assert_eq!(
                dependency_set(&written, &key),
                dependency_set(&spelled, &key),
                "{name} after {step}"
            );
        }
    }
    assert_eq!(
        outcome_in(&mut written, "[quiet, small]"),
        Ok(json!([false, true]))
    );
    let note = "log = []\ndef note(x):\n    log.push(x)\n    return x\n";
    for (limit, expected) in [
        (3, json!([false, [1, 2, 3, 4]])),
        (5, json!([false, [1, 2, 3, 4, 5, 6]])),
        (9, json!([true, [1, 2, 3, 4, 5, 6, 7, 8, 9]])),
    ] {
        let program = |word: &str| {
            format!(
                "{note}xs = [1, 2, 3, 4, 5, 6, 7, 8, 9]\nr = {word} x in xs: note(x) > {limit}\n[r, log]"
            )
        };
        assert_eq!(
            same_run(&program("none"), &program("!any")),
            Ok(expected),
            "{limit}"
        );
    }
    let instances = |word: &str| {
        format!(
            "{note}class Seat\nSeat(n=1)\nSeat(n=2)\nSeat(n=3)\nr = {word} s in Seat: note(s.n) > 1\n[r, log]"
        )
    };
    assert_eq!(
        same_run(&instances("none"), &instances("!any")),
        Ok(json!([false, [1, 2]]))
    );
    for (limit, expected) in [(3, 6), (5, 8), (9, 11)] {
        let program = |word: &str| {
            format!("xs = [1, 2, 3, 4, 5, 6, 7, 8, 9]\nr = {word} x in xs: x > {limit}")
        };
        assert_eq!(steps(&program("none")), expected, "{limit}");
        assert_eq!(steps(&program("!any")), expected, "{limit}");
        assert_eq!(steps(&program("exactly 0")), 11, "{limit}");
    }
    let population = |word: &str| {
        format!("class Seat\nSeat(n=1)\nSeat(n=2)\nSeat(n=3)\nr = {word} s in Seat: s.n > 1")
    };
    assert_eq!(steps(&population("none")), steps(&population("!any")));
}

#[test]
fn conditions_read_binders_parameters_this_and_class_level_instances() {
    for (written, spelled, expected) in [
        (
            "A = [[1], [2, 3]]\nnone a in A: none b in a: b > 1",
            "A = [[1], [2, 3]]\n!any a in A: !any b in a: b > 1",
            json!(false),
        ),
        (
            "A = [[1], [0]]\nnone a in A: none b in a: b > 1",
            "A = [[1], [0]]\n!any a in A: !any b in a: b > 1",
            json!(false),
        ),
        (
            "A = [[2], [3]]\nnone a in A: none b in a: b > 1",
            "A = [[2], [3]]\n!any a in A: !any b in a: b > 1",
            json!(true),
        ),
        (
            "xs = [1, 2]\nys = [2, 3]\nall x in xs: none y in ys: y == x * 5",
            "xs = [1, 2]\nys = [2, 3]\nall x in xs: !any y in ys: y == x * 5",
            json!(true),
        ),
        (
            "xs = [1, 2]\nys = [2, 3]\nany x in xs: none y in ys: y < x",
            "xs = [1, 2]\nys = [2, 3]\nany x in xs: !any y in ys: y < x",
            json!(true),
        ),
        (
            "xs = [1, 2]\nnone x in xs: exactly 1 y in xs: y > x",
            "xs = [1, 2]\n!any x in xs: exactly 1 y in xs: y > x",
            json!(false),
        ),
        (
            "xs = [1, 2]\nexactly 1 x in xs: none y in xs: y > x",
            "xs = [1, 2]\nexactly 1 x in xs: !any y in xs: y > x",
            json!(true),
        ),
        (
            "xs = [1, 2]\nevery x in xs: none y in xs: y > x + 5",
            "xs = [1, 2]\nevery x in xs: !any y in xs: y > x + 5",
            json!(true),
        ),
        (
            "def low(xs, cap) => none x in xs: x > cap\n[low([1, 2], 2), low([3], 2)]",
            "def low(xs, cap) => !any x in xs: x > cap\n[low([1, 2], 2), low([3], 2)]",
            json!([true, false]),
        ),
        (
            "class Box(limit):\n    this.limit = limit\n    def calm(xs) => none x in xs: x > this.limit\nb = Box(3)\n[b.calm([1, 2]), b.calm([5])]",
            "class Box(limit):\n    this.limit = limit\n    def calm(xs) => !any x in xs: x > this.limit\nb = Box(3)\n[b.calm([1, 2]), b.calm([5])]",
            json!([true, false]),
        ),
        (
            "groups = [[1, 2], [5]]\ngroups.map(g -> none v in g: v > g.length)",
            "groups = [[1, 2], [5]]\ngroups.map(g -> !any v in g: v > g.length)",
            json!([true, false]),
        ),
    ] {
        assert_eq!(same_run(written, spelled), Ok(expected), "{written}");
    }
    let class_level = |word: &str| {
        format!(
            "class Shape\na = Shape(shown=true, size=2)\nb = Shape(shown=false, size=9)\n$Shape.biggest = {word} other in Shape: other.shown && other.size > $Shape.size\nc = Shape(shown=true, size=5)\n[a.biggest, b.biggest, c.biggest]"
        )
    };
    assert_eq!(
        same_run(&class_level("none"), &class_level("!any")),
        Ok(json!([false, true, true]))
    );
    assert_eq!(
        failure("r = none x in [1]: x\nx"),
        "ReferenceError: x is not defined (line 2, column 1)"
    );
    assert_eq!(
        evaluate("x = 7\nr = none x in [1, 2]: x > 1\n[r, x]"),
        json!([false, 7])
    );
    assert_eq!(
        failure("xs = [1]\nf = v -> v > x\nr = none x in xs: f(x)\nr"),
        failure("xs = [1]\nf = v -> v > x\nr = any x in xs: f(x)\nr")
    );
    let member = "xs = [1, 2, 3]\nys = [2]\nr = none x in xs: x in ys\nr";
    assert_eq!(
        same_run(member, &member.replace("none x", "!any x")),
        Ok(json!(false))
    );
    for (source, expected) in [
        (
            "xs = [1, 2, 3]\nys = [2]\nr = exactly 1 x in xs: x in ys\nr",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nys = [2]\nr = at least 1 x in xs: x not in ys\nr",
            json!(true),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn class_level_rules_bind_the_binder_and_check_everything_else() {
    for (rule, expected) in [
        (
            "$C.p = none x in C: x.k == missing",
            Err("ReferenceError: missing is not defined"),
        ),
        (
            "$C.p = none x in missing: x",
            Err("ReferenceError: missing is not defined"),
        ),
        ("$C.p = none x in C: x.p", Ok(serde_json::Value::Null)),
    ] {
        for population in ["", "C(k=1)\n"] {
            let written = format!("class C\n{population}{rule}");
            let any = written.replace("none x", "any x");
            assert!(writes_none(&written), "{written}");
            let line = 2 + population.lines().count();
            let result = outcome(&written);
            assert_eq!(result, outcome(&any), "{written}");
            assert_eq!(
                result,
                expected
                    .clone()
                    .map_err(|message| format!("{message} (line {line}, column 1)")),
                "{written}"
            );
        }
    }
    let before = "class Shape\na = Shape(shown=true, size=2)\nb = Shape(shown=true, size=5)\nif none other in Shape: other.shown && other.size > $Shape.size:\n    $Shape.top = true\nc = Shape(shown=false, size=9)\n[a.top, b.top, c.top]";
    let spelled = before.replace("none other", "!any other");
    assert_eq!(same_run(before, &spelled), Ok(json!([null, true, true])));
    let after = "class Shape\nif none other in Shape: other.shown && other.size > $Shape.size:\n    $Shape.top = true\nc = Shape(shown=false, size=9)\n[c.top]";
    assert_eq!(
        same_run(after, &after.replace("none other", "!any other")),
        Ok(json!([true]))
    );
    for (program, expected) in [
        (
            "class S\na = S(size=2)\nb = S()\nif none o in S: o.size > $S.size:\n    $S.top = true\n[a.top, b.top]",
            json!([null, null]),
        ),
        (
            "class S\na = S(size=2)\nif none o in S: o.size > $S.size:\n    $S.top = true\nt = a.top\nb = S(size=5)\n[t, a.top, b.top]",
            json!([true, true, true]),
        ),
        (
            "class S\na = S(size=2)\n$S.top = none o in S: o.size > $S.size\nt = a.top\nb = S(size=5)\n[t, a.top, b.top]",
            json!([false, false, true]),
        ),
    ] {
        assert_eq!(
            same_run(program, &program.replace("none o", "!any o")),
            Ok(expected),
            "{program}"
        );
    }
}

#[test]
fn none_quantifiers_stay_live_and_roll_back_failed_updates() {
    let initial = r#"
def check(value):
    if value < 0:
        throw "NEGATIVE"
    return value > 5
xs = [1]
quiet = none x in xs: check(x)
class Item(qty):
    this.qty = qty
item = Item(2)
valid = none i in Item: check(i.qty)
assert(quiet, true)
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
    let error = actual.run("broken = none x in missing: x").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    checked(
        &mut actual,
        "mid = Item(9)\nassert(valid, false)\nmid.qty = 4\nassert(valid, true)\nxs.push(7)\nassert(quiet, false)",
    );
    for (source, expected) in [
        (
            "class Seat\na = Seat(taken=false)\nfree = none s in Seat: s.taken\ntry: a.taken = true; assert: free, false; throw 1 catch: assert: error, 1\n[free, a.taken]",
            json!([true, false]),
        ),
        (
            "class Part\nPart(bad=false)\nclean = none p in Part: p.bad\nlater = suppose: Part(bad=true); clean\n[later, clean, Part.length]",
            json!([false, true, 1]),
        ),
        (
            "xs = [1, 2]\nr = suppose: xs.push(9); none x in xs: x > 5\n[r, none x in xs: x > 5]",
            json!([false, true]),
        ),
        (
            "limit = 5\nxs = [1, 6]\nr = none x in xs: x > limit.value\nlimit = 0\nkept = r\nlimit = 9\n[kept, r]",
            json!([false, false]),
        ),
        (
            "xs = [1, 6]\ncap = 5\nr = none x in xs.value: x > cap\nxs.push(9)\ncap = 9\nr",
            json!(true),
        ),
    ] {
        let mut runtime = Runtime::new();
        assert_eq!(checked(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn none_quantifiers_over_selections_are_reasoning_observers() {
    let mut runtime = Runtime::new();
    let _: Result<serde_json::Value, String> = outcome_in(
        &mut runtime,
        "a = 1\nb = a + 2\nc = b * 2\nsane = none s in why c: s.holds < 0\nplain = none v in [a, b]: v < 0",
    );
    assert_eq!(
        outcome_in(&mut runtime, "(affects a).map(s => s.node)"),
        Ok(json!(["b", "plain", "c"]))
    );
    assert_eq!(outcome_in(&mut runtime, "(why sane).length"), Ok(json!(0)));
    assert_eq!(
        outcome_in(&mut runtime, "(why plain).map(s => s.node)"),
        Ok(json!(["plain", "a", "b"]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "(why plain)[0].rule"),
        Ok(json!("plain = (none v in [a,b]:v<0)"))
    );
    assert_eq!(
        outcome_in(&mut runtime, "(model |> stated).map(s => s.node)"),
        Ok(json!(["a"]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "[sane, plain]"),
        Ok(json!([true, true]))
    );
    let _: Result<serde_json::Value, String> = outcome_in(&mut runtime, "d = -5\nb = a + d");
    assert_eq!(
        outcome_in(&mut runtime, "[sane, plain]"),
        Ok(json!([false, false]))
    );
    let setup = "class Check\nc1 = Check()\nc1.failed = false\nc2 = Check()\nc2.failed = true\n";
    let mut written = Runtime::new();
    let _: Result<serde_json::Value, String> = outcome_in(
        &mut written,
        &format!("{setup}clean = none c in Check: c.failed"),
    );
    let mut spelled = Runtime::new();
    let _: Result<serde_json::Value, String> = outcome_in(
        &mut spelled,
        &format!("{setup}clean = !any c in Check: c.failed"),
    );
    for probe in [
        "(why clean).map(s => [s.node, s.holds, s.state, s.from])",
        "(affects c1.failed).map(s => s.node)",
        "(affects c2.failed).map(s => s.node)",
        "(model |> derived).map(s => s.node)",
        "clean",
    ] {
        assert_eq!(
            outcome_in(&mut written, probe),
            outcome_in(&mut spelled, probe),
            "{probe}"
        );
    }
    assert_eq!(
        outcome_in(&mut written, "(why clean)[0].rule"),
        Ok(json!("clean = (none c in Check:c.failed)"))
    );
}

#[test]
fn none_quantifiers_stand_wherever_quantifiers_stand() {
    for (written, spelled, expected) in [
        (
            "xs = [1, 2]\nr = none x in xs: x > 5\nr",
            "xs = [1, 2]\nr = !any x in xs: x > 5\nr",
            json!(true),
        ),
        (
            "xs = [1, 2]\nr = true && none x in xs: x > 5\nr",
            "xs = [1, 2]\nr = true && !any x in xs: x > 5\nr",
            json!(true),
        ),
        (
            "xs = [1, 2]\nr = false || none x in xs: x > 1\nr",
            "xs = [1, 2]\nr = false || !any x in xs: x > 1\nr",
            json!(false),
        ),
        (
            "xs = [1, 2]\nr = !none x in xs: x > 1\nr",
            "xs = [1, 2]\nr = !!any x in xs: x > 1\nr",
            json!(true),
        ),
        (
            "xs = [1, 2]\nr = not none x in xs: x > 1\nr",
            "xs = [1, 2]\nr = not !any x in xs: x > 1\nr",
            json!(true),
        ),
        (
            "xs = [1, 2]\n[none x in xs: x > 5, 3]",
            "xs = [1, 2]\n[!any x in xs: x > 5, 3]",
            json!([true, 3]),
        ),
        (
            "xs = [1, 2]\no = {a: none x in xs: x > 5, b: 1}\n[o.a, o.b]",
            "xs = [1, 2]\no = {a: !any x in xs: x > 5, b: 1}\n[o.a, o.b]",
            json!([true, 1]),
        ),
        (
            "xs = [1, 2]\no = {a: none x in xs: x > 5\nb: 1}\n[o.a, o.b]",
            "xs = [1, 2]\no = {a: !any x in xs: x > 5\nb: 1}\n[o.a, o.b]",
            json!([true, 1]),
        ),
        (
            "xs = [1, 2]\nf = v -> !v\nf(none x in xs: x > 5)",
            "xs = [1, 2]\nf = v -> !v\nf(!any x in xs: x > 5)",
            json!(false),
        ),
        (
            "xs = [1, 2]\nm = [\"no\", \"yes\"]\nm[(none x in xs: x > 5) ? 1 : 0]",
            "xs = [1, 2]\nm = [\"no\", \"yes\"]\nm[(!any x in xs: x > 5) ? 1 : 0]",
            json!("yes"),
        ),
        (
            "xs = [1, 2]\nr = (none x in xs: x > 1) ? \"none\" : \"some\"\nr",
            "xs = [1, 2]\nr = (!any x in xs: x > 1) ? \"none\" : \"some\"\nr",
            json!("some"),
        ),
        (
            "xs = [1, 2]\nassert: none x in xs: x > 5, true\n1",
            "xs = [1, 2]\nassert: !any x in xs: x > 5, true\n1",
            json!(1),
        ),
        (
            "def f(xs):\n    return none x in xs: x > 1\n[f([1]), f([2])]",
            "def f(xs):\n    return !any x in xs: x > 1\n[f([1]), f([2])]",
            json!([true, false]),
        ),
        (
            "f = (xs) => none x in xs: x > 1\n[f([1]), f([2])]",
            "f = (xs) => !any x in xs: x > 1\n[f([1]), f([2])]",
            json!([true, false]),
        ),
        (
            "f = lambda xs: none x in xs: x > 1\n[f([1]), f([2])]",
            "f = lambda xs: !any x in xs: x > 1\n[f([1]), f([2])]",
            json!([true, false]),
        ),
        (
            "f = function(xs) { return none x in xs: x > 1 }\n[f([1]), f([2])]",
            "f = function(xs) { return !any x in xs: x > 1 }\n[f([1]), f([2])]",
            json!([true, false]),
        ),
        (
            "xs = [1, 2]\nif none x in xs: x > 3:\n    r = \"small\"\nr",
            "xs = [1, 2]\nif !any x in xs: x > 3:\n    r = \"small\"\nr",
            json!("small"),
        ),
        (
            "xs = [1, 2]\nif none x in xs: x > 3: r = \"small\"\nr",
            "xs = [1, 2]\nif !any x in xs: x > 3: r = \"small\"\nr",
            json!("small"),
        ),
        (
            "xs = [1, 2]\nif none x in xs: x > 3\n    r = \"small\"\nr",
            "xs = [1, 2]\nif !any x in xs: x > 3\n    r = \"small\"\nr",
            json!("small"),
        ),
        (
            "xs = [1, 2]\nif xs.length > 5:\n    r = \"big\"\nelse if none x in xs: x > 3:\n    r = \"small\"\nr",
            "xs = [1, 2]\nif xs.length > 5:\n    r = \"big\"\nelse if !any x in xs: x > 3:\n    r = \"small\"\nr",
            json!("small"),
        ),
        (
            "xs = [1, 2]\nif xs.length > 5:\n    r = \"big\"\nelif none x in xs: x > 3:\n    r = \"small\"\nr",
            "xs = [1, 2]\nif xs.length > 5:\n    r = \"big\"\nelif !any x in xs: x > 3:\n    r = \"small\"\nr",
            json!("small"),
        ),
        (
            "xs = [1, 2]\nif xs.length > 5\n    r = \"big\"\nelse none x in xs: x > 3\n    r = \"small\"\nr",
            "xs = [1, 2]\nif xs.length > 5\n    r = \"big\"\nelse !any x in xs: x > 3\n    r = \"small\"\nr",
            json!("small"),
        ),
        (
            "xs = [1, 2]\nif xs.length > 5:\n    r = \"big\"\nelse none x in xs: x > 3:\n    r = \"small\"\nr",
            "xs = [1, 2]\nif xs.length > 5:\n    r = \"big\"\nelse !any x in xs: x > 3:\n    r = \"small\"\nr",
            json!("small"),
        ),
        (
            "xs = [1, 2]\nif xs.length > 5\n    r = \"big\"\nelif none x in xs: x > 3\n    r = \"small\"\nr",
            "xs = [1, 2]\nif xs.length > 5\n    r = \"big\"\nelif !any x in xs: x > 3\n    r = \"small\"\nr",
            json!("small"),
        ),
        (
            "xs = [1, 2, 3]\nwhile none x in xs: x > 5:\n    xs.push(xs.length + 1)\nxs.length",
            "xs = [1, 2, 3]\nwhile !any x in xs: x > 5:\n    xs.push(xs.length + 1)\nxs.length",
            json!(6),
        ),
        (
            "xs = [1, 2]\nr = suppose xs.push(9): none x in xs: x > 5\n[r, xs.length]",
            "xs = [1, 2]\nr = suppose xs.push(9): !any x in xs: x > 5\n[r, xs.length]",
            json!([false, 2]),
        ),
        (
            "xs = [1, 2]\nr = none x in (none y in xs: y > 5) ? [9] : [1]: x > 5\nr",
            "xs = [1, 2]\nr = !any x in (!any y in xs: y > 5) ? [9] : [1]: x > 5\nr",
            json!(false),
        ),
        (
            "xs = [4, 6]\nr = `${(none x in xs: x > 5)}`\nr",
            "xs = [4, 6]\nr = `${(!any x in xs: x > 5)}`\nr",
            json!("false"),
        ),
        (
            "xs = [1, 2]\nr = f\"{(none x in xs: x > 5)}\"\nr",
            "xs = [1, 2]\nr = f\"{(!any x in xs: x > 5)}\"\nr",
            json!("true"),
        ),
        (
            "xs = [1, 2]\nr = \"v ${(none x in xs: x > 5)}\"\nr",
            "xs = [1, 2]\nr = \"v ${(!any x in xs: x > 5)}\"\nr",
            json!("v true"),
        ),
        (
            "class C\nC(k=1)\n$C.calm = none x in [1, 2]: x > $C.k\nC.map(c -> c.calm)",
            "class C\nC(k=1)\n$C.calm = !any x in [1, 2]: x > $C.k\nC.map(c -> c.calm)",
            json!([false]),
        ),
        (
            "xs = [10, 20, 30, 40]\nys = [1]\nxs[none x in ys: x > 5 : 3]",
            "xs = [10, 20, 30, 40]\nys = [1]\nxs[!any x in ys: x > 5 : 3]",
            json!([20, 30]),
        ),
        (
            "xs = [10, 20, 30, 40]\nys = [1]\nxs[1 : none x in ys: x > 5 ? 3 : 4]",
            "xs = [10, 20, 30, 40]\nys = [1]\nxs[1 : !any x in ys: x > 5 ? 3 : 4]",
            json!([]),
        ),
        (
            "xs = [1]\nr = true ? none x in xs: x > 5 : 0\nr",
            "xs = [1]\nr = true ? !any x in xs: x > 5 : 0\nr",
            json!(true),
        ),
        (
            "xs = [1]\nr = [n for n in [1, 2] if none x in xs: x > n]\nr",
            "xs = [1]\nr = [n for n in [1, 2] if !any x in xs: x > n]\nr",
            json!([1, 2]),
        ),
        (
            "xs = [1, 2]\nr = [none x in xs: x > n for n in [0, 5]]\nr",
            "xs = [1, 2]\nr = [!any x in xs: x > n for n in [0, 5]]\nr",
            json!([false, true]),
        ),
        (
            "xs = [1, 2]\nr = 1 if none x in xs: x > 5 else 2\nr",
            "xs = [1, 2]\nr = 1 if !any x in xs: x > 5 else 2\nr",
            json!(1),
        ),
        (
            "xs = [1, 2]\nf = lambda v: none x in xs: x > v\n[f(0), f(5)]",
            "xs = [1, 2]\nf = lambda v: !any x in xs: x > v\n[f(0), f(5)]",
            json!([false, true]),
        ),
    ] {
        assert_eq!(same_run(written, spelled), Ok(expected), "{written}");
    }
    let item = "class P\np = P()\np.k is [none x in [1]: x == Big]\np.k";
    assert_eq!(
        same_run(item, &item.replace("none x", "!any x")),
        Err("ReferenceError: Big is not defined (line 3, column 1)".to_string())
    );
    for (written, expected) in [
        (
            "class C\nC(k=2)\nr = none x in every C: x.k > 5\nr",
            Ok(json!(true)),
        ),
        (
            "xs = [1, 2]\nr = 0\nif false\n    r = 1\nelse exactly 1 y in [1]: none x in xs: x > 5\n    r = 2\nr",
            Ok(json!(2)),
        ),
    ] {
        assert_eq!(
            same_run(written, &written.replace("none x", "!any x")),
            expected,
            "{written}"
        );
    }
    let misplaced = "class C\nC(k=2)\nif none x in every C: x.k > 1:\n    r = 1\nr";
    let error = "SyntaxError: Use all instead of every inside if (line 3, column 14)";
    assert_eq!(syntax_error(misplaced), error);
    assert_eq!(syntax_error(&misplaced.replace("none x", "!any x")), error);
    let marked = "a = 2\np = {}\np.k is [none x in [@a]: x > 1]\np.k";
    assert_eq!(
        same_run(marked, &marked.replace("none x", "!any x")),
        Ok(json!([false]))
    );
    let target = "a = [1]\np = {}\np.k is [(none x in [@a]: x) = 1]\np.k";
    let error = "SyntaxError: Unexpected character '@' (line 3, column 21)";
    assert_eq!(syntax_error(target), error);
    assert_eq!(syntax_error(&target.replace("none x", "!any x")), error);
}

#[test]
fn every_parse_pass_and_run_reads_none_quantifiers() {
    for (written, spelled) in [
        (
            "n = 1\nok = (n is 1)\nr = none x in [1, 2]: x > n + 5\n[ok, r]",
            "n = 1\nok = (n is 1)\nr = !any x in [1, 2]: x > n + 5\n[ok, r]",
        ),
        (
            "xs = [n for n in [1, 2]]\nr = none x in xs: x > 5\nr",
            "xs = [n for n in [1, 2]]\nr = !any x in xs: x > 5\nr",
        ),
        (
            "o = {q: 1, ys: [1, 2]}\no.p = .q + 1\nr = none y in o.ys: y > o.p\n[o.p, r]",
            "o = {q: 1, ys: [1, 2]}\no.p = .q + 1\nr = !any y in o.ys: y > o.p\n[o.p, r]",
        ),
        (
            "class K:\n    def m(self): return none x in [1, 2]: x > 1\nK().m()",
            "class K:\n    def m(self): return !any x in [1, 2]: x > 1\nK().m()",
        ),
        (
            "ys = [1, 2].filter(> 1)\nr = none y in ys: y > 5\n[ys, r]",
            "ys = [1, 2].filter(> 1)\nr = !any y in ys: y > 5\n[ys, r]",
        ),
        (
            "xs = [1\n2]\nr = none x in xs: x > 5\nr",
            "xs = [1\n2]\nr = !any x in xs: x > 5\nr",
        ),
        (
            "xs = 1..<4\nr = none x in xs: x > 2\nr",
            "xs = 1..<4\nr = !any x in xs: x > 2\nr",
        ),
        (
            "o = {w 3}\nr = none x in [o.w]: x > 2\nr",
            "o = {w 3}\nr = !any x in [o.w]: x > 2\nr",
        ),
        (
            "n = 1\nt = `${n is 1}`\nr = none x in [1]: x > 5\n[t, r]",
            "n = 1\nt = `${n is 1}`\nr = !any x in [1]: x > 5\n[t, r]",
        ),
        (
            "a = 1\nb = a + 1\nr = none s in b |> why |> isolated: s.holds > 5\nr",
            "a = 1\nb = a + 1\nr = !any s in b |> why |> isolated: s.holds > 5\nr",
        ),
        (
            "class P\nP(a=1 b=2)\nr = none p in P: p.b == 3\nr",
            "class P\nP(a=1 b=2)\nr = !any p in P: p.b == 3\nr",
        ),
        (
            "xs = [1, 2]\nc = exactly 1 x in xs: x > 1\nr = none x in xs: x > 5\n[c, r]",
            "xs = [1, 2]\nc = exactly 1 x in xs: x > 1\nr = !any x in xs: x > 5\n[c, r]",
        ),
        (
            "class N\na = N()\nb = N(next=a)\nr = none n in b.next+: n == b\nr",
            "class N\na = N()\nb = N(next=a)\nr = !any n in b.next+: n == b\nr",
        ),
        (
            "grid = [[1, 2], [3, 4]]\nr = none x in [grid[1, 0]]: x > 5\nr",
            "grid = [[1, 2], [3, 4]]\nr = !any x in [grid[1, 0]]: x > 5\nr",
        ),
        (
            "f = ([a, b]) -> a + b\nr = none x in [f([1, 2])]: x > 5\nr",
            "f = ([a, b]) -> a + b\nr = !any x in [f([1, 2])]: x > 5\nr",
        ),
    ] {
        let _: Result<serde_json::Value, String> = same_run(written, spelled);
        assert!(outcome(written).is_ok(), "{written}");
    }
}

#[test]
fn the_accepted_readings_of_the_word_stay() {
    for (source, expected) in [
        ("none = 1\nnone", json!(1)),
        ("def none(a):\n    return a + 1\nnone(2)", json!(3)),
        ("o = {none: 1}\no.none", json!(1)),
        ("x = {}\nx.none = 2\nx.none", json!(2)),
        ("none = [1]\n2 in none", json!(false)),
        ("None", serde_json::Value::Null),
        ("xs = [1, 2]\nr = all x in xs: x > 0\nr", json!(true)),
        ("xs = [1, 2]\nr = any x in xs: x > 1\nr", json!(true)),
        ("r = exactly 1 x in [1, 2]: x > 1\nr", json!(true)),
        (
            "xs = [1]\nr = \"{{none x in xs: x}}\"\nr",
            json!("{{none x in xs: x}}"),
        ),
        ("none = true\nif none: r = 1\nr", json!(1)),
        ("r = every x in [1, 2]: x > 0\nr", json!(true)),
        ("none = [5]\nr = all x in none: x > 1\nr", json!(true)),
        ("none = 2\nr = none in [1, 2]\nr", json!(true)),
        (
            "xs = [1, 2]\nr = \"{{(none x in xs: x)}}\"\nr",
            json!("{{(none x in xs: x)}}"),
        ),
        (
            "none = 0\nxs = [1, 2]\nr = exactly none x in xs: x > 5\nr",
            json!(true),
        ),
        (
            "none = 1\nxs = [1, 2]\nr = exactly -none x in xs: x > 5\nr",
            json!(false),
        ),
        ("xs = [1, 2]\nr = all none in xs: none > 0\nr", json!(true)),
        ("class none\nr = any none in [1]: 1\nr", json!(true)),
        ("def f(none) => none + 1\nf(2)", json!(3)),
        ("none = 1\nr = {none}\nr.none", json!(1)),
        (
            "none = \"n\"\nxs = [4, 6]\nr = `${none x in xs: x > 5}`\nr",
            json!("n"),
        ),
        (
            "class Order\nOrder(late=true)\nnone = Order\nr = none.length\nr",
            json!(1),
        ),
    ] {
        assert_eq!(none_nodes(source), 0, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    for (source, error) in [
        (
            "class C\nC()\nnone c in C\n1",
            "ReferenceError: none is not defined (line 3, column 1)",
        ),
        (
            "xs = [1, 2]\nxs.none(x -> x)",
            "TypeError: xs.none is not a function (line 2, column 1)",
        ),
        (
            "xs = [1, 2, 3]\nr = exactly 1 v in xs if v > 1: v > 2\nr",
            "ReferenceError: exactly is not defined (line 2, column 1)",
        ),
        (
            "xs = [1]\nr = none x: x\nr",
            "ReferenceError: none is not defined (line 2, column 1)",
        ),
        (
            "xs = [1, 2]\nr = none x in xs if x > 1: x\nr",
            "ReferenceError: none is not defined (line 2, column 1)",
        ),
        (
            "xs = [1, 2]\nr = `${none x in xs: x > 5}`\nr",
            "ReferenceError: none is not defined (line 2, column 1)",
        ),
        (
            "class Order\nOrder(late=true)\nr = none Order.late\nr",
            "ReferenceError: none is not defined (line 3, column 1)",
        ),
        (
            "none = 1\nx = 1\nnone x in lambda: x",
            "TypeError: function() is not a collection (line 3, column 6)",
        ),
        (
            "class Foo\nnone = 1\nx = 1\nc = 2\nnone x in all Foo: c",
            "ReferenceError: all is not defined (line 5, column 6)",
        ),
    ] {
        assert_eq!(none_nodes(source), 0, "{source}");
        assert_eq!(failure(source), error, "{source}");
    }
    let juxtaposed = "class Foo\nnone = 1\nx = 1\nc = 2\nnone x in all Foo: c";
    for (run, line) in [
        ("r = exactly 1 y in [1]: y > 0\n", 6),
        ("class N\na = N()\nb = N(next=a)\nr = b.next+\n", 9),
        ("grid = [[1, 2], [3, 4]]\nr = grid[1, 0]\n", 7),
        ("f = ([a, b]) -> a + b\nr = f([1, 2])\n", 7),
    ] {
        let source = format!("{run}{juxtaposed}");
        assert_eq!(none_nodes(&source), 0, "{source}");
        assert_eq!(
            failure(&source),
            format!("ReferenceError: all is not defined (line {line}, column 6)"),
            "{source}"
        );
    }
    for (source, separated) in [
        ("none c in C", "none\nc in C"),
        ("none x in lambda: x", "none\nx in lambda: x"),
        ("none x in all Foo: c", "none\nx in all\nFoo: c"),
        ("r = none x: x", "r = none\nx: x"),
    ] {
        assert_eq!(tree(source), tree(separated), "{source}");
    }
    assert_eq!(expression("none x in xs: x"), name("none"));
    assert_eq!(expression("none"), name("none"));
    assert_eq!(expression("`${none x in xs: x}`"), expression("`${none}`"));
}

#[test]
fn a_program_that_needs_the_final_run_reads_every_line_in_it() {
    let program =
        "class Foo\nFoo()\nc = true\nr = none x in all Foo: c\ns = (none y in [1]: y > 5)\n[r, s]";
    let statements = tree(program);
    assert_eq!(
        statements[3],
        Stmt::Assign {
            target: name("r"),
            value: quantified(
                Quantifier::None,
                "x",
                Expr::ClassRef("Foo".to_string()),
                name("c")
            ),
        }
    );
    assert_eq!(evaluate(program), json!([false, true]));
    for (source, spelled) in [
        (
            "class C\nC()\nnone = 1\nx = 1\nnone c in C\ns = (none y in [1]: y > 5)\ns",
            "class C\nC()\nnone = 1\nx = 1\nnone c in C\ns = (!any y in [1]: y > 5)\ns",
        ),
        (
            "none = 1\nx = 1\nf = none x in lambda: x\ns = (none y in [1]: y > 5)\ns",
            "none = 1\nx = 1\nf = none x in lambda: x\ns = (!any y in [1]: y > 5)\ns",
        ),
        (
            "none = 0\nxs = [1, 2]\nr = exactly none x in xs: x > 5\nq = (none y in xs: y > 9)\n[r, q]",
            "none = 0\nxs = [1, 2]\nr = exactly none x in xs: x > 5\nq = (!any y in xs: y > 9)\n[r, q]",
        ),
        (
            "none = 0\nxs = [1, 2]\nq = (none y in xs: y > 9)\nif false:\n    r = 1\nelse exactly none x in xs: x > 5:\n    r = 2\n[q, r]",
            "none = 0\nxs = [1, 2]\nq = (!any y in xs: y > 9)\nif false:\n    r = 1\nelse exactly none x in xs: x > 5:\n    r = 2\n[q, r]",
        ),
        (
            "none = 0\nxs = [1, 2]\nq = (none y in xs: y > 9)\nif false:\n    r = 1\nelse exactly none x in xs: x > 5\n    r = 2\n[q, r]",
            "none = 0\nxs = [1, 2]\nq = (!any y in xs: y > 9)\nif false:\n    r = 1\nelse exactly none x in xs: x > 5\n    r = 2\n[q, r]",
        ),
        (
            "none = 3\nr = none x in [1, 2]: x > none\n[r, none]",
            "none = 3\nr = !any x in [1, 2]: x > none\n[r, none]",
        ),
        (
            "xs = [1]\nr = \"{{(none x in xs: x)}}\"\nq = (none y in xs: y > 9)\n[r, q]",
            "xs = [1]\nr = \"{{(none x in xs: x)}}\"\nq = (!any y in xs: y > 9)\n[r, q]",
        ),
        (
            "xs = [1]\nr = '{{none x in xs: x}}'\nq = (none y in xs: y > 9)\n[r, q]",
            "xs = [1]\nr = '{{none x in xs: x}}'\nq = (!any y in xs: y > 9)\n[r, q]",
        ),
        (
            "none = \"n\"\nxs = [4, 6]\nr = `${none x in xs: x > 5}`\nq = (none y in xs: y > 9)\n[r, q]",
            "none = \"n\"\nxs = [4, 6]\nr = `${none x in xs: x > 5}`\nq = (!any y in xs: y > 9)\n[r, q]",
        ),
    ] {
        assert_eq!(none_nodes(source), 1, "{source}");
        assert!(!writes_none(spelled), "{spelled}");
        assert_eq!(outcome(source), outcome(spelled), "{source}");
    }
    assert_eq!(
        evaluate("none = 3\nr = none x in [1, 2]: x > none\n[r, none]"),
        json!([true, 3])
    );
    let member = "a = {none: 1}\nxs = [1, 2]\nq = (none y in xs: y > 9)\nr = exactly a.none x in xs: x > 1\n[q, r]";
    assert_eq!(
        same_run(member, &member.replace("(none y", "(!any y")),
        Ok(json!([true, true]))
    );
    let inner = "ys = [1]\nxs = [1, 2]\nr = exactly (none y in ys: y).none x in xs: x\nr";
    assert_eq!(
        syntax_error(inner),
        "SyntaxError: Unexpected keyword 'in' (line 3, column 41)"
    );
    assert_eq!(evaluate(&inner.replace("(none y", "(!any y")), json!(false));
}

#[test]
fn mustache_groups_never_read_none_quantifiers() {
    for (source, expected) in [
        (
            "xs = [1]\nr = \"{{none x in xs: x}}\"\nr",
            json!("{{none x in xs: x}}"),
        ),
        (
            "xs = [1, 2]\nr = \"{{(none x in xs: x)}}\"\nr",
            json!("{{(none x in xs: x)}}"),
        ),
        (
            "xs = [1]\nr = '{{(none x in xs: x > 5)}}'\nr",
            json!("{{(none x in xs: x > 5)}}"),
        ),
        (
            "xs = [1]\nq = (none y in xs: y > 9)\nr = '{{(none x in xs: x > 5)}} and {{xs}}'\n[q, r]",
            json!([true, "{{(none x in xs: x > 5)}} and [1]"]),
        ),
        (
            "xs = [1]\nq = (none y in xs: y > 9)\nr = \"{{`${(none x in xs: x)}`}}\"\n[q, r]",
            json!([true, "{{`false`}}"]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn template_interpolations_keep_their_top_level_reading() {
    assert_eq!(
        failure("xs = [1, 2]\nr = `${none x in xs: x > 5}`\nr"),
        "ReferenceError: none is not defined (line 2, column 1)"
    );
    assert_eq!(
        evaluate("none = \"n\"\nxs = [1, 2]\nr = `${none x in xs: x > 5}`\nr"),
        json!("n")
    );
    assert_eq!(
        evaluate("xs = [4, 6]\nr = `${(none x in xs: x > 5)}`\nr"),
        json!("false")
    );
    assert_eq!(
        failure("xs = [1, 2]\nr = f\"{none x in xs: x > 5}\"\nr"),
        "SyntaxError: Unexpected identifier 'x' in f-string expression (line 2, column 13)"
    );
    assert_eq!(
        evaluate("xs = [1, 2]\nr = f\"{(none x in xs: x > 5)}\"\nr"),
        json!("true")
    );
    assert_eq!(
        evaluate("xs = [1, 2]\nr = \"v ${(none x in xs: x > 5)}\"\nr"),
        json!("v true")
    );
    for (written, expected) in [
        (
            "xs = [1, 2]\nr = `${[none x in xs: x > 1, 0]}`\nr",
            json!("false,0"),
        ),
        (
            "xs = [1, 2]\nr = `${!(none x in xs: x > 1)}`\nr",
            json!("true"),
        ),
        (
            "xs = [1, 2]\nr = `n ${1 + 1} ${f(none x in xs: x > 5)}`\nr",
            json!("n 2 yes"),
        ),
    ] {
        let written = format!("def f(v) => v ? \"yes\" : \"no\"\n{written}");
        let spelled = written
            .replace("(none x", "(!any x")
            .replace("[none x", "[!any x");
        assert_eq!(same_run(&written, &spelled), Ok(expected), "{written}");
    }
}

#[test]
fn the_caller_edge_forms_keep_their_reported_outcomes() {
    for (source, expected) in [
        (
            "xs = [1]\nr = none x in xs:\nr",
            Err("SyntaxError: Unexpected end of line (line 3, column 1)"),
        ),
        (
            "xs = [1]\nr = none x: x\nr",
            Err("ReferenceError: none is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1]\nr = none in xs: 1\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 13)"),
        ),
        (
            "xs = [1]\nr = none x in: x\nr",
            Err("SyntaxError: Unexpected ':' (line 2, column 16)"),
        ),
        (
            "xs = [1]\nr = none x, y in xs: x\nr",
            Err("SyntaxError: Unexpected ',' (line 2, column 13)"),
        ),
        (
            "xs = [1, 2]\nr = none x in xs if x > 1: x\nr",
            Err("ReferenceError: none is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = `${none x in xs: x > 5}`\nr",
            Err("ReferenceError: none is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = none x in xs: x > 1\n(why r)[0].rule",
            Ok(json!("r = (none x in xs:x>1)")),
        ),
        (
            "r = none x in [1]: x > 5\nx",
            Err("ReferenceError: x is not defined (line 2, column 1)"),
        ),
        (
            "r = none o in Ghost: o.late\nr",
            Err("ReferenceError: Ghost is not defined (line 1, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = none x in xs: x > 1 ? \"a\" : \"b\"\nr",
            Ok(json!(false)),
        ),
        (
            "xs = [3]\nr = none 1 in xs: 1\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 15)"),
        ),
        (
            "class Order\nOrder(late=true)\nr = none Order.late\nr",
            Err("ReferenceError: none is not defined (line 3, column 1)"),
        ),
        ("xs = [1, 2]\nnone x in xs: x > 5", Ok(json!(true))),
        (
            "xs = [1, 2]\nr = f\"{none x in xs: x > 5}\"\nr",
            Err(
                "SyntaxError: Unexpected identifier 'x' in f-string expression (line 2, column 13)",
            ),
        ),
    ] {
        let expected = expected.map_err(ToString::to_string);
        assert_eq!(outcome(source), expected, "{source}");
        assert_eq!(outcome(&format!("{source}\n")), expected, "{source}");
    }
}

#[test]
fn the_further_error_wins_and_a_tie_keeps_the_accepted_one() {
    for (source, error) in [
        (
            "ok = none v in xs:",
            "SyntaxError: Unexpected end of input (line 1, column 19)",
        ),
        (
            "ok = none v in xs:\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "y = (none z in [1]: z)\nnone x in all Foo:",
            "SyntaxError: Unexpected end of input (line 2, column 19)",
        ),
        (
            "none x in [1]: x\ny = )",
            "SyntaxError: Unexpected ')' (line 2, column 6)",
        ),
        (
            "none x in [1]",
            "ReferenceError: none is not defined (line 1, column 1)",
        ),
        (
            "r = none x in",
            "SyntaxError: Unexpected end of input (line 1, column 14)",
        ),
        (
            "r = (none x in [1]: x",
            "SyntaxError: Expected ')' but found end of input (line 1, column 22)",
        ),
    ] {
        assert_eq!(failure(source), error, "{source}");
    }
}

#[test]
fn malformed_none_quantifiers_report_where_the_parser_stops() {
    for (source, error) in [
        (
            "r = none x in [1]: )",
            "SyntaxError: Unexpected ')' (line 1, column 21)",
        ),
        (
            "y = [none x in [1]: ]",
            "SyntaxError: Unexpected ']' (line 1, column 22)",
        ),
        (
            "f = x -> x\nf(none x in [1]:)",
            "SyntaxError: Unexpected ')' (line 2, column 18)",
        ),
        (
            "none x in [1]: x: 2",
            "SyntaxError: Unexpected ':' (line 1, column 19)",
        ),
        (
            "r = none x in [1]:\n    x > 0",
            "SyntaxError: Unexpected end of line (line 2, column 5)",
        ),
        (
            "if none x in [1]:\n    r = 1",
            "SyntaxError: Unexpected end of line (line 2, column 5)",
        ),
        (
            "r = all t in [1]: none x in [t]:",
            "SyntaxError: Unexpected end of input (line 1, column 33)",
        ),
        (
            "ok = none v in xs:",
            "SyntaxError: Unexpected end of input (line 1, column 19)",
        ),
        (
            "r = (none x in [1]: x",
            "SyntaxError: Expected ')' but found end of input (line 1, column 22)",
        ),
    ] {
        let spelled = source
            .replace("none x", "!any x")
            .replace("none v", "!any v");
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
        assert_eq!(syntax_error(&spelled), error, "{spelled}");
    }
    assert_eq!(
        failure("xs = [1]\n(none x in xs: x) = 3"),
        "SyntaxError: Cannot assign to (none x in xs:x) (line 2, column 1)"
    );
    let counted_header = "none = 0\nxs = [1, 2]\nq = (none y in xs: y > 9)\nif false:\n    r = 1\nelse exactly none x in xs: x > 5: r = 2\n    s = 3\n[q, r]";
    let error = "SyntaxError: Expected ':' but found identifier 'exactly' (line 6, column 6)";
    assert_eq!(syntax_error(counted_header), error);
    assert_eq!(
        syntax_error(&counted_header.replace("q = (none y", "q = (!any y")),
        error
    );
    for (source, error) in [
        (
            "r = 0\nif false:\n    r = 1\nelse none x: r = 2\n    s = 3\nr",
            "SyntaxError: Expected ':' but found identifier 'none' (line 4, column 6)",
        ),
        (
            "r = 0\nq = (none y in [1]: y > 9)\nif false:\n    r = 1\nelse none x: r = 2\n    s = 3\nr",
            "SyntaxError: Expected ':' but found identifier 'none' (line 5, column 6)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
    let fitting = format!("xs = [1]\nok = {}true\nok", "none v in xs: ".repeat(40));
    assert_eq!(evaluate(&fitting), json!(true));
    let nested = format!("ok = {}true", "none v in xs: ".repeat(200));
    assert_eq!(
        syntax_error(&nested),
        "SyntaxError: Unexpected keyword 'in' (line 1, column 870)"
    );
    let quantified = format!("ok = {}true", "any v in xs: ".repeat(200));
    assert_eq!(
        syntax_error(&quantified),
        "SyntaxError: Expressions are nested too deeply (line 1, column 808)"
    );
}

#[test]
fn deep_nesting_stays_fast_and_bounded() {
    let nest = |depth: usize, inner: &str, tail: &str| {
        let mut source = inner.to_string();
        for _ in 0..depth {
            source = format!("none x in ({source}) ? [1] : [2]{tail}");
        }
        format!("r = {source}\nr")
    };
    let started = Instant::now();
    for depth in [8, 16, 24, 32] {
        let _: String = failure(&nest(depth, "1 +", ""));
        let _: Result<serde_json::Value, String> = outcome(&nest(depth, "true", ": x > 5"));
    }
    assert_eq!(evaluate(&nest(8, "true", ": x > 5")), json!(true));
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-none-quantifiers-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_read_none_quantifiers() {
    let file = SourceFile::new("file");
    for (program, spelled, expected) in [
        (
            "xs = [1, 2]\nok = none x in xs: x > 1\nxs = [1]\nok",
            "xs = [1, 2]\nok = !any x in xs: x > 1\nxs = [1]\nok",
            "true\n",
        ),
        (
            "class Order\na = Order(late=false)\nquiet = none o in Order: o.late\nOrder(late=true)\nquiet",
            "class Order\na = Order(late=false)\nquiet = !any o in Order: o.late\nOrder(late=true)\nquiet",
            "false\n",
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
    let program = "xs = [1, 2]\nok = none x in xs: x > 1\nxs = [1]\nok";
    let spelled = "xs = [1, 2]\nok = !any x in xs: x > 1\nxs = [1]\nok";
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
    let failed = file.run("ok = none v in [1]:\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "SyntaxError: Unexpected end of line (line 2, column 1)\n"
    );
    let session = "xs = [1, 2, 3]\nok = none x in xs: x > 5\nok\nxs.push(9)\nok\nif none x in xs: x > 10\n    state = \"calm\"\n\nstate\nif false\n    state = \"never\"\nelse none x in xs: x > 20\n    state = \"quiet\"\n\nstate\nif exactly 1 y in [1]: none x in xs: x > 30\n    state = \"counted\"\n\nstate\nnone x in xs: )\nok\n.exit\n";
    let accepted_session = "xs = [1, 2, 3]\nok = !any x in xs: x > 5\nok\nxs.push(9)\nok\nif !any x in xs: x > 10\n    state = \"calm\"\n\nstate\nif false\n    state = \"never\"\nelse !any x in xs: x > 20\n    state = \"quiet\"\n\nstate\nif exactly 1 y in [1]: !any x in xs: x > 30\n    state = \"counted\"\n\nstate\n!any x in xs: )\nok\n.exit\n";
    let counting = "none = 0\nxs = [1, 2]\nif exactly none x in xs: x > 5\n    r = 1\n\nr\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[1.0,2.0,3.0]\ntrue\ntrue\n4.0\nfalse\n\"calm\"\n\"calm\"\n\"quiet\"\n\"quiet\"\n\"counted\"\n\"counted\"\nfalse\n"
            } else {
                "1,2,3\ntrue\ntrue\n4\nfalse\ncalm\ncalm\nquiet\nquiet\ncounted\ncounted\nfalse\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Unexpected ')' (line 1, column 15)\n",
                "{options:?}"
            );
            let counted = repl(&counting.replace('\n', newline), options);
            assert!(counted.stderr.is_empty(), "{options:?} {counted:?}");
            let counted = String::from_utf8(counted.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "0.0\n[1.0,2.0]\n1.0\n1.0\n"
            } else {
                "0\n1,2\n1\n1\n"
            };
            assert!(counted.ends_with(expected), "{options:?} {counted}");
        }
    }
}

#[test]
fn header_scans_keep_a_count_that_ends_with_none_after_a_member_named_in() {
    let setup = "a = {}\na.in = {}\na.in.none = 0\nxs = [1, 2]\nq = (none y in xs: y > 9)\n";
    let suite = format!(
        "{setup}if false:\n    r = 1\nelse exactly a.in.none x in xs: x > 5: r = 2\n    s = 3\n[q, r]"
    );
    let error = "SyntaxError: Expected ':' but found identifier 'exactly' (line 8, column 6)";
    assert_eq!(syntax_error(&suite), error);
    assert_eq!(syntax_error(&suite.replace("none y", "!any y")), error);
    let session = "a = {}\na.in = {}\na.in.none = 0\nxs = [1, 2]\nr = 0\nif exactly a.in.none x in xs: x > 0\n    r = 1\n\nr\ns = 0\nif exactly a.in.none x in xs: none y in xs: y > x\n    s = 2\n\ns\n.exit\n";
    let accepted_session = session.replace("none y", "!any y");
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "{}\n{}\n0.0\n[1.0,2.0]\n0.0\nnull\n0.0\n0.0\nnull\n0.0\n"
            } else {
                "{}\n{}\n0\n1,2\n0\nnull\n0\n0\nnull\n0\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.189.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-189-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(writes_none(&record.code), "{}", record.id);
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
    let program = parse_program("r = none x in [1]: x").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: expression("(none x in [1]: x)"),
        }]
    );
    assert_eq!(
        expression("(none x in [1, 2]: x) && true"),
        Expr::Logical {
            operator: LogicalOp::And,
            left: Box::new(quantified(
                Quantifier::None,
                "x",
                Expr::List(vec![number(1.0), number(2.0)]),
                name("x")
            )),
            right: Box::new(Expr::Bool(true)),
        }
    );
    assert_eq!(
        expression("(none x in xs: x && true)"),
        quantified(Quantifier::None, "x", name("xs"), expression("x && true"))
    );
    assert_eq!(
        expression("[none x in xs: x, any y in ys: y]"),
        Expr::List(vec![
            quantified(Quantifier::None, "x", name("xs"), name("x")),
            quantified(Quantifier::Any, "y", name("ys"), name("y")),
        ])
    );
}

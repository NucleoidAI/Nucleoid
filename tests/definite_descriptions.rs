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
    "Nucleoid picks the one list item that meets a condition and counts equal items apart",
    "Nucleoid reads a function parameter in place in a definite description",
    "Nucleoid applies definite descriptions in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str =
    "Nucleoid refers to the one instance that meets a condition with a definite description";
const README_TITLE: &str = "Definite descriptions keep the scanned product live";
const EXAMPLES_TITLE: &str = "Definite descriptions find the one guest of every room";

struct Counterpart {
    title: &'static str,
    line: &'static str,
    spelling: &'static str,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        line: "word = the w in words: w.startsWith(letter)",
        spelling: "word = words.filter(w -> w.startsWith(letter)).reduce(&& null)",
        before: 70,
        after: 62,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        line: "def holder(badge) => the e in Employee: e.badge == badge",
        spelling: "q = {}\ndef holder(badge):\n    q.badge = badge\n    return Employee.filter(e -> e.badge == q.badge).reduce(&& null)",
        before: 108,
        after: 83,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        line: "$Team.lead = the w in Worker: w.team == $Team && w.lead",
        spelling: "$Team.lead = Worker.filter(w -> w.team == $Team && w.lead).reduce(&& null)",
        before: 147,
        after: 139,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        line: "owner = the a in Account: a.number == 7",
        spelling: "owner = Account.filter(a -> a.number == 7).reduce(&& null)",
        before: 73,
        after: 65,
    },
    Counterpart {
        title: README_TITLE,
        line: "item = the p in Product: p.code == scan",
        spelling: "item = Product.filter(p -> p.code == scan).reduce(&& null)",
        before: 61,
        after: 53,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        line: "solo = Room.map(r -> the g in Guest: g.room == r)",
        spelling: "$Room.guests = Guest.filter(g -> g.room == $Room)\nsolo = Room.map(r -> r.guests.reduce(x -> null))",
        before: 107,
        after: 90,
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

fn opens_description(window: &[Spanned]) -> bool {
    matches!(
        window,
        [word, binder, keyword, ..]
            if word.token == Token::Identifier("the".to_string())
                && matches!(binder.token, Token::Identifier(_))
                && keyword.token == Token::Keyword(Keyword::In)
    )
}

fn description_prefixes(source: &str) -> usize {
    let tokens = spanned(source);
    let mut found = 0;
    for (index, token) in tokens.iter().enumerate() {
        if opens_description(&tokens[index..]) {
            found += 1;
        }
        if let Token::Template(raw) = &token.token {
            for interpolation in interpolations(raw) {
                found += description_prefixes(interpolation);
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

fn description_nodes(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("Quantified { quantifier: The,")
        .count()
}

fn writes_description(source: &str) -> bool {
    description_nodes(source) > 0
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
            title: "definite description".to_string(),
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

fn described(source: &str, expected: &serde_json::Value) {
    assert!(writes_description(source), "{source}");
    assert_eq!(evaluate(source), *expected, "{source}");
}

fn same_failure(written: &str, spelled: &str) -> String {
    assert!(writes_description(written), "{written}");
    assert!(!writes_description(spelled), "{spelled}");
    let error = failure(written);
    assert_eq!(error, failure(spelled), "{written}");
    error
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
fn only_the_new_cases_write_definite_descriptions_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_description(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        assert_eq!(description_nodes(&case.source), 1, "{}", case.title);
        assert_eq!(description_prefixes(&case.source), 1, "{}", case.title);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        returns += usize::from(case.expected.is_some());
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
    assert_eq!(returns, 5);
    assert_eq!(cases, 1647);
}

#[test]
fn every_new_case_runs_as_its_accepted_counterpart() {
    let documents = documents();
    let mut before = 0;
    let mut after = 0;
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
            counterpart.line
        );
        let spelled = case.source.replace(counterpart.line, counterpart.spelling);
        assert!(!writes_description(&spelled), "{}", counterpart.title);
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
        assert!(
            counterpart.after < counterpart.before,
            "{}",
            counterpart.title
        );
        before += counterpart.before;
        after += counterpart.after;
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
    assert_eq!((before, after), (566, 492));
}

#[test]
fn the_new_cases_stand_after_nuc_197_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid applies repeat in a class level rule and rolls back a count too large to hold",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid tiles a grid across and down with repeat",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Repeat keeps a training plan live across its weeks",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Repeat keeps the turn order of every round live",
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
            positions.windows(2).all(|pair| pair[1] == pair[0] + 1),
            "{}",
            own[0]
        );
        assert_eq!(position(previous) + 1, positions[0], "{}", own[0]);
        assert_eq!(
            positions[positions.len() - 1] + 1,
            position(following),
            "{}",
            own[0]
        );
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Definite descriptions\n\n```\n")
        .expect("the language reference documents definite descriptions");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("null"));
    for line in [
        "[NUC 198](nuc-0198.md)",
        "the name in collection: condition     the one member that meets the condition, else null (NUC 198)",
        "[definite descriptions](../nucleoid.spec.md#definite-descriptions)",
        "| A `the` definite description over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let none = reference.find("\n### None quantifiers\n").unwrap();
    let described = reference.find("\n### Definite descriptions\n").unwrap();
    let hypotheticals = reference.find("\n### Hypotheticals\n").unwrap();
    assert!(none < described && described < hypotheticals);
    let summary = reference
        .find("\nthe name in collection: condition ")
        .unwrap();
    let negated = reference
        .find("\nnone name in collection: condition ")
        .unwrap();
    let grouped = reference
        .find("\n(all name in collection: condition) ")
        .unwrap();
    assert!(negated < summary && summary < grouped);
    assert!(include_str!("../FEATURES.md").contains("[NUC 198](docs/nuc-0198.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 198](nuc-0198.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let none = specification.find("\n## None quantifiers\n").unwrap();
    let paths = specification
        .find("\n## Transitive property paths\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Definite descriptions\n")
        .expect("the specification states definite descriptions");
    assert!(none < before.len() && before.len() < paths);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/definite_descriptions.rs`"));
    assert!(contract.contains("[NUC 198](docs/nuc-0198.md)"));
    assert!(!contract.contains("```"));
}

#[test]
fn a_description_builds_one_quantified_node_that_renders_grouped() {
    let expected = quantified(
        Quantifier::The,
        "v",
        name("xs"),
        binary(BinaryOp::Greater, name("v"), number(0.0)),
    );
    assert_eq!(expression("(the v in xs: v > 0)"), expected);
    assert_eq!(expression("(the v in xs:v>0)"), expected);
    assert_eq!(expected.to_string(), "(the v in xs:v>0)");
    assert_eq!(Quantifier::The.as_str(), "the");
    for (source, canonical) in [
        ("r = the v in xs: v > 0", "r=(the v in xs:v>0)"),
        (
            "r = the o in Order: o.late && o.paid",
            "r=(the o in Order:o.late&&o.paid)",
        ),
        (
            "r = the t in Team: the w in Worker: w.team == t",
            "r=(the t in Team:(the w in Worker:w.team==t))",
        ),
        (
            "r = all t in Team: (the w in Worker: w.team == t) != null",
            "r=(all t in Team:(the w in Worker:w.team==t)!=null)",
        ),
        (
            "r = the s in why c |> stated: s.holds < 0",
            "r=(the s in c|>why|>stated:s.holds<0)",
        ),
        ("r = (the v in xs: v > 0) ?? 0", "r=((the v in xs:v>0)??0)"),
        (
            "r = (the c in C: c.id == 7).name",
            "r=(the c in C:c.id==7).name",
        ),
        ("r = !(the v in xs: v)", "r=!(the v in xs:v)"),
    ] {
        let statements = tree(source);
        assert_eq!(generate_all(&statements), canonical, "{source}");
        assert_eq!(tree(canonical), statements, "{source}");
    }
    for window in ["the x in xs", "the the in xs", "the Order in xs"] {
        let tokens = spanned(window);
        assert_eq!(
            Quantifier::starting(&tokens[0].token, &tokens[1].token, &tokens[2].token),
            None,
            "{window}"
        );
        assert!(Counting::starting(&tokens).is_none(), "{window}");
    }
}

#[test]
fn a_description_is_the_one_member_that_meets_its_condition() {
    for (source, expected) in [
        ("xs = [1, 5, 2]\nthe v in xs: v > 4", json!(5)),
        ("xs = [1, 5, 2]\nthe v in xs: v > 9", json!(null)),
        ("xs = [1, 5, 2]\nthe v in xs: v > 1", json!(null)),
        ("the x in []: x", json!(null)),
        ("the x in [0, \"\", null, false]: x", json!(null)),
        ("the x in [0, \"a\"]: x", json!("a")),
        ("the v in [1, 1]: v == 1", json!(null)),
        ("the x in [[1], [2, 3]]: x.length > 1", json!([2, 3])),
        (
            "xs = [[1], [2, 3], [4]]\nr = the v in xs: v.push(9) > 2\n[r, xs]",
            json!([[2, 3], [[1], [2, 3], [4]]]),
        ),
        (
            "class C\nC(k=1)\nb = C(k=2)\n(the c in C: c.k > 1) == b",
            json!(true),
        ),
        ("class C\nthe c in C: c.k", json!(null)),
        (
            "class C\nC(k=1)\ncs = C\n(the c in cs: c.k == 1).k",
            json!(1),
        ),
        (
            "a = 1\nb = a + 2\n(the s in why b: s.node == \"a\").holds",
            json!(1),
        ),
        (
            "a = 1\nb = a + 2\n(the s in b |> why |> stated: s.holds > 0).node",
            json!("a"),
        ),
        ("xs = [1, 2]\nthe x in xs: x > 1 ? \"a\" : \"\"", json!(2)),
        (
            "x = 9\nxs = [1, 2]\nr = the x in xs: x > 1\n[r, x]",
            json!([2, 9]),
        ),
        ("xs = [5, 1]\n(the v in xs: v > 4) ?? 0", json!(5)),
        ("xs = [1]\n(the v in xs: v > 4) ?? 0", json!(0)),
        ("xs = [1]\nr = (the v in xs: v > 4) ?? 0\nr", json!(0)),
        ("xs = [1]\nr = the v in xs: v > 4\nr == null", json!(true)),
        (
            "xs = [[1], [2, 3]]\nr = the v in xs: v.length == 1\nxs.push([4])\nr",
            json!(null),
        ),
        (
            "xs = [[1]]\nr = the v in xs: v.length == 1\ns = xs[0]\nxs[0].push(2)\n[r, s, xs]",
            json!([[1], [1], [[1]]]),
        ),
        (
            "r = the x in [1, 2, \"a\"]: x < 3 || x.foo()\nr",
            json!(null),
        ),
    ] {
        described(source, &expected);
    }
    let log = "log = []\ndef note(x):\n    log.push(x)\n    return x > 1\n";
    for (collection, expected) in [
        ("[1, 2, 3]", json!([null, [1, 2, 3]])),
        ("[0, 1, 2]", json!([2, [0, 1, 2]])),
        ("[2, 3, 0]", json!([null, [2, 3]])),
    ] {
        described(
            &format!("{log}r = the x in {collection}: note(x)\n[r, log]"),
            &expected,
        );
    }
    for (written, any) in [
        (
            "xs = null\nr = the x in xs: x\nr",
            "xs = null\nr = any x in xs: x\nr",
        ),
        (
            "r = the x in undefined: x\nr",
            "r = any x in undefined: x\nr",
        ),
        (
            "o = {}\nr = the x in o.missing: x\nr",
            "o = {}\nr = any x in o.missing: x\nr",
        ),
        (
            "xs = [{a: null}, {a: 1}]\nr = the v in xs: v.a\nr",
            "xs = [{a: null}, {a: 1}]\nr = any v in xs: v.a\nr",
        ),
    ] {
        described(written, &json!(null));
        assert_eq!(outcome(any), Ok(json!(null)), "{any}");
    }
    for (written, any) in [
        ("r = the x in 5: x", "r = any x in 5: x"),
        ("r = the x in \"ab\": x", "r = any x in \"ab\": x"),
        (
            "o = {a: 1}\nr = the x in o: x",
            "o = {a: 1}\nr = any x in o: x",
        ),
        ("r = the o in Ghost: o.late", "r = any o in Ghost: o.late"),
        (
            "r = the x in [1, \"a\"]: x.foo()",
            "r = any x in [1, \"a\"]: x.foo()",
        ),
        ("r = the x in [1]: missing", "r = any x in [1]: missing"),
        ("r = the x in [1]: x > 5\nx", "r = any x in [1]: x > 5\nx"),
    ] {
        let _: String = same_failure(written, any);
    }
    assert_eq!(
        failure("r = the x in 5: x"),
        "TypeError: 5 is not a collection (line 1, column 1)"
    );
    assert_eq!(
        failure("r = the x in \"ab\": x"),
        "TypeError: \"ab\" is not a collection (line 1, column 1)"
    );
    assert_eq!(
        failure("r = the o in Ghost: o.late"),
        "ReferenceError: Ghost is not defined (line 1, column 1)"
    );
    assert_eq!(
        failure("r = the x in [1, \"a\"]: x == 1 || x.foo()\nr"),
        "TypeError: a.foo is not a function (line 1, column 1)"
    );
    assert_eq!(
        evaluate("r = any x in [1, \"a\"]: x == 1 || x.foo()\nr"),
        json!(true)
    );
}

#[test]
fn a_description_reads_depends_on_and_visits_members_until_a_second_match() {
    let mut runtime = Runtime::new();
    let _: serde_json::Value = checked(
        &mut runtime,
        "class Order\na = Order(late=false)\nb = Order(late=true)\nc = Order(late=false)\nxs = [1, 5, 2]\nlate = the o in Order: o.late\nbig = the x in xs: x > 4",
    );
    let late = NodeKey::variable("late");
    let big = NodeKey::variable("big");
    for (step, expected, visited) in [
        ("[late == b, big]", json!([true, 5]), 3),
        ("b.late = false\n[late, big]", json!([null, 5]), 3),
        ("c.late = true\n[late == c, big]", json!([true, 5]), 3),
        ("xs = [1, 2]\n[late == c, big]", json!([true, null]), 3),
        (
            "d = Order(late=false)\n[late == c, big]",
            json!([true, null]),
            4,
        ),
        ("a.late = true\n[late, big]", json!([null, null]), 3),
        ("d.late = true\n[late, big]", json!([null, null]), 3),
        ("a.late = false\n[late, big]", json!([null, null]), 4),
        ("c.late = false\n[late == d, big]", json!([true, null]), 4),
    ] {
        assert_eq!(outcome_in(&mut runtime, step), Ok(expected), "{step}");
        let dependencies = dependency_set(&runtime, &late);
        assert_eq!(dependencies.len(), visited + 1, "{step}: {dependencies:?}");
        assert_eq!(dependency_set(&runtime, &big), ["xs"], "{step}");
    }
    let note = "log = []\ndef note(x):\n    log.push(x)\n    return x\n";
    for (limit, expected) in [
        (3, json!([null, [1, 2, 3, 4, 5]])),
        (7, json!([null, [1, 2, 3, 4, 5, 6, 7, 8, 9]])),
        (8, json!([9, [1, 2, 3, 4, 5, 6, 7, 8, 9]])),
        (9, json!([null, [1, 2, 3, 4, 5, 6, 7, 8, 9]])),
    ] {
        described(
            &format!(
                "{note}xs = [1, 2, 3, 4, 5, 6, 7, 8, 9]\nr = the x in xs: note(x) > {limit}\n[r, log]"
            ),
            &expected,
        );
    }
    let instances = format!("{note}class Seat\nSeat(n=1)\nSeat(n=2)\nSeat(n=3)\n");
    described(
        &format!("{instances}r = the s in Seat: note(s.n) > 1\n[r, log]"),
        &json!([null, [1, 2, 3]]),
    );
    described(
        &format!("{instances}r = the s in Seat: note(s.n) > 2\n[r.n, log]"),
        &json!([3, [1, 2, 3]]),
    );
    for (limit, expected) in [(3, 7), (5, 9), (7, 11), (9, 11)] {
        let program = |word: &str| {
            format!("xs = [1, 2, 3, 4, 5, 6, 7, 8, 9]\nr = {word} x in xs: x > {limit}")
        };
        assert_eq!(steps(&program("the")), expected, "{limit}");
        assert_eq!(steps(&program("exactly 1")), 11, "{limit}");
    }
    let population = |word: &str| {
        format!("class Seat\nSeat(n=1)\nSeat(n=2)\nSeat(n=3)\nr = {word} s in Seat: s.n > 0")
    };
    assert_eq!(steps(&population("the")), steps(&population("any")) + 1);
}

#[test]
fn conditions_read_binders_parameters_this_and_class_level_instances() {
    for (source, expected) in [
        (
            "A = [[1], [2, 0]]\nthe a in A: the b in a: b > 1",
            json!([2, 0]),
        ),
        (
            "xs = [1, 2]\nys = [2, 3]\nall x in xs: (the y in ys: y == x + 1) != null",
            json!(true),
        ),
        (
            "xs = [1, 2]\nys = [2, 3]\nany x in xs: the y in ys: y == x * 3",
            json!(true),
        ),
        (
            "xs = [1, 2]\nthe x in xs: exactly 1 y in xs: y > x",
            json!(1),
        ),
        (
            "xs = [1, 2]\nexactly 1 x in xs: the y in xs: y > x",
            json!(true),
        ),
        ("xs = [1, 2]\nthe x in xs: none y in xs: y > x", json!(2)),
        (
            "xs = [1, 2]\nnone x in xs: the y in xs: y > x + 5",
            json!(true),
        ),
        (
            "def big(xs, cap) => the x in xs: x > cap\n[big([1, 5], 2), big([3, 4], 2), big([1], 2)]",
            json!([5, null, null]),
        ),
        (
            "class Box(limit):\n    this.limit = limit\n    def pick(xs) => the x in xs: x > this.limit\nb = Box(3)\n[b.pick([1, 5]), b.pick([5, 9])]",
            json!([5, null]),
        ),
        (
            "groups = [[1, 2], [5]]\ngroups.map(g -> the v in g: v > g.length)",
            json!([null, 5]),
        ),
        (
            "def over(xs):\n    cap = 2\n    return the x in xs: x > cap\nover([1, 3])",
            json!(3),
        ),
        (
            "class Shape\na = Shape(shown=true, size=2)\nb = Shape(shown=false, size=9)\n$Shape.bigger = the other in Shape: other.shown && other.size > $Shape.size\nc = Shape(shown=true, size=5)\n[a.bigger == c, b.bigger, c.bigger]",
            json!([true, null, null]),
        ),
        ("x = 7\nr = the x in [1, 2]: x > 1\n[r, x]", json!([2, 7])),
        (
            "xs = [1, 2, 3]\nys = [2]\nr = the x in xs: x in ys\nr",
            json!(2),
        ),
        (
            "xs = [1, 2, 3]\nys = [2]\nr = the x in xs: x not in ys\nr",
            json!(null),
        ),
    ] {
        described(source, &expected);
    }
    assert_eq!(
        failure("r = the x in [1]: x\nx"),
        "ReferenceError: x is not defined (line 2, column 1)"
    );
    assert_eq!(
        same_failure(
            "xs = [1]\nf = v -> v > x\nr = the x in xs: f(x)\nr",
            "xs = [1]\nf = v -> v > x\nr = any x in xs: f(x)\nr"
        ),
        "ReferenceError: x is not defined (line 3, column 1)"
    );
}

#[test]
fn class_level_rules_bind_the_binder_and_check_everything_else() {
    for (rule, expected) in [
        (
            "$C.p = the x in C: x.k == missing",
            Err("ReferenceError: missing is not defined"),
        ),
        (
            "$C.p = the x in missing: x",
            Err("ReferenceError: missing is not defined"),
        ),
        ("$C.p = the x in C: x.p", Ok(serde_json::Value::Null)),
    ] {
        for population in ["", "C(k=1)\n"] {
            let written = format!("class C\n{population}{rule}");
            let any = written.replace("the x", "any x");
            assert!(writes_description(&written), "{written}");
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
    for (program, expected) in [
        (
            "class Shape\na = Shape(shown=true, size=2)\nb = Shape(shown=true, size=5)\nif the other in Shape: other.shown && other.size > $Shape.size:\n    $Shape.next = true\nc = Shape(shown=false, size=9)\n[a.next, b.next, c.next]",
            json!([true, null, null]),
        ),
        (
            "class Shape\nif the other in Shape: other.shown && other.size > $Shape.size:\n    $Shape.next = true\nc = Shape(shown=false, size=9)\nd = Shape(shown=true, size=12)\n[c.next, d.next]",
            json!([true, null]),
        ),
        (
            "class S\na = S(size=2)\nb = S()\nif the o in S: o.size > $S.size:\n    $S.top = true\n[a.top, b.top]",
            json!([null, null]),
        ),
        (
            "class S\na = S(size=2)\n$S.top = the o in S: o.size > $S.size\nt = a.top\nb = S(size=5)\n[t == b, a.top == b, b.top]",
            json!([true, true, null]),
        ),
    ] {
        described(program, &expected);
    }
}

#[test]
fn definite_descriptions_stay_live_and_roll_back_failed_updates() {
    let initial = r#"
def check(value):
    if value < 0:
        throw "NEGATIVE"
    return value > 5
xs = [1]
big = the x in xs: check(x)
class Item(qty):
    this.qty = qty
item = Item(2)
large = the i in Item: check(i.qty)
assert(big, null)
assert(large, null)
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
    let error = actual.run("broken = the x in missing: x").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    checked(
        &mut actual,
        "mid = Item(9)\nassert(large == mid, true)\nmid.qty = 4\nassert(large, null)\nxs.push(7)\nassert(big, 7)",
    );
    for (source, expected) in [
        (
            "class Seat\na = Seat(taken=false)\nfree = the s in Seat: !s.taken\ntry: a.taken = true; assert: free, null; throw 1 catch: assert: error, 1\n[free == a, a.taken]",
            json!([true, false]),
        ),
        (
            "class Part\nPart(bad=false)\nbad = the q in Part: q.bad\nlater = suppose: Part(bad=true); bad != null\n[later, bad, Part.length]",
            json!([true, null, 1]),
        ),
        (
            "xs = [1, 2]\nr = suppose: xs.push(9); the x in xs: x > 5\n[r, the x in xs: x > 5]",
            json!([9, null]),
        ),
        (
            "limit = 5\nxs = [1, 6]\nr = the x in xs: x > limit.value\nlimit = 0\nkept = r\nlimit = 9\n[kept, r]",
            json!([6, 6]),
        ),
        (
            "xs = [1, 6]\ncap = 5\nr = the x in xs.value: x > cap\nxs.push(9)\nkept = r.value\ncap = 7\n[kept, r]",
            json!([6, 9]),
        ),
    ] {
        let mut runtime = Runtime::new();
        assert!(writes_description(source), "{source}");
        assert_eq!(checked(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn definite_descriptions_over_selections_are_reasoning_observers() {
    let mut runtime = Runtime::new();
    let _: Result<serde_json::Value, String> = outcome_in(
        &mut runtime,
        "a = 1\nb = a + 2\nc = b * 2\nstep = the s in why c: s.holds == 3\nplain = the v in [a, b]: v > 2",
    );
    for (probe, expected) in [
        ("(affects a).map(s => s.node)", json!(["b", "plain", "c"])),
        ("(why step).length", json!(0)),
        ("(why plain).map(s => s.node)", json!(["plain", "a", "b"])),
        ("(why plain)[0].rule", json!("plain = (the v in [a,b]:v>2)")),
        ("(model |> stated).map(s => s.node)", json!(["a"])),
        ("[step.node, plain]", json!(["b", 3])),
        ("d = -5\nb = a + d\n[step, plain]", json!([null, null])),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
    let mut runtime = Runtime::new();
    let _: Result<serde_json::Value, String> = outcome_in(
        &mut runtime,
        "class Check\nc1 = Check()\nc1.failed = false\nc2 = Check()\nc2.failed = true\nfound = the c in Check: c.failed",
    );
    for (probe, expected) in [
        (
            "(why found)[0].rule",
            json!("found = (the c in Check:c.failed)"),
        ),
        (
            "(why found).map(s => s.node)",
            json!(["found", "$Check", "c1.failed", "c2.failed"]),
        ),
        ("(affects c1.failed).map(s => s.node)", json!(["found"])),
        ("found == c2", json!(true)),
        ("c1.failed = true\nfound", json!(null)),
        ("c2.failed = false\nfound == c1", json!(true)),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
}

#[test]
fn definite_descriptions_stand_wherever_quantifiers_stand() {
    for (source, expected) in [
        ("xs = [1, 5]\nr = the x in xs: x > 4\nr", json!(5)),
        ("xs = [1, 5]\nr = true && the x in xs: x > 4\nr", json!(5)),
        ("xs = [1, 5]\nr = false || the x in xs: x > 4\nr", json!(5)),
        ("xs = [1, 5]\nr = !the x in xs: x > 4\nr", json!(false)),
        ("xs = [1, 5]\nr = not the x in xs: x > 9\nr", json!(true)),
        ("xs = [1, 5]\n[the x in xs: x > 4, 3]", json!([5, 3])),
        (
            "xs = [1, 5]\no = {a: the x in xs: x > 4, b: 1}\n[o.a, o.b]",
            json!([5, 1]),
        ),
        (
            "xs = [1, 5]\no = {a: the x in xs: x > 4\nb: 1}\n[o.a, o.b]",
            json!([5, 1]),
        ),
        (
            "xs = [1, 5]\nf = v -> v * 2\nf(the x in xs: x > 4)",
            json!(10),
        ),
        (
            "xs = [1, 5]\nm = [10, 20, 30, 40, 50, 60]\nm[the x in xs: x > 4]",
            json!(60),
        ),
        (
            "xs = [1, 5]\nr = (the x in xs: x > 4) ? \"one\" : \"other\"\nr",
            json!("one"),
        ),
        ("xs = [1, 5]\nassert: the x in xs: x > 4, 5\n1", json!(1)),
        (
            "def f(xs):\n    return the x in xs: x > 1\n[f([1, 2]), f([2, 3])]",
            json!([2, null]),
        ),
        (
            "f = (xs) => the x in xs: x > 1\n[f([1, 2]), f([2, 3])]",
            json!([2, null]),
        ),
        (
            "f = lambda xs: the x in xs: x > 1\n[f([1, 2]), f([2, 3])]",
            json!([2, null]),
        ),
        (
            "f = function(xs) { return the x in xs: x > 1 }\n[f([1, 2]), f([2, 3])]",
            json!([2, null]),
        ),
        (
            "xs = [1, 5]\nif the x in xs: x > 3:\n    r = \"one\"\nr",
            json!("one"),
        ),
        (
            "xs = [1, 5]\nif the x in xs: x > 3: r = \"one\"\nr",
            json!("one"),
        ),
        (
            "xs = [1, 5]\nif the x in xs: x > 3\n    r = \"one\"\nr",
            json!("one"),
        ),
        (
            "xs = [1, 5]\nif xs.length > 5:\n    r = \"long\"\nelse if the x in xs: x > 3:\n    r = \"one\"\nr",
            json!("one"),
        ),
        (
            "xs = [1, 5]\nif xs.length > 5:\n    r = \"long\"\nelif the x in xs: x > 3:\n    r = \"one\"\nr",
            json!("one"),
        ),
        (
            "xs = [1, 5]\nif xs.length > 5\n    r = \"long\"\nelse the x in xs: x > 3\n    r = \"one\"\nr",
            json!("one"),
        ),
        (
            "xs = [1, 5]\nif xs.length > 5:\n    r = \"long\"\nelse the x in xs: x > 3:\n    r = \"one\"\nr",
            json!("one"),
        ),
        (
            "xs = [1, 5]\nif xs.length > 5\n    r = \"long\"\nelif the x in xs: x > 3\n    r = \"one\"\nr",
            json!("one"),
        ),
        (
            "xs = [0, 5]\nr = 0\nif the v in xs: v < 1:\n    r = 1\nr",
            json!(0),
        ),
        (
            "xs = [5]\nwhile the x in xs: x > 4:\n    xs.push(xs.length + 5)\nxs",
            json!([5, 6]),
        ),
        (
            "xs = [1, 2, 3]\nwhile (the x in xs: x > 1) == null:\n    xs.pop()\nxs",
            json!([1, 2]),
        ),
        (
            "xs = [1, 2]\nr = suppose xs.push(9): the x in xs: x > 5\n[r, xs.length]",
            json!([9, 2]),
        ),
        (
            "xs = [1, 5]\nr = the x in (the y in xs: y > 4) ? [9] : [1]: x > 5\nr",
            json!(9),
        ),
        ("xs = [4, 6]\nr = `${(the x in xs: x > 5)}`\nr", json!("6")),
        (
            "xs = [4, 6]\nr = f\"{(the x in xs: x > 5)}\"\nr",
            json!("6"),
        ),
        (
            "xs = [4, 6]\nr = \"v ${(the x in xs: x > 5)}\"\nr",
            json!("v 6"),
        ),
        (
            "class C\nC(k=1)\n$C.pick = the x in [1, 2]: x > $C.k\nC.map(c -> c.pick)",
            json!([2]),
        ),
        (
            "xs = [10, 20, 30, 40]\nys = [1]\nxs[the y in ys: y > 0 : 3]",
            json!([20, 30]),
        ),
        (
            "xs = [10, 20, 30, 40]\nys = [1]\nxs[1 : the y in ys: y > 0 ? 3 : 4]",
            json!([]),
        ),
        ("xs = [1]\nr = true ? the x in xs: x > 0 : 0\nr", json!(1)),
        (
            "xs = [1]\nr = [n for n in [1, 2] if the x in xs: x < n]\nr",
            json!([2]),
        ),
        (
            "xs = [1, 2]\nr = [the x in xs: x > n for n in [0, 1]]\nr",
            json!([null, 2]),
        ),
        (
            "xs = [1, 2]\nr = 1 if the x in xs: x > 1 else 2\nr",
            json!(1),
        ),
        (
            "xs = [1, 2]\nf = lambda v: the x in xs: x > v\n[f(0), f(1)]",
            json!([null, 2]),
        ),
        (
            "class C\nC(k=2)\nr = the x in every C: x.k > 1\nr.k",
            json!(2),
        ),
        (
            "xs = [1, 2]\nr = 0\nif false\n    r = 1\nelse exactly 1 y in [1]: the x in xs: x > 1\n    r = 2\nr",
            json!(2),
        ),
        (
            "a = 2\np = {}\np.k is [the x in [@a]: x > 1]\np.k",
            json!([2]),
        ),
        ("p = {}\np.k is the v in [1]: v\np.k", json!(1)),
    ] {
        described(source, &expected);
    }
    assert_eq!(
        same_failure(
            "class P\np = P()\np.k is [the x in [1]: x == Big]\np.k",
            "class P\np = P()\np.k is [any x in [1]: x == Big]\np.k"
        ),
        "ReferenceError: Big is not defined (line 3, column 1)"
    );
    for (source, error) in [
        (
            "class C\nC(k=2)\nif the x in every C: x.k > 1:\n    r = 1\nr",
            "SyntaxError: Use all instead of every inside if (line 3, column 13)",
        ),
        (
            "a = [1]\np = {}\np.k is [(the x in [@a]: x) = 1]\np.k",
            "SyntaxError: Unexpected character '@' (line 3, column 20)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(
            syntax_error(&source.replace("the x", "any x")),
            error,
            "{source}"
        );
    }
}

#[test]
fn every_parse_pass_and_run_reads_definite_descriptions() {
    for (source, expected) in [
        (
            "n = 1\nok = (n is 1)\nr = the x in [1, 2]: x > n\n[ok, r]",
            json!([true, 2]),
        ),
        (
            "xs = [n for n in [1, 2]]\nr = the x in xs: x > 1\nr",
            json!(2),
        ),
        (
            "o = {q: 1, ys: [1, 2]}\no.p = .q + 1\nr = the y in o.ys: y >= o.p\n[o.p, r]",
            json!([2, 2]),
        ),
        (
            "class K:\n    def m(self): return the x in [1, 2]: x > 1\nK().m()",
            json!(2),
        ),
        (
            "ys = [1, 2].filter(> 1)\nr = the y in ys: y > 1\n[ys, r]",
            json!([[2], 2]),
        ),
        ("xs = [1\n2]\nr = the x in xs: x > 1\nr", json!(2)),
        ("xs = 1..<4\nr = the x in xs: x > 2\nr", json!(3)),
        ("o = {w 3}\nr = the x in [o.w]: x > 2\nr", json!(3)),
        (
            "n = 1\nt = `${n is 1}`\nr = the x in [1]: x > 0\n[t, r]",
            json!(["1", 1]),
        ),
        (
            "a = 1\nb = a + 1\nr = the s in b |> why |> isolated: s.holds > 5\nr",
            json!(null),
        ),
        (
            "class P\nP(a=1 b=2)\nr = the p in P: p.b == 2\nr.a",
            json!(1),
        ),
        (
            "xs = [1, 2]\nc = exactly 1 x in xs: x > 1\nr = the x in xs: x > 1\n[c, r]",
            json!([true, 2]),
        ),
        (
            "class N\na = N()\nb = N(next=a)\nr = the n in b.next+: n == a\nr == a",
            json!(true),
        ),
        (
            "grid = [[1, 2], [3, 4]]\nr = the x in [grid[1, 0]]: x > 2\nr",
            json!(3),
        ),
        (
            "f = ([a, b]) -> a + b\nr = the x in [f([1, 2])]: x > 2\nr",
            json!(3),
        ),
        (
            "xs = [1, 2]\nq = none x in xs: x > 5\nr = the x in xs: x > 1\n[q, r]",
            json!([true, 2]),
        ),
        (
            "t = []\nrepeat 3 as k: t.push(k)\nr = the x in t: x > 1\n[t, r]",
            json!([[0, 1, 2], 2]),
        ),
        (
            "o = {a: 1}\np = {**o, b: 2}\nr = the k in [p.a, p.b]: k > 1\nr",
            json!(2),
        ),
    ] {
        described(source, &expected);
    }
}

#[test]
fn the_accepted_readings_of_the_word_stay() {
    for (source, expected) in [
        ("the = 1\nthe", json!(1)),
        ("def the(a):\n    return a + 1\nthe(2)", json!(3)),
        ("o = {the: 1}\no.the", json!(1)),
        ("x = {}\nx.the = 2\nx.the", json!(2)),
        ("the = [1]\n2 in the", json!(false)),
        ("class The\nThe(k=1)\nThe.length", json!(1)),
        ("the = 5\nthe + 1", json!(6)),
        ("xs = [1, 2]\nr = all x in xs: x > 0\nr", json!(true)),
        ("xs = [1, 2]\nr = any x in xs: x > 1\nr", json!(true)),
        ("r = exactly 1 x in [1, 2]: x > 1\nr", json!(true)),
        (
            "xs = [1]\nr = \"{{the x in xs: x}}\"\nr",
            json!("{{the x in xs: x}}"),
        ),
        ("the = true\nif the: r = 1\nr", json!(1)),
        ("r = every x in [1, 2]: x > 0\nr", json!(true)),
        ("the = [5]\nr = all x in the: x > 1\nr", json!(true)),
        ("the = 2\nr = the in [1, 2]\nr", json!(true)),
        (
            "xs = [1, 2]\nr = \"{{(the x in xs: x)}}\"\nr",
            json!("{{(the x in xs: x)}}"),
        ),
        (
            "the = 0\nxs = [1, 2]\nr = exactly the x in xs: x > 5\nr",
            json!(true),
        ),
        (
            "the = 1\nxs = [1, 2]\nr = exactly -the x in xs: x > 5\nr",
            json!(false),
        ),
        ("xs = [1, 2]\nr = all the in xs: the > 0\nr", json!(true)),
        ("class the\nr = any the in [1]: 1\nr", json!(true)),
        ("def f(the) => the + 1\nf(2)", json!(3)),
        ("the = 1\nr = {the}\nr.the", json!(1)),
        (
            "the = \"n\"\nxs = [4, 6]\nr = `${the x in xs: x > 5}`\nr",
            json!("n"),
        ),
        (
            "class Order\nOrder(late=true)\nthe = Order\nr = the.length\nr",
            json!(1),
        ),
        ("p = {}\np.k is the\np.k", json!("the")),
    ] {
        assert_eq!(description_nodes(source), 0, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    for (source, error) in [
        (
            "class C\nC()\nthe c in C\n1",
            "ReferenceError: the is not defined (line 3, column 1)",
        ),
        (
            "xs = [1, 2]\nxs.the(x -> x)",
            "TypeError: xs.the is not a function (line 2, column 1)",
        ),
        (
            "xs = [1]\nr = the x: x\nr",
            "ReferenceError: the is not defined (line 2, column 1)",
        ),
        (
            "xs = [1, 2]\nr = the x in xs if x > 1: x\nr",
            "ReferenceError: the is not defined (line 2, column 1)",
        ),
        (
            "xs = [1, 2]\nr = `${the x in xs: x > 5}`\nr",
            "ReferenceError: the is not defined (line 2, column 1)",
        ),
        (
            "class Order\nOrder(late=true)\nr = the Order.late\nr",
            "ReferenceError: the is not defined (line 3, column 1)",
        ),
        (
            "the = 1\nx = 1\nthe x in lambda: x",
            "TypeError: function() is not a collection (line 3, column 5)",
        ),
        (
            "class Foo\nthe = 1\nx = 1\nc = 2\nthe x in all Foo: c",
            "ReferenceError: all is not defined (line 5, column 5)",
        ),
        (
            "k = 1\nk is the v in [1]\nk",
            "ReferenceError: v is not defined (line 2, column 10)",
        ),
        (
            "while the v in [1]\n    r = 1\nr",
            "ReferenceError: while is not defined (line 1, column 1)",
        ),
    ] {
        assert_eq!(description_nodes(source), 0, "{source}");
        assert_eq!(failure(source), error, "{source}");
    }
    let juxtaposed = "class Foo\nthe = 1\nx = 1\nc = 2\nthe x in all Foo: c";
    for (run, line) in [
        ("r = exactly 1 y in [1]: y > 0\n", 6),
        ("class N\na = N()\nb = N(next=a)\nr = b.next+\n", 9),
        ("grid = [[1, 2], [3, 4]]\nr = grid[1, 0]\n", 7),
        ("f = ([a, b]) -> a + b\nr = f([1, 2])\n", 7),
        ("r = none y in [1]: y > 0\n", 6),
        ("t = []\nrepeat 2 as k: t.push(k)\n", 7),
        ("o = {**{a: 1}}\n", 6),
    ] {
        let source = format!("{run}{juxtaposed}");
        assert_eq!(description_nodes(&source), 0, "{source}");
        assert_eq!(
            failure(&source),
            format!("ReferenceError: all is not defined (line {line}, column 5)"),
            "{source}"
        );
    }
    for (source, separated) in [
        ("the c in C", "the\nc in C"),
        ("the x in lambda: x", "the\nx in lambda: x"),
        ("the x in all Foo: c", "the\nx in all\nFoo: c"),
        ("r = the x: x", "r = the\nx: x"),
        ("k is the v in [1]", "k is the\nv in [1]"),
    ] {
        assert_eq!(tree(source), tree(separated), "{source}");
    }
    assert_eq!(expression("the x in xs: x"), name("the"));
    assert_eq!(expression("the"), name("the"));
    assert_eq!(expression("`${the x in xs: x}`"), expression("`${the}`"));
}

#[test]
fn a_program_that_needs_the_final_run_reads_every_line_in_it() {
    let program = "class Foo\nf = Foo()\nc = true\nr = the x in all Foo: c\ns = (the y in [1]: y > 0)\n[r == f, s]";
    let statements = tree(program);
    assert_eq!(
        statements[3],
        Stmt::Assign {
            target: name("r"),
            value: quantified(
                Quantifier::The,
                "x",
                Expr::ClassRef("Foo".to_string()),
                name("c")
            ),
        }
    );
    assert_eq!(evaluate(program), json!([true, 1]));
    for (source, spelled, error) in [
        (
            "class C\nC()\nthe = 1\nx = 1\nthe c in C\ns = (the y in [1]: y > 0)\ns",
            "class C\nC()\nthe = 1\nx = 1\nthe c in C\ns = ([1].filter(y -> y > 0)[0])\ns",
            "ReferenceError: c is not defined (line 5, column 5)",
        ),
        (
            "the = 1\nx = 1\nf = the x in lambda: x\ns = (the y in [1]: y > 0)\ns",
            "the = 1\nx = 1\nf = the x in lambda: x\ns = ([1].filter(y -> y > 0)[0])\ns",
            "TypeError: function() is not a collection (line 3, column 9)",
        ),
    ] {
        assert_eq!(description_nodes(source), 1, "{source}");
        assert_eq!(same_failure(source, spelled), error, "{source}");
    }
    for (source, expected) in [
        (
            "the = 0\nxs = [1, 2]\nr = exactly the x in xs: x > 5\nq = (the y in xs: y > 9)\n[r, q]",
            json!([true, null]),
        ),
        (
            "the = 0\nxs = [1, 2]\nq = (the y in xs: y > 9)\nif false:\n    r = 1\nelse exactly the x in xs: x > 5:\n    r = 2\n[q, r]",
            json!([null, 2]),
        ),
        (
            "the = 0\nxs = [1, 2]\nq = (the y in xs: y > 9)\nif false:\n    r = 1\nelse exactly the x in xs: x > 5\n    r = 2\n[q, r]",
            json!([null, 2]),
        ),
        (
            "the = 3\nr = the x in [1, 5]: x > the\n[r, the]",
            json!([5, 3]),
        ),
        (
            "xs = [1]\nr = \"{{(the x in xs: x)}}\"\nq = (the y in xs: y > 9)\n[r, q]",
            json!(["{{(the x in xs: x)}}", null]),
        ),
        (
            "xs = [1]\nr = '{{the x in xs: x}}'\nq = (the y in xs: y > 9)\n[r, q]",
            json!(["{{the x in xs: x}}", null]),
        ),
        (
            "the = \"n\"\nxs = [4, 6]\nr = `${the x in xs: x > 5}`\nq = (the y in xs: y > 9)\n[r, q]",
            json!(["n", null]),
        ),
        (
            "a = {the: 1}\nxs = [1, 2]\nq = (the y in xs: y > 9)\nr = exactly a.the x in xs: x > 1\n[q, r]",
            json!([null, true]),
        ),
    ] {
        assert_eq!(description_nodes(source), 1, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    let inner = "ys = [1]\nxs = [1, 2]\nr = exactly (the y in ys: y).the x in xs: x\nr";
    assert_eq!(
        syntax_error(inner),
        "SyntaxError: Unexpected keyword 'in' (line 3, column 39)"
    );
    assert_eq!(
        evaluate(&inner.replace("(the y in ys: y)", "({the: 1})")),
        json!(false)
    );
}

#[test]
fn mustache_groups_never_read_definite_descriptions() {
    for (source, expected) in [
        (
            "xs = [1]\nr = \"{{the x in xs: x}}\"\nr",
            json!("{{the x in xs: x}}"),
        ),
        (
            "xs = [1, 2]\nr = \"{{(the x in xs: x)}}\"\nr",
            json!("{{(the x in xs: x)}}"),
        ),
        (
            "xs = [1]\nr = '{{(the x in xs: x > 5)}}'\nr",
            json!("{{(the x in xs: x > 5)}}"),
        ),
        (
            "xs = [1]\nq = (the y in xs: y > 0)\nr = '{{(the x in xs: x > 5)}} and {{xs}}'\n[q, r]",
            json!([1, "{{(the x in xs: x > 5)}} and [1]"]),
        ),
        (
            "xs = [1]\nq = (the y in xs: y > 0)\nr = \"{{`${(the x in xs: x)}`}}\"\n[q, r]",
            json!([1, "{{`1`}}"]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn template_interpolations_keep_their_top_level_reading() {
    assert_eq!(
        failure("xs = [1, 2]\nr = `${the x in xs: x > 5}`\nr"),
        "ReferenceError: the is not defined (line 2, column 1)"
    );
    assert_eq!(
        evaluate("the = \"n\"\nxs = [1, 2]\nr = `${the x in xs: x > 5}`\nr"),
        json!("n")
    );
    assert_eq!(
        failure("xs = [1, 2]\nr = f\"{the x in xs: x > 5}\"\nr"),
        "SyntaxError: Unexpected identifier 'x' in f-string expression (line 2, column 12)"
    );
    for (source, expected) in [
        ("xs = [4, 6]\nr = `${(the x in xs: x > 5)}`\nr", json!("6")),
        (
            "xs = [1, 2]\nr = f\"{(the x in xs: x > 1)}\"\nr",
            json!("2"),
        ),
        (
            "xs = [1, 2]\nr = \"v ${(the x in xs: x > 1)}\"\nr",
            json!("v 2"),
        ),
        (
            "xs = [1, 2]\nr = `${[the x in xs: x > 1, 0]}`\nr",
            json!("2,0"),
        ),
        (
            "xs = [1, 2]\nr = `${!(the x in xs: x > 1)}`\nr",
            json!("false"),
        ),
        (
            "def f(v) => v ? \"yes\" : \"no\"\nxs = [1, 2]\nr = `n ${1 + 1} ${f(the x in xs: x > 1)}`\nr",
            json!("n 2 yes"),
        ),
    ] {
        described(source, &expected);
    }
}

#[test]
fn the_edge_forms_keep_their_reported_outcomes() {
    for (source, expected) in [
        (
            "xs = [1]\nr = the x in xs:\nr",
            Err("SyntaxError: Unexpected end of line (line 3, column 1)"),
        ),
        (
            "xs = [1]\nr = the x: x\nr",
            Err("ReferenceError: the is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1]\nr = the in xs: 1\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 12)"),
        ),
        (
            "xs = [1]\nr = the x in: x\nr",
            Err("SyntaxError: Unexpected ':' (line 2, column 15)"),
        ),
        (
            "xs = [1]\nr = the x, y in xs: x\nr",
            Err("SyntaxError: Unexpected ',' (line 2, column 12)"),
        ),
        (
            "xs = [1, 2]\nr = the x in xs if x > 1: x\nr",
            Err("ReferenceError: the is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = `${the x in xs: x > 5}`\nr",
            Err("ReferenceError: the is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = the x in xs: x > 1\n(why r)[0].rule",
            Ok(json!("r = (the x in xs:x>1)")),
        ),
        (
            "r = the x in [1]: x > 5\nx",
            Err("ReferenceError: x is not defined (line 2, column 1)"),
        ),
        (
            "r = the o in Ghost: o.late\nr",
            Err("ReferenceError: Ghost is not defined (line 1, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = the x in xs: x > 1 ? \"a\" : \"\"\nr",
            Ok(json!(2)),
        ),
        (
            "xs = [3]\nr = the 1 in xs: 1\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 14)"),
        ),
        (
            "class Order\nOrder(late=true)\nr = the Order.late\nr",
            Err("ReferenceError: the is not defined (line 3, column 1)"),
        ),
        ("xs = [1, 2]\nthe x in xs: x > 1", Ok(json!(2))),
        (
            "xs = [1, 2]\nr = f\"{the x in xs: x > 5}\"\nr",
            Err(
                "SyntaxError: Unexpected identifier 'x' in f-string expression (line 2, column 12)",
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
            "ok = the v in xs:",
            "SyntaxError: Unexpected end of input (line 1, column 18)",
        ),
        (
            "ok = the v in xs:\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "y = (the z in [1]: z)\nthe x in all Foo:",
            "SyntaxError: Unexpected end of input (line 2, column 18)",
        ),
        (
            "the x in [1]: x\ny = )",
            "SyntaxError: Unexpected ')' (line 2, column 6)",
        ),
        (
            "the x in [1]",
            "ReferenceError: the is not defined (line 1, column 1)",
        ),
        (
            "r = the x in",
            "SyntaxError: Unexpected end of input (line 1, column 13)",
        ),
        (
            "r = (the x in [1]: x",
            "SyntaxError: Expected ')' but found end of input (line 1, column 21)",
        ),
    ] {
        assert_eq!(failure(source), error, "{source}");
    }
}

#[test]
fn malformed_definite_descriptions_report_where_the_parser_stops() {
    for (source, error) in [
        (
            "r = the x in [1]: )",
            "SyntaxError: Unexpected ')' (line 1, column 20)",
        ),
        (
            "y = [the x in [1]: ]",
            "SyntaxError: Unexpected ']' (line 1, column 21)",
        ),
        (
            "f = x -> x\nf(the x in [1]:)",
            "SyntaxError: Unexpected ')' (line 2, column 17)",
        ),
        (
            "the x in [1]: x: 2",
            "SyntaxError: Unexpected ':' (line 1, column 18)",
        ),
        (
            "r = the x in [1]:\n    x > 0",
            "SyntaxError: Unexpected end of line (line 2, column 5)",
        ),
        (
            "if the x in [1]:\n    r = 1",
            "SyntaxError: Unexpected end of line (line 2, column 5)",
        ),
        (
            "r = all t in [1]: the x in [t]:",
            "SyntaxError: Unexpected end of input (line 1, column 32)",
        ),
        (
            "ok = the v in xs:",
            "SyntaxError: Unexpected end of input (line 1, column 18)",
        ),
        (
            "r = (the x in [1]: x",
            "SyntaxError: Expected ')' but found end of input (line 1, column 21)",
        ),
    ] {
        let spelled = source.replace("the x", "any x").replace("the v", "any v");
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
        assert_eq!(syntax_error(&spelled), error, "{spelled}");
    }
    assert_eq!(
        failure("xs = [1]\n(the x in xs: x) = 3"),
        "SyntaxError: Cannot assign to (the x in xs:x) (line 2, column 1)"
    );
    let counted_header = "the = 0\nxs = [1, 2]\nq = (the y in xs: y > 9)\nif false:\n    r = 1\nelse exactly the x in xs: x > 5: r = 2\n    s = 3\n[q, r]";
    let error = "SyntaxError: Expected ':' but found identifier 'exactly' (line 6, column 6)";
    assert_eq!(syntax_error(counted_header), error);
    assert_eq!(
        syntax_error(&counted_header.replace("q = (the y", "q = (any y")),
        error
    );
    for (source, error) in [
        (
            "r = 0\nif false:\n    r = 1\nelse the x: r = 2\n    s = 3\nr",
            "SyntaxError: Expected ':' but found identifier 'the' (line 4, column 6)",
        ),
        (
            "r = 0\nq = (the y in [1]: y > 9)\nif false:\n    r = 1\nelse the x: r = 2\n    s = 3\nr",
            "SyntaxError: Expected ':' but found identifier 'the' (line 5, column 6)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
    let fitting = format!("xs = [1]\nok = {}true\nok", "the v in xs: ".repeat(40));
    assert_eq!(evaluate(&fitting), json!(1));
    let nested = format!("ok = {}true", "the v in xs: ".repeat(200));
    assert_eq!(
        syntax_error(&nested),
        "SyntaxError: Unexpected keyword 'in' (line 1, column 808)"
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
            source = format!("the x in ({source}) ? [1] : [2]{tail}");
        }
        format!("r = {source}\nr")
    };
    let started = Instant::now();
    for depth in [8, 16, 24, 32] {
        let _: String = failure(&nest(depth, "1 +", ""));
        let _: Result<serde_json::Value, String> = outcome(&nest(depth, "true", ": x > 0"));
    }
    assert_eq!(evaluate(&nest(8, "true", ": x > 0")), json!(1));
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
            "nucleoid-definite-descriptions-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_read_definite_descriptions() {
    let file = SourceFile::new("file");
    for (program, spelled, expected) in [
        (
            "xs = [1, 5, 9]\nbig = the x in xs: x > 4\nxs = [1, 5]\nbig",
            "xs = [1, 5, 9]\nbig = xs.filter(x -> x > 4).reduce(&& null)\nxs = [1, 5]\nbig",
            "5.0\n",
        ),
        (
            "class Order\na = Order(late=false)\nlate = the o in Order: o.late\nb = Order(late=true)\nlate == b",
            "class Order\na = Order(late=false)\nlate = Order.filter(o -> o.late).reduce(&& null)\nb = Order(late=true)\nlate == b",
            "true\n",
        ),
    ] {
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--json", "--graph"][..],
        ] {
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
    let graph = String::from_utf8(
        file.run(
            "class Order\na = Order(late=false)\nlate = the o in Order: o.late\nb = Order(late=true)\nlate == b",
            &["--graph"],
        )
        .stdout,
    )
    .unwrap();
    assert!(
        graph.contains("  late [variable]\n    reads    $Order, a.late, b.late\n"),
        "{graph}"
    );
    let failed = file.run("ok = the v in [1]:\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "SyntaxError: Unexpected end of line (line 2, column 1)\n"
    );
    let single = "def single(found) => found.length == 1 ? found[0] : null\n";
    let session = format!(
        "{single}xs = [1, 2, 3]\nok = the x in xs: x > 2\nok\nxs.push(9)\nok\nif the x in xs: x > 5\n    state = \"one big\"\n\nstate\nif false\n    state = \"never\"\nelse the x in xs: x > 8\n    state = \"quiet\"\n\nstate\nif exactly 1 y in [1]: the x in xs: x > 8\n    state = \"counted\"\n\nstate\nthe x in xs: )\nok\n.exit\n"
    );
    let accepted_session = format!(
        "{single}xs = [1, 2, 3]\nok = single(xs.filter(x -> x > 2))\nok\nxs.push(9)\nok\nif single(xs.filter(x -> x > 5))\n    state = \"one big\"\n\nstate\nif false\n    state = \"never\"\nelse single(xs.filter(x -> x > 8))\n    state = \"quiet\"\n\nstate\nif exactly 1 y in [1]: single(xs.filter(x -> x > 8))\n    state = \"counted\"\n\nstate\nxs.filter(x -> )\nok\n.exit\n"
    );
    let counting = "the = 0\nxs = [1, 2]\nif exactly the x in xs: x > 5\n    r = 1\n\nr\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "null\n[1.0,2.0,3.0]\n3.0\n3.0\n4.0\nnull\n\"one big\"\n\"one big\"\n\"quiet\"\n\"quiet\"\n\"counted\"\n\"counted\"\nnull\n"
            } else {
                "null\n1,2,3\n3\n3\n4\nnull\none big\none big\nquiet\nquiet\ncounted\ncounted\nnull\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Unexpected ')' (line 1, column 14)\n",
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
fn header_scans_keep_a_count_that_ends_with_the_after_a_member_named_in() {
    let setup = "a = {}\na.in = {}\na.in.the = 0\nxs = [1, 2]\nq = (the y in xs: y > 9)\n";
    let suite = format!(
        "{setup}if false:\n    r = 1\nelse exactly a.in.the x in xs: x > 5: r = 2\n    s = 3\n[q, r]"
    );
    let error = "SyntaxError: Expected ':' but found identifier 'exactly' (line 8, column 6)";
    assert_eq!(syntax_error(&suite), error);
    assert_eq!(syntax_error(&suite.replace("the y", "any y")), error);
    let session = "a = {}\na.in = {}\na.in.the = 0\nxs = [1, 2]\nr = 0\nif exactly a.in.the x in xs: x > 0\n    r = 1\n\nr\ns = 0\nif exactly a.in.the x in xs: the y in xs: y > x\n    s = 2\n\ns\n.exit\n";
    let accepted_session = session.replace("the y", "any y");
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
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.198.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-198-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(writes_description(&record.code), "{}", record.id);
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
    let program = parse_program("r = the x in [1]: x").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: expression("(the x in [1]: x)"),
        }]
    );
    assert_eq!(
        expression("(the x in [1, 2]: x) && true"),
        Expr::Logical {
            operator: LogicalOp::And,
            left: Box::new(quantified(
                Quantifier::The,
                "x",
                Expr::List(vec![number(1.0), number(2.0)]),
                name("x")
            )),
            right: Box::new(Expr::Bool(true)),
        }
    );
    assert_eq!(
        expression("(the x in xs: x && true)"),
        quantified(Quantifier::The, "x", name("xs"), expression("x && true"))
    );
    assert_eq!(
        expression("[the x in xs: x, none y in ys: y]"),
        Expr::List(vec![
            quantified(Quantifier::The, "x", name("xs"), name("x")),
            quantified(Quantifier::None, "y", name("ys"), name("y")),
        ])
    );
}

mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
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
    "Nucleoid reads a lambda parameter in place in a most quantifier",
    "Nucleoid nests most under all and finds no majority in an empty list",
    "Nucleoid applies most quantifiers in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str = "Nucleoid states that most instances meet a condition with most";
const README_TITLE: &str = "Most quantifiers stop most sensors from running over their limits";
const EXAMPLES_TITLE: &str = "Most quantifiers find the party that holds most seats";
const LARGE_STACK: usize = 64 * 1024 * 1024;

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
        line: "busy = limit -> most w in Worker: w.hours > limit",
        spelling: "busy = limit -> Worker.sortBy(.hours)[1].hours > limit",
        before: 63,
        after: 59,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        line: "ok = all t in Team: most w in t.members: w.hours > t.limit",
        spelling: "$Team.ok = .members.average(w -> w.hours > .limit) > 0.5\nok = Team.every(.ok)",
        before: 118,
        after: 109,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        line: "$Course.passing = most s in $Course.students: s.score >= $Course.mark",
        spelling: "$Course.passing = .students.average(s -> s.score >= .mark) > 0.5",
        before: 146,
        after: 144,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        line: "winning = most p in Player: p.wins > p.losses",
        spelling: "winning = Player.average(p -> p.wins > p.losses) > 0.5",
        before: 87,
        after: 83,
    },
    Counterpart {
        title: README_TITLE,
        line: "if most s in Sensor: s.reading > s.limit: throw \"alarm\"",
        spelling: "if Sensor.average(s -> s.reading > s.limit) > 0.5: throw \"alarm\"",
        before: 100,
        after: 96,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        line: "winners = Party.filter(p -> most s in Seat: s.party == p)",
        spelling: "$Party.won = Seat.average(s -> s.party == $Party) > 0.5\nwinners = Party.filter(.won)",
        before: 84,
        after: 75,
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

fn named(spanned: &Spanned, word: &str) -> bool {
    matches!(&spanned.token, Token::Identifier(name) if name == word)
}

fn opens_majority(tokens: &[Spanned], index: usize) -> bool {
    let after_at = index
        .checked_sub(1)
        .and_then(|before| tokens.get(before))
        .is_some_and(|before| named(before, "at"));
    matches!(
        &tokens[index..],
        [word, binder, keyword, ..]
            if named(word, "most")
                && matches!(binder.token, Token::Identifier(_))
                && keyword.token == Token::Keyword(Keyword::In)
    ) && !after_at
}

fn majority_prefixes(source: &str) -> usize {
    let tokens = spanned(source);
    let mut found = 0;
    for (index, token) in tokens.iter().enumerate() {
        if opens_majority(&tokens, index) {
            found += 1;
        }
        if let Token::Template(raw) = &token.token {
            for interpolation in interpolations(raw) {
                found += majority_prefixes(interpolation);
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

fn majority_nodes(source: &str) -> usize {
    parse(source).map_or(0, |statements| {
        format!("{statements:?}")
            .matches("Quantified { quantifier: Most,")
            .count()
    })
}

fn writes_majority(source: &str) -> bool {
    majority_nodes(source) > 0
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
            title: "most quantifier".to_string(),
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

fn majority(source: &str, expected: &serde_json::Value) {
    assert!(writes_majority(source), "{source}");
    assert_eq!(evaluate(source), *expected, "{source}");
}

fn same_failure(written: &str, spelled: &str) -> String {
    assert!(writes_majority(written), "{written}");
    assert!(!writes_majority(spelled), "{spelled}");
    let error = failure(written);
    assert_eq!(error, failure(spelled), "{written}");
    error
}

fn spellings(template: &str) -> (String, String) {
    let written = template.replace(['‹', '›'], "");
    let mut spelled = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('‹') {
        let close = open + rest[open..].find('›').expect("a marked collection closes");
        let head = &rest[..open];
        let (word, binder) = head
            .match_indices("most ")
            .filter_map(|(index, _)| {
                let binder = head[index + "most ".len()..].strip_suffix(" in ")?;
                binder
                    .chars()
                    .all(|character| character.is_alphanumeric() || character == '_')
                    .then_some((index, binder))
            })
            .last()
            .expect("a marked collection follows most, a binder and in");
        let collection = &rest[open + '‹'.len_utf8()..close];
        let simple = collection
            .chars()
            .all(|character| character.is_alphanumeric() || "_.$".contains(character));
        let size = if simple {
            format!("{collection}.length")
        } else {
            format!("({collection}).length")
        };
        spelled.push_str(&head[..word]);
        spelled.push_str(&format!(
            "at least ({size} / 2 + 0.5) {binder} in {collection}"
        ));
        rest = &rest[close + '›'.len_utf8()..];
    }
    spelled.push_str(rest);
    (written, spelled)
}

fn same_as_twin(template: &str) -> Result<serde_json::Value, String> {
    let (written, spelled) = spellings(template);
    assert_eq!(
        majority_nodes(&written),
        template.matches('‹').count(),
        "{written}"
    );
    assert!(!writes_majority(&spelled), "{spelled}");
    let result = outcome(&written);
    assert_eq!(result, outcome(&spelled), "{written}\n{spelled}");
    assert_eq!(
        outcome(&format!("{written}\n")),
        result,
        "{written} with a final newline"
    );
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

fn members(total: usize, holding: usize) -> Vec<&'static str> {
    (0..total)
        .map(|index| if index + holding >= total { "1" } else { "0" })
        .collect()
}

#[test]
fn only_the_new_cases_write_most_quantifiers_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_majority(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        assert_eq!(majority_nodes(&case.source), 1, "{}", case.title);
        assert_eq!(majority_prefixes(&case.source), 1, "{}", case.title);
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
    assert_eq!(assertions, 10);
    assert_eq!(returns, 6);
    assert_eq!(cases, 1611);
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
        assert!(!writes_majority(&spelled), "{}", counterpart.title);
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
    assert_eq!((before, after), (598, 566));
}

#[test]
fn the_new_cases_stand_after_nuc_201_and_before_nuc_177() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid picks properties in a class level rule and rolls back a failed statement",
            "Nucleoid interpolates f-strings and keeps them live",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid picks properties of an instance into a live record",
            "Nucleoid interpolates f-strings and string templates",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Property picks keep a public view of every user",
            "F-strings and string templates keep a shop's price tags live",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Property picks give every robot a live position",
            "F-strings and string templates keep a weather report live",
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
        .split_once("### Most quantifiers\n\n```\n")
        .expect("the language reference documents most quantifiers");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("true"));
    for line in [
        "[NUC 202](nuc-0202.md)",
        "most name in collection: condition    true when the condition holds for more than half of the members (NUC 202)",
        "[most quantifiers](../nucleoid.spec.md#most-quantifiers)",
        "| A `most` quantifier over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let described = reference.find("\n### Definite descriptions\n").unwrap();
    let most = reference.find("\n### Most quantifiers\n").unwrap();
    let hypotheticals = reference.find("\n### Hypotheticals\n").unwrap();
    assert!(described < most && most < hypotheticals);
    let summary = reference
        .find("\nmost name in collection: condition ")
        .unwrap();
    let definite = reference
        .find("\nthe name in collection: condition ")
        .unwrap();
    let grouped = reference
        .find("\n(all name in collection: condition) ")
        .unwrap();
    assert!(definite < summary && summary < grouped);
    assert!(include_str!("../FEATURES.md").contains("[NUC 202](docs/nuc-0202.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 202](nuc-0202.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let described = specification.find("\n## Definite descriptions\n").unwrap();
    let paths = specification
        .find("\n## Transitive property paths\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Most quantifiers\n")
        .expect("the specification states most quantifiers");
    assert!(described < before.len() && before.len() < paths);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/most_quantifiers.rs`"));
    assert!(contract.contains("[NUC 202](docs/nuc-0202.md)"));
    assert!(!contract.contains("```"));
}

#[test]
fn a_most_quantifier_builds_one_quantified_node_that_renders_grouped() {
    let expected = quantified(
        Quantifier::Most,
        "v",
        name("xs"),
        binary(BinaryOp::Greater, name("v"), number(0.0)),
    );
    assert_eq!(expression("(most v in xs: v > 0)"), expected);
    assert_eq!(expression("(most v in xs:v>0)"), expected);
    assert_eq!(expected.to_string(), "(most v in xs:v>0)");
    assert_eq!(Quantifier::Most.as_str(), "most");
    for (source, canonical) in [
        ("r = most v in xs: v > 0", "r=(most v in xs:v>0)"),
        (
            "r = most o in Order: o.late && o.paid",
            "r=(most o in Order:o.late&&o.paid)",
        ),
        (
            "r = most t in Team: most w in t.members: w.hours > t.limit",
            "r=(most t in Team:(most w in t.members:w.hours>t.limit))",
        ),
        (
            "r = all t in Team: most w in t.members: w.busy",
            "r=(all t in Team:(most w in t.members:w.busy))",
        ),
        (
            "r = most s in why c |> stated: s.holds < 0",
            "r=(most s in c|>why|>stated:s.holds<0)",
        ),
        (
            "r = (most v in xs: v > 0) ?? false",
            "r=((most v in xs:v>0)??false)",
        ),
        ("r = !(most v in xs: v)", "r=!(most v in xs:v)"),
        (
            "r = most most in xs: most > 1",
            "r=(most most in xs:most>1)",
        ),
        (
            "r = most x in xs: none y in xs: y > x",
            "r=(most x in xs:(none y in xs:y>x))",
        ),
        (
            "$C.p = most x in $C.items: x > $C.k",
            "$C.p=(most x in $C.items:x>$C.k)",
        ),
    ] {
        let statements = tree(source);
        assert_eq!(generate_all(&statements), canonical, "{source}");
        assert_eq!(tree(canonical), statements, "{source}");
    }
    for window in ["most x in xs", "most most in xs", "most Order in xs"] {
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
fn a_most_quantifier_holds_when_more_than_half_of_the_members_hold() {
    for total in 0..=6_usize {
        for holding in 0..=total {
            let expected = json!(holding * 2 > total);
            let last = members(total, holding);
            let first: Vec<&str> = last.iter().rev().copied().collect();
            for items in [first.join(", "), last.join(", ")] {
                majority(
                    &format!("xs = [{items}]\nr = most x in xs: x > 0\nr"),
                    &expected,
                );
                majority(&format!("most x in [{items}]: x"), &expected);
            }
            let population: String = last
                .iter()
                .map(|member| format!("C(on={})\n", *member == "1"))
                .collect();
            majority(
                &format!("class C\n{population}r = most c in C: c.on\nr"),
                &expected,
            );
        }
    }
    for (source, expected) in [
        ("xs = [1, 5, 7]\nmost v in xs: v > 4", json!(true)),
        ("xs = [1, 5, 7]\nmost v in xs: v > 5", json!(false)),
        ("most v in [1, 5]: v > 4", json!(false)),
        ("most x in []: x", json!(false)),
        ("most x in [\"a\", \"\", \"b\"]: x", json!(true)),
        ("most x in [0, \"\", null, false, 1]: x", json!(false)),
        ("most v in [1, 1, 2]: v == 1", json!(true)),
        ("most x in [[1], [2, 3], [4, 5]]: x.length > 1", json!(true)),
        (
            "xs = [[1], [2, 3], [4]]\nr = most v in xs: v.push(9) > 2\n[r, xs]",
            json!([false, [[1], [2, 3], [4]]]),
        ),
        (
            "class C\nC(k=1)\nC(k=2)\nC(k=3)\nmost c in C: c.k > 1",
            json!(true),
        ),
        ("class C\nmost c in C: c.k", json!(false)),
        (
            "class C\nC(k=1)\ncs = C\nmost c in cs: c.k == 1",
            json!(true),
        ),
        (
            "a = 1\nb = a + 2\nmost s in why b: s.holds > 0",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nmost x in xs: x > 1 ? \"a\" : \"\"",
            json!(true),
        ),
        (
            "x = 9\nxs = [1, 2, 3]\nr = most x in xs: x > 1\n[r, x]",
            json!([true, 9]),
        ),
        ("xs = [5, 1]\n(most v in xs: v > 4) ?? 0", json!(false)),
        ("xs = null\n(most v in xs: v > 4) ?? 0", json!(0)),
        (
            "xs = [[1], [2, 3]]\nr = most v in xs: v.length == 1\nxs.push([4])\nr",
            json!(true),
        ),
    ] {
        majority(source, &expected);
    }
    let log = "log = []\ndef note(x):\n    log.push(x)\n    return x > 1\n";
    for (collection, expected) in [
        ("[2, 3, 0]", json!([true, [2, 3, 0]])),
        ("[3, 2, 1, 0]", json!([false, [3, 2, 1, 0]])),
        ("[0, 1]", json!([false, [0, 1]])),
    ] {
        majority(
            &format!("{log}r = most x in {collection}: note(x)\n[r, log]"),
            &expected,
        );
    }
    for (written, any) in [
        (
            "xs = null\nr = most x in xs: x\nr",
            "xs = null\nr = any x in xs: x\nr",
        ),
        (
            "r = most x in undefined: x\nr",
            "r = any x in undefined: x\nr",
        ),
        (
            "o = {}\nr = most x in o.missing: x\nr",
            "o = {}\nr = any x in o.missing: x\nr",
        ),
        (
            "xs = [{a: null}, {a: 1}]\nr = most v in xs: v.a\nr",
            "xs = [{a: null}, {a: 1}]\nr = any v in xs: v.a\nr",
        ),
    ] {
        majority(written, &json!(null));
        assert_eq!(outcome(any), Ok(json!(null)), "{any}");
    }
    for (written, any) in [
        ("r = most x in 5: x", "r = any x in 5: x"),
        ("r = most x in \"ab\": x", "r = any x in \"ab\": x"),
        (
            "o = {a: 1}\nr = most x in o: x",
            "o = {a: 1}\nr = any x in o: x",
        ),
        ("r = most o in Ghost: o.late", "r = any o in Ghost: o.late"),
        (
            "r = most x in [1, \"a\"]: x.foo()",
            "r = any x in [1, \"a\"]: x.foo()",
        ),
        ("r = most x in [1]: missing", "r = any x in [1]: missing"),
        ("r = most x in [1]: x > 5\nx", "r = any x in [1]: x > 5\nx"),
    ] {
        let _: String = same_failure(written, any);
    }
    for (source, error) in [
        (
            "r = most x in 5: x",
            "TypeError: 5 is not a collection (line 1, column 1)",
        ),
        (
            "r = most x in \"ab\": x",
            "TypeError: \"ab\" is not a collection (line 1, column 1)",
        ),
        (
            "r = most x in true: x",
            "TypeError: true is not a collection (line 1, column 1)",
        ),
        (
            "r = most x in {a: 1}: x",
            "TypeError: {\"a\":1} is not a collection (line 1, column 1)",
        ),
        (
            "r = most o in Ghost: o.late",
            "ReferenceError: Ghost is not defined (line 1, column 1)",
        ),
        (
            "r = most x in [1, 2, \"a\"]: x > 0 || x.foo()\nr",
            "TypeError: a.foo is not a function (line 1, column 1)",
        ),
    ] {
        assert_eq!(failure(source), error, "{source}");
    }
    assert_eq!(
        evaluate("r = any x in [1, 2, \"a\"]: x > 0 || x.foo()\nr"),
        json!(true)
    );
    for limit in [3, 5, 7, 9] {
        let program = |word: &str| {
            format!("xs = [1, 2, 3, 4, 5, 6, 7, 8, 9]\nr = {word} x in xs: x > {limit}")
        };
        assert_eq!(steps(&program("most")), 11, "{limit}");
        assert_eq!(steps(&program("exactly 1")), 11, "{limit}");
    }
    let population = |word: &str| {
        format!("class Seat\nSeat(n=1)\nSeat(n=2)\nSeat(n=3)\nr = {word} s in Seat: s.n > 0")
    };
    assert_eq!(steps(&population("most")), steps(&population("exactly 1")));
    assert_eq!(steps(&population("most")), steps(&population("any")) + 2);
}

#[test]
fn every_most_quantifier_answers_as_its_counting_spelling() {
    for total in 0..=6_usize {
        for holding in 0..=total {
            let holds = holding * 2 > total;
            let items = members(total, holding).join(", ");
            let population: String = members(total, holding)
                .iter()
                .map(|member| format!("C(v={member})\n"))
                .collect();
            for (template, expected) in [
                (
                    format!("xs = [{items}]\nr = most x in ‹xs›: x > 0\nr"),
                    Some(json!(holds)),
                ),
                (
                    format!("r = most x in ‹[{items}]›: x > 0\nr"),
                    Some(json!(holds)),
                ),
                (
                    format!("xs = [{items}]\nmost x in ‹xs›: x > 0"),
                    Some(json!(holds)),
                ),
                (
                    format!("xs = [{items}]\nf = k -> most x in ‹xs›: x > k\nf(0)"),
                    Some(json!(holds)),
                ),
                (
                    format!("def f(xs):\n    return most x in ‹xs›: x > 0\nf([{items}])"),
                    Some(json!(holds)),
                ),
                (
                    format!("xs = [{items}]\nr = 0\nif most x in ‹xs›: x > 0:\n    r = 1\nr"),
                    Some(json!(u8::from(holds))),
                ),
                (
                    format!("xs = [{items}]\nr = 0\nif most x in ‹xs›: x > 0\n    r = 1\nr"),
                    Some(json!(u8::from(holds))),
                ),
                (
                    format!("xs = [{items}]\nr = [most x in ‹xs›: x > 0, 7]\nr"),
                    Some(json!([holds, 7])),
                ),
                (
                    format!("xs = [{items}]\nr = (most x in ‹xs›: x > 0) ? \"most\" : \"few\"\nr"),
                    Some(json!(if holds { "most" } else { "few" })),
                ),
                (
                    format!("xs = [{items}]\nr = all t in [0, 1]: most x in ‹xs›: x > t\nr"),
                    None,
                ),
                (
                    format!("xs = [{items}]\nr = any t in [1, 0]: most x in ‹xs›: x >= t\nr"),
                    None,
                ),
                (
                    format!(
                        "class K\nk = K(items=[{items}])\n$K.p = most x in ‹$K.items›: x > 0\nk.p"
                    ),
                    Some(json!(holds)),
                ),
                (
                    format!(
                        "class B(items):\n    this.items = items\n    def p() => most x in ‹this.items›: x > 0\nB([{items}]).p()"
                    ),
                    Some(json!(holds)),
                ),
                (
                    format!("class C\n{population}r = most c in ‹C›: c.v > 0\nr"),
                    Some(json!(holds)),
                ),
                (
                    format!("r = most x in ‹0..<{total}›: x < {holding}\nr"),
                    Some(json!(holds)),
                ),
                (
                    format!("xs = [{items}]\nr = [x for x in [1] if most y in ‹xs›: y > 0]\nr"),
                    Some(if holds { json!([1]) } else { json!([]) }),
                ),
                (
                    format!("xs = [{items}]\nr = most x in ‹xs›: most y in ‹xs›: y >= x\nr"),
                    None,
                ),
            ] {
                let result = same_as_twin(&template);
                if let Some(expected) = expected {
                    assert_eq!(result, Ok(expected), "{template}");
                }
            }
            let (written, spelled) =
                spellings(&format!("xs = [{items}]\nr = most x in ‹xs›: x > 0\nr"));
            assert_eq!(steps(&written), steps(&spelled), "{written}");
        }
    }
    for collection in [
        "5",
        "\"ab\"",
        "{a: 1}",
        "true",
        "null",
        "ghost",
        "[1, \"a\"]",
    ] {
        for template in [
            format!("r = most x in ‹{collection}›: x.foo()\nr"),
            format!("most x in ‹{collection}›: x.foo()"),
            format!("f = () -> most x in ‹{collection}›: x.foo()\nf()"),
            format!("r = 0\nif most x in ‹{collection}›: x.foo():\n    r = 1\nr"),
        ] {
            let _: Result<serde_json::Value, String> = same_as_twin(&template);
        }
    }
    for template in [
        "xs = [1, 2, 3]\nr = most x in ‹xs›: x > 1\nr",
        "xs = [1, 2, 3, 4]\nr = most x in ‹xs›: x > 2\nr",
        "class W\nlog = []\nr = most w in ‹W›: w.busy\nlog.push(r)\na = W(busy=true)\nlog.push(r)\nb = W(busy=false)\nlog.push(r)\nc = W(busy=true)\nlog.push(r)\nd = W(busy=false)\nlog.push(r)\nlog",
        "class W\na = W(busy=true)\nb = W(busy=false)\nc = W(busy=false)\nlog = []\nr = most w in ‹W›: w.busy\nlog.push(r)\nb.busy = true\nlog.push(r)\na.busy = false\nlog.push(r)\nlog",
        "xs = [\"a\", \"\", \"b\", 0, null, 1, []]\nr = most x in ‹xs›: x\nr",
        "class Team\nred = Team(limit=40, members=[{hours: 45}, {hours: 30}, {hours: 50}])\nblue = Team(limit=40, members=[{hours: 45}, {hours: 30}])\nok = all t in Team: most w in ‹t.members›: w.hours > t.limit\nlog = []\nlog.push(ok)\nblue.limit = 20\nlog.push(ok)\nlog",
        "class O\n$O.ready = most l in ‹$O.lines›: l.sent\no = O(lines=[{sent: true}, {sent: false}, {sent: true}])\nlog = []\nlog.push(o.ready)\no.lines = [{sent: true}, {sent: false}]\nlog.push(o.ready)\nlog",
        "zs = [3, 4, 1]\nif false:\n    pick = \"none\"\nelse if most v in ‹zs›: v > 2:\n    pick = \"else if\"\nelse:\n    pick = \"other\"\npick",
        "zs = [3, 4, 1]\nif most v in ‹zs›: v > 2: same = \"same line\"\nsame",
        "xs = [1, 2, 3]\nr = !most x in ‹xs›: x > 1\nr",
        "xs = [1, 2, 3]\ny = false\nr = most x in ‹xs›: x > 1 && y\nr",
        "xs = [1, 2, 3]\ndef f(a, b) => [a, b]\nf(most x in ‹xs›: x > 1, 5)",
        "xs = null\nr = most x in ‹xs›: x\n[r, typeof r]",
        "log = []\ndef note(x):\n    log.push(x)\n    return x\nr := most x in ‹[1, 2, 3]›: note(x) > 1\n[r, log]",
        "class W\na = W(busy=true)\nb = W(busy=false)\nr = most w in ‹W›: w.busy\nif r: throw \"most\"\ntry: b.busy = true catch: pass\n[r, b.busy]",
        "xs = [1, 2, 3]\nt = `n ${(most x in ‹xs›: x > 1)} y`\nxs.push(0)\nxs.push(0)\nt",
        "xs = [1, 2, 3]\nt = f\"n {(most x in ‹xs›: x > 1)} y\"\nt",
        "xs = [1, 2, 3]\nt = \"n ${(most x in ‹xs›: x > 1)} y\"\nt",
        "xs = [1, 2, 3]\nr is most x in ‹xs›: x > 1\nr",
        "class Team\nred = Team(members=[{busy: true}, {busy: true}, {busy: false}])\nblue = Team(members=[{busy: false}, {busy: true}])\ngreen = Team(members=[{busy: true}])\nok = most t in ‹Team›: most w in ‹t.members›: w.busy\nok",
        "xs = [[1, 2, 3], [0, 0, 5]]\nr = [most v in ‹row›: v > 0 for row in xs]\nr",
        "class W\nW(h=50)\nW(h=30)\nW(h=45)\ndef busy(k) => most w in ‹W›: w.h > k\n[busy(40), busy(46)]",
        "xs = [1, 2, 3]\nr = most most in ‹xs›: most > 1\nr",
        "most = [1, 2, 3]\nr = most x in ‹most›: x > 1\nr",
        "xs = [1, 2, 3]\nr = most x in ‹xs›: x > 1 ? true : false\nr",
        "xs = [1, 2, 3]\nr = most x in ‹xs›: none y in xs: y > x + 1\nr",
        "xs = [1, 2, 3]\nr = most x in ‹xs›: (the y in xs: y == x) != null\nr",
        "os = [{a: 1, b: 0}, {a: 2, b: 0}, {a: 3, b: 0}]\nr = most o in ‹os›: o.{a}.a > 1\nr",
        "xs = [1, 2, 3]\nr = xs.filter(x -> most y in ‹xs›: y >= x)\nr",
        "class W\nW(h=50)\nW(h=30)\nW(h=45)\nr = most w in ‹W›: w.h > 40\nW(h=10)\nW(h=60)\nr",
        "r = most x in ‹1..<5›: x > 2\nr",
        "r = most x in ‹1..<5›: x > 1\nr",
        "a = 1\nb = a + 2\nc = b * 2\nr = most s in ‹why c›: s.holds > 0\nr",
    ] {
        let _: Result<serde_json::Value, String> = same_as_twin(template);
    }
}

#[test]
fn reads_dependencies_and_explanations_follow_the_counting_spelling() {
    let program = "class Order\na = Order(late=false)\nb = Order(late=true)\nc = Order(late=false)\nxs = [1, 5, 2]\nlate = most o in ‹Order›: o.late\nbig = most x in ‹xs›: x > 4";
    let (written, spelled) = spellings(program);
    let mut actual = Runtime::new();
    let mut twin = Runtime::new();
    let _: serde_json::Value = checked(&mut actual, &written);
    let _: serde_json::Value = checked(&mut twin, &spelled);
    let late = NodeKey::variable("late");
    let big = NodeKey::variable("big");
    for (step, expected, members) in [
        ("[late, big]", json!([false, false]), 3),
        ("a.late = true\n[late, big]", json!([true, false]), 3),
        ("xs = [5, 6, 1]\n[late, big]", json!([true, true]), 3),
        (
            "d = Order(late=false)\n[late, big]",
            json!([false, true]),
            4,
        ),
        ("e = Order(late=true)\n[late, big]", json!([true, true]), 5),
        ("b.late = false\n[late, big]", json!([false, true]), 5),
        ("xs = []\n[late, big]", json!([false, false]), 5),
    ] {
        assert_eq!(
            outcome_in(&mut actual, step),
            Ok(expected.clone()),
            "{step}"
        );
        assert_eq!(outcome_in(&mut twin, step), Ok(expected), "{step}");
        let dependencies = dependency_set(&actual, &late);
        assert_eq!(dependencies.len(), members + 1, "{step}: {dependencies:?}");
        assert_eq!(dependencies, dependency_set(&twin, &late), "{step}");
        assert_eq!(dependency_set(&actual, &big), ["xs"], "{step}");
        assert_eq!(dependency_set(&twin, &big), ["xs"], "{step}");
        for probe in [
            "(why late).map(s => [s.node, s.holds, s.state])",
            "(why big).map(s => [s.node, s.holds, s.from])",
            "(affects a.late).map(s => s.node)",
            "(affects xs).map(s => s.node)",
        ] {
            assert_eq!(
                outcome_in(&mut actual, probe),
                outcome_in(&mut twin, probe),
                "{step} {probe}"
            );
        }
    }
    assert_eq!(
        outcome_in(&mut actual, "(why late)[0].rule"),
        Ok(json!("late = (most o in Order:o.late)"))
    );
    assert_eq!(
        outcome_in(&mut twin, "(why late)[0].rule"),
        Ok(json!(
            "late = (at least (Order.length/2+0.5) o in Order:o.late)"
        ))
    );
    let calls = "log = []\ndef items():\n    log.push(1)\n    return [1, 2, 3]\nr := most x in ‹items()›: x > 1\n[r, log.length]";
    let (written, spelled) = spellings(calls);
    assert_eq!(evaluate(&written), json!([true, 1]));
    assert_eq!(evaluate(&spelled), json!([true, 2]));
}

#[test]
fn conditions_read_binders_parameters_this_and_class_level_instances() {
    for (source, expected) in [
        (
            "A = [[1, 2, 0], [2, 3]]\nmost a in A: most b in a: b > 0",
            json!(true),
        ),
        (
            "xs = [1, 2]\nys = [2, 3]\nall x in xs: most y in ys: y > x",
            json!(false),
        ),
        (
            "xs = [1, 2]\nys = [2, 3]\nany x in xs: most y in ys: y > x",
            json!(true),
        ),
        (
            "xs = [1, 2]\nmost x in xs: exactly 1 y in xs: y > x",
            json!(false),
        ),
        (
            "xs = [1, 2, 3]\nexactly 1 x in xs: most y in xs: y > x",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nmost x in xs: none y in xs: y > x + 1",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nnone x in xs: most y in xs: y > x + 5",
            json!(true),
        ),
        ("xs = [1, 2, 3]\nthe x in xs: most y in xs: y < x", json!(3)),
        (
            "def big(xs, cap) => most x in xs: x > cap\n[big([1, 5, 6], 2), big([3, 1, 0], 2), big([], 2)]",
            json!([true, false, false]),
        ),
        (
            "class Box(limit):\n    this.limit = limit\n    def full(xs) => most x in xs: x > this.limit\nb = Box(3)\n[b.full([1, 5, 9]), b.full([5, 1, 0])]",
            json!([true, false]),
        ),
        (
            "class Box(limit):\n    self.limit = limit\n    def full(self, xs): return most x in xs: x > self.limit\nb = Box(3)\n[b.full([1, 5, 9]), b.full([5, 1, 0])]",
            json!([true, false]),
        ),
        (
            "groups = [[1, 2], [5, 6, 1]]\ngroups.map(g -> most v in g: v > g.length - 1)",
            json!([false, true]),
        ),
        (
            "def over(xs):\n    cap = 2\n    return most x in xs: x > cap\nover([1, 3, 4])",
            json!(true),
        ),
        (
            "class Shape\na = Shape(size=2)\nb = Shape(size=9)\n$Shape.big = most other in Shape: other.size < $Shape.size\nc = Shape(size=5)\n[a.big, b.big, c.big]",
            json!([false, true, false]),
        ),
        (
            "x = 7\nr = most x in [1, 2]: x > 1\n[r, x]",
            json!([false, 7]),
        ),
        (
            "xs = [1, 2, 3]\nys = [2, 3]\nr = most x in xs: x in ys\nr",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nys = [2]\nr = most x in xs: x not in ys\nr",
            json!(true),
        ),
        (
            "A = [[1, 2, 3], [4]]\nr = most a in A: most b in A: b.length < a.length\nr",
            json!(false),
        ),
    ] {
        majority(source, &expected);
    }
    assert_eq!(
        failure("r = most x in [1]: x\nx"),
        "ReferenceError: x is not defined (line 2, column 1)"
    );
    assert_eq!(
        same_failure(
            "xs = [1]\nf = v -> v > x\nr = most x in xs: f(x)\nr",
            "xs = [1]\nf = v -> v > x\nr = any x in xs: f(x)\nr"
        ),
        "ReferenceError: x is not defined (line 3, column 1)"
    );
}

#[test]
fn class_level_rules_bind_the_binder_and_check_everything_else() {
    for (rule, expected) in [
        (
            "$C.p = most x in C: x.k == missing",
            Err("ReferenceError: missing is not defined"),
        ),
        (
            "$C.p = most x in missing: x",
            Err("ReferenceError: missing is not defined"),
        ),
        ("$C.p = most x in C: x.p", Ok(serde_json::Value::Null)),
    ] {
        for population in ["", "C(k=1)\n"] {
            let written = format!("class C\n{population}{rule}");
            let any = written.replace("most x", "any x");
            assert!(writes_majority(&written), "{written}");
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
    assert_eq!(
        same_failure(
            "class C\nC(k=1)\n$C.a = $C.b\n$C.b = most x in [1]: $C.a",
            "class C\nC(k=1)\n$C.a = $C.b\n$C.b = any x in [1]: $C.a"
        ),
        "TypeError: Circular Dependency (line 4, column 1)"
    );
    for (program, expected) in [
        (
            "class Shape\na = Shape(size=2)\nb = Shape(size=5)\nif most other in Shape: other.size > $Shape.size:\n    $Shape.small = true\nc = Shape(size=9)\n[a.small, b.small, c.small]",
            json!([true, null, null]),
        ),
        (
            "class Shape\nif most other in Shape: other.size > $Shape.size:\n    $Shape.small = true\nc = Shape(size=9)\nd = Shape(size=1)\ne = Shape(size=4)\n[c.small, d.small, e.small]",
            json!([null, true, null]),
        ),
        (
            "class S\na = S(size=2)\n$S.top = most o in S: o.size <= $S.size\nlog = []\nlog.push(a.top)\nb = S(size=5)\n[log, a.top, b.top]",
            json!([[true], false, true]),
        ),
    ] {
        majority(program, &expected);
    }
    assert_eq!(
        same_as_twin(
            "class S\na = S(size=2)\n$S.top = most o in ‹S›: o.size <= $S.size\nt = a.top\nb = S(size=5)\n[t, a.top, b.top]"
        ),
        Ok(json!([false, false, true]))
    );
}

#[test]
fn most_quantifiers_stay_live_and_roll_back_failed_updates() {
    let initial = r#"
def check(value):
    if value < 0:
        throw "NEGATIVE"
    return value > 5
xs = [1]
big = most x in xs: check(x)
class Item(qty):
    this.qty = qty
item = Item(2)
large = most i in Item: check(i.qty)
assert(big, false)
assert(large, false)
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
    let error = actual.run("broken = most x in missing: x").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    checked(
        &mut actual,
        "mid = Item(9)\nassert(large, false)\ntop = Item(8)\nassert(large, true)\nmid.qty = 4\nassert(large, false)\nxs.push(7)\nassert(big, false)\nxs.push(8)\nassert(big, true)",
    );
    for (source, expected) in [
        (
            "class Seat\na = Seat(taken=true)\nb = Seat(taken=false)\nfull = most s in Seat: s.taken\ntry: b.taken = true; assert: full, true; throw 1 catch: assert: error, 1\n[full, b.taken]",
            json!([false, false]),
        ),
        (
            "class Part\nPart(bad=false)\nbad = most q in Part: q.bad\nlater = suppose: Part(bad=true); Part(bad=true); bad\n[later, bad, Part.length]",
            json!([true, false, 1]),
        ),
        (
            "xs = [1, 2]\nr = suppose: xs.push(9); most x in xs: x > 1\n[r, most x in xs: x > 1]",
            json!([true, false]),
        ),
        (
            "limit = 5\nxs = [1, 6, 7]\nr = most x in xs: x > limit.value\nlimit = 9\nkept = r\nlimit = 0\n[kept, r]",
            json!([true, true]),
        ),
        (
            "xs = [1, 6]\ncap = 5\nr = most x in xs.value: x > cap\nxs.push(9)\nkept = r.value\ncap = 0\n[kept, r]",
            json!([false, true]),
        ),
    ] {
        let mut runtime = Runtime::new();
        assert!(writes_majority(source), "{source}");
        assert_eq!(checked(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn most_quantifiers_over_selections_are_reasoning_observers() {
    let mut runtime = Runtime::new();
    let _: Result<serde_json::Value, String> = outcome_in(
        &mut runtime,
        "a = 1\nb = a + 2\nc = b * 2\nstep = most s in why c: s.holds > 2\nplain = most v in [a, b]: v > 2",
    );
    for (probe, expected) in [
        ("(affects a).map(s => s.node)", json!(["b", "plain", "c"])),
        ("(why step).length", json!(0)),
        ("(why plain).map(s => s.node)", json!(["plain", "a", "b"])),
        (
            "(why plain)[0].rule",
            json!("plain = (most v in [a,b]:v>2)"),
        ),
        ("(model |> stated).map(s => s.node)", json!(["a"])),
        ("[step, plain]", json!([true, false])),
        ("d = -5\nb = a + d\n[step, plain]", json!([false, false])),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
    let mut runtime = Runtime::new();
    let _: Result<serde_json::Value, String> = outcome_in(
        &mut runtime,
        "class Check\nc1 = Check()\nc1.failed = false\nc2 = Check()\nc2.failed = true\nc3 = Check()\nc3.failed = true\nfound = most c in Check: c.failed",
    );
    for (probe, expected) in [
        (
            "(why found)[0].rule",
            json!("found = (most c in Check:c.failed)"),
        ),
        (
            "(why found).map(s => s.node)",
            json!(["found", "$Check", "c1.failed", "c2.failed", "c3.failed"]),
        ),
        ("(affects c1.failed).map(s => s.node)", json!(["found"])),
        ("found", json!(true)),
        ("c2.failed = false\nfound", json!(false)),
        ("c1.failed = true\nfound", json!(true)),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
}

#[test]
fn most_quantifiers_stand_wherever_quantifiers_stand() {
    let xs = "xs = [1, 5, 6]\n";
    for (source, expected) in [
        ("r = most x in xs: x > 4\nr", json!(true)),
        ("r = true && most x in xs: x > 4\nr", json!(true)),
        ("r = false || most x in xs: x > 4\nr", json!(true)),
        ("r = !most x in xs: x > 4\nr", json!(false)),
        ("r = not most x in xs: x > 9\nr", json!(true)),
        ("[most x in xs: x > 4, 3]", json!([true, 3])),
        (
            "o = {a: most x in xs: x > 4, b: 1}\n[o.a, o.b]",
            json!([true, 1]),
        ),
        (
            "o = {a: most x in xs: x > 4\nb: 1}\n[o.a, o.b]",
            json!([true, 1]),
        ),
        ("f = v -> v ? 10 : 20\nf(most x in xs: x > 4)", json!(10)),
        ("m = [10, 20]\nm[(most x in xs: x > 4) ? 1 : 0]", json!(20)),
        (
            "r = (most x in xs: x > 4) ? \"most\" : \"few\"\nr",
            json!("most"),
        ),
        ("assert: most x in xs: x > 4, true\n1", json!(1)),
        (
            "def f(ys):\n    return most y in ys: y > 1\n[f([1, 2, 3]), f([2, 1, 0])]",
            json!([true, false]),
        ),
        (
            "f = (ys) => most y in ys: y > 1\n[f([1, 2, 3]), f([2, 1, 0])]",
            json!([true, false]),
        ),
        (
            "f = lambda ys: most y in ys: y > 1\n[f([1, 2, 3]), f([2, 1, 0])]",
            json!([true, false]),
        ),
        (
            "f = function(ys) { return most y in ys: y > 1 }\n[f([1, 2, 3]), f([2, 1, 0])]",
            json!([true, false]),
        ),
        (
            "if most x in xs: x > 3:\n    r = \"most\"\nr",
            json!("most"),
        ),
        ("if most x in xs: x > 3: r = \"most\"\nr", json!("most")),
        ("if most x in xs: x > 3\n    r = \"most\"\nr", json!("most")),
        (
            "if xs.length > 5:\n    r = \"long\"\nelse if most x in xs: x > 3:\n    r = \"most\"\nr",
            json!("most"),
        ),
        (
            "if xs.length > 5:\n    r = \"long\"\nelif most x in xs: x > 3:\n    r = \"most\"\nr",
            json!("most"),
        ),
        (
            "if xs.length > 5\n    r = \"long\"\nelse most x in xs: x > 3\n    r = \"most\"\nr",
            json!("most"),
        ),
        (
            "if xs.length > 5:\n    r = \"long\"\nelse most x in xs: x > 3:\n    r = \"most\"\nr",
            json!("most"),
        ),
        (
            "if xs.length > 5\n    r = \"long\"\nelif most x in xs: x > 3\n    r = \"most\"\nr",
            json!("most"),
        ),
        (
            "ys = [0, 5, 6]\nr = 0\nif most v in ys: v < 1:\n    r = 1\nr",
            json!(0),
        ),
        (
            "ys = [5]\nwhile most y in ys: y > 4:\n    ys.push(ys.length + 3)\nys",
            json!([5, 4]),
        ),
        (
            "ys = [1, 2, 3]\nwhile (most y in ys: y > 1):\n    ys.pop()\nys",
            json!([1, 2]),
        ),
        (
            "ys = [1, 2]\nr = suppose ys.push(9): most y in ys: y > 1\n[r, ys.length]",
            json!([true, 2]),
        ),
        (
            "r = most x in (most y in xs: y > 4) ? [9, 9] : [1]: x > 5\nr",
            json!(true),
        ),
        ("r = `${(most x in xs: x > 4)}`\nr", json!("true")),
        ("r = f\"{(most x in xs: x > 4)}\"\nr", json!("true")),
        ("r = \"v ${(most x in xs: x > 4)}\"\nr", json!("v true")),
        (
            "class C\nC(k=1)\n$C.mostly = most x in [1, 2, 3]: x > $C.k\nC.map(c -> c.mostly)",
            json!([true]),
        ),
        ("r = true ? most x in xs: x > 0 : false\nr", json!(true)),
        (
            "r = [n for n in [1, 5, 9] if most x in xs: x < n]\nr",
            json!([9]),
        ),
        (
            "r = [most x in xs: x > n for n in [0, 5]]\nr",
            json!([true, false]),
        ),
        ("r = 1 if most x in xs: x > 4 else 2\nr", json!(1)),
        (
            "f = lambda v: most x in xs: x > v\n[f(0), f(5)]",
            json!([true, false]),
        ),
        (
            "class C\nC(k=2)\nC(k=3)\nr = most x in every C: x.k > 1\nr",
            json!(true),
        ),
        (
            "r = 0\nif false\n    r = 1\nelse exactly 1 y in [1]: most x in xs: x > 1\n    r = 2\nr",
            json!(2),
        ),
        (
            "a = 2\np = {}\np.k is [most x in [@a]: x > 1]\np.k",
            json!([true]),
        ),
        ("p = {}\np.k is most v in [1]: v\np.k", json!(true)),
    ] {
        majority(&format!("{xs}{source}"), &expected);
    }
    assert_eq!(
        same_failure(
            "class P\np = P()\np.k is [most x in [1]: x == Big]\np.k",
            "class P\np = P()\np.k is [any x in [1]: x == Big]\np.k"
        ),
        "ReferenceError: Big is not defined (line 3, column 1)"
    );
    for (source, error) in [
        (
            "class C\nC(k=2)\nif most x in every C: x.k > 1:\n    r = 1\nr",
            "SyntaxError: Use all instead of every inside if (line 3, column 14)",
        ),
        (
            "a = [1]\np = {}\np.k is [(most x in [@a]: x) = 1]\np.k",
            "SyntaxError: Unexpected character '@' (line 3, column 21)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(
            syntax_error(&source.replace("most x", "none x")),
            error,
            "{source}"
        );
    }
}

#[test]
fn every_parse_pass_and_run_reads_most_quantifiers() {
    for (source, expected) in [
        (
            "n = 1\nok = (n is 1)\nr = most x in [1, 2, 3]: x > n\n[ok, r]",
            json!([true, true]),
        ),
        (
            "xs = [n for n in [1, 2, 3]]\nr = most x in xs: x > 1\nr",
            json!(true),
        ),
        (
            "o = {q: 1, ys: [1, 2, 3]}\no.p = .q + 1\nr = most y in o.ys: y >= o.p\n[o.p, r]",
            json!([2, true]),
        ),
        (
            "class K:\n    def m(self): return most x in [1, 2, 3]: x > 1\nK().m()",
            json!(true),
        ),
        (
            "ys = [1, 2, 3].filter(> 1)\nr = most y in ys: y > 2\n[ys, r]",
            json!([[2, 3], false]),
        ),
        ("xs = [1\n2\n3]\nr = most x in xs: x > 1\nr", json!(true)),
        ("xs = 1..<4\nr = most x in xs: x > 1\nr", json!(true)),
        ("o = {w 3}\nr = most x in [o.w]: x > 2\nr", json!(true)),
        (
            "n = 1\nt = `${n is 1}`\nr = most x in [1]: x > 0\n[t, r]",
            json!(["1", true]),
        ),
        (
            "a = 1\nb = a + 1\nr = most s in b |> why |> isolated: s.holds > 5\nr",
            json!(false),
        ),
        (
            "class P\nP(a=1 b=2)\nr = most p in P: p.b == 2\nr",
            json!(true),
        ),
        (
            "xs = [1, 2]\nc = exactly 1 x in xs: x > 1\nr = most x in xs: x > 1\n[c, r]",
            json!([true, false]),
        ),
        (
            "class N\na = N()\nb = N(next=a)\nr = most n in b.next+: n == a\nr",
            json!(true),
        ),
        (
            "grid = [[1, 2], [3, 4]]\nr = most x in [grid[1, 0]]: x > 2\nr",
            json!(true),
        ),
        (
            "f = ([a, b]) -> a + b\nr = most x in [f([1, 2])]: x > 2\nr",
            json!(true),
        ),
        (
            "xs = [1, 2]\nq = none x in xs: x > 5\nr = most x in xs: x > 1\n[q, r]",
            json!([true, false]),
        ),
        (
            "t = []\nrepeat 3 as k: t.push(k)\nr = most x in t: x > 0\n[t, r]",
            json!([[0, 1, 2], true]),
        ),
        (
            "o = {a: 1}\np = {**o, b: 2}\nr = most k in [p.a, p.b]: k > 1\nr",
            json!(false),
        ),
        (
            "xs = [1, 2, 3]\nd = the x in xs: x > 2\nr = most x in xs: x > 1\n[d, r]",
            json!([3, true]),
        ),
        (
            "m = [1, 2; 3, 4; 5, 6]\nr = most row in m: row[0] > 1\nr",
            json!(true),
        ),
        (
            "o = {a: 1, b: 2}\nr = most v in [o.{a}.a, o.b]: v > 0\nr",
            json!(true),
        ),
    ] {
        majority(source, &expected);
    }
}

#[test]
fn the_accepted_readings_of_the_word_stay() {
    for (source, expected) in [
        ("most = 2\nr = most * 3\nr", Ok(json!(6))),
        (
            "xs = [1, 2, 3]\nr = most x in xs\nr",
            Err("ReferenceError: most is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nmost x in xs",
            Err("ReferenceError: most is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nmost = 5\nr = `${most x in xs: x > 1}`\nr",
            Ok(json!("5")),
        ),
        (
            "xs = [1, 2, 3]\nr = \"{{most x in xs: x > 1}}\"\nr",
            Ok(json!("{{most x in xs: x > 1}}")),
        ),
        (
            "xs = [1, 2, 3]\nmost = 2\nr = exactly most x in xs: x > 1\nr",
            Ok(json!(true)),
        ),
        (
            "xs = [1, 2, 3]\nmost = 2\nr = at most most x in xs: x > 1\nr",
            Ok(json!(true)),
        ),
        (
            "xs = [1, 2, 3]\nmost = 2\nr = at least most x in xs: x > 1\nr",
            Ok(json!(true)),
        ),
        (
            "at most x in [1]: x",
            Err("SyntaxError: Unexpected keyword 'in' (line 1, column 14)"),
        ),
        (
            "at least most 1 x in [1]: x",
            Err("SyntaxError: Unexpected keyword 'in' (line 1, column 22)"),
        ),
        ("o = {most: 3}\nr = o.most\nr", Ok(json!(3))),
        ("def most(xs) => xs.length\nmost([1, 2])", Ok(json!(2))),
        (
            "most = [1, 2]\nr = all x in most: x > 0\nr",
            Ok(json!(true)),
        ),
        ("r = all most in [1, 2]: most > 0\nr", Ok(json!(true))),
        ("r = \"x most y\"\nr", Ok(json!("x most y"))),
        ("# most x in xs: x\n1", Ok(json!(1))),
        ("most = 1\nr = most\nr", Ok(json!(1))),
        ("r = any most in [1]: most\nr", Ok(json!(true))),
        ("r = exactly 1 most in [1]: most\nr", Ok(json!(true))),
        (
            "xs = [1, 2, 3]\nr = at most most x in xs: x > 1\nr",
            Err("ReferenceError: most is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nr = most x in xs x > 1\nr",
            Err("ReferenceError: most is not defined (line 2, column 1)"),
        ),
        ("most = 1\nr = f\"{most}\"\nr", Ok(json!("1"))),
        (
            "xs = [1, 2, 3]\nr = `most ${xs.length}`\nr",
            Ok(json!("most 3")),
        ),
        (
            "xs = [1, 2, 3]\nr = \"{{ xs.length }} most\"\nr",
            Ok(json!("3 most")),
        ),
        (
            "xs = [1, 2, 3]\nr = none most in xs: most > 5\nr",
            Ok(json!(true)),
        ),
        (
            "xs = [1, 2, 3]\nr = the most in xs: most == 2\nr",
            Ok(json!(2)),
        ),
        (
            "xs = [1, 2, 3]\nr = `${most x in xs: x > 1}`\nr",
            Err("ReferenceError: most is not defined (line 2, column 1)"),
        ),
        (
            "class W\nmost = W\nW(b=1)\nr = all w in most: w.b\nr",
            Ok(json!(true)),
        ),
        (
            "xs = [1, 2, 3]\nr = \"x ${xs.length} most y\"\nr",
            Ok(json!("x 3 most y")),
        ),
        (
            "most = {x: [1, 2]}\nr = all v in most.x: v > 0\nr",
            Ok(json!(true)),
        ),
        ("most = 5\nmost + 1", Ok(json!(6))),
        ("o = {}\no.most = 2\no.most", Ok(json!(2))),
        ("most = [1]\n2 in most", Ok(json!(false))),
        ("class Most\nMost(k=1)\nMost.length", Ok(json!(1))),
        (
            "xs = [1, 2]\nr = \"{{most x in xs: x}}\"\nr",
            Ok(json!("{{most x in xs: x}}")),
        ),
        ("most = true\nif most: r = 1\nr", Ok(json!(1))),
        ("most = 2\nr = most in [1, 2]\nr", Ok(json!(true))),
        (
            "xs = [1, 2]\nr = \"{{(most x in xs: x)}}\"\nr",
            Ok(json!("{{(most x in xs: x)}}")),
        ),
        (
            "most = 1\nxs = [1, 2]\nr = exactly -most x in xs: x > 5\nr",
            Ok(json!(false)),
        ),
        ("class most\nr = any most in [1]: 1\nr", Ok(json!(true))),
        ("def f(most) => most + 1\nf(2)", Ok(json!(3))),
        ("most = 1\nr = {most}\nr.most", Ok(json!(1))),
        (
            "class Order\nOrder(late=true)\nmost = Order\nr = most.length\nr",
            Ok(json!(1)),
        ),
        ("p = {}\np.k is most\np.k", Ok(json!("most"))),
        ("o = {}\nr = o.most\nr", Ok(json!(null))),
        (
            "class C\nC()\nmost c in C\n1",
            Err("ReferenceError: most is not defined (line 3, column 1)"),
        ),
        (
            "xs = [1, 2]\nxs.most(x -> x)",
            Err("TypeError: xs.most is not a function (line 2, column 1)"),
        ),
        (
            "xs = [1]\nr = most x: x\nr",
            Err("ReferenceError: most is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = most x in xs if x > 1: x\nr",
            Err("ReferenceError: most is not defined (line 2, column 1)"),
        ),
        (
            "class Order\nOrder(late=true)\nr = most Order.late\nr",
            Err("ReferenceError: most is not defined (line 3, column 1)"),
        ),
        (
            "most = 1\nx = 1\nmost x in lambda: x",
            Err("TypeError: function() is not a collection (line 3, column 6)"),
        ),
        (
            "class Foo\nmost = 1\nx = 1\nc = 2\nmost x in all Foo: c",
            Err("ReferenceError: all is not defined (line 5, column 6)"),
        ),
        (
            "k = 1\nk is most v in [1]\nk",
            Err("ReferenceError: v is not defined (line 2, column 11)"),
        ),
        (
            "while most v in [1]\n    r = 1\nr",
            Err("ReferenceError: while is not defined (line 1, column 1)"),
        ),
        (
            "most = 1\nr = most\n\nx in [1]",
            Err("ReferenceError: x is not defined (line 4, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = most x in 1..3: x\nr",
            Err("SyntaxError: Expected a property but found number 0.3 (line 2, column 19)"),
        ),
    ] {
        let expected = expected.map_err(ToString::to_string);
        assert_eq!(majority_nodes(source), 0, "{source}");
        assert_eq!(outcome(source), expected, "{source}");
        assert_eq!(outcome(&format!("{source}\n")), expected, "{source}");
    }
    let juxtaposed = "class Foo\nmost = 1\nx = 1\nc = 2\nmost x in all Foo: c";
    for (run, line) in [
        ("r = exactly 1 y in [1]: y > 0\n", 6),
        ("class N\na = N()\nb = N(next=a)\nr = b.next+\n", 9),
        ("grid = [[1, 2], [3, 4]]\nr = grid[1, 0]\n", 7),
        ("f = ([a, b]) -> a + b\nr = f([1, 2])\n", 7),
        ("r = none y in [1]: y > 0\n", 6),
        ("t = []\nrepeat 2 as k: t.push(k)\n", 7),
        ("o = {**{a: 1}}\n", 6),
        ("d = the y in [1]: y > 0\n", 6),
        ("m = [1; 2]\n", 6),
        ("o = {a: 1}\np = o.{a}\n", 7),
    ] {
        let source = format!("{run}{juxtaposed}");
        assert_eq!(majority_nodes(&source), 0, "{source}");
        assert_eq!(
            failure(&source),
            format!("ReferenceError: all is not defined (line {line}, column 6)"),
            "{source}"
        );
    }
    for (source, separated) in [
        ("most c in C", "most\nc in C"),
        ("most x in lambda: x", "most\nx in lambda: x"),
        ("most x in all Foo: c", "most\nx in all\nFoo: c"),
        ("r = most x: x", "r = most\nx: x"),
        ("k is most v in [1]", "k is most\nv in [1]"),
    ] {
        assert_eq!(tree(source), tree(separated), "{source}");
    }
    assert_eq!(expression("most x in xs: x"), name("most"));
    assert_eq!(expression("most"), name("most"));
    assert_eq!(expression("`${most x in xs: x}`"), expression("`${most}`"));
}

#[test]
fn the_counting_words_keep_a_most_after_at() {
    for (source, error) in [
        (
            "at most x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 14)",
        ),
        (
            "at least most 1 x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 22)",
        ),
        (
            "xs = [1, 2]\nr = at most x in xs: x",
            "SyntaxError: Unexpected keyword 'in' (line 2, column 18)",
        ),
        (
            "a = {}\nxs = [1, 2]\nr = a.at most y in xs: y",
            "SyntaxError: Unexpected keyword 'in' (line 3, column 20)",
        ),
        (
            "xs = [1, 2]\nr = (at\nmost x in xs: x > 1)\nr",
            "SyntaxError: Expected ')' but found identifier 'most' (line 3, column 1)",
        ),
        (
            "xs = [1, 2]\nr = at /* c */ most x in xs: x",
            "SyntaxError: Unexpected keyword 'in' (line 2, column 26)",
        ),
        (
            "a = {at: 1}\nxs = [1, 2]\nr = exactly a.at most x in xs: x",
            "SyntaxError: Unexpected keyword 'in' (line 3, column 28)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
    }
    for (source, expected) in [
        (
            "xs = [1, 2]\nat\nmost x in xs: x > 1",
            Err("ReferenceError: at is not defined (line 2, column 1)"),
        ),
        (
            "at = 3\nxs = [1, 2, 3]\nr = [at, most x in xs: x > 1]\nr",
            Ok(json!([3, true])),
        ),
        (
            "xs = [1, 2, 3]\nr = (at least 1 x in xs: x > 2) && most x in xs: x > 1\nr",
            Ok(json!(true)),
        ),
        (
            "most = 1\nxs = [1, 2, 3]\nr = [at most most x in xs: x > 2, most y in xs: y > 1]\nr",
            Ok(json!([true, true])),
        ),
    ] {
        assert_eq!(majority_nodes(source), 1, "{source}");
        assert_eq!(
            outcome(source),
            expected.map_err(ToString::to_string),
            "{source}"
        );
    }
    for (source, expected) in [
        (
            "a = {exactly: 1}\nxs = [1, 2, 3]\nr = a.exactly most x in xs: x > 1\nr",
            json!(1),
        ),
        (
            "a = {least: 2}\nxs = [1, 2, 3]\nr = a.least most x in xs: x > 1\nr",
            json!(2),
        ),
    ] {
        assert_eq!(majority_nodes(source), 1, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
        assert_eq!(
            evaluate(&source.replace("most x", "none x")),
            expected,
            "{source}"
        );
    }
}

#[test]
fn a_program_that_needs_the_final_run_reads_every_line_in_it() {
    let program = "class Foo\nf = Foo()\ng = Foo()\nc = true\nr = most x in all Foo: c\ns = (most y in [1]: y > 0)\n[r, s]";
    let statements = tree(program);
    assert_eq!(
        statements[4],
        Stmt::Assign {
            target: name("r"),
            value: quantified(
                Quantifier::Most,
                "x",
                Expr::ClassRef("Foo".to_string()),
                name("c")
            ),
        }
    );
    assert_eq!(evaluate(program), json!([true, true]));
    for (source, spelled, error) in [
        (
            "class C\nC()\nmost = 1\nx = 1\nmost c in C\ns = (most y in [1]: y > 0)\ns",
            "class C\nC()\nmost = 1\nx = 1\nmost c in C\ns = ([1].count(y -> y > 0) * 2 > 1)\ns",
            "ReferenceError: c is not defined (line 5, column 6)",
        ),
        (
            "most = 1\nx = 1\nf = most x in lambda: x\ns = (most y in [1]: y > 0)\ns",
            "most = 1\nx = 1\nf = most x in lambda: x\ns = ([1].count(y -> y > 0) * 2 > 1)\ns",
            "TypeError: function() is not a collection (line 3, column 10)",
        ),
    ] {
        assert_eq!(majority_nodes(source), 1, "{source}");
        assert_eq!(same_failure(source, spelled), error, "{source}");
    }
    for (source, expected) in [
        (
            "most = 0\nxs = [1, 2]\nr = exactly most x in xs: x > 5\nq = (most y in xs: y > 9)\n[r, q]",
            json!([true, false]),
        ),
        (
            "most = 0\nxs = [1, 2]\nq = (most y in xs: y > 9)\nif false:\n    r = 1\nelse exactly most x in xs: x > 5:\n    r = 2\n[q, r]",
            json!([false, 2]),
        ),
        (
            "most = 0\nxs = [1, 2]\nq = (most y in xs: y > 9)\nif false:\n    r = 1\nelse exactly most x in xs: x > 5\n    r = 2\n[q, r]",
            json!([false, 2]),
        ),
        (
            "most = 3\nr = most x in [1, 5, 6]: x > most\n[r, most]",
            json!([true, 3]),
        ),
        (
            "xs = [1]\nr = \"{{(most x in xs: x)}}\"\nq = (most y in xs: y > 9)\n[r, q]",
            json!(["{{(most x in xs: x)}}", false]),
        ),
        (
            "xs = [1]\nr = '{{most x in xs: x}}'\nq = (most y in xs: y > 9)\n[r, q]",
            json!(["{{most x in xs: x}}", false]),
        ),
        (
            "most = \"n\"\nxs = [4, 6]\nr = `${most x in xs: x > 5}`\nq = (most y in xs: y > 9)\n[r, q]",
            json!(["n", false]),
        ),
        (
            "a = {most: 1}\nxs = [1, 2]\nq = (most y in xs: y > 9)\nr = exactly a.most x in xs: x > 1\n[q, r]",
            json!([false, true]),
        ),
        (
            "most = 2\nxs = [1, 2, 3]\nq = (most y in xs: y > 9)\nr = at most most x in xs: x > 1\n[q, r]",
            json!([false, true]),
        ),
    ] {
        assert_eq!(majority_nodes(source), 1, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    let inner = "ys = [1]\nxs = [1, 2]\nr = exactly (most y in ys: y).most x in xs: x\nr";
    assert_eq!(
        syntax_error(inner),
        "SyntaxError: Unexpected keyword 'in' (line 3, column 41)"
    );
    assert_eq!(
        evaluate(&inner.replace("(most y in ys: y)", "({most: 1})")),
        json!(false)
    );
}

#[test]
fn a_program_that_an_earlier_run_parses_keeps_the_accepted_reading_of_the_word() {
    for (setup, line) in [
        ("m = [1, 2; 3, 4]", 7),
        ("o = {a: 1}\np = {**o, b: 2}", 8),
        ("xs = [1, 2]\nd = the v in xs: v > 1", 8),
        ("o = {a: 1}\np = o.{a}", 8),
    ] {
        let program = format!(
            "class Foo\nFoo()\nc = true\nmost = 7\nx = 1\n{setup}\nr = most x in all Foo: c\nr"
        );
        assert_eq!(majority_nodes(&program), 0, "{program}");
        assert_eq!(
            failure(&program),
            format!("ReferenceError: all is not defined (line {line}, column 10)"),
            "{program}"
        );
        let needing = format!(
            "class Foo\nFoo()\nc = true\nmost = 7\nx = 1\n{setup}\ns = (most y in [1]: y > 0)\nr = most x in all Foo: c\n[r, s]"
        );
        assert_eq!(majority_nodes(&needing), 2, "{needing}");
        assert_eq!(evaluate(&needing), json!([true, true]), "{needing}");
    }
}

#[test]
fn mustache_groups_never_read_most_quantifiers() {
    for (source, expected) in [
        (
            "xs = [1]\nr = \"{{most x in xs: x}}\"\nr",
            json!("{{most x in xs: x}}"),
        ),
        (
            "xs = [1, 2]\nr = \"{{(most x in xs: x)}}\"\nr",
            json!("{{(most x in xs: x)}}"),
        ),
        (
            "xs = [1]\nr = '{{(most x in xs: x > 5)}}'\nr",
            json!("{{(most x in xs: x > 5)}}"),
        ),
        (
            "xs = [1]\nq = (most y in xs: y > 0)\nr = '{{(most x in xs: x > 5)}} and {{xs}}'\n[q, r]",
            json!([true, "{{(most x in xs: x > 5)}} and [1]"]),
        ),
        (
            "xs = [1]\nq = (most y in xs: y > 0)\nr = \"{{`${(most x in xs: x)}`}}\"\n[q, r]",
            json!([true, "{{`true`}}"]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn template_interpolations_keep_their_top_level_reading() {
    assert_eq!(
        failure("xs = [1, 2]\nr = `${most x in xs: x > 5}`\nr"),
        "ReferenceError: most is not defined (line 2, column 1)"
    );
    assert_eq!(
        evaluate("most = \"n\"\nxs = [1, 2]\nr = `${most x in xs: x > 5}`\nr"),
        json!("n")
    );
    assert_eq!(
        failure("xs = [1, 2]\nr = f\"{most x in xs: x > 5}\"\nr"),
        "SyntaxError: Unexpected identifier 'x' in f-string expression (line 2, column 13)"
    );
    for (source, expected) in [
        (
            "xs = [4, 6, 7]\nr = `${(most x in xs: x > 5)}`\nr",
            json!("true"),
        ),
        (
            "xs = [1, 2, 3]\nr = f\"{(most x in xs: x > 1)}\"\nr",
            json!("true"),
        ),
        (
            "xs = [1, 2, 3]\nr = \"v ${(most x in xs: x > 1)}\"\nr",
            json!("v true"),
        ),
        (
            "xs = [1, 2, 3]\nr = `${[most x in xs: x > 1, 0]}`\nr",
            json!("true,0"),
        ),
        (
            "xs = [1, 2, 3]\nr = `${!(most x in xs: x > 1)}`\nr",
            json!("false"),
        ),
        (
            "def f(v) => v ? \"yes\" : \"no\"\nxs = [1, 2, 3]\nr = `n ${1 + 1} ${f(most x in xs: x > 1)}`\nr",
            json!("n 2 yes"),
        ),
    ] {
        majority(source, &expected);
    }
}

#[test]
fn the_edge_forms_keep_their_reported_outcomes() {
    for (source, expected) in [
        (
            "xs = [1]\nr = most x in xs:\nr",
            Err("SyntaxError: Unexpected end of line (line 3, column 1)"),
        ),
        (
            "xs = [1]\nr = most x: x\nr",
            Err("ReferenceError: most is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1]\nr = most in xs: 1\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 13)"),
        ),
        (
            "xs = [1]\nr = most x in: x\nr",
            Err("SyntaxError: Unexpected ':' (line 2, column 16)"),
        ),
        (
            "xs = [1]\nr = most x, y in xs: x\nr",
            Err("SyntaxError: Unexpected ',' (line 2, column 13)"),
        ),
        (
            "xs = [1, 2]\nr = most x in xs if x > 1: x\nr",
            Err("ReferenceError: most is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = `${most x in xs: x > 5}`\nr",
            Err("ReferenceError: most is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nr = most x in xs: x > 1\n(why r)[0].rule",
            Ok(json!("r = (most x in xs:x>1)")),
        ),
        (
            "r = most x in [1]: x > 5\nx",
            Err("ReferenceError: x is not defined (line 2, column 1)"),
        ),
        (
            "r = most o in Ghost: o.late\nr",
            Err("ReferenceError: Ghost is not defined (line 1, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nr = most x in xs: x > 1 ? \"a\" : \"\"\nr",
            Ok(json!(true)),
        ),
        (
            "xs = [3]\nr = most 1 in xs: 1\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 15)"),
        ),
        (
            "class Order\nOrder(late=true)\nr = most Order.late\nr",
            Err("ReferenceError: most is not defined (line 3, column 1)"),
        ),
        ("xs = [1, 2, 3]\nmost x in xs: x > 1", Ok(json!(true))),
        (
            "xs = [1, 2]\nr = f\"{most x in xs: x > 5}\"\nr",
            Err(
                "SyntaxError: Unexpected identifier 'x' in f-string expression (line 2, column 13)",
            ),
        ),
        (
            "xs = [1, 2, 3]\nr = most x in xs: x > 1 most\nr",
            Err("ReferenceError: most is not defined (line 2, column 25)"),
        ),
        (
            "xs = [1, 2, 3]\nr = most most x in xs: x > 1\nr",
            Err("ReferenceError: most is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nr = most x in xs: x > 1 is true\nr",
            Err("ReferenceError: is is not defined (line 2, column 25)"),
        ),
        (
            "xs = [1, 2, 3]\ndelete most x in xs: x\nxs",
            Err("SyntaxError: Cannot delete (most x in xs:x) (line 2, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nr = most x in xs: x = 5\n[r, xs]",
            Ok(json!([true, [1, 2, 3]])),
        ),
        (
            "xs = [1, 2, 3]\nmost x in xs: x > 1 = 2",
            Err("SyntaxError: Cannot assign to x>1 (line 2, column 1)"),
        ),
        (
            "[a, b] = [[5, 5, 1], [1, 1, 5]]\nr = [most v in a: v > 2, most v in b: v > 2]\nr",
            Err("SyntaxError: Cannot assign to [a,b] (line 1, column 1)"),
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
            "ok = most v in xs:",
            "SyntaxError: Unexpected end of input (line 1, column 19)",
        ),
        (
            "ok = most v in xs:\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "y = (most z in [1]: z)\nmost x in all Foo:",
            "SyntaxError: Unexpected end of input (line 2, column 19)",
        ),
        (
            "most x in [1]: x\ny = )",
            "SyntaxError: Unexpected ')' (line 2, column 6)",
        ),
        (
            "most x in [1]",
            "ReferenceError: most is not defined (line 1, column 1)",
        ),
        (
            "r = most x in",
            "SyntaxError: Unexpected end of input (line 1, column 14)",
        ),
        (
            "r = (most x in [1]: x",
            "SyntaxError: Expected ')' but found end of input (line 1, column 22)",
        ),
        (
            "at most x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 14)",
        ),
    ] {
        assert_eq!(failure(source), error, "{source}");
    }
    for (source, error) in [
        (
            "xs = [1]\nok = most v in xs:",
            "SyntaxError: Unexpected end of input (line 2, column 19)",
        ),
        (
            "xs = [1]\nok = most v in xs:\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "r = most x in all Foo: )\n",
            "SyntaxError: Unexpected ':' (line 1, column 24)",
        ),
        (
            "r = most x in all Foo: ]\nr",
            "SyntaxError: Unexpected ':' (line 1, column 24)",
        ),
        (
            "class Foo\nr = most x in any Foo: )\n",
            "SyntaxError: Unexpected ':' (line 2, column 24)",
        ),
        (
            "r = most x in all Foo: )",
            "SyntaxError: Unexpected ')' (line 1, column 25)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
        assert_eq!(
            syntax_error(&source.replace("most ", "none ")),
            error,
            "{source}"
        );
    }
}

#[test]
fn malformed_most_quantifiers_report_where_the_parser_stops() {
    for (source, error) in [
        (
            "r = most x in [1]: )",
            "SyntaxError: Unexpected ')' (line 1, column 21)",
        ),
        (
            "y = [most x in [1]: ]",
            "SyntaxError: Unexpected ']' (line 1, column 22)",
        ),
        (
            "f = x -> x\nf(most x in [1]:)",
            "SyntaxError: Unexpected ')' (line 2, column 18)",
        ),
        (
            "most x in [1]: x: 2",
            "SyntaxError: Unexpected ':' (line 1, column 19)",
        ),
        (
            "r = most x in [1]:\n    x > 0",
            "SyntaxError: Unexpected end of line (line 2, column 5)",
        ),
        (
            "if most x in [1]:\n    r = 1",
            "SyntaxError: Unexpected end of line (line 2, column 5)",
        ),
        (
            "r = all t in [1]: most x in [t]:",
            "SyntaxError: Unexpected end of input (line 1, column 33)",
        ),
        (
            "ok = most v in xs:",
            "SyntaxError: Unexpected end of input (line 1, column 19)",
        ),
        (
            "r = (most x in [1]: x",
            "SyntaxError: Expected ')' but found end of input (line 1, column 22)",
        ),
    ] {
        let spelled = source
            .replace("most x", "none x")
            .replace("most v", "none v");
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
        assert_eq!(syntax_error(&spelled), error, "{spelled}");
    }
    assert_eq!(
        failure("xs = [1]\n(most x in xs: x) = 3"),
        "SyntaxError: Cannot assign to (most x in xs:x) (line 2, column 1)"
    );
    assert!(parse("xs = [1]\n(most x in xs: x) = 3").is_ok());
    let counted_header = "most = 0\nxs = [1, 2]\nq = (most y in xs: y > 9)\nif false:\n    r = 1\nelse exactly most x in xs: x > 5: r = 2\n    s = 3\n[q, r]";
    let error = "SyntaxError: Expected ':' but found identifier 'exactly' (line 6, column 6)";
    assert_eq!(syntax_error(counted_header), error);
    assert_eq!(
        syntax_error(&counted_header.replace("q = (most y", "q = (any y")),
        error
    );
    for (source, error) in [
        (
            "r = 0\nif false:\n    r = 1\nelse most x: r = 2\n    s = 3\nr",
            "SyntaxError: Expected ':' but found identifier 'most' (line 4, column 6)",
        ),
        (
            "r = 0\nq = (most y in [1]: y > 9)\nif false:\n    r = 1\nelse most x: r = 2\n    s = 3\nr",
            "SyntaxError: Expected ':' but found identifier 'most' (line 5, column 6)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
}

fn condition_nest(word: &str, depth: usize) -> String {
    format!("{}true", format!("{word} v in xs: ").repeat(depth))
}

fn grouped_nest(word: &str, depth: usize) -> String {
    format!(
        "{}true{}",
        format!("({word} v in xs: ").repeat(depth),
        ")".repeat(depth)
    )
}

fn collection_nest(depth: usize, inner: &str, tail: &str) -> String {
    let mut source = inner.to_string();
    for _ in 0..depth {
        source = format!("most x in ({source}) ? [1] : [2]{tail}");
    }
    source
}

#[test]
fn deep_most_nests_stop_at_the_level_where_none_nests_stop() {
    thread::Builder::new()
        .stack_size(LARGE_STACK)
        .spawn(|| {
            for word in ["most", "none"] {
                assert!(parse(&format!("ok = {}", condition_nest(word, 61))).is_ok());
                assert!(parse(&format!("ok = {}", grouped_nest(word, 30))).is_ok());
            }
            assert_eq!(
                evaluate(&format!(
                    "xs = [1]\nok = {}\nok",
                    condition_nest("most", 40)
                )),
                json!(true)
            );
            assert_eq!(
                evaluate(&format!("xs = [1]\nok = {}\nok", grouped_nest("most", 30))),
                json!(true)
            );
            assert_eq!(
                evaluate(&format!(
                    "r = {}\nr",
                    collection_nest(30, "true", ": x > 0")
                )),
                json!(true)
            );
            let started = Instant::now();
            for depth in [8, 16, 24, 32] {
                let source = format!("r = {}\nr", collection_nest(depth, "1 +", ""));
                assert_eq!(
                    failure(&source),
                    failure(&source.replace("most x", "none x")),
                    "{depth}"
                );
            }
            for depth in [62, 64, 65, 200, 1_000, 10_000] {
                for (most, none, error) in [
                    (
                        condition_nest("most", depth),
                        condition_nest("none", depth),
                        "SyntaxError: Unexpected keyword 'in' (line 1, column 870)",
                    ),
                    (
                        grouped_nest("most", depth),
                        grouped_nest("none", depth),
                        "SyntaxError: Expected ')' but found identifier 'v' (line 1, column 462)",
                    ),
                ] {
                    assert_eq!(syntax_error(&format!("ok = {most}")), error, "{depth}");
                    assert_eq!(syntax_error(&format!("ok = {none}")), error, "{depth}");
                }
                assert_eq!(
                    syntax_error(&format!("ok = {}", condition_nest("any", depth))),
                    "SyntaxError: Expressions are nested too deeply (line 1, column 808)"
                );
                assert_eq!(
                    syntax_error(&format!(
                        "r = {}",
                        collection_nest(depth, "true", ": x > 0")
                    )),
                    "SyntaxError: Expected ')' but found identifier 'x' (line 1, column 21)"
                );
                assert_eq!(
                    parse_expression(&condition_nest("most", depth))
                        .map_err(|error| error.to_string()),
                    Ok(name("most"))
                );
                for word in ["most", "none"] {
                    assert_eq!(
                        parse_expression(&grouped_nest(word, depth))
                            .unwrap_err()
                            .to_string(),
                        "SyntaxError: Expected ')' but found identifier 'v' (line 1, column 472)",
                        "{word} {depth}"
                    );
                }
            }
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "{:?}",
                started.elapsed()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-most-quantifiers-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_read_most_quantifiers() {
    let file = SourceFile::new("file");
    for (template, expected) in [
        (
            "xs = [1, 5, 9]\nbig = most x in ‹xs›: x > 4\nxs = [1, 5]\nbig",
            "false\n",
        ),
        (
            "class Order\na = Order(late=false)\nlate = most o in ‹Order›: o.late\nb = Order(late=true)\nc = Order(late=true)\nlate",
            "true\n",
        ),
    ] {
        let (program, spelled) = spellings(template);
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--json", "--graph"][..],
            &["--check"][..],
        ] {
            let written = file.run(&program, options);
            let accepted = file.run(&spelled, options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, accepted.stdout, "{options:?}");
        }
        assert_eq!(
            String::from_utf8(file.run(&program, &["--json"]).stdout).unwrap(),
            expected
        );
        assert!(file.run(&program, &["--check"]).stdout.is_empty());
    }
    let graph = String::from_utf8(
        file.run(
            "class Order\na = Order(late=false)\nlate = most o in Order: o.late\nb = Order(late=true)\nlate",
            &["--graph"],
        )
        .stdout,
    )
    .unwrap();
    assert!(
        graph.contains("  late [variable]\n    reads    $Order, a.late, b.late\n"),
        "{graph}"
    );
    let standing = String::from_utf8(
        file.run(
            "xs = [1, 2, 3]\nif most v in xs: v > 1:\n    state = \"most\"\nstate",
            &["--graph"],
        )
        .stdout,
    )
    .unwrap();
    assert!(
        standing.contains("  if((most v in xs:v>1)) [if]\n    reads    xs\n"),
        "{standing}"
    );
    let selection = "a = 1\nb = a + 2\nc = b * 2\nr = most s in ‹why c›: s.holds > 0\nr";
    let (program, spelled) = spellings(selection);
    let renumbered = |output: Output| {
        let text = String::from_utf8(output.stdout).unwrap();
        let mut normalized = String::new();
        let mut rest = text.as_str();
        while let Some(start) = rest.find("obj:") {
            normalized.push_str(&rest[..start + 4]);
            rest =
                rest[start + 4..].trim_start_matches(|character: char| character.is_ascii_digit());
            normalized.push('#');
        }
        normalized.push_str(rest);
        normalized
    };
    let written = file.run(&program, &["--graph"]);
    let accepted = file.run(&spelled, &["--graph"]);
    assert_ne!(written.stdout, accepted.stdout);
    assert_eq!(renumbered(written), renumbered(accepted));
    for (failing, error) in [
        (
            "ok = most v in [1]:\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)\n",
        ),
        (
            "r = most x in 5: x\n",
            "TypeError: 5 is not a collection (line 1, column 1)\n",
        ),
    ] {
        let failed = file.run(failing, &["--json"]);
        assert!(!failed.status.success(), "{failed:?}");
        assert_eq!(String::from_utf8(failed.stderr).unwrap(), error);
    }
    let checked = file.run("ok = most v in [1]:\n", &["--check"]);
    assert!(!checked.status.success(), "{checked:?}");
    assert_eq!(
        String::from_utf8(checked.stderr).unwrap(),
        "SyntaxError: Unexpected end of line (line 2, column 1)\n"
    );
    assert!(
        file.run("r = most x in 5: x\n", &["--check"])
            .status
            .success()
    );
    let session = "xs = [1, 2, 3]\nok = most x in ‹xs›: x > 1\nok\nxs.push(0)\nok\nif most x in ‹xs›: x > 0\n    state = \"most\"\n\nstate\nif false\n    state = \"never\"\nelse most x in ‹xs›: x < 3\n    state = \"small\"\n\nstate\nif exactly 1 y in [1]: most x in ‹xs›: x >= 1\n    state = \"counted\"\n\nstate\nmost x in xs: )\nok\n.exit\n";
    let (session, accepted_session) = spellings(session);
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[1.0,2.0,3.0]\ntrue\ntrue\n4.0\nfalse\n\"most\"\n\"most\"\n\"small\"\n\"small\"\n\"counted\"\n\"counted\"\nfalse\n"
            } else {
                "1,2,3\ntrue\ntrue\n4\nfalse\nmost\nmost\nsmall\nsmall\ncounted\ncounted\nfalse\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Unexpected ')' (line 1, column 15)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn repl_headers_keep_their_accepted_buffering() {
    for (session, plain, json) in [
        (
            "most = 0\nxs = [1, 2]\nif exactly most x in xs: x > 5\n    r = 1\n\nr\n.exit\n",
            "0\n1,2\n1\n1\n",
            "0.0\n[1.0,2.0]\n1.0\n1.0\n",
        ),
        (
            "xs = [1, 2, 3]\nr = 0\nif at most 1 x in xs: x > 2\n    r = 1\n\nr\nmost = 2\nif at most most x in xs: x > 1\n    r = 2\n\nr\nn = 1\nif false\n    r = 3\nelse at most n x in xs: x > 2\n    r = 4\n\nr\n.exit\n",
            "1,2,3\n0\n1\n1\n2\n2\n2\n1\n4\n4\n",
            "[1.0,2.0,3.0]\n0.0\n1.0\n1.0\n2.0\n2.0\n2.0\n1.0\n4.0\n4.0\n",
        ),
        (
            "a = {}\na.in = {}\na.in.most = 0\nxs = [1, 2]\nr = 0\nif exactly a.in.most x in xs: x > 0\n    r = 1\n\nr\n.exit\n",
            "{}\n{}\n0\n1,2\n0\nnull\n0\n",
            "{}\n{}\n0.0\n[1.0,2.0]\n0.0\nnull\n0.0\n",
        ),
    ] {
        for options in [&["--plain"][..], &["--plain", "--json"][..]] {
            for newline in ["\n", "\r\n"] {
                let output = repl(&session.replace('\n', newline), options);
                assert!(output.status.success(), "{options:?} {output:?}");
                assert!(output.stderr.is_empty(), "{options:?} {output:?}");
                let stdout = String::from_utf8(output.stdout).unwrap();
                let expected = if options.contains(&"--json") {
                    json
                } else {
                    plain
                };
                assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            }
        }
    }
    let colon_less = "xs = [1, 2, 3]\nr = 0\nif most x in xs\n    r = 1\n\nr\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&colon_less.replace('\n', newline), options);
            let none = repl(
                &colon_less
                    .replace("most x", "none x")
                    .replace('\n', newline),
                options,
            );
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, none.stdout, "{options:?}");
            assert_eq!(output.stderr, none.stderr, "{options:?}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Expected ':' but found identifier 'x' (line 1, column 9)\n",
                "{options:?}"
            );
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[1.0,2.0,3.0]\n0.0\n1.0\n1.0\n"
            } else {
                "1,2,3\n0\n1\n1\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
        }
    }
    for (session, error, plain, json) in [
        (
            "xs = [1, 2, 3]\nr = 0\nif at most x in xs: x > 0\n    r = 1\n\nr\n.exit\n",
            "SyntaxError: Expected ':' but found identifier 'most' (line 1, column 7)\n",
            "1,2,3\n0\n1\n1\n",
            "[1.0,2.0,3.0]\n0.0\n1.0\n1.0\n",
        ),
        (
            "xs = [1, 2, 3]\nr = 0\nif at none x in xs: x > 5\n    r = 1\n\nr\n.exit\n",
            "SyntaxError: Expected ':' but found identifier 'none' (line 1, column 7)\n",
            "1,2,3\n0\n0\n",
            "[1.0,2.0,3.0]\n0.0\n0.0\n",
        ),
    ] {
        for options in [&["--plain"][..], &["--plain", "--json"][..]] {
            for newline in ["\n", "\r\n"] {
                let output = repl(&session.replace('\n', newline), options);
                assert!(output.status.success(), "{options:?} {output:?}");
                assert_eq!(
                    String::from_utf8(output.stderr).unwrap(),
                    error,
                    "{options:?}"
                );
                let stdout = String::from_utf8(output.stdout).unwrap();
                let expected = if options.contains(&"--json") {
                    json
                } else {
                    plain
                };
                assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            }
        }
    }
}

#[test]
fn header_scans_keep_a_count_that_ends_with_most_after_a_member_named_in() {
    let setup = "a = {}\na.in = {}\na.in.most = 0\nxs = [1, 2]\nq = (most y in xs: y > 9)\n";
    let suite = format!(
        "{setup}if false:\n    r = 1\nelse exactly a.in.most x in xs: x > 5: r = 2\n    s = 3\n[q, r]"
    );
    let error = "SyntaxError: Expected ':' but found identifier 'exactly' (line 8, column 6)";
    assert_eq!(syntax_error(&suite), error);
    assert_eq!(syntax_error(&suite.replace("most y", "any y")), error);
    let session = "a = {}\na.in = {}\na.in.most = 0\nxs = [1, 2]\ns = 0\nif exactly a.in.most x in xs: most y in ‹xs›: y > x\n    s = 2\n\ns\n.exit\n";
    let (session, accepted_session) = spellings(session);
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "{}\n{}\n0.0\n[1.0,2.0]\n0.0\n2.0\n2.0\n"
            } else {
                "{}\n{}\n0\n1,2\n0\n2\n2\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.202.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-202-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(writes_majority(&record.code), "{}", record.id);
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
    let program = parse_program("r = most x in [1]: x").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: expression("(most x in [1]: x)"),
        }]
    );
    assert_eq!(
        expression("(most x in [1, 2]: x) && true"),
        Expr::Logical {
            operator: LogicalOp::And,
            left: Box::new(quantified(
                Quantifier::Most,
                "x",
                Expr::List(vec![number(1.0), number(2.0)]),
                name("x")
            )),
            right: Box::new(Expr::Bool(true)),
        }
    );
    assert_eq!(
        expression("(most x in xs: x && true)"),
        quantified(Quantifier::Most, "x", name("xs"), expression("x && true"))
    );
    assert_eq!(
        expression("[most x in xs: x, none y in ys: y, the z in zs: z]"),
        Expr::List(vec![
            quantified(Quantifier::Most, "x", name("xs"), name("x")),
            quantified(Quantifier::None, "y", name("ys"), name("y")),
            quantified(Quantifier::The, "z", name("zs"), name("z")),
        ])
    );
}

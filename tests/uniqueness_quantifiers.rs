mod common;

use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token, tokenize};
use nucleoid::lang::ast::{
    BinaryOp, Expr, LogicalOp, Quantifier, Stmt, parse, parse_expression, parse_program,
};
use nucleoid::{Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid states that exactly one member meets a condition with one",
    "Nucleoid reads a function parameter in place in a one quantifier and nests one under all",
    "Nucleoid marks objects with one in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str =
    "Nucleoid states that every team has exactly one lead with nested one quantifiers";
const FEATURES_TITLE: &str = "Uniqueness quantifiers keep one shipping address on every order";
const EXAMPLES_TITLE: &str = "Uniqueness quantifiers keep exactly one goalkeeper on the pitch";

struct Counterpart {
    title: &'static str,
    lines: &'static [(&'static str, &'static str)],
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        lines: &[
            ("top = one v in xs: v > 6", "top = exactly 1 v in xs: v > 6"),
            (
                "lit = one l in Lamp: l.on",
                "lit = exactly 1 l in Lamp: l.on",
            ),
        ],
        before: 116,
        after: 114,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        lines: &[
            (
                "def sole limit => one o in Order: o.total > limit",
                "def sole limit => exactly 1 o in Order: o.total > limit",
            ),
            (
                "served = all c in Customer: one o in Order: o.customer == c",
                "served = all c in Customer: the o in Order: o.customer == c",
            ),
        ],
        before: 164,
        after: 163,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        lines: &[
            (
                "$Object.unique = one o in Object: o.color == $Object.color",
                "$Object.unique = exactly 1 o in Object: o.color == $Object.color",
            ),
            (
                "odd = one o in Object: o.unique",
                "odd = exactly 1 o in Object: o.unique",
            ),
        ],
        before: 175,
        after: 173,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        lines: &[
            (
                "staffed = all t in Team: one w in Worker: w.team == t && w.lead",
                "staffed = all t in Team: the w in Worker: w.team == t && w.lead",
            ),
            (
                "solo = one w in Worker: w.lead",
                "solo = exactly 1 w in Worker: w.lead",
            ),
        ],
        before: 132,
        after: 131,
    },
    Counterpart {
        title: FEATURES_TITLE,
        lines: &[(
            "$Order.ships = one d in Address: d.order == $Order",
            "$Order.ships = exactly 1 d in Address: d.order == $Order",
        )],
        before: 108,
        after: 107,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        lines: &[(
            "ready = one p in Player: p.keeper && p.on",
            "ready = exactly 1 p in Player: p.keeper && p.on",
        )],
        before: 78,
        after: 77,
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

fn documents() -> [(&'static str, Vec<common::Case>); 5] {
    [
        ("spec", common::cases(include_str!("../nucleoid.spec.md"))),
        ("reference", common::cases(include_str!("reference.md"))),
        (
            "readme",
            common::snippets(include_str!("../README.md"), "README.md"),
        ),
        (
            "features",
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
        .chain([REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE])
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

fn opens_one(window: &[Spanned]) -> bool {
    matches!(
        window,
        [word, binder, keyword, ..]
            if word.token == Token::Identifier("one".to_string())
                && matches!(binder.token, Token::Identifier(_))
                && keyword.token == Token::Keyword(Keyword::In)
    )
}

fn one_prefixes(source: &str) -> usize {
    let tokens = spanned(source);
    let mut found = 0;
    for (index, token) in tokens.iter().enumerate() {
        if opens_one(&tokens[index..]) {
            found += 1;
        }
        if let Token::Template(raw) = &token.token {
            for interpolation in interpolations(raw) {
                found += one_prefixes(interpolation);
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

fn one_nodes(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("Quantified { quantifier: One,")
        .count()
}

fn writes_one(source: &str) -> bool {
    one_nodes(source) > 0
}

fn reworded(text: &str) -> String {
    text.replace("(one ", "(exactly 1 ")
}

fn renamed(text: &str) -> String {
    text.replace("won", "one")
}

fn spelled(source: &str) -> String {
    let mut spelled = String::with_capacity(source.len() + 16);
    let mut rest = source;
    while let Some(index) = rest.find("one ") {
        let (before, after) = rest.split_at(index);
        spelled.push_str(before);
        let starts = !before
            .chars()
            .next_back()
            .is_some_and(|character| character.is_alphanumeric() || "_.$".contains(character));
        let binder: String = after[4..]
            .chars()
            .take_while(|character| character.is_alphanumeric() || *character == '_')
            .collect();
        let opens = starts && !binder.is_empty() && after[4 + binder.len()..].starts_with(" in ");
        spelled.push_str(if opens { "exactly 1 " } else { "one " });
        rest = &after[4..];
    }
    spelled.push_str(rest);
    spelled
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

fn syntax_error(source: &str) -> String {
    parse(source)
        .expect_err("the program does not parse")
        .to_string()
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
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

fn written_and_spelled(template: &str) -> (String, String) {
    let written = template.replace("ONE", "one");
    let spelled = template.replace("ONE", "exactly 1");
    assert!(writes_one(&written), "{written}");
    assert!(!writes_one(&spelled), "{spelled}");
    (written, spelled)
}

fn same_run(template: &str) -> Result<serde_json::Value, String> {
    let (written, spelled) = written_and_spelled(template);
    let result = outcome(&written);
    assert_eq!(
        reworded(&format!("{result:?}")),
        format!("{:?}", outcome(&spelled)),
        "{written}"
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

fn accepted_reading(source: &str) {
    let control = source.replace("one", "won");
    assert!(!control.contains("one"), "{source}");
    let tokens = tokenize(source).map(|tokens| format!("{tokens:?}"));
    let control_tokens = tokenize(&control).map(|tokens| renamed(&format!("{tokens:?}")));
    assert_eq!(
        tokens.map_err(|error| error.to_string()),
        control_tokens.map_err(|error| renamed(&error.to_string())),
        "{source}"
    );
    let parsed = parse(source).map(|statements| format!("{statements:?}"));
    let control_parsed = parse(&control).map(|statements| renamed(&format!("{statements:?}")));
    assert_eq!(
        parsed.map_err(|error| error.to_string()),
        control_parsed.map_err(|error| renamed(&error.to_string())),
        "{source}"
    );
    assert_eq!(
        format!("{:?}", outcome(source)),
        renamed(&format!("{:?}", outcome(&control))),
        "{source}"
    );
    let expression = parse_expression(source).map(|expression| format!("{expression:?}"));
    let control_expression =
        parse_expression(&control).map(|expression| renamed(&format!("{expression:?}")));
    assert_eq!(
        expression.map_err(|error| error.to_string()),
        control_expression.map_err(|error| renamed(&error.to_string())),
        "{source}"
    );
}

#[test]
fn only_the_new_cases_write_uniqueness_quantifiers_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_one(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        assert_eq!(
            one_nodes(&case.source),
            one_prefixes(&case.source),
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
    assert_eq!(written, 6);
    assert_eq!(assertions, 19);
    assert_eq!(cases, 1832);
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
        let mut spelling = case.source.clone();
        for (line, accepted) in counterpart.lines {
            assert_eq!(case.source.matches(line).count(), 1, "{line}");
            spelling = spelling.replace(line, accepted);
        }
        assert!(!writes_one(&spelling), "{}", counterpart.title);
        assert_eq!(
            one_nodes(&case.source),
            counterpart.lines.len(),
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
            lexer_tokens(&spelling),
            counterpart.before,
            "{}",
            counterpart.title
        );
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            common::assertions::protected_assertions(&tree(&spelling)),
            assertions,
            "{}",
            counterpart.title
        );
        let accepted = common::Case {
            title: case.title.clone(),
            source: spelling,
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
fn the_new_cases_stand_right_after_the_none_quantifier_cases() {
    let [(_, spec), (_, reference), _, (_, features), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid marks objects with none in class level rules and rolls back a failed statement",
            "Nucleoid transposes the rows of a grid into live columns with transpose",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid states that no open team lacks a lead with nested none quantifiers",
            "Nucleoid turns a grid a quarter clockwise with reverse and transpose",
        ),
        (
            &features,
            &[FEATURES_TITLE][..],
            "None quantifiers keep recalled products off the shelf",
            "Transposition keeps the months of a sales table live",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "None quantifiers keep the rooms without a loud guest",
            "Transposition drops the empty columns of a sprite",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} is in its document"))
        };
        let first = position(previous) + 1;
        for (offset, title) in own.iter().enumerate() {
            assert_eq!(position(title), first + offset, "{title}");
        }
        assert_eq!(position(following), first + own.len(), "{following}");
    }
}

#[test]
fn the_documents_state_uniqueness_quantifiers_once() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Uniqueness quantifiers\n\n```\n")
        .expect("the language reference documents uniqueness quantifiers");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("false"));
    for line in [
        "[NUC 245](nuc-0245.md)",
        "one name in collection: condition     true when the condition holds for exactly one member (NUC 245)",
        "[uniqueness quantifiers](../nucleoid.spec.md#uniqueness-quantifiers)",
        "`if one v in xs: v > 6:`",
        "`if (one v in xs: v > 6)`",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let none = reference.find("\n### None quantifiers\n").unwrap();
    let one = reference.find("\n### Uniqueness quantifiers\n").unwrap();
    let the = reference.find("\n### Definite descriptions\n").unwrap();
    assert!(none < one && one < the);
    let none_row = reference
        .find("\nnone name in collection: condition ")
        .unwrap();
    let one_row = reference
        .find("\none name in collection: condition ")
        .unwrap();
    let the_row = reference
        .find("\nthe name in collection: condition ")
        .unwrap();
    assert!(none_row < one_row && one_row < the_row);
    assert!(include_str!("../FEATURES.md").contains("[NUC 245](docs/nuc-0245.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 245](nuc-0245.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let none = specification.find("\n## None quantifiers\n").unwrap();
    let definite = specification.find("\n## Definite descriptions\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## Uniqueness quantifiers\n")
        .expect("the specification states uniqueness quantifiers");
    assert!(none < before.len() && before.len() < definite);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for line in [
        "`tests/uniqueness_quantifiers.rs`",
        "[NUC 245](docs/nuc-0245.md)",
        "`if one v in xs: v > 6:`",
        "`if (one v in xs: v > 6)`",
    ] {
        assert!(contract.contains(line), "{line}");
    }
    assert!(!contract.contains("```"));
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    for line in [
        "uniquenessQuantifier\n    ::= 'one' name IN clauseExpression COLON expression ",
        "      | noneQuantifier\n      | uniquenessQuantifier ",
        "'{{(one x in xs: x)}}' (NUC 245)",
        " * one n in s: c            -> Expr::Quantified with Quantifier::One, in the\n",
    ] {
        assert!(grammar.contains(line), "{line}");
    }
}

#[test]
fn one_builds_one_quantified_node_that_renders_grouped() {
    let expected = quantified(
        Quantifier::One,
        "v",
        name("xs"),
        binary(BinaryOp::Greater, name("v"), number(0.0)),
    );
    assert_eq!(expression("(one v in xs: v > 0)"), expected);
    assert_eq!(expression("(one v in xs:v>0)"), expected);
    assert_eq!(expected.to_string(), "(one v in xs:v>0)");
    assert_eq!(Quantifier::One.as_str(), "one");
    for (source, canonical) in [
        ("ok = one v in xs: v > 0", "ok=(one v in xs:v>0)"),
        (
            "ok = one o in Order: o.late && o.paid",
            "ok=(one o in Order:o.late&&o.paid)",
        ),
        (
            "ok = one t in Team: t.open && one w in Worker: w.team == t",
            "ok=(one t in Team:t.open&&(one w in Worker:w.team==t))",
        ),
        (
            "ok = all t in Team: one w in Worker: w.team == t",
            "ok=(all t in Team:(one w in Worker:w.team==t))",
        ),
        (
            "ok = one s in why c |> stated: s.holds < 0",
            "ok=(one s in c|>why|>stated:s.holds<0)",
        ),
        (
            "ok = (one v in xs: v > 0) ? 1 : 2",
            "ok=((one v in xs:v>0)?1:2)",
        ),
        ("ok = !(one v in xs: v)", "ok=!(one v in xs:v)"),
    ] {
        let statements = tree(source);
        assert_eq!(generate_all(&statements), canonical, "{source}");
        assert_eq!(tree(canonical), statements, "{source}");
        let counterpart = spelled(source);
        assert_eq!(
            reworded(&generate_all(&statements)),
            generate_all(&tree(&counterpart)),
            "{source}"
        );
    }
    for window in ["one x in xs", "one one in xs", "one Order in xs"] {
        let tokens = spanned(window);
        assert_eq!(
            Quantifier::starting(&tokens[0].token, &tokens[1].token, &tokens[2].token),
            None,
            "{window}"
        );
    }
}

#[test]
fn one_is_exactly_one_for_every_member_kind_and_collection() {
    for (template, expected) in [
        ("xs = [1, 5, 2, 7]\nONE v in xs: v > 6", json!(true)),
        ("xs = [1, 5, 2, 7]\nONE v in xs: v > 4", json!(false)),
        ("xs = [1, 5, 2, 7]\nONE v in xs: v > 9", json!(false)),
        ("xs = [1, 5, 2, 7]\nONE v in xs: v > 0", json!(false)),
        ("ONE v in []: v", json!(false)),
        ("ONE v in [\"a\", \"\", \"b\"]: v == \"b\"", json!(true)),
        ("ONE v in [\"a\", \"\", \"b\"]: v", json!(false)),
        ("ONE v in [true, false, false]: v", json!(true)),
        ("ONE v in [null, 0, \"\", false]: v", json!(false)),
        ("ONE v in [null, 0, \"x\"]: v", json!(true)),
        ("ONE v in [null, 1]: v == null", json!(true)),
        ("ONE o in [{k: 1}, {k: 2}]: o.k > 1", json!(true)),
        ("ONE o in [{k: 1}, {}]: o.k", json!(true)),
        ("class C\nONE c in C: c.k", json!(false)),
        ("class C\nC(k=1)\nONE c in C: c.k", json!(true)),
        ("class C\nC(k=1)\nC(k=2)\nONE c in C: c.k", json!(false)),
        ("class C\nC(k=1)\nC(k=0)\nONE c in C: c.k", json!(true)),
        (
            "class C\nC(k=1)\ncs = C\nONE c in cs: c.k == 1",
            json!(true),
        ),
        ("a = 1\nb = a + 2\nONE s in why b: s.holds > 2", json!(true)),
        (
            "a = 1\nb = a + 2\nONE s in b |> why |> stated: s.holds > 0",
            json!(true),
        ),
        (
            "xs = [1, 7]\nONE x in xs: x > 1 ? \"a\" : \"\"",
            json!(true),
        ),
        (
            "x = 9\nxs = [1, 7]\nr = ONE x in xs: x > 5\n[r, x]",
            json!([true, 9]),
        ),
        (
            "xs = [1, 7]\nr = ONE v in xs: v > 6 && false\nr",
            json!(false),
        ),
        (
            "xs = [1, 7]\nr = (ONE v in xs: v > 6) && true\nr",
            json!(true),
        ),
    ] {
        assert_eq!(same_run(template), Ok(expected), "{template}");
    }
    for template in [
        "xs = null\nr = ONE x in xs: x\nr",
        "r = ONE x in undefined: x\nr",
        "o = {}\nr = ONE x in o.missing: x\nr",
    ] {
        assert_eq!(
            same_run(template),
            Ok(serde_json::Value::Null),
            "{template}"
        );
    }
    assert_eq!(
        same_run("xs = null\n[ONE x in xs: x]"),
        Ok(json!([null])),
        "an undefined item"
    );
    for template in [
        "r = ONE x in 5: x",
        "r = ONE x in \"ab\": x",
        "o = {a: 1}\nr = ONE x in o: x",
        "r = ONE o in Ghost: o.late",
        "r = ONE x in [1, \"a\"]: x.foo()",
        "r = ONE x in [1]: missing",
        "r = ONE x in [1]: x > 5\nx",
        "r = ONE x in [2, 1]: x == 2 || x.foo()",
    ] {
        assert!(same_run(template).is_err(), "{template}");
    }
    assert_eq!(
        same_run("r = ONE x in 5: x"),
        Err("TypeError: 5 is not a collection (line 1, column 1)".to_string())
    );
    let log = "log = []\ndef note(x):\n    log.push(x)\n    return x > 1\n";
    for (collection, expected) in [
        ("[1, 2, 3]", json!([false, [1, 2, 3]])),
        ("[0, 1, 5]", json!([true, [0, 1, 5]])),
        ("[3, 0, 1]", json!([true, [3, 0, 1]])),
    ] {
        let template = format!("{log}r = ONE x in {collection}: note(x)\n[r, log]");
        assert_eq!(same_run(&template), Ok(expected), "{template}");
    }
    for template in [
        "xs = [1, 2, 3, 4, 5, 6, 7, 8, 9]\nr = ONE x in xs: x > 3",
        "xs = [1, 2, 3, 4, 5, 6, 7, 8, 9]\nr = ONE x in xs: x > 8",
        "xs = []\nr = ONE x in xs: x",
        "xs = null\nr = ONE x in xs: x",
        "class Seat\nSeat(n=1)\nSeat(n=2)\nSeat(n=3)\nr = ONE s in Seat: s.n > 2\nSeat(n=4)\nr",
        "A = [[1], [2, 3]]\nr = all a in A: ONE b in a: b > 1",
    ] {
        let (written, spelled) = written_and_spelled(template);
        assert_eq!(steps(&written), steps(&spelled), "{template}");
    }
}

#[test]
fn one_reads_depends_and_stays_live_as_exactly_one() {
    let setup = "class Order\na = Order(late=false)\nb = Order(late=true)\nc = Order(late=false)\nxs = [1, 5, 2]\n";
    let declarations = "single = ONE o in Order: o.late\nsmall = ONE x in xs: x > 4";
    let mut written = Runtime::new();
    let mut spelling = Runtime::new();
    let (one, exactly) = written_and_spelled(&format!("{setup}{declarations}"));
    assert_eq!(
        outcome_in(&mut written, &one),
        outcome_in(&mut spelling, &exactly)
    );
    for step in [
        "[single, small]",
        "b.late = false",
        "[single, small]",
        "c.late = true",
        "[single, small]",
        "xs = [1, 7, 9]",
        "[single, small]",
        "xs.pop()",
        "[single, small]",
        "Order(late=true)",
        "[single, small]",
        "why single",
        "why small",
        "affects xs",
        "affects c.late",
    ] {
        assert_eq!(
            reworded(&format!("{:?}", outcome_in(&mut written, step))),
            format!("{:?}", outcome_in(&mut spelling, step)),
            "{step}"
        );
        for name in ["single", "small"] {
            let key = NodeKey::variable(name);
            assert_eq!(
                dependency_set(&written, &key),
                dependency_set(&spelling, &key),
                "{name} after {step}"
            );
        }
    }
    assert_eq!(
        outcome_in(&mut written, "[single, small]"),
        Ok(json!([false, true]))
    );
    let why = outcome_in(&mut written, "why small").unwrap();
    assert_eq!(why[0]["rule"], json!("small = (one x in xs:x>4)"));
}

#[test]
fn conditions_read_binders_parameters_this_and_class_level_instances() {
    for (template, expected) in [
        (
            "A = [[1], [2, 3]]\nONE a in A: ONE b in a: b > 1",
            json!(false),
        ),
        (
            "A = [[1], [2, 0]]\nONE a in A: ONE b in a: b > 1",
            json!(true),
        ),
        (
            "xs = [1, 2]\nys = [2, 3]\nall x in xs: ONE y in ys: y == x + 1",
            json!(true),
        ),
        (
            "xs = [1, 2]\nys = [2, 3]\nany x in xs: ONE y in ys: y < x",
            json!(false),
        ),
        (
            "xs = [1, 2]\nnone x in xs: ONE y in xs: y > x",
            json!(false),
        ),
        (
            "xs = [1, 2]\nexactly 1 x in xs: ONE y in xs: y > x",
            json!(true),
        ),
        ("xs = [1, 2]\nONE x in xs: the y in xs: y > x", json!(true)),
        (
            "xs = [1, 2, 3]\nONE x in xs: most y in xs: y > x",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nONE x in xs: (count y in xs: y > x) == 2",
            json!(true),
        ),
        (
            "def sole(xs, cap) => ONE x in xs: x > cap\n[sole([1, 5], 2), sole([3, 4], 2)]",
            json!([true, false]),
        ),
        (
            "class Box(limit):\n    this.limit = limit\n    def sole(xs) => ONE x in xs: x > this.limit\nb = Box(3)\n[b.sole([1, 5]), b.sole([5, 6])]",
            json!([true, false]),
        ),
        (
            "class Box(limit):\n    self.limit = limit\n    def sole(xs) => ONE x in xs: x > self.limit\nb = Box(3)\n[b.sole([1, 5]), b.sole([5, 6])]",
            json!([true, false]),
        ),
        (
            "groups = [[1, 2], [5]]\ngroups.map(g -> ONE v in g: v > g.length)",
            json!([false, true]),
        ),
        (
            "rows = [[1, 9], [9, 9]]\nrows.filter(r -> ONE v in r: v == 9)",
            json!([[1, 9]]),
        ),
        (
            "xs = [1, 7]\nf = () => ONE v in xs: v > 6\nf()",
            json!(true),
        ),
        (
            "xs = [1, 7]\ndef g():\n    return ONE v in xs: v > 6\ng()",
            json!(true),
        ),
        (
            "xs = [1, 7]\nr = [x for x in xs if ONE v in xs: v > x]\nr",
            json!([1]),
        ),
    ] {
        assert_eq!(same_run(template), Ok(expected), "{template}");
    }
    for (template, expected) in [
        (
            "class Shape\na = Shape(shown=true, size=2)\nb = Shape(shown=false, size=9)\n$Shape.biggest = ONE other in Shape: other.shown && other.size >= $Shape.size\nc = Shape(shown=true, size=5)\n[a.biggest, b.biggest, c.biggest]",
            json!([false, false, true]),
        ),
        (
            "class S\na = S(size=2)\nif ONE o in S: o.size >= $S.size:\n    $S.top = true\nt = a.top\nb = S(size=5)\n[t, a.top, b.top]",
            json!([true, true, true]),
        ),
        (
            "class S\na = S(size=2)\n$S.top = ONE o in S: o.size >= $S.size\nt = a.top\nb = S(size=5)\n[t, a.top, b.top]",
            json!([false, false, true]),
        ),
    ] {
        assert_eq!(same_run(template), Ok(expected), "{template}");
    }
    for rule in [
        "$C.p = ONE x in C: x.k == missing",
        "$C.p = ONE x in missing: x",
        "$C.p = ONE x in C: x.p",
        "$C.p = ONE x in C: x.k == $C.p",
    ] {
        for population in ["", "C(k=1)\n"] {
            let template = format!("class C\n{population}{rule}");
            let _: Result<serde_json::Value, String> = same_run(&template);
        }
    }
    assert!(same_run("r = ONE x in [1]: x\nx").is_err());
    assert_eq!(
        same_run("x = 7\nr = ONE x in [1, 2]: x > 1\n[r, x]"),
        Ok(json!([true, 7]))
    );
    let _: Result<serde_json::Value, String> =
        same_run("xs = [1]\nf = v -> v > x\nr = ONE x in xs: f(x)\nr");
}

#[test]
fn uniqueness_quantifiers_roll_back_failed_statements() {
    let program = "class Badge\na = Badge(admin=true)\nb = Badge(admin=false)\nsolo = ONE x in Badge: x.admin\ntry: b.admin = true; assert(solo, false); throw 1 catch: assert(error, 1)\n[solo, b.admin]";
    assert_eq!(same_run(program), Ok(json!([true, false])));
    let standing = "xs = [{f: () => true}]\nr = ONE v in xs: v.f()\n";
    let (written, spelling) = written_and_spelled(standing);
    let mut one = Runtime::new();
    let mut exactly = Runtime::new();
    assert_eq!(
        outcome_in(&mut one, &written),
        outcome_in(&mut exactly, &spelling)
    );
    for step in [
        "r",
        "xs.push(1)",
        "[r, xs.length]",
        "xs.push({f: () => false})",
        "[r, xs.length]",
    ] {
        assert_eq!(
            reworded(&format!("{:?}", outcome_in(&mut one, step))),
            format!("{:?}", outcome_in(&mut exactly, step)),
            "{step}"
        );
    }
    assert!(outcome_in(&mut one, "xs.push(1)").is_err());
    assert_eq!(outcome_in(&mut one, "[r, xs.length]"), Ok(json!([true, 2])));
}

#[test]
fn uniqueness_quantifiers_stand_wherever_quantifiers_stand() {
    for (template, expected) in [
        ("xs = [1, 7]\nr = ONE v in xs: v > 6\nr", json!(true)),
        (
            "xs = [1, 7]\nassert: ONE v in xs: v > 6, true\n\"ok\"",
            json!("ok"),
        ),
        (
            "xs = [1, 7]\nassert(ONE v in xs: v > 6, true)\n\"ok\"",
            json!("ok"),
        ),
        (
            "xs = [1, 7]\n[ONE v in xs: v > 6, ONE v in xs: v > 0]",
            json!([true, false]),
        ),
        ("xs = [1, 7]\nr = {k: ONE v in xs: v > 6}\nr.k", json!(true)),
        (
            "xs = [1, 7]\nr = [0, 1][ONE v in xs: v > 6 ? 1 : 0]\nr",
            json!(1),
        ),
        (
            "xs = [1, 5, 2, 7]\nxs[ONE v in xs: v > 6 ? 1 : 0 : 3]",
            json!([5, 2]),
        ),
        (
            "xs = [1, 7]\nr = (ONE v in xs: v > 6) ? \"a\" : \"b\"\nr",
            json!("a"),
        ),
        (
            "xs = [1, 7]\nr = ONE v in xs: v > 6 ? \"a\" : \"\"\nr",
            json!(true),
        ),
        ("xs = [1, 7]\nString(ONE v in xs: v > 6)", json!("true")),
        ("xs = [1, 7]\nr = !(ONE v in xs: v > 6)\nr", json!(false)),
        ("xs = [1, 7]\nr = (ONE v in xs:\n    v > 6)\nr", json!(true)),
        (
            "xs = [1, 7]\nif ONE v in xs: v > 6:\n    r = 1\nelse:\n    r = 2\nr",
            json!(1),
        ),
        ("xs = [1, 7]\nif ONE v in xs: v > 6\n    r = 1\nr", json!(1)),
        (
            "xs = [1, 7]\nif (ONE v in xs: v > 6)\n    r = 1\nr",
            json!(1),
        ),
        ("xs = [1, 7]\nif ONE v in xs: v > 6: r = 1\nr", json!(1)),
        (
            "xs = [1, 7]\nif false:\n    r = 1\nelse if ONE v in xs: v > 6\n    r = 2\nr",
            json!(2),
        ),
        (
            "xs = [1, 7]\nif false:\n    r = 1\nelse ONE v in xs: v > 6\n    r = 2\nr",
            json!(2),
        ),
        (
            "xs = [1, 7]\nif false:\n    r = 1\nelif ONE v in xs: v > 6:\n    r = 2\nr",
            json!(2),
        ),
        (
            "xs = [1, 5, 2, 7]\nn = 5\nwhile ONE v in xs: v > n:\n    n = n + 1\nn",
            json!(7),
        ),
        ("xs = [1, 7]\n`${(ONE v in xs: v > 6)}`", json!("true")),
        ("xs = [1, 7]\n\"${(ONE v in xs: v > 6)}\"", json!("true")),
        ("xs = [1, 7]\nf\"{(ONE v in xs: v > 6)}\"", json!("true")),
        (
            "xs = [1, 7]\nr = ONE v in xs: v > 6\ns = `${r}`\ns",
            json!("true"),
        ),
        ("one = 1\nxs = [1, 7]\nONE v in xs: v > one", json!(true)),
        ("xs = [1, 2]\nr = ONE one in xs: one > 1\nr", json!(true)),
        (
            "class Foo\nFoo(c=true)\nxs = [1, 7]\nr = ONE v in xs: v > 6\ns = ONE x in all Foo: x.c\n[r, s]",
            json!([true, true]),
        ),
        (
            "a = {one: 1}\nxs = [1, 5]\nr = ONE v in xs: v > 4\nexactly a.one x in xs: x > 4 && r",
            json!(true),
        ),
    ] {
        assert_eq!(same_run(template), Ok(expected), "{template}");
    }
    let session = "xs = [1, 7]\nr = (one v in xs: v > 6)\nr";
    let program = parse_program(session).unwrap();
    assert_eq!(
        program.positions,
        [
            Position::new(1, 1),
            Position::new(2, 1),
            Position::new(3, 1)
        ]
    );
}

#[test]
fn the_accepted_readings_of_the_word_stay() {
    for source in [
        "xs = [1, 5]\none v in xs",
        "one = 1\nxs = [1, 5]\nv = 9\none v in xs",
        "xs = [1, 5]\nr = one v in xs\nr",
        "xs = [1, 5]\nr = one x in xs if x > 0: x",
        "one = 1\nx = 1\nxs = [1, 5]\none x in xs if x > 0: x",
        "one = 1",
        "one = (v) -> v\none(2)",
        "o = {one: 1}\no.one",
        "xs = [1]\nxs.one",
        "One = 3\nOne",
        "xs = [1, 2]\nall one in xs: one > 0",
        "one = 1\nr = one x in lambda: x\nr",
        "one = 1\nxs = [1, 5]\n[exactly one v in xs: v > 4, at least one v in xs: v > 9, at most one v in xs: v > 0]",
        "xs = [1, 5]\nexactly one v in xs: v > 4",
        "a = {one: 1}\nxs = [1, 5]\nexactly a.one x in xs: x > 4",
        "xs = [1, 5, 2, 7]\n`${one v in xs: v > 6}`",
        "one = \"U\"\nxs = [1, 5, 2, 7]\n`${one v in xs: v > 6}`",
        "xs = [1, 5, 2, 7]\n\"${one v in xs: v > 6}\"",
        "xs = [1, 5, 2, 7]\nf\"{one v in xs: v > 6}\"",
        "xs = [1, 5, 2, 7]\n\"{{one v in xs: v > 6}}\"",
        "xs = [1, 5, 2, 7]\n\"{{(one v in xs: v > 6)}}\"",
        "xs = [1, 5]\nr = one v in xs, w in xs: v < w",
        "xs = [1, 5]\nok = one v in xs:",
        "xs = [1, 5]\nok = one v in xs: )",
        "xs = [1, 5, 2, 7]\nlone v in xs: v > 6",
        "xs = [1]\nif true:\n    1\nelse one x in xs: x",
        "xs = [1]\nc = true\nr = c ? one x in xs : 2",
        "class Foo\none x in all Foo: c",
        "xs = [1, 5, 2, 7]\nr = [one v in xs: v > 6, one x in lambda: x]",
    ] {
        accepted_reading(source);
    }
    assert_eq!(expression("one x in xs: x"), name("one"));
    assert_eq!(
        expression("(one x in xs: x)"),
        quantified(Quantifier::One, "x", name("xs"), name("x"))
    );
}

#[test]
fn malformed_uniqueness_quantifiers_keep_the_accepted_error() {
    for source in [
        "ok = one v in xs:",
        "ok = one v in xs: )",
        "ok = (one v in xs:)",
        "ok = (one v in : v)",
        "ok = one v in xs: v\ny = )",
        "f = (+)\nok = one v in xs: v\ny = )",
    ] {
        let control = source.replace("one", "won");
        assert_eq!(
            syntax_error(source),
            renamed(&syntax_error(&control)),
            "{source}"
        );
    }
    assert_eq!(
        reworded(&format!(
            "{:?}",
            outcome("xs = [1, 5]\n(one v in xs: v > 6) = 1")
        )),
        format!(
            "{:?}",
            outcome("xs = [1, 5]\n(exactly 1 v in xs: v > 6) = 1")
        )
    );
    assert_eq!(
        outcome("xs = [1, 5]\n(one v in xs: v > 6) = 1"),
        Err("SyntaxError: Cannot assign to (one v in xs:v>6) (line 2, column 1)".to_string())
    );
}

#[test]
fn mustache_groups_and_interpolations_keep_their_readings() {
    let program = "xs = [1, 5, 2, 7]\nr = one v in xs: v > 6\n[r, \"{{(one v in xs: v > 6)}}\", \"{{one v in xs: v}}\"]";
    assert_eq!(
        evaluate(program),
        json!([true, "{{(one v in xs: v > 6)}}", "{{one v in xs: v}}"])
    );
    let control = "xs = [1, 5, 2, 7]\nr = one v in xs: v > 6\n[r, \"{{(won v in xs: v > 6)}}\", \"{{won v in xs: v}}\"]";
    assert_eq!(
        evaluate(control),
        json!([true, "{{(won v in xs: v > 6)}}", "{{won v in xs: v}}"])
    );
    assert_eq!(
        evaluate(
            "one = \"U\"\nxs = [1, 5, 2, 7]\nr = (one v in xs: v > 6)\n[r, `${one v in xs: v > 6}`, `${(one v in xs: v > 6)}`]"
        ),
        json!([true, "U", "true"])
    );
}

#[test]
fn deep_nesting_stays_bounded_and_equal_to_exactly_one() {
    let nest = |depth: usize, inner: &str, tail: &str| {
        let mut source = inner.to_string();
        for _ in 0..depth {
            source = format!("ONE x in ({source}) ? [9] : [2]{tail}");
        }
        format!("r = {source}\nr")
    };
    for depth in [8, 16, 24, 32] {
        let template = nest(depth, "true", ": x > 5");
        let written = template.replace("ONE", "one");
        let spelling = template.replace("ONE", "exactly 1");
        let accepted = outcome(&spelling);
        if accepted.is_ok() {
            assert_eq!(
                reworded(&format!("{:?}", outcome(&written))),
                format!("{accepted:?}"),
                "{depth}"
            );
        } else {
            assert_eq!(
                syntax_error(&written),
                renamed(&syntax_error(&written.replace("one", "won"))),
                "{depth}"
            );
        }
        let failing = nest(depth, "1 +", "").replace("ONE", "one");
        assert_eq!(
            syntax_error(&failing),
            renamed(&syntax_error(&failing.replace("one", "won"))),
            "{depth}"
        );
    }
    assert!(outcome(&nest(24, "true", ": x > 5").replace("ONE", "exactly 1")).is_ok());
    assert!(outcome(&nest(32, "true", ": x > 5").replace("ONE", "exactly 1")).is_err());
    assert_eq!(
        evaluate(&nest(8, "true", ": x > 5").replace("ONE", "one")),
        json!(true)
    );
    let deep = format!("r = {}1{}", "(one x in [1]: ".repeat(80), ")".repeat(80));
    assert_eq!(
        syntax_error(&deep),
        renamed(&syntax_error(&deep.replace("one", "won")))
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-uniqueness-quantifiers-{label}-{}.nuc",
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

fn same_output(written: &Output, spelling: &Output, label: &str) {
    assert_eq!(written.status.code(), spelling.status.code(), "{label}");
    assert_eq!(
        reworded(&String::from_utf8_lossy(&written.stdout)),
        String::from_utf8_lossy(&spelling.stdout),
        "{label}"
    );
    assert_eq!(
        reworded(&String::from_utf8_lossy(&written.stderr)),
        String::from_utf8_lossy(&spelling.stderr),
        "{label}"
    );
}

#[test]
fn files_graphs_and_repl_sessions_read_uniqueness_quantifiers() {
    let file = SourceFile::new("file");
    for template in [
        "xs = [1, 7]\nok = ONE x in xs: x > 6\nxs = [9, 8]\nok",
        "class Order\na = Order(late=true)\nsingle = ONE o in Order: o.late\nOrder(late=true)\nsingle",
        "xs = [1, 7]\nok = ONE x in xs: x.foo()",
        "xs = [1, 7]\n(ONE x in xs: x > 6) = 1",
    ] {
        let (written, spelling) = written_and_spelled(template);
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--json", "--graph"][..],
            &["--state"][..],
            &["--check"][..],
            &["--error-format", "json"][..],
            &["--now", "1700000000000"][..],
        ] {
            same_output(
                &file.run(&written, options),
                &file.run(&spelling, options),
                &format!("{options:?} {written}"),
            );
        }
        same_output(
            &piped(&written, &["--stdin"]),
            &piped(&spelling, &["--stdin"]),
            &written,
        );
    }
    let graph = file.run("xs = [1, 7]\nok = one x in xs: x > 6\nok", &["--graph"]);
    assert!(graph.status.success(), "{graph:?}");
    assert!(
        String::from_utf8(graph.stdout)
            .unwrap()
            .contains("  ok [variable]\n    reads    xs\n")
    );
    let session = "xs = [1, 7]\nok = ONE x in xs: x > 6\nok\nxs.push(9)\nok\nif ONE x in xs: x > 8:\n    state = \"single\"\n\nstate\nif (ONE x in xs: x > 8)\n    state = \"grouped\"\n\nstate\nif false\n    state = \"never\"\nelse if ONE x in xs: x > 8:\n    state = \"else\"\n\nstate\nn = 7\nwhile ONE x in xs: x > n:\n    n = n + 1\n\nn\nok\n.exit\n";
    let (written, spelling) = written_and_spelled_session(session);
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = piped(&written.replace('\n', newline), options);
            let accepted = piped(&spelling.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            same_output(&output, &accepted, &format!("{options:?}"));
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[1.0,7.0]\ntrue\ntrue\n3.0\nfalse\n\"single\"\n\"single\"\n\"grouped\"\n\"grouped\"\n\"else\"\n\"else\"\n7.0\nnull\n9.0\nfalse\n"
            } else {
                "1,7\ntrue\ntrue\n3\nfalse\nsingle\nsingle\ngrouped\ngrouped\nelse\nelse\n7\nnull\n9\nfalse\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
        }
    }
}

fn written_and_spelled_session(session: &str) -> (String, String) {
    (
        session.replace("ONE", "one"),
        session.replace("ONE", "exactly 1"),
    )
}

#[test]
fn the_synthesized_records_run_as_their_exactly_one_spellings() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.245.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-245-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(writes_one(&record.code), "{}", record.id);
        assert_eq!(
            one_nodes(&record.code),
            one_prefixes(&record.code),
            "{}",
            record.id
        );
        let spelling = spelled(&record.code);
        assert!(!writes_one(&spelling), "{}", record.id);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        assert!(count > 0, "{}", record.id);
        let case = common::Case {
            title: record.id.clone(),
            source: record.code.clone(),
            expected: record.returns.clone(),
        };
        let accepted = common::Case {
            title: record.id.clone(),
            source: spelling,
            expected: record.returns.clone(),
        };
        assert_eq!(
            run_checked(&case, count),
            run_checked(&accepted, count),
            "{}",
            record.id
        );
    }
}

#[test]
fn parse_program_and_parse_expression_read_the_same_nodes() {
    let program = parse_program("r = one x in [1]: x").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: expression("(one x in [1]: x)"),
        }]
    );
    assert_eq!(
        expression("(one x in [1, 2]: x) && true"),
        Expr::Logical {
            operator: LogicalOp::And,
            left: Box::new(quantified(
                Quantifier::One,
                "x",
                Expr::List(vec![number(1.0), number(2.0)]),
                name("x")
            )),
            right: Box::new(Expr::Bool(true)),
        }
    );
    assert_eq!(
        expression("(one x in xs: x && true)"),
        quantified(Quantifier::One, "x", name("xs"), expression("x && true"))
    );
    assert_eq!(
        expression("[one x in xs: x, none y in ys: y]"),
        Expr::List(vec![
            quantified(Quantifier::One, "x", name("xs"), name("x")),
            quantified(Quantifier::None, "y", name("ys"), name("y")),
        ])
    );
}

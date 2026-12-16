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
use nucleoid::lang::ast::lexer::{Spanned, Token, tokenize};
use nucleoid::lang::ast::{
    BinaryOp, Counting, Expr, LogicalOp, Stmt, parse, parse_expression, parse_program,
};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid nests a percentage quantifier under all and follows a changed percentage",
    "Nucleoid reads a lambda parameter in place in a percentage quantifier",
    "Nucleoid applies percentage quantifiers in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str =
    "Nucleoid states what share of instances meet a condition with a percentage";
const README_TITLE: &str =
    "Percentage quantifiers stop one supplier from providing three quarters of the parts";
const EXAMPLES_TITLE: &str =
    "Percentage quantifiers find the regions with a small share of the sales";
const PERCENTAGE: &str = "percentage expects a number from 0 to 100";
const PERCENTAGE_COUNTINGS: [&str; 3] = ["ExactlyPercent", "AtLeastPercent", "AtMostPercent"];
const WORDS: [&str; 3] = ["exactly", "at least", "at most"];
const LARGE_STACK: usize = 64 * 1024 * 1024;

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
            ("cap = 70", "cap = 0.7"),
            (
                "balanced = all d in Depot: at most cap% c in Crate: c.depot == d",
                "balanced = all d in Depot: at most (Crate.length * cap) c in Crate: c.depot == d",
            ),
            ("cap = 60", "cap = 0.6"),
        ],
        before: 93,
        after: 88,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        lines: &[(
            "tied = option -> exactly 50% b in Ballot: b.choice == option",
            "tied = option -> exactly (Ballot.length / 2) b in Ballot: b.choice == option",
        )],
        before: 97,
        after: 92,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        lines: &[(
            "$Team.covered = all s in Shift: at least 25% w in $Team.crew: w.shift == s",
            "$Team.covered = all s in Shift: at least (.crew.length / 4) w in .crew: w.shift == s",
        )],
        before: 164,
        after: 159,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        lines: &[(
            "reliable = at least 75% d in Delivery: d.days <= d.promised",
            "reliable = Delivery.average(d -> d.days <= d.promised) >= 0.75",
        )],
        before: 98,
        after: 97,
    },
    Counterpart {
        title: README_TITLE,
        lines: &[(
            "if any s in Supplier: at least 75% p in Part: p.supplier == s: throw \"concentrated\"",
            "if any s in Supplier: at least (Part.length * 0.75) p in Part: p.supplier == s: throw \"concentrated\"",
        )],
        before: 137,
        after: 132,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        lines: &[(
            "minor = Region.filter(r -> at most 40% s in Sale: s.region == r)",
            "minor = Region.filter(r -> at most (Sale.length * 0.4) s in Sale: s.region == r)",
        )],
        before: 108,
        after: 103,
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

fn percentage_prefixes(source: &str) -> usize {
    let Ok(tokens) = tokenize(source) else {
        return 0;
    };
    let mut found = 0;
    for (index, token) in tokens.iter().enumerate() {
        if Counting::percentage_starting(&tokens[index..]).is_some() {
            found += 1;
        }
        if let Token::Template(raw) = &token.token {
            for interpolation in interpolations(raw) {
                found += percentage_prefixes(interpolation);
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

fn percentage_nodes(source: &str) -> usize {
    parse(source).map_or(0, |statements| {
        let debug = format!("{statements:?}");
        PERCENTAGE_COUNTINGS
            .iter()
            .map(|counting| {
                debug
                    .matches(&format!("Counted {{ counting: {counting},"))
                    .count()
            })
            .sum()
    })
}

fn writes_percentage(source: &str) -> bool {
    percentage_nodes(source) > 0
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
            title: "percentage quantifier".to_string(),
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

fn share(source: &str, expected: &serde_json::Value) {
    assert!(writes_percentage(source), "{source}");
    assert_eq!(evaluate(source), *expected, "{source}");
}

fn same_failure(written: &str, counting: &str) -> String {
    assert!(writes_percentage(written), "{written}");
    assert!(!writes_percentage(counting), "{counting}");
    let error = failure(written);
    assert_eq!(error, failure(counting), "{written}");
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

fn members(total: usize, holding: usize) -> Vec<&'static str> {
    (0..total)
        .map(|index| if index + holding >= total { "1" } else { "0" })
        .collect()
}

fn forms(percentages: &[&str], quantifier: impl Fn(&str, &str) -> String) -> String {
    let mut items = Vec::new();
    for percentage in percentages {
        for words in WORDS {
            items.push(quantifier(words, percentage));
        }
    }
    format!("[{}]", items.join(", "))
}

#[test]
fn only_the_new_cases_write_percentage_quantifiers_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_percentage(&case.source), new, "{}", case.title);
        assert_eq!(
            percentage_nodes(&case.source),
            percentage_prefixes(&case.source),
            "{}",
            case.title
        );
        if !new {
            continue;
        }
        written += 1;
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
    assert_eq!(assertions, 13);
    assert_eq!(cases, 1617);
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
        let mut spelled = case.source.clone();
        for (line, spelling) in counterpart.lines {
            assert_eq!(case.source.matches(line).count(), 1, "{line}");
            assert_eq!(spelled.matches(line).count(), 1, "{line}");
            spelled = spelled.replacen(line, spelling, 1);
        }
        assert!(!writes_percentage(&spelled), "{}", counterpart.title);
        assert_eq!(percentage_prefixes(&spelled), 0, "{}", counterpart.title);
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
    assert_eq!((before, after), (697, 671));
}

#[test]
fn the_new_cases_follow_the_counting_quantifiers_and_precede_semicolon_rows() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid keeps an at most count live as members and the population change",
            "Nucleoid separates the rows of a list literal with semicolons",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid states how many instances meet a condition with at least",
            "Nucleoid writes a grid row by row with semicolons and keeps it live",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Counting quantifiers keep every match to two players",
            "Semicolon rows lay out a grid that follows its fill color",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Counting quantifiers keep every room within its beds",
            "Semicolon rows draw a live image of every shape",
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
        .split_once("### Percentage quantifiers\n\n```\n")
        .expect("the language reference documents percentage quantifiers");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("true"));
    for line in [
        "[NUC 217](nuc-0217.md)",
        "exactly p% name in coll: cond         true when cond holds for exactly p percent of the members (NUC 217)",
        "at least p% name in coll: cond        true when cond holds for p percent of the members or more (NUC 217)",
        "at most p% name in coll: cond         true when cond holds for p percent of the members or fewer (NUC 217)",
        "[percentage quantifiers](../nucleoid.spec.md#percentage-quantifiers)",
        "| An `exactly`, `at least` or `at most` percentage quantifier over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |",
        "`percentage expects a number from 0 to 100` |",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let counting = reference.find("\n### Counting quantifiers\n").unwrap();
    let percentage = reference.find("\n### Percentage quantifiers\n").unwrap();
    let none = reference.find("\n### None quantifiers\n").unwrap();
    assert!(counting < percentage && percentage < none);
    let at_most = reference
        .find("\nat most n name in collection: cond ")
        .unwrap();
    let summary = reference.find("\nexactly p% name in coll: cond ").unwrap();
    assert!(at_most < summary);
    assert!(include_str!("../FEATURES.md").contains("[NUC 217](docs/nuc-0217.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 217](nuc-0217.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let counting = specification.find("\n## Counting quantifiers\n").unwrap();
    let none = specification.find("\n## None quantifiers\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## Percentage quantifiers\n")
        .expect("the specification states percentage quantifiers");
    assert!(counting < before.len() && before.len() < none);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/percentage_quantifiers.rs`"));
    assert!(contract.contains("[NUC 217](docs/nuc-0217.md)"));
    assert!(contract.contains(PERCENTAGE));
    assert!(!contract.contains("```"));
    let grammar = include_str!("../docs/nucleoid.ebnf");
    assert!(grammar.contains(
        "percentageQuantifier\n    ::= countingWords count PERCENT name IN clauseExpression COLON expression"
    ));
    assert!(grammar.contains("| percentageQuantifier"));
}

#[test]
fn a_percentage_quantifier_builds_one_counted_node_that_renders_grouped() {
    let expected = counted(
        Counting::AtLeastPercent,
        number(50.0),
        "v",
        name("xs"),
        binary(BinaryOp::Greater, name("v"), number(0.0)),
    );
    assert_eq!(expression("(at least 50% v in xs: v > 0)"), expected);
    assert_eq!(expression("(at least 50 % v in xs:v>0)"), expected);
    assert_eq!(expected.to_string(), "(at least 50% v in xs:v>0)");
    for (source, canonical) in [
        (
            "r = at least 50% v in xs: v > 0",
            "r=(at least 50% v in xs:v>0)",
        ),
        (
            "r = exactly 25% o in Order: o.late && o.paid",
            "r=(exactly 25% o in Order:o.late&&o.paid)",
        ),
        (
            "r = at most (n + 1)% x in xs: x",
            "r=(at most (n+1)% x in xs:x)",
        ),
        (
            "r = at least t.share% x in xs: x",
            "r=(at least t.share% x in xs:x)",
        ),
        (
            "r = all d in Depot: at most cap% c in Crate: c.depot == d",
            "r=(all d in Depot:(at most cap% c in Crate:c.depot==d))",
        ),
        (
            "r = at least 50% x in xs: exactly 25% y in ys: y > x",
            "r=(at least 50% x in xs:(exactly 25% y in ys:y>x))",
        ),
        (
            "r = at least 50% x in xs: at least 2 y in x: y",
            "r=(at least 50% x in xs:(at least 2 y in x:y))",
        ),
        (
            "r = most x in xs: at least 50% y in x: y",
            "r=(most x in xs:(at least 50% y in x:y))",
        ),
        ("r = exactly 50 % x in xs: x", "r=(exactly 50% x in xs:x)"),
        (
            "r = (at least 50% v in xs: v) ?? false",
            "r=((at least 50% v in xs:v)??false)",
        ),
        (
            "r = !(at most 50% v in xs: v)",
            "r=!(at most 50% v in xs:v)",
        ),
        (
            "r = at least all% x in xs: x",
            "r=(at least all% x in xs:x)",
        ),
        (
            "r = at least 12.5% x in xs: x",
            "r=(at least 12.5% x in xs:x)",
        ),
        ("r = at most -5% x in xs: x", "r=(at most -5% x in xs:x)"),
        (
            "r = at least o.{a}.a% x in xs: x",
            "r=(at least o.{a}.a% x in xs:x)",
        ),
        (
            "r = at least 50% least in xs: least > 1",
            "r=(at least 50% least in xs:least>1)",
        ),
        (
            "r = at most 50% x in xs: x % 2 == 0",
            "r=(at most 50% x in xs:x%2==0)",
        ),
        (
            "r = at least 50% x in xs: x ? 1 : 0",
            "r=(at least 50% x in xs:(x?1:0))",
        ),
        (
            "r = exactly 50% s in why c |> stated: s.holds < 0",
            "r=(exactly 50% s in c|>why|>stated:s.holds<0)",
        ),
        (
            "$C.p = at least 50% x in $C.items: x > $C.k",
            "$C.p=(at least 50% x in $C.items:x>$C.k)",
        ),
    ] {
        let statements = tree(source);
        assert_eq!(
            percentage_nodes(source),
            percentage_prefixes(source),
            "{source}"
        );
        assert_eq!(generate_all(&statements), canonical, "{source}");
        assert_eq!(tree(canonical), statements, "{source}");
    }
}

#[test]
fn the_percentage_prefix_names_its_counting_words() {
    for (window, counting) in [
        ("exactly 50% x in xs", Counting::ExactlyPercent),
        ("at least 50% x in xs", Counting::AtLeastPercent),
        ("at most p% x in xs", Counting::AtMostPercent),
        ("at least (n + 1)% x in xs", Counting::AtLeastPercent),
        ("exactly t.share% x in xs", Counting::ExactlyPercent),
        ("exactly 50 % x in xs", Counting::ExactlyPercent),
        ("at most -5% x in xs", Counting::AtMostPercent),
        ("at least [5]% x in xs", Counting::AtLeastPercent),
        ("exactly o.{a}.a% x in xs", Counting::ExactlyPercent),
        ("exactly f(1)% x in xs", Counting::ExactlyPercent),
        ("at least why p% x in xs", Counting::AtLeastPercent),
        ("exactly sum of xs% x in xs", Counting::ExactlyPercent),
    ] {
        let tokens = spanned(window);
        assert_eq!(
            Counting::percentage_starting(&tokens),
            Some(counting),
            "{window}"
        );
        assert!(counting.is_percentage(), "{window}");
        assert_eq!(Counting::starting(&tokens), None, "{window}");
    }
    for window in [
        "exactly (5)% x in xs",
        "exactly [5]% x in xs",
        "exactly -5% x in xs",
        "exactly +5% x in xs",
        "exactly 50% in xs",
        "exactly 50% x of xs",
        "at least 50 x in xs",
        "at least .q% x in xs",
        "most 50% x in xs",
        "at 50% x in xs",
        "exactly exactly% x in xs",
        "exactly is% x in xs",
        "exactly lambda% x in xs",
        "at least all Foo% x in xs",
        "exactly 50%",
    ] {
        assert_eq!(
            Counting::percentage_starting(&spanned(window)),
            None,
            "{window}"
        );
    }
    for (counting, twin) in [
        (Counting::ExactlyPercent, Counting::Exactly),
        (Counting::AtLeastPercent, Counting::AtLeast),
        (Counting::AtMostPercent, Counting::AtMost),
    ] {
        assert_eq!(counting.as_str(), twin.as_str());
        assert!(!twin.is_percentage());
    }
    assert_eq!(
        Counting::starting(&spanned("at least 50 x in xs")),
        Some(Counting::AtLeast)
    );
}

#[test]
fn a_percentage_quantifier_compares_the_share_of_members_that_hold() {
    let shares = [
        ("0", 0),
        ("12.5", 125),
        ("25", 250),
        ("33.3", 333),
        ("37.5", 375),
        ("40", 400),
        ("50", 500),
        ("66.7", 667),
        ("75", 750),
        ("100", 1000),
    ];
    let percentages: Vec<&str> = shares.iter().map(|(percentage, _)| *percentage).collect();
    for total in 0..=8_usize {
        for holding in 0..=total {
            let mut flags = Vec::new();
            for (_, tenths) in shares {
                let held = holding * 1000;
                let needed = tenths * total;
                flags.extend([held == needed, held >= needed, held <= needed]);
            }
            let expected = json!(flags);
            let items = members(total, holding).join(", ");
            let reversed: Vec<&str> = members(total, holding).into_iter().rev().collect();
            for list in [items.clone(), reversed.join(", ")] {
                let source = format!(
                    "xs = [{list}]\n{}",
                    forms(&percentages, |words, percentage| format!(
                        "{words} {percentage}% x in xs: x > 0"
                    ))
                );
                share(&source, &expected);
            }
            if total <= 4 {
                let population: String = members(total, holding)
                    .iter()
                    .map(|member| format!("C(on={})\n", *member == "1"))
                    .collect();
                let source = format!(
                    "class C\n{population}{}",
                    forms(&percentages, |words, percentage| format!(
                        "{words} {percentage}% c in C: c.on"
                    ))
                );
                share(&source, &expected);
            }
        }
    }
    for (source, expected) in [
        ("at least 50% x in [\"a\", \"\", \"b\"]: x", json!(true)),
        (
            "[exactly 40% x in [0, \"\", null, false, 1]: x, at most 20% x in [0, \"\", null, false, 1]: x]",
            json!([false, true]),
        ),
        (
            "at least 66.7% x in [[1], [2, 3], [4, 5]]: x.length > 1",
            json!(false),
        ),
        (
            "[at least 33.3% x in [1, 0, 0]: x, exactly 33.3% x in [1, 0, 0]: x]",
            json!([true, false]),
        ),
        (
            "[exactly 12.5% x in [1, 0, 0, 0, 0, 0, 0, 0]: x, at least 12.5% x in [0, 0, 0, 0, 0, 0, 0, 0]: x]",
            json!([true, false]),
        ),
        (
            "[at least -0% x in [0]: x, at most -0% x in [0]: x, at most 0% x in [1]: x]",
            json!([true, true, false]),
        ),
        ("exactly 50% v in [1, 1, 2, 2]: v == 1", json!(true)),
        (
            "xs = [[1], [2, 3], [4]]\nr = at least 50% v in xs: v.push(9) > 2\n[r, xs]",
            json!([false, [[1], [2, 3], [4]]]),
        ),
        (
            "class C\nC(k=1)\nC(k=2)\nC(k=3)\n[exactly 50% c in C: c.k > 1, at least 66% c in C: c.k > 1, at most 66% c in C: c.k > 1]",
            json!([false, true, false]),
        ),
        (
            "class C\nC(k=1)\ncs = C\nat least 100% c in cs: c.k == 1",
            json!(true),
        ),
        (
            "a = 1\nb = a + 2\nat least 50% s in why b: s.holds > 0",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nat least 50% x in xs: x > 1 ? \"a\" : \"\"",
            json!(true),
        ),
        (
            "x = 9\nxs = [1, 2, 3]\nr = at least 50% x in xs: x > 1\n[r, x]",
            json!([true, 9]),
        ),
        ("xs = null\n(at least 50% v in xs: v > 4) ?? 0", json!(0)),
        (
            "xs = [[1], [2, 3]]\nr = at least 50% v in xs: v.length == 1\nxs.push([4])\nr",
            json!(true),
        ),
        ("t = {}\nat least (t.q ?? 50)% x in [1, 0]: x", json!(true)),
    ] {
        share(source, &expected);
    }
}

#[test]
fn binary_fraction_percentages_answer_as_their_counting_spelling() {
    let fractions = [
        ("0", "0"),
        ("12.5", "0.125"),
        ("25", "0.25"),
        ("37.5", "0.375"),
        ("50", "0.5"),
        ("62.5", "0.625"),
        ("75", "0.75"),
        ("87.5", "0.875"),
        ("100", "1"),
    ];
    let percentages: Vec<&str> = fractions
        .iter()
        .map(|(percentage, _)| *percentage)
        .collect();
    let fraction = |percentage: &str| {
        fractions
            .iter()
            .find(|(written, _)| *written == percentage)
            .map(|(_, fraction)| *fraction)
            .unwrap()
    };
    for total in 0..=8_usize {
        for holding in 0..=total {
            let items = members(total, holding).join(", ");
            let written = format!(
                "xs = [{items}]\n{}",
                forms(&percentages, |words, percentage| format!(
                    "{words} {percentage}% x in xs: x > 0"
                ))
            );
            let spelled = format!(
                "xs = [{items}]\n{}",
                forms(&percentages, |words, percentage| format!(
                    "{words} (xs.length * {}) x in xs: x > 0",
                    fraction(percentage)
                ))
            );
            assert_eq!(percentage_nodes(&written), 27, "{written}");
            assert!(!writes_percentage(&spelled), "{spelled}");
            assert_eq!(evaluate(&written), evaluate(&spelled), "{written}");
        }
    }
}

#[test]
fn empty_collections_hold_and_half_is_at_least_fifty_percent_but_not_most() {
    let written = forms(&["0", "50", "100"], |words, percentage| {
        format!("{words} {percentage}% x in xs: x")
    });
    share(&format!("xs = []\n{written}"), &json!(vec![true; 9]));
    share(
        &format!("class C\nxs = C\n{written}"),
        &json!(vec![true; 9]),
    );
    assert_eq!(evaluate("most x in []: x"), json!(false));
    share(
        "xs = [1, 0]\n[at least 50% x in xs: x, most x in xs: x, at most 50% x in xs: x, exactly 50% x in xs: x]",
        &json!([true, false, true, true]),
    );
    share(
        "[at least 50% v in [1, 5]: v > 4, most v in [1, 5]: v > 4, at least 100% v in []: v, most v in []: v]",
        &json!([true, false, true, false]),
    );
    share(
        "class C\n[exactly 50% c in C: c.k, at least 100% c in C: c.k, at most 0% c in C: c.k, most c in C: c.k]",
        &json!([true, true, true, false]),
    );
    share(
        "xs = [1, 1, 0]\n[at least 100% x in xs: x, at most 0% x in xs: !x, xs.every(x -> x)]",
        &json!([false, false, false]),
    );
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

#[test]
fn every_member_is_tested_once_as_its_counting_twin_tests_it() {
    for total in 0..=4_usize {
        for holding in 0..=total {
            let items = members(total, holding).join(", ");
            for (percentage, count) in [("0", "0"), ("50", "2"), ("100", "4")] {
                for words in WORDS {
                    let written =
                        format!("xs = [{items}]\nr = {words} {percentage}% x in xs: x > 0");
                    let counted = format!("xs = [{items}]\nr = {words} {count} x in xs: x > 0");
                    assert_eq!(percentage_nodes(&written), 1, "{written}");
                    assert_eq!(steps(&written), steps(&counted), "{written}");
                }
            }
        }
    }
    let grown = |total: usize| {
        steps(&format!(
            "xs = [{}]\nr = at least 0% x in xs: x > 0",
            members(total, 0).join(", ")
        ))
    };
    assert!(grown(1) > grown(0));
    assert_eq!(grown(4) - grown(3), grown(3) - grown(2));
    let late = "def check(v):\n    if v == 3:\n        throw \"LATE\"\n    return true\n";
    for (written, counted) in [
        (
            "at least 0% x in [1, 2, 3]: check(x)",
            "at least 0 x in [1, 2, 3]: check(x)",
        ),
        (
            "at most 100% x in [1, 2, 3]: check(x)",
            "at most 3 x in [1, 2, 3]: check(x)",
        ),
        (
            "exactly 0% x in [3, 1]: check(x)",
            "exactly 0 x in [3, 1]: check(x)",
        ),
    ] {
        let mut runtime = Runtime::new();
        let error = runtime.run(&format!("{late}r = {written}")).unwrap_err();
        assert_eq!(
            error.thrown_value(),
            Some(&Value::String("LATE".to_string())),
            "{written}"
        );
        assert_eq!(
            failure(&format!("{late}r = {written}")),
            failure(&format!("{late}r = {counted}")),
            "{written}"
        );
    }
}

#[test]
fn null_collections_are_undefined_and_invalid_collections_raise_as_counting_does() {
    for (written, counting) in [
        (
            "xs = null\nr = at least 50% x in xs: x\nr",
            "xs = null\nr = at least 1 x in xs: x\nr",
        ),
        (
            "r = exactly 50% x in undefined: x\nr",
            "r = exactly 1 x in undefined: x\nr",
        ),
        (
            "o = {}\nr = at most 50% x in o.missing: x\nr",
            "o = {}\nr = at most 1 x in o.missing: x\nr",
        ),
        (
            "xs = [{a: null}, {a: 1}]\nr = at least 50% v in xs: v.a\nr",
            "xs = [{a: null}, {a: 1}]\nr = at least 1 v in xs: v.a\nr",
        ),
    ] {
        share(written, &json!(null));
        assert_eq!(outcome(counting), Ok(json!(null)), "{counting}");
    }
    for (written, counting, error) in [
        (
            "r = at least 50% x in 5: x",
            "r = at least 1 x in 5: x",
            "TypeError: 5 is not a collection (line 1, column 1)",
        ),
        (
            "r = at least 50% x in \"ab\": x",
            "r = at least 1 x in \"ab\": x",
            "TypeError: \"ab\" is not a collection (line 1, column 1)",
        ),
        (
            "r = exactly 50% x in true: x",
            "r = exactly 1 x in true: x",
            "TypeError: true is not a collection (line 1, column 1)",
        ),
        (
            "r = at most 50% x in {a: 1}: x",
            "r = at most 1 x in {a: 1}: x",
            "TypeError: {\"a\":1} is not a collection (line 1, column 1)",
        ),
        (
            "r = at least 50% o in Ghost: o.late",
            "r = at least 1 o in Ghost: o.late",
            "ReferenceError: Ghost is not defined (line 1, column 1)",
        ),
        (
            "r = at least 50% x in [1]: missing",
            "r = at least 1 x in [1]: missing",
            "ReferenceError: missing is not defined (line 1, column 1)",
        ),
        (
            "r = at least 50% x in [1, 2, \"a\"]: x > 0 || x.foo()\nr",
            "r = at least 1 x in [1, 2, \"a\"]: x > 0 || x.foo()\nr",
            "TypeError: a.foo is not a function (line 1, column 1)",
        ),
        (
            "r = at least 50% x in [1]: x > 5\nx",
            "r = at least 1 x in [1]: x > 5\nx",
            "ReferenceError: x is not defined (line 2, column 1)",
        ),
    ] {
        assert_eq!(same_failure(written, counting), error, "{written}");
    }
}

#[test]
fn invalid_percentages_raise_before_the_collection_is_read() {
    let prelude =
        "o = {a: 1}\nmissing = {}\ndef f(v) => v\ndef boom():\n    throw \"COLLECTION\"\n";
    for percentage in [
        "150",
        "100.5",
        "(1 / 0)",
        "(0 / 0)",
        "(-1)",
        "null",
        "missing.share",
        "\"50\"",
        "true",
        "[50]",
        "o",
        "f",
    ] {
        for collection in ["[1, 2]", "[]", "null", "ghost", "5", "boom()", "Ghost"] {
            for words in WORDS {
                let source = format!("{prelude}r = {words} {percentage}% x in {collection}: x");
                if words == "exactly" && percentage.starts_with(['(', '[']) {
                    assert_eq!(percentage_nodes(&source), 0, "{source}");
                    continue;
                }
                assert_eq!(percentage_nodes(&source), 1, "{source}");
                let error = Runtime::new()
                    .run(&source)
                    .expect_err("an invalid percentage raises");
                assert_eq!(error.kind(), ErrorKind::Type, "{source}");
                assert_eq!(error.message(), PERCENTAGE, "{source}");
                assert_eq!(error.position(), Some(Position::new(6, 1)), "{source}");
            }
        }
    }
    for (source, error) in [
        (
            "r = at least 50% x in boom(): x",
            "COLLECTION (line 6, column 1)",
        ),
        (
            "r = at least ghost% x in boom(): x",
            "ReferenceError: ghost is not defined (line 6, column 1)",
        ),
        (
            "r = at least 50% x in ghost: x",
            "ReferenceError: ghost is not defined (line 6, column 1)",
        ),
        (
            "r = at least 150% x in boom(): x",
            "TypeError: percentage expects a number from 0 to 100 (line 6, column 1)",
        ),
    ] {
        assert_eq!(failure(&format!("{prelude}{source}")), error, "{source}");
    }
    for (source, expected) in [
        (
            "log = []\ndef p():\n    log.push(\"p\")\n    return 50\ndef c():\n    log.push(\"c\")\n    return [1, 2]\nr := at least p()% x in c(): x > 1\n[r, log]",
            json!([true, ["p", "c"]]),
        ),
        (
            "log = []\ndef p():\n    log.push(\"p\")\n    return 50\nr := exactly p()% x in [1, 2, 3, 4]: x > 2\n[r, log.length]",
            json!([true, 1]),
        ),
        (
            "log = []\ndef items():\n    log.push(1)\n    return [1, 2, 3]\nr := at least 50% x in items(): x > 1\n[r, log.length]",
            json!([true, 1]),
        ),
    ] {
        share(source, &expected);
    }
    assert_eq!(
        evaluate(
            "log = []\ndef items():\n    log.push(1)\n    return [1, 2, 3]\nr := at least (items().length * 0.5) x in items(): x > 1\n[r, log.length]"
        ),
        json!([true, 2])
    );
    assert_eq!(
        failure("xs = [1, 2]\nxs.quantile(null)"),
        "TypeError: quantile expects a number from 0 to 1 (line 2, column 1)"
    );
}

#[test]
fn a_missing_count_and_a_missing_percentage_keep_their_contrast() {
    for (setup, settled) in [("t = {}", json!(false)), ("t = null", json!(null))] {
        let counting = format!("{setup}\nxs = [1, 2]\nr = at least t.n x in xs: x > 1\nr");
        assert!(!writes_percentage(&counting), "{counting}");
        assert_eq!(evaluate(&counting), settled, "{counting}");
        assert_eq!(
            evaluate(&format!(
                "{setup}\nxs = [1, 2]\nat least t.n x in xs: x > 1"
            )),
            json!(false),
            "{setup}"
        );
        for source in [
            format!("{setup}\nxs = [1, 2]\nr = at least t.n% x in xs: x > 1\nr"),
            format!("{setup}\nxs = [1, 2]\nat least t.n% x in xs: x > 1"),
        ] {
            assert!(writes_percentage(&source), "{source}");
            assert_eq!(
                failure(&source),
                format!("TypeError: {PERCENTAGE} (line 3, column 1)"),
                "{source}"
            );
        }
    }
}

#[test]
fn percentage_quantifiers_stay_live_and_roll_back_failed_updates() {
    let initial = r#"
def check(value):
    if value < 0:
        throw "NEGATIVE"
    return value > 5
p = 50
xs = [1]
big = at least p% x in xs: check(x)
class Item(qty):
    this.qty = qty
item = Item(2)
few = at most p% i in Item: check(i.qty)
assert(big, false)
assert(few, true)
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
    for source in [
        "p = 150",
        "p = null",
        "p = \"50\"",
        "p = -1",
        "p = 0 / 0",
        "broken = at least 150% x in [1]: x",
    ] {
        let error = actual.run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), PERCENTAGE, "{source}");
        runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    }
    let error = actual
        .run("broken = at least 50% x in missing: x")
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    checked(
        &mut actual,
        "xs.push(7)\nassert(big, true)\np = 60\nassert(big, false)\nmid = Item(9)\nassert(few, true)\np = 40\nassert(few, false)\np = 0\nassert([big, few], [true, false])\np = 100\nassert([big, few], [false, true])",
    );
}

#[test]
fn reads_and_dependencies_follow_the_counting_spelling() {
    let program = "class Order\na = Order(late=false)\nb = Order(late=true)\nc = Order(late=false)\nxs = [1, 5, 2]\np = 50\nlate = at least p% o in Order: o.late\nbig = at most p% x in xs: x > 4";
    let spelled = program
        .replace(
            "at least p% o in Order",
            "at least (p / 100 * Order.length) o in Order",
        )
        .replace(
            "at most p% x in xs",
            "at most (p / 100 * xs.length) x in xs",
        );
    assert_eq!(percentage_nodes(program), 2);
    assert!(!writes_percentage(&spelled));
    let mut actual = Runtime::new();
    let mut twin = Runtime::new();
    let _: serde_json::Value = checked(&mut actual, program);
    let _: serde_json::Value = checked(&mut twin, &spelled);
    let late = NodeKey::variable("late");
    let big = NodeKey::variable("big");
    for (step, expected, members) in [
        ("[late, big]", json!([false, true]), 3),
        ("a.late = true\n[late, big]", json!([true, true]), 3),
        ("xs = [5, 6, 1]\n[late, big]", json!([true, false]), 3),
        (
            "d = Order(late=false)\n[late, big]",
            json!([true, false]),
            4,
        ),
        ("p = 75\n[late, big]", json!([false, true]), 4),
        ("e = Order(late=true)\n[late, big]", json!([false, true]), 5),
        ("xs = []\n[late, big]", json!([false, true]), 5),
    ] {
        assert_eq!(
            outcome_in(&mut actual, step),
            Ok(expected.clone()),
            "{step}"
        );
        assert_eq!(outcome_in(&mut twin, step), Ok(expected), "{step}");
        let dependencies = dependency_set(&actual, &late);
        assert_eq!(dependencies.len(), members + 2, "{step}: {dependencies:?}");
        assert_eq!(dependencies, dependency_set(&twin, &late), "{step}");
        assert_eq!(dependency_set(&actual, &big), ["p", "xs"], "{step}");
        assert_eq!(dependency_set(&twin, &big), ["p", "xs"], "{step}");
        for probe in [
            "(why late).map(s => [s.node, s.holds, s.state])",
            "(why big).map(s => [s.node, s.holds, s.from])",
            "(affects a.late).map(s => s.node)",
            "(affects p).map(s => s.node)",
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
        Ok(json!("late = (at least p% o in Order:o.late)"))
    );
}

#[test]
fn conditions_read_binders_parameters_this_and_class_level_instances() {
    for (source, expected) in [
        (
            "A = [[1, 2, 0], [2, 3]]\nat least 50% a in A: at least 50% b in a: b > 1",
            json!(true),
        ),
        (
            "f = limit -> at least 50% x in [1, 5, 9]: x > limit\n[f(4), f(5)]",
            json!([true, false]),
        ),
        (
            "def mostly(xs, limit):\n    return at least 50% x in xs: x > limit\n[mostly([1, 5], 4), mostly([1, 5], 5)]",
            json!([true, false]),
        ),
        (
            "class Team\n$Team.full = at least 50% s in this.seats: s\nt = Team(seats=[true, false])\nt.full",
            json!(true),
        ),
        (
            "class Team\n$Team.full = at least 50% s in self.seats: s\nt = Team(seats=[true, false, false])\nt.full",
            json!(false),
        ),
        (
            "class Team\n$Team.ok = at least (.share)% w in .crew: w > 1\nt = Team(crew=[1, 2], share=50)\nu = Team(crew=[1, 2], share=60)\n[t.ok, u.ok]",
            json!([true, false]),
        ),
        (
            "class Depot\nclass Crate\ne = Depot()\nw = Depot()\nCrate(depot=e)\nCrate(depot=w)\nr = all d in Depot: at most 50% c in Crate: c.depot == d\nr",
            json!(true),
        ),
        (
            "x = 9\nr = at least 50% x in [1, 2]: x > 1\n[r, x]",
            json!([true, 9]),
        ),
        (
            "class Gate\n$Gate.open = false\nif at least 50% g in Gate: g.ready:\n    $Gate.open = true\na = Gate(ready=true)\nGate(ready=false)\na.open",
            json!(true),
        ),
    ] {
        share(source, &expected);
    }
    assert_eq!(
        failure(
            "class Depot\nclass Crate\ne = Depot()\nw = Depot()\nCrate(depot=e)\nCrate(depot=w)\nr = all d in Depot: Crate.count(c -> c.depot == d) * 100 <= 50 * Crate.length"
        ),
        "ReferenceError: d is not defined (line 7, column 1)"
    );
    for (source, error) in [
        (
            "class Team\n$Team.ok = at least (.share)% w in .crew: w > 1\ntry: Team(crew=[1, 2]) catch: e = error\n[e, Team.length]",
            json!([format!("TypeError: {PERCENTAGE}"), 0]),
        ),
        (
            "class Team\n$Team.ok = .crew.quantile(.share)\ntry: Team(crew=[1, 2]) catch: e = error\n[e, Team.length]",
            json!(["TypeError: quantile expects a number from 0 to 1", 0]),
        ),
    ] {
        assert_eq!(evaluate(source), error, "{source}");
    }
    assert_eq!(
        failure("class A\n$A.b = at least 50% x in [1]: x > $A.b"),
        "TypeError: Circular Dependency (line 2, column 1)"
    );
}

#[test]
fn percentage_quantifiers_stand_wherever_quantifiers_stand() {
    let xs = "xs = [1, 5, 6]\n";
    for (source, expected) in [
        ("r = at least 50% x in xs: x > 4\nr", json!(true)),
        ("r = true && at least 50% x in xs: x > 4\nr", json!(true)),
        ("r = false || at most 50% x in xs: x > 4\nr", json!(false)),
        ("r = !at least 50% x in xs: x > 4\nr", json!(false)),
        ("r = not exactly 50% x in xs: x > 4\nr", json!(true)),
        ("[at least 50% x in xs: x > 4, 3]", json!([true, 3])),
        (
            "o = {a: at least 50% x in xs: x > 4, b: 1}\n[o.a, o.b]",
            json!([true, 1]),
        ),
        (
            "f = v -> v ? 10 : 20\nf(at least 50% x in xs: x > 4)",
            json!(10),
        ),
        (
            "m = [10, 20]\nm[(at least 50% x in xs: x > 4) ? 1 : 0]",
            json!(20),
        ),
        (
            "r = (at least 50% x in xs: x > 4) ? \"share\" : \"few\"\nr",
            json!("share"),
        ),
        (
            "r = true ? at least 50% x in xs: x > 4 : false\nr",
            json!(true),
        ),
        (
            "def share(ys):\n    return at least 50% y in ys: y > 4\nshare(xs)",
            json!(true),
        ),
        ("f = lambda: at least 50% x in xs: x > 4\nf()", json!(true)),
        (
            "n = 0\nwhile at most 50% x in [n, 5]: x > 2:\n    n = n + 1\nn",
            json!(3),
        ),
        (
            "if at least 50% x in xs: x > 4:\n    r = 1\nelse:\n    r = 2\nr",
            json!(1),
        ),
        ("if at least 50% x in xs: x > 4\n    r = 1\nr", json!(1)),
        (
            "if false:\n    r = 1\nelif at most 50% x in xs: x > 4:\n    r = 2\nelse:\n    r = 3\nr",
            json!(3),
        ),
        (
            "if false\n    r = 1\nelse exactly 50% x in [1, 5]: x > 4\n    r = 2\nr",
            json!(2),
        ),
        ("if at least 50% x in xs: x > 4: r = 1\nr", json!(1)),
        ("r = (at least 50% x in xs: x > 4) ?? false\nr", json!(true)),
        (
            "r = all y in [xs]: at least 50% x in y: x > 4\nr",
            json!(true),
        ),
        (
            "r = [1, 2].map(n -> at least 50% x in xs: x > n * 3)\nr",
            json!([true, false]),
        ),
        (
            "r = xs.filter(v -> at most 34% x in xs: x > v)\nr",
            json!([5, 6]),
        ),
        (
            "r = at least 50% x in xs.filter(v -> v > 1): x > 5\nr",
            json!(true),
        ),
        (
            "r = at least 50% x in [y * 2 for y in xs]: x > 9\nr",
            json!(true),
        ),
        ("r := at least 50% x in xs: x > 4\nxs = [1]\nr", json!(true)),
        ("r = at least 50% x in xs: x > 4\nxs = [1]\nr", json!(false)),
        (
            "o = {}\no.ok = at least 50% x in xs: x > 4\no.ok",
            json!(true),
        ),
    ] {
        share(&format!("{xs}{source}"), &expected);
    }
    let mut runtime = Runtime::new();
    let _: serde_json::Value = checked(
        &mut runtime,
        "xs = [1, 5, 6]\nassert(at least 50% x in xs: x > 4, true)\nassert: (exactly 50% x in xs: x > 4), false",
    );
}

#[test]
fn the_accepted_readings_of_the_words_stay() {
    for (source, canonical) in [
        ("at least 50% x in xs", "at;least;(50%x in xs)"),
        (
            "at least 50% x in lambda: x",
            "at;least;(50%x in function())",
        ),
        (
            "exactly (n % 2) x in xs: x > 1",
            "(exactly (n%2) x in xs:x>1)",
        ),
        (
            "exactly 2 x in xs: x % 2 == 0",
            "(exactly 2 x in xs:x%2==0)",
        ),
        ("x %= 4", "x=x%4"),
        ("at % least", "at%least"),
        ("o.least % 3", "o.least%3"),
        ("at most 50 % x", "at;most;50%x"),
        ("x = at % 50", "x=at%50"),
        ("exactly (5)% x in xs", "(exactly(5)%x in xs)"),
        ("exactly [5]% x in xs", "(exactly[5]%x in xs)"),
        ("exactly +5% x in xs", "(exactly+5%x in xs)"),
        (
            "if exactly (5)% x in xs: r = 7",
            "if((exactly(5)%x in xs)){r=7}",
        ),
        (
            "if exactly [5]% x in xs: r = 8",
            "if((exactly[5]%x in xs)){r=8}",
        ),
        (
            "if exactly -5% x in xs\n    r = 9",
            "if((exactly-5%x in xs)){r=9}",
        ),
        (
            "while exactly (5)% x in xs: r = 7",
            "while((exactly(5)%x in xs)){r=7}",
        ),
        (
            "r = c ? exactly (5)% x in xs : 0",
            "r=(c?(exactly(5)%x in xs):0)",
        ),
        (
            "r = xs[exactly (5)% x in xs : 2]",
            "r=xs[(exactly(5)%x in xs):2]",
        ),
        ("r = `${at least 50% x in xs: x}`", "r=`${at}`"),
    ] {
        let statements = tree(source);
        assert_eq!(percentage_nodes(source), 0, "{source}");
        assert_eq!(generate_all(&statements), canonical, "{source}");
    }
    for (source, expected) in [
        (
            "at = 1\nleast = 2\nx = 3\nxs = [2]\nat least 50% x in xs",
            json!(true),
        ),
        (
            "exactly = v => 1\nxs = [0]\nx = 1\nr = 0\nif exactly (5)% x in xs: r = 7\nr",
            json!(7),
        ),
        (
            "exactly = 6\nxs = [6]\nx = 1\nr = 0\nif exactly -5% x in xs\n    r = 9\nr",
            json!(9),
        ),
        (
            "exactly = 6\nxs = [6]\nx = 1\nr = 0\nif exactly +5% x in xs: r = 10\nr",
            json!(10),
        ),
        (
            "t = {}\nxs = [1, 2]\nat least t.n x in xs: x > 1",
            json!(false),
        ),
        ("x = 7\nx %= 4\nx", json!(3)),
        (
            "at = 7\nxs = [1, 2]\nr = `${at least 50% x in xs: x}`\nr",
            json!("7"),
        ),
        ("r = at least 50 x in [1]: x\nr", json!(false)),
    ] {
        assert_eq!(percentage_nodes(source), 0, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    assert_eq!(
        failure("at least .q w in .crew"),
        "SyntaxError: Unexpected '.' (line 1, column 19)"
    );
    assert_eq!(
        failure("r = at least 50% x in [1] x"),
        "ReferenceError: at is not defined (line 1, column 1)"
    );
    assert_eq!(
        parse_expression("at least 50% x in xs: x").map_err(|error| error.to_string()),
        Ok(name("at"))
    );
}

#[test]
fn a_program_that_needs_the_final_run_reads_every_line_in_it() {
    let program = "at = 1\nleast = 2\nexactly = v => v\nx = 3\nxs = [2]\nat least 50% x in xs\na = exactly (5)% x in xs\nx %= 2\nr = at least 50% y in [1, 0]: y\n[a, x, r]";
    assert_eq!(percentage_nodes(program), 1);
    assert_eq!(evaluate(program), json!([false, 1, true]));
    let statements = tree(program);
    assert_eq!(
        generate_all(&statements[5..10]),
        "at;least;(50%x in xs);a=(exactly(5)%x in xs);x=x%2"
    );
    let alone =
        "class Foo\nf = Foo()\nc = true\nat = 1\nleast = 2\nx = 3\nat least 50% x in all Foo: c";
    assert_eq!(percentage_nodes(alone), 0);
    assert_eq!(
        generate_all(&tree(alone)[6..]),
        "at;least;(50%x in all);Foo:c"
    );
    assert_eq!(
        failure(alone),
        "ReferenceError: all is not defined (line 7, column 10)"
    );
    let needing = alone.replace(
        "\nat least 50% x in all Foo: c",
        "\ns = (at least 50% y in [1]: y > 0)\nr = at least 50% x in all Foo: c\n[r, s]",
    );
    assert_eq!(percentage_nodes(&needing), 2);
    assert_eq!(
        generate_all(&tree(&needing)[7..8]),
        "r=(at least 50% x in $Foo:c)"
    );
    assert_eq!(evaluate(&needing), json!([true, true]));
    for (source, expected) in [
        (
            "xs = [1, 2]\nr = \"{{(at least 50% x in xs: x)}}\"\nq = (at least 50% y in xs: y > 9)\n[r, q]",
            json!(["{{(at least 50% x in xs: x)}}", false]),
        ),
        (
            "at = \"n\"\nxs = [4, 6]\nr = `${at least 50% x in xs: x > 5}`\nq = (at least 50% y in xs: y > 9)\n[r, q]",
            json!(["n", false]),
        ),
        (
            "a = {least: 1}\nxs = [1, 2]\nq = (at most 50% y in xs: y > 9)\nr = exactly a.least x in xs: x > 1\n[q, r]",
            json!([true, true]),
        ),
    ] {
        assert_eq!(percentage_nodes(source), 1, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn mustache_groups_never_read_percentage_quantifiers() {
    for (source, expected) in [
        (
            "xs = [1]\nr = \"{{at least 50% x in xs: x}}\"\nr",
            json!("{{at least 50% x in xs: x}}"),
        ),
        (
            "xs = [1, 2]\nr = \"{{(at least 50% x in xs: x)}}\"\nr",
            json!("{{(at least 50% x in xs: x)}}"),
        ),
        (
            "xs = [1]\nq = (at least 50% y in xs: y > 0)\nr = '{{(at least 50% x in xs: x > 5)}} and {{xs}}'\n[q, r]",
            json!([true, "{{(at least 50% x in xs: x > 5)}} and [1]"]),
        ),
        (
            "xs = [1]\nq = (at least 50% y in xs: y > 0)\nr = \"{{`${(at least 50% x in xs: x)}`}}\"\n[q, r]",
            json!([true, "{{`true`}}"]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn template_interpolations_keep_their_top_level_reading() {
    assert_eq!(
        failure("xs = [1, 2]\nr = `${at least 50% x in xs: x > 5}`\nr"),
        "ReferenceError: at is not defined (line 2, column 1)"
    );
    assert_eq!(
        failure("xs = [1, 2, 3]\nr = f\"{at least 50% x in xs: x > 1}\"\nr"),
        "SyntaxError: Unexpected identifier 'least' in f-string expression (line 2, column 11)"
    );
    for (source, expected) in [
        (
            "xs = [1, 2]\nr = `${(at least 50% x in xs: x > 1)}`\nr",
            json!("true"),
        ),
        (
            "xs = [1, 2, 3]\nr = f\"{(exactly 33.3% x in xs: x > 2)}\"\nr",
            json!("false"),
        ),
        (
            "xs = [1, 2, 3]\nr = \"v ${(at most 50% x in xs: x > 1)}\"\nr",
            json!("v false"),
        ),
        (
            "xs = [1, 2, 3]\nr = `${[at least 50% x in xs: x > 1, 0]}`\nr",
            json!("true,0"),
        ),
        (
            "xs = [1, 2, 3]\nr = `${!(at least 50% x in xs: x > 1)}`\nr",
            json!("false"),
        ),
        (
            "def f(v) => v ? \"yes\" : \"no\"\nxs = [1, 2, 3]\nr = `n ${1 + 1} ${f(at least 50% x in xs: x > 1)}`\nr",
            json!("n 2 yes"),
        ),
    ] {
        share(source, &expected);
    }
}

#[test]
fn the_further_error_wins_and_a_tie_keeps_the_accepted_one() {
    for (source, error) in [
        (
            "r = at least 50% x in [1]:",
            "SyntaxError: Unexpected end of input (line 1, column 27)",
        ),
        (
            "r = (at least 50% x in [1]: x",
            "SyntaxError: Expected ')' but found end of input (line 1, column 30)",
        ),
        (
            "at least 50% x in [1]: x\ny = )",
            "SyntaxError: Unexpected ')' (line 2, column 6)",
        ),
        (
            "xs = [1]\nok = exactly 50% v in xs:",
            "SyntaxError: Unexpected end of input (line 2, column 26)",
        ),
        (
            "r = at least 50% x in all Foo: )",
            "SyntaxError: Unexpected ')' (line 1, column 33)",
        ),
        (
            "r = at least 50% x in [1]: x: y",
            "SyntaxError: Unexpected ':' (line 1, column 31)",
        ),
        (
            "r = at least 50% in [1]: 1",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 21)",
        ),
        (
            "r = at least 50% x in",
            "SyntaxError: Unexpected end of input (line 1, column 22)",
        ),
        (
            "r = at most 50%% x in [1]: x",
            "SyntaxError: Unexpected '%' (line 1, column 18)",
        ),
        (
            "r = exactly 50% x y in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 24)",
        ),
        (
            "r = at least % x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 21)",
        ),
        (
            "r = most 50% x in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 19)",
        ),
        (
            "r = at least 50% 5 in [1]: x",
            "SyntaxError: Unexpected keyword 'in' (line 1, column 23)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
    }
}

fn condition_nest(words: &str, depth: usize) -> String {
    format!("{}true", format!("{words} v in xs: ").repeat(depth))
}

fn grouped_nest(words: &str, depth: usize) -> String {
    format!(
        "{}true{}",
        format!("({words} v in xs: ").repeat(depth),
        ")".repeat(depth)
    )
}

#[test]
fn deep_percentage_nests_stop_at_the_level_where_counting_nests_stop() {
    thread::Builder::new()
        .stack_size(LARGE_STACK)
        .spawn(|| {
            for words in ["at least 50%", "at least 1", "exactly 50%", "exactly 1"] {
                assert!(parse(&format!("ok = {}", condition_nest(words, 61))).is_ok());
                assert!(parse(&format!("ok = {}", grouped_nest(words, 30))).is_ok());
            }
            assert_eq!(
                evaluate(&format!(
                    "xs = [1]\nok = {}\nok",
                    condition_nest("at least 50%", 40)
                )),
                json!(true)
            );
            assert_eq!(
                evaluate(&format!(
                    "xs = [1]\nok = {}\nok",
                    grouped_nest("exactly 100%", 30)
                )),
                json!(true)
            );
            let started = Instant::now();
            for depth in [62, 64, 200, 1_000, 10_000] {
                for (words, condition, grouped) in [
                    (
                        "at least 50%",
                        "SyntaxError: Unexpected keyword 'in' (line 1, column 1366)",
                        "SyntaxError: Expected ')' but found identifier 'least' (line 1, column 700)",
                    ),
                    (
                        "at least 1",
                        "SyntaxError: Unexpected keyword 'in' (line 1, column 1242)",
                        "SyntaxError: Expected ')' but found identifier 'least' (line 1, column 640)",
                    ),
                    (
                        "exactly 50%",
                        "SyntaxError: Unexpected keyword 'in' (line 1, column 1304)",
                        "SyntaxError: Expected ')' but found number 50 (line 1, column 675)",
                    ),
                    (
                        "exactly 1",
                        "SyntaxError: Unexpected keyword 'in' (line 1, column 1180)",
                        "SyntaxError: Expected ')' but found number 1 (line 1, column 615)",
                    ),
                ] {
                    assert_eq!(
                        syntax_error(&format!("ok = {}", condition_nest(words, depth))),
                        condition,
                        "{words} {depth}"
                    );
                    assert_eq!(
                        syntax_error(&format!("ok = {}", grouped_nest(words, depth))),
                        grouped,
                        "{words} {depth}"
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
            "nucleoid-percentage-quantifiers-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_read_percentage_quantifiers() {
    let file = SourceFile::new("file");
    for (program, plain, json) in [
        (
            "class Order\na = Order(late=false)\nlate = at least 50% o in Order: o.late\nb = Order(late=true)\nlate",
            "true\n",
            "true\n",
        ),
        (
            "xs = [1, 2, 3]\nif at least 50% v in xs: v > 1:\n    state = \"most\"\nstate",
            "most\n",
            "\"most\"\n",
        ),
    ] {
        for (options, expected) in [
            (&[][..], plain),
            (&["--json"][..], json),
            (&["--check"][..], ""),
        ] {
            let output = file.run(program, options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
        }
    }
    let graph = String::from_utf8(
        file.run(
            "class Order\na = Order(late=false)\nlate = at least 50% o in Order: o.late\nb = Order(late=true)\nlate",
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
            "xs = [1, 2, 3]\nif at least 50% v in xs: v > 1:\n    state = \"most\"\nstate",
            &["--graph"],
        )
        .stdout,
    )
    .unwrap();
    assert!(
        standing.contains("  if((at least 50% v in xs:v>1)) [if]\n    reads    xs\n"),
        "{standing}"
    );
    for (failing, error, checks) in [
        (
            "ok = at least 50% v in [1]:\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)\n",
            false,
        ),
        (
            "r = at least 50% x in 5: x\n",
            "TypeError: 5 is not a collection (line 1, column 1)\n",
            true,
        ),
        (
            "r = at least 150% x in [1]: x\n",
            "TypeError: percentage expects a number from 0 to 100 (line 1, column 1)\n",
            true,
        ),
    ] {
        let failed = file.run(failing, &["--json"]);
        assert!(!failed.status.success(), "{failed:?}");
        assert_eq!(String::from_utf8(failed.stderr).unwrap(), error);
        assert_eq!(file.run(failing, &["--check"]).status.success(), checks);
    }
    let session = "xs = [1, 2, 3]\nok = at least 50% x in xs: x > 1\nok\nxs.push(0)\nok\nif at most 50% x in xs: x > 1\n    state = \"half\"\n\nstate\nif false\n    state = \"never\"\nelse exactly 25% x in xs: x < 1\n    state = \"quarter\"\n\nstate\nif exactly 1 y in [1]: at least 50% x in xs: x >= 1\n    state = \"counted\"\n\nstate\nat least 50% x in xs: )\nok\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[1.0,2.0,3.0]\ntrue\ntrue\n4.0\ntrue\n\"half\"\n\"half\"\n\"quarter\"\n\"quarter\"\n\"counted\"\n\"counted\"\ntrue\n"
            } else {
                "1,2,3\ntrue\ntrue\n4\ntrue\nhalf\nhalf\nquarter\nquarter\ncounted\ncounted\ntrue\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Unexpected ')' (line 1, column 23)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn repl_headers_keep_their_accepted_buffering() {
    for (session, plain, json) in [
        (
            "exactly = v => 1\nxs = [0]\nx = 1\nr = 0\nif exactly (5)% x in xs: r = 7\nr\nif exactly [5]% x in xs: r = 8\nr\n.exit\n",
            "[function]\n0\n1\n0\n7\n7\nnull\n7\n",
            "\"[function]\"\n[0.0]\n1.0\n0.0\n7.0\n7.0\nnull\n7.0\n",
        ),
        (
            "exactly = 6\nxs = [6]\nx = 1\nr = 0\nif exactly -5% x in xs\n    r = 9\n\nr\nif exactly +5% x in xs: r = 10\nr\n.exit\n",
            "6\n6\n1\n0\n9\n9\n10\n10\n",
            "6.0\n[6.0]\n1.0\n0.0\n9.0\n9.0\n10.0\n10.0\n",
        ),
    ] {
        for (options, expected) in [
            (&["--plain"][..], plain),
            (&["--plain", "--json"][..], json),
        ] {
            let output = repl(session, options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
        }
    }
    for (condition, error) in [
        (
            "at least 50% x in xs",
            "SyntaxError: Expected ':' but found identifier 'least' (line 1, column 7)\n",
        ),
        (
            "exactly 1 x in xs",
            "SyntaxError: Expected ':' but found number 1 (line 1, column 12)\n",
        ),
    ] {
        let output = repl(
            &format!("xs = [1, 2]\nr = 0\nif {condition}\n    r = 1\n\nr\n.exit\n"),
            &["--plain"],
        );
        assert!(output.status.success(), "{output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.ends_with("1,2\n0\n1\n1\n"), "{condition} {stdout}");
        assert_eq!(String::from_utf8(output.stderr).unwrap(), error);
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.217.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-217-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(writes_percentage(&record.code), "{}", record.id);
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
    let program = parse_program("r = at least 50% x in [1]: x").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: expression("(at least 50% x in [1]: x)"),
        }]
    );
    assert_eq!(
        expression("(at least 50% x in [1, 2]: x) && true"),
        Expr::Logical {
            operator: LogicalOp::And,
            left: Box::new(counted(
                Counting::AtLeastPercent,
                number(50.0),
                "x",
                Expr::List(vec![number(1.0), number(2.0)]),
                name("x")
            )),
            right: Box::new(Expr::Bool(true)),
        }
    );
    assert_eq!(
        expression("(exactly p% x in xs: x && true)"),
        counted(
            Counting::ExactlyPercent,
            name("p"),
            "x",
            name("xs"),
            expression("x && true")
        )
    );
    assert_eq!(
        expression("[at most 25% x in xs: x, at most 25 x in xs: x]"),
        Expr::List(vec![
            counted(
                Counting::AtMostPercent,
                number(25.0),
                "x",
                name("xs"),
                name("x")
            ),
            counted(Counting::AtMost, number(25.0), "x", name("xs"), name("x")),
        ])
    );
}

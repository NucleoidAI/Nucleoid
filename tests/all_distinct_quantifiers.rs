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
    "Nucleoid keeps an all distinct quantifier live as instances join and change",
    "Nucleoid reads an enclosing binder in the key of an all distinct quantifier",
    "Nucleoid applies all distinct quantifiers in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str = "Nucleoid states that no two members share a key with all distinct";
const README_TITLE: &str = "All-distinct quantifiers give every passenger a seat of their own";
const EXAMPLES_TITLE: &str = "All-distinct quantifiers keep tags unique whatever their case";
const LARGE_STACK: usize = 64 * 1024 * 1024;

struct Counterpart {
    title: &'static str,
    line: &'static str,
    spelling: &'static str,
    detour: &'static str,
    arguments: Option<(&'static str, &'static str, usize)>,
    before: usize,
    after: usize,
    detoured: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        line: "numbered = all distinct a in Account: a.number",
        spelling: "numbered = Account.distinct(.number).length == Account.length",
        detour: "numbered = `${Account.map(.number).distinct()}` == `${Account.map(.number)}`",
        arguments: None,
        before: 68,
        after: 64,
        detoured: 58,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        line: "untied = all r in played: all distinct b in Bidder: b.bids[r]",
        spelling: "untied = all r in played: Bidder.map(.bids)[:, r].distinct().length == Bidder.length",
        detour: "untied = all r in played: `${Bidder.map(.bids)[:, r].distinct()}` == `${Bidder.map(.bids)[:, r]}`",
        arguments: None,
        before: 110,
        after: 100,
        detoured: 91,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        line: "$Repo.short = all distinct c in $Repo.commits: c[:$Repo.width]",
        spelling: "$Repo.short = $Repo.commits[:, :$Repo.width].distinct().length == $Repo.commits.length",
        detour: "$Repo.short = `${$Repo.commits[:, :$Repo.width].distinct()}` == `${$Repo.commits[:, :$Repo.width]}`",
        arguments: Some(("Repo(width=3, commits=", "Repo(width=3 commits=", 1)),
        before: 101,
        after: 94,
        detoured: 81,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        line: "unique = k -> all distinct c in Commit: c.id[:k]",
        spelling: "unique = k -> Commit.map(.id)[:, :k].distinct().length == Commit.length",
        detour: "unique = k -> `${Commit.map(.id)[:, :k].distinct()}` == `${Commit.map(.id)[:, :k]}`",
        arguments: None,
        before: 81,
        after: 71,
        detoured: 61,
    },
    Counterpart {
        title: README_TITLE,
        line: "seated = all distinct p in Passenger: `${p.row}${p.seat}`",
        spelling: "seated = Passenger.distinct(p -> `${p.row}${p.seat}`).length == Passenger.length",
        detour: "seated = `${Passenger.map(p -> p.row + p.seat).distinct()}` == `${Passenger.map(p -> p.row + p.seat)}`",
        arguments: Some((", seat=", " seat=", 4)),
        before: 81,
        after: 78,
        detoured: 70,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        line: "clean = every distinct t in tags: t.toLowerCase()",
        spelling: "clean = tags.distinct(t -> t.toLowerCase()).length == tags.length",
        detour: "clean = tags.distinct(t -> `${t.toLowerCase()}`).length == tags.length",
        arguments: None,
        before: 57,
        after: 50,
        detoured: 53,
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

fn interpolations<'a>(raw: &'a str, opener: &str) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut start = 0;
    while let Some(open) = raw[start..].find(opener) {
        let begin = start + open + opener.len();
        if opener == "{" && raw[begin..].starts_with('{') {
            start = begin + 1;
            continue;
        }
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

fn named(spanned: &Spanned, words: &[&str]) -> bool {
    matches!(&spanned.token, Token::Identifier(name) if words.contains(&name.as_str()))
}

fn opens_distinct(tokens: &[Spanned], index: usize) -> bool {
    matches!(
        &tokens[index..],
        [word, distinct, binder, keyword, ..]
            if named(word, &["all", "every"])
                && named(distinct, &["distinct"])
                && matches!(binder.token, Token::Identifier(_))
                && keyword.token == Token::Keyword(Keyword::In)
    )
}

fn distinct_prefixes(source: &str) -> usize {
    let Ok(tokens) = tokenize(source) else {
        return 0;
    };
    let mut found = 0;
    for (index, token) in tokens.iter().enumerate() {
        if opens_distinct(&tokens, index) {
            found += 1;
        }
        let nested = match &token.token {
            Token::Template(raw) | Token::StringTemplate(raw) => interpolations(raw, "${"),
            Token::FString(raw) => interpolations(raw, "{"),
            _ => Vec::new(),
        };
        for interpolation in nested {
            found += distinct_prefixes(interpolation);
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

fn distinct_nodes(source: &str) -> usize {
    parse(source).map_or(0, |statements| {
        format!("{statements:?}")
            .matches("Quantified { quantifier: Distinct,")
            .count()
    })
}

fn writes_distinct(source: &str) -> bool {
    distinct_nodes(source) > 0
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
            title: "all distinct quantifier".to_string(),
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

fn distinct(source: &str, expected: &serde_json::Value) {
    assert!(writes_distinct(source), "{source}");
    assert_eq!(evaluate(source), *expected, "{source}");
}

fn same_failure(written: &str, spelled: &str) -> String {
    assert!(writes_distinct(written), "{written}");
    assert!(!writes_distinct(spelled), "{spelled}");
    let error = failure(written);
    assert_eq!(error, failure(spelled), "{written}");
    error
}

fn simple(collection: &str) -> bool {
    collection
        .chars()
        .all(|character| character.is_alphanumeric() || "_.$".contains(character))
}

fn rebind(key: &str, binder: &str, other: &str) -> String {
    let flush = |word: &mut String, after_dot: bool, rebound: &mut String| {
        if word == binder && !after_dot {
            rebound.push_str(other);
        } else {
            rebound.push_str(word);
        }
        word.clear();
    };
    let mut rebound = String::new();
    let mut word = String::new();
    let mut after_dot = false;
    let mut previous = ' ';
    for character in key.chars() {
        if character.is_alphanumeric() || character == '_' || character == '$' {
            if word.is_empty() {
                after_dot = previous == '.';
            }
            word.push(character);
        } else {
            flush(&mut word, after_dot, &mut rebound);
            rebound.push(character);
        }
        previous = character;
    }
    flush(&mut word, after_dot, &mut rebound);
    rebound
}

#[derive(Default)]
struct Spellings {
    written: String,
    every: String,
    called: String,
    counted: String,
}

fn closing(text: &str) -> usize {
    let mut depth = 0_usize;
    for (index, character) in text.char_indices() {
        match character {
            '‹' => depth += 1,
            '›' => {
                depth -= 1;
                if depth == 0 {
                    return index;
                }
            }
            _ => {}
        }
    }
    panic!("a marked quantifier closes: {text}")
}

fn spellings(template: &str) -> Spellings {
    let mut spelled = Spellings::default();
    let mut rest = template;
    while let Some(open) = rest.find('‹') {
        let close = open + closing(&rest[open..]);
        let head = &rest[..open];
        let inner = &rest[open + '‹'.len_utf8()..close];
        let (binder, tail) = inner.split_once(" in ").expect("a binder and in");
        let (collection, key) = tail.split_once(": ").expect("a collection and its colon");
        let keys = spellings(key);
        let receiver = if simple(collection) {
            collection.to_string()
        } else {
            format!("({collection})")
        };
        let other = format!("{binder}2");
        let renamed = rebind(&keys.counted, binder, &other);
        for (spelling, text) in [
            (
                &mut spelled.written,
                format!("all distinct {binder} in {collection}: {}", keys.written),
            ),
            (
                &mut spelled.every,
                format!("every distinct {binder} in {collection}: {}", keys.every),
            ),
            (
                &mut spelled.called,
                format!(
                    "({receiver}.distinct({binder} -> {}).length == {receiver}.length)",
                    keys.called
                ),
            ),
            (
                &mut spelled.counted,
                format!(
                    "(all {binder} in {collection}: exactly 1 {other} in {collection}: ({renamed}) == ({}))",
                    keys.counted
                ),
            ),
        ] {
            spelling.push_str(head);
            spelling.push_str(&text);
        }
        rest = &rest[close + '›'.len_utf8()..];
    }
    for spelling in [
        &mut spelled.written,
        &mut spelled.every,
        &mut spelled.called,
        &mut spelled.counted,
    ] {
        spelling.push_str(rest);
    }
    spelled
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Twin {
    Both,
    Called,
    Counted,
}

fn same_as_twins(template: &str, twin: Twin) -> Result<serde_json::Value, String> {
    let shapes = spellings(template);
    let quantifiers = template.matches('‹').count();
    assert_eq!(
        distinct_nodes(&shapes.written),
        quantifiers,
        "{}",
        shapes.written
    );
    assert_eq!(
        distinct_nodes(&shapes.every),
        quantifiers,
        "{}",
        shapes.every
    );
    let result = outcome(&shapes.written);
    assert_eq!(outcome(&shapes.every), result, "{}", shapes.every);
    assert_eq!(
        outcome(&format!("{}\n", shapes.written)),
        result,
        "{} with a final newline",
        shapes.written
    );
    if twin != Twin::Counted {
        assert!(!writes_distinct(&shapes.called), "{}", shapes.called);
        assert_eq!(
            result,
            outcome(&shapes.called),
            "{}\n{}",
            shapes.written,
            shapes.called
        );
    }
    if twin != Twin::Called {
        assert!(!writes_distinct(&shapes.counted), "{}", shapes.counted);
        assert_eq!(
            result,
            outcome(&shapes.counted),
            "{}\n{}",
            shapes.written,
            shapes.counted
        );
    }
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

fn sequences(length: usize) -> Vec<Vec<u8>> {
    let mut all = vec![Vec::new()];
    let mut layer: Vec<Vec<u8>> = vec![Vec::new()];
    for _ in 0..length {
        layer = layer
            .iter()
            .flat_map(|prefix| {
                (0..3_u8).map(move |item| {
                    let mut next = prefix.clone();
                    next.push(item);
                    next
                })
            })
            .collect();
        all.extend(layer.iter().cloned());
    }
    all
}

fn unique(keys: impl IntoIterator<Item = u8>) -> bool {
    let mut seen = Vec::new();
    for key in keys {
        if seen.contains(&key) {
            return false;
        }
        seen.push(key);
    }
    true
}

fn joined(items: &[u8]) -> String {
    items
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<String>>()
        .join(", ")
}

fn with_arguments(source: &str, arguments: Option<(&str, &str, usize)>) -> String {
    match arguments {
        Some((written, spelled, count)) => {
            assert_eq!(source.matches(written).count(), count, "{written}");
            source.replace(written, spelled)
        }
        None => source.to_string(),
    }
}

#[test]
fn only_the_new_cases_write_all_distinct_quantifiers_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_distinct(&case.source), new, "{}", case.title);
        assert_eq!(
            distinct_prefixes(&case.source),
            usize::from(new),
            "{}",
            case.title
        );
        if !new {
            continue;
        }
        written += 1;
        assert_eq!(distinct_nodes(&case.source), 1, "{}", case.title);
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
    assert_eq!(assertions, 14);
    assert_eq!(returns, 6);
    assert_eq!(cases, 1810);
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
        let spelled = with_arguments(
            &case.source.replace(counterpart.line, counterpart.spelling),
            counterpart.arguments,
        );
        assert!(!writes_distinct(&spelled), "{}", counterpart.title);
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
    assert_eq!((before, after), (498, 457));
}

#[test]
fn the_template_detours_run_as_the_cases_and_count_as_the_proposal_records() {
    let documents = documents();
    let mut below = 0;
    for counterpart in &COUNTERPARTS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == counterpart.title)
            .unwrap_or_else(|| panic!("{} is in its document", counterpart.title));
        let detoured = with_arguments(
            &case.source.replace(counterpart.line, counterpart.detour),
            counterpart.arguments,
        );
        assert!(!writes_distinct(&detoured), "{}", counterpart.title);
        assert!(
            spanned(counterpart.detour)
                .iter()
                .any(|spanned| matches!(spanned.token, Token::Template(_))),
            "{}",
            counterpart.title
        );
        assert_eq!(
            lexer_tokens(&detoured),
            counterpart.detoured,
            "{}",
            counterpart.title
        );
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        let detour = common::Case {
            title: case.title.clone(),
            source: detoured,
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions.len()),
            run_checked(&detour, assertions.len()),
            "{}",
            counterpart.title
        );
        below += usize::from(counterpart.after < counterpart.detoured);
    }
    assert_eq!(below, 1);
    assert_eq!(
        evaluate("`${[1, \"1\"]}` == `${[1, 1]}`"),
        json!(true),
        "a whole-template comparison compares renderings"
    );
    assert_eq!(evaluate("all distinct x in [1, \"1\"]: x"), json!(true));
}

#[test]
fn the_new_cases_stand_after_nuc_210_and_before_nuc_177() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid returns comma separated values from a hypothetical in a braced lambda and at the top level",
            "Nucleoid interpolates f-strings and keeps them live",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid returns comma separated values as one list",
            "Nucleoid interpolates f-strings and string templates",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Comma-separated return values report whether a payment went through",
            "F-strings and string templates keep a shop's price tags live",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Comma-separated return values report a transfer that would empty a bin",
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
            positions.windows(2).all(|pair| pair[0] + 1 == pair[1]),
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
        .split_once("### All-distinct quantifiers\n\n```\n")
        .expect("the language reference documents all-distinct quantifiers");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("false"));
    for line in [
        "[NUC 204](nuc-0204.md)",
        "all distinct name in coll: key        true when no two members give equal keys (NUC 204)",
        "every distinct name in coll: key      the same quantifier as all distinct (NUC 204)",
        "[all-distinct quantifiers](../nucleoid.spec.md#all-distinct-quantifiers)",
        "| An `all distinct` or `every distinct` quantifier over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let groups = reference.find("\n### Quantifier binder groups\n").unwrap();
    let distinct = reference.find("\n### All-distinct quantifiers\n").unwrap();
    let hypotheticals = reference.find("\n### Hypotheticals\n").unwrap();
    assert!(groups < distinct && distinct < hypotheticals);
    let paired = reference
        .find("\nany x in xs, y in ys: condition ")
        .unwrap();
    let summary = reference.find("\nall distinct name in coll: key ").unwrap();
    let every = reference
        .find("\nevery distinct name in coll: key ")
        .unwrap();
    let grouped = reference
        .find("\n(all name in collection: condition) ")
        .unwrap();
    assert!(paired < summary && summary < every && every < grouped);
    assert!(include_str!("../FEATURES.md").contains("[NUC 204](docs/nuc-0204.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 204](nuc-0204.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let groups = specification
        .find("\n## Quantifier binder groups\n")
        .unwrap();
    let paths = specification
        .find("\n## Transitive property paths\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## All-distinct quantifiers\n")
        .expect("the specification states all-distinct quantifiers");
    assert!(groups < before.len() && before.len() < paths);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/all_distinct_quantifiers.rs`"));
    assert!(contract.contains("[NUC 204](docs/nuc-0204.md)"));
    assert!(!contract.contains("```"));
}

#[test]
fn an_all_distinct_quantifier_builds_one_quantified_node_that_renders_grouped() {
    let expected = quantified(
        Quantifier::Distinct,
        "v",
        name("xs"),
        binary(BinaryOp::Modulo, name("v"), number(2.0)),
    );
    assert_eq!(expression("(all distinct v in xs: v % 2)"), expected);
    assert_eq!(expression("(all distinct v in xs:v%2)"), expected);
    assert_eq!(expression("(every distinct v in xs: v % 2)"), expected);
    assert_eq!(expected.to_string(), "(all distinct v in xs:v%2)");
    assert_eq!(Quantifier::Distinct.as_str(), "all distinct");
    for (source, canonical) in [
        (
            "r = all distinct v in xs: v % 2",
            "r=(all distinct v in xs:v%2)",
        ),
        (
            "r = every distinct v in xs: v % 2",
            "r=(all distinct v in xs:v%2)",
        ),
        (
            "r = all distinct o in Order: o.code",
            "r=(all distinct o in Order:o.code)",
        ),
        (
            "r = all t in Team: all distinct w in t.members: w.desk",
            "r=(all t in Team:(all distinct w in t.members:w.desk))",
        ),
        (
            "r = all distinct t in Team: all distinct w in t.members: w.desk",
            "r=(all distinct t in Team:(all distinct w in t.members:w.desk))",
        ),
        (
            "r = all distinct s in why c |> stated: s.holds",
            "r=(all distinct s in c|>why|>stated:s.holds)",
        ),
        (
            "r = (all distinct v in xs: v) ?? false",
            "r=((all distinct v in xs:v)??false)",
        ),
        (
            "r = !(all distinct v in xs: v)",
            "r=!(all distinct v in xs:v)",
        ),
        (
            "r = all distinct distinct in xs: distinct",
            "r=(all distinct distinct in xs:distinct)",
        ),
        (
            "r = all distinct x in xs: none y in xs: y > x",
            "r=(all distinct x in xs:(none y in xs:y>x))",
        ),
        (
            "$C.p = all distinct x in $C.items: x % $C.k",
            "$C.p=(all distinct x in $C.items:x%$C.k)",
        ),
        (
            "r = all distinct x in xs: [x, x > 1]",
            "r=(all distinct x in xs:[x,x>1])",
        ),
    ] {
        let statements = tree(source);
        assert_eq!(generate_all(&statements), canonical, "{source}");
        assert_eq!(tree(canonical), statements, "{source}");
    }
    for window in [
        "all distinct v in",
        "every distinct v in",
        "all distinct distinct in",
    ] {
        let tokens = spanned(window);
        assert_eq!(
            Quantifier::starting(&tokens[0].token, &tokens[1].token, &tokens[2].token),
            None,
            "{window}"
        );
        assert!(Counting::starting(&tokens).is_none(), "{window}");
    }
    let tokens = spanned("all distinct in xs");
    assert_eq!(
        Quantifier::starting(&tokens[0].token, &tokens[1].token, &tokens[2].token),
        Some(Quantifier::All)
    );
}

#[test]
fn an_all_distinct_quantifier_holds_when_no_two_keys_match() {
    for items in sequences(4) {
        let list = joined(&items);
        let plain = json!(unique(items.iter().copied()));
        let parity = json!(unique(items.iter().map(|item| item % 2)));
        let population: String = items.iter().map(|item| format!("C(v={item})\n")).collect();
        for (key, expected) in [("v", &plain), ("v % 2", &parity)] {
            distinct(
                &format!("xs = [{list}]\nr = all distinct v in xs: {key}\nr"),
                expected,
            );
            distinct(&format!("all distinct v in [{list}]: {key}"), expected);
            distinct(&format!("every distinct v in [{list}]: {key}"), expected);
            distinct(
                &format!("class C\n{population}r = all distinct c in C: c.{key}\nr"),
                expected,
            );
        }
    }
    for (source, expected) in [
        ("xs = [1, 5, 7]\nall distinct v in xs: v % 5", json!(true)),
        ("xs = [1, 5, 7]\nall distinct v in xs: v % 3", json!(false)),
        ("all distinct x in []: x", json!(true)),
        ("all distinct x in [7]: x", json!(true)),
        ("all distinct x in [0/0, 0/0]: x", json!(true)),
        ("all distinct x in [[1, 2], [1, 2]]: x", json!(false)),
        ("all distinct x in [[1, 2], [2, 1]]: x", json!(true)),
        ("all distinct x in [[1, [2]], [1, [2]]]: x", json!(false)),
        (
            "all distinct x in [{a: 1, b: 2}, {b: 2, a: 1}]: x",
            json!(false),
        ),
        ("all distinct x in [{a: 1}, {a: 2}]: x", json!(true)),
        ("all distinct x in [{a: [1]}, {a: [1]}]: x", json!(false)),
        ("all distinct x in [{a: 1}, {a: 1, b: 2}]: x", json!(true)),
        ("o = {k: 1}\nall distinct x in [o, o]: x", json!(false)),
        ("o = {k: 1}\nall distinct x in [o, {k: 1}]: x", json!(false)),
        ("f = x -> x\nall distinct v in [f, f]: v", json!(true)),
        ("all distinct v in [/a/, /a/]: v", json!(true)),
        (
            "class C\na = C()\nall distinct v in [a, a]: v",
            json!(false),
        ),
        ("class C\nall distinct v in [C(), C()]: v", json!(true)),
        ("all distinct v in [null, null]: v", json!(false)),
        ("all distinct v in [undefined, null]: v", json!(false)),
        ("all distinct v in [0, -0]: v", json!(false)),
        ("all distinct v in [1, \"1\", true]: v", json!(true)),
        ("all distinct v in [true, 1]: v", json!(true)),
        ("all distinct x in [\"a\", \"A\"]: x", json!(true)),
        ("all distinct x in [1.5, 3/2]: x", json!(false)),
        ("all distinct x in 0..<4: x % 3", json!(false)),
        ("all distinct x in 0..<3: x % 3", json!(true)),
        ("all distinct x in [1, 2]: undefined", json!(false)),
        ("xs = [1, 2]\nall distinct x in xs: \"k\" + x", json!(true)),
        (
            "class C\nC(k=1)\nC(k=2)\nC(k=3)\nall distinct c in C: c.k % 2",
            json!(false),
        ),
        ("class C\nall distinct c in C: c.k", json!(true)),
        (
            "class C\nC(k=1)\ncs = C\nall distinct c in cs: c.k",
            json!(true),
        ),
        (
            "a = 1\nb = a + 2\nc = b * 2\nall distinct s in why c: s.node",
            json!(true),
        ),
        (
            "x = 9\nxs = [1, 2, 3]\nr = all distinct x in xs: x\n[r, x]",
            json!([true, 9]),
        ),
        ("xs = [5, 5]\n(all distinct v in xs: v) ?? 0", json!(false)),
        ("xs = null\n(all distinct v in xs: v) ?? 0", json!(0)),
        (
            "xs = [[1], [2, 3]]\nr = all distinct v in xs: v.length\nxs.push([4])\nr",
            json!(false),
        ),
        (
            "xs = [[1, 2], [2, 3]]\nr = all distinct x in xs: x[0]\nxs.push([1, 9])\nr",
            json!(false),
        ),
        ("r = all distinct v in [null]: v\nr", json!(true)),
        ("r = all distinct v in [null, null]: v\nr", json!(null)),
        ("r = all distinct v in [null, 1]: v\nr", json!(null)),
        (
            "r = all distinct x in [\"\", 0, false, null]: x\nr",
            json!(null),
        ),
        (
            "o = {}\nr = all distinct x in [1, 2]: o.missing\nr",
            json!(false),
        ),
    ] {
        distinct(source, &expected);
    }
    for list in [
        "[0/0, 0/0]",
        "[[1, 2], [1, 2]]",
        "[{a: 1, b: 2}, {b: 2, a: 1}]",
        "[0, -0]",
        "[1, \"1\", true]",
        "[\"go\", \"GO\", \"go\"]",
        "[[1, [2]], [1, [3]]]",
        "[1.5, 3/2]",
    ] {
        let source =
            format!("xs = {list}\n[all distinct x in xs: x, xs.distinct().length == xs.length]");
        let result = evaluate(&source);
        assert_eq!(result[0], result[1], "{source}");
    }
    for (written, spelled, expected) in [
        (
            "xs = [null]\nr = all distinct x in xs: x\nr",
            "xs = [null]\nr = xs.distinct(x -> x).length == xs.length\nr",
            [json!(true), json!(null)],
        ),
        (
            "xs = [5]\nr = all distinct x in xs: x.foo()\nr",
            "xs = [5]\nr = xs.distinct(x -> x.foo()).length == xs.length\nr",
            [
                json!(true),
                json!("TypeError: number.foo is not a function (line 2, column 1)"),
            ],
        ),
    ] {
        assert_eq!(evaluate(written), expected[0], "{written}");
        let twin = outcome(spelled).unwrap_or_else(serde_json::Value::String);
        assert_eq!(twin, expected[1], "{spelled}");
    }
}

#[test]
fn every_all_distinct_quantifier_answers_as_its_accepted_spellings() {
    for items in sequences(3) {
        let list = joined(&items);
        let holds = unique(items.iter().copied());
        let population: String = items.iter().map(|item| format!("C(v={item})\n")).collect();
        for (template, twin, expected) in [
            (
                format!("xs = [{list}]\nr = ‹x in xs: x›\nr"),
                Twin::Both,
                Some(json!(holds)),
            ),
            (
                format!("r = ‹x in [{list}]: x›\nr"),
                Twin::Both,
                Some(json!(holds)),
            ),
            (
                format!("xs = [{list}]\n‹x in xs: x›"),
                Twin::Both,
                Some(json!(holds)),
            ),
            (
                format!("xs = [{list}]\nf = k -> ‹x in xs: x + k›\nf(1)"),
                Twin::Counted,
                Some(json!(holds)),
            ),
            (
                format!("def f(xs):\n    return ‹x in xs: x›\nf([{list}])"),
                Twin::Both,
                Some(json!(holds)),
            ),
            (
                format!("xs = [{list}]\nr = 0\nif ‹x in xs: x›:\n    r = 1\nr"),
                Twin::Both,
                Some(json!(u8::from(holds))),
            ),
            (
                format!("xs = [{list}]\nr = 0\nif ‹x in xs: x›\n    r = 1\nr"),
                Twin::Both,
                Some(json!(u8::from(holds))),
            ),
            (
                format!("xs = [{list}]\nr = [‹x in xs: x›, 7]\nr"),
                Twin::Both,
                Some(json!([holds, 7])),
            ),
            (
                format!("xs = [{list}]\nr = (‹x in xs: x›) ? \"unique\" : \"shared\"\nr"),
                Twin::Both,
                Some(json!(if holds { "unique" } else { "shared" })),
            ),
            (
                format!("xs = [{list}]\nr = all t in [0, 1]: ‹x in xs: x * t›\nr"),
                Twin::Counted,
                None,
            ),
            (
                format!("xs = [{list}]\nr = any t in [1, 2]: ‹x in xs: x % t›\nr"),
                Twin::Counted,
                None,
            ),
            (
                format!("class K\nk = K(items=[{list}])\n$K.p = ‹x in $K.items: x›\nk.p"),
                Twin::Both,
                Some(json!(holds)),
            ),
            (
                format!(
                    "class B(items):\n    this.items = items\n    def p() => ‹x in this.items: x›\nB([{list}]).p()"
                ),
                Twin::Both,
                Some(json!(holds)),
            ),
            (
                format!("class C\n{population}r = ‹c in C: c.v›\nr"),
                Twin::Both,
                Some(json!(holds)),
            ),
            (
                format!("xs = [{list}]\nr = [n for n in [1] if ‹y in xs: y›]\nr"),
                Twin::Both,
                Some(if holds { json!([1]) } else { json!([]) }),
            ),
            (
                format!("xs = [{list}]\nr = ‹x in xs: ‹y in xs: y››\nr"),
                Twin::Called,
                None,
            ),
            (
                format!("xs = [{list}]\nr = ‹x in xs: x % 2›\nr"),
                Twin::Both,
                Some(json!(unique(items.iter().map(|item| item % 2)))),
            ),
        ] {
            let result = same_as_twins(&template, twin);
            if let Some(expected) = expected {
                assert_eq!(result, Ok(expected), "{template}");
            }
        }
        let shapes = spellings(&format!("xs = [{list}]\nr = ‹x in xs: x›\nr"));
        assert!(steps(&shapes.written) <= steps(&shapes.called), "{list}");
    }
    for template in [
        "xs = [1, 2, 3]\nr = ‹x in xs: x % 2›\nr",
        "class W\nlog = []\nr = ‹w in W: w.desk›\nlog.push(r)\na = W(desk=1)\nlog.push(r)\nb = W(desk=2)\nlog.push(r)\nc = W(desk=1)\nlog.push(r)\nc.desk = 3\nlog.push(r)\nlog",
        "class W\na = W(desk=1)\nb = W(desk=2)\nc = W(desk=3)\nlog = []\nr = ‹w in W: w.desk›\nlog.push(r)\nb.desk = 1\nlog.push(r)\na.desk = 4\nlog.push(r)\nlog",
        "xs = [\"a\", \"\", \"b\", 0, 1, []]\nr = ‹x in xs: x›\nr",
        "class O\n$O.ready = ‹l in $O.lines: l.sku›\no = O(lines=[{sku: 1}, {sku: 2}, {sku: 1}])\nlog = []\nlog.push(o.ready)\no.lines = [{sku: 1}, {sku: 2}]\nlog.push(o.ready)\nlog",
        "zs = [3, 4, 1]\nif false:\n    pick = \"none\"\nelse if ‹v in zs: v›:\n    pick = \"else if\"\nelse:\n    pick = \"other\"\npick",
        "zs = [3, 4, 1]\nif ‹v in zs: v›: same = \"same line\"\nsame",
        "xs = [1, 2, 3]\nr = !‹x in xs: x›\nr",
        "xs = [1, 2, 3]\ny = false\nr = (‹x in xs: x›) && y\nr",
        "xs = [1, 2, 3]\ndef f(a, b) => [a, b]\nf(‹x in xs: x›, 5)",
        "log = []\ndef note(x):\n    log.push(x)\n    return x\nr := ‹x in [1, 2, 3]: note(x)›\n[r, log]",
        "class W\na = W(desk=1)\nb = W(desk=2)\nr = ‹w in W: w.desk›\nif not r: throw \"shared\"\ntry: b.desk = 1 catch: pass\n[r, b.desk]",
        "xs = [1, 2, 3]\nt = `n ${(‹x in xs: x›)} y`\nxs.push(1)\nt",
        "xs = [1, 2, 3]\nt = f\"n {(‹x in xs: x›)} y\"\nt",
        "xs = [1, 2, 3]\nt = \"n ${(‹x in xs: x›)} y\"\nt",
        "xs = [1, 2, 3]\nr is ‹x in xs: x›\nr",
        "xs = [[1, 2, 3], [0, 0, 5]]\nr = [‹v in row: v› for row in xs]\nr",
        "xs = [1, 2, 3]\nr = ‹distinct in xs: distinct›\nr",
        "distinct = [1, 2, 1]\nr = ‹x in distinct: x›\nr",
        "xs = [1, 2, 3]\nr = ‹x in xs: x > 1 ? true : false›\nr",
        "os = [{a: 1, b: 0}, {a: 2, b: 0}, {a: 1, b: 1}]\nr = ‹o in os: o.{a}.a›\nr",
        "xs = [1, 2, 3]\nr = xs.filter(y -> ‹x in xs: x›)\nr",
        "class W\nW(h=50)\nW(h=30)\nr = ‹w in W: w.h›\nW(h=10)\nW(h=50)\nr",
        "r = ‹x in 1..<5: x % 3›\nr",
        "r = ‹x in 1..<4: x % 3›\nr",
        "xs = [[1, 2], [2, 1], [1, 2]]\nr = ‹x in xs: x›\nr",
        "xs = [{a: 1}, {a: 2}, {a: 1}]\nr = ‹x in xs: x.a›\nr",
        "xs = [\"Tea\", \"tea\"]\nr = ‹x in xs: x.toLowerCase()›\nr",
    ] {
        let _: Result<serde_json::Value, String> = same_as_twins(template, Twin::Called);
    }
    assert_eq!(
        same_as_twins(
            "class W\nW(h=50)\nW(h=30)\nW(h=45)\ndef spread(k) => ‹w in W: w.h % k›\n[spread(10), spread(7)]",
            Twin::Counted
        ),
        Ok(json!([false, true]))
    );
    assert_eq!(
        outcome(&spellings("class W\nW(h=50)\nW(h=30)\nW(h=45)\ndef spread(k) => ‹w in W: w.h % k›\n[spread(10), spread(7)]").called),
        Err("ReferenceError: k is not defined (line 6, column 1)".to_string())
    );
}

#[test]
fn keys_are_evaluated_in_member_order_until_the_first_repeat() {
    let log = "log = []\ndef key(v):\n    log.push(v)\n    return v % 3\n";
    for (collection, expected) in [
        ("[1, 2, 4, 5]", json!([false, [1, 2, 4]])),
        ("[3, 1, 2]", json!([true, [3, 1, 2]])),
        ("[1, 4]", json!([false, [1, 4]])),
        ("[5]", json!([true, []])),
        ("[]", json!([true, []])),
    ] {
        distinct(
            &format!("{log}r = all distinct x in {collection}: key(x)\n[r, log]"),
            &expected,
        );
    }
    for (written, any) in [
        (
            "xs = [1, 2, 3, 4, 5, 6, 7, 8, 9]\nr = all distinct x in xs: x",
            "xs = [1, 2, 3, 4, 5, 6, 7, 8, 9]\nr = all x in xs: x > 0",
        ),
        (
            "xs = [1, 2, 1, 3]\nr = all distinct x in xs: x",
            "xs = [1, 2, 0, 3]\nr = all x in xs: x > 0",
        ),
        (
            "xs = [4, 4, 5]\nr = all distinct x in xs: x",
            "xs = [4, 0, 5]\nr = all x in xs: x > 0",
        ),
        (
            "xs = []\nr = all distinct x in xs: x",
            "xs = []\nr = all x in xs: x",
        ),
        (
            "class Seat\nSeat(n=1)\nSeat(n=2)\nSeat(n=3)\nr = all distinct s in Seat: s.n",
            "class Seat\nSeat(n=1)\nSeat(n=2)\nSeat(n=3)\nr = all s in Seat: s.n > 0",
        ),
    ] {
        assert_eq!(steps(written), steps(any), "{written}");
    }
    assert_eq!(
        steps("xs = [5]\nr = all distinct x in xs: x") + 1,
        steps("xs = [5]\nr = all x in xs: x")
    );
    let calls = "log = []\ndef items():\n    log.push(1)\n    return [1, 2, 3]\nr := ‹x in items(): x›\n[r, log.length]";
    let shapes = spellings(calls);
    assert_eq!(evaluate(&shapes.written), json!([true, 1]));
    assert_eq!(evaluate(&shapes.called), json!([true, 2]));
    for (source, expected) in [
        (
            "r = all distinct x in [1, 1, \"a\"]: x > 0 ? x : x.foo()\nr",
            Ok(json!(false)),
        ),
        (
            "r = all distinct x in [1, 2, \"a\"]: x > 0 ? x : x.foo()\nr",
            Err("TypeError: a.foo is not a function (line 1, column 1)"),
        ),
        (
            "r = all distinct x in [1, 2, \"a\"]: x > 0 || x.foo()\nr",
            Ok(json!(false)),
        ),
        ("r = all distinct x in [\"a\"]: x.foo()\nr", Ok(json!(true))),
    ] {
        assert!(writes_distinct(source), "{source}");
        assert_eq!(
            outcome(source),
            expected.map_err(ToString::to_string),
            "{source}"
        );
    }
}

#[test]
fn keys_that_change_objects_earlier_keys_hold_give_what_their_twins_give() {
    let records = "o = {k: 1}\np = {k: 2}\n";
    let changing = |change: &str, returned: &str, collection: &str, tail: &str| {
        format!(
            "{records}def key(v):\n    if v == {change}\n    return {returned}\nr = ‹x in {collection}: key(x)›\n{tail}"
        )
    };
    let wrap = "def wrap(v, n):\n    return (0..<n).reduce((acc, i) -> [acc], v)\n";
    for (template, expected) in [
        (
            changing("2:\n        o.k = 2", "v == 1 ? o : p", "[1, 2]", "[r, o.k, p.k]"),
            json!([false, 2, 2]),
        ),
        (
            format!(
                "{records}q = {{k: 3}}\ndef key(v):\n    if v == 3:\n        o.k = 2\n    return v == 1 ? o : v == 2 ? p : q\nr = ‹x in [1, 2, 3]: key(x)›\n[r, o.k]"
            ),
            json!([false, 2]),
        ),
        (
            "class Box\na = Box(tag={k: 1})\nb = Box(tag={k: 2})\ndef key(box):\n    if box == b:\n        a.tag.k = 2\n    return box.tag\nr = ‹x in Box: key(x)›\n[r, a.tag.k]".to_string(),
            json!([false, 2]),
        ),
        (
            "o = {k: 1}\np = {k: 1, j: 1}\ndef key(v):\n    if v == 2:\n        o.j = 1\n    return v == 1 ? [o, 0] : [p, 0]\nr = ‹x in [1, 2]: key(x)›\n[r, o.j]".to_string(),
            json!([false, 1]),
        ),
        (
            "o = {k: 1}\np = {k: 1, j: 1}\ndef key(v):\n    if v == 2:\n        o.j = 1\n    return v == 1 ? [[o], 0] : [[p], 0]\nr = ‹x in [1, 2]: key(x)›\n[r, o.j]".to_string(),
            json!([false, 1]),
        ),
        (
            changing("3:\n        o.k = 2", "v == 1 ? [o, 0] : v == 2 ? [p, 0] : [3, 0]", "[1, 2, 3]", "[r, o.k]"),
            json!([false, 2]),
        ),
        (
            changing("3:\n        o.k = 2", "v == 1 ? 1 : v == 2 ? o : p", "[1, 2, 3]", "[r, o.k]"),
            json!([false, 2]),
        ),
        (
            changing("2:\n        o.k = 2", "v == 1 ? [o, 0] : [p, 0]", "[1, 2]", "[r, o.k]"),
            json!([false, 2]),
        ),
        (
            "o = {k: {d: 1}}\np = {k: {d: 2}}\ndef key(v):\n    if v == 2:\n        o.k.d = 2\n    return v == 1 ? o : p\nr = ‹x in [1, 2]: key(x)›\n[r, o.k.d]".to_string(),
            json!([false, 2]),
        ),
        (
            "a = {k: null, m: 1, extra: 3}\nb = {k: {}.none, m: 1, z: 5}\ndef key(v):\n    if v == 2:\n        delete a.extra\n    return v == 1 ? a : b\nr = ‹x in [1, 2]: key(x)›\n[r, a.m]".to_string(),
            json!([false, 1]),
        ),
        (
            "a = {k: null, m: 1, extra: 3}\nb = {k: {}.none, m: 1, z: 5}\ndef key(v):\n    if v == 2:\n        delete a.extra\n    return v == 1 ? b : a\nr = ‹x in [1, 2]: key(x)›\n[r, a.m]".to_string(),
            json!([true, 1]),
        ),
        (
            "class Item\na = Item(k=1)\nb = Item(k=2)\ndef key(v):\n    if v == 2:\n        a.k = 2\n    return v == 1 ? a : b\nr = ‹x in [1, 2]: key(x)›\n[r, a.k, b.k]".to_string(),
            json!([true, 2, 2]),
        ),
        (
            changing("2:\n        o.k = 3", "v == 1 ? o : p", "[1, 2]", "[r, o.k]"),
            json!([true, 3]),
        ),
        (
            changing("2:\n        o.k = 2", "o.k", "[1, 2]", "[r, o.k]"),
            json!([true, 2]),
        ),
        (
            changing("2:\n        o.k = 1", "[o.k, 0]", "[1, 2]", "[r, o.k]"),
            json!([false, 1]),
        ),
        (
            changing("2:\n        p.k = 1", "v == 1 ? o.k : p.k", "[1, 2]", "[r, p.k]"),
            json!([false, 1]),
        ),
    ] {
        assert_eq!(
            same_as_twins(&template, Twin::Called),
            Ok(expected),
            "{template}"
        );
    }
    for (depth, expected) in [(1, false), (9, false), (63, false), (64, false), (65, true)] {
        let template = format!(
            "o = {{}}\np = {{j: 1}}\n{wrap}def key(v):\n    if v == 3:\n        delete p.j\n    return v == 1 ? wrap(o, {depth}) : v == 2 ? wrap(p, {depth}) : 3\nr = ‹x in [1, 2, 3]: key(x)›\n[r, p]"
        );
        assert_eq!(
            same_as_twins(&template, Twin::Called),
            Ok(json!([expected, {}])),
            "{depth}"
        );
    }
    let early = "o = {k: 1}\np = {k: 1}\ndef key(v):\n    if v == 3:\n        o.k = 5\n    return v == 1 ? o : v == 2 ? p : {k: 9}\nr = ‹x in [1, 2, 3]: key(x)›\n[r, o.k]";
    let shapes = spellings(early);
    assert_eq!(evaluate(&shapes.written), json!([false, 1]));
    assert_eq!(evaluate(&shapes.every), json!([false, 1]));
    assert_eq!(evaluate(&shapes.called), json!([true, 5]));
    distinct(
        "xs = [3, 1, 3]\n[all distinct v in xs: v, all distinct v in [1, 2]: v, all distinct v in [{a: 1}, {a: 1}]: v]",
        &json!([false, true, false]),
    );
    assert_eq!(
        evaluate(
            "xs = [3, 1, 3]\n[xs.distinct().length == xs.length, [1, 2].distinct().length == 2, [{a: 1}, {a: 1}].distinct().length == 2]"
        ),
        json!([false, true, false])
    );
    assert_eq!(
        same_as_twins(
            "o = {k: 1}\np = {k: 2}\nr = ‹v in [o, p]: v›\nbefore = r\no.k = 2\n[before, r]",
            Twin::Called
        ),
        Ok(json!([true, true]))
    );
}

#[test]
fn a_walk_that_evaluates_every_key_answers_as_its_twin_whatever_the_keys_change() {
    let returns = ["o", "p", "[o, 0]", "[p, 0]"];
    let changes = ["", "o.k = 2", "o.j = 1", "p.j = 1"];
    let mut every_key_repeats = 0_usize;
    let mut stopped = 0_usize;
    for length in [2_usize, 3] {
        let members: Vec<String> = (1..=length).map(|member| member.to_string()).collect();
        let collection = format!("[{}]", members.join(", "));
        let picks = returns.len().pow(u32::try_from(length).unwrap());
        let edits = changes.len().pow(u32::try_from(length - 1).unwrap());
        for pick in 0..picks {
            for edit in 0..edits {
                let mut key = String::from("def key(v):\n    log.push(v)\n");
                let mut edited = edit;
                for member in 2..=length {
                    let change = changes[edited % changes.len()];
                    edited /= changes.len();
                    if !change.is_empty() {
                        key.push_str(&format!("    if v == {member}:\n        {change}\n"));
                    }
                }
                let mut picked = pick;
                let mut chosen = Vec::new();
                for _ in 0..length {
                    chosen.push(returns[picked % returns.len()]);
                    picked /= returns.len();
                }
                let mut returned = chosen[length - 1].to_string();
                for member in (1..length).rev() {
                    returned = format!("v == {member} ? {} : {returned}", chosen[member - 1]);
                }
                key.push_str(&format!("    return {returned}\n"));
                let head = format!("o = {{k: 1}}\np = {{k: 2}}\nlog = []\n{key}");
                let written =
                    format!("{head}r = all distinct x in {collection}: key(x)\n[r, log.length]");
                let called = format!(
                    "{head}r = {collection}.distinct(x -> key(x)).length == {length}\n[r, log.length]"
                );
                let form = evaluate(&written);
                let twin = evaluate(&called);
                assert_eq!(twin[1], json!(length), "{called}");
                if form[1] == json!(length) {
                    assert_eq!(form[0], twin[0], "{written}\n{called}");
                    if form[0] == json!(false) {
                        every_key_repeats += 1;
                    }
                } else {
                    assert_eq!(form[0], json!(false), "{written}");
                    stopped += 1;
                }
            }
        }
    }
    assert!(every_key_repeats > 0);
    assert!(stopped > 0);
}

#[test]
fn null_collections_store_null_and_other_values_fail_as_any_does() {
    for (written, any) in [
        (
            "xs = null\nr = all distinct x in xs: x\nr",
            "xs = null\nr = any x in xs: x\nr",
        ),
        (
            "r = all distinct x in undefined: x\nr",
            "r = any x in undefined: x\nr",
        ),
        (
            "o = {}\nr = all distinct x in o.missing: x\nr",
            "o = {}\nr = any x in o.missing: x\nr",
        ),
        (
            "xs = [{a: null}, {a: 1}]\nr = all distinct v in xs: v.a\nr",
            "xs = [{a: null}, {a: 1}]\nr = any v in xs: v.a\nr",
        ),
    ] {
        distinct(written, &json!(null));
        assert_eq!(outcome(any), Ok(json!(null)), "{any}");
    }
    for (written, any) in [
        ("r = all distinct x in 5: x", "r = any x in 5: x"),
        ("r = all distinct x in \"ab\": x", "r = any x in \"ab\": x"),
        (
            "o = {a: 1}\nr = all distinct x in o: x",
            "o = {a: 1}\nr = any x in o: x",
        ),
        (
            "r = all distinct o in Ghost: o.late",
            "r = any o in Ghost: o.late",
        ),
        (
            "r = all distinct x in [1, \"a\"]: x.foo()",
            "r = any x in [1, \"a\"]: x.foo()",
        ),
        (
            "r = all distinct x in [1, 2]: missing",
            "r = any x in [1, 2]: missing",
        ),
        (
            "r = all distinct x in [1, 2]: x > 5\nx",
            "r = any x in [1, 2]: x > 5\nx",
        ),
    ] {
        let _: String = same_failure(written, any);
    }
    for (source, error) in [
        (
            "r = all distinct x in 5: x",
            "TypeError: 5 is not a collection (line 1, column 1)",
        ),
        (
            "r = all distinct x in \"ab\": x",
            "TypeError: \"ab\" is not a collection (line 1, column 1)",
        ),
        (
            "r = all distinct x in true: x",
            "TypeError: true is not a collection (line 1, column 1)",
        ),
        (
            "r = all distinct x in {a: 1}: x",
            "TypeError: {\"a\":1} is not a collection (line 1, column 1)",
        ),
        (
            "r = every distinct x in 5: x",
            "TypeError: 5 is not a collection (line 1, column 1)",
        ),
        (
            "r = all distinct o in Ghost: o.late",
            "ReferenceError: Ghost is not defined (line 1, column 1)",
        ),
        (
            "r = all distinct x in [1, 2]: missing",
            "ReferenceError: missing is not defined (line 1, column 1)",
        ),
    ] {
        assert_eq!(failure(source), error, "{source}");
    }
}

#[test]
fn reads_follow_the_evaluated_keys_and_explanations_render_the_quantifier() {
    let mut runtime = Runtime::new();
    let _: serde_json::Value = checked(
        &mut runtime,
        "class Order\na = Order(code=1)\nb = Order(code=2)\nc = Order(code=3)\nxs = [1, 5, 2]\ncodes = all distinct o in Order: o.code\nspread = every distinct x in xs: x % 4",
    );
    let codes = NodeKey::variable("codes");
    let spread = NodeKey::variable("spread");
    for (step, expected, reads) in [
        (
            "[codes, spread]",
            json!([true, false]),
            &["$Order", "a.code", "b.code", "c.code"][..],
        ),
        (
            "b.code = 1\n[codes, spread]",
            json!([false, false]),
            &["$Order", "a.code", "b.code"][..],
        ),
        (
            "xs = [5, 6, 3]\n[codes, spread]",
            json!([false, true]),
            &["$Order", "a.code", "b.code"][..],
        ),
        (
            "d = Order(code=4)\n[codes, spread]",
            json!([false, true]),
            &["$Order", "a.code", "b.code"][..],
        ),
        (
            "b.code = 2\n[codes, spread]",
            json!([true, true]),
            &["$Order", "a.code", "b.code", "c.code", "d.code"][..],
        ),
        (
            "e = Order(code=1)\n[codes, spread]",
            json!([false, true]),
            &["$Order", "a.code", "b.code", "c.code", "d.code", "e.code"][..],
        ),
        (
            "xs = []\n[codes, spread]",
            json!([false, true]),
            &["$Order", "a.code", "b.code", "c.code", "d.code", "e.code"][..],
        ),
    ] {
        assert_eq!(outcome_in(&mut runtime, step), Ok(expected), "{step}");
        assert_eq!(dependency_set(&runtime, &codes), reads, "{step}");
        assert_eq!(dependency_set(&runtime, &spread), ["xs"], "{step}");
    }
    for (probe, expected) in [
        (
            "(why codes)[0].rule",
            json!("codes = (all distinct o in Order:o.code)"),
        ),
        (
            "(why spread)[0].rule",
            json!("spread = (all distinct x in xs:x%4)"),
        ),
        (
            "(why codes).map(s => s.node)",
            json!([
                "codes", "$Order", "a.code", "b.code", "c.code", "d.code", "e.code"
            ]),
        ),
        ("(affects a.code).map(s => s.node)", json!(["codes"])),
        ("(affects xs).map(s => s.node)", json!(["spread"])),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
}

#[test]
fn keys_read_binders_parameters_this_and_class_level_instances() {
    for (source, expected) in [
        (
            "A = [[1, 2], [2, 2]]\nall a in A: all distinct b in a: b",
            json!(false),
        ),
        (
            "xs = [1, 2]\nys = [3, 4]\nall x in xs: all distinct y in ys: y % x",
            json!(false),
        ),
        (
            "xs = [1, 2]\nys = [3, 4]\nany x in xs: all distinct y in ys: y % x",
            json!(true),
        ),
        (
            "xs = [1, 2]\nall distinct x in xs: exactly 1 y in xs: y > x",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nexactly 1 x in xs: all distinct y in xs: y % x",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nall distinct x in xs: none y in xs: y > x + 1",
            json!(false),
        ),
        (
            "xs = [1, 2, 3]\nnone x in xs: all distinct y in xs: y > x",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nthe x in xs: all distinct y in xs: y % x",
            json!(3),
        ),
        (
            "xs = [1, 2, 3]\nmost x in xs: all distinct y in xs: y % x",
            json!(false),
        ),
        (
            "def spread(xs, m) => all distinct x in xs: x % m\n[spread([1, 2, 3], 3), spread([1, 4], 3), spread([], 3)]",
            json!([true, false, true]),
        ),
        (
            "class Box(m):\n    this.m = m\n    def spread(xs) => all distinct x in xs: x % this.m\nb = Box(3)\n[b.spread([1, 2]), b.spread([1, 4])]",
            json!([true, false]),
        ),
        (
            "class Box(m):\n    self.m = m\n    def spread(self, xs): return all distinct x in xs: x % self.m\nb = Box(3)\n[b.spread([1, 2]), b.spread([1, 4])]",
            json!([true, false]),
        ),
        (
            "groups = [[1, 2], [5, 6, 2]]\ngroups.map(g -> all distinct v in g: v % g.length)",
            json!([true, false]),
        ),
        (
            "def spread(xs):\n    m = 3\n    return all distinct x in xs: x % m\nspread([1, 4])",
            json!(false),
        ),
        (
            "class Shape\na = Shape(size=2)\nb = Shape(size=9)\n$Shape.unique = all distinct other in Shape: other.size % $Shape.size\nc = Shape(size=5)\n[a.unique, b.unique, c.unique]",
            json!([false, true, true]),
        ),
        (
            "x = 7\nr = all distinct x in [1, 2]: x\n[r, x]",
            json!([true, 7]),
        ),
        (
            "xs = [1, 2, 3]\nys = [2, 3]\nr = all distinct x in xs: x in ys\nr",
            json!(false),
        ),
        (
            "xs = [1, 2, 3]\nys = [2]\nr = all distinct x in xs: x not in ys\nr",
            json!(false),
        ),
        (
            "A = [[1, 2, 3], [4]]\nr = all distinct a in A: all distinct b in A: b.length\nr",
            json!(false),
        ),
        (
            "class Bidder\nBidder(bids=[3, 5])\nBidder(bids=[4, 5])\nr = [0, 1].map(k -> all distinct b in Bidder: b.bids[k])\nr",
            json!([true, false]),
        ),
    ] {
        distinct(source, &expected);
    }
    assert_eq!(
        failure("r = all distinct x in [1, 2]: x\nx"),
        "ReferenceError: x is not defined (line 2, column 1)"
    );
    assert_eq!(
        same_failure(
            "xs = [1, 2]\nf = v -> v > x\nr = all distinct x in xs: f(x)\nr",
            "xs = [1, 2]\nf = v -> v > x\nr = any x in xs: f(x)\nr"
        ),
        "ReferenceError: x is not defined (line 3, column 1)"
    );
    assert_eq!(
        failure(
            "class Bidder\nBidder(bids=[3, 5])\nBidder(bids=[4, 5])\nr = [0, 1].map(k -> Bidder.distinct(b -> b.bids[k]).length == Bidder.length)\nr"
        ),
        "ReferenceError: k is not defined (line 4, column 1)"
    );
}

#[test]
fn class_level_rules_bind_the_binder_and_check_everything_else() {
    let missing = Err("ReferenceError: missing is not defined");
    for (rule, expected) in [
        (
            "$C.p = all distinct x in C: x.k == missing",
            [missing, missing, missing],
        ),
        (
            "$C.p = all distinct x in missing: x",
            [missing, missing, missing],
        ),
        (
            "$C.p = all distinct x in C: x.p",
            [Ok(()), Ok(()), Err("TypeError: Circular Dependency")],
        ),
    ] {
        for (population, expected) in ["", "C(k=1)\n", "C(k=1)\nC(k=2)\n"]
            .into_iter()
            .zip(expected)
        {
            let written = format!("class C\n{population}{rule}");
            let any = written.replace("all distinct x", "any x");
            assert!(writes_distinct(&written), "{written}");
            let line = 2 + population.lines().count();
            let result = outcome(&written);
            assert_eq!(result, outcome(&any), "{written}");
            assert_eq!(
                result,
                expected
                    .map(|()| serde_json::Value::Null)
                    .map_err(|message| format!("{message} (line {line}, column 1)")),
                "{written}"
            );
        }
    }
    for collection in ["[1]", "[1, 2]"] {
        assert_eq!(
            same_failure(
                &format!(
                    "class C\nC(k=1)\n$C.a = $C.b\n$C.b = all distinct x in {collection}: $C.a"
                ),
                &format!("class C\nC(k=1)\n$C.a = $C.b\n$C.b = any x in {collection}: $C.a")
            ),
            "TypeError: Circular Dependency (line 4, column 1)"
        );
    }
    for (template, expected) in [
        (
            "class Shape\na = Shape(size=2)\nb = Shape(size=5)\nif ‹other in Shape: other.size % $Shape.size›:\n    $Shape.odd = true\nc = Shape(size=9)\n[a.odd, b.odd, c.odd]",
            json!([true, true, true]),
        ),
        (
            "class S\na = S(size=2)\n$S.alone = ‹o in S: o.size > $S.size›\nlog = []\nlog.push(a.alone)\nb = S(size=5)\n[log, a.alone, b.alone]",
            json!([[true], true, false]),
        ),
        (
            "class S\na = S(size=2)\n$S.alone = ‹o in S: o.size >= $S.size›\nb = S(size=5)\nc = S(size=9)\n[a.alone, b.alone, c.alone]",
            json!([false, false, false]),
        ),
    ] {
        assert_eq!(
            same_as_twins(template, Twin::Counted),
            Ok(expected),
            "{template}"
        );
    }
}

#[test]
fn all_distinct_quantifiers_stay_live_and_roll_back_failed_updates() {
    let initial = r#"
def check(value):
    if value < 0:
        throw "NEGATIVE"
    return value % 3
xs = [1, 2]
unique = all distinct x in xs: check(x)
class Item(qty):
    this.qty = qty
first = Item(1)
item = Item(2)
spread = all distinct i in Item: check(i.qty)
assert(unique, true)
assert(spread, true)
"#;
    let failing = [
        ("xs = [1, -1]", "NEGATIVE"),
        ("item.qty = -1", "NEGATIVE"),
        ("other = Item(-3)", "NEGATIVE"),
        ("mid = Item(9)\nthrow \"ROLLBACK\"", "ROLLBACK"),
    ];
    let broken = "broken = all distinct x in missing: x";
    let mut actual = Runtime::new();
    checked(&mut actual, initial);
    let mut control = Runtime::new();
    checked(&mut control, initial);
    for (source, thrown) in failing {
        let error = actual.run(source).unwrap_err();
        assert_eq!(
            error.thrown_value(),
            Some(&Value::String(thrown.to_string())),
            "{source}"
        );
        runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    }
    let error = actual.run(broken).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    let settled = "xs = [1, 4, -1]\nassert(unique, false)\nxs = [1, 2]\nassert(unique, true)\nmid = Item(9)\nassert(spread, true)\nmid.qty = 4\nassert(spread, false)\nfirst.qty = 3\nassert(spread, true)\nitem.qty = 6\nassert(spread, false)\nmid.qty = -5\nassert(spread, false)";
    checked(&mut actual, settled);
    let mut witness = Runtime::new();
    checked(&mut witness, initial);
    for (source, _) in failing {
        assert!(witness.run(source).is_err(), "{source}");
    }
    assert!(witness.run(broken).is_err());
    checked(&mut witness, settled);
    runtime_equivalence::assert_equivalent(&actual, None, &witness, None);
    let error = actual.run("item.qty = 2").unwrap_err();
    assert_eq!(
        error.thrown_value(),
        Some(&Value::String("NEGATIVE".to_string()))
    );
    runtime_equivalence::assert_equivalent(&actual, None, &witness, None);
    for (source, expected) in [
        (
            "class Seat\na = Seat(code=\"A\")\nb = Seat(code=\"B\")\nfree = all distinct s in Seat: s.code\ntry: b.code = \"A\"; assert: free, false; throw 1 catch: assert: error, 1\n[free, b.code]",
            json!([true, "B"]),
        ),
        (
            "class Part\nPart(tag=1)\nunique = all distinct q in Part: q.tag\nlater = suppose: Part(tag=1); unique\n[later, unique, Part.length]",
            json!([false, true, 1]),
        ),
        (
            "xs = [1, 2]\nr = suppose: xs.push(1); all distinct x in xs: x\n[r, all distinct x in xs: x]",
            json!([false, true]),
        ),
        (
            "limit = 5\nxs = [1, 6]\nr = all distinct x in xs: x > limit.value\nlimit = 0\nkept = r.value\nxs.push(9)\n[kept, r]",
            json!([true, false]),
        ),
        (
            "xs = [1, 2]\ncap = 5\nr = all distinct x in xs.value: x % cap\nxs.push(6)\nkept = r.value\ncap = 1\n[kept, r]",
            json!([true, false]),
        ),
    ] {
        let mut runtime = Runtime::new();
        assert!(writes_distinct(source), "{source}");
        assert_eq!(checked(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn all_distinct_quantifiers_over_selections_are_reasoning_observers() {
    let mut runtime = Runtime::new();
    let _: Result<serde_json::Value, String> = outcome_in(
        &mut runtime,
        "a = 1\nb = a + 2\nc = b * 2\nstep = all distinct s in why c: s.holds\nplain = all distinct v in [a, b]: v",
    );
    for (probe, expected) in [
        ("(affects a).map(s => s.node)", json!(["b", "plain", "c"])),
        ("(why step).length", json!(0)),
        ("(why plain).map(s => s.node)", json!(["plain", "a", "b"])),
        (
            "(why plain)[0].rule",
            json!("plain = (all distinct v in [a,b]:v)"),
        ),
        ("(model |> stated).map(s => s.node)", json!(["a"])),
        ("[step, plain]", json!([true, true])),
        ("b = a + 0\n[step, plain]", json!([false, false])),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
    let mut runtime = Runtime::new();
    let _: Result<serde_json::Value, String> = outcome_in(
        &mut runtime,
        "class Check\nc1 = Check()\nc1.code = 1\nc2 = Check()\nc2.code = 2\nc3 = Check()\nc3.code = 3\nfound = all distinct c in Check: c.code",
    );
    for (probe, expected) in [
        (
            "(why found)[0].rule",
            json!("found = (all distinct c in Check:c.code)"),
        ),
        (
            "(why found).map(s => s.node)",
            json!(["found", "$Check", "c1.code", "c2.code", "c3.code"]),
        ),
        ("(affects c1.code).map(s => s.node)", json!(["found"])),
        ("found", json!(true)),
        ("c2.code = 1\nfound", json!(false)),
        (
            "(why found).map(s => s.node)",
            json!(["found", "$Check", "c1.code", "c2.code"]),
        ),
        ("(affects c3.code).map(s => s.node)", json!([])),
        ("c1.code = 3\nfound", json!(false)),
        ("c3.code = 4\nfound", json!(true)),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
}

#[test]
fn all_distinct_quantifiers_stand_wherever_quantifiers_stand() {
    let xs = "xs = [1, 5, 6]\n";
    for (source, expected) in [
        ("r = all distinct x in xs: x % 5\nr", json!(false)),
        ("r = true && all distinct x in xs: x\nr", json!(true)),
        ("r = false || all distinct x in xs: x % 5\nr", json!(false)),
        ("r = !all distinct x in xs: x % 5\nr", json!(true)),
        ("r = not all distinct x in xs: x\nr", json!(false)),
        ("[all distinct x in xs: x, 3]", json!([true, 3])),
        (
            "o = {a: all distinct x in xs: x % 5, b: 1}\n[o.a, o.b]",
            json!([false, 1]),
        ),
        (
            "o = {a: all distinct x in xs: x\nb: 1}\n[o.a, o.b]",
            json!([true, 1]),
        ),
        (
            "o = {a: all distinct x in xs: x b: 1}\n[o.a, o.b]",
            json!([true, 1]),
        ),
        (
            "o = {a: all distinct x in xs: x % 5 b: 1}\n[o.a, o.b]",
            json!([false, 1]),
        ),
        (
            "f = v -> v ? 10 : 20\nf(all distinct x in xs: x)",
            json!(10),
        ),
        ("String(all distinct x in xs: x % 5)", json!("false")),
        (
            "m = [10, 20]\nm[(all distinct x in xs: x) ? 1 : 0]",
            json!(20),
        ),
        (
            "r = (all distinct x in xs: x % 5) ? \"unique\" : \"shared\"\nr",
            json!("shared"),
        ),
        ("assert: all distinct x in xs: x, true\n1", json!(1)),
        (
            "def f(ys):\n    return all distinct y in ys: y % 2\n[f([1, 2]), f([1, 3])]",
            json!([true, false]),
        ),
        (
            "f = (ys) => all distinct y in ys: y % 2\n[f([1, 2]), f([1, 3])]",
            json!([true, false]),
        ),
        (
            "f = lambda ys: all distinct y in ys: y % 2\n[f([1, 2]), f([1, 3])]",
            json!([true, false]),
        ),
        (
            "f = function(ys) { return all distinct y in ys: y % 2 }\n[f([1, 2]), f([1, 3])]",
            json!([true, false]),
        ),
        (
            "def f(ys) => all distinct y in ys: y % 2\n[f([1, 2]), f([1, 3])]",
            json!([true, false]),
        ),
        (
            "if all distinct x in xs: x:\n    r = \"unique\"\nr",
            json!("unique"),
        ),
        (
            "if every distinct x in xs: x:\n    r = \"every\"\nr",
            json!("every"),
        ),
        (
            "if all distinct x in xs: x: r = \"unique\"\nr",
            json!("unique"),
        ),
        (
            "if all distinct x in xs: x\n    r = \"unique\"\nr",
            json!("unique"),
        ),
        (
            "if every distinct x in xs: x\n    r = \"every\"\nr",
            json!("every"),
        ),
        (
            "if xs.length > 5:\n    r = \"long\"\nelse if all distinct x in xs: x:\n    r = \"unique\"\nr",
            json!("unique"),
        ),
        (
            "if xs.length > 5:\n    r = \"long\"\nelif all distinct x in xs: x:\n    r = \"unique\"\nr",
            json!("unique"),
        ),
        (
            "if xs.length > 5\n    r = \"long\"\nelse all distinct x in xs: x\n    r = \"unique\"\nr",
            json!("unique"),
        ),
        (
            "if xs.length > 5:\n    r = \"long\"\nelse all distinct x in xs: x:\n    r = \"unique\"\nr",
            json!("unique"),
        ),
        (
            "if xs.length > 5\n    r = \"long\"\nelif all distinct x in xs: x\n    r = \"unique\"\nr",
            json!("unique"),
        ),
        (
            "if xs.length > 5\n    r = \"long\"\nelse if all distinct x in xs: x: r = \"unique\"\nr",
            json!("unique"),
        ),
        (
            "ys = [0, 5, 5]\nr = 0\nif all distinct v in ys: v:\n    r = 1\nr",
            json!(0),
        ),
        (
            "ys = [1, 2]\nwhile all distinct y in ys: y % 4:\n    ys.push(ys.length + 1)\nys",
            json!([1, 2, 3, 4, 5]),
        ),
        (
            "ys = [1, 2, 1]\nwhile not (all distinct y in ys: y):\n    ys.pop()\nys",
            json!([1, 2]),
        ),
        (
            "ys = [1, 2]\nr = suppose ys.push(1): all distinct y in ys: y\n[r, ys.length]",
            json!([false, 2]),
        ),
        (
            "r = all distinct x in (all distinct y in xs: y) ? [9, 9] : [1]: x\nr",
            json!(false),
        ),
        ("r = `${(all distinct x in xs: x)}`\nr", json!("true")),
        ("r = f\"{(all distinct x in xs: x)}\"\nr", json!("true")),
        ("r = \"v ${(all distinct x in xs: x)}\"\nr", json!("v true")),
        (
            "class C\nC(k=1)\n$C.unique = all distinct x in [1, 2, 3]: x > $C.k\nC.map(c -> c.unique)",
            json!([false]),
        ),
        ("r = true ? all distinct x in xs: x : false\nr", json!(true)),
        (
            "r = [n for n in [1, 5, 9] if all distinct x in xs: x % n]\nr",
            json!([9]),
        ),
        (
            "r = [all distinct x in xs: x % n for n in [5, 9]]\nr",
            json!([false, true]),
        ),
        ("r = 1 if all distinct x in xs: x else 2\nr", json!(1)),
        (
            "f = lambda v: all distinct x in xs: x % v\n[f(5), f(9)]",
            json!([false, true]),
        ),
        (
            "class C\nC(k=2)\nC(k=3)\nr = all distinct x in every C: x.k\nr",
            json!(true),
        ),
        (
            "r = 0\nif false\n    r = 1\nelse exactly 1 y in [1]: all distinct x in xs: x\n    r = 2\nr",
            json!(2),
        ),
        (
            "a = 2\np = {}\np.k is [all distinct x in [@a]: x]\np.k",
            json!([true]),
        ),
        ("p = {}\np.k is all distinct v in [1]: v\np.k", json!(true)),
        (
            "r = all distinct distinct in xs: distinct % 5\nr",
            json!(false),
        ),
        (
            "r = (all distinct x in xs: x) and (all distinct y in xs: y % 5)\nr",
            json!(false),
        ),
        (
            "class B(size):\n    this.size = size\nB(5)\nB(9)\nseen = []\nfor b in B if all distinct x in xs: x % b.size:\n    seen.push(b.size)\nseen",
            json!([9]),
        ),
        (
            "[[1, 2], [3, 3]].map(g -> all distinct v in g: v)",
            json!([true, false]),
        ),
        (
            "n = 1\nwhile all distinct x in xs: x * n: n -= 1\nn",
            json!(0),
        ),
    ] {
        distinct(&format!("{xs}{source}"), &expected);
    }
    assert_eq!(
        same_failure(
            "class P\np = P()\np.k is [all distinct x in [1, 2]: x == Big]\np.k",
            "class P\np = P()\np.k is [any x in [1, 2]: x == Big]\np.k"
        ),
        "ReferenceError: Big is not defined (line 3, column 1)"
    );
    for (source, error) in [
        (
            "class C\nC(k=2)\nif all distinct x in every C: x.k:\n    r = 1\nr",
            "SyntaxError: Use all instead of every inside if (line 3, column 22)",
        ),
        (
            "a = [1]\np = {}\np.k is [(all distinct x in [@a]: x) = 1]\np.k",
            "SyntaxError: Unexpected character '@' (line 3, column 29)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
}

#[test]
fn every_parse_pass_and_run_reads_all_distinct_quantifiers() {
    for (source, expected) in [
        (
            "n = 1\nok = (n is 1)\nr = all distinct x in [1, 2, 3]: x > n\n[ok, r]",
            json!([true, false]),
        ),
        (
            "xs = [n for n in [1, 2, 3]]\nr = all distinct x in xs: x\nr",
            json!(true),
        ),
        (
            "o = {q: 1, ys: [1, 2, 3]}\no.p = .q + 1\nr = all distinct y in o.ys: y % o.p\n[o.p, r]",
            json!([2, false]),
        ),
        (
            "class K:\n    def m(self): return all distinct x in [1, 2, 3]: x\nK().m()",
            json!(true),
        ),
        (
            "ys = [1, 2, 3].filter(> 1)\nr = all distinct y in ys: y\n[ys, r]",
            json!([[2, 3], true]),
        ),
        (
            "xs = [1\n2\n3]\nr = all distinct x in xs: x\nr",
            json!(true),
        ),
        ("xs = 1..<4\nr = all distinct x in xs: x\nr", json!(true)),
        (
            "o = {w 3}\nr = all distinct x in [o.w, 3]: x\nr",
            json!(false),
        ),
        (
            "n = 1\nt = `${n is 1}`\nr = all distinct x in [1]: x\n[t, r]",
            json!(["1", true]),
        ),
        (
            "class P\nP(a=1 b=2)\nr = all distinct p in P: p.b\nr",
            json!(true),
        ),
        (
            "xs = [1, 2]\nc = exactly 1 x in xs: x > 1\nr = all distinct x in xs: x\n[c, r]",
            json!([true, true]),
        ),
        (
            "class N\na = N()\nb = N(next=a)\nr = all distinct n in b.next+: n\nr",
            json!(true),
        ),
        (
            "grid = [[1, 2], [3, 4]]\nr = all distinct x in [grid[1, 0], grid[0, 0]]: x\nr",
            json!(true),
        ),
        (
            "f = ([a, b]) -> a + b\nr = all distinct x in [f([1, 2]), 3]: x\nr",
            json!(false),
        ),
        (
            "xs = [1, 2]\nq = none x in xs: x > 5\nr = all distinct x in xs: x\n[q, r]",
            json!([true, true]),
        ),
        (
            "t = []\nrepeat 3 as k: t.push(k)\nr = all distinct x in t: x\n[t, r]",
            json!([[0, 1, 2], true]),
        ),
        (
            "o = {a: 1}\np = {**o, b: 2}\nr = all distinct k in [p.a, p.b]: k\nr",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nd = the x in xs: x > 2\nr = all distinct x in xs: x\n[d, r]",
            json!([3, true]),
        ),
        (
            "m = [1, 2; 3, 4; 5, 6]\nr = all distinct row in m: row[0] % 4\nr",
            json!(false),
        ),
        (
            "o = {a: 1, b: 2}\nr = all distinct v in [o.{a}.a, o.b]: v\nr",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nm = most x in xs: x > 1\nr = all distinct x in xs: x\n[m, r]",
            json!([true, true]),
        ),
        (
            "xs = [1, 2]\ng = any x in xs, y in xs: x > y\nr = all distinct x in xs: x\n[g, r]",
            json!([true, true]),
        ),
        (
            "xs = [1, 2]\ng = all x in xs if x > 1: x > 1\nr = all distinct x in xs: x\n[g, r]",
            json!([true, true]),
        ),
        (
            "def f():\n    return 1, 2\nr = all distinct x in f(): x\nr",
            json!(true),
        ),
    ] {
        distinct(source, &expected);
    }
}

#[test]
fn the_accepted_readings_of_the_words_stay() {
    for (source, expected) in [
        ("distinct = 2\nr = distinct * 3\nr", Ok(json!(6))),
        (
            "xs = [1, 2, 3]\nr = all distinct x in xs\nr",
            Err("ReferenceError: distinct is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nr = every distinct x in xs\nr",
            Err("ReferenceError: distinct is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nall distinct x in xs",
            Err("ReferenceError: distinct is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = all distinct v xs: v\nr",
            Err("ReferenceError: distinct is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = all distinct v in xs if v > 0: v\nr",
            Err("ReferenceError: distinct is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = all distinct v in lambda: v\nr",
            Err("ReferenceError: distinct is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = all distinct v\nr",
            Err("ReferenceError: distinct is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = all distinct\nr",
            Err("ReferenceError: distinct is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = [all distinct for x in xs]\nr",
            Err("ReferenceError: distinct is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = all distinct v in\nr",
            Err("SyntaxError: Unexpected end of line (line 3, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = all distinct v in xs, w in xs: v\nr",
            Err("SyntaxError: Unexpected ',' (line 2, column 27)"),
        ),
        (
            "xs = [1, 2]\ndef f(): return all distinct v in xs\nf()",
            Err("ReferenceError: v is not defined (line 2, column 30)"),
        ),
        (
            "xs = [1]\nif true:\n    r = every distinct v in xs\nr",
            Err("SyntaxError: Use all instead of every inside if (line 3, column 9)"),
        ),
        (
            "class distinct\ndistinct(n=1)\nr = all distinct\nr.length",
            Ok(json!(1)),
        ),
        (
            "class distinct\ndistinct()\nr = every distinct\nr.length",
            Ok(json!(1)),
        ),
        (
            "class distinct\nv = 1\nxs = [1, 2]\nr = all distinct v in xs\nr.length",
            Ok(json!(0)),
        ),
        (
            "class distinct\ndistinct()\nv = 1\nxs = [1, 2]\nr = all distinct v in xs if v > 0: v\nr.length",
            Ok(json!(1)),
        ),
        (
            "xs = [1, 2]\nall = 5\nr = `${all distinct v in xs: v}`\nr",
            Ok(json!("5")),
        ),
        (
            "xs = [1, 2]\nr = `${all distinct v in xs: v}`\nr",
            Err("ReferenceError: all is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = f\"{all distinct v in xs: v}\"\nr",
            Err(
                "SyntaxError: Unexpected identifier 'distinct' in f-string expression (line 2, column 12)",
            ),
        ),
        (
            "xs = [1, 2]\nr = \"n ${all distinct v in xs: v}\"\nr",
            Err(
                "SyntaxError: Unexpected identifier 'distinct' in template expression (line 2, column 14)",
            ),
        ),
        (
            "xs = [1, 2]\nr = \"{{all distinct v in xs: v}}\"\nr",
            Ok(json!("{{all distinct v in xs: v}}")),
        ),
        (
            "xs = [1, 2]\nr = \"{{(all distinct v in xs: v)}}\"\nr",
            Ok(json!("{{(all distinct v in xs: v)}}")),
        ),
        ("xs = [1, 2, 1]\nxs.distinct().length", Ok(json!(2))),
        (
            "xs = [1, 2]\nr = all distinct in xs: distinct > 0\nr",
            Ok(json!(true)),
        ),
        (
            "xs = [1, 2]\nr = any distinct in xs: distinct > 1\nr",
            Ok(json!(true)),
        ),
        ("o = {distinct: 3}\no.distinct", Ok(json!(3))),
        (
            "class C\nC(distinct=1)\nC(distinct=1)\nr = C.distinct(.distinct).length\nr",
            Ok(json!(1)),
        ),
        (
            "def distinct(n) => n + 1\nr = all v in [distinct(1)]: v > 1\nr",
            Ok(json!(true)),
        ),
        (
            "distinct = [1, 2]\nr = all v in distinct: v > 0\nr",
            Ok(json!(true)),
        ),
        (
            "r = \"all distinct v in xs: v\"\nr",
            Ok(json!("all distinct v in xs: v")),
        ),
        ("# all distinct v in xs: v\n1", Ok(json!(1))),
        (
            "every = 1\ndistinct = 2\nr = [every, distinct]\nr",
            Ok(json!([1, 2])),
        ),
        ("class distinct\ndistinct()\ndistinct.length", Ok(json!(1))),
        (
            "xs = [1, 2]\nr = any distinct v in xs: v\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 23)"),
        ),
        (
            "xs = [1, 2]\nr = none distinct v in xs: v\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 24)"),
        ),
        (
            "xs = [1, 2]\nr = most distinct v in xs: v\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 24)"),
        ),
        (
            "xs = [1, 2]\nr = the distinct v in xs: v\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 23)"),
        ),
        (
            "xs = [1, 2]\nr = exactly 1 distinct v in xs: v\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 29)"),
        ),
        (
            "xs = [1, 2]\nr = at least 2 distinct v in xs: v\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 30)"),
        ),
        (
            "xs = [1, 2]\nr = all distinct this in xs: 1\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 26)"),
        ),
        (
            "xs = [1, 2]\nr = all unique v in xs: v\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 21)"),
        ),
        (
            "xs = [1, 2]\nr = every distinctly v in xs: v\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 27)"),
        ),
        (
            "xs = [1, 2]\nr = all Distinct v in xs: v\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 23)"),
        ),
        (
            "xs = [1, 2]\nr = (all unique v in xs: v)\nr",
            Err("SyntaxError: Expected ')' but found identifier 'v' (line 2, column 17)"),
        ),
        (
            "xs = [1, 2]\nif all unique v in xs: v:\n    r = 1\nr",
            Err("SyntaxError: Expected ':' but found identifier 'v' (line 2, column 15)"),
        ),
        (
            "xs = [1, 2]\nr = 0\nif false:\n    r = 2\nelif all distinct 1 in xs: 1:\n    r = 1\nr",
            Err("SyntaxError: Expected ':' but found identifier 'all' (line 5, column 6)"),
        ),
        (
            "xs = [1, 2]\nr = 0\nif false\n    r = 2\nelse all distinct this in xs: 1\n    r = 1\nr",
            Err("SyntaxError: Expected ':' but found identifier 'all' (line 5, column 6)"),
        ),
    ] {
        let expected = expected.map_err(ToString::to_string);
        assert_eq!(distinct_nodes(source), 0, "{source}");
        assert_eq!(outcome(source), expected, "{source}");
        assert_eq!(outcome(&format!("{source}\n")), expected, "{source}");
    }
    for (source, separated) in [
        ("r = all distinct v in xs", "r = all distinct\nv in xs"),
        ("all distinct c in C", "all distinct\nc in C"),
    ] {
        assert_eq!(tree(source), tree(separated), "{source}");
    }
    assert_eq!(
        format!("{:?}", expression("all distinct v in xs: v")),
        format!("{:?}", expression("all distinct"))
    );
    assert_eq!(
        expression("`${all distinct v in xs: v}`"),
        expression("`${all}`")
    );
}

#[test]
fn a_program_that_needs_the_final_run_reads_every_line_in_it() {
    let program = "class Foo\nFoo()\nFoo()\nc = true\nx = 1\nr = all distinct x in all Foo: c\ns = (all distinct y in [1, 2]: y)\n[r, s]";
    assert_eq!(distinct_nodes(program), 2);
    assert_eq!(evaluate(program), json!([false, true]));
    assert_eq!(
        failure("class Foo\nFoo()\nFoo()\nc = true\nx = 1\nr = all distinct x in all Foo: c\nr"),
        "ReferenceError: distinct is not defined (line 6, column 1)"
    );
    for (source, error) in [
        (
            "class distinct\ndistinct()\nx = 1\nf = all distinct x in lambda: x\ns = (all distinct y in [1, 2]: y)\ns",
            "TypeError: function() is not a collection (line 4, column 18)",
        ),
        (
            "class C\nC()\nclass distinct\ndistinct()\nall distinct c in C\ns = (all distinct y in [1, 2]: y)\ns",
            "ReferenceError: c is not defined (line 5, column 14)",
        ),
        (
            "xs = [1]\nq = (all distinct y in xs: y)\nif true:\n    r = every distinct v in xs\nr",
            "SyntaxError: Use all instead of every inside if (line 4, column 9)",
        ),
    ] {
        assert_eq!(
            distinct_nodes(source),
            usize::from(!source.starts_with("xs")),
            "{source}"
        );
        assert_eq!(failure(source), error, "{source}");
    }
    for (source, expected) in [
        (
            "class distinct\ndistinct()\nv = 1\nxs = [1, 2]\nr = all distinct v in xs\nok = all distinct w in xs: w\n[ok, r.length]",
            json!([true, 1]),
        ),
        (
            "xs = [1]\nq = (all distinct y in xs: y)\nr = '{{(all distinct x in xs: x)}} and {{xs}}'\n[q, r]",
            json!([true, "{{(all distinct x in xs: x)}} and [1]"]),
        ),
        (
            "xs = [1]\nq = (all distinct y in xs: y)\nr = \"{{`${(all distinct x in xs: x)}`}}\"\n[q, r]",
            json!([true, "{{`true`}}"]),
        ),
        (
            "xs = [1, 2]\nall = \"n\"\nq = (all distinct y in xs: y)\nr = `${all distinct v in xs: v}`\n[q, r]",
            json!([true, "n"]),
        ),
        (
            "class Foo\nFoo()\nr = (all distinct x in all Foo: 1)\nr",
            json!(true),
        ),
        (
            "xs = [1, 2]\nq = (all distinct y in xs: y)\nr = all distinct in xs: distinct > 1\n[q, r]",
            json!([true, false]),
        ),
    ] {
        assert!(writes_distinct(source), "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn a_program_that_an_earlier_run_parses_keeps_the_accepted_reading_of_the_words() {
    for (setup, line) in [
        ("m = [1, 2; 3, 4]", 7),
        ("o = {a: 1}\np = {**o, b: 2}", 8),
        ("xs = [1, 2]\nd = the v in xs: v > 1", 8),
        ("o = {a: 1}\np = o.{a}", 8),
        ("xs = [1, 2]\nq = most v in xs: v > 1", 8),
        ("def f():\n    return 1, 2", 8),
    ] {
        let program = format!(
            "class Foo\nFoo()\nFoo()\nc = true\nx = 1\n{setup}\nr = all distinct x in all Foo: c\nr"
        );
        assert_eq!(distinct_nodes(&program), 0, "{program}");
        assert_eq!(
            failure(&program),
            format!("ReferenceError: distinct is not defined (line {line}, column 1)"),
            "{program}"
        );
        let needing = format!(
            "class Foo\nFoo()\nFoo()\nc = true\nx = 1\n{setup}\ns = (all distinct y in [1, 2]: y)\nr = all distinct x in all Foo: c\n[r, s]"
        );
        assert_eq!(distinct_nodes(&needing), 2, "{needing}");
        assert_eq!(evaluate(&needing), json!([false, true]), "{needing}");
    }
}

#[test]
fn mustache_groups_never_read_all_distinct_quantifiers() {
    for (source, expected) in [
        (
            "xs = [1]\nr = \"{{all distinct x in xs: x}}\"\nr",
            json!("{{all distinct x in xs: x}}"),
        ),
        (
            "xs = [1, 2]\nr = \"{{(all distinct x in xs: x)}}\"\nr",
            json!("{{(all distinct x in xs: x)}}"),
        ),
        (
            "xs = [1]\nr = '{{(every distinct x in xs: x)}}'\nr",
            json!("{{(every distinct x in xs: x)}}"),
        ),
        (
            "xs = [1]\nq = (all distinct y in xs: y)\nr = '{{(all distinct x in xs: x)}} and {{xs}}'\n[q, r]",
            json!([true, "{{(all distinct x in xs: x)}} and [1]"]),
        ),
        (
            "xs = [1]\nq = (all distinct y in xs: y)\nr = \"{{`${(all distinct x in xs: x)}`}}\"\n[q, r]",
            json!([true, "{{`true`}}"]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn template_interpolations_keep_their_top_level_reading() {
    assert_eq!(
        failure("xs = [1, 2]\nr = `${all distinct x in xs: x}`\nr"),
        "ReferenceError: all is not defined (line 2, column 1)"
    );
    assert_eq!(
        evaluate("all = \"n\"\nxs = [1, 2]\nr = `${all distinct x in xs: x}`\nr"),
        json!("n")
    );
    assert_eq!(
        failure("xs = [1, 2]\nr = f\"{all distinct x in xs: x}\"\nr"),
        "SyntaxError: Unexpected identifier 'distinct' in f-string expression (line 2, column 12)"
    );
    assert_eq!(
        failure("xs = [1, 2]\nr = \"n ${all distinct x in xs: x}\"\nr"),
        "SyntaxError: Unexpected identifier 'distinct' in template expression (line 2, column 14)"
    );
    for (source, expected) in [
        (
            "xs = [4, 6, 7]\nr = `${(all distinct x in xs: x % 2)}`\nr",
            json!("false"),
        ),
        (
            "xs = [1, 2, 3]\nr = f\"{(all distinct x in xs: x)}\"\nr",
            json!("true"),
        ),
        (
            "xs = [1, 2, 3]\nr = \"v ${(every distinct x in xs: x)}\"\nr",
            json!("v true"),
        ),
        (
            "xs = [1, 2, 3]\nr = `${[all distinct x in xs: x, 0]}`\nr",
            json!("true,0"),
        ),
        (
            "xs = [1, 2, 3]\nr = `${!(all distinct x in xs: x)}`\nr",
            json!("false"),
        ),
        (
            "def f(v) => v ? \"yes\" : \"no\"\nxs = [1, 2, 3]\nr = `n ${1 + 1} ${f(all distinct x in xs: x)}`\nr",
            json!("n 2 yes"),
        ),
        (
            "xs = [1, 2, 3]\nr = all distinct x in xs: `${x % 2}`\nr",
            json!(false),
        ),
        (
            "xs = [1, 2, 3]\nr = all distinct x in xs: `${x}`\nr",
            json!(true),
        ),
        (
            "xs = [1, \"1\"]\nr = [all distinct x in xs: x, all distinct x in xs: `${x}`]\nr",
            json!([true, false]),
        ),
    ] {
        distinct(source, &expected);
    }
}

#[test]
fn the_edge_forms_keep_their_reported_outcomes() {
    for (source, expected) in [
        (
            "xs = [1]\nr = all distinct x in xs:\nr",
            Err("SyntaxError: Unexpected end of line (line 3, column 1)"),
        ),
        (
            "xs = [1]\nr = all distinct x: x\nr",
            Err("ReferenceError: distinct is not defined (line 2, column 1)"),
        ),
        ("xs = [1]\nr = all distinct in xs: 1\nr", Ok(json!(true))),
        (
            "xs = [1]\nr = all distinct x in: x\nr",
            Err("SyntaxError: Unexpected ':' (line 2, column 24)"),
        ),
        (
            "xs = [1]\nr = all distinct x, y in xs: x\nr",
            Err("SyntaxError: Unexpected ',' (line 2, column 21)"),
        ),
        (
            "xs = [1, 2]\nr = all distinct x in xs if x > 1: x\nr",
            Err("ReferenceError: distinct is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = `${all distinct x in xs: x}`\nr",
            Err("ReferenceError: all is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nr = all distinct x in xs: x % 2\n(why r)[0].rule",
            Ok(json!("r = (all distinct x in xs:x%2)")),
        ),
        (
            "xs = [1, 2, 3]\nr = every distinct x in xs: x % 2\n(why r)[0].rule",
            Ok(json!("r = (all distinct x in xs:x%2)")),
        ),
        (
            "r = all distinct x in [1, 2]: x\nx",
            Err("ReferenceError: x is not defined (line 2, column 1)"),
        ),
        (
            "r = all distinct o in Ghost: o.code\nr",
            Err("ReferenceError: Ghost is not defined (line 1, column 1)"),
        ),
        (
            "xs = [3]\nr = all distinct 1 in xs: 1\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 23)"),
        ),
        ("xs = [1, 2, 3]\nall distinct x in xs: x", Ok(json!(true))),
        (
            "xs = [1, 2, 3]\nevery distinct x in xs: x % 2",
            Ok(json!(false)),
        ),
        (
            "xs = [1, 2, 3]\nr = all distinct x in xs: x all\nr",
            Err("ReferenceError: all is not defined (line 2, column 29)"),
        ),
        (
            "xs = [1, 2, 3]\nr = all distinct all distinct x in xs: x\nr",
            Err("ReferenceError: distinct is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nr = all distinct x in xs: x > 1 is true\nr",
            Err("ReferenceError: is is not defined (line 2, column 33)"),
        ),
        (
            "xs = [1, 2]\nr = all distinct x in xs: x distinct\nr",
            Err("ReferenceError: distinct is not defined (line 2, column 29)"),
        ),
        (
            "xs = [1, 2, 3]\ndelete all distinct x in xs: x\nxs",
            Err("SyntaxError: Cannot delete (all distinct x in xs:x) (line 2, column 1)"),
        ),
        (
            "xs = [1, 2, 3]\nr = all distinct x in xs: x = 5\n[r, xs]",
            Ok(json!([false, [1, 2, 3]])),
        ),
        (
            "xs = [1, 2, 3]\nall distinct x in xs: x > 1 = 2",
            Err("SyntaxError: Cannot assign to x>1 (line 2, column 1)"),
        ),
        (
            "[a, b] = [[5, 5, 1], [1, 2, 5]]\nr = [all distinct v in a: v, all distinct v in b: v]\nr",
            Err("SyntaxError: Cannot assign to [a,b] (line 1, column 1)"),
        ),
        (
            "xs = [1]\n(all distinct x in xs: x) = 3",
            Err("SyntaxError: Cannot assign to (all distinct x in xs:x) (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = all distinct distinct distinct in xs: distinct\nr",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 39)"),
        ),
        (
            "class Foo\nFoo()\nr = all distinct x in all Foo: 1\nr",
            Ok(json!(true)),
        ),
        (
            "xs = [1, 2]\nr = all distinct x in xs: x\nr = 5\nr",
            Ok(json!(5)),
        ),
    ] {
        let expected = expected.map_err(ToString::to_string);
        assert_eq!(outcome(source), expected, "{source}");
        assert_eq!(outcome(&format!("{source}\n")), expected, "{source}");
    }
    assert!(parse("xs = [1]\n(all distinct x in xs: x) = 3").is_ok());
}

#[test]
fn the_further_error_wins_and_a_tie_keeps_the_accepted_one() {
    for (source, error) in [
        (
            "ok = all distinct v in xs:",
            "SyntaxError: Unexpected end of input (line 1, column 27)",
        ),
        (
            "ok = every distinct v in xs:",
            "SyntaxError: Unexpected end of input (line 1, column 29)",
        ),
        (
            "ok = all distinct v in xs:\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "y = (all distinct z in [1]: z)\nall distinct x in all Foo:",
            "SyntaxError: Unexpected end of input (line 2, column 27)",
        ),
        (
            "all distinct x in [1]: x\ny = )",
            "SyntaxError: Unexpected ')' (line 2, column 6)",
        ),
        (
            "all distinct x in [1]",
            "ReferenceError: distinct is not defined (line 1, column 1)",
        ),
        (
            "r = all distinct x in",
            "SyntaxError: Unexpected end of input (line 1, column 22)",
        ),
        (
            "r = (all distinct x in [1]: x",
            "SyntaxError: Expected ')' but found end of input (line 1, column 30)",
        ),
        (
            "class Foo\nFoo()\nr = all distinct x in Foo: )",
            "SyntaxError: Unexpected ')' (line 3, column 29)",
        ),
        (
            "class Foo\nFoo()\nr = all distinct x in Foo: )\n",
            "SyntaxError: Unexpected ')' (line 3, column 28)",
        ),
        (
            "xs = [1, 2]\nr = 0\nif ready ? all distinct v in xs : z\n    r = 2\nr",
            "SyntaxError: Expected ':' but found end of line (line 3, column 35)",
        ),
    ] {
        assert_eq!(failure(source), error, "{source}");
    }
    for (source, error) in [
        (
            "r = all distinct x in all Foo: )\n",
            "SyntaxError: Unexpected ':' (line 1, column 32)",
        ),
        (
            "r = all distinct x in all Foo: ]\nr",
            "SyntaxError: Unexpected ':' (line 1, column 32)",
        ),
        (
            "xs = [1, 2]\nr = all distinct distinct distinct in xs: distinct\nr",
            "SyntaxError: Unexpected keyword 'in' (line 2, column 39)",
        ),
        (
            "xs = [1]\nif true:\n    r = every distinct v in xs\n    ok = all distinct v in xs: v\nr",
            "SyntaxError: Unexpected keyword 'in' (line 4, column 28)",
        ),
        (
            "r = 0\nif false:\n    r = 1\nelse all distinct x: r = 2\n    s = 3\nr",
            "SyntaxError: Expected ':' but found identifier 'all' (line 4, column 6)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
    }
}

#[test]
fn malformed_all_distinct_quantifiers_report_where_the_parser_stops() {
    for (source, error) in [
        (
            "r = all distinct x in [1]: )",
            "SyntaxError: Unexpected ')' (line 1, column 29)",
        ),
        (
            "y = [all distinct x in [1]: ]",
            "SyntaxError: Unexpected ']' (line 1, column 30)",
        ),
        (
            "f = x -> x\nf(all distinct x in [1]:)",
            "SyntaxError: Unexpected ')' (line 2, column 26)",
        ),
        (
            "all distinct x in [1]: x: 2",
            "SyntaxError: Unexpected ':' (line 1, column 27)",
        ),
        (
            "r = all distinct x in [1]:\n    x",
            "SyntaxError: Unexpected end of line (line 2, column 5)",
        ),
        (
            "if all distinct x in [1]:\n    r = 1",
            "SyntaxError: Unexpected end of line (line 2, column 5)",
        ),
        (
            "r = all t in [1]: all distinct x in [t]:",
            "SyntaxError: Unexpected end of input (line 1, column 41)",
        ),
        (
            "xs = [1]\nr = all distinct x in xs: x, 3",
            "SyntaxError: Unexpected ',' (line 2, column 30)",
        ),
        (
            "xs = [1]\nr = all distinct x in xs: (x",
            "SyntaxError: Expected ')' but found end of input (line 2, column 29)",
        ),
        (
            "xs = [1]\nr = all distinct x in xs:: x",
            "SyntaxError: Unexpected ':' (line 2, column 28)",
        ),
        (
            "xs = [1]\nr = all distinct x in xs: x for y in xs",
            "SyntaxError: Expected ':' but found end of input (line 2, column 40)",
        ),
        (
            "xs = [1, 2]\nif all distinct v in xs: lambda: v:\n    r = 1",
            "SyntaxError: Unexpected ':' (line 2, column 35)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
    }
    assert_eq!(
        syntax_error("xs = [1, 2]\nif all v in xs: lambda: v:\n    r = 1"),
        "SyntaxError: Unexpected ':' (line 2, column 26)"
    );
    let suite = "r = 0\nq = (all distinct y in [1]: y)\nif false:\n    r = 1\nelse all distinct x: r = 2\n    s = 3\nr";
    assert_eq!(
        syntax_error(suite),
        "SyntaxError: Expected ':' but found identifier 'all' (line 5, column 6)"
    );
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

fn collection_nest(depth: usize) -> String {
    let mut source = "true".to_string();
    for _ in 0..depth {
        source = format!("all distinct x in ({source}) ? [1] : [2]: x");
    }
    source
}

#[test]
fn deep_all_distinct_nests_stop_where_the_accepted_reading_stops() {
    thread::Builder::new()
        .stack_size(LARGE_STACK)
        .spawn(|| {
            for depth in [1, 30, 61] {
                for word in ["all distinct", "every distinct", "all"] {
                    assert!(
                        parse(&format!("ok = {}", condition_nest(word, depth))).is_ok(),
                        "{word} {depth}"
                    );
                }
            }
            for depth in [1, 30] {
                for word in ["all distinct", "every distinct", "all"] {
                    assert!(
                        parse(&format!("ok = {}", grouped_nest(word, depth))).is_ok(),
                        "{word} {depth}"
                    );
                }
            }
            assert_eq!(
                evaluate(&format!(
                    "xs = [1, 2]\nok = {}\nok",
                    condition_nest("all distinct", 12)
                )),
                json!(false)
            );
            assert_eq!(
                evaluate(&format!(
                    "xs = [1]\nok = {}\nok",
                    condition_nest("all distinct", 40)
                )),
                json!(true)
            );
            assert_eq!(
                evaluate(&format!(
                    "xs = [1]\nok = {}\nok",
                    grouped_nest("all distinct", 30)
                )),
                json!(true)
            );
            assert_eq!(
                evaluate(&format!("r = {}\nr", collection_nest(30))),
                json!(true)
            );
            assert_eq!(
                syntax_error(&format!("r = {}", collection_nest(31))),
                "SyntaxError: Unexpected ':' (line 1, column 1093)"
            );
            let started = Instant::now();
            for depth in [32, 62, 200, 1_000] {
                assert_eq!(
                    syntax_error(&format!("r = {}", collection_nest(depth))),
                    "SyntaxError: Expected ')' but found identifier 'x' (line 1, column 37)",
                    "{depth}"
                );
            }
            for depth in [62, 64, 65, 200, 1_000, 10_000] {
                for (word, condition, grouped, expression) in [
                    ("all distinct", 1366, 710, 728),
                    ("every distinct", 1490, 772, 792),
                ] {
                    assert_eq!(
                        syntax_error(&format!("ok = {}", condition_nest(word, depth))),
                        format!("SyntaxError: Unexpected keyword 'in' (line 1, column {condition})"),
                        "{word} {depth}"
                    );
                    assert_eq!(
                        syntax_error(&format!("ok = {}", grouped_nest(word, depth))),
                        format!(
                            "SyntaxError: Expected ')' but found identifier 'v' (line 1, column {grouped})"
                        ),
                        "{word} {depth}"
                    );
                    assert_eq!(
                        parse_expression(&condition_nest(word, depth))
                            .map(|parsed| format!("{parsed:?}"))
                            .map_err(|error| error.to_string()),
                        Ok(format!("{:?}", parse_expression("all distinct").unwrap())),
                        "{word} {depth}"
                    );
                    assert_eq!(
                        parse_expression(&grouped_nest(word, depth))
                            .unwrap_err()
                            .to_string(),
                        format!(
                            "SyntaxError: Expected ')' but found identifier 'v' (line 1, column {expression})"
                        ),
                        "{word} {depth}"
                    );
                }
                for (source, error) in [
                    (
                        condition_nest("all", depth),
                        "SyntaxError: Expressions are nested too deeply (line 1, column 808)",
                    ),
                    (
                        grouped_nest("all", depth),
                        "SyntaxError: Expressions are nested too deeply (line 1, column 436)",
                    ),
                ] {
                    assert_eq!(syntax_error(&format!("ok = {source}")), error, "{depth}");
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
            "nucleoid-all-distinct-quantifiers-{label}-{}.nuc",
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

fn sessions(session: &str, error: &str, plain: &str, json: &str) {
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                error,
                "{options:?} {session}"
            );
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                json
            } else {
                plain
            };
            assert!(
                stdout.ends_with(expected),
                "{options:?} {session}\n{stdout}"
            );
        }
    }
}

#[test]
fn files_graphs_and_repl_sessions_read_all_distinct_quantifiers() {
    let file = SourceFile::new("file");
    for (template, expected) in [
        (
            "xs = [1, 6, 9]\nunique = ‹x in xs: x % 4›\nxs = [1, 6]\nunique",
            "true\n",
        ),
        (
            "class Order\na = Order(code=1)\nunique = ‹o in Order: o.code›\nb = Order(code=2)\nc = Order(code=1)\nunique",
            "false\n",
        ),
    ] {
        let shapes = spellings(template);
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--json", "--graph"][..],
            &["--check"][..],
        ] {
            let written = file.run(&shapes.written, options);
            let every = file.run(&shapes.every, options);
            let accepted = file.run(&shapes.called, options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, every.stdout, "{options:?}");
            assert_eq!(written.stdout, accepted.stdout, "{options:?}");
        }
        assert_eq!(
            String::from_utf8(file.run(&shapes.written, &["--json"]).stdout).unwrap(),
            expected
        );
        assert!(file.run(&shapes.written, &["--check"]).stdout.is_empty());
    }
    let graph = String::from_utf8(
        file.run(
            "class Order\na = Order(code=1)\nb = Order(code=1)\nc = Order(code=2)\nunique = all distinct o in Order: o.code\nunique",
            &["--graph"],
        )
        .stdout,
    )
    .unwrap();
    assert!(
        graph.contains("  unique [variable]\n    reads    $Order, a.code, b.code\n"),
        "{graph}"
    );
    let standing = String::from_utf8(
        file.run(
            "xs = [1, 2, 3]\nif all distinct v in xs: v:\n    state = \"unique\"\nstate",
            &["--graph"],
        )
        .stdout,
    )
    .unwrap();
    assert!(
        standing.contains("  if((all distinct v in xs:v)) [if]\n    reads    xs\n"),
        "{standing}"
    );
    for (failing, error) in [
        (
            "ok = all distinct v in [1]:\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)\n",
        ),
        (
            "r = all distinct x in 5: x\n",
            "TypeError: 5 is not a collection (line 1, column 1)\n",
        ),
    ] {
        let failed = file.run(failing, &["--json"]);
        assert!(!failed.status.success(), "{failed:?}");
        assert_eq!(String::from_utf8(failed.stderr).unwrap(), error);
    }
    let checked = file.run("ok = all distinct v in [1]:\n", &["--check"]);
    assert!(!checked.status.success(), "{checked:?}");
    assert_eq!(
        String::from_utf8(checked.stderr).unwrap(),
        "SyntaxError: Unexpected end of line (line 2, column 1)\n"
    );
    assert!(
        file.run("r = all distinct x in 5: x\n", &["--check"])
            .status
            .success()
    );
    sessions(
        "xs = [1, 2, 3]\nok = all distinct x in xs: x % 4\nok\nxs.push(5)\nok\nif all distinct x in xs: x % 7\n    state = \"unique\"\n\nstate\nif false\n    state = \"never\"\nelse every distinct x in xs: x\n    state = \"plain\"\n\nstate\nif exactly 1 y in [1]: all distinct x in xs: x + y\n    state = \"counted\"\n\nstate\nall distinct x in xs: )\nok\n.exit\n",
        "SyntaxError: Unexpected ')' (line 1, column 23)\n",
        "1,2,3\ntrue\ntrue\n4\nfalse\nunique\nunique\nplain\nplain\ncounted\ncounted\nfalse\n",
        "[1.0,2.0,3.0]\ntrue\ntrue\n4.0\nfalse\n\"unique\"\n\"unique\"\n\"plain\"\n\"plain\"\n\"counted\"\n\"counted\"\nfalse\n",
    );
}

#[test]
fn repl_headers_buffer_as_they_do_after_other_quantifiers() {
    for (session, plain, json) in [
        (
            "xs = [1, 2, 3]\nstate = 0\nif all distinct x in xs: x % 4\n    state = 1\n\nstate\n.exit\n",
            "1,2,3\n0\n1\n1\n",
            "[1.0,2.0,3.0]\n0.0\n1.0\n1.0\n",
        ),
        (
            "xs = [1, 2, 3]\nstate = 0\nif all distinct x in xs: x % 2\n    state = 1\n\nstate\n.exit\n",
            "1,2,3\n0\nnull\n0\n",
            "[1.0,2.0,3.0]\n0.0\nnull\n0.0\n",
        ),
        (
            "xs = [1, 2, 3]\nstate = 0\nif false\n    state = 3\nelse all distinct x in xs: x % 5\n    state = 4\n\nstate\n.exit\n",
            "1,2,3\n0\n4\n4\n",
            "[1.0,2.0,3.0]\n0.0\n4.0\n4.0\n",
        ),
        (
            "xs = [1, 2, 3]\nstate = 0\nif all distinct x in xs: x\n    state = 1\nstate = 2\n\nstate\n.exit\n",
            "1,2,3\n0\n2\n2\n",
            "[1.0,2.0,3.0]\n0.0\n2.0\n2.0\n",
        ),
        (
            "xs = [1, 2, 3]\nstate = 0\nif all v in xs: v > 0\n    state = 1\nstate = 2\n\nstate\n.exit\n",
            "1,2,3\n0\n2\n2\n",
            "[1.0,2.0,3.0]\n0.0\n2.0\n2.0\n",
        ),
    ] {
        sessions(session, "", plain, json);
    }
    for (session, error, plain, json) in [
        (
            "xs = [1, 2, 3]\nstate = 0\nif all distinct x in xs\n    state = 5\n\nstate\n.exit\n",
            "SyntaxError: Expected ':' but found identifier 'x' (line 1, column 17)\n",
            "1,2,3\n0\n5\n5\n",
            "[1.0,2.0,3.0]\n0.0\n5.0\n5.0\n",
        ),
        (
            "xs = [1, 2, 3]\nstate = 0\nif every distinct x in xs\n    state = 5\n\nstate\n.exit\n",
            "SyntaxError: Expected ':' but found identifier 'x' (line 1, column 19)\n",
            "1,2,3\n0\n5\n5\n",
            "[1.0,2.0,3.0]\n0.0\n5.0\n5.0\n",
        ),
        (
            "xs = [1, 2, 3]\nstate = 0\nif all distinct x in xs if x > 0: x\n    state = 8\n\nstate\n.exit\n",
            "SyntaxError: Expected ':' but found identifier 'x' (line 1, column 17)\n",
            "1,2,3\n0\n0\n",
            "[1.0,2.0,3.0]\n0.0\n0.0\n",
        ),
        (
            "xs = [1, 2, 3]\nstate = 0\nif all distinct x in xs, y in xs: x\n    state = 9\n\nstate\n.exit\n",
            "SyntaxError: Expected ':' but found identifier 'x' (line 1, column 17)\n",
            "1,2,3\n0\n0\n",
            "[1.0,2.0,3.0]\n0.0\n0.0\n",
        ),
    ] {
        sessions(session, error, plain, json);
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.204.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-204-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(writes_distinct(&record.code), "{}", record.id);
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
    let program = parse_program("r = all distinct x in [1]: x").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: expression("(all distinct x in [1]: x)"),
        }]
    );
    assert_eq!(
        expression("(all distinct x in [1, 2]: x) && true"),
        Expr::Logical {
            operator: LogicalOp::And,
            left: Box::new(quantified(
                Quantifier::Distinct,
                "x",
                Expr::List(vec![number(1.0), number(2.0)]),
                name("x")
            )),
            right: Box::new(Expr::Bool(true)),
        }
    );
    assert_eq!(
        expression("(all distinct x in xs: x && true)"),
        quantified(
            Quantifier::Distinct,
            "x",
            name("xs"),
            expression("x && true")
        )
    );
    assert_eq!(
        expression("[all distinct x in xs: x, every distinct y in ys: y, most z in zs: z]"),
        Expr::List(vec![
            quantified(Quantifier::Distinct, "x", name("xs"), name("x")),
            quantified(Quantifier::Distinct, "y", name("ys"), name("y")),
            quantified(Quantifier::Most, "z", name("zs"), name("z")),
        ])
    );
}

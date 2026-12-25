mod common;

use std::io::Write as _;
use std::process::{Command, Output, Stdio};

use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token, tokenize};
use nucleoid::lang::ast::{Quantifier, Stmt, parse, parse_expression};
use nucleoid::{Runtime, Value};
use serde::Deserialize;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid quantifies all and any over pairs of members with binder groups",
    "Nucleoid ranges a later binder group over a collection that reads an earlier binder",
    "Nucleoid applies binder groups in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str = "Nucleoid quantifies over several binder groups at once";
const README_TITLE: &str = "Binder groups stop a moving sensor in an armed zone";
const EXAMPLES_TITLE: &str = "Binder groups find the teams whose members can work every shift";
const NEW_CASES: usize = 6;
const NEW_ASSERTIONS: usize = 14;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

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
            (
                "clear = all m in Meeting, o in Outage: m.end <= o.start or o.end <= m.start",
                "clear = all m in Meeting: all o in Outage: m.end <= o.start or o.end <= m.start",
            ),
            (
                "inside = any m in Meeting, o in Outage: o.start <= m.start and m.end <= o.end",
                "inside = any m in Meeting: any o in Outage: o.start <= m.start and m.end <= o.end",
            ),
        ],
        before: 195,
        after: 193,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        lines: &[(
            "ok = all t in Team, w in t.members: w.hours <= t.limit or w.lead",
            "ok = all t in Team: all w in t.members: w.hours <= t.limit or w.lead",
        )],
        before: 124,
        after: 123,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        lines: &[(
            "$Room.clear = all m in Meeting, o in Outage: m.room != $Room or m.end <= o.start or o.end <= m.start",
            "$Room.clear = all m in Meeting: all o in Outage: m.room != $Room or m.end <= o.start or o.end <= m.start",
        )],
        before: 175,
        after: 174,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        lines: &[(
            "open = every s in slots, b in breaks: s.end <= b.start or b.end <= s.start",
            "open = every s in slots: every b in breaks: s.end <= b.start or b.end <= s.start",
        )],
        before: 88,
        after: 87,
    },
    Counterpart {
        title: README_TITLE,
        lines: &[(
            "if any s in Sensor, z in Zone: s.moving and z.armed and z.low <= s.at and s.at <= z.high: throw \"intruder\"",
            "if any s in Sensor: any z in Zone: s.moving and z.armed and z.low <= s.at and s.at <= z.high: throw \"intruder\"",
        )],
        before: 144,
        after: 143,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        lines: &[(
            "ready = Team.filter(t -> all m in t.members, s in Shift: m.start <= s.start and s.end <= m.end)",
            "ready = Team.filter(t -> all m in t.members: all s in Shift: m.start <= s.start and s.end <= m.end)",
        )],
        before: 159,
        after: 158,
    },
];

fn documents() -> [Vec<common::Case>; 4] {
    [
        common::cases(include_str!("../nucleoid.spec.md")),
        common::cases(include_str!("reference.md")),
        common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
    ]
}

fn own_titles() -> impl Iterator<Item = &'static str> {
    SPEC_TITLES
        .into_iter()
        .chain([REFERENCE_TITLE, README_TITLE, EXAMPLES_TITLE])
}

fn spanned(source: &str) -> Vec<Spanned> {
    tokenize(source).unwrap_or_default()
}

fn opens_quantifier(tokens: &[Spanned]) -> bool {
    matches!(tokens, [word, binder, keyword, ..]
        if Quantifier::starting(&word.token, &binder.token, &keyword.token).is_some())
}

fn opens_group(tokens: &[Spanned]) -> bool {
    matches!(tokens, [comma, binder, keyword, ..]
        if comma.token == Token::Comma
            && matches!(binder.token, Token::Identifier(_))
            && keyword.token == Token::Keyword(Keyword::In))
}

fn groups_at(tokens: &[Spanned]) -> usize {
    let mut depth = 0usize;
    let mut groups = 0;
    for (index, spanned) in tokens.iter().enumerate().skip(3) {
        match &spanned.token {
            Token::LeftParen | Token::LeftBracket | Token::LeftBrace => depth += 1,
            Token::RightParen | Token::RightBracket | Token::RightBrace if depth == 0 => {
                return 0;
            }
            Token::RightParen | Token::RightBracket | Token::RightBrace => depth -= 1,
            Token::Comma if depth == 0 && opens_group(&tokens[index..]) => groups += 1,
            Token::Colon | Token::Newline | Token::Eof if depth == 0 => return groups,
            _ => {}
        }
    }
    0
}

fn groups(source: &str) -> usize {
    let tokens = spanned(source);
    (0..tokens.len())
        .filter(|&index| opens_quantifier(&tokens[index..]))
        .map(|index| groups_at(&tokens[index..]))
        .sum()
}

fn lexer_tokens(source: &str) -> usize {
    spanned(source.trim())
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn json_of(runtime: &Runtime, value: &Value) -> serde_json::Value {
    serde_json::from_str(&runtime.serialize_json(value).unwrap()).unwrap()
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

fn find(title: &str) -> common::Case {
    documents()
        .into_iter()
        .flatten()
        .find(|case| case.title == title)
        .unwrap_or_else(|| panic!("{title} is in its document"))
}

#[test]
fn only_the_new_cases_write_binder_groups_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flatten() {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(groups(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += groups(&case.source);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        returns += usize::from(case.expected.is_some());
        run_checked(case, count);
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
    assert_eq!(written, 7);
    assert_eq!(assertions, NEW_ASSERTIONS);
    assert_eq!(returns, NEW_CASES);
    assert_eq!(cases, 1798);
}

#[test]
fn every_new_case_runs_as_its_accepted_counterpart() {
    let mut before = 0;
    let mut after = 0;
    for counterpart in &COUNTERPARTS {
        let case = find(counterpart.title);
        let mut spelled = case.source.clone();
        for (line, spelling) in counterpart.lines {
            assert_eq!(case.source.matches(line).count(), 1, "{line}");
            spelled = spelled.replace(line, spelling);
        }
        assert_eq!(groups(&spelled), 0, "{}", case.title);
        let accepted = common::Case {
            title: case.title.clone(),
            source: spelled.clone(),
            expected: case.expected.clone(),
        };
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert_eq!(
            run_checked(&case, count),
            run_checked(&accepted, count),
            "{}",
            case.title
        );
        assert_eq!(lexer_tokens(&spelled), counterpart.before, "{}", case.title);
        assert_eq!(
            lexer_tokens(&case.source),
            counterpart.after,
            "{}",
            case.title
        );
        before += counterpart.before;
        after += counterpart.after;
    }
    assert_eq!((before, after), (885, 878));
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Quantifier binder groups\n\n```\n")
        .expect("the language reference documents quantifier binder groups");
    let (example, _) = section.split_once("```").unwrap();
    let case = find(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert!(reference.contains("[NUC 207](nuc-0207.md)"));
    assert_eq!(case.expected.as_deref(), Some("false"));
}

#[test]
fn groups_build_exactly_the_tree_of_their_nested_spelling() {
    for (grouped, nested) in [
        (
            "r = all x in xs, y in ys: x < y",
            "r = all x in xs: all y in ys: x < y",
        ),
        (
            "r = every x in xs, y in ys: x < y",
            "r = all x in xs: all y in ys: x < y",
        ),
        (
            "r = any x in xs, y in ys: x < y",
            "r = any x in xs: any y in ys: x < y",
        ),
        (
            "r = all x in xs, y in ys, z in zs: x < y and y < z",
            "r = all x in xs: all y in ys: all z in zs: x < y and y < z",
        ),
        (
            "r = all t in ts, w in t.members: w.h <= t.cap",
            "r = all t in ts: all w in t.members: w.h <= t.cap",
        ),
        (
            "r = all x in xs, y in ys if x > 1: x < y",
            "r = all x in xs: all y in ys if x > 1: x < y",
        ),
        (
            "r = any x in xs, y in ys if x > 1: x < y",
            "r = any x in xs: any y in ys: x > 1 and x < y",
        ),
        (
            "r = all x in f(a, b), y in [1, 2]: x < y",
            "r = all x in f(a, b): all y in [1, 2]: x < y",
        ),
        (
            "r = all x in xs if c else ys, y in ys: x < y",
            "r = all x in (xs if c else ys): all y in ys: x < y",
        ),
        (
            "r = all x in xs, x in ys: x > 2",
            "r = all x in xs: all x in ys: x > 2",
        ),
        (
            "r = [all x in xs, y in ys: x < y, 2]",
            "r = [all x in xs: all y in ys: x < y, 2]",
        ),
        (
            "r = f(any x in xs, y in ys: x < y, 2)",
            "r = f(any x in xs: any y in ys: x < y, 2)",
        ),
        (
            "r = [p for p in xs if all x in xs, y in ys: x < y]",
            "r = [p for p in xs if all x in xs: all y in ys: x < y]",
        ),
        (
            "r = `${(all x in xs, y in ys: x < y)}`",
            "r = `${(all x in xs: all y in ys: x < y)}`",
        ),
    ] {
        assert_eq!(tree(grouped), tree(nested), "{grouped}");
    }
}

#[test]
fn groups_quantify_over_every_tuple_of_members() {
    let program = "xs = [1, 5]\nys = [7, 3]\n";
    for (expression, expected) in [
        ("all x in xs, y in ys: x < y + 3", true),
        ("every x in xs, y in ys: x < y + 3", true),
        ("any x in xs, y in ys: x + y == 8", true),
        ("all x in xs, y in ys: x < y", false),
        ("any x in xs, y in ys: x + y == 9", false),
        ("all x in xs, y in []: false", true),
        ("any x in [], y in ys: true", false),
        ("all x in xs, y in ys, z in [1, 2]: x + y > z", true),
        ("any x in xs, y in ys, z in [4]: x + y == z * 2", true),
        ("all x in xs, y in ys if y > 4: x < y", true),
        ("any x in xs, y in ys if x > 2: x + y == 8", true),
        ("all x in xs, y in ys if y > 9: false", true),
        ("any x in xs, y in ys if x > 9: true", false),
    ] {
        assert_eq!(
            evaluate(&format!("{program}{expression}")),
            serde_json::json!(expected),
            "{expression}"
        );
    }
}

#[test]
fn later_groups_visit_their_collections_in_nested_order() {
    assert_eq!(
        evaluate("ls = [[1, 2], [3]]\nr = all l in ls, x in l: x > 0\nr"),
        serde_json::json!(true)
    );
    assert_eq!(
        evaluate("xs = [0, 2]\nany x in xs, y in [x]: y and 4 / y == 2"),
        serde_json::json!(true)
    );
    assert_eq!(
        outcome("xs = [1, 2]\nall x in xs, y in [x]: missing").unwrap_err(),
        "ReferenceError: missing is not defined (line 2, column 1)"
    );
    assert_eq!(
        evaluate("xs = []\nall x in xs, y in missing: missing"),
        serde_json::json!(true)
    );
    assert_eq!(
        evaluate("class T\nT(items=null)\nok = all t in T, x in t.items: x > 0\nok"),
        serde_json::Value::Null
    );
}

#[test]
fn grouped_declarations_follow_their_nested_spelling() {
    let mut grouped = Runtime::new();
    let mut nested = Runtime::new();
    let steps = [
        ("class W\nclass S\na = W(h=3)\ns = S(cap=5)", None),
        (
            "ok = all w in W, t in S: w.h < t.cap",
            Some("ok = all w in W: all t in S: w.h < t.cap"),
        ),
        ("ok", None),
        ("a.h = 6\nok", None),
        ("s.cap = 9\nok", None),
        ("S(cap=4)\nok", None),
        ("(why ok)[0].rule", None),
        ("(affects s.cap).map(n => n.node)", None),
    ];
    for (source, spelling) in steps {
        assert_eq!(
            outcome_in(&mut grouped, source),
            outcome_in(&mut nested, spelling.unwrap_or(source)),
            "{source}"
        );
    }
    assert_eq!(
        outcome_in(&mut grouped, "(why ok)[0].rule").unwrap(),
        serde_json::json!("ok = (all w in W:(all t in S:w.h<t.cap))")
    );
}

#[test]
fn malformed_groups_and_other_quantifiers_keep_their_accepted_errors() {
    for (source, error) in [
        (
            "ok = all x in xs, y: x",
            "SyntaxError: Expected ':' but found ',' (line 1, column 17)",
        ),
        (
            "ok = all x in xs, y in ys,: x",
            "SyntaxError: Expected ':' but found ',' (line 1, column 26)",
        ),
        (
            "ok = all x in xs if x > 0, y in ys: x",
            "SyntaxError: Expected ':' but found ',' (line 1, column 26)",
        ),
        (
            "ok = all a, b in xs: a < b",
            "SyntaxError: Unexpected ',' (line 1, column 13)",
        ),
        (
            "ok = all x in xs, y in ys",
            "SyntaxError: Expected ':' but found end of input (line 1, column 26)",
        ),
        (
            "ok = all x in xs, y in",
            "SyntaxError: Unexpected end of input (line 1, column 23)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
    for word in ["none", "most", "the", "at least 1"] {
        let source = format!("xs = [1]\nok = {word} x in xs, y in xs: x > 3");
        let error = syntax_error(&source);
        assert!(error.starts_with("SyntaxError"), "{source}: {error}");
    }
    assert_eq!(
        parse_expression("all x in xs, y in ys: x < y")
            .unwrap()
            .to_string(),
        parse_expression("all x in xs: all y in ys: x < y")
            .unwrap()
            .to_string()
    );
}

#[test]
fn accepted_readings_near_commas_keep_their_parse() {
    let program = "class Task\nb = 1\nall = 5\nxs = [1, 2]\n";
    for (source, expected) in [
        ("[all Task, b in [1]]", serde_json::json!(["Task", true])),
        (
            "[(all x in xs: x > 0), b in xs]",
            serde_json::json!([true, true]),
        ),
        ("[all, b in xs]", serde_json::json!([5.0, true])),
    ] {
        assert_eq!(
            evaluate(&format!("{program}{source}")),
            expected,
            "{source}"
        );
    }
}

#[test]
fn mustache_groups_and_bare_interpolations_never_read_binder_groups() {
    let program = "xs = [1, 2]\nys = [3]\nall = 3\n";
    for (source, expected) in [
        (
            "\"{{(all x in xs, y in ys: x < y)}}\"",
            "{{(all x in xs, y in ys: x < y)}}",
        ),
        (
            "\"{{all x in xs, y in ys: x < y}}\"",
            "{{all x in xs, y in ys: x < y}}",
        ),
        ("`${all x in xs, y in ys: x < y}`", "3"),
        ("`${(all x in xs, y in ys: x < y)}`", "true"),
        ("f\"{(any x in xs, y in ys: x > y)}\"", "false"),
    ] {
        assert_eq!(
            evaluate(&format!("{program}{source}")),
            serde_json::json!(expected),
            "{source}"
        );
    }
}

#[test]
fn statement_headers_take_binder_groups() {
    let program = "xs = [1, 5]\nys = [7]\nr = 0\n";
    for (source, expected) in [
        ("if all x in xs, y in ys: x < y: r = 1\nr", 1.0),
        (
            "if any x in xs, y in ys: x > y\n    r = 2\nelse:\n    r = 3\nr",
            3.0,
        ),
        (
            "if all x in xs: x > 3\n    r = 1\nelse any x in xs, y in ys if x > 3: x < y\n    r = 5\nr",
            5.0,
        ),
        ("while any x in xs, y in ys: x > r: r += 1\nr", 5.0),
    ] {
        assert_eq!(
            evaluate(&format!("{program}{source}")),
            serde_json::json!(expected),
            "{source}"
        );
    }
}

#[test]
fn many_groups_reach_the_nesting_limit_with_a_syntax_error() {
    let groups: Vec<String> = (0..80).map(|index| format!("x{index} in [1]")).collect();
    let error = syntax_error(&format!("r = all {}: true", groups.join(", ")));
    assert!(error.contains("nested too deeply"), "{error}");
    let groups: Vec<String> = (0..20).map(|index| format!("x{index} in [1]")).collect();
    assert_eq!(
        evaluate(&format!("all {}: true", groups.join(", "))),
        serde_json::json!(true)
    );
}

fn repl(source: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .arg("--plain")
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
fn repl_sessions_buffer_grouped_headers() {
    let output = repl(
        "xs = [1, 5]\nr = 0\nif any x in xs, y in xs: x < y:\n    r = 3\n\nr\nif all x in xs, y in xs: x + y > 1\n    r = 4\n\nr\nok = all x in xs, y in xs: x > 0\nok\n\"{{(all x in xs, y in xs: x)}}\"\n.exit\n",
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().skip(3).collect();
    assert_eq!(
        lines,
        [
            "1,5",
            "0",
            "3",
            "3",
            "4",
            "4",
            "true",
            "true",
            "{{(all x in xs, y in xs: x)}}"
        ],
        "{stdout}"
    );
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.207.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-207-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(groups(&record.code) > 0, "{}", record.id);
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

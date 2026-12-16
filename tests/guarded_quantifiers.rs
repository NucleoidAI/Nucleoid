mod common;

use std::io::Write as _;
use std::process::{Command, Output, Stdio};

use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token, tokenize};
use nucleoid::lang::ast::{Quantifier, Stmt, parse, parse_expression};
use nucleoid::{Runtime, Value};
use serde::Deserialize;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid restricts all and any quantifiers to the members a guard admits",
    "Nucleoid skips the condition of a member that a quantifier guard rejects",
    "Nucleoid applies guarded quantifiers in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str = "Nucleoid restricts a quantifier to the members that pass its guard";
const README_TITLE: &str = "Guarded quantifiers stop a locked door from standing open";
const EXAMPLES_TITLE: &str = "Guarded quantifiers find the teams whose every starter is fit";
const NEW_CASES: usize = 6;
const NEW_ASSERTIONS: usize = 13;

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
                "capped = all w in Worker if w.active: w.hours <= 40",
                "capped = none w in Worker: w.active and w.hours > 40",
            ),
            (
                "alert = any w in Worker if w.active: w.sick or w.hours > 50",
                "alert = any w in Worker: w.active and (w.sick or w.hours > 50)",
            ),
        ],
        before: 148,
        after: 146,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        lines: &[(
            "approved = all t in Task if t.done: t.review.ok",
            "approved = all t in Task: not t.done or t.review.ok",
        )],
        before: 78,
        after: 77,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        lines: &[(
            "$Crew.tired = any m in $Crew.members if m.lead: m.hours > 12 or m.rest < 8",
            "$Crew.tired = any m in .members: m.lead and (m.hours > 12 or m.rest < 8)",
        )],
        before: 180,
        after: 179,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        lines: &[(
            "done = every o in Order if o.paid: o.shipped",
            "done = all o in Order: o.paid <= o.shipped",
        )],
        before: 67,
        after: 67,
    },
    Counterpart {
        title: README_TITLE,
        lines: &[(
            "if any d in Door if d.locked: d.open: throw \"breach\"",
            "if any d in Door: d.locked and d.open: throw \"breach\"",
        )],
        before: 80,
        after: 80,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        lines: &[(
            "ready = Team.filter(t -> all p in Player if p.team == t and p.starter: p.fit)",
            "ready = Team.filter(t -> all p in Player: p.team != t or p.fit >= p.starter)",
        )],
        before: 131,
        after: 131,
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

fn guarded_at(tokens: &[Spanned]) -> bool {
    let mut depth = 0usize;
    let mut guard = false;
    for spanned in tokens.iter().skip(3) {
        match &spanned.token {
            Token::LeftParen | Token::LeftBracket | Token::LeftBrace => depth += 1,
            Token::RightParen | Token::RightBracket | Token::RightBrace if depth == 0 => {
                return false;
            }
            Token::RightParen | Token::RightBracket | Token::RightBrace => depth -= 1,
            Token::Keyword(Keyword::If) if depth == 0 => guard = true,
            Token::Keyword(Keyword::Else) if depth == 0 => guard = false,
            Token::Colon | Token::Newline | Token::Eof if depth == 0 => return guard,
            _ => {}
        }
    }
    false
}

fn guards(source: &str) -> usize {
    let tokens = spanned(source);
    (0..tokens.len())
        .filter(|&index| {
            let rest = &tokens[index..];
            opens_quantifier(rest) && guarded_at(rest)
        })
        .count()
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
fn only_the_new_cases_write_guarded_quantifiers_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flatten() {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(guards(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += guards(&case.source);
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
    assert_eq!(cases, 1617);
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
    assert_eq!((before, after), (684, 680));
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Guarded quantifiers\n\n```\n")
        .expect("the language reference documents guarded quantifiers");
    let (example, _) = section.split_once("```").unwrap();
    let case = find(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert!(reference.contains("[NUC 206](nuc-0206.md)"));
    assert_eq!(case.expected.as_deref(), Some("true"));
}

#[test]
fn guards_build_exactly_the_tree_of_their_accepted_spelling() {
    for (guarded, spelled) in [
        (
            "r = all x in xs if x > 1: x < 3",
            "r = all x in xs: not (x > 1) or x < 3",
        ),
        (
            "r = every x in xs if x > 1: x < 3",
            "r = all x in xs: !(x > 1) || x < 3",
        ),
        (
            "r = any x in xs if x > 1: x < 3",
            "r = any x in xs: x > 1 and x < 3",
        ),
        (
            "r = all x in xs if a or b: c or d",
            "r = all x in xs: not (a or b) or (c or d)",
        ),
        (
            "r = any x in xs if a or b: c or d",
            "r = any x in xs: (a or b) and (c or d)",
        ),
        (
            "r = all x in xs if c else ys if x > 2: x > 8",
            "r = all x in xs if c else ys: not (x > 2) or x > 8",
        ),
        (
            "r = all x in xs if x if b else c: x",
            "r = all x in xs: not (x if b else c) or x",
        ),
        (
            "r = all x in xs if x > 2: any y in ys if y > x: y == 6",
            "r = all x in xs: not (x > 2) or (any y in ys: y > x and y == 6)",
        ),
        (
            "f = n -> any x in xs if x > n: x < 6",
            "f = n -> any x in xs: x > n and x < 6",
        ),
        (
            "$C.ok = all m in $C.ms if m.a: m.b",
            "$C.ok = all m in $C.ms: not m.a or m.b",
        ),
        (
            "if any x in xs if x > 2: x < 9: r = 1",
            "if any x in xs: x > 2 and x < 9: r = 1",
        ),
        (
            "assert: all x in xs if x: x, true",
            "assert: all x in xs: not x or x, true",
        ),
        (
            "r = [y for y in xs if any x in xs if x > y: x > 3]",
            "r = [y for y in xs if any x in xs: x > y and x > 3]",
        ),
        (
            "r = `${(all x in xs if x > 2: x > 4)}`",
            "r = `${(all x in xs: not (x > 2) or x > 4)}`",
        ),
    ] {
        assert_eq!(tree(guarded), tree(spelled), "{guarded}");
    }
}

#[test]
fn guarded_quantifiers_hold_over_the_members_their_guard_admits() {
    let program = "xs = [1, 5, 7]\n";
    for (expression, expected) in [
        ("all v in xs if v > 2: v > 4", true),
        ("every v in xs if v > 2: v > 4", true),
        ("any v in xs if v < 6: v > 4", true),
        ("all v in xs if v > 2: v > 5", false),
        ("any v in xs if v < 5: v > 4", false),
        ("all v in xs if v > 9: false", true),
        ("any v in xs if v > 9: true", false),
        ("all v in [] if v: false", true),
        ("any v in [] if true: true", false),
    ] {
        assert_eq!(
            evaluate(&format!("{program}{expression}")),
            serde_json::json!(expected),
            "{expression}"
        );
    }
}

#[test]
fn a_rejected_member_never_runs_its_condition() {
    let program = "class T\nT(done=true, review={ok: true})\nd = T(done=false, review=null)\n";
    assert_eq!(
        evaluate(&format!(
            "{program}ok = all t in T if t.done: t.review.ok\nok"
        )),
        serde_json::json!(true)
    );
    assert_eq!(
        evaluate(&format!("{program}ok = all t in T: t.review.ok\nok")),
        serde_json::Value::Null
    );
    assert_eq!(
        evaluate("xs = [0, 2]\nany x in xs if x: 4 / x == 2"),
        serde_json::json!(true)
    );
    assert_eq!(
        outcome("xs = [1, 2]\nall x in xs if x > 1: missing").unwrap_err(),
        "ReferenceError: missing is not defined (line 2, column 1)"
    );
    assert_eq!(
        evaluate("xs = [1]\nall x in xs if x > 1: missing"),
        serde_json::json!(true)
    );
}

#[test]
fn guarded_declarations_follow_their_guards_and_conditions() {
    let mut guarded = Runtime::new();
    let mut spelled = Runtime::new();
    let steps = [
        ("class W\na = W(on=true, h=3)\nb = W(on=false, h=9)", None),
        (
            "ok = all w in W if w.on: w.h < 5",
            Some("ok = all w in W: not w.on or w.h < 5"),
        ),
        ("ok", None),
        ("b.on = true\nok", None),
        ("b.h = 4\nok", None),
        ("a.on = false\nb.on = false\nok", None),
        ("W(on=true, h=7)\nok", None),
        ("(why ok)[0].rule", None),
        ("(affects b.on).map(s => s.node)", None),
    ];
    for (source, spelling) in steps {
        assert_eq!(
            outcome_in(&mut guarded, source),
            outcome_in(&mut spelled, spelling.unwrap_or(source)),
            "{source}"
        );
    }
    assert_eq!(
        outcome_in(&mut guarded, "(why ok)[0].rule").unwrap(),
        serde_json::json!("ok = (all w in W:!w.on||w.h<5)")
    );
}

#[test]
fn conditional_collections_and_other_quantifiers_keep_their_accepted_readings() {
    let program = "xs = [1, 5]\nys = [9]\nc = false\n";
    assert_eq!(
        evaluate(&format!("{program}all x in xs if c else ys: x > 2")),
        serde_json::json!(true)
    );
    assert_eq!(
        tree(&format!("{program}r = all x in xs if c else ys: x > 2")),
        tree(&format!("{program}r = all x in (xs if c else ys): x > 2"))
    );
    for (source, error) in [
        (
            "ok = all x in xs if x > 0 if x < 3: x",
            "SyntaxError: Expected ':' but found keyword 'if' (line 1, column 27)",
        ),
        (
            "ok = all x in xs if: x",
            "SyntaxError: Unexpected ':' (line 1, column 22)",
        ),
        (
            "ok = all x in xs if x > 0",
            "SyntaxError: Expected ':' but found end of input (line 1, column 26)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
    for (word, name) in [
        ("none", "none"),
        ("most", "most"),
        ("the", "the"),
        ("at least 1", "at"),
    ] {
        let source = format!("xs = [1]\nok = {word} x in xs if x > 0: x > 3");
        assert_eq!(
            outcome(&source).unwrap_err(),
            format!("ReferenceError: {name} is not defined (line 2, column 1)"),
            "{source}"
        );
    }
    assert_eq!(
        parse_expression("all x in xs if x > 0: x")
            .unwrap()
            .to_string(),
        parse_expression("all x in xs: not (x > 0) or x")
            .unwrap()
            .to_string()
    );
}

#[test]
fn mustache_groups_and_bare_interpolations_never_read_guards() {
    let program = "xs = [1, 2]\nall = 3\n";
    for (source, expected) in [
        (
            "\"{{(all x in xs if x > 1: x)}}\"",
            "{{(all x in xs if x > 1: x)}}",
        ),
        (
            "\"{{all x in xs if x > 1: x}}\"",
            "{{all x in xs if x > 1: x}}",
        ),
        ("`${all x in xs if x > 1: x}`", "3"),
        ("`${(all x in xs if x > 1: x)}`", "true"),
        ("f\"{(any x in xs if x > 1: x > 1)}\"", "true"),
    ] {
        assert_eq!(
            evaluate(&format!("{program}{source}")),
            serde_json::json!(expected),
            "{source}"
        );
    }
}

#[test]
fn statement_headers_take_guarded_quantifiers() {
    let program = "xs = [1, 5]\nr = 0\n";
    for (source, expected) in [
        ("if all x in xs if x > 2: x < 9: r = 1\nr", 1.0),
        ("if any x in xs if x > 2: x < 9\n    r = 2\nr", 2.0),
        (
            "if any x in xs if x > 2: x > 9:\n    r = 3\nelse:\n    r = 4\nr",
            4.0,
        ),
        (
            "if all x in xs: x > 3\n    r = 1\nelse any x in xs if x > 3: x > 4\n    r = 5\nr",
            5.0,
        ),
        ("while any x in xs if x > r: x > 4: r += 1\nr", 5.0),
    ] {
        assert_eq!(
            evaluate(&format!("{program}{source}")),
            serde_json::json!(expected),
            "{source}"
        );
    }
}

#[test]
fn nested_guards_reach_the_nesting_limit_with_a_syntax_error() {
    let mut source = String::from("true");
    for _ in 0..80 {
        source = format!("(all x in [1] if {source}: true)");
    }
    let error = syntax_error(&format!("r = {source}"));
    assert!(error.contains("nested too deeply"), "{error}");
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
fn repl_sessions_buffer_guarded_headers() {
    let output = repl(
        "xs = [1, 5]\nr = 0\nif any x in xs if x > 2: x < 9:\n    r = 3\n\nr\nif all x in xs if x > 2: x > 4\n    r = 4\n\nr\nok = all x in xs if x > 2: x > 6\nok\n\"{{(all x in xs if x > 1: x)}}\"\n.exit\n",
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
            "false",
            "false",
            "{{(all x in xs if x > 1: x)}}"
        ],
        "{stdout}"
    );
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.206.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-206-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(guards(&record.code) > 0, "{}", record.id);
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
fn guarded_quantifiers_render_as_their_accepted_spelling() {
    for (guarded, spelled, rule) in [
        (
            "xs = [1, 5]
ok = all x in xs if x > 1: x < 3
(why ok)[0].rule",
            "xs = [1, 5]
ok = all x in xs: not (x > 1) or x < 3
(why ok)[0].rule",
            "ok = (all x in xs:!x>1||x<3)",
        ),
        (
            "xs = [1, 5]
ok = any x in xs if x > 1: x < 3 or x > 4
(why ok)[0].rule",
            "xs = [1, 5]
ok = any x in xs: x > 1 and (x < 3 or x > 4)
(why ok)[0].rule",
            "ok = (any x in xs:x>1&&x<3||x>4)",
        ),
    ] {
        assert_eq!(evaluate(guarded), evaluate(spelled), "{guarded}");
        assert_eq!(evaluate(guarded), serde_json::json!(rule), "{guarded}");
    }
}

mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::Runtime;
use nucleoid::lang::ast::lexer::{Keyword, Token, tokenize};
use nucleoid::lang::ast::{Stmt, parse, parse_expression, parse_program};
use serde::Deserialize;

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid runs the body of a guarded loop only for the instances that meet its guard",
    "Nucleoid tests the guard of a loop after the bodies of the earlier items have run",
    "Nucleoid nests guarded loops",
    "Nucleoid rolls back what a guarded loop changed when its statement fails",
];
const REFERENCE_TITLE: &str = "Nucleoid runs a guarded loop over the instances that meet its guard";
const README_TITLE: &str = "Guarded loops cool only the rooms above a limit";
const EXAMPLES_TITLE: &str = "Guarded loops keep only the digits of each phone number";

const ORDERS: &str =
    "class Order(total):\n    this.total = total\na = Order(1)\nb = Order(2)\nc = Order(3)\n";
const GRANTS: &str =
    "class Grant(ask):\n    this.ask = ask\nGrant(4)\nGrant(5)\nGrant(3)\nGrant(2)\nbudget = 9\n";

struct Counterpart {
    title: &'static str,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 7] = [
    Counterpart {
        title: SPEC_TITLES[0],
        before: 125,
        after: 124,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        before: 103,
        after: 102,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        before: 122,
        after: 120,
    },
    Counterpart {
        title: SPEC_TITLES[3],
        before: 167,
        after: 166,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        before: 111,
        after: 110,
    },
    Counterpart {
        title: README_TITLE,
        before: 93,
        after: 92,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        before: 96,
        after: 95,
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
    let mut rest = raw;
    while let Some((_, after)) = rest.split_once("${") {
        let mut depth = 0_usize;
        let mut end = after.len();
        for (index, character) in after.char_indices() {
            match character {
                '{' => depth += 1,
                '}' if depth == 0 => {
                    end = index;
                    break;
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        found.push(&after[..end]);
        rest = after.get(end + 1..).unwrap_or_default();
    }
    found
}

fn tokens(source: &str) -> Vec<Token> {
    let mut found = Vec::new();
    for spanned in tokenize(source).unwrap_or_else(|error| panic!("{source}: {error}")) {
        if let Token::Template(raw) = &spanned.token {
            for interpolation in interpolations(raw) {
                found.push(Token::Newline);
                found.extend(tokens(interpolation));
                found.push(Token::Newline);
            }
        }
        found.push(spanned.token);
    }
    found
}

fn calls_member(source: &str, names: &[&str]) -> bool {
    tokens(source).windows(3).any(|window| {
        matches!(
            window,
            [Token::Dot, Token::Identifier(name), Token::LeftParen] if names.contains(&name.as_str())
        )
    })
}

fn starts_statement(previous: Option<&Token>) -> bool {
    matches!(
        previous,
        None | Some(
            Token::Newline
                | Token::Semicolon
                | Token::Indent
                | Token::Dedent
                | Token::Colon
                | Token::LeftBrace
        )
    )
}

fn header_length(tokens: &[Token]) -> Option<usize> {
    match tokens {
        [
            Token::Identifier(_),
            Token::Comma,
            Token::Identifier(_),
            Token::Keyword(Keyword::In | Keyword::Of),
            ..,
        ] => Some(4),
        [
            Token::Identifier(_),
            Token::Keyword(Keyword::In | Keyword::Of),
            ..,
        ] => Some(2),
        _ => None,
    }
}

fn guarded_header(tokens: &[Token]) -> bool {
    let Some(names) = header_length(tokens) else {
        return false;
    };
    let mut depth = 0_usize;
    let mut conditionals = 0_usize;
    let mut ifs = 0_usize;
    let mut elses = 0_usize;
    for token in &tokens[names..] {
        match token {
            Token::LeftParen | Token::LeftBracket | Token::LeftBrace => depth += 1,
            Token::RightParen | Token::RightBracket | Token::RightBrace if depth == 0 => break,
            Token::RightParen | Token::RightBracket | Token::RightBrace => depth -= 1,
            Token::Question if depth == 0 => conditionals += 1,
            Token::Colon if depth == 0 && conditionals > 0 => conditionals -= 1,
            Token::Colon
            | Token::Newline
            | Token::Semicolon
            | Token::Indent
            | Token::Dedent
            | Token::Eof
                if depth == 0 =>
            {
                break;
            }
            Token::Keyword(Keyword::If) if depth == 0 => ifs += 1,
            Token::Keyword(Keyword::Else) if depth == 0 => elses += 1,
            _ => {}
        }
    }
    ifs > elses
}

fn writes_guard(source: &str) -> bool {
    let tokens = tokens(source);
    tokens.iter().enumerate().any(|(index, token)| {
        *token == Token::Keyword(Keyword::For)
            && starts_statement(
                index
                    .checked_sub(1)
                    .and_then(|previous| tokens.get(previous)),
            )
            && guarded_header(&tokens[index + 1..])
    })
}

fn lexer_tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn nested(source: &str) -> String {
    let mut spelled = String::new();
    let mut rest = source;
    while let Some(start) = rest.find("for ") {
        let Some(colon) = rest[start..].find(':').map(|offset| start + offset) else {
            break;
        };
        let header = &rest[start..colon];
        match header.rfind(" if ") {
            Some(guard) => {
                spelled.push_str(&rest[..start]);
                spelled.push_str(&header[..guard]);
                spelled.push_str(": if");
                spelled.push_str(&header[guard + 3..]);
            }
            None => spelled.push_str(&rest[..colon]),
        }
        spelled.push(':');
        rest = &rest[colon + 1..];
    }
    spelled.push_str(rest);
    spelled
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn same_tree(guarded: &str, spelled: &str) {
    assert!(writes_guard(guarded), "{guarded}");
    assert!(!writes_guard(spelled), "{spelled}");
    assert_eq!(tree(guarded), tree(spelled), "{guarded}");
}

fn evaluation(source: &str) -> Result<String, String> {
    let mut runtime = Runtime::new();
    let value = runtime.run(source).map_err(|error| error.to_string())?;
    assert!(runtime.take_assertions().is_empty(), "{source}");
    assert_eq!(
        runtime.assertions_run(),
        common::assertions::protected_assertions(&tree(source)).len(),
        "{source}"
    );
    Ok(runtime.serialize_json(&value).unwrap())
}

fn result(source: &str) -> String {
    evaluation(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn failure(source: &str) -> String {
    Runtime::new()
        .run(source)
        .expect_err("the program raises an error")
        .to_string()
}

fn outcome(source: &str) -> String {
    evaluation(source).unwrap_or_else(|error| error)
}

fn same_run(guarded: &str) -> String {
    let spelled = nested(guarded);
    same_tree(guarded, &spelled);
    let written = outcome(guarded);
    assert_eq!(written, outcome(&spelled), "{guarded}");
    written
}

#[test]
fn only_the_new_cases_write_guarded_headers_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut guarded = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_guard(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        guarded += 1;
        let count = common::assertions::protected_assertions(&parse(&case.source).unwrap()).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        let mut runtime = Runtime::new();
        common::check_with_count(&mut runtime, case, count)
            .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
        assert_eq!(runtime.assertions_run(), count, "{}", case.title);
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
    assert_eq!(guarded, 7);
    assert_eq!(assertions, 17);
    assert_eq!(cases, 1623);
}

#[test]
fn every_new_case_parses_and_runs_as_its_nested_spelling() {
    let documents = documents();
    for counterpart in &COUNTERPARTS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == counterpart.title)
            .unwrap_or_else(|| panic!("{} is in its document", counterpart.title));
        let spelled = nested(&case.source);
        same_tree(&case.source, &spelled);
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
        let assertions = common::assertions::protected_assertions(&parse(&case.source).unwrap());
        let mut outputs = Vec::new();
        for source in [&case.source, &spelled] {
            let mut runtime = Runtime::new();
            let value = common::check_with_count(
                &mut runtime,
                &common::Case {
                    title: case.title.clone(),
                    source: source.clone(),
                    expected: case.expected.clone(),
                },
                assertions.len(),
            )
            .unwrap_or_else(|reason| panic!("{}: {reason}", counterpart.title));
            assert_eq!(
                runtime.assertions_run(),
                assertions.len(),
                "{}",
                counterpart.title
            );
            outputs.push(runtime.serialize_json(&value).unwrap());
        }
        assert_eq!(outputs[0], outputs[1], "{}", counterpart.title);
    }
}

#[test]
fn the_audit_finds_every_guarded_header_and_nothing_else() {
    for source in [
        "for x in xs if c: pass",
        "for x of xs if c: pass",
        "for k, v in o if v: pass",
        "for k, v of o if v: pass",
        "for x in xs if c:\n    pass",
        "for x in xs if c: { pass }",
        "for x in xs if a if b else c: pass",
        "for x in xs if c else ys if d: pass",
        "for x in f(a, b) if x.ok: pass",
        "for x in xs if a ? b : c: pass",
        "if t: for x in xs if c: pass",
        "def f(): for x in xs if c: pass",
        "g = () => { for x in xs if c: pass }",
        "`${(() => { for x in xs if c: pass })()}`",
        "a = 1; for x in xs if c: pass",
        "for x in xs: for y in ys if c: pass",
    ] {
        assert!(writes_guard(source), "{source}");
    }
    for source in [
        "for x in xs: if c: pass",
        "for x in xs if c else ys: pass",
        "for x of xs:\n    if c: pass",
        "for k, v of o: if v: pass",
        "[x for x in xs if c]",
        "[x for x in xs if a if b]",
        "for Order if it.total > 1:\n    pass",
        "for Order:\n    if it.total > 1: pass",
        "for x in xs.filter(x -> x if c else d): pass",
        "\"for x in xs if c: pass\"",
        "# for x in xs if c: pass\nx = 1",
        "while x < 3 if true:\n    pass",
        "x = a if b else c",
        "f(for)",
    ] {
        assert!(!writes_guard(source), "{source}");
    }
}

#[test]
fn the_new_cases_stand_after_nuc_172_and_before_nuc_157() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own) in [
        (&spec, &SPEC_TITLES[..]),
        (&reference, &[REFERENCE_TITLE][..]),
        (&readme, &[README_TITLE][..]),
        (&examples, &[EXAMPLES_TITLE][..]),
    ] {
        let positions: Vec<usize> = own
            .iter()
            .map(|title| {
                cases
                    .iter()
                    .position(|case| case.title == *title)
                    .unwrap_or_else(|| panic!("{title} is in its document"))
            })
            .collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "{}",
            own[0]
        );
        let removals = cases
            .iter()
            .rposition(|case| calls_member(&case.source, &["removeWhere"]))
            .expect("the cases of NUC 172 stand in every document");
        let padding = cases
            .iter()
            .position(|case| calls_member(&case.source, &["rjust", "ljust", "PadLeft", "PadRight"]))
            .expect("the cases of NUC 157 stand in every document");
        assert!(removals < positions[0], "{}", own[0]);
        assert!(positions[positions.len() - 1] < padding, "{}", own[0]);
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Guarded for loops\n\n```\n")
        .expect("the language reference documents guarded loops");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("10"));
    for line in [
        "[NUC 174](nuc-0174.md)",
        "for name in source if condition:       body only for the items the condition holds for (NUC 174)",
        "for key, value of source if condition: the same guard on an entry loop; exactly the nested if (NUC 174)",
        "[guarded loop contract](../nucleoid.spec.md#guarded-for-loops)",
        "with or without a [guard](#guarded-for-loops)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    assert!(include_str!("../FEATURES.md").contains("[NUC 174](docs/nuc-0174.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 174](nuc-0174.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Guarded for loops\n")
        .expect("the specification states guarded loops");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/guarded_for_loops.rs`"));
    assert!(contract.contains("[NUC 174](docs/nuc-0174.md)"));
}

#[test]
fn the_four_headers_build_the_trees_of_their_nested_spellings() {
    for (guarded, spelled) in [
        (
            "for o in Order if o.total > 1: s += o.total",
            "for o in Order: if o.total > 1: s += o.total",
        ),
        (
            "for o of Order if o.total > 1: s += o.total",
            "for o of Order: if o.total > 1: s += o.total",
        ),
        (
            "for k, v in box if v > 1: s += v",
            "for k, v in box: if v > 1: s += v",
        ),
        (
            "for k, v of box if v > 1: s += v",
            "for k, v of box: if v > 1: s += v",
        ),
        (
            "for o in Order if o.total > 1:\n    s += o.total\n    n += 1\nn",
            "for o in Order:\n    if o.total > 1:\n        s += o.total\n        n += 1\nn",
        ),
        (
            "for k, v of box if v > 1:\n    s += v\nn",
            "for k, v of box:\n    if v > 1:\n        s += v\nn",
        ),
        (
            "for o in Order if o.total > 1: { s += o.total; n += 1 }",
            "for o in Order: if o.total > 1: { s += o.total; n += 1 }",
        ),
        (
            "for o in Order if o.total > 1: s += o.total; n += 1\nn",
            "for o in Order: if o.total > 1: s += o.total; n += 1\nn",
        ),
        (
            "for ch of \"abc\" if ch != \"b\": t += ch",
            "for ch of \"abc\": if ch != \"b\": t += ch",
        ),
    ] {
        same_tree(guarded, spelled);
        assert_eq!(
            parse_program(guarded).unwrap().statements,
            parse_program(spelled).unwrap().statements,
            "{guarded}"
        );
    }
    let single = tree("for o in Order if o.total > 1: s += o.total");
    let [Stmt::For { body, .. }] = single.as_slice() else {
        panic!("a guarded loop is one for statement");
    };
    assert!(matches!(
        body.as_slice(),
        [Stmt::If {
            alternate: None,
            ..
        }]
    ));
    let entries = tree("for k, v of box if v > 1: s += v");
    let [Stmt::ForEntries { body, .. }] = entries.as_slice() else {
        panic!("a guarded entry loop is one entry loop");
    };
    assert!(matches!(
        body.as_slice(),
        [Stmt::If {
            alternate: None,
            ..
        }]
    ));
}

#[test]
fn the_source_keeps_its_accepted_reading() {
    same_tree(
        "for item in xs if c else ys if d: n += 1",
        "for item in xs if c else ys: if d: n += 1",
    );
    assert_eq!(
        tree("for item in xs if c else ys: n += 1"),
        tree("for item in (xs if c else ys): n += 1")
    );
    assert!(!writes_guard("for item in xs if c else ys: n += 1"));
    for (source, expected) in [
        (
            "xs = [a, b]\nys = [c]\nn = 0\nfor item in xs if false else ys if item.total > 2: n += item.total\nn",
            "3.0",
        ),
        (
            "xs = [a, b]\nys = [c]\nn = 0\nfor item in xs if true else ys if item.total > 1: n += item.total\nn",
            "2.0",
        ),
        (
            "n = 0\nfor o in Order.filter(o -> o.total > 1) if o.total < 3: n += o.total\nn",
            "2.0",
        ),
        (
            "n = []\nfor o in [c, a] if o.total > 0: n.push(o.total)\nn",
            "[3.0,1.0]",
        ),
        (
            "def pick() => [b, c]\nn = 0\nfor o in pick() if o.total != 2: n += o.total\nn",
            "3.0",
        ),
        ("n = 0\nfor o in (Order) if o.total > 2: n += 1\nn", "1.0"),
    ] {
        let source = format!("{ORDERS}{source}");
        assert_eq!(same_run(&source), expected, "{source}");
    }
    for source in [
        "for i in 0..<3 if i > 0: pass",
        "for k, v of 0..<3 if v: pass",
    ] {
        let error = failure(source);
        assert!(
            error.starts_with("SyntaxError: Expected a property but found '.' (line 1, column "),
            "{error}"
        );
        assert_eq!(failure(&nested(source)), error, "{source}");
    }
}

#[test]
fn the_guard_reads_as_the_condition_of_an_if_in_every_parse_pass() {
    for guard in [
        "o.total > 1",
        "o.total is 2",
        "o.total is not 2",
        "not o.total == 2",
        "o.total > 1 and o.total < 3",
        "o.total < 2 or o.total > 2",
        "o.total in [1, 3]",
        "o.total in 2..=3",
        "o.total !in [2]",
        "all p in Order: p.total > 0",
        "any q in Order: q.total > o.total",
        "[p for p in Order if p.total < 3].length > o.total",
        "Order.map(p -> p.total).some(> 2)",
        "`${o.total}` == \"2\"",
        "o.total if o.total > 1 else false",
        "o.total > 1 ? true : false",
        "o.total ?? false",
        "Math.max(o.total, 2) == 2",
        "(o.total > 1)",
    ] {
        let source = format!("{ORDERS}n = []\nfor o in Order if {guard}: n.push(o.total)\nn");
        let spelled = format!("{ORDERS}n = []\nfor o in Order: if {guard}: n.push(o.total)\nn");
        same_tree(&source, &spelled);
        assert_eq!(result(&source), result(&spelled), "{guard}");
    }
    let source = "class Shelf(limit):\n    this.limit = limit\n    def heavy(self, items):\n        names = []\n        for item in items if item.kg > self.limit: names.push(item.name)\n        return names\nclass Item(name, kg):\n    this.name = name\n    this.kg = kg\nboxes = [Item(\"a\", 1), Item(\"b\", 5), Item(\"c\", 9)]\nShelf(4).heavy(boxes)";
    assert_eq!(same_run(source), "[\"b\",\"c\"]");
}

#[test]
fn every_inside_a_guard_or_its_suite_is_misplaced() {
    for (tail, expected) in [
        (
            "for o in Order if every Order.total > 0: pass",
            "SyntaxError: Use all instead of every inside if (line 6, column 19)",
        ),
        (
            "for o in Order if true: x = every Order",
            "SyntaxError: Use all instead of every inside if (line 6, column 29)",
        ),
        (
            "for k, v of {a: 1} if every Order.total: pass",
            "SyntaxError: Use all instead of every inside if (line 6, column 23)",
        ),
        (
            "for o in Order if (true if every Order else false): pass",
            "SyntaxError: Use all instead of every inside if (line 6, column 28)",
        ),
    ] {
        let source = format!("{ORDERS}{tail}");
        assert_eq!(failure(&source), expected, "{tail}");
    }
    assert_eq!(
        failure(&format!(
            "{ORDERS}for o in Order: if every Order.total > 0: pass"
        )),
        "SyntaxError: Use all instead of every inside if (line 6, column 20)"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}n = 0\nfor o in Order if all p in Order: p.total > 0: n += o.total\nn"
        )),
        "6.0"
    );
}

#[test]
fn the_guard_is_tested_for_each_item_after_the_binding_and_the_earlier_bodies() {
    assert_eq!(
        same_run(&format!(
            "{GRANTS}for grant in Grant if grant.ask <= budget: budget -= grant.ask\nbudget"
        )),
        "0.0"
    );
    assert_eq!(
        result(&format!(
            "{GRANTS}for grant in Grant.filter(grant -> grant.ask <= budget): budget -= grant.ask\nbudget"
        )),
        "-5.0"
    );
    assert_eq!(
        same_run(&format!(
            "{ORDERS}log = []\ndef check(o):\n    log.push(\"test \" + o.total)\n    return o.total != 2\nfor o in Order if check(o): log.push(\"body \" + o.total)\nlog"
        )),
        "[\"test 1\",\"body 1\",\"test 2\",\"test 3\",\"body 3\"]"
    );
    assert_eq!(
        same_run(&format!(
            "{ORDERS}seen = []\nfor o in Order if o.total != 2: seen.push(o.total); c.total = 2\n[seen, c.total]"
        )),
        "[[1.0],2.0]"
    );
    assert_eq!(
        same_run(
            "box = {a: 1, b: 2, c: 3}\nkeys = []\nfor k, v of box if v != 2: keys.push(k + v)\nkeys"
        ),
        "[\"a1\",\"c3\"]"
    );
    assert_eq!(
        same_run("t = \"\"\nfor ch of \"banana\" if ch != \"a\": t += ch\nt"),
        "\"bnn\""
    );
}

#[test]
fn a_guarded_loop_takes_one_guard_and_no_else() {
    for (source, expected) in [
        (
            "xs = []\nfor item in xs if true: pass\nelse: pass",
            "SyntaxError: Unexpected keyword 'else' (line 3, column 5)",
        ),
        (
            "xs = []\nfor item in xs if true:\n    pass\nelse:\n    pass",
            "SyntaxError: Unexpected keyword 'else' (line 4, column 5)",
        ),
        (
            "xs = []\nfor item in xs if true if false: pass",
            "SyntaxError: Expected ':' but found keyword 'if' (line 2, column 24)",
        ),
        (
            "o = {a: 1}\nfor k, v of o if v if v: pass",
            "SyntaxError: Expected ':' but found keyword 'if' (line 2, column 20)",
        ),
    ] {
        assert_eq!(failure(source), expected, "{source}");
    }
    assert_eq!(
        result(&format!(
            "{ORDERS}n = []\nfor o in Order: if o.total > 1: n.push(o.total)\nelse: n.push(0)\nn"
        )),
        "[0.0,2.0,3.0]"
    );
}

#[test]
fn malformed_guards_report_where_the_parser_stops() {
    for (source, expected) in [
        (
            "for item in xs if: pass",
            "SyntaxError: Unexpected ':' (line 1, column 20)",
        ),
        (
            "for item in xs if true\n    pass",
            "SyntaxError: Expected ':' but found end of line (line 1, column 19)",
        ),
        (
            "for item in xs if true if false: pass",
            "SyntaxError: Expected ':' but found keyword 'if' (line 1, column 24)",
        ),
        (
            "for item in xs if\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "for item in xs if",
            "SyntaxError: Unexpected end of input (line 1, column 18)",
        ),
        (
            "for k, v of o if: pass",
            "SyntaxError: Unexpected ':' (line 1, column 19)",
        ),
        (
            "for Order if it.total > 1:\n    pass",
            "SyntaxError: Expected 'of' in for statement (line 1, column 11)",
        ),
    ] {
        assert_eq!(failure(source), expected, "{source}");
    }
}

#[test]
fn the_implicit_form_and_the_other_headers_keep_their_readings() {
    for (source, expected) in [
        (
            "n = 0\nfor Order if it.total > 1:\n    n += 1\nn",
            "SyntaxError: Expected 'of' in for statement (line 7, column 11)",
        ),
        (
            "x = 0\nwhile x < 3 if true:\n    x += 1\nx",
            "ReferenceError: while is not defined (line 7, column 1)",
        ),
        (
            "for = 1",
            "SyntaxError: Expected a name but found '=' (line 6, column 7)",
        ),
    ] {
        assert_eq!(failure(&format!("{ORDERS}{source}")), expected, "{source}");
    }
    assert!(
        failure(&format!("{ORDERS}[x for x in [1, 2, 3] if x > 1 if x > 2]"))
            .starts_with("SyntaxError: Expected ']' but found keyword 'if' (line 6, column ")
    );
    for (source, expected) in [
        ("n = 0\nfor Order:\n    if it.total > 1: n += 1\nn", "2.0"),
        ("n = 0\nrepeat 2 if true else 3:\n    n += 1\nn", "2.0"),
        ("[o.total for o in Order if o.total > 1]", "[2.0,3.0]"),
        (
            "s = 0\nfor o in Order: if o.total > 1: s += o.total\ns",
            "5.0",
        ),
        ("x = 1 if true else 2\nx", "1.0"),
        (
            "s = 0\nfor o in Order.filter(o -> o.total > 1): s += o.total\ns",
            "5.0",
        ),
    ] {
        assert_eq!(result(&format!("{ORDERS}{source}")), expected, "{source}");
    }
}

#[test]
fn guarded_loops_run_in_functions_methods_lambdas_and_blocks() {
    for (tail, expected) in [
        (
            "def first(limit):\n    for o in Order if o.total > limit:\n        return o.total\n    return 0\n[first(0), first(2), first(3)]",
            "[1.0,3.0,0.0]",
        ),
        (
            "s = []\nf = (limit) => { for o in Order if o.total > limit: s.push(o.total) }\nf(1)\ns",
            "[2.0,3.0]",
        ),
        (
            "s = []\n{ for o in Order if o.total < 3: s.push(o.total) }\ns",
            "[1.0,2.0]",
        ),
        (
            "s = []\nif true:\n    for o in Order if o.total != 1: s.push(o.total)\ns",
            "[2.0,3.0]",
        ),
        (
            "s = []\ntry:\n    for o in Order if o.total > 1: s.push(o.total)\ncatch:\n    s.push(0)\nfinally:\n    s.push(9)\ns",
            "[2.0,3.0,9.0]",
        ),
        (
            "s = []\nfor o in Order if o.total > 1: for p in Order if p.total < o.total: s.push(o.total * 10 + p.total)\ns",
            "[21.0,31.0,32.0]",
        ),
        (
            "s = []\ndef run():\n    defer:\n        for o in Order if o.total > 1: s.push(o.total)\n    s.push(0)\nrun()\ns",
            "[0.0,2.0,3.0]",
        ),
        (
            "class Tally(floor):\n    this.floor = floor\n    this.seen = []\n    def count():\n        for o in Order if o.total >= this.floor: this.seen.push(o.total)\n        return this.seen\nTally(2).count()",
            "[2.0,3.0]",
        ),
    ] {
        let source = format!("{ORDERS}{tail}");
        assert_eq!(same_run(&source), expected, "{tail}");
    }
}

#[test]
fn failed_statements_and_suppositions_roll_back_guarded_loops() {
    for (tail, expected) in [
        (
            "failure = \"\"\ntry:\n    for o in Order if o.total > 1: o.total += 10\n    assert(Order.map(o -> o.total), [1, 12, 13])\n    missing\ncatch error:\n    failure = error\n[failure, Order.map(o -> o.total)]",
            "[\"ReferenceError: missing is not defined\",[1.0,2.0,3.0]]",
        ),
        (
            "failure = \"\"\ntry:\n    for o in Order if o.total > 1: o.total -= 5; if o.total < 0: throw \"negative \" + o.total\ncatch error:\n    failure = error\n[failure, Order.map(o -> o.total)]",
            "[\"negative -3\",[1.0,2.0,3.0]]",
        ),
        (
            "total = Order.sum(o -> o.total)\nsuppose:\n    for o in Order if o.total > 1: o.total = 0\n    assert(total, 1)\n[total, Order.map(o -> o.total)]",
            "[6.0,[1.0,2.0,3.0]]",
        ),
    ] {
        let source = format!("{ORDERS}{tail}");
        assert_eq!(same_run(&source), expected, "{tail}");
    }
}

#[test]
fn declarations_follow_guarded_loops_that_run_once() {
    let source = format!(
        "{ORDERS}total = Order.sum(o -> o.total)\nbig = Order.count(o -> o.total > 2)\nfor o in Order if o.total < 3: o.total += 1\nassert([total, big], [8, 2])\na.total = 1\nassert([total, big], [7, 2])\nfor o in Order if o.total < 3: o.total += 1\n[total, big]"
    );
    assert_eq!(same_run(&source), "[8.0,2.0]");
}

#[test]
fn the_nesting_limits_are_those_of_the_nested_spelling_but_for_the_guard() {
    let body = |depth: usize| {
        format!(
            "n = 0\nxs = [{{}}]\nfor x in xs if true: {}n = 1\nn",
            "if true: ".repeat(depth)
        )
    };
    assert_eq!(same_run(&body(59)), "0.0");
    for source in [body(60), nested(&body(60))] {
        assert!(
            failure(&source)
                .starts_with("SyntaxError: Expressions are nested too deeply (line 3, "),
            "{source}"
        );
    }
    let guard = |depth: usize| {
        format!(
            "xs = []\nfor x in xs if {}true{}: pass\n1",
            "(".repeat(depth),
            ")".repeat(depth)
        )
    };
    assert_eq!(result(&guard(62)), "1.0");
    assert!(
        failure(&nested(&guard(62))).starts_with("SyntaxError: Expressions are nested too deeply")
    );
    assert!(failure(&guard(63)).starts_with("SyntaxError: Expressions are nested too deeply"));
    let chain =
        |levels: usize| format!("xs = []\n{}pass\n1", "for x in xs if true: ".repeat(levels));
    assert_eq!(same_run(&chain(31)), "1.0");
    assert!(failure(&chain(32)).starts_with("SyntaxError: Statements are nested too deeply"));
    assert!(
        failure(&nested(&chain(32))).starts_with("SyntaxError: Expressions are nested too deeply")
    );
}

#[test]
fn parse_functions_and_templates_read_guards() {
    assert_eq!(
        parse_expression("() => { for o in Order if o.total > 1: s.push(o) }").unwrap(),
        parse_expression("() => { for o in Order: if o.total > 1: s.push(o) }").unwrap()
    );
    assert_eq!(
        parse_expression("f(() => { for o in Order if o.ok: s.push(o) }) if guarded").unwrap(),
        parse_expression("f(() => { for o in Order: if o.ok: s.push(o) }) if guarded").unwrap()
    );
    assert!(parse("for o in Order if o.total > 1: s.push(o)").is_ok());
    assert!(parse_program("for o in Order if o.total > 1: s.push(o)").is_ok());
    let template = format!(
        "{ORDERS}s = []\nf = () => {{ for o in Order if o.total > 1: s.push(o.total) }}\n`${{f()}} ${{s.length}}`"
    );
    assert_eq!(same_run(&template), "\"null 2\"");
    let interpolated = format!(
        "{ORDERS}s = []\n`${{(() => {{ for o in Order if o.total > 1: s.push(o.total) }})()}}`\ns"
    );
    assert_eq!(same_run(&interpolated), "[2.0,3.0]");
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.174.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut entries = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-174-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(writes_guard(&record.code), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        let spelled = nested(&record.code);
        assert!(!writes_guard(&spelled), "{}", record.id);
        assert_eq!(tree(&record.code), tree(&spelled), "{}", record.id);
        if tokens(&record.code).windows(3).any(|window| {
            matches!(
                window,
                [
                    Token::Keyword(Keyword::For),
                    Token::Identifier(_),
                    Token::Comma
                ]
            )
        }) {
            entries += 1;
        }
        let count = common::assertions::protected_assertions(&parse(&record.code).unwrap()).len();
        let mut runtime = Runtime::new();
        common::check_with_count(
            &mut runtime,
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        )
        .unwrap_or_else(|reason| panic!("{}: {reason}", record.id));
        assert_eq!(runtime.assertions_run(), count, "{}", record.id);
    }
    assert_eq!(entries, 1);
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "nucleoid-guarded-for-loops-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_run_guarded_loops() {
    let program = format!(
        "{ORDERS}total = Order.sum(o -> o.total)\ndef bump(limit): for o in Order if o.total > limit: o.total += 10\nbump(1)\nbox = {{x: 1, y: 2}}\nseen = []\nfor k, v of box if v > 1: seen.push(k)\n[total, seen]"
    );
    let spelled = nested(&program);
    same_tree(&program, &spelled);
    let file = SourceFile::new("file");
    for options in [
        &[][..],
        &["--json"][..],
        &["--graph"][..],
        &["--json", "--graph"][..],
    ] {
        let written = file.run(&program, options);
        let accepted = file.run(&spelled, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(written.stderr.is_empty(), "{options:?} {written:?}");
        assert_eq!(written.stdout, accepted.stdout, "{options:?}");
    }
    assert_eq!(
        String::from_utf8(file.run(&program, &["--json"]).stdout).unwrap(),
        "[26.0,[\"y\"]]\n"
    );
    let failed = file.run("xs = []\nfor item in xs if: pass\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "SyntaxError: Unexpected ':' (line 2, column 20)\n"
    );
    let session = "class Order(total):\n    this.total = total\n\na = Order(1)\nb = Order(2)\nc = Order(3)\ns = 0\nfor o in Order if o.total > 1: s += o.total\ns\nfor o in Order if o.total < 3:\n    s += 10 * o.total\n\ns\nfor o in Order if:\n\ns\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Unexpected ':' (line 1, column 18)\n",
                "{options:?}"
            );
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "0.0\nnull\n5.0\nnull\n35.0\n35.0\n"
            } else {
                "0\nnull\n5\nnull\n35\n35\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
        }
    }
}

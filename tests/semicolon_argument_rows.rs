mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Stmt, parse, parse_program};
use nucleoid::{Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid builds one instance for each row of constructor arguments",
    "Nucleoid calls a function once for each argument row in a class level rule and keeps the list live",
    "Nucleoid rolls back the earlier rows of a call when a later row fails",
];
const REFERENCE_TITLE: &str = "Nucleoid separates the argument rows of a call with semicolons";
const FEATURES_TITLE: &str = "Argument rows add one item per row";
const EXAMPLES_TITLE: &str = "Argument rows find several letters in a word at once";

struct Counterpart {
    title: &'static str,
    written: &'static str,
    spelled: &'static str,
    accepted: &'static str,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        written: "Task(hours=3, done=true; hours=5; hours=2)",
        spelled: "[Task(hours=3, done=true), Task(hours=5), Task(hours=2)]",
        accepted: "class Task\nTask(hours=3 done=true) Task(hours=5) Task(hours=2)\nassert: Task.sum(task -> task.hours), 10\nTask.count(task -> !task.done)\n",
        before: 51,
        after: 48,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        written: "Math.min($Tile.w, 4; $Tile.h, 4)",
        spelled: "[Math.min($Tile.w, 4), Math.min($Tile.h, 4)]",
        accepted: "class Tile\n$Tile.fit = [.w, .h].map(v -> v < 4 ? v : 4)\nt = Tile(w=3 h=5)\nassert: t.fit, [3\n4]\nt.h = 2\nt.fit\n",
        before: 60,
        after: 58,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        written: "Ticket(price=20; price=40)",
        spelled: "[Ticket(price=20), Ticket(price=40)]",
        accepted: "class Ticket\nif $Ticket.price > 30: throw Ticket.length\ntry: Ticket(price=20); Ticket(price=40) catch: assert: error, 2\nTicket.length\n",
        before: 41,
        after: 38,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        written: "Room(\n    beds=2, rate=40;\n    beds=1, rate=30\n)",
        spelled: "[\n    Room(beds=2, rate=40),\n    Room(beds=1, rate=30)\n]",
        accepted: "class Room\nRoom(beds=2 rate=40) Room(beds=1 rate=30) Room.sum(room -> room.beds * room.rate)\n",
        before: 35,
        after: 34,
    },
    Counterpart {
        title: FEATURES_TITLE,
        written: "Item(qty=2, price=3; qty=1, price=5)",
        spelled: "[Item(qty=2, price=3), Item(qty=1, price=5)]",
        accepted: "class Item\nItem(qty=2 price=3) Item(qty=1 price=5) Item.map(item -> item.qty * item.price)\n",
        before: 35,
        after: 34,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        written: "word.indexOf(\"c\"; \"a\")",
        spelled: "[word.indexOf(\"c\"), word.indexOf(\"a\")]",
        accepted: "word = \"abc\"\nspots = [word.indexOf(\"c\")\nword.indexOf(\"a\")]\nassert: spots, [2\n0]\nword = \"ca\"\nspots\n",
        before: 35,
        after: 30,
    },
];

struct Rows {
    written: &'static str,
    spelled: &'static [&'static str],
}

const ROWS: [Rows; 22] = [
    Rows {
        written: "1; 2",
        spelled: &["1", "2"],
    },
    Rows {
        written: "1, 2; 3",
        spelled: &["1, 2", "3"],
    },
    Rows {
        written: "1; 2, 3; 4, 5, 6",
        spelled: &["1", "2, 3", "4, 5, 6"],
    },
    Rows {
        written: "1, 2;",
        spelled: &["1, 2"],
    },
    Rows {
        written: "1,; 2,",
        spelled: &["1", "2"],
    },
    Rows {
        written: "1, 2,;",
        spelled: &["1, 2"],
    },
    Rows {
        written: "a=1, b=2; a=3",
        spelled: &["a=1, b=2", "a=3"],
    },
    Rows {
        written: "a=1 b=2; a=3 b=4",
        spelled: &["a=1 b=2", "a=3 b=4"],
    },
    Rows {
        written: ".a; .b.c",
        spelled: &[".a", ".b.c"],
    },
    Rows {
        written: "> 1; * 2 + 1",
        spelled: &["> 1", "* 2 + 1"],
    },
    Rows {
        written: "1; > 2, 3",
        spelled: &["1", "> 2, 3"],
    },
    Rows {
        written: "x -> x; lambda: 1; (y) => y",
        spelled: &["x -> x", "lambda: 1", "(y) => y"],
    },
    Rows {
        written: "[1; 2]; [3, 4]",
        spelled: &["[[1], [2]]", "[3, 4]"],
    },
    Rows {
        written: "g(1; 2); 3",
        spelled: &["[g(1), g(2)]", "3"],
    },
    Rows {
        written: "g(h(1; 2); 3), 4; 5",
        spelled: &["[g([h(1), h(2)]), g(3)], 4", "5"],
    },
    Rows {
        written: "{a: 1; b: 2}; x => { y = x; y }",
        spelled: &["{a: 1; b: 2}", "x => { y = x; y }"],
    },
    Rows {
        written: "\"a;b\"; 'c'",
        spelled: &["\"a;b\"", "'c'"],
    },
    Rows {
        written: "1, # c; d\n2; /* ; */ 3",
        spelled: &["1, 2", "3"],
    },
    Rows {
        written: "\n    1, 2;\n    3, 4\n",
        spelled: &["1, 2", "3, 4"],
    },
    Rows {
        written: "\n    1\n    , 2;\n\n    3;\n",
        spelled: &["1, 2", "3"],
    },
    Rows {
        written: "a if c else b; c ? a : b",
        spelled: &["a if c else b", "c ? a : b"],
    },
    Rows {
        written: "-a ** 2, a ?? b; !c, x in xs",
        spelled: &["-a ** 2, a ?? b", "!c, x in xs"],
    },
];

const CALLEES: [&str; 11] = [
    "f",
    "Pt",
    "new Pt",
    "this.add",
    "self.add",
    "$Pt.items.push",
    "Math.max",
    "o.a.b.c",
    "(f)",
    "(o.a.b.c)",
    "new (Pt)",
];

const POSITIONS: [&str; 16] = [
    "CALL",
    "x = CALL",
    "x is CALL",
    "def h() => CALL",
    "def h():\n    return CALL",
    "h = () => CALL",
    "xs.map(v -> CALL)",
    "k(CALL, 0)",
    "[CALL, 0]",
    "if CALL: y = 1",
    "suppose a = 1: CALL",
    "try: CALL catch: 0",
    "class Pt\n$Pt.v = CALL",
    "y = `<${CALL}>`",
    "y = f\"<{CALL}>\"",
    "y = \"<${CALL}>\"",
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

fn f_string_interpolations(raw: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = raw;
    while let Some(open) = rest.find('{') {
        if rest[open + 1..].starts_with('{') {
            rest = &rest[open + 2..];
            continue;
        }
        let body = &rest[open + 1..];
        let mut depth = 0_usize;
        let mut end = body.len();
        for (index, character) in body.char_indices() {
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
        found.push(&body[..end]);
        rest = &body[(end + 1).min(body.len())..];
    }
    found
}

fn argument_semicolons(source: &str) -> usize {
    let tokens = tokenize(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    let mut open = Vec::new();
    let mut found = 0;
    for spanned in &tokens {
        match &spanned.token {
            Token::LeftParen => open.push(true),
            Token::LeftBracket | Token::LeftBrace => open.push(false),
            Token::RightParen | Token::RightBracket | Token::RightBrace => {
                open.pop();
            }
            Token::Semicolon if open.last() == Some(&true) => found += 1,
            Token::Template(raw) | Token::StringTemplate(raw) => {
                found += interpolations(raw)
                    .into_iter()
                    .map(argument_semicolons)
                    .sum::<usize>();
            }
            Token::FString(raw) => {
                found += f_string_interpolations(raw)
                    .into_iter()
                    .map(argument_semicolons)
                    .sum::<usize>();
            }
            _ => {}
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

fn statements(source: &str) -> Result<Vec<Stmt>, String> {
    parse_program(source)
        .map(|program| program.statements)
        .map_err(|error| error.to_string())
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

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    let mut runtime = Runtime::new();
    match runtime.run(source) {
        Ok(value) => Ok(json_of(&runtime, &value)),
        Err(error) => Err(error.to_string()),
    }
}

fn evaluate(source: &str) -> serde_json::Value {
    outcome(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn without_position(error: &str) -> &str {
    error
        .rsplit_once(" (line ")
        .map_or(error, |(message, _)| message)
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

fn call_of(callee: &str, rows: &Rows) -> (String, String) {
    let written = format!("{callee}({})", rows.written);
    let calls: Vec<String> = rows
        .spelled
        .iter()
        .map(|row| format!("{callee}({row})"))
        .collect();
    (written, format!("[{}]", calls.join(", ")))
}

fn fits_an_interpolation(rows: &Rows) -> bool {
    !rows
        .written
        .contains(['"', '\'', '#', '\n', '{', '}', '`', '/'])
}

fn same_run(written: &str, spelled: &str) -> (Runtime, Runtime) {
    let mut actual = Runtime::new();
    let mut control = Runtime::new();
    let rows = actual.run(written).map(|value| json_of(&actual, &value));
    let list = control.run(spelled).map(|value| json_of(&control, &value));
    assert_eq!(
        rows.map_err(|error| error.to_string()),
        list.map_err(|error| error.to_string()),
        "{written}"
    );
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    (actual, control)
}

#[test]
fn only_the_new_cases_write_argument_rows_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(argument_semicolons(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(
            count > 0 || case.expected.is_some(),
            "{} states its behavior",
            case.title
        );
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
    assert_eq!(assertions, 4);
    assert_eq!(returns, 6);
    assert_eq!(cases, 1710);
}

#[test]
fn every_new_case_reads_as_its_list_spelling_and_beats_its_counterpart() {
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
            case.source.matches(counterpart.written).count(),
            1,
            "{}",
            counterpart.title
        );
        let spelled = case
            .source
            .replace(counterpart.written, counterpart.spelled);
        assert_eq!(argument_semicolons(&spelled), 0, "{}", counterpart.title);
        assert_eq!(
            argument_semicolons(counterpart.accepted),
            0,
            "{}",
            counterpart.title
        );
        assert_eq!(tree(&case.source), tree(&spelled), "{}", counterpart.title);
        assert_eq!(
            lexer_tokens(&case.source),
            counterpart.after,
            "{}",
            counterpart.title
        );
        assert_eq!(
            lexer_tokens(counterpart.accepted),
            counterpart.before,
            "{}",
            counterpart.title
        );
        assert!(
            counterpart.after < counterpart.before,
            "{}",
            counterpart.title
        );
        assert!(
            counterpart.after < lexer_tokens(&spelled),
            "{}",
            counterpart.title
        );
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            common::assertions::protected_assertions(&tree(counterpart.accepted)),
            assertions,
            "{}",
            counterpart.title
        );
        let written = run_checked(case, assertions.len());
        for source in [spelled.as_str(), counterpart.accepted] {
            let accepted = common::Case {
                title: case.title.clone(),
                source: source.to_string(),
                expected: case.expected.clone(),
            };
            assert_eq!(
                run_checked(&accepted, assertions.len()),
                written,
                "{}",
                counterpart.title
            );
        }
        before += counterpart.before;
        after += counterpart.after;
    }
    assert_eq!((before, after), (257, 242));
}

#[test]
fn the_new_cases_stand_after_nuc_175_and_before_nuc_179() {
    let [(_, spec), (_, reference), (_, features), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid rolls back an instance built with named arguments when a label repeats",
            "Nucleoid follows a property to any depth with a transitive path and keeps it live",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid separates named arguments by spaces or line breaks",
            "Nucleoid follows a ring of references around to its start with transitive paths",
        ),
        (
            &features,
            &[FEATURES_TITLE][..],
            "Named arguments describe each room without commas",
            "Transitive paths keep a site ready as its links change",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Named arguments keep a reading list without commas",
            "Transitive paths list the stations a trip reaches, nearest first",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} is in its document"))
        };
        let mut order = vec![position(previous)];
        order.extend(own.iter().map(|title| position(title)));
        order.push(position(following));
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{own:?}");
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Semicolon-separated argument rows\n\n```\n")
        .expect("the language reference documents argument rows");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("110"));
    for line in [
        "[NUC 229](nuc-0229.md)",
        "rows = Name(a=1; a=2)                  one call per argument row, the list of the calls (NUC 229)",
        "[argument row contract](../nucleoid.spec.md#semicolon-separated-argument-rows)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let named = reference
        .find("\n### Comma-free named arguments\n")
        .unwrap();
    let rows = reference
        .find("\n### Semicolon-separated argument rows\n")
        .unwrap();
    let initializing = reference
        .find("\n### Initializing constructor parameters\n")
        .unwrap();
    assert!(named < rows && rows < initializing);
    let comma_free = reference
        .find("\ninstance = Name(param=a extra=b)       ")
        .unwrap();
    let summary = reference.find("\nrows = Name(a=1; a=2) ").unwrap();
    assert!(comma_free < summary);
    assert!(include_str!("../FEATURES.md").contains("[NUC 229](docs/nuc-0229.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 229](nuc-0229.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let named = specification
        .find("\n## Comma-free named arguments\n")
        .unwrap();
    let selections = specification
        .find("\n## State-filtered reasoning selections\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Semicolon-separated argument rows\n")
        .expect("the specification states argument rows");
    assert!(named < before.len() && before.len() < selections);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/semicolon_argument_rows.rs`"));
    assert!(contract.contains("[NUC 229](docs/nuc-0229.md)"));
    assert!(!contract.contains("```"));
    let grammar = include_str!("../docs/nucleoid.ebnf");
    assert!(grammar.contains("argumentRows\n    ::= arguments SEMI (arguments SEMI)* arguments?"));
    assert!(grammar.contains("      | LPAREN argumentRows RPAREN"));
}

#[test]
fn every_row_call_builds_the_tree_of_its_list_spelling() {
    let mut equal = 0;
    let mut failing = 0;
    for callee in CALLEES {
        for rows in &ROWS {
            let (call, list) = call_of(callee, rows);
            for position in POSITIONS {
                if position.contains('<') && !fits_an_interpolation(rows) {
                    continue;
                }
                let written = position.replace("CALL", &call);
                let spelled = position.replace("CALL", &list);
                assert!(argument_semicolons(&written) > 0, "{written}");
                assert_eq!(argument_semicolons(&spelled), 0, "{spelled}");
                match (statements(&written), statements(&spelled)) {
                    (Ok(rows), Ok(list)) => {
                        assert_eq!(rows, list, "{written}");
                        equal += 1;
                    }
                    (Err(row_error), Err(list_error)) => {
                        assert_eq!(
                            without_position(&row_error),
                            without_position(&list_error),
                            "{written}"
                        );
                        assert!(rows.written.contains("a=1 b=2"), "{written}");
                        failing += 1;
                    }
                    (rows, list) => panic!("{written}\n{rows:?}\n{list:?}"),
                }
            }
        }
    }
    assert_eq!((equal, failing), (3611, 96));
    let program = parse_program("w = 3\nfit = Math.min(w, 4; 5, 4)\nfit").unwrap();
    assert_eq!(
        program.statements,
        parse_program("w = 3\nfit = [Math.min(w, 4), Math.min(5, 4)]\nfit")
            .unwrap()
            .statements
    );
    assert_eq!(program.positions.len(), 3);
}

#[test]
fn rows_take_every_argument_kind_and_run_as_their_list_spelling() {
    let setup = "class Pt\ndef f(a = 0, b = 0, c = 0) => [a, b, c]\ndef g(n) => n * 10\ndef ap(read) => read({a: 1, b: {c: 2}})\ndef at3(check) => check(3)\ndef call5(h) => h(5)\no = {a: {b: {c: (x, y = 1) => x * y}}}\nxs = []\n";
    for (written, spelled, expected) in [
        (
            "f(1; 2, 3; 4, 5, 6)",
            "[f(1), f(2, 3), f(4, 5, 6)]",
            Ok(json!([[1, 0, 0], [2, 3, 0], [4, 5, 6]])),
        ),
        ("f(1, 2;)", "[f(1, 2)]", Ok(json!([[1, 2, 0]]))),
        (
            "f(1,; 2,)",
            "[f(1), f(2)]",
            Ok(json!([[1, 0, 0], [2, 0, 0]])),
        ),
        (
            "f(\n    1, 2;\n    3\n)",
            "[f(1, 2), f(3)]",
            Ok(json!([[1, 2, 0], [3, 0, 0]])),
        ),
        (
            "Pt(a=1, b=2; a=3).map(p -> [p.a, p.b])",
            "[Pt(a=1, b=2), Pt(a=3)].map(p -> [p.a, p.b])",
            Ok(json!([[1, 2], [3, null]])),
        ),
        (
            "new Pt(a=1; a=2).map(p -> p.a)",
            "[new Pt(a=1), new Pt(a=2)].map(p -> p.a)",
            Ok(json!([1, 2])),
        ),
        (
            "Pt(a=1 b=2; a=3 b=4).map(p -> p.a + p.b)",
            "[Pt(a=1 b=2), Pt(a=3 b=4)].map(p -> p.a + p.b)",
            Ok(json!([3, 7])),
        ),
        (
            "(Pt)(a=5; a=6).length",
            "[(Pt)(a=5), (Pt)(a=6)].length",
            Ok(json!(2)),
        ),
        (
            "Math.max(1, 5; 7, 2)",
            "[Math.max(1, 5), Math.max(7, 2)]",
            Ok(json!([5, 7])),
        ),
        (
            "o.a.b.c(2; 3, 4)",
            "[o.a.b.c(2), o.a.b.c(3, 4)]",
            Ok(json!([2, 12])),
        ),
        ("(g)(1; 2)", "[(g)(1), (g)(2)]", Ok(json!([10, 20]))),
        (
            "(o.a.b.c)(2; 3)",
            "[(o.a.b.c)(2), (o.a.b.c)(3)]",
            Ok(json!([2, 3])),
        ),
        (
            "xs.push(1; 2, 3)\nxs",
            "[xs.push(1), xs.push(2, 3)]\nxs",
            Ok(json!([1, 2, 3])),
        ),
        ("ap(.a; .b.c)", "[ap(.a), ap(.b.c)]", Ok(json!([1, 2]))),
        (
            "at3(> 2; < 2; * 2 + 1)",
            "[at3(> 2), at3(< 2), at3(* 2 + 1)]",
            Ok(json!([true, false, 7])),
        ),
        (
            "call5(x -> x * 2; lambda: 1; (y) => y + 1)",
            "[call5(x -> x * 2), call5(lambda: 1), call5((y) => y + 1)]",
            Ok(json!([10, 1, 6])),
        ),
        (
            "f(g(1; 2); 3)",
            "[f([g(1), g(2)]), f(3)]",
            Ok(json!([[[10, 20], 0, 0], [3, 0, 0]])),
        ),
        (
            "f([1; 2]; [3])",
            "[f([[1], [2]]), f([3])]",
            Ok(json!([[[[1], [2]], 0, 0], [[3], 0, 0]])),
        ),
        (
            "f(\"a;b\"; 'c')",
            "[f(\"a;b\"), f('c')]",
            Ok(json!([["a;b", 0, 0], ["c", 0, 0]])),
        ),
        (
            "f({a: 1; b: 2}.b; 3)",
            "[f({a: 1; b: 2}.b), f(3)]",
            Ok(json!([[2, 0, 0], [3, 0, 0]])),
        ),
        (
            "call5(x => { y = x; return y + 1 }; x => x)",
            "[call5(x => { y = x; return y + 1 }), call5(x => x)]",
            Ok(json!([6, 5])),
        ),
        ("f(1; 2).length", "[f(1), f(2)].length", Ok(json!(2))),
        ("g(1; 2)[1]", "[g(1), g(2)][1]", Ok(json!(20))),
        (
            "f(1; nope)",
            "[f(1), f(nope)]",
            Err("ReferenceError: nope is not defined (line 1, column 1)".to_string()),
        ),
        (
            "Pt(a=1; a=nope)",
            "[Pt(a=1), Pt(a=nope)]",
            Err("ReferenceError: nope is not defined (line 1, column 1)".to_string()),
        ),
        (
            "at3(x -> x; 4)",
            "[at3(x -> x), at3(4)]",
            Err("TypeError: check is not a function (line 1, column 1)".to_string()),
        ),
    ] {
        let mut actual = Runtime::new();
        let mut control = Runtime::new();
        actual.run(setup).unwrap();
        control.run(setup).unwrap();
        assert!(argument_semicolons(written) > 0, "{written}");
        assert_eq!(argument_semicolons(spelled), 0, "{spelled}");
        let rows = actual
            .run(written)
            .map(|value| json_of(&actual, &value))
            .map_err(|error| error.to_string());
        let list = control
            .run(spelled)
            .map(|value| json_of(&control, &value))
            .map_err(|error| error.to_string());
        assert_eq!(rows, list, "{written}");
        assert_eq!(rows, expected, "{written}");
        runtime_equivalence::assert_equivalent(&actual, None, &control, None);
        for query in ["Pt.length", "xs"] {
            assert_eq!(
                actual.run(query).map(|value| json_of(&actual, &value)).ok(),
                control
                    .run(query)
                    .map(|value| json_of(&control, &value))
                    .ok(),
                "{written} {query}"
            );
        }
    }
    for (written, spelled, expected) in [
        (
            "class Bag:\n    def add(n) => this.n + n\n    def both() => self.add(1; 2)\nBag(n=1).both()",
            "class Bag:\n    def add(n) => this.n + n\n    def both() => [self.add(1), self.add(2)]\nBag(n=1).both()",
            json!([2, 3]),
        ),
        (
            "class Bag:\n    def add(n) => this.n + n\n    def both() => this.add(1; 2; 3)\nBag(n=10).both()",
            "class Bag:\n    def add(n) => this.n + n\n    def both() => [this.add(1), this.add(2), this.add(3)]\nBag(n=10).both()",
            json!([11, 12, 13]),
        ),
        (
            "class Bag:\n    def add(n) => this.n + n\n    def both() => .add(1; 2)\nBag(n=1).both()",
            "class Bag:\n    def add(n) => this.n + n\n    def both() => [.add(1), .add(2)]\nBag(n=1).both()",
            json!([2, 3]),
        ),
        (
            "class Pt:\n    def dbl(n) => n * 2\np = Pt()\np.v = .dbl(1; 2)\np.v",
            "class Pt:\n    def dbl(n) => n * 2\np = Pt()\np.v = [.dbl(1), .dbl(2)]\np.v",
            json!([2, 4]),
        ),
        (
            "class Pt\n$Pt.m = Math.max($Pt.a, 1; $Pt.a, 9)\nPt(a=5).m",
            "class Pt\n$Pt.m = [Math.max($Pt.a, 1), Math.max($Pt.a, 9)]\nPt(a=5).m",
            json!([5, 9]),
        ),
        (
            "class P\nv is P(a=1; a=2)\nv.map(p -> p.a)",
            "class P\nv is [P(a=1), P(a=2)]\nv.map(p -> p.a)",
            json!([1, 2]),
        ),
        (
            "class P\nv is @P(a=1 b=2; a=3 b=4)\nv.map(p -> p.a + p.b)",
            "class P\nv is [@P(a=1 b=2), @P(a=3 b=4)]\nv.map(p -> p.a + p.b)",
            json!([3, 7]),
        ),
        (
            "class P\nx = new (P)(a=1; a=2)\nx.map(p -> p.a)",
            "class P\nx = [new (P)(a=1), new (P)(a=2)]\nx.map(p -> p.a)",
            json!([1, 2]),
        ),
        (
            "def f(a) => a * 2\nh = f\nh(1; 2)",
            "def f(a) => a * 2\nh = f\n[h(1), h(2)]",
            json!([2, 4]),
        ),
        (
            "c = 1\nr = suppose c = 4: Math.max(c, 2; c, 9)\n[r, c]",
            "c = 1\nr = suppose c = 4: [Math.max(c, 2), Math.max(c, 9)]\n[r, c]",
            json!([[4, 9], 1]),
        ),
        (
            "def f(a) => a\nif f(1; 2): 3",
            "def f(a) => a\nif [f(1), f(2)]: 3",
            json!(3),
        ),
        (
            "class Pt\ndef make(r) => Pt(n=r.length)\ntotal = 0\nfor p in make(0..<2; 1..=3):\n    total = total + p.n\ntotal",
            "class Pt\ndef make(r) => Pt(n=r.length)\ntotal = 0\nfor p in [make(0..<2), make(1..=3)]:\n    total = total + p.n\ntotal",
            json!(5),
        ),
        (
            "def span(r) => r.length\nxs = [5, 6, 7, 8]\n[xs[span(0..<2; 1..=3).length], xs[span(0..<1; 1..=1).length:], xs[1:span(0..<1; 1..=1).length]]",
            "def span(r) => r.length\nxs = [5, 6, 7, 8]\n[xs[[span(0..<2), span(1..=3)].length], xs[[span(0..<1), span(1..=1)].length:], xs[1:[span(0..<1), span(1..=1)].length]]",
            json!([7, [7, 8], [6]]),
        ),
        (
            "class P\na = P()\nb = P()\nc = P()\na.up = b\nb.side = c\ndef count(xs) => xs.length\ncount(a.(up, side)+; a.(up, side)*; a.up+)",
            "class P\na = P()\nb = P()\nc = P()\na.up = b\nb.side = c\ndef count(xs) => xs.length\n[count(a.(up, side)+), count(a.(up, side)*), count(a.up+)]",
            json!([2, 3, 1]),
        ),
    ] {
        assert!(argument_semicolons(written) > 0, "{written}");
        assert_eq!(argument_semicolons(spelled), 0, "{spelled}");
        same_run(written, spelled);
        assert_eq!(evaluate(written), expected, "{written}");
    }
    let mut runtime = Runtime::new();
    assert_eq!(
        runtime
            .run("assert(1, 1; 2, 2)")
            .map(|value| json_of(&runtime, &value))
            .unwrap(),
        json!([null, null])
    );
    assert_eq!(runtime.assertions_run(), 2);
    assert!(runtime.take_assertions().is_empty());
    let (mut actual, mut control) = same_run("assert(1, 1; 2, 3)", "[assert(1, 1), assert(2, 3)]");
    assert_eq!(actual.assertions_run(), 2);
    let failures = actual.take_assertions();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures.len(), control.take_assertions().len());
}

#[test]
fn rows_stay_live_roll_back_and_explain_themselves_as_their_list_spelling() {
    let spelled_of = |source: &str| {
        source
            .replace("Math.min(w, 4; h, 4)", "[Math.min(w, 4), Math.min(h, 4)]")
            .replace(
                "Math.max($Tile.w, 1; $Tile.h, 1)",
                "[Math.max($Tile.w, 1), Math.max($Tile.h, 1)]",
            )
            .replace(
                "word.indexOf(\"c\"; \"a\")",
                "[word.indexOf(\"c\"), word.indexOf(\"a\")]",
            )
            .replace(
                "Room(beds=n, rate=40; beds=1, rate=30)",
                "[Room(beds=n, rate=40), Room(beds=1, rate=30)]",
            )
            .replace(
                "Ticket(price=20; price=40)",
                "[Ticket(price=20), Ticket(price=40)]",
            )
            .replace(
                "Ticket(price=10; price=50)",
                "[Ticket(price=10), Ticket(price=50)]",
            )
    };
    for (initial, updates) in [
        (
            "w = 3\nh = 5\nfit = Math.min(w, 4; h, 4)",
            &[
                "h = 2",
                "fit",
                "w = 9\nthrow \"ROLLBACK\"",
                "fit",
                "why fit",
                "affects w",
                "affects h",
                "fit.value",
            ][..],
        ),
        (
            "class Tile\n$Tile.box = Math.max($Tile.w, 1; $Tile.h, 1)\nt = Tile(w=3, h=0)",
            &[
                "t.h = 7",
                "t.box",
                "Tile(w=0, h=2).box",
                "why t.box",
                "affects t.w",
            ][..],
        ),
        (
            "word = \"abc\"\nspots = word.indexOf(\"c\"; \"a\")",
            &[
                "word = \"ca\"",
                "spots",
                "suppose word = \"aaa\": spots",
                "spots",
                "why spots",
            ][..],
        ),
        (
            "class Room\nn = 2\nrooms = Room(beds=n, rate=40; beds=1, rate=30)",
            &[
                "Room.length",
                "n = 3",
                "Room.length",
                "rooms.map(r -> r.beds)",
                "Room.map(r -> r.beds)",
                "why rooms",
            ][..],
        ),
        (
            "class Ticket\nif $Ticket.price > 30: throw Ticket.length",
            &[
                "Ticket(price=20; price=40)",
                "Ticket.length",
                "try: Ticket(price=10; price=50) catch: error",
                "Ticket.length",
                "t = Ticket(price=20)",
                "Ticket.length",
            ][..],
        ),
    ] {
        let spelled = spelled_of(initial);
        let written_rows = argument_semicolons(initial)
            + updates
                .iter()
                .map(|update| argument_semicolons(update))
                .sum::<usize>();
        assert!(written_rows > 0, "{initial}");
        assert_eq!(argument_semicolons(&spelled), 0, "{spelled}");
        let (mut actual, mut control) = same_run(initial, &spelled);
        for update in updates {
            let spelled_update = spelled_of(update);
            assert_eq!(argument_semicolons(&spelled_update), 0, "{spelled_update}");
            let written = actual.run(update).map(|value| json_of(&actual, &value));
            let spelled = control
                .run(&spelled_update)
                .map(|value| json_of(&control, &value));
            assert_eq!(
                written.map_err(|error| error.to_string()),
                spelled.map_err(|error| error.to_string()),
                "{update}"
            );
            runtime_equivalence::assert_equivalent(&actual, None, &control, None);
        }
    }
    assert_eq!(
        evaluate("w = 3\nh = 5\nfit = Math.min(w, 4; h, 4)\nwhy fit")[0]["rule"],
        json!("fit = [Math.min(w,4),Math.min(h,4)]")
    );
    let rollback = "class Ticket\nif $Ticket.price > 30: throw Ticket.length\ntry: Ticket(price=20; price=40) catch: [error, Ticket.length]";
    assert_eq!(evaluate(rollback), evaluate(&spelled_of(rollback)));
    assert_eq!(evaluate(rollback), json!([2, 0]));
}

#[test]
fn only_a_name_chain_callee_reads_rows_and_every_other_semicolon_keeps_its_error() {
    for (source, error) in [
        (
            "make().add(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 13)",
        ),
        (
            "f(1)(2; 3)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 7)",
        ),
        (
            "xs[0](1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 8)",
        ),
        (
            "xs[0].m(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 10)",
        ),
        (
            "xs[1:](1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 9)",
        ),
        (
            "xs[0:1](1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 10)",
        ),
        (
            "o[\"m\"](1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 9)",
        ),
        (
            "\"ab\".indexOf(\"a\"; \"b\")",
            "SyntaxError: Expected ')' but found ';' (line 1, column 17)",
        ),
        (
            "[1, 2].indexOf(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 17)",
        ),
        (
            "a@previous(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 13)",
        ),
        (
            "super.m(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 10)",
        ),
        (
            "o?.m(1; 2)",
            "SyntaxError: Unexpected '.' (line 1, column 4)",
        ),
        (
            "f@1(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 6)",
        ),
        (
            "f@previous.m(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 15)",
        ),
        (
            "1(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 4)",
        ),
        (
            "\"s\"(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 6)",
        ),
        (
            "`t`(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 6)",
        ),
        (
            "f\"t\"(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 7)",
        ),
        (
            "[f](1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 6)",
        ),
        (
            "(x -> x)(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 11)",
        ),
        (
            "o = {a: 1}.b(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 15)",
        ),
        (
            "a.b+(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 7)",
        ),
        (
            "super(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 8)",
        ),
        (
            "class A\nclass B extends A:\n    def init(a):\n        super(1; 2)\n",
            "SyntaxError: Expected ')' but found ';' (line 4, column 16)",
        ),
        ("super(;)", "SyntaxError: Unexpected ';' (line 1, column 8)"),
        (
            "super(1;",
            "SyntaxError: Expected ')' but found ';' (line 1, column 8)",
        ),
        (
            "super(.a; .b)",
            "SyntaxError: Unexpected '.' (line 1, column 8)",
        ),
        (
            "(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 3)",
        ),
        (
            "x = (1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 7)",
        ),
        (
            "xs = [(1; 2)]",
            "SyntaxError: Expected ')' but found ';' (line 1, column 9)",
        ),
        (
            "def f(a; b) => a",
            "SyntaxError: Expected ')' but found ';' (line 1, column 8)",
        ),
        (
            "f = (a; b) => a",
            "SyntaxError: Expected ')' but found ';' (line 1, column 7)",
        ),
        (
            "class P(a; b)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 10)",
        ),
        (
            "if (a; a): x = 1",
            "SyntaxError: Expected ')' but found ';' (line 1, column 6)",
        ),
        (
            "def f(a; b): a",
            "SyntaxError: Expected ')' but found ';' (line 1, column 8)",
        ),
        (
            "xs[0].m(.a; .b)",
            "SyntaxError: Unexpected '.' (line 1, column 10)",
        ),
        (
            "xs[0].m(1; > 2)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 10)",
        ),
    ] {
        assert!(argument_semicolons(source) > 0, "{source}");
        assert_eq!(syntax_error(source), error, "{source}");
    }
}

#[test]
fn inputs_that_failed_to_parse_now_read_rows_or_report_a_further_error() {
    for (source, expected) in [
        ("def f(a) => a\nf(1, ; 2)", json!([1, 2])),
        ("def f(a) => a\nf(1,; 2)", json!([1, 2])),
        ("def f(a) => a\nf(1,;)", json!([1])),
        ("def f(a) => a\nif f(1; 2):\n    3", json!(3)),
        ("class P\nP(a=1, b=2; a=3).map(p -> p.a)", json!([1, 3])),
        ("def f(p) => p(3)\nf(> 1; < 2)", json!([true, false])),
        ("def f(s) => s({a: 1, b: 2})\nf(.a; .b)", json!([1, 2])),
    ] {
        assert!(argument_semicolons(source) > 0, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    for (source, error) in [
        (
            "f(1; ; 2)",
            "SyntaxError: Unexpected ';' (line 1, column 8)",
        ),
        ("f(1;;)", "SyntaxError: Unexpected ';' (line 1, column 6)"),
        (
            "f(1; 2;; 3)",
            "SyntaxError: Unexpected ';' (line 1, column 10)",
        ),
        (
            "f(1; 2 3)",
            "SyntaxError: Expected ')' but found number 3 (line 1, column 8)",
        ),
        (
            "f(1; 2",
            "SyntaxError: Expected ')' but found end of input (line 1, column 7)",
        ),
        (
            "f(1;",
            "SyntaxError: Unexpected end of input (line 1, column 5)",
        ),
        (
            "f(1; 2]",
            "SyntaxError: Expected ')' but found ']' (line 1, column 7)",
        ),
        (
            "f(1; 2) +",
            "SyntaxError: Unexpected end of input (line 1, column 10)",
        ),
        (
            "f(1; 2)\n)",
            "SyntaxError: Unexpected ')' (line 2, column 2)",
        ),
        (
            "f(1; 2)(3; 4)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 10)",
        ),
        (
            "new f(1; 2)(3; 4)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 14)",
        ),
        (
            "(f)(1; 2)(3; 4)",
            "SyntaxError: Expected ')' but found ';' (line 1, column 12)",
        ),
        (
            "f(.a; 2 3)",
            "SyntaxError: Expected ')' but found number 3 (line 1, column 9)",
        ),
        (
            "f(> 1; 2 3)",
            "SyntaxError: Expected ')' but found number 3 (line 1, column 10)",
        ),
        (
            "while (a; a): a = 0",
            "SyntaxError: Unexpected ':' (line 1, column 15)",
        ),
        (
            "repeat (a; a): a = 0",
            "SyntaxError: Unexpected ':' (line 1, column 16)",
        ),
        (
            "x = f\"{g(1; ; 2)}\"",
            "SyntaxError: Unexpected ';' (line 1, column 15)",
        ),
        (
            "x = \"${g(1; ; 2)}\"",
            "SyntaxError: Unexpected ';' (line 1, column 15)",
        ),
        (
            "x = `${g(1; ; 2)}`",
            "SyntaxError: Unexpected ';' (line 1, column 15)",
        ),
    ] {
        assert!(argument_semicolons(source) > 0, "{source}");
        assert_eq!(syntax_error(source), error, "{source}");
    }
    assert_eq!(
        syntax_error("while (a; a): a = 0"),
        syntax_error("while (a, a): a = 0")
    );
    assert_eq!(
        syntax_error("repeat (a; a): a = 0"),
        syntax_error("repeat (a, a): a = 0")
    );
    for (written, spelled, error) in [
        (
            "class P\nP(a=1, a=2; a=3)",
            "class P\n[P(a=1, a=2), P(a=3)]",
            "TypeError: Duplicate constructor argument 'a' for P (line 2, column 1)",
        ),
        (
            "f(1; 2)",
            "[f(1), f(2)]",
            "ReferenceError: f is not defined (line 1, column 1)",
        ),
        (
            "x = 1\nx(1; 2)",
            "x = 1\n[x(1), x(2)]",
            "TypeError: x is not a function (line 2, column 1)",
        ),
        (
            "xs = [1]\nxs.map(1; 2)",
            "xs = [1]\n[xs.map(1), xs.map(2)]",
            "TypeError: map expects a function (line 2, column 1)",
        ),
        (
            "def f(a) => a\nf(1; 2) = 3",
            "def f(a) => a\n[f(1), f(2)] = 3",
            "SyntaxError: Cannot assign to [f(1),f(2)] (line 2, column 1)",
        ),
        (
            "def f(a) => a\ndelete f(1; 2)",
            "def f(a) => a\ndelete [f(1), f(2)]",
            "SyntaxError: Cannot delete [f(1),f(2)] (line 2, column 1)",
        ),
        (
            "def f(a) => a\nf(1; 2) += 1",
            "def f(a) => a\n[f(1), f(2)] += 1",
            "SyntaxError: Invalid compound assignment target (line 2, column 9)",
        ),
        (
            "def f(a) => a\nf(1; 2)(3)",
            "def f(a) => a\n[f(1), f(2)](3)",
            "TypeError: [f(1),f(2)] is not a function (line 2, column 1)",
        ),
        (
            "while(a; a)",
            "[while(a), while(a)]",
            "ReferenceError: while is not defined (line 1, column 1)",
        ),
        (
            "repeat(a; a)",
            "[repeat(a), repeat(a)]",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
    ] {
        assert!(argument_semicolons(written) > 0, "{written}");
        assert_eq!(argument_semicolons(spelled), 0, "{spelled}");
        assert_eq!(outcome(written), Err(error.to_string()), "{written}");
        let list_error = outcome(spelled).expect_err(spelled);
        assert_eq!(without_position(&list_error), without_position(error));
    }
    assert_eq!(
        syntax_error("f(1, 2;"),
        "SyntaxError: Unexpected end of input (line 1, column 8)"
    );
    assert_eq!(
        without_position(&syntax_error("f(1, 2;")),
        without_position(&syntax_error("[f(1, 2),"))
    );
    assert_eq!(
        syntax_error("def f(a) => a\nx = f(1; 2)\ny = )"),
        "SyntaxError: Unexpected ')' (line 3, column 6)"
    );
}

#[test]
fn the_accepted_readings_and_pinned_diagnostics_stay() {
    for (source, expected) in [
        (
            "def f(g, b) => g(b)\nf(x => { y = x; y + 1 }, 2)",
            json!(null),
        ),
        (
            "def f(g) => g()\nf(function() { a = 1; return a + 1 })",
            json!(2),
        ),
        ("def f(a) => a\nf(\"a;b\")", json!("a;b")),
        ("def f(a, b) => a + b\nf(1, # x; y\n2)", json!(3)),
        ("def f(a, b) => a + b\nf(1, /* ; */ 2)", json!(3)),
        ("def f(o) => o.b\nf({a: 1; b: 2})", json!(2)),
        ("def f(a) => a\nf([1, 2; 3])", json!([[1, 2], [3]])),
        ("def f(a) => a\nf(1); f(2)", json!(2)),
        (
            "def g(a) => a\nx = \"a{{g(1; 2)}}b\"\nx",
            json!("a{{g(1; 2)}}b"),
        ),
        ("g = 5\nx = \"a$g(1; 2)b\"\nx", json!("a5(1; 2)b")),
        ("xs = [`${1; 2}`]\nxs", json!(["1"])),
        (
            "def f(s, t) => [s({a: 1}), t({a: 2})]\nf(.a, .a)",
            json!([1, 2]),
        ),
        ("def f(p) => p(3)\nf(> 1)", json!(true)),
        ("def f(a, b = 0) => [a, b]\nf(1,)", json!([1, 0])),
    ] {
        assert_eq!(argument_semicolons(source), 0, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    for (source, error) in [
        (
            "xs = [f\"{1; 2}\"]\nxs",
            "SyntaxError: Unexpected ';' in f-string expression (line 1, column 11)",
        ),
        (
            "xs = [\"${1; 2}\"]\nxs",
            "SyntaxError: Unexpected ';' in template expression (line 1, column 11)",
        ),
        ("f(;)", "SyntaxError: Unexpected ';' (line 1, column 4)"),
        ("f(; 1)", "SyntaxError: Unexpected ';' (line 1, column 5)"),
        (
            "f(1 2; 3)",
            "SyntaxError: Expected ')' but found number 2 (line 1, column 5)",
        ),
        (
            "f(1,, ; 2)",
            "SyntaxError: Unexpected ',' (line 1, column 7)",
        ),
        ("f(,; 1)", "SyntaxError: Unexpected ',' (line 1, column 4)"),
        (
            "f(x -> ; x)",
            "SyntaxError: Unexpected ';' (line 1, column 10)",
        ),
        (
            "f(suppose a = 1: a; 2)",
            "SyntaxError: Expected ')' but found identifier 'a' (line 1, column 11)",
        ),
        (
            "while (a, a): a = 0",
            "SyntaxError: Unexpected ':' (line 1, column 15)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
}

#[test]
fn templates_read_rows_and_mustache_groups_stay_text() {
    for (source, spelled, expected) in [
        (
            "def g(a, b) => a + b\nx = `<${g(1, 2; 3, 4)}>`\nx",
            "def g(a, b) => a + b\nx = `<${[g(1, 2), g(3, 4)]}>`\nx",
            json!("<3,7>"),
        ),
        (
            "def g(a, b) => a + b\nx = f\"<{g(1, 2; 3, 4)}>\"\nx",
            "def g(a, b) => a + b\nx = f\"<{[g(1, 2), g(3, 4)]}>\"\nx",
            json!("<[3,7]>"),
        ),
        (
            "def g(a, b) => a + b\nx = \"<${g(1, 2; 3, 4)}>\"\nx",
            "def g(a, b) => a + b\nx = \"<${[g(1, 2), g(3, 4)]}>\"\nx",
            json!("<[3,7]>"),
        ),
        (
            "a = 1\nx = f\"{Math.max(a, 2; a, 0)}\"\na = 5\nx",
            "a = 1\nx = f\"{[Math.max(a, 2), Math.max(a, 0)]}\"\na = 5\nx",
            json!("[5,5]"),
        ),
    ] {
        assert!(argument_semicolons(source) > 0, "{source}");
        assert_eq!(argument_semicolons(spelled), 0, "{spelled}");
        assert_eq!(tree(source), tree(spelled), "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
        assert_eq!(evaluate(spelled), expected, "{spelled}");
    }
    for source in [
        "def g(a) => a\nx = \"a{{g(1; 2)}}b\"\nx",
        "def g(a) => a\nx = [\"{{g(1; 2)}}\"]\nx[0]",
    ] {
        assert_eq!(argument_semicolons(source), 0, "{source}");
        assert!(
            evaluate(source).as_str().unwrap().contains("{{g(1; 2)}}"),
            "{source}"
        );
    }
}

#[test]
fn a_row_call_counts_against_the_parser_limits_as_its_calls_do() {
    thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            let parsed = |source: &str| parse(source).map_err(|error| error.message().to_string());
            let callee = format!("a{}", ".m".repeat(126));
            let rows: Vec<String> = (1..=64).map(|row| format!("{row}, -{row}")).collect();
            let written = format!("{callee}({})", rows.join("; "));
            let calls: Vec<String> = rows.iter().map(|row| format!("{callee}({row})")).collect();
            let spelled = format!("[{}]", calls.join(", "));
            let tree = parsed(&written);
            assert!(tree.is_ok(), "{tree:?}");
            assert_eq!(tree, parsed(&spelled));
            let too_long = Err("Expression has too many parts".to_string());
            assert_eq!(parsed(&format!("{written}.length")), too_long);
            assert_eq!(parsed(&format!("{callee}(1).length")), too_long);
            assert!(parsed(&format!("{spelled}.length")).is_ok());
            let longer = format!("a{}", ".m".repeat(127));
            assert_eq!(parsed(&format!("{longer}(1; 2)")), too_long);
            assert_eq!(parsed(&format!("{longer}(1)")), too_long);

            let mut written = "1".to_string();
            let mut spelled = "1".to_string();
            let mut fitting = 0;
            let mut further = 0;
            for depth in 1..80 {
                written = format!("f({written}; 0)");
                spelled = format!("[f({spelled}), f(0)]");
                let rows = parsed(&format!("x = {written}\nx"));
                let list = parsed(&format!("x = {spelled}\nx"));
                match (&rows, &list) {
                    (Ok(rows), Ok(list)) => {
                        assert_eq!(rows, list, "{depth}");
                        fitting += 1;
                    }
                    (Err(rows), Err(list)) => {
                        assert_eq!(list, "Expressions are nested too deeply", "{depth}");
                        if rows != list {
                            assert_eq!(rows, "Expected ')' but found ';'", "{depth}");
                            further += 1;
                        }
                    }
                    _ => panic!("{depth}: {rows:?} {list:?}"),
                }
            }
            assert!((10..79).contains(&fitting), "{fitting}");
            assert!(further > 0, "{further}");

            let started = Instant::now();
            let rows: Vec<String> = (0..5000).map(|row| row.to_string()).collect();
            let calls: Vec<String> = rows.iter().map(|row| format!("f({row})")).collect();
            let wide = parsed(&format!("x = f({})", rows.join("; ")));
            assert!(wide.is_ok());
            assert_eq!(wide, parsed(&format!("x = [{}]", calls.join(", "))));
            for depth in [8, 16, 24] {
                let nested = format!("x = {}1{}", "f(1; ".repeat(depth), ")".repeat(depth));
                assert!(parse(&nested).is_ok(), "{depth}");
                let broken = format!("x = {}1{}", "f(1; ; ".repeat(depth), ")".repeat(depth));
                assert!(parse(&broken).is_err(), "{depth}");
            }
            assert!(
                started.elapsed() < Duration::from_secs(30),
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
            "nucleoid-semicolon-argument-rows-{label}-{}.nuc",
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
fn files_checks_graphs_and_error_formats_read_rows() {
    let file = SourceFile::new("file");
    for (program, spelled, expected) in [
        (
            "w = 3\nh = 5\nfit = Math.min(w, 4; h, 4)\nh = 2\nfit",
            "w = 3\nh = 5\nfit = [Math.min(w, 4), Math.min(h, 4)]\nh = 2\nfit",
            "[3.0,2.0]\n",
        ),
        (
            "class Room\nRoom(\n    beds=2, rate=40;\n    beds=1, rate=30\n).sum(room -> room.beds * room.rate)",
            "class Room\n[\n    Room(beds=2, rate=40),\n    Room(beds=1, rate=30)\n].sum(room -> room.beds * room.rate)",
            "110.0\n",
        ),
    ] {
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--json", "--graph"][..],
            &["--check"][..],
            &["--error-format", "json"][..],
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
        assert_eq!(
            String::from_utf8(file.run(&program.replace('\n', "\r\n"), &["--json"]).stdout)
                .unwrap(),
            expected
        );
    }
    for (program, stderr, line, column, message) in [
        (
            "f = x => x\nf(1; ; 2)\n",
            "SyntaxError: Unexpected ';' (line 2, column 8)\n",
            2,
            8,
            "Unexpected ';'",
        ),
        (
            "f = x => x\nf(1; 2\n",
            "SyntaxError: Expected ')' but found end of input (line 3, column 1)\n",
            3,
            1,
            "Expected ')' but found end of input",
        ),
        (
            "super(;)\n",
            "SyntaxError: Unexpected ';' (line 1, column 8)\n",
            1,
            8,
            "Unexpected ';'",
        ),
    ] {
        for options in [&["--json"][..], &["--check"][..]] {
            let failed = file.run(program, options);
            assert!(!failed.status.success(), "{options:?} {failed:?}");
            assert_eq!(
                String::from_utf8(failed.stderr).unwrap(),
                stderr,
                "{options:?}"
            );
        }
        let failed = file.run(program, &["--error-format", "json"]);
        assert!(!failed.status.success(), "{failed:?}");
        let reported: serde_json::Value = serde_json::from_slice(&failed.stderr).unwrap();
        assert_eq!(reported["kind"], json!("SyntaxError"), "{reported}");
        assert_eq!(reported["line"], json!(line), "{reported}");
        assert_eq!(reported["column"], json!(column), "{reported}");
        assert_eq!(reported["message"], json!(message), "{reported}");
    }
}

#[test]
fn the_line_repl_reads_a_row_call_as_its_list_spelling_line_by_line() {
    let session =
        "w = 3\nh = 5\nfit = Math.min(w, 4; h, 4)\nfit\nh = 2\nfit\nMath.max(1; ; 2)\nfit\n.exit\n";
    let accepted_session = "w = 3\nh = 5\nfit = [Math.min(w, 4), Math.min(h, 4)]\nfit\nh = 2\nfit\nMath.max(1; ; 2)\nfit\n.exit\n";
    let split = "class Edge(this.from, this.to)\nEdge(\n    \"a\", \"b\";\n    \"b\", \"c\"\n)\nEdge.length\n.exit\n";
    let split_list = "class Edge(this.from, this.to)\n[\n    Edge(\"a\", \"b\"),\n    Edge(\"b\", \"c\")\n]\nEdge.length\n.exit\n";
    let open = "def f(a, b) => a + b\nf(1, 2;\n[f(1, 2),\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        let json = options.contains(&"--json");
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            assert_eq!(output.stderr, accepted.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if json {
                "3.0\n5.0\n[3.0,4.0]\n[3.0,4.0]\n2.0\n[3.0,2.0]\n[3.0,2.0]\n"
            } else {
                "3\n5\n3,4\n3,4\n2\n3,2\n3,2\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Unexpected ';' (line 1, column 15)\n",
                "{options:?}"
            );
            let rows = repl(&split.replace('\n', newline), options);
            assert!(rows.status.success(), "{options:?} {rows:?}");
            assert_eq!(
                String::from_utf8(rows.stderr).unwrap(),
                "SyntaxError: Unexpected end of input (line 2, column 1)\nSyntaxError: Unexpected ',' (line 1, column 10)\nSyntaxError: Unexpected ',' (line 1, column 10)\nSyntaxError: Unexpected ')' (line 1, column 1)\n",
                "{options:?}"
            );
            let stdout = String::from_utf8(rows.stdout).unwrap();
            assert!(
                stdout.ends_with(if json { "\n0.0\n" } else { "\n0\n" }),
                "{stdout}"
            );
            let list = repl(&split_list.replace('\n', newline), options);
            assert!(list.status.success(), "{options:?} {list:?}");
            assert_eq!(
                String::from_utf8(list.stderr).unwrap(),
                "SyntaxError: Unexpected end of input (line 2, column 1)\nSyntaxError: Unexpected ',' (line 1, column 19)\nSyntaxError: Unexpected ']' (line 1, column 1)\n",
                "{options:?}"
            );
            let stdout = String::from_utf8(list.stdout).unwrap();
            assert!(
                stdout.ends_with(if json { "\n1.0\n" } else { "\n1\n" }),
                "{stdout}"
            );
            let unclosed = repl(&open.replace('\n', newline), options);
            assert!(unclosed.status.success(), "{options:?} {unclosed:?}");
            assert_eq!(
                String::from_utf8(unclosed.stderr).unwrap(),
                "SyntaxError: Unexpected end of input (line 2, column 1)\nSyntaxError: Unexpected end of input (line 2, column 1)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.229.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-229-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(argument_semicolons(&record.code) > 0, "{}", record.id);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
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

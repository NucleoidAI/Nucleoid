mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Stmt, parse, parse_expression, parse_program};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid separates the rows of a list literal with semicolons",
    "Nucleoid reads rows of different lengths laid out one per line",
    "Nucleoid applies semicolon rows in a class level rule and rolls back a failed statement",
];
const REFERENCE_TITLE: &str = "Nucleoid writes a grid row by row with semicolons and keeps it live";
const README_TITLE: &str = "Semicolon rows lay out a grid that follows its fill color";
const EXAMPLES_TITLE: &str = "Semicolon rows draw a live image of every shape";

struct Counterpart {
    title: &'static str,
    rows: &'static [(&'static str, &'static str)],
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        rows: &[
            ("grid = [4, 9; 2, 7]", "grid = [[4, 9], [2, 7]]"),
            ("column = [5; 8]", "column = [[5], [8]]"),
            ("row = [6, 1, 3;]", "row = [[6, 1, 3]]"),
        ],
        before: 83,
        after: 74,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        rows: &[(
            "    6;\n    2, 9;\n    4, 1, 7\n",
            "    [6],\n    [2, 9],\n    [4, 1, 7]\n",
        )],
        before: 56,
        after: 50,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        rows: &[(
            "$Tile.box = [$Tile.w, 0; 0, $Tile.h]",
            "$Tile.box = [[$Tile.w, 0], [0, $Tile.h]]",
        )],
        before: 120,
        after: 116,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        rows: &[("grid = [a, 0; 0, a]", "grid = [[a, 0], [0, a]]")],
        before: 43,
        after: 39,
    },
    Counterpart {
        title: README_TITLE,
        rows: &[(
            "    0, fill, 2;\n    fill, 1, 0\n",
            "    [0, fill, 2],\n    [fill, 1, 0]\n",
        )],
        before: 44,
        after: 40,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        rows: &[(
            "images = Shape.map(s -> [0, s.c; s.c, 0])",
            "images = Shape.map(s -> [[0, s.c], [s.c, 0]])",
        )],
        before: 77,
        after: 73,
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

fn row_semicolons(source: &str) -> usize {
    let tokens = tokenize(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    let mut open = Vec::new();
    let mut found = 0;
    for spanned in &tokens {
        match &spanned.token {
            Token::LeftBracket => open.push(true),
            Token::LeftParen | Token::LeftBrace => open.push(false),
            Token::RightParen | Token::RightBracket | Token::RightBrace => {
                open.pop();
            }
            Token::Semicolon if open.last() == Some(&true) => found += 1,
            Token::Template(raw) | Token::StringTemplate(raw) => {
                found += interpolations(raw)
                    .into_iter()
                    .map(row_semicolons)
                    .sum::<usize>();
            }
            Token::FString(raw) => {
                found += f_string_interpolations(raw)
                    .into_iter()
                    .map(row_semicolons)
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

fn same_tree(rows: &str, nested: &str) {
    assert!(row_semicolons(rows) > 0, "{rows}");
    assert_eq!(row_semicolons(nested), 0, "{nested}");
    assert_eq!(
        parse_expression(rows).unwrap_or_else(|error| panic!("{rows}: {error}")),
        parse_expression(nested).unwrap_or_else(|error| panic!("{nested}: {error}")),
        "{rows}"
    );
}

#[test]
fn only_the_new_cases_write_rows_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(row_semicolons(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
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
    assert_eq!(assertions, 7);
    assert_eq!(returns, 6);
    assert_eq!(cases, 1629);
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
        for (written, spelling) in counterpart.rows {
            assert_eq!(case.source.matches(written).count(), 1, "{written}");
            spelled = spelled.replace(written, spelling);
        }
        assert_eq!(row_semicolons(&spelled), 0, "{}", counterpart.title);
        assert_eq!(tree(&case.source), tree(&spelled), "{}", counterpart.title);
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
    assert_eq!((before, after), (423, 392));
}

#[test]
fn the_new_cases_stand_after_nuc_176_and_before_nuc_177() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid keeps an at most count live as members and the population change",
            "Nucleoid interpolates f-strings and keeps them live",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid states how many instances meet a condition with at least",
            "Nucleoid interpolates f-strings and string templates",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Counting quantifiers keep every match to two players",
            "F-strings and string templates keep a shop's price tags live",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Counting quantifiers keep every room within its beds",
            "F-strings and string templates keep a weather report live",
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
        .split_once("### Semicolon-separated list rows\n\n```\n")
        .expect("the language reference documents semicolon rows");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[[5,0],[0,5]]"));
    for line in [
        "[NUC 199](nuc-0199.md)",
        "[a, b; c, d]                           the list of rows [[a, b], [c, d]]; a final ; closes the last row (NUC 199)",
        "[semicolon-separated list rows](../nucleoid.spec.md#semicolon-separated-list-rows)",
        "([Semicolon-separated list rows](#semicolon-separated-list-rows))",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let axes = reference.find("\n### Multi-axis subscripts\n").unwrap();
    let rows = reference
        .find("\n### Semicolon-separated list rows\n")
        .unwrap();
    let types = reference.find("\n## 4. Types and Instances\n").unwrap();
    assert!(axes < rows && rows < types);
    let ranges = reference
        .find("\nstart..=end                            ")
        .unwrap();
    let summary = reference.find("\n[a, b; c, d] ").unwrap();
    let strings = reference.find("\nf\"text {expression}\" ").unwrap();
    assert!(ranges < summary && summary < strings);
    assert!(include_str!("../FEATURES.md").contains("[NUC 199](docs/nuc-0199.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 199](nuc-0199.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let axes = specification.find("\n## Multi-axis subscripts\n").unwrap();
    let ranges = specification.find("\n## Integer range literals\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## Semicolon-separated list rows\n")
        .expect("the specification states semicolon rows");
    assert!(axes < before.len() && before.len() < ranges);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/semicolon_list_rows.rs`"));
    assert!(contract.contains("[NUC 199](docs/nuc-0199.md)"));
    assert!(!contract.contains("```"));
}

#[test]
fn rows_build_the_tree_of_the_nested_list_they_spell() {
    for (rows, nested) in [
        ("[a, b; c, d]", "[[a, b], [c, d]]"),
        ("[1; 2]", "[[1], [2]]"),
        ("[1, 2;]", "[[1, 2]]"),
        ("[1;]", "[[1]]"),
        ("[1, 2,; 3]", "[[1, 2], [3]]"),
        ("[1; 2,]", "[[1], [2]]"),
        ("[1; 2,;]", "[[1], [2]]"),
        ("[1; 2, 3; 4, 5, 6]", "[[1], [2, 3], [4, 5, 6]]"),
        ("[[1; 2]; [3; 4]]", "[[[[1], [2]]], [[[3], [4]]]]"),
        ("[[1, 2]; [3]]", "[[[1, 2]], [[3]]]"),
        ("[x -> x * 2; lambda: 1]", "[[x -> x * 2], [lambda: 1]]"),
        ("[(y) => y + 1; 2]", "[[(y) => y + 1], [2]]"),
        (
            "[a if c else b; c ? a : b]",
            "[[a if c else b], [c ? a : b]]",
        ),
        ("[{a: 1}, {b: 2; c: 3}; 4]", "[[{a: 1}, {b: 2, c: 3}], [4]]"),
        ("[f(1, 2); g[0]]", "[[f(1, 2)], [g[0]]]"),
        ("[xs[1, 2]; 0]", "[[xs[1][2]], [0]]"),
        ("[0..<2; 1..=3]", "[[0..<2], [1..=3]]"),
        ("[a.b ?? c; -d ** 2]", "[[a.b ?? c], [-d ** 2]]"),
        ("[x in xs; x not in xs]", "[[x in xs], [x not in xs]]"),
        ("[\"a;b\"; 'c']", "[[\"a;b\"], ['c']]"),
        ("[1, # a ; comment\n 2; /* ; */ 3]", "[[1, 2], [3]]"),
        ("[\n    1, 2;\n    3, 4\n]", "[[1, 2], [3, 4]]"),
        ("[\n    1, 2;\n\n    3, 4;\n]", "[[1, 2], [3, 4]]"),
        ("[\n    1\n    2;\n    3\n]", "[[1, 2], [3]]"),
        ("[\n    1, 2\n    ;\n    3\n]", "[[1, 2], [3]]"),
        ("[\n    1, 2,\n    ;\n    3,\n]", "[[1, 2], [3]]"),
    ] {
        same_tree(rows, nested);
    }
    let program = parse_program("r = [1, 2; 3]\nr").unwrap();
    assert_eq!(
        program.positions,
        [Position::new(1, 1), Position::new(2, 1)]
    );
    assert_eq!(
        program.statements,
        parse_program("r = [[1, 2], [3]]\nr").unwrap().statements
    );
    assert_eq!(
        tree("class Tile\n$Tile.box = [$Tile.w, 0; 0, $Tile.h]"),
        tree("class Tile\n$Tile.box = [[$Tile.w, 0], [0, $Tile.h]]")
    );
    assert_eq!(
        tree("def corner(n) => [n, 0; 0, n]\ncorner(2)"),
        tree("def corner(n) => [[n, 0], [0, n]]\ncorner(2)")
    );
}

#[test]
fn rows_hold_any_list_item_and_read_as_nested_lists() {
    for (source, expected) in [
        ("[1, 2; 3, 4]", json!([[1, 2], [3, 4]])),
        ("[5; 8]", json!([[5], [8]])),
        ("[6, 1, 3;]", json!([[6, 1, 3]])),
        ("[1; 2, 3; 4, 5, 6].map(r -> r.length)", json!([1, 2, 3])),
        ("[[1; 2]; [3; 4]]", json!([[[[1], [2]]], [[[3], [4]]]])),
        (
            "g = [1, 2, 3; 4, 5, 6]\n[g[1, 2], g[:, 0], g[0][1:]]",
            json!([6, [1, 4], [2, 3]]),
        ),
        (
            "rows = [x -> x * 2; (y) => y + 1]\n[rows[0][0](3), rows[1][0](3)]",
            json!([6, 4]),
        ),
        (
            "c = true\n[1 if c else 2, c ? 3 : 4; 5]",
            json!([[1, 3], [5]]),
        ),
        (
            "xs = [1, 5]\n[the x in xs: x > 4, any y in xs: y > 4; exactly 1 z in xs: z > 4]",
            json!([[5, true], [true]]),
        ),
        ("none = 0\n[none x in [1]: x > 5; 2]", json!([[true], [2]])),
        ("k = 3\nrepeat 2 as i: k = k + 1\n[k; i]", json!([[5], [1]])),
        ("[x * 2 for x in [1, 2; 3][0]]", json!([2, 4])),
        (
            "[[x; x * 10] for x in [1, 2]]",
            json!([[[1], [10]], [[2], [20]]]),
        ),
        ("[r.length for r in [1, 2; 3]]", json!([2, 1])),
        ("[1, 2; 3, 4].length", json!(2)),
        ("m = [1, 0; 0, 1]\nm.map(r -> r.indexOf(1))", json!([0, 1])),
        (
            "a = 1\nr = suppose a = 4: [a; a + 1]\n[r, a]",
            json!([[[4], [5]], 1]),
        ),
    ] {
        assert!(row_semicolons(source) > 0, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn rows_stay_live_roll_back_and_render_as_the_nested_list() {
    for (initial, updates) in [
        (
            "a = 2\ngrid = [a, 0; 0, a]\nassert(grid, [[2, 0], [0, 2]])",
            &[
                "a = 5",
                "grid",
                "a = 7\nthrow \"ROLLBACK\"",
                "grid",
                "why grid",
                "grid.value",
            ][..],
        ),
        (
            "class Tile\n$Tile.box = [$Tile.w, 0; 0, $Tile.h]\nt = Tile(w=3, h=5)\nif t.box[1][1] > 6: throw \"tall\"",
            &[
                "t.h = 7",
                "t.box",
                "t.w = 4",
                "t.box",
                "Tile(w=1, h=1).box",
                "why t.box",
            ][..],
        ),
        (
            "class Shape\nShape(c=4)\nbar = Shape(c=6)\nimages = Shape.map(s -> [0, s.c; s.c, 0])",
            &["bar.c = 2", "images", "Shape(c=9)", "images[2]"][..],
        ),
        (
            "fill = 3\nrows = [\n    0, fill;\n    fill, 1\n]\nflat = rows.flat()",
            &["fill = 7", "flat", "suppose fill = 1: rows", "rows"][..],
        ),
    ] {
        let nested_of = |source: &str| {
            source
                .replace("[a, 0; 0, a]", "[[a, 0], [0, a]]")
                .replace("[$Tile.w, 0; 0, $Tile.h]", "[[$Tile.w, 0], [0, $Tile.h]]")
                .replace("[0, s.c; s.c, 0]", "[[0, s.c], [s.c, 0]]")
                .replace(
                    "    0, fill;\n    fill, 1\n",
                    "    [0, fill],\n    [fill, 1]\n",
                )
        };
        let nested = nested_of(initial);
        assert!(row_semicolons(initial) > 0, "{initial}");
        assert_eq!(row_semicolons(&nested), 0, "{nested}");
        let mut actual = Runtime::new();
        let mut control = Runtime::new();
        let written = actual.run(initial).map(|value| json_of(&actual, &value));
        let spelled = control.run(&nested).map(|value| json_of(&control, &value));
        assert_eq!(
            written.map_err(|error| error.to_string()),
            spelled.map_err(|error| error.to_string())
        );
        runtime_equivalence::assert_equivalent(&actual, None, &control, None);
        for update in updates {
            let written = actual.run(update).map(|value| json_of(&actual, &value));
            let spelled = control
                .run(&nested_of(update))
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
        evaluate("a = 1\nxs = [a, a + 1; a * 3]\nwhy xs")[0]["rule"],
        json!("xs = [[a,a+1],[a*3]]")
    );
    assert_eq!(
        outcome("[1; 2]()"),
        Err("TypeError: [[1],[2]] is not a function (line 1, column 1)".to_string())
    );
    assert_eq!(
        outcome("m = [1, 2; 3, 4]\nm[1][1] = 9"),
        Err("SyntaxError: Cannot assign to m[1][1] (line 2, column 1)".to_string())
    );
}

#[test]
fn an_is_assignment_reads_each_bare_cell_as_a_word() {
    assert_eq!(
        evaluate("xs is [red; blue]\nxs"),
        json!([["red"], ["blue"]])
    );
    assert_eq!(
        evaluate("red = 1\nxs is [red, green; blue]\nxs"),
        json!([[1, "green"], ["blue"]])
    );
    assert_eq!(
        evaluate("palette is [red, green; blue, black]\npalette[1]"),
        json!(["blue", "black"])
    );
    assert_eq!(
        evaluate("c = 1\nxs = [c is 1; 2]\nxs"),
        json!([[true], [2]])
    );
    assert_eq!(
        outcome("xs = [red; blue]"),
        Err("ReferenceError: red is not defined (line 1, column 1)".to_string())
    );
    assert_eq!(outcome("xs = [red; blue]"), outcome("xs = [[red], [blue]]"));
}

#[test]
fn templates_read_rows_and_mustache_groups_stay_text() {
    for (source, expected) in [
        ("xs = `${[1; 2]}`\nxs", json!("1,2")),
        ("xs = f\"{[1; 2]}\"\nxs", json!("[[1],[2]]")),
        ("xs = \"${[1; 2]}\"\nxs", json!("[[1],[2]]")),
        (
            "side = 2\nlabel = f\"rows {[side, 0; 0, side]}\"\nside = 4\nlabel",
            json!("rows [[4,0],[0,4]]"),
        ),
        ("xs = [\"{{[1; 2]}}\"]\nxs", json!(["{{[1; 2]}}"])),
        ("xs = [\"{{1; 2}}\"]\nxs", json!(["{{1; 2}}"])),
        ("xs = [`${1; 2}`]\nxs", json!(["1"])),
        ("g = [1; 2]\nxs = [\"{{g}}\"]\nxs", json!(["[[1],[2]]"])),
    ] {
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
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
}

#[test]
fn the_accepted_readings_stay() {
    for (source, expected) in [
        (
            "xs = [function() { a = 1; return a + 1 }]\nxs[0]()",
            json!(2),
        ),
        ("xs = [x => { y = x; y + 1 }]\nxs[0](2)", json!(null)),
        ("xs = [\"a;b\"]\nxs", json!(["a;b"])),
        ("xs = [1, # c; d\n2]\nxs", json!([1, 2])),
        ("xs = [1, /* ; */ 2]\nxs", json!([1, 2])),
        ("[1, 2]; [3, 4]", json!([3, 4])),
        (
            "c = true\nif c: xs = [1]; ys = [2]\n[xs, ys]",
            json!([[1], [2]]),
        ),
        ("xs = [{a: 1; b: 2}]\nxs[0].b", json!(2)),
    ] {
        assert_eq!(row_semicolons(source), 0, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    for (source, error) in [
        (
            "a = [5, 6]\na[1; 2]",
            "SyntaxError: Expected ']' but found ';' (line 2, column 4)",
        ),
        (
            "def f([a; b]) => a\nf([1, 2])",
            "SyntaxError: Expected a parameter but found '[' (line 1, column 8)",
        ),
        (
            "f = ([a; b]) => a\nf([1, 2])",
            "SyntaxError: Expected a parameter but found '[' (line 1, column 7)",
        ),
        (
            "xs = [(1; 2)]",
            "SyntaxError: Expected ')' but found ';' (line 1, column 9)",
        ),
        ("xs = [;]", "SyntaxError: Unexpected ';' (line 1, column 8)"),
        (
            "xs = [;1]",
            "SyntaxError: Unexpected ';' (line 1, column 8)",
        ),
        (
            "xs = [x for x in [1, 2]; 3]",
            "SyntaxError: Expected ']' but found ';' (line 1, column 24)",
        ),
        (
            "xs = [1, 2]\nys = [...xs; 4]\nys",
            "SyntaxError: Unexpected '.' (line 2, column 8)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
    assert_eq!(
        outcome("[[a], [b]] = [1, 2]"),
        Err("SyntaxError: Cannot assign to [[a],[b]] (line 1, column 1)".to_string())
    );
}

#[test]
fn inputs_that_failed_to_parse_now_read_rows_or_report_a_further_error() {
    for (source, expected) in [
        ("xs = [1, 2; 3, 4]\nxs", json!([[1, 2], [3, 4]])),
        ("xs = [lambda: 1; 2]\nxs[1]", json!([2])),
        ("c = true\nxs = [1 if c else 2; 3]\nxs", json!([[1], [3]])),
        ("xs is [red; blue]\nxs", json!([["red"], ["blue"]])),
        ("[x[0] for x in [1; 2]]", json!([1, 2])),
        ("xs = [1,; 2]\nxs", json!([[1], [2]])),
        ("xs = [1, 2;]\nxs", json!([[1, 2]])),
        ("xs = [\n  1, 2;\n  3, 4\n]\nxs", json!([[1, 2], [3, 4]])),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
    for (source, error) in [
        (
            "xs = [1; ; 2]",
            "SyntaxError: Unexpected ';' (line 1, column 12)",
        ),
        (
            "xs = [1;;]",
            "SyntaxError: Unexpected ';' (line 1, column 10)",
        ),
        (
            "xs = [1, 2;; 3]",
            "SyntaxError: Unexpected ';' (line 1, column 14)",
        ),
        (
            "xs = [1, 2; 3, 4",
            "SyntaxError: Expected ']' but found end of input (line 1, column 17)",
        ),
        (
            "xs = [1, 2; 3, 4] +",
            "SyntaxError: Unexpected end of input (line 1, column 20)",
        ),
        (
            "xs = [1; 2]\n)",
            "SyntaxError: Unexpected ')' (line 2, column 2)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
    assert_eq!(
        tree("for x in [1; 2]:\n    y = x"),
        tree("for x in [[1], [2]]:\n    y = x")
    );
    let error = Runtime::new().run("[a; b] = [1, 2]").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax);
    assert_eq!(error.message(), "Cannot assign to [[a],[b]]");
    assert!(Runtime::check("[a; b] = [1, 2]").is_ok());
}

#[test]
fn rows_count_one_nesting_level_as_their_bracketed_spelling_does() {
    thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(|| {
            let parsed = |source: &str| parse(source).map_err(|error| error.message().to_string());
            let wrap = |depth: usize, inner: &str| {
                format!("x = {}{inner}{}\nx", "[".repeat(depth), "]".repeat(depth))
            };
            let mut fitting = 0;
            let mut further = 0;
            for depth in 0..72 {
                let rows = parsed(&wrap(depth, "[1; 2]"));
                let nested = parsed(&wrap(depth, "[[1], [2]]"));
                match (&rows, &nested) {
                    (Ok(written), Ok(spelled)) => {
                        assert_eq!(written, spelled, "{depth}");
                        fitting += 1;
                    }
                    (Err(written), Err(spelled)) => {
                        assert_eq!(spelled, "Expressions are nested too deeply", "{depth}");
                        if written != spelled {
                            assert_eq!(written, "Expected ']' but found ';'", "{depth}");
                            further += 1;
                        }
                    }
                    _ => panic!("{depth}: {rows:?} {nested:?}"),
                }
            }
            assert!((40..72).contains(&fitting), "{fitting}");
            assert!(further > 0);
            let mut rows = "1".to_string();
            let mut nested = "1".to_string();
            let mut levels = 0;
            for depth in 0..40 {
                rows = format!("[{rows}; 0]");
                nested = format!("[[{nested}], [0]]");
                let written = parsed(&format!("x = {rows}\nx"));
                let spelled = parsed(&format!("x = {nested}\nx"));
                assert_eq!(written.is_ok(), spelled.is_ok(), "{depth}");
                if let (Ok(written), Ok(spelled)) = (&written, &spelled) {
                    assert_eq!(written, spelled, "{depth}");
                    levels += 1;
                }
            }
            assert!((10..40).contains(&levels), "{levels}");
            let started = Instant::now();
            for depth in [8, 16, 24] {
                let rows = format!("x = {}1{}", "[1; ".repeat(depth), "]".repeat(depth));
                assert!(parse(&rows).is_ok(), "{depth}");
                let broken = format!("x = {}1{}", "[1; ; ".repeat(depth), "]".repeat(depth));
                assert!(parse(&broken).is_err(), "{depth}");
            }
            assert!(
                started.elapsed() < Duration::from_secs(20),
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
            "nucleoid-semicolon-list-rows-{label}-{}.nuc",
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
fn files_checks_graphs_and_repl_sessions_read_rows() {
    let file = SourceFile::new("file");
    for (program, spelled, expected) in [
        (
            "a = 2\ngrid = [a, 0; 0, a]\na = 5\ngrid",
            "a = 2\ngrid = [[a, 0], [0, a]]\na = 5\ngrid",
            "[[5.0,0.0],[0.0,5.0]]\n",
        ),
        (
            "class Tile\n$Tile.box = [$Tile.w, 0;\n    0, $Tile.h]\nt = Tile(w=3, h=5)\nt.w = 4\nt.box",
            "class Tile\n$Tile.box = [[$Tile.w, 0],\n    [0, $Tile.h]]\nt = Tile(w=3, h=5)\nt.w = 4\nt.box",
            "[[4.0,0.0],[0.0,5.0]]\n",
        ),
    ] {
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--json", "--graph"][..],
            &["--check"][..],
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
        file.run("a = 2\ngrid = [a, 0; 0, a]\ngrid", &["--graph"])
            .stdout,
    )
    .unwrap();
    assert!(
        graph.contains("  grid [variable]\n    reads    a\n"),
        "{graph}"
    );
    for (program, stderr) in [
        (
            "xs = [1; ; 2]\n",
            "SyntaxError: Unexpected ';' (line 1, column 12)\n",
        ),
        (
            "xs = [1, 2; 3, 4\n",
            "SyntaxError: Expected ']' but found end of input (line 2, column 1)\n",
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
    }
    let assigned = file.run("[a; b] = [1, 2]\n", &["--check"]);
    assert!(assigned.status.success(), "{assigned:?}");
    let assigned = file.run("[a; b] = [1, 2]\n", &["--json"]);
    assert!(!assigned.status.success(), "{assigned:?}");
    assert_eq!(
        String::from_utf8(assigned.stderr).unwrap(),
        "SyntaxError: Cannot assign to [[a],[b]] (line 1, column 1)\n"
    );
    let session =
        "g = [1, 2; 3, 4]\ng\ng[1, 0]\na = 2\nh = [a; a + 1]\na = 5\nh\n[1; ; 2]\nh\n.exit\n";
    let accepted_session = "g = [[1, 2], [3, 4]]\ng\ng[1, 0]\na = 2\nh = [[a], [a + 1]]\na = 5\nh\n[1; ; 2]\nh\n.exit\n";
    let typed = "xs = [\n1, 2;\n3, 4\n]\nxs\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            assert_eq!(output.stderr, accepted.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[[1.0,2.0],[3.0,4.0]]\n[[1.0,2.0],[3.0,4.0]]\n3.0\n2.0\n[[2.0],[3.0]]\n5.0\n[[5.0],[6.0]]\n[[5.0],[6.0]]\n"
            } else {
                "1,2,3,4\n1,2,3,4\n3\n2\n2,3\n5\n5,6\n5,6\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Unexpected ';' (line 1, column 7)\n",
                "{options:?}"
            );
            let lines = repl(&typed.replace('\n', newline), options);
            assert!(lines.status.success(), "{options:?} {lines:?}");
            assert_eq!(
                String::from_utf8(lines.stderr).unwrap(),
                "SyntaxError: Unexpected end of input (line 2, column 1)\nSyntaxError: Unexpected ',' (line 1, column 4)\nSyntaxError: Unexpected ',' (line 1, column 4)\nSyntaxError: Unexpected ']' (line 1, column 1)\nReferenceError: xs is not defined (line 1, column 1)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.199.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-199-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(row_semicolons(&record.code) > 0, "{}", record.id);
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

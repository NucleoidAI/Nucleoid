mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token, tokenize};
use nucleoid::lang::ast::{Axis, Expr, Stmt, parse, parse_expression, parse_program};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid reads cells, columns, blocks and parts of rows with multi-axis subscripts",
    "Nucleoid reads three axes of nested lists with multi-axis subscripts",
    "Nucleoid applies a multi-axis subscript in a class level rule and rolls back a failed statement",
];
const REFERENCE_TITLE: &str =
    "Nucleoid reads a column that a function parameter chooses with a multi-axis subscript";
const README_TITLE: &str = "Multi-axis subscripts read the down words of a crossword";
const EXAMPLES_TITLE: &str = "Multi-axis subscripts cut a picture into tiles";

const GRID: &str = "grid = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]\n";

struct Counterpart {
    title: &'static str,
    spelling: &'static str,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        spelling: "grid = [[1, 2, 3, 4], [5, 6, 7, 8], [9, 0, 1, 2], [3, 4, 5, 6]]\ncell = grid[2][1]\ncolumn = [r[3] for r in grid]\nblock = [r[1:3] for r in grid[1:3]]\npart = grid[0][1:3]\nassert: [cell, column, block, part], [0, [4, 8, 2, 6], [[6, 7], [0, 1]], [2, 3]]\ngrid.shift()\n[cell, column, block, part]",
        before: 160,
        after: 147,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        spelling: "cube = [[[1, 2], [3, 4]], [[5, 6], [7, 8]], [[9, 0], [1, 2]]]\ncorner = cube[1][1][0]\npillar = [m[0][1] for m in cube]\nassert: [corner, pillar], [7, [2, 6, 0]]\ncube.shift()\n[corner, pillar]",
        before: 106,
        after: 99,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        spelling: "class Board\n$Board.left = [r[0] for r in .cells]\nb = Board(cells=[[1, 2], [3, 4]])\nif 0 in b.left: throw \"blank\"\nassert: b.left, [1, 3]\ntry: b.cells = [[0, 2], [3, 4]] catch: assert: [error, b.left], [\"blank\", [1, 3]]\nc = Board(cells=[[5, 6], [7, 8]])\nc.left",
        before: 127,
        after: 124,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        spelling: "grid = [[1, 2, 3], [4, 5, 6]]\ncolumn = c -> grid.flat()[c::grid[0].length]\nassert: [column(0), column(2)], [[1, 4], [3, 6]]\ngrid.push([7, 8, 9])\ncolumn(1)",
        before: 86,
        after: 78,
    },
    Counterpart {
        title: README_TITLE,
        spelling: "rows = [\"bats\", \"aloe\", \"dent\"]\ndown = [0, 1, 2, 3].map(c -> rows.join(\"\")[c::rows[0].length])\nassert: down, [\"bad\", \"ale\", \"ton\", \"set\"]\nrows = [\"hats\", \"aloe\", \"dent\"]\ndown",
        before: 70,
        after: 64,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        spelling: "picture = [[1, 2, 3, 4], [5, 6, 7, 8]]\nstrip = (g, c) -> g.length ? [g[0][c:c + 2]].concat(strip(g[1:], c)) : []\ntiles = [0, 2].map(c -> strip(picture, c))\nassert: tiles, [[[1, 2], [5, 6]], [[3, 4], [7, 8]]]\npicture.push([9, 0, 1, 2])\ntiles",
        before: 137,
        after: 98,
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

fn width(token: &Token) -> Option<usize> {
    match token {
        Token::Identifier(name) => Some(name.chars().count()),
        Token::ClassRef(name) => Some(name.chars().count() + 1),
        Token::Keyword(Keyword::Null) => None,
        Token::Keyword(keyword) => Some(keyword.as_str().len()),
        Token::RightParen | Token::RightBracket | Token::RightBrace => Some(1),
        _ => None,
    }
}

fn ends_operand(token: &Token) -> bool {
    matches!(
        token,
        Token::Identifier(_)
            | Token::ClassRef(_)
            | Token::RightParen
            | Token::RightBracket
            | Token::RightBrace
            | Token::Keyword(Keyword::This | Keyword::Super | Keyword::True | Keyword::False)
    )
}

fn touching(before: &Spanned, bracket: &Spanned) -> bool {
    ends_operand(&before.token)
        && before.position.line == bracket.position.line
        && width(&before.token).is_some_and(|width| {
            bracket.position.column.checked_sub(before.position.column) == Some(width)
        })
}

fn interpolations(token: &Token) -> Vec<String> {
    let (raw, opener) = match token {
        Token::Template(raw) | Token::StringTemplate(raw) => (raw.as_str(), "${"),
        Token::FString(raw) => (raw.as_str(), "{"),
        _ => return Vec::new(),
    };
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
        found.push(raw[begin..end].to_string());
        start = (end + 1).min(raw.len());
    }
    found
}

fn axes_written(source: &str) -> usize {
    let tokens = tokenize(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    let mut open: Vec<(bool, bool)> = Vec::new();
    let mut found = 0;
    for (index, spanned) in tokens.iter().enumerate() {
        match &spanned.token {
            Token::LeftBracket => {
                let subscript = index
                    .checked_sub(1)
                    .and_then(|before| tokens.get(before))
                    .is_some_and(|before| touching(before, spanned));
                open.push((subscript, false));
            }
            Token::LeftParen | Token::LeftBrace => open.push((false, false)),
            Token::RightParen | Token::RightBracket | Token::RightBrace => {
                if open.pop() == Some((true, true)) {
                    found += 1;
                }
            }
            Token::Comma => {
                if let Some((true, comma)) = open.last_mut() {
                    *comma = true;
                }
            }
            token => {
                for interpolation in interpolations(token) {
                    found += axes_written(&interpolation);
                }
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

fn expression(source: &str) -> Expr {
    parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn name(name: &str) -> Expr {
    Expr::Identifier(name.to_string())
}

fn number(value: f64) -> Box<Expr> {
    Box::new(Expr::Number(value))
}

fn subscript(object: Expr, axes: Vec<Axis>) -> Expr {
    Expr::Subscript {
        object: Box::new(object),
        axes,
    }
}

fn whole() -> Axis {
    Axis::Slice {
        start: None,
        end: None,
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

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    json_of(&runtime, &value)
}

fn checked(source: &str) -> serde_json::Value {
    let count = common::assertions::protected_assertions(&tree(source)).len();
    run_checked(
        &common::Case {
            title: "multi-axis subscript".to_string(),
            source: source.to_string(),
            expected: None,
        },
        count,
    )
}

fn same_run(written: &str, spelled: &str) -> serde_json::Value {
    assert!(axes_written(written) > 0, "{written}");
    assert_eq!(axes_written(spelled), 0, "{spelled}");
    let result = outcome(written);
    assert_eq!(result, outcome(spelled), "{written}");
    result.unwrap_or_else(|error| panic!("{written}: {error}"))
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

fn rule_of(source: &str, node: &str) -> String {
    evaluate(&format!(
        "{source}\n(why {node}).find(step -> step.node == \"{node}\").rule"
    ))
    .as_str()
    .unwrap()
    .to_string()
}

#[test]
fn only_the_new_cases_write_multi_axis_subscripts_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut subscripts = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let found = axes_written(&case.source);
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(found > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        subscripts += found;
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
    assert_eq!(subscripts, 10);
    assert_eq!(assertions, 7);
    assert_eq!(cases, 1723);
    for (source, count) in [
        ("x = grid[1, 2]", 1),
        ("x = grid [1, 2]", 0),
        ("x = [1, 2]", 0),
        ("f(a)[1, 2]", 1),
        ("return[1, 2]", 0),
        ("`${grid[1, 2]}`", 1),
        ("f\"{grid[:, 0]}\"", 1),
        ("\"a${grid[0, 1]}\"", 1),
        ("xs[[1, 2].length]", 0),
        ("xs[f(1, 2)]", 0),
    ] {
        assert_eq!(axes_written(source), count, "{source}");
    }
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
        assert!(axes_written(&case.source) > 0, "{}", counterpart.title);
        assert_eq!(
            axes_written(counterpart.spelling),
            0,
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
            lexer_tokens(counterpart.spelling),
            counterpart.before,
            "{}",
            counterpart.title
        );
        assert_eq!(
            common::assertions::protected_assertions(&tree(counterpart.spelling)),
            common::assertions::protected_assertions(&tree(&case.source)),
            "{}",
            counterpart.title
        );
        let assertions = common::assertions::protected_assertions(&tree(&case.source)).len();
        let accepted = common::Case {
            title: case.title.clone(),
            source: counterpart.spelling.to_string(),
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions),
            run_checked(&accepted, assertions),
            "{}",
            counterpart.title
        );
    }
}

#[test]
fn the_new_cases_stand_after_nuc_179_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid derives ancestors in a class level rule and rolls back a cycle that a rule rejects",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid follows a ring of references around to its start with transitive paths",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Transitive paths keep a site ready as its links change",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Transitive paths list the stations a trip reaches, nearest first",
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
        .split_once("### Multi-axis subscripts\n\n```\n")
        .expect("the language reference documents multi-axis subscripts");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[2,5,8]"));
    for line in [
        "Full detail: [NUC 180](nuc-0180.md).",
        "value[r, c]  value[:, c]               an index or a slice for each axis, applied from the outside in (NUC 180)",
        "[multi-axis subscripts](../nucleoid.spec.md#multi-axis-subscripts)",
        "([Multi-axis subscripts](#multi-axis-subscripts), [NUC 180](nuc-0180.md))",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let indexing = reference
        .find("\n### Indexing, slicing, and length\n")
        .unwrap();
    let axes = reference.find("\n### Multi-axis subscripts\n").unwrap();
    let types = reference.find("\n## 4. Types and Instances\n").unwrap();
    assert!(indexing < axes && axes < types);
    let stepped_line = reference
        .find("value[start:stop:step]  value[::-1]")
        .unwrap();
    let axes_line = reference.find("value[r, c]  value[:, c]").unwrap();
    assert!(stepped_line < axes_line);
    assert!(include_str!("../FEATURES.md").contains("[NUC 180](docs/nuc-0180.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 180](nuc-0180.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let stepped = specification.find("\n## Stepped slices\n").unwrap();
    let ranges = specification.find("\n## Integer range literals\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## Multi-axis subscripts\n")
        .expect("the specification states multi-axis subscripts");
    assert!(stepped < before.len() && before.len() < ranges);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/multi_axis_subscripts.rs`"));
    assert!(contract.contains("[NUC 180](docs/nuc-0180.md)"));
}

#[test]
fn axes_up_to_the_first_fanning_slice_parse_to_the_chain() {
    for (written, chain) in [
        ("grid[1, 2]", "grid[1][2]"),
        ("grid[-1, -1]", "grid[-1][-1]"),
        ("cube[1, 0, 1]", "cube[1][0][1]"),
        ("grid[1, 0:2]", "grid[1][0:2]"),
        ("grid[1, 1:]", "grid[1][1:]"),
        ("grid[1, :2]", "grid[1][:2]"),
        ("grid[1, :]", "grid[1][:]"),
        ("grid[1, ::-1]", "grid[1][::-1]"),
        ("grid[r, a:b:c]", "grid[r][a:b:c]"),
        ("grid[1, 0:2:]", "grid[1][0:2:]"),
        ("o[\"a\", \"b\"]", "o[\"a\"][\"b\"]"),
        ("f(x)[1, 2]", "f(x)[1][2]"),
        ("(grid)[1, 2]", "grid[1][2]"),
        ("[[1, 2]][0, 1]", "[[1, 2]][0][1]"),
        ("$C.cells[1, 1]", "$C.cells[1][1]"),
        ("this.cells[0, 1]", "this.cells[0][1]"),
        ("grid@previous[1, 2]", "grid@previous[1][2]"),
        ("grid[k, k ? 0 : 1]", "grid[k][k ? 0 : 1]"),
        (
            "grid[f(0, 1), [1, 2].length]",
            "grid[f(0, 1)][[1, 2].length]",
        ),
        ("grid[{a: 1, b: 2}.b, 0]", "grid[{a: 1, b: 2}.b][0]"),
    ] {
        assert_eq!(expression(written), expression(chain), "{written}");
        assert_eq!(
            expression(written).to_string(),
            expression(chain).to_string()
        );
    }
    assert_eq!(expression("grid[1, 2]").to_string(), "grid[1][2]");
    assert_eq!(expression("grid[1, 0:2]").to_string(), "grid[1][0:2]");
}

#[test]
fn a_slice_that_other_axes_follow_builds_one_node_that_renders_as_written() {
    for (written, expected, rendered) in [
        (
            "grid[:, 1]",
            subscript(name("grid"), vec![whole(), Axis::Index(number(1.0))]),
            "grid[:,1]",
        ),
        (
            "grid[0:2, 1:3]",
            subscript(
                name("grid"),
                vec![
                    Axis::Slice {
                        start: Some(number(0.0)),
                        end: Some(number(2.0)),
                    },
                    Axis::Slice {
                        start: Some(number(1.0)),
                        end: Some(number(3.0)),
                    },
                ],
            ),
            "grid[0:2,1:3]",
        ),
        (
            "grid[1, :, 2]",
            subscript(
                expression("grid[1]"),
                vec![whole(), Axis::Index(number(2.0))],
            ),
            "grid[1][:,2]",
        ),
        (
            "grid[::2, 0]",
            subscript(
                name("grid"),
                vec![
                    Axis::SteppedSlice {
                        start: None,
                        end: None,
                        step: Some(number(2.0)),
                    },
                    Axis::Index(number(0.0)),
                ],
            ),
            "grid[::2,0]",
        ),
        (
            "grid[1:2:, 0]",
            subscript(
                name("grid"),
                vec![
                    Axis::SteppedSlice {
                        start: Some(number(1.0)),
                        end: Some(number(2.0)),
                        step: None,
                    },
                    Axis::Index(number(0.0)),
                ],
            ),
            "grid[1:2:,0]",
        ),
        (
            "cube[:, 1, 0]",
            subscript(
                name("cube"),
                vec![whole(), Axis::Index(number(1.0)), Axis::Index(number(0.0))],
            ),
            "cube[:,1,0]",
        ),
        (
            "grid[:, :]",
            subscript(name("grid"), vec![whole(), whole()]),
            "grid[:,:]",
        ),
    ] {
        assert_eq!(expression(written), expected, "{written}");
        assert_eq!(expected.to_string(), rendered, "{written}");
    }
    for (written, rendered) in [
        ("(a + b)[:, 0]", "(a+b)[:,0]"),
        ("(\"ab\")[:, 0]", "(\"ab\")[:,0]"),
        ("(5)[:, 0]", "(5)[:,0]"),
        ("(null)[:, 0]", "(null)[:,0]"),
        ("(grid@0)[:, 0]", "(grid@0)[:,0]"),
        ("grid@previous[:, 0]", "grid@previous[:,0]"),
        ("(o.null)[:, 0]", "(o.null)[:,0]"),
        ("(a.p+)[:, 0]", "(a.p+)[:,0]"),
        ("[[1, 2]][:, 0]", "[[1,2]][:,0]"),
        ("$C.cells[:, 0]", "$C.cells[:,0]"),
        ("this.cells[:, 0]", "this.cells[:,0]"),
        ("o.grid[:, 0]", "o.grid[:,0]"),
        ("f()[:, 0]", "f()[:,0]"),
        ("grid[:, c ? 0 : 1]", "grid[:,(c?0:1)]"),
        ("grid[:, [1, 2][0]]", "grid[:,[1,2][0]]"),
        ("grid[k:k + 1, 0]", "grid[k:k+1,0]"),
        ("grid[:-1, -1]", "grid[:-1,-1]"),
    ] {
        assert_eq!(expression(written).to_string(), rendered, "{written}");
    }
    assert_eq!(
        Axis::SteppedSlice {
            start: Some(number(1.0)),
            end: None,
            step: Some(number(2.0)),
        }
        .parts()
        .count(),
        2
    );
}

const ROUND_TRIP_PRELUDE: &str = "grid = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]\no = {grid: grid}\ndef f() => grid\nk = 1\nc = true\nxs = [0, 2]\nwords = [\"ant\", \"bee\", \"cow\"]\n";

const ROUND_TRIP_OBJECTS: [&str; 8] = [
    "grid",
    "o.grid",
    "f()",
    "grid[0:2]",
    "words",
    "[[1, 2], [3, 4]]",
    "(o.null)",
    "(\"abc\")",
];

const ROUND_TRIP_AXES: [&str; 26] = [
    "[1, 2]",
    "[-1, -1]",
    "[:, 1]",
    "[:, -1]",
    "[0:2, 1:3]",
    "[1:, :2]",
    "[1, 0:2]",
    "[:, :]",
    "[::2, 0]",
    "[::-1, ::-1]",
    "[1:3:1, 0]",
    "[0:2:, 1:]",
    "[:, 1, 0]",
    "[1, :, 0]",
    "[0, 1, 0]",
    "[:, 0:1]",
    "[k, k + 1]",
    "[c ? 0 : 1, 1]",
    "[:, c ? 0 : 1]",
    "[f()[0][0], 0]",
    "[[1, 2].length - 1, 0]",
    "[{a: 1}.a, 0]",
    "[:, xs[0]]",
    "[xs[0]:xs[1], 0]",
    "[k:, k]",
    "[0, k:]",
];

const ROUND_TRIP_CONTEXTS: [&str; 21] = [
    "AXES",
    "-AXES",
    "!AXES",
    "typeof AXES",
    "AXES ** 2",
    "AXES + 1",
    "1 in AXES",
    "AXES@previous ?? AXES",
    "AXES.length",
    "AXES[0]",
    "[AXES, 1]",
    "{v: AXES}",
    "[AXES].concat([1])",
    "c ? AXES : 0",
    "AXES if c else 0",
    "AXES == xs",
    "AXES ?? 0",
    "(AXES)",
    "`${AXES}`",
    "all v in [AXES]: v",
    "(AXES)[0]",
];

fn assigned_value(statements: &[Stmt]) -> Option<Expr> {
    statements
        .iter()
        .rev()
        .find_map(|statement| match statement {
            Stmt::Assign {
                target: Expr::Identifier(target),
                value,
            } if target == "r" => Some(value.clone()),
            _ => None,
        })
}

fn anonymous(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("obj:") {
        result.push_str(&rest[..at + 4]);
        rest = &rest[at + 4..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 {
            result.push('#');
        }
        rest = &rest[digits..];
    }
    result.push_str(rest);
    result
}

fn settled(source: &str) -> Result<String, String> {
    match outcome(source) {
        Ok(value) => Ok(anonymous(&value.to_string())),
        Err(error) => Err(anonymous(match error.find(" (line ") {
            Some(at) => &error[..at],
            None => &error,
        })),
    }
}

#[test]
fn every_multi_axis_subscript_reads_back_as_the_same_tree() {
    let mut covered = 0;
    let mut nodes = 0;
    let mut failures = Vec::new();
    for object in ROUND_TRIP_OBJECTS {
        for axes in ROUND_TRIP_AXES {
            for context in ROUND_TRIP_CONTEXTS {
                let written_subscript = format!("{object}{axes}");
                let source = format!(
                    "{ROUND_TRIP_PRELUDE}r = {}\nr",
                    context.replace("AXES", &written_subscript)
                );
                let written = match parse(&source).map(|statements| assigned_value(&statements)) {
                    Ok(Some(written)) => written,
                    other => {
                        failures.push(format!("no tree: {source:?} {other:?}"));
                        continue;
                    }
                };
                nodes += usize::from(format!("{written:?}").contains("Subscript {"));
                let rendered = written.to_string();
                let again = format!("{ROUND_TRIP_PRELUDE}r = {rendered}\nr");
                match parse(&again).map(|statements| assigned_value(&statements)) {
                    Ok(Some(read)) if read == written => {}
                    other => {
                        failures.push(format!("{source:?} renders {rendered:?}: {other:?}"));
                        continue;
                    }
                }
                if settled(&again) != settled(&source) {
                    failures.push(format!("{source:?} runs differently as {rendered:?}"));
                }
                covered += 1;
            }
        }
    }
    assert!(failures.is_empty(), "{}\n{failures:#?}", failures.len());
    assert_eq!(covered, 8 * 26 * 21);
    assert_eq!(nodes, 8 * 16 * 21);
}

#[test]
fn results_equal_the_chained_and_callback_spellings() {
    let prelude = format!(
        "{GRID}uneven = [[1], [2, 3], [4, 5, 6]]\nwords = [\"ant\", \"bee\"]\nword = \"abc\"\nrows = [{{a: 1, b: 2}}, {{a: 3}}]\no = {{a: {{b: 7}}}}\nclass P\nP(v=1)\nP(v=2)\nn = null\nfive = 5\nk = 2\n"
    );
    for (written, spelled, expected) in [
        ("grid[1, 2]", "grid[1][2]", json!(6)),
        ("grid[-1, -1]", "grid[-1][-1]", json!(9)),
        ("grid[:, 1]", "grid.map(r -> r[1])", json!([2, 5, 8])),
        ("grid[:, -1]", "grid.map(r -> r[-1])", json!([3, 6, 9])),
        (
            "grid[0:2, 1:3]",
            "grid[0:2].map(r -> r[1:3])",
            json!([[2, 3], [5, 6]]),
        ),
        ("grid[1, 0:2]", "grid[1][0:2]", json!([4, 5])),
        (
            "grid[1:, :]",
            "grid[1:].map(r -> r[:])",
            json!([[4, 5, 6], [7, 8, 9]]),
        ),
        (
            "grid[::2, ::-1]",
            "grid[::2].map(r -> r[::-1])",
            json!([[3, 2, 1], [9, 8, 7]]),
        ),
        (
            "grid[:, 1:2]",
            "grid.map(r -> r[1:2])",
            json!([[2], [5], [8]]),
        ),
        (
            "grid[1, :, 0]",
            "grid[1][:].map(v -> v[0])",
            json!([null, null, null]),
        ),
        ("grid[:, k]", "grid.map(r -> r[k])", json!([3, 6, 9])),
        (
            "grid[:, k - 1:k]",
            "grid.map(r -> r[k - 1:k])",
            json!([[2], [5], [8]]),
        ),
        (
            "uneven[:, 2]",
            "uneven.map(r -> r[2])",
            json!([null, null, 6]),
        ),
        (
            "uneven[1:, 1:]",
            "uneven[1:].map(r -> r[1:])",
            json!([[3], [5, 6]]),
        ),
        ("words[:, 0]", "words.map(w -> w[0])", json!(["a", "b"])),
        ("words[1, 0:2]", "words[1][0:2]", json!("be")),
        (
            "word[1:, 0]",
            "word[1:].split(\"\").map(ch -> ch[0])",
            json!(["b", "c"]),
        ),
        ("rows[:, \"a\"]", "rows.map(r -> r[\"a\"])", json!([1, 3])),
        (
            "rows[:, \"b\"]",
            "rows.map(r -> r[\"b\"])",
            json!([2, null]),
        ),
        ("o[\"a\", \"b\"]", "o[\"a\"][\"b\"]", json!(7)),
        ("P[0, \"v\"]", "P[0][\"v\"]", json!(1)),
        ("P[:, \"v\"]", "P[:].map(p -> p[\"v\"])", json!([1, 2])),
        ("P[1:, \"v\"]", "P[1:].map(p -> p[\"v\"])", json!([2])),
        ("n[0, 1]", "n[0][1]", json!(null)),
        ("five[0, 1]", "five[0][1]", json!(null)),
        ("grid[5, 0]", "grid[5][0]", json!(null)),
        (
            "grid[0:2, 5]",
            "grid[0:2].map(r -> r[5])",
            json!([null, null]),
        ),
        ("grid[[0, 1].length, 0]", "grid[[0, 1].length][0]", json!(7)),
        (
            "[[1, 2], [3, 4]][:, 0]",
            "[[1, 2], [3, 4]].map(r -> r[0])",
            json!([1, 3]),
        ),
        ("n[:, 1]", "n[:].map(r -> r[1])", json!(null)),
        ("five[:, 1]", "five[:].map(r -> r[1])", json!(null)),
        ("o[:, \"a\"]", "o[:].map(r -> r[\"a\"])", json!(null)),
        ("n[1:, 0:1]", "n[1:].map(r -> r[0:1])", json!(null)),
        ("o.zzz[:, 0]", "o.zzz[:].map(r -> r[0])", json!(null)),
        ("o.zzz[0, 0]", "o.zzz[0][0]", json!(null)),
        (
            "word[:, 0]",
            "word[:].split(\"\").map(ch -> ch[0])",
            json!(["a", "b", "c"]),
        ),
        (
            "word[::-1, 0]",
            "word[::-1].split(\"\").map(ch -> ch[0])",
            json!(["c", "b", "a"]),
        ),
        ("words[:, 1:]", "words.map(w -> w[1:])", json!(["nt", "ee"])),
    ] {
        let result = same_run(
            &format!("{prelude}{written}"),
            &format!("{prelude}{spelled}"),
        );
        assert_eq!(result, expected, "{written}");
    }
}

#[test]
fn plain_slice_axes_select_what_a_single_slice_selects() {
    let prelude = format!(
        "{GRID}uneven = [[1], [2, 3], [4, 5, 6]]\nwords = [\"ant\", \"bee\", \"cow\"]\nword = \"abcd\"\nclass P\nP(v=1)\nP(v=2)\nP(v=3)\nn = null\nfive = 5\no = {{a: 1}}\n"
    );
    for (object, index, items) in [
        ("grid", "0", ""),
        ("uneven", "-1", ""),
        ("words", "0", ""),
        ("word", "0", ".split(\"\")"),
        ("P", "\"v\"", ""),
        ("n", "0", ""),
        ("five", "0", ""),
        ("o", "\"a\"", ""),
    ] {
        for bounds in [
            ":", "1:", ":2", "-2:", ":-1", "-9:9", "2:1", "1.5:3", "\"1\":", "true:", "null:2",
            "0 / 0:2", "4:9",
        ] {
            for (written, spelled) in [
                (
                    format!("{object}[{bounds}, {index}]"),
                    format!("{object}[{bounds}]{items}.map(x -> x[{index}])"),
                ),
                (
                    format!("{object}[:, {bounds}]"),
                    format!("{object}[:]{items}.map(x -> x[{bounds}])"),
                ),
            ] {
                same_run(
                    &format!("{prelude}{written}"),
                    &format!("{prelude}{spelled}"),
                );
            }
        }
    }
}

#[test]
fn stored_reads_through_null_items_keep_the_null_rule_of_the_callback() {
    for (written, spelled, expected) in [
        (
            "r = [[1, 2], null][:, 1]\nr",
            "r = [[1, 2], null].map(x -> x[1])\nr",
            json!(null),
        ),
        (
            "[[1, 2], null][:, 1]",
            "[[1, 2], null].map(x -> x[1])",
            json!([2, null]),
        ),
        (
            "r = [[[1], null]][:, :, 0]\nr",
            "r = [[[1], null]].map(x -> x.map(y -> y[0]))\nr",
            json!(null),
        ),
        (
            "r = [[[1, 2]], [null]][:, 0, 1]\nr",
            "r = [[[1, 2]], [null]].map(x -> x[0][1])\nr",
            json!([2, null]),
        ),
        (
            "r = [[1, 2], [3, 4]][:, 1]\nr",
            "r = [[1, 2], [3, 4]].map(x -> x[1])\nr",
            json!([2, 4]),
        ),
        (
            "r = [[1, 2], null][:, 1] ?? 0\nr",
            "r = [[1, 2], null].map(x -> x[1]) ?? 0\nr",
            json!(0),
        ),
        (
            "class B\n$B.left = $B.cells[:, 0]\nb = B(cells=[[1], null])\nb.left",
            "class B\n$B.left = $B.cells.map(x -> x[0])\nb = B(cells=[[1], null])\nb.left",
            json!(null),
        ),
        (
            "rows = [[1, 2], [3, 4]]\nr = rows[:, 1]\nrows = [[1, 2], null]\nr",
            "rows = [[1, 2], [3, 4]]\nr = rows.map(x -> x[1])\nrows = [[1, 2], null]\nr",
            json!(null),
        ),
    ] {
        assert_eq!(same_run(written, spelled), expected, "{written}");
    }
}

#[test]
fn axes_are_evaluated_once_from_left_to_right_before_a_fanning_slice_applies() {
    let prelude = "log = []\ndef at(x): log.push(x); return x\ngrid = [[1, 2], [3, 4], [5, 6]]\n";
    assert_eq!(
        evaluate(&format!("{prelude}[grid[at(2), at(1)], log]")),
        json!([6, [2, 1]])
    );
    assert_eq!(
        evaluate(&format!("{prelude}[grid[at(0):at(2), at(1)], log]")),
        json!([[2, 4], [0, 2, 1]])
    );
    assert_eq!(
        evaluate(&format!(
            "{prelude}[grid[at(0):at(2)].map(r -> r[at(1)]), log]"
        )),
        json!([[2, 4], [0, 2, 1, 1]])
    );
    assert_eq!(
        evaluate(&format!("{prelude}[grid[::at(2), at(0)], log]")),
        json!([[1, 5], [2, 0]])
    );
    assert_eq!(
        evaluate(&format!("{prelude}[grid[at(0):at(3):at(2), at(1)], log]")),
        json!([[2, 6], [0, 3, 2, 1]])
    );
    assert_eq!(
        evaluate(&format!("{prelude}[grid[at(1):at(3), at(0)], log]")),
        json!([[3, 5], [1, 3, 0]])
    );
    let order = "class P\np = P(v=[1, 2])\ndef bump(x): p.v = [9, 9]; return x\n";
    assert_eq!(
        evaluate(&format!("{order}[p, p][:, \"v\", bump(0)]")),
        json!([9, 9])
    );
    assert_eq!(
        evaluate(&format!("{order}[p, p].map(r -> r[\"v\"][bump(0)])")),
        json!([1, 9])
    );
    assert_eq!(
        evaluate(&format!("{order}p[\"v\", bump(0)]")),
        evaluate(&format!("{order}p[\"v\"][bump(0)]"))
    );
    assert_eq!(
        evaluate(&format!("{order}[p[\"v\", bump(0)], p.v]")),
        json!([1, [9, 9]])
    );
    assert_eq!(
        failure(&format!("{prelude}grid[at(0):, ::at(0)]")),
        "TypeError: Slice step must be a nonzero number (line 4, column 1)"
    );
    let boom = "grid = [[1, 2], [3, 4]]\nn = null\ndef boom(): throw \"boom\"\n";
    let step = "TypeError: Slice step must be a nonzero number (line 4, column 1)";
    for (written, error) in [
        ("grid[::0, boom()]", step),
        ("grid[::0, ::boom()]", step),
        ("grid[:, boom(), ::0]", "boom (line 4, column 1)"),
        ("grid[boom():, ::0]", "boom (line 4, column 1)"),
        ("grid[:boom(), ::0]", "boom (line 4, column 1)"),
        ("grid[boom(), ::0]", "boom (line 4, column 1)"),
        ("n[:, boom()]", "boom (line 4, column 1)"),
        ("[][:, boom()]", "boom (line 4, column 1)"),
    ] {
        assert_eq!(failure(&format!("{boom}{written}")), error, "{written}");
    }
    for (chained, error) in [
        ("grid[::0].map(r -> r[boom()])", step),
        ("grid[boom()][::0]", "boom (line 4, column 1)"),
    ] {
        assert_eq!(failure(&format!("{boom}{chained}")), error, "{chained}");
    }
    for callback in ["n[:].map(r -> r[boom()])", "[][:].map(r -> r[boom()])"] {
        assert!(outcome(&format!("{boom}{callback}")).is_ok(), "{callback}");
    }
    assert_eq!(
        evaluate(&format!(
            "{boom}r = 0\ntry: grid[:, boom(), ::0] catch: r = error\nr"
        )),
        json!("boom")
    );
    let class = "class Q\nQ(v=1)\ndef add(x): Q(v=5); return x\n";
    assert_eq!(evaluate(&format!("{class}Q[:, add(\"v\")]")), json!([1]));
    assert_eq!(evaluate(&format!("{class}Q[add(0), \"v\"]")), json!(1));
    assert_eq!(
        evaluate(&format!("{class}Q[add(0)][\"v\"]")),
        evaluate(&format!("{class}Q[add(0), \"v\"]"))
    );
    assert_eq!(
        evaluate(&format!("{class}[Q[:, add(\"v\")], Q.length]")),
        json!([[1], 2])
    );
}

#[test]
fn declarations_follow_the_value_the_axes_and_every_element_they_read() {
    let mut runtime = Runtime::new();
    outcome_in(
        &mut runtime,
        "grid = [[1, 2, 3], [4, 5, 6]]\nk = 1\ncol = grid[:, k]\ncell = grid[1, k]\nblock = grid[0:k, 1:]",
    )
    .unwrap();
    assert_eq!(
        outcome_in(&mut runtime, "[col, cell, block]"),
        Ok(json!([[2, 5], 5, [[2, 3]]]))
    );
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("col")),
        ["grid", "k"]
    );
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("cell")),
        ["grid", "k"]
    );
    outcome_in(&mut runtime, "k = 2").unwrap();
    assert_eq!(
        outcome_in(&mut runtime, "[col, cell, block]"),
        Ok(json!([[3, 6], 6, [[2, 3], [5, 6]]]))
    );
    outcome_in(&mut runtime, "grid.push([7, 8, 9])").unwrap();
    assert_eq!(
        outcome_in(&mut runtime, "[col, cell, block]"),
        Ok(json!([[3, 6, 9], 6, [[2, 3], [5, 6]]]))
    );
    outcome_in(&mut runtime, "grid = [[0, 1, 2]]").unwrap();
    assert_eq!(
        outcome_in(&mut runtime, "[col, cell, block]"),
        Ok(json!([[2], null, [[1, 2]]]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "(why col).map(step -> step.node)"),
        Ok(json!(["col", "grid", "k"]))
    );
    let mut objects = Runtime::new();
    outcome_in(
        &mut objects,
        "class P\na = P(v=1)\nb = P(v=2)\nboard = [[a, b]]\ngrid = [[1, 2, 3], [4, 5, 6]]\nk = 1\nvs = [a, b][:, \"v\"]\nvs_spelled = [a, b].map(r -> r[\"v\"])\nall_vs = P[:, \"v\"]\nall_spelled = P[:].map(p -> p[\"v\"])\nns = board[:, 1, \"v\"]\nns_spelled = board.map(r -> r[1][\"v\"])\ncol = grid[:, k]\ncol_spelled = grid.map(r -> r[k])\ncell = grid[1, k]\ncell_spelled = grid[1][k]\nblock = grid[0:k, 1:]\nblock_spelled = grid[0:k].map(r -> r[1:])",
    )
    .unwrap();
    for written in ["vs", "all_vs", "ns", "col", "cell", "block"] {
        let spelled = format!("{}_spelled", written.split('_').next().unwrap());
        assert_eq!(
            dependency_set(&objects, &NodeKey::variable(written)),
            dependency_set(&objects, &NodeKey::variable(&spelled)),
            "{written}"
        );
    }
    assert_eq!(
        dependency_set(&objects, &NodeKey::variable("vs")),
        ["a", "a.v", "b", "b.v"]
    );
    assert_eq!(
        dependency_set(&objects, &NodeKey::variable("ns")),
        ["b.v", "board"]
    );
    outcome_in(&mut objects, "a.v = 5").unwrap();
    assert_eq!(
        outcome_in(&mut objects, "[vs, all_vs]"),
        Ok(json!([[5, 2], [5, 2]]))
    );
    outcome_in(&mut objects, "P(v=7)\nb.v = 8").unwrap();
    assert_eq!(
        outcome_in(&mut objects, "[vs, all_vs, ns]"),
        Ok(json!([[5, 8], [5, 8, 7], [8]]))
    );
}

#[test]
fn value_suppose_rollback_and_class_level_rules_treat_them_as_subscripts() {
    assert_eq!(
        evaluate(&format!(
            "{GRID}k = 0\ncol = grid[:, k.value]\nk = 2\ngrid.push([0, 0, 0])\ncol"
        )),
        json!([1, 4, 7, 0])
    );
    assert_eq!(
        evaluate(&format!(
            "{GRID}col = grid.value[:, 1]\ngrid = [[0, 9]]\ncol"
        )),
        json!([2, 5, 8])
    );
    assert_eq!(
        evaluate(&format!(
            "{GRID}col = grid[:, 0]\nr = suppose grid = [[5, 6]]: col\n[r, col]"
        )),
        json!([[5], [1, 4, 7]])
    );
    assert_eq!(
        checked(&format!(
            "{GRID}col = grid[:, 0]\nif 0 in col: throw \"zero\"\ntry: grid.push([0, 1, 2]) catch: assert: [error, col], [\"zero\", [1, 4, 7]]\ngrid.push([3, 2, 1])\ncol"
        )),
        json!([1, 4, 7, 3])
    );
    assert_eq!(
        checked(
            "class Board\n$Board.left = $Board.cells[:, 0]\n$Board.corner = $Board.cells[1, 1]\nb = Board(cells=[[1, 2], [3, 4]])\nassert: [b.left, b.corner], [[1, 3], 4]\nb.cells = [[5, 6], [7, 8]]\nc = Board(cells=[[9, 8], [7, 6]])\n[b.left, b.corner, c.left, c.corner]"
        ),
        json!([[5, 7], 8, [9, 7], 6])
    );
    assert_eq!(
        evaluate(
            "class Board\n$Board.left = .cells[:, 0]\nb = Board(cells=[[1, 2], [3, 4]])\nb.left"
        ),
        json!([1, 3])
    );
    assert_eq!(
        rule_of("grid = [[1, 2]]\ncol = grid[:, 0]", "col"),
        "col = grid[:,0]"
    );
    assert_eq!(
        rule_of("grid = [[1, 2]]\ncell = grid[0, 1]", "cell"),
        "cell = grid[0][1]"
    );
}

#[test]
fn targets_raise_what_the_chain_or_the_slice_raises() {
    for (written, error) in [
        (
            "grid[1, 2] = 0",
            "SyntaxError: Cannot assign to grid[1][2] (line 2, column 1)",
        ),
        (
            "grid[:, 1] = 0",
            "SyntaxError: Cannot assign to grid[:,1] (line 2, column 1)",
        ),
        (
            "grid[0:2, 0] = 0",
            "SyntaxError: Cannot assign to grid[0:2,0] (line 2, column 1)",
        ),
        (
            "grid[1, 2] += 1",
            "SyntaxError: Invalid compound assignment target (line 2, column 12)",
        ),
        (
            "grid[:, 1] -= 1",
            "SyntaxError: Invalid compound assignment target (line 2, column 12)",
        ),
        (
            "grid[:, 1] ||= 1",
            "SyntaxError: Invalid compound assignment target (line 2, column 12)",
        ),
        (
            "grid[:, 1] := 1",
            "SyntaxError: Invalid value assignment target (line 2, column 12)",
        ),
        (
            "grid[1, 2] := 1",
            "SyntaxError: Invalid value assignment target (line 2, column 12)",
        ),
        (
            "delete grid[:, 1]",
            "SyntaxError: Cannot delete grid[:,1] (line 2, column 1)",
        ),
        (
            "grid[:, 1]@previous",
            "TypeError: State versions require a variable or object property (line 2, column 1)",
        ),
    ] {
        assert_eq!(failure(&format!("{GRID}{written}")), error, "{written}");
    }
    for (written, chained) in [
        ("grid[1, 2] = 0", "grid[1][2] = 0"),
        ("grid[1, 2] += 1", "grid[1][2] += 1"),
        ("grid[1, 2] := 1", "grid[1][2] := 1"),
        ("grid[1, 2] ??= 1", "grid[1][2] ??= 1"),
        ("grid[1, 0:2] = 0", "grid[1][0:2] = 0"),
        ("grid[1, 0:2] *= 2", "grid[1][0:2] *= 2"),
        ("delete grid[1, 0:2]", "delete grid[1][0:2]"),
        ("grid[1, 0:2]@previous", "grid[1][0:2]@previous"),
    ] {
        assert_eq!(
            failure(&format!("{GRID}{written}")),
            failure(&format!("{GRID}{chained}")),
            "{written}"
        );
    }
    for (written, chained) in [
        ("delete grid[0, 1]\ngrid", "delete grid[0][1]\ngrid"),
        (
            "class P\np = P(v=1)\nrows = [[p]]\ndelete rows[0, 0]",
            "class P\np = P(v=1)\nrows = [[p]]\ndelete rows[0][0]",
        ),
        (
            "o = {a: {b: 1}}\no.a = {b: 2}\no[\"a\", \"b\"]@previous",
            "o = {a: {b: 1}}\no.a = {b: 2}\no[\"a\"][\"b\"]@previous",
        ),
    ] {
        assert_eq!(outcome(written), outcome(chained), "{written}");
    }
    assert_eq!(
        failure("class P\np = P(v=1)\nrows = [[p]]\ndelete rows[0, 0]"),
        "TypeError: Cannot delete object 'p' (line 4, column 1)"
    );
}

#[test]
fn class_references_versions_item_words_and_stages_reach_every_axis() {
    let population = "class P\nP(v=1)\nP(v=2)\n";
    for (written, spelled) in [
        ("$P[:, \"v\"]", "$P[:].map(p -> p[\"v\"])"),
        ("$P[0, \"v\"]", "$P[0][\"v\"]"),
        ("[P][:, :, \"v\"]", "[P].map(c -> c[:].map(p -> p[\"v\"]))"),
    ] {
        same_run(
            &format!("{population}{written}"),
            &format!("{population}{spelled}"),
        );
    }
    assert_eq!(
        evaluate(&format!("{population}[P][:, :, \"v\"]")),
        json!([[1, 2]])
    );
    let versions = "grid = [[1, 2], [3, 4]]\ngrid = [[5, 6], [7, 8]]\n";
    assert_eq!(
        evaluate(&format!("{versions}grid@previous[:, 0]")),
        json!([1, 3])
    );
    assert_eq!(
        failure(&format!("{versions}grid@previous[:, 0].push(1)")),
        "TypeError: State versions are read-only (line 3, column 1)"
    );
    assert_eq!(
        failure(&format!("{versions}grid@previous[:, 0].push(1)")),
        failure(&format!("{versions}grid@previous[0:2].push(1)"))
    );
    let rows = "rows = [{B: 1}, {B: 2}]\n";
    assert_eq!(
        evaluate(&format!("{rows}x is rows[:, [B][0]]\nx")),
        json!([1, 2])
    );
    assert_eq!(
        evaluate(&format!("{rows}x is rows[0, [B][0]]\nx")),
        evaluate(&format!("{rows}x is rows[0][[B][0]]\nx"))
    );
    for (written, rule) in [
        ("x is grid[:, [B][0]]", "x is grid[:,[B][0]]"),
        ("x is grid[0, [B][0]]", "x is grid[0][[B][0]]"),
    ] {
        assert_eq!(
            evaluate(&format!(
                "grid = [[1, 2], [3, 4]]\n{written}\n(why x)[0].rule"
            )),
            json!(rule),
            "{written}"
        );
    }
    assert!(format!("{:?}", tree("x is [grid[:, [B][0]]]")).contains("Word"));
    assert!(!format!("{:?}", tree("x is [grid[:, [B][0]] = 1]")).contains("Word"));
    assert_eq!(
        failure("grid = [[1, 2], [3, 4]]\nx is [grid[:, [B][0]] = 1]"),
        "SyntaxError: Cannot assign to grid[:,[B][0]] (line 2, column 1)"
    );
    assert_eq!(
        checked(
            "class Board\n$Board.col = $Board.cells[:, $Board.k]\nb = Board(cells=[[1, 2], [3, 4]], k=0)\nassert: b.col, [1, 3]\nb.k = 1\nb.col"
        ),
        json!([2, 4])
    );
    same_run(
        "grid = [[1, 2], [3, 4]]\nc = grid[:, 0]\na = 1\nb = a + 1\nsolo = model |> isolated\n[c, solo]",
        "grid = [[1, 2], [3, 4]]\nc = grid.map(r -> r[0])\na = 1\nb = a + 1\nsolo = model |> isolated\n[c, solo]",
    );
    let tree = expression("grid[:, 0]");
    assert_eq!(tree.first(), Some(&name("grid")));
    assert_eq!(tree.object(), Some(&name("grid")));
    assert_eq!(expression("o.grid[1][:, 0]").first(), Some(&name("o")));
    assert_eq!(
        expression("o.grid[1][:, 0]").object(),
        Some(&expression("o.grid[1]"))
    );
    for reasoning in ["(why b)[:, \"node\"]", "(why b)[0:1]"] {
        assert!(expression(reasoning).contains_reasoning(), "{reasoning}");
    }
    assert!(!expression("grid[:, 0]").contains_reasoning());
    assert_eq!(
        evaluate("a = 1\nb = a + 1\nsteps = (why b)[:, \"node\"]\na = 2\nsteps"),
        evaluate("a = 1\nb = a + 1\nsteps = (why b)[:].map(s -> s[\"node\"])\na = 2\nsteps")
    );
}

#[test]
fn errors_render_the_chain_or_the_subscript_as_written() {
    for (written, error) in [
        (
            "grid[0, 1]()",
            "TypeError: grid[0][1] is not a function (line 2, column 1)",
        ),
        (
            "grid[:, 0]()",
            "TypeError: grid[:,0] is not a function (line 2, column 1)",
        ),
        (
            "grid[1, ::2]()",
            "TypeError: grid[1][::2] is not a function (line 2, column 1)",
        ),
        (
            "for v in grid[0, 1]: v",
            "TypeError: grid[0][1] is not iterable (line 2, column 1)",
        ),
        (
            "for v in grid[:, 0][1]: v",
            "TypeError: grid[:,0][1] is not iterable (line 2, column 1)",
        ),
    ] {
        assert_eq!(failure(&format!("{GRID}{written}")), error, "{written}");
    }
    assert_eq!(
        failure(&format!("{GRID}grid[0, 1]()")),
        failure(&format!("{GRID}grid[0][1]()"))
    );
}

fn syntax_errors(forms: &[(&str, &str, usize, usize)]) -> Vec<String> {
    let mut mismatches = Vec::new();
    for &(source, message, line, column) in forms {
        match Runtime::check(source) {
            Ok(()) => mismatches.push(format!("{source:?} parses")),
            Err(error) => {
                let found = (error.kind(), error.message().to_string(), error.position());
                let expected = (
                    ErrorKind::Syntax,
                    message.to_string(),
                    Some(Position::new(line, column)),
                );
                if found != expected {
                    mismatches.push(format!("{source:?}: {found:?}"));
                }
            }
        }
    }
    mismatches
}

#[test]
fn malformed_forms_keep_the_accepted_error_or_report_the_further_one() {
    let kept = [
        ("grid[1,]", "Expected ']' but found ','", 1, 7),
        ("grid[1,,2]", "Expected ']' but found ','", 1, 7),
        ("grid[,1]", "Unexpected ','", 1, 7),
        ("grid[:, ]", "Unexpected ','", 1, 9),
        ("grid[, ]", "Unexpected ','", 1, 8),
        ("grid[:,, 1]", "Unexpected ','", 1, 8),
        ("grid[1, *]", "Expected ']' but found ','", 1, 7),
        ("grid[1, if]", "Expected ']' but found ','", 1, 7),
        ("grid[1 2]", "Expected ']' but found number 2", 1, 8),
        ("grid [1, 2]", "Expected ']' but found ','", 1, 8),
        ("grid/*c*/[1, 2]", "Expected ']' but found ','", 1, 12),
        ("x = (grid\n[1, 2])", "Expected ']' but found ','", 2, 3),
        (
            "x = (grid\n         [1, 2])",
            "Expected ']' but found ','",
            2,
            12,
        ),
        ("\"ab\"[0, 0]", "Expected ']' but found ','", 1, 7),
        ("5[0, 1]", "Expected ']' but found ','", 1, 4),
        ("null[0, 1]", "Expected ']' but found ','", 1, 7),
        ("None[0, 1]", "Expected ']' but found ','", 1, 7),
        ("grid@0[1, 2]", "Expected ']' but found ','", 1, 9),
        ("`a`[0, 1]", "Expected ']' but found ','", 1, 6),
        ("/a/[0, 1]", "Expected ']' but found ','", 1, 6),
        ("f\"a\"[0, 1]", "Expected ']' but found ','", 1, 7),
        ("grid[0..<2, 1]", "Expected a property but found '.'", 1, 9),
        ("grid[1:2:3:4, 0]", "Expected ']' but found ':'", 1, 11),
        ("const [a, b] = pair", "Expected ']' but found ','", 1, 9),
        ("items = [[1]\n[2, 3]]", "Expected ']' but found ','", 2, 3),
        ("[x for x in xs, y]", "Expected ']' but found ','", 1, 15),
        ("[x for x in xs,]", "Expected ']' but found ','", 1, 15),
    ];
    let further = [
        ("grid[1, 2,]", "Expected ']' but found ','", 1, 10),
        ("grid[:, 1,]", "Expected ']' but found ','", 1, 10),
        ("grid[1, :, ]", "Expected ']' but found ','", 1, 10),
        ("grid[1, 2 3]", "Expected ']' but found number 3", 1, 11),
        ("grid[1, 2", "Expected ']' but found end of input", 1, 10),
        (
            "x = grid[:, 1",
            "Expected ']' but found end of input",
            1,
            14,
        ),
        ("grid[1, 0..<2]", "Expected a property but found '.'", 1, 12),
        ("grid[1, 2] )", "Unexpected ')'", 1, 13),
        ("grid[:, 2] )", "Unexpected ')'", 1, 13),
        ("grid[1, 2]: 3", "Unexpected ':'", 1, 13),
    ];
    let mismatches: Vec<String> = syntax_errors(&kept)
        .into_iter()
        .chain(syntax_errors(&further))
        .collect();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

#[test]
fn programs_that_the_accepted_parser_reads_keep_their_results() {
    let prelude = "xs = [1, 2, 3]\nf = (a, b) -> a + b\n";
    for (source, expected) in [
        ("xs[f(0, 1)]", Ok(json!(2))),
        ("xs[[1, 2].length]", Ok(json!(3))),
        ("xs[{a: 1, b: 2}.b]", Ok(json!(3))),
        ("`${xs[1]}, ${xs[2]}`", Ok(json!("2, 3"))),
        ("assert: xs[0], 1\nxs[0]", Ok(json!(1))),
        ("[xs[0], xs[1]]", Ok(json!([1, 2]))),
        ("f(xs[0], xs[1])", Ok(json!(3))),
        (
            "{k: xs[0], m: xs[1]}",
            Err("SyntaxError: Unexpected ':' (line 3, column 5)".to_string()),
        ),
        ("xs [0]", Ok(json!(1))),
        (
            "grid = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]\ngrid[1][2]",
            Ok(json!(6)),
        ),
        ("xs.slice(1, 2)", Ok(json!([2]))),
        ("\"a,b\".split(\",\")", Ok(json!(["a", "b"]))),
        ("ys = [xs[0]\nxs[1]]\nys", Ok(json!([1, 2]))),
        ("r = [[1, 2]][0]\n[r[0], r[1]]", Ok(json!([1, 2]))),
        ("xs[0 if true else 1]", Ok(json!(1))),
        ("xs[1:3]", Ok(json!([2, 3]))),
        ("xs[::2]", Ok(json!([1, 3]))),
        ("xs[true ? 0 : 1]", Ok(json!(1))),
        ("[xs[0:1], xs[1:]]", Ok(json!([[1], [2, 3]]))),
        ("f(xs[0:1].length, 2)", Ok(json!(3))),
    ] {
        assert_eq!(outcome(&format!("{prelude}{source}")), expected, "{source}");
    }
}

#[test]
fn every_parse_pass_reads_multi_axis_subscripts() {
    let objects =
        "class P\na = P(n=1)\nb = P(n=2)\nc = P(n=3)\nd = P(n=4)\nboard = [[a, b], [c, d]]\n";
    for (written, expected) in [
        (
            "class R:\n    def init(self, cells):\n        self.cells = cells\n    def column(self, c):\n        return self.cells[:, c]\nR([[1, 2], [3, 4]]).column(1)".to_string(),
            json!([2, 4]),
        ),
        (
            "grid = [[1, 2], [3, 4], [5, 6]]\ngrid[:, 1].filter(> 3)".to_string(),
            json!([4, 6]),
        ),
        (
            "grid = [[1, 2], [3, 4]]\n(0..<2).map(i -> grid[i, 1 - i])".to_string(),
            json!([2, 3]),
        ),
        (
            "class Board\n$Board.left = .cells[:, 0]\nBoard(cells=[[1, 2], [3, 4]]).left".to_string(),
            json!([1, 3]),
        ),
        (
            "grid = [[1, 2], [3, 4]]\n[v * 2 for v in grid[:, 1]]".to_string(),
            json!([4, 8]),
        ),
        (
            "grid = [[1, 2], [3, 4]]\nrows = [\n    grid[:, 0]\n    grid[:, 1]\n]\nrows".to_string(),
            json!([[1, 3], [2, 4]]),
        ),
        (
            "grid = [[1, 2], [3, 4]]\nexactly 1 v in grid[:, 0]: v > 2".to_string(),
            json!(true),
        ),
        (
            "class N\nb = N(v=[[1, 2]])\na = N(parent=b)\n(a.parent+)[0].v[0, 1]".to_string(),
            json!(2),
        ),
        (
            "grid = [[1, 2], [3, 4]]\n`${grid[1, 0]}-${grid[:, 1]}`".to_string(),
            json!("3-2,4"),
        ),
        (
            "grid = [[1, 2], [3, 4]]\nf\"{grid[0, 1]}\"".to_string(),
            json!("2"),
        ),
        (
            "grid = [[1, 2], [3, 4]]\n\"cell ${grid[1, 1]}\"".to_string(),
            json!("cell 4"),
        ),
        (
            "class Board\ngrid = [[1, 2], [3, 4]]\nb = Board(cells=grid[:, 0] size=2)\n[b.cells, b.size]".to_string(),
            json!([[1, 3], 2]),
        ),
        (
            format!("{objects}for p in board[:, 1] if p.n > 2: p.hit = true\n[a.hit, b.hit, c.hit, d.hit]"),
            json!([null, null, null, true]),
        ),
        (
            format!("{objects}for p in board[:, 1]:\n    p.hit = true\n[a.hit, b.hit, c.hit, d.hit]"),
            json!([null, true, null, true]),
        ),
        (
            format!("{objects}for p of board[1, 0:2]:\n    p.hit = true\n[a.hit, b.hit, c.hit, d.hit]"),
            json!([null, null, true, true]),
        ),
        (
            "grid = [[1, 2], [3, 4]]\no = {1: grid[1, 0]}\no[\"1\"]".to_string(),
            json!(3),
        ),
        (
            "grid = [[1, 2], [3, 4]]\nx is [grid[0, 1], B]\nx".to_string(),
            json!([2, "B"]),
        ),
    ] {
        assert!(axes_written(&written) > 0, "{written}");
        assert_eq!(outcome(&written), Ok(expected), "{written}");
    }
}

#[test]
fn multi_axis_subscripts_stand_wherever_a_subscript_stands() {
    let helpers = "def col() => COLUMN\narrow = () -> COLUMN\nclass Holder:\n    def read() => COLUMN\nholder = Holder()\n";
    let written_prelude = format!("{GRID}{}", helpers.replace("COLUMN", "grid[:, 0]"));
    let spelled_prelude = format!("{GRID}{}", helpers.replace("COLUMN", "grid.map(r -> r[0])"));
    for (written, spelled) in [
        ("grid[:, 0]", "grid.map(r -> r[0])"),
        ("x = grid[:, 0]\nx", "x = grid.map(r -> r[0])\nx"),
        ("x := grid[:, 0]\nx", "x := grid.map(r -> r[0])\nx"),
        ("col()", "grid.map(r -> r[0])"),
        ("arrow()", "grid.map(r -> r[0])"),
        ("holder.read()", "grid.map(r -> r[0])"),
        (
            "assert: grid[:, 0], [1, 4, 7]\n1",
            "assert: grid.map(r -> r[0]), [1, 4, 7]\n1",
        ),
        ("[grid[:, 0], 1]", "[grid.map(r -> r[0]), 1]"),
        (
            "o = {v: grid[:, 0]}\no.v",
            "o = {v: grid.map(r -> r[0])}\no.v",
        ),
        ("[0].concat(grid[:, 0])", "[0].concat(grid.map(r -> r[0]))"),
        (
            "r = 0\nif grid[0, 1] > 1: r = 1\nr",
            "r = 0\nif grid[0][1] > 1: r = 1\nr",
        ),
        (
            "r = 0\nwhile r < grid[1, 1]: r += 1\nr",
            "r = 0\nwhile r < grid[1][1]: r += 1\nr",
        ),
        ("true ? grid[:, 2] : 0", "true ? grid.map(r -> r[2]) : 0"),
        (
            "grid[:, 2] if true else 0",
            "grid.map(r -> r[2]) if true else 0",
        ),
        (
            "all v in grid[:, 0]: v > 0",
            "all v in grid.map(r -> r[0]): v > 0",
        ),
        (
            "any v in grid[:, 0]: v > 6",
            "any v in grid.map(r -> r[0]): v > 6",
        ),
        (
            "at least 2 v in grid[:, 0]: v > 3",
            "at least 2 v in grid.map(r -> r[0]): v > 3",
        ),
        ("`${grid[:, 0]}`", "`${grid.map(r -> r[0])}`"),
        (
            "[v + 1 for v in grid[:, 0]]",
            "[v + 1 for v in grid.map(r -> r[0])]",
        ),
        ("[0, 2].map(i -> grid[i, i])", "[0, 2].map(i -> grid[i][i])"),
        ("(lambda: grid[:, 1])()", "(lambda: grid.map(r -> r[1]))()"),
        ("grid[:, 0].length", "grid.map(r -> r[0]).length"),
        ("grid[:, 0][1]", "grid.map(r -> r[0])[1]"),
        (
            "grid[:, 0] == [1, 4, 7]",
            "grid.map(r -> r[0]) == [1, 4, 7]",
        ),
        ("1 in grid[:, 0]", "1 in grid.map(r -> r[0])"),
    ] {
        same_run(
            &format!("{written_prelude}{written}"),
            &format!("{spelled_prelude}{spelled}"),
        );
    }
}

#[test]
fn steps_apply_axis_by_axis() {
    for (written, expected) in [
        ("grid[::2, ::-1]", json!([[3, 2, 1], [9, 8, 7]])),
        ("grid[::-1, 0]", json!([7, 4, 1])),
        ("grid[1, ::-1]", json!([6, 5, 4])),
        ("grid[:, ::2]", json!([[1, 3], [4, 6], [7, 9]])),
        ("grid[::2, 1::-1]", json!([[2, 1], [8, 7]])),
        ("grid[2::-2, 2::-2]", json!([[9, 7], [3, 1]])),
        ("grid[::, ::]", json!([[1, 2, 3], [4, 5, 6], [7, 8, 9]])),
        ("grid[0:3:2, 0:3:2]", json!([[1, 3], [7, 9]])),
    ] {
        assert_eq!(evaluate(&format!("{GRID}{written}")), expected, "{written}");
    }
    for written in [
        "grid[::0, 0]",
        "grid[:, ::0]",
        "grid[1, ::0]",
        "grid[::2, ::\"x\"]",
    ] {
        assert_eq!(
            failure(&format!("{GRID}{written}")),
            "TypeError: Slice step must be a nonzero number (line 2, column 1)",
            "{written}"
        );
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        Self(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-multi-axis-subscripts-{label}-{}.nuc",
            std::process::id()
        )))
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
fn files_graphs_and_repl_sessions_read_multi_axis_subscripts() {
    let file = SourceFile::new("file");
    let program = "grid = [[1, 2], [3, 4]]\ncol = grid[:, 1]\ngrid.push([5, 6])\ncol";
    let spelled = "grid = [[1, 2], [3, 4]]\ncol = grid.map(r -> r[1])\ngrid.push([5, 6])\ncol";
    for (options, expected) in [(&[][..], "2,4,6\n"), (&["--json"][..], "[2.0,4.0,6.0]\n")] {
        let written = file.run(program, options);
        let accepted = file.run(spelled, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(written.stderr.is_empty(), "{options:?} {written:?}");
        assert_eq!(written.stdout, accepted.stdout, "{options:?}");
        assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
    }
    let standing = "grid = [[1, 2], [3, 4]]\nk = 1\ncol = grid[:, k]\nflag = 0\nif grid[k, 0] > 2: flag = 1\nif grid[:, 0][k] > 2: flag = 2\n[col, flag]";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        let graph = String::from_utf8(written.stdout.clone()).unwrap();
        for node in [
            "  col [variable]\n    reads    grid, k\n",
            "  if(grid[k][0]>2) [if]\n    reads    grid, k\n",
            "  if(grid[:,0][k]>2) [if]\n    reads    grid, k\n",
            "    updates  col, if(grid[k][0]>2), if(grid[:,0][k]>2)\n",
        ] {
            assert!(graph.contains(node), "{node}\n{graph}");
        }
        let chained = file.run(
            &standing
                .replace("grid[:, k]", "grid.map(r -> r[k])")
                .replace("grid[k, 0]", "grid[k][0]")
                .replace("grid[:, 0][k]", "grid.map(r -> r[0])[k]"),
            options,
        );
        let first_line = |output: &Output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .next()
                .map(str::to_string)
        };
        assert_eq!(first_line(&written), first_line(&chained), "{options:?}");
    }
    let failed = file.run("grid = [[1, 2], [3, 4]]\ngrid[1, 2 3]\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "SyntaxError: Expected ']' but found number 3 (line 2, column 11)\n"
    );
    let session = "class P\na = P(n=1)\nb = P(n=2)\nboard = [[a, b]]\nfor p in board[:, 1]:\n    p.hit = true\n\n[a.hit, b.hit]\ngrid = [[1, 2], [3, 4]]\ncol = grid[:, 0]\ngrid.push([5, 6])\ncol\ngrid[1, 2 3]\ngrid[1, 1]\n.exit\n";
    let accepted_session = "class P\na = P(n=1)\nb = P(n=2)\nboard = [[a, b]]\nfor p in board.map(r -> r[1]):\n    p.hit = true\n\n[a.hit, b.hit]\ngrid = [[1, 2], [3, 4]]\ncol = grid.map(r -> r[0])\ngrid.push([5, 6])\ncol\ngrid[1, 2 3]\ngrid[1][1]\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let (hits, column, last) = if options.contains(&"--json") {
                ("\n[null,true]\n", "\n[1.0,3.0,5.0]\n", "\n4.0\n")
            } else {
                ("\nundefined,true\n", "\n1,3,5\n", "\n4\n")
            };
            assert!(stdout.contains(hits), "{options:?} {stdout}");
            assert!(stdout.contains(column), "{options:?} {stdout}");
            assert!(stdout.ends_with(last), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Expected ']' but found number 3 (line 1, column 11)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.180.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-180-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(axes_written(&record.code) > 0, "{}", record.id);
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

#[test]
fn the_specification_cases_serialize_every_statement() {
    let spec = common::cases(include_str!("../nucleoid.spec.md"));
    for title in SPEC_TITLES {
        let case = spec.iter().find(|case| case.title == title).unwrap();
        let mut runtime = Runtime::new();
        let mut statements = 0;
        for line in case
            .source
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        {
            let value = runtime
                .run(line)
                .unwrap_or_else(|error| panic!("{title}: {line}: {error}"));
            runtime
                .serialize_json(&value)
                .unwrap_or_else(|error| panic!("{title}: {line}: {error}"));
            statements += 1;
        }
        assert!(statements >= 6, "{title}");
        assert!(runtime.take_assertions().is_empty(), "{title}");
    }
}

#[test]
fn parse_program_and_parse_expression_read_the_same_nodes() {
    let program = parse_program("r = grid[:, 1]").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: subscript(name("grid"), vec![whole(), Axis::Index(number(1.0))]),
        }]
    );
    assert_eq!(expression("grid[1, 2]"), expression("grid[1][2]"));
    assert_eq!(expression("grid[1, 2] )"), expression("grid[1][2]"));
    assert!(parse("grid[1, 2] )").is_err());
    assert_eq!(
        expression("grid[:, 0] )"),
        subscript(name("grid"), vec![whole(), Axis::Index(number(0.0))])
    );
    assert_eq!(expression("xs[0] , 1"), expression("xs[0]"));
    assert_eq!(
        expression("[1, 2]"),
        Expr::List(vec![Expr::Number(1.0), Expr::Number(2.0)])
    );
}

#[test]
fn every_axis_counts_as_one_part_of_the_postfix_chain() {
    let axes = |count: usize| vec!["0"; count].join(", ");
    let brackets = |count: usize| "[0]".repeat(count);
    for count in 1..=127 {
        assert_eq!(
            parse(&format!("x = g[{}]", axes(count))).unwrap(),
            parse(&format!("x = g{}", brackets(count))).unwrap(),
            "{count}"
        );
    }
    for count in 1..=126 {
        assert!(
            parse(&format!("x = g[:, {}]", axes(count))).is_ok(),
            "{count}"
        );
    }
    for written in [
        format!("x = g[{}]", axes(128)),
        format!("x = g[:, {}]", axes(127)),
        format!("x = g{}", brackets(128)),
    ] {
        let error = parse(&written).unwrap_err();
        assert_eq!(error.message(), "Expression has too many parts");
        assert_eq!(error.position(), Some(Position::new(1, 390)));
    }
    let started = Instant::now();
    let deep = format!(
        "g = {}\ng[:, {}]",
        (0..50).fold("7".to_string(), |inner, _| format!("[{inner}]")),
        axes(49)
    );
    assert_eq!(evaluate(&deep), json!([7]));
    let wide = "row = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]\ngrid = [row, row, row, row, row, row, row, row, row, row]\ncube = [grid, grid, grid, grid, grid, grid, grid, grid, grid, grid]\nc = cube[:, :, 3]\n[c.length, c[9].length, c[9][9]]";
    assert_eq!(evaluate(wide), json!([10, 10, 3]));
    assert!(
        started.elapsed() < Duration::from_secs(30),
        "{:?}",
        started.elapsed()
    );
}

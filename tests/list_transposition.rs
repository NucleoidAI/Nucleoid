mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid transposes the rows of a grid into live columns with transpose",
    "Nucleoid applies transpose in a class level rule and rolls back a grid with rows of different lengths",
    "Nucleoid rolls back a row that is not a list under a standing transpose",
];
const REFERENCE_TITLE: &str =
    "Nucleoid turns a grid a quarter clockwise with reverse and transpose";
const README_TITLE: &str = "Transposition keeps the months of a sales table live";
const EXAMPLES_TITLE: &str = "Transposition drops the empty columns of a sprite";
const LIST_ROWS: &str = "transpose expects a list of lists";
const EQUAL_ROWS: &str = "transpose expects rows of equal length";

const ITEM_KINDS: [&str; 5] = ["number", "string", "object", "list", "mixed"];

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

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn transpose_calls(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("property: \"transpose\" }, arguments: ")
        .count()
}

fn declares_transpose_member(source: &str) -> bool {
    let written = format!("{:?}", tree(source));
    written.contains("name: Some(\"transpose\")")
        || written.contains("(\"transpose\", ")
        || written.contains("property: \"transpose\" }, value: ")
}

fn calls_transpose(source: &str) -> bool {
    transpose_calls(source) > 0 && !declares_transpose_member(source)
}

fn spelling(receiver: &str) -> String {
    format!("[{receiver}[:, j] for j in 0..<{receiver}.flat().length / {receiver}.length]")
}

fn general_spelling(receiver: &str) -> String {
    format!("[{receiver}[:, j] for j in 0..<{receiver}[0].length]")
}

fn fold_spelling(receiver: &str) -> String {
    format!(
        "{receiver}[1:].reduce((cols, row) -> cols.zip(row, (c, x) -> c.concat([x])), {receiver}[0].map(x -> [x]))"
    )
}

fn spelled_case(source: &str) -> String {
    let kept = format!("{}.filter(c -> c.sum())", spelling("sprite"));
    let mut spelled = source.to_string();
    for (call, replacement) in [
        (
            "sprite.transpose().filter(c -> c.sum()).transpose()".to_string(),
            spelling(&kept),
        ),
        (
            "$Board.grid.transpose()".to_string(),
            spelling("$Board.grid"),
        ),
        (
            "grid.reverse().transpose()".to_string(),
            spelling("grid.reverse()"),
        ),
        ("grid.transpose()".to_string(), spelling("grid")),
        ("sales.transpose()".to_string(), spelling("sales")),
    ] {
        spelled = spelled.replace(&call, &replacement);
    }
    spelled
}

fn integral(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => json!(float as i64),
            _ => serde_json::Value::Number(number),
        },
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

fn renumbered(text: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("obj:") {
        let digits = after
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(after.len());
        let (identifier, tail) = after.split_at(digits);
        let ordinal = match seen.iter().position(|known| *known == identifier) {
            Some(ordinal) => ordinal,
            None => {
                seen.push(identifier);
                seen.len() - 1
            }
        };
        result.push_str(before);
        result.push_str("obj:");
        result.push_str(&ordinal.to_string());
        rest = tail;
    }
    result.push_str(rest);
    result
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => {
            let json = renumbered(&runtime.serialize_json(&value).unwrap());
            Ok(integral(serde_json::from_str(&json).unwrap()))
        }
        Err(error) => Err(error.to_string()),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn checked(source: &str) -> Result<serde_json::Value, String> {
    let mut runtime = Runtime::new();
    let result = outcome_in(&mut runtime, source);
    let count = common::assertions::protected_assertions(&tree(source)).len();
    assert_eq!(runtime.assertions_run(), count, "{source}");
    assert!(runtime.take_assertions().is_empty(), "{source}");
    result
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    let json = renumbered(&runtime.serialize_json(&value).unwrap());
    integral(serde_json::from_str(&json).unwrap())
}

fn failure_in(runtime: &mut Runtime, source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = runtime.run(source).expect_err(&format!("{source} raises"));
    (error.kind(), error.message(), error.position())
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    failure_in(&mut Runtime::new(), source)
}

fn dependencies(runtime: &Runtime, name: &str) -> String {
    let reads: Vec<String> = runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap_or_else(|| panic!("{name} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .collect();
    renumbered(&reads.join(","))
}

fn item(kind: &str, row: usize, column: usize) -> String {
    let index = row * 5 + column;
    match kind {
        "number" => ((index * 7) % 10).to_string(),
        "string" => format!("\"{}\"", ["a", "b", "c", "d"][index % 4]),
        "object" => format!("{{v: {index}}}"),
        "list" => format!("[{index}, {}]", index % 3),
        _ => ["null", "1", "\"x\"", "true", "[2]", "{w: 3}"][index % 6].to_string(),
    }
}

fn grid(kind: &str, rows: usize, columns: usize) -> String {
    let rows: Vec<String> = (0..rows)
        .map(|row| {
            let items: Vec<String> = (0..columns).map(|column| item(kind, row, column)).collect();
            format!("[{}]", items.join(", "))
        })
        .collect();
    format!("[{}]", rows.join(", "))
}

fn expected_columns(rows: usize, columns: usize, cell: impl Fn(usize, usize) -> i64) -> String {
    let lines: Vec<String> = (0..columns)
        .map(|column| {
            let items: Vec<String> = (0..rows).map(|row| cell(row, column).to_string()).collect();
            format!("[{}]", items.join(","))
        })
        .collect();
    format!("[{}]", lines.join(","))
}

#[test]
fn only_the_new_cases_call_transpose_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut calls = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(calls_transpose(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        calls += transpose_calls(&case.source);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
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
    assert_eq!(calls, 7);
    assert_eq!(assertions, 7);
    assert_eq!(cases, 1704);
}

#[test]
fn the_audit_finds_every_transpose_call_and_no_declared_member() {
    for source in [
        "g.transpose()",
        "Seat.transpose()",
        "f(x).transpose()",
        "$C.grid.transpose()",
        "[[1], [2]].transpose()",
        "`${g.transpose()} rows`",
        "f\"{g.transpose()} rows\"",
        "\"rows ${g.transpose()}\"",
        "t = c ? g.transpose() : 0",
        "xs.map(x -> x.grid.transpose())",
        "g.transpose.length\nh.transpose()",
        "g.transpose(1)",
        "g.reverse().transpose()",
    ] {
        assert!(calls_transpose(source), "{source}");
    }
    for source in [
        "g.flat()",
        "g.transpose",
        "transpose(g)",
        "transpose = g.length",
        "\"g.transpose()\"",
        "# g.transpose()\nx = 1",
        "g.transposed()",
        "g.Transpose()",
        "x is transpose",
        "class B:\n    def transpose(n) => n\nB().transpose(1)",
        "o = {transpose: () => 1}\no.transpose()",
        "o = {}\no.transpose = x -> x\no.transpose(2)",
        "def transpose(g) => g\ntranspose([1])",
    ] {
        assert!(!calls_transpose(source), "{source}");
    }
    assert_eq!(
        transpose_calls("[g.transpose(), h.transpose(), z.zip(g)]"),
        2
    );
    assert_eq!(
        transpose_calls("s.transpose().filter(c -> c.sum()).transpose()"),
        2
    );
}

#[test]
fn every_new_case_gives_what_its_accepted_spelling_gives() {
    let documents = documents();
    let mut rewrites = 0;
    for title in own_titles() {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is in its document"));
        let spelled = spelled_case(&case.source);
        assert_eq!(transpose_calls(&spelled), 0, "{title}");
        rewrites += transpose_calls(&case.source);
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            assertions,
            common::assertions::protected_assertions(&tree(&spelled)),
            "{title}"
        );
        let original = common::Case {
            title: title.to_string(),
            source: spelled,
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions.len()),
            run_checked(&original, assertions.len()),
            "{title}"
        );
    }
    assert_eq!(rewrites, 7);
}

#[test]
fn the_new_cases_stand_after_nuc_189_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid marks objects with none in class level rules and rolls back a failed statement",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid states that no open team lacks a lead with nested none quantifiers",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "None quantifiers keep recalled products off the shelf",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "None quantifiers keep the rooms without a loud guest",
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
        .split_once("### List transposition\n\n```\n")
        .expect("the language reference documents transpose");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected.as_deref(),
        Some("[[0,7,4,1],[0,8,5,2],[0,9,6,3]]")
    );
    for line in [
        "items.transpose()                      live columns of a list of equal-length rows (NUC 190)",
        "`chunk(size)` ([NUC 184](nuc-0184.md)), `transpose()` ([NUC 190](nuc-0190.md)),",
        "| `<receiver>.transpose expects a list of lists` |",
        "| `<receiver>.transpose expects rows of equal length` |",
        "[list transposition](../nucleoid.spec.md#list-transposition)",
        "[NUC 190](nuc-0190.md) adds `transpose()` to lists of rows",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let chunks = reference
        .find("\n### List and population chunks\n")
        .unwrap();
    let transposition = reference.find("\n### List transposition\n").unwrap();
    let stepped = reference.find("\n### Stepped slices\n").unwrap();
    assert!(chunks < transposition && transposition < stepped);
    assert!(include_str!("../FEATURES.md").contains("[NUC 190](docs/nuc-0190.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 190](nuc-0190.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let chunks = specification
        .find("\n## List and population chunks\n")
        .unwrap();
    let stepped = specification.find("\n## Stepped slices\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## List transposition\n")
        .expect("the specification states transpose");
    assert!(chunks < before.len() && before.len() < stepped);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 190](docs/nuc-0190.md)",
        "`TypeError(\"<receiver>.transpose expects a list of lists\")`",
        "`TypeError(\"<receiver>.transpose expects rows of equal length\")`",
        "`tests/list_transposition.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

#[test]
fn transpose_gives_what_its_accepted_spellings_give_over_the_grid() {
    let mut programs = 0;
    for kind in ITEM_KINDS {
        for rows in 1..=4 {
            for columns in 0..=4 {
                let setup = format!("g = {}\n", grid(kind, rows, columns));
                let pushed = format!("[{}]", vec!["0"; columns].join(", "));
                let mut forms = vec![
                    ("g.transpose()".to_string(), general_spelling("g")),
                    ("g.transpose()".to_string(), fold_spelling("g")),
                    (
                        "g.transpose().map(c -> c.length)".to_string(),
                        format!("{}.map(c -> c.length)", general_spelling("g")),
                    ),
                    (
                        "def cols() => g.transpose()\ncols()".to_string(),
                        format!("def cols() => {}\ncols()", general_spelling("g")),
                    ),
                    (
                        "t = g.transpose()\ng.push(PUSHED)\nt".replace("PUSHED", &pushed),
                        format!("t = {}\ng.push({pushed})\nt", general_spelling("g")),
                    ),
                ];
                if rows > 1 {
                    forms.push((
                        "t = g.transpose()\ng.shift()\nt".to_string(),
                        format!("t = {}\ng.shift()\nt", general_spelling("g")),
                    ));
                } else {
                    assert_eq!(
                        outcome(&format!("{setup}t = g.transpose()\ng.shift()\nt")),
                        Ok(json!([])),
                        "{setup}"
                    );
                    programs += 1;
                }
                if columns > 0 {
                    forms.push((
                        "g.transpose()[0]".to_string(),
                        "g.map(row -> row[0])".to_string(),
                    ));
                    forms.push(("g.transpose().transpose()".to_string(), "g".to_string()));
                }
                for (written, spelled) in forms {
                    let left = outcome(&format!("{setup}{written}"));
                    let right = outcome(&format!("{setup}{spelled}"));
                    assert!(left.is_ok(), "{setup}{written}: {left:?}");
                    assert_eq!(left, right, "{setup}{written}");
                    programs += 1;
                }
            }
        }
        for template in [
            "[].transpose()",
            "t = [].transpose()\nt",
            "[[], [], []].transpose()",
        ] {
            assert_eq!(outcome(template), Ok(json!([])), "{template}");
            programs += 1;
        }
    }
    assert_eq!(programs, 5 * 4 * (5 * 6 + 4 * 2) + 5 * 3);
}

#[test]
fn every_row_shape_transposes_by_position() {
    for rows in 0..=6 {
        for columns in 0..=6 {
            let cell =
                |row: usize, column: usize| -> i64 { i64::try_from(row * 10 + column).unwrap() };
            let lines: Vec<String> = (0..rows)
                .map(|row| {
                    let items: Vec<String> = (0..columns)
                        .map(|column| cell(row, column).to_string())
                        .collect();
                    format!("[{}]", items.join(", "))
                })
                .collect();
            let source = format!("[{}].transpose()", lines.join(", "));
            let expected: serde_json::Value = if rows == 0 || columns == 0 {
                json!([])
            } else {
                serde_json::from_str(&expected_columns(rows, columns, cell)).unwrap()
            };
            assert_eq!(outcome(&source), Ok(expected), "{source}");
        }
    }
}

#[test]
fn rows_that_are_not_lists_raise_a_type_error_naming_the_receiver() {
    let setup = "class S\ns = S()\nd = Date(0)\nfun = x -> x\n";
    for bad in [
        "3",
        "\"ab\"",
        "null",
        "undefined",
        "true",
        "{a: 1}",
        "s",
        "fun",
        "d",
        "S",
    ] {
        for (program, label, line) in [
            (format!("g = [[1, 2], {bad}]\ng.transpose()"), "g", 6),
            (format!("g = [{bad}, [1, 2]]\ng.transpose()"), "g", 6),
            (
                format!("o = {{a: [[1, 2], {bad}]}}\no.a.transpose()"),
                "o.a",
                6,
            ),
            (
                format!("h = [[[1, 2], {bad}]]\nh[0].transpose()"),
                "h[0]",
                6,
            ),
            (
                format!("def f() => [[1, 2], {bad}]\nf().transpose()"),
                "f()",
                6,
            ),
            (
                format!("g = [[1, 2], {bad}]\ng.value.transpose()"),
                "g.value",
                6,
            ),
            (
                format!("g = [[1, 2], {bad}]\nt = g.transpose().map(c -> c)"),
                "g",
                6,
            ),
            (
                format!("class B\n$B.cols = $B.grid.transpose()\nB(grid=[[1, 2], {bad}])"),
                "B.grid",
                7,
            ),
        ] {
            let source = format!("{setup}{program}");
            assert_eq!(
                failure(&source),
                (
                    ErrorKind::Type,
                    format!("{label}.{LIST_ROWS}"),
                    Some(Position::new(line, 1))
                ),
                "{source}"
            );
        }
    }
    assert_eq!(
        failure("[[1, 2], 3].transpose()").1,
        format!("[[1,2],3].{LIST_ROWS}")
    );
    assert_eq!(
        failure("[\"ab\", \"cd\"].transpose()").1,
        format!("[\"ab\",\"cd\"].{LIST_ROWS}")
    );
    assert_eq!(
        outcome("[\"ab\", \"cd\"][:, 1]"),
        Ok(json!(["b", "d"])),
        "multi-axis subscripts read a string's characters"
    );
}

#[test]
fn rows_of_other_lengths_raise_a_type_error_naming_the_receiver() {
    for shape in [
        "[[1, 2], [3]]",
        "[[1], [2, 3]]",
        "[[], [1]]",
        "[[1], []]",
        "[[1, 2], [3, 4], [5]]",
        "[[1, 2], [3, 4], [5, 6, 7]]",
        "[[\"a\"], [\"b\", \"c\"], [\"d\"]]",
    ] {
        for (program, label, line) in [
            (format!("g = {shape}\ng.transpose()"), "g", 2),
            (format!("o = {{a: {shape}}}\no.a.transpose()"), "o.a", 2),
            (
                format!("t = 0\ng = {shape}\nt = g.reverse().transpose()"),
                "g.reverse()",
                3,
            ),
            (
                format!("class B\n$B.cols = $B.grid.transpose()\nB(grid={shape})"),
                "B.grid",
                3,
            ),
        ] {
            assert_eq!(
                failure(&program),
                (
                    ErrorKind::Type,
                    format!("{label}.{EQUAL_ROWS}"),
                    Some(Position::new(line, 1))
                ),
                "{program}"
            );
        }
    }
    assert_eq!(
        failure("[[1, 2], [3]].transpose()").1,
        format!("[[1,2],[3]].{EQUAL_ROWS}")
    );
    assert_eq!(
        failure("g = [[1, 2], [3], 4]\ng.transpose()").1,
        format!("g.{EQUAL_ROWS}")
    );
    assert_eq!(
        failure("g = [[1], 4, [2, 3]]\ng.transpose()").1,
        format!("g.{LIST_ROWS}")
    );
    assert_eq!(
        outcome("g = [[1, 2], [3]]\ntry: g.transpose() catch: error"),
        Ok(json!(format!("TypeError: g.{EQUAL_ROWS}")))
    );
}

#[test]
fn a_class_with_instances_raises_and_its_instances_keep_their_members() {
    for (setup, line) in [
        (
            "class Tool:\n    def transpose(n) => n * 2\nt = Tool()\n",
            4,
        ),
        (
            "class Tool:\n    function transpose(n) { return n * 2 }\nt = Tool()\n",
            4,
        ),
        ("class Tool:\n    this.transpose = 3\nt = Tool()\n", 4),
        ("class Tool\nt = Tool(transpose=n -> n * 2)\n", 3),
        ("class Tool\nt = Tool(transpose=7)\n", 3),
        ("class Tool\n$Tool.transpose = 5\nt = Tool()\n", 4),
        ("class Tool\n$Tool.transpose = () -> 9\nt = Tool()\n", 4),
        (
            "class Base:\n    def transpose(n) => n\nclass Tool extends Base\nt = Tool()\n",
            5,
        ),
    ] {
        for call in [
            "Tool.transpose()",
            "Tool.transpose(4)",
            "$Tool.transpose(1)",
        ] {
            let source = format!("{setup}{call}");
            assert_eq!(
                failure(&source),
                (
                    ErrorKind::Type,
                    format!("Tool.{LIST_ROWS}"),
                    Some(Position::new(line, 1))
                ),
                "{source}"
            );
        }
        let source = format!("{setup}k = Tool\nk.transpose(1)");
        assert_eq!(failure(&source).1, format!("Tool.{LIST_ROWS}"), "{source}");
        assert_eq!(
            outcome(&format!("{setup}Tool.transpose")),
            Ok(json!(null)),
            "{setup}"
        );
    }
    for (source, expected) in [
        (
            "class Tool:\n    def transpose(n) => n * 2\nt = Tool()\nt.transpose(4)",
            json!(8),
        ),
        (
            "class Tool:\n    def transpose(self) => 8\nt = Tool()\nt.transpose()",
            json!(8),
        ),
        (
            "class Tool:\n    this.transpose = 3\nt = Tool()\nt.transpose",
            json!(3),
        ),
        (
            "class Tool\nt = Tool(transpose=n -> n + 1)\nt.transpose(1)",
            json!(2),
        ),
        (
            "class C\nC(transpose=1)\nC.map(c -> c.transpose)",
            json!([1]),
        ),
        (
            "class Tool:\n    def transpose(n) => n * 2\nTool.transpose(4)",
            json!([]),
        ),
        ("class Empty\nEmpty.transpose()", json!([])),
        ("class Empty\nkind = Empty\nkind.transpose()", json!([])),
        (
            "class Tool\nTool.transpose = () -> 1\nTool.transpose()",
            json!([]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    assert_eq!(
        failure("class Seat\nSeat()\nSeat.list().transpose()").1,
        format!("Seat.list().{LIST_ROWS}")
    );
    let mut runtime = Runtime::new();
    runtime.run("class E\ncols = E.transpose()").unwrap();
    assert_eq!(outcome_in(&mut runtime, "cols"), Ok(json!([])));
    assert_eq!(failure_in(&mut runtime, "E()").1, format!("E.{LIST_ROWS}"));
    assert_eq!(
        outcome_in(&mut runtime, "[E.length, cols]"),
        Ok(json!([0, []]))
    );
}

#[test]
fn arguments_are_evaluated_once_left_to_right_after_the_receiver_and_ignored() {
    for (source, expected) in [
        (
            "g = [[1, 2], [3, 4]]\ng.transpose(1)",
            json!([[1, 3], [2, 4]]),
        ),
        (
            "g = [[1, 2], [3, 4]]\ng.transpose(1, \"x\", null)",
            json!([[1, 3], [2, 4]]),
        ),
        (
            "marks = []\ng = [[1, 2], [3, 4]]\n[g.transpose(marks.push(1), marks.push(2)), marks]",
            json!([[[1, 3], [2, 4]], [1, 2]]),
        ),
        (
            "marks = []\nn = null\nn.transpose(marks.push(1))\nmarks.length",
            json!(0),
        ),
        ("n = null\nn.transpose()", json!(null)),
        ("n = null\ntypeof n.transpose()", json!("undefined")),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    for source in [
        "g = [[1, 2], [3, 4]]\ng.transpose(missing)",
        "g = [[1, 2], [3]]\ng.transpose(missing)",
        "g = [1]\ng.transpose(missing)",
        "class C\nC.transpose(missing)",
    ] {
        assert_eq!(
            failure(source),
            (
                ErrorKind::Reference,
                "missing is not defined".to_string(),
                Some(Position::new(2, 1))
            ),
            "{source}"
        );
    }
    assert_eq!(outcome("n = null\nn.transpose(missing)"), Ok(json!(null)));
}

#[test]
fn transpose_stands_wherever_a_method_call_stands() {
    let setup = "g = [[1, 2], [3, 4], [5, 6]]\nflag = 0\n";
    let columns = json!([[1, 3, 5], [2, 4, 6]]);
    for (source, expected) in [
        ("g.transpose()", columns.clone()),
        ("t = g.transpose()\nt", columns.clone()),
        ("[g.transpose(), 1]", json!([[[1, 3, 5], [2, 4, 6]], 1])),
        ("p = {a: g.transpose()}\np.a", columns.clone()),
        ("def f(x) => x.length\nf(g.transpose())", json!(2)),
        ("c = true\nc ? g.transpose() : 0", columns.clone()),
        ("g.transpose().map(c -> c.sum())", json!([9, 12])),
        ("g.transpose()[1]", json!([2, 4, 6])),
        ("g.transpose()[1][2]", json!(6)),
        ("g.transpose().length", json!(2)),
        ("g.transpose().transpose()", json!([[1, 2], [3, 4], [5, 6]])),
        ("g.transpose().flat()", json!([1, 3, 5, 2, 4, 6])),
        ("g.reverse().transpose()", json!([[5, 3, 1], [6, 4, 2]])),
        ("g.transpose().reverse()", json!([[2, 4, 6], [1, 3, 5]])),
        ("g.transpose().map(c -> c.max()).sum()", json!(11)),
        ("`${g.transpose().length} columns`", json!("2 columns")),
        ("f\"{g.transpose().length} columns\"", json!("2 columns")),
        ("def h() => g.transpose()\nh()", columns.clone()),
        ("def h():\n    return g.transpose()\nh()", columns.clone()),
        ("k = () -> g.transpose()\nk()", columns.clone()),
        (
            "[g, g].map(x -> x.transpose()[0])",
            json!([[1, 3, 5], [1, 3, 5]]),
        ),
        (
            "class M:\n    def cols(self) => g.transpose()\nM().cols()",
            columns.clone(),
        ),
        (
            "class B\n$B.t = $B.g.transpose()\nB(g=[[1, 2], [3, 4], [5, 6]]).t",
            columns.clone(),
        ),
        ("if g.transpose().length > 1: flag = 1\nflag", json!(1)),
        ("try: g.transpose() catch: 0", columns.clone()),
        ("assert(g.transpose(), [[1, 3, 5], [2, 4, 6]])\n1", json!(1)),
        (
            "suppose g.push([7, 8]): g.transpose()",
            json!([[1, 3, 5, 7], [2, 4, 6, 8]]),
        ),
        ("g.transpose().some(c -> c.includes(4))", json!(true)),
        ("g.transpose().includes([1, 3, 5])", json!(true)),
        ("(g.transpose())", columns.clone()),
    ] {
        assert_eq!(
            checked(&format!("{setup}{source}")),
            Ok(expected),
            "{source}"
        );
    }
}

#[test]
fn declarations_and_class_level_rules_stay_live_and_roll_back() {
    let mut runtime = Runtime::new();
    for (step, expected) in [
        (
            "grid = [[1, 2], [3, 4], [5, 6]]\ncols = grid.transpose()\ncols",
            Ok(json!([[1, 3, 5], [2, 4, 6]])),
        ),
        (
            "grid.push([7, 8])\ncols",
            Ok(json!([[1, 3, 5, 7], [2, 4, 6, 8]])),
        ),
        (
            "grid.pop()\ngrid.shift()\ncols",
            Ok(json!([[3, 5], [4, 6]])),
        ),
        ("grid = [[9, 8, 7]]\ncols", Ok(json!([[9], [8], [7]]))),
        ("try: grid.push([1]) catch: 1", Ok(json!(1))),
        ("[grid, cols]", Ok(json!([[[9, 8, 7]], [[9], [8], [7]]]))),
        ("try: grid.push(5) catch: 2", Ok(json!(2))),
        ("try: grid = [[1], 2] catch: 3", Ok(json!(3))),
        ("[grid, cols]", Ok(json!([[[9, 8, 7]], [[9], [8], [7]]]))),
        ("grid = []\ncols", Ok(json!([]))),
        (
            "top = [1, 2]\nboard = [top, [3, 4], [5, 6]]\nc2 = board.transpose()\ntop = [7, 8]\nc2",
            Ok(json!([[7, 3, 5], [8, 4, 6]])),
        ),
        ("try: top = [1] catch: 4", Ok(json!(4))),
        ("[top, c2]", Ok(json!([[7, 8], [[7, 3, 5], [8, 4, 6]]]))),
        (
            "o = {row: [1, 2]}\nc3 = [o.row, [3, 4], [5, 6]].transpose()\no.row = [0, 9]\nc3",
            Ok(json!([[0, 3, 5], [9, 4, 6]])),
        ),
        ("try: o.row.push(1) catch: 5", Ok(json!(5))),
        ("[o.row, c3]", Ok(json!([[0, 9], [[0, 3, 5], [9, 4, 6]]]))),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, step),
            expected.map_err(|message: &str| message.to_string()),
            "{step}"
        );
    }
    assert_eq!(
        failure_in(&mut runtime, "grid = [[1, 2], [3, 4]]\ngrid.push([5])"),
        (
            ErrorKind::Type,
            format!("grid.{EQUAL_ROWS}"),
            Some(Position::new(2, 1))
        )
    );
    assert_eq!(
        outcome_in(&mut runtime, "[grid, cols]"),
        Ok(json!([[], []]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "grid = [[1, 2], [3, 4]]\ncols"),
        Ok(json!([[1, 3], [2, 4]]))
    );
    assert_eq!(
        failure_in(&mut runtime, "grid.push([5])"),
        (
            ErrorKind::Type,
            format!("grid.{EQUAL_ROWS}"),
            Some(Position::new(1, 1))
        )
    );
    assert_eq!(
        outcome_in(&mut runtime, "[grid, cols]"),
        Ok(json!([[[1, 2], [3, 4]], [[1, 3], [2, 4]]]))
    );
    let mut rules = Runtime::new();
    for (step, expected) in [
        (
            "class Board\na = Board(grid=[[1, 2], [3, 4], [5, 6]])\n$Board.cols = $Board.grid.transpose()\na.cols",
            json!([[1, 3, 5], [2, 4, 6]]),
        ),
        (
            "b = Board(grid=[[\"a\", \"b\"], [\"c\", \"d\"], [\"e\", \"f\"]])\nb.cols",
            json!([["a", "c", "e"], ["b", "d", "f"]]),
        ),
        (
            "a.grid.push([7, 8])\na.cols",
            json!([[1, 3, 5, 7], [2, 4, 6, 8]]),
        ),
        ("b.grid = [[1], [2], [3]]\nb.cols", json!([[1, 2, 3]])),
        ("try: a.grid.push([9]) catch: 1", json!(1)),
        (
            "[a.grid.length, a.cols]",
            json!([4, [[1, 3, 5, 7], [2, 4, 6, 8]]]),
        ),
        ("try: Board(grid=[[1], [2, 3], [4]]) catch: 2", json!(2)),
        ("try: Board(grid=[[1], 2, [3]]) catch: 3", json!(3)),
        ("Board.length", json!(2)),
        (
            "c = Board(grid=[[0, 1], [2, 3], [4, 5]])\nBoard.map(x -> x.cols.length)",
            json!([2, 1, 2]),
        ),
    ] {
        assert_eq!(outcome_in(&mut rules, step), Ok(expected), "{step}");
    }
    assert_eq!(
        failure_in(&mut rules, "Board(grid=[[1, 2], [3]])"),
        (
            ErrorKind::Type,
            format!("Board.grid.{EQUAL_ROWS}"),
            Some(Position::new(1, 1))
        )
    );
    assert_eq!(outcome_in(&mut rules, "Board.length"), Ok(json!(3)));
}

#[test]
fn value_suppose_why_and_affects_treat_transpose_as_a_list_query() {
    assert_eq!(
        outcome(
            "g = [[1, 2], [3, 4]]\nsnap = g.value.transpose()\nlive = g.transpose()\ng.push([5, 6])\n[snap, live]"
        ),
        Ok(json!([[[1, 3], [2, 4]], [[1, 3, 5], [2, 4, 6]]]))
    );
    assert_eq!(
        outcome(
            "g = [[1, 2], [3, 4]]\nlive = g.transpose()\nwhatif = suppose g.push([5, 6]): g.transpose()\n[whatif, live, g.length]"
        ),
        Ok(json!([[[1, 3, 5], [2, 4, 6]], [[1, 3], [2, 4]], 2]))
    );
    assert_eq!(
        checked(
            "g = [[1, 2], [3, 4]]\nlive = g.transpose()\nsuppose g = [[5, 6], [7, 8]]: assert: live, [[5, 7], [6, 8]]\nlive"
        ),
        Ok(json!([[1, 3], [2, 4]]))
    );
    let mut runtime = Runtime::new();
    runtime
        .run("g = [[1, 2], [3, 4]]\nt = g.transpose()")
        .unwrap();
    assert_eq!(dependencies(&runtime, "t"), "g");
    for (source, expected) in [
        ("(why t)[0].rule", json!("t = g.transpose()")),
        ("(why t)[0].from", json!(["g"])),
        ("t |> why |> nodes", json!(["t", "g"])),
        ("(affects g)[0].rule", json!("t = g.transpose()")),
    ] {
        assert_eq!(outcome_in(&mut runtime, source), Ok(expected), "{source}");
    }
}

#[test]
fn only_calls_on_lists_and_populations_change() {
    let mut runtime = Runtime::new();
    runtime
        .run("g = [[1, 2], [3, 4]]\no = {transpose: x -> x + 1}\nclass A:\n    def transpose(n) => n * 3\nb = A()\nf = x -> x\nn = null\nd = Date(0)\nobj = {a: 1}")
        .unwrap();
    for (source, expected) in [
        ("g.transpose", Ok(json!(null))),
        ("typeof g.transpose", Ok(json!("undefined"))),
        ("h = g.transpose\nh", Ok(json!(null))),
        (
            "g[\"transpose\"]()",
            Err("TypeError: g[\"transpose\"] is not a function (line 1, column 1)"),
        ),
        ("o.transpose(1)", Ok(json!(2))),
        ("b.transpose(2)", Ok(json!(6))),
        ("typeof obj.transpose()", Ok(json!("undefined"))),
        ("n.transpose()", Ok(json!(null))),
        (
            "\"ab\".transpose()",
            Err("TypeError: ab.transpose is not a function (line 1, column 1)"),
        ),
        (
            "(5).transpose()",
            Err("TypeError: number.transpose is not a function (line 1, column 1)"),
        ),
        (
            "true.transpose()",
            Err("TypeError: boolean.transpose is not a function (line 1, column 1)"),
        ),
        (
            "f.transpose()",
            Err("TypeError: function.transpose is not a function (line 1, column 1)"),
        ),
        (
            "d.transpose()",
            Err("TypeError: Date.transpose is not a function (line 1, column 1)"),
        ),
        (
            "Math.transpose([[1]])",
            Err("TypeError: Math.transpose is not a function (line 1, column 1)"),
        ),
        (
            "Number.transpose(1)",
            Err("TypeError: Number.transpose is not a function (line 1, column 1)"),
        ),
        (
            "[[1, 2, 3], [4, 5, 6]].flat()",
            Ok(json!([1, 2, 3, 4, 5, 6])),
        ),
        ("[1, 2, 3, 4].chunk(2)", Ok(json!([[1, 2], [3, 4]]))),
        ("[1, 2].zip([3, 4])", Ok(json!([[1, 3], [2, 4]]))),
        ("[[1, 2], [3, 4]][:, 1]", Ok(json!([2, 4]))),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    for (source, expected) in [
        ("transpose = 3\ntranspose", json!(3)),
        ("def transpose(x) => x\ntranspose(2)", json!(2)),
        ("p = {transpose: 5}\np.transpose", json!(5)),
        ("q = {}\nq.transpose = 2\nq.transpose", json!(2)),
        ("x is transpose\nx", json!("transpose")),
        (
            "transpose = [[1, 2]]\ntranspose.transpose()",
            json!([[1], [2]]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    let fresh = failure("g = [[1, 2], [3, 4]]\ntranspose(g)");
    assert_eq!(
        fresh,
        (
            ErrorKind::Reference,
            "transpose is not defined".to_string(),
            Some(Position::new(2, 1))
        )
    );
    let syntax = Runtime::new().run("g = [[1]]\ntranspose of g").unwrap_err();
    assert_eq!(syntax.kind(), ErrorKind::Syntax);
    assert_eq!(syntax.message(), "Unexpected keyword 'of'");
    for name in [
        "transposed",
        "Transpose",
        "TRANSPOSE",
        "unzip",
        "transposition",
        "rotate",
        "columns",
        "T",
    ] {
        for (receiver, label) in [("g", "g"), ("A", "A"), ("[[3]]", "[[3]]")] {
            let error = runtime.run(&format!("{receiver}.{name}()")).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{receiver}.{name}");
            assert_eq!(
                error.message(),
                format!("{label}.{name} is not a function"),
                "{receiver}.{name}"
            );
        }
    }
    assert_eq!(
        tokenize("g.transpose()")
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect::<Vec<_>>(),
        vec![
            Token::Identifier("g".to_string()),
            Token::Dot,
            Token::Identifier("transpose".to_string()),
            Token::LeftParen,
            Token::RightParen,
            Token::Eof,
        ]
    );
}

#[test]
fn calls_render_as_written_and_read_back_as_the_same_tree() {
    for template in [
        "t = g.transpose()",
        "t = Seat.transpose()",
        "$C.cols = $C.grid.transpose()",
        "f(g.transpose(), [h.transpose()])",
        "t = g.transpose(1)",
        "t = g.reverse().transpose()",
    ] {
        let written = tree(template);
        let rendered = generate_all(&written);
        assert!(rendered.contains(".transpose("), "{rendered}");
        assert_eq!(
            transpose_calls(&rendered),
            transpose_calls(template),
            "{template}"
        );
        assert_eq!(tree(&rendered), written, "{rendered}");
    }
    assert_eq!(
        generate_all(&tree("t = g.transpose().map(r -> r.sum())")),
        "t=g.transpose().map(function())"
    );
    assert_eq!(
        generate_all(&tree("if g.transpose().length > 1: flag = 1")),
        "if(g.transpose().length>1){flag=1}"
    );
    let statements = tree("g.transpose()");
    let [Stmt::Expression(Expr::Call { callee, arguments })] = statements.as_slice() else {
        panic!("transpose parses as one call");
    };
    let Expr::Member { object, property } = callee.as_ref() else {
        panic!("transpose is a member call");
    };
    assert_eq!(**object, Expr::Identifier("g".to_string()));
    assert_eq!(property, "transpose");
    assert!(arguments.is_empty());
    assert_eq!(
        outcome("g = [[1]]\ng.transpose()(1)"),
        Err("TypeError: g.transpose() is not a function (line 2, column 1)".to_string())
    );
}

#[test]
fn the_caller_programs_read_as_designed() {
    let fold =
        "g[1:].reduce((cols, row) -> cols.zip(row, (c, x) -> c.concat([x])), g[0].map(x -> [x]))";
    for (written, longhand) in [
        (
            "g = [[1, 2, 3], [4, 5, 6]]\ng.transpose()".to_string(),
            "g = [[1, 2, 3], [4, 5, 6]]\ng[0].zip(g[1])".to_string(),
        ),
        (
            "g = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]\ng.transpose()".to_string(),
            format!("g = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]\n{fold}"),
        ),
        ("g = []\ng.transpose()".to_string(), "g = []\n[]".to_string()),
        (
            "g = [[], []]\ng.transpose()".to_string(),
            "g = [[], []]\ng[0].zip(g[1])".to_string(),
        ),
        (
            "g = [[1, 2, 3]]\ng.transpose()".to_string(),
            "g = [[1, 2, 3]]\ng[0].map(x -> [x])".to_string(),
        ),
        (
            "g = [[1], [2], [3]]\ng.transpose()".to_string(),
            format!("g = [[1], [2], [3]]\n{fold}"),
        ),
        (
            "g = [[1, 2], [3, 4]]\ncols = g.transpose()\nfirst = cols.value\ng = [[5, 6], [7, 8], [9, 10]]\n[first, cols]".to_string(),
            format!("g = [[1, 2], [3, 4]]\ncols = {fold}\nfirst = cols.value\ng = [[5, 6], [7, 8], [9, 10]]\n[first, cols]"),
        ),
        (
            "g = [[1, 2, 3], [4, 5, 6]]\ng.transpose().transpose()".to_string(),
            "g = [[1, 2, 3], [4, 5, 6]]\ng".to_string(),
        ),
        (
            "g = [[\"a\", \"b\"], [\"c\", \"d\"]]\ng.transpose()".to_string(),
            "g = [[\"a\", \"b\"], [\"c\", \"d\"]]\ng[0].zip(g[1])".to_string(),
        ),
        (
            "class Board\nb = Board(grid=[[1, 2], [3, 4]])\n$Board.cols = $Board.grid.transpose()\nc = Board(grid=[[5, 6, 7], [8, 9, 0]])\n[b.cols, c.cols]".to_string(),
            "class Board\nb = Board(grid=[[1, 2], [3, 4]])\n$Board.cols = $Board.grid[0].zip($Board.grid[1])\nc = Board(grid=[[5, 6, 7], [8, 9, 0]])\n[b.cols, c.cols]".to_string(),
        ),
        (
            "g = [[1, 2], [3, 4], [5, 6]]\ng.transpose().map(col -> col.sum())".to_string(),
            format!("g = [[1, 2], [3, 4], [5, 6]]\n{fold}.map(col -> col.sum())"),
        ),
        (
            "g = [[1, 2], [3, 4]]\ncols = g.transpose()\ng.push([5, 6])\ncols".to_string(),
            format!("g = [[1, 2], [3, 4]]\ncols = {fold}\ng.push([5, 6])\ncols"),
        ),
    ] {
        assert!(calls_transpose(&written), "{written}");
        let result = outcome(&written);
        assert!(result.is_ok(), "{written}");
        assert_eq!(result, outcome(&longhand), "{written}");
    }
    for (source, expected) in [
        (
            "g = [[1, 2], [3]]\ng.transpose()",
            Err(format!("g.{EQUAL_ROWS}")),
        ),
        (
            "g = [[1, 2], 3]\ng.transpose()",
            Err(format!("g.{LIST_ROWS}")),
        ),
        (
            "g = [[1, 2], [3, 4]]\ng.transpose(1)",
            Ok(json!([[1, 3], [2, 4]])),
        ),
        (
            "g = [null, null]\ng.transpose()",
            Err(format!("g.{LIST_ROWS}")),
        ),
        ("g = [[1, 2], [3, 4]]\ng.transpose", Ok(json!(null))),
        ("o = {a: [[1, 2]]}\no.a.transpose()", Ok(json!([[1], [2]]))),
        (
            "g = [[1, 2], [3, 4]]\ng[0].transpose()",
            Err(format!("g[0].{LIST_ROWS}")),
        ),
        (
            "g = [[[1, 2], [3, 4]], [[5, 6], [7, 8]]]\ng.transpose()",
            Ok(json!([[[1, 2], [5, 6]], [[3, 4], [7, 8]]])),
        ),
    ] {
        let result = outcome(source);
        match expected {
            Ok(value) => assert_eq!(result, Ok(value), "{source}"),
            Err(message) => assert_eq!(
                result,
                Err(format!("TypeError: {message} (line 2, column 1)")),
                "{source}"
            ),
        }
    }
    assert_eq!(
        outcome("s = \"ab\"\ns.transpose()"),
        Err("TypeError: ab.transpose is not a function (line 2, column 1)".to_string())
    );
    assert_eq!(
        outcome("class C\nC()\nC.transpose()"),
        Err(format!("TypeError: C.{LIST_ROWS} (line 3, column 1)"))
    );
    for (source, expected) in [
        ("transpose = 3\ntranspose", Ok(json!(3))),
        (
            "def transpose(x):\n    return x\ntranspose(2)",
            Ok(json!(2)),
        ),
        ("o = {transpose: 5}\no.transpose", Ok(json!(5))),
        ("o = {transpose: () -> 1}\no.transpose()", Ok(json!(1))),
        (
            "g = [[1, 2], [3, 4]]\ntranspose(g)",
            Err("ReferenceError: transpose is not defined (line 2, column 1)"),
        ),
        ("x is transpose\nx", Ok(json!("transpose"))),
        (
            "g = [[1, 2, 3], [4, 5, 6]]\ng.flat()",
            Ok(json!([1, 2, 3, 4, 5, 6])),
        ),
        ("g = [1, 2, 3, 4]\ng.chunk(2)", Ok(json!([[1, 2], [3, 4]]))),
        ("g = [1, 2]\ng.zip([3, 4])", Ok(json!([[1, 3], [2, 4]]))),
        (
            "class C\nC(transpose=1)\nC.map(c -> c.transpose)",
            Ok(json!([1])),
        ),
    ] {
        assert_eq!(
            outcome(source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
}

#[test]
fn large_grids_transpose_through_the_public_api() {
    let mut runtime = Runtime::new();
    runtime
        .run("row = (0..<300).map(x -> x)\ngrid = (0..<200).map(y -> row)")
        .unwrap();
    assert_eq!(
        outcome_in(
            &mut runtime,
            "cols = grid.transpose()\n[cols.length, cols[0].length, cols[299][199]]"
        ),
        Ok(json!([300, 200, 299]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "grid.transpose().transpose() == grid"),
        Ok(json!(true))
    );
    assert_eq!(
        outcome_in(
            &mut runtime,
            "grid.push(row)\n[cols.length, cols[0].length]"
        ),
        Ok(json!([300, 201]))
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        Self(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-list-transposition-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_run_transpose() {
    let file = SourceFile::new("file");
    let program =
        "grid = [[1, 2], [3, 4], [5, 6]]\ncols = grid.transpose()\ngrid.push([7, 8])\ncols";
    let spelled = program.replace("grid.transpose()", &general_spelling("grid"));
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "1,3,5,7,2,4,6,8\n"),
            (&["--json"][..], "[[1.0,3.0,5.0,7.0],[2.0,4.0,6.0,8.0]]\n"),
        ] {
            let written = file.run(&program.replace('\n', newline), options);
            let longhand = file.run(&spelled.replace('\n', newline), options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, longhand.stdout, "{options:?}");
            assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
        }
    }
    let standing = "grid = [[1, 2], [3, 4]]\nflag = 0\nif grid.transpose()[0].length > 2: flag = 1\ngrid.push([5, 6])\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(
            graph.contains("if(grid.transpose()[0].length>2) [if]"),
            "{graph}"
        );
    }
    for (source, message) in [
        (
            "[[1], [2, 3]].transpose()\n",
            format!("[[1],[2,3]].{EQUAL_ROWS}"),
        ),
        ("[[1], 2].transpose()\n", format!("[[1],2].{LIST_ROWS}")),
    ] {
        let failed = file.run(source, &["--json"]);
        assert!(!failed.status.success(), "{failed:?}");
        assert_eq!(
            String::from_utf8(failed.stderr).unwrap(),
            format!("TypeError: {message} (line 1, column 1)\n")
        );
    }
    let session = "g = [[3, 1], [4, 1], [5, 9]]\nt = g.transpose()\ng.push([2, 6])\nt\nt.map(c -> c.sum())\nclass Seat\n[Seat.transpose().length]\n.exit\n";
    let spelled_session = session.replace("g.transpose()", &general_spelling("g"));
    let failing = "g = [[1]]\n[[1], 2].transpose()\ng.transpose()\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let longhand = repl(&spelled_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, longhand.stdout, "{options:?}");
            assert_eq!(output.stderr, longhand.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "\n[[3.0,4.0,5.0,2.0],[1.0,1.0,9.0,6.0]]\n[14.0,17.0]\n"
            } else {
                "\n3,4,5,2,1,1,9,6\n14,17\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
            let last = if options.contains(&"--json") {
                "\n[0.0]\n"
            } else {
                "\n0\n"
            };
            assert!(stdout.ends_with(last), "{options:?} {stdout}");
            let failed = repl(&failing.replace('\n', newline), options);
            assert!(failed.status.success(), "{options:?} {failed:?}");
            assert_eq!(
                String::from_utf8(failed.stderr).unwrap(),
                format!("TypeError: [[1],2].{LIST_ROWS} (line 1, column 1)\n"),
                "{options:?}"
            );
            let answer = String::from_utf8(failed.stdout).unwrap();
            let columns = if options.contains(&"--json") {
                "\n[[1.0]]\n"
            } else {
                "\n1\n"
            };
            assert!(answer.ends_with(columns), "{options:?} {answer}");
        }
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.190.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-190-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(calls_transpose(&record.code), "{}", record.id);
        calls += transpose_calls(&record.code);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        let value = run_checked(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        );
        let expected: serde_json::Value =
            serde_json::from_str(record.returns.as_deref().unwrap()).unwrap();
        assert_eq!(value, integral(expected), "{}", record.id);
    }
    assert_eq!(calls, 14);
}

mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Stmt, parse, parse_expression, parse_program};
use nucleoid::{ErrorKind, Position, Runtime};

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid sets the properties of a class level conditional with implicit targets",
    "Nucleoid gives the else and elif suites of a class level conditional implicit targets",
    "Nucleoid keeps implicit targets in a nested if and rolls them back with a failed update",
    "Nucleoid reads the class in an is value that starts with a dot after an implicit target",
];
const REFERENCE_TITLE: &str =
    "Nucleoid writes the properties a class level conditional sets with a leading dot";
const README_TITLE: &str = "Implicit targets state an order's perks once";
const EXAMPLES_TITLE: &str = "Implicit targets keep every item's reorder state";

const CLASSES: [(&str, &str); 7] = [
    (SPEC_TITLES[0], "Shape"),
    (SPEC_TITLES[1], "Cell"),
    (SPEC_TITLES[2], "Order"),
    (SPEC_TITLES[3], "Piece"),
    (REFERENCE_TITLE, "Tile"),
    (README_TITLE, "Order"),
    (EXAMPLES_TITLE, "Item"),
];

const TILE: &str = "class Tile(kind, size):\n    this.kind = kind\n    this.size = size\n";
const WALL: &str = "if $Tile.kind == \"wall\":\n";

const VALUE_OPERATORS: [&str; 11] = [
    ":=", "??:=", "&&:=", "+=", "-=", "*=", "**=", "/=", "%=", "&&=", "||=",
];

type Outcome = Result<String, (ErrorKind, String, Option<Position>)>;

fn documents() -> [Vec<common::Case>; 4] {
    [
        common::cases(include_str!("../nucleoid.spec.md")),
        common::cases(include_str!("reference.md")),
        common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
    ]
}

fn own_class(title: &str) -> Option<&'static str> {
    CLASSES
        .iter()
        .find(|(own, _)| *own == title)
        .map(|(_, class)| *class)
}

fn find<'a>(documents: &'a [Vec<common::Case>; 4], title: &str) -> &'a common::Case {
    documents
        .iter()
        .flatten()
        .find(|case| case.title == title)
        .unwrap_or_else(|| panic!("{title} is in its document"))
}

fn implicit_targets(source: &str) -> usize {
    let tokens: Vec<Token> = tokenize(source)
        .unwrap()
        .into_iter()
        .map(|spanned| spanned.token)
        .collect();
    tokens
        .windows(3)
        .filter(|window| {
            matches!(
                window[0],
                Token::Newline | Token::Indent | Token::Dedent | Token::Semicolon
            ) && window[1] == Token::Dot
                && matches!(window[2], Token::Identifier(_) | Token::Keyword(_))
        })
        .count()
}

fn written_out(source: &str, class: &str) -> String {
    source
        .lines()
        .map(|line| {
            let body = line.trim_start();
            let indentation = &line[..line.len() - body.len()];
            let line = if body.starts_with('.') {
                format!("{indentation}${class}{body}")
            } else {
                line.to_string()
            };
            line.replace(" is .", &format!(" is ${class}."))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn statements(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn same_tree(implicit: &str, written: &str) {
    let read = parse_program(implicit).unwrap_or_else(|error| panic!("{implicit}: {error}"));
    let spelled = parse_program(written).unwrap_or_else(|error| panic!("{written}: {error}"));
    assert_eq!(read.statements, spelled.statements, "{implicit}");
    assert_eq!(read.positions, spelled.positions, "{implicit}");
    assert_eq!(
        generate_all(&read.statements),
        generate_all(&spelled.statements),
        "{implicit}"
    );
}

fn syntax_error(source: &str) -> (String, Position) {
    let error = Runtime::check(source).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax, "{source}: {error}");
    (error.message(), error.position().unwrap())
}

fn shifted_errors(implicit: &str, written: &str, shift: usize) -> String {
    let (message, position) = syntax_error(implicit);
    let (written_message, written_position) = syntax_error(written);
    assert_eq!(message, written_message, "{implicit}");
    assert_eq!(
        Position::new(position.line, position.column + shift),
        written_position,
        "{implicit}"
    );
    message
}

fn outcome(runtime: &mut Runtime, source: &str) -> Outcome {
    match runtime.run(source) {
        Ok(value) => Ok(runtime.serialize_json(&value).unwrap()),
        Err(error) => Err((error.kind(), error.message(), error.position())),
    }
}

fn ran(source: &str) -> Outcome {
    outcome(&mut Runtime::new(), source)
}

fn failed(kind: ErrorKind, message: &str, line: usize, column: usize) -> Outcome {
    Err((kind, message.to_string(), Some(Position::new(line, column))))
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

fn rendered(outcome: &Outcome) -> String {
    renumbered(&format!("{outcome:?}"))
}

fn graph_shape(runtime: &Runtime) -> String {
    let nodes: Vec<String> = runtime
        .graph
        .nodes()
        .map(|node| {
            let reads: Vec<String> = node.dependencies.iter().map(ToString::to_string).collect();
            let updates: Vec<String> = node.dependents.iter().map(ToString::to_string).collect();
            format!("{} [{}] {reads:?} {updates:?}", node.key, node.kind)
        })
        .collect();
    renumbered(&nodes.join("\n"))
}

fn behaves_alike(steps: &[(&str, &str)]) -> Vec<Outcome> {
    let mut read = Runtime::new();
    let mut spelled = Runtime::new();
    let mut outcomes = Vec::new();
    for (implicit, written) in steps {
        let read_outcome = outcome(&mut read, implicit);
        assert_eq!(
            rendered(&read_outcome),
            rendered(&outcome(&mut spelled, written)),
            "{implicit}"
        );
        assert_eq!(graph_shape(&read), graph_shape(&spelled), "{implicit}");
        outcomes.push(read_outcome);
    }
    outcomes
}

#[test]
fn only_the_new_cases_write_implicit_targets_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut targets = 0;
    let mut assertions = 0;
    for case in documents.iter().flatten() {
        cases += 1;
        let count = implicit_targets(&case.source);
        assert_eq!(
            count > 0,
            own_class(&case.title).is_some(),
            "{}",
            case.title
        );
        if count > 0 {
            targets += count;
            let protected =
                common::assertions::protected_assertions(&statements(&case.source)).len();
            assert!(protected > 0, "{} asserts its behavior", case.title);
            common::check_with_assertions(case, protected)
                .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
            assertions += protected;
        }
    }
    for (title, _) in CLASSES {
        let matching = documents
            .iter()
            .flatten()
            .filter(|case| case.title == title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    assert_eq!(targets, 45);
    assert_eq!(assertions, 10);
    assert_eq!(cases, 1801);
}

#[test]
fn the_new_cases_read_and_run_as_their_written_out_spellings() {
    let documents = documents();
    for (title, class) in CLASSES {
        let case = find(&documents, title);
        let written = written_out(&case.source, class);
        assert_eq!(implicit_targets(&written), 0, "{title}");
        same_tree(&case.source, &written);
        let count = common::assertions::protected_assertions(&statements(&case.source)).len();
        let spelled = common::Case {
            title: title.to_string(),
            source: written,
            expected: case.expected.clone(),
        };
        let mut read = Runtime::new();
        let mut spelled_runtime = Runtime::new();
        let read_value = common::check_with_count(&mut read, case, count)
            .unwrap_or_else(|reason| panic!("{title}: {reason}"));
        let spelled_value = common::check_with_count(&mut spelled_runtime, &spelled, count)
            .unwrap_or_else(|reason| panic!("{title}: {reason}"));
        assert_eq!(
            read.serialize_json(&read_value).unwrap(),
            spelled_runtime.serialize_json(&spelled_value).unwrap(),
            "{title}"
        );
        assert_eq!(graph_shape(&read), graph_shape(&spelled_runtime), "{title}");
    }
}

#[test]
fn the_new_cases_stand_after_nuc_186_and_before_nuc_176() {
    let [spec, reference, readme, examples] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid rolls back a failed update through hasPrefix and hasSuffix rules and names every in allSatisfy errors",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid checks an image name and readings with the Swift names hasPrefix hasSuffix and allSatisfy",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Swift method names keep a release gate live",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Swift method names keep every order's express and shipping state live",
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
        .split_once("### Implicit targets in class-level conditionals\n\n```\n")
        .expect("the language reference documents implicit targets");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert!(reference.contains("[NUC 188](nuc-0188.md)"));
    assert_eq!(case.expected.as_deref(), Some("[\"gray\",12]"));
}

#[test]
fn every_assignment_form_builds_the_tree_of_its_written_out_spelling() {
    let mut forms: Vec<(String, String)> = [
        (".solid = true", "$Tile.solid = true"),
        (".color is gray", "$Tile.color is gray"),
        (".count is 3", "$Tile.count is 3"),
        (".open is not true", "$Tile.open is not true"),
        (".pair is [a, b]", "$Tile.pair is [a, b]"),
        (".snap := .size", "$Tile.snap := $Tile.size"),
        (".color ??:= \"gray\"", "$Tile.color ??:= \"gray\""),
        (".ready &&:= .size > 1", "$Tile.ready &&:= $Tile.size > 1"),
        (".inner.flag = true", "$Tile.inner.flag = true"),
        (".inner.flag = .k", "$Tile.inner.flag = $Tile.inner.k"),
        (".x@first = 1", "$Tile.x@first = 1"),
        (".xs[0] = 5", "$Tile.xs[0] = 5"),
        (".self = 1", "$Tile.self = 1"),
        (".class = 1", "$Tile.class = 1"),
        (".if is yes", "$Tile.if is yes"),
        (".value = 1", "$Tile.value = 1"),
        (". gap = 1", "$Tile. gap = 1"),
    ]
    .iter()
    .map(|(implicit, written)| (implicit.to_string(), written.to_string()))
    .collect();
    for operator in VALUE_OPERATORS {
        forms.push((
            format!(".n {operator} .m"),
            format!("$Tile.n {operator} $Tile.m"),
        ));
    }
    for (implicit, written) in forms {
        same_tree(
            &format!("if $Tile.wall:\n    {implicit}"),
            &format!("if $Tile.wall:\n    {written}"),
        );
    }
    assert_eq!(
        generate_all(&statements(
            "if $Tile.wall:\n    .color is gray\n    .cost = .size * 3"
        )),
        generate_all(&statements(
            "if $Tile.wall:\n    $Tile.color is gray\n    $Tile.cost = $Tile.size * 3"
        ))
    );
    assert!(
        generate_all(&statements("if $Tile.wall:\n    .cost = .size * 3"))
            .contains("$Tile.cost=$Tile.size*3")
    );
}

#[test]
fn value_and_compound_assignments_behave_as_their_written_out_spellings() {
    let shift = "$Tile".len();
    for operator in VALUE_OPERATORS {
        let rule = format!("{WALL}    .n {operator} .m");
        let written = format!("{WALL}    $Tile.n {operator} $Tile.m");
        same_tree(&rule, &written);
        behaves_alike(&[
            (TILE, TILE),
            (
                "t = Tile(\"wall\", 2)\nt.n = 4\nt.m = 2",
                "t = Tile(\"wall\", 2)\nt.n = 4\nt.m = 2",
            ),
            (&rule, &written),
            (
                "u = Tile(\"wall\", 3)\nu.m = 3\n[t.n, u.n]",
                "u = Tile(\"wall\", 3)\nu.m = 3\n[t.n, u.n]",
            ),
            ("t.m = 7\n[t.n, u.n]", "t.m = 7\n[t.n, u.n]"),
            ("why t.n", "why t.n"),
            (
                "u.kind = \"floor\"\n[t.n, u.n]",
                "u.kind = \"floor\"\n[t.n, u.n]",
            ),
            (
                &format!("{WALL}    .z {operator} ghost"),
                &format!("{WALL}    $Tile.z {operator} ghost"),
            ),
            ("[t.z, u.z]", "[t.z, u.z]"),
        ]);
        for tail in ["", " (1 +)"] {
            shifted_errors(
                &format!("{WALL}    .n {operator}{tail}"),
                &format!("{WALL}    $Tile.n {operator}{tail}"),
                shift,
            );
        }
    }
}

#[test]
fn the_class_comes_from_the_condition_of_each_clause() {
    for (implicit, written) in [
        (
            "if $T.a:\n    .x = 1\nelse:\n    .y = 2",
            "if $T.a:\n    $T.x = 1\nelse:\n    $T.y = 2",
        ),
        (
            "if $T.a:\n    .x = 1\nelif $U.b:\n    .y = 2\nelse:\n    .z = 3",
            "if $T.a:\n    $T.x = 1\nelif $U.b:\n    $U.y = 2\nelse:\n    $U.z = 3",
        ),
        (
            "if $T.a:\n    .x = 1\nelif b:\n    .y = 2\nelse:\n    .z = 3",
            "if $T.a:\n    $T.x = 1\nelif b:\n    $T.y = 2\nelse:\n    $T.z = 3",
        ),
        (
            "if $T.a:\n    .x = 1\nelse if $U.b:\n    .y = 2\nelse:\n    .z = 3",
            "if $T.a:\n    $T.x = 1\nelse if $U.b:\n    $U.y = 2\nelse:\n    $U.z = 3",
        ),
        (
            "if $T.a:\n    .x = 1\nelse if b:\n    .y = 2\nelse:\n    .z = 3",
            "if $T.a:\n    $T.x = 1\nelse if b:\n    $T.y = 2\nelse:\n    $T.z = 3",
        ),
        (
            "if $T.a\n    .x = 1\nelse $U.b\n    .y = 2\nelse\n    .z = 3",
            "if $T.a\n    $T.x = 1\nelse $U.b\n    $U.y = 2\nelse\n    $U.z = 3",
        ),
        (
            "if $T.a\n    .x = 1\nelse b\n    .y = 2",
            "if $T.a\n    $T.x = 1\nelse b\n    $T.y = 2",
        ),
        ("if $T.a\n    .x = 1", "if $T.a\n    $T.x = 1"),
        (
            "if $T.a: .x = 1; .y is big",
            "if $T.a: $T.x = 1; $T.y is big",
        ),
        (
            "if $T.a:\n    if b:\n        .x = 1\n    .y = 2",
            "if $T.a:\n    if b:\n        $T.x = 1\n    $T.y = 2",
        ),
        (
            "if $T.a:\n    if $U.b:\n        .x = 1\n    else:\n        .w = 0\n    .y = 2",
            "if $T.a:\n    if $U.b:\n        $U.x = 1\n    else:\n        $U.w = 0\n    $T.y = 2",
        ),
        (
            "if $T.a:\n    for v in xs:\n        .x = v",
            "if $T.a:\n    for v in xs:\n        $T.x = v",
        ),
        (
            "if $T.a:\n    for v in xs if v > 1:\n        .x = v",
            "if $T.a:\n    for v in xs if v > 1:\n        $T.x = v",
        ),
        (
            "if $T.a:\n    while n < 3:\n        .x = n\n        n = n + 1",
            "if $T.a:\n    while n < 3:\n        $T.x = n\n        n = n + 1",
        ),
        (
            "if $T.a:\n    repeat 2:\n        .x = 1",
            "if $T.a:\n    repeat 2:\n        $T.x = 1",
        ),
        (
            "if $T.a:\n    try:\n        .x = 1\n    catch:\n        .y = 2\n    finally:\n        .z = 3",
            "if $T.a:\n    try:\n        $T.x = 1\n    catch:\n        $T.y = 2\n    finally:\n        $T.z = 3",
        ),
        (
            "if $T.a:\n    try:\n        .x = 1\n    except:\n        .y = 2",
            "if $T.a:\n    try:\n        $T.x = 1\n    except:\n        $T.y = 2",
        ),
        (
            "if $T.a:\n    defer:\n        .x = 1",
            "if $T.a:\n    defer:\n        $T.x = 1",
        ),
        (
            "if $T.a:\n    suppose t.k = 1:\n        .x = 1",
            "if $T.a:\n    suppose t.k = 1:\n        $T.x = 1",
        ),
        ("if $T.a:\n    { .x = 1 }", "if $T.a:\n    { $T.x = 1 }"),
        ("if any T.a:\n    .x = 1", "if any T.a:\n    $T.x = 1"),
        (
            "if all T.a > 1:\n    .x = 1",
            "if all T.a > 1:\n    $T.x = 1",
        ),
        (
            "if $T.a > $U.b:\n    .x = 1",
            "if $T.a > $U.b:\n    $T.x = 1",
        ),
        (
            "if xs.some(v -> v > $T.a):\n    .x = 1",
            "if xs.some(v -> v > $T.a):\n    $T.x = 1",
        ),
        (
            "if $Ghost.k == 1:\n    .a = 1",
            "if $Ghost.k == 1:\n    $Ghost.a = 1",
        ),
        (
            "if $T.a:\n    def f():\n        if $U.b:\n            .x = 1",
            "if $T.a:\n    def f():\n        if $U.b:\n            $U.x = 1",
        ),
        (
            "def f():\n    if $U.b:\n        .x = 1",
            "def f():\n    if $U.b:\n        $U.x = 1",
        ),
        (
            "if $T.a:\n    .f = function() { if $U.b: .x = 1 }",
            "if $T.a:\n    $T.f = function() { if $U.b: $U.x = 1 }",
        ),
        (
            "if $T.a:\n    .g = () => { if $U.b: .x = 1 }",
            "if $T.a:\n    $T.g = () => { if $U.b: $U.x = 1 }",
        ),
        (
            "if $T.a:\r\n\t.x = 1 # set\r\n\t# note\r\n\t.y is 2",
            "if $T.a:\r\n\t$T.x = 1 # set\r\n\t# note\r\n\t$T.y is 2",
        ),
    ] {
        same_tree(implicit, written);
    }
    assert_eq!(
        parse_expression("function() { if $T.a: .x = 1 }").unwrap(),
        parse_expression("function() { if $T.a: $T.x = 1 }").unwrap()
    );
}

#[test]
fn the_class_stops_at_function_bodies_class_bodies_and_unclassed_conditions() {
    for (source, line, column) in [
        (".a = 1", 1, 2),
        ("x = 1\nif x > 0:\n    .a = 1", 3, 6),
        ("if $T.a:\n    def f():\n        .x = 1", 3, 10),
        ("if $T.a:\n    f = function() { .x = 1 }", 2, 23),
        ("if $T.a:\n    f = () => { .x = 1 }", 2, 18),
        ("if $T.a:\n    o = {m: function() { .x = 1 }}", 2, 27),
        ("if $T.a:\n    class U:\n        .x = 1", 3, 10),
        ("class U:\n    if $T.a:\n        .x = 1", 3, 10),
        (
            "class T(k):\n    this.k = k\n    def m():\n        if $T.k == 1:\n            .flag = true",
            5,
            14,
        ),
        ("x = 1\nif x > 0:\n    .a = 1\nelif $T.k:\n    .b = 2", 3, 6),
        ("if $T.a:\n    .a = 1\n.b = 2", 3, 2),
    ] {
        assert_eq!(
            syntax_error(source),
            ("Unexpected '.'".to_string(), Position::new(line, column)),
            "{source}"
        );
    }
}

#[test]
fn values_read_the_class_as_the_written_out_value_reads_its_receiver() {
    for (implicit, written) in [
        (
            ".area = .width * .height",
            "$Object.area = $Object.width * $Object.height",
        ),
        (
            ".height is 1 + .volume - .width",
            "$Object.height is 1 + $Object.volume - $Object.width",
        ),
        (".x is .x@first - 1", "$Object.x is $Object.x@first - 1"),
        (
            ".width is min of [.volume, canvas_width]",
            "$Object.width is min of [$Object.volume, canvas_width]",
        ),
        (
            ".o is 90 if .height is 1 and .width > 1 else 0",
            "$Object.o is 90 if $Object.height is 1 and $Object.width > 1 else 0",
        ),
        (".tag = `${.kind}`", "$Object.tag = `${$Object.kind}`"),
        (
            ".f = (v) -> v + .size",
            "$Object.f = (v) -> v + $Object.size",
        ),
        (".p = (q.r = .a)", "$Object.p = (q.r = q.a)"),
        (".inner.flag = .k", "$Object.inner.flag = $Object.inner.k"),
        (".b is .a", "$Object.b is $Object.a"),
        (
            ".f is function() { if $U.b: .y = .z }",
            "$Object.f is function() { if $U.b: $U.y = $U.z }",
        ),
    ] {
        same_tree(
            &format!("if $Object.k:\n    {implicit}"),
            &format!("if $Object.k:\n    {written}"),
        );
    }
}

#[test]
fn written_out_is_targets_keep_their_readings_in_class_level_suites() {
    for (source, juxtaposed) in [
        (
            "if $Obj.k:\n    $Obj.h is .h * 2",
            "if $Obj.k:\n    $Obj.h\n    is.h * 2",
        ),
        (
            "if $Obj.k:\n    .a = 1\n    $Obj.h is .h * 2",
            "if $Obj.k:\n    $Obj.a = 1\n    $Obj.h\n    is.h * 2",
        ),
    ] {
        assert_eq!(statements(source), statements(juxtaposed), "{source}");
    }
    assert_eq!(
        syntax_error("if $Obj.k:\n    $Obj.d is 2 * .h"),
        ("Unexpected '.'".to_string(), Position::new(2, 20))
    );
    assert_eq!(
        ran(&format!(
            "{TILE}{WALL}    $Tile.size is .size * 2\nTile(\"wall\", 3).size"
        )),
        failed(ErrorKind::Reference, "is is not defined", 6, 1)
    );
    same_tree(
        "if $Obj.k:\n    o.f is function() { if $U.b: .y = 1 }",
        "if $Obj.k:\n    o.f is function() { if $U.b: $U.y = 1 }",
    );
    shifted_errors(
        "if $Obj.k:\n    o.f is function() { if $U.b: .y = .z }",
        "if $Obj.k:\n    o.f is function() { if $U.b: $U.y = .z }",
        "$U".len(),
    );
}

#[test]
fn kept_readings_keep_their_accepted_errors() {
    for (source, message, line, column) in [
        (".a = 1".to_string(), "Unexpected '.'", 1, 2),
        ("o = {a: 1}\no.p = .a\n.b".to_string(), "Unexpected '.'", 3, 2),
        ("if .a: x = 1".to_string(), "Unexpected '.'", 1, 5),
        ("o = {a: 1}\no.p = (.a = 1)".to_string(), "Unexpected '.'", 2, 9),
        (
            "class R(this.w):\n    def f():\n        .w = 9".to_string(),
            "Unexpected '.'",
            3,
            10,
        ),
        (
            "class R(this.w):\n    def f():\n        .xs.push(1)".to_string(),
            "Unexpected '.'",
            3,
            10,
        ),
        ("x = 1\nif x > 0:\n    .a = 1".to_string(), "Unexpected '.'", 3, 6),
        (format!("{TILE}{WALL}    .size"), "Unexpected '.'", 5, 6),
        (format!("{TILE}{WALL}    delete .size"), "Unexpected '.'", 5, 13),
        (format!("{TILE}{WALL}    throw .size"), "Unexpected '.'", 5, 12),
        (format!("{TILE}{WALL}    .a, .b = [1, 2]"), "Unexpected '.'", 5, 6),
        (
            format!("{TILE}if $Tile.kind == \"wall\" and .size > 2:\n    .solid = true"),
            "Unexpected '.'",
            4,
            30,
        ),
        ("$Obj.d is 2 * .h".to_string(), "Unexpected '.'", 1, 16),
        (format!("{TILE}{WALL}    .\nTile(\"wall\", 3)"), "Unexpected '.'", 5, 5),
        (format!("{TILE}{WALL}    ."), "Unexpected '.'", 5, 6),
        (format!("{TILE}{WALL}    ..a = 1"), "Unexpected '.'", 5, 6),
        (format!("{TILE}{WALL}    x = .size"), "Unexpected '.'", 5, 10),
        (
            format!("{TILE}x = 1\nif x > 0:\n    .a = 1\nelif $Tile.kind == \"wall\":\n    .b = 2"),
            "Unexpected '.'",
            6,
            6,
        ),
        (
            "class T(k):\n    this.k = k\n    def m():\n        if $T.k == 1:\n            .flag = true"
                .to_string(),
            "Unexpected '.'",
            5,
            14,
        ),
        ("while .a: x".to_string(), "Unexpected ':'", 1, 11),
        (
            "o = {a: 1, f: function() { .a }}".to_string(),
            "Unexpected '.'",
            1,
            29,
        ),
        ("def f() => .a".to_string(), "Unexpected '.'", 1, 13),
        ("x = .a".to_string(), "Unexpected '.'", 1, 6),
    ] {
        assert_eq!(
            syntax_error(&source),
            (message.to_string(), Position::new(line, column)),
            "{source}"
        );
    }
    assert!(parse_expression(".a = 1").is_err());
    assert!(parse_expression("x = .a").is_err());
}

#[test]
fn errors_after_an_implicit_target_move_further_into_the_source() {
    for (line_source, message, line, column) in [
        ("    .p = (.q = 1)", "Unexpected '.'", 5, 12),
        (
            "    .items = []\n    .items.push(1)",
            "Unexpected '.'",
            6,
            6,
        ),
        (
            "    .total = suppose .size = 9: .size * 2",
            "Unexpected ':'",
            5,
            33,
        ),
        ("    .a = 1\n.b = 2", "Unexpected '.'", 6, 2),
        ("    .a = 1\n  .b = 2", "Unexpected '.'", 6, 4),
    ] {
        assert_eq!(
            syntax_error(&format!("{TILE}{WALL}{line_source}")),
            (message.to_string(), Position::new(line, column)),
            "{line_source}"
        );
    }
    for (line_source, column) in [
        ("    .a = 1\n    if x ??:= 1:\n        pass", 15),
        ("    .a = 1\n    if x &&:= 1:\n        pass", 15),
        ("    .a = 1\n    return x ??:= 1", 19),
    ] {
        let source = format!("{TILE}{WALL}{line_source}");
        assert_eq!(
            syntax_error(&source),
            ("Unexpected ':='".to_string(), Position::new(6, column)),
            "{line_source}"
        );
        assert_eq!(
            shifted_errors(&source, &written_out(&source, "Tile"), 0),
            "Unexpected ':='"
        );
    }
    assert_eq!(
        syntax_error(&format!("{TILE}{WALL}    $Tile.p = (.q = 1)")),
        ("Unexpected '.'".to_string(), Position::new(5, 17))
    );
    assert_eq!(
        syntax_error(&format!(
            "{TILE}{WALL}    $Tile.total = suppose .size = 9: .size * 2"
        )),
        ("Unexpected ':'".to_string(), Position::new(5, 38))
    );
    let every = syntax_error(&format!("{TILE}if every Tile.size > 2:\n    .big = true"));
    assert_eq!(
        every,
        (
            "Use all instead of every inside if".to_string(),
            Position::new(4, 4)
        )
    );
    assert_eq!(
        every,
        syntax_error(&format!(
            "{TILE}if every Tile.size > 2:\n    $Tile.big = true"
        ))
    );
}

#[test]
fn run_time_errors_are_those_of_the_written_out_spellings() {
    for (implicit, written, expected) in [
        (
            "    .x@first = 1",
            "    $Tile.x@first = 1",
            failed(ErrorKind::Type, "State versions are read-only", 6, 1),
        ),
        (
            "    .xs = [1, 2]\n    .xs[0] = 5",
            "    $Tile.xs = [1, 2]\n    $Tile.xs[0] = 5",
            failed(ErrorKind::Syntax, "Cannot assign to $Tile.xs[0]", 7, 1),
        ),
        (
            "    .value = 1",
            "    $Tile.value = 1",
            failed(ErrorKind::Type, "Cannot use 'value' as a property", 6, 1),
        ),
        (
            "    .5 = 1",
            "    .5 = 1",
            failed(ErrorKind::Syntax, "Cannot assign to 0.5", 6, 1),
        ),
    ] {
        let tail = if implicit.contains(".xs") {
            "\nTile(\"wall\", 3).xs"
        } else {
            "\nTile(\"wall\", 3)"
        };
        let read = ran(&format!("{TILE}{WALL}{implicit}{tail}"));
        assert_eq!(
            read,
            ran(&format!("{TILE}{WALL}{written}{tail}")),
            "{implicit}"
        );
        assert_eq!(read, expected, "{implicit}");
    }
    assert_eq!(
        ran("if $Ghost.k == 1:\n    .a = 1"),
        ran("if $Ghost.k == 1:\n    $Ghost.a = 1")
    );
    assert_eq!(
        ran("if $Ghost.k == 1:\n    .a = 1"),
        failed(ErrorKind::Reference, "Ghost is not defined", 1, 1)
    );
}

#[test]
fn every_parse_run_reads_implicit_targets_as_written_out_targets() {
    for (implicit, written) in [
        (
            "if $T.k:\n    .ok = (.n is 3)",
            "if $T.k:\n    $T.ok = ($T.n is 3)",
        ),
        (
            "if $T.k:\n    .xs = [v * 2 for v in .ys]",
            "if $T.k:\n    $T.xs = [v * 2 for v in $T.ys]",
        ),
        (
            "if $T.k:\n    .ys = .xs.map(* 2)",
            "if $T.k:\n    $T.ys = $T.xs.map(* 2)",
        ),
        (
            "class P:\n    def m(self):\n        return 1\nif $P.k:\n    .v = 2",
            "class P:\n    def m(self):\n        return 1\nif $P.k:\n    $P.v = 2",
        ),
        (
            "if $T.k:\n    .xs = [1\n    2]",
            "if $T.k:\n    $T.xs = [1\n    2]",
        ),
        (
            "if $T.k:\n    .span = .low..<.high",
            "if $T.k:\n    $T.span = $T.low..<$T.high",
        ),
        (
            "if $T.k:\n    .r = {width 3, bias 1 + .k}",
            "if $T.k:\n    $T.r = {width 3, bias 1 + $T.k}",
        ),
        (
            "if $T.k:\n    .w = (.n |> why |> isolated).length",
            "if $T.k:\n    $T.w = ($T.n |> why |> isolated).length",
        ),
        (
            "if $T.k:\n    .pair = exactly 2 v in .xs: v > 1",
            "if $T.k:\n    $T.pair = exactly 2 v in $T.xs: v > 1",
        ),
        (
            "if $T.k:\n    .chain = .parent+",
            "if $T.k:\n    $T.chain = $T.parent+",
        ),
        (
            "if $T.k:\n    .cell = .grid[1, 2]",
            "if $T.k:\n    $T.cell = $T.grid[1, 2]",
        ),
        (
            "if $T.k:\n    .f = ([a, b]) => a + b + .n",
            "if $T.k:\n    $T.f = ([a, b]) => a + b + $T.n",
        ),
        (
            "f = () => false\nif $C.k:\n    while f() is suppose:\n        .a = 1",
            "f = () => false\nif $C.k:\n    while f() is suppose:\n        $C.a = 1",
        ),
        (
            "s = `${(() => { if $C.k: .x = 1 })()}`",
            "s = `${(() => { if $C.k: $C.x = 1 })()}`",
        ),
        (
            "s = f\"{(() => { if $C.k: .x = 1 })()}\"",
            "s = f\"{(() => { if $C.k: $C.x = 1 })()}\"",
        ),
        (
            "s = \"${(() => { if $C.k: .x = 1 })()}\"",
            "s = \"${(() => { if $C.k: $C.x = 1 })()}\"",
        ),
        (
            "if $C.k:\n    .label = \"{{.x}}-tile\"\n    .y = .x",
            "if $C.k:\n    $C.label = \"{{.x}}-tile\"\n    $C.y = .x",
        ),
    ] {
        same_tree(implicit, written);
    }
    behaves_alike(&[
        ("class C\nc = C(k=true)", "class C\nc = C(k=true)"),
        (
            "f = () => false\nif $C.k:\n    while f() is suppose:\n        .a = 1",
            "f = () => false\nif $C.k:\n    while f() is suppose:\n        $C.a = 1",
        ),
        (
            "s = `${(() => { if $C.k: .x = 1 })()}`\n[s, c.x]",
            "s = `${(() => { if $C.k: $C.x = 1 })()}`\n[s, c.x]",
        ),
    ]);
}

#[test]
fn mustache_groups_keep_their_text_and_read_dots_as_the_receiver_pass_reads_them() {
    for (source, expected) in [
        (
            "class C\ns = \"{{(function() { if $C.k: .x = 1 })}}\"\ns",
            "\"{{(function() { if class C.k: .x = 1 })}}\"",
        ),
        (
            "class C\ns = \"{{(() => { if $C.k: .x = 1 })}}\"\ns",
            "\"{{(() => { if class C.k: .x = 1 })}}\"",
        ),
        (
            "class C\ns = \"{{(function() { if $C.k: $C.x = 1 })}}\"\ns",
            "\"[function]\"",
        ),
        ("o = {a: 1}\ns = \"{{(o.p = .a)}}\"\ns", "\"1\""),
        (
            "class C\nc = C(k=true, x=4)\nif $C.k:\n    $C.label = \"{{.x}}-tile\"\nc.label",
            "\"{{.x}}-tile\"",
        ),
        (
            "class C\nc = C(k=true, x=4)\nif $C.k:\n    .label = \"{{.x}}-tile\"\nc.label",
            "\"4-tile\"",
        ),
        (
            "class C\nc = C(k=true, x=4)\nif $C.k:\n    $C.label = \"{{.x}}-tile\"\n    $C.y = .x\nc.label",
            "\"4-tile\"",
        ),
    ] {
        assert_eq!(ran(source), Ok(expected.to_string()), "{source}");
    }
    assert_eq!(
        ran("o = {a: 1}\no.q = .a\ns = \"{{(function() { if $C.k: .x = 1 })}}\"\ns"),
        failed(ErrorKind::Reference, "C is not defined", 3, 1)
    );
}

#[test]
fn the_u_programs_keep_their_accepted_readings() {
    let pinned: [(&str, Outcome); 25] = [
        (".a = 1", failed(ErrorKind::Syntax, "Unexpected '.'", 1, 2)),
        (
            "o = {a: 1}\no.p = .a\n.b",
            failed(ErrorKind::Syntax, "Unexpected '.'", 3, 2),
        ),
        (
            "if .a: x = 1",
            failed(ErrorKind::Syntax, "Unexpected '.'", 1, 5),
        ),
        (
            "o = {a: 1}\no.p = (.a = 1)",
            failed(ErrorKind::Syntax, "Unexpected '.'", 2, 9),
        ),
        (
            "class R(this.w):\n    def f():\n        .w = 9\nR(1).f()",
            failed(ErrorKind::Syntax, "Unexpected '.'", 3, 10),
        ),
        (
            "class Obj(h):\n    this.h = h\nb = Obj(2)\n$Obj.h is .h * 2",
            failed(ErrorKind::Reference, "is is not defined", 4, 8),
        ),
        (
            "$Obj.d is 2 * .h",
            failed(ErrorKind::Syntax, "Unexpected '.'", 1, 16),
        ),
        (
            "class Tile(kind, size):\n    this.kind = kind\n    this.size = size\nif $Tile.kind == \"wall\":\n    $Tile.size is .size * 2\nTile(\"wall\", 3).size",
            failed(ErrorKind::Reference, "is is not defined", 6, 1),
        ),
        (
            "class Tile(kind, size):\n    this.kind = kind\n    this.size = size\nif every Tile.size > 2:\n    $Tile.big = true\nTile(\"a\", 3).big",
            failed(
                ErrorKind::Syntax,
                "Use all instead of every inside if",
                4,
                4,
            ),
        ),
        (
            "class Tile(kind, size):\n    this.kind = kind\n    this.size = size\nif $Tile.kind == \"wall\":\n    $Tile.cost = .size * 3\nTile(\"wall\", 3).cost",
            Ok("9.0".to_string()),
        ),
        ("o = {a: 1}\no.p = [o.a\n.a]\no.p", Ok("[null]".to_string())),
        (
            "class P(a):\n    this.a = a\n    this.b is .a\nP(1).b",
            failed(ErrorKind::Reference, "is is not defined", 4, 1),
        ),
        (
            "while .a: x",
            failed(ErrorKind::Syntax, "Unexpected ':'", 1, 11),
        ),
        (
            "class Tile(kind, size):\n    this.kind = kind\n    this.size = size\nif $Tile.kind == \"wall\": x = 1\nx",
            failed(ErrorKind::Reference, "x is not defined", 5, 1),
        ),
        (
            "o = {a: 1, f: function() { .a }}",
            failed(ErrorKind::Syntax, "Unexpected '.'", 1, 29),
        ),
        (
            "def f() => .a",
            failed(ErrorKind::Syntax, "Unexpected '.'", 1, 13),
        ),
        ("x = .a", failed(ErrorKind::Syntax, "Unexpected '.'", 1, 6)),
        ("o = {}\no.p = .5\no.p", Ok("0.5".to_string())),
        (
            "class Tile(kind, size):\n    this.kind = kind\n    this.size = size\nif $Tile.size > 1:\n    $Tile.big = true\nelse:\n    $Tile.big = false\n[Tile(\"a\", 2).big, Tile(\"b\", 1).big]",
            Ok("[true,false]".to_string()),
        ),
        (
            "class R(this.w):\n    def f():\n        .xs.push(1)\nR(1).f()",
            failed(ErrorKind::Syntax, "Unexpected '.'", 3, 10),
        ),
        (
            "class R(this.w):\n    def f():\n        return this.w\n    .w\nR(1).f()",
            failed(ErrorKind::Syntax, "Unexpected '.'", 4, 6),
        ),
        (
            "class Tile(kind, size):\n    this.kind = kind\n    this.size = size\nif $Tile.kind == \"wall\":\n    $Tile.t = `${.size}`\nTile(\"wall\", 3).t",
            Ok("\"3\"".to_string()),
        ),
        ("x = 1\nif x > 0:\n    y = 2\ny", Ok("2.0".to_string())),
        (
            "class Tile(kind, size):\n    this.kind = kind\n    this.size = size\n$Tile.area = .size * .size\nTile(\"a\", 3).area",
            Ok("9.0".to_string()),
        ),
        (
            "o = {a: 2}\no.p = .a * 2\nxs = [1]\nxs\n.length",
            failed(ErrorKind::Syntax, "Unexpected '.'", 5, 2),
        ),
    ];
    for (source, expected) in pinned {
        assert_eq!(ran(source), expected, "{source}");
    }
}

#[test]
fn implicit_targets_render_explain_depend_update_and_roll_back_as_written_out() {
    let rollback =
        "try:\n    t.size = 7\n    throw [t.size, t.cost, t.tag]\ncatch error:\n    error";
    let steps = [
        ("class Tile", "class Tile"),
        ("t = Tile(wall=true, size=2)", "t = Tile(wall=true, size=2)"),
        (
            "if $Tile.wall:\n    .color is gray\n    .cost = .size * 3\n    .start is .size@first\n    .tag = `${.color}-${.size}`\n    .more is .cost + 1",
            "if $Tile.wall:\n    $Tile.color is gray\n    $Tile.cost = $Tile.size * 3\n    $Tile.start is $Tile.size@first\n    $Tile.tag = `${$Tile.color}-${$Tile.size}`\n    $Tile.more is $Tile.cost + 1",
        ),
        (
            "u = Tile(size=4)\n[t.color, t.cost, t.start, t.tag, u.color]",
            "u = Tile(size=4)\n[t.color, t.cost, t.start, t.tag, u.color]",
        ),
        (
            "u.wall = true\nt.size = 5\n[t.cost, t.start, t.tag, t.more, u.cost, u.tag]",
            "u.wall = true\nt.size = 5\n[t.cost, t.start, t.tag, t.more, u.cost, u.tag]",
        ),
        ("(why t.cost)[0].rule", "(why t.cost)[0].rule"),
        ("why t.more", "why t.more"),
        (
            "(affects t.size).map(step -> step.node)",
            "(affects t.size).map(step -> step.node)",
        ),
        (
            "snapshot = t.cost.value\nt.size = 1\n[snapshot, t.cost]",
            "snapshot = t.cost.value\nt.size = 1\n[snapshot, t.cost]",
        ),
        ("suppose t.size = 10: t.cost", "suppose t.size = 10: t.cost"),
        ("[t.size, t.cost]", "[t.size, t.cost]"),
        (rollback, rollback),
        ("[t.size, t.cost, t.tag]", "[t.size, t.cost, t.tag]"),
        (
            "if $Tile.cost > 10:\n    .big is yes\nelse:\n    .big is no",
            "if $Tile.cost > 10:\n    $Tile.big is yes\nelse:\n    $Tile.big is no",
        ),
        ("t.size = 4\n[t.big, u.big]", "t.size = 4\n[t.big, u.big]"),
        (
            "t.wall = false\n[t.color, t.big]",
            "t.wall = false\n[t.color, t.big]",
        ),
    ];
    let outcomes = behaves_alike(&steps);
    let thrown = steps
        .iter()
        .position(|(implicit, _)| *implicit == rollback)
        .unwrap();
    assert_eq!(outcomes[thrown], Ok("[7.0,21.0,\"gray-7\"]".to_string()));
    assert_eq!(outcomes[thrown + 1], Ok("[1.0,3.0,\"gray-1\"]".to_string()));
}

#[test]
fn every_implicit_target_parses_once_up_to_the_statement_nesting_limit() {
    let nested = |depth: usize, target: &str| {
        let mut source = String::new();
        for level in 0..depth {
            let indentation = "    ".repeat(level);
            source.push_str(&format!(
                "{indentation}if $T.k{level}:\n{indentation}    {target}.a{level} = {level}\n"
            ));
        }
        source
    };
    let deepest = |target: &str| {
        let started = Instant::now();
        for depth in 1..200 {
            let level = Instant::now();
            let checked = Runtime::check(&nested(depth, target));
            assert!(
                level.elapsed() < Duration::from_secs(2),
                "{target} at depth {depth}"
            );
            if let Err(error) = checked {
                assert!(
                    matches!(
                        error.message().as_str(),
                        "Expressions are nested too deeply" | "Statements are nested too deeply"
                    ),
                    "{target} at depth {depth}: {error}"
                );
                assert!(started.elapsed() < Duration::from_secs(20), "{target}");
                return (depth, error.message(), error.position());
            }
        }
        panic!("{target} never reaches the nesting limit")
    };
    let (limit, message, position) = deepest("");
    assert!(limit > 10, "{limit}");
    let (written_limit, written_message, written_position) = deepest("$T");
    assert_eq!((limit, message), (written_limit, written_message));
    assert_eq!(
        position.map(|position| position.line),
        written_position.map(|position| position.line)
    );
    same_tree(&nested(limit - 1, ""), &nested(limit - 1, "$T"));
}

#[test]
fn header_probes_read_no_receivers_in_implicit_target_values() {
    let head = "f = () => false\nif $C.k:\n    while f() is suppose:\n        ";
    let looped = "f = () => false\nif $C.k:\n    while (f() is suppose):\n        ";
    for (implicit, written) in [(".a is .b", "$C.a is $C.b"), (".a = .b", "$C.a = $C.b")] {
        assert_eq!(
            statements(&format!("{head}{implicit}")),
            statements(&format!("{looped}{written}")),
            "{implicit}"
        );
        assert_ne!(
            statements(&format!("{head}{written}")),
            statements(&format!("{looped}{written}")),
            "{written}"
        );
    }
    assert_eq!(
        statements(&format!("{head}$C.a = .b")),
        statements(&format!("{looped}$C.a = $C.b"))
    );
    same_tree(&format!("{head}.a is 1"), &format!("{head}$C.a is 1"));
}

#[test]
fn implicit_target_chains_count_as_their_written_out_chains() {
    let links = ".a".repeat(126);
    let shapes = [
        ("if $T.k:\n    ", ""),
        ("o = {}\no.f = function() { if $T.k: ", " }"),
        ("if $T.k:\n    .z is ", ""),
    ];
    for (head, tail) in shapes {
        let target = if head.ends_with("is ") { "" } else { " = 1" };
        let written_head = head.replace(" .z", " $T.z");
        same_tree(
            &format!("{head}.p{links}{target}{tail}"),
            &format!("{written_head}$T.p{links}{target}{tail}"),
        );
        let shift = if head.contains(".z") { 4 } else { 2 };
        let message = shifted_errors(
            &format!("{head}.p{links}.a{target}{tail}"),
            &format!("{written_head}$T.p{links}.a{target}{tail}"),
            shift,
        );
        assert_eq!(message, "Expression has too many parts", "{head}");
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "nucleoid-implicit-targets-{label}-{}.nuc",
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
fn files_and_repl_sessions_run_implicit_targets_as_their_written_out_spellings() {
    let program = "class Tile\nt = Tile(wall=true, size=2)\nif $Tile.wall:\n    .color is gray\n    .cost = .size * 3\nt.size = 5\n[t.color, t.cost]";
    let written = "class Tile\nt = Tile(wall=true, size=2)\nif $Tile.wall:\n    $Tile.color is gray\n    $Tile.cost = $Tile.size * 3\nt.size = 5\n[t.color, t.cost]";
    let file = SourceFile::new("file");
    for newline in ["\n", "\r\n"] {
        for options in [&[][..], &["--json"][..], &["--graph"][..]] {
            let read = file.run(&program.replace('\n', newline), options);
            assert!(read.status.success(), "{read:?}");
            assert!(read.stderr.is_empty(), "{read:?}");
            let spelled = file.run(&written.replace('\n', newline), options);
            assert_eq!(read.stdout, spelled.stdout, "{options:?} {newline:?}");
        }
    }
    assert_eq!(
        String::from_utf8(file.run(program, &["--json"]).stdout).unwrap(),
        "[\"gray\",15.0]\n"
    );
    let failed = file.run("x = 1\nif x > 0:\n    .a = 1", &[]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "SyntaxError: Unexpected '.' (line 3, column 6)\n"
    );
    let session = "class Tile\nt = Tile(wall=true, size=2)\nif $Tile.wall:\n    .color is gray\n    .cost = .size * 3\n\n[t.color, t.cost]\nt.size = 5\nt.cost\nif true:\n    .x = 1\n\n.clear\nclass Box\nif $Box.open: .lid is up; .size = 2\nb = Box(open=true)\n[b.lid, b.size]\n.exit\n";
    let spelled = "class Tile\nt = Tile(wall=true, size=2)\nif $Tile.wall:\n    $Tile.color is gray\n    $Tile.cost = $Tile.size * 3\n\n[t.color, t.cost]\nt.size = 5\nt.cost\nif true:\n    .x = 1\n\n.clear\nclass Box\nif $Box.open: $Box.lid is up; $Box.size = 2\nb = Box(open=true)\n[b.lid, b.size]\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let read = repl(&session.replace('\n', newline), options);
            let written = repl(&spelled.replace('\n', newline), options);
            assert!(read.status.success(), "{read:?}");
            assert_eq!(read.stdout, written.stdout, "{options:?} {newline:?}");
            assert_eq!(read.stderr, written.stderr, "{options:?} {newline:?}");
            let stdout = String::from_utf8(read.stdout).unwrap();
            assert!(stdout.contains("gray"), "{stdout}");
            assert!(stdout.contains("15"), "{stdout}");
            assert!(stdout.contains("up"), "{stdout}");
            assert_eq!(
                String::from_utf8(read.stderr).unwrap(),
                "SyntaxError: Unexpected '.' (line 2, column 6)\n"
            );
        }
    }
}

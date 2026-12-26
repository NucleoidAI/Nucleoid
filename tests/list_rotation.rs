mod common;

use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid rotates a list a live number of places with rotateLeft",
    "Nucleoid rotates the instances of a class in population order with rotateLeft",
    "Nucleoid applies rotateLeft in a class level rule and rolls back a receiver that is not a list",
];
const REFERENCE_TITLE: &str =
    "Nucleoid shifts every row of a grid a live number of places with rotateLeft";
const README_TITLE: &str = "RotateLeft keeps the order of play from the current player live";
const EXAMPLES_TITLE: &str = "RotateRight reads a ring of sensors from a chosen start";
const NAMES: [&str; 2] = ["rotateLeft", "rotateRight"];

const COUNTERPARTS: [(&str, &str, &str); 6] = [
    (
        SPEC_TITLES[0],
        "ring.rotateLeft(turn)",
        "ring[turn % ring.length:].concat(ring[:turn % ring.length])",
    ),
    (
        SPEC_TITLES[1],
        "Player.rotateLeft(offset)",
        "Player[offset % Player.length:].concat(Player[:offset % Player.length])",
    ),
    (
        SPEC_TITLES[2],
        "$Shift.days.rotateLeft($Shift.offset)",
        "$Shift.days[.offset % .days.length:].concat($Shift.days[:.offset % .days.length])",
    ),
    (
        REFERENCE_TITLE,
        "row.rotateLeft(shift)",
        "row[shift % row.length:].concat(row[:shift % row.length])",
    ),
    (
        README_TITLE,
        "players.rotateLeft(turn)",
        "players[turn % players.length:].concat(players[:turn % players.length])",
    ),
    (
        EXAMPLES_TITLE,
        "readings = Sensor.rotateRight(start).map(s -> s.level)",
        "cut = -start % Sensor.length\nreadings = Sensor[cut:].concat(Sensor[:cut]).map(.level)",
    ),
];

const TOKENS: [(&str, usize, usize); 6] = [
    (SPEC_TITLES[0], 84, 100),
    (SPEC_TITLES[1], 68, 84),
    (SPEC_TITLES[2], 123, 143),
    (REFERENCE_TITLE, 70, 86),
    (README_TITLE, 47, 63),
    (EXAMPLES_TITLE, 66, 80),
];

const ITEMS: [&str; 16] = [
    "0",
    "1",
    "-2.5",
    "0 / 0",
    "null",
    "true",
    "false",
    "\"\"",
    "\"x\"",
    "\"0\"",
    "[]",
    "[0]",
    "{}",
    "{a: 1}",
    "o.missing",
    "Date(7)",
];

const COUNTS: [&str; 20] = [
    "0",
    "-0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "7",
    "-1",
    "-2",
    "-3",
    "-4",
    "-5",
    "-7",
    "1e15",
    "-1e15",
    "1e20",
    "-1e20",
    "9007199254740993",
    "-9007199254740993",
];

const INVALID_COUNTS: [&str; 16] = [
    "1.5",
    "-0.5",
    "0 / 0",
    "1 / 0",
    "-1 / 0",
    "\"1\"",
    "\"\"",
    "true",
    "null",
    "[1]",
    "{}",
    "o.missing",
    "C",
    "C()",
    "Date(0)",
    "x -> x",
];

const NEAR_MISSES: [&str; 10] = [
    "rotate",
    "rotated",
    "rotateleft",
    "RotateLeft",
    "rotate_left",
    "rotate_right",
    "rotateBy",
    "roll",
    "rotl",
    "shiftLeft",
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

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn rotate_calls(source: &str) -> usize {
    let written = format!("{:?}", tree(source));
    NAMES
        .iter()
        .map(|name| {
            written
                .matches(&format!("property: \"{name}\" }}, arguments: "))
                .count()
        })
        .sum()
}

fn declares_rotate_member(source: &str) -> bool {
    let written = format!("{:?}", tree(source));
    NAMES.iter().any(|name| {
        written.contains(&format!("name: Some(\"{name}\")"))
            || written.contains(&format!("(\"{name}\", "))
            || written.contains(&format!("property: \"{name}\" }}, value: "))
    })
}

fn calls_rotate(source: &str) -> bool {
    rotate_calls(source) > 0 && !declares_rotate_member(source)
}

fn counterpart(title: &str, source: &str) -> String {
    let mut spelled = source.to_string();
    for (owner, written, accepted) in COUNTERPARTS {
        if owner == title {
            assert_eq!(spelled.matches(written).count(), 1, "{title}: {written}");
            spelled = spelled.replace(written, accepted);
        }
    }
    spelled
}

fn tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap()
        .into_iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn program(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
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

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => {
            let json = runtime.serialize_json(&value).unwrap();
            Ok(integral(serde_json::from_str(&json).unwrap()))
        }
        Err(error) => Err(error.to_string()),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    let json = runtime.serialize_json(&value).unwrap();
    integral(serde_json::from_str(&json).unwrap())
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = Runtime::new()
        .run(source)
        .expect_err(&format!("{source} raises"));
    (error.kind(), error.message(), error.position())
}

#[test]
fn only_the_new_cases_call_rotations_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut calls = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(calls_rotate(&case.source), new, "{}", case.title);
        assert!(!declares_rotate_member(&case.source), "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        calls += rotate_calls(&case.source);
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
    assert_eq!(calls, 6);
    assert_eq!(assertions, 10);
    assert_eq!(cases, 1813);
}

#[test]
fn the_audit_finds_every_rotation_call_and_no_declared_member() {
    for source in [
        "xs.rotateLeft(k)",
        "xs.rotateRight()",
        "Seat.rotateLeft(1)",
        "f(x).rotateRight(2)",
        "$C.xs.rotateLeft($C.k)",
        "[1, 2].rotateRight(-1)",
        "`${xs.rotateLeft(1)} ring`",
        "t = c ? xs.rotateRight(1) : 0",
        "ys.map(y -> y.xs.rotateLeft(1))",
        "xs.rotateLeft.length\nh.rotateRight(1)",
        "xs.rotateLeft(1, 9)",
        "xs.reverse().rotateRight(1)",
    ] {
        assert!(calls_rotate(source), "{source}");
    }
    for source in [
        "xs.reverse()",
        "xs.rotate(1)",
        "xs.rotateLeft",
        "rotateRight(xs)",
        "rotateLeft = xs.length",
        "\"xs.rotateLeft(1)\"",
        "# xs.rotateRight(1)\nx = 1",
        "xs.rotate_left(1)",
        "xs.RotateLeft(1)",
        "class B:\n    def rotateLeft() => 1\nB().rotateLeft()",
        "o = {rotateRight: () => 1}\no.rotateRight()",
        "o = {}\no.rotateLeft = x -> x\no.rotateLeft(2)",
        "def rotateRight(g) => g\nrotateRight([1])",
    ] {
        assert!(!calls_rotate(source), "{source}");
    }
    assert_eq!(
        rotate_calls("[xs.rotateLeft(1), ys.rotateRight(2), z.zip(xs)]"),
        2
    );
    assert_eq!(rotate_calls("xs.rotateLeft(1).rotateRight(2)"), 2);
}

#[test]
fn every_new_case_gives_what_its_accepted_counterpart_gives() {
    let documents = documents();
    let mut rewrites = 0;
    for (title, case_tokens, accepted_tokens) in TOKENS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is in its document"));
        let spelled = counterpart(title, &case.source);
        assert_eq!(rotate_calls(&spelled), 0, "{title}");
        rewrites += rotate_calls(&case.source);
        assert_eq!(
            (tokens(&program(&case.source)), tokens(&program(&spelled))),
            (case_tokens, accepted_tokens),
            "{title}"
        );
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
    assert_eq!(rewrites, 6);
}

#[test]
fn the_new_cases_stand_after_nuc_202_and_before_nuc_206() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid applies most quantifiers in class level rules and rolls back a failed statement",
            "Nucleoid restricts all and any quantifiers to the members a guard admits",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid states that most instances meet a condition with most",
            "Nucleoid restricts a quantifier to the members that pass its guard",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Most quantifiers stop most sensors from running over their limits",
            "Guarded quantifiers stop a locked door from standing open",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Most quantifiers find the party that holds most seats",
            "Guarded quantifiers find the teams whose every starter is fit",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} is in its document"))
        };
        let positions: Vec<usize> = own.iter().map(|title| position(title)).collect();
        assert!(positions.windows(2).all(|pair| pair[0] + 1 == pair[1]));
        assert_eq!(position(previous) + 1, positions[0], "{}", own[0]);
        assert_eq!(positions[positions.len() - 1] + 1, position(following));
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### List and population rotation\n\n```\n")
        .expect("the language reference documents rotateLeft and rotateRight");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[[3,1,2],[4,5],[]]"));
    for line in [
        "items.rotateLeft(k)  Name.rotateRight(k)  live items turned k places towards the front, or the back (NUC 211)",
        "`rotateLeft(count)` and `rotateRight(count)` ([NUC 211](nuc-0211.md)),",
        "[list and population rotation](../nucleoid.spec.md#list-and-population-rotation)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let repetition = reference
        .find("\n### List and population repetition\n")
        .unwrap();
    let rotation = reference
        .find("\n### List and population rotation\n")
        .unwrap();
    let leading = reference
        .find("\n### List and population leading runs\n")
        .unwrap();
    assert!(repetition < rotation && rotation < leading);
    assert!(include_str!("../FEATURES.md").contains("[NUC 211](docs/nuc-0211.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 211](nuc-0211.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (before, contract) = specification
        .split_once("\n## List and population rotation\n")
        .expect("the specification states rotateLeft and rotateRight");
    assert!(before.contains("\n## List and population repetition\n"));
    let (contract, after) = contract.split_once("\n## ").unwrap();
    assert!(after.starts_with("List and population leading runs\n"));
    for title in [SPEC_TITLES[0], SPEC_TITLES[2]] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 211](docs/nuc-0211.md)",
        "`TypeError(\"rotateLeft expects a whole number\")`",
        "`TypeError(\"rotateRight expects a whole number\")`",
        "`xs[k % xs.length:].concat(xs[:k % xs.length])`",
        "`xs[-k % xs.length:].concat(xs[:-k % xs.length])`",
        "`TypeError(\"xs.rotate is not a function\")`",
        "`tests/list_rotation.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

#[test]
fn rotations_agree_with_the_accepted_spelling_for_every_whole_count() {
    let mut checked = 0;
    for length in 0..=4 {
        for start in 0..ITEMS.len() {
            let items: Vec<&str> = (0..length)
                .map(|offset| ITEMS[(start + offset) % ITEMS.len()])
                .collect();
            let list = items.join(", ");
            let quads: Vec<String> = COUNTS
                .iter()
                .map(|count| {
                    format!(
                        "[xs.rotateLeft({count}), xs[({count}) % xs.length:].concat(xs[:({count}) % xs.length]), xs.rotateRight({count}), xs[-({count}) % xs.length:].concat(xs[:-({count}) % xs.length])]"
                    )
                })
                .collect();
            let source = format!("o = {{}}\nxs = [{list}]\n[{}]", quads.join(", "));
            let value = outcome(&source).unwrap_or_else(|error| panic!("{source}: {error}"));
            for quad in value.as_array().unwrap() {
                let quad = quad.as_array().unwrap();
                assert_eq!(quad[0], quad[1], "{source}");
                assert_eq!(quad[2], quad[3], "{source}");
                assert_eq!(quad[0].as_array().unwrap().len(), length, "{source}");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 5 * ITEMS.len() * COUNTS.len());
}

#[test]
fn counts_turn_towards_the_front_or_the_back_modulo_the_length() {
    for (source, expected) in [
        ("[1, 2, 3, 4].rotateLeft(1)", json!([2, 3, 4, 1])),
        ("[1, 2, 3, 4].rotateLeft(-1)", json!([4, 1, 2, 3])),
        ("[1, 2, 3, 4].rotateRight(1)", json!([4, 1, 2, 3])),
        ("[1, 2, 3, 4].rotateRight(-1)", json!([2, 3, 4, 1])),
        ("[1, 2, 3, 4].rotateLeft()", json!([2, 3, 4, 1])),
        ("[1, 2, 3, 4].rotateRight()", json!([4, 1, 2, 3])),
        ("[1, 2, 3, 4].rotateLeft(0)", json!([1, 2, 3, 4])),
        ("[1, 2, 3, 4].rotateRight(-0)", json!([1, 2, 3, 4])),
        ("[1, 2, 3, 4].rotateLeft(4)", json!([1, 2, 3, 4])),
        ("[1, 2, 3, 4].rotateRight(-8)", json!([1, 2, 3, 4])),
        ("[1, 2, 3, 4].rotateLeft(6)", json!([3, 4, 1, 2])),
        ("[1, 2, 3, 4].rotateRight(6)", json!([3, 4, 1, 2])),
        ("[1, 2, 3, 4].rotateRight(7)", json!([2, 3, 4, 1])),
        ("[1, 2, 3].rotateLeft(1e20)", json!([2, 3, 1])),
        ("[1, 2, 3].rotateRight(1e20)", json!([3, 1, 2])),
        ("[1, 2, 3].rotateLeft(-1e20)", json!([3, 1, 2])),
        ("[1, 2, 3].rotateLeft(9007199254740993)", json!([3, 1, 2])),
        ("[1, 2, 3].rotateRight(2.0)", json!([2, 3, 1])),
        ("[[].rotateLeft(), [].rotateRight(-5)]", json!([[], []])),
        ("[7].rotateRight(3)", json!([7])),
        ("[[1], [2, 3]].rotateLeft(1)", json!([[2, 3], [1]])),
        (
            "o = {}\n[o.x, 1, null].rotateLeft(1)",
            json!([1, null, null]),
        ),
        (
            "[1, 2, 3, 4, 5].rotateLeft(2).rotateRight(3)",
            json!([5, 1, 2, 3, 4]),
        ),
        (
            "xs = [1, 2, 3]\nys = xs.rotateLeft(1)\nys.push(4)\n[xs, ys]",
            json!([[1, 2, 3], [2, 3, 1, 4]]),
        ),
        (
            "class C\na = C()\nb = C()\n[C.rotateLeft(1)[0] == b, C.rotateRight(1)[1] == a]",
            json!([true, true]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn a_count_that_is_not_a_whole_number_raises_even_on_an_empty_receiver() {
    for name in NAMES {
        for count in INVALID_COUNTS {
            for receiver in ["[]", "[1, 2]", "C"] {
                let source = format!("class C\no = {{}}\n{receiver}.{name}({count})");
                assert_eq!(
                    failure(&source),
                    (
                        ErrorKind::Type,
                        format!("{name} expects a whole number"),
                        Some(Position::new(3, 1))
                    ),
                    "{source}"
                );
            }
        }
    }
}

#[test]
fn arguments_are_evaluated_once_left_to_right_after_the_receiver_and_ignored() {
    for (source, expected) in [
        (
            "marks = []\nxs = [1, 2, 3]\n[xs.rotateLeft(marks.push(1), marks.push(2)), marks]",
            json!([[2, 3, 1], [1, 2]]),
        ),
        (
            "marks = []\nxs = [1, 2, 3]\n[xs.rotateRight(marks.push(1), marks.push(2)), marks]",
            json!([[3, 1, 2], [1, 2]]),
        ),
        (
            "marks = []\nn = null\nn.rotateLeft(marks.push(1))\nmarks.length",
            json!(0),
        ),
        ("n = null\nn.rotateRight()", json!(null)),
        ("n = null\ntypeof n.rotateLeft(1)", json!("undefined")),
        ("o = {}\no.xs.rotateRight(1)", json!(null)),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    for source in [
        "xs = [1, 2]\nxs.rotateLeft(missing)",
        "xs = []\nxs.rotateRight(1, missing)",
        "class C\nC.rotateLeft(missing)",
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
    assert_eq!(
        failure("marks = []\n[1].rotateRight(1.5, marks.push(1))\nmarks"),
        (
            ErrorKind::Type,
            "rotateRight expects a whole number".to_string(),
            Some(Position::new(2, 1))
        )
    );
}

#[test]
fn declarations_and_class_level_rules_stay_live_and_roll_back() {
    for (source, expected) in [
        (
            "xs = [1, 2, 3]\nk = 1\nt = xs.rotateLeft(k)\nk = 2\nxs.push(4)\nt",
            json!([3, 4, 1, 2]),
        ),
        (
            "xs = [1, 2, 3]\nk = 1\nt = xs.rotateRight(k)\ntry: k = 0.5 catch: 0\n[k, t]",
            json!([1, [3, 1, 2]]),
        ),
        (
            "xs = [1, 2, 3]\nt = xs.rotateLeft(1)\ntry: xs = 4 catch: 0\n[xs, t]",
            json!([[1, 2, 3], [2, 3, 1]]),
        ),
        (
            "class P\na = P(id=1)\nb = P(id=2)\nc = P(id=3)\nt = P.rotateRight(1).map(p -> p.id)\ndelete b\nP(id=4)\nt",
            json!([4, 1, 3]),
        ),
        (
            "class Row\n$Row.view = $Row.cells.rotateLeft($Row.at)\nr = Row(cells=[1, 2, 3], at=1)\nr.at = -1\nr.cells.push(4)\nr.view",
            json!([4, 1, 2, 3]),
        ),
        (
            "class Row\nRow(cells=[1, 2, 3], at=1)\n$Row.view = $Row.cells.rotateRight($Row.at)\nr = Row(cells=[], at=2)\ntry: r.at = \"1\" catch: 0\n[r.at, Row.map(w -> w.view)]",
            json!([2, [[3, 1, 2], []]]),
        ),
        (
            "xs = [4, 8, 9]\nsnap = xs.value.rotateLeft(1)\nlive = xs.rotateLeft(1)\nxs.push(5)\n[snap, live]",
            json!([[8, 9, 4], [8, 9, 5, 4]]),
        ),
        (
            "xs = [4, 8]\nlive = xs.rotateRight(1)\nwhatif = suppose xs.push(1): xs.rotateRight(1)\n[whatif, live, xs.length]",
            json!([[1, 4, 8], [8, 4], 2]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2]\nk = 1\nt = xs.rotateLeft(k)")
        .unwrap();
    for (source, expected) in [
        ("(why t)[0].rule", json!("t = xs.rotateLeft(k)")),
        ("(why t)[0].from", json!(["xs", "k"])),
        ("(affects k)[0].rule", json!("t = xs.rotateLeft(k)")),
    ] {
        assert_eq!(outcome_in(&mut runtime, source), Ok(expected), "{source}");
    }
}

#[test]
fn a_class_population_is_a_receiver_and_its_instances_keep_their_members() {
    for (source, expected) in [
        (
            "class C\n[C.rotateLeft(3), C.rotateRight()]",
            json!([[], []]),
        ),
        (
            "class C:\n    def rotateLeft(n) => n + 100\nC(v=1)\nC(v=2)\n[C.rotateLeft(1).map(c -> c.v), C().rotateLeft(1)]",
            json!([[2, 1], 101]),
        ),
        (
            "class C\nC(v=4)\nC(v=1)\nk = C\nk.rotateRight(1).map(c -> c.v)",
            json!([1, 4]),
        ),
        (
            "class C\nC(v=4)\nC(v=1)\nC(v=2)\nC[1:].rotateLeft(1).map(c -> c.v)",
            json!([2, 1]),
        ),
        ("class C\nc = C(rotateRight=3)\nc.rotateRight", json!(3)),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn only_calls_on_lists_and_populations_change() {
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2]\no = {rotateLeft: x -> x + 1}\nclass B\nb = B()\nf = x -> x\nd = Date(0)\nobj = {a: 1}")
        .unwrap();
    for (source, expected) in [
        ("xs.rotateLeft", Ok(json!(null))),
        ("typeof xs.rotateRight", Ok(json!("undefined"))),
        (
            "xs[\"rotateLeft\"](1)",
            Err("TypeError: xs[\"rotateLeft\"] is not a function (line 1, column 1)"),
        ),
        ("o.rotateLeft(1)", Ok(json!(2))),
        ("typeof b.rotateLeft(1)", Ok(json!("undefined"))),
        ("typeof obj.rotateRight(1)", Ok(json!("undefined"))),
        ("x = 1\nx is rotateLeft", Ok(json!("rotateLeft"))),
        (
            "\"ab\".rotateLeft(1)",
            Err("TypeError: ab.rotateLeft is not a function (line 1, column 1)"),
        ),
        (
            "(5).rotateRight(1)",
            Err("TypeError: number.rotateRight is not a function (line 1, column 1)"),
        ),
        (
            "true.rotateLeft(1)",
            Err("TypeError: boolean.rotateLeft is not a function (line 1, column 1)"),
        ),
        (
            "f.rotateRight(1)",
            Err("TypeError: function.rotateRight is not a function (line 1, column 1)"),
        ),
        (
            "d.rotateLeft(1)",
            Err("TypeError: Date.rotateLeft is not a function (line 1, column 1)"),
        ),
        (
            "Math.rotateLeft([1, 2])",
            Err("TypeError: Math.rotateLeft is not a function (line 1, column 1)"),
        ),
        (
            "rotateRight([1, 2])",
            Err("ReferenceError: rotateRight is not defined (line 1, column 1)"),
        ),
        ("xs.reverse()", Ok(json!([2, 1]))),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    for (source, expected) in [
        ("rotateLeft = 3\nrotateLeft + 1", json!(4)),
        ("def rotateRight(x) => x * 2\nrotateRight(4)", json!(8)),
        ("p = {rotateLeft: 5}\np.rotateLeft", json!(5)),
        ("q = {}\nq.rotateRight = 2\nq.rotateRight", json!(2)),
        (
            "rotateLeft = [1, 2]\nrotateLeft.rotateLeft(1)",
            json!([2, 1]),
        ),
        ("rotate = [1, 2]\nrotate.rotateRight(1)", json!([2, 1])),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    for name in NEAR_MISSES {
        for (receiver, label) in [("xs", "xs"), ("B", "B"), ("[3]", "[3]")] {
            let error = runtime.run(&format!("{receiver}.{name}(1)")).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{receiver}.{name}");
            assert_eq!(
                error.message(),
                format!("{label}.{name} is not a function"),
                "{receiver}.{name}"
            );
        }
    }
    for receiver in ["xs", "B", "[3]"] {
        let error = runtime.run(&format!("{receiver}.rotate()")).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{receiver}.rotate");
        assert_eq!(
            error.message(),
            format!("{receiver}.rotate is not a function")
        );
    }
}

#[test]
fn calls_render_as_written_and_read_back_as_the_same_tree() {
    for template in [
        "t = xs.rotateLeft(k)",
        "t = Seat.rotateRight()",
        "$C.view = $C.xs.rotateLeft($C.at)",
        "f(xs.rotateLeft(1), [ys.rotateRight(-1)])",
        "t = xs.reverse().rotateRight(2)",
    ] {
        let written = tree(template);
        let rendered = generate_all(&written);
        assert!(rendered.contains(".rotate"), "{rendered}");
        assert_eq!(
            rotate_calls(&rendered),
            rotate_calls(template),
            "{template}"
        );
        assert_eq!(tree(&rendered), written, "{rendered}");
    }
    assert_eq!(
        generate_all(&tree("t = ring.rotateLeft(turn)")),
        "t=ring.rotateLeft(turn)"
    );
    let statements = tree("xs.rotateRight(k)");
    let [Stmt::Expression(Expr::Call { callee, arguments })] = statements.as_slice() else {
        panic!("rotateRight parses as one call");
    };
    let Expr::Member { object, property } = callee.as_ref() else {
        panic!("rotateRight is a member call");
    };
    assert_eq!(**object, Expr::Identifier("xs".to_string()));
    assert_eq!(property, "rotateRight");
    assert_eq!(arguments.len(), 1);
    assert_eq!(
        tokenize("xs.rotateLeft(k)")
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect::<Vec<_>>(),
        vec![
            Token::Identifier("xs".to_string()),
            Token::Dot,
            Token::Identifier("rotateLeft".to_string()),
            Token::LeftParen,
            Token::Identifier("k".to_string()),
            Token::RightParen,
            Token::Eof,
        ]
    );
}

#[test]
fn large_lists_rotate_through_the_public_api() {
    let source = "xs = [1, 2, 3, 4, 5, 6, 7].repeat(2000)\nys = xs.rotateLeft(3)\nzs = xs.rotateRight(1e20)\n[ys.length, ys[0], ys[13999], zs.length, zs[0]]";
    assert_eq!(outcome(source), Ok(json!([14000, 4, 3, 14000, 6])));
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.211.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-211-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(calls_rotate(&record.code), "{}", record.id);
        calls += rotate_calls(&record.code);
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

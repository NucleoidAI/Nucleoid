mod common;

use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::builtins;
use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::parse;
use nucleoid::{ObjectId, Runtime, Value};

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid keeps a weekday live with Math.floorMod",
    "Nucleoid gives Math.floorMod the sign of the divisor and NaN for zero divisors and infinite dividends",
    "Nucleoid rolls back failed updates through Math.floorMod",
];
const REFERENCE_TITLE: &str =
    "Nucleoid keeps the place of every dancer in a circle live with Math.floorMod";
const FEATURES_TITLE: &str = "Math.floorMod keeps a compass course within one turn";
const EXAMPLES_TITLE: &str = "Math.floorMod wraps a robot around the edges of a grid";

const NEIGHBOURS: [(&str, &str); 4] = [
    (
        "Nucleoid keeps squares reactive",
        "Nucleoid fills nullish values with one-shot assignments",
    ),
    (
        "Nucleoid keeps the activation of every neuron live with Math.tanh",
        "Nucleoid answers what if questions with suppose",
    ),
    (
        "Math.cosh keeps the sag of a hanging cable live",
        "Suppose blocks answer what-if questions without changing the model",
    ),
    (
        "Math.acosh keeps the impedance of open-wire feed lines live",
        "Suppose blocks test restocking plans without committing them",
    ),
];

const COUNTERPARTS: [(&str, &str); 6] = [
    (
        "Nucleoid keeps a weekday live with Math.floorMod",
        "today = 2\nshift = -10\nday = (today + shift % 7 + 7) % 7\nassert: day, 6\nshift = 3\n[day, (why day)[0].from]",
    ),
    (
        "Nucleoid gives Math.floorMod the sign of the divisor and NaN for zero divisors and infinite dividends",
        "def m a b => a % b * b < 0 ? a % b + b : Math.copySign(a % b, b)\n[\n    m(-7, 3)\n    m(7, -3)\n    m(-7, -3)\n    m(-5.5, 2)\n    1 / m(6, -3) == -1 / 0\n    m(5, 1 / 0)\n    m(-5, 1 / 0) == 1 / 0\n    m(-1e-20, 1)\n    Number.isNaN(m(5, 0))\n    Number.isNaN(m(1 / 0, 3))\n]",
    ),
    (
        "Nucleoid rolls back failed updates through Math.floorMod",
        "start = 9\nshift = 0\nhour = (start + shift % 24 + 24) % 24\nif hour < 8: throw \"closed\"\ntry: shift = -30 catch e: assert: e, \"closed\"\nassert: hour, 9\nshift = -37\nhour",
    ),
    (
        "Nucleoid keeps the place of every dancer in a circle live with Math.floorMod",
        "class Dancer\nround = 5\n$Dancer.spot = (.start - round % Dancer.length + Dancer.length) % Dancer.length\nlead = Dancer(start=0)\nDancer(start=1)\nDancer(start=2)\nassert: lead.spot, 1\nDancer(start=3)\nDancer.map(d -> d.spot)",
    ),
    (
        "Math.floorMod keeps a compass course within one turn",
        "heading = 88.8\nturn = -725.3\ncourse = ((heading + turn) % 360 + 360) % 360\nassert: course, 83.5\nturn = 45\ncourse",
    ),
    (
        "Math.floorMod wraps a robot around the edges of a grid",
        "grid = {width 8 height 6}\nrobot = {x 3 y 2}\ndx = -13\ndy = -9\ncell = [(robot.x + dx % grid.width + grid.width) % grid.width, (robot.y + dy % grid.height + grid.height) % grid.height]\nassert: cell, [6, 5]\ndx = 22\ncell",
    ),
];

const KINDS: [(&str, &str); 28] = [
    ("", "-7"),
    ("", "7.5"),
    ("", "-0.75"),
    ("", "-0"),
    ("", "0"),
    ("", "1e-3"),
    ("", "\"-7\""),
    ("", "\" 2.5 \""),
    ("", "\"\""),
    ("", "\" \""),
    ("", "\"x\""),
    ("", "\"-1e3\""),
    ("", "true"),
    ("", "false"),
    ("", "null"),
    ("", "undefined"),
    ("", "[-7]"),
    ("", "[]"),
    ("", "[1, 2]"),
    ("", "[\"-0.5\"]"),
    ("", "[[3]]"),
    ("", "{}"),
    ("", "Date(5)"),
    ("", "x -> x"),
    ("", "/a/"),
    ("class Box", "Box"),
    ("class Box(v):\n    this.v = v\nb = Box(1)", "b"),
    ("o = {a: -7.5}", "o.a"),
];

const LOG_FUNCTIONS: &str = "log = []\ndef first():\n    log.push(\"first\")\n    return -1\ndef second():\n    log.push(\"second\")\n    return 3\n";

fn documents() -> [(&'static str, Vec<common::Case>); 5] {
    [
        ("spec", common::cases(include_str!("../nucleoid.spec.md"))),
        ("reference", common::cases(include_str!("reference.md"))),
        (
            "readme",
            common::snippets(include_str!("../README.md"), "README.md"),
        ),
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

fn position(cases: &[common::Case], title: &str) -> usize {
    let found: Vec<usize> = cases
        .iter()
        .enumerate()
        .filter(|(_, case)| case.title == title)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(found.len(), 1, "{title} stands once in its document");
    found[0]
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
    for spanned in tokenize(source).unwrap() {
        if let Token::Template(raw) = &spanned.token {
            for interpolation in interpolations(raw) {
                found.extend(tokens(interpolation));
            }
        }
        found.push(spanned.token);
    }
    found
}

fn calls_floor_mod(source: &str) -> bool {
    tokens(source).windows(4).any(|window| {
        matches!(
            window,
            [Token::Identifier(receiver), Token::Dot, Token::Identifier(name), Token::LeftParen]
                if receiver == "Math" && name == "floorMod"
        )
    })
}

fn json(runtime: &mut Runtime, source: &str) -> String {
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    runtime.serialize_json(&value).unwrap()
}

fn result(source: &str) -> String {
    json(&mut Runtime::new(), source)
}

fn outcome(runtime: &mut Runtime, source: &str) -> String {
    match runtime.run(source) {
        Ok(value) => format!("{value:?}"),
        Err(error) => error.to_string(),
    }
}

fn fresh(source: &str) -> String {
    outcome(&mut Runtime::new(), source)
}

fn checked(runtime: &mut Runtime, source: &str) {
    let count = common::assertions::protected_assertions(&parse(source).unwrap()).len();
    let before = runtime.assertions_run();
    common::check_with_count(
        runtime,
        &common::Case {
            title: "floored modulo regression".to_string(),
            source: source.to_string(),
            expected: None,
        },
        count,
    )
    .unwrap_or_else(|reason| panic!("{source}\n{reason}"));
    assert_eq!(runtime.assertions_run() - before, count, "{source}");
}

fn dependencies(runtime: &Runtime, name: &str) -> Vec<String> {
    runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap()
        .dependencies
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn number(value: Value) -> f64 {
    match value {
        Value::Number(number) => number,
        other => panic!("{other:?} is not a number"),
    }
}

fn floor_mod(dividend: f64, divisor: f64) -> f64 {
    number(
        builtins::math(
            "floorMod",
            &[Value::Number(dividend), Value::Number(divisor)],
        )
        .unwrap(),
    )
}

fn same_number(actual: f64, expected: f64, context: &str) {
    if expected.is_nan() {
        assert!(actual.is_nan(), "{context}: {actual:e} is not NaN");
    } else {
        assert_eq!(
            actual.to_bits(),
            expected.to_bits(),
            "{context}: {actual:e} against {expected:e}"
        );
    }
}

fn eighths(range: RangeInclusive<i32>) -> impl Iterator<Item = f64> {
    range.map(|eighths| f64::from(eighths) / 8.0)
}

fn written(dividend: &str, divisor: &str) -> String {
    format!("Math.floorMod({dividend}, {divisor})")
}

fn accepted(dividend: &str, divisor: &str) -> String {
    format!("(({dividend}) % ({divisor}) + ({divisor})) % ({divisor})")
}

struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn any(&mut self) -> f64 {
        f64::from_bits(self.next())
    }

    fn integer(&mut self, bound: i32) -> f64 {
        let span = u64::from(bound.unsigned_abs()) * 2 + 1;
        let offset = i32::try_from(self.next() % span).unwrap();
        f64::from(offset - bound)
    }
}

#[test]
fn only_the_new_cases_call_math_floor_mod_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let own = own_titles().any(|title| title == case.title);
        assert_eq!(calls_floor_mod(&case.source), own, "{}", case.title);
        if !own {
            continue;
        }
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        let count = common::assertions::protected_assertions(&parse(&case.source).unwrap()).len();
        let mut runtime = Runtime::new();
        common::check_with_count(&mut runtime, case, count)
            .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
        assert_eq!(runtime.assertions_run(), count, "{}", case.title);
        assertions += count;
        returns += 1;
    }
    for title in own_titles() {
        let matching = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .filter(|case| case.title == title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    assert!(cases > 1_700, "{cases}");
    assert_eq!(assertions, 6);
    assert_eq!(returns, 6);
}

#[test]
fn every_new_case_gives_what_its_accepted_counterpart_gives() {
    let documents = documents();
    for (title, counterpart) in COUNTERPARTS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is in its document"));
        assert!(!calls_floor_mod(counterpart), "{title}");
        let assertions = common::assertions::protected_assertions(&parse(&case.source).unwrap());
        let spelled = common::assertions::protected_assertions(&parse(counterpart).unwrap());
        assert_eq!(assertions, spelled, "{title}");
        let mut values = Vec::new();
        for source in [case.source.as_str(), counterpart] {
            let mut runtime = Runtime::new();
            let value = common::check_with_count(
                &mut runtime,
                &common::Case {
                    title: title.to_string(),
                    source: source.to_string(),
                    expected: case.expected.clone(),
                },
                assertions.len(),
            )
            .unwrap_or_else(|reason| panic!("{title}: {reason}\n{source}"));
            assert_eq!(runtime.assertions_run(), assertions.len(), "{title}");
            values.push(runtime.serialize_json(&value).unwrap());
        }
        assert_eq!(values[0], values[1], "{title}");
    }
}

#[test]
fn the_audit_finds_every_call_and_nothing_else() {
    for source in [
        "Math.floorMod(-1, 3)",
        "Math.floorMod()",
        "d = Math.floorMod(a, b)",
        "$P.r = Math.floorMod($P.b, P.length)",
        "xs.map(x -> Math.floorMod(x, 3))",
        "`${Math.floorMod(-1, 3)} left`",
        "`${f({a: Math.floorMod(1, 2)})}`",
        "x = ok ? Math.floorMod(1, 2) : 0",
    ] {
        assert!(calls_floor_mod(source), "{source}");
    }
    for source in [
        "Math.floorMod",
        "f = Math.floorMod",
        "floorMod(1, 2)",
        "o.floorMod(1, 2)",
        "Math.FloorMod(1, 2)",
        "Math.floorModulo(1, 2)",
        "String.floorMod(1, 2)",
        "\"Math.floorMod(1, 2)\"",
        "# Math.floorMod(1, 2)\nx = 1",
        "Math[\"floorMod\"]",
        "def floorMod(a, b) => a",
        "[Math.floor(1), Math.fract(1), Math.copySign(1, 2), -1 % 3]",
    ] {
        assert!(!calls_floor_mod(source), "{source}");
    }
}

#[test]
fn the_new_cases_stand_together_between_their_neighbours() {
    let [(_, spec), (_, reference), _, (_, features), (_, examples)] = documents();
    for (cases, own, (before, after)) in [
        (&spec, &SPEC_TITLES[..], NEIGHBOURS[0]),
        (&reference, &[REFERENCE_TITLE][..], NEIGHBOURS[1]),
        (&features, &[FEATURES_TITLE][..], NEIGHBOURS[2]),
        (&examples, &[EXAMPLES_TITLE][..], NEIGHBOURS[3]),
    ] {
        let first = position(cases, own[0]);
        for (offset, title) in own.iter().enumerate() {
            assert_eq!(position(cases, title), first + offset, "{title}");
        }
        assert!(
            position(cases, before) < first,
            "{before} stands before {}",
            own[0]
        );
        assert!(
            first + own.len() <= position(cases, after),
            "{after} stands after {}",
            own[0]
        );
    }
}

#[test]
fn the_language_reference_and_specification_document_the_function() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Reactive floored modulo\n\n```\n")
        .expect("the language reference documents the floored modulo");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[3,0,1,2]"));
    for line in [
        "- [NUC 246](nuc-0246.md) adds native static",
        "Math.floorMod(dividend, divisor)         static floored modulo with the sign of the divisor; NaN for a zero divisor (NUC 246)",
        "[floored modulo contract](../nucleoid.spec.md#reactive-floored-modulo)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Reactive floored modulo\n")
        .expect("the specification states the floored modulo");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "`tests/math_floor_mod.rs`",
        "[NUC 246](docs/nuc-0246.md)",
        "`Math.floorMod(dividend, divisor)`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
    for (document, link) in [
        (
            include_str!("../FEATURES.md"),
            "(nucleoid.spec.md#reactive-floored-modulo)",
        ),
        (
            include_str!("../docs/examples.md"),
            "(../nucleoid.spec.md#reactive-floored-modulo)",
        ),
    ] {
        let document = document.replace("\r\n", "\n");
        let (_, section) = document
            .split_once("\n## Reactive floored modulo\n")
            .expect("the document has a floored modulo section");
        let (section, _) = section.split_once("\n## ").unwrap();
        assert!(section.contains(link), "{link}");
        assert!(section.contains("NUC 246"), "{link}");
    }
}

#[test]
fn results_take_the_divisor_sign_stay_within_it_and_leave_whole_quotients() {
    for divisor in eighths(-96..=96).filter(|divisor| *divisor != 0.0) {
        for dividend in eighths(-400..=400) {
            let result = floor_mod(dividend, divisor);
            let context = format!("Math.floorMod({dividend}, {divisor}) = {result}");
            assert_eq!(
                result.is_sign_negative(),
                divisor.is_sign_negative(),
                "{context}"
            );
            assert!(result.abs() < divisor.abs(), "{context}");
            let quotient = (dividend - result) / divisor;
            assert_eq!(quotient, quotient.floor(), "{context}");
            assert_eq!(quotient, (dividend / divisor).floor(), "{context}");
        }
    }
    let mut numbers = Numbers(0x9E37_79B9_7F4A_7C15);
    for _ in 0..200_000 {
        let (dividend, divisor) = (numbers.any(), numbers.any());
        if !dividend.is_finite() || divisor.is_nan() || divisor == 0.0 {
            continue;
        }
        let result = floor_mod(dividend, divisor);
        let context = format!("Math.floorMod({dividend:e}, {divisor:e}) = {result:e}");
        assert!(!result.is_nan(), "{context}");
        assert_eq!(
            result.is_sign_negative(),
            divisor.is_sign_negative(),
            "{context}"
        );
        assert!(result.abs() <= divisor.abs(), "{context}");
        let truncated = dividend % divisor;
        if truncated != 0.0 && truncated.is_sign_negative() == divisor.is_sign_negative() {
            same_number(result, truncated, &context);
        }
    }
}

#[test]
fn integer_results_equal_both_accepted_spellings() {
    let dividends: Vec<String> = (-60..=60)
        .map(|dividend: i32| dividend.to_string())
        .collect();
    let list = format!("[{}]", dividends.join(", "));
    for divisor in (-13..=13).filter(|divisor: &i32| *divisor != 0) {
        let mut runtime = Runtime::new();
        runtime.run(&format!("xs = {list}\nb = {divisor}")).unwrap();
        let ours = json(&mut runtime, &format!("xs.map(a -> {})", written("a", "b")));
        assert_eq!(
            ours,
            json(&mut runtime, "xs.map(a -> (a % b + b) % b)"),
            "{divisor}"
        );
        for property in [
            "xs.every(a -> Math.floorMod(a, b) == a - b * Math.floor(a / b))",
            "xs.every(a -> a % b == a - b * Math.trunc(a / b))",
        ] {
            assert_eq!(json(&mut runtime, property), "true", "{property} {divisor}");
        }
    }
    let mut numbers = Numbers(0xD1B5_4A32_D192_ED03);
    let mut runtime = Runtime::new();
    for _ in 0..2_000 {
        let dividend = numbers.integer(1_000_000_000);
        let divisor = numbers.integer(100_000);
        if divisor == 0.0 {
            continue;
        }
        let pair = format!("a = {dividend}\nb = {divisor}\n");
        assert_eq!(
            json(&mut runtime, &format!("{pair}{}", written("a", "b"))),
            json(&mut runtime, &format!("{pair}{}", accepted("a", "b"))),
            "{dividend} {divisor}"
        );
    }
}

#[test]
fn every_edge_follows_pythons_float_remainder_and_zero_divisors_give_nan() {
    let infinity = f64::INFINITY;
    let power = |exponent| 2.0_f64.powi(exponent);
    for (dividend, divisor, python) in [
        (-1.0, 3.0, 2.0),
        (7.0, 3.0, 1.0),
        (7.0, -3.0, -2.0),
        (-7.0, -3.0, -1.0),
        (-7.0, 3.0, 2.0),
        (5.5, 2.0, 1.5),
        (-5.5, 2.0, 0.5),
        (5.5, -2.0, -0.5),
        (-6.0, 3.0, 0.0),
        (6.0, -3.0, -0.0),
        (0.0, 3.0, 0.0),
        (-0.0, 3.0, 0.0),
        (0.0, -3.0, -0.0),
        (-0.0, -3.0, -0.0),
        (5.0, infinity, 5.0),
        (-5.0, infinity, infinity),
        (5.0, -infinity, -infinity),
        (-5.0, -infinity, -5.0),
        (0.0, infinity, 0.0),
        (0.0, -infinity, -0.0),
        (-0.0, infinity, 0.0),
        (-1e-20, 1.0, 1.0),
        (1e-20, -1.0, -1.0),
        (1e-20, 1.0, 1e-20),
        (-1e-14, 360.0, 360.0),
        (-1.0, power(54), power(54)),
        (-1.0, power(53), power(53) - 1.0),
        (power(53) + 2.0, 3.0, 1.0),
        (-power(60), 7.0, 6.0),
        (1e308, -3.0, -1.0),
        (-f64::from_bits(1), 1.0, 1.0),
        (-725.0, 360.0, 355.0),
        (-90.5, 360.0, 269.5),
        (-10.0, 7.0, 4.0),
    ] {
        same_number(
            floor_mod(dividend, divisor),
            python,
            &format!("Math.floorMod({dividend:e}, {divisor:e})"),
        );
    }
    for (dividend, divisor) in [
        (5.0, 0.0),
        (5.0, -0.0),
        (0.0, 0.0),
        (-0.0, -0.0),
        (infinity, 0.0),
        (f64::NAN, 3.0),
        (3.0, f64::NAN),
        (f64::NAN, 0.0),
        (infinity, 3.0),
        (-infinity, 3.0),
        (infinity, infinity),
        (-infinity, -infinity),
    ] {
        assert!(
            floor_mod(dividend, divisor).is_nan(),
            "Math.floorMod({dividend:e}, {divisor:e})"
        );
    }
    for (source, expected) in [
        (
            "[Math.floorMod(-1, 3), Math.floorMod(7, 3), Math.floorMod(7, -3), Math.floorMod(-7, -3), Math.floorMod(5.5, 2)]",
            "[2.0,1.0,-2.0,-1.0,1.5]",
        ),
        (
            "[Math.floorMod(-6, 3), Math.floorMod(6, -3), Math.floorMod(-0, 3), Math.floorMod(0, -3)]",
            "[0.0,-0.0,0.0,-0.0]",
        ),
        (
            "[1 / Math.floorMod(6, -3) == -1 / 0, Math.floorMod(-5, 1 / 0) == 1 / 0, Math.floorMod(5, -1 / 0) == -1 / 0]",
            "[true,true,true]",
        ),
        (
            "[Math.floorMod(5, 1 / 0), Math.floorMod(-5, -1 / 0), Math.floorMod(-1e-20, 1), Math.floorMod(1e-20, -1)]",
            "[5.0,-5.0,1.0,-1.0]",
        ),
        (
            "[Math.floorMod(5, 0), Math.floorMod(5, -0), Math.floorMod(1 / 0, 3), Math.floorMod(0 / 0, 3), Math.floorMod(3, 0 / 0)].map(r -> Number.isNaN(r))",
            "[true,true,true,true,true]",
        ),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn the_floored_remainder_by_one_is_math_fract() {
    let mut numbers = Numbers(0x2545_F491_4F6C_DD1D);
    let mut values: Vec<f64> = eighths(-40..=40).collect();
    values.extend([
        -1e-20,
        1e-20,
        -0.0,
        -f64::from_bits(1),
        123_456.789,
        -123_456.789,
        -f64::MAX,
    ]);
    values.extend((0..20_000).map(|_| numbers.any()).filter(|x| x.is_finite()));
    for value in values {
        let fract = number(builtins::math("fract", &[Value::Number(value)]).unwrap());
        same_number(floor_mod(value, 1.0), fract, &format!("{value:e}"));
    }
    assert_eq!(
        result("xs = [-2.75, -1e-20, 0.5, 7]\nxs.every(x -> Math.floorMod(x, 1) == Math.fract(x))"),
        "true"
    );
}

#[test]
fn arguments_convert_as_those_of_math_copy_sign() {
    let calls = |argument: &str| {
        format!(
            "[{}, {}, {}, {}, {}, {}]",
            written(argument, "7"),
            written(argument, "-7"),
            written(argument, "0.75"),
            written("10", argument),
            written("-10", argument),
            written("0.3", argument),
        )
    };
    let mut numbers = 0;
    let mut nans = 0;
    for (setup, kind) in KINDS {
        let converted = format!("Math.copySign({kind}, Math.copySign(1, {kind}))");
        let direct = fresh(&format!("{setup}\n{}", calls(kind)));
        let through = fresh(&format!("{setup}\nn = {converted}\n{}", calls("n")));
        assert_eq!(direct, through, "{kind}");
        assert!(direct.starts_with("List([Number("), "{kind}: {direct}");
        let value = fresh(&format!("{setup}\n{converted}"));
        if value == "Number(NaN)" {
            nans += 1;
        } else {
            numbers += 1;
        }
    }
    assert!(numbers > 10 && nans > 5, "{numbers} {nans}");
    for (source, expected) in [
        ("Math.floorMod(\"-7\", \"3\")", "2.0"),
        ("Math.floorMod(\" -1 \", 3)", "2.0"),
        ("Math.floorMod(\"\", -3)", "-0.0"),
        ("Math.floorMod(true, -3)", "-2.0"),
        ("Math.floorMod(false, 3)", "0.0"),
        ("Math.floorMod(null, -3)", "-0.0"),
        ("Math.floorMod(undefined, -3)", "-0.0"),
        ("Math.floorMod([], 3)", "0.0"),
        ("Math.floorMod([-1], 3)", "2.0"),
        ("Math.floorMod([[-1]], 3)", "2.0"),
        ("Math.floorMod(Date(10), -3)", "-2.0"),
        ("Number.isNaN(Math.floorMod(\"x\", 3))", "true"),
        ("Number.isNaN(Math.floorMod([1, 2], 3))", "true"),
        ("Number.isNaN(Math.floorMod({a: 1}, 3))", "true"),
        ("Number.isNaN(Math.floorMod(3, \"x\"))", "true"),
        ("Number.isNaN(Math.floorMod(3, undefined))", "true"),
        ("Number.isNaN(Math.floorMod(3, null))", "true"),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn missing_extra_undefined_and_raising_arguments_behave_as_for_math_copy_sign() {
    let ours = |template: &str| fresh(&template.replace("NAME", "floorMod"));
    let sibling = |template: &str| fresh(&template.replace("NAME", "copySign"));
    for template in ["Math.NAME()", "Math.NAME(5)", "Math.NAME(0 / 0, 3)"] {
        assert_eq!(ours(template), "Number(NaN)", "{template}");
        assert_eq!(sibling(template), "Number(NaN)", "{template}");
    }
    for template in [
        "Math.NAME(-7, 3, \"x\")",
        "Math.NAME(-7, 3, [1, 2], {})",
        "Math.NAME(-7, 3, 0 / 0)",
        "Math.NAME(-7, 3, null)",
        "Math.NAME(-7, 3, undefined)",
    ] {
        assert_eq!(ours(template), ours("Math.NAME(-7, 3)"), "{template}");
        assert_eq!(sibling(template), sibling("Math.NAME(-7, 3)"), "{template}");
    }
    for template in [
        "o = {}\nMath.NAME(o.missing)",
        "o = {}\nMath.NAME(o.missing, 3)",
        "o = {}\nMath.NAME(3, o.missing)",
        "o = {}\nMath.NAME(3, 4, o.missing)",
        "o = {}\nMath.NAME(0 / 0, o.missing)",
        "o = {}\nMath.NAME(\"x\", o.missing)",
    ] {
        assert_eq!(ours(template), "Undefined", "{template}");
        assert_eq!(sibling(template), "Undefined", "{template}");
    }
    for (template, same) in [
        ("Math.NAME(undefined, -3)", "Math.NAME(null, -3)"),
        ("Math.NAME(-3, undefined)", "Math.NAME(-3, null)"),
        ("Math.NAME(undefined, -3)", "Math.NAME(0, -3)"),
    ] {
        assert_eq!(ours(template), ours(same), "{template}");
        assert_eq!(sibling(template), sibling(same), "{template}");
    }
    for template in [
        "Math.NAME(missing)",
        "Math.NAME(3, missing)",
        "o = {}\nMath.NAME(o.missing, missing)",
        "o = {}\nMath.NAME(missing, o.missing)",
    ] {
        assert_eq!(ours(template), sibling(template), "{template}");
        assert!(
            ours(template).starts_with("ReferenceError: missing is not defined"),
            "{template}"
        );
    }
    let order = format!("{LOG_FUNCTIONS}[Math.NAME(first(), second()), log]");
    assert_eq!(
        fresh(&order.replace("NAME", "floorMod")),
        "List([Number(2.0), List([String(\"first\"), String(\"second\")])])"
    );
    assert!(
        fresh(&order.replace("NAME", "copySign"))
            .ends_with("List([String(\"first\"), String(\"second\")])])")
    );
    assert_eq!(
        result(&format!(
            "{LOG_FUNCTIONS}o = {{}}\n[Math.floorMod(o.missing, first(), second()), log]"
        )),
        "[null,[\"first\",\"second\"]]"
    );
    for name in ["floorMod", "copySign"] {
        let mut runtime = Runtime::new();
        runtime.run(LOG_FUNCTIONS).unwrap();
        let failed = outcome(
            &mut runtime,
            &format!("Math.{name}(first(), missing, second())"),
        );
        assert!(
            failed.starts_with("ReferenceError: missing is not defined"),
            "{name}: {failed}"
        );
        assert_eq!(json(&mut runtime, "log"), "[]", "{name}");
    }
}

#[test]
fn the_public_math_takes_the_name() {
    let math = builtins::math;
    let converted = |argument: &Value| {
        let sign = math("copySign", &[Value::Number(1.0), argument.clone()]).unwrap();
        number(math("copySign", &[argument.clone(), sign]).unwrap())
    };
    for argument in [
        Value::Null,
        Value::Bool(true),
        Value::Bool(false),
        Value::string(""),
        Value::string(" -7 "),
        Value::string("x"),
        Value::List(Vec::new()),
        Value::List(vec![Value::Number(-7.5)]),
        Value::List(vec![Value::Number(1.0), Value::Number(2.0)]),
        Value::Date(10),
        Value::Object(ObjectId::named("unconverted")),
        Value::Class("Probe".to_string()),
    ] {
        let number_of = converted(&argument);
        for other in [7.0, -7.0, 0.75] {
            let context = format!("{argument:?} {other}");
            same_number(
                number(math("floorMod", &[argument.clone(), Value::Number(other)]).unwrap()),
                floor_mod(number_of, other),
                &context,
            );
            same_number(
                number(math("floorMod", &[Value::Number(other), argument.clone()]).unwrap()),
                floor_mod(other, number_of),
                &context,
            );
        }
    }
    same_number(
        number(
            math(
                "floorMod",
                &[Value::Number(-1.0), Value::Number(3.0), Value::string("x")],
            )
            .unwrap(),
        ),
        2.0,
        "extra argument",
    );
    assert!(number(math("floorMod", &[]).unwrap()).is_nan());
    assert!(number(math("floorMod", &[Value::Number(5.0)]).unwrap()).is_nan());
    for arguments in [
        vec![Value::Undefined],
        vec![Value::Number(-1.0), Value::Undefined],
        vec![Value::Undefined, Value::Number(3.0)],
        vec![Value::Number(-1.0), Value::Number(3.0), Value::Undefined],
    ] {
        assert_eq!(
            math("floorMod", &arguments).unwrap(),
            Value::Undefined,
            "{arguments:?}"
        );
        assert_eq!(
            math("copySign", &arguments).unwrap(),
            Value::Undefined,
            "{arguments:?}"
        );
    }
    assert_eq!(
        builtins::math_constant("floorMod"),
        builtins::math_constant("copySign")
    );
}

fn scenarios(modulo: impl Fn(&str, &str) -> String) -> [Vec<String>; 4] {
    [
        vec![
            "i = -3".to_string(),
            "n = 5".to_string(),
            format!("r = {}", modulo("i", "n")),
            "r".to_string(),
            "i = 4".to_string(),
            "r".to_string(),
            "n = -3".to_string(),
            "r".to_string(),
            "i = -11".to_string(),
            "r".to_string(),
            "(why r)[0].from".to_string(),
            "(why r).map(step -> step.node)".to_string(),
            "(affects n).map(step -> step.node)".to_string(),
        ],
        vec![
            "class Seat".to_string(),
            format!("$Seat.left = {}", modulo("$Seat.n - 1", "Seat.length")),
            "a = Seat(n=0)".to_string(),
            "a.left".to_string(),
            "b = Seat(n=1)".to_string(),
            "[a.left, b.left]".to_string(),
            "c = Seat(n=2)".to_string(),
            "[a.left, b.left, c.left]".to_string(),
            "a.n = -7".to_string(),
            "[a.left, b.left, c.left]".to_string(),
        ],
        vec![
            "xs = [-1, 7, -8.5]".to_string(),
            "k = 3".to_string(),
            format!("ys = xs.map(x -> {})", modulo("x", "k")),
            "ys".to_string(),
            "xs.push(-14)".to_string(),
            "ys".to_string(),
            "k = -4".to_string(),
            "ys".to_string(),
            format!(
                "total = xs.reduce((sum, x) -> sum + {}, 0)",
                modulo("x", "k")
            ),
            "total".to_string(),
            "xs.push(-1)".to_string(),
            "total".to_string(),
        ],
        vec![
            "start = 9".to_string(),
            "shift = 0".to_string(),
            format!("hour = {}", modulo("start + shift", "24")),
            "if hour < 8: throw \"closed\"".to_string(),
            "failure = \"\"".to_string(),
            "try:\n    shift = -30\ncatch error:\n    failure = error".to_string(),
            "[failure, shift, hour]".to_string(),
            "shift = -37".to_string(),
            "[shift, hour]".to_string(),
            "try:\n    start = 0\n    throw \"UNDO\"\ncatch error:\n    failure = error"
                .to_string(),
            "[failure, start, hour]".to_string(),
        ],
    ]
}

#[test]
fn declarations_class_level_rules_mappings_and_folds_stay_live_as_the_accepted_spelling() {
    for (ours, spelled) in scenarios(written).into_iter().zip(scenarios(accepted)) {
        let mut runtime = Runtime::new();
        let mut reference = Runtime::new();
        for (step, accepted_step) in ours.iter().zip(&spelled) {
            assert_eq!(
                outcome(&mut runtime, step),
                outcome(&mut reference, accepted_step),
                "{step}"
            );
        }
    }
    let mut runtime = Runtime::new();
    runtime
        .run("i = -3\nn = 5\nr = Math.floorMod(i, n)")
        .unwrap();
    assert_eq!(dependencies(&runtime, "r"), ["i", "n"]);
    assert_eq!(json(&mut runtime, "r"), "2.0");
    let mut sibling = Runtime::new();
    sibling
        .run("i = -3\nn = 5\nr = Math.copySign(i, n)")
        .unwrap();
    assert_eq!(dependencies(&runtime, "r"), dependencies(&sibling, "r"));
    checked(
        &mut runtime,
        "class Dancer\nround = 5\n$Dancer.spot = Math.floorMod($Dancer.start - round, Dancer.length)\nlead = Dancer(start=0)\nDancer(start=1)\nDancer(start=2)\nassert(lead.spot, 1)\nround = -1\nassert(lead.spot, 1)\nlead.start = -4\nassert(lead.spot, 0)\nDancer(start=3)\nassert(Dancer.map(d -> d.spot), [1, 2, 3, 0])",
    );
}

#[test]
fn null_bindings_defer_declarations_as_for_math_copy_sign() {
    for (setup, declaration, write) in [
        ("x = null", "d = Math.NAME(x, 3)", "x = -1"),
        ("x = null", "d = Math.NAME(-1, x)", "x = 3"),
        ("o = {x: null}", "d = Math.NAME(o.x, 3)", "o.x = -1"),
    ] {
        let mut ours = Runtime::new();
        let mut sibling = Runtime::new();
        ours.run(&format!(
            "{setup}\n{}",
            declaration.replace("NAME", "floorMod")
        ))
        .unwrap();
        sibling
            .run(&format!(
                "{setup}\n{}",
                declaration.replace("NAME", "copySign")
            ))
            .unwrap();
        assert_eq!(json(&mut ours, "d"), "null", "{declaration}");
        assert_eq!(json(&mut sibling, "d"), "null", "{declaration}");
        ours.run(write).unwrap();
        sibling.run(write).unwrap();
        assert_eq!(json(&mut ours, "d"), "2.0", "{declaration}");
        assert_ne!(json(&mut sibling, "d"), "null", "{declaration}");
    }
    assert_eq!(
        result("[Math.floorMod(null, 3), Number.isNaN(Math.floorMod(3, null))]"),
        "[0.0,true]"
    );
}

#[test]
fn snapshots_and_value_assignments_take_the_value_once() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "x = -2\nfrozen = Math.floorMod(x.value, 5)\nonce := Math.floorMod(x, 5)\nlive = Math.floorMod(x, 5)\nx = 9\nassert([frozen, once, live], [3, 3, 4])",
    );
    assert!(dependencies(&runtime, "frozen").is_empty());
    assert!(dependencies(&runtime, "once").is_empty());
    assert_eq!(dependencies(&runtime, "live"), ["x"]);
}

#[test]
fn explanations_and_renderings_show_the_call_as_written() {
    let mut runtime = Runtime::new();
    runtime
        .run("today = 2\nshift = -10\nday = Math.floorMod(today + shift, 7)\nweek = Math.floorMod(shift, 7 * today)")
        .unwrap();
    assert_eq!(
        json(&mut runtime, "(why day)[0].rule"),
        "\"day = Math.floorMod(today+shift,7)\""
    );
    assert_eq!(
        json(&mut runtime, "(why day)[0].from"),
        "[\"today\",\"shift\"]"
    );
    assert_eq!(json(&mut runtime, "(why day)[0].holds"), "6.0");
    assert_eq!(
        json(&mut runtime, "(affects today).map(step -> step.node)"),
        "[\"day\",\"week\"]"
    );
    assert_eq!(
        json(&mut runtime, "(affects shift).map(step -> step.node)"),
        "[\"day\",\"week\"]"
    );
    assert_eq!(dependencies(&runtime, "week"), ["shift", "today"]);
    for (source, rendered) in [
        ("d = Math.floorMod(a, b)", "d=Math.floorMod(a,b)"),
        ("d = Math.floorMod()", "d=Math.floorMod()"),
        (
            "$P.r = Math.floorMod($P.b - 1, P.length)",
            "$P.r=Math.floorMod($P.b-1,P.length)",
        ),
        (
            "t = Math.floorMod(Math.floorMod(x, 7), -3)",
            "t=Math.floorMod(Math.floorMod(x,7),-3)",
        ),
    ] {
        assert_eq!(generate_all(&parse(source).unwrap()), rendered, "{source}");
    }
}

#[test]
fn failed_updates_roll_back_through_the_function() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "p = [-1]\nd = Math.floorMod(p.at(0), 3)\nfailure = \"\"\ntry:\n    p = 7\ncatch error:\n    failure = error\nassert(failure, TypeError(\"number.at is not a function\"))\nassert([p, d], [[-1], 2])",
    );
    checked(
        &mut runtime,
        "offset = -1\nslot = Math.floorMod(offset, 4)\ntry:\n    offset = -6\n    assert(slot, 2)\n    throw \"UNDO\"\ncatch error:\n    assert(error, \"UNDO\")\nassert([slot, offset], [3, -1])",
    );
    checked(
        &mut runtime,
        "rooms = []\nspots = rooms.map(room -> Math.floorMod(room.at, size))\ntry:\n    rooms.push({at: -3})\ncatch error:\n    failure = error\nassert(failure, ReferenceError(\"size is not defined\"))\nassert([rooms, spots], [[], []])\nsize = 4\nrooms.push({at: -3})\nassert(spots, [1])",
    );
    assert_eq!(dependencies(&runtime, "slot"), ["offset"]);
}

#[test]
fn the_function_reads_in_every_statement_position() {
    for (source, expected) in [
        (
            "r = 0\ntry:\n    r = Math.floorMod(missing, 3)\ncatch error:\n    r = error\nr",
            "\"ReferenceError: missing is not defined\"",
        ),
        (
            "x = -1\nd = Math.floorMod(x, 3)\nseen = suppose x = -5: d\n[seen, d, x]",
            "[1.0,2.0,-1.0]",
        ),
        ("x = -1\n`${Math.floorMod(x, 3)} left`", "\"2 left\""),
        (
            "x = -4\nif Math.floorMod(x, 2) == 0:\n    kind = \"even\"\nelse:\n    kind = \"odd\"\nkind",
            "\"even\"",
        ),
        (
            "x = -7\nMath.floorMod(x, 2) == 1 ? \"odd\" : \"even\"",
            "\"odd\"",
        ),
        (
            "def wrap(v) => Math.floorMod(v, 12)\n[wrap(-1), wrap(25)]",
            "[11.0,1.0]",
        ),
        (
            "def back(v):\n    return Math.floorMod(v.hour - 5, 24)\nback({hour: 3})",
            "22.0",
        ),
        (
            "class Clock(hour):\n    this.hour = hour\n    def back(n) => Math.floorMod(this.hour - n, 12)\n    def ahead(n) => Math.floorMod(self.hour + n, 12)\nc = Clock(3)\n[c.back(5), c.ahead(10)]",
            "[10.0,1.0]",
        ),
        (
            "xs = [-3, -2, -1, 0, 1]\nxs.filter(x -> Math.floorMod(x, 2) == 1).map(x -> Math.floorMod(x, 4))",
            "[1.0,3.0,1.0]",
        ),
        (
            "xs = [-1, 4]\n[xs.some(x -> Math.floorMod(x, 5) == 4), xs.every(x -> Math.floorMod(x, 5) >= 0)]",
            "[true,true]",
        ),
        (
            "i = 0\nwhile Math.floorMod(i - 1, 7) != 3:\n    i = i + 1\ni",
            "4.0",
        ),
        (
            "class P(a):\n    this.a = a\nif Math.floorMod($P.a, 3) == 2:\n    $P.marked = true\np = P(-1)\nq = P(1)\n[p.marked, q.marked]",
            "[true,null]",
        ),
        ("Math.floorMod(Math.floorMod(-13, 5), -3)", "-1.0"),
        (
            "xs = [-1, -2, -3]\nxs.reduce((total, x) -> total + Math.floorMod(x, 4), 0)",
            "6.0",
        ),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn a_program_that_caught_the_former_error_now_receives_a_value() {
    assert_eq!(
        result("r = \"\"\ntry:\n    r = Math.floorMod(-1, 3)\ncatch e:\n    r = \"caught\"\nr"),
        "2.0"
    );
    assert_eq!(
        result("r = \"\"\ntry:\n    r = Math.copySign(1, -3)\ncatch e:\n    r = \"caught\"\nr"),
        "-1.0"
    );
}

#[test]
fn a_class_named_math_and_other_receivers_reach_the_native_function() {
    for (source, expected) in [
        (
            "class Math\n[Math.floorMod(-1, 3), Math.copySign(1, -1)]",
            "[2.0,-1.0]",
        ),
        (
            "m = Math\n[m.floorMod(-1, 3), (Math.floorMod)(7, -3), m.copySign(1, -1)]",
            "[2.0,-2.0,-1.0]",
        ),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn user_definitions_and_shadowing_namespaces_keep_their_values() {
    for (source, expected) in [
        (
            "o = {floorMod: 3, mod: (a, b) -> a + b}\n[o.floorMod, o.mod(1, 2)]",
            "[3.0,3.0]",
        ),
        ("def floorMod a b => a * b\nfloorMod(-1, 3)", "-3.0"),
        ("def mod(a, b):\n    return a - b\nmod(-1, 3)", "-4.0"),
        ("floorMod = 5\nmod = 7\n[floorMod + 1, mod]", "[6.0,7.0]"),
        (
            "class Ring:\n    def floorMod(self, a, b):\n        return a * 10 + b\nr = Ring()\nr.floorMod(-1, 3)",
            "-7.0",
        ),
        (
            "class Wheel(floorMod):\n    this.floorMod = floorMod\nw = Wheel(4)\nw.floorMod",
            "4.0",
        ),
        (
            "namespace = {floorMod: (a, b) -> a * 100 + b}\ndef scoped(Math):\n    return Math.floorMod(-1, 3)\nscoped(namespace)",
            "-97.0",
        ),
        (
            "Math = {floorMod: (a, b) -> a * b}\nMath.floorMod(-1, 3)",
            "-3.0",
        ),
        (
            "x = \"floorMod\"\n[x is floorMod, x is mod]",
            "[true,false]",
        ),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn reads_without_a_call_stay_as_those_of_math_copy_sign() {
    for template in [
        "Math.NAME",
        "Math[\"NAME\"]",
        "f = Math.NAME\nf",
        "typeof Math.NAME",
        "[Math.NAME, Math.NAME]",
        "\"NAME\" in Math",
        "def later() => Math.NAME(-1, 3)\n1",
        "class A\nA.m = Math.NAME(-1, 3)\n1",
        "Math.NAME(missing, 3)",
    ] {
        assert_eq!(
            fresh(&template.replace("NAME", "floorMod")),
            fresh(&template.replace("NAME", "copySign")),
            "{template}"
        );
    }
}

#[test]
fn the_call_lexes_parses_and_renders_as_every_two_argument_math_call() {
    for template in [
        "d = Math.NAME(a, b)",
        "$P.r = Math.NAME($P.x - 1, P.length)",
        "xs.map(x -> Math.NAME(x, 3))",
        "`${Math.NAME(-1, 3)} left`",
        "m = Math\nm.NAME(-1, 3)",
        "(Math.NAME)(-1, 3)",
        "try:\n    r = Math.NAME(a, b)\ncatch e:\n    r = e",
    ] {
        let ours = template.replace("NAME", "floorMod");
        let sibling = template.replace("NAME", "copySign");
        assert_eq!(
            format!("{:?}", tokenize(&ours).unwrap()),
            format!("{:?}", tokenize(&sibling).unwrap()).replace("copySign", "floorMod"),
            "{template}"
        );
        assert_eq!(
            format!("{:?}", parse(&ours).unwrap()),
            format!("{:?}", parse(&sibling).unwrap()).replace("copySign", "floorMod"),
            "{template}"
        );
        assert_eq!(
            generate_all(&parse(&ours).unwrap()),
            generate_all(&parse(&sibling).unwrap()).replace("copySign", "floorMod"),
            "{template}"
        );
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-math-floor-mod-{label}-{}.nuc",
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
    use std::io::Write as _;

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
fn files_checks_graphs_and_repl_sessions_run_the_function() {
    let program = "class Dancer\nround = 5\n$Dancer.spot = Math.floorMod($Dancer.start - round, Dancer.length)\na = Dancer(start=0)\nb = Dancer(start=1)\nc = Dancer(start=2)\nangles = [-90, 450]\nturns = angles.map(angle -> Math.floorMod(angle, 360))\nangles.push(-720.5)\n[a.spot, b.spot, c.spot, turns[0], turns[1], turns[2], Math.floorMod(7, -3)]";
    let file = SourceFile::new("file");
    let plain = file.run(program, &[]);
    assert!(plain.status.success(), "{plain:?}");
    assert!(plain.stderr.is_empty(), "{plain:?}");
    assert_eq!(
        String::from_utf8(plain.stdout).unwrap(),
        "1,2,0,270,90,359.5,-2\n"
    );
    let as_json = file.run(program, &["--json"]);
    assert!(as_json.status.success(), "{as_json:?}");
    assert_eq!(
        String::from_utf8(as_json.stdout).unwrap(),
        "[1.0,2.0,0.0,270.0,90.0,359.5,-2.0]\n"
    );
    for source in [
        program,
        "Math.floorMod(missing, 3)\n",
        "x = Math.floorMod(5, 0)\n",
    ] {
        let checked = file.run(source, &["--check"]);
        assert!(checked.status.success(), "{source} {checked:?}");
        assert!(checked.stdout.is_empty(), "{source} {checked:?}");
        assert!(checked.stderr.is_empty(), "{source} {checked:?}");
    }
    let graph = String::from_utf8(
        file.run("a = 1\nb = 2\nd = Math.floorMod(a * b, 3)\nd", &["--graph"])
            .stdout,
    )
    .unwrap();
    assert!(graph.contains("d [variable]\n    reads    a, b"), "{graph}");
    let failed = file.run("x = 1\nMath.floorMod(missing, 3)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "ReferenceError: missing is not defined (line 2, column 1)\n"
    );
    let structured = file.run("Math.floorMod(4, missing)\n", &["--error-format", "json"]);
    let sibling = file.run("Math.copySign(4, missing)\n", &["--error-format", "json"]);
    assert!(!structured.status.success(), "{structured:?}");
    assert!(!structured.stderr.is_empty(), "{structured:?}");
    assert_eq!(structured.stderr, sibling.stderr);
    let session = "x = -1\ny = Math.floorMod(x, 3)\ny\nx = 7\ny\nMath.floorMod(7, -3)\nMath.floorMod(5, 0)\nMath.floorMod(-5, 1 / 0)\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "-1.0\n2.0\n2.0\n7.0\n1.0\n-2.0\nnull\nnull\n"
            } else {
                "-1\n2\n2\n7\n1\n-2\nNaN\nInfinity\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
        }
    }
    let failing = repl(
        "Math.floorMod(missing, 3)\nMath.floorMod(-1, 3)\n.exit\n",
        &["--plain"],
    );
    assert!(failing.status.success(), "{failing:?}");
    assert_eq!(
        String::from_utf8(failing.stderr).unwrap(),
        "ReferenceError: missing is not defined (line 1, column 1)\n"
    );
    let stdout = String::from_utf8(failing.stdout).unwrap();
    assert!(stdout.contains("2\n"), "{stdout}");
}

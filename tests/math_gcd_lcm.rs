mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::builtins;
use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::parse;
use nucleoid::{ErrorKind, ObjectId, Runtime, Value};

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid reduces a live ratio with Math.gcd",
    "Nucleoid finds when live cycles meet with Math.lcm",
    "Nucleoid takes any number of integers in Math.gcd and Math.lcm and gives NaN outside them",
    "Nucleoid rolls back failed updates through Math.gcd and Math.lcm",
];
const REFERENCE_TITLE: &str = "Nucleoid keeps common multiples of gears live with Math.lcm";
const README_TITLE: &str = "Math.lcm and Math.gcd keep a sum of fractions in lowest terms";
const EXAMPLES_TITLE: &str = "Math.gcd keeps the largest square tile of every room live";

const NEIGHBOURS: [(&str, &str); 4] = [
    (
        "Nucleoid keeps cubes reactive",
        "Nucleoid runs deferred suites on block exit",
    ),
    (
        "Nucleoid raises values to live powers with exponentiation",
        "Nucleoid answers what if questions with suppose",
    ),
    (
        "Exponentiation keeps compound growth live",
        "Suppose blocks answer what-if questions without changing the model",
    ),
    (
        "Powers keep a kinetic energy model live",
        "Suppose blocks test restocking plans without committing them",
    ),
];

const HELPERS: &str = "def g a b => b ? g(b, a % b) : Math.abs(a) + b / !(a % 1)\ndef l a b => Math.abs(a / g(a, b) * b)\n";

const SPELLINGS: [(&str, &str); 20] = [
    (
        "Math.gcd(cement, sand, gravel)",
        "g(g(cement, sand), gravel)",
    ),
    ("Math.lcm(bus, tram)", "l(bus, tram)"),
    ("Math.gcd(12, 18, 27)", "g(g(12, 18), 27)"),
    ("Math.gcd(4, -6)", "g(4, -6)"),
    ("Math.gcd(0, 5)", "g(0, 5)"),
    ("Math.gcd()", "0"),
    ("Math.lcm(2, 3, 4)", "l(l(2, 3), 4)"),
    ("Math.lcm(-4, 6)", "l(-4, 6)"),
    ("Math.lcm(0, 5)", "l(0, 5)"),
    ("Math.lcm()", "1"),
    ("Math.gcd(1.5, 3)", "g(1.5, 3)"),
    ("Math.lcm(0, 1 / 0)", "l(0, 1 / 0)"),
    ("Math.gcd(\"a\", 4)", "g(\"a\", 4)"),
    ("Math.gcd(12, depth)", "g(12, depth)"),
    ("Math.lcm(8, depth)", "l(8, depth)"),
    ("Math.lcm($Gear.teeth, 12)", "l($Gear.teeth, 12)"),
    (
        "Math.lcm(small.cycle, large.cycle)",
        "l(small.cycle, large.cycle)",
    ),
    ("Math.lcm(x, y)", "l(x, y)"),
    ("Math.gcd(num, den)", "g(num, den)"),
    ("Math.gcd(width, depth)", "g(width, depth)"),
];

const KINDS: [(&str, &str); 26] = [
    ("", "3"),
    ("", "-3"),
    ("", "2.5"),
    ("", "-0"),
    ("", "0"),
    ("", "1e-3"),
    ("", "\"3\""),
    ("", "\" 4 \""),
    ("", "\"\""),
    ("", "\"x\""),
    ("", "\"1e3\""),
    ("", "true"),
    ("", "false"),
    ("", "null"),
    ("", "undefined"),
    ("", "[3]"),
    ("", "[]"),
    ("", "[1, 2]"),
    ("", "[\"-5\"]"),
    ("", "{}"),
    ("", "Date(12)"),
    ("", "x -> x"),
    ("", "/a/"),
    ("class Box", "Box"),
    ("class Box(v):\n    this.v = v\nb = Box(1)", "b"),
    ("o = {a: 2}", "o.a"),
];

const F77: f64 = 5_527_939_700_884_757.0;
const F78: f64 = 8_944_394_323_791_464.0;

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

fn own_titles() -> [&'static [&'static str]; 4] {
    [
        &SPEC_TITLES,
        &[REFERENCE_TITLE],
        &[README_TITLE],
        &[EXAMPLES_TITLE],
    ]
}

fn is_appended(title: &str) -> bool {
    own_titles().iter().any(|titles| titles.contains(&title))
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

fn calls_gcd_or_lcm(source: &str) -> bool {
    tokens(source).windows(4).any(|window| {
        window[0] == Token::Identifier("Math".to_string())
            && window[1] == Token::Dot
            && matches!(&window[2], Token::Identifier(name) if name == "gcd" || name == "lcm")
            && window[3] == Token::LeftParen
    })
}

fn spelled_out(source: &str) -> String {
    let mut spelled = source.to_string();
    for (written, spelling) in SPELLINGS {
        spelled = spelled.replace(written, spelling);
    }
    format!("{HELPERS}{spelled}")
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

fn json(runtime: &mut Runtime, source: &str) -> String {
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    renumbered(&runtime.serialize_json(&value).unwrap())
}

fn result(source: &str) -> String {
    json(&mut Runtime::new(), source)
}

fn outcome(runtime: &mut Runtime, source: &str) -> String {
    match runtime.run(source) {
        Ok(value) => renumbered(&runtime.serialize_json(&value).unwrap()),
        Err(error) => renumbered(&error.to_string()),
    }
}

fn fresh(source: &str) -> String {
    outcome(&mut Runtime::new(), source)
}

fn failure(source: &str) -> String {
    renumbered(
        &Runtime::new()
            .run(source)
            .expect_err("the program raises an error")
            .to_string(),
    )
}

fn checked(runtime: &mut Runtime, source: &str) {
    let count = common::assertions::protected_assertions(&parse(source).unwrap()).len();
    let before = runtime.assertions_run();
    common::check_with_count(
        runtime,
        &common::Case {
            title: "Math.gcd and Math.lcm regression".to_string(),
            source: source.to_string(),
            expected: None,
        },
        count,
    )
    .unwrap_or_else(|reason| panic!("{source}\n{reason}"));
    assert_eq!(runtime.assertions_run() - before, count, "{source}");
}

fn dependencies(runtime: &Runtime, name: &str) -> Vec<String> {
    let keys: Vec<String> = runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap()
        .dependencies
        .iter()
        .map(ToString::to_string)
        .collect();
    renumbered(&keys.join("\n"))
        .split('\n')
        .map(str::to_string)
        .collect()
}

fn number(value: Value) -> f64 {
    match value {
        Value::Number(number) => number,
        other => panic!("{other:?} is not a number"),
    }
}

fn call(name: &str, values: &[f64]) -> f64 {
    let arguments: Vec<Value> = values.iter().copied().map(Value::Number).collect();
    number(builtins::math(name, &arguments).unwrap())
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

fn power_of_two(exponent: i32) -> f64 {
    f64::from_bits(u64::try_from(exponent + 1023).unwrap() << 52)
}

fn odd_and_exponent(value: f64) -> (u64, i32) {
    let bits = value.abs().to_bits();
    let biased = i32::try_from(bits >> 52).unwrap();
    let fraction = bits & ((1_u64 << 52) - 1);
    let (mantissa, exponent) = if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | (1_u64 << 52), biased - 1075)
    };
    let shift = mantissa.trailing_zeros();
    let exponent = exponent + i32::try_from(shift).unwrap();
    assert!(exponent >= 0, "{value:e} is an integer");
    (mantissa >> shift, exponent)
}

fn odd_gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn exact_gcd(a: f64, b: f64) -> f64 {
    if a == 0.0 {
        return b.abs();
    }
    if b == 0.0 {
        return a.abs();
    }
    let (odd_a, exponent_a) = odd_and_exponent(a);
    let (odd_b, exponent_b) = odd_and_exponent(b);
    odd_gcd(odd_a, odd_b) as f64 * power_of_two(exponent_a.min(exponent_b))
}

fn rounded_lcm(a: f64, b: f64) -> f64 {
    let (odd_a, exponent_a) = odd_and_exponent(a);
    let (odd_b, exponent_b) = odd_and_exponent(b);
    let odd = u128::from(odd_a / odd_gcd(odd_a, odd_b)) * u128::from(odd_b);
    odd as f64 * power_of_two(exponent_a.max(exponent_b))
}

fn is_whole(value: f64) -> bool {
    value.is_finite() && value.trunc() == value
}

fn oracle_gcd(values: &[f64]) -> f64 {
    if !values.iter().all(|value| is_whole(*value)) {
        return f64::NAN;
    }
    values
        .iter()
        .fold(0.0, |divisor, value| exact_gcd(divisor, *value))
}

fn oracle_lcm(values: &[f64]) -> f64 {
    if !values.iter().all(|value| is_whole(*value)) {
        return f64::NAN;
    }
    if values.contains(&0.0) {
        return 0.0;
    }
    let mut multiple = 1.0;
    for value in values {
        multiple = rounded_lcm(multiple, *value);
        if multiple.is_infinite() {
            return multiple;
        }
    }
    multiple
}

fn exact_small_lcm(values: &[f64]) -> u128 {
    let mut multiple = 1_u128;
    for value in values {
        let magnitude = value.abs() as u128;
        if magnitude == 0 {
            return 0;
        }
        let mut a = multiple;
        let mut b = magnitude;
        while b != 0 {
            (a, b) = (b, a % b);
        }
        multiple = multiple / a * magnitude;
    }
    multiple
}

fn literal(value: f64) -> String {
    if value.is_infinite() {
        let sign = if value > 0.0 { "" } else { "-" };
        format!("({sign}1 / 0)")
    } else {
        format!("({value:?})")
    }
}

fn grid() -> Vec<f64> {
    let below = power_of_two(53) - 1.0;
    let mut values = vec![
        0.0,
        -0.0,
        1.0,
        -1.0,
        2.0,
        3.0,
        4.0,
        6.0,
        -6.0,
        7.0,
        12.0,
        18.0,
        27.0,
        30.0,
        97.0,
        360.0,
        2_147_483_647.0,
        4_294_967_296.0,
        95_367_431_640_625.0,
        F77,
        F78,
        below,
        below - 2.0,
        power_of_two(53),
        power_of_two(53) + 2.0,
        3.0 * power_of_two(59),
        power_of_two(60),
        power_of_two(64),
        3.0 * power_of_two(70),
        7.0 * power_of_two(100),
        3.0 * power_of_two(500),
        below * power_of_two(900),
        power_of_two(1023),
        f64::MAX,
    ];
    let negatives: Vec<f64> = values
        .iter()
        .filter(|value| **value > 1e15)
        .map(|value| -value)
        .collect();
    values.extend(negatives);
    values
}

struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn integer(&mut self) -> f64 {
        let odd = (self.next() >> 11) | 1;
        let exponent = i32::try_from(self.next() % 971).unwrap();
        let sign = if self.next() % 2 == 0 { 1.0 } else { -1.0 };
        sign * odd as f64 * power_of_two(exponent)
    }

    fn small(&mut self) -> f64 {
        (self.next() % 2_000_001) as f64 - 1_000_000.0
    }
}

#[test]
fn only_the_appended_cases_call_math_gcd_or_math_lcm_and_they_run_every_check() {
    let documents = documents();
    let mut cases = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = is_appended(&case.title);
        assert_eq!(calls_gcd_or_lcm(&case.source), new, "{}", case.title);
        if new {
            let count =
                common::assertions::protected_assertions(&parse(&case.source).unwrap()).len();
            assert!(case.expected.is_some(), "{} declares a return", case.title);
            let mut runtime = Runtime::new();
            common::check_with_count(&mut runtime, case, count)
                .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
            assert_eq!(runtime.assertions_run(), count, "{}", case.title);
            assertions += count;
            returns += 1;
        }
    }
    for title in own_titles().into_iter().flatten() {
        let matching = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .filter(|case| case.title == *title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    assert_eq!(assertions, 6);
    assert_eq!(returns, 7);
    assert_eq!(cases, 1841);
}

#[test]
fn every_appended_case_gives_what_its_helper_spelling_gives() {
    let documents = documents();
    let mut compared = 0;
    let mut calls = 0;
    for case in documents
        .iter()
        .flat_map(|(_, cases)| cases)
        .filter(|case| is_appended(&case.title))
    {
        for (written, _) in SPELLINGS {
            calls += case.source.matches(written).count();
        }
        let spelled = spelled_out(&case.source);
        assert!(!calls_gcd_or_lcm(&spelled), "{}", case.title);
        let assertions = common::assertions::protected_assertions(&parse(&case.source).unwrap());
        let spelled_assertions =
            common::assertions::protected_assertions(&parse(&spelled).unwrap());
        assert_eq!(assertions, spelled_assertions, "{}", case.title);
        for source in [&case.source, &spelled] {
            common::check_with_assertions(
                &common::Case {
                    title: case.title.clone(),
                    source: source.clone(),
                    expected: case.expected.clone(),
                },
                assertions.len(),
            )
            .unwrap_or_else(|reason| panic!("{}: {reason}\n{source}", case.title));
        }
        compared += 1;
    }
    assert_eq!(compared, 7);
    assert_eq!(calls, 20);
}

#[test]
fn the_audit_finds_every_call_and_nothing_else() {
    for source in [
        "Math.gcd(12, 18)",
        "Math.lcm()",
        "d = Math.gcd(a)",
        "$P.c = Math.lcm($P.t, 12)",
        "xs.map(x -> Math.gcd(x, 6))",
        "`${Math.lcm(4, 6)} s`",
        "`${f({a: Math.gcd(1, 2)})}`",
        "x = ok ? Math.lcm(1, 1) : 0",
    ] {
        assert!(calls_gcd_or_lcm(source), "{source}");
    }
    for source in [
        "Math.gcd",
        "f = Math.lcm",
        "gcd(3, 4)",
        "o.lcm(3, 4)",
        "Math.GCD(3, 4)",
        "Math.gcdx(3, 4)",
        "String.gcd(3, 4)",
        "\"Math.gcd(3, 4)\"",
        "# Math.lcm(3, 4)\nx = 1",
        "Math[\"gcd\"]",
        "def gcd(a, b) => a + b",
        "def lcm2(a, b) => a * b",
    ] {
        assert!(!calls_gcd_or_lcm(source), "{source}");
    }
}

#[test]
fn the_appended_cases_stand_together_between_their_neighbours() {
    let documents = documents();
    for ((_, cases), (own, (before, after))) in documents
        .iter()
        .zip(own_titles().into_iter().zip(NEIGHBOURS))
    {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} stands in its document"))
        };
        let first = position(own[0]);
        for (offset, title) in own.iter().enumerate() {
            assert_eq!(position(title), first + offset, "{title}");
        }
        assert!(
            position(before) < first,
            "{before} stands before {}",
            own[0]
        );
        assert!(
            first + own.len() <= position(after),
            "{after} stands after {}",
            own[0]
        );
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Reactive common divisors and multiples\n\n```\n")
        .expect("the language reference documents Math.gcd and Math.lcm");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[60,120]"));
    for line in [
        "[NUC 233](nuc-0233.md) adds native static `Math.gcd(value, ...)` and",
        "Math.gcd(value, ...)                     static greatest common divisor of integers, always exact; NaN outside the integers (NUC 233)",
        "Math.lcm(value, ...)                     static least common multiple of integers, exact below 2^53; NaN outside the integers (NUC 233)",
        "[common divisors and multiples contract](../nucleoid.spec.md#reactive-common-divisors-and-multiples)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Reactive common divisors and multiples\n")
        .expect("the specification states Math.gcd and Math.lcm");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/math_gcd_lcm.rs`"));
    assert!(contract.contains("[NUC 233](docs/nuc-0233.md)"));
}

#[test]
fn both_match_exact_integer_oracles_across_a_grid_of_integers() {
    let grid = grid();
    for &a in &grid {
        for &b in &grid {
            let context = format!("{a:e}, {b:e}");
            same_number(call("gcd", &[a, b]), oracle_gcd(&[a, b]), &context);
            same_number(call("lcm", &[a, b]), oracle_lcm(&[a, b]), &context);
        }
    }
    let first: Vec<f64> = grid.iter().copied().step_by(2).collect();
    for &a in &first {
        for &b in &first {
            for &c in &first {
                let context = format!("{a:e}, {b:e}, {c:e}");
                same_number(call("gcd", &[a, b, c]), oracle_gcd(&[a, b, c]), &context);
                same_number(call("lcm", &[a, b, c]), oracle_lcm(&[a, b, c]), &context);
            }
        }
    }
    let written: Vec<f64> = grid.iter().copied().step_by(3).collect();
    for &a in &written {
        for &b in &written {
            let source = format!(
                "[Math.gcd({a}, {b}), Math.lcm({a}, {b})]",
                a = literal(a),
                b = literal(b)
            );
            let expected = format!(
                "[{}, {}]",
                literal(oracle_gcd(&[a, b])),
                literal(oracle_lcm(&[a, b]))
            );
            assert_eq!(fresh(&source), fresh(&expected), "{source}");
        }
    }
}

#[test]
fn random_integers_up_to_the_largest_number_match_the_oracles() {
    let mut numbers = Numbers(0x9E37_79B9_7F4A_7C15);
    for _ in 0..20_000 {
        let values = [numbers.integer(), numbers.integer()];
        let context = format!("{values:?}");
        same_number(call("gcd", &values), oracle_gcd(&values), &context);
        same_number(call("lcm", &values), oracle_lcm(&values), &context);
    }
    let mut exact = 0;
    for _ in 0..20_000 {
        let count = numbers.next() % 6;
        let values: Vec<f64> = (0..count).map(|_| numbers.small()).collect();
        let context = format!("{values:?}");
        let multiple = call("lcm", &values);
        same_number(call("gcd", &values), oracle_gcd(&values), &context);
        same_number(multiple, oracle_lcm(&values), &context);
        let lcm = exact_small_lcm(&values);
        if lcm < 1_u128 << 53 {
            same_number(multiple, lcm as f64, &context);
            exact += 1;
        }
    }
    assert!(exact > 10_000, "{exact}");
}

#[test]
fn euclid_takes_the_worst_pairs_of_consecutive_fibonacci_numbers() {
    let mut fibonacci = vec![0.0_f64, 1.0];
    while fibonacci.len() < 79 {
        let next = fibonacci[fibonacci.len() - 1] + fibonacci[fibonacci.len() - 2];
        fibonacci.push(next);
    }
    assert_eq!(fibonacci[77].to_bits(), F77.to_bits());
    assert_eq!(fibonacci[78].to_bits(), F78.to_bits());
    let scale = power_of_two(970);
    for pair in fibonacci.windows(2).skip(1) {
        for factor in [1.0, scale] {
            let (smaller, larger) = (pair[0] * factor, pair[1] * factor);
            let context = format!("{smaller:e}, {larger:e}");
            same_number(call("gcd", &[larger, smaller]), factor, &context);
            same_number(call("gcd", &[smaller, larger]), factor, &context);
            same_number(
                call("lcm", &[larger, smaller]),
                oracle_lcm(&[larger, smaller]),
                &context,
            );
        }
    }
    assert_eq!(
        result(
            "a = 8944394323791464 * 2 ** 970\nb = 5527939700884757 * 2 ** 970\n[Math.gcd(a, b) == 2 ** 970, Math.gcd(b, a) == 2 ** 970, Math.gcd(8944394323791464, 5527939700884757)]"
        ),
        "[true,true,1.0]"
    );
}

#[test]
fn lcm_rounds_once_per_argument_and_stops_at_infinity() {
    for (source, expected) in [
        ("Math.lcm(2 ** 53 - 1, 3, 2) == 27021597764222972", "true"),
        ("Math.lcm(2, 3, 2 ** 53 - 1) == 54043195528445944", "true"),
        ("Math.lcm(2 ** 60, 3) == 3 * 2 ** 60", "true"),
        ("Math.gcd(2 ** 60, 3 * 2 ** 59) == 2 ** 59", "true"),
        ("Math.lcm(2 ** 600, 2 ** 600) == 2 ** 600", "true"),
        ("Math.lcm(2 ** 1023, 3) == 1 / 0", "true"),
        ("Math.lcm(2 ** 1023, 3, 5) == 1 / 0", "true"),
        ("Math.lcm(2 ** 1023, 3, 0)", "0.0"),
        ("Number.isNaN(Math.lcm(2 ** 1023, 3, 0.5))", "true"),
        (
            "Math.lcm(1.7976931348623157e308, 2) == 1.7976931348623157e308",
            "true",
        ),
        ("Math.lcm(1.7976931348623157e308, 3) == 1 / 0", "true"),
        (
            "Math.gcd(1.7976931348623157e308, 2 ** 971) == 2 ** 971",
            "true",
        ),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn signs_zeros_and_the_empty_calls_follow_their_identities() {
    for (source, expected) in [
        ("[Math.gcd(), Math.lcm()]", "[0.0,1.0]"),
        ("[Math.gcd(-7), Math.lcm(-7)]", "[7.0,7.0]"),
        (
            "[Math.gcd(-4, 6), Math.lcm(-4, 6), Math.gcd(-4, -6), Math.lcm(-4, -6)]",
            "[2.0,12.0,2.0,12.0]",
        ),
        (
            "[Math.gcd(12, 18), Math.gcd(12, 18, 27), Math.lcm(4, 6), Math.lcm(2, 3, 4)]",
            "[6.0,3.0,12.0,12.0]",
        ),
        (
            "[Math.gcd(0, 0), Math.gcd(0, 5), Math.lcm(0, 5), Math.lcm(-4, 0)]",
            "[0.0,5.0,0.0,0.0]",
        ),
        (
            "[1 / Math.gcd(-0), 1 / Math.gcd(-0, -0), 1 / Math.lcm(-0, 3), 1 / Math.lcm(3, -0)].map(x -> x == 1 / 0)",
            "[true,true,true,true]",
        ),
        (
            "[Math.gcd(6), Math.lcm(6), Math.gcd(6.0, 4)]",
            "[6.0,6.0,2.0]",
        ),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn every_argument_outside_the_integers_makes_both_nan() {
    for arguments in [
        "1.5, 3",
        "3, 1.5",
        "0, 1 / 0",
        "-1 / 0, 0",
        "0 / 0",
        "\"a\", 4",
        "4, {}",
        "[1, 2], 4",
        "2 ** 1023, 3, 0.5",
        "0, 0, 0 / 0",
        "0.1, 0.3",
        "1e-300, 1",
        "\"1.5\", 3",
    ] {
        let source =
            format!("[Number.isNaN(Math.gcd({arguments})), Number.isNaN(Math.lcm({arguments}))]");
        assert_eq!(result(&source), "[true,true]", "{source}");
    }
}

#[test]
fn arguments_convert_as_the_arguments_of_math_max_do() {
    let mut defined = 0;
    for (setup, kind) in KINDS {
        let calls = |argument: &str| {
            format!(
                "[Math.gcd({argument}, 4), Number.isNaN(Math.gcd({argument}, 4)), Math.lcm(6, {argument}), Number.isNaN(Math.lcm(6, {argument}))]"
            )
        };
        let written = format!("{setup}\n{}", calls(kind));
        let converted = format!("{setup}\nv = Math.max({kind})\n{}", calls("v"));
        let found = fresh(&written);
        assert_eq!(found, fresh(&converted), "{written}");
        defined += usize::from(!found.starts_with("[null"));
    }
    assert_eq!(defined, 17);
    for (source, expected) in [
        ("Math.gcd(\"12\", 18)", "6.0"),
        ("Math.gcd(true, 4)", "1.0"),
        ("Math.gcd([12], 18)", "6.0"),
        ("Math.lcm(null, 4)", "0.0"),
        ("Math.gcd(Date(12), 18)", "6.0"),
        ("Math.gcd(\" 12 \", \"18\")", "6.0"),
        ("Math.lcm([[3]], [4])", "12.0"),
        ("Math.gcd(\"\", 6)", "6.0"),
        ("Math.lcm(\"1e3\", 6)", "3000.0"),
        (
            "[Math.gcd(undefined, 4), Math.lcm(undefined, 4)]",
            "[4.0,0.0]",
        ),
        ("Math.gcd([1, 2], 4)", "null"),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn the_undefined_gate_and_argument_errors_keep_their_order() {
    for source in [
        "o = {}\nMath.gcd(o.missing, 4)",
        "o = {}\nMath.lcm(4, o.missing)",
        "o = {}\nMath.gcd(o.missing)",
        "o = {}\nMath.lcm(0, 1.5, o.missing)",
        "o = {}\nMath.gcd(0 / 0, o.missing)",
        "o = {}\nMath.lcm(0, o.missing)",
    ] {
        assert_eq!(result(source), "null", "{source}");
        assert_eq!(
            Runtime::new().run(source).unwrap(),
            Value::Undefined,
            "{source}"
        );
    }
    for source in [
        "Math.gcd(3, missing)",
        "Math.lcm(missing, 4)",
        "o = {}\nMath.gcd(o.missing, missing)",
        "o = {}\nMath.lcm(missing, o.missing)",
        "Math.gcd(1.5, missing)",
    ] {
        assert_eq!(
            failure(source),
            format!(
                "ReferenceError: missing is not defined (line {}, column 1)",
                source.lines().count()
            ),
            "{source}"
        );
    }
    let functions = "log = []\ndef first():\n    log.push(\"first\")\n    return 12\ndef second():\n    log.push(\"second\")\n    return 18\n";
    assert_eq!(
        result(&format!(
            "{functions}[Math.gcd(first(), second()), Math.lcm(second(), first()), log]"
        )),
        "[6.0,36.0,[\"first\",\"second\",\"second\",\"first\"]]"
    );
    assert_eq!(
        result(&format!(
            "{functions}o = {{}}\n[Math.lcm(o.missing, first(), second()), log]"
        )),
        "[null,[\"first\",\"second\"]]"
    );
    let mut runtime = Runtime::new();
    runtime.run(functions).unwrap();
    assert_eq!(
        runtime
            .run("Math.gcd(first(), missing, second())")
            .unwrap_err()
            .to_string(),
        "ReferenceError: missing is not defined (line 1, column 1)"
    );
    assert_eq!(json(&mut runtime, "log"), "[]");
}

#[test]
fn the_public_math_takes_gcd_and_lcm() {
    let math = builtins::math;
    for (arguments, divisor, multiple) in [
        (Vec::new(), 0.0, 1.0),
        (vec![Value::Number(12.0), Value::Number(18.0)], 6.0, 36.0),
        (vec![Value::Number(-7.0)], 7.0, 7.0),
        (vec![Value::Number(-0.0)], 0.0, 0.0),
        (
            vec![Value::string("12"), Value::Number(18.0), Value::Bool(true)],
            1.0,
            36.0,
        ),
        (
            vec![Value::List(vec![Value::Number(12.0)]), Value::Date(18)],
            6.0,
            36.0,
        ),
        (vec![Value::Null, Value::Number(4.0)], 4.0, 0.0),
    ] {
        let context = format!("{arguments:?}");
        same_number(number(math("gcd", &arguments).unwrap()), divisor, &context);
        same_number(number(math("lcm", &arguments).unwrap()), multiple, &context);
    }
    for arguments in [
        vec![Value::string("x"), Value::Number(4.0)],
        vec![
            Value::Object(ObjectId::named("unconverted")),
            Value::Number(4.0),
        ],
        vec![Value::Class("Probe".to_string())],
        vec![Value::List(vec![Value::Number(1.0), Value::Number(2.0)])],
        vec![Value::Number(f64::NAN), Value::Number(3.0)],
        vec![Value::Number(1.5), Value::Number(3.0)],
        vec![Value::Number(f64::INFINITY), Value::Number(0.0)],
        vec![Value::Number(f64::NEG_INFINITY)],
    ] {
        for name in ["gcd", "lcm"] {
            assert!(
                number(math(name, &arguments).unwrap()).is_nan(),
                "{name} {arguments:?}"
            );
        }
    }
    for arguments in [
        vec![Value::Undefined],
        vec![Value::Number(12.0), Value::Undefined],
        vec![Value::Number(0.0), Value::Undefined],
        vec![Value::Undefined, Value::Number(f64::NAN)],
    ] {
        for name in ["gcd", "lcm"] {
            assert_eq!(
                math(name, &arguments).unwrap(),
                Value::Undefined,
                "{name} {arguments:?}"
            );
        }
    }
    for name in ["GCD", "Gcd", "LCM", "Lcm", "gcf", "hcf", "lcd", "gcdx"] {
        let error = math(name, &[Value::Number(12.0), Value::Number(18.0)]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type);
        assert_eq!(error.message(), format!("Math.{name} is not a function"));
        assert_eq!(math(name, &[Value::Undefined]).unwrap(), Value::Undefined);
    }
    assert_eq!(builtins::math_constant("gcd"), None);
    assert_eq!(builtins::math_constant("lcm"), None);
}

#[test]
fn declarations_class_level_rules_mappings_and_folds_stay_live() {
    let ratio = "cement = 300\nsand = 600\ngravel = 1200\nunit = Math.gcd(cement, sand, gravel)\nassert(unit, 300)\nsand = 750\nassert(unit, 150)\ngravel = 1000\nassert(unit, 50)";
    let mut runtime = Runtime::new();
    checked(&mut runtime, ratio);
    let mut spelled = Runtime::new();
    spelled
        .run("cement = 300\nsand = 600\ngravel = 1200\nunit = Math.max(cement, sand, gravel)")
        .unwrap();
    assert_eq!(
        dependencies(&runtime, "unit"),
        dependencies(&spelled, "unit")
    );
    assert_eq!(dependencies(&runtime, "unit"), ["cement", "sand", "gravel"]);
    checked(
        &mut runtime,
        "class Gear\n$Gear.cycle = Math.lcm($Gear.teeth, 12)\nsmall = Gear(teeth=8)\nlarge = Gear(teeth=18)\nassert([small.cycle, large.cycle], [24, 36])\nlarge.teeth = 15\nassert(large.cycle, 60)\ntrain = Gear.reduce((m, gear) -> Math.lcm(m, gear.teeth), 12)\nassert(train, 120)\nGear(teeth=7)\nassert(train, 840)\nsmall.teeth = 9\nassert(train, 1260)\ncycles = Gear.map(gear -> gear.cycle)\nassert(cycles, [36, 60, 84])",
    );
    checked(
        &mut runtime,
        "depth = 240\nwidths = [360, 300]\ntiles = widths.map(width -> Math.gcd(width, depth))\nassert(tiles, [120, 60])\nwidths.push(400)\nassert(tiles, [120, 60, 80])",
    );
    checked(
        &mut runtime,
        "x = 12\ny = 18\nscaled = Math.lcm(x * 2, y)\ndef tile(a, b) => Math.gcd(a, b)\nviaFunction = tile(x, y)\nassert([scaled, viaFunction], [72, 6])\nx = 8\nassert([scaled, viaFunction], [144, 2])",
    );
}

#[test]
fn null_bindings_defer_declarations_as_for_every_math_call() {
    for (setup, declaration, write, expected) in [
        ("x = null", "d = Math.gcd(x, 4)", "x = 6", "2.0"),
        ("x = null", "d = Math.lcm(4, x)", "x = 6", "12.0"),
        ("o = {x: null}", "d = Math.gcd(o.x, 4)", "o.x = 6", "2.0"),
    ] {
        let mut written = Runtime::new();
        let mut max = Runtime::new();
        written.run(&format!("{setup}\n{declaration}")).unwrap();
        max.run(&format!(
            "{setup}\n{}",
            declaration.replace("gcd", "max").replace("lcm", "max")
        ))
        .unwrap();
        assert_eq!(json(&mut written, "d"), "null", "{declaration}");
        assert_eq!(json(&mut max, "d"), "null", "{declaration}");
        written.run(write).unwrap();
        assert_eq!(json(&mut written, "d"), expected, "{declaration}");
    }
    assert_eq!(
        result("[Math.gcd(null, 4), Math.lcm(null, 4)]"),
        "[4.0,0.0]"
    );
}

#[test]
fn explanations_and_renderings_show_the_call_as_written() {
    let mut runtime = Runtime::new();
    runtime
        .run("a = 12\nb = 18\nc = 27\nd = Math.gcd(a, b)\ne = Math.lcm(a, b, c)")
        .unwrap();
    assert_eq!(
        json(&mut runtime, "(why d)[0].rule"),
        "\"d = Math.gcd(a,b)\""
    );
    assert_eq!(json(&mut runtime, "(why d)[0].from"), "[\"a\",\"b\"]");
    assert_eq!(json(&mut runtime, "(why e)[0].holds"), "108.0");
    assert_eq!(
        json(&mut runtime, "(why e).map(step -> step.node)"),
        "[\"e\",\"a\",\"b\",\"c\"]"
    );
    assert_eq!(
        json(&mut runtime, "(affects a).map(step -> step.node)"),
        "[\"d\",\"e\"]"
    );
    assert_eq!(
        json(&mut runtime, "(affects c).map(step -> step.node)"),
        "[\"e\"]"
    );
    assert_eq!(dependencies(&runtime, "e"), ["a", "b", "c"]);
    for (source, rendered) in [
        ("d = Math.gcd(a, b)", "d=Math.gcd(a,b)"),
        ("d = Math.lcm()", "d=Math.lcm()"),
        (
            "$G.c = Math.lcm($G.t - o.t, 12)",
            "$G.c=Math.lcm($G.t-o.t,12)",
        ),
    ] {
        assert_eq!(generate_all(&parse(source).unwrap()), rendered, "{source}");
    }
}

#[test]
fn failed_updates_roll_back_through_math_gcd_and_lcm() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "p = [12]\nd = Math.gcd(p.at(0), 18)\nfailure = \"\"\ntry:\n    p = 7\ncatch error:\n    failure = error\nassert(failure, TypeError(\"number.at is not a function\"))\nassert([p, d], [[12], 6])",
    );
    checked(
        &mut runtime,
        "depth = 18\ntile = Math.gcd(12, depth)\nspan = Math.lcm(8, depth)\ntry:\n    depth = 20\n    assert([tile, span], [4, 40])\n    throw \"UNDO\"\ncatch error:\n    assert(error, \"UNDO\")\nassert([tile, span, depth], [6, 72, 18])",
    );
    checked(
        &mut runtime,
        "rooms = []\ntiles = rooms.map(room -> Math.gcd(room.width, size))\ntry:\n    rooms.push({width: 360})\ncatch error:\n    failure = error\nassert(failure, ReferenceError(\"size is not defined\"))\nassert([rooms, tiles], [[], []])\nsize = 240\nrooms.push({width: 360})\nassert(tiles, [120])",
    );
    assert_eq!(dependencies(&runtime, "span"), ["depth"]);
    assert_eq!(
        failure("p = [12]\nd = Math.gcd(p.at(0), 18)\np = 7"),
        "TypeError: number.at is not a function (line 3, column 1)"
    );
}

#[test]
fn math_gcd_and_lcm_read_in_every_statement_position() {
    for (source, expected) in [
        (
            "r = 0\ntry:\n    r = Math.gcd(3, missing)\ncatch error:\n    r = error\nr",
            "\"ReferenceError: missing is not defined\"",
        ),
        (
            "x = 12\nd = Math.gcd(x, 18)\nseen = suppose x = 9: d\n[seen, d, x]",
            "[9.0,6.0,12.0]",
        ),
        ("x = 12\n`${Math.gcd(x, 18)}!`", "\"6!\""),
        (
            "x = 12\nif Math.lcm(x, 18) == 36:\n    kind = \"met\"\nelse:\n    kind = \"apart\"\nkind",
            "\"met\"",
        ),
        (
            "x = 12\nMath.gcd(x, 18) > 4 ? \"coarse\" : \"fine\"",
            "\"coarse\"",
        ),
        (
            "def tile(a, b) => Math.gcd(a, b)\n[tile(12, 18), tile(4, 6)]",
            "[6.0,2.0]",
        ),
        (
            "def span(v):\n    return Math.lcm(v.a, v.b, v.c)\nspan({a: 2, b: 3, c: 4})",
            "12.0",
        ),
        (
            "class Pair(a, b):\n    this.a = a\n    this.b = b\n    def common() => Math.gcd(this.a, this.b)\n    def meet() => Math.lcm(self.a, self.b)\np = Pair(12, 18)\n[p.common(), p.meet()]",
            "[6.0,36.0]",
        ),
        (
            "ps = [[12, 18], [7, 5], [8, 12]]\nps.filter(p -> Math.gcd(p[0], p[1]) > 1).map(p -> Math.lcm(p[0], p[1]))",
            "[36.0,24.0]",
        ),
        (
            "ps = [[12, 18], [8, 12]]\n[ps.some(p -> Math.gcd(p[0], p[1]) == 6), ps.every(p -> Math.lcm(p[0], p[1]) >= 24)]",
            "[true,true]",
        ),
        ("i = 1\nwhile Math.gcd(i, 12) < 4:\n    i = i + 1\ni", "4.0"),
        (
            "class P(a, b):\n    this.a = a\n    this.b = b\nif Math.gcd($P.a, $P.b) > 1:\n    $P.shared = true\np = P(7, 5)\nq = P(12, 18)\n[p.shared, q.shared]",
            "[null,true]",
        ),
        ("Math.lcm(Math.gcd(12, 18), 4)", "12.0"),
        (
            "xs = [12, 18, 27]\nxs.reduce((a, b) -> Math.gcd(a, b))",
            "3.0",
        ),
        (
            "xs = [2, 3, 4]\nxs.reduce((m, x) -> Math.lcm(m, x), 1)",
            "12.0",
        ),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn a_program_that_caught_the_former_error_now_receives_a_value() {
    assert_eq!(
        result("r = \"\"\ntry:\n    r = Math.lcm(4, 6)\ncatch e:\n    r = \"caught\"\nr"),
        "12.0"
    );
    assert_eq!(
        result("r = \"\"\ntry:\n    r = Math.Lcm(4, 6)\ncatch e:\n    r = \"caught\"\nr"),
        "\"caught\""
    );
}

#[test]
fn a_class_named_math_and_other_receivers_reach_the_native_functions() {
    for (source, expected) in [
        (
            "class Math\n[Math.gcd(12, 18), Math.max(1, 2)]",
            "[6.0,2.0]",
        ),
        (
            "class Math:\n    def gcd(self, a, b):\n        return a * b\np = Math()\n[Math.gcd(3, 4), p.gcd(3, 4)]",
            "[1.0,12.0]",
        ),
        (
            "m = Math\n[(Math.gcd)(12, 18), m.gcd(12, 18), m.lcm(4, 6)]",
            "[6.0,6.0,12.0]",
        ),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn the_kept_readings_keep_their_exact_accepted_results() {
    assert_eq!(Runtime::new().run("Math.gcd").unwrap(), Value::Undefined);
    assert_eq!(Runtime::new().run("Math.lcm").unwrap(), Value::Undefined);
    for (source, expected) in [
        ("Math.gcd", "null"),
        ("f = Math.lcm\nf", "null"),
        ("typeof Math.gcd", "\"undefined\""),
        ("Math[\"gcd\"]", "null"),
        ("Math[\"lcm\"]", "null"),
        ("o = {gcd: (a, b) -> a + b}\no.gcd(3, 4)", "7.0"),
        ("o = {lcm: 5}\no.lcm", "5.0"),
        ("def gcd(a, b) => a + b\ngcd(3, 4)", "7.0"),
        ("gcd = 12\ngcd + 1", "13.0"),
        (
            "class Box:\n    def gcd(self, a, b):\n        return a * b\np = Box()\np.gcd(3, 4)",
            "12.0",
        ),
        ("x = \"lcm\"\n[x is gcd, x is lcm]", "[false,true]"),
        (
            "namespace = {gcd: (a, b) -> a * b}\ndef scoped(Math):\n    return Math.gcd(3, 4)\nscoped(namespace)",
            "12.0",
        ),
        ("u = null\nu.gcd(3)", "null"),
        ("Math.max(12, 18)", "18.0"),
        ("Math.sqrt(36)", "6.0"),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
    for (source, expected) in [
        (
            "Math.GCD(12, 18)",
            "TypeError: Math.GCD is not a function (line 1, column 1)",
        ),
        (
            "Math.Lcm(4, 6)",
            "TypeError: Math.Lcm is not a function (line 1, column 1)",
        ),
        (
            "Math.gcf(12, 18)",
            "TypeError: Math.gcf is not a function (line 1, column 1)",
        ),
        (
            "String.gcd(12, 18)",
            "TypeError: String.gcd is not a function (line 1, column 1)",
        ),
        (
            "x = 12\ny = x.gcd(18)",
            "TypeError: number.gcd is not a function (line 2, column 1)",
        ),
        (
            "true.lcm(1)",
            "TypeError: boolean.lcm is not a function (line 1, column 1)",
        ),
        (
            "\"ab\".gcd(1)",
            "TypeError: ab.gcd is not a function (line 1, column 1)",
        ),
        (
            "xs = [12, 18]\ny = xs.lcm()",
            "TypeError: xs.lcm is not a function (line 2, column 1)",
        ),
        (
            "class Box\nBox.gcd(1)",
            "TypeError: Box.gcd is not a function (line 2, column 1)",
        ),
        (
            "gcd(3, 4)",
            "ReferenceError: gcd is not defined (line 1, column 1)",
        ),
        (
            "lcm(3, 4)",
            "ReferenceError: lcm is not defined (line 1, column 1)",
        ),
        (
            "Math.gcd = 1",
            "ReferenceError: Math is not defined (line 1, column 1)",
        ),
        (
            "Math = 7\nMath.gcd(12, 18)",
            "TypeError: number.gcd is not a function (line 2, column 1)",
        ),
        (
            "xs = [12, 18]\nxs.reduce(Math.gcd)",
            "TypeError: reduce expects a function (line 2, column 1)",
        ),
        (
            "Math.random()",
            "TypeError: Math.random is not supported (line 1, column 1)",
        ),
        (
            "Math.toDegrees(3)",
            "TypeError: Math.toDegrees is not a function (line 1, column 1)",
        ),
    ] {
        assert_eq!(failure(source), expected, "{source}");
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "nucleoid-math-gcd-lcm-{label}-{}.nuc",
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
fn files_checks_graphs_and_repl_sessions_run_math_gcd_and_lcm() {
    let program = "class Gear\n$Gear.cycle = Math.lcm($Gear.teeth, 12)\nsmall = Gear(teeth=8)\nlarge = Gear(teeth=18)\ndepth = 240\nwidths = [360, 300]\ntiles = widths.map(w -> Math.gcd(w, depth))\nlarge.teeth = 15\nwidths.push(400)\n[small.cycle, large.cycle, tiles, Math.gcd(12, 18, 27), Math.lcm()]";
    let spelled = format!(
        "{HELPERS}{}",
        program
            .replace("Math.lcm($Gear.teeth, 12)", "l($Gear.teeth, 12)")
            .replace("Math.gcd(w, depth)", "g(w, depth)")
            .replace("Math.gcd(12, 18, 27)", "g(g(12, 18), 27)")
            .replace("Math.lcm()", "1")
    );
    assert!(!calls_gcd_or_lcm(&spelled), "{spelled}");
    let file = SourceFile::new("file");
    for options in [&[][..], &["--json"][..]] {
        let written = file.run(program, options);
        let accepted = file.run(&spelled, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(written.stderr.is_empty(), "{options:?} {written:?}");
        assert_eq!(written.stdout, accepted.stdout, "{options:?}");
    }
    assert_eq!(
        String::from_utf8(file.run(program, &["--json"]).stdout).unwrap(),
        "[24.0,60.0,[120.0,60.0,80.0],3.0,1.0]\n"
    );
    assert_eq!(
        String::from_utf8(file.run(program, &[]).stdout).unwrap(),
        "24,60,120,60,80,3,1\n"
    );
    for source in [program, "Math.gcd(3, missing)\n", "x = Math.lcm(1.5)\n"] {
        let checked = file.run(source, &["--check"]);
        assert!(checked.status.success(), "{source} {checked:?}");
        assert!(checked.stdout.is_empty(), "{source} {checked:?}");
        assert!(checked.stderr.is_empty(), "{source} {checked:?}");
    }
    let graph = String::from_utf8(
        file.run("a = 12\nb = 18\nd = Math.gcd(a, b)\nd", &["--graph"])
            .stdout,
    )
    .unwrap();
    assert!(graph.contains("d [variable]\n    reads    a, b"), "{graph}");
    for (source, message) in [
        (
            "Math.gcd(3, missing)\n",
            "ReferenceError: missing is not defined (line 1, column 1)\n",
        ),
        (
            "x = 1\nMath.GCD(3)\n",
            "TypeError: Math.GCD is not a function (line 2, column 1)\n",
        ),
    ] {
        let failed = file.run(source, &["--json"]);
        assert!(!failed.status.success(), "{failed:?}");
        assert_eq!(String::from_utf8(failed.stderr).unwrap(), message);
    }
    let structured = file.run("Math.lcm(4, missing)\n", &["--error-format", "json"]);
    let accepted = file.run("Math.max(4, missing)\n", &["--error-format", "json"]);
    assert!(!structured.status.success(), "{structured:?}");
    assert!(!structured.stderr.is_empty(), "{structured:?}");
    assert_eq!(structured.stderr, accepted.stderr);
    let session = "depth = 240\nwidths = [360, 300]\ntiles = widths.map(w -> Math.gcd(w, depth))\ntiles\nwidths.push(400)\ntiles\nMath.lcm(4, 6)\nMath.gcd()\nMath.lcm(2 ** 1023, 3) > 1e308\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[120.0,60.0]\n3.0\n[120.0,60.0,80.0]\n12.0\n0.0\ntrue\n"
            } else {
                "120,60\n3\n120,60,80\n12\n0\ntrue\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
        }
    }
    let failing = repl("Math.gcd(missing)\nMath.lcm(4, 6)\n.exit\n", &["--plain"]);
    assert!(failing.status.success(), "{failing:?}");
    assert_eq!(
        String::from_utf8(failing.stderr).unwrap(),
        "ReferenceError: missing is not defined (line 1, column 1)\n"
    );
    let stdout = String::from_utf8(failing.stdout).unwrap();
    assert!(stdout.contains("12\n"), "{stdout}");
}

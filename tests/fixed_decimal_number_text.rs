mod common;

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid writes a price and its change to two decimals with toFixed",
    "Nucleoid keeps every party's share of the votes live with toFixed in a class level rule",
    "Nucleoid follows the number of decimals that a scale shows with toFixed",
    "Nucleoid rounds the exact value and halves away from zero with toFixed",
];
const REFERENCE_TITLE: &str = "Nucleoid shows the speed of a sprint to one decimal with toFixed";
const FEATURES_TITLE: &str = "Fixed-decimal texts show the prices of 1, 6 and 12 cans";
const EXAMPLES_TITLE: &str = "Fixed-decimal texts show a temperature on both scales";

const DIGITS_ERROR: &str = "toFixed expects a whole number from 0 to 100";
const MOST_DIGITS: usize = 100;
const BANNER_END: &str = "Type .help for available commands.\n";

const NODE_AND_BUN: &str = "\
number 0 1 2 3 7 20
0.05 0 0.1 0.05 0.050 0.0500000 0.05000000000000000278
0.25 0 0.3 0.25 0.250 0.2500000 0.25000000000000000000
0.35 0 0.3 0.35 0.350 0.3500000 0.34999999999999997780
0.45 0 0.5 0.45 0.450 0.4500000 0.45000000000000001110
0.95 1 0.9 0.95 0.950 0.9500000 0.94999999999999995559
1.45 1 1.4 1.45 1.450 1.4500000 1.44999999999999995559
2.55 3 2.5 2.55 2.550 2.5500000 2.54999999999999982236
4.35 4 4.3 4.35 4.350 4.3500000 4.34999999999999964473
9.95 10 9.9 9.95 9.950 9.9500000 9.94999999999999928946
0.615 1 0.6 0.61 0.615 0.6150000 0.61499999999999999112
1.005 1 1.0 1.00 1.005 1.0050000 1.00499999999999989342
1.115 1 1.1 1.11 1.115 1.1150000 1.11499999999999999112
1.255 1 1.3 1.25 1.255 1.2550000 1.25499999999999989342
8.345 8 8.3 8.35 8.345 8.3450000 8.34500000000000063949
10.235 10 10.2 10.23 10.235 10.2350000 10.23499999999999943157
0.5 1 0.5 0.50 0.500 0.5000000 0.50000000000000000000
1.5 2 1.5 1.50 1.500 1.5000000 1.50000000000000000000
2.5 3 2.5 2.50 2.500 2.5000000 2.50000000000000000000
9.5 10 9.5 9.50 9.500 9.5000000 9.50000000000000000000
0.1 0 0.1 0.10 0.100 0.1000000 0.10000000000000000555
0.7 1 0.7 0.70 0.700 0.7000000 0.69999999999999995559
0.999 1 1.0 1.00 0.999 0.9990000 0.99899999999999999911
19.99 20 20.0 19.99 19.990 19.9900000 19.98999999999999843681
99.995 100 100.0 100.00 99.995 99.9950000 99.99500000000000454747
999.9995 1000 1000.0 1000.00 1000.000 999.9995000 999.99950000000001182343
123.456 123 123.5 123.46 123.456 123.4560000 123.45600000000000306954
12345.6789 12346 12345.7 12345.68 12345.679 12345.6789000 12345.67890000000079453457
3.141592653589793 3 3.1 3.14 3.142 3.1415927 3.14159265358979311600
0.30000000000000004 0 0.3 0.30 0.300 0.3000000 0.30000000000000004441
0.0005 0 0.0 0.00 0.001 0.0005000 0.00050000000000000001
0.000001 0 0.0 0.00 0.000 0.0000010 0.00000100000000000000
1e-7 0 0.0 0.00 0.000 0.0000001 0.00000010000000000000
1.23e-10 0 0.0 0.00 0.000 0.0000000 0.00000000012300000000
5e-324 0 0.0 0.00 0.000 0.0000000 0.00000000000000000000
7 7 7.0 7.00 7.000 7.0000000 7.00000000000000000000
100 100 100.0 100.00 100.000 100.0000000 100.00000000000000000000
2251799813685248.5 2251799813685249 2251799813685248.5 2251799813685248.50 2251799813685248.500 2251799813685248.5000000 2251799813685248.50000000000000000000
9007199254740993 9007199254740992 9007199254740992.0 9007199254740992.00 9007199254740992.000 9007199254740992.0000000 9007199254740992.00000000000000000000
1.23e20 123000000000000000000 123000000000000000000.0 123000000000000000000.00 123000000000000000000.000 123000000000000000000.0000000 123000000000000000000.00000000000000000000
123456789012345680000 123456789012345683968 123456789012345683968.0 123456789012345683968.00 123456789012345683968.000 123456789012345683968.0000000 123456789012345683968.00000000000000000000
999999999999999900000 999999999999999868928 999999999999999868928.0 999999999999999868928.00 999999999999999868928.000 999999999999999868928.0000000 999999999999999868928.00000000000000000000";

type Outcome = Result<serde_json::Value, (ErrorKind, String)>;

#[derive(Deserialize)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

struct Draws(u64);

impl Draws {
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }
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

fn outcome_in(runtime: &mut Runtime, source: &str) -> Outcome {
    match runtime.run(source) {
        Ok(value) => {
            let text = runtime.serialize_json(&value).unwrap();
            Ok(integral(serde_json::from_str(&text).unwrap()))
        }
        Err(error) => Err((error.kind(), error.message())),
    }
}

fn evaluate(source: &str) -> serde_json::Value {
    outcome_in(&mut Runtime::new(), source).unwrap_or_else(|error| panic!("{source}\n{error:?}"))
}

fn assert_values(rows: &[(&str, serde_json::Value)]) {
    for (source, expected) in rows {
        assert_eq!(evaluate(source), *expected, "{source}");
    }
}

fn written(calls: &[(f64, usize)]) -> Vec<String> {
    calls
        .chunks(400)
        .flat_map(|chunk| {
            let calls: Vec<String> = chunk
                .iter()
                .map(|(number, digits)| format!("({number:?}).toFixed({digits})"))
                .collect();
            let texts = evaluate(&format!("[{}]", calls.join(", ")));
            serde_json::from_value::<Vec<String>>(texts).unwrap()
        })
        .collect()
}

fn pointed(whole: &str, digits: usize) -> String {
    let padded = format!("{whole:0>width$}", width = digits + 1);
    let (before, after) = padded.split_at(padded.len() - digits);
    if after.is_empty() {
        before.to_string()
    } else {
        format!("{before}.{after}")
    }
}

fn multiply(decimal: &mut Vec<u64>, factor: u64) {
    let mut carry = 0;
    for digit in decimal.iter_mut() {
        let product = *digit * factor + carry;
        *digit = product % 10;
        carry = product / 10;
    }
    while carry > 0 {
        decimal.push(carry % 10);
        carry /= 10;
    }
}

fn exact_decimal(number: f64) -> (Vec<u64>, usize) {
    let bits = number.abs().to_bits();
    let fraction = bits & ((1 << 52) - 1);
    let (mantissa, exponent) = match bits >> 52 {
        0 => (fraction, -1074),
        biased => (fraction | (1 << 52), i64::try_from(biased).unwrap() - 1075),
    };
    let mut decimal = vec![1];
    multiply(&mut decimal, mantissa);
    for _ in 0..exponent.abs() {
        multiply(&mut decimal, if exponent < 0 { 5 } else { 2 });
    }
    (decimal, usize::try_from(-exponent).unwrap_or(0))
}

fn schoolbook(number: f64, digits: usize) -> String {
    let (mut decimal, places) = exact_decimal(number);
    decimal.resize(decimal.len().max(places + 1), 0);
    let mut kept = vec![0; digits.saturating_sub(places)];
    kept.extend(decimal.drain(places.saturating_sub(digits)..));
    if decimal.last().is_some_and(|dropped| *dropped >= 5) {
        let nines = kept.iter().take_while(|digit| **digit == 9).count();
        kept[..nines].fill(0);
        match kept.get_mut(nines) {
            Some(digit) => *digit += 1,
            None => kept.push(1),
        }
    }
    let whole: String = kept.iter().rev().map(u64::to_string).collect();
    let text = pointed(whole.trim_start_matches('0'), digits);
    if number < 0.0 {
        format!("-{text}")
    } else {
        text
    }
}

fn assert_schoolbook(calls: &[(f64, usize)]) -> Vec<String> {
    let texts = written(calls);
    assert_eq!(texts.len(), calls.len());
    for (&(number, digits), text) in calls.iter().zip(&texts) {
        assert_eq!(*text, schoolbook(number, digits), "{number:?} {digits}");
    }
    texts
}

fn documents() -> [Vec<common::Case>; 4] {
    [
        common::cases(include_str!("../nucleoid.spec.md")),
        common::cases(include_str!("reference.md")),
        common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
    ]
}

fn section(document: &str, heading: &str) -> String {
    let document = document.replace("\r\n", "\n");
    let (_, section) = document
        .split_once(&format!("\n{heading}\n"))
        .unwrap_or_else(|| panic!("{heading}"));
    let level = heading.split(' ').next().unwrap();
    let end = section
        .find(&format!("\n{level} "))
        .unwrap_or(section.len());
    section[..end].to_string()
}

#[test]
fn both_javascript_engines_write_the_same_texts() {
    let mut rows = NODE_AND_BUN.lines().map(|line| line.split(' '));
    let digits: Vec<&str> = rows.next().unwrap().skip(1).collect();
    let mut compared = 0;
    for mut row in rows {
        let number = row.next().unwrap();
        for (digits, text) in digits.iter().zip(row) {
            let calls = format!("[{number}.toFixed({digits}), (-{number}).toFixed({digits})]");
            assert_eq!(
                evaluate(&calls),
                json!([text, format!("-{text}")]),
                "{calls}"
            );
            compared += 1;
        }
    }
    assert_eq!(compared, 41 * 6);
}

#[test]
fn a_tie_goes_away_from_zero_at_every_digit_count_and_its_neighbors_do_not_tie() {
    let mut calls = Vec::new();
    for digits in 0..=MOST_DIGITS {
        for odd in [1_u32, 3, 5, 99, 1_048_577, u32::MAX] {
            let tie = (0..=digits).fold(f64::from(odd), |value, _| value / 2.0);
            for number in [tie, -tie] {
                let bits = number.to_bits();
                for bits in [bits - 1, bits, bits + 1] {
                    calls.push((f64::from_bits(bits), digits));
                }
            }
        }
    }
    let texts = assert_schoolbook(&calls);
    for texts in texts.chunks(6) {
        let (above_zero, below_zero) = texts.split_at(3);
        assert_ne!(above_zero[0], above_zero[1]);
        for (text, mirrored) in above_zero.iter().zip(below_zero) {
            assert_eq!(*mirrored, format!("-{text}"));
        }
    }
}

#[test]
fn a_text_is_the_nearest_whole_number_of_its_last_digit() {
    let mut draws = Draws(285);
    let mut calls = Vec::new();
    let mut nearest = Vec::new();
    let mut ties = 0;
    for halvings in 0..=40 {
        for digits in 0..=20 {
            for bits in [6, 18, 36, 53] {
                let numerator = draws.draw() >> (64 - bits);
                let scaled = u128::from(numerator) * 10_u128.pow(u32::try_from(digits).unwrap());
                let whole = (2 * scaled + (1 << halvings)) >> (halvings + 1);
                ties += usize::from(2 * scaled % (2 << halvings) == 1 << halvings);
                calls.push((numerator as f64 / (1_u64 << halvings) as f64, digits));
                nearest.push(pointed(&whole.to_string(), digits));
            }
        }
    }
    assert_eq!(written(&calls), nearest);
    assert!(ties > 50, "{ties}");
}

#[test]
fn a_number_of_any_size_is_rounded_from_its_exact_value() {
    let mut draws = Draws(2026);
    let mut calls = Vec::new();
    while calls.len() < 1000 {
        let number = f64::from_bits(draws.draw());
        if number.is_finite() {
            calls.push((number, usize::try_from(draws.draw() % 101).unwrap()));
        }
    }
    for number in [
        0.0,
        5e-324,
        f64::MIN_POSITIVE,
        999_999_999_999_999_868_928.0,
        1e21,
        1.5e300,
        f64::MAX,
    ] {
        for digits in [0, 1, 2, MOST_DIGITS] {
            calls.extend([(number, digits), (-number, digits)]);
        }
    }
    assert_schoolbook(&calls);
}

#[test]
fn only_a_number_below_zero_gets_a_minus() {
    assert_values(&[
        ("(-0).toFixed(2)", json!("0.00")),
        ("(0 * -5).toFixed()", json!("0")),
        ("(-0.001).toFixed(2)", json!("-0.00")),
        ("(-0.005).toFixed(2)", json!("-0.01")),
        ("(-0.4).toFixed()", json!("-0")),
        ("(-5e-324).toFixed(3)", json!("-0.000")),
        ("(-1e22).toFixed()", json!("-10000000000000000000000")),
        ("-2.5.toFixed(0)", json!(-3)),
    ]);
}

#[test]
fn a_number_that_is_not_finite_keeps_its_name() {
    for (number, name) in [
        ("(0 / 0)", "NaN"),
        ("(1 / 0)", "Infinity"),
        ("(-1 / 0)", "-Infinity"),
    ] {
        for digits in ["", "0", "2", "100"] {
            let source = format!("[{number}.toFixed({digits}), {number}.toString()]");
            assert_eq!(evaluate(&source), json!([name, name]), "{source}");
        }
    }
}

#[test]
fn every_example_of_the_contract_gives_the_text_it_shows() {
    let contract = section(
        include_str!("../nucleoid.spec.md"),
        "## Reactive fixed-decimal number text",
    );
    let examples = [
        ("12.5.toFixed(2)", json!("12.50")),
        ("7.toFixed(2)", json!("7.00")),
        ("(0.1 + 0.2).toFixed(2)", json!("0.30")),
        ("2.5.toFixed(0)", json!("3")),
        ("(-2.5).toFixed(0)", json!("-3")),
        ("1.005.toFixed(2)", json!("1.00")),
        ("1.115.toFixed(2)", json!("1.11")),
        ("0.1.toFixed(20)", json!("0.10000000000000000555")),
        ("(-0.001).toFixed(2)", json!("-0.00")),
        ("(-0).toFixed(2)", json!("0.00")),
        ("2.6.toFixed()", json!("3")),
        ("-2.5.toFixed(0)", json!(-3)),
        ("1e21.toFixed(2)", json!("1000000000000000000000.00")),
        ("10.toFixed(1) < 9.toFixed(1)", json!(true)),
    ];
    for (call, _) in &examples {
        assert!(contract.contains(&format!("`{call}`")), "{call}");
    }
    assert_values(&examples);
}

#[test]
fn the_digits_are_a_whole_number_from_0_to_100() {
    for digits in 0..=MOST_DIGITS {
        let text = evaluate(&format!("1.5.toFixed({digits})"));
        let after = text
            .as_str()
            .unwrap()
            .split_once('.')
            .map(|(_, after)| after.len());
        assert_eq!(after, (digits > 0).then_some(digits), "{text}");
    }
    assert_values(&[
        ("1.5.toFixed()", json!("2")),
        ("1.5.toFixed(-0)", json!("2")),
        ("1.5.toFixed(2.0)", json!("1.50")),
        ("1.5.toFixed(1 + 1)", json!("1.50")),
        ("1.5.toFixed([1, 2].length)", json!("1.50")),
        ("1.5.toFixed(1e2) == 1.5.toFixed(100)", json!(true)),
        (
            "digits = {shown: 3}\n1.5.toFixed(digits.shown)",
            json!("1.500"),
        ),
    ]);
}

#[test]
fn any_other_digits_raise_one_error_at_their_statement() {
    let digits = [
        "-1",
        "-0.5",
        "0.1",
        "1.5",
        "100.5",
        "101",
        "1e300",
        "0 / 0",
        "1 / 0",
        "-1 / 0",
        "\"2\"",
        "\"\"",
        "true",
        "false",
        "null",
        "[2]",
        "{}",
        "o",
        "o.missing",
        "item",
        "x -> 2",
        "/2/",
        "Date(2)",
    ];
    for digits in digits {
        for number in ["2.5", "(0 / 0)", "(1 / 0)"] {
            let source =
                format!("class Item\nitem = Item()\no = {{}}\ntext = {number}.toFixed({digits})");
            let error = Runtime::new().run(&source).expect_err(&source);
            assert_eq!(error.kind(), ErrorKind::Type, "{source}");
            assert_eq!(error.message(), DIGITS_ERROR, "{source}");
            assert_eq!(error.position(), Some(Position::new(4, 1)), "{source}");
        }
    }
}

#[test]
fn the_receiver_comes_first_then_every_argument_then_the_digits_are_checked() {
    let note = "log = []\ndef note(value):\n    log.push(value)\n    return value\n";
    assert_eq!(
        evaluate(&format!(
            "{note}text = note(2.5).toFixed(note(1), note(\"x\"), note(null)).value\n[text, log]"
        )),
        json!(["2.5", [2.5, 1, "x", null]])
    );
    assert_eq!(
        evaluate(&format!(
            "{note}nothing = null\n[nothing.toFixed(note(1)), log]"
        )),
        json!([null, []])
    );
    for (source, kind, message) in [
        (
            "gone.toFixed(missing)",
            ErrorKind::Reference,
            "gone is not defined",
        ),
        (
            "5.toFixed(missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "5.toFixed(101, missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "(0 / 0).toFixed(\"2\", missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        ("5.toFixed(101, 2)", ErrorKind::Type, DIGITS_ERROR),
    ] {
        assert_eq!(
            outcome_in(&mut Runtime::new(), source),
            Err((kind, message.to_string())),
            "{source}"
        );
    }
}

#[test]
fn arguments_work_as_in_every_call() {
    assert_values(&[
        (
            "[2.5.toFixed(1, 9), 2.5.toFixed(1, \"x\")]",
            json!(["2.5", "2.5"]),
        ),
        (
            "x = 2.345\n[x.toFixed(1; 2), x.toFixed(0;)]",
            json!([["2.3", "2.35"], ["2"]]),
        ),
        ("[5.toFixed(n = 2), n]", json!(["5.00", 2])),
        (
            "o = {}\n[5.toFixed(o.a = 1, o.b = 3), o.a, o.b]",
            json!(["5.0", 1, 3]),
        ),
        (
            "o = {}\ntry: 5.toFixed(o.a = 101)\ncatch error: seen = error\n[seen, typeof o.a]",
            json!([format!("TypeError: {DIGITS_ERROR}"), "undefined"]),
        ),
    ]);
}

#[test]
fn a_number_answers_wherever_it_comes_from() {
    assert_values(&[
        (
            "[.5.toFixed(1), 1e3.toFixed(1), 5.0.toFixed(1), 2.5E1.toFixed(2)]",
            json!(["0.5", "1000.0", "5.0", "25.00"]),
        ),
        (
            "x = 2.25\n[x.toFixed(1), (x).toFixed(1), (x * 2).toFixed(2), x.value.toFixed(3)]",
            json!(["2.3", "2.3", "4.50", "2.250"]),
        ),
        (
            "o = {rate: {now: 0.07}}\nxs = [1, 2.25]\n[o.rate.now.toFixed(1), o[\"rate\"].now.toFixed(3), xs[1].toFixed(1), xs[-2].toFixed(1), xs.length.toFixed(1)]",
            json!(["0.1", "0.070", "2.3", "1.0", "2.0"]),
        ),
        (
            "def half(n) => n / 2\n[half(5).toFixed(2), Math.PI.toFixed(4), Number(\"2.5\").toFixed(2), [1, 2, 4].average().toFixed(2)]",
            json!(["2.50", "3.1416", "2.50", "2.33"]),
        ),
        (
            "x = 1\nx = 2\nx = 3\n[x@first.toFixed(1), x@previous.toFixed(1), x@last.toFixed(1)]",
            json!(["1.0", "2.0", "3.0"]),
        ),
        (
            "class Item(price):\n    this.price = price\n    this.tag = this.price.toFixed(2)\n    def show(digits):\n        return this.price.toFixed(digits)\nitem = Item(4)\n[item.tag, item.show(1), item.price.toFixed(3)]",
            json!(["4.00", "4.0", "4.000"]),
        ),
        (
            "def tag(n) => n.toFixed(1)\n[[1, 2.25].map(x -> x.toFixed(1)), [1, 2.25].map(tag), [1, 2.25].map(lambda x: x.toFixed(1))]",
            json!([["1.0", "2.3"], ["1.0", "2.3"], ["1.0", "2.3"]]),
        ),
        ("x = 1\nx .= toFixed(2)\nx", json!("1.00")),
        (
            "x = 2.5\n[`${x.toFixed(2)}`, \"{{x.toFixed(2)}}\", f\"{x.toFixed(2)}\"]",
            json!(["2.50", "2.50", "2.50"]),
        ),
    ]);
}

#[test]
fn every_other_receiver_keeps_its_reading() {
    for (receiver, message) in [
        ("\"5\"", "5.toFixed is not a function"),
        ("true", "boolean.toFixed is not a function"),
        ("xs", "xs.toFixed is not a function"),
        ("Date(5)", "Date.toFixed is not a function"),
        ("/a/", "toFixed is not a function"),
        ("(x -> x)", "function.toFixed is not a function"),
        ("A", "A.toFixed is not a function"),
        ("Math", "Math.toFixed is not a function"),
        ("Number", "Number.toFixed is not a function"),
    ] {
        for arguments in ["1", "101", ""] {
            let source = format!("class A\nxs = [1]\n{receiver}.toFixed({arguments})");
            let error = Runtime::new().run(&source).expect_err(&source);
            assert_eq!(error.kind(), ErrorKind::Type, "{source}");
            assert_eq!(error.message(), message, "{source}");
            assert_eq!(error.position(), Some(Position::new(3, 1)), "{source}");
        }
    }
    assert_values(&[
        (
            "class A\na = A()\no = {}\n[a.toFixed(1), o.toFixed(missing), null.toFixed(1), o.x.toFixed(missing)]",
            json!([null, null, null, null]),
        ),
        (
            "class A:\n    def toFixed(d): return \"own \" + d\na = A()\no = {toFixed: d -> \"mine \" + d}\n[a.toFixed(300), o.toFixed(\"x\")]",
            json!(["own 300", "mine x"]),
        ),
        (
            "def toFixed(x, d) => \"free \" + d\n[toFixed(1, 2), 1.toFixed(2)]",
            json!(["free 2", "1.00"]),
        ),
        (
            "toFixed = 2\n[toFixed, 1.toFixed(toFixed), toFixed.toFixed(1)]",
            json!([2, "1.00", "2.0"]),
        ),
    ]);
}

#[test]
fn without_a_call_a_number_has_no_such_member() {
    assert_values(&[
        (
            "x = 2.5\n[x.toFixed, typeof x.toFixed]",
            json!([null, "undefined"]),
        ),
        ("[1, 2.5].map(.toFixed)", json!([null, null])),
    ]);
    assert_eq!(
        outcome_in(&mut Runtime::new(), "x = 5\nx.toFixed = 7"),
        Err((
            ErrorKind::Type,
            "Cannot assign 'toFixed' on number".to_string()
        ))
    );
}

#[test]
fn a_text_follows_its_number_and_its_digits() {
    assert_values(&[
        (
            "x = 1\nd = 2\ntext = x.toFixed(d)\nseen = []\nseen.push(text)\nx = 2.5\nseen.push(text)\nd = 0\nseen.push(text)\nx = -7.25\nd = 1\nseen.push(text)\nseen",
            json!(["1.00", "2.50", "3", "-7.3"]),
        ),
        ("n = 1\ntext = n.toFixed(n)\nn = 3\ntext", json!("3.000")),
        (
            "x = 1\nd = 0\nruns = 0\ndef count(value):\n    runs := runs + 1\n    return value\ntext = count(x).toFixed(d)\ntogether:\n    x = 2.5\n    d = 2\n[text, runs]",
            json!(["2.50", 2]),
        ),
        (
            "x = 1\ntext = x.toFixed(1)\nnow := x.toFixed(1)\nfirst = text.value\nx = 2\nx = 3\n[text, now, first, text@first, text@previous]",
            json!(["3.0", "1.0", "1.0", "1.0", "2.0"]),
        ),
        (
            "x = 1\ntext = x.toFixed(2)\ntried = suppose x = 9: text\n[tried, text]",
            json!(["9.00", "1.00"]),
        ),
        (
            "x = 1\n{\n  y = x + 1\n  text = y.toFixed(1)\n}\nx = 4\ntext",
            json!("5.0"),
        ),
        (
            "rate = 0.5\ndef show(n) => (n * rate).toFixed(2)\ntext = show(3)\nprices = [1, 2].map(n -> (n * rate).toFixed(1))\nrate = 2\n[text, prices]",
            json!(["6.00", ["2.0", "4.0"]]),
        ),
        (
            "xs = [1, 2.25]\nline = xs.map(x -> x.toFixed(1)).join(\" \")\nxs.push(3)\nline",
            json!("1.0 2.3 3.0"),
        ),
        (
            "x = 1\nif x.toFixed(1) == \"2.0\": hit = \"yes\"\nelse: hit = \"no\"\nfirst = hit.value\nx = 2\n[first, hit]",
            json!(["no", "yes"]),
        ),
        (
            "o = {}\ntext = o.price.toFixed(2)\nfirst = text.value\no.price = 3\nthird = text.value\no.price = null\n[first, third, text]",
            json!([null, "3.00", null]),
        ),
    ]);
}

#[test]
fn a_class_level_rule_writes_the_text_of_every_instance() {
    assert_values(&[
        (
            "class Item\nearly = Item(price=3)\n$Item.tag = $Item.price.toFixed(2)\nlate = Item(price=0.1 + 0.2)\nearly.price = 2.25\n[early.tag, late.tag]",
            json!(["2.25", "0.30"]),
        ),
        (
            "class Sensor(this.raw, this.digits)\n$Sensor.text = $Sensor.raw.toFixed($Sensor.digits)\na = Sensor(20.456, 1)\nb = Sensor(20.456, 2)\na.digits = 0\nb.raw = 7\n[a.text, b.text]",
            json!(["20", "7.00"]),
        ),
        (
            "class Item\n$Item.tag = $Item.price.toFixed(1)\nitem = Item()\nfirst = item.tag.value\nitem.price = 3\n[first, item.tag]",
            json!([null, "3.0"]),
        ),
        (
            "digits = 1\nclass Item(this.price)\n$Item.tag = $Item.price.toFixed(digits)\nItem(1)\nItem(2.25)\ntags = Item.map(item -> item.tag).join(\" \")\ndigits = 2\nItem(3)\ntags",
            json!("1.00 2.25 3.00"),
        ),
    ]);
}

#[test]
fn a_write_that_makes_the_call_fail_is_rolled_back() {
    let digits = format!("TypeError: {DIGITS_ERROR}");
    for (write, message) in [
        ("d = -1", digits.as_str()),
        ("d = 101", &digits),
        ("d = 1.5", &digits),
        ("d = \"2\"", &digits),
        ("d = null", &digits),
        ("x = \"a\"", "TypeError: a.toFixed is not a function"),
        ("x = true", "TypeError: boolean.toFixed is not a function"),
        ("x = [1]", "TypeError: x.toFixed is not a function"),
    ] {
        let mut runtime = Runtime::new();
        let mut step = |source: &str| outcome_in(&mut runtime, source);
        let state = "[x, d, text, other]";
        step("x = 1.25\nd = 1\ntext = x.toFixed(d)\nother = x + d").unwrap();
        let before = step(state).unwrap();
        assert_eq!(before, json!([1.25, 1, "1.3", 2.25]));
        let (kind, reason) = step(write).unwrap_err();
        assert_eq!(kind, ErrorKind::Type, "{write}");
        assert_eq!(format!("TypeError: {reason}"), message, "{write}");
        assert_eq!(step(state).unwrap(), before, "{write}");
        let caught = format!("try: {write}\ncatch error: seen = error\nseen");
        assert_eq!(step(&caught).unwrap(), json!(message), "{write}");
        assert_eq!(step(state).unwrap(), before, "{write}");
        assert_eq!(
            step("x = 2\nd = 3\ntext").unwrap(),
            json!("2.000"),
            "{write}"
        );
    }
}

#[test]
fn a_value_without_the_call_gives_null_until_the_next_number() {
    for write in ["x = null", "x = {}", "class A\nx = A()"] {
        for start in [
            format!("{write}\ntext = x.toFixed(1)"),
            format!("x = 1\ntext = x.toFixed(1)\n{write}"),
        ] {
            let source = format!("{start}\ngone = text.value\nx = 2\n[gone, text]");
            assert_eq!(evaluate(&source), json!([null, "2.0"]), "{source}");
        }
    }
}

#[test]
fn a_declaration_depends_on_what_the_call_reads_and_on_nothing_else() {
    let mut runtime = Runtime::new();
    runtime
        .run("x = 5\nd = 1\ntext = x.toFixed(d)\nplain = x.toFixed(2)\nclass Item(this.price)\n$Item.tag = $Item.price.toFixed(d)\nitem = Item(3)")
        .unwrap();
    let reads: Vec<String> = runtime
        .graph
        .nodes()
        .map(|node| {
            let read: Vec<&str> = node.dependencies.iter().map(NodeKey::as_str).collect();
            format!("{}: {}", node.key, read.join(" "))
        })
        .collect();
    assert_eq!(
        reads,
        [
            "x: ",
            "d: ",
            "text: x d",
            "plain: x",
            "$Item: ",
            "item: ",
            "item.price: ",
            "item.tag: item.price d"
        ]
    );
}

#[test]
fn why_and_affects_show_the_call_as_written() {
    let program = "x = 5\nd = 1\ntext = x.toFixed(d)\n";
    let text = json!({"from": ["x", "d"], "holds": "5.0", "node": "text", "rule": "text = x.toFixed(d)", "state": "derived"});
    assert_eq!(
        evaluate(&format!("{program}why text")),
        json!([
            text,
            {"from": [], "holds": 5, "node": "x", "rule": "x = 5", "state": "stated"},
            {"from": [], "holds": 1, "node": "d", "rule": "d = 1", "state": "stated"}
        ])
    );
    for name in ["x", "d"] {
        assert_eq!(evaluate(&format!("{program}affects {name}")), json!([text]));
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-fixed-decimal-number-text-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn run(&self, options: &[&str], input: &str) -> (String, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .current_dir(&self.0)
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
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{options:?} {output:?}");
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (text(output.stdout), text(output.stderr))
    }

    fn session(&self, options: &[&str], input: &str) -> (String, String) {
        let (values, errors) = self.run(options, input);
        let (_, values) = values.split_once(BANNER_END).unwrap();
        (values.to_string(), errors)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("{} stays: {error}", self.0.display());
        }
    }
}

#[test]
fn a_file_prints_its_texts_its_graph_and_its_state() {
    let folder = Folder::new("file");
    let program =
        "x = 5\nd = 1\ntext = x.toFixed(d)\nif x.toFixed(0) == \"7\": hit = true\nx = 6.25\ntext";
    let graph = [
        "  text [variable]",
        "    reads    x, d",
        "  if(x.toFixed(0)==\"7\") [if]",
    ];
    for newline in ["\n", "\r\n"] {
        std::fs::write(folder.0.join("text.nuc"), program.replace('\n', newline)).unwrap();
        for (options, value, following) in [
            (&[][..], "6.3", &[][..]),
            (&["--json"], "\"6.3\"", &[]),
            (&["--graph"], "6.3", &graph),
            (&["--state"], "6.3", &["  text = \"6.3\""]),
        ] {
            let (output, errors) = folder.run(&[options, &["text.nuc"]].concat(), "");
            let lines: Vec<&str> = output.lines().collect();
            assert_eq!(lines.first(), Some(&value), "{options:?}");
            for line in following {
                assert!(lines.contains(line), "{line}\n{output}");
            }
            assert_eq!(errors, "", "{options:?}");
        }
        let checked = folder.run(&["--check", "text.nuc"], "");
        assert_eq!(checked, (String::new(), String::new()));
    }
}

#[test]
fn a_typed_session_keeps_its_texts_live_when_it_is_saved_and_loaded() {
    let folder = Folder::new("session");
    let typed = "price = 12.5\ndigits = 2\nlabel = `${price.toFixed(digits)} EUR`\nlabel\nprice = 0.1 + 0.2\nlabel\ndigits = 101\nlabel\n.save label.nuc\n.exit\n";
    let loaded = ".load label.nuc\nlabel\ndigits = 0\nlabel\nprice = 7\nlabel\n.exit\n";
    for (options, first, second) in [
        (
            &["--plain"][..],
            "12.5\n2\n12.50 EUR\n12.50 EUR\n0.30000000000000004\n0.30 EUR\n0.30 EUR\n",
            "0.30000000000000004\n0.30 EUR\n0\n0 EUR\n7\n7 EUR\n",
        ),
        (
            &["--plain", "--json"],
            "12.5\n2.0\n\"12.50 EUR\"\n\"12.50 EUR\"\n0.30000000000000004\n\"0.30 EUR\"\n\"0.30 EUR\"\n",
            "0.30000000000000004\n\"0.30 EUR\"\n0.0\n\"0 EUR\"\n7.0\n\"7 EUR\"\n",
        ),
    ] {
        let (values, errors) = folder.session(options, typed);
        assert!(values.starts_with(first), "{options:?}\n{values}");
        assert_eq!(
            errors,
            format!("TypeError: {DIGITS_ERROR} (line 1, column 1)\n")
        );
        assert_eq!(
            folder.session(options, loaded),
            (second.to_string(), String::new()),
            "{options:?}"
        );
    }
}

#[test]
fn the_new_cases_call_it_and_run_every_assertion() {
    let own: Vec<&str> = SPEC_TITLES
        .into_iter()
        .chain([REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE])
        .collect();
    let documents = documents();
    let mut cases = 0;
    let mut found = Vec::new();
    for case in documents.iter().flatten() {
        cases += 1;
        if own.contains(&case.title.as_str()) {
            assert!(case.source.contains(".toFixed("), "{}", case.title);
            assert!(case.expected.is_some(), "{}", case.title);
            common::check(case).unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
            found.push(case.title.as_str());
        }
    }
    assert_eq!(found, own);
    assert_eq!(cases, 1904);
}

#[test]
fn the_new_cases_stand_between_the_conditional_and_the_constructor_cases() {
    let [spec, reference, features, examples] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid describes and prices a stock with if then else expressions",
            "Nucleoid computes floating point absolute values with fabs",
        ),
        (
            &reference,
            &[REFERENCE_TITLE],
            "Nucleoid compares the visitors then and now with an if then else rule",
            "Nucleoid initializes properties from constructor parameters",
        ),
        (
            &features,
            &[FEATURES_TITLE],
            "If-then-else rules mark every overdue loan and compute its fine",
            "Constructor parameters can assign the properties they name",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE],
            "If-then-else rules diagnose why an engine does not start",
            "Initializing parameters keep a fleet's service schedule live",
        ),
    ] {
        let positions: Vec<usize> = [previous]
            .iter()
            .chain(own)
            .chain(&[following])
            .map(|title| {
                cases
                    .iter()
                    .position(|case| case.title == *title)
                    .unwrap_or_else(|| panic!("{title}"))
            })
            .collect();
        assert!(positions.is_sorted(), "{previous}: {positions:?}");
    }
}

#[test]
fn the_documents_show_the_reference_case_and_lead_to_the_contract() {
    let [_, reference, ..] = documents();
    let case = reference
        .iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .unwrap();
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    let guide = include_str!("../docs/README.md");
    let explained = section(guide, "### Reactive fixed-decimal number text");
    assert_eq!(explained.split("```").nth(1).unwrap().trim(), source.trim());
    assert!(explained.contains(&format!("`{REFERENCE_TITLE}`")));
    assert!(guide.contains("\nnumber.toFixed(digits) "));
    for (document, heading, nuc, contract) in [
        (
            guide,
            "### Reactive fixed-decimal number text",
            "(nuc-0285.md)",
            "(../nucleoid.spec.md#reactive-fixed-decimal-number-text)",
        ),
        (
            include_str!("../FEATURES.md"),
            "## Reactive fixed-decimal number text",
            "(docs/nuc-0285.md)",
            "(nucleoid.spec.md#reactive-fixed-decimal-number-text)",
        ),
        (
            include_str!("../docs/examples.md"),
            "## Reactive fixed-decimal number text",
            "(nuc-0285.md)",
            "(../nucleoid.spec.md#reactive-fixed-decimal-number-text)",
        ),
    ] {
        let explained = section(document, heading);
        assert!(explained.contains(nuc), "{nuc}");
        assert!(explained.contains(contract), "{contract}");
    }
    let contract = section(
        include_str!("../nucleoid.spec.md"),
        "## Reactive fixed-decimal number text",
    );
    for text in [
        SPEC_TITLES[0],
        SPEC_TITLES[3],
        "tests/fixed_decimal_number_text.rs",
    ] {
        assert!(contract.contains(&format!("`{text}`")), "{text}");
    }
}

#[test]
fn every_synthesized_record_calls_it_and_gives_its_return() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.285.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.into_iter().enumerate() {
        assert_eq!(record.id, format!("synth-285-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.code.contains(".toFixed("), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        common::check(&common::Case {
            title: record.id.clone(),
            source: record.code,
            expected: record.returns,
        })
        .unwrap_or_else(|reason| panic!("{}: {reason}", record.id));
    }
}

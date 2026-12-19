mod common;

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::builtins;
use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::parse;
use nucleoid::{ObjectId, Runtime, Value};

const NAMES: [&str; 6] = ["sinh", "cosh", "tanh", "asinh", "acosh", "atanh"];
const ODD: [&str; 4] = ["sinh", "tanh", "asinh", "atanh"];

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid keeps Fisher's z of a correlation live with Math.atanh",
    "Nucleoid gives exact hyperbolic values at domain edges and NaN outside the domains",
    "Nucleoid rolls back failed updates through Math.sinh and Math.asinh",
];
const REFERENCE_TITLE: &str = "Nucleoid keeps the activation of every neuron live with Math.tanh";
const FEATURES_TITLE: &str = "Math.cosh keeps the sag of a hanging cable live";
const EXAMPLES_TITLE: &str = "Math.acosh keeps the impedance of open-wire feed lines live";

const NEIGHBOURS: [(&str, &str); 4] = [
    (
        "Nucleoid rolls back failed updates through Math.gcd and Math.lcm",
        "Nucleoid runs deferred suites on block exit",
    ),
    (
        "Nucleoid keeps common multiples of gears live with Math.lcm",
        "Nucleoid answers what if questions with suppose",
    ),
    (
        "Math.lcm and Math.gcd keep a sum of fractions in lowest terms",
        "Suppose blocks answer what-if questions without changing the model",
    ),
    (
        "Math.gcd keeps the largest square tile of every room live",
        "Suppose blocks test restocking plans without committing them",
    ),
];

const COUNTERPARTS: [(&str, &str); 6] = [
    (
        "Nucleoid keeps Fisher's z of a correlation live with Math.atanh",
        "r = 0.3\nn = 40\nz = Math.log(2 / (1 - r) - 1) / 2 * (n - 3) ** 0.5\nassert: Math.round(z * 100) / 100, 1.88\nn = 60\nMath.round(z * 100) / 100",
    ),
    (
        "Nucleoid gives exact hyperbolic values at domain edges and NaN outside the domains",
        "def s x => (2.718281828459045 ** x - 0.36787944117144233 ** x) / 2\ndef c x => Math.log(x + (x * x - 1) ** 0.5)\ndef h x => Math.log(2 / (1 - x) - 1) / 2\n[\n    s(0)\n    s(0) + 0.36787944117144233 ** 0\n    1 - 2 / (7.38905609893065 ** (1 / 0) + 1)\n    Math.log(0 + Math.hypot(0, 1))\n    c(1)\n    h(0)\n    h(1) == 1 / 0\n    s(-1 / 0) == -1 / 0\n    Number.isNaN(c(0.5))\n    Number.isNaN(h(2))\n    Number.isNaN(s(\"a\"))\n]",
    ),
    (
        "Nucleoid rolls back failed updates through Math.sinh and Math.asinh",
        "g = 1.03\nyears = 5\nx = g * years\nearth = Math.round((2.718281828459045 ** x - 0.36787944117144233 ** x) / 2 / g)\ncrew = Math.round(Math.log(x + Math.hypot(x, 1)) / g * 10) / 10\nsuppose years = 10: assert: [earth, crew], [14433, 2.9]\n[earth, crew]",
    ),
    (
        "Nucleoid keeps the activation of every neuron live with Math.tanh",
        "class Neuron\n$Neuron.output = 1 - 2 / (7.38905609893065 ** (.weight * .input) + 1)\na = Neuron(weight=3 input=0)\nb = Neuron(weight=-3 input=10)\nout = Math.round(100 - 200 / (7.38905609893065 ** (a.output - b.output) + 1))\nassert: [a.output, b.output, out], [0, -1, 76]\na.input = 10\n[a.output, b.output, out]",
    ),
    (
        "Math.cosh keeps the sag of a hanging cable live",
        "span = 100\na = 30\ne = 1.6487212707001282 ** (span / a)\nsag = Math.round(a * (e / 2 + 0.5 / e) - a)\nassert: sag, 52\nspan = 120\nsag",
    ),
    (
        "Math.acosh keeps the impedance of open-wire feed lines live",
        "class Line\n$Line.impedance = Math.round(120 * Math.log((.spacing + (.spacing ** 2 - .diameter ** 2) ** 0.5) / .diameter))\ntwin = Line(spacing=12 diameter=2)\nopen = Line(spacing=150 diameter=2)\nassert: [twin.impedance, open.impedance], [297, 601]\ntwin.spacing = 16\ntwin.impedance",
    ),
];

const KINDS: [(&str, &str); 26] = [
    ("", "0.5"),
    ("", "-0.5"),
    ("", "2.5"),
    ("", "-0"),
    ("", "0"),
    ("", "1e-3"),
    ("", "\"0.5\""),
    ("", "\" 2 \""),
    ("", "\"\""),
    ("", "\"x\""),
    ("", "\"1e3\""),
    ("", "true"),
    ("", "false"),
    ("", "null"),
    ("", "undefined"),
    ("", "[0.5]"),
    ("", "[]"),
    ("", "[1, 2]"),
    ("", "[\"-0.5\"]"),
    ("", "{}"),
    ("", "Date(1)"),
    ("", "x -> x"),
    ("", "/a/"),
    ("class Box", "Box"),
    ("class Box(v):\n    this.v = v\nb = Box(1)", "b"),
    ("o = {a: 0.5}", "o.a"),
];

const TOLERANCE: f64 = 32.0 * f64::EPSILON;
const LARGEST_FINITE_SINH: f64 = 710.475_860_073_943_9;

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

fn own_titles() -> [&'static [&'static str]; 4] {
    [
        &SPEC_TITLES,
        &[REFERENCE_TITLE],
        &[FEATURES_TITLE],
        &[EXAMPLES_TITLE],
    ]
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

fn calls_hyperbolic(source: &str) -> bool {
    tokens(source).windows(4).any(|window| {
        window[0] == Token::Identifier("Math".to_string())
            && window[1] == Token::Dot
            && matches!(&window[2], Token::Identifier(name) if NAMES.contains(&name.as_str()))
            && window[3] == Token::LeftParen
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
            title: "hyperbolic functions regression".to_string(),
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

fn call(name: &str, argument: f64) -> f64 {
    number(builtins::math(name, &[Value::Number(argument)]).unwrap())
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

fn close(actual: f64, expected: f64, context: &str) {
    let allowed = TOLERANCE * expected.abs().max(f64::MIN_POSITIVE);
    assert!(
        (actual - expected).abs() <= allowed,
        "{context}: {actual:e} against {expected:e}"
    );
}

fn oracle(name: &str, x: f64) -> f64 {
    match name {
        "sinh" if x.abs() < 1.0 => {
            let grown = x.exp_m1();
            (grown + grown / (grown + 1.0)) / 2.0
        }
        "sinh" => (x.exp() - (-x).exp()) / 2.0,
        "cosh" => (x.exp() + (-x).exp()) / 2.0,
        "tanh" => {
            let grown = (2.0 * x).exp_m1();
            grown / (grown + 2.0)
        }
        "asinh" if x < 0.0 => -oracle(name, -x),
        "asinh" if x < 1.0 => (x + x * x / (1.0 + (x * x + 1.0).sqrt())).ln_1p(),
        "asinh" => (x + (x * x + 1.0).sqrt()).ln(),
        "acosh" if x <= 2.0 => {
            let above = x - 1.0;
            (above + (2.0 * above + above * above).sqrt()).ln_1p()
        }
        "acosh" => (x + (x * x - 1.0).sqrt()).ln(),
        "atanh" => (x.ln_1p() - (-x).ln_1p()) / 2.0,
        _ => panic!("{name} has no oracle"),
    }
}

struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    fn magnitude(&mut self, lowest: f64, highest: f64) -> f64 {
        self.between(lowest.log2(), highest.log2()).exp2()
    }

    fn signed(&mut self, value: f64) -> f64 {
        if self.next() % 2 == 0 { value } else { -value }
    }

    fn signed_magnitude(&mut self, lowest: f64, highest: f64) -> f64 {
        let magnitude = self.magnitude(lowest, highest);
        self.signed(magnitude)
    }

    fn signed_between(&mut self, low: f64, high: f64) -> f64 {
        let value = self.between(low, high);
        self.signed(value)
    }

    fn any(&mut self) -> f64 {
        f64::from_bits(self.next())
    }
}

fn samples(name: &str, numbers: &mut Numbers) -> Vec<f64> {
    let mut values = Vec::new();
    for _ in 0..4_000 {
        let value = match name {
            "sinh" => [
                numbers.between(-1.0, 1.0),
                numbers.signed_magnitude(1.0, 700.0),
                numbers.signed_magnitude(1e-300, 1.0),
            ],
            "cosh" => [
                numbers.between(-1.0, 1.0),
                numbers.between(-700.0, 700.0),
                numbers.signed_magnitude(1e-300, 700.0),
            ],
            "tanh" => [
                numbers.between(-1.0, 1.0),
                numbers.between(-20.0, 20.0),
                numbers.signed_magnitude(1e-300, 20.0),
            ],
            "asinh" => [
                numbers.between(-1.0, 1.0),
                numbers.signed_magnitude(1.0, 1e150),
                numbers.signed_magnitude(1e-300, 1.0),
            ],
            "acosh" => [
                1.0 + numbers.magnitude(1e-15, 1.0),
                numbers.between(1.0, 2.0),
                numbers.magnitude(2.0, 1e150),
            ],
            "atanh" => {
                let near_one = 1.0 - numbers.magnitude(1e-15, 1.0);
                [
                    numbers.between(-1.0, 1.0),
                    numbers.signed(near_one),
                    numbers.signed_magnitude(1e-300, 1.0),
                ]
            }
            _ => panic!("{name} has no samples"),
        };
        values.extend(value);
    }
    values
}

#[test]
fn no_earlier_case_calls_the_functions_and_the_appended_cases_run_every_check() {
    let documents = documents();
    let mut assertions = 0;
    let mut returns = 0;
    let mut earlier = 0;
    for ((_, cases), own) in documents.iter().zip(own_titles()) {
        let first = position(cases, own[0]);
        for case in &cases[..first] {
            assert!(!calls_hyperbolic(&case.source), "{}", case.title);
            earlier += 1;
        }
        for title in own {
            let case = &cases[position(cases, title)];
            assert!(calls_hyperbolic(&case.source), "{title}");
            assert!(case.expected.is_some(), "{title} declares a return");
            let count =
                common::assertions::protected_assertions(&parse(&case.source).unwrap()).len();
            let mut runtime = Runtime::new();
            common::check_with_count(&mut runtime, case, count)
                .unwrap_or_else(|reason| panic!("{title}: {reason}"));
            assert_eq!(runtime.assertions_run(), count, "{title}");
            assertions += count;
            returns += 1;
        }
    }
    assert!(earlier > 1_000, "{earlier}");
    assert_eq!(assertions, 5);
    assert_eq!(returns, 6);
}

#[test]
fn every_appended_case_gives_what_its_accepted_counterpart_gives() {
    let documents = documents();
    let cases: Vec<&common::Case> = documents
        .iter()
        .flat_map(|(_, cases)| cases)
        .filter(|case| {
            own_titles()
                .iter()
                .any(|own| own.contains(&case.title.as_str()))
        })
        .collect();
    assert_eq!(cases.len(), COUNTERPARTS.len());
    for (title, counterpart) in COUNTERPARTS {
        let case = cases
            .iter()
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is appended"));
        assert!(!calls_hyperbolic(counterpart), "{title}");
        let assertions = common::assertions::protected_assertions(&parse(&case.source).unwrap());
        let accepted = common::assertions::protected_assertions(&parse(counterpart).unwrap());
        assert_eq!(assertions, accepted, "{title}");
        for source in [case.source.as_str(), counterpart] {
            common::check_with_assertions(
                &common::Case {
                    title: title.to_string(),
                    source: source.to_string(),
                    expected: case.expected.clone(),
                },
                assertions.len(),
            )
            .unwrap_or_else(|reason| panic!("{title}: {reason}\n{source}"));
        }
    }
}

#[test]
fn the_audit_finds_every_call_and_nothing_else() {
    for source in [
        "Math.sinh(1)",
        "Math.cosh()",
        "d = Math.tanh(a)",
        "$P.r = Math.atanh($P.b)",
        "xs.map(x -> Math.asinh(x))",
        "`${Math.acosh(2)} m`",
        "`${f({a: Math.sinh(1)})}`",
        "x = ok ? Math.cosh(1) : 0",
    ] {
        assert!(calls_hyperbolic(source), "{source}");
    }
    for source in [
        "Math.sinh",
        "f = Math.cosh",
        "sinh(1)",
        "o.tanh(1)",
        "Math.Sinh(1)",
        "Math.sinhx(1)",
        "String.cosh(1)",
        "\"Math.sinh(1)\"",
        "# Math.atanh(1)\nx = 1",
        "Math[\"sinh\"]",
        "def sinh(x) => x",
        "def cosh2(x) => x",
        "[Math.sin(1), Math.cos(1), Math.tan(1)]",
        "[Math.asin(1), Math.acos(1), Math.atan(1)]",
    ] {
        assert!(!calls_hyperbolic(source), "{source}");
    }
}

#[test]
fn the_appended_cases_stand_together_between_their_neighbours() {
    let documents = documents();
    for ((_, cases), (own, (before, after))) in documents
        .iter()
        .zip(own_titles().into_iter().zip(NEIGHBOURS))
    {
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
fn the_language_reference_and_specification_document_the_functions() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Reactive hyperbolic functions\n\n```\n")
        .expect("the language reference documents the hyperbolic functions");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[1,-1,96]"));
    for line in [
        "- [NUC 236](nuc-0236.md) adds native static `Math.sinh(value)`,",
        "Math.sinh(value)                         static hyperbolic sine (NUC 236)",
        "Math.cosh(value)                         static hyperbolic cosine (NUC 236)",
        "Math.tanh(value)                         static hyperbolic tangent (NUC 236)",
        "Math.asinh(value)                        static inverse hyperbolic sine (NUC 236)",
        "Math.acosh(value)                        static inverse hyperbolic cosine; NaN below 1 (NUC 236)",
        "Math.atanh(value)                        static inverse hyperbolic tangent; NaN outside -1 to 1 (NUC 236)",
        "[hyperbolic functions contract](../nucleoid.spec.md#reactive-hyperbolic-functions)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Reactive hyperbolic functions\n")
        .expect("the specification states the hyperbolic functions");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/math_hyperbolic.rs`"));
    assert!(contract.contains("[NUC 236](docs/nuc-0236.md)"));
    for name in NAMES {
        assert!(
            contract.contains(&format!("`Math.{name}(value)`")),
            "{name}"
        );
    }
}

#[test]
fn each_function_matches_an_independent_oracle_in_well_conditioned_ranges() {
    let mut numbers = Numbers(0x9E37_79B9_7F4A_7C15);
    for name in NAMES {
        let values = samples(name, &mut numbers);
        assert_eq!(values.len(), 12_000);
        for x in values {
            close(
                call(name, x),
                oracle(name, x),
                &format!("Math.{name}({x:e})"),
            );
        }
    }
}

#[test]
fn the_functions_keep_their_identities() {
    let mut numbers = Numbers(0xD1B5_4A32_D192_ED03);
    for _ in 0..10_000 {
        let x = numbers.between(-20.0, 20.0);
        close(
            call("tanh", x),
            call("sinh", x) / call("cosh", x),
            &format!("tanh {x:e}"),
        );
        let small = numbers.between(-2.0, 2.0);
        let (sine, cosine) = (call("sinh", small), call("cosh", small));
        assert!(
            (cosine * cosine - sine * sine - 1.0).abs() <= 1e-13,
            "cosh^2 - sinh^2 at {small:e}"
        );
        let large = numbers.between(0.0, 700.0);
        close(
            call("cosh", large) + call("sinh", large),
            large.exp(),
            &format!("cosh + sinh {large:e}"),
        );
        let half = numbers.between(-300.0, 300.0);
        close(
            call("sinh", 2.0 * half),
            2.0 * call("sinh", half) * call("cosh", half),
            &format!("sinh 2x {half:e}"),
        );
        let wide = numbers.magnitude(1.0, 1e150);
        close(
            call("asinh", wide),
            call("acosh", (wide * wide + 1.0).sqrt()),
            &format!("asinh and acosh {wide:e}"),
        );
    }
}

#[test]
fn each_inverse_undoes_its_function() {
    let mut numbers = Numbers(0x2545_F491_4F6C_DD1D);
    for _ in 0..10_000 {
        let x = numbers.between(-700.0, 700.0);
        close(
            call("asinh", call("sinh", x)),
            x,
            &format!("asinh sinh {x:e}"),
        );
        let y = numbers.between(-100.0, 100.0);
        close(
            call("sinh", call("asinh", y)),
            y,
            &format!("sinh asinh {y:e}"),
        );
        let z = numbers.signed_between(0.5, 700.0);
        close(
            call("acosh", call("cosh", z)),
            z.abs(),
            &format!("acosh cosh {z:e}"),
        );
        let w = numbers.between(1.0, 100.0);
        close(
            call("cosh", call("acosh", w)),
            w,
            &format!("cosh acosh {w:e}"),
        );
        let t = numbers.between(-1.0, 1.0);
        close(
            call("atanh", call("tanh", t)),
            t,
            &format!("atanh tanh {t:e}"),
        );
        let u = numbers.between(-1.0, 1.0);
        close(
            call("tanh", call("atanh", u)),
            u,
            &format!("tanh atanh {u:e}"),
        );
    }
}

#[test]
fn the_odd_functions_are_exactly_odd_and_cosh_exactly_even_for_every_double() {
    let mut numbers = Numbers(0x6A09_E667_F3BC_C909);
    let mut values = vec![
        0.0,
        f64::MIN_POSITIVE,
        f64::MAX,
        f64::INFINITY,
        f64::NAN,
        1.0,
        0.5,
        1.0 - f64::EPSILON / 2.0,
        1.0 + f64::EPSILON,
        LARGEST_FINITE_SINH,
    ];
    values.extend((0..100_000).map(|_| numbers.any()));
    values.extend((0..20_000).map(|_| numbers.between(-1.0, 1.0)));
    for x in values {
        for name in ODD {
            same_number(
                call(name, -x),
                -call(name, x),
                &format!("Math.{name}({x:e})"),
            );
        }
        same_number(
            call("cosh", -x),
            call("cosh", x),
            &format!("Math.cosh({x:e})"),
        );
    }
    assert_eq!(
        result(
            "x = 0.9999999999999999\n[Math.atanh(-x) == -Math.atanh(x), Math.asinh(-3) == -Math.asinh(3), Math.sinh(-2) == -Math.sinh(2), Math.tanh(-0.5) == -Math.tanh(0.5), Math.cosh(-2) == Math.cosh(2)]"
        ),
        "[true,true,true,true,true]"
    );
}

#[test]
fn zeros_keep_their_sign_and_subnormals_pass_unchanged() {
    for name in ODD {
        same_number(call(name, 0.0), 0.0, name);
        same_number(call(name, -0.0), -0.0, name);
        for x in [
            5e-324,
            -5e-324,
            1e-310,
            -3.3e-320,
            2.225_073_858_507_201e-308,
        ] {
            same_number(call(name, x), x, &format!("Math.{name}({x:e})"));
        }
    }
    same_number(call("cosh", 0.0), 1.0, "cosh 0");
    same_number(call("cosh", -0.0), 1.0, "cosh -0");
    same_number(call("acosh", 1.0), 0.0, "acosh 1");
    for (source, expected) in [
        (
            "[1 / Math.sinh(0), 1 / Math.tanh(0), 1 / Math.asinh(0), 1 / Math.atanh(0), 1 / Math.acosh(1)].map(r -> r == 1 / 0)",
            "[true,true,true,true,true]",
        ),
        (
            "[1 / Math.sinh(-0), 1 / Math.tanh(-0), 1 / Math.asinh(-0), 1 / Math.atanh(-0)].map(r -> r == -1 / 0)",
            "[true,true,true,true]",
        ),
        ("[Math.cosh(0), Math.cosh(-0)]", "[1.0,1.0]"),
        (
            "[5e-324, -5e-324].map(x -> [Math.sinh(x) == x, Math.tanh(x) == x, Math.asinh(x) == x, Math.atanh(x) == x])",
            "[[true,true,true,true],[true,true,true,true]]",
        ),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn infinities_domain_edges_and_nan_give_exact_results() {
    for (name, argument, expected) in [
        ("sinh", f64::INFINITY, f64::INFINITY),
        ("sinh", f64::NEG_INFINITY, f64::NEG_INFINITY),
        ("cosh", f64::INFINITY, f64::INFINITY),
        ("cosh", f64::NEG_INFINITY, f64::INFINITY),
        ("tanh", f64::INFINITY, 1.0),
        ("tanh", f64::NEG_INFINITY, -1.0),
        ("tanh", 1e308, 1.0),
        ("tanh", -1e308, -1.0),
        ("asinh", f64::INFINITY, f64::INFINITY),
        ("asinh", f64::NEG_INFINITY, f64::NEG_INFINITY),
        ("acosh", f64::INFINITY, f64::INFINITY),
        ("acosh", 1.0, 0.0),
        ("atanh", 1.0, f64::INFINITY),
        ("atanh", -1.0, f64::NEG_INFINITY),
    ] {
        same_number(
            call(name, argument),
            expected,
            &format!("Math.{name}({argument:e})"),
        );
    }
    for argument in [
        1.0 - f64::EPSILON / 2.0,
        0.5,
        0.0,
        -0.0,
        -1.0,
        f64::NEG_INFINITY,
    ] {
        assert!(call("acosh", argument).is_nan(), "acosh {argument:e}");
    }
    for argument in [
        1.0 + f64::EPSILON,
        -1.0 - f64::EPSILON,
        2.0,
        -2.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(call("atanh", argument).is_nan(), "atanh {argument:e}");
    }
    for name in NAMES {
        assert!(call(name, f64::NAN).is_nan(), "{name}");
    }
    close(
        call("acosh", 1.0 + f64::EPSILON),
        oracle("acosh", 1.0 + f64::EPSILON),
        "acosh just above 1",
    );
    close(
        call("atanh", 1.0 - f64::EPSILON / 2.0),
        oracle("atanh", 1.0 - f64::EPSILON / 2.0),
        "atanh just below 1",
    );
    for (source, expected) in [
        (
            "[Math.sinh(1 / 0), Math.sinh(-1 / 0), Math.cosh(-1 / 0), Math.asinh(-1 / 0), Math.acosh(1 / 0), Math.atanh(1), Math.atanh(-1)].map(r -> [r == 1 / 0, r == -1 / 0])",
            "[[true,false],[false,true],[true,false],[false,true],[true,false],[true,false],[false,true]]",
        ),
        ("[Math.tanh(1 / 0), Math.tanh(-1 / 0)]", "[1.0,-1.0]"),
        (
            "[Math.acosh(0.5), Math.acosh(-1 / 0), Math.atanh(1.5), Math.atanh(-1 / 0), Math.sinh(0 / 0), Math.atanh(0 / 0)].map(r -> Number.isNaN(r))",
            "[true,true,true,true,true,true]",
        ),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn sinh_and_cosh_overflow_past_the_largest_finite_result_and_the_inverses_stay_finite() {
    let below = call("sinh", LARGEST_FINITE_SINH);
    assert!(below.is_finite() && below > 1.79e308, "{below:e}");
    assert!(call("cosh", -LARGEST_FINITE_SINH).is_finite());
    assert!(call("sinh", 710.0).is_finite());
    for argument in [711.0, 1000.0, f64::MAX] {
        same_number(call("sinh", argument), f64::INFINITY, "sinh");
        same_number(call("sinh", -argument), f64::NEG_INFINITY, "sinh");
        same_number(call("cosh", argument), f64::INFINITY, "cosh");
        same_number(call("cosh", -argument), f64::INFINITY, "cosh");
        same_number(call("tanh", argument), 1.0, "tanh");
    }
    let logarithm = std::f64::consts::LN_2 + f64::MAX.ln();
    close(logarithm, LARGEST_FINITE_SINH, "the largest result");
    close(call("asinh", f64::MAX), logarithm, "asinh max");
    close(call("asinh", -f64::MAX), -logarithm, "asinh -max");
    close(call("acosh", f64::MAX), logarithm, "acosh max");
    assert_eq!(
        result(
            "[Math.sinh(711) == 1 / 0, Math.sinh(-711) == -1 / 0, Math.cosh(1000) == 1 / 0, Math.cosh(-1000) == 1 / 0, Math.sinh(710) < 1 / 0, Math.sinh(710.4758600739439) < 1 / 0, Math.asinh(1.7976931348623157e308) < 711, Math.acosh(1.7976931348623157e308) > 710]"
        ),
        "[true,true,true,true,true,true,true,true]"
    );
}

#[test]
fn arguments_convert_as_the_argument_of_math_sin_does() {
    let calls = |argument: &str| {
        let mut written: Vec<String> = NAMES
            .iter()
            .map(|name| format!("Math.{name}({argument})"))
            .collect();
        written.push(format!("Math.sin({argument})"));
        format!("[{}]", written.join(", "))
    };
    let mut converted_to_number = 0;
    for (setup, kind) in KINDS {
        let written = format!("{setup}\n{}", calls(kind));
        let converted = format!("{setup}\nv = Math.max({kind})\n{}", calls("v"));
        let found = fresh(&written);
        assert_eq!(found, fresh(&converted), "{written}");
        assert!(found.starts_with("List([Number("), "{written}: {found}");
        converted_to_number += usize::from(!found.starts_with("List([Number(NaN)"));
    }
    assert_eq!(converted_to_number, 19);
    for (source, expected) in [
        ("Math.cosh(\"0\")", "1.0"),
        ("Math.cosh(\" 0 \")", "1.0"),
        ("Math.cosh(\"\")", "1.0"),
        ("Math.sinh(true) == Math.sinh(1)", "true"),
        ("Math.tanh(false)", "0.0"),
        ("Math.cosh(null)", "1.0"),
        ("Math.cosh(undefined)", "1.0"),
        ("Math.cosh([])", "1.0"),
        ("Math.acosh([[1]])", "0.0"),
        ("Math.sinh(Date(0))", "0.0"),
        ("Math.atanh(\"1\") == 1 / 0", "true"),
        ("Number.isNaN(Math.sinh(\"x\"))", "true"),
        ("Number.isNaN(Math.cosh([1, 2]))", "true"),
        ("Number.isNaN(Math.tanh({a: 1}))", "true"),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn missing_extra_undefined_and_raising_arguments_behave_as_for_math_sin() {
    let functions = "log = []\ndef first():\n    log.push(\"first\")\n    return 1\ndef second():\n    log.push(\"second\")\n    return 2\n";
    for name in NAMES {
        let ours = |template: &str| fresh(&template.replace("NAME", name));
        let sine = |template: &str| fresh(&template.replace("NAME", "sin"));
        for template in ["Math.NAME()", "Math.NAME(0 / 0)"] {
            assert_eq!(ours(template), "Number(NaN)", "{name}");
            assert_eq!(sine(template), "Number(NaN)", "{name}");
        }
        for template in [
            "Math.NAME(0.5, \"x\")",
            "Math.NAME(0.5, [1, 2], {})",
            "Math.NAME(0.5, 0 / 0)",
            "Math.NAME(0.5, null)",
        ] {
            assert_eq!(ours(template), ours("Math.NAME(0.5)"), "{template}");
            assert_eq!(sine(template), sine("Math.NAME(0.5)"), "{template}");
        }
        for template in [
            "o = {}\nMath.NAME(o.missing)",
            "o = {}\nMath.NAME(0.5, o.missing)",
            "o = {}\nMath.NAME(o.missing, 2)",
            "o = {}\nMath.NAME(0 / 0, o.missing)",
            "o = {}\nMath.NAME(\"x\", o.missing)",
        ] {
            assert_eq!(ours(template), "Undefined", "{template}");
            assert_eq!(sine(template), "Undefined", "{template}");
        }
        for template in [
            "Math.NAME(missing)",
            "Math.NAME(0.5, missing)",
            "o = {}\nMath.NAME(o.missing, missing)",
            "o = {}\nMath.NAME(missing, o.missing)",
        ] {
            assert_eq!(ours(template), sine(template), "{template}");
            assert!(
                ours(template).starts_with("ReferenceError: missing is not defined"),
                "{template}"
            );
        }
        let order = format!("{functions}[Math.NAME(first(), second()), Math.NAME(1), log]");
        let (written, expected) = (
            fresh(&order.replace("NAME", name)),
            fresh(&order.replace("NAME", "sin")),
        );
        assert!(written.ends_with("List([String(\"first\"), String(\"second\")])])"));
        assert!(expected.ends_with("List([String(\"first\"), String(\"second\")])])"));
        assert_eq!(
            result(&format!(
                "{functions}[Math.{name}(first(), second()) == Math.{name}(1), log]"
            )),
            "[true,[\"first\",\"second\"]]"
        );
        assert_eq!(
            result(&format!(
                "{functions}o = {{}}\n[Math.{name}(o.missing, first(), second()), log]"
            )),
            "[null,[\"first\",\"second\"]]"
        );
        let mut runtime = Runtime::new();
        runtime.run(functions).unwrap();
        let mut sine_runtime = Runtime::new();
        sine_runtime.run(functions).unwrap();
        let failed = outcome(
            &mut runtime,
            &format!("Math.{name}(first(), missing, second())"),
        );
        assert_eq!(
            failed,
            outcome(&mut sine_runtime, "Math.sin(first(), missing, second())")
        );
        assert!(failed.starts_with("ReferenceError: missing is not defined"));
        assert_eq!(json(&mut runtime, "log"), "[]");
    }
}

#[test]
fn the_public_math_takes_the_six_names() {
    let math = builtins::math;
    for name in NAMES {
        let zero = call(name, 0.0);
        for argument in [
            Value::Null,
            Value::Bool(false),
            Value::string(""),
            Value::string(" 0 "),
            Value::List(Vec::new()),
            Value::List(vec![Value::Number(0.0)]),
            Value::Date(0),
        ] {
            let context = format!("{name} {argument:?}");
            same_number(number(math(name, &[argument]).unwrap()), zero, &context);
        }
        let half = call(name, 0.5);
        for arguments in [
            vec![Value::string("0.5")],
            vec![Value::Number(0.5), Value::string("x")],
            vec![Value::List(vec![Value::string("0.5")]), Value::Null],
        ] {
            let context = format!("{name} {arguments:?}");
            same_number(number(math(name, &arguments).unwrap()), half, &context);
        }
        for arguments in [
            Vec::new(),
            vec![Value::string("x")],
            vec![Value::Object(ObjectId::named("unconverted"))],
            vec![Value::Class("Probe".to_string())],
            vec![Value::List(vec![Value::Number(1.0), Value::Number(2.0)])],
        ] {
            assert!(
                number(math(name, &arguments).unwrap()).is_nan(),
                "{name} {arguments:?}"
            );
        }
        for arguments in [
            vec![Value::Undefined],
            vec![Value::Number(0.5), Value::Undefined],
            vec![Value::Undefined, Value::Number(f64::NAN)],
        ] {
            assert_eq!(
                math(name, &arguments).unwrap(),
                Value::Undefined,
                "{name} {arguments:?}"
            );
        }
        assert_eq!(
            builtins::math_constant(name),
            builtins::math_constant("sin"),
            "{name}"
        );
    }
}

#[test]
fn declarations_class_level_rules_mappings_and_folds_stay_live() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "x = 0\ns = Math.sinh(x)\nc = Math.cosh(x)\nt = Math.tanh(x * 100)\nassert([s, c, t], [0, 1, 0])\nx = 1\nassert([s == Math.sinh(1), c == Math.cosh(1), t], [true, true, 1])\nx = -1\nassert([s == -Math.sinh(1), c == Math.cosh(1), t], [true, true, -1])",
    );
    let mut sine = Runtime::new();
    sine.run("x = 0\ns = Math.sin(x)").unwrap();
    assert_eq!(dependencies(&runtime, "s"), dependencies(&sine, "s"));
    assert_eq!(dependencies(&runtime, "s"), ["x"]);
    checked(
        &mut runtime,
        "class Particle\n$Particle.rapidity = Math.atanh($Particle.beta)\np = Particle(beta=0)\nq = Particle(beta=0.5)\nassert([p.rapidity, q.rapidity == Math.atanh(0.5)], [0, true])\np.beta = 1\nassert(p.rapidity, 1 / 0)\nq.beta = 2\nassert(Number.isNaN(q.rapidity), true)\nq.beta = -1\nassert(q.rapidity, -1 / 0)",
    );
    checked(
        &mut runtime,
        "levels = [0, 100]\nsquashed = levels.map(level -> Math.tanh(level))\nassert(squashed, [0, 1])\nlevels.push(-100)\nassert(squashed, [0, 1, -1])",
    );
    checked(
        &mut runtime,
        "class Cell\nCell(v=0)\nCell(v=1)\ntotal = Cell.reduce((sum, cell) -> sum + Math.cosh(cell.v), 0)\nassert(Math.round(total * 1000), 2543)\nCell(v=0)\nassert(Math.round(total * 1000), 3543)",
    );
    checked(
        &mut runtime,
        "a = 0.5\nb = 2\nboth = [Math.asinh(a * b), Math.acosh(b)]\ndef inverse(v) => Math.atanh(v)\nviaFunction = inverse(a)\nassert([both[0] == Math.asinh(1), both[1] == Math.acosh(2), viaFunction == Math.atanh(0.5)], [true, true, true])\na = 1\nassert([both[0] == Math.asinh(2), viaFunction], [true, 1 / 0])",
    );
}

#[test]
fn null_bindings_defer_declarations_as_for_math_sin() {
    for name in NAMES {
        for (setup, declaration, write) in [
            ("x = null", "d = Math.NAME(x)", "x = 1.5"),
            ("o = {x: null}", "d = Math.NAME(o.x)", "o.x = 1.5"),
        ] {
            let mut written = Runtime::new();
            let mut sine = Runtime::new();
            written
                .run(&format!("{setup}\n{}", declaration.replace("NAME", name)))
                .unwrap();
            sine.run(&format!("{setup}\n{}", declaration.replace("NAME", "sin")))
                .unwrap();
            assert_eq!(json(&mut written, "d"), "null", "{name} {declaration}");
            assert_eq!(json(&mut sine, "d"), "null", "{name} {declaration}");
            written.run(write).unwrap();
            let current = outcome(&mut written, "d");
            assert_eq!(
                current,
                outcome(&mut written, &format!("Math.{name}(1.5)")),
                "{name} {declaration}"
            );
        }
    }
    assert_eq!(
        result("[Math.sinh(null), Math.cosh(null), Number.isNaN(Math.acosh(null))]"),
        "[0.0,1.0,true]"
    );
}

#[test]
fn snapshots_and_value_assignments_take_the_value_once() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "x = 2\nfrozen = Math.sinh(x.value)\nonce := Math.cosh(x)\nlive = Math.tanh(x)\nx = 0\nassert([frozen == Math.sinh(2), once == Math.cosh(2), live], [true, true, 0])",
    );
    assert!(dependencies(&runtime, "frozen").is_empty());
    assert!(dependencies(&runtime, "once").is_empty());
    assert_eq!(dependencies(&runtime, "live"), ["x"]);
}

#[test]
fn explanations_and_renderings_show_the_call_as_written() {
    let mut runtime = Runtime::new();
    runtime
        .run("a = 0.5\nb = 2\nd = Math.atanh(a)\ne = Math.cosh(a * b)")
        .unwrap();
    assert_eq!(
        json(&mut runtime, "(why d)[0].rule"),
        "\"d = Math.atanh(a)\""
    );
    assert_eq!(json(&mut runtime, "(why d)[0].from"), "[\"a\"]");
    assert_eq!(
        json(&mut runtime, "(why e)[0].holds == Math.cosh(1)"),
        "true"
    );
    assert_eq!(
        json(&mut runtime, "(why e).map(step -> step.node)"),
        "[\"e\",\"a\",\"b\"]"
    );
    assert_eq!(
        json(&mut runtime, "(affects a).map(step -> step.node)"),
        "[\"d\",\"e\"]"
    );
    assert_eq!(
        json(&mut runtime, "(affects b).map(step -> step.node)"),
        "[\"e\"]"
    );
    assert_eq!(dependencies(&runtime, "e"), ["a", "b"]);
    for (source, rendered) in [
        ("d = Math.sinh(a)", "d=Math.sinh(a)"),
        ("d = Math.cosh()", "d=Math.cosh()"),
        ("$P.r = Math.atanh($P.b / o.c)", "$P.r=Math.atanh($P.b/o.c)"),
        ("t = Math.tanh(Math.asinh(x))", "t=Math.tanh(Math.asinh(x))"),
    ] {
        assert_eq!(generate_all(&parse(source).unwrap()), rendered, "{source}");
    }
}

#[test]
fn failed_updates_roll_back_through_the_functions() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "p = [0.5]\nd = Math.atanh(p.at(0))\nfailure = \"\"\ntry:\n    p = 7\ncatch error:\n    failure = error\nassert(failure, TypeError(\"number.at is not a function\"))\nassert([p, d == Math.atanh(0.5)], [[0.5], true])",
    );
    checked(
        &mut runtime,
        "depth = 0.5\nt = Math.tanh(depth)\nc = Math.cosh(depth)\ntry:\n    depth = 1\n    assert([t == Math.tanh(1), c == Math.cosh(1)], [true, true])\n    throw \"UNDO\"\ncatch error:\n    assert(error, \"UNDO\")\nassert([t == Math.tanh(0.5), c == Math.cosh(0.5), depth], [true, true, 0.5])",
    );
    checked(
        &mut runtime,
        "rooms = []\nangles = rooms.map(room -> Math.asinh(room.rise / pitch))\ntry:\n    rooms.push({rise: 3})\ncatch error:\n    failure = error\nassert(failure, ReferenceError(\"pitch is not defined\"))\nassert([rooms, angles], [[], []])\npitch = 4\nrooms.push({rise: 0})\nassert(angles, [0])",
    );
    assert_eq!(dependencies(&runtime, "c"), ["depth"]);
}

#[test]
fn the_functions_read_in_every_statement_position() {
    for (source, expected) in [
        (
            "r = 0\ntry:\n    r = Math.sinh(missing)\ncatch error:\n    r = error\nr",
            "\"ReferenceError: missing is not defined\"",
        ),
        (
            "x = 0\nd = Math.cosh(x)\nseen = suppose x = 1: d == Math.cosh(1)\n[seen, d, x]",
            "[true,1.0,0.0]",
        ),
        ("x = 0\n`${Math.cosh(x)}!`", "\"1!\""),
        (
            "x = 1\nif Math.atanh(x) == 1 / 0:\n    kind = \"edge\"\nelse:\n    kind = \"inside\"\nkind",
            "\"edge\"",
        ),
        (
            "x = 30\nMath.tanh(x) == 1 ? \"saturated\" : \"linear\"",
            "\"saturated\"",
        ),
        (
            "def squash(v) => Math.tanh(v)\n[squash(0), squash(100)]",
            "[0.0,1.0]",
        ),
        (
            "def edge(v):\n    return Math.acosh(v.a)\nedge({a: 1})",
            "0.0",
        ),
        (
            "class Pair(a):\n    this.a = a\n    def grow() => Math.sinh(this.a)\n    def spread() => Math.cosh(self.a)\np = Pair(0)\n[p.grow(), p.spread()]",
            "[0.0,1.0]",
        ),
        (
            "xs = [0, 1, 2]\nxs.filter(x -> Math.atanh(x) < 1 / 0).map(x -> Math.asinh(x))",
            "[0.0]",
        ),
        (
            "xs = [0, 100]\n[xs.some(x -> Math.tanh(x) == 1), xs.every(x -> Math.cosh(x) >= 1)]",
            "[true,true]",
        ),
        ("i = 0\nwhile Math.sinh(i) < 10:\n    i = i + 1\ni", "3.0"),
        (
            "class P(a):\n    this.a = a\nif Math.tanh($P.a) > 0:\n    $P.positive = true\np = P(-1)\nq = P(2)\n[p.positive, q.positive]",
            "[null,true]",
        ),
        ("Math.asinh(Math.sinh(0))", "0.0"),
        (
            "xs = [0, 0, 0]\nxs.reduce((total, x) -> total + Math.cosh(x), 0)",
            "3.0",
        ),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn a_program_that_caught_the_former_error_now_receives_a_value() {
    for name in NAMES {
        assert_eq!(
            result(&format!(
                "r = \"\"\ntry:\n    r = Math.{name}(1) == Math.{name}(1)\ncatch e:\n    r = \"caught\"\nr"
            )),
            "true",
            "{name}"
        );
    }
}

#[test]
fn a_class_named_math_and_other_receivers_reach_the_native_functions() {
    for (source, expected) in [
        (
            "class Math\n[Math.sinh(0), Math.cosh(0), Math.max(1, 2)]",
            "[0.0,1.0,2.0]",
        ),
        (
            "m = Math\n[m.sinh(0), (Math.cosh)(0), m.acosh(1)]",
            "[0.0,1.0,0.0]",
        ),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn user_definitions_and_shadowing_namespaces_keep_their_values() {
    for (source, expected) in [
        (
            "o = {sinh: 3, cosh: (x) -> x + 1}\n[o.sinh, o.cosh(1)]",
            "[3.0,2.0]",
        ),
        ("def sinh x => x * 2\nsinh(3)", "6.0"),
        ("def atanh(x):\n    return x * 3\natanh(2)", "6.0"),
        ("cosh = 5\nasinh = 7\n[cosh + 1, asinh]", "[6.0,7.0]"),
        (
            "class Box:\n    def tanh(self, x):\n        return x * 10\nb = Box()\nb.tanh(2)",
            "20.0",
        ),
        (
            "class Wave(acosh):\n    this.acosh = acosh\nw = Wave(4)\nw.acosh",
            "4.0",
        ),
        (
            "namespace = {sinh: (x) -> x * 100}\ndef scoped(Math):\n    return Math.sinh(3)\nscoped(namespace)",
            "300.0",
        ),
        ("Math = {atanh: (x) -> x + 1}\nMath.atanh(1)", "2.0"),
        ("x = \"tanh\"\n[x is tanh, x is sinh]", "[true,false]"),
    ] {
        assert_eq!(result(source), expected, "{source}");
    }
}

#[test]
fn reads_without_a_call_stay_as_those_of_math_sin() {
    for name in NAMES {
        for template in [
            "Math.NAME",
            "Math[\"NAME\"]",
            "f = Math.NAME\nf",
            "typeof Math.NAME",
            "[Math.NAME, Math.NAME]",
        ] {
            assert_eq!(
                fresh(&template.replace("NAME", name)),
                fresh(&template.replace("NAME", "sin")),
                "{template} {name}"
            );
        }
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-math-hyperbolic-{label}-{}.nuc",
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
fn files_checks_graphs_and_repl_sessions_run_the_functions() {
    let program = "class Neuron\n$Neuron.output = Math.tanh($Neuron.weight * $Neuron.input)\na = Neuron(weight=3, input=0)\nb = Neuron(weight=-3, input=10)\nlevels = [0, 1]\nedges = levels.map(level -> Math.acosh(level + 1))\na.input = 10\nlevels.push(0)\n[a.output, b.output, edges[0], edges[2], Math.sinh(0), Math.cosh(0), Math.atanh(0)]";
    let file = SourceFile::new("file");
    let written = file.run(program, &[]);
    assert!(written.status.success(), "{written:?}");
    assert!(written.stderr.is_empty(), "{written:?}");
    assert_eq!(
        String::from_utf8(written.stdout).unwrap(),
        "1,-1,0,0,0,1,0\n"
    );
    let as_json = file.run(program, &["--json"]);
    assert!(as_json.status.success(), "{as_json:?}");
    assert_eq!(
        String::from_utf8(as_json.stdout).unwrap(),
        "[1.0,-1.0,0.0,0.0,0.0,1.0,0.0]\n"
    );
    for source in [program, "Math.sinh(missing)\n", "x = Math.atanh(2)\n"] {
        let checked = file.run(source, &["--check"]);
        assert!(checked.status.success(), "{source} {checked:?}");
        assert!(checked.stdout.is_empty(), "{source} {checked:?}");
        assert!(checked.stderr.is_empty(), "{source} {checked:?}");
    }
    let graph = String::from_utf8(
        file.run("a = 1\nb = 2\nd = Math.asinh(a * b)\nd", &["--graph"])
            .stdout,
    )
    .unwrap();
    assert!(graph.contains("d [variable]\n    reads    a, b"), "{graph}");
    let failed = file.run("x = 1\nMath.cosh(missing)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "ReferenceError: missing is not defined (line 2, column 1)\n"
    );
    let structured = file.run("Math.tanh(4, missing)\n", &["--error-format", "json"]);
    let accepted = file.run("Math.sin(4, missing)\n", &["--error-format", "json"]);
    assert!(!structured.status.success(), "{structured:?}");
    assert!(!structured.stderr.is_empty(), "{structured:?}");
    assert_eq!(structured.stderr, accepted.stderr);
    let session = "x = 0\ny = Math.cosh(x)\ny\nx = 1\ny == Math.cosh(1)\nMath.atanh(1)\nMath.tanh(-1 / 0)\nMath.sinh(711) > 1e308\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "1.0\ntrue\nnull\n-1.0\ntrue\n"
            } else {
                "1\ntrue\nInfinity\n-1\ntrue\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
        }
    }
    let failing = repl("Math.acosh(missing)\nMath.acosh(1)\n.exit\n", &["--plain"]);
    assert!(failing.status.success(), "{failing:?}");
    assert_eq!(
        String::from_utf8(failing.stderr).unwrap(),
        "ReferenceError: missing is not defined (line 1, column 1)\n"
    );
    let stdout = String::from_utf8(failing.stdout).unwrap();
    assert!(stdout.contains("0\n"), "{stdout}");
}

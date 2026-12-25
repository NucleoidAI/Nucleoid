mod common;

use std::f64::consts::LN_2;

use nucleoid::builtins;
use nucleoid::{ErrorKind, Runtime, Value};
use serde_json::json;

const FUNCTIONS: [&str; 2] = ["log1p", "expm1"];

fn number(name: &str, x: f64) -> f64 {
    let Value::Number(result) = builtins::math(name, &[Value::Number(x)]).unwrap() else {
        panic!("Math.{name}({x}) must return a number");
    };
    result
}

#[test]
fn small_changes_survive_without_rewriting_log_or_exp() {
    let mut run = common::runner();
    for x in ["1e-20", "-1e-20"] {
        assert_eq!(
            run(&format!(
                "x = {x}\n[Math.log(1 + x), Math.exp(x) - 1, Math.log1p(x) / x, Math.expm1(x) / x]"
            )),
            json!([0, 0, 1, 1])
        );
    }
    assert!((number("log1p", -0.5) + LN_2).abs() < 1e-15);
    assert!((number("expm1", -LN_2) + 0.5).abs() < 1e-15);
}

#[test]
fn signed_zeros_domain_boundaries_and_overflow_are_numeric() {
    for name in FUNCTIONS {
        let tiny = f64::from_bits(1);
        for x in [0.0, -0.0, tiny, -tiny] {
            assert_eq!(number(name, x).to_bits(), x.to_bits(), "{name}({x})");
        }
        assert!(number(name, f64::NAN).is_nan());
        assert_eq!(number(name, f64::INFINITY), f64::INFINITY);
    }
    let above = -1.0 + f64::EPSILON / 2.0;
    assert!((number("log1p", above) + 53.0 * LN_2).abs() < 1e-13);
    assert_eq!(number("log1p", -1.0), f64::NEG_INFINITY);
    assert!(number("log1p", -1.0 - f64::EPSILON).is_nan());
    assert!(number("log1p", f64::NEG_INFINITY).is_nan());
    assert!(number("log1p", f64::MAX).is_finite());
    assert_eq!(number("expm1", f64::NEG_INFINITY), -1.0);
    assert!(number("expm1", 709.0).is_finite());
    assert_eq!(number("expm1", 710.0), f64::INFINITY);
}

#[test]
fn negative_zero_survives_runtime_conversions() {
    let mut run = common::runner();
    for name in FUNCTIONS {
        for argument in ["-0", "\"-0\"", "[-0]"] {
            let reciprocal = format!("1 / Math.{name}({argument})");
            assert_eq!(run(&reciprocal), f64::NEG_INFINITY, "{reciprocal}");
        }
    }
}

#[test]
fn omission_null_and_missing_properties_are_distinct() {
    for name in FUNCTIONS {
        let mut runtime = Runtime::new();
        runtime.run("probe = {}").unwrap();
        let mut call = |args: &str| runtime.run(&format!("Math.{name}({args})")).unwrap();
        for args in ["", "\"bad\"", "[1, 2]", "0 / 0"] {
            assert!(matches!(call(args), Value::Number(x) if x.is_nan()));
        }
        for args in ["null", "undefined", "false", "\" \"", "[]", "Date(0)"] {
            assert_eq!(call(args), Value::Number(0.0), "{name}({args})");
        }
        for args in ["true", "\" 1 \"", "[1]", "1, 0 / 0"] {
            assert_eq!(call(args), call("1"), "{name}({args})");
        }
        for args in ["probe.x", "0, probe.x", "\"bad\", probe.x"] {
            assert_eq!(call(args), Value::Undefined, "{name}({args})");
        }
    }
}

#[test]
fn arguments_run_once_in_order_before_the_undefined_check() {
    for name in FUNCTIONS {
        let mut run = common::runner();
        let source = format!(
            "events = []
probe = {{}}
def mark(x):
    events.push(x)
    return x
[Math.{name}(mark(0), mark(2)), typeof Math.{name}(probe.x, mark(3)), events]"
        );
        assert_eq!(run(&source), json!([0, "undefined", [0, 2, 3]]));
        let error = Runtime::new()
            .run(&format!("probe = {{}}\nMath.{name}(probe.x, missing)"))
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Reference);
        assert_eq!(error.message(), "missing is not defined");
    }
}

#[test]
fn native_method_names_are_case_sensitive() {
    for name in ["Log1p", "Expm1"] {
        let error = Runtime::new().run(&format!("Math.{name}(0)")).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type);
        assert_eq!(error.message(), format!("Math.{name} is not a function"));
    }
}

#[test]
fn native_calls_now_succeed_in_try_but_reads_and_shadowed_members_stay_ordinary() {
    for name in FUNCTIONS {
        let mut run = common::runner();
        let source = format!(
            r#"m = Math
answer = -1
try: answer = m.{name}(0)
catch e: answer = e
[answer, typeof Math.{name}, typeof Math["{name}"]]"#
        );
        assert_eq!(run(&source), json!([0, "undefined", "undefined"]));
        let shadowed = format!(
            "def scoped(Math) => Math.{name}(4)
obj = {{{name}: x -> x + 7}}
assert(scoped(obj), 11)
Math = obj
Math.{name}(3)"
        );
        assert_eq!(run(&shadowed), 10);
    }
}

#[test]
fn declarations_follow_ignored_inputs_and_recover_after_rollback() {
    let mut run = common::runner();
    run("probe = {}
x = null
logged = Math.log1p(x, probe.extra)
growth = Math.expm1(x, probe.extra)
probe.extra = 1
assert([logged, growth], [null, null])
x = 1e-20
assert([logged, growth], [1e-20, 1e-20])
delete probe.extra
assert([logged, growth], [null, null])
probe.extra = true
try:
    x = 0
    throw [logged, growth]
catch e: seen = e
assert(seen, [0, 0])
assert([x, logged, growth], [1e-20, 1e-20, 1e-20])
x = -1e-20
assert([logged, growth], [-1e-20, -1e-20])");
}

#[test]
fn class_rules_propagate_infinities_and_nan_then_recover_per_instance() {
    let mut run = common::runner();
    run("class Rate
$Rate.logged = Math.log1p($Rate.x)
$Rate.recovered = Math.expm1($Rate.logged)
a = Rate(x=0)
b = Rate(x=1e-20)
a.x = -1
assert(a.logged, -1 / 0)
assert([a.recovered, b.recovered], [-1, 1e-20])
a.x = -2
assert(Number.isNaN(a.logged), true)
assert(Number.isNaN(a.recovered), true)
a.x = -1e-20
assert([a.recovered, b.recovered], [-1e-20, 1e-20])");
}

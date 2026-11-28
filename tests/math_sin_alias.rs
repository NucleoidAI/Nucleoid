mod common;

use nucleoid::builtins;
use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::parse;
use nucleoid::{ErrorKind, ObjectId, Position, Runtime, Value};

fn checked(runtime: &mut Runtime, source: &str, expected: Option<&str>) -> Value {
    let count = common::assertions::protected_assertions(&parse(source).unwrap()).len();
    let before = runtime.assertions_run();
    let value = common::check_with_count(
        runtime,
        &common::Case {
            title: "Math.Sin alias".to_string(),
            source: source.to_string(),
            expected: expected.map(str::to_string),
        },
        count,
    )
    .unwrap_or_else(|reason| panic!("{source}\n{reason}"));
    assert_eq!(runtime.assertions_run() - before, count);
    value
}

fn number_bits(value: Value) -> u64 {
    let Value::Number(number) = value else {
        panic!("expected a numeric result, got {value:?}");
    };
    number.to_bits()
}

#[test]
fn sin_alias_shares_native_bits_intrinsic_conversion_and_undefined_gates() {
    for input in [
        -0.0,
        0.0,
        -0.5,
        0.5,
        std::f64::consts::PI,
        f64::from_bits(std::f64::consts::PI.to_bits() - 1),
        f64::from_bits(std::f64::consts::PI.to_bits() + 1),
        f64::from_bits(1),
        -f64::from_bits(1),
        f64::from_bits(0x000f_ffff_ffff_ffff),
        f64::MIN_POSITIVE,
        1e20,
        f64::MAX,
        -f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        f64::from_bits(0xfff8_0000_0000_0123),
        f64::from_bits(0x7ff0_0000_0000_0123),
    ] {
        let arguments = [Value::Number(input)];
        let original = number_bits(builtins::math("sin", &arguments).unwrap());
        let alias = number_bits(builtins::math("Sin", &arguments).unwrap());
        assert_eq!(alias, original);
        assert_eq!(alias, input.sin().to_bits());
        println!(
            "{}",
            serde_json::json!({
                "kind": "sin_alias_native_bits",
                "input_bits": input.to_bits(),
                "sin_bits": original,
                "Sin_bits": alias,
            })
        );
    }
    for zero in [-0.0_f64, 0.0] {
        assert_eq!(
            number_bits(builtins::math("Sin", &[Value::Number(zero)]).unwrap()),
            zero.to_bits()
        );
    }
    for value in [
        Value::Null,
        Value::Bool(false),
        Value::Bool(true),
        Value::string(""),
        Value::string(" 0.5 "),
        Value::string("invalid"),
        Value::List(vec![]),
        Value::List(vec![Value::string("-0.5")]),
        Value::List(vec![Value::Undefined]),
        Value::List(vec![Value::number(1), Value::number(2)]),
        Value::Object(ObjectId::named("probe")),
        Value::Date(-3),
        Runtime::new().run("value -> value").unwrap(),
    ] {
        let arguments = std::slice::from_ref(&value);
        assert_eq!(
            number_bits(builtins::math("Sin", arguments).unwrap()),
            number_bits(builtins::math("sin", arguments).unwrap())
        );
        assert_eq!(
            number_bits(builtins::math("Sin", &[Value::number(0.5), value]).unwrap()),
            0.5_f64.sin().to_bits()
        );
    }
    for name in ["Sin", "sin"] {
        assert!(f64::from_bits(number_bits(builtins::math(name, &[]).unwrap())).is_nan());
        for arguments in [
            vec![Value::Undefined],
            vec![Value::number(0), Value::Undefined],
            vec![Value::string("invalid"), Value::Null, Value::Undefined],
        ] {
            assert_eq!(builtins::math(name, &arguments).unwrap(), Value::Undefined);
        }
    }
}

#[test]
fn sin_alias_preserves_eager_ordered_arguments_and_strict_errors() {
    for method in ["Sin", "sin"] {
        let mut runtime = Runtime::new();
        checked(
            &mut runtime,
            &format!(
                r#"
class Log
log = Log()
log.order = 0
result = Math.{method}(log.order = 1, log.order = log.order.value * 10 + 2, log.order = log.order.value * 10 + 3)
assert([result, log.order], [Math.sin(1), 123])
deferred = Math.{method}(log.input, log.order = 7)
assert([deferred, log.order], [null, 7])
log.input = 1
assert([deferred, log.order], [Math.sin(1), 7])
gated = Math.{method}(0, log.absent, log.order = 9)
assert([gated, log.order], [null, 9])
try:
    Math.{method}(log.absent, missing, log.order = 99)
catch error:
    assert(error, ReferenceError("missing is not defined"))
try:
    Math.{method}(log.absent, Math.random(), missing)
catch error:
    assert(error, TypeError("Math.random is not supported"))
try:
    Math.{method}(log.absent, missing, Math.random())
catch error:
    assert(error, ReferenceError("missing is not defined"))
try:
    Math.{method}(log.order = 8, missing, log.order = 99)
catch error:
    assert(error, ReferenceError("missing is not defined"))
assert(log.order, 9)
"#
            ),
            None,
        );
        let keys = runtime.graph.keys().cloned().collect::<Vec<_>>();
        let error = runtime
            .run(&format!("Math.{method}(log.absent, missing)"))
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Reference);
        assert_eq!(error.message(), "missing is not defined");
        assert_eq!(error.position(), Some(Position::new(1, 1)));
        assert_eq!(runtime.graph.keys().cloned().collect::<Vec<_>>(), keys);
    }
}

#[test]
fn sin_alias_preserves_namespace_references_shadowing_and_method_value_reads() {
    checked(
        &mut Runtime::new(),
        r#"
def Number(value) => 999
assert(Math.Sin(" 0 "), 0)
native = Math
holder = {namespace: Math}
def sine(namespace, angle) => namespace.Sin(angle)
assert([native.Sin(0), holder.namespace.Sin(0), sine(Math, 0), (Math).Sin(0), [Math][0].Sin(0)], [0, 0, 0, 0, 0])
log = Object()
log.order = 0
reference = Math.Sin
assert([Math.sin, Math.Sin, reference], [null, null, null])
reference(log.order = 1)
none = null
none.Sin(log.order = 2)
log.absent.Sin(log.order = 3)
assert(log.order, 0)
record = {Sin: angle -> angle + 10, sin: angle -> angle + 20}
data = {Sin: 7}
assert([record.Sin(2), record.sin(2), data.Sin], [12, 22, 7])
class Namespace:
    def Sin(angle) => angle + 30
namespace = Namespace()
def scoped(Math) => Math.Sin(2)
assert([scoped(record), scoped(namespace), scoped(null)], [12, 32, null])
Math = record
assert([Math.Sin(3), Math.sin(3)], [13, 23])
"#,
        None,
    );
    assert!(builtins::math_constant("Sin").is_none());
    assert!(builtins::math_constant("sin").is_none());
}

#[test]
fn sin_alias_preserves_live_rules_deferral_recovery_and_transaction_graphs() {
    for method in ["Sin", "sin"] {
        let mut runtime = Runtime::new();
        let value = checked(
            &mut runtime,
            &format!(
                r#"
class Reading(angle):
    this.angle = angle
$Reading.wave = Math.{method}($Reading.angle)
first = Reading(0)
second = Reading(1)
extra = 9
alternative = 2
def sine(angle) => Math.{method}(angle, extra)
result = sine(first.angle)
assert([result, first.wave, second.wave], [0, 0, Math.sin(1)])
extra = null
assert(result, null)
extra = 1
assert(result, 0)
first.angle = null
assert([result, first.wave], [null, null])
first.angle = 1
assert([result, first.wave, second.wave], [Math.sin(1), Math.sin(1), Math.sin(1)])
delete first.angle
assert([result, first.wave, second.wave], [null, null, Math.sin(1)])
first.angle = -0
assert([1 / result, 1 / first.wave], [Number.NEGATIVE_INFINITY, Number.NEGATIVE_INFINITY])
try:
    result = Math.{method}(alternative)
    first.angle = 2
    throw "ROLLBACK"
catch error:
    assert(error, "ROLLBACK")
assert([first.angle, 1 / result, second.wave], [0, Number.NEGATIVE_INFINITY, Math.sin(1)])
result
"#
            ),
            Some("0"),
        );
        assert_eq!(number_bits(value), (-0.0_f64).to_bits());
        for dependency in [
            NodeKey::function("sine"),
            NodeKey::property(&ObjectId::named("first"), "angle"),
            NodeKey::variable("extra"),
        ] {
            assert!(
                runtime
                    .graph
                    .reaches(&dependency, &NodeKey::variable("result"))
            );
        }
        assert!(!runtime.graph.reaches(
            &NodeKey::variable("alternative"),
            &NodeKey::variable("result")
        ));
    }
}

#[test]
fn sin_alias_preserves_related_errors_and_positions_without_new_receivers() {
    for (source, kind, message) in [
        ("Math.SIN(0)", ErrorKind::Type, "Math.SIN is not a function"),
        ("Sin(0)", ErrorKind::Reference, "Sin is not defined"),
        (
            "(0).Sin(0)",
            ErrorKind::Type,
            "number.Sin is not a function",
        ),
        (
            "Math.Sin(0, missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), kind);
        assert_eq!(error.message(), message);
        assert_eq!(error.position(), Some(Position::new(1, 1)));
    }
}

#[test]
fn sin_alias_synth_records_execute_returns_and_canonical_assertion_coverage() {
    #[derive(serde::Deserialize)]
    struct Example {
        id: String,
        code: String,
        #[serde(rename = "return")]
        expected: String,
    }

    for line in include_str!("../dataset/nucleoid.synth.165.jsonl").lines() {
        let example: Example = serde_json::from_str(line).unwrap();
        let assertions = common::assertions::protected_assertions(&parse(&example.code).unwrap());
        let mut runtime = Runtime::new();
        let value = checked(&mut runtime, &example.code, Some(&example.expected));
        let actual: serde_json::Value =
            serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap();
        println!(
            "{}",
            serde_json::json!({
                "kind": "sin_alias_synth_execution",
                "id": example.id,
                "canonical_assertions": assertions,
                "assertions_run": runtime.assertions_run(),
                "expected_return": example.expected,
                "actual_return": actual,
                "assertion_failures": runtime.take_assertions().len(),
            })
        );
    }
}

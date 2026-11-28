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
            title: "Math.Ceiling alias".to_string(),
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
fn ceiling_shares_ceil_numeric_bits_coercions_and_supplied_undefined_gates() {
    for input in [
        -0.0,
        0.0,
        -0.25,
        2.2,
        -2.2,
        f64::from_bits(1),
        -f64::from_bits(1),
        f64::MIN_POSITIVE,
        f64::MAX,
        -f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        f64::from_bits(0xfff8_0000_0000_0123),
        f64::from_bits(0x7ff0_0000_0000_0123),
    ] {
        let arguments = [Value::Number(input)];
        assert_eq!(
            number_bits(builtins::math("Ceiling", &arguments).unwrap()),
            number_bits(builtins::math("ceil", &arguments).unwrap())
        );
    }
    for (input, expected) in [(2.2, 3.0_f64), (-2.2, -2.0), (-0.25, -0.0), (0.0, 0.0)] {
        assert_eq!(
            number_bits(builtins::math("Ceiling", &[Value::Number(input)]).unwrap()),
            expected.to_bits()
        );
    }
    let values = [
        Value::Null,
        Value::Bool(false),
        Value::Bool(true),
        Value::string(""),
        Value::string(" 2.2 "),
        Value::string("invalid"),
        Value::List(vec![]),
        Value::List(vec![Value::string("-2.2")]),
        Value::List(vec![Value::Undefined]),
        Value::List(vec![Value::number(1), Value::number(2)]),
        Value::Object(ObjectId::named("probe")),
        Value::Class("Probe".to_string()),
        Value::Date(-3),
        Runtime::new().run("/probe/").unwrap(),
        Runtime::new().run("value -> value").unwrap(),
    ];
    for input in values {
        let arguments = std::slice::from_ref(&input);
        assert_eq!(
            number_bits(builtins::math("Ceiling", arguments).unwrap()),
            number_bits(builtins::math("ceil", arguments).unwrap())
        );
        assert_eq!(
            builtins::math("Ceiling", &[Value::number(2.2), input]).unwrap(),
            Value::number(3)
        );
    }
    for name in ["Ceiling", "ceil"] {
        assert!(f64::from_bits(number_bits(builtins::math(name, &[]).unwrap())).is_nan());
    }
    for position in 0..5 {
        let mut arguments = vec![Value::number(2.2); 5];
        arguments[position] = Value::Undefined;
        for name in ["Ceiling", "ceil", "unknown"] {
            assert_eq!(builtins::math(name, &arguments).unwrap(), Value::Undefined);
        }
    }
}

#[test]
fn native_namespace_routes_shadowing_and_method_value_reads_keep_their_behavior() {
    checked(
        &mut Runtime::new(),
        r#"
def Number(value) => 999
assert(Math.Ceiling(" 2.2 "), 3)
native = Math
holder = {namespace: Math}
def upward(namespace, value) => namespace.Ceiling(value)
assert([native.Ceiling(1.2), holder.namespace.Ceiling(-1.2), upward(Math, 2.2), (Math).Ceiling(3.2), [Math][0].Ceiling(4.2)], [2, -1, 3, 4, 5])
log = Object()
log.order = 0
reference = Math.Ceiling
assert([Math.ceil, Math.Ceiling, reference], [null, null, null])
reference(log.order = 1)
none = null
none.Ceiling(log.order = 2)
log.absent.Ceiling(log.order = 3)
assert(log.order, 0)
record = {Ceiling: value -> value + 10, ceil: value -> value + 20}
data = {Ceiling: 7}
assert([record.Ceiling(2), record.ceil(2), data.Ceiling], [12, 22, 7])
class Namespace:
    def Ceiling(value) => value + 30
namespace = Namespace()
def scoped(Math) => Math.Ceiling(2)
assert([scoped(record), scoped(namespace), scoped(null)], [12, 32, null])
Math = record
assert([Math.Ceiling(3), Math.ceil(3)], [13, 23])
"#,
        None,
    );
    assert!(builtins::math_constant("Ceiling").is_none());
    assert!(builtins::math_constant("ceil").is_none());
}

#[test]
fn all_argument_expressions_are_eager_ordered_once_and_strict_after_undefined() {
    for method in ["Ceiling", "ceil"] {
        checked(
            &mut Runtime::new(),
            &format!(
                r#"
class Log
log = Log()
log.order = 0
result = Math.{method}(log.order = 1.2, log.order = log.order.value * 10 + 2, log.order = log.order.value * 10 + 3)
assert([result, log.order], [2, 143])
deferred = Math.{method}(log.input, log.order = 7)
assert([deferred, log.order], [null, 7])
log.input = 2.2
assert([deferred, log.order], [3, 7])
log.order = 0
mapped = [1.2, 2.4, -2.4].map(value -> Math.{method}(value, log.order = log.order.value * 10 + 1))
assert([mapped, log.order], [[2, 3, -2], 111])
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
    Math.{method}(log.order = 9, missing, log.order = 99)
catch error:
    assert(error, ReferenceError("missing is not defined"))
assert(log.order, 111)
"#
            ),
            None,
        );
    }
}

#[test]
fn named_and_class_rules_preserve_dependencies_null_deferral_and_rollback() {
    for method in ["Ceiling", "ceil"] {
        let mut runtime = Runtime::new();
        checked(
            &mut runtime,
            &format!(
                r#"
class Reading(input):
    this.input = input
$Reading.upper = Math.{method}($Reading.input)
first = Reading(1.2)
second = Reading(-1.2)
extra = 9
alternative = 10.2
def upward(input) => Math.{method}(input, extra)
result = upward(first.input)
assert([result, first.upper, second.upper], [2, 2, -1])
extra = null
assert(result, null)
extra = 1
assert(result, 2)
first.input = null
assert([result, first.upper], [null, null])
first.input = 2.2
assert([result, first.upper, second.upper], [3, 3, -1])
delete first.input
assert([result, first.upper], [null, null])
first.input = -0.25
assert([1 / result, 1 / first.upper], [Number.NEGATIVE_INFINITY, Number.NEGATIVE_INFINITY])
try:
    result = Math.{method}(alternative)
    first.input = 8.2
    throw "ROLLBACK"
catch error:
    assert(error, "ROLLBACK")
assert([first.input, 1 / result, second.upper], [-0.25, Number.NEGATIVE_INFINITY, -1])
result
"#
            ),
            Some("0"),
        );
        for dependency in [
            NodeKey::function("upward"),
            NodeKey::property(&ObjectId::named("first"), "input"),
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
fn unsupported_spellings_receivers_and_strict_errors_are_not_broadened() {
    for spelling in ["ceiling", "CEILING", "Ceil", "Floor", "Truncate"] {
        let error = Runtime::new()
            .run(&format!("Math.{spelling}(1.2)"))
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type);
        assert_eq!(
            error.message(),
            format!("Math.{spelling} is not a function")
        );
    }
    for (source, kind, message) in [
        ("Ceiling(1)", ErrorKind::Reference, "Ceiling is not defined"),
        (
            "Math.Ceiling(1.2, missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "(-2).Ceiling()",
            ErrorKind::Type,
            "number.Ceiling is not a function",
        ),
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), kind);
        assert_eq!(error.message(), message);
        assert_eq!(error.position(), Some(Position::new(1, 1)));
    }
}

#[test]
fn new_synth_records_execute_their_expected_returns_and_every_assertion() {
    #[derive(serde::Deserialize)]
    struct Example {
        code: String,
        #[serde(rename = "return")]
        expected: String,
    }

    for line in include_str!("../dataset/nucleoid.synth.163.jsonl").lines() {
        let example: Example = serde_json::from_str(line).unwrap();
        checked(&mut Runtime::new(), &example.code, Some(&example.expected));
    }
}

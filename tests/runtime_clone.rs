mod common;

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::parse;
use nucleoid::{ErrorKind, ObjectId, Position, Runtime, Value};

fn checked(runtime: &mut Runtime, source: &str, expected: Value) {
    let assertions = common::assertions::protected_assertions(&parse(source).unwrap()).len();
    let before = runtime.assertions_run();
    let value = common::check_with_count(
        runtime,
        &common::Case {
            title: "runtime clone continuation".to_string(),
            source: source.to_string(),
            expected: None,
        },
        assertions,
    )
    .unwrap_or_else(|reason| panic!("{source}\n{reason}"));
    assert_eq!(value, expected, "{source}");
    assert_eq!(runtime.assertions_run() - before, assertions, "{source}");
}

fn numbers(values: &[i32]) -> Value {
    Value::List(values.iter().copied().map(Value::number).collect())
}

fn failures(runtime: &mut Runtime) -> Vec<(Value, Value)> {
    runtime
        .take_assertions()
        .into_iter()
        .map(|failure| (failure.actual, failure.expected))
        .collect()
}

#[test]
fn clone_preserves_live_model_and_separates_continuations() {
    let mut original = Runtime::new();
    checked(
        &mut original,
        r#"
seed = 2
def adjust(value) => value * 3
class Gauge(level):
    this.level = level
    def reading() => this.computed
$Gauge.computed = adjust($Gauge.level) + seed
gauge = Gauge(4)
computed = gauge.computed
members = Gauge.length
seed = 3
assert(seed@first, 2)
assert(seed@last, 3)
assert(gauge.computed, 15)
assert(computed, 15)
assert(gauge.reading(), 15)
assert(members, 1)
[seed, gauge.computed, computed, members]
"#,
        numbers(&[3, 15, 15, 1]),
    );
    let mut branch = original.clone();
    assert_eq!(branch.assertions_run(), 6);
    assert_eq!(original.assertions_run(), 6);
    checked(
        &mut branch,
        r#"
seed = 10
gauge.level = 5
second = Gauge(1)
assert(seed@first, 2)
assert(seed@previous, 3)
assert(gauge.level@first, 4)
assert(gauge.level@last, 5)
assert(gauge.computed, 25)
assert(computed, 25)
assert(gauge.reading(), 25)
assert(members, 2)
assert(second.computed, 13)
[seed, gauge.computed, computed, members, second.computed]
"#,
        numbers(&[10, 25, 25, 2, 13]),
    );
    checked(
        &mut original,
        r#"
seed = 1
gauge.level = 2
assert(seed@previous, 3)
assert(gauge.level@first, 4)
assert(gauge.computed, 7)
assert(computed, 7)
assert(gauge.reading(), 7)
assert(members, 1)
[seed, gauge.computed, computed, members]
"#,
        numbers(&[1, 7, 7, 1]),
    );
    let gauge = ObjectId::named("gauge");
    assert_eq!(
        original.state.variable("gauge"),
        Some(&Value::Object(gauge.clone()))
    );
    assert_eq!(
        branch.state.variable("gauge"),
        Some(&Value::Object(gauge.clone()))
    );
    assert_eq!(
        original.state.property(&gauge, "level"),
        Some(&Value::number(2))
    );
    assert_eq!(
        branch.state.property(&gauge, "level"),
        Some(&Value::number(5))
    );
    checked(
        &mut branch,
        r#"
def adjust(value) => value * 5
$Gauge.computed = adjust($Gauge.level) + seed + 1
class Gauge(level):
    this.level = level * 2
    def reading() => this.computed + 100
third = Gauge(2)
assert(gauge.computed, 36)
assert(computed, 36)
assert(gauge.reading(), 136)
assert(second.computed, 16)
assert(third.level, 4)
assert(third.computed, 31)
assert(third.reading(), 131)
assert(members, 3)
[gauge.computed, computed, third.computed, members]
"#,
        numbers(&[36, 36, 31, 3]),
    );
    checked(
        &mut original,
        r#"
other = Gauge(2)
assert(adjust(2), 6)
assert(gauge.computed, 7)
assert(computed, 7)
assert(gauge.reading(), 7)
assert(other.level, 2)
assert(other.computed, 7)
assert(other.reading(), 7)
assert(members, 2)
[gauge.computed, computed, other.computed, members]
"#,
        numbers(&[7, 7, 7, 2]),
    );
    checked(
        &mut branch,
        "assert(members, 3); assert(gauge.reading(), 136); [members, computed]",
        numbers(&[3, 36]),
    );
}

#[test]
fn clone_keeps_pending_dependencies_deletion_recovery_and_transaction_rollback() {
    let mut original = Runtime::new();
    checked(
        &mut original,
        r#"
base = 3
double = base * 2
class Item(amount):
    this.amount = amount
$Item.total = $Item.amount + base
item = Item(4)
count = Item.length
later = item.optional + base
assert(double, 6)
assert(item.total, 7)
assert(count, 1)
assert(later, null)
[double, item.total, count]
"#,
        numbers(&[6, 7, 1]),
    );
    let mut branch = original.clone();
    checked(
        &mut branch,
        r#"
item.optional = 5
assert(later, 8)
delete base
assert(double, null)
assert(item.total, null)
assert(later, null)
[double, item.total, later, count]
"#,
        Value::List(vec![
            Value::Null,
            Value::Null,
            Value::Null,
            Value::number(1),
        ]),
    );
    let mut recovery = branch.clone();
    checked(
        &mut recovery,
        r#"
base = 9
assert(double, 18)
assert(item.total, 13)
assert(later, 14)
assert(count, 1)
[double, item.total, later, count]
"#,
        numbers(&[18, 13, 14, 1]),
    );
    let before = recovery.assertions_run();
    let blocked = recovery.run("base = 100\ndelete item").unwrap_err();
    assert_eq!(blocked.kind(), ErrorKind::Type);
    assert_eq!(blocked.message(), "Cannot delete object 'item'");
    assert_eq!(blocked.position(), Some(Position::new(2, 1)));
    assert_eq!(recovery.assertions_run(), before);
    let error = recovery
        .run("base = 100\ndelete item.optional\nscratch = Item(99)\nthrow \"abort\"")
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Thrown);
    assert_eq!(error.message(), "abort");
    assert_eq!(error.position(), Some(Position::new(4, 1)));
    assert_eq!(recovery.assertions_run(), before);
    assert!(!recovery.state.has_variable("scratch"));
    assert!(!recovery.graph.contains(&NodeKey::variable("scratch")));
    checked(
        &mut recovery,
        r#"
assert(base@last, 9)
assert(base@previous, null)
assert(double, 18)
assert(item.total, 13)
assert(later, 14)
assert(count, 1)
base = 10
assert(double, 20)
assert(item.total, 14)
assert(later, 15)
delete item.amount
delete item.total
delete item.optional
delete item
assert(count, 0)
item = Item(8)
assert(count, 1)
assert(item.total, 18)
assert(item.amount@first, 8)
assert(later, null)
item.optional = 2
assert(later, 12)
[double, item.total, later, count]
"#,
        numbers(&[20, 18, 12, 1]),
    );
    checked(
        &mut original,
        "assert(double, 6); assert(item.total, 7); assert(later, null); assert(count, 1); [double, item.total, count]",
        numbers(&[6, 7, 1]),
    );
    checked(
        &mut branch,
        "assert(double, null); assert(item.total, null); assert(later, null); assert(count, 1); count",
        Value::number(1),
    );
}

#[test]
fn clone_retains_diagnostics_and_coverage_without_reexecution_or_shared_draining() {
    let mut original = Runtime::new();
    assert_eq!(
        original
            .run("value = 2; twice = value * 2; assert(twice, 4); assert(twice, 99); assert([value, twice], [8, 9]); twice")
            .unwrap(),
        Value::number(4),
    );
    assert_eq!(original.assertions_run(), 3);
    let mut branch = original.clone();
    assert_eq!(original.assertions_run(), 3);
    assert_eq!(branch.assertions_run(), 3);
    let initial = vec![
        (Value::number(4), Value::number(99)),
        (numbers(&[2, 4]), numbers(&[8, 9])),
    ];
    assert_eq!(failures(&mut original), initial);
    assert!(failures(&mut original).is_empty());
    assert_eq!(
        branch
            .run("value = 3; assert(twice, 6); assert(twice, 0); twice")
            .unwrap(),
        Value::number(6),
    );
    assert_eq!(branch.assertions_run(), 5);
    assert_eq!(original.assertions_run(), 3);
    let mut retained = initial;
    retained.push((Value::number(6), Value::number(0)));
    assert_eq!(failures(&mut branch), retained);
    assert!(failures(&mut branch).is_empty());
    assert_eq!(
        original.run("assert(value, 0); twice").unwrap(),
        Value::number(4),
    );
    assert_eq!(
        failures(&mut original),
        vec![(Value::number(2), Value::number(0))]
    );
    assert_eq!(original.assertions_run(), 4);
    assert_eq!(branch.assertions_run(), 5);
    assert!(failures(&mut branch).is_empty());
}

#[test]
fn clone_from_replaces_the_destination_and_clear_is_local() {
    let mut original = Runtime::new();
    checked(
        &mut original,
        "seed = 2; total = seed * 2; record = {values: []}; record.values = [seed, total]; assert(seed, 2); assert(record.values, [2, 4]); record.values",
        numbers(&[2, 4]),
    );
    let record = original.state.variable("record").unwrap().clone();
    let mut destination = Runtime::new();
    assert_eq!(
        destination.run("junk = 9; assert(junk, 0); junk").unwrap(),
        Value::number(9),
    );
    destination.clone_from(&original);
    assert_eq!(destination.assertions_run(), 2);
    assert!(!destination.state.has_variable("junk"));
    assert!(failures(&mut destination).is_empty());
    assert_eq!(destination.run("record").unwrap(), record);
    checked(
        &mut destination,
        "seed = 5; assert(record.values, [5, 10]); record.values",
        numbers(&[5, 10]),
    );
    let original_json: serde_json::Value =
        serde_json::from_str(&original.serialize_json(&record).unwrap()).unwrap();
    let destination_json: serde_json::Value =
        serde_json::from_str(&destination.serialize_json(&record).unwrap()).unwrap();
    assert_eq!(
        original_json.get("values"),
        Some(&serde_json::json!([2.0, 4.0]))
    );
    assert_eq!(
        destination_json.get("values"),
        Some(&serde_json::json!([5.0, 10.0]))
    );
    let before = destination.assertions_run();
    destination.clear();
    assert_eq!(destination.assertions_run(), before);
    assert!(destination.graph.is_empty());
    assert!(!destination.state.has_variable("record"));
    checked(
        &mut original,
        "seed = 3; assert(total, 6); assert(record.values, [3, 6]); record.values",
        numbers(&[3, 6]),
    );
    checked(
        &mut destination,
        "seed = 9; total = seed + 1; assert(total, 10); total",
        Value::number(10),
    );
    assert_eq!(original.state.variable("seed"), Some(&Value::number(3)));
    assert_eq!(destination.state.variable("seed"), Some(&Value::number(9)));
}

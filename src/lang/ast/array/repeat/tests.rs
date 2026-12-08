use super::*;
use crate::builtins::string_method;
use crate::value::ObjectId;

fn numbers(values: &[f64]) -> Vec<Value> {
    values.iter().copied().map(Value::Number).collect()
}

fn repeated(items: &[Value], arguments: &[Value]) -> Vec<Value> {
    let Value::List(result) = repeat_items(items.to_vec(), arguments).unwrap() else {
        panic!("repeat returns a list");
    };
    result
}

#[test]
fn repeat_lists_the_items_count_times_in_receiver_order() {
    for length in 0..6_usize {
        let items: Vec<Value> = (0..length)
            .map(|index| Value::Number(number::from_usize(index) * 3.0 + 1.0))
            .collect();
        for count in 0..6_usize {
            let result = repeated(&items, &[Value::Number(number::from_usize(count))]);
            let expected: Vec<Value> = (0..count).flat_map(|_| items.clone()).collect();
            assert_eq!(result, expected, "{length} {count}");
            assert_eq!(result.capacity(), result.len(), "{length} {count}");
        }
    }
}

#[test]
fn the_count_converts_as_the_count_of_the_string_method() {
    for (count, times) in [
        (Value::Number(2.9), 2),
        (Value::Number(0.5), 0),
        (Value::Number(-0.0), 0),
        (Value::Number(-1.0), 0),
        (Value::Number(f64::NAN), 0),
        (Value::Number(f64::NEG_INFINITY), 0),
        (Value::String("2".to_string()), 2),
        (Value::String(" 3 ".to_string()), 3),
        (Value::String(String::new()), 0),
        (Value::String("x".to_string()), 0),
        (Value::Bool(true), 1),
        (Value::Bool(false), 0),
        (Value::Null, 0),
        (Value::Undefined, 0),
        (Value::List(numbers(&[3.0])), 3),
        (Value::List(Vec::new()), 0),
        (Value::List(numbers(&[1.0, 2.0])), 0),
        (Value::Date(2), 2),
        (Value::Class("Seat".to_string()), 0),
        (Value::Object(ObjectId::from("o")), 0),
    ] {
        let arguments = std::slice::from_ref(&count);
        let Value::String(text) = string_method("a", "repeat", arguments).unwrap() else {
            panic!("the string method returns a string");
        };
        assert_eq!(text.len(), times, "{count:?}");
        assert_eq!(
            repeated(&numbers(&[7.0]), arguments).len(),
            times,
            "{count:?}"
        );
    }
    assert_eq!(repeated(&numbers(&[7.0, 8.0]), &[]), Vec::new());
}

#[test]
fn a_result_too_large_to_hold_raises_one_type_error() {
    for (items, count) in [
        (numbers(&[1.0, 2.0]), f64::INFINITY),
        (numbers(&[1.0]), f64::INFINITY),
        (numbers(&[1.0]), f64::MAX),
        (numbers(&[1.0]), 1e18),
        (numbers(&[1.0, 2.0]), 1e19),
        (vec![Value::List(numbers(&[1.0]))], 1e300),
    ] {
        let error = repeat_items(items, &[Value::Number(count)]).unwrap_err();
        assert_eq!(error.message(), SIZE_ERROR, "{count}");
    }
    for count in [f64::INFINITY, f64::MAX, 1e18] {
        assert_eq!(repeated(&[], &[Value::Number(count)]), Vec::new());
    }
}

#[test]
fn the_items_are_the_items_themselves_and_extra_arguments_are_ignored() {
    let instances: Vec<Value> = ["a", "b"]
        .iter()
        .map(|name| Value::Object(ObjectId::from(*name)))
        .collect();
    let nested = Value::List(numbers(&[7.0]));
    let mut mixed = instances.clone();
    mixed.push(nested.clone());
    mixed.push(Value::Null);
    mixed.push(Value::Undefined);
    let result = repeated(
        &mixed,
        &[Value::Number(2.0), Value::Number(9.0), Value::Null],
    );
    let mut expected = mixed.clone();
    expected.extend(mixed);
    assert_eq!(result, expected);
    assert_eq!(result[0], instances[0]);
    assert_eq!(result[7], nested);
}

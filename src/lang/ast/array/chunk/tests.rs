use super::*;
use crate::value::ObjectId;

fn numbers(values: &[f64]) -> Vec<Value> {
    values.iter().copied().map(Value::Number).collect()
}

fn rows(values: &[&[f64]]) -> Value {
    Value::List(values.iter().map(|row| Value::List(numbers(row))).collect())
}

#[test]
fn consecutive_sublists_keep_the_receiver_order_and_a_short_last_one() {
    let items = numbers(&[1.0, 2.0, 3.0, 4.0, 5.0]);
    for (size, expected) in [
        (1.0, rows(&[&[1.0], &[2.0], &[3.0], &[4.0], &[5.0]])),
        (2.0, rows(&[&[1.0, 2.0], &[3.0, 4.0], &[5.0]])),
        (3.0, rows(&[&[1.0, 2.0, 3.0], &[4.0, 5.0]])),
        (5.0, rows(&[&[1.0, 2.0, 3.0, 4.0, 5.0]])),
        (6.0, rows(&[&[1.0, 2.0, 3.0, 4.0, 5.0]])),
        (1e300, rows(&[&[1.0, 2.0, 3.0, 4.0, 5.0]])),
    ] {
        let chunked = chunk_items(items.clone(), &[Value::Number(size)]).unwrap();
        assert_eq!(chunked, expected, "{size}");
    }
    let even = chunk_items(numbers(&[1.0, 2.0, 3.0, 4.0]), &[Value::Number(2.0)]).unwrap();
    assert_eq!(even, rows(&[&[1.0, 2.0], &[3.0, 4.0]]));
    let empty = chunk_items(Vec::new(), &[Value::Number(3.0)]).unwrap();
    assert_eq!(empty, Value::List(Vec::new()));
}

#[test]
fn the_items_are_the_items_themselves_and_extra_arguments_are_ignored() {
    let items: Vec<Value> = ["a", "b", "c"]
        .iter()
        .map(|name| Value::Object(ObjectId::from(*name)))
        .collect();
    let nested = Value::List(numbers(&[7.0]));
    let mut mixed = items.clone();
    mixed.push(nested.clone());
    let chunked = chunk_items(mixed, &[Value::Number(2.0), Value::Number(9.0)]).unwrap();
    assert_eq!(
        chunked,
        Value::List(vec![
            Value::List(items[..2].to_vec()),
            Value::List(vec![items[2].clone(), nested]),
        ])
    );
}

#[test]
fn only_positive_whole_numbers_are_sizes() {
    assert_eq!(
        chunk_items(numbers(&[1.0, 2.0, 3.0]), &[Value::Number(2.0)]).unwrap(),
        rows(&[&[1.0, 2.0], &[3.0]])
    );
    for size in [
        None,
        Some(Value::Number(0.0)),
        Some(Value::Number(-0.0)),
        Some(Value::Number(-1.0)),
        Some(Value::Number(0.5)),
        Some(Value::Number(1.5)),
        Some(Value::Number(f64::NAN)),
        Some(Value::Number(f64::INFINITY)),
        Some(Value::Number(f64::NEG_INFINITY)),
        Some(Value::String("2".to_string())),
        Some(Value::Bool(true)),
        Some(Value::Null),
        Some(Value::Undefined),
        Some(Value::List(numbers(&[2.0]))),
        Some(Value::Date(2)),
        Some(Value::Class("Seat".to_string())),
        Some(Value::Object(ObjectId::from("o"))),
    ] {
        for receiver in [numbers(&[1.0, 2.0, 3.0]), Vec::new()] {
            let error = chunk_items(receiver, size.as_slice()).unwrap_err();
            assert_eq!(error.message(), SIZE_ERROR, "{size:?}");
        }
    }
}

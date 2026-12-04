use super::*;
use crate::number;
use crate::value::ObjectId;

fn numbers(values: &[f64]) -> Vec<Value> {
    values.iter().copied().map(Value::Number).collect()
}

fn rows(values: &[&[f64]]) -> Value {
    Value::List(values.iter().map(|row| Value::List(numbers(row))).collect())
}

#[test]
fn windows_list_every_run_of_consecutive_items_in_receiver_order() {
    let items = numbers(&[1.0, 2.0, 3.0, 4.0, 5.0]);
    for (size, expected) in [
        (1.0, rows(&[&[1.0], &[2.0], &[3.0], &[4.0], &[5.0]])),
        (
            2.0,
            rows(&[&[1.0, 2.0], &[2.0, 3.0], &[3.0, 4.0], &[4.0, 5.0]]),
        ),
        (
            3.0,
            rows(&[&[1.0, 2.0, 3.0], &[2.0, 3.0, 4.0], &[3.0, 4.0, 5.0]]),
        ),
        (5.0, rows(&[&[1.0, 2.0, 3.0, 4.0, 5.0]])),
        (6.0, rows(&[])),
        (1e300, rows(&[])),
    ] {
        let windows = window_items(&items, &[Value::Number(size)]).unwrap();
        assert_eq!(windows, expected, "{size}");
    }
}

#[test]
fn every_length_and_size_gives_the_windows_that_start_at_each_position() {
    for length in 0..8_usize {
        let items: Vec<Value> = (0..length)
            .map(|index| Value::Number(number::from_usize(index) * 3.0 + 1.0))
            .collect();
        for size in 1..10_usize {
            let size_value = Value::Number(number::from_usize(size));
            let Value::List(windows) = window_items(&items, &[size_value]).unwrap() else {
                panic!("windows are a list");
            };
            let starts = (length + 1).saturating_sub(size);
            assert_eq!(windows.len(), starts, "{length} {size}");
            for (start, window) in windows.iter().enumerate() {
                assert_eq!(
                    window,
                    &Value::List(items[start..start + size].to_vec()),
                    "{length} {size} {start}"
                );
            }
        }
    }
}

#[test]
fn the_items_are_the_items_themselves_and_extra_arguments_are_ignored() {
    let instances: Vec<Value> = ["a", "b", "c"]
        .iter()
        .map(|name| Value::Object(ObjectId::from(*name)))
        .collect();
    let nested = Value::List(numbers(&[7.0]));
    let mut mixed = instances.clone();
    mixed.push(nested.clone());
    mixed.push(Value::Null);
    let windows = window_items(&mixed, &[Value::Number(3.0), Value::Number(9.0)]).unwrap();
    assert_eq!(
        windows,
        Value::List(vec![
            Value::List(instances.clone()),
            Value::List(vec![
                instances[1].clone(),
                instances[2].clone(),
                nested.clone()
            ]),
            Value::List(vec![instances[2].clone(), nested, Value::Null]),
        ])
    );
}

#[test]
fn only_positive_whole_numbers_are_sizes() {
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
        Some(Value::Class("Frame".to_string())),
        Some(Value::Object(ObjectId::from("o"))),
    ] {
        for receiver in [numbers(&[1.0, 2.0, 3.0]), Vec::new()] {
            let error = window_items(&receiver, size.as_slice()).unwrap_err();
            assert_eq!(error.message(), SIZE_ERROR, "{size:?}");
        }
    }
}

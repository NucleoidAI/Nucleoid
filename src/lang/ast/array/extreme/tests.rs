use super::{Extreme, Unordered, is_unordered};
use crate::lang::ast::Direction;
use crate::value::Value;

fn kept(direction: Direction, keys: &[Value]) -> Option<usize> {
    let mut extreme = Extreme::new(direction);
    for (index, key) in keys.iter().enumerate() {
        extreme.offer(index, key.clone()).unwrap();
    }
    extreme.into_item()
}

#[test]
fn the_first_of_equal_extreme_items_is_kept() {
    let keys = [3, 1, 5, 5, 1].map(Value::number);
    assert_eq!(kept(Direction::Maximize, &keys), Some(2));
    assert_eq!(kept(Direction::Minimize, &keys), Some(1));
    assert_eq!(kept(Direction::Maximize, &keys[..1]), Some(0));
    assert_eq!(kept(Direction::Minimize, &[]), None);
}

#[test]
fn a_key_that_does_not_compare_with_the_kept_one_leaves_it() {
    let text = |text: &str| Value::String(text.into());
    let keys = [Value::number(1), text("x"), Value::number(2)];
    assert_eq!(kept(Direction::Maximize, &keys), Some(2));
    assert_eq!(kept(Direction::Minimize, &keys), Some(0));
    assert_eq!(
        kept(Direction::Maximize, &[text("x"), Value::number(2)]),
        Some(0)
    );
    assert_eq!(kept(Direction::Maximize, &[text("b"), text("c")]), Some(1));
}

#[test]
fn keys_without_an_order_are_told_apart() {
    for unordered in [Value::Undefined, Value::Number(f64::NAN)] {
        assert!(is_unordered(&unordered), "{unordered:?}");
    }
    for ordered in [
        Value::Null,
        Value::Bool(false),
        Value::number(0),
        Value::String("x".into()),
    ] {
        assert!(!is_unordered(&ordered), "{ordered:?}");
    }
}

#[test]
fn a_key_without_an_order_is_refused_and_leaves_the_kept_item() {
    for direction in Direction::ALL {
        for unordered in [Value::Undefined, Value::Number(f64::NAN)] {
            let mut extreme = Extreme::new(direction);
            assert_eq!(extreme.offer(0, unordered.clone()), Err(Unordered));
            assert_eq!(extreme.offer(1, Value::number(1)), Ok(()));
            assert_eq!(extreme.offer(2, unordered), Err(Unordered));
            assert_eq!(extreme.into_item(), Some(1));
        }
    }
}

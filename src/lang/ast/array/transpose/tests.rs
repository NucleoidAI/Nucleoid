use super::*;
use crate::error::ErrorKind;
use crate::value::ObjectId;

fn numbers(values: &[f64]) -> Vec<Value> {
    values.iter().copied().map(Value::Number).collect()
}

fn rows(values: &[&[f64]]) -> Vec<Value> {
    values.iter().map(|row| Value::List(numbers(row))).collect()
}

fn failure(items: Vec<Value>, receiver: &str) -> (ErrorKind, String) {
    let error = transpose_items(items, receiver).unwrap_err();
    (error.kind(), error.message())
}

#[test]
fn column_j_lists_item_j_of_every_row_in_row_order() {
    for (grid, columns) in [
        (
            rows(&[&[1.0, 2.0, 3.0], &[4.0, 5.0, 6.0]]),
            rows(&[&[1.0, 4.0], &[2.0, 5.0], &[3.0, 6.0]]),
        ),
        (
            rows(&[&[1.0, 2.0], &[3.0, 4.0], &[5.0, 6.0]]),
            rows(&[&[1.0, 3.0, 5.0], &[2.0, 4.0, 6.0]]),
        ),
        (rows(&[&[1.0, 2.0, 3.0]]), rows(&[&[1.0], &[2.0], &[3.0]])),
        (rows(&[&[1.0], &[2.0], &[3.0]]), rows(&[&[1.0, 2.0, 3.0]])),
        (rows(&[&[7.0]]), rows(&[&[7.0]])),
        (Vec::new(), Vec::new()),
        (rows(&[&[]]), Vec::new()),
        (rows(&[&[], &[], &[]]), Vec::new()),
    ] {
        let transposed = transpose_items(grid.clone(), "g").unwrap();
        assert_eq!(transposed, Value::List(columns.clone()), "{grid:?}");
        if !columns.is_empty() {
            assert_eq!(
                transpose_items(columns, "g").unwrap(),
                Value::List(grid),
                "transposing twice gives the rows back"
            );
        }
    }
}

#[test]
fn the_items_are_the_items_themselves() {
    let instance = Value::Object(ObjectId::from("a"));
    let nested = Value::List(numbers(&[7.0, 8.0]));
    let text = Value::String("ab".to_string());
    let grid = vec![
        Value::List(vec![instance.clone(), Value::Null]),
        Value::List(vec![nested.clone(), Value::Undefined]),
        Value::List(vec![text.clone(), Value::Bool(true)]),
    ];
    assert_eq!(
        transpose_items(grid, "g").unwrap(),
        Value::List(vec![
            Value::List(vec![instance, nested, text]),
            Value::List(vec![Value::Null, Value::Undefined, Value::Bool(true)]),
        ])
    );
}

#[test]
fn a_row_that_is_not_a_list_raises_a_type_error_naming_the_receiver() {
    for row in [
        Value::Null,
        Value::Undefined,
        Value::Number(3.0),
        Value::String("ab".to_string()),
        Value::Bool(true),
        Value::Object(ObjectId::from("o")),
        Value::Class("Seat".to_string()),
        Value::Date(2),
    ] {
        for grid in [
            vec![row.clone()],
            vec![row.clone(), Value::List(numbers(&[1.0]))],
            vec![Value::List(numbers(&[1.0])), row.clone()],
            vec![Value::List(Vec::new()), row.clone()],
        ] {
            assert_eq!(
                failure(grid, "grid"),
                (
                    ErrorKind::Type,
                    "grid.transpose expects a list of lists".to_string()
                ),
                "{row:?}"
            );
        }
    }
}

#[test]
fn rows_of_other_lengths_raise_a_type_error_naming_the_receiver() {
    for grid in [
        rows(&[&[1.0, 2.0], &[3.0]]),
        rows(&[&[1.0], &[2.0, 3.0]]),
        rows(&[&[], &[1.0]]),
        rows(&[&[1.0], &[]]),
        rows(&[&[1.0, 2.0], &[3.0, 4.0], &[5.0]]),
        rows(&[&[1.0, 2.0], &[3.0, 4.0], &[5.0, 6.0, 7.0]]),
    ] {
        assert_eq!(
            failure(grid, "Board.grid"),
            (
                ErrorKind::Type,
                "Board.grid.transpose expects rows of equal length".to_string()
            )
        );
    }
}

#[test]
fn the_first_failing_row_decides_which_error_is_raised() {
    let mut length_first = rows(&[&[1.0, 2.0], &[3.0]]);
    length_first.push(Value::Number(4.0));
    assert_eq!(
        failure(length_first, "g").1,
        "g.transpose expects rows of equal length"
    );
    let mut list_first = rows(&[&[1.0]]);
    list_first.push(Value::Null);
    list_first.extend(rows(&[&[2.0, 3.0]]));
    assert_eq!(
        failure(list_first, "g").1,
        "g.transpose expects a list of lists"
    );
}

#[test]
fn every_column_fills_its_reservation_exactly() {
    for (height, width) in [(1, 1), (1, 4), (3, 3), (5, 2), (17, 3)] {
        let row = Value::List(vec![Value::Bool(true); width]);
        let Value::List(columns) = transpose_items(vec![row; height], "g").unwrap() else {
            panic!("transpose returns a list");
        };
        assert_eq!(columns.len(), width);
        assert_eq!(columns.capacity(), width, "{height} rows of {width}");
        for column in columns {
            let Value::List(items) = column else {
                panic!("every column is a list");
            };
            assert_eq!(items.len(), height);
            assert_eq!(items.capacity(), height, "{height} rows of {width}");
        }
    }
}

use super::test::{Check, Test};
use crate::lang::ast::BinaryOp;
use crate::value::{ObjectId, Value, format_number};

const LARGEST: f64 = 4_503_599_627_370_496.0;
const NOWHERE: &str = "?";
const LEAST: &str = "\0";

#[derive(Debug, Default)]
struct Constants {
    numbers: Vec<f64>,
    strings: Vec<String>,
    objects: Vec<ObjectId>,
    lists: Vec<Value>,
}

impl Constants {
    fn add(&mut self, value: &Value) -> Option<()> {
        match value {
            Value::Null => Some(()),
            Value::Bool(_) | Value::Number(_) => {
                let number = value.to_number();
                (number.abs() < LARGEST).then(|| self.numbers.push(number))
            }
            Value::String(text) => {
                self.strings.push(text.clone());
                Some(())
            }
            Value::Object(id) => {
                self.objects.push(id.clone());
                Some(())
            }
            Value::Undefined
            | Value::List(_)
            | Value::Class(_)
            | Value::Date(_)
            | Value::Regex(_)
            | Value::Function(_) => None,
        }
    }

    fn add_test(&mut self, test: &Test) -> Option<()> {
        let Test::Ask {
            check: Check::Compare(comparison),
            ..
        } = test
        else {
            return Some(());
        };
        let value = &comparison.constant.value;
        match (comparison.operator, value) {
            (BinaryOp::In | BinaryOp::NotIn, Value::List(items)) => {
                for item in items {
                    if matches!(item, Value::Object(_)) {
                        return None;
                    }
                    self.add(item)?;
                    self.lists.push(item.clone());
                }
                Some(())
            }
            (BinaryOp::In | BinaryOp::NotIn, _) => None,
            _ => self.add(value),
        }
    }

    fn kinds(&self) -> usize {
        [
            self.numbers.is_empty(),
            self.strings.is_empty(),
            self.objects.is_empty(),
        ]
        .into_iter()
        .filter(|is_empty| !is_empty)
        .count()
    }
}

#[must_use]
pub(super) fn witnesses<'t>(tests: impl IntoIterator<Item = &'t Test>) -> Option<Vec<Value>> {
    let mut constants = Constants::default();
    for test in tests {
        constants.add_test(test)?;
    }
    if constants.kinds() > 1 {
        return None;
    }
    let mut numbers = constants.numbers;
    for text in &constants.strings {
        let number = Value::String(text.clone()).to_number();
        if number.is_nan() {
            continue;
        }
        if number.abs() >= LARGEST {
            return None;
        }
        numbers.push(number);
    }
    let mut values = vec![
        Value::Undefined,
        Value::Null,
        Value::Bool(false),
        Value::Bool(true),
        Value::Number(f64::NAN),
        Value::String(String::new()),
        Value::List(Vec::new()),
        Value::Object(ObjectId::named(NOWHERE)),
    ];
    for number in regions(numbers) {
        values.push(Value::Number(number));
        values.push(Value::List(vec![Value::Number(number)]));
        if constants.strings.is_empty() {
            values.push(Value::String(format_number(number)));
        }
    }
    let other = if constants.strings.is_empty() {
        NOWHERE
    } else {
        LEAST
    };
    values.push(Value::String(other.to_owned()));
    for text in constants.strings {
        values.push(Value::String(format!("{text}\0")));
        values.push(Value::String(text));
    }
    values.extend(constants.objects.into_iter().map(Value::Object));
    values.extend(constants.lists);
    Some(values)
}

fn regions(mut numbers: Vec<f64>) -> Vec<f64> {
    numbers.push(0.0);
    numbers.sort_by(f64::total_cmp);
    numbers.dedup();
    let mut found = Vec::with_capacity(numbers.len() * 2 + 1);
    let mut previous: Option<f64> = None;
    for number in numbers {
        found.push(match previous {
            Some(previous) => previous + (number - previous) / 2.0,
            None => number - 1.0,
        });
        found.push(number);
        previous = Some(number);
    }
    found.extend(previous.map(|last| last + 1.0));
    found
}

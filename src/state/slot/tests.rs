use super::*;
use crate::Runtime;
use crate::transaction::Transaction;

fn numbers(items: &[f64]) -> Value {
    Value::List(items.iter().copied().map(Value::Number).collect())
}

#[test]
fn a_rollback_seals_a_history_only_when_the_value_is_not_its_last_version() {
    let mut runtime = Runtime::new();
    runtime.run("items = [1, 2, 3, 4, 5, 6, 7, 8]").unwrap();
    let (_, mut change) = runtime.run_undoable("items.push(9)").unwrap();
    let items = HistoryKey::Variable("items".to_string());
    let Runtime { state, graph, .. } = &mut runtime;

    let mut undone = change.rollback_undoable(state, graph);
    assert_eq!(state.current_version(&items), Some(0));
    undone.rollback(state, graph);
    assert_eq!(state.current_version(&items), Some(1));

    let mut other = Transaction::new();
    other.start();
    other.record_variable("items", Some(numbers(&[5.0])));
    other.rollback(state, graph);
    assert_eq!(state.slot(&items), Some(&numbers(&[5.0])));
    assert_eq!(state.current_version(&items), None);
}

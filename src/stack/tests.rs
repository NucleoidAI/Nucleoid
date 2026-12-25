use super::*;
use crate::lang::ast::Expr;
use crate::nuc::property::{Owner, Property};
use crate::nuc::variable::Variable;
use crate::value::{ObjectId, Value};

fn queued() -> Runtime {
    let mut runtime = Runtime::new();
    runtime
        .run("s = 1\nlate = 0\nx = late + s\ny = late + s\nfree = s\nlate = s")
        .unwrap();
    runtime.queue_dependents(&NodeKey::variable("s"));
    runtime
}

fn next(runtime: &mut Runtime) -> Option<String> {
    let next = runtime.stack.pop(&runtime.graph).unwrap();
    next.map(|key| key.to_string())
}

#[test]
fn a_waiting_statement_is_looked_at_again_only_after_its_source_is_taken() {
    let mut runtime = queued();
    for (expected, queued, looked_at_next) in
        [("free", 3, 1), ("late", 2, 2), ("x", 1, 1), ("y", 0, 0)]
    {
        assert_eq!(next(&mut runtime).as_deref(), Some(expected));
        assert_eq!(runtime.stack.len(), queued, "{expected}");
        assert_eq!(runtime.stack.pending.len(), looked_at_next, "{expected}");
    }
    assert!(runtime.stack.is_empty());
    assert_eq!(next(&mut runtime), None);
}

#[test]
fn rewiring_any_statement_but_the_running_one_brings_the_waiting_ones_back() {
    let [outer, running] = ["outer", "free"].map(NodeKey::variable);
    let mut runtime = queued();
    runtime.stack.running.insert(outer.clone());
    assert_eq!(next(&mut runtime).as_deref(), Some(running.as_str()));
    runtime.stack.running.insert(running.clone());

    runtime.stack.rewired(&running);
    assert_eq!(runtime.stack.pending.len(), 1);
    runtime.stack.rewired(&outer);
    assert_eq!(runtime.stack.pending.len(), 3);
    assert_eq!(next(&mut runtime).as_deref(), Some("late"));
}

#[test]
fn a_change_inside_a_statement_is_followed_at_once() {
    let mut runtime = Runtime::new();
    runtime
        .run("o = {x: 1}\ndouble = o.x * 2\ndef after(change): return double")
        .unwrap();
    let read = runtime.run("after(o.x = 5)").unwrap();
    assert_eq!(read.to_string(), "10");
}

#[test]
fn the_last_phase_of_an_assignment_runs_the_statements_that_it_queued() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Hall(this.seats)\nmain = Hall(1)\nx = 1\ntotal = x + main.seats")
        .unwrap();
    let scope = &mut Scope::new();
    let five = || Expr::Number(5.0);

    let mut variable = Variable::new("x".to_owned(), five());
    variable.run(&mut runtime, scope).unwrap();
    variable.after(&mut runtime).unwrap();
    assert_eq!(runtime.state.variable("total"), Some(&Value::Number(6.0)));

    let hall = Owner::Object(ObjectId::named("main"));
    let mut property = Property::new(hall, "seats".to_owned(), five());
    property.run(&mut runtime, scope).unwrap();
    property.after(&mut runtime).unwrap();
    assert_eq!(runtime.state.variable("total"), Some(&Value::Number(10.0)));
}

fn noted(runtime: &mut Runtime, name: &str) -> Arc<Change> {
    runtime.traced_change(Fact::Variable(name)).unwrap()
}

#[test]
fn a_queued_statement_keeps_its_first_fact_with_that_facts_latest_change() {
    let mut runtime = Runtime::new();
    runtime.set_error_traces(true);
    let [first, other, latest] = ["s", "late", "s"].map(|name| noted(&mut runtime, name));
    let reader = NodeKey::variable("x");
    let unread = NodeKey::variable("y");
    let mut stack = Stack::new();
    for change in [&first, &other] {
        stack.push(1, reader.clone(), Some(change));
        assert!(Arc::ptr_eq(&stack.causes[&reader], &first));
    }
    stack.push(1, reader.clone(), Some(&latest));
    stack.push(1, reader.clone(), Some(&other));
    stack.push(1, reader.clone(), None);
    stack.push(2, unread.clone(), None);
    assert_eq!(stack.len(), 2);
    assert!(stack.nested().causes.is_empty());

    let taken = stack.take_cause(&reader).unwrap();
    assert!(Arc::ptr_eq(&taken, &latest));
    assert!(stack.take_cause(&reader).is_none());
    assert!(stack.take_cause(&unread).is_none());

    stack.push(3, reader.clone(), Some(&other));
    stack.clear();
    assert!(stack.take_cause(&reader).is_none());
}

#[test]
fn a_change_that_nothing_reads_is_not_noted() {
    let mut runtime = Runtime::new();
    runtime.set_error_traces(true);
    runtime.run("a = 1\nb = a * 2\nalone = 1").unwrap();
    for (name, notes) in [("alone", 0), ("a", 1)] {
        runtime.queue_change(Fact::Variable(name), true);
        assert_eq!(runtime.stack.causes.len(), notes, "{name}");
    }
    runtime.set_error_traces(false);
    runtime.stack.clear();
    runtime.queue_change(Fact::Variable("a"), true);
    assert!(runtime.stack.causes.is_empty());
    assert_eq!(runtime.stack.len(), 1);
}

#[test]
fn the_statement_declared_first_stands_for_a_cycle_of_waiting_ones() {
    let mut runtime = queued();
    assert_eq!(runtime.stack.earliest_waiting(), None);
    assert!(
        runtime
            .stack
            .ready(&runtime.graph, Wait::Upstream)
            .is_some()
    );
    assert_eq!(
        runtime.stack.earliest_waiting(),
        Some(NodeKey::variable("x"))
    );
}

use super::*;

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

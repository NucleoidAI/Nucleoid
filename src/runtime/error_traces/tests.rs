use super::extent::MAX_VALUE_LENGTH;
use super::*;
use crate::error::Error;

const LINKS: usize = 1_000_000;

fn tracing() -> Runtime {
    let mut runtime = Runtime::new();
    runtime.set_error_traces(true);
    runtime
}

fn steps(error: &Error) -> Vec<String> {
    error.trace().iter().map(ToString::to_string).collect()
}

fn rule(name: &str) -> Rule {
    Rule {
        node: Arc::from(name),
        text: Arc::from(name),
    }
}

#[track_caller]
fn assert_idle(runtime: &Runtime, source: &str) {
    assert!(runtime.traces.current.is_none(), "{source}");
    assert_eq!(runtime.traces.unprepared_depth, None, "{source}");
}

#[test]
fn every_way_out_of_an_evaluation_restores_the_one_around_it() {
    let setup = "class Room(this.temp)\nlab = Room(20)\nx = 1\ny = x * 2\nif x > 5: throw \"x\"";
    for source in [
        "x = 2",
        "x = 6",
        "missing",
        "Room(5)",
        "every Room.warm = .temp > 10",
        "every Room.warm = .temp > missing",
        "if any Room.temp > missing.value: throw \"hot\"",
        "if any Room.temp > 10: throw \"hot\"",
        "if any Room.temp > 10:\n    if x < 5: throw \"nested\"",
        "try:\n    x = 6\ncatch e:\n    caught = e",
        "suppose x = 2: y",
        "suppose x = 6: y",
        "solve x in [6, 7, 3]: y > 5",
        "solve x in [6, 7]: y > 5",
        "delete x",
    ] {
        let mut runtime = tracing();
        runtime.run(setup).unwrap();
        let outcome = runtime.run(source);
        assert_idle(&runtime, source);
        let traced = runtime.run("x = 9").map_err(|error| steps(&error));
        if source != "delete x" {
            let expected = ["in if(x>5)", "after x = 9.0"].map(str::to_owned);
            assert_eq!(traced, Err(expected.to_vec()), "{source}: {outcome:?}");
        }
        assert_idle(&runtime, source);
    }
}

#[test]
fn nothing_is_recorded_without_the_setting() {
    let mut runtime = Runtime::new();
    let error = runtime
        .run("class Room(this.temp)\nif any Room.temp > 30: throw \"hot\"\nlab = Room(20)\nlab.temp = 35")
        .unwrap_err();
    assert_eq!(error.trace(), []);
    let node = NodeKey::variable("x");
    assert!(runtime.traced_change(Fact::Unvalued(&node)).is_none());
    assert!(runtime.begin_rerun(&node).is_none());
    assert_idle(&runtime, "without the setting");
}

#[test]
fn a_statement_that_the_graph_does_not_hold_is_written_as_its_name() {
    let mut runtime = tracing();
    let node = NodeKey::variable("gone");
    assert_eq!(runtime.rule_text(&node), "gone");
    let evaluating = runtime.begin_rerun(&node);
    let failed = runtime.end_evaluation::<()>(evaluating, Err(Error::type_error("late")));
    assert_eq!(steps(&failed.unwrap_err()), ["in gone"]);
    assert_idle(&runtime, "gone");
}

#[test]
fn a_note_leaves_out_a_value_that_is_too_large_to_be_shown() {
    let mut runtime = tracing();
    let longest = MAX_VALUE_LENGTH - "\"\"".len();
    for (length, noted) in [
        (1, true),
        (longest, true),
        (longest + 1, false),
        (100 * MAX_VALUE_LENGTH, false),
    ] {
        runtime.run(&format!("x = \"a\".repeat({length})")).unwrap();
        let change = runtime.note_change(Fact::Variable("x"));
        assert_eq!(change.value.is_some(), noted, "{length}");
        assert_eq!(&*change.node, "x");
    }
    for (items, noted) in [(10, true), (2_499, true), (2_500, false), (4_000, false)] {
        runtime.run(&format!("x = [1].repeat({items})")).unwrap();
        let change = runtime.note_change(Fact::Variable("x"));
        assert_eq!(change.value.is_some(), noted, "{items}");
    }
}

#[test]
fn a_long_history_of_evaluations_is_released_without_recursion() {
    let mut last = Arc::new(Evaluation {
        rule: rule("first"),
        reason: None,
    });
    for link in 0..LINKS {
        let reason = if link % 2 == 0 {
            Reason::Change(Arc::new(Change {
                node: Arc::from("x"),
                value: None,
                maker: Some(last),
            }))
        } else {
            Reason::Within(last)
        };
        last = Arc::new(Evaluation {
            rule: rule("next"),
            reason: Some(reason),
        });
    }
    let kept = Arc::clone(&last);
    drop(last);
    assert_eq!(Arc::strong_count(&kept), 1);
    drop(kept);
}

#[test]
fn a_released_evaluation_keeps_the_history_that_others_still_use() {
    let first = Arc::new(Evaluation {
        rule: rule("first"),
        reason: None,
    });
    let change = Arc::new(Change {
        node: Arc::from("x"),
        value: None,
        maker: Some(Arc::clone(&first)),
    });
    let evaluation = |change: &Arc<Change>| Evaluation {
        rule: rule("next"),
        reason: Some(Reason::Change(Arc::clone(change))),
    };
    let (released, kept) = (evaluation(&change), evaluation(&change));
    drop(released);
    assert_eq!(Arc::strong_count(&change), 2);
    drop(change);
    assert_eq!(Arc::strong_count(&first), 2);
    drop(kept);
    assert_eq!(Arc::strong_count(&first), 1);
}

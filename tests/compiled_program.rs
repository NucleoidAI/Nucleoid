use nucleoid::graph::NodeKey;
use nucleoid::{CompiledProgram, ErrorKind, Position, Runtime, Value};

#[test]
fn compiled_program_owns_source_and_reuses_fresh_scopes_and_current_receiver_state() {
    let program = {
        let mut source = String::from(
            "Math.abs(temporary = seed)\nassert(temporary, seed)\nassert(temporary@previous, null)\nreturn temporary + 1",
        );
        let program = CompiledProgram::new(&source).unwrap();
        source.clear();
        source.push('^');
        program
    };
    let mut runtime = Runtime::new();
    runtime.run("seed = 2").unwrap();
    for expected in [3, 3] {
        assert_eq!(
            runtime.run_compiled(&program).unwrap(),
            Value::number(expected)
        );
        assert!(!runtime.state.has_variable("temporary"));
        assert!(runtime.take_assertions().is_empty());
    }
    assert_eq!(runtime.assertions_run(), 4);
    runtime.run("seed = 8").unwrap();
    assert_eq!(runtime.run_compiled(&program).unwrap(), Value::number(9));
    assert_eq!(runtime.assertions_run(), 6);

    let mut branch = runtime.clone();
    branch.run("seed = 20").unwrap();
    assert_eq!(branch.run_compiled(&program).unwrap(), Value::number(21));
    assert_eq!(branch.assertions_run(), 8);
    assert_eq!(runtime.state.variable("seed"), Some(&Value::number(8)));
    let mut independent = Runtime::new();
    independent.run("seed = 50").unwrap();
    assert_eq!(
        independent.run_compiled(&program).unwrap(),
        Value::number(51)
    );
    assert_eq!(independent.assertions_run(), 2);

    runtime.clear();
    let error = runtime.run_compiled(&program).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "seed is not defined");
    assert_eq!(error.position(), Some(Position::new(1, 1)));
    assert_eq!(runtime.assertions_run(), 6);
    runtime.run("seed = 30").unwrap();
    assert_eq!(runtime.run_compiled(&program).unwrap(), Value::number(31));
    assert_eq!(runtime.assertions_run(), 8);
    assert!(runtime.take_assertions().is_empty());
}

#[test]
fn compiled_declarations_keep_propagation_histories_and_deletion_after_program_drop() {
    let source = "frozen = base.value\nlive = base + 1\nassert(frozen, base)\n[live, frozen]";
    let program = CompiledProgram::new(source).unwrap();
    let mut runtime = Runtime::new();
    runtime.run("base = 2").unwrap();
    let mut ordinary = runtime.clone();
    assert_eq!(
        runtime.run_compiled(&program).unwrap(),
        ordinary.run(source).unwrap()
    );
    assert_eq!(
        runtime.run("[live, frozen]").unwrap(),
        Value::List(vec![Value::number(3), Value::number(2)])
    );
    for receiver in [&mut runtime, &mut ordinary] {
        receiver.run("base = 5").unwrap();
        assert_eq!(
            receiver.run("[live, frozen]").unwrap(),
            Value::List(vec![Value::number(6), Value::number(2)])
        );
    }
    assert_eq!(
        runtime.run_compiled(&program).unwrap(),
        ordinary.run(source).unwrap()
    );
    assert_eq!(
        runtime.run("[live, frozen]").unwrap(),
        Value::List(vec![Value::number(6), Value::number(5)])
    );
    assert_eq!(runtime.assertions_run(), 2);
    assert!(runtime.take_assertions().is_empty());
    assert!(ordinary.take_assertions().is_empty());
    drop(program);

    for receiver in [&mut runtime, &mut ordinary] {
        receiver.run("base = 9").unwrap();
        assert_eq!(
            receiver
                .run("[live, frozen, base@first, base@previous, live@first, frozen@first]")
                .unwrap(),
            Value::List([10, 5, 2, 5, 3, 2].into_iter().map(Value::number).collect())
        );
        receiver.run("delete base").unwrap();
        assert!(!receiver.state.has_variable("base"));
        assert_eq!(
            receiver.run("[live, frozen]").unwrap(),
            Value::List(vec![Value::Null, Value::number(5)])
        );
        receiver.run("base = 7").unwrap();
        assert_eq!(
            receiver
                .run("[live, frozen, base@first, base@previous, live@last]")
                .unwrap(),
            Value::List(vec![
                Value::number(8),
                Value::number(5),
                Value::number(7),
                Value::Undefined,
                Value::number(8),
            ])
        );
    }
}

#[test]
fn compiled_validation_and_repeated_failures_preserve_exact_diagnostics_and_atomicity() {
    for source in ["value = ^", "def missing() =>", "a = 1\nif a > 1\nb = 2\n"] {
        let error = CompiledProgram::new(source).unwrap_err();
        assert_eq!(error, Runtime::check(source).unwrap_err());
        assert_eq!(error.kind(), ErrorKind::Syntax);
        assert!(error.position().is_some());
    }
    let mut runtime = Runtime::new();
    runtime
        .run("base = 3\nlive = base * 2\nclass Item(amount):\n    this.amount = amount\nitem = Item(4)\ncount = Item.length")
        .unwrap();
    let mut ordinary = runtime.clone();
    for (source, kind, message, line) in [
        (
            "base = 100\nscratch = Item(99)\nthrow \"abort\"",
            ErrorKind::Thrown,
            "abort",
            3,
        ),
        (
            "base = 100\ndelete item",
            ErrorKind::Type,
            "Cannot delete object 'item'",
            2,
        ),
        (
            "base = 100\nrate = base * missing",
            ErrorKind::Reference,
            "missing is not defined",
            2,
        ),
        (
            "base = 100\n{\n    rate = missing\n}",
            ErrorKind::Reference,
            "missing is not defined",
            2,
        ),
    ] {
        let program = CompiledProgram::new(source).unwrap();
        for _ in 0..2 {
            let error = runtime.run_compiled(&program).unwrap_err();
            assert_eq!(error, ordinary.run(source).unwrap_err());
            assert_eq!(error.kind(), kind);
            assert_eq!(error.message(), message);
            assert_eq!(error.position(), Some(Position::new(line, 1)));
            for receiver in [&mut runtime, &mut ordinary] {
                assert_eq!(
                    receiver
                        .run("[base, live, count, item.amount, base@last, base@previous]")
                        .unwrap(),
                    Value::List(vec![
                        Value::number(3),
                        Value::number(6),
                        Value::number(1),
                        Value::number(4),
                        Value::number(3),
                        Value::Undefined,
                    ])
                );
                for name in ["scratch", "rate"] {
                    assert!(!receiver.state.has_variable(name));
                    assert!(!receiver.graph.contains(&NodeKey::variable(name)));
                }
                assert_eq!(receiver.assertions_run(), 0);
                assert!(receiver.take_assertions().is_empty());
            }
        }
    }
}

#[test]
fn compiled_returns_defers_and_assertions_match_runs_even_when_writes_roll_back() {
    let source = "Math.abs(local = base)\nassert(local, base)\nassert(local, 0)\ndefer:\n    assert(base, local + 1)\nbase += 1\nreturn base\nbase = 999";
    let program = CompiledProgram::new(source).unwrap();
    let mut runtime = Runtime::new();
    runtime.run("base = 2").unwrap();
    let mut ordinary = runtime.clone();
    for (expected, count, actual) in [(3, 3, 2), (4, 6, 3)] {
        assert_eq!(
            runtime.run_compiled(&program).unwrap(),
            ordinary.run(source).unwrap()
        );
        for receiver in [&mut runtime, &mut ordinary] {
            assert_eq!(
                receiver.state.variable("base"),
                Some(&Value::number(expected))
            );
            assert!(!receiver.state.has_variable("local"));
            assert_eq!(receiver.assertions_run(), count);
            let failures = receiver.take_assertions();
            assert_eq!(failures.len(), 1);
            assert_eq!(failures[0].actual, Value::number(actual));
            assert_eq!(failures[0].expected, Value::number(0));
            assert!(receiver.take_assertions().is_empty());
        }
    }

    let failed_source = "assert(base, 0)\nbase = 100\nthrow \"rollback\"";
    let failed_program = CompiledProgram::new(failed_source).unwrap();
    for count in [7, 8] {
        let error = runtime.run_compiled(&failed_program).unwrap_err();
        assert_eq!(error, ordinary.run(failed_source).unwrap_err());
        assert_eq!(error.kind(), ErrorKind::Thrown);
        assert_eq!(error.message(), "rollback");
        assert_eq!(error.position(), Some(Position::new(3, 1)));
        for receiver in [&mut runtime, &mut ordinary] {
            assert_eq!(receiver.state.variable("base"), Some(&Value::number(4)));
            assert_eq!(receiver.assertions_run(), count);
            let failures = receiver.take_assertions();
            assert_eq!(failures.len(), 1);
            assert_eq!(failures[0].actual, Value::number(4));
            assert_eq!(failures[0].expected, Value::number(0));
            assert!(receiver.take_assertions().is_empty());
        }
    }
}

#[test]
fn compiled_batch_orders_results_and_reuses_fresh_scopes_and_current_state() {
    let programs = [
            CompiledProgram::new(
                "Math.abs(temporary = seed)\nassert(temporary@previous, null)\nseed += 1\nreturn temporary\nseed = 999",
            )
            .unwrap(),
            CompiledProgram::new(
                "Math.abs(temporary = seed * 10)\nassert(temporary@previous, null)\nassert(temporary, seed * 10)\nseed += 1\ntemporary",
            )
            .unwrap(),
            CompiledProgram::new("").unwrap(),
        ];
    let mut runtime = Runtime::new();
    runtime.run("seed = 2").unwrap();
    let mut ordinary = runtime.clone();
    for (first, second, seed, count) in [(2, 30, 4, 3), (4, 50, 6, 6)] {
        let expected = vec![Value::number(first), Value::number(second), Value::Null];
        assert_eq!(runtime.run_compiled_batch(&programs).unwrap(), expected);
        let separate: Vec<_> = programs
            .iter()
            .map(|program| ordinary.run_compiled(program).unwrap())
            .collect();
        assert_eq!(separate, expected);
        for receiver in [&mut runtime, &mut ordinary] {
            assert_eq!(receiver.state.variable("seed"), Some(&Value::number(seed)));
            assert!(!receiver.state.has_variable("temporary"));
            assert!(!receiver.graph.contains(&NodeKey::variable("temporary")));
            assert_eq!(receiver.assertions_run(), count);
            assert!(receiver.take_assertions().is_empty());
        }
    }
    let mut branch = runtime.clone();
    branch.run("seed = 10").unwrap();
    let mut independent = Runtime::new();
    independent.run("seed = 20").unwrap();
    for (receiver, first, second, seed, count) in [
        (&mut branch, 10, 110, 12, 9),
        (&mut independent, 20, 210, 22, 3),
    ] {
        assert_eq!(
            receiver.run_compiled_batch(&programs).unwrap(),
            vec![Value::number(first), Value::number(second), Value::Null]
        );
        assert_eq!(receiver.state.variable("seed"), Some(&Value::number(seed)));
        assert!(!receiver.state.has_variable("temporary"));
        assert_eq!(receiver.assertions_run(), count);
        assert!(receiver.take_assertions().is_empty());
    }
    assert_eq!(runtime.state.variable("seed"), Some(&Value::number(6)));
}

#[test]
fn compiled_batch_rollback_restores_histories_populations_properties_and_graph() {
    let mut runtime = Runtime::new();
    runtime
            .run(
                "base = 2\nbase = 3\nlive = base * 2\nanchor = base@first\nclass Item(amount):\n    this.amount = amount\nitem = Item(4)\ncount = Item.length\nholder = {first: 1, second: 2}\nholder.first = 5\nview = {...holder}\ndef stable(value) => value + base",
            )
            .unwrap();
    let graph_snapshot = |receiver: &Runtime| {
        let mut nodes: Vec<_> = receiver
            .graph
            .nodes()
            .map(|node| {
                (
                    node.key.clone(),
                    format!("{node:?}"),
                    receiver
                        .graph
                        .shape_dependencies(&node.key)
                        .cloned()
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        nodes.sort_by(|left, right| left.0.cmp(&right.0));
        nodes
    };
    let original_graph = graph_snapshot(&runtime);
    let original_population = runtime.state.class("Item").unwrap().instances.clone();
    let Value::Object(holder) = runtime.state.variable("holder").unwrap().clone() else {
        panic!("holder must be an object");
    };
    let property_order = |receiver: &Runtime| {
        receiver
            .state
            .object(&holder)
            .unwrap()
            .properties
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    let original_order = property_order(&runtime);
    let programs = [
            CompiledProgram::new(
                "base = 10\ndelete holder.first\nholder.first = 99\nItem.remove(item)\nscratch = Item(8)\ndelete base\nbase = 20\ndef stable(value) => value - base\nlive = base * 3\nmarker = 1",
            )
            .unwrap(),
            CompiledProgram::new(
                "base = 30\nholder.second = 77\nItem.clear()\nclass Temporary\ndef temporary() => 1\nassert(count, 0)\nthrow \"abort\"",
            )
            .unwrap(),
            CompiledProgram::new("assert(1, 0)\nlater = 1").unwrap(),
        ];
    for count in [1, 2] {
        let error = runtime.run_compiled_batch(&programs).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Thrown);
        assert_eq!(error.message(), "abort");
        assert_eq!(error.position(), Some(Position::new(7, 1)));
        assert_eq!(graph_snapshot(&runtime), original_graph);
        assert_eq!(
            runtime.state.class("Item").unwrap().instances,
            original_population
        );
        assert_eq!(property_order(&runtime), original_order);
        assert_eq!(
                runtime
                    .run("[base, live, anchor, count, item.amount, stable(2), base@first, base@previous, holder.first@first, holder.first@previous, holder.second@last]")
                    .unwrap(),
                Value::List([3, 6, 2, 1, 4, 5, 2, 2, 1, 1, 2].into_iter().map(Value::number).collect())
            );
        for name in ["scratch", "marker", "later", "temporary"] {
            assert!(!runtime.state.has_variable(name));
            assert!(!runtime.state.has_function(name));
            assert!(!runtime.graph.contains(&NodeKey::variable(name)));
        }
        assert!(!runtime.state.has_class("Temporary"));
        assert!(!runtime.graph.contains(&NodeKey::class("Temporary")));
        assert_eq!(runtime.assertions_run(), count);
        assert!(runtime.take_assertions().is_empty());
    }
    runtime
        .run("base = 7\nholder.second = 8\nrestored = Item(9)")
        .unwrap();
    assert_eq!(
        runtime
            .run("[live, anchor, count, stable(2), base@previous, view.first, view.second]")
            .unwrap(),
        Value::List(
            [14, 2, 2, 9, 3, 5, 8]
                .into_iter()
                .map(Value::number)
                .collect()
        )
    );
}

#[test]
fn compiled_batch_errors_keep_original_source_positions_and_stop_before_later_programs() {
    let mut runtime = Runtime::new();
    runtime
        .run("base = 1\nclass Item(amount):\n    this.amount = amount\nitem = Item(4)")
        .unwrap();
    let mut ordinary = runtime.clone();
    for (index, (source, kind, message, line)) in [
        (
            "# original\npass\nmissing",
            ErrorKind::Reference,
            "missing is not defined",
            3,
        ),
        (
            "base = 20\n{\n    missing\n}",
            ErrorKind::Reference,
            "missing is not defined",
            2,
        ),
        (
            "base = 20\ndelete item",
            ErrorKind::Type,
            "Cannot delete object 'item'",
            2,
        ),
        ("pass\nthrow \"abort\"", ErrorKind::Thrown, "abort", 2),
        (
            "defer:\n    missing_cleanup\nbase = 20\nthrow \"body\"",
            ErrorKind::Reference,
            "missing_cleanup is not defined",
            1,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let programs = [
            CompiledProgram::new("base = 10\nassert(base, 10)").unwrap(),
            CompiledProgram::new(source).unwrap(),
            CompiledProgram::new("assert(1, 0)\nlater = 100").unwrap(),
        ];
        let error = runtime.run_compiled_batch(&programs).unwrap_err();
        assert_eq!(error, ordinary.run(source).unwrap_err());
        assert_eq!(error.kind(), kind);
        assert_eq!(error.message(), message);
        assert_eq!(error.position(), Some(Position::new(line, 1)));
        assert_eq!(runtime.state.variable("base"), Some(&Value::number(1)));
        assert!(!runtime.state.has_variable("later"));
        assert!(!runtime.graph.contains(&NodeKey::variable("later")));
        assert_eq!(runtime.assertions_run(), index + 1);
        assert!(runtime.take_assertions().is_empty());
    }
}

#[test]
fn compiled_batch_defers_and_caught_failures_finish_at_each_program_boundary() {
    let mut runtime = Runtime::new();
    runtime.run("base = 2\nhistory = []").unwrap();
    let mut ordinary = runtime.clone();
    let programs = [
            CompiledProgram::new("defer:\n    history.push(base)\n    base += 1\nreturn base\nbase = 999").unwrap(),
            CompiledProgram::new(
                "assert(base, 3)\ntry:\n    base = 100\n    defer:\n        history.push(999)\n    throw \"caught\"\ncatch reason:\n    assert(reason, \"caught\")\nassert(base, 3)\nassert(history, [2])\ndefer:\n    history.push(base * 10)\nreturn base",
            ).unwrap(),
            CompiledProgram::new("assert(history, [2, 30])\ndefer:\n    assert(base, 3)\n    base = 4\nreturn base").unwrap(),
            CompiledProgram::new("defer:\n    return base\nbase = 99\nthrow \"body\"").unwrap(),
        ];
    let expected = vec![
        Value::number(2),
        Value::number(3),
        Value::number(3),
        Value::number(4),
    ];
    assert_eq!(runtime.run_compiled_batch(&programs).unwrap(), expected);
    let separate: Vec<_> = programs
        .iter()
        .map(|program| ordinary.run_compiled(program).unwrap())
        .collect();
    assert_eq!(separate, expected);
    for receiver in [&mut runtime, &mut ordinary] {
        assert_eq!(receiver.state.variable("base"), Some(&Value::number(4)));
        assert_eq!(
            receiver.run("history").unwrap(),
            Value::List(vec![Value::number(2), Value::number(30)])
        );
        assert_eq!(receiver.assertions_run(), 6);
        assert!(receiver.take_assertions().is_empty());
    }
    let failing = [
        CompiledProgram::new(
            "base = 8\ndefer:\n    assert(base, 8)\n    history.push(8)\nreturn base",
        )
        .unwrap(),
        CompiledProgram::new("defer:\n    history.push(99)\nthrow \"escaped\"").unwrap(),
        CompiledProgram::new("assert(1, 0)").unwrap(),
    ];
    let error = runtime.run_compiled_batch(&failing).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Thrown);
    assert_eq!(error.message(), "escaped");
    assert_eq!(error.position(), Some(Position::new(3, 1)));
    assert_eq!(runtime.state.variable("base"), Some(&Value::number(4)));
    assert_eq!(
        runtime.run("history").unwrap(),
        Value::List(vec![Value::number(2), Value::number(30)])
    );
    assert_eq!(runtime.assertions_run(), 7);
    assert!(runtime.take_assertions().is_empty());
}

#[test]
fn compiled_batch_keeps_assertion_diagnostics_and_empty_batches_are_exact_noops() {
    let mut runtime = Runtime::new();
    let empty = format!("{runtime:?}");
    assert_eq!(
        runtime.run_compiled_batch(&[]).unwrap(),
        Vec::<Value>::new()
    );
    assert_eq!(format!("{runtime:?}"), empty);
    runtime.run("base = 2\nassert(base, 0)").unwrap();
    let programs = [
        CompiledProgram::new("assert(base, 99)\nbase = 3\nreturn base").unwrap(),
        CompiledProgram::new("assert(base, 0)\nbase = 4\nbase").unwrap(),
    ];
    assert_eq!(
        runtime.run_compiled_batch(&programs).unwrap(),
        vec![Value::number(3), Value::number(4)]
    );
    let populated = format!("{runtime:?}");
    assert!(runtime.run_compiled_batch(&[]).unwrap().is_empty());
    assert_eq!(format!("{runtime:?}"), populated);
    assert_eq!(runtime.assertions_run(), 3);
    let failures = runtime.take_assertions();
    assert_eq!(failures.len(), 3);
    for (failure, (actual, expected)) in failures.iter().zip([(2, 0), (2, 99), (3, 0)]) {
        assert_eq!(failure.actual, Value::number(actual));
        assert_eq!(failure.expected, Value::number(expected));
    }
    let failing = [
        CompiledProgram::new("assert(base, 0)\nbase = 8\nreturn base").unwrap(),
        CompiledProgram::new("assert(base, 99)\nthrow \"rollback\"").unwrap(),
        CompiledProgram::new("assert(1, 0)\nbase = 999").unwrap(),
    ];
    for count in [5, 7] {
        let error = runtime.run_compiled_batch(&failing).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Thrown);
        assert_eq!(error.message(), "rollback");
        assert_eq!(error.position(), Some(Position::new(2, 1)));
        assert_eq!(runtime.state.variable("base"), Some(&Value::number(4)));
        assert_eq!(runtime.assertions_run(), count);
        let failures = runtime.take_assertions();
        assert_eq!(failures.len(), 2);
        for (failure, (actual, expected)) in failures.iter().zip([(4, 0), (8, 99)]) {
            assert_eq!(failure.actual, Value::number(actual));
            assert_eq!(failure.expected, Value::number(expected));
        }
        assert!(runtime.take_assertions().is_empty());
    }
    runtime.clear();
    let cleared = format!("{runtime:?}");
    assert!(runtime.run_compiled_batch(&[]).unwrap().is_empty());
    assert_eq!(format!("{runtime:?}"), cleared);
    assert_eq!(runtime.assertions_run(), 7);
}

#[test]
fn compiled_batch_deletion_before_a_new_reference_errors_and_restores_dependents() {
    let mut runtime = Runtime::new();
    runtime.run("base = 3\nlive = base * 2").unwrap();
    let programs = [
        CompiledProgram::new("delete base\nassert(live, null)\nassert(base@last, null)").unwrap(),
        CompiledProgram::new("probe = base").unwrap(),
        CompiledProgram::new("assert(1, 0)\nlater = 1").unwrap(),
    ];
    for count in [2, 4] {
        let error = runtime.run_compiled_batch(&programs).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Reference);
        assert_eq!(error.message(), "base is not defined");
        assert_eq!(error.position(), Some(Position::new(1, 1)));
        assert_eq!(
            runtime
                .run("[base, live, base@first, base@previous]")
                .unwrap(),
            Value::List(vec![
                Value::number(3),
                Value::number(6),
                Value::number(3),
                Value::Undefined
            ])
        );
        for name in ["probe", "later"] {
            assert!(!runtime.state.has_variable(name));
            assert!(!runtime.graph.contains(&NodeKey::variable(name)));
        }
        assert_eq!(runtime.assertions_run(), count);
        assert!(runtime.take_assertions().is_empty());
    }
    assert_eq!(
        runtime.run_compiled_batch(&programs[..1]).unwrap(),
        vec![Value::Bool(true)]
    );
    assert!(!runtime.state.has_variable("base"));
    assert_eq!(runtime.state.variable("live"), Some(&Value::Null));
    let error = runtime.run_compiled(&programs[1]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "base is not defined");
    assert!(!runtime.state.has_variable("base"));
    let replacement = CompiledProgram::new("base = 7\n[live, base@first, base@previous]").unwrap();
    assert_eq!(
        runtime.run_compiled(&replacement).unwrap(),
        Value::List(vec![Value::number(14), Value::number(7), Value::Undefined])
    );
    assert_eq!(runtime.assertions_run(), 6);
    assert!(runtime.take_assertions().is_empty());
}

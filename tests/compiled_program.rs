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

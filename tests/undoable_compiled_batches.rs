use std::num::NonZeroU64;
use std::time::{Duration, UNIX_EPOCH};

use nucleoid::graph::NodeKey;
use nucleoid::{CompiledProgram, Error, Position, Result, Runtime, Value};

fn assert_diagnostics(runtime: &mut Runtime, reached: usize, expected: &[(i32, i32)]) {
    assert_eq!(runtime.assertions_run(), reached);
    let failures = runtime.take_assertions();
    assert_eq!(failures.len(), expected.len(), "{failures:?}");
    for (failure, &(actual, target)) in failures.iter().zip(expected) {
        assert_eq!(failure.actual, Value::number(actual));
        assert_eq!(failure.expected, Value::number(target));
    }
}

fn numbers(values: impl IntoIterator<Item = i32>) -> Value {
    Value::List(values.into_iter().map(Value::number).collect())
}

#[test]
fn each_program_has_its_own_locals_return_and_deferred_suites() -> Result<()> {
    let mut runtime = Runtime::new();
    runtime.run("base = 2\nassert(base, 0)")?;
    let programs = [
        CompiledProgram::new(
            "Math.abs(local = base)\ndefer:\n    base += 1\nreturn local\nbase = 999",
        )?,
        CompiledProgram::new(
            "Math.abs(local = base * 10)\nassert(local@previous, null)\nassert(base, 1)\nlocal",
        )?,
        CompiledProgram::new("")?,
        CompiledProgram::new("defer:\n    return base\nbase = 100\nthrow \"body\"")?,
    ];
    let mut ordinary = runtime.clone();
    let (results, mut log) = runtime.run_compiled_batch_undoable(&programs)?;
    assert_eq!(results, ordinary.run_compiled_batch(&programs)?);
    assert_eq!(
        results,
        [
            Value::number(2),
            Value::number(30),
            Value::Null,
            Value::number(3)
        ]
    );
    assert!(!log.is_active() && !log.is_empty());
    assert!(!runtime.state.has_variable("local"));
    assert_eq!(runtime.state.variable("base"), Some(&Value::number(3)));

    log.rollback(&mut runtime.state, &mut runtime.graph);
    assert!(log.is_empty() && !log.is_active());
    assert_eq!(runtime.state.variable("base"), Some(&Value::number(2)));
    for receiver in [&mut runtime, &mut ordinary] {
        assert_diagnostics(receiver, 3, &[(2, 0), (3, 1)]);
    }
    Ok(())
}

#[test]
fn undo_and_redo_restore_json_facts_rules_populations_and_histories() -> Result<()> {
    let mut runtime = Runtime::new();
    runtime.run("price = 2\nprice = 3\ntotal = price * 2\nclass Item\ncount = Item.length")?;
    runtime.set_fixed_time(Some(UNIX_EPOCH));
    let (results, mut undo) = runtime.run_compiled_batch_undoable(&[
        CompiledProgram::from_json(r#"{"price": 7, "stock": {"units": 3}}"#)?,
        CompiledProgram::new(
            "one = Item()\nview = {...stock}\nstamp = Date.now()\ntotal = price * stock.units",
        )?,
        CompiledProgram::new(
            "stock.units = 4\nprice = 10\nassert(count, 1)\nassert(total, 0)\n\
             [total, price@previous, stock.units@previous, view.units]",
        )?,
    ])?;
    let [Value::Object(stock), initial, summary] = results.as_slice() else {
        panic!("unexpected batch results: {results:?}");
    };
    assert_eq!(
        runtime.state.property(stock, "units"),
        Some(&Value::number(4))
    );
    assert_eq!(*initial, Value::number(21));
    assert_eq!(*summary, numbers([40, 7, 3, 4]));
    let committed = format!("{:?}\n{:?}", runtime.state, runtime.graph);

    let mut redo = undo.rollback_undoable(&mut runtime.state, &mut runtime.graph);
    assert!(undo.is_empty() && !undo.is_active());
    assert!(!redo.is_empty() && !redo.is_active());
    assert!(!runtime.state.has_object(stock));
    for name in ["stock", "one", "view", "stamp"] {
        assert!(!runtime.state.has_variable(name));
        assert!(!runtime.graph.contains(&NodeKey::variable(name)));
    }
    let mut restored = runtime.clone();
    assert_eq!(
        restored.run("[price, price@previous, total, count, Item.length]")?,
        numbers([3, 2, 6, 0, 0])
    );
    assert_eq!(restored.run("price = 5\ntotal")?, Value::number(10));

    runtime.set_fixed_time(Some(UNIX_EPOCH + Duration::from_secs(1)));
    redo.rollback(&mut runtime.state, &mut runtime.graph);
    assert_eq!(
        format!("{:?}\n{:?}", runtime.state, runtime.graph),
        committed
    );
    assert_diagnostics(&mut runtime, 2, &[(40, 0)]);
    assert_eq!(
        runtime.run(
            "stock.units = 5\nstock.extra = 1\n\
             [total, view.extra, stock.units@previous, stamp, Date.now()]"
        )?,
        numbers([50, 1, 4, 0, 1000])
    );
    Ok(())
}

#[test]
fn one_log_spans_repeated_writes_between_undoable_single_runs() -> Result<()> {
    let mut runtime = Runtime::new();
    let (_, mut first) = runtime.run_undoable("x = 0")?;
    let (_, combined) = runtime.clone().run_undoable("x = 1\nx = 2")?;
    let programs = [
        CompiledProgram::new("x = 1")?,
        CompiledProgram::new("x = 2")?,
    ];
    let (_, mut batch) = runtime.run_compiled_batch_undoable(&programs)?;
    assert_eq!(batch.len(), combined.len());
    let (_, mut last) = runtime.run_compiled_undoable(&programs[0])?;

    let redo_last = last.rollback_undoable(&mut runtime.state, &mut runtime.graph);
    assert_eq!(runtime.state.variable("x"), Some(&Value::number(2)));
    let redo_batch = batch.rollback_undoable(&mut runtime.state, &mut runtime.graph);
    assert_eq!(runtime.state.variable("x"), Some(&Value::number(0)));
    let redo_first = first.rollback_undoable(&mut runtime.state, &mut runtime.graph);
    assert!(!runtime.state.has_variable("x"));
    for (mut log, expected) in [(redo_first, 0), (redo_batch, 2), (redo_last, 1)] {
        log.rollback(&mut runtime.state, &mut runtime.graph);
        assert_eq!(runtime.state.variable("x"), Some(&Value::number(expected)));
    }
    assert_eq!(runtime.run("x@previous")?, Value::number(2));
    Ok(())
}

#[test]
fn a_throw_during_a_json_update_keeps_its_value_position_and_reached_assertions() -> Result<()> {
    let mut runtime = Runtime::new();
    runtime.run("price = 3\ntotal = price * 2\nif price > 20: throw price")?;
    let programs = [
        CompiledProgram::new("price = 7\nassert(total, 0)")?,
        CompiledProgram::from_json("{\"extra\": 1,\n \"price\": 25}")?,
        CompiledProgram::new("assert(1, 0)")?,
    ];
    let mut ordinary = runtime.clone();
    let error = runtime.run_compiled_batch_undoable(&programs).unwrap_err();
    assert_eq!(error, ordinary.run_compiled_batch(&programs).unwrap_err());
    assert_eq!(
        error,
        Error::thrown(Value::number(25)).at(Position::new(2, 2))
    );
    for receiver in [&mut runtime, &mut ordinary] {
        assert_diagnostics(receiver, 1, &[(14, 0)]);
    }
    assert!(!runtime.state.has_variable("extra"));
    assert!(!runtime.graph.contains(&NodeKey::variable("extra")));
    assert_eq!(runtime.run("[price, total]")?, numbers([3, 6]));
    assert_eq!(runtime.run("price@previous")?, Value::Undefined);
    Ok(())
}

#[test]
fn deletion_tracking_resets_between_programs_but_a_failure_undoes_the_deletion() -> Result<()> {
    let mut runtime = Runtime::new();
    runtime.run("base = 3\nlive = base * 2")?;
    let programs = [
        CompiledProgram::new("delete base\nassert(live, null)")?,
        CompiledProgram::new("\nprobe = base")?,
    ];
    let error = runtime.run_compiled_batch_undoable(&programs).unwrap_err();
    assert_eq!(error, Error::not_defined("base").at(Position::new(2, 1)));
    assert_diagnostics(&mut runtime, 1, &[]);
    assert_eq!(runtime.run("[base, live]")?, numbers([3, 6]));
    assert_eq!(runtime.run("base = 5\nlive")?, Value::number(10));
    Ok(())
}

#[test]
fn one_step_budget_covers_the_whole_batch_and_resets_after_failure() -> Result<()> {
    let programs = [
        CompiledProgram::new("x = 1\nassert(x, 9)")?,
        CompiledProgram::new("y = 2\n\nreturn x + y")?,
    ];
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(3));
    let error = runtime.run_compiled_batch_undoable(&programs).unwrap_err();
    assert_eq!(
        error,
        Error::type_error("Step limit exceeded").at(Position::new(3, 1))
    );
    assert!(runtime.graph.is_empty());
    assert_eq!(runtime.state.variables().count(), 0);
    assert_diagnostics(&mut runtime, 1, &[(1, 9)]);

    runtime.set_step_limit(NonZeroU64::new(4));
    let (results, mut log) = runtime.run_compiled_batch_undoable(&programs)?;
    assert_eq!(results, [Value::number(1), Value::number(3)]);
    log.rollback(&mut runtime.state, &mut runtime.graph);
    assert!(runtime.graph.is_empty());
    assert_diagnostics(&mut runtime, 2, &[(1, 9)]);
    Ok(())
}

#[test]
fn empty_input_touches_nothing_and_queries_return_an_empty_log() -> Result<()> {
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(4));
    runtime.run("x = 1\ny = 2\nassert(x, 0)\ndelete y")?;
    let before = format!("{runtime:?}");
    let (results, mut log) = runtime.run_compiled_batch_undoable(&[])?;
    assert!(results.is_empty());
    assert!(log.is_empty() && !log.is_active());
    assert_eq!(format!("{runtime:?}"), before);
    let inverse = log.rollback_undoable(&mut runtime.state, &mut runtime.graph);
    assert!(inverse.is_empty() && !inverse.is_active());
    assert_eq!(format!("{runtime:?}"), before);

    let (results, log) = runtime.run_compiled_batch_undoable(&[CompiledProgram::new("x + 1")?])?;
    assert_eq!(results, [Value::number(2)]);
    assert!(log.is_empty() && !log.is_active());
    assert_diagnostics(&mut runtime, 1, &[(1, 0)]);
    Ok(())
}

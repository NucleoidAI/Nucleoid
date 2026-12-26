use std::num::NonZeroU64;
use std::time::{Duration, UNIX_EPOCH};

use nucleoid::graph::NodeKey;
use nucleoid::{BatchError, CompiledProgram, Error, Position, Result, Runtime, Value};

#[test]
fn identical_diagnostics_can_come_from_different_programs() -> Result<()> {
    use std::error::Error as _;

    let programs = [
        CompiledProgram::new("price")?,
        CompiledProgram::new("delete price")?,
        CompiledProgram::new("price")?,
    ];
    let mut runtime = Runtime::new();
    let first: BatchError = runtime.run_compiled_batch_indexed(&programs).unwrap_err();
    assert_eq!(first.program_index(), Some(0));
    assert_eq!(
        first.to_string(),
        "compiled batch failed at program index 0"
    );
    let source = first.source().unwrap().downcast_ref::<Error>().unwrap();
    assert!(std::ptr::eq(source, first.error()));

    runtime.run("price = 7")?;
    let last = runtime.run_compiled_batch_indexed(&programs).unwrap_err();
    assert_eq!(last.program_index(), Some(2));
    assert_eq!(last.error(), first.error());
    assert_eq!(
        last.into_error(),
        Error::not_defined("price").at(Position::new(1, 1))
    );
    assert_eq!(runtime.state.variable("price"), Some(&Value::number(7)));
    Ok(())
}

#[test]
fn a_json_update_names_the_trigger_not_the_program_that_installed_the_rule() -> Result<()> {
    let mut runtime = Runtime::new();
    runtime.set_error_traces(true);
    runtime.run("price = 2\ntotal = price * 2")?;
    let programs = [
        CompiledProgram::new("price = 4\nif price > 5: throw price\nassert(total, 0)")?,
        CompiledProgram::from_json("{\"extra\": 1,\n  \"price\": 6}")?,
        CompiledProgram::new("assert(1, 0)")?,
    ];
    let mut ordinary = runtime.clone();
    let mut undoable = runtime.clone();
    let failure = runtime.run_compiled_batch_indexed(&programs).unwrap_err();
    assert_eq!(failure.program_index(), Some(1));
    let error = failure.error();
    assert_eq!(error.position(), Some(Position::new(2, 3)));
    assert_eq!(error.thrown_value(), Some(&Value::number(6)));
    let [rule, change] = error.trace() else {
        panic!("unexpected trace: {:?}", error.trace());
    };
    assert_eq!(rule.to_string(), "in if(price>5)");
    assert_eq!(change.to_string(), "after price = 6.0");
    assert_eq!(error, &ordinary.run_compiled_batch(&programs).unwrap_err());
    assert_eq!(
        failure.into_error(),
        undoable.run_compiled_batch_undoable(&programs).unwrap_err()
    );

    assert_eq!(runtime.assertions_run(), 1);
    let failures = runtime.take_assertions();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].actual, Value::number(8));
    assert_eq!(failures[0].expected, Value::number(0));
    assert!(!runtime.state.has_variable("extra"));
    assert!(!runtime.graph.contains(&NodeKey::variable("extra")));
    assert_eq!(runtime.state.variable("price"), Some(&Value::number(2)));
    assert_eq!(runtime.state.variable("total"), Some(&Value::number(4)));
    assert_eq!(runtime.run("price = 7\ntotal")?, Value::number(14));
    Ok(())
}

#[test]
fn a_function_throw_on_the_last_step_identifies_the_calling_program() -> Result<()> {
    let programs = [
        CompiledProgram::new("def fail(): throw Date.now()")?,
        CompiledProgram::new("assert(Date.now(), 42)\nfail()")?,
    ];
    let mut runtime = Runtime::new();
    let time = UNIX_EPOCH + Duration::from_millis(42);
    runtime.set_fixed_time(Some(time));
    runtime.set_step_limit(NonZeroU64::new(5));

    let failure = runtime.run_compiled_batch_indexed(&programs).unwrap_err();
    assert_eq!(failure.program_index(), Some(1));
    assert_eq!(
        failure.into_error(),
        Error::thrown(Value::number(42)).at(Position::new(2, 1))
    );
    let usage = runtime.step_usage().unwrap();
    assert_eq!((usage.spent(), usage.remaining()), (5, 0));
    assert!(!usage.exceeded());
    assert_eq!(runtime.fixed_time(), Some(time));
    assert!(!runtime.state.has_function("fail"));
    assert_eq!(runtime.assertions_run(), 1);
    assert!(runtime.take_assertions().is_empty());
    Ok(())
}

#[test]
fn only_the_error_left_after_handlers_and_deferred_suites_escapes() -> Result<()> {
    let programs = [
        CompiledProgram::new("try:\n    throw 7\ncatch reason:\n    assert(reason, 7)")?,
        CompiledProgram::new("defer:\n    return 8\nthrow 9")?,
        CompiledProgram::new("pass\ndefer:\n    throw 10\nthrow 11")?,
        CompiledProgram::new("assert(1, 0)")?,
    ];
    let mut runtime = Runtime::new();
    let failure = runtime.run_compiled_batch_indexed(&programs).unwrap_err();
    assert_eq!(failure.program_index(), Some(2));
    assert_eq!(
        failure.into_error(),
        Error::thrown(Value::number(10)).at(Position::new(2, 1))
    );
    assert_eq!(runtime.assertions_run(), 1);
    assert!(runtime.take_assertions().is_empty());
    Ok(())
}

#[test]
fn a_shared_budget_can_fail_after_an_empty_program_or_fit_exactly() -> Result<()> {
    let programs = [
        CompiledProgram::new("units = 4\nassert(units, 9)\nreturn units")?,
        CompiledProgram::new("")?,
        CompiledProgram::new("cost = units * 3\nreturn cost")?,
    ];
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(4));
    let failure = runtime.run_compiled_batch_indexed(&programs).unwrap_err();
    assert_eq!(failure.program_index(), Some(2));
    assert_eq!(
        failure.into_error(),
        Error::type_error("Step limit exceeded").at(Position::new(2, 1))
    );
    let refused = runtime.step_usage().unwrap();
    assert_eq!((refused.spent(), refused.remaining()), (4, 0));
    assert!(refused.exceeded());
    assert!(runtime.graph.is_empty());
    assert_eq!(runtime.state.variables().count(), 0);

    runtime.set_step_limit(NonZeroU64::new(5));
    assert_eq!(runtime.run_compiled_batch_indexed(&[]), Ok(Vec::new()));
    assert_eq!(runtime.step_usage(), Some(refused));
    assert_eq!(runtime.assertions_run(), 1);
    assert_eq!(runtime.take_assertions().len(), 1);

    assert_eq!(
        runtime.run_compiled_batch_indexed(&programs),
        Ok(vec![Value::number(4), Value::Null, Value::number(12)])
    );
    let fit = runtime.step_usage().unwrap();
    assert_eq!((fit.spent(), fit.remaining()), (5, 0));
    assert!(!fit.exceeded());
    assert_eq!(runtime.assertions_run(), 2);
    assert_eq!(runtime.take_assertions().len(), 1);
    assert_eq!(runtime.run("units = 5\ncost")?, Value::number(15));
    Ok(())
}

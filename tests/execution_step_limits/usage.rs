use std::num::NonZeroU64;

use nucleoid::lang::evaluation::Flow;
use nucleoid::nuc::Nuc;
use nucleoid::scope::Scope;
use nucleoid::{CompiledProgram, Error, Position, Result, Runtime, StepUsage, Value, statement};

use super::limited;

fn usage(runtime: &Runtime) -> StepUsage {
    runtime.step_usage().expect("a limited execution")
}

#[test]
fn empty_source_spends_nothing_but_an_unlimited_run_has_no_report() -> Result<()> {
    let mut runtime = Runtime::default();
    assert_eq!(runtime.step_usage(), None);
    runtime.set_step_limit(Some(NonZeroU64::MAX));
    assert_eq!(runtime.step_usage(), None);

    assert_eq!(runtime.run("")?, Value::Null);
    let empty = usage(&runtime);
    assert_eq!(empty.limit(), NonZeroU64::MAX);
    assert_eq!((empty.spent(), empty.remaining()), (0, u64::MAX));
    assert!(!empty.exceeded());

    let program = CompiledProgram::new("42")?;
    assert_eq!(runtime.run_compiled(&program)?, Value::number(42));
    let one = usage(&runtime);
    assert_eq!((one.spent(), one.remaining()), (1, u64::MAX - 1));
    runtime.set_step_limit(None);
    assert_eq!(runtime.step_usage(), Some(one));
    assert_eq!(runtime.run_compiled(&program)?, Value::number(42));
    assert_eq!(runtime.step_usage(), None);
    runtime.set_step_limit(Some(NonZeroU64::MIN));
    assert_eq!(runtime.step_usage(), None);
    Ok(())
}

#[test]
fn propagation_can_fit_exactly_or_leave_the_next_statement_without_a_step() -> Result<()> {
    let mut runtime = limited(2);
    runtime.run("units = 3\ntotal = units * 4")?;
    runtime.run("units = 5")?;
    let fit = usage(&runtime);
    assert_eq!((fit.spent(), fit.remaining()), (2, 0));
    assert!(!fit.exceeded());
    assert_eq!(runtime.state.variable("total"), Some(&Value::number(20)));

    let error = runtime.run("units = 7\ntotal").unwrap_err();
    assert_eq!(
        error,
        Error::type_error("Step limit exceeded").at(Position::new(2, 1))
    );
    let refused = usage(&runtime);
    assert_eq!((refused.spent(), refused.remaining()), (2, 0));
    assert!(refused.exceeded());
    assert_eq!(runtime.state.variable("total"), Some(&Value::number(20)));

    let error = runtime
        .run_undoable("defer:\n    units = 0\ndefer:\n    units = 1\nunits = 7\ntotal")
        .unwrap_err();
    assert_eq!(
        error,
        Error::type_error("Step limit exceeded").at(Position::new(1, 1))
    );
    assert_eq!(usage(&runtime), refused);
    assert_eq!(runtime.state.variable("units"), Some(&Value::number(5)));
    Ok(())
}

#[test]
fn a_failing_statement_spends_a_step_without_implying_a_refusal() -> Result<()> {
    let mut runtime = limited(2);
    let program = CompiledProgram::new("scratch = 7\nthrow scratch\nscratch = 0")?;
    let failure = Error::thrown(Value::number(7)).at(Position::new(2, 1));
    assert_eq!(
        runtime.run_compiled_undoable(&program).unwrap_err(),
        failure
    );
    assert!(!runtime.state.has_variable("scratch"));
    let exact = usage(&runtime);
    assert_eq!((exact.spent(), exact.remaining()), (2, 0));
    assert!(!exact.exceeded());

    runtime.set_step_limit(NonZeroU64::new(6));
    assert_eq!(runtime.step_usage(), Some(exact));
    assert_eq!(runtime.run_compiled(&program).unwrap_err(), failure);
    let short = usage(&runtime);
    assert_eq!((short.spent(), short.remaining()), (2, 4));
    assert!(!short.exceeded());
    runtime.set_step_limit(None);
    assert_eq!(runtime.run_compiled(&program).unwrap_err(), failure);
    assert_eq!(runtime.step_usage(), None);
    Ok(())
}

#[test]
fn only_starting_execution_replaces_the_last_report() -> Result<()> {
    let mut runtime = limited(6);
    runtime.run("stock = 2\nassert(stock, 3)")?;
    let saved = usage(&runtime);
    assert_eq!(saved.limit().get(), 6);
    assert_eq!((saved.spent(), saved.remaining()), (2, 4));
    runtime.set_step_limit(Some(NonZeroU64::MIN));
    assert_eq!(runtime.step_limit(), Some(NonZeroU64::MIN));
    assert_eq!(runtime.step_usage(), Some(saved));

    let invalid = "value = ^";
    let syntax = Runtime::check(invalid).unwrap_err();
    assert_eq!(runtime.run(invalid).unwrap_err(), syntax);
    assert_eq!(runtime.run_undoable(invalid).unwrap_err(), syntax);
    assert_eq!(runtime.step_usage(), Some(saved));
    assert!(runtime.run_compiled_batch(&[])?.is_empty());
    let (values, log) = runtime.run_compiled_batch_undoable(&[])?;
    assert!(values.is_empty() && log.is_empty());
    assert_eq!(runtime.step_usage(), Some(saved));
    assert_eq!(runtime.take_assertions().len(), 1);
    runtime.clear();
    assert_eq!(runtime.step_usage(), Some(saved));

    let values = runtime.run_compiled_batch(&[CompiledProgram::new("")?])?;
    assert_eq!(values, [Value::Null]);
    let empty = usage(&runtime);
    assert_eq!(empty.limit(), NonZeroU64::MIN);
    assert_eq!((empty.spent(), empty.remaining()), (0, 1));
    assert!(!empty.exceeded());
    Ok(())
}

#[test]
fn direct_node_execution_spends_steps_without_changing_the_last_run_report() -> Result<()> {
    let mut runtime = limited(10);
    runtime.run("x = 1")?;
    let saved = usage(&runtime);
    assert_eq!((saved.spent(), saved.remaining()), (1, 9));

    let program = statement::compile("all n in [1, 2, 3]: n > 0")?;
    let mut scope = Scope::new();
    let mut node = Nuc::convert(&mut runtime, &mut scope, &program.statements[0])?;
    let outcome = node.run(&mut runtime, &mut scope)?;
    assert!(matches!(outcome.flow, Flow::Normal(Value::Bool(true))));
    assert_eq!(runtime.step_usage(), Some(saved));

    runtime.set_step_limit(NonZeroU64::new(3));
    let error = runtime.run("throw x").unwrap_err();
    assert_eq!(
        error,
        Error::thrown(Value::number(1)).at(Position::new(1, 1))
    );
    let failed = usage(&runtime);
    assert_eq!((failed.spent(), failed.remaining()), (1, 2));
    assert!(!failed.exceeded());
    assert_eq!(
        node.run(&mut runtime, &mut scope).unwrap_err(),
        Error::type_error("Step limit exceeded")
    );
    assert_eq!(runtime.step_usage(), Some(failed));
    Ok(())
}

#[test]
fn both_batch_methods_share_one_budget_across_programs_and_rollbacks() -> Result<()> {
    let programs = [
        CompiledProgram::from_json(r#"{"units": 2}"#)?,
        CompiledProgram::new("total = units * 3\nreturn total")?,
    ];
    let mut ordinary = limited(2);
    let mut undoable = ordinary.clone();
    let error = Error::type_error("Step limit exceeded").at(Position::new(2, 1));
    assert_eq!(ordinary.run_compiled_batch(&programs).unwrap_err(), error);
    assert_eq!(
        undoable.run_compiled_batch_undoable(&programs).unwrap_err(),
        error
    );
    for runtime in [&mut ordinary, &mut undoable] {
        assert!(!runtime.state.has_variable("units"));
        assert!(!runtime.state.has_variable("total"));
        let refused = usage(runtime);
        assert_eq!((refused.spent(), refused.remaining()), (2, 0));
        assert!(refused.exceeded());
        runtime.set_step_limit(NonZeroU64::new(5));
        assert_eq!(runtime.step_usage(), Some(refused));
    }

    let expected = [Value::number(2), Value::number(6)];
    assert_eq!(ordinary.run_compiled_batch(&programs)?, expected);
    let (values, _) = undoable.run_compiled_batch_undoable(&programs)?;
    assert_eq!(values, expected);
    let batch = usage(&ordinary);
    assert_eq!((batch.spent(), batch.remaining()), (3, 2));
    assert!(!batch.exceeded());
    assert_eq!(undoable.step_usage(), Some(batch));
    Ok(())
}

#[test]
fn savepoint_rollback_undo_and_redo_do_not_refund_steps() -> Result<()> {
    let mut runtime = limited(6);
    let (value, mut undo) = runtime.run_undoable("x = 1\nsuppose:\n    x = 2\nx")?;
    assert_eq!(value, Value::number(1));
    let saved = usage(&runtime);
    assert_eq!((saved.spent(), saved.remaining()), (4, 2));
    let mut redo = undo.rollback_undoable(&mut runtime.state, &mut runtime.graph);
    assert!(!runtime.state.has_variable("x"));
    assert_eq!(runtime.step_usage(), Some(saved));
    redo.rollback(&mut runtime.state, &mut runtime.graph);
    assert_eq!(runtime.state.variable("x"), Some(&Value::number(1)));
    assert_eq!(runtime.step_usage(), Some(saved));
    Ok(())
}

#[test]
fn clones_copy_the_report_independently_of_the_next_limit() -> Result<()> {
    let mut runtime = limited(5);
    let program = CompiledProgram::new("x = 3")?;
    runtime.run_compiled_undoable(&program)?;
    let saved = usage(&runtime);
    runtime.set_step_limit(None);
    let mut branch = runtime.clone();
    assert_eq!(branch.step_usage(), Some(saved));
    assert_eq!(branch.run("x")?, Value::number(3));
    assert_eq!(branch.step_usage(), None);
    assert_eq!(runtime.step_usage(), Some(saved));
    branch.clone_from(&runtime);
    assert_eq!(branch.step_limit(), None);
    assert_eq!(branch.step_usage(), Some(saved));
    runtime.run("")?;
    assert_eq!(runtime.step_usage(), None);
    assert_eq!(branch.step_usage(), Some(saved));
    Ok(())
}

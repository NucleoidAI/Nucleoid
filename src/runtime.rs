//! The runtime: what holds the state and the graph, and drives one statement
//! after another through its four execution phases.

mod caught;
mod deferred;
pub(crate) mod error_traces;
mod fixed_time;
pub(super) mod step_limit;

use indexmap::IndexSet;
use std::collections::HashSet;
use std::num::NonZeroU64;
use std::time::SystemTime;

use crate::compiled_program::CompiledProgram;
use crate::error::{Error, Result};
use crate::graph::{Graph, NodeKey};
use crate::lang::ast::{Program, Stmt};
use crate::lang::evaluation::{Flow, Tracking, TrackingMode};
use crate::nuc::Nuc;
use crate::scope::Scope;
use crate::stack::Stack;
use crate::state::State;
use crate::statement;
use crate::transaction::Transaction;
use crate::value::{ObjectId, Value};

use error_traces::ErrorTraces;
use step_limit::StepUsage;

/// A failed `assert` recorded during a run.
#[derive(Debug, Clone)]
pub struct AssertionFailure {
    pub actual: Value,
    pub expected: Value,
}

#[derive(Debug, Clone)]
pub struct Runtime {
    pub state: State,
    pub graph: Graph,
    pub(crate) transaction: Transaction,
    pub(crate) stack: Stack,
    pub(crate) assertions: Vec<AssertionFailure>,
    pub(crate) assertions_run: usize,
    pub(crate) tracking: Tracking,
    pub(crate) depth: usize,
    /// Set when an expression reads something that is null, which makes the
    /// assignment it feeds store null rather than a coerced value.
    pub(crate) null_read: bool,
    /// Greater than zero while running a `for` body, where statements are
    /// carried out once instead of being filed as standing declarations.
    imperative: usize,
    /// Set when an expression reads a property that has never been defined.
    pub(crate) undefined_read: bool,
    /// The instances whose class-level rules are being applied, innermost last.
    /// Functions called from a rule see the same instance for `$Class`.
    pub(crate) instances: Vec<ObjectId>,
    /// Names being removed. While a deletion propagates, reading one of these
    /// is undefined rather than an error, so dependents settle to null instead
    /// of aborting the transaction.
    pub(crate) deleted: IndexSet<NodeKey>,
    step_limit: Option<NonZeroU64>,
    last_step_usage: Option<StepUsage>,
    steps: u64,
    fixed_time: Option<SystemTime>,
    traces: ErrorTraces,
    caught: Vec<Error>,
}

impl Default for Runtime {
    fn default() -> Self {
        Runtime::new()
    }
}

/// How deep statements, propagation and expression evaluation may nest before
/// the runtime gives up. A library cannot rely on the caller's stack, so this
/// is reported as an error rather than overflowing.
pub(crate) const MAX_DEPTH: usize = 192;

impl Runtime {
    #[must_use]
    pub fn new() -> Self {
        Runtime {
            state: State::new(),
            graph: Graph::new(),
            transaction: Transaction::new(),
            stack: Stack::new(),
            assertions: Vec::new(),
            assertions_run: 0,
            tracking: Tracking::default(),
            depth: 0,
            null_read: false,
            imperative: 0,
            undefined_read: false,
            instances: Vec::new(),
            deleted: IndexSet::new(),
            step_limit: None,
            last_step_usage: None,
            steps: 0,
            fixed_time: None,
            traces: ErrorTraces::default(),
            caught: Vec::new(),
        }
    }

    /// Runs a program. Everything it changes is one transaction: if a statement
    /// raises, the state is left exactly as it was.
    pub fn run(&mut self, source: &str) -> Result<Value> {
        let program = statement::compile(source)?;
        self.run_program(&program)
    }

    pub fn run_undoable(&mut self, source: &str) -> Result<(Value, Transaction)> {
        let program = CompiledProgram::new(source)?;
        self.run_compiled_undoable(&program)
    }

    pub fn run_compiled_undoable(
        &mut self,
        program: &CompiledProgram,
    ) -> Result<(Value, Transaction)> {
        let value = self.execute_program(program.program())?;
        Ok((value, self.transaction.commit_and_take()))
    }

    pub fn run_compiled(&mut self, program: &CompiledProgram) -> Result<Value> {
        self.run_program(program.program())
    }

    pub fn run_compiled_batch(&mut self, programs: &[CompiledProgram]) -> Result<Vec<Value>> {
        if programs.is_empty() {
            return Ok(Vec::new());
        }

        let results = self.execute_batch(programs)?;
        self.transaction.commit();
        Ok(results)
    }

    pub fn run_compiled_batch_undoable(
        &mut self,
        programs: &[CompiledProgram],
    ) -> Result<(Vec<Value>, Transaction)> {
        if programs.is_empty() {
            return Ok((Vec::new(), Transaction::new()));
        }

        let results = self.execute_batch(programs)?;
        Ok((results, self.transaction.commit_and_take()))
    }

    fn execute_batch(&mut self, programs: &[CompiledProgram]) -> Result<Vec<Value>> {
        debug_assert!(!programs.is_empty());
        let mut results = Vec::new();
        results
            .try_reserve_exact(programs.len())
            .map_err(|_| Error::type_error("Cannot allocate compiled batch results"))?;

        self.execute_top_level(|runtime| {
            for program in programs {
                results.push(runtime.execute_in_transaction(program.program())?);
            }
            Ok(results)
        })
    }

    fn run_program(&mut self, program: &Program) -> Result<Value> {
        let value = self.execute_program(program)?;
        self.transaction.commit();
        Ok(value)
    }

    fn execute_program(&mut self, program: &Program) -> Result<Value> {
        self.execute_top_level(|runtime| runtime.execute_in_transaction(program))
    }

    fn execute_top_level<T>(&mut self, execute: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        debug_assert!(!self.transaction.is_active());
        let run_limit = self.step_limit;
        self.steps = 0;
        self.forget_changes();
        self.transaction.start();

        let result = execute(self);
        self.last_step_usage = run_limit.map(|limit| StepUsage::new(limit, self.steps));
        result
    }

    fn execute_in_transaction(&mut self, program: &Program) -> Result<Value> {
        debug_assert!(self.transaction.is_active());
        let mut scope = Scope::new();
        self.deleted.clear();

        // The statement that was running is where the reader has to
        // look, so an error without a place of its own gets this one.
        let outcome = self.execute_statements(&program.statements, &program.positions, &mut scope);

        debug_assert_eq!(self.transaction.hypotheses(), Vec::<usize>::new());

        match outcome {
            Ok(Flow::Normal(value) | Flow::Return(value)) => Ok(value),
            Err(error) => {
                self.transaction.rollback(&mut self.state, &mut self.graph);
                Err(error)
            }
        }
    }

    /// Parses without running, reporting the first syntax error.
    pub fn check(source: &str) -> Result<()> {
        statement::compile(source).map(|_| ())
    }

    pub fn take_assertions(&mut self) -> Vec<AssertionFailure> {
        std::mem::take(&mut self.assertions)
    }

    /// How many `assert` calls actually ran. A case whose assertions sit on a
    /// branch that was never taken proves nothing, and this is how the suites
    /// notice.
    #[must_use]
    pub fn assertions_run(&self) -> usize {
        self.assertions_run
    }

    /// Serializes a runtime value as JSON, resolving object references through
    /// the current state.
    pub fn serialize_json(&self, value: &Value) -> Result<String> {
        let value = self.json_value(value, &mut HashSet::new())?;

        serde_json::to_string(&value)
            .map_err(|error| Error::type_error(format!("Cannot serialize value as JSON: {error}")))
    }

    fn json_value(
        &self,
        value: &Value,
        ancestors: &mut HashSet<ObjectId>,
    ) -> Result<serde_json::Value> {
        let value = match value {
            Value::Undefined | Value::Null => serde_json::Value::Null,
            Value::Bool(value) => serde_json::Value::Bool(*value),
            Value::Number(value) => serde_json::Number::from_f64(*value)
                .map_or(serde_json::Value::Null, serde_json::Value::Number),
            Value::String(value) => serde_json::Value::String(value.clone()),
            Value::List(values) => serde_json::Value::Array(
                values
                    .iter()
                    .map(|item| self.json_value(item, ancestors))
                    .collect::<Result<Vec<_>>>()?,
            ),
            Value::Object(id) => {
                if !ancestors.insert(id.clone()) {
                    return Err(Error::type_error("Converting circular structure to JSON"));
                }

                let mut properties = serde_json::Map::new();

                if let Some(object) = self.state.object(id) {
                    for (name, property) in &object.properties {
                        if !property.is_undefined() {
                            properties.insert(name.clone(), self.json_value(property, ancestors)?);
                        }
                    }
                }

                ancestors.remove(id);
                serde_json::Value::Object(properties)
            }
            Value::Class(name) => serde_json::Value::String(name.clone()),
            Value::Date(millis) => serde_json::Value::String(millis.to_string()),
            Value::Regex(regex) => serde_json::Value::String(regex.as_str().to_string()),
            Value::Function(_) => serde_json::Value::String("[function]".to_string()),
        };

        Ok(value)
    }

    pub fn clear(&mut self) {
        self.state.clear();
        self.graph.clear();
        self.assertions.clear();
    }

    // -- statement execution -------------------------------------------------

    pub(crate) fn execute_all(&mut self, statements: &[Stmt], scope: &mut Scope) -> Result<Flow> {
        self.execute_statements(statements, &[], scope)
    }

    pub(crate) fn execute(&mut self, statement: &Stmt, scope: &mut Scope) -> Result<Flow> {
        let depth = self.begin_statement()?;
        let result = Nuc::convert(self, scope, statement)
            .and_then(|mut node| self.process(&mut node, scope));
        self.end_statement(depth);
        result
    }

    /// Runs a node the graph already holds, because something it reads changed.
    ///
    /// The node does not have to be built from source again — that is the point
    /// of the graph holding the node rather than the statement it was written
    /// as — but it is still the same four phases, and the same depth limit.
    pub(crate) fn rerun(&mut self, node: &mut Nuc, scope: &mut Scope) -> Result<Flow> {
        let depth = self.begin_statement()?;
        let result = self.process(node, scope);
        self.end_statement(depth);
        result
    }

    pub(crate) fn begin_statement(&mut self) -> Result<usize> {
        self.spend_step()?;
        if self.depth >= MAX_DEPTH {
            return Err(Error::type_error("Maximum statement depth exceeded"));
        }
        self.depth += 1;
        Ok(self.depth)
    }

    pub(crate) fn end_statement(&mut self, depth: usize) {
        debug_assert_eq!(self.depth, depth);
        self.depth -= 1;
    }

    /// Prepares the node's expressions, executes it, files its dependencies,
    /// then wakes whatever was reading what it wrote.
    pub(crate) fn process(&mut self, node: &mut Nuc, scope: &mut Scope) -> Result<Flow> {
        let (outcome, observed) = self.with_shape_tracking(TrackingMode::Inherited, |runtime| {
            node.before(runtime, scope)?;
            runtime.name_prepared_rule(node, scope);
            node.run(runtime, scope)
        })?;

        node.graph_observed(self, outcome.dependencies, observed)?;
        node.after(self)?;
        self.drain_pending()?;

        Ok(outcome.flow)
    }

    // -- imperative depth ----------------------------------------------------
    //
    // Inside a `for` body, and inside the branch a standing `if` takes, a
    // statement is carried out once rather than filed as a declaration of its
    // own.

    pub(crate) fn is_imperative(&self) -> bool {
        self.imperative > 0
    }

    pub(crate) fn enter_imperative(&mut self) {
        self.imperative += 1;
    }

    pub(crate) fn leave_imperative(&mut self) {
        self.imperative -= 1;
    }

    /// Steps back out to declarative execution, for a statement that is a
    /// declaration wherever it happens to have been triggered from.
    pub(crate) fn suspend_imperative(&mut self) -> usize {
        std::mem::take(&mut self.imperative)
    }

    pub(crate) fn restore_imperative(&mut self, depth: usize) {
        self.imperative = depth;
    }
}

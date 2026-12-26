use indexmap::{IndexMap, IndexSet};

use crate::error::{Error, Result};
use crate::graph::NodeKey;
use crate::lang::ast::{Expr, Stmt, excluded, refusal};
use crate::lang::evaluation::Flow;
use crate::nuc::expression::is_assertion;
use crate::nuc::r#for::Header;
use crate::nuc::r#if::{Branch, If};
use crate::nuc::property::{Owner, Property};
use crate::nuc::variable::Variable;
use crate::nuc::{Nuc, Outcome, repeat};
use crate::number;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::transaction::Watch;
use crate::value::Value;

const CLASS_RULE: &str = "Cannot declare a class-level rule inside together";

#[derive(Debug, Clone)]
pub struct Together {
    statements: Vec<Stmt>,
}

impl Together {
    #[must_use]
    pub(crate) fn new(statements: Vec<Stmt>) -> Self {
        Together { statements }
    }

    #[inline(never)]
    pub(crate) fn run(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let mut event = Event::new(runtime);
        let value = runtime.with_isolated_reads(|runtime| {
            runtime.enter_imperative();
            let computed = event.compute(&self.statements, runtime, scope);
            runtime.leave_imperative();
            computed
        })?;
        event.happen(runtime)?;
        Ok(Outcome::value(value))
    }
}

#[derive(Debug)]
enum Change {
    Variable(Variable, Value),
    Property(Property, Value),
    Withheld(Property),
}

impl Change {
    fn file(&mut self) -> Result<()> {
        match self {
            Change::Variable(variable, value) => variable.file(value),
            Change::Property(property, value) => property.file(value),
            Change::Withheld(_) => Ok(()),
        }
    }

    fn make(self, runtime: &mut Runtime) -> Result<Made> {
        match self {
            Change::Variable(mut variable, value) => {
                variable.assign(runtime, value);
                variable.graph(runtime, IndexSet::new())?;
                Ok(Made::Variable(variable))
            }
            Change::Property(mut property, value) => {
                property.assign(runtime, value);
                property.graph(runtime, IndexSet::new())?;
                Ok(Made::Property(property))
            }
            Change::Withheld(property) => Ok(Made::Property(property)),
        }
    }
}

#[derive(Debug)]
enum Made {
    Variable(Variable),
    Property(Property),
}

impl Made {
    fn queue(&self, runtime: &mut Runtime) {
        match self {
            Made::Variable(variable) => variable.queue(runtime),
            Made::Property(property) => property.queue(runtime),
        }
    }
}

#[derive(Debug)]
struct Event {
    changes: IndexMap<NodeKey, Change>,
    watch: Watch,
}

impl Event {
    fn new(runtime: &mut Runtime) -> Self {
        Event {
            changes: IndexMap::new(),
            watch: runtime.transaction.watch(),
        }
    }

    fn compute(
        &mut self,
        statements: &[Stmt],
        runtime: &mut Runtime,
        scope: &mut Scope,
    ) -> Result<Value> {
        let mut last = Value::Null;
        for statement in statements {
            let value = self.step(statement, runtime, scope)?;
            if !is_assertion(statement) {
                last = value;
            }
        }
        Ok(last)
    }

    fn step(
        &mut self,
        statement: &Stmt,
        runtime: &mut Runtime,
        scope: &mut Scope,
    ) -> Result<Value> {
        let depth = runtime.begin_statement()?;
        let computed = self.carry_out(statement, runtime, scope);
        runtime.end_statement(depth);
        self.undisturbed(runtime, computed)
    }

    fn undisturbed(&mut self, runtime: &Runtime, computed: Result<Value>) -> Result<Value> {
        if runtime.step_limit_exceeded() {
            return computed;
        }
        match runtime.transaction.disturbance(&mut self.watch) {
            Some(disturbed) => Err(Error::type_error(format!(
                "Cannot change '{}' while together computes its values",
                disturbed.describe(&runtime.state)
            ))),
            None => computed,
        }
    }

    fn carry_out(
        &mut self,
        statement: &Stmt,
        runtime: &mut Runtime,
        scope: &mut Scope,
    ) -> Result<Value> {
        if let Some(name) = excluded(statement) {
            return Err(refusal(name));
        }
        match statement {
            Stmt::Assign { target, .. }
            | Stmt::ValueAssign { target, .. }
            | Stmt::NullishValueAssign { target, .. }
            | Stmt::TruthyValueAssign { target, .. } => {
                self.assignment(statement, target, runtime, scope)
            }
            Stmt::If { .. } if runtime.class_reference(statement, scope).is_some() => {
                Err(Error::type_error(CLASS_RULE))
            }
            Stmt::If {
                condition,
                consequent,
                alternate,
            } => self.conditional(condition, consequent, alternate.as_deref(), runtime, scope),
            Stmt::For {
                variable,
                iterable,
                body,
            } => {
                let header = Header {
                    variable,
                    value: None,
                    array: iterable,
                };
                self.each(header, body, runtime, scope)
            }
            Stmt::ForEntries {
                key,
                value,
                iterable,
                body,
            } => {
                let header = Header {
                    variable: key,
                    value: Some(value),
                    array: iterable,
                };
                self.each(header, body, runtime, scope)
            }
            Stmt::Repeat { count, body } => self.repeat(count, None, body, runtime, scope),
            Stmt::RepeatAs { count, name, body } => {
                self.repeat(count, Some(name), body, runtime, scope)
            }
            Stmt::Expression(expression) => runtime.evaluate(expression, scope),
            Stmt::Throw(exception) => Err(runtime.thrown(exception, scope)),
            Stmt::Rethrow => Err(runtime.rethrown()),
            Stmt::Pass => Ok(Value::Null),
            _ => Err(refusal("this statement")),
        }
    }

    fn conditional(
        &mut self,
        condition: &Expr,
        consequent: &[Stmt],
        alternate: Option<&Stmt>,
        runtime: &mut Runtime,
        scope: &mut Scope,
    ) -> Result<Value> {
        let condition = runtime.freeze(condition, scope)?;
        match If::taken(&condition, consequent, alternate, runtime, scope)? {
            Some(Branch::Suite(statements)) => self.compute(statements, runtime, scope),
            Some(Branch::Statement(statement)) => self.step(statement, runtime, scope),
            None => Ok(Value::Null),
        }
    }

    fn each(
        &mut self,
        header: Header<'_>,
        body: &[Stmt],
        runtime: &mut Runtime,
        scope: &mut Scope,
    ) -> Result<Value> {
        header.each(runtime, scope, |runtime, scope| {
            self.compute(body, runtime, scope).map(Flow::Normal)
        })?;
        Ok(Value::Null)
    }

    fn repeat(
        &mut self,
        count: &Expr,
        name: Option<&str>,
        body: &[Stmt],
        runtime: &mut Runtime,
        scope: &mut Scope,
    ) -> Result<Value> {
        let iterations = repeat::iterations(count, runtime, scope)?;
        for index in 0..iterations {
            runtime.spend_step()?;
            let declared = name.and_then(|name| number_pass(name, index, scope));
            let computed = self.compute(body, runtime, scope);
            if let Some(local) = declared {
                scope.forget(local);
            }
            computed?;
        }
        Ok(Value::Null)
    }

    #[inline(never)]
    fn assignment(
        &mut self,
        statement: &Stmt,
        target: &Expr,
        runtime: &mut Runtime,
        scope: &mut Scope,
    ) -> Result<Value> {
        let assignment = match Nuc::convert(runtime, scope, statement)? {
            Nuc::ValueAssign(action) => *action.assignment,
            other => other,
        };
        match assignment {
            Nuc::Let(mut local) => match local.run(runtime, scope)?.flow {
                Flow::Normal(value) | Flow::Return(value) => Ok(value),
            },
            Nuc::Variable(variable) => self.keep_variable(variable, runtime, scope),
            Nuc::Property(property) => self.keep_property(property, target, runtime, scope),
            Nuc::Pass => Ok(Value::Null),
            _ => Err(refusal("this statement")),
        }
    }

    fn keep_variable(
        &mut self,
        mut variable: Variable,
        runtime: &mut Runtime,
        scope: &mut Scope,
    ) -> Result<Value> {
        let key = variable.key();
        if self.changes.contains_key(&key) {
            return Err(assigned_twice(&variable.name));
        }
        variable.before(runtime, scope)?;
        let (value, _) = runtime.evaluate_tracked(&variable.value, scope, Some(&key))?;
        self.changes
            .insert(key, Change::Variable(variable, value.clone()));
        Ok(value)
    }

    fn keep_property(
        &mut self,
        mut property: Property,
        target: &Expr,
        runtime: &mut Runtime,
        scope: &mut Scope,
    ) -> Result<Value> {
        let Owner::Object(object) = property.owner.clone() else {
            return Err(Error::type_error(CLASS_RULE));
        };
        let key = NodeKey::property(&object, &property.name);
        if self.changes.contains_key(&key) {
            let fact = match runtime.state.name_of(&object) {
                Some(owner) => format!("{owner}.{}", property.name),
                None => target.describe(),
            };
            return Err(assigned_twice(&fact));
        }
        property.before(runtime, scope)?;
        property.check_name()?;
        let evaluated = property.evaluate(runtime, scope, &object)?;
        let change = if evaluated.pending_anchor {
            Change::Withheld(property)
        } else {
            Change::Property(property, evaluated.value.clone())
        };
        self.changes.insert(key, change);
        Ok(evaluated.value)
    }

    fn happen(mut self, runtime: &mut Runtime) -> Result<()> {
        if !runtime.is_imperative() {
            for change in self.changes.values_mut() {
                change.file()?;
            }
        }
        let mut made = Vec::with_capacity(self.changes.len());
        for change in self.changes.into_values() {
            made.push(change.make(runtime)?);
        }
        for change in &made {
            change.queue(runtime);
        }
        Ok(())
    }
}

fn assigned_twice(fact: &str) -> Error {
    Error::type_error(format!("Cannot assign '{fact}' twice inside together"))
}

fn number_pass<'n>(name: &'n str, index: usize, scope: &mut Scope) -> Option<&'n str> {
    let value = Value::Number(number::from_usize(index));
    if scope.assign(name, value.clone()) {
        return None;
    }
    scope.declare(name, value);
    Some(name)
}

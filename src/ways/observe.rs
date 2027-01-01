use std::mem;
use std::sync::Arc;

use indexmap::IndexSet;

use super::Query;
use super::answers::Kept;
use super::arena::Id;
use super::env::{Cascade, Env};
use super::formula::Formula;
use super::test::{Ask, Check, Comparison, Judgement, Test};
use crate::error::{Error, Result};
use crate::graph::{NodeKey, NodeKind};
use crate::lang::ast::operator::binary;
use crate::lang::ast::{BinaryOp, Expr};
use crate::lang::evaluation::{Follows, Noted, Quiet, Reads};
use crate::runtime::{MAX_DEPTH, Runtime};
use crate::scope::Scope;
use crate::stack::Stack;
use crate::value::{ObjectId, Value};

#[derive(Debug, Clone)]
pub(super) struct Subject {
    pub expression: Arc<Expr>,
    pub env: Id<Env>,
    seen: Option<Arc<Seen>>,
    parts: Vec<(usize, Id<Subject>)>,
    pub asked: Vec<(Ask, Id<Formula>)>,
}

#[derive(Debug, Clone)]
pub(super) struct Observation<T> {
    pub outcome: Result<T>,
    pub null_read: bool,
    pub undefined_read: bool,
    pub reads: IndexSet<NodeKey>,
    pub shaped: bool,
    pub evaluated: usize,
    pub silence: Silence,
    pub kept: Kept,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Silence {
    pub keys: IndexSet<NodeKey>,
    pub shaped: bool,
}

impl Silence {
    fn beside(loud: &Reads, quiet: &Quiet) -> Self {
        let silent = [&quiet.own, &quiet.started];
        let keys = silent.iter().flat_map(|reads| &reads.keys);
        let keys = keys.filter(|key| !loud.keys.contains(*key));
        let mut shapes = silent.iter().flat_map(|reads| &reads.observed.shapes);
        Silence {
            keys: keys.cloned().collect(),
            shaped: shapes.any(|shape| !loud.observed.shapes.contains(shape)),
        }
    }

    #[must_use]
    pub(super) fn is_empty(&self) -> bool {
        self.keys.is_empty() && !self.shaped
    }
}

pub(super) type Seen = Observation<Value>;

impl<T> Observation<T> {
    #[must_use]
    pub(super) fn value(&self) -> Option<&T> {
        self.outcome.as_ref().ok()
    }

    pub(super) fn evaluated(&self) -> impl Iterator<Item = &NodeKey> {
        self.reads.iter().take(self.evaluated)
    }
}

impl Observation<Value> {
    #[must_use]
    pub(super) fn reading(value: Value) -> Self {
        Observation {
            null_read: value.is_null(),
            undefined_read: value.is_undefined(),
            outcome: Ok(value),
            reads: IndexSet::new(),
            shaped: false,
            evaluated: 0,
            silence: Silence::default(),
            kept: Kept::default(),
        }
    }

    #[must_use]
    pub(super) fn object(&self) -> Option<&ObjectId> {
        match self.value() {
            Some(Value::Object(id)) => Some(id),
            _ => None,
        }
    }

    #[must_use]
    pub(super) fn is_missing(&self) -> bool {
        self.value().is_none_or(Value::is_undefined)
    }

    #[must_use]
    pub(super) fn decides(&self, judgement: Judgement) -> Option<bool> {
        let is_clear = self.kept.answers.is_empty() && !self.is_spoiled(judgement);
        self.value().filter(|_| is_clear).map(Value::truthy)
    }

    #[must_use]
    pub(super) fn is_spoiled(&self, judgement: Judgement) -> bool {
        judgement.is_spoiled_by(self.null_read, self.undefined_read)
    }
}

impl Query<'_> {
    pub(super) fn subject(&mut self, expression: Expr, env: Id<Env>) -> Id<Subject> {
        self.subjects.add(Subject {
            expression: Arc::new(expression),
            env,
            seen: None,
            parts: Vec::new(),
            asked: Vec::new(),
        })
    }

    pub(super) fn part(
        &mut self,
        whole: Id<Subject>,
        ordinal: usize,
        expression: &Expr,
    ) -> Result<Id<Subject>> {
        let subject = self.subjects.get(whole)?;
        let known = subject.parts.iter().find(|(place, _)| *place == ordinal);
        if let Some((_, part)) = known {
            return Ok(*part);
        }
        let env = subject.env;
        let part = self.subject(expression.clone(), env);
        self.subjects.get_mut(whole)?.parts.push((ordinal, part));
        Ok(part)
    }

    pub(super) fn observing<T>(
        &mut self,
        env: Id<Env>,
        operation: impl FnOnce(&mut Runtime, &mut Scope) -> Result<T>,
    ) -> Result<Observation<T>> {
        let env = self.envs.get(env)?;
        let mut scope = env.scope.clone();
        let cascade = env.cascade.clone();
        let receiver = env.receiver.clone();
        let newcomers = self.newcomers;
        let muted = self.nulls.muted.clone();
        let runtime = &mut *self.runtime;
        let savepoint = runtime.savepoint();
        let is_goal = matches!(cascade, Cascade::Runs);
        let follows = match cascade {
            Cascade::Runs => Follows::Everything,
            Cascade::WaitsFor(statement) => {
                runtime.stack = Stack::held(statement);
                Follows::Newcomers
            }
        };
        let pushed = receiver.is_some();
        runtime.instances.extend(receiver);
        runtime.null_read = false;
        runtime.undefined_read = false;
        let observed = runtime.with_observation(newcomers, follows, muted, |runtime| {
            Ok(operation(runtime, &mut scope))
        });
        let null_read = mem::take(&mut runtime.null_read);
        let undefined_read = mem::take(&mut runtime.undefined_read);
        let has_changes = runtime.has_changed_since(&savepoint);
        if pushed {
            runtime.instances.pop();
        }
        runtime.rollback_wholly(savepoint);

        let Noted {
            value: outcome,
            mut loud,
            mut quiet,
        } = observed?;
        if let Err(error) = &outcome {
            if self.runtime.step_limit_exceeded() {
                return Err(error.clone());
            }
        }
        loud.keys.append(&mut quiet.missing);
        self.record_reads(&mut loud, &mut quiet, is_goal);
        for reads in [&mut loud, &mut quiet.own, &mut quiet.started] {
            reads.note_grounds();
        }
        let silence = Silence::beside(&loud, &quiet);
        let evaluated = loud.keys.len();
        let shaped = silence.shaped || !loud.observed.shapes.is_empty();
        let mut reads = loud.keys;
        reads.extend(silence.keys.iter().cloned());
        Ok(Observation {
            outcome,
            null_read,
            undefined_read,
            reads,
            shaped,
            evaluated,
            silence,
            kept: Kept::beside(quiet, has_changes),
        })
    }

    fn record_reads(&mut self, loud: &mut Reads, quiet: &mut Quiet, is_goal: bool) {
        let newcomers = self.newcomers;
        for reads in [&mut *loud, &mut quiet.own, &mut quiet.started] {
            reads.forget(newcomers);
            self.record.observe(&reads.observed);
            reads.forget_definitions();
        }
        let read = loud.keys.iter().chain(&quiet.own.keys);
        let read = read.filter(|key| !is_goal || !self.own_names.contains(*key));
        self.record.reads.extend(read.cloned());
        self.follow_assigned(&quiet.assigned);
        let compared = quiet.compared.iter();
        let compared = compared.filter(|key| !newcomers.own(key.as_str()));
        let started = quiet.started.keys.iter().chain(compared);
        self.started.extend(started.cloned());
    }

    pub(super) fn observe(&mut self, id: Id<Subject>) -> Result<Arc<Seen>> {
        let subject = self.subjects.get(id)?;
        if let Some(seen) = &subject.seen {
            return Ok(seen.clone());
        }
        let expression = subject.expression.clone();
        let env = subject.env;
        let mut seen = self.evaluated(&expression, env)?;
        if !seen.silence.is_empty() {
            seen = self.without_snapshots(seen, &expression, env)?;
        }
        if !self.replaceable.is_empty() {
            let mut called = self.footprint_of(&expression, env)?.keys;
            called.retain(|key| self.replaceable.contains(key));
            seen.reads.extend(called);
        }
        seen.reads.extend(self.contents_in(&expression, env)?);
        if seen.outcome.is_err() {
            let mut mentioned = self.footprint_of(&expression, env)?.keys;
            mentioned.retain(|key| self.is_unnamed(key));
            self.record.reads.extend(mentioned.iter().cloned());
            seen.reads.extend(mentioned);
        }
        self.judge_answers(&mut seen, &expression, env)?;
        let seen = Arc::new(seen);
        self.subjects.get_mut(id)?.seen = Some(seen.clone());
        Ok(seen)
    }

    pub(super) fn contents_in(
        &mut self,
        expression: &Expr,
        env: Id<Env>,
    ) -> Result<IndexSet<NodeKey>> {
        if !self.contents.has_untracked {
            return Ok(IndexSet::new());
        }
        let contents = self.footprint_of(expression, env)?.whole.keys;
        self.record.reads.extend(contents.iter().cloned());
        Ok(contents)
    }

    fn without_snapshots(
        &mut self,
        mut seen: Seen,
        expression: &Expr,
        env: Id<Env>,
    ) -> Result<Seen> {
        let declared = self.observing(env, |runtime, scope| {
            let frozen = runtime.unobserved(|runtime| runtime.freeze(expression, scope))?;
            if frozen == *expression {
                return Ok(None);
            }
            runtime.evaluate(&frozen, scope).map(Some)
        })?;
        if let Some(Some(_)) = declared.value() {
            let evaluated = seen.evaluated().cloned();
            let silent = declared.silence.keys.iter().cloned();
            seen.reads = evaluated.chain(silent).collect();
            seen.shaped = declared.shaped;
            seen.silence = declared.silence;
        }
        Ok(seen)
    }

    #[must_use]
    pub(super) fn is_unnamed(&self, key: &NodeKey) -> bool {
        key.property_name().is_none()
            && !key.is_class()
            && !self.runtime.state.has_variable(key.as_str())
    }

    pub(super) fn meets(&mut self, seen: &Seen, ask: &Ask) -> Result<bool> {
        let Some(value) = seen.value().filter(|_| seen.kept.leaves_the_value()) else {
            return Ok(false);
        };
        match &ask.test {
            Test::Spoiled(_) => Ok(ask.judgement.is_strict() && seen.null_read),
            Test::Unknown(_) => Ok(match ask.judgement {
                Judgement::Strict | Judgement::Settled => seen.null_read || value.is_nullish(),
                Judgement::Class => value.is_nullish() && !seen.undefined_read,
                Judgement::Top => value.is_nullish(),
            }),
            Test::Ask { check, known } => {
                if seen.is_spoiled(ask.judgement) || (*known && value.is_nullish()) {
                    return Ok(false);
                }
                self.passes(check, value)
            }
        }
    }

    pub(super) fn passes_as_null(&mut self, seen: &Seen, ask: &Ask) -> Result<bool> {
        let Test::Ask {
            check,
            known: false,
        } = &ask.test
        else {
            return Ok(false);
        };
        let is_null = seen.null_read && seen.value().is_some_and(Value::is_nullish);
        if ask.judgement.is_strict() || !is_null {
            return Ok(false);
        }
        Ok(self.passes(check, &Value::Null)? && self.passes(check, &Value::Undefined)?)
    }

    pub(super) fn passes(&mut self, check: &Check, value: &Value) -> Result<bool> {
        match check {
            Check::Any(_) => Ok(true),
            Check::Truthy => Ok(value.truthy()),
            Check::Falsy => Ok(!value.truthy()),
            Check::Compare(comparison) => self.compares(comparison, value),
        }
    }

    pub(super) fn compares(&mut self, comparison: &Comparison, value: &Value) -> Result<bool> {
        let constant = &comparison.constant;
        let compared = match comparison.operator {
            BinaryOp::In | BinaryOp::NotIn => self.runtime.membership(
                comparison.operator,
                value,
                constant.value.clone(),
                &constant.expression,
            ),
            operator => binary(operator, value, &constant.value),
        };
        compared.map(|answer| answer.truthy() != comparison.is_refuted)
    }

    #[must_use]
    pub(super) fn is_movable(&self, key: &NodeKey) -> bool {
        if self.names_definition(key) {
            return self.may_be_set(key);
        }
        if let Some((owner, _)) = key.as_str().rsplit_once('.') {
            if self.runtime.state.is_read_only(&ObjectId::named(owner)) {
                return false;
            }
        }
        !self.is_fixed(key.as_str())
    }

    #[must_use]
    pub(super) fn names_definition(&self, key: &NodeKey) -> bool {
        let node = self.runtime.graph.retrieve(key);
        match node.map(|node| node.kind) {
            Some(kind) => matches!(kind, NodeKind::Class | NodeKind::Function),
            None => key.is_class() || self.runtime.state.has_class(key.as_str()),
        }
    }

    #[must_use]
    pub(super) fn is_fixed(&self, name: &str) -> bool {
        self.names_constant(name) && !self.may_be_set(&NodeKey::variable(name))
    }

    #[must_use]
    pub(super) fn is_called(&self, name: &str) -> bool {
        self.names_itself(name) && self.is_fixed(name)
    }

    #[must_use]
    pub(super) fn names_constant(&self, name: &str) -> bool {
        let state = &self.runtime.state;
        let held = state.variable(name);
        let is_enum = matches!(held, Some(Value::Object(id)) if state.is_read_only(id));
        is_enum || self.names_itself(name)
    }

    #[must_use]
    pub(super) fn names_itself(&self, name: &str) -> bool {
        match self.runtime.state.variable(name) {
            Some(Value::Object(id)) => id.as_str() == name,
            Some(_) => false,
            None => !name.contains('.') && self.runtime.is_newborn(&NodeKey::variable(name)),
        }
    }

    #[must_use]
    pub(super) fn movable(&self, reads: &IndexSet<NodeKey>) -> IndexSet<NodeKey> {
        reads
            .iter()
            .filter(|key| self.is_movable(key))
            .cloned()
            .collect()
    }

    pub(super) fn deeper<T>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        if self.runtime.depth >= MAX_DEPTH {
            return Err(Error::type_error("Maximum expression depth exceeded"));
        }
        self.runtime.depth += 1;
        let depth = self.runtime.depth;
        let result = operation(self);
        debug_assert_eq!(self.runtime.depth, depth);
        self.runtime.depth -= 1;
        result
    }
}

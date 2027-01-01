use std::{mem, slice};

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::env::Env;
use super::footprint::Footprint;
use super::formula::Formula;
use super::observe::Seen;
use super::slot::{Place, Slot};
use super::test::{Ask, Check, Judgement};
use super::writers::Writer;
use crate::error::Result;
use crate::expression::visit_children;
use crate::graph::{NodeKey, Writes};
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::{Expr, Stmt};
use crate::nuc::Nuc;

#[derive(Debug, Clone)]
pub(super) struct Followed {
    pub gives: Id<Formula>,
    pub leaves: Id<Formula>,
    pub supports: IndexSet<NodeKey>,
    pub latches: bool,
}

#[derive(Debug)]
struct Walk {
    slot: Slot,
    ask: Ask,
    judgement: Judgement,
    env: Id<Env>,
    writer: Writer,
    observed: IndexSet<NodeKey>,
    is_taken: bool,
    supports: IndexSet<NodeKey>,
    latches: bool,
}

#[derive(Debug, Clone, Copy)]
struct Outcome {
    gives: Id<Formula>,
    leaves: Id<Formula>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Yes,
    No,
    Unclear,
}

impl Walk {
    fn has_run(&self, seen: &Seen) -> bool {
        let circular_from = seen.kept.circular_from.unwrap_or(seen.evaluated);
        let mut decisive = seen.evaluated().take(circular_from.saturating_add(1));
        !self.is_taken || decisive.all(|key| self.observed.contains(key))
    }

    fn unless_owned(&self, is_assigned: impl Fn(&NodeKey) -> bool) -> Hit {
        if self.slot.key.owners().any(|owner| is_assigned(&owner)) {
            Hit::Unclear
        } else {
            Hit::No
        }
    }
}

impl Query<'_> {
    pub(super) fn follow(
        &mut self,
        writer: Id<Writer>,
        slot: &Slot,
        ask: &Ask,
    ) -> Result<Option<Followed>> {
        let writer = self.writers.get(writer)?.clone();
        let Some(node) = self.runtime.graph.retrieve(&writer.key) else {
            return Ok(None);
        };
        let Some(Nuc::If(standing)) = node.node.clone() else {
            return Ok(None);
        };
        if returns(&standing.consequent) || standing.alternate.as_deref().is_some_and(returns_in) {
            return Ok(None);
        }
        let observed = node.dependencies.clone();
        let latches = self.only_gives(&writer.key, slot, &ask.test)?;
        let env = self.rule_env(&writer.key, writer.instance.as_ref());
        let judgement = if writer.instance.is_some() {
            Judgement::Class
        } else {
            Judgement::Top
        };
        let mut walk = Walk {
            slot: slot.clone(),
            ask: ask.clone(),
            judgement,
            env,
            writer,
            observed,
            is_taken: true,
            supports: IndexSet::new(),
            latches,
        };
        let latch = if latches {
            Some(slot.key.clone())
        } else {
            self.latch.clone()
        };
        let followed = self.under(latch, |query| {
            let alternate = standing.alternate.as_deref();
            query.follow_if(
                &standing.condition,
                &standing.consequent,
                alternate,
                &mut walk,
            )
        })?;
        Ok(followed.map(|outcome| Followed {
            gives: outcome.gives,
            leaves: outcome.leaves,
            supports: walk.supports,
            latches,
        }))
    }

    fn untouched(&mut self) -> Outcome {
        Outcome {
            gives: self.never(),
            leaves: self.always(),
        }
    }

    fn follow_if(
        &mut self,
        condition: &Expr,
        consequent: &[Stmt],
        alternate: Option<&Stmt>,
        walk: &mut Walk,
    ) -> Result<Option<Outcome>> {
        if self.may_reach(Writes::of_expression(condition), &walk.slot) {
            return Ok(None);
        }
        let subject = self.subject(condition.clone(), walk.env);
        let seen = self.observe(subject)?;
        if !walk.has_run(&seen) {
            return Ok(None);
        }
        let decided = seen.decides(walk.judgement).filter(|_| walk.is_taken);
        let is_taken = mem::replace(&mut walk.is_taken, decided == Some(true));
        let taken = self.follow_suite(consequent, walk)?;
        walk.is_taken = decided == Some(false);
        let skipped = match alternate {
            Some(Stmt::Block(statements)) => self.follow_suite(statements, walk)?,
            Some(statement) => self.follow_suite(slice::from_ref(statement), walk)?,
            None => Some(self.untouched()),
        };
        walk.is_taken = is_taken;
        let (Some(taken), Some(skipped)) = (taken, skipped) else {
            return Ok(None);
        };
        if self.is_untouched(taken)? && self.is_untouched(skipped)? {
            return Ok(Some(taken));
        }
        let read = self.footprint_of(condition, walk.env)?;
        if read.is_quiet
            || self.rests_silently(condition, &seen)
            || self.feeds_itself(condition, read, walk)?
        {
            return Ok(None);
        }
        let when_true = Ask::new(Check::Truthy, false, walk.judgement);
        let when_false = Ask::new(Check::Falsy, false, walk.judgement);
        let holds = self.pursue(subject, &when_true)?;
        let fails = self.pursue(subject, &when_false)?;
        Ok(Some(Outcome {
            gives: self.one_of((holds, taken.gives), (fails, skipped.gives))?,
            leaves: self.one_of((holds, taken.leaves), (fails, skipped.leaves))?,
        }))
    }

    fn one_of(
        &mut self,
        first: (Id<Formula>, Id<Formula>),
        second: (Id<Formula>, Id<Formula>),
    ) -> Result<Id<Formula>> {
        let first = self.both(first.0, first.1)?;
        let second = self.both(second.0, second.1)?;
        self.either(first, second)
    }

    fn is_untouched(&self, outcome: Outcome) -> Result<bool> {
        Ok(self.is_never(outcome.gives)? && self.is_always(outcome.leaves)?)
    }

    fn follow_suite(&mut self, statements: &[Stmt], walk: &mut Walk) -> Result<Option<Outcome>> {
        let is_deferred = |statement: &&Stmt| matches!(statement, Stmt::Defer(_));
        let (deferred, others): (Vec<&Stmt>, Vec<&Stmt>) =
            statements.iter().rev().partition(is_deferred);
        self.deeper(|query| {
            let mut later = query.untouched();
            for statement in deferred.into_iter().chain(others) {
                let Some(earlier) = query.follow_statement(statement, walk)? else {
                    return Ok(None);
                };
                let through = query.both(earlier.gives, later.leaves)?;
                later = Outcome {
                    gives: query.either(through, later.gives)?,
                    leaves: query.both(earlier.leaves, later.leaves)?,
                };
                if query.is_never(later.leaves)? {
                    break;
                }
            }
            Ok(Some(later))
        })
    }

    fn follow_statement(&mut self, statement: &Stmt, walk: &mut Walk) -> Result<Option<Outcome>> {
        match statement {
            Stmt::If {
                condition,
                consequent,
                alternate,
            } => self.follow_if(condition, consequent, alternate.as_deref(), walk),
            Stmt::Assign { target, value } | Stmt::ValueAssign { target, value } => {
                if self.calls_into(statement, walk) {
                    return Ok(None);
                }
                match self.hit(target, walk)? {
                    Hit::No => Ok(Some(self.untouched())),
                    Hit::Unclear => Ok(None),
                    Hit::Yes => {
                        let is_fixed = matches!(statement, Stmt::ValueAssign { .. });
                        self.follow_value(value, is_fixed, walk)
                    }
                }
            }
            other => {
                if self.may_write(other, walk) {
                    Ok(None)
                } else {
                    Ok(Some(self.untouched()))
                }
            }
        }
    }

    fn follow_value(
        &mut self,
        value: &Expr,
        is_fixed: bool,
        walk: &mut Walk,
    ) -> Result<Option<Outcome>> {
        let read = self.footprint_of(value, walk.env)?;
        let is_quiet = read.is_quiet;
        if self.feeds_itself(value, read, walk)? {
            return Ok(None);
        }
        let subject = self.subject(value.clone(), walk.env);
        let ask = walk.ask.clone();
        let seen = self.observe(subject)?;
        let gives = if is_fixed {
            walk.supports.extend(self.movable(&seen.reads));
            self.decided(subject, &ask)?
        } else if walk.has_run(&seen) && !is_quiet && !self.rests_silently(value, &seen) {
            self.pursue(subject, &ask)?
        } else {
            return Ok(None);
        };
        let leaves = self.never();
        Ok(Some(Outcome { gives, leaves }))
    }

    fn hit(&mut self, target: &Expr, walk: &mut Walk) -> Result<Hit> {
        match (target, &walk.slot.place) {
            (Expr::Identifier(name), Place::Variable(variable)) if name == variable => Ok(Hit::Yes),
            (Expr::Member { object, property }, Place::Property { owner, name })
                if property == name =>
            {
                if let (Expr::ClassRef(class), Some(instance)) = (&**object, &walk.writer.instance)
                {
                    let is_own = instance == owner
                        && !self
                            .runtime
                            .property_rule_is_overridden(class, instance, property);
                    return Ok(if is_own { Hit::Yes } else { Hit::No });
                }
                let writer = walk.writer.clone();
                let (reached, reads) = self.receiver_of(&writer, object)?;
                Ok(match reached {
                    Some(reached) if reached == *owner => {
                        walk.supports.extend(reads);
                        Hit::Yes
                    }
                    Some(_) => Hit::No,
                    None => Hit::Unclear,
                })
            }
            (Expr::Identifier(name), _) => Ok(walk.unless_owned(|key| key.as_str() == name)),
            (Expr::Member { property, .. }, _) => {
                Ok(walk.unless_owned(|key| key.property_name() == Some(property)))
            }
            _ => Ok(Hit::Unclear),
        }
    }

    fn calls_into(&self, statement: &Stmt, walk: &Walk) -> bool {
        let calls = Writes {
            calls: Writes::of_statement(statement).calls,
            ..Writes::default()
        };
        self.may_reach(calls, &walk.slot)
    }

    fn may_write(&self, statement: &Stmt, walk: &Walk) -> bool {
        self.may_reach(Writes::of_statement(statement), &walk.slot)
    }

    fn feeds_itself(
        &mut self,
        expression: &Expr,
        footprint: Footprint,
        walk: &mut Walk,
    ) -> Result<bool> {
        let writer = &walk.writer;
        if reads_history(expression)
            || self.changes_its_reads(expression, &footprint, &writer.key)?
        {
            return Ok(true);
        }
        let latched = walk.latches.then_some(&walk.slot.key);
        let is_latched = |name: &str| latched.and_then(NodeKey::property_name) == Some(name);
        let reaches = |property: &str| {
            writer.unknown.contains(property)
                || writer.paths.iter().any(|(_, written)| written == property)
        };
        let owns = |property: &str| {
            let mut keys = writer.keys.iter();
            keys.any(|key| key.property_name() == Some(property))
        };
        let writes_key = footprint.keys.iter().any(|key| {
            latched != Some(key)
                && (writer.keys.contains(key) || key.property_name().is_some_and(reaches))
        });
        let mut names = footprint.names.iter();
        let writes_name = names.any(|name| !is_latched(name) && (reaches(name) || owns(name)));
        if writes_key || writes_name {
            return Ok(true);
        }
        for hop in footprint.hops {
            if is_latched(&hop.property) {
                continue;
            }
            if reaches(&hop.property) {
                return Ok(true);
            }
            if owns(&hop.property) {
                walk.supports.extend(hop.receiver);
            }
        }
        Ok(false)
    }
}

fn returns(statements: &[Stmt]) -> bool {
    statements.iter().any(returns_in)
}

fn returns_in(statement: &Stmt) -> bool {
    match statement {
        Stmt::Return(_) => true,
        Stmt::If {
            consequent,
            alternate,
            ..
        } => returns(consequent) || alternate.as_deref().is_some_and(returns_in),
        Stmt::Block(body)
        | Stmt::Defer(body)
        | Stmt::For { body, .. }
        | Stmt::ForEntries { body, .. }
        | Stmt::While { body, .. }
        | Stmt::Repeat { body, .. }
        | Stmt::RepeatUntil { body, .. }
        | Stmt::RepeatAs { body, .. } => returns(body),
        Stmt::Try { body, catch, .. } => returns(body) || returns(catch),
        Stmt::TryFinally {
            body,
            catch,
            finally,
            ..
        } => returns(body) || returns(catch) || returns(finally),
        _ => false,
    }
}

fn reads_history(expression: &Expr) -> bool {
    match expression {
        Expr::Version { .. } => true,
        Expr::Member { property, .. } if property == SNAPSHOT => true,
        _ => {
            let mut found = false;
            visit_children(expression, &mut |child| {
                found = found || reads_history(child);
            });
            found
        }
    }
}

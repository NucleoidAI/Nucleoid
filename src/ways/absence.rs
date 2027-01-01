use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::env::Env;
use super::form::Form;
use super::formula::Leaf;
use super::observe::Subject;
use super::region::Marks;
use super::slot::Slot;
use super::test::{Ask, Check, Judgement, Test};
use crate::error::Result;
use crate::expression::visit_children;
use crate::graph::NodeKey;
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::{BinaryOp, Expr};
use crate::value::{ObjectId, Value};

#[derive(Debug, Default)]
struct Absent {
    paths: Vec<Id<Subject>>,
    covered: IndexSet<NodeKey>,
}

impl Query<'_> {
    pub(super) fn must_be_known(
        &mut self,
        leaf: Id<Leaf>,
        marks: &Marks,
    ) -> Result<Vec<Id<Subject>>> {
        let leaf = self.leaves.get(leaf)?;
        let (id, ask, reads) = (leaf.subject, leaf.ask.clone(), leaf.reads.clone());
        let stands_aside = matches!(ask.judgement, Judgement::Class | Judgement::Settled);
        let subject = self.subjects.get(id)?;
        let (expression, env) = (subject.expression.clone(), subject.env);
        if leaf.slot.is_some() || is_path(&expression) || !stands_aside {
            let is_absent = self.may_be_absent(id, &ask, stands_aside, marks)?;
            return Ok(is_absent.then_some(id).into_iter().collect());
        }
        let mut absent = Absent::default();
        self.absent_paths(&expression, env, marks, &mut absent)?;
        for key in reads.iter().filter(|key| !absent.covered.contains(*key)) {
            if let Some((owner, property)) = key.as_str().rsplit_once('.') {
                if self.is_undefined(key) {
                    let path = Expr::Member {
                        object: Box::new(self.owner_reached(owner, &reads)?),
                        property: property.to_owned(),
                    };
                    absent.paths.push(self.subject(path, self.outside));
                }
            }
        }
        if self.may_be_absent(id, &ask, false, marks)? {
            absent.paths.push(id);
        }
        Ok(absent.paths)
    }

    fn owner_reached(&mut self, owner: &str, reads: &IndexSet<NodeKey>) -> Result<Expr> {
        let id = ObjectId::named(owner);
        let is_held = self.is_held(&id, &mut reads.clone())?;
        let name = self.runtime.state.name_of(&id).filter(|_| !is_held);
        Ok(match name {
            Some(name) => Expr::Identifier(name.to_owned()),
            None => Expr::ObjectRef(owner.to_owned()),
        })
    }

    pub(super) fn may_stay_unknown(&mut self, leaf: Id<Leaf>, marks: &Marks) -> Result<bool> {
        let leaf = self.leaves.get(leaf)?;
        let (id, ask) = (leaf.subject, leaf.ask.clone());
        let is_exact = match (&ask.test, ask.judgement) {
            (Test::Ask { .. }, _) => return Ok(true),
            (Test::Spoiled(_), _) | (Test::Unknown(_), Judgement::Class) => true,
            (Test::Unknown(_), Judgement::Strict | Judgement::Settled | Judgement::Top) => false,
        };
        if let Some(slot) = &leaf.slot {
            return Ok(!is_exact || !self.is_undefined(&slot.key));
        }
        let expression = self.subjects.get(id)?.expression.clone();
        match &*expression {
            Expr::Identifier(_) => Ok(true),
            Expr::Member { object, .. } if is_path(&expression) => {
                if !is_exact {
                    return Ok(true);
                }
                let receiver = self.part(id, 0, object)?;
                let reads = self.observe(receiver)?.reads.clone();
                Ok(!marks.has_any(&self.movable(&reads)))
            }
            _ => Ok(matches!(ask.test, Test::Unknown(_))),
        }
    }

    pub(super) fn rests_on_absence(&mut self, leaf: Id<Leaf>) -> Result<bool> {
        let leaf = self.leaves.get(leaf)?;
        if leaf.slot.is_some() || !leaf.ask.judgement.is_strict() {
            return Ok(false);
        }
        let is_truthy = matches!(
            &leaf.ask.test,
            Test::Ask {
                check: Check::Truthy,
                ..
            }
        );
        let subject = self.subjects.get(leaf.subject)?;
        let (expression, env) = (subject.expression.clone(), subject.env);
        let Expr::Binary {
            operator: BinaryOp::Equal | BinaryOp::Is,
            left,
            right,
        } = &*expression
        else {
            return Ok(false);
        };
        let ((Expr::Null, operand) | (operand, Expr::Null)) = (&**left, &**right) else {
            return Ok(false);
        };
        Ok(is_truthy && !self.may_compute_null(operand, env)?)
    }

    pub(super) fn may_compute_null(&mut self, expression: &Expr, env: Id<Env>) -> Result<bool> {
        let is_reference = Form::of(expression) == Form::Reference;
        Ok(!is_reference && self.may_be_nullish(expression, env, None)?)
    }

    fn may_be_absent(
        &mut self,
        subject: Id<Subject>,
        ask: &Ask,
        stands_aside: bool,
        marks: &Marks,
    ) -> Result<bool> {
        let Test::Ask { check, known } = &ask.test else {
            return Ok(false);
        };
        if !(*known || stands_aside) || matches!(check, Check::Any(_)) {
            return Ok(false);
        }
        let is_reference = Form::of(&self.subjects.get(subject)?.expression) == Form::Reference;
        let passes = self.passes(check, &Value::Undefined)?
            || !is_reference && self.passes(check, &Value::Null)?;
        if !passes {
            return Ok(false);
        }
        let seen = self.observe(subject)?;
        if seen.value().is_none_or(Value::is_undefined) {
            return Ok(true);
        }
        let asked = self.subjects.get(subject)?;
        let (expression, env) = (asked.expression.clone(), asked.env);
        let Expr::Member { object, property } = &*expression else {
            return self.may_be_nullish(&expression, env, Some(marks));
        };
        if property == SNAPSHOT {
            return Ok(false);
        }
        let receiver = self.part(subject, 0, object)?;
        let reads = self.observe(receiver)?.reads.clone();
        Ok(marks.has_any(&self.movable(&reads)))
    }

    pub(super) fn has_absent_path(
        &mut self,
        expression: &Expr,
        env: Id<Env>,
        marks: &Marks,
    ) -> Result<bool> {
        let mut absent = Absent::default();
        self.absent_paths(expression, env, marks, &mut absent)?;
        Ok(!absent.paths.is_empty())
    }

    fn absent_paths(
        &mut self,
        expression: &Expr,
        env: Id<Env>,
        marks: &Marks,
        absent: &mut Absent,
    ) -> Result<()> {
        self.deeper(|query| match expression {
            Expr::Member { object, .. } if is_path(expression) => {
                let receiver =
                    query.observing(env, |runtime, scope| runtime.evaluate(object, scope))?;
                let is_moved = marks.has_any(&query.movable(&receiver.reads));
                let path = query.subject(expression.clone(), env);
                let seen = query.observe(path)?;
                absent.covered.extend(seen.reads.iter().cloned());
                if is_moved || seen.value().is_some_and(Value::is_undefined) {
                    absent.paths.push(path);
                    return Ok(());
                }
                query.absent_paths(object, env, marks, absent)
            }
            Expr::Call { callee, arguments } => {
                match &**callee {
                    Expr::Member { object, .. } => {
                        query.absent_paths(object, env, marks, absent)?;
                    }
                    other => query.absent_paths(other, env, marks, absent)?,
                }
                arguments
                    .iter()
                    .try_for_each(|argument| query.absent_paths(argument, env, marks, absent))
            }
            Expr::Quantified { collection, .. }
            | Expr::Counted { collection, .. }
            | Expr::Consecutive { collection, .. } => {
                query.absent_paths(collection, env, marks, absent)
            }
            Expr::Plural { groups, .. } => groups
                .iter()
                .try_for_each(|group| query.absent_paths(&group.collection, env, marks, absent)),
            Expr::Elements { clauses, .. } => clauses
                .iter()
                .take(1)
                .try_for_each(|clause| query.absent_paths(&clause.collection, env, marks, absent)),
            Expr::Function(_) | Expr::Destructured { .. } => Ok(()),
            other => {
                let mut children = Vec::new();
                visit_children(other, &mut |child| children.push(child));
                children
                    .into_iter()
                    .try_for_each(|child| query.absent_paths(child, env, marks, absent))
            }
        })
    }

    pub(super) fn is_undefined(&self, key: &NodeKey) -> bool {
        let slot = Slot::at(key);
        self.current(&slot).is_none_or(Value::is_undefined)
    }
}

fn is_path(expression: &Expr) -> bool {
    matches!(expression, Expr::Member { property, .. } if property != SNAPSHOT)
}

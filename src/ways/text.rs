use std::mem;
use std::sync::Arc;

use super::Query;
use super::arena::Id;
use super::children::visit_children_mut;
use super::condition::{Condition, is_at_odds, known};
use super::env::Env;
use super::formula::Leaf;
use super::free::Body;
use super::holder::objects_in;
use super::observe::Subject;
use super::region::Marks;
use super::test::{Absence, Check, Test};
use crate::error::Result;
use crate::expression::visit_children;
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::{Expr, ForClause, Function, FunctionBody, UnaryOp};
use crate::value::{ObjectId, Value};

pub(super) const MAX_SEGMENTS: usize = 64;

#[derive(Debug)]
pub(super) struct Names<'m> {
    pub marks: &'m Marks,
    pub naming: Vec<ObjectId>,
    pub is_lost: bool,
    binders: Vec<String>,
}

impl<'m> Names<'m> {
    fn under(marks: &'m Marks) -> Self {
        Names {
            marks,
            naming: Vec::new(),
            is_lost: false,
            binders: Vec::new(),
        }
    }

    fn binds(&self, name: &str) -> bool {
        self.binders.iter().any(|binder| binder == name)
    }

    fn bind_in(&self, expression: &Expr) -> bool {
        let mut pending = vec![expression];
        while let Some(part) = pending.pop() {
            match part {
                Expr::Identifier(name) if self.binds(name) => return true,
                other => visit_children(other, &mut |child| pending.push(child)),
            }
        }
        false
    }
}

impl Query<'_> {
    pub(super) fn conditions_of(
        &mut self,
        leaf: Id<Leaf>,
        marks: &Marks,
    ) -> Result<Option<Vec<Condition>>> {
        if !self.may_stay_unknown(leaf, marks)? || self.rests_on_absence(leaf)? {
            return Ok(None);
        }
        let mut names = Names::under(marks);
        let conditions = self.named_conditions(leaf, &mut names)?;
        Ok(conditions.filter(|_| !names.is_lost))
    }

    fn named_conditions(
        &mut self,
        leaf: Id<Leaf>,
        names: &mut Names<'_>,
    ) -> Result<Option<Vec<Condition>>> {
        let absent = self.must_be_known(leaf, names.marks)?;
        let leaf = self.leaves.get(leaf)?;
        let (subject, ask, holds) = (leaf.subject, leaf.ask.clone(), leaf.holds);
        let is_slot = leaf.slot.is_some();
        let is_absent = match leaf.slot.clone() {
            Some(slot) => self.current(&slot).is_none_or(Value::is_undefined),
            None => false,
        };
        let is_defined = is_slot && !is_absent;
        let mut conditions = Vec::with_capacity(absent.len() + 1);
        for path in absent {
            let path = self.closed_subject(path, names)?;
            conditions.push(Condition::new(&path, known())?);
        }
        let expression = self.closed_subject(subject, names)?;
        if !holds && is_at_odds(&expression, &ask.test) && self.effects_in(&expression).is_none() {
            return Ok(None);
        }
        if let Some((whole, outcome)) = self.outcome_of(subject, &ask)? {
            let whole = self.closed_subject(whole, names)?;
            let outcome = self.closed_check((*outcome).clone(), names)?;
            conditions.push(Condition::to_read(expression, &whole, outcome)?);
            return Ok(Some(conditions));
        }
        let test = match ask.test {
            Test::Unknown(_) | Test::Spoiled(_) => Test::Unknown(Absence::Asked),
            Test::Ask {
                check: Check::Any(onward),
                known,
            } => Test::Ask {
                check: Check::Any(onward),
                known: known || !is_absent,
            },
            Test::Ask { check, .. } => Test::Ask {
                check: self.closed_check(check, names)?,
                known: false,
            },
        };
        conditions.push(Condition {
            is_defined,
            ..Condition::new(&expression, test)?
        });
        Ok(Some(conditions))
    }

    pub(super) fn closed_subject(
        &mut self,
        id: Id<Subject>,
        names: &mut Names<'_>,
    ) -> Result<Expr> {
        let subject = self.subjects.get(id)?;
        let mut expression = (*subject.expression).clone();
        let env = subject.env;
        self.close(&mut expression, env, names)?;
        Ok(expression)
    }

    fn closed_check(&mut self, check: Check, names: &mut Names<'_>) -> Result<Check> {
        let Check::Compare(mut comparison) = check else {
            return Ok(check);
        };
        let constant = &mut comparison.constant;
        if !objects_in(&constant.value).is_empty() {
            let mut expression = (*constant.expression).clone();
            self.close(&mut expression, self.outside, names)?;
            constant.expression = Arc::new(expression);
        }
        Ok(Check::Compare(comparison))
    }

    fn close(&mut self, expression: &mut Expr, env: Id<Env>, names: &mut Names<'_>) -> Result<()> {
        self.deeper(|query| query.close_inner(expression, env, names))
    }

    fn close_inner(
        &mut self,
        expression: &mut Expr,
        env: Id<Env>,
        names: &mut Names<'_>,
    ) -> Result<()> {
        match expression {
            Expr::Identifier(name) => {
                if let Some(replacement) = self.bound_name(name, env, names)? {
                    *expression = replacement;
                }
                Ok(())
            }
            Expr::Unary {
                operator: UnaryOp::Word,
                operand,
            } => {
                if let Some(replacement) = self.word(operand, env, names)? {
                    *expression = replacement;
                }
                Ok(())
            }
            Expr::This | Expr::ClassRef(_) => {
                let scope = &self.envs.get(env)?.scope;
                let instance = match expression {
                    Expr::This => scope.this().or_else(|| scope.instance()).cloned(),
                    _ => scope.instance().cloned(),
                };
                if let Some(id) = instance {
                    *expression = self.object_named(&id, names)?;
                }
                Ok(())
            }
            Expr::ObjectRef(id) => {
                let id = ObjectId::named(id.as_str());
                *expression = self.object_named(&id, names)?;
                Ok(())
            }
            Expr::Member { object, property } => {
                if property != SNAPSHOT {
                    if let Some(name) = self.reached_name(object, env, names)? {
                        **object = name;
                        return Ok(());
                    }
                }
                self.close(object, env, names)
            }
            Expr::Assign { target, value } if matches!(**target, Expr::Identifier(_)) => {
                self.close(value, env, names)
            }
            Expr::Function(function) => self.close_function(function, env, names),
            Expr::Quantified { .. }
            | Expr::Counted { .. }
            | Expr::Consecutive { .. }
            | Expr::Plural { .. }
            | Expr::Elements { .. } => self.close_bound(expression, env, names),
            other => visit_children_mut(other, &mut |child| self.close(child, env, names)),
        }
    }

    fn bound_name(
        &mut self,
        name: &str,
        env: Id<Env>,
        names: &mut Names<'_>,
    ) -> Result<Option<Expr>> {
        if names.binds(name) {
            return Ok(None);
        }
        let Some(value) = self.envs.get(env)?.scope.retrieve(name).cloned() else {
            return Ok(None);
        };
        if let Some(local) = self.local_named(name, &value, names.marks)? {
            return Ok(Some(local));
        }
        self.value_named(&value, names).map(Some)
    }

    fn word(
        &mut self,
        operand: &Expr,
        env: Id<Env>,
        names: &mut Names<'_>,
    ) -> Result<Option<Expr>> {
        let Expr::Identifier(word) = operand else {
            return Ok(None);
        };
        if names.binds(word) {
            return Ok(Some(operand.clone()));
        }
        if let Some(bound) = self.bound_name(word, env, names)? {
            return Ok(Some(bound));
        }
        let read = self.observing(env, |runtime, scope| Ok(runtime.bound_word(word, scope)))?;
        Ok(Some(match read.outcome? {
            Some(_) => operand.clone(),
            None => Expr::String(word.clone()),
        }))
    }

    fn close_function(
        &mut self,
        function: &mut Arc<Function>,
        env: Id<Env>,
        names: &mut Names<'_>,
    ) -> Result<()> {
        let mut closed = (**function).clone();
        let parameters = closed.parameters.iter_mut();
        let mut own: Vec<&mut String> = parameters.map(|parameter| &mut parameter.name).collect();
        let FunctionBody::Expression(expression) = &mut closed.body else {
            return Ok(());
        };
        let body = match &mut **expression {
            Expr::Destructured { patterns, body } => {
                own.extend(patterns.iter_mut().flat_map(|pattern| &mut pattern.names));
                let FunctionBody::Expression(inner) = &mut **body else {
                    return Ok(());
                };
                &mut **inner
            }
            plain => plain,
        };
        let inside = self.function_env(env)?;
        let outer = mem::take(&mut names.binders);
        let result = self.close_under(own, Body::of(body), inside, names);
        names.binders = outer;
        result?;
        *function = Arc::new(closed);
        Ok(())
    }

    fn close_under(
        &mut self,
        mut own: Vec<&mut String>,
        mut body: Body<'_>,
        env: Id<Env>,
        names: &mut Names<'_>,
    ) -> Result<()> {
        self.hold_locals()?;
        let bound = names.binders.len();
        names
            .binders
            .extend(own.iter().map(|name| (**name).clone()));
        let mut aside = Vec::with_capacity(own.len());
        for (position, name) in own.iter_mut().enumerate() {
            let known = (**name).clone();
            if self.is_taken(&known) {
                let instead = self.unused_name(&known, &body, names);
                body.rename(&known, &instead)?;
                if let Some(binder) = names.binders.get_mut(bound + position) {
                    binder.clone_from(&instead);
                }
                **name = instead;
            }
            aside.push(known);
        }
        let result = self.deeper(|query| query.close_body(body.again(), env, names));
        names.binders.truncate(bound);
        result?;
        for (name, known) in own.into_iter().zip(aside) {
            if *name != known && !body.mentions(&known)? {
                body.rename(name, &known)?;
                *name = known;
            }
        }
        Ok(())
    }

    pub(super) fn is_taken(&self, name: &str) -> bool {
        let state = &self.runtime.state;
        self.holders.names.contains(name)
            || state.has_variable(name)
            || state.has_class(name)
            || state.has_function(name)
            || self.is_called(name)
    }

    fn unused_name(&self, name: &str, body: &Body<'_>, names: &Names<'_>) -> String {
        let text = body.text();
        let is_unused = |other: &String| {
            !self.is_taken(other) && !names.binds(other) && !text.contains(other.as_str())
        };
        let stem = name.trim_end_matches(|end: char| end.is_ascii_digit());
        let mut others = (2..=usize::MAX).map(|number| format!("{stem}{number}"));
        others.find(is_unused).unwrap_or_else(|| name.to_owned())
    }

    fn close_body(&mut self, body: Body<'_>, env: Id<Env>, names: &mut Names<'_>) -> Result<()> {
        let Body {
            filters,
            clauses,
            groups,
            condition,
        } = body;
        for filter in filters {
            self.close(filter, env, names)?;
        }
        if let Some((clause, clauses)) = clauses.split_first_mut() {
            self.close(&mut clause.collection, env, names)?;
            let ForClause {
                binder, conditions, ..
            } = clause;
            let later = Body {
                filters: conditions,
                clauses,
                groups,
                condition,
            };
            return self.close_under(vec![binder], later, env, names);
        }
        let Some((group, groups)) = groups.split_first_mut() else {
            return self.close(condition, env, names);
        };
        self.close(&mut group.collection, env, names)?;
        let later = Body::grouped(groups, condition);
        self.close_under(vec![&mut group.binder], later, env, names)
    }

    fn close_bound(
        &mut self,
        expression: &mut Expr,
        env: Id<Env>,
        names: &mut Names<'_>,
    ) -> Result<()> {
        match expression {
            Expr::Quantified {
                binder,
                collection,
                condition,
                ..
            } => {
                self.close(collection, env, names)?;
                self.close_under(vec![binder], Body::of(condition), env, names)
            }
            Expr::Counted {
                count,
                binder,
                collection,
                condition,
                ..
            } => {
                self.close(count, env, names)?;
                self.close(collection, env, names)?;
                self.close_under(vec![binder], Body::of(condition), env, names)
            }
            Expr::Consecutive {
                binders,
                collection,
                condition,
                ..
            } => {
                self.close(collection, env, names)?;
                let binders = binders.iter_mut().collect();
                self.close_under(binders, Body::of(condition), env, names)
            }
            Expr::Plural { groups, condition } => {
                self.close_body(Body::grouped(groups, condition), env, names)
            }
            Expr::Elements { element, clauses } => {
                self.close_body(Body::drawn(clauses, element), env, names)
            }
            _ => Ok(()),
        }
    }

    fn reached_name(
        &mut self,
        object: &Expr,
        env: Id<Env>,
        names: &mut Names<'_>,
    ) -> Result<Option<Expr>> {
        if names.bind_in(object) {
            return Ok(None);
        }
        let mut seen = self.observing(env, |runtime, scope| runtime.evaluate(object, scope))?;
        seen.reads.extend(self.contents_in(object, env)?);
        if names.marks.has_any(&self.movable(&seen.reads)) {
            return Ok(None);
        }
        Ok(match seen.object() {
            Some(id) => self.own_name(id, names.marks),
            None => None,
        })
    }
}

use std::convert::Infallible;
use std::iter;
use std::ops::ControlFlow;

use super::array::ListSource;
use super::{Expr, Noun};
use crate::error::{Error, Result};
use crate::graph::ShapeKey;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

pub(crate) const JOIN: &str = "join";

const SOURCELESS: &str = "A generator draws from at least one source";

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub struct ForClause {
    pub binder: String,
    pub collection: Expr,
    pub conditions: Vec<Expr>,
}

impl ForClause {
    #[must_use]
    pub(crate) fn new(binder: String, collection: Expr, conditions: Vec<Expr>) -> Self {
        ForClause {
            binder,
            collection,
            conditions,
        }
    }

    pub(crate) fn parts(&self) -> impl Iterator<Item = &Expr> {
        iter::once(&self.collection).chain(&self.conditions)
    }

    pub(crate) fn parts_mut(&mut self) -> impl Iterator<Item = &mut Expr> {
        iter::once(&mut self.collection).chain(&mut self.conditions)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fold {
    Any,
    All,
    Query(Noun),
}

impl Fold {
    #[must_use]
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "any" => Some(Fold::Any),
            "all" => Some(Fold::All),
            "sum" => Some(Fold::Query(Noun::Sum)),
            "min" => Some(Fold::Query(Noun::Min)),
            "max" => Some(Fold::Query(Noun::Max)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Folded<'a> {
    fold: Fold,
    name: &'a str,
    element: &'a Expr,
    clauses: &'a [ForClause],
}

impl<'a> Folded<'a> {
    #[must_use]
    pub(crate) fn of(expression: &'a Expr) -> Option<Self> {
        let Expr::Call { callee, arguments } = expression else {
            return None;
        };
        let Expr::Identifier(name) = callee.as_ref() else {
            return None;
        };
        Folded::named(name, arguments)
    }

    fn named(name: &'a str, arguments: &'a [Expr]) -> Option<Self> {
        let [Expr::Elements { element, clauses }] = arguments else {
            return None;
        };
        Fold::from_name(name).map(|fold| Folded {
            fold,
            name,
            element,
            clauses,
        })
    }
}

fn is_callable(value: &Value) -> bool {
    matches!(value, Value::Function(_))
}

impl Runtime {
    pub(crate) fn call_fold(
        &mut self,
        name: &str,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Option<Value>> {
        let Some(folded) =
            Folded::named(name, arguments).and_then(|folded| self.read_fold(folded, scope))
        else {
            return Ok(None);
        };
        self.fold(folded, scope).map(Some)
    }

    pub(crate) fn method_arguments(
        &mut self,
        arguments: &[Expr],
        scope: &mut Scope,
    ) -> Result<Option<Vec<Value>>> {
        let [Expr::Elements { element, clauses }] = arguments else {
            return self.evaluate_all(arguments, scope).map(Some);
        };
        let listed = self.listed_elements(element, clauses, scope)?;
        Ok(listed.map(|items| vec![Value::List(items)]))
    }

    pub(crate) fn universal<'a>(
        &mut self,
        proposition: &'a Expr,
        scope: &Scope,
    ) -> Option<(&'a Expr, &'a [ForClause])> {
        let folded = Folded::of(proposition).filter(|folded| folded.fold == Fold::All)?;
        self.read_fold(folded, scope)
            .map(|folded| (folded.element, folded.clauses))
    }

    fn read_fold<'a>(&mut self, folded: Folded<'a>, scope: &Scope) -> Option<Folded<'a>> {
        if let Some(local) = scope.retrieve(folded.name) {
            return (!is_callable(local)).then_some(folded);
        }
        if self.defines_callable(folded.name) {
            return None;
        }
        self.track_shape(&ShapeKey::definition(folded.name));
        Some(folded)
    }

    pub(crate) fn defines_callable(&self, name: &str) -> bool {
        self.state.has_function(name)
            || self.state.has_class(name)
            || self.state.variable(name).is_some_and(is_callable)
    }

    fn fold(&mut self, folded: Folded<'_>, scope: &mut Scope) -> Result<Value> {
        let Folded {
            fold,
            element,
            clauses,
            ..
        } = folded;
        let decisive = match fold {
            Fold::Any => true,
            Fold::All => false,
            Fold::Query(noun) => return self.query_elements(noun, element, clauses, scope),
        };
        let drawn = self.draw_elements(clauses, scope, |runtime, scope| {
            let holds = runtime.evaluate(element, scope)?.truthy();
            Ok(if holds == decisive {
                ControlFlow::Break(holds)
            } else {
                ControlFlow::Continue(())
            })
        })?;
        Ok(match drawn {
            Some(ControlFlow::Break(decided)) => Value::Bool(decided),
            Some(ControlFlow::Continue(())) => Value::Bool(!decisive),
            None => Value::Undefined,
        })
    }

    fn query_elements(
        &mut self,
        noun: Noun,
        element: &Expr,
        clauses: &[ForClause],
        scope: &mut Scope,
    ) -> Result<Value> {
        let Some(items) = self.listed_elements(element, clauses, scope)? else {
            return Ok(Value::Undefined);
        };
        let query = noun.as_str();
        self.list_query(items, query, &[], query, ListSource::List)
    }

    pub(crate) fn evaluate_elements(
        &mut self,
        element: &Expr,
        clauses: &[ForClause],
        scope: &mut Scope,
    ) -> Result<Value> {
        let listed = self.listed_elements(element, clauses, scope)?;
        Ok(listed.map_or(Value::Undefined, Value::List))
    }

    fn listed_elements(
        &mut self,
        element: &Expr,
        clauses: &[ForClause],
        scope: &mut Scope,
    ) -> Result<Option<Vec<Value>>> {
        let mut items = Vec::new();
        let drawn = self.draw_elements::<Infallible>(clauses, scope, |runtime, scope| {
            items.push(runtime.evaluate(element, scope)?);
            Ok(ControlFlow::Continue(()))
        })?;
        Ok(drawn.map(|_| items))
    }

    pub(crate) fn draw_elements<T>(
        &mut self,
        clauses: &[ForClause],
        scope: &mut Scope,
        visit: impl FnMut(&mut Self, &mut Scope) -> Result<ControlFlow<T>>,
    ) -> Result<Option<ControlFlow<T>>> {
        let Some(first) = clauses.first() else {
            return Err(Error::type_error(SOURCELESS));
        };
        let Some(members) = self.members(&first.collection, scope)? else {
            return Ok(None);
        };
        let depth = scope.depth();
        let drawn = self.draw_members(clauses, members, scope, visit);
        scope.truncate(depth);
        drawn.map(Some)
    }

    fn draw_members<T>(
        &mut self,
        clauses: &[ForClause],
        members: Vec<Value>,
        scope: &mut Scope,
        mut visit: impl FnMut(&mut Self, &mut Scope) -> Result<ControlFlow<T>>,
    ) -> Result<ControlFlow<T>> {
        let depth = scope.depth();
        let mut levels = vec![members.into_iter()];
        while let Some(level) = levels.len().checked_sub(1) {
            debug_assert!(levels.len() <= clauses.len());
            debug_assert!(scope.depth() <= depth + levels.len());
            scope.truncate(depth + level);
            let next = levels.last_mut().and_then(Iterator::next);
            let (Some(clause), Some(member)) = (clauses.get(level), next) else {
                levels.pop();
                continue;
            };
            self.bind_member(&clause.binder, member, scope)?;
            if !self.conditions_hold(&clause.conditions, scope)? {
                continue;
            }
            match clauses.get(level + 1) {
                Some(later) => {
                    if let Some(found) = self.members(&later.collection, scope)? {
                        levels.push(found.into_iter());
                    }
                }
                None => {
                    if let ControlFlow::Break(found) = visit(self, scope)? {
                        return Ok(ControlFlow::Break(found));
                    }
                }
            }
        }
        Ok(ControlFlow::Continue(()))
    }

    fn conditions_hold(&mut self, conditions: &[Expr], scope: &mut Scope) -> Result<bool> {
        for condition in conditions {
            if !self.evaluate(condition, scope)?.truthy() {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

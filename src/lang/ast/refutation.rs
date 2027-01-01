use std::ops::ControlFlow;

use crate::error::Result;
use crate::lang::ast::{Expr, ForClause, LogicalOp, Quantifier, UnaryOp};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

#[derive(Debug)]
pub(crate) enum Decision {
    Value(Value),
    Refuted(Vec<Binding>),
}

#[derive(Debug)]
pub(crate) struct Binding {
    binder: String,
    member: Value,
}

#[derive(Clone, Copy, Debug)]
enum Link {
    Every,
    No,
}

impl Link {
    fn refuted_by(self, holds: bool) -> bool {
        match self {
            Link::Every => !holds,
            Link::No => holds,
        }
    }
}

impl Decision {
    fn holds(&self) -> bool {
        match self {
            Decision::Value(value) => value.truthy(),
            Decision::Refuted(_) => false,
        }
    }

    fn into_bindings(self) -> Vec<Binding> {
        match self {
            Decision::Value(_) => Vec::new(),
            Decision::Refuted(bindings) => bindings,
        }
    }
}

impl Binding {
    pub(crate) fn binder(&self) -> &str {
        &self.binder
    }

    pub(crate) fn member(&self) -> &Value {
        &self.member
    }
}

fn drawn_bindings(clauses: &[ForClause], scope: &Scope) -> Vec<Binding> {
    let mut bindings: Vec<Binding> = Vec::with_capacity(clauses.len());
    for clause in clauses {
        let repeated = bindings
            .iter()
            .any(|binding| binding.binder == clause.binder);
        if repeated {
            continue;
        }
        if let Some(member) = scope.retrieve(&clause.binder) {
            bindings.push(Binding {
                binder: clause.binder.clone(),
                member: member.clone(),
            });
        }
    }
    bindings
}

impl Runtime {
    pub(crate) fn decide(&mut self, proposition: &Expr, scope: &mut Scope) -> Result<Decision> {
        let Expr::Quantified {
            quantifier,
            binder,
            collection,
            condition,
        } = proposition
        else {
            return self.decide_fold(proposition, scope);
        };
        let link = match quantifier {
            Quantifier::All => Link::Every,
            Quantifier::None => Link::No,
            Quantifier::Any
            | Quantifier::The
            | Quantifier::Most
            | Quantifier::Distinct
            | Quantifier::Equal
            | Quantifier::First
            | Quantifier::Last
            | Quantifier::Count
            | Quantifier::One => return self.evaluate(proposition, scope).map(Decision::Value),
        };
        let depth = self.enter_depth()?;
        let decided = self.decide_link(link, binder, collection, condition, scope);
        self.leave_depth(depth);
        decided
    }

    fn decide_fold(&mut self, proposition: &Expr, scope: &mut Scope) -> Result<Decision> {
        let Some((element, clauses)) = self.universal(proposition, scope) else {
            return self.evaluate(proposition, scope).map(Decision::Value);
        };
        let depth = self.enter_depth()?;
        let decided = self.decide_elements(element, clauses, scope);
        self.leave_depth(depth);
        decided
    }

    fn decide_elements(
        &mut self,
        element: &Expr,
        clauses: &[ForClause],
        scope: &mut Scope,
    ) -> Result<Decision> {
        let drawn = self.draw_elements(clauses, scope, |runtime, scope| {
            let decided = runtime.decide_condition(element, scope)?;
            if decided.holds() {
                return Ok(ControlFlow::Continue(()));
            }
            let mut bindings = drawn_bindings(clauses, scope);
            bindings.extend(decided.into_bindings());
            Ok(ControlFlow::Break(bindings))
        })?;
        Ok(match drawn {
            None => Decision::Value(Value::Undefined),
            Some(ControlFlow::Continue(())) => Decision::Value(Value::Bool(true)),
            Some(ControlFlow::Break(bindings)) => Decision::Refuted(bindings),
        })
    }

    fn decide_link(
        &mut self,
        link: Link,
        binder: &str,
        collection: &Expr,
        condition: &Expr,
        scope: &mut Scope,
    ) -> Result<Decision> {
        let Some(members) = self.members(collection, scope)? else {
            return Ok(Decision::Value(Value::Undefined));
        };
        for member in members {
            let drawn = member.clone();
            self.bind_member(binder, member, scope)?;
            let decided = match link {
                Link::Every => self.decide_condition(condition, scope),
                Link::No => self.evaluate(condition, scope).map(Decision::Value),
            };
            scope.pop();
            let decided = decided?;
            if link.refuted_by(decided.holds()) {
                let mut bindings = vec![Binding {
                    binder: binder.to_string(),
                    member: drawn,
                }];
                bindings.extend(decided.into_bindings());
                return Ok(Decision::Refuted(bindings));
            }
        }
        Ok(Decision::Value(Value::Bool(true)))
    }

    fn decide_condition(&mut self, condition: &Expr, scope: &mut Scope) -> Result<Decision> {
        match condition {
            Expr::Logical {
                operator: LogicalOp::Or,
                left,
                right,
            } if matches!(
                left.as_ref(),
                Expr::Unary {
                    operator: UnaryOp::Not,
                    ..
                }
            ) =>
            {
                let depth = self.enter_depth()?;
                let decided = self.decide_guarded(left, right, scope);
                self.leave_depth(depth);
                decided
            }
            _ => self.decide(condition, scope),
        }
    }

    fn decide_guarded(
        &mut self,
        skip: &Expr,
        condition: &Expr,
        scope: &mut Scope,
    ) -> Result<Decision> {
        let skipped = self.evaluate(skip, scope)?;
        if skipped.truthy() {
            return Ok(Decision::Value(skipped));
        }
        self.decide(condition, scope)
    }
}

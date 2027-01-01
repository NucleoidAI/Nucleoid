use std::slice;

use super::children::visit_children_mut;
use crate::error::Result;
use crate::lang::ast::{BinderGroup, Expr, ForClause};

#[derive(Debug)]
pub(super) struct Body<'b> {
    pub filters: &'b mut [Expr],
    pub clauses: &'b mut [ForClause],
    pub groups: &'b mut [BinderGroup],
    pub condition: &'b mut Expr,
}

impl<'b> Body<'b> {
    #[must_use]
    pub(super) fn of(condition: &'b mut Expr) -> Self {
        Body {
            filters: &mut [],
            clauses: &mut [],
            groups: &mut [],
            condition,
        }
    }

    #[must_use]
    pub(super) fn grouped(groups: &'b mut [BinderGroup], condition: &'b mut Expr) -> Self {
        Body {
            groups,
            ..Body::of(condition)
        }
    }

    #[must_use]
    pub(super) fn drawn(clauses: &'b mut [ForClause], element: &'b mut Expr) -> Self {
        Body {
            clauses,
            ..Body::of(element)
        }
    }

    #[must_use]
    pub(super) fn again(&mut self) -> Body<'_> {
        Body {
            filters: &mut *self.filters,
            clauses: &mut *self.clauses,
            groups: &mut *self.groups,
            condition: &mut *self.condition,
        }
    }

    pub(super) fn rename(&mut self, name: &str, instead: &str) -> Result<()> {
        let mut renamed = |known: &mut String| instead.clone_into(known);
        self.again().visit(name, &mut renamed)
    }

    pub(super) fn mentions(&mut self, name: &str) -> Result<bool> {
        let mut is_mentioned = false;
        let mut noted = |_: &mut String| is_mentioned = true;
        self.again().visit(name, &mut noted)?;
        Ok(is_mentioned)
    }

    fn visit(self, name: &str, visit: &mut impl FnMut(&mut String)) -> Result<()> {
        for filter in self.filters {
            visit_free(filter, name, visit)?;
        }
        for clause in self.clauses {
            visit_free(&mut clause.collection, name, visit)?;
            if clause.binder == name {
                return Ok(());
            }
            for condition in &mut clause.conditions {
                visit_free(condition, name, visit)?;
            }
        }
        for group in self.groups {
            visit_free(&mut group.collection, name, visit)?;
            if group.binder == name {
                return Ok(());
            }
        }
        visit_free(self.condition, name, visit)
    }

    #[must_use]
    pub(super) fn text(&self) -> String {
        let mut text = self.condition.to_string();
        for filter in &*self.filters {
            text.push_str(&filter.to_string());
        }
        for clause in &*self.clauses {
            text.push_str(&clause.binder);
            for part in clause.parts() {
                text.push_str(&part.to_string());
            }
        }
        for group in &*self.groups {
            text.push_str(&group.binder);
            text.push_str(&group.collection.to_string());
        }
        text
    }
}

fn visit_under(
    binders: &[String],
    condition: &mut Expr,
    name: &str,
    visit: &mut impl FnMut(&mut String),
) -> Result<()> {
    if binders.iter().any(|binder| binder == name) {
        return Ok(());
    }
    visit_free(condition, name, visit)
}

fn visit_free(
    expression: &mut Expr,
    name: &str,
    visit: &mut impl FnMut(&mut String),
) -> Result<()> {
    match expression {
        Expr::Identifier(known) => {
            if known == name {
                visit(known);
            }
            Ok(())
        }
        Expr::Call { callee, arguments } => {
            visit_free(callee, name, visit)?;
            for argument in arguments {
                let argument = match argument {
                    Expr::Assign { target, value } if matches!(**target, Expr::Identifier(_)) => {
                        value
                    }
                    positional => positional,
                };
                visit_free(argument, name, visit)?;
            }
            Ok(())
        }
        Expr::Quantified {
            binder,
            collection,
            condition,
            ..
        } => {
            visit_free(collection, name, visit)?;
            visit_under(slice::from_ref(binder), condition, name, visit)
        }
        Expr::Counted {
            count,
            binder,
            collection,
            condition,
            ..
        } => {
            visit_free(count, name, visit)?;
            visit_free(collection, name, visit)?;
            visit_under(slice::from_ref(binder), condition, name, visit)
        }
        Expr::Consecutive {
            binders,
            collection,
            condition,
            ..
        } => {
            visit_free(collection, name, visit)?;
            visit_under(binders, condition, name, visit)
        }
        Expr::Plural { groups, condition } => Body::grouped(groups, condition).visit(name, visit),
        Expr::Elements { element, clauses } => Body::drawn(clauses, element).visit(name, visit),
        other => visit_children_mut(other, &mut |child| visit_free(child, name, visit)),
    }
}

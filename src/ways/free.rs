use std::slice;

use super::children::visit_children_mut;
use crate::error::Result;
use crate::lang::ast::{BinderGroup, Expr};

#[derive(Debug)]
pub(super) struct Body<'b> {
    pub groups: &'b mut [BinderGroup],
    pub condition: &'b mut Expr,
}

impl<'b> Body<'b> {
    #[must_use]
    pub(super) fn of(condition: &'b mut Expr) -> Self {
        Body {
            groups: &mut [],
            condition,
        }
    }

    #[must_use]
    pub(super) fn again(&mut self) -> Body<'_> {
        Body {
            groups: &mut *self.groups,
            condition: &mut *self.condition,
        }
    }

    pub(super) fn rename(&mut self, name: &str, instead: &str) -> Result<()> {
        let mut renamed = |known: &mut String| instead.clone_into(known);
        visit_groups(self.groups, self.condition, name, &mut renamed)
    }

    pub(super) fn mentions(&mut self, name: &str) -> Result<bool> {
        let mut is_mentioned = false;
        let mut noted = |_: &mut String| is_mentioned = true;
        visit_groups(self.groups, self.condition, name, &mut noted)?;
        Ok(is_mentioned)
    }

    #[must_use]
    pub(super) fn text(&self) -> String {
        let mut text = self.condition.to_string();
        for group in &*self.groups {
            text.push_str(&group.binder);
            text.push_str(&group.collection.to_string());
        }
        text
    }
}

fn visit_groups(
    groups: &mut [BinderGroup],
    condition: &mut Expr,
    name: &str,
    visit: &mut impl FnMut(&mut String),
) -> Result<()> {
    for group in groups {
        visit_free(&mut group.collection, name, visit)?;
        if group.binder == name {
            return Ok(());
        }
    }
    visit_free(condition, name, visit)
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
        Expr::Plural { groups, condition } => visit_groups(groups, condition, name, visit),
        other => visit_children_mut(other, &mut |child| visit_free(child, name, visit)),
    }
}

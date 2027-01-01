//! Expression statements and the `.value` freezing performed before storing
//! declarations. Variable, property and conditional nodes use `Runtime::freeze`
//! to preserve snapshots.

use crate::error::{Error, Result};
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::reason::{self, Link};
use crate::lang::ast::{
    Axis, BinderGroup, Expr, ForClause, ObjectEntry, Stmt, TemplatePart, literal,
};
use crate::nuc::Outcome;
use crate::reasoning::Stage;
use crate::runtime::{MAX_DEPTH, Runtime};
use crate::scope::Scope;

#[derive(Debug, Clone)]
pub struct Expression {
    pub tokens: Expr,
}

impl Expression {
    #[must_use]
    pub fn new(tokens: Expr) -> Self {
        Expression { tokens }
    }

    pub fn run(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let value = runtime.evaluate(&self.tokens, scope)?;
        Ok(Outcome::value(value))
    }
}

impl Runtime {
    /// Replaces every `x.value` read with the value it has right now, so the
    /// stored declaration keeps that value instead of following `x` later.
    pub(crate) fn freeze(&mut self, expression: &Expr, scope: &mut Scope) -> Result<Expr> {
        self.depth += 1;

        if self.depth > MAX_DEPTH {
            self.depth -= 1;
            return Err(Error::type_error("Maximum expression depth exceeded"));
        }

        let depth = self.depth;
        let result = self.freeze_inner(expression, scope);
        debug_assert_eq!(self.depth, depth);
        self.depth -= 1;
        result
    }

    fn freeze_inner(&mut self, expression: &Expr, scope: &mut Scope) -> Result<Expr> {
        match expression {
            Expr::Member { .. }
            | Expr::Transitive { .. }
            | Expr::TransitiveGroup { .. }
            | Expr::Version { .. }
            | Expr::Index { .. }
            | Expr::Slice { .. }
            | Expr::SteppedSlice { .. }
            | Expr::Subscript { .. } => self.freeze_access(expression, scope),
            Expr::Binary { .. }
            | Expr::Logical { .. }
            | Expr::Conditional { .. }
            | Expr::Quantified { .. }
            | Expr::Counted { .. }
            | Expr::Unary { .. }
            | Expr::Throw(_) => self.freeze_operator(expression, scope),
            Expr::Call { .. } | Expr::Super(_) | Expr::Of { .. } => {
                self.freeze_call(expression, scope)
            }
            Expr::List(_)
            | Expr::ObjectLiteral(_)
            | Expr::SpreadObject(_)
            | Expr::ConditionalMember { .. }
            | Expr::Template(_)
            | Expr::Interpolated(_) => self.freeze_collection(expression, scope),
            Expr::Pick { object, properties } => self.freeze_pick(object, properties, scope),
            Expr::Plural { groups, condition } => self.freeze_plural(groups, condition, scope),
            Expr::Elements { element, clauses } => self.freeze_elements(element, clauses, scope),
            Expr::Consecutive {
                quantifier,
                binders,
                collection,
                condition,
            } => Ok(Expr::Consecutive {
                quantifier: *quantifier,
                binders: binders.clone(),
                collection: Box::new(self.freeze(collection, scope)?),
                condition: condition.clone(),
            }),
            Expr::Reason { .. }
            | Expr::Depth { .. }
            | Expr::Path { .. }
            | Expr::Combine { .. }
            | Expr::Union { .. }
            | Expr::Xor { .. } => self.freeze_pipeline(expression, scope),
            other => Ok(other.clone()),
        }
    }

    fn freeze_pipeline(&mut self, expression: &Expr, scope: &mut Scope) -> Result<Expr> {
        match expression {
            Expr::Reason {
                stage: Stage::Ways,
                source,
            } => Ok(Expr::Reason {
                stage: Stage::Ways,
                source: Box::new(self.freeze(source, scope)?),
            }),
            Expr::Reason { stage, source } if stage.projection().is_some() => Ok(Expr::Reason {
                stage: *stage,
                source: Box::new(self.freeze_links(source, scope)?),
            }),
            _ => self.freeze_links(expression, scope),
        }
    }

    fn freeze_links(&mut self, expression: &Expr, scope: &mut Scope) -> Result<Expr> {
        let (links, base) = reason::pipeline(expression);
        if !links.iter().copied().any(Link::freezes_argument) {
            return Ok(expression.clone());
        }
        let mut frozen = base.clone();
        for link in links.into_iter().rev() {
            frozen = match link {
                Link::Stage(stage) => Expr::Reason {
                    stage,
                    source: Box::new(frozen),
                },
                Link::Depth(limit) => Expr::Depth {
                    source: Box::new(frozen),
                    limit: Box::new(self.freeze(limit, scope)?),
                },
                Link::Path(target) => Expr::Path {
                    source: Box::new(frozen),
                    target: Box::new(target.clone()),
                },
                Link::Combine(operation, other) => Expr::Combine {
                    operation,
                    source: Box::new(frozen),
                    other: Box::new(self.freeze_selection(other, scope)?),
                },
                Link::Union(other) => Expr::Union {
                    source: Box::new(frozen),
                    other: Box::new(self.freeze_selection(other, scope)?),
                },
                Link::Xor(other) => Expr::Xor {
                    source: Box::new(frozen),
                    other: Box::new(self.freeze_selection(other, scope)?),
                },
            };
        }
        Ok(frozen)
    }

    fn freeze_selection(&mut self, other: &Expr, scope: &mut Scope) -> Result<Expr> {
        match other {
            Expr::Reason { stage, .. } if stage.projection().is_some() => Ok(other.clone()),
            Expr::Reason { .. }
            | Expr::Depth { .. }
            | Expr::Path { .. }
            | Expr::Combine { .. }
            | Expr::Union { .. }
            | Expr::Xor { .. } => self.freeze(other, scope),
            _ => Ok(other.clone()),
        }
    }

    fn freeze_access(&mut self, expression: &Expr, scope: &mut Scope) -> Result<Expr> {
        Ok(match expression {
            Expr::Member { object, property } if property == SNAPSHOT => {
                let value = self.evaluate(expression, scope)?;
                literal::of(&value).unwrap_or_else(|| Expr::Member {
                    object: object.clone(),
                    property: property.clone(),
                })
            }
            Expr::Member { object, property } => Expr::Member {
                object: Box::new(self.freeze(object, scope)?),
                property: property.clone(),
            },
            Expr::Transitive {
                object,
                property,
                repetition,
            } => Expr::Transitive {
                object: Box::new(self.freeze(object, scope)?),
                property: property.clone(),
                repetition: *repetition,
            },
            Expr::TransitiveGroup {
                object,
                properties,
                repetition,
            } => Expr::TransitiveGroup {
                object: Box::new(self.freeze(object, scope)?),
                properties: properties.clone(),
                repetition: *repetition,
            },
            Expr::Version {
                reference,
                selector,
            } => Expr::Version {
                reference: Box::new(self.freeze(reference, scope)?),
                selector: *selector,
            },
            Expr::Index { object, index } => Expr::Index {
                object: Box::new(self.freeze(object, scope)?),
                index: Box::new(self.freeze(index, scope)?),
            },
            Expr::Slice { object, start, end } => Expr::Slice {
                object: Box::new(self.freeze(object, scope)?),
                start: self.freeze_part(start.as_deref(), scope)?,
                end: self.freeze_part(end.as_deref(), scope)?,
            },
            Expr::SteppedSlice {
                object,
                start,
                end,
                step,
            } => Expr::SteppedSlice {
                object: Box::new(self.freeze(object, scope)?),
                start: self.freeze_part(start.as_deref(), scope)?,
                end: self.freeze_part(end.as_deref(), scope)?,
                step: self.freeze_part(step.as_deref(), scope)?,
            },
            Expr::Subscript { object, axes } => self.freeze_subscript(object, axes, scope)?,
            other => other.clone(),
        })
    }

    fn freeze_subscript(
        &mut self,
        object: &Expr,
        axes: &[Axis],
        scope: &mut Scope,
    ) -> Result<Expr> {
        let object = Box::new(self.freeze(object, scope)?);
        let mut frozen = Vec::with_capacity(axes.len());
        for written in axes {
            let mut copy = written.clone();
            for part in copy.parts_mut() {
                *part = self.freeze(part, scope)?;
            }
            frozen.push(copy);
        }
        Ok(Expr::Subscript {
            object,
            axes: frozen,
        })
    }

    fn freeze_plural(
        &mut self,
        groups: &[BinderGroup],
        condition: &Expr,
        scope: &mut Scope,
    ) -> Result<Expr> {
        let mut frozen = groups.to_vec();
        if let Some(first) = frozen.first_mut() {
            first.collection = self.freeze(&first.collection, scope)?;
        }
        Ok(Expr::Plural {
            groups: frozen,
            condition: Box::new(condition.clone()),
        })
    }

    fn freeze_elements(
        &mut self,
        element: &Expr,
        clauses: &[ForClause],
        scope: &mut Scope,
    ) -> Result<Expr> {
        let mut frozen = clauses.to_vec();
        if let Some(first) = frozen.first_mut() {
            first.collection = self.freeze(&first.collection, scope)?;
        }
        Ok(Expr::Elements {
            element: Box::new(element.clone()),
            clauses: frozen,
        })
    }

    fn freeze_part(&mut self, part: Option<&Expr>, scope: &mut Scope) -> Result<Option<Box<Expr>>> {
        part.map(|part| self.freeze(part, scope).map(Box::new))
            .transpose()
    }

    fn freeze_operator(&mut self, expression: &Expr, scope: &mut Scope) -> Result<Expr> {
        Ok(match expression {
            Expr::Binary {
                operator,
                left,
                right,
            } => Expr::Binary {
                operator: *operator,
                left: Box::new(self.freeze(left, scope)?),
                right: Box::new(self.freeze(right, scope)?),
            },
            Expr::Logical {
                operator,
                left,
                right,
            } => Expr::Logical {
                operator: *operator,
                left: Box::new(self.freeze(left, scope)?),
                right: Box::new(self.freeze(right, scope)?),
            },
            // Like a skipped logical operand, an unselected branch keeps the
            // snapshot taken when its declaration is stored.
            Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => Expr::Conditional {
                condition: Box::new(self.freeze(condition, scope)?),
                consequent: Box::new(self.freeze(consequent, scope)?),
                alternate: Box::new(self.freeze(alternate, scope)?),
            },
            Expr::Unary { operator, operand } => Expr::Unary {
                operator: *operator,
                operand: Box::new(self.freeze(operand, scope)?),
            },
            Expr::Throw(exception) => Expr::Throw(Box::new(self.freeze(exception, scope)?)),
            Expr::Quantified {
                quantifier,
                binder,
                collection,
                condition,
            } => Expr::Quantified {
                quantifier: *quantifier,
                binder: binder.clone(),
                collection: Box::new(self.freeze(collection, scope)?),
                condition: condition.clone(),
            },
            Expr::Counted {
                counting,
                count,
                binder,
                collection,
                condition,
            } => Expr::Counted {
                counting: *counting,
                count: Box::new(self.freeze(count, scope)?),
                binder: binder.clone(),
                collection: Box::new(self.freeze(collection, scope)?),
                condition: condition.clone(),
            },
            other => other.clone(),
        })
    }

    fn freeze_call(&mut self, expression: &Expr, scope: &mut Scope) -> Result<Expr> {
        Ok(match expression {
            Expr::Call { .. } | Expr::Super(_)
                if expression.has_named_arguments()
                    && self.is_constructor_call(expression, scope) =>
            {
                // Validate the entire named binding plan before evaluating
                // any RHS, including .value. Its values are already snapshots.
                expression.clone()
            }
            Expr::Call { callee, arguments } => {
                let mut frozen = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    frozen.push(self.freeze(argument, scope)?);
                }
                Expr::Call {
                    callee: Box::new(self.freeze(callee, scope)?),
                    arguments: frozen,
                }
            }
            // As the method form `OPERAND.NOUN()`, whose callee holds the
            // operand one level deeper, so the depth budget is the same.
            Expr::Of { noun, operand } => {
                self.depth += 1;
                let operand = self.freeze(operand, scope);
                self.depth -= 1;
                Expr::Of {
                    noun: *noun,
                    operand: Box::new(operand?),
                }
            }
            other => other.clone(),
        })
    }

    fn freeze_collection(&mut self, expression: &Expr, scope: &mut Scope) -> Result<Expr> {
        Ok(match expression {
            Expr::List(items) => Expr::List(
                items
                    .iter()
                    .map(|item| self.freeze(item, scope))
                    .collect::<Result<_>>()?,
            ),
            Expr::ObjectLiteral(entries) => Expr::ObjectLiteral(
                entries
                    .iter()
                    .map(|(name, value)| Ok((name.clone(), self.freeze(value, scope)?)))
                    .collect::<Result<_>>()?,
            ),
            Expr::SpreadObject(entries) => Expr::SpreadObject(
                entries
                    .iter()
                    .map(|entry| {
                        Ok(match entry {
                            ObjectEntry::Property(name, value) => {
                                ObjectEntry::Property(name.clone(), self.freeze(value, scope)?)
                            }
                            ObjectEntry::Spread(source) => {
                                ObjectEntry::Spread(self.freeze(source, scope)?)
                            }
                        })
                    })
                    .collect::<Result<_>>()?,
            ),
            Expr::ConditionalMember { value, condition } => {
                let condition = Box::new(self.freeze(condition, scope)?);
                Expr::ConditionalMember {
                    value: Box::new(self.freeze(value, scope)?),
                    condition,
                }
            }
            Expr::Template(parts) => Expr::Template(self.freeze_parts(parts, scope)?),
            Expr::Interpolated(parts) => Expr::Interpolated(self.freeze_parts(parts, scope)?),
            other => other.clone(),
        })
    }

    fn freeze_pick(
        &mut self,
        object: &Expr,
        properties: &[String],
        scope: &mut Scope,
    ) -> Result<Expr> {
        if properties.iter().any(|property| property == SNAPSHOT) {
            let mut spelled = Vec::with_capacity(properties.len());
            for property in properties {
                let member = Expr::Member {
                    object: Box::new(object.clone()),
                    property: property.clone(),
                };
                spelled.push((property.clone(), self.freeze(&member, scope)?));
            }
            return Ok(Expr::ObjectLiteral(spelled));
        }
        self.depth += 1;
        let frozen = self.freeze(object, scope);
        self.depth -= 1;
        Ok(Expr::Pick {
            object: Box::new(frozen?),
            properties: properties.to_vec(),
        })
    }

    fn freeze_parts(
        &mut self,
        parts: &[TemplatePart],
        scope: &mut Scope,
    ) -> Result<Vec<TemplatePart>> {
        parts
            .iter()
            .map(|part| match part {
                TemplatePart::Literal(text) => Ok(TemplatePart::Literal(text.clone())),
                TemplatePart::Expression(value) => {
                    Ok(TemplatePart::Expression(self.freeze(value, scope)?))
                }
            })
            .collect()
    }
}

/// `assert` is a test helper, so it does not become the program's result.
pub(crate) fn is_assertion(statement: &Stmt) -> bool {
    let Stmt::Expression(Expr::Call { callee, .. }) = statement else {
        return false;
    };

    matches!(callee.as_ref(), Expr::Identifier(name) if name == "assert")
}

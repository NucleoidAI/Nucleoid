use super::Query;
use super::arena::Id;
use super::env::Env;
use super::region::Marks;
use super::returned::{Given, Look, has_labels};
use crate::error::Result;
use crate::lang::ast::{BinaryOp, Expr, Fold, ForClause, LogicalOp, Quantifier, UnaryOp};

const NEVER_NULL: [&str; 21] = [
    "any",
    "concat",
    "contains",
    "count",
    "endsWith",
    "every",
    "filter",
    "flat",
    "flatMap",
    "includes",
    "indexOf",
    "join",
    "lastIndexOf",
    "map",
    "reverse",
    "slice",
    "some",
    "sort",
    "split",
    "startsWith",
    "test",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Worst {
    Value,
    Null,
    Undefined,
}

impl Query<'_> {
    pub(super) fn may_be_nullish(
        &mut self,
        expression: &Expr,
        env: Id<Env>,
        marks: Option<&Marks>,
    ) -> Result<bool> {
        Ok(self.worst_of(expression, env, marks)? != Worst::Value)
    }

    fn worst_of(
        &mut self,
        expression: &Expr,
        env: Id<Env>,
        marks: Option<&Marks>,
    ) -> Result<Worst> {
        let mut children = |child: &Expr| self.worst_of(child, env, marks);
        if let Some(known) = by_form(expression, marks, &mut children)? {
            return Ok(known);
        }
        match expression {
            Expr::Identifier(_) => Ok(Worst::Value),
            Expr::Member { .. } => Ok(match marks {
                Some(marks) if self.has_absent_path(expression, env, marks)? => Worst::Undefined,
                _ => Worst::Value,
            }),
            Expr::Call { callee, arguments } => match &**callee {
                Expr::Identifier(name) => {
                    if self.envs.get(env)?.scope.has(name) || has_labels(arguments) {
                        return Ok(Worst::Undefined);
                    }
                    if let Some(drawn) = self.tested(name, arguments) {
                        return self.worst_of(drawn, env, marks);
                    }
                    let mut given = Vec::with_capacity(arguments.len());
                    for argument in arguments {
                        given.push(self.given(argument, env, marks)?);
                    }
                    self.returned(name, &given, 0, &mut Look::new(marks))
                }
                Expr::Member { object, property } if self.is_never_null(property) => {
                    let joined = drawn(arguments)
                        .map_or(Ok(Worst::Value), |drawn| self.worst_of(drawn, env, marks))?;
                    Ok(self.worst_of(object, env, marks)?.max(joined))
                }
                _ => Ok(Worst::Undefined),
            },
            _ => Ok(Worst::Undefined),
        }
    }

    fn given(&mut self, argument: &Expr, env: Id<Env>, marks: Option<&Marks>) -> Result<Given> {
        let worst = self.worst_of(argument, env, marks)?;
        let Some(marks) = marks else {
            return Ok(Given::unheld(worst));
        };
        let seen = self.observing(env, |runtime, scope| runtime.evaluate(argument, scope))?;
        let is_moved = seen.shaped || marks.has_any(&self.movable(&seen.reads));
        Ok(Given {
            worst,
            held: seen.outcome.ok().filter(|_| !is_moved),
        })
    }

    pub(super) fn is_never_null(&self, method: &str) -> bool {
        let mut classes = self.runtime.state.classes();
        NEVER_NULL.contains(&method) && !classes.any(|class| class.methods.contains_key(method))
    }

    pub(super) fn tested<'e>(&self, name: &str, arguments: &'e [Expr]) -> Option<&'e Expr> {
        let is_test = matches!(Fold::from_name(name), Some(Fold::Any | Fold::All));
        drawn(arguments).filter(|_| is_test && !self.runtime.defines_callable(name))
    }
}

pub(super) fn drawn(arguments: &[Expr]) -> Option<&Expr> {
    match arguments {
        [drawn @ Expr::Elements { .. }] => Some(drawn),
        _ => None,
    }
}

pub(super) fn by_form(
    expression: &Expr,
    marks: Option<&Marks>,
    may: &mut impl FnMut(&Expr) -> Result<Worst>,
) -> Result<Option<Worst>> {
    Ok(Some(match expression {
        Expr::Null => Worst::Null,
        Expr::Quantified { quantifier, .. } if finds_one(*quantifier) => Worst::Undefined,
        Expr::Binary { .. } if marks.is_none() => Worst::Value,
        Expr::Quantified { .. }
        | Expr::Bool(_)
        | Expr::Number(_)
        | Expr::String(_)
        | Expr::Regex(_)
        | Expr::Template(_)
        | Expr::Interpolated(_)
        | Expr::List(_)
        | Expr::ObjectLiteral(_)
        | Expr::SpreadObject(_)
        | Expr::Function(_)
        | Expr::Destructured { .. }
        | Expr::Enum(_)
        | Expr::This
        | Expr::ClassRef(_)
        | Expr::ObjectRef(_)
        | Expr::Counted { .. }
        | Expr::Consecutive { .. }
        | Expr::Plural { .. } => Worst::Value,
        Expr::Binary {
            operator,
            left,
            right,
        } => by_calculation(*operator, left, right, may)?,
        Expr::Unary { .. } | Expr::Logical { .. } | Expr::Conditional { .. } => {
            by_operands(expression, may)?
        }
        Expr::Elements { clauses, .. } => by_source(clauses, may)?,
        Expr::Identifier(_)
        | Expr::Super(_)
        | Expr::Member { .. }
        | Expr::ConditionalMember { .. }
        | Expr::Transitive { .. }
        | Expr::TransitiveGroup { .. }
        | Expr::Pick { .. }
        | Expr::Version { .. }
        | Expr::Index { .. }
        | Expr::Slice { .. }
        | Expr::SteppedSlice { .. }
        | Expr::Subscript { .. }
        | Expr::Call { .. }
        | Expr::Assign { .. }
        | Expr::Delete(_)
        | Expr::Throw(_)
        | Expr::Reason { .. }
        | Expr::Depth { .. }
        | Expr::Path { .. }
        | Expr::Combine { .. }
        | Expr::Union { .. }
        | Expr::Xor { .. }
        | Expr::Model
        | Expr::Of { .. } => return Ok(None),
    }))
}

fn finds_one(quantifier: Quantifier) -> bool {
    match quantifier {
        Quantifier::The | Quantifier::First | Quantifier::Last => true,
        Quantifier::All
        | Quantifier::Any
        | Quantifier::None
        | Quantifier::Most
        | Quantifier::Distinct
        | Quantifier::Equal
        | Quantifier::Count
        | Quantifier::One => false,
    }
}

fn by_source(clauses: &[ForClause], may: &mut impl FnMut(&Expr) -> Result<Worst>) -> Result<Worst> {
    let source = clauses.first().map(|clause| may(&clause.collection));
    Ok(match source.transpose()? {
        Some(Worst::Value) => Worst::Value,
        Some(Worst::Null | Worst::Undefined) | None => Worst::Undefined,
    })
}

fn by_calculation(
    operator: BinaryOp,
    left: &Expr,
    right: &Expr,
    may: &mut impl FnMut(&Expr) -> Result<Worst>,
) -> Result<Worst> {
    let is_undefined = match operator {
        BinaryOp::Add
        | BinaryOp::Subtract
        | BinaryOp::Multiply
        | BinaryOp::Divide
        | BinaryOp::Modulo
        | BinaryOp::Power
        | BinaryOp::Range
        | BinaryOp::RangeInclusive => may(left)?.max(may(right)?) == Worst::Undefined,
        BinaryOp::In | BinaryOp::NotIn => may(right)? != Worst::Value,
        BinaryOp::Equal
        | BinaryOp::NotEqual
        | BinaryOp::StrictEqual
        | BinaryOp::StrictNotEqual
        | BinaryOp::Less
        | BinaryOp::LessEqual
        | BinaryOp::Greater
        | BinaryOp::GreaterEqual
        | BinaryOp::Is
        | BinaryOp::IsNot => false,
    };
    Ok(if is_undefined {
        Worst::Undefined
    } else {
        Worst::Value
    })
}

fn by_operands(expression: &Expr, may: &mut impl FnMut(&Expr) -> Result<Worst>) -> Result<Worst> {
    Ok(match expression {
        Expr::Unary { operator, operand } => match operator {
            UnaryOp::Not | UnaryOp::Negate | UnaryOp::Plus | UnaryOp::TypeOf => Worst::Value,
            UnaryOp::Positional => may(operand)?,
            UnaryOp::Word => Worst::Undefined,
        },
        Expr::Logical {
            operator,
            left,
            right,
        } => match operator {
            LogicalOp::Coalesce => may(right)?,
            LogicalOp::And | LogicalOp::Or => may(left)?.max(may(right)?),
        },
        Expr::Conditional {
            consequent,
            alternate,
            ..
        } => may(consequent)?.max(may(alternate)?),
        _ => Worst::Undefined,
    })
}

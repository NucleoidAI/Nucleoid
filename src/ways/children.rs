use crate::error::Result;
use crate::lang::ast::{Axis, Expr, ForClause, ObjectEntry, TemplatePart};

#[must_use]
pub(super) fn is_eager(expression: &Expr) -> bool {
    match expression {
        Expr::Identifier(_)
        | Expr::ObjectRef(_)
        | Expr::ClassRef(_)
        | Expr::This
        | Expr::Null
        | Expr::Bool(_)
        | Expr::Number(_)
        | Expr::String(_) => true,
        Expr::Member { object, .. } => is_eager(object),
        Expr::Unary { operand, .. } => is_eager(operand),
        Expr::Binary { left, right, .. } => is_eager(left) && is_eager(right),
        _ => false,
    }
}

pub(super) fn visit_children_mut(
    expression: &mut Expr,
    visit: &mut impl FnMut(&mut Expr) -> Result<()>,
) -> Result<()> {
    match expression {
        Expr::Null
        | Expr::Bool(_)
        | Expr::Number(_)
        | Expr::String(_)
        | Expr::Regex(_)
        | Expr::Identifier(_)
        | Expr::ClassRef(_)
        | Expr::ObjectRef(_)
        | Expr::This
        | Expr::Function(_)
        | Expr::Destructured { .. }
        | Expr::Enum(_)
        | Expr::Model => Ok(()),
        Expr::Member { object, .. }
        | Expr::Transitive { object, .. }
        | Expr::TransitiveGroup { object, .. }
        | Expr::Pick { object, .. }
        | Expr::Version {
            reference: object, ..
        }
        | Expr::Unary {
            operand: object, ..
        }
        | Expr::Of {
            operand: object, ..
        }
        | Expr::Reason { source: object, .. }
        | Expr::Delete(object)
        | Expr::Throw(object) => visit(object),
        Expr::Slice { .. } | Expr::SteppedSlice { .. } | Expr::Subscript { .. } => {
            visit_ranges(expression, visit)
        }
        Expr::Template(_)
        | Expr::Interpolated(_)
        | Expr::Call { .. }
        | Expr::List(_)
        | Expr::Super(_)
        | Expr::ObjectLiteral(_)
        | Expr::SpreadObject(_) => visit_items(expression, visit),
        Expr::Index { .. }
        | Expr::Binary { .. }
        | Expr::Logical { .. }
        | Expr::Assign { .. }
        | Expr::Conditional { .. }
        | Expr::ConditionalMember { .. } => visit_operands(expression, visit),
        Expr::Depth { .. }
        | Expr::Path { .. }
        | Expr::Combine { .. }
        | Expr::Union { .. }
        | Expr::Xor { .. } => visit_stages(expression, visit),
        Expr::Quantified { .. }
        | Expr::Counted { .. }
        | Expr::Plural { .. }
        | Expr::Consecutive { .. }
        | Expr::Elements { .. } => visit_conditions(expression, visit),
    }
}

fn visit_items(
    expression: &mut Expr,
    visit: &mut impl FnMut(&mut Expr) -> Result<()>,
) -> Result<()> {
    match expression {
        Expr::Template(parts) | Expr::Interpolated(parts) => {
            for part in parts {
                if let TemplatePart::Expression(embedded) = part {
                    visit(embedded)?;
                }
            }
        }
        Expr::Call { callee, arguments } => {
            visit(callee)?;
            for argument in arguments {
                visit(argument)?;
            }
        }
        Expr::List(items) | Expr::Super(items) => {
            for item in items {
                visit(item)?;
            }
        }
        Expr::ObjectLiteral(entries) => {
            for (_, value) in entries {
                visit(value)?;
            }
        }
        Expr::SpreadObject(entries) => {
            for entry in entries {
                match entry {
                    ObjectEntry::Property(_, value) | ObjectEntry::Spread(value) => visit(value)?,
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn visit_present<'p>(
    parts: impl IntoIterator<Item = &'p mut Option<Box<Expr>>>,
    visit: &mut impl FnMut(&mut Expr) -> Result<()>,
) -> Result<()> {
    for part in parts.into_iter().flatten() {
        visit(part)?;
    }
    Ok(())
}

fn visit_ranges(
    expression: &mut Expr,
    visit: &mut impl FnMut(&mut Expr) -> Result<()>,
) -> Result<()> {
    match expression {
        Expr::Slice { object, start, end } => {
            visit(object)?;
            visit_present([start, end], visit)
        }
        Expr::SteppedSlice {
            object,
            start,
            end,
            step,
        } => {
            visit(object)?;
            visit_present([start, end, step], visit)
        }
        Expr::Subscript { object, axes } => {
            visit(object)?;
            for axis in axes {
                match axis {
                    Axis::Index(index) => visit(index)?,
                    Axis::Slice { start, end } => visit_present([start, end], visit)?,
                    Axis::SteppedSlice { start, end, step } => {
                        visit_present([start, end, step], visit)?;
                    }
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn visit_operands(
    expression: &mut Expr,
    visit: &mut impl FnMut(&mut Expr) -> Result<()>,
) -> Result<()> {
    match expression {
        Expr::Index {
            object: first,
            index: second,
        }
        | Expr::Binary {
            left: first,
            right: second,
            ..
        }
        | Expr::Logical {
            left: first,
            right: second,
            ..
        }
        | Expr::Assign {
            target: first,
            value: second,
        }
        | Expr::ConditionalMember {
            value: first,
            condition: second,
        } => {
            visit(first)?;
            visit(second)
        }
        Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            visit(condition)?;
            visit(consequent)?;
            visit(alternate)
        }
        _ => Ok(()),
    }
}

fn visit_stages(
    expression: &mut Expr,
    visit: &mut impl FnMut(&mut Expr) -> Result<()>,
) -> Result<()> {
    match expression {
        Expr::Depth {
            source,
            limit: other,
        }
        | Expr::Path {
            source,
            target: other,
        }
        | Expr::Combine { source, other, .. }
        | Expr::Union { source, other }
        | Expr::Xor { source, other } => {
            visit(source)?;
            visit(other)
        }
        _ => Ok(()),
    }
}

fn visit_conditions(
    expression: &mut Expr,
    visit: &mut impl FnMut(&mut Expr) -> Result<()>,
) -> Result<()> {
    match expression {
        Expr::Quantified {
            collection,
            condition,
            ..
        }
        | Expr::Consecutive {
            collection,
            condition,
            ..
        } => {
            visit(collection)?;
            visit(condition)
        }
        Expr::Counted {
            count,
            collection,
            condition,
            ..
        } => {
            visit(count)?;
            visit(collection)?;
            visit(condition)
        }
        Expr::Plural { groups, condition } => {
            for group in groups {
                visit(&mut group.collection)?;
            }
            visit(condition)
        }
        Expr::Elements { element, clauses } => {
            for part in clauses.iter_mut().flat_map(ForClause::parts_mut) {
                visit(part)?;
            }
            visit(element)
        }
        _ => Ok(()),
    }
}

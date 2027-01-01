use crate::lang::ast::reason::{self, Link};
use crate::lang::ast::{Axis, BinderGroup, Expr, ForClause, FunctionBody, TemplatePart};

/// Visits immediate expression children without entering a function's scope.
pub(crate) fn visit_children<'a>(expression: &'a Expr, visit: &mut impl FnMut(&'a Expr)) {
    match expression {
        Expr::Member { object, .. }
        | Expr::Transitive { object, .. }
        | Expr::TransitiveGroup { object, .. }
        | Expr::Pick { object, .. } => visit(object),
        Expr::Version { reference, .. } => visit(reference),
        Expr::Reason { .. }
        | Expr::Depth { .. }
        | Expr::Path { .. }
        | Expr::Combine { .. }
        | Expr::Union { .. }
        | Expr::Xor { .. } => visit_link(expression, visit),
        Expr::Index { object, index } => visit_parts(object, [Some(index.as_ref())], visit),
        Expr::Slice { object, start, end } => {
            visit_parts(object, [start, end].map(Option::as_deref), visit);
        }
        Expr::SteppedSlice {
            object,
            start,
            end,
            step,
        } => visit_parts(object, [start, end, step].map(Option::as_deref), visit),
        Expr::Subscript { object, axes } => visit_axes(object, axes, visit),
        Expr::Call { callee, arguments } => {
            visit(callee);
            visit_all(arguments, visit);
        }
        Expr::List(items) | Expr::Super(items) => visit_all(items, visit),
        Expr::ObjectLiteral(_) | Expr::SpreadObject(_) => visit_entries(expression, visit),
        Expr::Template(parts) | Expr::Interpolated(parts) => visit_template(parts, visit),
        Expr::Unary { .. }
        | Expr::Delete(_)
        | Expr::Throw(_)
        | Expr::Of { .. }
        | Expr::Binary { .. }
        | Expr::Logical { .. }
        | Expr::Assign { .. }
        | Expr::Conditional { .. }
        | Expr::ConditionalMember { .. } => visit_operands(expression, visit),
        Expr::Quantified { .. } | Expr::Counted { .. } | Expr::Consecutive { .. } => {
            visit_quantified(expression, visit);
        }
        Expr::Plural { groups, condition } => visit_plural(groups, condition, visit),
        Expr::Elements { element, clauses } => visit_elements(element, clauses, visit),
        Expr::Destructured { body, .. } => visit_body(body, visit),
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
        | Expr::Enum(_)
        | Expr::Model => {}
    }
}

fn visit_body<'a>(body: &'a FunctionBody, visit: &mut impl FnMut(&'a Expr)) {
    if let FunctionBody::Expression(expression) = body {
        visit(expression);
    }
}

fn visit_entries<'a>(expression: &'a Expr, visit: &mut impl FnMut(&'a Expr)) {
    if let Expr::ObjectLiteral(entries) = expression {
        for (_, value) in entries {
            visit(value);
        }
    }
    if let Expr::SpreadObject(entries) = expression {
        for entry in entries {
            visit(entry.value());
        }
    }
}

fn visit_parts<'a>(
    object: &'a Expr,
    parts: impl IntoIterator<Item = Option<&'a Expr>>,
    visit: &mut impl FnMut(&'a Expr),
) {
    visit(object);
    for part in parts.into_iter().flatten() {
        visit(part);
    }
}

fn visit_axes<'a>(object: &'a Expr, axes: &'a [Axis], visit: &mut impl FnMut(&'a Expr)) {
    visit(object);
    for part in axes.iter().flat_map(Axis::parts) {
        visit(part);
    }
}

fn visit_link<'a>(expression: &'a Expr, visit: &mut impl FnMut(&'a Expr)) {
    let Some((link, source)) = reason::split(expression) else {
        return;
    };
    visit(source);
    match link {
        Link::Stage(_) => {}
        Link::Depth(argument)
        | Link::Path(argument)
        | Link::Combine(_, argument)
        | Link::Union(argument)
        | Link::Xor(argument) => visit(argument),
    }
}

fn visit_template<'a>(parts: &'a [TemplatePart], visit: &mut impl FnMut(&'a Expr)) {
    for part in parts {
        if let TemplatePart::Expression(embedded) = part {
            visit(embedded);
        }
    }
}

fn visit_quantified<'a>(expression: &'a Expr, visit: &mut impl FnMut(&'a Expr)) {
    if let Expr::Counted { count, .. } = expression {
        visit(count);
    }
    if let Expr::Quantified {
        collection,
        condition,
        ..
    }
    | Expr::Counted {
        collection,
        condition,
        ..
    }
    | Expr::Consecutive {
        collection,
        condition,
        ..
    } = expression
    {
        visit(collection);
        visit(condition);
    }
}

fn visit_plural<'a>(
    groups: &'a [BinderGroup],
    condition: &'a Expr,
    visit: &mut impl FnMut(&'a Expr),
) {
    for group in groups {
        visit(&group.collection);
    }
    visit(condition);
}

fn visit_elements<'a>(
    element: &'a Expr,
    clauses: &'a [ForClause],
    visit: &mut impl FnMut(&'a Expr),
) {
    for part in clauses.iter().flat_map(ForClause::parts) {
        visit(part);
    }
    visit(element);
}

fn visit_operands<'a>(expression: &'a Expr, visit: &mut impl FnMut(&'a Expr)) {
    match expression {
        Expr::Unary { operand, .. }
        | Expr::Delete(operand)
        | Expr::Throw(operand)
        | Expr::Of { operand, .. } => visit(operand),
        Expr::Binary { left, right, .. }
        | Expr::Logical { left, right, .. }
        | Expr::Assign {
            target: left,
            value: right,
        } => {
            visit(left);
            visit(right);
        }
        // Static queries see every branch, as with a skipped logical operand;
        // evaluation reads only the selected one.
        Expr::Conditional { .. } | Expr::ConditionalMember { .. } => {
            visit_branches(expression, visit);
        }
        Expr::Quantified { .. }
        | Expr::Counted { .. }
        | Expr::Plural { .. }
        | Expr::Consecutive { .. }
        | Expr::Elements { .. }
        | Expr::Member { .. }
        | Expr::Transitive { .. }
        | Expr::TransitiveGroup { .. }
        | Expr::Pick { .. }
        | Expr::Version { .. }
        | Expr::Reason { .. }
        | Expr::Depth { .. }
        | Expr::Path { .. }
        | Expr::Combine { .. }
        | Expr::Union { .. }
        | Expr::Xor { .. }
        | Expr::Index { .. }
        | Expr::Slice { .. }
        | Expr::SteppedSlice { .. }
        | Expr::Subscript { .. }
        | Expr::Call { .. }
        | Expr::List(_)
        | Expr::Super(_)
        | Expr::ObjectLiteral(_)
        | Expr::SpreadObject(_)
        | Expr::Template(_)
        | Expr::Interpolated(_)
        | Expr::Null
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
        | Expr::Model => {}
    }
}

fn visit_branches<'a>(expression: &'a Expr, visit: &mut impl FnMut(&'a Expr)) {
    if let Expr::Conditional {
        condition,
        consequent,
        alternate,
    } = expression
    {
        visit(condition);
        visit(consequent);
        visit(alternate);
    } else if let Expr::ConditionalMember { value, condition } = expression {
        visit(condition);
        visit(value);
    }
}

fn visit_all<'a>(expressions: &'a [Expr], visit: &mut impl FnMut(&'a Expr)) {
    for expression in expressions {
        visit(expression);
    }
}

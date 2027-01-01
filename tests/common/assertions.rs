//! Ordered canonical assertions, including nested function and template bodies.

use nucleoid::lang::ast::{Axis, Expr, FunctionBody, Stmt, TemplatePart};

pub fn protected_assertions(statements: &[Stmt]) -> Vec<String> {
    let mut assertions = Vec::new();
    for statement in statements {
        statement_assertions(statement, &mut assertions);
    }
    assertions
}

fn statement_assertions(statement: &Stmt, assertions: &mut Vec<String>) {
    match statement {
        Stmt::Assign { target, value }
        | Stmt::ValueAssign { target, value }
        | Stmt::NullishValueAssign { target, value }
        | Stmt::TruthyValueAssign { target, value } => {
            expression_assertions(target, assertions);
            expression_assertions(value, assertions);
        }
        Stmt::Expression(expression)
        | Stmt::Throw(expression)
        | Stmt::Delete(expression)
        | Stmt::Return(Some(expression)) => expression_assertions(expression, assertions),
        Stmt::If {
            condition,
            consequent,
            alternate,
        } => {
            expression_assertions(condition, assertions);
            for statement in consequent {
                statement_assertions(statement, assertions);
            }
            if let Some(statement) = alternate {
                statement_assertions(statement, assertions);
            }
        }
        Stmt::Block(body) | Stmt::Defer(body) | Stmt::Together(body) => {
            for statement in body {
                statement_assertions(statement, assertions);
            }
        }
        Stmt::Class(class) => {
            for statement in &class.constructor {
                statement_assertions(statement, assertions);
            }
            for method in &class.methods {
                body_assertions(&method.body, assertions);
            }
        }
        Stmt::Function(function) => body_assertions(&function.body, assertions),
        Stmt::For { iterable, body, .. } | Stmt::ForEntries { iterable, body, .. } => {
            expression_assertions(iterable, assertions);
            for statement in body {
                statement_assertions(statement, assertions);
            }
        }
        Stmt::While { condition, body } | Stmt::When { condition, body } => {
            expression_assertions(condition, assertions);
            for statement in body {
                statement_assertions(statement, assertions);
            }
        }
        Stmt::Repeat { count, body } => {
            expression_assertions(count, assertions);
            for statement in body {
                statement_assertions(statement, assertions);
            }
        }
        Stmt::RepeatUntil { body, condition } => {
            for statement in body {
                statement_assertions(statement, assertions);
            }
            expression_assertions(condition, assertions);
        }
        Stmt::RepeatAs { count, body, .. } => {
            expression_assertions(count, assertions);
            for statement in body {
                statement_assertions(statement, assertions);
            }
        }
        Stmt::Try { body, catch, .. } => {
            for statement in body.iter().chain(catch) {
                statement_assertions(statement, assertions);
            }
        }
        Stmt::TryFinally {
            body,
            catch,
            finally,
            ..
        } => {
            for statement in body.iter().chain(catch).chain(finally) {
                statement_assertions(statement, assertions);
            }
        }
        Stmt::Suppose { target, body } => {
            for statement in body {
                statement_assertions(statement, assertions);
            }
            if let Some(target) = target {
                expression_assertions(target, assertions);
            }
        }
        Stmt::Solve { unknowns, goal } => {
            for unknown in unknowns {
                expression_assertions(&unknown.target, assertions);
                expression_assertions(&unknown.domain, assertions);
            }
            expression_assertions(goal, assertions);
        }
        Stmt::Optimize {
            unknowns, value, ..
        } => {
            for unknown in unknowns {
                expression_assertions(&unknown.target, assertions);
                expression_assertions(&unknown.domain, assertions);
            }
            expression_assertions(value, assertions);
        }
        Stmt::Theorem { proposition, .. } => expression_assertions(proposition, assertions),
        Stmt::Example { proposition } => expression_assertions(proposition, assertions),
        Stmt::Return(None) | Stmt::Declaration { .. } | Stmt::Pass | Stmt::Rethrow => {}
    }
}

fn body_assertions(body: &FunctionBody, assertions: &mut Vec<String>) {
    match body {
        FunctionBody::Expression(expression) => expression_assertions(expression, assertions),
        FunctionBody::Block(body) => {
            for statement in body {
                statement_assertions(statement, assertions);
            }
        }
    }
}

fn expression_assertions(expression: &Expr, assertions: &mut Vec<String>) {
    match expression {
        Expr::Call { callee, arguments } => {
            if matches!(callee.as_ref(), Expr::Identifier(name) if name == "assert") {
                assertions.push(expression.to_string());
            }
            expression_assertions(callee, assertions);
            for argument in arguments {
                expression_assertions(argument, assertions);
            }
        }
        Expr::Member { object, .. }
        | Expr::Transitive { object, .. }
        | Expr::TransitiveGroup { object, .. }
        | Expr::Pick { object, .. } => expression_assertions(object, assertions),
        Expr::Version { reference, .. } => expression_assertions(reference, assertions),
        Expr::Index { object, index } => {
            expression_assertions(object, assertions);
            expression_assertions(index, assertions);
        }
        Expr::Slice { object, start, end } => {
            expression_assertions(object, assertions);
            for bound in start.iter().chain(end) {
                expression_assertions(bound, assertions);
            }
        }
        Expr::SteppedSlice {
            object,
            start,
            end,
            step,
        } => {
            expression_assertions(object, assertions);
            for part in start.iter().chain(end).chain(step) {
                expression_assertions(part, assertions);
            }
        }
        Expr::Subscript { object, axes } => {
            expression_assertions(object, assertions);
            for part in axes.iter().flat_map(Axis::parts) {
                expression_assertions(part, assertions);
            }
        }
        Expr::Unary { operand, .. }
        | Expr::Delete(operand)
        | Expr::Throw(operand)
        | Expr::Of { operand, .. } => expression_assertions(operand, assertions),
        Expr::Binary { left, right, .. }
        | Expr::Logical { left, right, .. }
        | Expr::Assign {
            target: left,
            value: right,
        } => {
            expression_assertions(left, assertions);
            expression_assertions(right, assertions);
        }
        Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            expression_assertions(condition, assertions);
            expression_assertions(consequent, assertions);
            expression_assertions(alternate, assertions);
        }
        Expr::ConditionalMember { value, condition } => {
            expression_assertions(condition, assertions);
            expression_assertions(value, assertions);
        }
        Expr::Super(items) | Expr::List(items) => {
            for item in items {
                expression_assertions(item, assertions);
            }
        }
        Expr::ObjectLiteral(entries) => {
            for (_, value) in entries {
                expression_assertions(value, assertions);
            }
        }
        Expr::SpreadObject(entries) => {
            for entry in entries {
                expression_assertions(entry.value(), assertions);
            }
        }
        Expr::Function(function) => body_assertions(&function.body, assertions),
        Expr::Destructured { body, .. } => body_assertions(body, assertions),
        Expr::Template(parts) | Expr::Interpolated(parts) => {
            for part in parts {
                if let TemplatePart::Expression(expression) = part {
                    expression_assertions(expression, assertions);
                }
            }
        }
        Expr::Reason { source, .. } => expression_assertions(source, assertions),
        Expr::Depth { source, limit } => {
            expression_assertions(source, assertions);
            expression_assertions(limit, assertions);
        }
        Expr::Path { source, target } => {
            expression_assertions(source, assertions);
            expression_assertions(target, assertions);
        }
        Expr::Combine { source, other, .. } => {
            expression_assertions(source, assertions);
            expression_assertions(other, assertions);
        }
        Expr::Union { source, other } => {
            expression_assertions(source, assertions);
            expression_assertions(other, assertions);
        }
        Expr::Xor { source, other } => {
            expression_assertions(source, assertions);
            expression_assertions(other, assertions);
        }
        Expr::Quantified {
            collection,
            condition,
            ..
        } => {
            expression_assertions(collection, assertions);
            expression_assertions(condition, assertions);
        }
        Expr::Counted {
            count,
            collection,
            condition,
            ..
        } => {
            expression_assertions(count, assertions);
            expression_assertions(collection, assertions);
            expression_assertions(condition, assertions);
        }
        Expr::Plural { groups, condition } => {
            for group in groups {
                expression_assertions(&group.collection, assertions);
            }
            expression_assertions(condition, assertions);
        }
        Expr::Consecutive {
            collection,
            condition,
            ..
        } => {
            expression_assertions(collection, assertions);
            expression_assertions(condition, assertions);
        }
        Expr::Elements { element, clauses } => {
            for clause in clauses {
                expression_assertions(&clause.collection, assertions);
                for condition in &clause.conditions {
                    expression_assertions(condition, assertions);
                }
            }
            expression_assertions(element, assertions);
        }
        Expr::Null
        | Expr::Bool(_)
        | Expr::Number(_)
        | Expr::String(_)
        | Expr::Regex(_)
        | Expr::Identifier(_)
        | Expr::ClassRef(_)
        | Expr::ObjectRef(_)
        | Expr::This
        | Expr::Enum(_)
        | Expr::Model => {}
    }
}

use std::mem;

use super::children::visit_children_mut;
use crate::error::Result;
use crate::lang::ast::function::SELECTOR_PARAMETER;
use crate::lang::ast::lexer::starts_name;
use crate::lang::ast::{
    BinaryOp, Expr, ForClause, Function, FunctionBody, LogicalOp, Parameter, TemplatePart, UnaryOp,
};

const SECTION_SIGNS: [char; 9] = ['=', '!', '<', '>', '*', '%', '&', '|', '?'];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Strength {
    Open,
    Or,
    And,
    Equality,
    Relational,
    Range,
    Additive,
    Multiplicative,
    Unary,
    Power,
    Closed,
}

impl Strength {
    fn next(self) -> Self {
        match self {
            Strength::Open => Strength::Or,
            Strength::Or => Strength::And,
            Strength::And => Strength::Equality,
            Strength::Equality => Strength::Relational,
            Strength::Relational => Strength::Range,
            Strength::Range => Strength::Additive,
            Strength::Additive => Strength::Multiplicative,
            Strength::Multiplicative => Strength::Unary,
            Strength::Unary => Strength::Power,
            Strength::Power | Strength::Closed => Strength::Closed,
        }
    }

    fn of_operator(operator: BinaryOp) -> Self {
        match operator {
            BinaryOp::Equal
            | BinaryOp::NotEqual
            | BinaryOp::StrictEqual
            | BinaryOp::StrictNotEqual
            | BinaryOp::Is
            | BinaryOp::IsNot => Strength::Equality,
            BinaryOp::Less
            | BinaryOp::LessEqual
            | BinaryOp::Greater
            | BinaryOp::GreaterEqual
            | BinaryOp::In
            | BinaryOp::NotIn => Strength::Relational,
            BinaryOp::Range | BinaryOp::RangeInclusive => Strength::Range,
            BinaryOp::Add | BinaryOp::Subtract => Strength::Additive,
            BinaryOp::Multiply | BinaryOp::Divide | BinaryOp::Modulo => Strength::Multiplicative,
            BinaryOp::Power => Strength::Power,
        }
    }

    fn of(expression: &Expr) -> Self {
        match expression {
            Expr::Binary { operator, .. } => match operator {
                BinaryOp::Is | BinaryOp::IsNot | BinaryOp::In | BinaryOp::NotIn => Strength::Closed,
                operator => Strength::of_operator(*operator),
            },
            Expr::Logical {
                operator, right, ..
            } => match operator {
                LogicalOp::And => Strength::And,
                LogicalOp::Or if matches!(&**right, Expr::Throw(_)) => Strength::Closed,
                LogicalOp::Or => Strength::Or,
                LogicalOp::Coalesce => Strength::Closed,
            },
            Expr::Unary { operator, .. } => match operator {
                UnaryOp::Positional | UnaryOp::Word => Strength::Closed,
                UnaryOp::Not | UnaryOp::Negate | UnaryOp::Plus | UnaryOp::TypeOf => Strength::Unary,
            },
            Expr::Number(number) if number.is_sign_negative() => Strength::Unary,
            Expr::Of { .. } | Expr::Delete(_) => Strength::Unary,
            Expr::Assign { .. }
            | Expr::Throw(_)
            | Expr::Function(_)
            | Expr::Destructured { .. }
            | Expr::Transitive { .. }
            | Expr::TransitiveGroup { .. }
            | Expr::Reason { .. }
            | Expr::Depth { .. }
            | Expr::Path { .. }
            | Expr::Combine { .. }
            | Expr::Union { .. }
            | Expr::Xor { .. } => Strength::Open,
            _ => Strength::Closed,
        }
    }
}

pub(super) fn written(mut expression: Expr) -> Result<String> {
    make_readable(&mut expression)?;
    Ok(expression.to_string())
}

fn make_readable(expression: &mut Expr) -> Result<()> {
    group(expression)?;
    spell(expression)
}

fn group(expression: &mut Expr) -> Result<()> {
    visit_children_mut(expression, &mut group)?;
    match expression {
        Expr::Binary {
            operator,
            left,
            right,
        } => group_binary(*operator, left, right),
        Expr::Logical {
            operator,
            left,
            right,
        } => group_logical(*operator, left, right),
        Expr::Unary {
            operator: UnaryOp::Not | UnaryOp::Negate | UnaryOp::Plus | UnaryOp::TypeOf,
            operand,
        } => require(operand, Strength::Unary),
        Expr::Member { object, .. }
        | Expr::Pick { object, .. }
        | Expr::Index { object, .. }
        | Expr::Slice { object, .. }
        | Expr::SteppedSlice { object, .. }
        | Expr::Subscript { object, .. }
        | Expr::Transitive { object, .. }
        | Expr::TransitiveGroup { object, .. }
        | Expr::Call { callee: object, .. } => require(object, Strength::Closed),
        Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            for part in [condition, consequent, alternate] {
                require(part, Strength::Or);
            }
        }
        Expr::Quantified {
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
        } => {
            require(collection, Strength::Or);
            require(condition, Strength::Or);
        }
        Expr::Elements { element, clauses } => group_elements(element, clauses),
        _ => {}
    }
    Ok(())
}

fn group_elements(element: &mut Expr, clauses: &mut [ForClause]) {
    require(element, Strength::Or);
    for part in clauses.iter_mut().flat_map(ForClause::parts_mut) {
        require(part, Strength::Or);
    }
}

fn group_binary(operator: BinaryOp, left: &mut Box<Expr>, right: &mut Box<Expr>) {
    if operator == BinaryOp::Power {
        return;
    }
    let strength = Strength::of_operator(operator);
    let first = match operator {
        BinaryOp::Range | BinaryOp::RangeInclusive => strength.next(),
        _ => strength,
    };
    if operator == BinaryOp::Divide && ends_in_keyword(left) {
        enclose(left);
    }
    require(left, first);
    require(right, strength.next());
}

fn ends_in_keyword(expression: &Expr) -> bool {
    match expression {
        Expr::Null | Expr::Bool(_) => true,
        Expr::Binary { right, .. } => {
            Strength::of(expression) != Strength::Closed && ends_in_keyword(right)
        }
        Expr::Unary { operator, operand } => {
            *operator != UnaryOp::Positional && ends_in_keyword(operand)
        }
        _ => false,
    }
}

fn group_logical(operator: LogicalOp, left: &mut Box<Expr>, right: &mut Box<Expr>) {
    let (first, second) = match operator {
        LogicalOp::And => (Strength::And, Strength::Equality),
        LogicalOp::Or => (Strength::Or, Strength::And),
        LogicalOp::Coalesce => (Strength::Or, Strength::Or),
    };
    require(left, first);
    if !matches!(&**right, Expr::Throw(_)) {
        require(right, second);
    }
}

fn require(operand: &mut Expr, strength: Strength) {
    if Strength::of(operand) < strength {
        enclose(operand);
    }
}

fn enclose(operand: &mut Expr) {
    let inner = mem::replace(operand, Expr::Null);
    *operand = Expr::Unary {
        operator: UnaryOp::Positional,
        operand: Box::new(inner),
    };
}

fn spell(expression: &mut Expr) -> Result<()> {
    match expression {
        Expr::String(text) => *text = escaped(text, '"'),
        Expr::Template(parts) => spell_literals(parts, '`'),
        Expr::Interpolated(parts) => spell_literals(parts, '"'),
        Expr::Function(function) => {
            if let Some(text) = lambda(function)? {
                *expression = Expr::Identifier(text);
            }
            return Ok(());
        }
        _ => {}
    }
    visit_children_mut(expression, &mut spell)
}

fn spell_literals(parts: &mut [TemplatePart], quote: char) {
    for part in parts {
        if let TemplatePart::Literal(text) = part {
            *text = escaped(text, quote);
        }
    }
}

fn escaped(text: &str, quote: char) -> String {
    let mut output = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    let mut previous = None;
    while let Some(character) = characters.next() {
        let next = characters.peek().copied();
        match character {
            '\n' => output.push_str("\\n"),
            '\t' => output.push_str("\\t"),
            '\r' if quote == '"' => output.push_str("\\r"),
            '\0' if quote == '"' => output.push_str("\\0"),
            _ => {
                let is_special = character == quote
                    || character == '\\'
                    || (character == '{' && previous == Some('{') && quote == '"')
                    || (character == '$'
                        && next.is_some_and(|next| next == '{' || starts_name(next)));
                if is_special {
                    output.push('\\');
                }
                output.push(character);
            }
        }
        previous = Some(character);
    }
    output
}

fn lambda(function: &Function) -> Result<Option<String>> {
    if function.name.is_some() || function.selector_path().is_some() {
        return Ok(None);
    }
    let FunctionBody::Expression(body) = &function.body else {
        return Ok(None);
    };
    if matches!(&**body, Expr::Destructured { .. }) {
        return Ok(None);
    }
    match function.parameters.as_slice() {
        [operand] if is_unnamed(operand) => section((**body).clone()).map(Some),
        [first, second] if is_unnamed(first) && is_unnamed(second) => {
            let text = written((**body).clone())?;
            let sign = text.trim_matches(['(', ' ', ')']);
            Ok(Some(format!("({sign})")))
        }
        parameters => {
            let parameters: Vec<String> = parameters.iter().map(ToString::to_string).collect();
            let body = written((**body).clone())?;
            Ok(Some(format!("({})=>{body}", parameters.join(","))))
        }
    }
}

fn is_unnamed(parameter: &Parameter) -> bool {
    parameter.name.trim().is_empty()
}

fn section(mut body: Expr) -> Result<String> {
    make_readable(&mut body)?;
    let text = body.to_string();
    let is_grouped = matches!(
        body,
        Expr::Conditional { .. }
            | Expr::Logical {
                operator: LogicalOp::Coalesce,
                ..
            }
            | Expr::Binary {
                operator: BinaryOp::Is | BinaryOp::IsNot | BinaryOp::In | BinaryOp::NotIn,
                ..
            }
    );
    let inner = text
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .filter(|_| is_grouped)
        .unwrap_or(&text);
    if inner.starts_with(SECTION_SIGNS) {
        return Ok(inner.to_owned());
    }
    let mut name = String::from("x");
    while text.contains(&name) {
        name.push('x');
    }
    name_operand(&mut body, &name)?;
    Ok(format!("({name})=>{body}"))
}

fn name_operand(expression: &mut Expr, name: &str) -> Result<()> {
    match expression {
        Expr::Identifier(operand) if operand == SELECTOR_PARAMETER => {
            name.clone_into(operand);
            Ok(())
        }
        Expr::Function(_) => Ok(()),
        other => visit_children_mut(other, &mut |child| name_operand(child, name)),
    }
}

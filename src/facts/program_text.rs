use crate::lang::ast::lexer::starts_name;
use crate::lang::ast::{Expr, Stmt, UnaryOp};

const LARGE: f64 = 1e21;

const SMALL: f64 = 1e-6;

pub(crate) fn program_text(statements: &[Stmt]) -> Option<String> {
    let mut text = String::new();
    for statement in statements {
        let Stmt::Assign {
            target: Expr::Identifier(name),
            value,
        } = statement
        else {
            return None;
        };
        text.push_str(name);
        text.push_str(" = ");
        write_literal(&mut text, value)?;
        text.push('\n');
    }
    Some(text)
}

fn write_literal(text: &mut String, value: &Expr) -> Option<()> {
    match value {
        Expr::Null => text.push_str("null"),
        Expr::Bool(true) => text.push_str("true"),
        Expr::Bool(false) => text.push_str("false"),
        Expr::Number(number) => text.push_str(&digits(*number)?),
        Expr::Unary {
            operator: UnaryOp::Negate,
            operand,
        } => {
            let Expr::Number(number) = operand.as_ref() else {
                return None;
            };
            text.push('-');
            text.push_str(&digits(*number)?);
        }
        Expr::String(string) => write_string(text, string),
        Expr::List(items) => {
            text.push('[');
            for (index, item) in items.iter().enumerate() {
                separate(text, index);
                write_literal(text, item)?;
            }
            text.push(']');
        }
        Expr::ObjectLiteral(members) => {
            text.push('{');
            for (index, (name, member)) in members.iter().enumerate() {
                separate(text, index);
                write_string(text, name);
                text.push_str(": ");
                write_literal(text, member)?;
            }
            text.push('}');
        }
        _ => return None,
    }
    Some(())
}

fn separate(text: &mut String, index: usize) {
    if index > 0 {
        text.push_str(", ");
    }
}

fn digits(number: f64) -> Option<String> {
    number.is_finite().then(|| {
        if number == 0.0 || (SMALL..LARGE).contains(&number) {
            format!("{number}")
        } else {
            format!("{number:e}")
        }
    })
}

fn write_string(text: &mut String, string: &str) {
    text.push('"');
    let mut previous = None;
    let mut characters = string.chars().peekable();
    while let Some(character) = characters.next() {
        let next = characters.peek().copied();
        match character {
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            '\t' => text.push_str("\\t"),
            '\0' => text.push_str("\\0"),
            _ => {
                if needs_escape(previous, character, next) {
                    text.push('\\');
                }
                text.push(character);
            }
        }
        previous = Some(character);
    }
    text.push('"');
}

fn needs_escape(previous: Option<char>, character: char, next: Option<char>) -> bool {
    match character {
        '"' | '\\' => true,
        '$' => next.is_some_and(|next| next == '{' || starts_name(next)),
        '{' => previous == Some('{'),
        _ => false,
    }
}

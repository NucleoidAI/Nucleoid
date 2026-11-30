//! Template literals, f-strings and string templates.

use crate::error::{Error, Result};
use crate::lang::ast::{Expr, TemplatePart};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

#[derive(Debug)]
pub struct Template<'a> {
    pub node: &'a Expr,
}

#[derive(Clone, Copy)]
enum Rendering {
    AnyValue,
    TextOnly,
}

impl<'a> Template<'a> {
    #[must_use]
    pub fn new(node: &'a Expr) -> Self {
        Template { node }
    }

    pub fn resolve(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Value> {
        let (parts, rendering) = match self.node {
            Expr::Template(parts) => (parts, Rendering::AnyValue),
            Expr::Interpolated(parts) => (parts, Rendering::TextOnly),
            _ => {
                return Err(Error::type_error(format!(
                    "{} is not a template",
                    self.node
                )));
            }
        };

        let mut output = String::new();

        for part in parts {
            match part {
                TemplatePart::Literal(literal) => output.push_str(literal),
                TemplatePart::Expression(expression) => {
                    let value = runtime.evaluate(expression, scope)?;
                    renderable(&value, rendering)?;
                    output.push_str(&value.to_string());
                }
            }
        }

        Ok(Value::String(output))
    }
}

fn renderable(value: &Value, rendering: Rendering) -> Result<()> {
    match rendering {
        Rendering::AnyValue => Ok(()),
        Rendering::TextOnly => match value {
            Value::List(_) => Err(Error::type_error("Cannot interpolate a list")),
            Value::Object(_) => Err(Error::type_error("Cannot interpolate an object")),
            Value::Undefined
            | Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Class(_)
            | Value::Date(_)
            | Value::Regex(_)
            | Value::Function(_) => Ok(()),
        },
    }
}

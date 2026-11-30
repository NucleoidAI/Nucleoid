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
    Text,
    Json,
}

impl Rendering {
    fn writes_json(self, value: &Value) -> bool {
        match self {
            Rendering::Text => false,
            Rendering::Json => match value {
                Value::List(_) | Value::Object(_) => true,
                Value::Undefined
                | Value::Null
                | Value::Bool(_)
                | Value::Number(_)
                | Value::String(_)
                | Value::Class(_)
                | Value::Date(_)
                | Value::Regex(_)
                | Value::Function(_) => false,
            },
        }
    }
}

impl<'a> Template<'a> {
    #[must_use]
    pub fn new(node: &'a Expr) -> Self {
        Template { node }
    }

    pub fn resolve(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Value> {
        let (parts, rendering) = match self.node {
            Expr::Template(parts) => (parts, Rendering::Text),
            Expr::Interpolated(parts) => (parts, Rendering::Json),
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
                    if rendering.writes_json(&value) {
                        runtime.write_json(&mut output, &value)?;
                    } else {
                        output.push_str(&value.to_string());
                    }
                }
            }
        }

        Ok(Value::String(output))
    }
}

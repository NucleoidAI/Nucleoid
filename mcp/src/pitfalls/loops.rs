#[cfg(test)]
mod tests;

use std::slice;

use nucleoid::Value;
use nucleoid::lang::ast::Stmt;
use nucleoid::state::State;
use nucleoid::statement;

use super::listed;
use crate::difference::is_instance;

#[derive(Debug)]
struct Loop {
    header: String,
    list: String,
}

#[derive(Debug)]
pub(crate) struct Loops(Vec<Loop>);

impl Loops {
    #[must_use]
    pub(crate) fn of(code: &str) -> Self {
        let mut loops = Vec::new();
        if let Ok(program) = statement::compile(code) {
            collect(&program.statements, &mut loops);
        }
        Self(loops)
    }

    #[must_use]
    pub(crate) fn note(&self, mut skips: impl FnMut(&str) -> bool) -> Option<String> {
        let skipping = self.0.iter().filter(|known| skips(&known.list));
        let headers = listed(skipping.map(|known| &known.header))?;
        Some(format!(
            "Skipped items: {headers}. `for` only visits instances of a class. Go through any other list with `repeat xs.length as i:` and `xs[i]`."
        ))
    }
}

#[must_use]
pub(crate) fn holds_plain_items(value: &Value, state: &State) -> bool {
    let is_visited = |item: &Value| matches!(item, Value::Object(id) if is_instance(id, state));
    matches!(value, Value::List(items) if !items.iter().all(is_visited))
}

fn collect(statements: &[Stmt], loops: &mut Vec<Loop>) {
    for statement in statements {
        match statement {
            Stmt::For {
                variable,
                iterable,
                body,
            } => {
                let list = iterable.to_string();
                loops.push(Loop {
                    header: format!("`for {variable} in {list}`"),
                    list,
                });
                collect(body, loops);
            }
            Stmt::Block(body)
            | Stmt::Together(body)
            | Stmt::While { body, .. }
            | Stmt::When { body, .. }
            | Stmt::Repeat { body, .. }
            | Stmt::RepeatAs { body, .. }
            | Stmt::RepeatUntil { body, .. }
            | Stmt::Suppose { body, .. } => collect(body, loops),
            Stmt::If {
                consequent,
                alternate,
                ..
            } => {
                collect(consequent, loops);
                if let Some(alternate) = alternate {
                    collect(slice::from_ref(alternate.as_ref()), loops);
                }
            }
            _ => {}
        }
    }
}

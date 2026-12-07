use crate::error::Result;
use crate::lang::ast::{Expr, Stmt};
use crate::nuc::{self, Outcome, repeat};
use crate::number;
use crate::runtime::Runtime;
use crate::scope::Scope;

#[derive(Debug, Clone)]
pub struct RepeatAs {
    count: Expr,
    statements: Vec<Stmt>,
}

impl RepeatAs {
    #[must_use]
    pub(crate) fn new(count: Expr, name: &str, body: &[Stmt]) -> Self {
        let mut statements = Vec::with_capacity(body.len() + 1);
        statements.push(Stmt::Assign {
            target: Expr::Identifier(name.to_owned()),
            value: Expr::Null,
        });
        statements.extend_from_slice(body);
        RepeatAs { count, statements }
    }

    pub(crate) fn run(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let iterations = repeat::iterations(&self.count, runtime, scope)?;
        debug_assert!(matches!(self.statements.first(), Some(Stmt::Assign { .. })));

        for index in 0..iterations {
            if let Some(Stmt::Assign { value, .. }) = self.statements.first_mut() {
                *value = Expr::Number(number::from_usize(index));
            }
            if let Some(returned) = nuc::run_iteration(runtime, scope, &self.statements)? {
                return Ok(returned);
            }
        }

        Ok(Outcome::null())
    }
}

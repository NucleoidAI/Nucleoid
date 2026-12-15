use std::sync::Arc;

use super::query::expect_function;
use crate::error::Result;
use crate::lang::ast::Function;
use crate::runtime::Runtime;
use crate::value::Value;

impl Runtime {
    pub(super) fn take_while(
        &mut self,
        items: Vec<Value>,
        predicate: Option<Value>,
    ) -> Result<Value> {
        let function = expect_function(predicate, "takeWhile")?;
        let mut taken = items;
        let run = self.leading_run_length(&taken, &function)?;
        taken.truncate(run);
        Ok(Value::List(taken))
    }

    pub(super) fn drop_while(
        &mut self,
        items: Vec<Value>,
        predicate: Option<Value>,
    ) -> Result<Value> {
        let function = expect_function(predicate, "dropWhile")?;
        let run = self.leading_run_length(&items, &function)?;
        Ok(Value::List(items.into_iter().skip(run).collect()))
    }

    fn leading_run_length(&mut self, items: &[Value], function: &Arc<Function>) -> Result<usize> {
        let mut run = 0_usize;

        for item in items {
            if !self.accepts(function, item)? {
                break;
            }
            run += 1;
        }

        debug_assert!(run <= items.len());
        Ok(run)
    }
}

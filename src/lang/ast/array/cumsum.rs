use super::query::optional_selector;
use crate::error::Result;
use crate::runtime::Runtime;
use crate::value::Value;

impl Runtime {
    pub(super) fn running_totals(
        &mut self,
        items: Vec<Value>,
        predicate: Option<Value>,
    ) -> Result<Value> {
        let selector = optional_selector(predicate, "cumsum")?;
        let count = items.len();
        let mut totals = Vec::with_capacity(count);
        let mut total = 0.0;
        let mut undefined = false;

        for item in items {
            let value = match &selector {
                Some(function) => self.invoke(function, &[item])?,
                None => item,
            };
            undefined |= value.is_undefined();
            total += value.to_number();
            totals.push(if undefined {
                Value::Undefined
            } else {
                Value::Number(total)
            });
        }

        debug_assert_eq!(totals.len(), count);
        Ok(Value::List(totals))
    }
}

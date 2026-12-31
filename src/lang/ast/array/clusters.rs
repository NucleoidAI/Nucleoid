use std::collections::VecDeque;
use std::mem;
use std::slice;
use std::sync::Arc;

use super::query::expect_function;
use crate::error::Result;
use crate::lang::ast::Function;
use crate::runtime::Runtime;
use crate::value::Value;

#[must_use]
fn gathered(items: Vec<Value>, labels: Vec<usize>) -> Value {
    debug_assert_eq!(items.len(), labels.len());
    let mut clusters: Vec<Vec<Value>> = Vec::new();

    for (item, label) in items.into_iter().zip(labels) {
        debug_assert!(label <= clusters.len());
        match clusters.get_mut(label) {
            Some(cluster) => cluster.push(item),
            None => clusters.push(vec![item]),
        }
    }

    Value::List(clusters.into_iter().map(Value::List).collect())
}

impl Runtime {
    pub(super) fn cluster_items(
        &mut self,
        items: Vec<Value>,
        predicate: Option<Value>,
    ) -> Result<Value> {
        let function = expect_function(predicate, "clusters")?;
        let labels = if function.takes_two_arguments() {
            self.linked_labels(&items, &function)?
        } else {
            self.keyed_labels(&items, &function)?
        };
        Ok(gathered(items, labels))
    }

    fn keyed_labels(&mut self, items: &[Value], function: &Arc<Function>) -> Result<Vec<usize>> {
        let keys = items
            .iter()
            .map(|item| self.invoke(function, slice::from_ref(item)))
            .collect::<Result<Vec<Value>>>()?;
        Ok(self.kept_positions(keys))
    }

    fn linked_labels(&mut self, items: &[Value], function: &Arc<Function>) -> Result<Vec<usize>> {
        let mut labels = vec![0; items.len()];
        let mut apart: VecDeque<(&Value, &mut usize)> = items.iter().zip(&mut labels).collect();
        let mut clusters = 0;

        while let Some(first) = apart.pop_front() {
            let mut reached = VecDeque::from([first]);

            while let Some((item, label)) = reached.pop_front() {
                *label = clusters;
                for (other, other_label) in mem::take(&mut apart) {
                    if self.linked(function, item, other)? {
                        reached.push_back((other, other_label));
                    } else {
                        apart.push_back((other, other_label));
                    }
                }
            }

            clusters += 1;
        }

        Ok(labels)
    }

    fn linked(&mut self, function: &Arc<Function>, left: &Value, right: &Value) -> Result<bool> {
        let mut pair = [left.clone(), right.clone()];
        if self.invoke(function, &pair)?.truthy() {
            return Ok(true);
        }
        pair.reverse();
        Ok(self.invoke(function, &pair)?.truthy())
    }
}

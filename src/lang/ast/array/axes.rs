use std::vec::IntoIter;

use super::stepped::{Step, stepped};
use crate::error::Result;
use crate::lang::ast::{Axis, Expr};
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

enum Taken {
    Index(Value),
    Slice {
        start: Option<Value>,
        end: Option<Value>,
        step: Step,
    },
}

enum Descent {
    Leaf(Value),
    Fan { items: Vec<Value>, axis: usize },
}

struct Frame {
    pending: IntoIter<Value>,
    axis: usize,
    done: Vec<Value>,
}

impl Frame {
    fn new(items: Vec<Value>, axis: usize) -> Self {
        Frame {
            done: Vec::with_capacity(items.len()),
            pending: items.into_iter(),
            axis,
        }
    }
}

fn items(value: Value) -> Option<Vec<Value>> {
    match value {
        Value::List(items) => Some(items),
        Value::String(string) => Some(
            string
                .chars()
                .map(|character| Value::String(character.to_string()))
                .collect(),
        ),
        _ => None,
    }
}

impl Runtime {
    pub(crate) fn evaluate_subscript(
        &mut self,
        object: &Expr,
        axes: &[Axis],
        scope: &mut Scope,
    ) -> Result<Value> {
        let base = match axes.first() {
            Some(Axis::Index(_)) | None => self.evaluate(object, scope)?,
            Some(Axis::Slice { .. } | Axis::SteppedSlice { .. }) => {
                self.slice_base(object, scope)?
            }
        };
        let mut taken = Vec::with_capacity(axes.len());
        for axis in axes {
            taken.push(self.take(axis, scope)?);
        }
        Ok(self.apply(base, &taken))
    }

    fn take(&mut self, axis: &Axis, scope: &mut Scope) -> Result<Taken> {
        let (start, end, step) = match axis {
            Axis::Index(index) => return Ok(Taken::Index(self.evaluate(index, scope)?)),
            Axis::Slice { start, end } => (start.as_deref(), end.as_deref(), None),
            Axis::SteppedSlice { start, end, step } => {
                (start.as_deref(), end.as_deref(), step.as_deref())
            }
        };
        let start = self.slice_part(start, scope)?;
        let end = self.slice_part(end, scope)?;
        let step = Step::of(self.slice_part(step, scope)?.as_ref())?;
        Ok(Taken::Slice { start, end, step })
    }

    fn apply(&mut self, base: Value, taken: &[Taken]) -> Value {
        let mut frames: Vec<Frame> = Vec::new();
        let mut next = Some((base, 0));
        loop {
            let leaf = match next.take() {
                Some((item, axis)) => match self.descend(item, axis, taken) {
                    Descent::Leaf(leaf) => Some(leaf),
                    Descent::Fan { items, axis } => {
                        frames.push(Frame::new(items, axis));
                        None
                    }
                },
                None => None,
            };
            let Some(frame) = frames.last_mut() else {
                debug_assert!(leaf.is_some());
                return leaf.unwrap_or(Value::Undefined);
            };
            if let Some(leaf) = leaf {
                frame.done.push(leaf);
            }
            if let Some(item) = frame.pending.next() {
                next = Some((item, frame.axis));
                continue;
            }
            let list = Value::List(std::mem::take(&mut frame.done));
            frames.pop();
            match frames.last_mut() {
                Some(parent) => parent.done.push(list),
                None => return list,
            }
        }
    }

    fn descend(&mut self, mut value: Value, from: usize, taken: &[Taken]) -> Descent {
        if from > 0 {
            self.note_nullish(&value);
        }
        for (position, axis) in taken.iter().enumerate().skip(from) {
            let (start, end, step) = match axis {
                Taken::Index(key) => {
                    value = self.read_index(&value, key);
                    continue;
                }
                Taken::Slice { start, end, step } => (start, end, *step),
            };
            let sliced = stepped(
                self.population_of(value),
                start.as_ref(),
                end.as_ref(),
                step,
            );
            if position + 1 == taken.len() {
                return Descent::Leaf(sliced);
            }
            return match items(sliced) {
                Some(items) => Descent::Fan {
                    items,
                    axis: position + 1,
                },
                None => Descent::Leaf(Value::Undefined),
            };
        }
        Descent::Leaf(value)
    }
}

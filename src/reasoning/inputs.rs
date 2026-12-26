use std::collections::HashMap;

use super::{Ranked, Selection};
use crate::graph::NodeKey;

impl Selection {
    pub(super) fn frontier_mask(&self) -> Vec<bool> {
        let selected = self.members();
        self.steps
            .iter()
            .map(|step| step.from.iter().any(|input| !selected.contains(input)))
            .collect()
    }

    pub(super) fn sibling_mask(&self) -> Vec<bool> {
        let step_count = self.steps.len();
        if step_count < 2 {
            return vec![false; step_count];
        }

        let mut first_reader: HashMap<&NodeKey, usize> = HashMap::new();
        let mut mask = Vec::with_capacity(step_count);
        for step in &self.steps {
            let mut shared = false;
            for input in &step.from {
                let first = *first_reader.entry(input).or_insert(mask.len());
                if let Some(earlier) = mask.get_mut(first) {
                    *earlier = true;
                    shared = true;
                }
            }
            mask.push(shared);
        }
        mask
    }

    pub(super) fn masked(mut self, select: impl FnOnce(&Self) -> Vec<bool>) -> Self {
        let mask = select(&self);
        retain_marked(&mut self.steps, &mask);
        self
    }
}

impl Ranked {
    pub(super) fn masked(mut self, select: impl FnOnce(&Selection) -> Vec<bool>) -> Self {
        let mask = select(&self.selection);
        retain_marked(&mut self.selection.steps, &mask);
        retain_marked(&mut self.distances, &mask);
        self
    }
}

fn retain_marked<T>(items: &mut Vec<T>, mask: &[bool]) {
    debug_assert_eq!(items.len(), mask.len());
    let mut keep = mask.iter().copied();
    items.retain(|_| keep.next() == Some(true));
}

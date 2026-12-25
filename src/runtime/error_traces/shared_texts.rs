use std::collections::HashSet;
use std::sync::Arc;

const MIN_SWEEP_SIZE: usize = 256;

#[derive(Debug, Clone, Default)]
pub(super) struct SharedTexts {
    known: HashSet<Arc<str>>,
    kept: usize,
}

impl SharedTexts {
    #[must_use]
    pub(super) fn share(&mut self, text: &str) -> Arc<str> {
        if let Some(known) = self.known.get(text) {
            return Arc::clone(known);
        }
        if self.known.len() >= MIN_SWEEP_SIZE.max(2 * self.kept) {
            self.release_unused();
        }
        let shared: Arc<str> = Arc::from(text);
        self.known.insert(Arc::clone(&shared));
        shared
    }

    fn release_unused(&mut self) {
        self.known.retain(|text| Arc::strong_count(text) > 1);
        self.kept = self.known.len();
    }

    pub(super) fn clear(&mut self) {
        self.known.clear();
        self.kept = 0;
    }
}

#[cfg(test)]
mod tests;

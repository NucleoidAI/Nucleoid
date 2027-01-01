use std::iter;

#[derive(Debug, Clone)]
pub(crate) struct Splice<T> {
    at: usize,
    removed: usize,
    inserted: Vec<T>,
}

impl<T: Clone> Splice<T> {
    pub(crate) fn append(length: usize, inserted: Vec<T>) -> Self {
        Splice {
            at: length,
            removed: 0,
            inserted,
        }
    }

    pub(crate) fn remove_first(length: usize) -> Self {
        Splice {
            at: 0,
            removed: length.min(1),
            inserted: Vec::new(),
        }
    }

    pub(crate) fn remove_last(length: usize) -> Self {
        Splice {
            at: length.saturating_sub(1),
            removed: length.min(1),
            inserted: Vec::new(),
        }
    }

    pub(crate) fn between(
        before: &[T],
        after: &[T],
        same: impl Fn(&T, &T) -> bool,
    ) -> Option<Self> {
        let start = shared(before.iter(), after.iter(), &same);
        let end = if start < before.len().min(after.len()) {
            shared(before.iter().rev(), after.iter().rev(), &same)
        } else {
            0
        };
        if end > start {
            Some(Splice::keep_end(before, after, end))
        } else {
            (start > 0).then(|| Splice::keep_start(before, after, start))
        }
    }

    fn keep_start(before: &[T], after: &[T], kept: usize) -> Self {
        Splice {
            at: kept,
            removed: before.len() - kept,
            inserted: after.get(kept..).unwrap_or_default().to_vec(),
        }
    }

    fn keep_end(before: &[T], after: &[T], kept: usize) -> Self {
        Splice {
            at: 0,
            removed: before.len() - kept,
            inserted: after.get(..after.len() - kept).unwrap_or_default().to_vec(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.removed == 0 && self.inserted.is_empty()
    }

    pub(crate) fn changed_in<'s>(&'s self, items: &'s [T]) -> impl Iterator<Item = &'s T> {
        let removed = items.iter().skip(self.at).take(self.removed);
        removed.chain(&self.inserted)
    }

    pub(crate) fn apply(self, items: &mut Vec<T>) {
        debug_assert!(self.at == 0 || self.at + self.removed == items.len());
        let start = self.at.min(items.len());
        let end = (start + self.removed).min(items.len());
        items.splice(start..end, self.inserted);
    }

    pub(crate) fn rebuild<'s>(
        whole: &'s [T],
        splices: impl DoubleEndedIterator<Item = &'s Splice<T>>,
    ) -> Vec<T>
    where
        T: 's,
    {
        Splice::parts(whole, splices).concat()
    }

    pub(crate) fn rebuilds_to<'s>(
        whole: &'s [T],
        splices: impl DoubleEndedIterator<Item = &'s Splice<T>>,
        items: &[T],
        same: impl Fn(&[T], &[T]) -> bool,
    ) -> bool
    where
        T: 's,
    {
        let mut rest = items;
        for part in Splice::parts(whole, splices) {
            let Some((start, after)) = rest.split_at_checked(part.len()) else {
                return false;
            };
            if !same(part, start) {
                return false;
            }
            rest = after;
        }
        rest.is_empty()
    }

    fn parts<'s>(
        whole: &'s [T],
        splices: impl DoubleEndedIterator<Item = &'s Splice<T>>,
    ) -> Vec<&'s [T]>
    where
        T: 's,
    {
        let (mut start, mut end) = (0, usize::MAX);
        let (mut front, mut back) = (Vec::new(), Vec::new());
        for splice in splices.rev() {
            let inserted = splice.inserted.as_slice();
            if splice.at == 0 {
                front.push(part(inserted, start, end));
                start = start.saturating_sub(inserted.len()) + splice.removed;
                end = end
                    .saturating_sub(inserted.len())
                    .saturating_add(splice.removed);
            } else {
                let from = start.saturating_sub(splice.at);
                let to = end.saturating_sub(splice.at);
                back.push(part(inserted, from, to));
                start = start.min(splice.at);
                end = end.min(splice.at);
            }
        }
        front.push(part(whole, start, end));
        front.extend(back.into_iter().rev());
        front
    }
}

impl Splice<u8> {
    pub(crate) fn between_texts(before: &str, after: &str) -> Option<Self> {
        let kept = before.len().min(after.len());
        let (old, new) = (before.as_bytes(), after.as_bytes());
        if kept == 0 {
            None
        } else if after.starts_with(before) || before.starts_with(after) {
            Some(Splice::keep_start(old, new, kept))
        } else if after.ends_with(before) || before.ends_with(after) {
            Some(Splice::keep_end(old, new, kept))
        } else {
            None
        }
    }
}

fn shared<'v, T: 'v>(
    left: impl Iterator<Item = &'v T>,
    right: impl Iterator<Item = &'v T>,
    same: impl Fn(&T, &T) -> bool,
) -> usize {
    iter::zip(left, right)
        .take_while(|(left, right)| same(left, right))
        .count()
}

fn part<T>(items: &[T], start: usize, end: usize) -> &[T] {
    items.get(start..end.min(items.len())).unwrap_or_default()
}

#[cfg(test)]
mod tests;

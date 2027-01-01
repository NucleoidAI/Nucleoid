//! The propagation queue: what is waiting to be re-evaluated, and the loop that
//! works through it.
//!
//! Propagation is a queue rather than recursion, so the length of a dependency
//! chain is not limited by the call stack.

mod events;
mod fact;

use indexmap::{IndexMap, IndexSet};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::graph::{Graph, NodeKey, NodeKind, ShapeKey};
use crate::lang::evaluation::TrackingMode;
use crate::runtime::Runtime;
use crate::runtime::error_traces::Change;
use crate::scope::Scope;
use crate::value::ObjectId;
use events::Events;

pub(crate) use fact::Fact;

/// How many statements one change may re-evaluate before the runtime decides it
/// is not settling. The dependency graph is acyclic apart from cycles of fixed
/// history anchors, which settle, but imperative rule bodies can feed changes
/// back into earlier inputs.
pub(crate) const MAX_PROPAGATION: usize = 100_000;

/// Which queued statements a statement waits for before it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wait {
    /// Every queued statement upstream of it, by any edge.
    Upstream,
    /// Only those upstream along a path that crosses an edge other than a
    /// fixed anchor, the statement itself included.
    BeyondAnchors,
}

type Entry = Reverse<(u64, NodeKey)>;

/// Statements waiting to be re-evaluated. Upstream work runs first; otherwise
/// declaration order decides which statement is next.
#[derive(Debug, Clone, Default)]
pub struct Stack {
    pending: BinaryHeap<Entry>,
    waiting: IndexMap<NodeKey, Vec<Entry>>,
    queued: IndexSet<NodeKey>,
    /// What is running right now. A statement does not re-run itself: what it
    /// writes while running is its own doing, not news to it.
    running: IndexSet<NodeKey>,
    draining: bool,
    causes: IndexMap<NodeKey, Arc<Change>>,
    events: Events,
}

impl Stack {
    #[must_use]
    pub fn new() -> Self {
        Stack::default()
    }

    pub(crate) fn nested(&self) -> Self {
        Stack {
            running: self.running.clone(),
            ..Stack::default()
        }
    }

    pub(crate) fn held(statement: NodeKey) -> Self {
        Stack {
            running: IndexSet::from([statement]),
            draining: true,
            ..Stack::default()
        }
    }

    #[must_use]
    pub fn is_draining(&self) -> bool {
        self.draining
    }

    pub(crate) fn is_running(&self, key: &NodeKey) -> bool {
        self.running.contains(key)
    }

    pub(crate) fn innermost(&self) -> Option<&NodeKey> {
        self.running.last()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.queued.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.queued.is_empty()
    }

    fn push(&mut self, sequence: u64, key: NodeKey, cause: Option<&Arc<Change>>) {
        if let Some(cause) = cause {
            self.keep_cause(&key, cause);
        }
        if self.queued.insert(key.clone()) {
            self.pending.push(Reverse((sequence, key)));
        }
        debug_assert!(self.queued.len() >= self.pending.len());
    }

    fn keep_cause(&mut self, key: &NodeKey, cause: &Arc<Change>) {
        match self.causes.get_mut(key) {
            Some(known) if known.has_the_fact_of(cause) => known.clone_from(cause),
            Some(_) => {}
            None => {
                self.causes.insert(key.clone(), Arc::clone(cause));
            }
        }
    }

    #[must_use]
    pub(crate) fn take_cause(&mut self, key: &NodeKey) -> Option<Arc<Change>> {
        self.causes.swap_remove(key)
    }

    pub(crate) fn forget_causes(&mut self) {
        self.causes.clear();
    }

    #[must_use]
    fn earliest_waiting(&self) -> Option<NodeKey> {
        self.waiting
            .values()
            .flatten()
            .map(|Reverse(entry)| entry)
            .min()
            .map(|(_, key)| key.clone())
    }

    pub(crate) fn rewired(&mut self, key: &NodeKey) {
        if self.running.last() != Some(key) {
            self.reconsider();
        }
    }

    pub(crate) fn reconsider(&mut self) {
        for (_, entries) in self.waiting.drain(..) {
            self.pending.extend(entries);
        }
        debug_assert_eq!(self.queued.len(), self.pending.len());
    }

    fn pop(&mut self, graph: &Graph) -> Result<Option<NodeKey>> {
        // Only fixed anchors can close a cycle of value edges, so queued rules
        // on one can wait for each other. When every queued rule waits, the
        // first whose every wait runs through fixed anchors alone goes next.
        // A rule that waits through any other edge keeps waiting, and when no
        // rule can go, that is a circular dependency, as before.
        let next = self.ready(graph, Wait::Upstream).or_else(|| {
            self.reconsider();
            self.ready(graph, Wait::BeyondAnchors)
        });

        if next.is_none() && !self.is_empty() {
            return Err(Error::type_error("Circular Dependency"));
        }

        Ok(next)
    }

    /// Takes the earliest queued statement that waits for no queued work.
    fn ready(&mut self, graph: &Graph, wait: Wait) -> Option<NodeKey> {
        while let Some(Reverse((sequence, key))) = self.pending.pop() {
            if let Some(turn) = graph.turn_of(&key) {
                if turn != sequence {
                    self.pending.push(Reverse((turn, key)));
                    continue;
                }
            }

            let Some(source) = self.waits_for(graph, &key, wait) else {
                self.take(&key);
                return Some(key);
            };
            self.set_aside(Reverse((sequence, key)), source);
        }

        debug_assert_eq!(
            self.queued.len(),
            self.waiting.values().map(Vec::len).sum::<usize>()
        );
        None
    }

    fn set_aside(&mut self, entry: Entry, source: &NodeKey) {
        debug_assert!(self.queued.contains(source));
        self.waiting.entry(source.clone()).or_default().push(entry);
    }

    fn waits_for<'g>(&self, graph: &'g Graph, key: &NodeKey, wait: Wait) -> Option<&'g NodeKey> {
        if self.queued.len() < 2 {
            return None;
        }
        match wait {
            Wait::Upstream => graph.queued_upstream(key, &self.queued),
            Wait::BeyondAnchors => graph.queued_beyond_anchors(key, &self.queued),
        }
    }

    fn take(&mut self, key: &NodeKey) {
        let queued = self.queued.swap_remove(key);
        debug_assert!(queued);
        if let Some(released) = self.waiting.swap_remove(key) {
            self.pending.extend(released);
        }
    }

    fn clear(&mut self) {
        self.pending.clear();
        self.waiting.clear();
        self.queued.clear();
        self.events.clear();
        self.forget_causes();
    }
}

impl Runtime {
    /// Explicit assignments still trigger their rules. Inside a cascade, an
    /// unchanged value must not keep feedback rules waking each other.
    pub(crate) fn queue_change(&mut self, fact: Fact<'_>, changed: bool) {
        if self.stack.is_draining() {
            self.note_compared(fact);
            if !changed {
                return;
            }
        }
        self.queue_readers(&fact.node(), fact);
    }

    pub(crate) fn propagate_change(&mut self, fact: Fact<'_>, changed: bool) -> Result<()> {
        self.queue_change(fact, changed);
        self.drain_pending()
    }

    pub(crate) fn propagate_population(&mut self, class: &str, member: Fact<'_>) -> Result<()> {
        self.queue_readers(&NodeKey::class(class), member);
        self.drain_pending()
    }

    /// Notes that everything reading `key` is now out of date. The work is done
    /// by whoever is draining the queue, which keeps propagation flat however
    /// long the chain is.
    pub(crate) fn propagate(&mut self, key: &NodeKey) -> Result<()> {
        self.queue_dependents(key);
        self.drain_pending()
    }

    pub(crate) fn propagate_definition(&mut self, name: &str) -> Result<()> {
        let function = NodeKey::function(name);
        self.queue_shape_change(&ShapeKey::definition(name), Fact::Unvalued(&function));
        self.propagate(&function)
    }

    fn queue_dependents(&mut self, key: &NodeKey) {
        self.queue_readers(key, Fact::Unvalued(key));
    }

    fn queue_readers(&mut self, key: &NodeKey, fact: Fact<'_>) {
        let readers = self.graph.dependents_in_order(key);
        self.enqueue_all(readers, fact);
        if self.graph.has_assigners() {
            self.note_assigned(key);
            self.queue_shape_change(&ShapeKey::value_of(key), fact);
        }
    }

    pub(crate) fn queue_shape_change(&mut self, source: &ShapeKey, fact: Fact<'_>) {
        let observers = self.graph.shape_dependents(source).cloned().collect();
        self.enqueue_all(observers, fact);
    }

    pub(crate) fn queue_name_removal(&mut self, object: &ObjectId, property: &str) {
        let slot = NodeKey::property(object, property);
        let readers = self
            .graph
            .shape_dependents(&ShapeKey::Entries(object.clone()))
            .filter(|observer| **observer != slot && self.graph.is_name_reader(object, observer))
            .cloned()
            .collect();
        self.enqueue_all(readers, Fact::Property(object, property));
    }

    fn enqueue_all(&mut self, keys: Vec<NodeKey>, fact: Fact<'_>) {
        if keys.is_empty() {
            return;
        }
        let cause = self.traced_change(fact);
        for key in keys {
            self.enqueue(key, cause.as_ref());
        }
    }

    pub(crate) fn drain_pending(&mut self) -> Result<()> {
        if self.stack.is_draining() || self.stack.is_empty() {
            return Ok(());
        }

        let deleted = self.deleted.clone();
        self.stack.events.begin_drain();
        self.stack.draining = true;
        self.inquiries.begin_rounds();
        let result = self.drain();
        self.stack.draining = false;
        self.deleted = deleted;

        if result.is_err() {
            self.stack.clear();
        }

        result
    }

    fn enqueue(&mut self, key: NodeKey, cause: Option<&Arc<Change>>) {
        if self.keeps_its_answer(&key) {
            self.tracking.note_kept(key);
            return;
        }
        if self.stack.is_running(&key) {
            return;
        }

        let (sequence, kind) = self
            .graph
            .retrieve(&key)
            .map_or((u64::MAX, NodeKind::Pending), |node| {
                (node.sequence, node.kind)
            });

        if kind == NodeKind::When {
            self.stack.await_test(sequence, key, cause);
        } else {
            let turn = self.graph.turn_of(&key).unwrap_or(sequence);
            self.stack.push(turn, key, cause);
        }
    }

    /// Re-evaluates ready work in declaration order, waiting for queued upstream
    /// changes. A statement re-run here may queue more work, which this same loop
    /// picks up.
    fn drain(&mut self) -> Result<()> {
        while let Some(dependent) = self.next_queued()? {
            let evaluating = self.begin_rerun(&dependent);
            let result = self
                .count_reevaluation()
                .and_then(|()| self.rerun_queued(&dependent));
            self.end_evaluation(evaluating, result)?;
        }

        Ok(())
    }

    fn next_queued(&mut self) -> Result<Option<NodeKey>> {
        let next = self.stack.pop(&self.graph);
        if next.is_ok() {
            return next;
        }
        let evaluating = self
            .stack
            .earliest_waiting()
            .and_then(|key| self.begin_rerun(&key));
        self.end_evaluation(evaluating, next)
    }

    fn rerun_queued(&mut self, dependent: &NodeKey) -> Result<()> {
        let Some(node) = self.graph.retrieve(dependent) else {
            return Ok(());
        };

        let Some(mut nuc) = node.node.clone() else {
            return Ok(());
        };
        let instance = node.instance.clone();
        let inquiry = self.inquiries.wake();

        let started = self.stack.running.insert(dependent.clone());
        debug_assert!(started);

        let mut scope = Scope::new();
        scope.set_instance(instance.clone());

        let nested = self.suspend_imperative();
        if let Some(instance) = &instance {
            self.instances.push(instance.clone());
        }
        let had_null = self.null_read;
        let aside = self.tracking.set_aside(dependent, instance.as_ref());
        let result = self.with_tracking(TrackingMode::Isolated, |runtime| {
            runtime.rerun(&mut nuc, &mut scope)
        });
        self.tracking.resume(aside);
        if self.null_read && !had_null {
            self.null_read = self.tracking.hears_null_of(dependent);
        }
        self.inquiries.resume(inquiry);
        if instance.is_some() {
            let applied = self.instances.pop();
            debug_assert_eq!(applied, instance);
        }
        self.restore_imperative(nested);

        let finished = self.stack.running.shift_remove(dependent);
        debug_assert!(finished);
        result.map(|_| ())
    }

    /// Re-runs everything that read what was just removed. Each dependent finds
    /// the name undefined, settles to null, and passes that on to its own
    /// dependents, so a whole chain clears.
    pub(crate) fn cascade_removal(&mut self, key: &NodeKey) -> Result<()> {
        self.deleted.insert(key.clone());
        let outermost = !self.stack.is_draining();
        let result = self.propagate_change(Fact::Removed(key), true);

        // Only the run that actually drained the queue is finished with it; a
        // nested deletion leaves the name undefined until the outer drain ends.
        if outermost {
            self.deleted.shift_remove(key);
        }

        result
    }
}

#[cfg(test)]
mod tests;

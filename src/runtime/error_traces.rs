mod extent;
mod shared_texts;
mod walk;

use std::borrow::Cow;
use std::mem;
use std::sync::Arc;

use crate::error::Result;
use crate::graph::NodeKey;
use crate::lang::ast::{Expr, Stmt};
use crate::nuc::Nuc;
use crate::nuc::r#if::Identity;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::stack::Fact;
use crate::value::{ObjectId, Value};
use shared_texts::SharedTexts;

#[derive(Debug, Clone, Default)]
pub(super) struct ErrorTraces {
    enabled: bool,
    current: Option<Arc<Evaluation>>,
    unprepared_depth: Option<usize>,
    texts: SharedTexts,
}

#[derive(Debug, Clone)]
struct Evaluation {
    rule: Rule,
    reason: Option<Reason>,
}

#[derive(Debug, Clone)]
struct Rule {
    node: Arc<str>,
    text: Arc<str>,
}

#[derive(Debug, Clone)]
enum Reason {
    Change(Arc<Change>),
    Within(Arc<Evaluation>),
}

#[derive(Debug, Clone)]
pub(crate) struct Change {
    node: Arc<str>,
    value: Option<Value>,
    maker: Option<Arc<Evaluation>>,
}

#[derive(Debug)]
#[must_use]
pub(crate) struct Evaluating {
    outer: Option<Arc<Evaluation>>,
    unprepared_depth: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Occasion {
    Creation,
    Declaration,
}

#[derive(Debug, Clone, Copy)]
enum Applied<'rule> {
    Property(&'rule str, &'rule Expr),
    If(Identity<'rule>),
    When(&'rule Expr),
    Block(&'rule [Stmt]),
}

impl Drop for Evaluation {
    fn drop(&mut self) {
        let mut reason = self.reason.take();
        while let Some(released) = reason {
            let earlier = match released {
                Reason::Change(change) => Arc::into_inner(change).and_then(|change| change.maker),
                Reason::Within(enclosing) => Some(enclosing),
            };
            reason = earlier
                .and_then(Arc::into_inner)
                .and_then(|mut evaluation| evaluation.reason.take());
        }
    }
}

impl Change {
    #[must_use]
    pub(crate) fn has_the_fact_of(&self, other: &Change) -> bool {
        self.node == other.node
    }
}

impl ErrorTraces {
    fn begin(&mut self, evaluation: Evaluation, unprepared_depth: Option<usize>) -> Evaluating {
        Evaluating {
            outer: self.current.replace(Arc::new(evaluation)),
            unprepared_depth: mem::replace(&mut self.unprepared_depth, unprepared_depth),
        }
    }

    fn share_rule(&mut self, node: &NodeKey, text: &str) -> Rule {
        Rule {
            node: self.texts.share(node.as_str()),
            text: self.texts.share(text),
        }
    }
}

impl<'rule> Applied<'rule> {
    #[must_use]
    fn written(statement: &'rule Stmt, runtime: &Runtime, instance: &ObjectId) -> Option<Self> {
        match statement {
            Stmt::Assign {
                target: Expr::Member { property, .. },
                value,
            } => Some(Applied::Property(property, value)),
            Stmt::If { .. } => Identity::written(statement, runtime, instance).map(Applied::If),
            Stmt::When { condition, .. } => Some(Applied::When(condition)),
            Stmt::Block(statements) => Some(Applied::Block(statements)),
            _ => None,
        }
    }

    #[must_use]
    fn prepared(nuc: &'rule Nuc) -> Option<Self> {
        match nuc {
            Nuc::Property(property) => Some(Applied::Property(&property.name, &property.value)),
            Nuc::If(rule) => Some(Applied::If(rule.identity())),
            Nuc::Block(block) => Some(Applied::Block(&block.statements)),
            _ => None,
        }
    }
}

impl Runtime {
    pub fn set_error_traces(&mut self, enabled: bool) {
        self.traces.enabled = enabled;
    }

    #[must_use]
    pub fn error_traces(&self) -> bool {
        self.traces.enabled
    }

    pub(super) fn forget_changes(&mut self) {
        debug_assert!(self.traces.current.is_none());
        debug_assert!(self.traces.unprepared_depth.is_none());
        self.stack.forget_causes();
        self.traces.texts.clear();
    }

    #[must_use]
    pub(crate) fn traced_change(&mut self, fact: Fact<'_>) -> Option<Arc<Change>> {
        self.traces.enabled.then(|| self.note_change(fact))
    }

    fn note_change(&mut self, fact: Fact<'_>) -> Arc<Change> {
        Arc::new(Change {
            node: self.traces.texts.share(fact.node().as_str()),
            value: fact
                .value(&self.state)
                .filter(|value| extent::may_fit(value))
                .map(Cow::into_owned),
            maker: self.traces.current.clone(),
        })
    }

    #[must_use]
    pub(crate) fn present_cause(&self) -> Option<Arc<Change>> {
        match &self.traces.current.as_ref()?.reason {
            Some(Reason::Change(change)) => Some(Arc::clone(change)),
            _ => None,
        }
    }

    #[must_use]
    pub(crate) fn begin_rerun(&mut self, node: &NodeKey) -> Option<Evaluating> {
        self.traces.enabled.then(|| self.enter_rerun(node))
    }

    #[inline(never)]
    fn enter_rerun(&mut self, node: &NodeKey) -> Evaluating {
        let text = self.rule_text(node);
        let evaluation = Evaluation {
            rule: self.traces.share_rule(node, &text),
            reason: self.stack.take_cause(node).map(Reason::Change),
        };
        self.traces.begin(evaluation, None)
    }

    #[must_use]
    pub(crate) fn begin_application(
        &mut self,
        statement: &Stmt,
        instance: &ObjectId,
        occasion: Occasion,
    ) -> Option<Evaluating> {
        if !self.traces.enabled {
            return None;
        }
        let applied = Applied::written(statement, self, instance)?;
        Some(self.enter_application(applied, instance, occasion))
    }

    #[inline(never)]
    fn enter_application(
        &mut self,
        applied: Applied<'_>,
        instance: &ObjectId,
        occasion: Occasion,
    ) -> Evaluating {
        let reason = match occasion {
            Occasion::Creation => {
                let creation = self.note_change(Fact::Instance(instance.as_str()));
                Some(Reason::Change(creation))
            }
            Occasion::Declaration => self.traces.current.clone().map(Reason::Within),
        };
        let evaluation = Evaluation {
            rule: self.applied_rule(applied, instance),
            reason,
        };
        self.traces.begin(evaluation, Some(self.depth + 1))
    }

    fn applied_rule(&mut self, applied: Applied<'_>, instance: &ObjectId) -> Rule {
        let (node, text) = match applied {
            Applied::Property(name, value) => (
                NodeKey::property(instance, name),
                Some(self.property_rule(instance, name, value)),
            ),
            Applied::If(rule) => (rule.key_at(self, instance), None),
            Applied::When(condition) => (NodeKey::event(condition, Some(instance)), None),
            Applied::Block(statements) => (NodeKey::block(statements, Some(instance)), None),
        };
        let text = text.as_deref().unwrap_or(node.as_str());
        self.traces.share_rule(&node, text)
    }

    pub(super) fn name_prepared_rule(&mut self, nuc: &Nuc, scope: &Scope) {
        if self.traces.unprepared_depth == Some(self.depth) {
            self.traces.unprepared_depth = None;
            if let (Some(applied), Some(instance)) = (Applied::prepared(nuc), scope.instance()) {
                self.rename_evaluation(applied, instance);
            }
        }
    }

    #[inline(never)]
    fn rename_evaluation(&mut self, applied: Applied<'_>, instance: &ObjectId) {
        let rule = self.applied_rule(applied, instance);
        debug_assert!(self.traces.current.is_some());
        if let Some(current) = &mut self.traces.current {
            Arc::make_mut(current).rule = rule;
        }
    }

    pub(crate) fn end_evaluation<T>(
        &mut self,
        evaluating: Option<Evaluating>,
        result: Result<T>,
    ) -> Result<T> {
        let Some(evaluating) = evaluating else {
            return result;
        };
        debug_assert!(result.is_err() || self.traces.unprepared_depth.is_none());
        self.traces.unprepared_depth = evaluating.unprepared_depth;
        let ended = mem::replace(&mut self.traces.current, evaluating.outer);
        debug_assert!(ended.is_some());
        match (result, ended) {
            (Err(error), Some(ended)) => Err(self.explained(error, &ended)),
            (result, _) => result,
        }
    }
}

#[cfg(test)]
mod tests;

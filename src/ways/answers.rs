use std::collections::HashSet;
use std::mem;
use std::sync::Arc;

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::effects::Effects;
use super::env::Env;
use super::footprint::Footprint;
use super::observe::Seen;
use super::region::Back;
use super::slot::Slot;
use crate::error::Result;
use crate::expression::visit_children;
use crate::graph::{NodeKey, ShapeKey};
use crate::lang::ast::Expr;
use crate::lang::evaluation::Quiet;
use crate::nuc::Nuc;
use crate::reasoning::Stage;

#[derive(Debug, Clone, Default)]
pub(super) struct Kept {
    pub answers: IndexSet<NodeKey>,
    pub nulled: IndexSet<NodeKey>,
    pub circular_from: Option<usize>,
    assigned: IndexSet<NodeKey>,
    has_changes: bool,
}

#[derive(Debug, Default)]
pub(super) struct Nulls {
    pub muted: Arc<IndexSet<NodeKey>>,
    heard: HashSet<NodeKey>,
}

impl Kept {
    #[must_use]
    pub(super) fn beside(quiet: Quiet, has_changes: bool) -> Self {
        Kept {
            answers: quiet.kept,
            nulled: quiet.nulled,
            circular_from: None,
            has_changes: has_changes || !quiet.assigned.is_empty(),
            assigned: quiet.assigned,
        }
    }

    #[must_use]
    pub(super) fn is_circular(&self) -> bool {
        self.circular_from.is_some()
    }

    #[must_use]
    pub(super) fn leaves_the_value(&self) -> bool {
        self.answers.is_empty() || !self.has_changes && !self.is_circular()
    }
}

fn add_goals_of<'e>(expression: &'e Expr, goals: &mut Vec<&'e Expr>) {
    if let Expr::Reason {
        stage: Stage::Ways,
        source,
    } = expression
    {
        goals.push(source);
    }
    visit_children(expression, &mut |child| add_goals_of(child, goals));
}

#[must_use]
pub(super) fn asks(expression: &Expr) -> bool {
    let mut found = matches!(
        expression,
        Expr::Reason {
            stage: Stage::Ways,
            ..
        }
    );
    visit_children(expression, &mut |child| found = found || asks(child));
    found
}

impl Query<'_> {
    fn circle_through(&mut self, answer: &NodeKey) -> Result<Option<Arc<Footprint>>> {
        if !self.runtime.graph.asks_ways(answer) {
            return Ok(None);
        }
        let ground = self.ground_of(answer)?;
        Ok(ground.has(answer).then_some(ground))
    }

    pub(super) fn ground_of(&mut self, statement: &NodeKey) -> Result<Arc<Footprint>> {
        if let Some(known) = self.grounds.get(statement) {
            return Ok(known.clone());
        }
        let asked = self.question_of(statement);
        let ground = self.without_edges(|query| {
            let read = match &asked {
                Some((expression, env)) => query.footprint_of(expression, *env)?,
                None => query.footprint_of_node(statement)?,
            };
            query.follow_back(read, Back::ThroughEverything)
        })?;
        self.record.shapes.insert(ShapeKey::rules_of(statement));
        let ground = Arc::new(ground);
        self.grounds.insert(statement.clone(), ground.clone());
        Ok(ground)
    }

    fn question_of(&mut self, statement: &NodeKey) -> Option<(Expr, Id<Env>)> {
        let node = self.runtime.graph.retrieve(statement)?;
        let expression = match &node.node {
            Some(Nuc::Variable(variable)) => &variable.value,
            Some(Nuc::Property(property)) => &property.value,
            _ => return None,
        };
        let asked = asks(expression).then(|| expression.clone())?;
        let instance = node.instance.clone();
        Some((asked, self.rule_env(statement, instance.as_ref())))
    }

    pub(super) fn without_edges<T>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let reads = mem::take(&mut self.record.reads);
        let result = operation(self);
        let observed = mem::replace(&mut self.record.reads, reads);
        let values = observed.iter().map(ShapeKey::value_of);
        self.record.shapes.extend(values);
        result
    }

    pub(super) fn evaluated(&mut self, expression: &Expr, env: Id<Env>) -> Result<Seen> {
        loop {
            let seen = self.observing(env, |runtime, scope| runtime.evaluate(expression, scope))?;
            if !self.mutes_any(&seen.kept.nulled)? {
                return Ok(seen);
            }
        }
    }

    fn mutes_any(&mut self, nulled: &IndexSet<NodeKey>) -> Result<bool> {
        let mut has_new = false;
        for statement in nulled {
            if self.nulls.heard.contains(statement) {
                continue;
            }
            if self.decides_its_answer(statement)? {
                has_new |= Arc::make_mut(&mut self.nulls.muted).insert(statement.clone());
            } else {
                self.nulls.heard.insert(statement.clone());
            }
        }
        Ok(has_new)
    }

    fn has_queries(&mut self) -> bool {
        let has_queries = self.runtime.graph.has_queries();
        if !has_queries {
            self.record.shapes.insert(ShapeKey::first_query());
        }
        has_queries
    }

    fn decides_its_answer(&mut self, statement: &NodeKey) -> Result<bool> {
        if !self.has_queries() {
            return Ok(false);
        }
        let ground = self.ground_of(statement)?;
        for answer in self.answers_within(&ground)? {
            let Some((expression, _)) = self.question_of(&answer) else {
                continue;
            };
            let mut goals = Vec::new();
            add_goals_of(&expression, &mut goals);
            for goal in goals {
                let effects = self.effects_in(goal);
                if effects.is_some_and(|effects| effects.touch(&ground)) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn answers_within(&mut self, reach: &Footprint) -> Result<Vec<NodeKey>> {
        let mut within = reach.keys.clone();
        let mut writers = Vec::new();
        for key in &reach.keys {
            let reaching = self.writers_of(&Slot::at(key))?;
            writers.extend(reaching.iter().map(|(writer, _)| *writer));
        }
        for property in &reach.names {
            within.extend(self.runtime.graph.assigners().ruled(property).cloned());
            writers.extend(self.writers_through(property));
        }
        for writer in writers {
            within.insert(self.writers.get(writer)?.key.clone());
        }
        let graph = &self.runtime.graph;
        within.retain(|statement| graph.asks_ways(statement));
        let rules = within.iter().map(ShapeKey::rules_of);
        self.record.shapes.extend(rules);
        Ok(within.into_iter().collect())
    }

    fn leads_into(&mut self, statement: &NodeKey, reach: &Footprint) -> Result<bool> {
        if reach.has(statement) {
            return Ok(true);
        }
        let writer = self.writer(statement);
        let writer = writer.map(|writer| self.writers.get(writer)).transpose()?;
        Ok(writer.is_some_and(|writer| writer.writes_into(reach)))
    }

    pub(super) fn judge_answers(
        &mut self,
        seen: &mut Seen,
        expression: &Expr,
        env: Id<Env>,
    ) -> Result<()> {
        let deleted = mem::take(&mut self.runtime.deleted);
        let judged = self.judge_kept(seen, expression, env);
        self.runtime.deleted = deleted;
        judged
    }

    fn judge_kept(&mut self, seen: &mut Seen, expression: &Expr, env: Id<Env>) -> Result<()> {
        let woken = mem::take(&mut seen.kept.answers);
        for (place, answer) in seen.reads.iter().enumerate() {
            let Some(circle) = self.circle_through(answer)? else {
                continue;
            };
            if self.is_within(env, &circle)? {
                seen.kept.circular_from.get_or_insert(place);
                seen.kept.answers.insert(answer.clone());
            }
        }
        let effects = self.effects_in(expression);
        let assigned = mem::take(&mut seen.kept.assigned);
        let is_inert = effects.is_none() && assigned.is_empty() || !self.has_queries();
        if is_inert && woken.is_empty() {
            return Ok(());
        }
        let effects = effects.unwrap_or_default();
        let newcomers = self.newcomers;
        let is_made = |key: &NodeKey| newcomers.own(key.as_str()) || effects.replaces_owner_of(key);
        let made = woken.iter().filter(|woken| is_made(woken)).cloned();
        seen.kept.answers.extend(made);
        let is_goal = self.envs.get(env)?.statement().is_none();
        let from_outside = seen
            .evaluated()
            .filter(|key| !effects.sets(key) || is_goal && self.may_be_set(key));
        let mut read = Footprint::of(from_outside.cloned().collect());
        let turned = self.without_edges(|query| {
            read.absorb(&if is_goal {
                query.footprint_of_asked(expression, env)?
            } else {
                query.footprint_of(expression, env)?
            });
            query.turned_by(&effects.beside(&assigned), read, &woken)
        })?;
        seen.kept.answers.extend(turned);
        Ok(())
    }

    fn is_within(&mut self, env: Id<Env>, circle: &Footprint) -> Result<bool> {
        match self.envs.get(env)?.statement().cloned() {
            Some(statement) => self.leads_into(&statement, circle),
            None => Ok(false),
        }
    }

    fn turned_by(
        &mut self,
        effects: &Effects,
        read: Footprint,
        woken: &IndexSet<NodeKey>,
    ) -> Result<Vec<NodeKey>> {
        let behind = self.follow_back(read, Back::ThroughEverything)?;
        let mut turned = Vec::new();
        for answer in self.answers_within(&behind)? {
            if effects.touch(&*self.ground_of(&answer)?) {
                turned.push(answer);
            }
        }
        for statement in woken {
            if !self.runtime.graph.asks_ways(statement) && self.leads_into(statement, &behind)? {
                turned.push(statement.clone());
            }
        }
        Ok(turned)
    }
}

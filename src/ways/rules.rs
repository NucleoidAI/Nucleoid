use indexmap::IndexSet;

use super::Query;
use super::answers::asks;
use super::arena::Id;
use super::form::Form;
use super::formula::{Formula, Leaf, Shape};
use super::goal::{Goal, Offer, Rule, Step, StepKind};
use super::observe::Subject;
use super::slot::Slot;
use super::test::{Absence, Ask, Judgement, Test, complement};
use super::writers::Reach;
use crate::error::Result;
use crate::graph::NodeKey;
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::{Expr, Quantifier, UnaryOp};
use crate::nuc::Nuc;

#[derive(Debug, Clone, Copy)]
enum Own {
    Absent,
    Opaque,
    Rule(Id<Subject>),
    Recurrent(Id<Subject>),
}

impl Query<'_> {
    pub(super) fn conclude(&mut self, id: Id<Goal>) -> Result<()> {
        let goal = self.goals.get(id)?;
        if goal.concluded_when == Some(self.is_offering) {
            return Ok(());
        }
        let latch = goal.latch.clone();
        self.under(latch, |query| query.conclude_under(id))
    }

    fn conclude_under(&mut self, id: Id<Goal>) -> Result<()> {
        let goal = self.goals.get(id)?;
        let Some(slot) = goal.slot.clone() else {
            return Ok(());
        };
        let (holds, itself) = (goal.holds, goal.itself);
        let is_refused = match goal.test {
            Test::Unknown(Absence::Kept) | Test::Spoiled(Absence::Kept) => !holds,
            Test::Spoiled(Absence::Asked) => self.is_undefined(&slot.key),
            Test::Unknown(Absence::Asked) | Test::Ask { .. } => false,
        };
        let ask = Ask {
            test: goal.test.through_rule(),
            judgement: Judgement::Strict,
        };
        let mut rules = Vec::new();
        let mut is_derived = false;
        let own = self.own_rule(&slot)?;
        let writers = self.writers_of(&slot)?;
        if let Own::Rule(subject) | Own::Recurrent(subject) = own {
            self.runtime.spend_step()?;
            let formula = self.pursue(subject, &ask)?;
            is_derived = self.holds_now(subject, &ask)? == holds;
            let kind = StepKind::Rule {
                author: slot.key.clone(),
                slot: slot.clone(),
                may_be_stated: false,
                latches: false,
            };
            rules.push(self.rule_step(kind, IndexSet::new(), itself, formula));
        }
        let derived = rules.len();
        let may_be_stated = derived == 0;
        for (writer, _) in writers.iter().filter(|(_, reach)| *reach == Reach::Now) {
            self.runtime.spend_step()?;
            if let Some(followed) = self.follow(*writer, &slot, &ask)? {
                let kind = StepKind::Rule {
                    author: self.writers.get(*writer)?.key.clone(),
                    slot: slot.clone(),
                    may_be_stated,
                    latches: followed.latches,
                };
                rules.push(self.rule_step(kind, followed.supports, itself, followed.gives));
            }
        }
        let is_assigned = rules.len() > derived;
        let offer = match (is_assigned, holds) {
            _ if is_refused || matches!(own, Own::Recurrent(_)) => Offer::Never,
            (true, false) if !self.is_offering && !matches!(own, Own::Opaque) => Offer::WhenEmpty,
            (false, _) if is_derived => Offer::Never,
            _ => Offer::Always,
        };
        let is_offering = self.is_offering;
        let concluded = self.goals.get_mut(id)?;
        concluded.rules = rules.into_iter().map(Rule::new).collect();
        concluded.offer = offer;
        concluded.concluded_when = Some(is_offering);
        Ok(())
    }

    fn rule_step(
        &mut self,
        kind: StepKind,
        supports: IndexSet<NodeKey>,
        start: Id<Leaf>,
        formula: Id<Formula>,
    ) -> Id<Formula> {
        let step = self.steps.add(Step {
            kind,
            supports,
            start,
            answered: Vec::new(),
        });
        self.formula(Shape::Through(step, formula))
    }

    fn own_rule(&mut self, slot: &Slot) -> Result<Own> {
        if self.runtime.graph.asks_ways(&slot.key) {
            return Ok(Own::Opaque);
        }
        let Some(node) = self.runtime.graph.retrieve(&slot.key) else {
            return Ok(Own::Absent);
        };
        let mut sources = node.dependencies.iter();
        if !sources.any(|key| key.is_class() || self.is_movable(key)) {
            return Ok(Own::Absent);
        }
        let value = match &node.node {
            Some(Nuc::Variable(variable)) => variable.value.clone(),
            Some(Nuc::Property(property)) => property.value.clone(),
            _ => return Ok(Own::Absent),
        };
        let instance = node.instance.clone();
        let dependencies = node.dependencies.clone();
        if self.runtime.is_instantiation(&value) {
            return Ok(Own::Absent);
        }
        if !is_workable(&value) || asks(&value) {
            return Ok(Own::Opaque);
        }
        let env = self.rule_env(&slot.key, instance.as_ref());
        let read = self.footprint_of(&value, env)?;
        if read.is_quiet || self.changes_its_reads(&value, &read, &slot.key)? {
            return Ok(Own::Opaque);
        }
        let reads_itself = read.keys.contains(&slot.key);
        if reads_itself && self.is_offering {
            return Ok(Own::Opaque);
        }
        let subject = self.subject(value.clone(), env);
        let seen = self.observe(subject)?;
        let is_live = seen.outcome.is_ok()
            && !self.rests_silently(&value, &seen)
            && seen
                .evaluated()
                .all(|key| *key == slot.key || dependencies.contains(key));
        Ok(match (is_live, reads_itself) {
            (false, _) => Own::Opaque,
            (true, false) => Own::Rule(subject),
            (true, true) => Own::Recurrent(subject),
        })
    }
}

fn is_workable(expression: &Expr) -> bool {
    match expression {
        Expr::Unary { operator, operand } => match operator {
            UnaryOp::Not => true,
            UnaryOp::Positional => is_workable(operand),
            UnaryOp::Negate | UnaryOp::Plus | UnaryOp::TypeOf | UnaryOp::Word => false,
        },
        Expr::Binary { operator, .. } => complement(*operator).is_some(),
        Expr::Quantified { quantifier, .. } => matches!(
            quantifier,
            Quantifier::Any | Quantifier::All | Quantifier::None
        ),
        Expr::Member { property, .. } => property != SNAPSHOT,
        Expr::Regex(_) => false,
        other => !matches!(Form::of(other), Form::Whole | Form::Nothing),
    }
}

use std::iter;
use std::sync::Arc;

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::footprint::Footprint;
use super::formula::{Formula, Leaf, Shape};
use super::goal::{Goal, Offer, State, Step, StepKind};
use super::observe::Subject;
use super::test::{Absence, Ask, Judgement, Test};
use crate::error::Result;
use crate::graph::NodeKey;
use crate::lang::ast::Expr;
use crate::lang::ast::identifier::SNAPSHOT;
use crate::value::{ObjectId, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Place {
    Variable(String),
    Property { owner: ObjectId, name: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Slot {
    pub key: NodeKey,
    pub place: Place,
}

impl Slot {
    #[must_use]
    pub(super) fn variable(name: &str) -> Self {
        Slot {
            key: NodeKey::variable(name),
            place: Place::Variable(name.to_owned()),
        }
    }

    #[must_use]
    pub(super) fn property(owner: ObjectId, name: &str) -> Self {
        Slot {
            key: NodeKey::property(&owner, name),
            place: Place::Property {
                owner,
                name: name.to_owned(),
            },
        }
    }

    #[must_use]
    pub(super) fn is_named_by(&self, target: &Expr) -> bool {
        match (target, &self.place) {
            (Expr::Identifier(name), Place::Variable(variable)) => name == variable,
            (Expr::Member { property, .. }, Place::Property { name, .. }) => property == name,
            _ => false,
        }
    }

    #[must_use]
    pub(super) fn at(key: &NodeKey) -> Self {
        match key.as_str().rsplit_once('.') {
            Some((owner, property)) => Slot::property(ObjectId::named(owner), property),
            None => Slot::variable(key.as_str()),
        }
    }

    pub(super) fn places(&self) -> impl Iterator<Item = NodeKey> {
        iter::once(self.key.clone()).chain(self.key.owners())
    }
}

#[derive(Debug)]
pub(super) enum Reached {
    Constant,
    Written,
    Slot {
        slot: Slot,
        supports: IndexSet<NodeKey>,
    },
}

impl Query<'_> {
    pub(super) fn current(&self, slot: &Slot) -> Option<&Value> {
        let state = &self.runtime.state;
        match &slot.place {
            Place::Variable(name) => state.variable(name),
            Place::Property { owner, name } => state.property(owner, name),
        }
    }

    pub(super) fn reference(&mut self, subject: Id<Subject>, ask: &Ask) -> Result<Id<Formula>> {
        match self.reached(subject, ask.judgement)? {
            Reached::Constant => self.decided(subject, ask),
            Reached::Written => match (&ask.test, self.absent_receiver(subject)?) {
                (Test::Unknown(_) | Test::Spoiled(_), Some(receiver)) => self.pursue(receiver, ask),
                _ => self.as_written(subject, ask),
            },
            Reached::Slot { slot, supports } => {
                let formula = self.asked_of(&slot, ask)?;
                if supports.is_empty() {
                    return Ok(formula);
                }
                let start = self.written_leaf(subject, ask)?;
                let step = self.steps.add(Step {
                    kind: StepKind::Path,
                    supports,
                    start,
                    answered: Vec::new(),
                });
                Ok(self.formula(Shape::Through(step, formula)))
            }
        }
    }

    fn reached(&mut self, id: Id<Subject>, judgement: Judgement) -> Result<Reached> {
        let subject = self.subjects.get(id)?;
        let expression = subject.expression.clone();
        let env = subject.env;
        match &*expression {
            Expr::Identifier(name) => {
                if self.envs.get(env)?.scope.has(name) || self.is_fixed(name) {
                    return Ok(Reached::Constant);
                }
                let is_state =
                    self.runtime.state.has_variable(name) || self.observe(id)?.is_missing();
                Ok(if is_state {
                    Reached::Slot {
                        slot: Slot::variable(name),
                        supports: IndexSet::new(),
                    }
                } else {
                    Reached::Constant
                })
            }
            Expr::Member { object, property } if property != SNAPSHOT => {
                let receiver = self.part(id, 0, object)?;
                let seen = self.observe(receiver)?;
                let known = seen.object().filter(|_| !seen.is_spoiled(judgement));
                let Some(owner) = known.cloned() else {
                    return Ok(Reached::Written);
                };
                if self.runtime.state.object(&owner).is_none() {
                    return Ok(Reached::Written);
                }
                if self.runtime.state.is_read_only(&owner) {
                    return Ok(Reached::Constant);
                }
                let mut supports = self.movable(&seen.reads);
                if !self.is_held(&owner, &mut supports)? {
                    return Ok(Reached::Written);
                }
                self.note_path(&owner, receiver)?;
                Ok(Reached::Slot {
                    slot: Slot::property(owner, property),
                    supports,
                })
            }
            Expr::Member { .. } => Ok(Reached::Written),
            _ => Ok(Reached::Constant),
        }
    }

    fn absent_receiver(&mut self, id: Id<Subject>) -> Result<Option<Id<Subject>>> {
        let expression = self.subjects.get(id)?.expression.clone();
        let Expr::Member { object, property } = &*expression else {
            return Ok(None);
        };
        if property == SNAPSHOT {
            return Ok(None);
        }
        let receiver = self.part(id, 0, object)?;
        let seen = self.observe(receiver)?;
        Ok(seen
            .value()
            .is_some_and(Value::is_nullish)
            .then_some(receiver))
    }

    fn asked_of(&mut self, slot: &Slot, ask: &Ask) -> Result<Id<Formula>> {
        let is_class = ask.judgement == Judgement::Class;
        let test = match &ask.test {
            Test::Unknown(absence) if is_class => Test::Spoiled(*absence),
            Test::Unknown(_) | Test::Spoiled(_) => ask.test.clone(),
            Test::Ask { check, known } => Test::Ask {
                check: check.clone(),
                known: *known || is_class || ask.judgement == Judgement::Settled,
            },
        };
        let subject = self.subject_of(slot);
        let formula = self.goal(slot, subject, test)?;
        if !self.passes_when_null(slot, ask)? {
            return Ok(formula);
        }
        let absent = if is_class {
            Test::Spoiled(Absence::Kept)
        } else {
            Test::Unknown(Absence::Kept)
        };
        let absent = self.goal(slot, subject, absent)?;
        self.either(absent, formula)
    }

    fn passes_when_null(&mut self, slot: &Slot, ask: &Ask) -> Result<bool> {
        let Test::Ask {
            check,
            known: false,
        } = &ask.test
        else {
            return Ok(false);
        };
        if ask.judgement.is_strict() || !self.passes(check, &Value::Null)? {
            return Ok(false);
        }
        if self.is_undefined(&slot.key) && !self.passes(check, &Value::Undefined)? {
            return Ok(false);
        }
        let is_null = self.current(slot).is_some_and(Value::is_null);
        Ok(is_null || self.is_ruled(&slot.key) || !self.writers_of(slot)?.is_empty())
    }

    fn subject_of(&mut self, slot: &Slot) -> Id<Subject> {
        if let Some(subject) = self.slots.get(&slot.key) {
            return *subject;
        }
        let subject = match &slot.place {
            Place::Variable(name) => self.subject(Expr::Identifier(name.clone()), self.outside),
            Place::Property { owner, name } => {
                let expression = Expr::Member {
                    object: Box::new(Expr::ObjectRef(owner.to_string())),
                    property: name.clone(),
                };
                self.subject(expression, self.outside)
            }
        };
        self.slots.insert(slot.key.clone(), subject);
        subject
    }

    fn goal(&mut self, slot: &Slot, subject: Id<Subject>, test: Test) -> Result<Id<Formula>> {
        let latch = if self.latch.as_ref() == Some(&slot.key) {
            None
        } else {
            self.latch_behind(Footprint::at(slot.key.clone()))?
        };
        let mut itself = None;
        for id in self.goals_of.get(&slot.key).into_iter().flatten() {
            let goal = self.goals.get(*id)?;
            if goal.test.same(&test) {
                if goal.latch == latch {
                    return Ok(self.formula(Shape::Goal(*id)));
                }
                itself = Some(goal.itself);
            }
        }
        let ask = Ask {
            test: test.clone(),
            judgement: Judgement::Strict,
        };
        let seen = self.observe(subject)?;
        let holds = self.meets(&seen, &ask)?;
        let target = self.targets.of(vec![slot.key.clone()]);
        let itself = itself.unwrap_or_else(|| {
            self.leaves.add(Leaf {
                subject,
                ask,
                slot: Some(slot.clone()),
                target: Some(target),
                holds,
                is_final: true,
                continues: true,
                reads: Arc::new(IndexSet::from([slot.key.clone()])),
                latch: None,
            })
        });
        let goal = self.goals.add(Goal {
            slot: Some(slot.clone()),
            test,
            holds,
            rules: Vec::new(),
            itself,
            offer: Offer::Never,
            state: State::Fresh,
            changed: 0,
            concluded_when: None,
            latch,
        });
        self.goals_of
            .entry(slot.key.clone())
            .or_default()
            .push(goal);
        Ok(self.formula(Shape::Goal(goal)))
    }
}

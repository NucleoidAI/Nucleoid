use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::children::visit_children_mut;
use super::env::Env;
use super::formula::{Branch, Formula, Leaf, Member, Shape};
use super::free::Body;
use super::goal::{Step, StepKind};
use super::observe::Subject;
use super::table::Outcomes;
use super::telling::is_read_in;
use super::test::{Ask, Judgement, Test};
use crate::error::Result;
use crate::expression::visit_children;
use crate::graph::NodeKey;
use crate::lang::ast::{Expr, LogicalOp, Quantifier};
use crate::number::from_usize;
use crate::value::Value;

const MAX_WORKED_THROUGH: usize = 3;

#[derive(Debug, Clone)]
pub(super) struct Members {
    subjects: Vec<Id<Subject>>,
    supports: IndexSet<NodeKey>,
    are_objects: bool,
    null_read: bool,
    undefined_read: bool,
    unknown: UnknownItems,
    end: End,
}

#[derive(Debug, Clone, Copy, Default)]
struct UnknownItems {
    null: Option<usize>,
    undefined: Option<usize>,
    is_certain: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Complete,
    MayBeSpoiled,
    Spoiled,
}

impl Members {
    fn are_spoiled(&self, judgement: Judgement) -> bool {
        judgement.is_spoiled_by(self.null_read, self.undefined_read)
    }

    fn up_to_unknown(mut self, judgement: Judgement) -> Self {
        if let Some(place) = self.unknown.first_under(judgement) {
            self.subjects.truncate(place);
            self.end = if self.unknown.is_certain {
                End::Spoiled
            } else {
                End::MayBeSpoiled
            };
        }
        self
    }
}

impl UnknownItems {
    fn read_among(values: &[Value], binder: &str, condition: &Expr) -> Result<Self> {
        let null = values.iter().position(Value::is_null);
        let undefined = values.iter().position(Value::is_undefined);
        if null.or(undefined).is_none() {
            return Ok(UnknownItems::default());
        }
        let mut read = condition.clone();
        forget_replaced(binder, &mut read)?;
        if !Body::of(&mut read).mentions(binder)? {
            return Ok(UnknownItems::default());
        }
        Ok(UnknownItems {
            null,
            undefined,
            is_certain: is_read_in(&Expr::Identifier(binder.to_owned()), &read),
        })
    }

    fn first_under(self, judgement: Judgement) -> Option<usize> {
        let null = self.null.filter(|_| judgement.is_spoiled_by(true, false));
        let undefined = self
            .undefined
            .filter(|_| judgement.is_spoiled_by(false, true));
        null.into_iter().chain(undefined).min()
    }
}

#[derive(Debug, Clone, Copy)]
struct Search {
    decisive: bool,
    decided: bool,
}

impl Search {
    fn of(quantifier: Quantifier) -> Option<Self> {
        match quantifier {
            Quantifier::Any => Some(Search {
                decisive: true,
                decided: true,
            }),
            Quantifier::None => Some(Search {
                decisive: true,
                decided: false,
            }),
            Quantifier::All => Some(Search {
                decisive: false,
                decided: false,
            }),
            Quantifier::The
            | Quantifier::Most
            | Quantifier::Distinct
            | Quantifier::Equal
            | Quantifier::First
            | Quantifier::Last
            | Quantifier::Count
            | Quantifier::One => None,
        }
    }

    fn deciding(self, ask: &Ask) -> Ask {
        if self.decisive {
            ask.truthy()
        } else {
            ask.falsy()
        }
    }

    fn passing(self, ask: &Ask) -> Ask {
        if self.decisive {
            ask.falsy()
        } else {
            ask.truthy()
        }
    }
}

impl Query<'_> {
    pub(super) fn quantified(
        &mut self,
        whole: Id<Subject>,
        quantifier: Quantifier,
        (binder, collection, condition): (&str, &Expr, &Expr),
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        let Some(search) = Search::of(quantifier) else {
            return self.as_written(whole, ask);
        };
        let members = self.members_of(whole, binder, collection, condition)?;
        let Some(members) = members.filter(|members| !members.are_spoiled(ask.judgement)) else {
            return self.as_written(whole, ask);
        };
        let members = members.up_to_unknown(ask.judgement);
        let formula = self.among(&members, search, ask)?;
        if members.supports.is_empty() {
            return Ok(formula);
        }
        let is_population = members.supports.iter().all(NodeKey::is_class);
        let start = self.written_leaf(whole, ask)?;
        let step = self.steps.add(Step {
            kind: StepKind::Members,
            supports: members.supports,
            start,
            answered: Vec::new(),
        });
        let through = self.formula(Shape::Through(step, formula));
        if is_population {
            return Ok(through);
        }
        let mut otherwise = self.as_written(whole, ask)?;
        if members.are_objects {
            otherwise = self.formula(Shape::Offered(otherwise));
        }
        Ok(self.formula(Shape::OrElse(through, otherwise)))
    }

    fn members_of(
        &mut self,
        whole: Id<Subject>,
        binder: &str,
        collection: &Expr,
        condition: &Expr,
    ) -> Result<Option<Members>> {
        if let Some(members) = self.members.get(&whole) {
            return Ok(members.clone());
        }
        let env = self.subjects.get(whole)?.env;
        let mut listed =
            self.observing(env, |runtime, scope| runtime.members(collection, scope))?;
        listed.reads.extend(self.contents_in(collection, env)?);
        let mut supports = self.movable(&listed.reads);
        let members = match listed.outcome {
            Ok(Some(values)) if !self.are_members_held(&values, &mut supports)? => None,
            Ok(Some(values)) => {
                let are_objects = if values.is_empty() {
                    reads_property_of(binder, condition)
                } else {
                    values.iter().any(|value| matches!(value, Value::Object(_)))
                };
                let unknown = UnknownItems::read_among(&values, binder, condition)?;
                let mut subjects = Vec::with_capacity(values.len());
                for (position, value) in values.into_iter().enumerate() {
                    self.runtime.spend_step()?;
                    self.note_member(&value, position, collection, env)?;
                    let bound = self.envs.get(env)?.binding(binder, value);
                    let bound = self.envs.add(bound);
                    subjects.push(self.subject(condition.clone(), bound));
                }
                Some(Members {
                    subjects,
                    supports,
                    are_objects,
                    null_read: listed.null_read,
                    undefined_read: listed.undefined_read,
                    unknown,
                    end: End::Complete,
                })
            }
            Ok(None) | Err(_) => None,
        };
        self.members.insert(whole, members.clone());
        Ok(members)
    }

    fn note_member(
        &mut self,
        member: &Value,
        position: usize,
        collection: &Expr,
        env: Id<Env>,
    ) -> Result<()> {
        let Value::Object(id) = member else {
            return Ok(());
        };
        let is_path = matches!(collection, Expr::Identifier(_) | Expr::Member { .. });
        if !is_path || self.is_called(id.as_str()) {
            return Ok(());
        }
        let path = self.subject(member_at(collection.clone(), position), env);
        self.note_path(id, path)
    }

    fn among(&mut self, members: &Members, search: Search, ask: &Ask) -> Result<Id<Formula>> {
        let some_decides = match &ask.test {
            Test::Unknown(_) | Test::Spoiled(_) => {
                if !ask.judgement.is_strict() {
                    return Ok(self.never());
                }
                return self.first_spoiled(members, search, ask);
            }
            Test::Ask { check, .. } => match self.outcomes(check)? {
                Outcomes::Both => return self.first_deciding(members, search, ask, true),
                Outcomes::OnlyTrue => search.decided,
                Outcomes::OnlyFalse => !search.decided,
                Outcomes::Neither => return Ok(self.never()),
            },
        };
        if some_decides {
            self.first_deciding(members, search, ask, false)
        } else {
            self.every_member(members, &search.passing(ask))
        }
    }

    fn first_deciding(
        &mut self,
        members: &Members,
        search: Search,
        ask: &Ask,
        or_none: bool,
    ) -> Result<Id<Formula>> {
        let deciding = search.deciding(ask);
        let clear = ask.clear_when(!search.decisive);
        let are_named = self.are_many_waiting(members, &clear)?;
        let mut links = Vec::with_capacity(members.subjects.len());
        for member in &members.subjects {
            let decisive = self.pursue(*member, &deciding)?;
            let cleared = self.member(*member, &clear, Some(decisive), are_named)?;
            links.push((cleared, decisive));
            if self.is_never(cleared)? {
                return Ok(self.formula(Shape::Chain(links)));
            }
        }
        if or_none && members.end == End::Complete {
            links.push((self.always(), self.always()));
        }
        Ok(self.formula(Shape::Chain(links)))
    }

    fn every_member(&mut self, members: &Members, ask: &Ask) -> Result<Id<Formula>> {
        if members.end != End::Complete {
            return Ok(self.never());
        }
        let are_named = self.are_many_waiting(members, ask)?;
        let mut parts = Vec::with_capacity(members.subjects.len());
        for member in &members.subjects {
            let part = self.member(*member, ask, None, are_named)?;
            if self.is_never(part)? {
                return Ok(part);
            }
            parts.push(part);
        }
        Ok(self.formula(Shape::Together(parts)))
    }

    fn first_spoiled(
        &mut self,
        members: &Members,
        search: Search,
        ask: &Ask,
    ) -> Result<Id<Formula>> {
        let passing = search.passing(ask);
        let are_named = self.are_many_waiting(members, &passing)?;
        let mut links = Vec::with_capacity(members.subjects.len());
        for member in &members.subjects {
            let spoiled = self.spoiled(*member, ask)?;
            let passed = self.member(*member, &passing, None, are_named)?;
            links.push((passed, spoiled));
            if self.is_never(passed)? {
                return Ok(self.formula(Shape::Chain(links)));
            }
        }
        if members.end == End::Spoiled {
            links.push((self.always(), self.always()));
        }
        Ok(self.formula(Shape::Chain(links)))
    }

    fn are_many_waiting(&mut self, members: &Members, ask: &Ask) -> Result<bool> {
        let mut waiting = 0;
        for member in &members.subjects {
            let whole = self.whole_of(*member, ask)?;
            waiting += usize::from(!self.leaves.get(whole)?.holds);
        }
        Ok(waiting > MAX_WORKED_THROUGH)
    }

    fn whole_of(&mut self, member: Id<Subject>, ask: &Ask) -> Result<Id<Leaf>> {
        let whole = self.written_leaf(member, ask)?;
        if !ask.test.is_to_read() {
            return Ok(whole);
        }
        match self.outcome_leaf(whole)? {
            Some(stated) => Ok(stated),
            None => self.written_leaf(member, &ask.known()),
        }
    }

    fn member(
        &mut self,
        member: Id<Subject>,
        ask: &Ask,
        decisive: Option<Id<Formula>>,
        is_named: bool,
    ) -> Result<Id<Formula>> {
        let part = self.pursue(member, ask)?;
        if self.is_never(part)? || self.is_always(part)? {
            return Ok(part);
        }
        let whole = self.whole_of(member, ask)?;
        if !is_named && !self.leaves.get(whole)?.holds {
            return Ok(part);
        }
        let step = self.steps.add(Step {
            kind: StepKind::Passing,
            supports: IndexSet::new(),
            start: whole,
            answered: Vec::new(),
        });
        Ok(self.formula(Shape::Member(Member {
            part,
            decisive,
            step,
        })))
    }

    pub(super) fn of_member(&mut self, member: Member) -> Result<Vec<Branch>> {
        let whole = self.steps.get(member.step)?.start;
        if self.is_given(whole) {
            return self.at_leaf(whole);
        }
        let mut found = self.combine(member.part)?;
        let offered = found.clone();
        if let Some(decisive) = member.decisive.filter(|_| found.len() > 1) {
            let decided = self.combine(decisive)?;
            found = self.short_of(found, &decided)?;
        }
        if found.len() > 1 {
            found = self.weakest(&found)?;
        }
        let is_free = !found.is_empty() && self.leans_on_nothing(&found)?;
        if is_free || self.is_in_circle(whole)? {
            return Ok(found);
        }
        self.tried.name(whole, member.step);
        let adds_to_offers = offered.len() > 1 && self.adds_to_offers(member.step, &found)?;
        if found.len() > 1 || adds_to_offers {
            let named = self.at_leaf(whole)?;
            if !named.is_empty() {
                self.note_taken_back(member.step, &offered)?;
                return Ok(named);
            }
        }
        self.note_offers(member.step, &offered)?;
        self.passed_over(member.step, found)
    }
}

#[must_use]
pub(super) fn member_at(collection: Expr, position: usize) -> Expr {
    Expr::Index {
        object: Box::new(collection),
        index: Box::new(Expr::Number(from_usize(position))),
    }
}

fn forget_replaced(binder: &str, expression: &mut Expr) -> Result<()> {
    if let Expr::Logical {
        operator: LogicalOp::Coalesce,
        left,
        ..
    } = expression
    {
        if matches!(&**left, Expr::Identifier(name) if name == binder) {
            **left = Expr::Null;
        }
    }
    visit_children_mut(expression, &mut |child| forget_replaced(binder, child))
}

fn reads_property_of(binder: &str, condition: &Expr) -> bool {
    let mut pending = vec![condition];
    while let Some(expression) = pending.pop() {
        if let Expr::Member { object, .. } = expression {
            if matches!(&**object, Expr::Identifier(name) if name == binder) {
                return true;
            }
        }
        visit_children(expression, &mut |child| pending.push(child));
    }
    false
}

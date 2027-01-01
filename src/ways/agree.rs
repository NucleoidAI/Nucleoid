use std::slice;

use super::Query;
use super::arena::Id;
use super::compare::is_literal;
use super::formula::Leaf;
use super::goal::Step;
use super::observe::Seen;
use super::region::Marks;
use super::slot::Slot;
use super::test::{Ask, Check, Judgement, Test};
use crate::error::Result;
use crate::graph::{NodeKey, Writes};
use crate::lang::ast::Stmt;
use crate::nuc::Nuc;
use crate::value::ObjectId;

impl Query<'_> {
    pub(super) fn is_touched(
        &mut self,
        id: Id<Leaf>,
        marks: &Marks,
        open: &[Id<Step>],
    ) -> Result<bool> {
        if self.always_passes(id, marks)? || !self.is_reached(id, marks, open)? {
            return Ok(false);
        }
        match self.leaves.get(id)?.latch.clone() {
            Some(latch) => {
                let aside = self.aside(marks, &latch);
                self.is_reached(id, &aside, open)
            }
            None => Ok(true),
        }
    }

    fn always_passes(&mut self, id: Id<Leaf>, marks: &Marks) -> Result<bool> {
        let leaf = self.leaves.get(id)?;
        let Test::Ask {
            check: Check::Any(_),
            known: false,
        } = leaf.ask.test
        else {
            return Ok(false);
        };
        let path = leaf.target.map(|target| self.targets.path(target));
        match (leaf.ask.judgement, path.and_then(<[NodeKey]>::split_last)) {
            (Judgement::Top, _) => Ok(true),
            (Judgement::Class, Some((place, receivers))) if !marks.has_any(receivers) => {
                let place = place.clone();
                Ok(!self.is_made_anew(&place, marks)?)
            }
            (Judgement::Strict | Judgement::Settled | Judgement::Class, _) => Ok(false),
        }
    }

    fn is_made_anew(&mut self, place: &NodeKey, marks: &Marks) -> Result<bool> {
        let Some((owner, _)) = place.as_str().rsplit_once('.') else {
            return Ok(false);
        };
        let owner = NodeKey::object(&ObjectId::named(owner));
        Ok(marks.has_any(self.dependencies(&owner)?.iter()))
    }

    fn is_reached(&mut self, id: Id<Leaf>, marks: &Marks, open: &[Id<Step>]) -> Result<bool> {
        let leaf = self.leaves.get(id)?;
        let mut touched = Vec::new();
        for key in leaf.reads.iter() {
            if marks.has(key) && !self.is_latched(key, open)? {
                touched.push(key.clone());
            }
        }
        let place = leaf
            .target
            .and_then(|target| self.targets.path(target).last());
        match touched.as_slice() {
            [] => Ok(false),
            [only] if place == Some(only) => {
                let test = leaf.ask.test.clone();
                Ok(!self.stays(only, &test, marks)?)
            }
            _ => Ok(true),
        }
    }

    fn stays(&mut self, key: &NodeKey, test: &Test, marks: &Marks) -> Result<bool> {
        let slot = Slot::at(key);
        if marks.may_set(key)
            || self.absences_of(&slot).any(|absence| marks.has(&absence))
            || marks.has_any(self.dependencies(key)?.iter())
            || self.is_made_anew(key, marks)?
        {
            return Ok(false);
        }
        for rival in self.moved_rivals(&slot, marks)?.iter() {
            if !self.only_gives(&rival.key, &slot, test)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn only_gives(
        &mut self,
        author: &NodeKey,
        slot: &Slot,
        test: &Test,
    ) -> Result<bool> {
        let entry = (author.clone(), slot.key.clone());
        let known = self.agreeing.get(&entry).into_iter().flatten();
        if let Some((_, gives)) = known.into_iter().find(|(known, _)| known.same(test)) {
            return Ok(*gives);
        }
        let gives = self.gives_only(author, slot, test)?;
        self.agreeing
            .entry(entry)
            .or_default()
            .push((test.clone(), gives));
        Ok(gives)
    }

    fn gives_only(&mut self, author: &NodeKey, slot: &Slot, test: &Test) -> Result<bool> {
        let node = self.runtime.graph.retrieve(author);
        let Some(Nuc::If(standing)) = node.and_then(|node| node.node.clone()) else {
            return Ok(false);
        };
        let ask = Ask {
            test: test.through_rule(),
            judgement: Judgement::Strict,
        };
        let condition = Writes::of_expression(&standing.condition);
        let alternate = standing.alternate.as_deref().map(slice::from_ref);
        Ok(!self.may_reach(condition, slot)
            && self.suite_gives(&standing.consequent, slot, &ask)?
            && self.suite_gives(alternate.unwrap_or_default(), slot, &ask)?)
    }

    fn suite_gives(&mut self, statements: &[Stmt], slot: &Slot, ask: &Ask) -> Result<bool> {
        self.deeper(|query| {
            for statement in statements {
                if !query.statement_gives(statement, slot, ask)? {
                    return Ok(false);
                }
            }
            Ok(true)
        })
    }

    fn statement_gives(&mut self, statement: &Stmt, slot: &Slot, ask: &Ask) -> Result<bool> {
        match statement {
            Stmt::If {
                condition,
                consequent,
                alternate,
            } => {
                let alternate = alternate.as_deref().map(slice::from_ref);
                Ok(!self.may_reach(Writes::of_expression(condition), slot)
                    && self.suite_gives(consequent, slot, ask)?
                    && self.suite_gives(alternate.unwrap_or_default(), slot, ask)?)
            }
            Stmt::Block(statements) => self.suite_gives(statements, slot, ask),
            other => {
                let writes = Writes::of_statement(other);
                let has_calls = !writes.calls.is_empty();
                if !self.may_reach(writes, slot) {
                    return Ok(true);
                }
                match other {
                    Stmt::Assign { target, value } | Stmt::ValueAssign { target, value }
                        if !has_calls && is_literal(value) && slot.is_named_by(target) =>
                    {
                        let given = self.observing(self.outside, |runtime, scope| {
                            runtime.evaluate(value, scope)
                        })?;
                        let given = given.outcome.map(Seen::reading);
                        given.map_or(Ok(false), |given| self.meets(&given, ask))
                    }
                    _ => Ok(false),
                }
            }
        }
    }
}

use std::collections::HashMap;

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::env::Env;
use super::form::Form;
use super::formula::{Branch, Leaf};
use super::goal::{Step, StepKind};
use super::observe::Subject;
use super::way::{Token, ends_of, listed_at};
use crate::error::Result;
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::{Expr, UnaryOp};

#[derive(Debug, Default)]
pub(super) struct Tellers {
    leaves: Vec<Id<Leaf>>,
    of_envs: HashMap<Id<Env>, Vec<Id<Leaf>>>,
}

impl Tellers {
    fn within(&self, env: Id<Env>) -> &[Id<Leaf>] {
        self.of_envs.get(&env).map_or(&[], Vec::as_slice)
    }
}

impl Query<'_> {
    pub(super) fn tellers<'l>(
        &self,
        leaves: impl IntoIterator<Item = &'l Id<Leaf>>,
    ) -> Result<Tellers> {
        let mut tellers = Tellers::default();
        for leaf in leaves {
            let subject = self.subjects.get(self.leaves.get(*leaf)?.subject)?;
            tellers.leaves.push(*leaf);
            tellers.of_envs.entry(subject.env).or_default().push(*leaf);
        }
        Ok(tellers)
    }

    pub(super) fn told_beside(
        &mut self,
        leaf: Id<Leaf>,
        tellers: &Tellers,
    ) -> Result<Option<Id<Leaf>>> {
        let asked = self.leaves.get(leaf)?;
        if !asked.ask.test.is_to_read() {
            return Ok(None);
        }
        let has_place = asked.target.is_some();
        let part = self.subjects.get(asked.subject)?;
        let is_local = self.envs.get(part.env)?.has_local_in(&part.expression);
        let beside = if is_local {
            tellers.within(part.env)
        } else {
            &tellers.leaves
        };
        self.work.spend_steps(beside.len())?;
        for other in beside {
            if self.tells(*other, leaf)? {
                return Ok(Some(*other));
            }
        }
        for other in beside.iter().take_while(|other| **other != leaf) {
            if self.asks_the_same(*other, leaf)? {
                return Ok(Some(*other));
            }
            if let Some(stated) = self.outcome_leaf(*other)? {
                if self.tells(stated, leaf)? {
                    return Ok(Some(stated));
                }
            }
        }
        if has_place {
            self.work.spend_steps(tellers.leaves.len())?;
            for other in &tellers.leaves {
                if self.evaluates(*other, leaf)? {
                    return Ok(Some(*other));
                }
            }
        }
        Ok(None)
    }

    pub(super) fn tells(&self, stated: Id<Leaf>, asked: Id<Leaf>) -> Result<bool> {
        let (stated, asked) = (self.leaves.get(stated)?, self.leaves.get(asked)?);
        let whole = self.subjects.get(stated.subject)?;
        let part = self.subjects.get(asked.subject)?;
        Ok(asked.ask.test.is_to_read()
            && stated.ask.test.makes_known()
            && stated.ask.judgement == asked.ask.judgement
            && is_read_in(&part.expression, &whole.expression)
            && self.is_read_alike(part, whole)?)
    }

    pub(super) fn evaluates(&mut self, stated: Id<Leaf>, asked: Id<Leaf>) -> Result<bool> {
        let (stated, asked) = (self.leaves.get(stated)?, self.leaves.get(asked)?);
        let Some(place) = asked.target.filter(|_| {
            asked.ask.test.is_to_read()
                && stated.ask.test.makes_known()
                && stated.ask.judgement == asked.ask.judgement
        }) else {
            return Ok(false);
        };
        if !asked.reads.iter().all(|key| stated.reads.contains(key)) {
            return Ok(false);
        }
        let whole = self.subjects.get(stated.subject)?;
        let (expression, env) = (whole.expression.clone(), whole.env);
        for part in parts_read_in(&expression) {
            if Form::of(part) != Form::Reference {
                continue;
            }
            let part = self.subject(part.clone(), env);
            if self.place_of(part)? == Some(place) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn is_read_alike(&self, part: &Subject, whole: &Subject) -> Result<bool> {
        if part.env == whole.env {
            return Ok(true);
        }
        let (own, around) = (self.envs.get(part.env)?, self.envs.get(whole.env)?);
        let mut envs = [own, around].into_iter();
        Ok(own.has_place_of(around) && !envs.any(|env| env.has_local_in(&part.expression)))
    }

    fn asks_the_same(&self, first: Id<Leaf>, second: Id<Leaf>) -> Result<bool> {
        let (first, second) = (self.leaves.get(first)?, self.leaves.get(second)?);
        Ok(first.subject == second.subject && first.ask.same(&second.ask))
    }

    pub(super) fn outcome_leaf(&mut self, leaf: Id<Leaf>) -> Result<Option<Id<Leaf>>> {
        let known = self.leaves.get(leaf)?;
        let (subject, ask) = (known.subject, known.ask.clone());
        let Some((whole, outcome)) = self.outcome_of(subject, &ask)? else {
            return Ok(None);
        };
        let stated = ask.with((*outcome).clone(), false);
        self.written_leaf(whole, &stated).map(Some)
    }

    pub(super) fn retold(&mut self, branch: Branch) -> Result<Branch> {
        let mut branch = self.past_told_steps(branch)?;
        let mut instead = self.told_elsewhere(branch)?;
        while !instead.is_empty() {
            let mut tokens = self.flatten(branch)?;
            for token in &mut tokens {
                let (asked, owed) = match *token {
                    Token::Listed(leaf) => (leaf, leaf),
                    Token::Told { asked, by } => (asked, by),
                    Token::Enter(_)
                    | Token::Exit
                    | Token::Held(_)
                    | Token::Answered(_)
                    | Token::Fork => continue,
                };
                if let Some(by) = instead.get(&owed) {
                    *token = Token::Told { asked, by: *by };
                }
            }
            branch = self.gathered(&tokens)?;
            instead = self.told_elsewhere(branch)?;
        }
        Ok(branch)
    }

    fn past_told_steps(&mut self, branch: Branch) -> Result<Branch> {
        let mut wholes = self.owed_by(branch)?;
        wholes.retain(|leaf| self.tried.is_named(*leaf));
        if wholes.is_empty() {
            return Ok(branch);
        }
        let tokens = self.flatten(branch)?;
        let ends = ends_of(&tokens);
        let mut instead = Vec::with_capacity(tokens.len());
        let mut until = 0;
        for (place, (token, end)) in tokens.iter().zip(ends).enumerate() {
            if place < until {
                continue;
            }
            let told = match token {
                Token::Enter(step) => self.told_step(*step, &wholes)?,
                Token::Exit
                | Token::Listed(_)
                | Token::Told { .. }
                | Token::Held(_)
                | Token::Answered(_)
                | Token::Fork => None,
            };
            if told.is_some() {
                until = end + 1;
            }
            instead.push(told.unwrap_or(*token));
        }
        if until == 0 {
            return Ok(branch);
        }
        self.restated(instead)
    }

    pub(super) fn restated(&mut self, mut tokens: Vec<Token>) -> Result<Branch> {
        let listed: IndexSet<Id<Leaf>> = tokens.iter().filter_map(listed_at).collect();
        let tellers = self.tellers(&listed)?;
        for token in &mut tokens {
            let Token::Told { asked, by: teller } = *token else {
                continue;
            };
            if !listed.contains(&teller) {
                *token = match self.told_beside(asked, &tellers)? {
                    Some(by) => Token::Told { asked, by },
                    None => Token::Listed(asked),
                };
            }
        }
        self.gathered(&tokens)
    }

    fn told_step(&mut self, step: Id<Step>, wholes: &[Id<Leaf>]) -> Result<Option<Token>> {
        let step = self.steps.get(step)?;
        if matches!(step.kind, StepKind::Guard) {
            return Ok(None);
        }
        let asked = step.start;
        self.work.spend_steps(wholes.len())?;
        for by in wholes {
            if *by != asked && self.asks_no_less(*by, asked)? {
                return Ok(Some(Token::Told { asked, by: *by }));
            }
        }
        Ok(None)
    }

    fn told_elsewhere(&mut self, branch: Branch) -> Result<HashMap<Id<Leaf>, Id<Leaf>>> {
        let owed = self.owed_by(branch)?;
        let mut directed = Vec::new();
        for leaf in &owed {
            let known = self.leaves.get(*leaf)?;
            let (subject, ask) = (known.subject, known.ask.clone());
            if self.outcome_of(subject, &ask)?.is_some() {
                directed.push(*leaf);
            }
        }
        let mut instead = HashMap::with_capacity(directed.len());
        if directed.is_empty() {
            return Ok(instead);
        }
        let tellers = self.tellers(&owed)?;
        for leaf in directed {
            if let Some(told) = self.told_beside(leaf, &tellers)? {
                instead.insert(leaf, told);
            }
        }
        Ok(instead)
    }
}

pub(super) fn is_read_in(part: &Expr, whole: &Expr) -> bool {
    parts_read_in(whole).contains(&part)
}

fn parts_read_in(whole: &Expr) -> Vec<&Expr> {
    let mut found = Vec::new();
    let mut pending = vec![whole];
    while let Some(expression) = pending.pop() {
        found.push(expression);
        match expression {
            Expr::Unary {
                operator: UnaryOp::Not | UnaryOp::Negate | UnaryOp::Plus | UnaryOp::Positional,
                operand,
            } => pending.push(operand),
            Expr::Binary { left, right, .. } => match (&**left, &**right) {
                (Expr::Null, other) | (other, Expr::Null) => {
                    let is_reference = Form::of(other) == Form::Reference;
                    pending.extend((!is_reference).then_some(other));
                }
                (left, right) => pending.extend([left, right]),
            },
            Expr::Member { object, property } if property != SNAPSHOT => pending.push(object),
            Expr::Call { callee, arguments } => {
                pending.extend(arguments);
                if let Expr::Member { object, .. } = &**callee {
                    pending.push(object);
                }
            }
            Expr::List(items) => pending.extend(items),
            Expr::Index { object, index } => pending.extend([&**object, &**index]),
            _ => {}
        }
    }
    found
}

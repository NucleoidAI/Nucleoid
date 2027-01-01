use std::collections::HashSet;

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::formula::{Branch, Leaf, Part};
use super::goal::Step;
use crate::error::Result;

#[derive(Debug, Clone, Copy)]
pub(super) enum Token {
    Enter(Id<Step>),
    Exit,
    Held(Id<Leaf>),
    Listed(Id<Leaf>),
    Told { asked: Id<Leaf>, by: Id<Leaf> },
    Answered(Id<Leaf>),
    Fork,
}

#[derive(Debug, Clone, Copy)]
enum Task {
    Visit(Id<Part>),
    Leave,
}

impl Query<'_> {
    pub(super) fn flatten(&mut self, branch: Branch) -> Result<Vec<Token>> {
        self.work.spend_steps(branch.size)?;
        let mut tokens = Vec::new();
        let mut tasks: Vec<Task> = branch.part.map(Task::Visit).into_iter().collect();
        while let Some(task) = tasks.pop() {
            let part = match task {
                Task::Visit(part) => *self.parts.get(part)?,
                Task::Leave => {
                    tokens.push(Token::Exit);
                    continue;
                }
            };
            match part {
                Part::Leaf(leaf) if self.leaves.get(leaf)?.holds => tokens.push(Token::Held(leaf)),
                Part::Leaf(leaf) | Part::Listed(leaf) => tokens.push(Token::Listed(leaf)),
                Part::Told { asked, by } => tokens.push(Token::Told { asked, by }),
                Part::Answered(leaf) => tokens.push(Token::Answered(leaf)),
                Part::Fork => tokens.push(Token::Fork),
                Part::Both(left, right) => tasks.extend([Task::Visit(right), Task::Visit(left)]),
                Part::Through(step, inner) => {
                    tokens.push(Token::Enter(step));
                    tasks.push(Task::Leave);
                    tasks.extend(inner.map(Task::Visit));
                }
            }
        }
        debug_assert_eq!(tokens.len(), branch.size);
        Ok(tokens)
    }

    pub(super) fn gathered(&mut self, tokens: &[Token]) -> Result<Branch> {
        let mut missing = false;
        let mut joined: Option<Id<Part>> = None;
        let mut around = Vec::new();
        for token in tokens {
            let part = match *token {
                Token::Enter(step) => {
                    around.push((step, joined.take()));
                    continue;
                }
                Token::Exit => {
                    let Some((step, before)) = around.pop() else {
                        continue;
                    };
                    let part = Part::Through(step, joined);
                    joined = before;
                    part
                }
                Token::Listed(leaf) if self.leaves.get(leaf)?.holds => Part::Listed(leaf),
                Token::Listed(leaf) => {
                    missing = true;
                    Part::Leaf(leaf)
                }
                Token::Told { asked, by } => {
                    missing |= !self.leaves.get(asked)?.holds;
                    Part::Told { asked, by }
                }
                Token::Held(leaf) => Part::Leaf(leaf),
                Token::Answered(leaf) => Part::Answered(leaf),
                Token::Fork => Part::Fork,
            };
            let part = self.parts.add(part);
            joined = Some(match joined {
                Some(before) => self.parts.add(Part::Both(before, part)),
                None => part,
            });
        }
        debug_assert_eq!(around.len(), 0);
        Ok(Branch::new(joined, missing, tokens.len()))
    }
}

#[must_use]
pub(super) fn listed_in(tokens: &[Token]) -> IndexSet<Id<Leaf>> {
    let asked: HashSet<Id<Leaf>> = tokens.iter().filter_map(listed_at).collect();
    tokens
        .iter()
        .filter_map(|token| match token {
            Token::Told { by, .. } => Some(*by).filter(|leaf| !asked.contains(leaf)),
            other => listed_at(other),
        })
        .collect()
}

pub(super) fn listed_at(token: &Token) -> Option<Id<Leaf>> {
    match token {
        Token::Listed(leaf) => Some(*leaf),
        Token::Enter(_)
        | Token::Exit
        | Token::Held(_)
        | Token::Told { .. }
        | Token::Answered(_)
        | Token::Fork => None,
    }
}

#[must_use]
pub(super) fn ends_of(tokens: &[Token]) -> Vec<usize> {
    let mut ends = vec![0; tokens.len()];
    let mut open = Vec::new();
    for (place, token) in tokens.iter().enumerate() {
        match token {
            Token::Enter(_) => open.push(place),
            Token::Exit => {
                if let Some(end) = open.pop().and_then(|start: usize| ends.get_mut(start)) {
                    *end = place;
                }
            }
            Token::Held(_)
            | Token::Listed(_)
            | Token::Told { .. }
            | Token::Answered(_)
            | Token::Fork => {}
        }
    }
    debug_assert_eq!(open.len(), 0);
    ends
}

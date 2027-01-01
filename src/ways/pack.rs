use std::collections::HashMap;

use super::Query;
use super::arena::Id;
use super::formula::Branch;
use super::goal::{Step, StepKind};
use super::way::{Token, ends_of};
use crate::error::Result;

const SPARE_TOKENS: usize = 64;

#[derive(Debug, Clone, Copy)]
struct Around {
    step: Id<Step>,
    latch: Option<Id<Step>>,
}

impl Branch {
    #[must_use]
    fn is_loose(self) -> bool {
        self.size > 2 * self.packed + SPARE_TOKENS
    }
}

impl Query<'_> {
    pub(super) fn packed(&mut self, mut branches: Vec<Branch>) -> Result<Vec<Branch>> {
        for branch in branches.iter_mut().filter(|branch| branch.is_loose()) {
            let tokens = self.flatten(*branch)?;
            let tokens = self.without_repeats(&tokens)?;
            *branch = self.gathered(&tokens)?;
        }
        Ok(branches)
    }

    fn without_repeats(&self, tokens: &[Token]) -> Result<Vec<Token>> {
        let ends = ends_of(tokens);
        let mut known: HashMap<Id<Step>, Option<Id<Step>>> = HashMap::new();
        let mut open: Vec<Around> = Vec::new();
        let mut kept = Vec::with_capacity(tokens.len());
        let mut until = 0;
        for (place, (token, end)) in tokens.iter().zip(ends).enumerate() {
            if place < until {
                continue;
            }
            match token {
                Token::Enter(id) => {
                    let is_open = |latch: Id<Step>| open.iter().any(|around| around.step == latch);
                    let step = self.steps.get(*id)?;
                    if known.get(id).is_some_and(|latch| latch.is_none_or(is_open)) {
                        kept.push(Token::Answered(step.start));
                        until = end + 1;
                        continue;
                    }
                    let latches = matches!(step.kind, StepKind::Rule { latches: true, .. });
                    let latch = if latches {
                        Some(*id)
                    } else {
                        open.last().and_then(|around| around.latch)
                    };
                    open.push(Around { step: *id, latch });
                }
                Token::Exit => {
                    let Some(Around { step, .. }) = open.pop() else {
                        continue;
                    };
                    if self.steps.get(step)?.kind.concludes() {
                        known.insert(step, open.last().and_then(|around| around.latch));
                    }
                }
                Token::Held(_)
                | Token::Listed(_)
                | Token::Told { .. }
                | Token::Answered(_)
                | Token::Fork => {}
            }
            kept.push(*token);
        }
        Ok(kept)
    }
}

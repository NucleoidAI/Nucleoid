use super::Parser;
use super::searches::search_word;
use crate::error::{Position, Result};
use crate::lang::ast::{Stmt, excluded, refusal};

const TOGETHER: &str = "together";

#[derive(Debug, Default)]
pub(super) struct Events {
    suites: Vec<Suite>,
}

#[derive(Debug, Default)]
struct Suite {
    bodies: usize,
    starts: Vec<(Position, usize)>,
    refused: Option<(Position, &'static str)>,
}

impl Events {
    pub(super) fn enter_body(&mut self) {
        if let Some(suite) = self.suites.last_mut() {
            suite.bodies += 1;
        }
    }

    pub(super) fn leave_body(&mut self) {
        if let Some(suite) = self.suites.last_mut() {
            debug_assert!(suite.bodies > 0);
            suite.bodies -= 1;
        }
    }

    fn reading(&mut self) -> Option<&mut Suite> {
        self.suites.last_mut().filter(|suite| suite.bodies == 0)
    }
}

impl Suite {
    fn refuse(&mut self, position: Position, name: &'static str) {
        let earlier = self
            .refused
            .is_none_or(|(first, _)| (position.line, position.column) < (first.line, first.column));
        if earlier {
            self.refused = Some((position, name));
        }
    }
}

impl Parser {
    pub(super) fn starts_together(&self) -> bool {
        self.opens_suite(TOGETHER) && !self.origin.in_group()
    }

    pub(super) fn together_statement(&mut self) -> Result<Stmt> {
        if self.events.reading().is_some() {
            return Err(refusal("'together'").at(self.here()));
        }
        self.advance();
        self.events.suites.push(Suite::default());
        let body = self.suite();
        let suite = self.events.suites.pop();
        debug_assert!(suite.as_ref().is_some_and(|suite| suite.starts.is_empty()));
        match suite.and_then(|suite| suite.refused) {
            Some((position, name)) => Err(refusal(name).at(position)),
            None => body.map(Stmt::Together),
        }
    }

    pub(super) fn enter_statement(&mut self, statements: &[Stmt]) {
        let position = self.here();
        if let Some(suite) = self.events.reading() {
            suite.starts.push((position, statements.len()));
        }
    }

    pub(super) fn leave_statement(&mut self, statements: &[Stmt]) {
        let Some(suite) = self.events.reading() else {
            return;
        };
        let Some((position, first)) = suite.starts.pop() else {
            return;
        };
        let read = statements.get(first..).unwrap_or_default();
        if let Some(name) = read.iter().find_map(excluded) {
            suite.refuse(position, name);
        }
    }

    #[inline(never)]
    pub(super) fn refuse_search(&mut self) -> Result<()> {
        if self.events.reading().is_none() {
            return Ok(());
        }
        let Some(word) = search_word(self.peek()) else {
            return Ok(());
        };
        let position = self.here();
        match self.search_unknowns() {
            Some(_) => Err(refusal(&format!("'{word}'")).at(position)),
            None => Ok(()),
        }
    }
}

use super::Parser;
use super::braces::{Group, Groups, Memo, Memos};
use super::template::{Pieces, Remainder, TEMPLATE_FORM, UNTERMINATED_TEMPLATE, template_position};
use crate::error::{Error, Position, Result};
use crate::lang::ast::Expr;
use crate::lang::ast::lexer::{continues_name, escaped, excerpt, starts_name};

const UNTERMINATED_F_STRING: &str = "Unterminated f-string expression";
const SINGLE_BRACE: &str = "Single '}' is not allowed in an f-string";
const TEMPLATE: Remainder = Remainder::Rejected(TEMPLATE_FORM);
const F_STRING: Remainder = Remainder::Rejected("f-string");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dollars {
    Text,
    Interpolated,
}

fn located(message: &str, origin: Position, raw: &str, index: usize) -> Error {
    Error::syntax(message).at(template_position(
        Position::new(1, 1),
        origin,
        excerpt(raw, 0..index),
    ))
}

fn name_end(raw: &str, start: usize) -> usize {
    let rest = raw.get(start..).unwrap_or_default();
    start
        + rest
            .find(|character: char| !continues_name(character))
            .unwrap_or(rest.len())
}

fn holds_mustache(raw: &str) -> bool {
    let mut characters = raw.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\\' => {
                characters.next();
            }
            '$' => {
                characters.next_if_eq(&'{');
            }
            '{' if characters.peek() == Some(&'{') => return true,
            _ => {}
        }
    }
    false
}

impl Parser {
    pub(super) fn quoted_string(&mut self, text: String) -> Result<Expr> {
        let position = self.previous_position();
        let mut memos = std::mem::take(&mut self.memos);
        let groups = match self.mustache_text(position) {
            Some(raw) => self.mustache_groups(raw, Dollars::Text, &mut memos),
            None => Vec::new(),
        };
        self.memos = memos;
        if groups.is_empty() {
            return Ok(Expr::String(text));
        }
        let raw = self
            .mustache_text(position)
            .map(str::to_owned)
            .unwrap_or_default();
        self.mustache_reading(&raw, groups, Dollars::Text)
    }

    pub(super) fn string_template(&mut self, raw: &str) -> Result<Expr> {
        let mut memos = std::mem::take(&mut self.memos);
        let groups = if holds_mustache(raw) {
            self.mustache_groups(raw, Dollars::Interpolated, &mut memos)
        } else {
            Vec::new()
        };
        self.memos = memos;
        if groups.is_empty() {
            return self.dollar_template(raw);
        }
        self.mustache_reading(raw, groups, Dollars::Interpolated)
    }

    fn mustache_text(&self, position: Position) -> Option<&str> {
        let key = (position.line, position.column);
        let index = self
            .mustaches
            .binary_search_by(|mustache| {
                (mustache.position.line, mustache.position.column).cmp(&key)
            })
            .ok()?;
        self.mustaches
            .get(index)
            .map(|mustache| mustache.raw.as_str())
    }

    fn mustache_groups(&self, raw: &str, dollars: Dollars, memos: &mut Memos) -> Vec<Group> {
        let memo = Memo::of(
            raw,
            &self.inner_origin(self.origin.ceiling, self.origin.tokens),
        );
        if let Some(groups) = memo.as_ref().and_then(|memo| memos.readings.get(memo)) {
            return groups.clone();
        }
        let groups = self.read_mustache_groups(raw, dollars, memos);
        if let Some(memo) = memo {
            memos.readings.insert(memo, groups.clone());
        }
        groups
    }

    fn read_mustache_groups(&self, raw: &str, dollars: Dollars, memos: &mut Memos) -> Vec<Group> {
        let origin = self.previous_position();
        let mut found = Groups::default();
        let mut groups = Vec::new();
        let mut characters = raw.char_indices().peekable();

        while let Some((index, character)) = characters.next() {
            let next = characters.peek().map(|(_, next)| *next);
            let resume = match (character, next) {
                ('\\', Some(_)) => {
                    characters.next();
                    continue;
                }
                ('$', Some('{')) if dollars == Dollars::Interpolated => {
                    match self.interpolation_close(raw, index + 2, origin) {
                        Ok(Some(end)) => end + 1,
                        _ => break,
                    }
                }
                ('$', Some(name)) if dollars == Dollars::Interpolated && starts_name(name) => {
                    name_end(raw, index + 1)
                }
                ('{', Some('{')) => match self.mustache_group(&mut found, memos, raw, index) {
                    Some(group) => {
                        let resume = group.end + 1;
                        groups.push(group);
                        resume
                    }
                    None => index + 2,
                },
                _ => continue,
            };
            while characters.next_if(|(offset, _)| *offset < resume).is_some() {}
        }

        groups
    }

    fn dollar_template(&mut self, raw: &str) -> Result<Expr> {
        let origin = self.previous_position();
        let mut pieces = Pieces::default();
        let mut characters = raw.char_indices().peekable();

        while let Some((index, character)) = characters.next() {
            let next = characters.peek().map(|(_, next)| *next);
            let (span, resume, remainder) = match (character, next) {
                ('\\', Some(escape)) => {
                    characters.next();
                    pieces.text(escaped(escape));
                    continue;
                }
                ('$', Some('{')) => {
                    let start = index + 2;
                    let end = self
                        .interpolation_close(raw, start, origin)?
                        .ok_or_else(|| located(UNTERMINATED_TEMPLATE, origin, raw, index))?;
                    (start..end, end + 1, TEMPLATE)
                }
                ('$', Some(name)) if starts_name(name) => {
                    let start = index + 1;
                    let end = name_end(raw, start);
                    (start..end, end, Remainder::Ignored)
                }
                _ => {
                    pieces.text(character);
                    continue;
                }
            };
            pieces.interpolation(self.interpolation(raw, span, origin, remainder)?);
            while characters.next_if(|(offset, _)| *offset < resume).is_some() {}
        }

        Ok(pieces.interpolated())
    }

    fn mustache_reading(
        &mut self,
        raw: &str,
        groups: Vec<Group>,
        dollars: Dollars,
    ) -> Result<Expr> {
        let origin = self.previous_position();
        let mut pieces = Pieces::default();
        let mut groups = groups.into_iter().peekable();
        let mut characters = raw.char_indices().peekable();

        while let Some((index, character)) = characters.next() {
            if let Some(group) = groups.next_if(|group| group.left == index) {
                pieces.interpolation(group.expression);
                while characters
                    .next_if(|(offset, _)| *offset <= group.end)
                    .is_some()
                {}
                continue;
            }
            let next = characters.peek().map(|(_, next)| *next);
            let (span, resume, remainder) = match (character, next) {
                ('\\', Some(escape)) => {
                    characters.next();
                    pieces.text(escaped(escape));
                    continue;
                }
                ('$', Some('{')) if dollars == Dollars::Interpolated => {
                    let start = index + 2;
                    let end = self
                        .interpolation_close(raw, start, origin)?
                        .ok_or_else(|| located(UNTERMINATED_TEMPLATE, origin, raw, index))?;
                    (start..end, end + 1, TEMPLATE)
                }
                ('$', Some(name)) if dollars == Dollars::Interpolated && starts_name(name) => {
                    let start = index + 1;
                    let end = name_end(raw, start);
                    (start..end, end, Remainder::Ignored)
                }
                _ => {
                    pieces.text(character);
                    continue;
                }
            };
            pieces.interpolation(self.interpolation(raw, span, origin, remainder)?);
            while characters.next_if(|(offset, _)| *offset < resume).is_some() {}
        }

        Ok(pieces.interpolated())
    }

    pub(super) fn f_string(&mut self, raw: &str) -> Result<Expr> {
        let prefix = self.previous_position();
        let origin = Position::new(prefix.line, prefix.column + 1);
        let mut pieces = Pieces::default();
        let mut characters = raw.char_indices().peekable();

        while let Some((index, character)) = characters.next() {
            let next = characters.peek().map(|(_, next)| *next);
            match (character, next) {
                ('\\', Some(escape)) => {
                    characters.next();
                    pieces.text(escaped(escape));
                }
                ('{', Some('{')) | ('}', Some('}')) => {
                    characters.next();
                    pieces.text(character);
                }
                ('{', _) => {
                    let start = index + 1;
                    let end = self
                        .interpolation_close(raw, start, origin)?
                        .ok_or_else(|| located(UNTERMINATED_F_STRING, origin, raw, index))?;
                    pieces.interpolation(self.interpolation(raw, start..end, origin, F_STRING)?);
                    while characters.next_if(|(offset, _)| *offset <= end).is_some() {}
                }
                ('}', _) => return Err(located(SINGLE_BRACE, origin, raw, index)),
                _ => pieces.text(character),
            }
        }

        Ok(pieces.interpolated())
    }
}

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use nucleoid::{CompiledProgram, Result};

const BYTE_ORDER_MARK: char = '\u{feff}';

const JSON_WHITESPACE: [char; 4] = [' ', '\t', '\n', '\r'];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    Program,
    Facts,
}

impl Form {
    fn of(text: &str) -> Self {
        if begins_as_json_object(text) {
            Self::Facts
        } else {
            Self::Program
        }
    }
}

#[derive(Debug)]
pub(super) struct CompiledSource<'text> {
    pub(super) program: CompiledProgram,
    text: &'text str,
    form: Form,
}

impl<'text> CompiledSource<'text> {
    pub(super) fn new(text: &'text str) -> Result<Self> {
        let form = Form::of(text);
        let program = match form {
            Form::Program => CompiledProgram::new(text),
            Form::Facts => CompiledProgram::from_json(text),
        }?;
        Ok(Self {
            program,
            text,
            form,
        })
    }

    #[must_use]
    pub(super) fn session_text(&self) -> Cow<'text, str> {
        match self.form {
            Form::Program => Cow::Borrowed(self.text),
            Form::Facts => {
                let program = self.program.to_source();
                debug_assert!(program.is_some());
                program.map_or(Cow::Borrowed(self.text), Cow::Owned)
            }
        }
    }
}

fn begins_as_json_object(text: &str) -> bool {
    let text = text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text);
    after(text, '{')
        .and_then(|rest| after(rest, '"'))
        .and_then(after_string)
        .and_then(|rest| after(rest, ':'))
        .is_some()
}

fn after(text: &str, mark: char) -> Option<&str> {
    text.trim_start_matches(JSON_WHITESPACE).strip_prefix(mark)
}

fn after_string(text: &str) -> Option<&str> {
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        match character {
            '"' => return Some(characters.as_str()),
            '\\' => {
                characters.next();
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests;

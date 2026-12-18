use std::fmt::{self, Display};
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token, tokenize};

use super::{Input, UndoHistory};

const SAVE: &str = ".save";

const TRAILING: [char; 5] = [' ', '\t', '\u{c}', '\r', '\n'];

const SEPARATOR: &[u8] = b"pass\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Save {
    Usage,
    File(PathBuf),
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum SaveError<'input> {
    #[error("Usage: .save FILE")]
    Usage,
    #[error("nucleoid: cannot write {}: {error}", .path.display())]
    Write {
        path: &'input Path,
        error: io::Error,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Saved<'input> {
    inputs: usize,
    path: &'input Path,
}

impl Display for Saved<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let noun = if self.inputs == 1 { "input" } else { "inputs" };
        write!(
            formatter,
            "Saved {} {noun} to {}.",
            self.inputs,
            self.path.display()
        )
    }
}

impl Save {
    #[must_use]
    pub(crate) fn parse(command: &str) -> Option<Self> {
        super::file_command(command, SAVE, Self::Usage, Self::File)
    }
}

impl UndoHistory {
    pub(crate) fn save<'input>(
        &self,
        save: &'input Save,
    ) -> Result<Saved<'input>, SaveError<'input>> {
        let Save::File(path) = save else {
            return Err(SaveError::Usage);
        };
        let inputs = File::create(path)
            .and_then(|file| write_program(self.program(), BufWriter::new(file)))
            .map_err(|error| SaveError::Write { path, error })?;
        Ok(Saved { inputs, path })
    }

    pub(super) fn program(&self) -> impl Iterator<Item = &str> {
        let cleared = self
            .steps
            .iter()
            .rposition(|step| matches!(step.input, Input::Clear));
        let settled: &[Arc<str>] = if cleared.is_some() {
            &[]
        } else {
            &self.settled
        };
        let steps = self.steps.iter().skip(cleared.map_or(0, |clear| clear + 1));
        settled
            .iter()
            .chain(steps.filter_map(|step| step.input.text()))
            .map(Arc::as_ref)
    }
}

pub(super) fn write_program<'text>(
    texts: impl IntoIterator<Item = &'text str>,
    mut writer: impl Write,
) -> io::Result<usize> {
    let mut inputs = 0;
    let mut open = false;
    for text in texts {
        let text = text.trim_end_matches(TRAILING);
        if text.is_empty() {
            continue;
        }
        let edges = Edges::of(text);
        if inputs > 0 && (open || edges.indented) {
            writer.write_all(SEPARATOR)?;
        }
        writer.write_all(text.as_bytes())?;
        writer.write_all(b"\n")?;
        inputs += 1;
        open = edges.open;
    }
    writer.flush()?;
    Ok(inputs)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Edges {
    indented: bool,
    open: bool,
}

impl Edges {
    fn of(text: &str) -> Self {
        match tokenize(text) {
            Ok(tokens) => Self {
                indented: tokens
                    .first()
                    .is_some_and(|first| first.token == Token::Indent),
                open: awaits_body(&tokens),
            },
            Err(_) => Self {
                indented: true,
                open: true,
            },
        }
    }
}

fn awaits_body(tokens: &[Spanned]) -> bool {
    let end = tokens
        .iter()
        .rposition(|spanned| {
            !matches!(
                spanned.token,
                Token::Newline | Token::Semicolon | Token::Dedent | Token::Eof
            )
        })
        .map_or(0, |last| last + 1);
    let statement = tokens.get(..end).unwrap_or_default();
    let after = tokens.get(end).map(|spanned| &spanned.token);
    match statement {
        [.., last] if last.token == Token::Colon => true,
        [head @ .., colon, parent] => {
            colon.token == Token::Colon
                && matches!(parent.token, Token::Identifier(_))
                && after != Some(&Token::Semicolon)
                && names_a_class(head)
        }
        _ => false,
    }
}

fn names_a_class(head: &[Spanned]) -> bool {
    let named = match head {
        [rest @ .., last] if last.token == Token::RightParen => rest
            .iter()
            .rposition(|spanned| spanned.token == Token::LeftParen)
            .and_then(|open| rest.get(..open))
            .unwrap_or_default(),
        _ => head,
    };
    matches!(
        named,
        [.., class, name]
            if class.token == Token::Keyword(Keyword::Class)
                && matches!(name.token, Token::Identifier(_))
    )
}

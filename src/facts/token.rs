use super::mistake::{Mistake, Reason};

const WHITESPACE: [char; 4] = [' ', '\t', '\n', '\r'];

const QUOTE: char = '"';

const ESCAPE_LENGTHS: [usize; 3] = [2, 6, 12];

const LONGEST_ESCAPE: &str = "\\ud800\\udc00";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Token<'text> {
    pub(super) offset: usize,
    pub(super) text: &'text str,
}

impl<'text> Token<'text> {
    pub(super) fn is_string(self) -> bool {
        self.text.starts_with(QUOTE)
    }

    pub(super) fn string(self) -> Result<String, Mistake<'text>> {
        serde_json::from_str(self.text).map_err(|_| self.string_mistake())
    }

    pub(super) fn quoted(self) -> &'text str {
        let text = self.text.strip_prefix(QUOTE).unwrap_or(self.text);
        text.strip_suffix(QUOTE).unwrap_or(text)
    }

    pub(super) fn mistake(self, reason: Reason<'text>) -> Mistake<'text> {
        Mistake {
            offset: self.offset,
            reason,
        }
    }

    fn string_mistake(self) -> Mistake<'text> {
        let mut index = 0;
        while let Some(character) = self.rest(index).chars().next() {
            let passed = match character {
                '\n' | '\r' => break,
                '\\' => escape_length(self.rest(index)).ok_or(Reason::InvalidEscape),
                control if control < ' ' => Err(Reason::ControlCharacter),
                other => Ok(other.len_utf8()),
            };
            match passed {
                Ok(length) => index += length,
                Err(reason) => {
                    return Mistake {
                        offset: self.offset + index,
                        reason,
                    };
                }
            }
        }
        self.mistake(Reason::UnterminatedString)
    }

    fn rest(self, index: usize) -> &'text str {
        self.text.get(index..).unwrap_or_default()
    }
}

fn escape_length(text: &str) -> Option<usize> {
    ESCAPE_LENGTHS.into_iter().find(|&length| {
        let escape = text.get(..length).unwrap_or(text);
        let missing = LONGEST_ESCAPE.get(escape.len()..length).unwrap_or_default();
        serde_json::from_str::<String>(&format!("{QUOTE}{escape}{missing}{QUOTE}")).is_ok()
    })
}

#[derive(Debug, Clone)]
pub(super) struct Tokens<'text> {
    text: &'text str,
    offset: usize,
}

impl<'text> Tokens<'text> {
    pub(super) fn new(text: &'text str) -> Self {
        Self { text, offset: 0 }
    }
}

impl<'text> Iterator for Tokens<'text> {
    type Item = Token<'text>;

    fn next(&mut self) -> Option<Self::Item> {
        let rest = self.text.get(self.offset..)?;
        let rest = rest.trim_start_matches(WHITESPACE);
        let offset = self.text.len() - rest.len();
        let length = match rest.chars().next()? {
            QUOTE => string_length(rest),
            first if continues_scalar(first) => rest
                .find(|character| !continues_scalar(character))
                .unwrap_or(rest.len()),
            mark => mark.len_utf8(),
        };
        self.offset = offset + length;
        rest.get(..length).map(|text| Token { offset, text })
    }
}

fn continues_scalar(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
}

fn string_length(text: &str) -> usize {
    let mut escaped = false;
    for (index, byte) in text.bytes().enumerate().skip(QUOTE.len_utf8()) {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => return index + 1,
            _ => {}
        }
    }
    text.len()
}

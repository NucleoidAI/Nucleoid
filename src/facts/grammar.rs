use std::iter::Peekable;

use serde::de::IgnoredAny;

use super::mistake::{Mistake, Reason};
use super::token::{Token, Tokens};

pub(super) fn first_mistake(text: &str) -> Mistake<'_> {
    let mut grammar = Grammar::new(text);
    while let Some(token) = grammar.tokens.next() {
        match grammar.follow(token) {
            Ok(expected) => grammar.expected = expected,
            Err(mistake) => return mistake,
        }
    }
    debug_assert_ne!(grammar.expected, Expected::Nothing);
    Mistake {
        offset: text.len(),
        reason: Reason::UnexpectedEnd,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Container {
    Object,
    List,
}

impl Container {
    fn closer(self) -> &'static str {
        match self {
            Self::Object => "}",
            Self::List => "]",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expected {
    Object,
    Entry(Container),
    Colon,
    Value,
    Separator(Container),
    Nothing,
}

#[derive(Debug)]
struct Grammar<'text> {
    tokens: Peekable<Tokens<'text>>,
    expected: Expected,
    open: Vec<Container>,
}

impl<'text> Grammar<'text> {
    fn new(text: &'text str) -> Self {
        Self {
            tokens: Tokens::new(text).peekable(),
            expected: Expected::Object,
            open: Vec::new(),
        }
    }

    fn follow(&mut self, token: Token<'text>) -> Result<Expected, Mistake<'text>> {
        match self.expected {
            Expected::Object if token.text == "{" => Ok(self.enter(Container::Object)),
            Expected::Object => Err(token.mistake(Reason::MissingObject)),
            Expected::Entry(container) | Expected::Separator(container)
                if token.text == container.closer() =>
            {
                Ok(self.leave(container))
            }
            Expected::Entry(Container::Object) if token.is_string() => {
                token.string().map(|_| Expected::Colon)
            }
            Expected::Entry(Container::Object) => Err(token.mistake(Reason::MissingName)),
            Expected::Colon if token.text == ":" => Ok(Expected::Value),
            Expected::Colon => Err(token.mistake(Reason::MissingColon)),
            Expected::Value | Expected::Entry(Container::List) => self.value(token),
            Expected::Separator(container) if token.text == "," => match self.tokens.peek() {
                Some(next) if next.text == container.closer() => {
                    Err(token.mistake(Reason::TrailingComma))
                }
                _ => Ok(Expected::Entry(container)),
            },
            Expected::Separator(container) => {
                Err(token.mistake(Reason::MissingComma(container.closer())))
            }
            Expected::Nothing => Err(token.mistake(Reason::TrailingText)),
        }
    }

    fn enter(&mut self, container: Container) -> Expected {
        self.open.push(container);
        Expected::Entry(container)
    }

    fn leave(&mut self, container: Container) -> Expected {
        let left = self.open.pop();
        debug_assert_eq!(left, Some(container));
        self.after_value()
    }

    fn after_value(&self) -> Expected {
        self.open
            .last()
            .map_or(Expected::Nothing, |&outer| Expected::Separator(outer))
    }

    fn value(&mut self, token: Token<'text>) -> Result<Expected, Mistake<'text>> {
        match token.text {
            "{" => Ok(self.enter(Container::Object)),
            "[" => Ok(self.enter(Container::List)),
            _ => scalar(token).map(|()| self.after_value()),
        }
    }
}

fn scalar(token: Token<'_>) -> Result<(), Mistake<'_>> {
    if token.is_string() {
        return token.string().map(|_| ());
    }
    if serde_json::from_str::<IgnoredAny>(token.text).is_ok() {
        return Ok(());
    }
    let numeric = token
        .text
        .starts_with(|first: char| first == '-' || first.is_ascii_digit());
    Err(token.mistake(if numeric {
        Reason::InvalidNumber
    } else {
        Reason::MissingValue
    }))
}

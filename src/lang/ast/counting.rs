use super::lexer::{Keyword, Spanned, Token};
use super::{BinaryOp, Noun, VersionSelector};
use crate::reasoning::Stage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Counting {
    Exactly,
    AtLeast,
    AtMost,
    ExactlyPercent,
    AtLeastPercent,
    AtMostPercent,
}

impl Counting {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Counting::Exactly | Counting::ExactlyPercent => "exactly",
            Counting::AtLeast | Counting::AtLeastPercent => "at least",
            Counting::AtMost | Counting::AtMostPercent => "at most",
        }
    }

    #[must_use]
    pub fn starting(tokens: &[Spanned]) -> Option<Counting> {
        prefix(tokens, Suffixes::WithPicks).map(|prefix| prefix.counting)
    }

    #[must_use]
    pub fn percentage_starting(tokens: &[Spanned]) -> Option<Counting> {
        percentage_prefix(tokens, Suffixes::WithPicks).map(|prefix| prefix.counting)
    }

    #[must_use]
    pub fn is_percentage(self) -> bool {
        matches!(
            self,
            Counting::ExactlyPercent | Counting::AtLeastPercent | Counting::AtMostPercent
        )
    }

    fn to_percentage(self) -> Counting {
        match self {
            Counting::Exactly | Counting::ExactlyPercent => Counting::ExactlyPercent,
            Counting::AtLeast | Counting::AtLeastPercent => Counting::AtLeastPercent,
            Counting::AtMost | Counting::AtMostPercent => Counting::AtMostPercent,
        }
    }

    pub(crate) fn comparison(self) -> BinaryOp {
        match self {
            Counting::Exactly | Counting::ExactlyPercent => BinaryOp::Equal,
            Counting::AtLeast | Counting::AtLeastPercent => BinaryOp::GreaterEqual,
            Counting::AtMost | Counting::AtMostPercent => BinaryOp::LessEqual,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Prefix {
    pub(crate) counting: Counting,
    pub(crate) words: usize,
    pub(crate) count_end: usize,
    pub(crate) binder: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Suffixes {
    Accepted,
    WithPicks,
}

#[derive(Debug)]
pub(crate) struct Chains<'tokens> {
    tokens: &'tokens [Spanned],
    widths: Vec<usize>,
}

impl<'tokens> Chains<'tokens> {
    pub(crate) fn new(tokens: &'tokens [Spanned], suffixes: Suffixes) -> Self {
        let mut widths = vec![0; tokens.len()];
        let mut closers = Vec::new();
        for (index, spanned) in tokens.iter().enumerate().rev() {
            let end = match &spanned.token {
                closing @ (Token::RightParen | Token::RightBracket | Token::RightBrace) => {
                    closers.push((index, closing));
                    None
                }
                opening @ (Token::LeftParen | Token::LeftBracket | Token::LeftBrace) => {
                    match closers.pop() {
                        Some((_, closing)) if !closes(opening, closing) => {
                            closers.clear();
                            None
                        }
                        Some((close, _)) if opening != &Token::LeftBrace => Some(close + 1),
                        _ => None,
                    }
                }
                _ => suffix_end(tokens, index, suffixes),
            };
            let Some(end) = end else {
                continue;
            };
            let rest = widths.get(end).copied().unwrap_or_default();
            if let Some(width) = widths.get_mut(index) {
                *width = end - index + rest;
            }
        }
        Chains { tokens, widths }
    }

    pub(crate) fn prefix_at(&self, index: usize) -> Option<Prefix> {
        let tokens = self.tokens.get(index..)?;
        let widths = self.widths.get(index..)?;
        let chain_end = |start| start + widths.get(start).copied().unwrap_or_default();
        plain(tokens, chain_end).or_else(|| percentage(tokens, chain_end))
    }
}

fn token(tokens: &[Spanned], index: usize) -> Option<&Token> {
    tokens.get(index).map(|spanned| &spanned.token)
}

pub(crate) fn words(tokens: &[Spanned], index: usize) -> Option<(Counting, usize)> {
    let Some(Token::Identifier(word)) = token(tokens, index) else {
        return None;
    };
    let next = match token(tokens, index + 1) {
        Some(Token::Identifier(next)) => next.as_str(),
        _ => "",
    };
    match (word.as_str(), next) {
        ("exactly", _) => Some((Counting::Exactly, 1)),
        ("at", "least") => Some((Counting::AtLeast, 2)),
        ("at", "most") => Some((Counting::AtMost, 2)),
        _ => None,
    }
}

pub(crate) fn prefix(tokens: &[Spanned], suffixes: Suffixes) -> Option<Prefix> {
    plain(tokens, |start| chain_end(tokens, start, suffixes))
}

pub(crate) fn percentage_prefix(tokens: &[Spanned], suffixes: Suffixes) -> Option<Prefix> {
    percentage(tokens, |start| chain_end(tokens, start, suffixes))
}

fn plain(tokens: &[Spanned], chain_end: impl Fn(usize) -> usize) -> Option<Prefix> {
    let (counting, words) = words(tokens, 0)?;
    let binder = count_end(tokens, words, chain_end)?;
    binds_at(tokens, binder).then_some(Prefix {
        counting,
        words,
        count_end: binder,
        binder,
    })
}

fn percentage(tokens: &[Spanned], chain_end: impl Fn(usize) -> usize) -> Option<Prefix> {
    let (counting, words) = words(tokens, 0)?;
    if counting == Counting::Exactly && extends_name(token(tokens, words)) {
        return None;
    }
    let sign = count_end(tokens, words, chain_end)?;
    let binder = sign + 1;
    (token(tokens, sign) == Some(&Token::Percent) && binds_at(tokens, binder)).then_some(Prefix {
        counting: counting.to_percentage(),
        words,
        count_end: sign,
        binder,
    })
}

fn binds_at(tokens: &[Spanned], binder: usize) -> bool {
    matches!(token(tokens, binder), Some(Token::Identifier(_)))
        && token(tokens, binder + 1) == Some(&Token::Keyword(Keyword::In))
}

fn extends_name(token: Option<&Token>) -> bool {
    matches!(
        token,
        Some(Token::LeftParen | Token::LeftBracket | Token::Minus | Token::Plus)
    )
}

fn count_end(
    tokens: &[Spanned],
    start: usize,
    chain_end: impl Fn(usize) -> usize,
) -> Option<usize> {
    let mut index = start;
    while let Some(width) = prefix_width(tokens, index) {
        index += width;
    }
    let chain = chain_start(tokens, index)?;
    let end = chain_end(chain);
    debug_assert!(end >= chain);
    (end > index).then_some(end)
}

fn chain_end(tokens: &[Spanned], start: usize, suffixes: Suffixes) -> usize {
    let mut index = start;
    while let Some(end) = suffix_end(tokens, index, suffixes) {
        index = end;
    }
    index
}

fn prefix_width(tokens: &[Spanned], index: usize) -> Option<usize> {
    match token(tokens, index)? {
        Token::Minus
        | Token::Plus
        | Token::Bang
        | Token::Keyword(Keyword::Not | Keyword::TypeOf) => Some(1),
        Token::Identifier(name)
            if Stage::from_name(name).is_some()
                && matches!(
                    token(tokens, index + 1),
                    Some(Token::Identifier(_) | Token::ClassRef(_))
                ) =>
        {
            Some(1)
        }
        Token::Identifier(name)
            if Noun::from_name(name).is_some()
                && token(tokens, index + 1) == Some(&Token::Keyword(Keyword::Of)) =>
        {
            Some(2)
        }
        _ => None,
    }
}

fn chain_start(tokens: &[Spanned], index: usize) -> Option<usize> {
    match token(tokens, index)? {
        Token::Number(_)
        | Token::Str(_)
        | Token::StringTemplate(_)
        | Token::FString(_)
        | Token::Template(_)
        | Token::ClassRef(_)
        | Token::Keyword(Keyword::True | Keyword::False | Keyword::Null | Keyword::This) => {
            Some(index + 1)
        }
        Token::Identifier(name) if names_count(tokens, index, name) => Some(index + 1),
        Token::LeftParen | Token::LeftBracket => Some(index),
        _ => None,
    }
}

fn names_count(tokens: &[Spanned], index: usize, name: &str) -> bool {
    let next = token(tokens, index + 1);
    let spells_class =
        matches!(name, "all" | "any" | "every") && matches!(next, Some(Token::Identifier(_)));
    !matches!(name, "is" | "lambda")
        && words(tokens, index).is_none()
        && !spells_class
        && !next.is_some_and(Token::is_arrow)
}

fn suffix_end(tokens: &[Spanned], index: usize, suffixes: Suffixes) -> Option<usize> {
    match token(tokens, index)? {
        Token::Dot => match token(tokens, index + 1)? {
            Token::Identifier(_) | Token::Keyword(_) => Some(index + 2),
            Token::LeftBrace if suffixes == Suffixes::WithPicks => names_end(tokens, index + 2),
            _ => None,
        },
        Token::LeftParen | Token::LeftBracket => group_end(tokens, index),
        Token::At => match token(tokens, index + 1) {
            Some(Token::VersionIndex(_)) => Some(index + 2),
            Some(Token::Identifier(name)) if VersionSelector::from_name(name).is_some() => {
                Some(index + 2)
            }
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn names_end(tokens: &[Spanned], start: usize) -> Option<usize> {
    let mut index = start;
    loop {
        index = past_line_breaks(tokens, index);
        if !matches!(token(tokens, index)?, Token::Identifier(_)) {
            return None;
        }
        index = past_line_breaks(tokens, index + 1);
        match token(tokens, index)? {
            Token::RightBrace => return Some(index + 1),
            Token::Comma => {
                index = past_line_breaks(tokens, index + 1);
                if token(tokens, index)? == &Token::RightBrace {
                    return Some(index + 1);
                }
            }
            _ => return None,
        }
    }
}

fn past_line_breaks(tokens: &[Spanned], start: usize) -> usize {
    let mut index = start;
    while token(tokens, index) == Some(&Token::Newline) {
        index += 1;
    }
    index
}

fn closes(opening: &Token, closing: &Token) -> bool {
    matches!(
        (opening, closing),
        (Token::LeftParen, Token::RightParen)
            | (Token::LeftBracket, Token::RightBracket)
            | (Token::LeftBrace, Token::RightBrace)
    )
}

fn group_end(tokens: &[Spanned], start: usize) -> Option<usize> {
    let mut open: Vec<&Token> = Vec::new();
    for (index, spanned) in tokens.iter().enumerate().skip(start) {
        match &spanned.token {
            opening @ (Token::LeftParen | Token::LeftBracket | Token::LeftBrace) => {
                open.push(opening);
            }
            closing @ (Token::RightParen | Token::RightBracket | Token::RightBrace) => {
                if !open.pop().is_some_and(|opening| closes(opening, closing)) {
                    return None;
                }
                if open.is_empty() {
                    return Some(index + 1);
                }
            }
            Token::Eof => return None,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests;

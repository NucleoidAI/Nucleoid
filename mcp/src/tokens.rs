#[cfg(test)]
mod tests;

use std::collections::HashSet;

use nucleoid::lang::ast::lexer::{Keyword, Token, tokenize};

#[must_use]
pub(crate) fn of(code: &str) -> Vec<Token> {
    let tokens = tokenize(code).unwrap_or_default();
    tokens.into_iter().map(|spanned| spanned.token).collect()
}

pub(crate) fn splits(tokens: &[Token]) -> impl Iterator<Item = (&[Token], &[Token])> {
    (0..tokens.len()).map(|index| tokens.split_at(index))
}

#[must_use]
pub(crate) fn opening(tokens: &[Token]) -> Option<usize> {
    tokens.iter().rposition(balance())
}

#[must_use]
pub(crate) fn closing(tokens: &[Token]) -> Option<usize> {
    tokens.iter().position(balance())
}

fn balance() -> impl FnMut(&Token) -> bool {
    let mut depth = 0_isize;
    move |token| {
        depth += match token {
            Token::LeftParen | Token::LeftBracket | Token::LeftBrace => 1,
            Token::RightParen | Token::RightBracket | Token::RightBrace => -1,
            _ => 0,
        };
        depth == 0
    }
}

#[must_use]
pub(crate) fn parameters(tokens: &[Token]) -> HashSet<&str> {
    let mut parameters = HashSet::new();
    for (preceding, following) in splits(tokens) {
        match following {
            [arrow, ..] if arrow.is_arrow() => {
                parameters.extend(formals(preceding.iter().rev()));
            }
            [
                Token::Keyword(Keyword::Def | Keyword::Function),
                _,
                header @ ..,
            ] => parameters.extend(formals(header.iter())),
            [
                Token::Keyword(Keyword::For),
                Token::Identifier(variable),
                ..,
            ] => {
                parameters.insert(variable);
            }
            _ => {}
        }
    }
    parameters
}

fn formals<'tokens>(mut tokens: impl Iterator<Item = &'tokens Token>) -> Vec<&'tokens str> {
    match tokens.next() {
        None | Some(Token::Newline) => Vec::new(),
        Some(Token::Identifier(name)) => vec![name],
        Some(_) => tokens
            .take_while(|token| {
                !matches!(token, Token::LeftParen | Token::RightParen | Token::Newline)
            })
            .filter_map(name)
            .collect(),
    }
}

fn name(token: &Token) -> Option<&str> {
    match token {
        Token::Identifier(name) => Some(name),
        _ => None,
    }
}

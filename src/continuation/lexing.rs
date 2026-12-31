use nucleoid::Position;
use nucleoid::lang::ast::lexer::{Spanned, Token, tokenize};

const TILDE: char = '~';

pub(crate) fn accepted_tokens(source: &str) -> Option<Vec<Spanned>> {
    let tokens = tokenize(source).ok()?;
    let respelled = tokens.iter().any(|spanned| {
        spanned.token == Token::NotEqual && character_at(source, spanned.position) == Some(TILDE)
    });
    (!respelled).then_some(tokens)
}

fn character_at(source: &str, position: Position) -> Option<char> {
    let line = source.split('\n').nth(position.line.checked_sub(1)?)?;
    line.chars().nth(position.column.checked_sub(1)?)
}

#[cfg(test)]
mod tests;

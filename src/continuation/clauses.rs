use std::borrow::Cow;

use nucleoid::Position;
use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token};
use nucleoid::lang::ast::parser::clause_tokens;

use super::{header_start, header_tokens, indented_alternative_header, is_layout};

const IF: Token = Token::Keyword(Keyword::If);

const ELSE: Token = Token::Keyword(Keyword::Else);

const THEN: &str = "then";

const NAME: &str = "name";

pub(super) fn with_names<'header>(header: &'header str, submission: &str) -> Cow<'header, str> {
    let before = submission.trim_end().strip_suffix(header.trim_end());
    debug_assert!(before.is_some());
    let above = before.unwrap_or_default().matches('\n').count();
    if opens_branch(header, 0) && !opens_branch(submission, above) {
        Cow::Owned(header.replace(THEN, NAME))
    } else {
        Cow::Borrowed(header)
    }
}

fn opens_branch(source: &str, above: usize) -> bool {
    clause_tokens(source).is_ok_and(|tokens| {
        tokens
            .iter()
            .any(|spanned| spanned.token == Token::Then && spanned.position.line > above)
    })
}

pub(super) fn awaits_body(header: &[Spanned]) -> bool {
    let mut tokens = header_tokens(header);
    match tokens.next_back() {
        Some(Token::Then) => true,
        Some(last) if last == &ELSE => tokens.any(|token| token == &Token::Then),
        _ => false,
    }
}

pub(super) fn opens_alternative(header: &str, submission: &str) -> bool {
    indented_alternative_header(header) && !completes_alternative(submission)
}

fn completes_alternative(submission: &str) -> bool {
    let Ok(tokens) = clause_tokens(submission) else {
        return false;
    };
    let Some((earlier, header)) = tokens.split_at_checked(header_start(&tokens)) else {
        return false;
    };
    matches!(header, [alternative, statement, ..]
        if alternative.token == ELSE
            && statement.token != IF
            && !is_layout(&statement.token)
            && spells_else(submission, alternative.position)
            && follows_then(earlier))
}

fn spells_else(source: &str, position: Position) -> bool {
    source.lines().nth(position.line - 1).is_some_and(|line| {
        line.chars()
            .skip(position.column - 1)
            .take(Keyword::Else.as_str().len())
            .eq(Keyword::Else.as_str().chars())
    })
}

fn follows_then(earlier: &[Spanned]) -> bool {
    let mut depth = 0usize;
    let mut found_code = false;
    for spanned in earlier.iter().rev() {
        match &spanned.token {
            Token::Dedent | Token::RightParen | Token::RightBracket | Token::RightBrace => {
                depth += 1;
            }
            Token::Indent | Token::LeftParen | Token::LeftBracket | Token::LeftBrace => {
                let Some(outer) = depth.checked_sub(1) else {
                    return false;
                };
                depth = outer;
            }
            _ if depth > 0 => {}
            Token::Then => return true,
            Token::Newline if found_code => return false,
            Token::Newline => {}
            _ => found_code = true,
        }
    }
    false
}

#[cfg(test)]
mod tests;

mod clauses;
mod lexing;

use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token, tokenize};
use nucleoid::lang::ast::parser::clause_tokens;
use nucleoid::lang::ast::{Counting, Quantifier};
use nucleoid::{ErrorKind, Position};

use super::INDENT;
pub(super) use lexing::accepted_tokens;

const BINDER_WORDS: [Quantifier; 6] = [
    Quantifier::None,
    Quantifier::The,
    Quantifier::Most,
    Quantifier::First,
    Quantifier::Last,
    Quantifier::Count,
];

const AT: &str = "at";

const DISTINCT: &str = "distinct";

const THOSE: &str = "those";

#[derive(Default)]
pub(super) struct Pending {
    pub(super) source: String,
    multiline: bool,
    pub(super) indentation: String,
}

impl Pending {
    pub(super) fn accept(&mut self, line: &str) -> Option<String> {
        if line.trim().is_empty() {
            if unterminated_block_comment(&self.source) || opens_function_body(&self.source) {
                self.source.push_str(line);
                self.source.push('\n');
                return None;
            }
            return (!self.source.is_empty()).then(|| self.take());
        }

        // A block comment may span physical reads. Inspect the complete pending
        // source when it closes, rather than treating its contents as headers.
        let continued;
        let header = if unterminated_block_comment(&self.source) {
            continued = format!("{}{line}", self.source);
            continued.as_str()
        } else {
            line
        };
        self.source.push_str(line);
        self.source.push('\n');
        let header = clauses::with_names(header, &self.source);
        let opens_body = indented_body_header(&header);
        self.multiline |= opens_body;
        let indentation_hint = indentation_after(&header, &self.source, opens_body);

        if unterminated_block_comment(&self.source) {
            self.indentation.clear();
            return None;
        }
        if self.multiline || opens_function_body(&self.source) {
            self.indentation = indentation_hint;
            return None;
        }
        Some(self.take())
    }

    fn take(&mut self) -> String {
        self.multiline = false;
        self.indentation.clear();
        std::mem::take(&mut self.source)
    }
}

pub(super) fn unterminated_block_comment(source: &str) -> bool {
    tokenize(source).is_err_and(|error| {
        error.kind() == ErrorKind::Syntax && error.message() == "Unterminated block comment"
    })
}

fn opens_function_body(source: &str) -> bool {
    let Some(tokens) = accepted_tokens(source) else {
        return false;
    };
    let mut tokens = header_tokens(&tokens).peekable();
    let mut previous: Option<&Token> = None;
    let mut declares = false;
    let mut opened = 0usize;
    let mut closed = 0usize;
    while let Some(token) = tokens.next() {
        match token {
            Token::Keyword(Keyword::Function)
                if !matches!(previous, Some(Token::Dot | Token::DotAssign)) =>
            {
                declares |= matches!(tokens.peek(), Some(Token::Identifier(_)));
            }
            Token::LeftBrace => opened += 1,
            Token::RightBrace => closed += 1,
            _ => {}
        }
        previous = Some(token);
    }
    declares && opened > closed
}

fn is_layout(token: &Token) -> bool {
    matches!(
        token,
        Token::Newline | Token::Indent | Token::Dedent | Token::Eof
    )
}

/// Use the last logical code line, not text inside a trailing multiline
/// comment.
fn lex_header(source: &str) -> nucleoid::Result<Vec<Spanned>> {
    let mut tokens = clause_tokens(source)?;
    let start = header_start(&tokens);
    tokens.drain(..start);
    Ok(tokens)
}

fn header_start(tokens: &[Spanned]) -> usize {
    let Some(last) = tokens
        .iter()
        .rposition(|spanned| !is_layout(&spanned.token))
    else {
        return 0;
    };
    let mut start = tokens
        .iter()
        .take(last)
        .rposition(|spanned| spanned.token == Token::Newline)
        .map_or(0, |index| index + 1);
    while start < last
        && tokens
            .get(start)
            .is_some_and(|spanned| is_layout(&spanned.token))
    {
        start += 1;
    }
    start
}

pub(super) fn indented_body_header(line: &str) -> bool {
    if indented_named_arrow_header(line)
        || indented_try_header(line)
        || indented_condition_header(line, Keyword::If)
    {
        return true;
    }
    let Ok(header) = lex_header(line) else {
        return false;
    };
    let mut tokens = header_tokens(&header);
    let first = tokens.next();
    let last = tokens.next_back();
    clauses::awaits_body(&header)
        || matches!(last, Some(Token::Colon))
        || (matches!(first, Some(Token::Keyword(Keyword::For)))
            && matches!(last, Some(Token::Identifier(_)))
            && tokens.next().is_none())
        || (matches!(first, Some(Token::Keyword(Keyword::Class)))
            && matches!(last, Some(Token::Identifier(_)))
            && matches!(tokens.next_back(), Some(Token::Colon)))
}

pub(super) fn next_indentation(source: &str, opens_body: bool) -> String {
    indentation_after(source, source, opens_body)
}

fn indentation_after(header: &str, submission: &str, opens_body: bool) -> String {
    let code_position = lex_header(header).ok().and_then(|tokens| {
        let last = tokens
            .iter()
            .rev()
            .find(|spanned| !is_layout(&spanned.token))?;
        tokens
            .iter()
            .find(|spanned| spanned.position.line == last.position.line)
            .map(|spanned| spanned.position)
    });
    let mut indentation: String = match code_position {
        Some(position) => comment_free_indentation(header, position),
        None => header
            .lines()
            .next_back()
            .unwrap_or_default()
            .chars()
            .take_while(|character| matches!(character, ' ' | '\t'))
            .collect(),
    };
    // A pasted, balanced conditional header may span several physical lines.
    if opens_body || clauses::opens_alternative(header, submission) {
        indentation.push_str(INDENT);
    }
    indentation
}

/// Before the first code token, only whitespace and comments can contribute
/// layout. Copy real indentation, never the columns occupied by a comment.
fn comment_free_indentation(source: &str, position: Position) -> String {
    let start: usize = source
        .split_inclusive('\n')
        .take(position.line - 1)
        .map(str::len)
        .sum();
    let prefix: String = source
        .get(start..)
        .unwrap_or_default()
        .chars()
        .take(position.column - 1)
        .collect();
    let mut remainder = prefix.as_str();
    if unterminated_block_comment(source.get(..start).unwrap_or_default()) {
        remainder = remainder.split_once("*/").map_or("", |(_, tail)| tail);
    }
    let mut indentation = String::new();
    while !remainder.is_empty() {
        if let Some(body) = remainder.strip_prefix("/*") {
            remainder = body.split_once("*/").map_or("", |(_, tail)| tail);
        } else {
            let mut characters = remainder.chars();
            let Some(character) = characters.next() else {
                break;
            };
            if !matches!(character, ' ' | '\t' | '\r' | '\u{c}') {
                break;
            }
            if matches!(character, ' ' | '\t') {
                indentation.push(character);
            }
            remainder = characters.as_str();
        }
    }
    indentation
}

fn indented_alternative_header(line: &str) -> bool {
    if indented_condition_header(line, Keyword::Else) {
        return true;
    }
    let Ok(tokens) = lex_header(line) else {
        return false;
    };
    let mut tokens = header_tokens(&tokens);
    match tokens.next() {
        Some(Token::Keyword(Keyword::Else)) => tokens.next().is_none(),
        Some(Token::Keyword(Keyword::Catch)) => match tokens.next() {
            None => true,
            Some(Token::Identifier(_)) => tokens.next().is_none(),
            Some(Token::LeftParen) => {
                matches!(tokens.next(), Some(Token::Identifier(_)))
                    && matches!(tokens.next(), Some(Token::RightParen))
                    && tokens.next().is_none()
            }
            _ => false,
        },
        _ => false,
    }
}

/// Buffer only a lexical, nonempty balanced condition without a suite delimiter.
/// A top-level conditional expression's colon pairs with its `?`; it is not a
/// suite delimiter. Alternatives only adjust indentation inside an existing
/// submission; they do not start one. This is not expression validation:
/// commit/EOF still runs the unchanged real parser, including its body
/// requirements and resource bounds.
fn indented_condition_header(line: &str, keyword: Keyword) -> bool {
    let Ok(header) = lex_header(line) else {
        return false;
    };
    let Some(start) = condition_start(&header, keyword) else {
        return false;
    };
    let mut tokens = header
        .iter()
        .map(|spanned| &spanned.token)
        .enumerate()
        .skip(start);
    let mut nonempty = false;
    let mut delimiters = Vec::new();
    let mut conditionals = 0usize;
    let mut counting = false;
    while let Some((index, token)) = tokens.next() {
        match token {
            Token::At if reads_at(&header, index) => {
                tokens.next();
            }
            Token::At => return false,
            Token::Eof => return nonempty && delimiters.is_empty() && conditionals == 0,
            Token::Newline | Token::Dedent if delimiters.is_empty() => {
                return nonempty
                    && conditionals == 0
                    && tokens.all(|(_, rest)| {
                        matches!(rest, Token::Newline | Token::Dedent | Token::Eof)
                    });
            }
            Token::Question if delimiters.is_empty() => conditionals += 1,
            Token::Identifier(_)
                if delimiters.is_empty() && opens_condition(&header, index, &mut counting) =>
            {
                conditionals += 1;
            }
            Token::Keyword(Keyword::In) if delimiters.is_empty() => {
                counting &= names_member(&header, index);
            }
            Token::Colon if delimiters.is_empty() && conditionals > 0 => conditionals -= 1,
            Token::Then | Token::Colon | Token::ColonAssign | Token::Semicolon | Token::Indent
                if delimiters.is_empty() =>
            {
                return false;
            }
            Token::LeftParen | Token::LeftBracket | Token::LeftBrace => {
                delimiters.push(token);
            }
            Token::RightParen | Token::RightBracket | Token::RightBrace
                if !closes(delimiters.pop(), token) =>
            {
                return false;
            }
            _ => {}
        }
        nonempty = true;
    }
    false
}

fn condition_start(header: &[Spanned], keyword: Keyword) -> Option<usize> {
    let mut tokens = header.iter().map(|spanned| &spanned.token);
    if tokens.next() != Some(&Token::Keyword(keyword)) {
        return None;
    }
    let else_if = keyword == Keyword::Else && tokens.next() == Some(&Token::Keyword(Keyword::If));
    Some(if else_if { 2 } else { 1 })
}

fn reads_at(tokens: &[Spanned], at: usize) -> bool {
    match tokens.get(at + 1).map(|spanned| &spanned.token) {
        Some(Token::VersionIndex(_)) => true,
        Some(Token::Identifier(name)) => {
            matches!(name.as_str(), "first" | "last" | "previous") || marks_variable(tokens, at)
        }
        _ => false,
    }
}

fn marks_variable(tokens: &[Spanned], at: usize) -> bool {
    let token = |back: usize| {
        at.checked_sub(back)
            .and_then(|index| tokens.get(index))
            .map(|spanned| &spanned.token)
    };
    let compares = |back: usize| {
        matches!(token(back), Some(Token::Identifier(word)) if word == "is")
            && token(back + 1).is_some_and(ends_operand)
    };
    let follows_comparison =
        compares(1) || (token(1) == Some(&Token::Keyword(Keyword::Not)) && compares(2));
    let adjacent = matches!(
        (tokens.get(at), tokens.get(at + 1)),
        (Some(mark), Some(name)) if name.position.line == mark.position.line
            && name.position.column == mark.position.column + 1
    );
    follows_comparison && adjacent
}

fn ends_operand(token: &Token) -> bool {
    matches!(
        token,
        Token::Identifier(_)
            | Token::ClassRef(_)
            | Token::Number(_)
            | Token::VersionIndex(_)
            | Token::Str(_)
            | Token::StringTemplate(_)
            | Token::FString(_)
            | Token::Template(_)
            | Token::Regex(_)
            | Token::RightParen
            | Token::RightBracket
            | Token::RightBrace
            | Token::Keyword(
                Keyword::True | Keyword::False | Keyword::Null | Keyword::This | Keyword::Super
            )
    )
}

fn closes(open: Option<&Token>, close: &Token) -> bool {
    matches!(
        (open, close),
        (Some(Token::LeftParen), Token::RightParen)
            | (Some(Token::LeftBracket), Token::RightBracket)
            | (Some(Token::LeftBrace), Token::RightBrace)
    )
}

fn opens_condition(header: &[Spanned], index: usize, counting: &mut bool) -> bool {
    let window = header.get(index..).unwrap_or_default();
    if Counting::starting(window)
        .or_else(|| Counting::percentage_starting(window))
        .is_some()
    {
        *counting = true;
        return true;
    }
    match window {
        [word, binder, keyword, ..] => {
            Quantifier::starting(&word.token, &binder.token, &keyword.token).is_some()
                || opens_distinct(window)
                || (!*counting
                    && opens_binder_word(&word.token, &binder.token, &keyword.token)
                    && !completes_at_most(header, index))
        }
        _ => false,
    }
}

fn completes_at_most(header: &[Spanned], index: usize) -> bool {
    let words = index
        .checked_sub(1)
        .and_then(|before| header.get(before..=index));
    matches!(
        words,
        Some([at, most])
            if is_identifier(&at.token, AT) && is_identifier(&most.token, Quantifier::Most.as_str())
    )
}

fn is_identifier(token: &Token, name: &str) -> bool {
    matches!(token, Token::Identifier(identifier) if identifier == name)
}

fn opens_distinct(window: &[Spanned]) -> bool {
    matches!(window, [word, distinct, binder, keyword, ..]
        if matches!(&word.token, Token::Identifier(name) if name == "all" || name == "every")
            && is_identifier(&distinct.token, DISTINCT)
            && matches!(binder.token, Token::Identifier(_))
            && keyword.token == Token::Keyword(Keyword::In))
}

fn opens_binder_word(word: &Token, binder: &Token, keyword: &Token) -> bool {
    matches!(word, Token::Identifier(name)
        if name == THOSE || BINDER_WORDS.iter().any(|quantifier| name == quantifier.as_str()))
        && matches!(binder, Token::Identifier(_))
        && *keyword == Token::Keyword(Keyword::In)
}

fn names_member(tokens: &[Spanned], at: usize) -> bool {
    at.checked_sub(1)
        .and_then(|index| tokens.get(index))
        .is_some_and(|spanned| spanned.token == Token::Dot)
}

/// Buffer a lexical named-arrow header, not anonymous arrows or arrow text in
/// literals/comments. Either spelling, `=>` or `->`, ends the header. The
/// parser still owns parameter validation and the real indentation
/// requirement when the input is committed.
fn indented_named_arrow_header(line: &str) -> bool {
    let Ok(tokens) = lex_header(line) else {
        return false;
    };
    let mut tokens = header_tokens(&tokens);
    matches!(tokens.next(), Some(Token::Keyword(Keyword::Def)))
        && matches!(tokens.next(), Some(Token::Identifier(_)))
        && tokens.next_back().is_some_and(Token::is_arrow)
        && !tokens.any(Token::is_arrow)
}

/// A bare try starts the existing buffer; catch stays in that same submission.
/// Lexing the whole line rejects malformed suffixes rather than hiding errors.
/// The parser still validates both suites when blank-line commit or EOF runs it.
fn indented_try_header(line: &str) -> bool {
    let Ok(tokens) = lex_header(line) else {
        return false;
    };
    let mut tokens = header_tokens(&tokens);
    matches!(tokens.next(), Some(Token::Keyword(Keyword::Try))) && tokens.next().is_none()
}

fn header_tokens(tokens: &[Spanned]) -> impl DoubleEndedIterator<Item = &Token> {
    tokens
        .iter()
        .map(|spanned| &spanned.token)
        .filter(|token| !is_layout(token))
}

#[cfg(test)]
mod tests;

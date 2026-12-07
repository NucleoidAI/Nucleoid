use super::Parser;
use crate::lang::ast::lexer::Token;

const DOUBLE_STAR: &str = "**";

const DOT_TOKENS: usize = 3;

const DOUBLE_STAR_TOKENS: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DoubleStars {
    Accepted,
    Read,
}

impl Parser {
    pub(super) fn mentions_double_stars(&self) -> bool {
        self.tokens.iter().any(|spanned| match &spanned.token {
            Token::StarStar => true,
            token => token
                .template_text()
                .is_some_and(|raw| raw.contains(DOUBLE_STAR)),
        })
    }

    pub(super) fn spread_marker_length(&self) -> Option<usize> {
        if self.starts_rest_parameter() {
            return Some(DOT_TOKENS);
        }
        (self.run.double_stars == DoubleStars::Read && self.check(&Token::StarStar))
            .then_some(DOUBLE_STAR_TOKENS)
    }
}

use super::lexer::{Keyword, Token};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantifier {
    All,
    Any,
    None,
    The,
    Most,
    Distinct,
    Equal,
    First,
    Last,
    Count,
    One,
}

impl Quantifier {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Quantifier::All => "all",
            Quantifier::Any => "any",
            Quantifier::None => "none",
            Quantifier::The => "the",
            Quantifier::Most => "most",
            Quantifier::Distinct => "all distinct",
            Quantifier::Equal => "all equal",
            Quantifier::First => "first",
            Quantifier::Last => "last",
            Quantifier::Count => "count",
            Quantifier::One => "one",
        }
    }

    #[must_use]
    pub fn starting(word: &Token, binder: &Token, keyword: &Token) -> Option<Quantifier> {
        match (word, binder, keyword) {
            (Token::Identifier(word), Token::Identifier(_), Token::Keyword(Keyword::In)) => {
                match word.as_str() {
                    "all" | "every" => Some(Quantifier::All),
                    "any" => Some(Quantifier::Any),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

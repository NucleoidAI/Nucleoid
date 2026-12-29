use std::fmt::{self, Debug, Formatter};

use bm25::{Embedder, EmbedderBuilder, Scorer, Tokenizer};
use rust_stemmers::{Algorithm, Stemmer};

const RELEVANT: f32 = 0.4;
const SYMBOLS: &str = "!#$%&*+-./:<=>?@^|~";
const TELLING_SYMBOLS: &str = "$%?@^";
const QUESTION_WORDS: [&str; 24] = [
    "a", "an", "can", "could", "do", "does", "example", "examples", "how", "i", "language", "my",
    "need", "nucleoid", "please", "should", "syntax", "to", "want", "way", "we", "what", "which",
    "you",
];

pub(super) struct Index<T> {
    items: Vec<T>,
    embedder: Embedder<u32, Words>,
    scorer: Scorer<usize>,
}

impl<T: Debug> Debug for Index<T> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Index")
            .field("items", &self.items)
            .finish_non_exhaustive()
    }
}

impl<T> Index<T> {
    #[must_use]
    pub(super) fn new(items: Vec<T>, describe: impl Fn(&T) -> String) -> Self {
        let texts: Vec<String> = items.iter().map(describe).collect();
        let corpus: Vec<&str> = texts.iter().map(String::as_str).collect();
        let embedder = EmbedderBuilder::with_tokenizer_and_fit_to_corpus(Words, &corpus).build();
        let mut scorer = Scorer::new();
        for (index, text) in corpus.into_iter().enumerate() {
            scorer.upsert(&index, embedder.embed(text));
        }
        Self {
            items,
            embedder,
            scorer,
        }
    }

    #[must_use]
    pub(super) fn best(&self, query: &str, count: usize) -> Vec<&T> {
        let mut matches = self.scorer.matches(&self.embedder.embed(query));
        matches.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.id.cmp(&b.id)));
        let enough = matches.first().map_or(0.0, |best| best.score * RELEVANT);
        matches
            .into_iter()
            .take_while(|found| found.score > 0.0 && found.score >= enough)
            .take(count)
            .filter_map(|found| self.items.get(found.id))
            .collect()
    }
}

#[derive(Debug, Clone, Copy)]
struct Words;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Symbol,
    Other,
}

impl Kind {
    fn of(character: char) -> Self {
        if character.is_alphanumeric() || character == '_' {
            Self::Word
        } else if SYMBOLS.contains(character) {
            Self::Symbol
        } else {
            Self::Other
        }
    }
}

impl Tokenizer for Words {
    fn tokenize(&self, text: &str) -> Vec<String> {
        let stemmer = Stemmer::create(Algorithm::English);
        let characters: Vec<char> = text.chars().collect();
        let mut tokens = Vec::new();
        for run in characters.chunk_by(|a, b| Kind::of(*a) == Kind::of(*b)) {
            match run.first().copied().map(Kind::of) {
                Some(Kind::Word) => {
                    let mut words = words(run);
                    words.retain(|word| !QUESTION_WORDS.contains(&word.as_str()));
                    tokens.extend(words.iter().map(|word| stemmer.stem(word).into_owned()));
                }
                Some(Kind::Symbol) if telling(run) => tokens.push(run.iter().collect()),
                _ => {}
            }
        }
        tokens
    }
}

fn telling(symbols: &[char]) -> bool {
    match symbols {
        [symbol] => TELLING_SYMBOLS.contains(*symbol),
        _ => true,
    }
}

fn words(run: &[char]) -> Vec<String> {
    let parts: Vec<String> = run
        .chunk_by(|a, b| !(a.is_lowercase() && b.is_uppercase()) && *b != '_' && *a != '_')
        .map(lowercase)
        .filter(|part| part.contains(char::is_alphabetic))
        .collect();
    let whole = lowercase(run);
    if parts.len() < 2 || parts.contains(&whole) {
        parts
    } else {
        std::iter::once(whole).chain(parts).collect()
    }
}

fn lowercase(characters: &[char]) -> String {
    characters.iter().flat_map(|c| c.to_lowercase()).collect()
}

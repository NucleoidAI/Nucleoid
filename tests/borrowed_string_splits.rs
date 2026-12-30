use std::fmt::Debug;
use std::iter::{self, FusedIterator};

use nucleoid::builtins::{self, StringSplit};
use nucleoid::{Result, Runtime, Value};

const ATOMS: [&str; 5] = ["a", ",", "e", "\u{301}", "🪁"];

const SEPARATORS: [&str; 11] = [
    "",
    "a",
    ",",
    "aa",
    "a,a",
    "🪁🪁",
    "e\u{301}",
    ",🪁,",
    "\u{301}",
    "🪁",
    "a,e\u{301},🪁,a,e\u{301},🪁",
];

fn texts() -> Vec<String> {
    let mut texts = vec![String::new()];
    let mut longest = vec![String::new()];
    for _ in 0..3 {
        longest = longest
            .iter()
            .flat_map(|prefix| ATOMS.iter().map(move |atom| format!("{prefix}{atom}")))
            .collect();
        texts.extend(longest.iter().cloned());
    }
    texts
}

fn offset(text: &str, part: &str) -> usize {
    let start = text.as_ptr().addr();
    let at = part.as_ptr().addr();
    assert!(
        start <= at && at + part.len() <= start + text.len(),
        "{part:?} is not borrowed from {text:?}"
    );
    at - start
}

fn occurrences(text: &str, separator: &str) -> Vec<usize> {
    assert!(!separator.is_empty());
    let (text, separator) = (text.as_bytes(), separator.as_bytes());
    let mut found = Vec::new();
    let mut at = 0;
    while at + separator.len() <= text.len() {
        if text[at..].starts_with(separator) {
            found.push(at);
            at += separator.len();
        } else {
            at += 1;
        }
    }
    found
}

fn parts_value(text: &str, separator: &str) -> Value {
    Value::List(
        builtins::string_split(text, separator)
            .map(Value::string)
            .collect(),
    )
}

fn contract<T: Clone + Debug + Send + Sync + FusedIterator>(_: &T) {}

#[test]
fn parts_borrow_only_the_text_and_outlive_the_separator() {
    let text = String::from("Aé,,🪁");
    let (fields, scalars): (Vec<&str>, Vec<&str>) = {
        let comma = String::from(",");
        let nothing = String::new();
        (
            builtins::string_split(&text, &comma).collect(),
            builtins::string_split(&text, &nothing).collect(),
        )
    };
    assert_eq!(fields, ["Aé", "", "🪁"]);
    assert_eq!(scalars, ["A", "é", ",", ",", "🪁"]);
    let starts =
        |parts: &[&str]| -> Vec<usize> { parts.iter().map(|part| offset(&text, part)).collect() };
    assert_eq!(starts(&fields), [0, 4, 5]);
    assert_eq!(starts(&scalars), [0, 1, 3, 4, 5]);
}

#[test]
fn an_empty_separator_yields_each_scalar_value_in_place() {
    for text in texts() {
        let parts: Vec<&str> = builtins::string_split(&text, "").collect();
        let mut next = 0;
        for part in &parts {
            assert_eq!(part.chars().count(), 1, "{text:?}");
            assert_eq!(offset(&text, part), next, "{text:?}");
            next += part.len();
        }
        assert_eq!(next, text.len(), "{text:?}");
        assert_eq!(parts.concat(), text);
        assert_eq!(parts.len(), text.chars().count(), "{text:?}");
    }
    let marked: Vec<&str> = builtins::string_split("e\u{301}", "").collect();
    assert_eq!(marked, ["e", "\u{301}"]);
    assert_eq!(builtins::string_split("", "").next(), None);
}

#[test]
fn other_separators_yield_the_text_around_their_leftmost_occurrences() {
    for text in texts() {
        for separator in SEPARATORS.into_iter().filter(|s| !s.is_empty()) {
            let parts: Vec<&str> = builtins::string_split(&text, separator).collect();
            let found = occurrences(&text, separator);
            assert_eq!(parts.len(), found.len() + 1, "{text:?} {separator:?}");
            let starts = iter::once(0).chain(found.iter().map(|at| at + separator.len()));
            let ends = found.iter().copied().chain(iter::once(text.len()));
            for ((part, start), end) in parts.iter().zip(starts).zip(ends) {
                assert_eq!(offset(&text, part), start, "{text:?} {separator:?}");
                assert_eq!(part.len(), end - start, "{text:?} {separator:?}");
                assert!(!part.contains(separator), "{text:?} {separator:?}");
            }
            assert_eq!(parts.join(separator), text, "{separator:?}");
        }
    }
    for (text, separator, expected) in [
        ("aaa", "aa", &["", "a"][..]),
        (",a,", ",", &["", "a", ""]),
        ("a,,b", ",", &["a", "", "b"]),
        ("", ",", &[""]),
        ("a", "a,e\u{301},🪁", &["a"]),
    ] {
        let parts: Vec<&str> = builtins::string_split(text, separator).collect();
        assert_eq!(parts, expected, "{text:?} {separator:?}");
    }
}

#[test]
fn the_language_selects_the_same_parts() -> Result<()> {
    let mut runtime = Runtime::new();
    for text in texts() {
        let mut calls: Vec<String> = SEPARATORS
            .iter()
            .map(|separator| format!("\"{text}\".split(\"{separator}\")"))
            .collect();
        calls.extend(
            ["chars", "toCharArray", "ToCharArray"].map(|name| format!("\"{text}\".{name}()")),
        );
        let program = format!("[{}]", calls.join(", "));
        let mut expected: Vec<Value> = SEPARATORS
            .iter()
            .map(|separator| parts_value(&text, separator))
            .collect();
        expected.extend(iter::repeat_n(parts_value(&text, ""), 3));
        assert_eq!(runtime.run(&program)?, Value::List(expected), "{program}");
    }
    Ok(())
}

#[test]
fn the_iterator_is_fused_cloneable_and_hints_its_remaining_parts() {
    for text in texts() {
        for separator in SEPARATORS {
            let mut parts: StringSplit<'_, '_> = builtins::string_split(&text, separator);
            contract(&parts);
            let all: Vec<&str> = parts.clone().collect();
            for taken in 0..=all.len() {
                let rest: Vec<&str> = parts.clone().collect();
                assert_eq!(rest, all[taken..], "{text:?} {separator:?}");
                let (lower, upper) = parts.size_hint();
                assert!(lower <= rest.len(), "{text:?} {separator:?}");
                assert!(upper.is_none_or(|upper| rest.len() <= upper), "{text:?}");
                assert_eq!(parts.next(), all.get(taken).copied());
            }
            assert_eq!(parts.next(), None, "{text:?} {separator:?}");
        }
    }
}

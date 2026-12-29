mod guide;

use super::source::{forms, sections};
use super::{Docs, MAX_CHARACTERS};

const NEEDED_HITS: usize = 40;

const LOOKUPS: [(&str, &str); 44] = [
    (
        "how do I write a constraint",
        "A constraint refuses a change",
    ),
    ("solve", "Solve statements"),
    ("optimize maximize value", "Maximize and minimize"),
    ("what-if hypothetical suppose", "Hypotheticals"),
    ("why derivation", "Why lists the rules"),
    ("count instances with a condition", "count"),
    ("sort by a key", "sorting by key"),
    ("partition a list by a condition", "partitions"),
    ("list comprehension", "List comprehensions"),
    ("inheritance extends", "Extends clauses"),
    ("exception handling try except", "except clauses"),
    ("string interpolation", "F-strings"),
    ("f-string", "F-strings"),
    ("range of numbers", "Integer range literals"),
    ("..<", "Integer range literals"),
    (":=", "Facts and rules"),
    ("one-time assignment", "Value assignment"),
    ("previous value of a variable", "Read-only state versions"),
    ("@previous", "Read-only state versions"),
    ("optional chaining or null default", "Nullish coalescing"),
    ("??", "Nullish coalescing"),
    ("remove an instance", "Population instance removal"),
    ("delete instances", "Population"),
    ("sum of a list", "List and population sums"),
    ("average", "averages"),
    ("standard deviation", "standard deviations"),
    ("largest item by property", "extreme items"),
    ("loop n times", "Repeat loops"),
    ("while loop", "While loops"),
    ("enum", "Enum declarations"),
    ("spread object", "Object spread entries"),
    ("transitive closure ancestors", "Transitive property paths"),
    ("reachable", "Links between instances"),
    ("recursion", "Links between instances"),
    ("graph search", "Links between instances"),
    (
        "which cities are reachable from Oslo",
        "Links between instances",
    ),
    ("swap two variables simultaneously", "Simultaneous updates"),
    ("modulo negative", "floored modulo"),
    ("at least two workers", "Counting quantifiers"),
    ("named arguments", "named arguments"),
    ("string methods", "string"),
    ("lambda", "lambda"),
    ("destructuring", "Destructuring"),
    ("affects", "reasoning selections"),
];

#[test]
fn a_question_finds_its_section() {
    let docs = Docs::new().unwrap();
    let missed: Vec<String> = LOOKUPS
        .iter()
        .filter_map(|(query, expected)| {
            let found: Vec<&str> = docs
                .sections
                .best(query, 4)
                .into_iter()
                .map(|section| section.title.as_str())
                .collect();
            let hit = found
                .iter()
                .any(|title| title.to_lowercase().contains(&expected.to_lowercase()));
            (!hit).then(|| format!("{query}: expected {expected}, found {found:#?}"))
        })
        .collect();
    let hits = LOOKUPS.len() - missed.len();
    assert!(hits >= NEEDED_HITS, "{}", missed.join("\n"));
}

#[test]
fn answers_are_short() {
    let docs = Docs::new().unwrap();
    for (query, _) in LOOKUPS {
        let answer = docs.search(query);
        assert!(
            answer.len() <= MAX_CHARACTERS + 200,
            "{query}: {}",
            answer.len()
        );
        assert_eq!(answer.matches("```").count() % 2, 0, "{query}: {answer}");
    }
}

#[test]
fn nothing_found_is_said() {
    let answer = Docs::new().unwrap().search("xylophone");
    assert!(answer.contains("Nothing in the documentation matches `xylophone`"));
}

#[test]
fn texts_carry_no_links_and_no_arc() {
    let sections = sections().unwrap();
    let forms = forms().unwrap();
    assert!(sections.len() > 200, "{}", sections.len());
    assert!(forms.len() > 200, "{}", forms.len());
    let texts = sections
        .iter()
        .flat_map(|section| [&section.title, &section.text])
        .chain(&forms);
    for text in texts {
        for unwanted in ["](docs/", "](nuc-", "](#", "Full detail", "ARC", "arc/"] {
            assert!(!text.contains(unwanted), "{unwanted} in {text}");
        }
    }
}

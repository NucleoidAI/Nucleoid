mod common;

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::builtins::string_method;
use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid lists the characters of text with chars toCharArray and ToCharArray exactly as split with an empty separator does",
    "Nucleoid keeps the letters of a guessed word live with chars toCharArray and ToCharArray through properties indexes and calls",
    "Nucleoid uses the character list names in a class level rule and a function keeps the error of a call with arguments and rolls back a name that is not text",
];
const REFERENCE_TITLE: &str =
    "Nucleoid keeps a word's letters live with chars toCharArray and ToCharArray";
const README_TITLE: &str = "Character lists keep a password's digits and distinct symbols live";
const EXAMPLES_TITLE: &str =
    "Character lists keep a board's cells and wall counts live as rows arrive";

const ALIASES: [&str; 3] = ["chars", "toCharArray", "ToCharArray"];

const SPELLING: &str = ".split(\"\")";

const SPELLING_IN_JSON: &str = ".split(\\\"\\\")";

const TWIN: &str = "qzx";

const KIND_ERROR: &str = "TypeError: number.ToCharArray is not a function";

const KIND_ERROR_SPELLED: &str = "TypeError: number.split is not a function";

const NEAR_MISSES: [&str; 19] = [
    "Chars",
    "CHARS",
    "tocharArray",
    "tochararray",
    "ToChararray",
    "toCharacterArray",
    "to_char_array",
    "charArray",
    "toChars",
    "toCharList",
    "characters",
    "codePoints",
    "codeUnits",
    "runes",
    "bytes",
    "each_char",
    "char_indices",
    "grapheme_clusters",
    "toList",
];

const SETUP: &str = "text = \"añ😀\"\nwords = [\"ab\", \"cd\"]\nbox = {text: \"xy\", inner: {text: \"deep\"}, chars: () => \"own c\", toCharArray: () => \"own t\", ToCharArray: () => \"own T\"}\nplain = {a: 1}\nxs = [1, 2]\nn = 5\nflag = true\nnothing = null\nf = x -> x\nd = Date(0)\nclass Item\nitem = Item(name=\"it\")\nclass Tool:\n    def chars() => \"tool c\"\n    def toCharArray() => \"tool t\"\n    def ToCharArray() => \"tool T\"\ntool = Tool()\ndef pick() => \"pq\"\n";

const SETUP_LINES: usize = 18;

const TEXT_RECEIVERS: [&str; 19] = [
    "\"añ😀\"",
    "\"\"",
    "text",
    "box.text",
    "box.inner.text",
    "words[1]",
    "text[1:]",
    "`x${n}`",
    "f\"y{n}\"",
    "pick()",
    "words.join(\"\")",
    "text.trim()",
    "text.value",
    "String(n)",
    "n.toString()",
    "(text)",
    "item.name",
    "words.map(w -> w + \"!\")[0]",
    "text.split(\"\").join(\"-\")",
];

const OTHER_RECEIVERS: [&str; 24] = [
    "[1, 2]",
    "xs",
    "words",
    "text.split(\"\")",
    "n",
    "(5)",
    "xs.length",
    "true",
    "flag",
    "nothing",
    "box.missing",
    "box",
    "plain",
    "item",
    "tool",
    "Item",
    "Tool",
    "f",
    "d",
    "/a/",
    "Math",
    "String",
    "Date",
    "Number",
];

const ARGUMENTS: [&str; 7] = ["", "1", "0, 2", "\"\"", "null", "x -> x", "missing"];

const CONTEXTS: [&str; 6] = [
    "CALL",
    "t = CALL\nt",
    "def g() => CALL\ng()",
    "r = [CALL, true ? CALL : 0]\nr",
    "try: CALL catch: error",
    "t = CALL\ntext = \"zz\"\nn = 8\nwords.push(\"ef\")\nbox.text = \"uv\"\nt",
];

const PIECES: [&str; 16] = [
    "a",
    "Z",
    "0",
    " ",
    "-",
    "#",
    "'",
    "é",
    "\u{301}",
    "😀",
    "中",
    "\u{200d}",
    "\u{fe0f}",
    "👍",
    "\u{1f3fd}",
    "ß",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn documents() -> [(&'static str, Vec<common::Case>); 4] {
    [
        ("spec", common::cases(include_str!("../nucleoid.spec.md"))),
        ("reference", common::cases(include_str!("reference.md"))),
        (
            "readme",
            common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        ),
        (
            "examples",
            common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
        ),
    ]
}

fn own_titles() -> impl Iterator<Item = &'static str> {
    SPEC_TITLES
        .into_iter()
        .chain([REFERENCE_TITLE, README_TITLE, EXAMPLES_TITLE])
}

fn own_case(title: &str) -> common::Case {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    spec.into_iter()
        .chain(reference)
        .chain(readme)
        .chain(examples)
        .find(|case| case.title == title)
        .unwrap_or_else(|| panic!("{title} is in its document"))
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn calls_ending(source: &str, ending: &str) -> usize {
    let written = format!("{:?}", tree(source));
    ALIASES
        .iter()
        .map(|alias| {
            written
                .matches(&format!("property: {alias:?} }}, arguments: {ending}"))
                .count()
        })
        .sum()
}

fn alias_calls(source: &str) -> usize {
    calls_ending(source, "")
}

fn bare_calls(source: &str) -> usize {
    calls_ending(source, "[] }")
}

fn respelled_as(source: &str, spelling: &str) -> String {
    let mut spelled = source.to_string();
    for alias in ALIASES {
        spelled = spelled.replace(&format!(".{alias}()"), spelling);
    }
    spelled
}

fn respelled(source: &str) -> String {
    respelled_as(source, SPELLING)
}

fn accepted(source: &str) -> String {
    respelled(&source.replace(KIND_ERROR, KIND_ERROR_SPELLED))
}

fn closing(text: &str) -> usize {
    let mut depth = 0_usize;
    let mut quoted = false;
    for (index, character) in text.char_indices() {
        match character {
            _ if quoted => quoted = character != '"',
            '"' => quoted = true,
            '(' | '[' | '{' => depth += 1,
            ')' if depth == 0 => return index,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
    }
    panic!("{text} closes its call")
}

fn confusions(arguments: &str, empty_receiver: bool) -> Vec<String> {
    if !arguments.is_empty() {
        return vec![
            SPELLING.to_string(),
            format!("{SPELLING}.slice({arguments})"),
        ];
    }
    let mut confused = vec![String::new(), ".split(\"~#~\")".to_string()];
    if !empty_receiver {
        confused.push(format!("{SPELLING}.reverse()"));
        confused.push(format!("{SPELLING}.map(c -> c.charCodeAt(0))"));
    }
    confused
}

fn renumbered(text: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("obj:") {
        let digits = after
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(after.len());
        let (identifier, tail) = after.split_at(digits);
        let ordinal = match seen.iter().position(|known| *known == identifier) {
            Some(ordinal) => ordinal,
            None => {
                seen.push(identifier);
                seen.len() - 1
            }
        };
        result.push_str(before);
        result.push_str("obj:");
        result.push_str(&ordinal.to_string());
        rest = tail;
    }
    result.push_str(rest);
    result
}

fn shown(runtime: &Runtime, value: &Value) -> String {
    renumbered(&runtime.serialize_json(value).unwrap())
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<String, String> {
    match runtime.run(source) {
        Ok(value) => Ok(shown(runtime, &value)),
        Err(error) => Err(renumbered(&error.to_string())),
    }
}

fn outcome(source: &str) -> Result<String, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn integral(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => json!(float as i64),
            _ => serde_json::Value::Number(number),
        },
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().map(integral).collect())
        }
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, integral(value)))
                .collect(),
        ),
        other => other,
    }
}

fn value_of(source: &str) -> serde_json::Value {
    let text = outcome(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    integral(serde_json::from_str(&text).unwrap())
}

fn gives_as_spelled(source: &str, expected: serde_json::Value) {
    assert!(bare_calls(source) > 0, "{source}");
    assert_eq!(value_of(source), expected, "{source}");
    assert_eq!(outcome(source), outcome(&respelled(source)), "{source}");
}

fn run_checked(case: &common::Case, assertions: usize) -> String {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    shown(&runtime, &value)
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = Runtime::new()
        .run(source)
        .expect_err(&format!("{source} raises"));
    (error.kind(), renumbered(&error.message()), error.position())
}

fn raised(kind: ErrorKind, message: &str, line: usize) -> (ErrorKind, String, Option<Position>) {
    (kind, message.to_string(), Some(Position::new(line, 1)))
}

fn lists_one_string_per_character(list: &Value, text: &str) -> bool {
    let Value::List(items) = list else {
        return false;
    };
    let mut spelled = String::new();
    for item in items {
        match item {
            Value::String(piece) if piece.chars().count() == 1 => spelled.push_str(piece),
            _ => return false,
        }
    }
    spelled == text
}

fn graph_shape(runtime: &Runtime) -> String {
    let nodes: Vec<String> = runtime
        .graph
        .nodes()
        .map(|node| {
            let reads: Vec<String> = node.dependencies.iter().map(ToString::to_string).collect();
            let updates: Vec<String> = node.dependents.iter().map(ToString::to_string).collect();
            format!(
                "{} [{}] reads [{}] updates [{}]",
                node.key,
                node.kind,
                reads.join(", "),
                updates.join(", ")
            )
        })
        .collect();
    renumbered(&nodes.join("\n"))
}

fn dependencies(runtime: &Runtime, name: &str) -> String {
    let reads: Vec<String> = runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap_or_else(|| panic!("{name} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .collect();
    renumbered(&reads.join(","))
}

fn behaves_as_spelled(steps: &[&str]) -> usize {
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    let mut asserted = 0;
    for step in steps {
        let longhand = respelled(step);
        assert_eq!(bare_calls(&longhand), 0, "{longhand}");
        assert_eq!(
            outcome_in(&mut written, step)
                .map(|value| respelled_as(&value, SPELLING_IN_JSON))
                .map_err(|error| respelled(&error)),
            outcome_in(&mut spelled, &longhand),
            "{step}"
        );
        assert_eq!(
            respelled(&graph_shape(&written)),
            graph_shape(&spelled),
            "{step}"
        );
        asserted += common::assertions::protected_assertions(&tree(step)).len();
    }
    for runtime in [&mut written, &mut spelled] {
        assert_eq!(runtime.assertions_run(), asserted, "{steps:?}");
        assert!(runtime.take_assertions().is_empty(), "{steps:?}");
    }
    steps.len()
}

#[test]
fn only_the_new_cases_call_the_aliases_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut calls = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(alias_calls(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        calls += alias_calls(&case.source);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        run_checked(case, count);
        assertions += count;
    }
    for title in own_titles() {
        let matching = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .filter(|case| case.title == title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    let introduction = common::snippets(include_str!("../README.md"), "README.md");
    assert!(!introduction.is_empty());
    for case in &introduction {
        assert_eq!(alias_calls(&case.source), 0, "{}", case.title);
    }
    let own: Vec<common::Case> = own_titles().map(own_case).collect();
    for alias in ALIASES {
        let call = format!(".{alias}(");
        let called = own
            .iter()
            .filter(|case| case.source.contains(&call))
            .count();
        assert_eq!(called, 5, "{alias}");
    }
    for form in [
        "texts.map(t -> t.chars())",
        "texts.map(t -> t.toCharArray()), texts.map(t -> t.ToCharArray())",
        "String.fromCharCode(101, 769)",
        "\"😀x\"",
        "\"\".ToCharArray()",
        "copy.push(\"!\")",
        "letters = game.words[game.round].chars()",
        "secret().toCharArray()",
        ".distinct()",
        "$Tag.letters = $Tag.name.ToCharArray()",
        "$Tag.letters.count(",
        "def spaced(word): return word.chars().join(\" \")",
        "try: t.name = 5 catch:",
        "spaced(\"sun\").toCharArray(0, 2)",
        "word.ToCharArray().reverse().join(\"\")",
        "symbols[0]",
        "letters.length",
        "rows.push(\"##.\")",
    ] {
        assert!(own.iter().any(|case| case.source.contains(form)), "{form}");
    }
    assert_eq!(written, 6);
    assert_eq!(calls, 20);
    assert_eq!(assertions, 10);
    assert_eq!(cases, 1819);
}

#[test]
fn the_audit_finds_every_alias_call_and_nothing_else() {
    for source in [
        "text.chars()",
        "\"ab\".toCharArray()",
        "f(x).ToCharArray()",
        "$C.name.chars()",
        "text.chars(1)",
        "text.ToCharArray(0, 2)",
        "`${text.chars()} seen`",
        "f\"{text.toCharArray()} at\"",
        "t = c ? text.chars() : []",
        "words.map(w -> w.chars())",
        "class B:\n    def chars() => 1\nB().chars()",
        "o = {chars: () => 1}\no.chars()",
        "text.chars\nys.ToCharArray()",
        "[1, 2].chars()",
    ] {
        assert!(alias_calls(source) > 0, "{source}");
    }
    for source in [
        "text.split(\"\")",
        "text.chars",
        "chars(text)",
        "chars = text.split(\"\")",
        "\"text.chars()\"",
        "# text.chars()\nx = 1",
        "text.Chars()",
        "text.tochararray()",
        "text.toCharacterArray()",
        "text.to_char_array()",
        "x is chars",
        "record = {chars: 1}\nrecord.chars",
        "class B:\n    def ToCharArray() => 1",
        "text[\"chars\"]",
        "text.chars = 1",
    ] {
        assert_eq!(alias_calls(source), 0, "{source}");
    }
    let mixed = "[a.chars(), b.toCharArray(1), c.ToCharArray(), d.split(\"\"), e.Chars()]";
    assert_eq!(alias_calls(mixed), 3);
    assert_eq!(bare_calls(mixed), 2);
    assert_eq!(
        respelled("a.chars()\nb.toCharArray()\nc.ToCharArray()\nd.chars(1)\ne.chars\nf.Chars()"),
        "a.split(\"\")\nb.split(\"\")\nc.split(\"\")\nd.chars(1)\ne.chars\nf.Chars()"
    );
    let text = "0, f(1, 2), \"a)b\") + 1";
    assert_eq!(&text[closing(text)..], ") + 1");
    assert_eq!(confusions("", false).len(), 4);
    assert_eq!(confusions("", true), ["", ".split(\"~#~\")"]);
    assert_eq!(
        confusions("0, 2", false),
        [".split(\"\")", ".split(\"\").slice(0, 2)"]
    );
}

#[test]
fn every_new_case_gives_what_its_accepted_spelling_gives() {
    let mut rewrites = 0;
    let mut kind_changes = Vec::new();
    for title in own_titles() {
        let case = own_case(title);
        if case.source.contains(KIND_ERROR) {
            kind_changes.push(title);
        }
        let spelled = accepted(&case.source);
        assert_eq!(bare_calls(&spelled), 0, "{title}");
        assert_eq!(
            alias_calls(&spelled),
            alias_calls(&case.source) - bare_calls(&case.source),
            "{title}"
        );
        rewrites += bare_calls(&case.source);
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            assertions
                .iter()
                .map(|assertion| accepted(assertion))
                .collect::<Vec<_>>(),
            common::assertions::protected_assertions(&tree(&spelled)),
            "{title}"
        );
        let original = common::Case {
            title: title.to_string(),
            source: spelled,
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(&case, assertions.len()),
            run_checked(&original, assertions.len()),
            "{title}"
        );
    }
    assert_eq!(kind_changes, [SPEC_TITLES[2]]);
    assert_eq!(rewrites, 19);
}

#[test]
fn every_alias_call_of_the_new_cases_is_told_from_its_likely_confusions() {
    let mut separated = 0;
    let mut calls = 0;
    for title in own_titles() {
        let case = own_case(title);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        let case_calls = alias_calls(&case.source);
        for alias in ALIASES {
            let call = format!(".{alias}(");
            for (at, _) in case.source.match_indices(&call) {
                let open = at + call.len();
                let close = open + closing(&case.source[open..]);
                let arguments = case.source[open..close].trim();
                let before = &case.source[..at];
                let rest = &case.source[close + 1..];
                calls += 1;
                for confused in confusions(arguments, before.ends_with("\"\"")) {
                    let source = format!("{before}{confused}{rest}");
                    assert_eq!(
                        alias_calls(&source) + 1,
                        case_calls,
                        "{title}: {alias} read as {confused} at {at}"
                    );
                    let mutant = common::Case {
                        title: title.to_string(),
                        source,
                        expected: case.expected.clone(),
                    };
                    let mut runtime = Runtime::new();
                    assert!(
                        common::check_with_count(&mut runtime, &mutant, count).is_err(),
                        "{title}: {alias} read as {confused} at {at} still passes"
                    );
                    separated += 1;
                }
            }
        }
    }
    assert_eq!(calls, 20);
    assert_eq!(separated, 76);
}

#[test]
fn the_new_cases_stand_after_nuc_220_and_before_the_cases_that_followed_it() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid uses the Ruby names in a class level rule and a function and rolls back a key that is not a function",
            "Nucleoid computes floating point absolute values with fabs",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid keeps a leaderboard live with the Ruby names sort_by max_by min_by flat_map uniq find_index and detect",
            "Nucleoid keeps fabs absolute values live",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Ruby names keep a playlist's moods and its longest track live",
            "LINQ names keep a shopping cart's total and its big items live",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Ruby names keep a support queue's oldest and newest tickets and its first urgent one live",
            "LINQ names keep a fleet's free trucks and its lightest load live",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} is in its document"))
        };
        let positions: Vec<usize> = own.iter().map(|title| position(title)).collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "{}",
            own[0]
        );
        assert!(position(previous) < positions[0], "{}", own[0]);
        assert!(
            positions[positions.len() - 1] < position(following),
            "{}",
            own[0]
        );
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Character list method aliases\n\n```\n")
        .expect("the language reference documents the character list aliases");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected.as_deref(),
        Some("[6,\"k o t l i n\",\"niltok\"]")
    );
    for line in [
        "text.chars()  text.toCharArray()       Rust, Ruby, Java and Kotlin spellings: exactly text.split(\"\"), one string per character (NUC 225)",
        "text.ToCharArray()                     C# spelling: exactly text.split(\"\"); a call with an argument keeps its error (NUC 225)",
        "the character lists `chars()`, `toCharArray()` and `ToCharArray()`, exactly `text.split(\"\")` without an argument ([NUC 225](nuc-0225.md))",
        "[root contract](../nucleoid.spec.md#character-list-method-aliases)",
        "[NUC 225](nuc-0225.md) adds the character list methods `chars()` of Rust",
        "`TypeError(\"rust.ToCharArray is not a function\")`",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let enumerable = reference
        .find("\n### Ruby enumerable method aliases\n")
        .unwrap();
    let characters = reference
        .find("\n### Character list method aliases\n")
        .unwrap();
    let flat_mapping = reference.find("\n### Reactive flat mapping\n").unwrap();
    assert!(enumerable < characters && characters < flat_mapping);
    for (document, link, contract) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 225](docs/nuc-0225.md)",
            "[root contract](nucleoid.spec.md#character-list-method-aliases)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 225](nuc-0225.md)",
            "[root contract](../nucleoid.spec.md#character-list-method-aliases)",
        ),
    ] {
        let document = document.replace("\r\n", "\n");
        assert!(document.contains(link), "{link}");
        assert!(document.contains(contract), "{contract}");
        let enumerable = document
            .find("\n## Ruby enumerable method aliases\n")
            .unwrap();
        let characters = document
            .find("\n## Character list method aliases\n")
            .unwrap();
        let linq = document
            .find("\n## C# LINQ query method aliases\n")
            .unwrap();
        assert!(enumerable < characters && characters < linq, "{link}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let enumerable = specification
        .find("\n## Ruby enumerable method aliases\n")
        .unwrap();
    let flat_mapping = specification.find("\n## Reactive flat mapping\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## Character list method aliases\n")
        .expect("the specification states the character list aliases");
    assert!(enumerable < before.len() && before.len() < flat_mapping);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 225](docs/nuc-0225.md)",
        "`TypeError(\"abc.chars is not a function\")`",
        "`TypeError(\"hello.ToCharArray is not a function\")`",
        "`TypeError(\"number.chars is not a function\")`",
        "`TypeError(\"[1,2].chars is not a function\")`",
        "`[\"e\", String.fromCharCode(769)]`",
        "`typeof \"ab\".chars` is `\"undefined\"`",
        "`tests/character_list_aliases.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
    for name in NEAR_MISSES {
        assert!(contract.contains(&format!("`{name}`")), "{name}");
    }
}

fn agreed(program: &str, twin: &str, alias: &str) -> bool {
    let written = outcome(program);
    let expected = outcome(twin);
    assert_eq!(
        respelled(&format!("{written:?}")),
        format!("{expected:?}").replace(TWIN, alias),
        "{program}"
    );
    written.is_ok()
}

#[test]
fn every_receiver_reads_the_names_as_split_or_as_an_unknown_method() {
    let mut programs = 0;
    let mut values = 0;
    for alias in ALIASES {
        for context in CONTEXTS {
            for argument in ARGUMENTS {
                for receiver in TEXT_RECEIVERS.iter().chain(&OTHER_RECEIVERS) {
                    let call = format!("{receiver}.{alias}({argument})");
                    let program = format!("{SETUP}{}", context.replace("CALL", &call));
                    let twin = if argument.is_empty() && TEXT_RECEIVERS.contains(receiver) {
                        respelled(&program)
                    } else {
                        program.replace(alias, TWIN)
                    };
                    assert!(!twin.contains(&format!(".{alias}(")), "{twin}");
                    values += usize::from(agreed(&program, &twin, alias));
                    programs += 1;
                }
            }
        }
    }
    assert_eq!(programs, 3 * 6 * 7 * 43);
    assert_eq!(values, GRID_VALUES);
}

const GRID_VALUES: usize = 1788;

struct Generator(u64);

impl Generator {
    fn pick(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound
    }
}

#[test]
fn generated_text_lists_one_string_per_unicode_scalar_value_in_order() {
    let string = |text: &str| Value::String(text.to_string());
    let sample = "e\u{301}😀";
    assert!(lists_one_string_per_character(
        &Value::List(vec![string("e"), string("\u{301}"), string("😀")]),
        sample
    ));
    assert!(lists_one_string_per_character(&Value::List(Vec::new()), ""));
    for wrong in [
        Value::List(vec![string("😀"), string("\u{301}"), string("e")]),
        Value::List(vec![string("e\u{301}"), string("😀")]),
        Value::List(vec![
            string("e"),
            string(""),
            string("\u{301}"),
            string("😀"),
        ]),
        Value::List(vec![string("e"), string("\u{301}")]),
        Value::List(vec![
            string("e"),
            Value::Number(769.0),
            string("\u{301}"),
            string("😀"),
        ]),
        string(sample),
    ] {
        assert!(!lists_one_string_per_character(&wrong, sample), "{wrong:?}");
    }
    let mut generator = Generator(225);
    let mut scalars = 0;
    for _ in 0..200 {
        let length = generator.pick(9);
        let text: String = (0..length)
            .map(|_| PIECES[generator.pick(PIECES.len())])
            .collect();
        let mut runtime = Runtime::new();
        let program = format!(
            "t = \"{text}\"\nout = []\nfor c in t:\n    out.push(c)\n[t.chars(), t.toCharArray(), t.ToCharArray(), t.split(\"\"), out]"
        );
        let Value::List(lists) = runtime.run(&program).unwrap() else {
            panic!("{text:?} gives a list of lists");
        };
        assert_eq!(lists.len(), 5, "{text:?}");
        for list in &lists {
            assert!(
                lists_one_string_per_character(list, &text),
                "{text:?} gives {list:?}"
            );
        }
        let count = text.chars().count();
        assert_eq!(
            runtime
                .run("[t.chars().length, t.ToCharArray().length, t.length]")
                .unwrap(),
            Value::List(vec![Value::Number(count as f64); 3]),
            "{text:?}"
        );
        scalars += count;
    }
    assert!(scalars > 500, "{scalars}");
}

#[test]
fn every_string_literal_of_the_executable_documents_lists_as_split_does() {
    let mut texts: Vec<String> = Vec::new();
    let introduction = common::snippets(include_str!("../README.md"), "README.md");
    let documents = documents();
    for case in documents
        .iter()
        .flat_map(|(_, cases)| cases)
        .chain(&introduction)
    {
        let tokens =
            tokenize(&case.source).unwrap_or_else(|error| panic!("{}: {error}", case.title));
        for spanned in tokens {
            if let Token::Str(text) = spanned.token {
                texts.push(text);
            }
        }
    }
    texts.sort();
    texts.dedup();
    assert!(texts.len() > 1_000, "{}", texts.len());
    assert!(texts.iter().any(String::is_empty));
    assert!(texts.iter().any(|text| !text.is_ascii()));
    for text in &texts {
        let split = string_method(text, "split", &[Value::String(String::new())]).unwrap();
        assert!(
            lists_one_string_per_character(&split, text),
            "{text:?} gives {split:?}"
        );
        for alias in ALIASES {
            assert_eq!(string_method(text, alias, &[]).unwrap(), split, "{text:?}");
            let error = string_method(text, alias, &[Value::Number(1.0)]).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{text:?}");
            assert_eq!(
                error.message(),
                format!("{text}.{alias} is not a function"),
                "{text:?}"
            );
        }
    }
}

#[test]
fn a_call_with_an_argument_evaluates_its_arguments_and_keeps_the_unknown_method_error() {
    for alias in ALIASES {
        let source = format!(
            "log = []\ndef f():\n    log.push(\"receiver\")\n    return \"ab\"\ndef g(name):\n    log.push(name)\n    return name\nf().{alias}(g(\"a\"), log.length == 2 ? ran : skipped)"
        );
        assert_eq!(
            failure(&source),
            raised(ErrorKind::Reference, "ran is not defined", 8),
            "{source}"
        );
        for argument in [
            "1",
            "0, 2",
            "\"\"",
            "null",
            "nothing",
            "box.missing",
            "x -> x",
            "[]",
            "\"ab\".chars()",
            "0, 2, 4",
        ] {
            let source = format!("{SETUP}\"ab\".{alias}({argument})");
            assert_eq!(
                failure(&source),
                raised(
                    ErrorKind::Type,
                    &format!("ab.{alias} is not a function"),
                    SETUP_LINES + 1
                ),
                "{source}"
            );
            let source = format!("{SETUP}try: text.{alias}({argument}) catch: error");
            assert_eq!(
                outcome(&source),
                Ok(format!("\"TypeError: añ😀.{alias} is not a function\"")),
                "{source}"
            );
        }
        for argument in ["missing", "1, missing", "missing, nothing.x.y"] {
            let source = format!("{SETUP}text.{alias}({argument})");
            assert_eq!(
                failure(&source),
                raised(
                    ErrorKind::Reference,
                    "missing is not defined",
                    SETUP_LINES + 1
                ),
                "{source}"
            );
        }
        for receiver in ["nothing", "box.missing", "item.missing", "null"] {
            let source = format!("{SETUP}log = []\n{receiver}.{alias}(log.push(1), missing)\nlog");
            assert_eq!(outcome(&source), Ok("[]".to_string()), "{source}");
        }
        let source = format!("{SETUP}box.{alias}(missing)");
        assert_eq!(
            failure(&source),
            raised(
                ErrorKind::Reference,
                "missing is not defined",
                SETUP_LINES + 1
            ),
            "{source}"
        );
    }
    assert_eq!(
        value_of(
            "o = {chars: x -> x * 2, toCharArray: (a, b) -> a + b}\n[o.chars(4), o.toCharArray(1, 2)]"
        ),
        json!([8, 3])
    );
}

#[test]
fn a_standing_call_reads_its_name_on_each_evaluation() {
    for alias in ALIASES {
        let standing = format!("word = \"ab\"\nletters = word.{alias}()\n");
        for (reassigned, message) in [
            ("word = 5", format!("number.{alias} is not a function")),
            ("word = true", format!("boolean.{alias} is not a function")),
            ("word = [1, 2]", format!("word.{alias} is not a function")),
            (
                "word = x -> x",
                format!("function.{alias} is not a function"),
            ),
        ] {
            let source = format!("{standing}{reassigned}");
            assert_eq!(
                failure(&source),
                raised(ErrorKind::Type, &message, 3),
                "{source}"
            );
            let source = format!("{standing}try: {reassigned} catch: [word, letters]");
            assert_eq!(
                outcome(&source),
                Ok("[\"ab\",[\"a\",\"b\"]]".to_string()),
                "{source}"
            );
        }
        for (reassigned, expected) in [
            (format!("word = {{{alias}: () => \"own\"}}"), "\"own\""),
            ("word = {a: 1}".to_string(), "null"),
            ("word = null".to_string(), "null"),
            ("word = \"xyz\"".to_string(), "[\"x\",\"y\",\"z\"]"),
            ("word = \"\"".to_string(), "[]"),
        ] {
            let source = format!("{standing}{reassigned}\nletters");
            assert_eq!(outcome(&source), Ok(expected.to_string()), "{source}");
        }
    }
}

#[test]
fn other_receivers_names_and_readings_keep_their_accepted_errors() {
    for alias in ALIASES {
        for (receiver, label) in [
            ("[1, 2]", "[1,2]."),
            ("xs", "xs."),
            ("(5)", "number."),
            ("n", "number."),
            ("true", "boolean."),
            ("f", "function."),
            ("d", "Date."),
            ("/a/", ""),
            ("Math", "Math."),
            ("Number", "Number."),
            ("String", "String."),
            ("Date", "Date."),
            ("Item", "Item."),
            ("o", "obj:0."),
        ] {
            let source = format!(
                "xs = [1, 2]\nn = 5\nf = x -> x\nd = Date(0)\nclass Item\no = {{{alias}: 5}}\n{receiver}.{alias}()"
            );
            assert_eq!(
                failure(&source),
                raised(
                    ErrorKind::Type,
                    &format!("{label}{alias} is not a function"),
                    7
                ),
                "{source}"
            );
        }
        for name in [
            "Boolean", "Class", "Object", "List", "Function", "JSON", "RegExp",
        ] {
            assert_eq!(
                failure(&format!("{name}.{alias}()")),
                raised(ErrorKind::Reference, &format!("{name} is not defined"), 1)
            );
        }
        assert_eq!(
            failure(&format!("class String\nString(v=1)\nString.{alias}()")),
            raised(
                ErrorKind::Type,
                &format!("String.{alias} is not a function"),
                3
            )
        );
        assert_eq!(
            failure(&format!("{alias}(\"ab\")")),
            raised(ErrorKind::Reference, &format!("{alias} is not defined"), 1)
        );
        assert_eq!(
            failure(&format!("text = \"ab\"\ntext.{alias} = 7")),
            raised(
                ErrorKind::Type,
                &format!("Cannot assign '{alias}' on string"),
                2
            )
        );
        assert_eq!(
            failure(&format!("text = \"ab\"\ntext |> {alias}")),
            (
                ErrorKind::Type,
                format!("{alias} is not an operation"),
                None
            )
        );
        assert_eq!(
            failure(&format!("text = \"ab\"\ntext[\"{alias}\"]()")),
            raised(
                ErrorKind::Type,
                &format!("text[\"{alias}\"] is not a function"),
                2
            )
        );
        let named = format!("\"{alias}\"");
        for (source, expected) in [
            (
                format!("text = \"ab\"\ntypeof text.{alias}"),
                "\"undefined\"",
            ),
            (format!("text = \"ab\"\ntext.{alias}"), "null"),
            (format!("\"ab\".{alias}"), "null"),
            (format!("x = 1\nx is {alias}"), named.as_str()),
            (
                format!("{alias} = \"ab\"\n{alias}.{alias}()"),
                "[\"a\",\"b\"]",
            ),
            (
                format!("def {alias}(w) => w + \"!\"\n{alias}(\"ab\")"),
                "\"ab!\"",
            ),
            (format!("class A\na = A()\na.{alias}()"), "null"),
            (format!("o = {{a: 1}}\no.{alias}()"), "null"),
            (
                format!("String = \"ab\"\nString.{alias}()"),
                "[\"a\",\"b\"]",
            ),
        ] {
            assert_eq!(outcome(&source), Ok(expected.to_string()), "{source}");
        }
    }
    for name in NEAR_MISSES {
        for (receiver, label) in [("\"ab\"", "ab"), ("text", "ab"), ("\"\"", "")] {
            let source = format!("text = \"ab\"\n{receiver}.{name}()");
            assert_eq!(
                failure(&source),
                raised(
                    ErrorKind::Type,
                    &format!("{label}.{name} is not a function"),
                    2
                ),
                "{source}"
            );
        }
    }
}

#[test]
fn own_members_of_objects_instances_and_classes_keep_running() {
    for (source, expected) in [
        (
            "o = {chars: () => \"own\", toCharArray: () => [1], ToCharArray: () => 2}\n[o.chars(), o.toCharArray(), o.ToCharArray()]",
            json!(["own", [1], 2]),
        ),
        (
            "class Word:\n    def chars() => this.text.split(\"\").reverse()\nw = Word(text=\"ab\")\n[w.chars(), w.text.chars()]",
            json!([["b", "a"], ["a", "b"]]),
        ),
        (
            "class Word:\n    def ToCharArray() => \"mine\"\nWord(text=\"ab\")\nWord.map(w -> [w.ToCharArray(), w.text.ToCharArray()])",
            json!([["mine", ["a", "b"]]]),
        ),
        (
            "o = {text: \"hi\", chars: () => \"own\"}\n[o.chars(), o.text.chars()]",
            json!(["own", ["h", "i"]]),
        ),
        ("o = {toCharArray: 5}\no.toCharArray", json!(5)),
    ] {
        assert_eq!(value_of(source), expected, "{source}");
    }
    assert_eq!(
        failure("o = {toCharArray: 5}\no.toCharArray()"),
        raised(ErrorKind::Type, "obj:0.toCharArray is not a function", 2)
    );
}

#[test]
fn each_call_builds_a_new_list() {
    for alias in ALIASES {
        let source = format!(
            "t = \"ab\"\na := t.{alias}()\nb := t.{alias}()\na.push(\"!\")\nlive = t.{alias}()\nlive.push(\"?\")\n[a, b, t.{alias}(), live, t]"
        );
        gives_as_spelled(
            &source,
            json!([
                ["a", "b", "!"],
                ["a", "b"],
                ["a", "b"],
                ["a", "b", "?"],
                "ab"
            ]),
        );
    }
}

#[test]
fn declarations_read_what_their_split_spelling_reads() {
    let mut compared = 0;
    for receiver in TEXT_RECEIVERS {
        for alias in ALIASES {
            let program = format!("{SETUP}t = {receiver}.{alias}()");
            let mut written = Runtime::new();
            let mut spelled = Runtime::new();
            let result = outcome_in(&mut written, &program);
            assert!(result.is_ok(), "{program}");
            assert_eq!(result, outcome_in(&mut spelled, &respelled(&program)));
            assert_eq!(
                dependencies(&written, "t"),
                dependencies(&spelled, "t"),
                "{program}"
            );
            compared += 1;
        }
    }
    assert_eq!(compared, 19 * 3);
    let mut runtime = Runtime::new();
    runtime
        .run(&format!(
            "{SETUP}a = text.chars()\nb = box.inner.text.toCharArray()\nc = words[1].ToCharArray()\nd = `x${{n}}`.chars()\ne = \"ab\".toCharArray()\nh = pick().ToCharArray()"
        ))
        .unwrap();
    let reads: Vec<String> = ["a", "b", "c", "d", "e", "h"]
        .into_iter()
        .map(|name| format!("{name}: {}", dependencies(&runtime, name)))
        .collect();
    assert_eq!(reads.join(" | "), DECLARED_READS);
}

const DECLARED_READS: &str =
    "a: text | b: box,obj:0.inner,obj:1.text | c: words | d: n | e:  | h: pick";

#[test]
fn declarations_class_rules_and_rollback_behave_as_split_does() {
    let mut compared = 0;
    compared += behaves_as_spelled(&[
        "word = \"rust\"",
        "letters = word.chars()",
        "codes = word.toCharArray().map(c -> c.charCodeAt(0))",
        "shown = word.ToCharArray().reverse().join(\"\")",
        "[letters, codes, shown]",
        "word = \"añ😀\"",
        "[letters, codes, shown, letters.length == word.length]",
        "word = \"\"",
        "[letters, codes, shown]",
        "try: word = 5 catch: [word, letters]",
        "try: word = [1, 2] catch: [word, letters]",
        "word = \"ok\"",
        "[letters, codes, shown]",
        "word = null",
        "[letters, codes, shown]",
    ]);
    compared += behaves_as_spelled(&[
        "class Tag",
        "early = Tag(name=\"go\")",
        "$Tag.letters = $Tag.name.chars()",
        "$Tag.size = $Tag.name.toCharArray().length",
        "late = Tag(name=\"rust\")",
        "[early.letters, late.letters, early.size, late.size]",
        "late.name = \"añ😀\"",
        "[late.letters, late.size]",
        "try: early.name = 7 catch: [early.name, early.letters]",
        "Tag.map(t -> t.name.ToCharArray().join(\"|\"))",
        "Tag.filter(t -> t.letters.includes(\"o\")).length",
        "Tag(name=\"\")",
        "Tag.map(t -> t.letters)",
    ]);
    compared += behaves_as_spelled(&[
        "def spelled(w) => w.chars()",
        "word = \"abc\"",
        "t = spelled(word)",
        "word = \"xy\"",
        "t",
        "flag = 0",
        "if word.toCharArray().length > 2: flag = 1",
        "word = \"xyz\"",
        "flag",
        "g = () => word.ToCharArray()",
        "g()",
        "words = [\"ab\", \"c\"]",
        "pieces = words.flatMap(w -> w.chars())",
        "words.push(\"de\")",
        "pieces",
    ]);
    compared += behaves_as_spelled(&[
        "word = \"ab\"",
        "live = word.chars()",
        "before := word.toCharArray()",
        "frozen = word.value.ToCharArray()",
        "word = \"xyz\"",
        "[live, before, frozen]",
        "whatif = suppose word = \"q\": word.chars()",
        "[whatif, live, word]",
        "suppose word = \"\": assert: [word.ToCharArray(), live], [[], []]",
        "[live, word]",
        "why live",
        "affects word",
    ]);
    assert_eq!(compared, 15 + 13 + 15 + 12);
    let mut runtime = Runtime::new();
    runtime
        .run("word = \"ab\"\nletters = word.chars()\nclass Tag\n$Tag.letters = $Tag.name.ToCharArray()\nTag(name=\"go\")")
        .unwrap();
    for (query, expected) in [
        ("(why letters)[0].rule", "\"letters = word.chars()\""),
        ("(why letters)[0].from", "[\"word\"]"),
        ("(why letters)[0].holds", "[\"a\",\"b\"]"),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, query),
            Ok(expected.to_string()),
            "{query}"
        );
    }
}

#[test]
fn the_names_lex_as_identifiers_and_calls_render_as_written() {
    assert_eq!(
        tokenize(&ALIASES.join(" "))
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect::<Vec<_>>(),
        ALIASES
            .iter()
            .map(|name| Token::Identifier((*name).to_string()))
            .chain([Token::Eof])
            .collect::<Vec<_>>()
    );
    let templates = [
        "t = text.ALIAS()",
        "t = text.ALIAS(1, 2)",
        "$C.r = $C.name.ALIAS()",
        "if text.ALIAS().length > 1: flag = 1",
        "f(text.ALIAS(), [\"ab\".ALIAS()])",
        "t = text.ALIAS()[0]",
        "t = text.ALIAS().map(c -> c)",
    ];
    for alias in ALIASES {
        let mut read_back = 0;
        for template in templates {
            let source = template.replace("ALIAS", alias);
            let written = tree(&source);
            let spelled = tree(&respelled(&source));
            let rendered = generate_all(&written);
            assert_eq!(respelled(&rendered), generate_all(&spelled), "{source}");
            assert!(rendered.contains(&format!(".{alias}(")), "{rendered}");
            let spelled_reads_back = parse(&generate_all(&spelled)).ok() == Some(spelled);
            let written_reads_back = parse(&rendered).ok() == Some(written);
            assert_eq!(written_reads_back, spelled_reads_back, "{source}");
            read_back += usize::from(written_reads_back);
        }
        assert!(read_back > 0, "{alias}");
        let statements = tree(&format!("text.{alias}()"));
        let [Stmt::Expression(Expr::Call { callee, arguments })] = statements.as_slice() else {
            panic!("{alias} parses as one call");
        };
        let Expr::Member { object, property } = callee.as_ref() else {
            panic!("{alias} is a member call");
        };
        assert_eq!(**object, Expr::Identifier("text".to_string()));
        assert_eq!(property, alias);
        assert!(arguments.is_empty());
    }
}

#[test]
fn the_public_runtime_and_string_method_return_the_character_lists() {
    let string = |text: &str| Value::String(text.to_string());
    let mut runtime = Runtime::new();
    assert_eq!(
        runtime.run("\"añ😀\".chars()").unwrap(),
        Value::List(vec![string("a"), string("ñ"), string("😀")])
    );
    assert_eq!(
        runtime.run("\"\".ToCharArray()").unwrap(),
        Value::List(vec![])
    );
    assert_eq!(
        runtime
            .run("String.fromCharCode(101, 769).toCharArray()")
            .unwrap(),
        Value::List(vec![string("e"), string("\u{301}")])
    );
    assert_eq!(
        string_method("e\u{301}😀", "toCharArray", &[]).unwrap(),
        Value::List(vec![string("e"), string("\u{301}"), string("😀")])
    );
    assert_eq!(
        string_method("", "chars", &[]).unwrap(),
        Value::List(vec![])
    );
    for alias in ALIASES {
        let error = string_method("ab", alias, &[Value::Undefined]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type);
        assert_eq!(error.message(), format!("ab.{alias} is not a function"));
    }
    let error = string_method("ab", "Chars", &[]).unwrap_err();
    assert_eq!(error.message(), "ab.Chars is not a function");
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-character-list-aliases-{label}-{}.nuc",
            std::process::id()
        ));
        std::fs::File::create(&path).unwrap();
        Self(path)
    }

    fn run(&self, source: &str, options: &[&str]) -> Output {
        std::fs::write(&self.0, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .args(options)
            .arg(&self.0)
            .output()
            .unwrap()
    }
}

impl Drop for SourceFile {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).unwrap();
    }
}

fn repl(source: &str, options: &[&str]) -> Output {
    use std::io::Write as _;

    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .args(options)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn files_graphs_checks_and_repl_sessions_call_the_aliases() {
    let file = SourceFile::new("file");
    let program = "word = \"héllo\"\nletters = word.chars()\nlast = word.toCharArray().reverse()[0]\nsize = word.ToCharArray().length\nword = \"añ😀\"\n[letters, last, size]";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "a,ñ,😀,😀,3\n"),
            (&["--json"][..], "[[\"a\",\"ñ\",\"😀\"],\"😀\",3.0]\n"),
        ] {
            let written = file.run(&program.replace('\n', newline), options);
            let spelled = file.run(&respelled(program).replace('\n', newline), options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, spelled.stdout, "{options:?}");
            assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
        }
        let checked = file.run(&program.replace('\n', newline), &["--check"]);
        assert!(checked.status.success(), "{checked:?}");
        assert!(checked.stdout.is_empty() && checked.stderr.is_empty());
    }
    let standing =
        "word = \"ab\"\nflag = 0\nif word.toCharArray().length > 2: flag = 1\nword = \"abc\"\nflag";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(standing, options);
        let spelled = file.run(&respelled(standing), options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(spelled.status.success(), "{options:?} {spelled:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(
            graph.contains("if(word.toCharArray().length>2) [if]"),
            "{graph}"
        );
        assert_eq!(
            respelled(&graph),
            String::from_utf8(spelled.stdout).unwrap()
        );
    }
    for (source, message) in [
        (
            "xs = [1]\nxs.chars()\n",
            "TypeError: xs.chars is not a function (line 2, column 1)\n",
        ),
        (
            "\"ab\".ToCharArray(0, 2)\n",
            "TypeError: ab.ToCharArray is not a function (line 1, column 1)\n",
        ),
        (
            "\"ab\".toCharacterArray()\n",
            "TypeError: ab.toCharacterArray is not a function (line 1, column 1)\n",
        ),
    ] {
        let failed = file.run(source, &["--json"]);
        assert!(!failed.status.success(), "{failed:?}");
        assert!(failed.stdout.is_empty(), "{failed:?}");
        assert_eq!(String::from_utf8(failed.stderr).unwrap(), message);
    }
    let session = "word = \"rust\"\nletters = word.chars()\nword = \"go\"\nletters\nword.ToCharArray(1)\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let spelled = repl(&respelled(session).replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, spelled.stdout, "{options:?}");
            assert_eq!(output.stderr, spelled.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[\"g\",\"o\"]\n"
            } else {
                "g,o\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "TypeError: go.ToCharArray is not a function (line 1, column 1)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.225.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    let mut respelled_records = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-225-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        let expected = record.returns.clone();
        assert!(expected.is_some(), "{}", record.id);
        assert!(alias_calls(&record.code) > 0, "{}", record.id);
        calls += alias_calls(&record.code);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        let written = run_checked(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: expected.clone(),
            },
            count,
        );
        let unchanged_error = ALIASES.iter().any(|alias| {
            expected
                .as_deref()
                .is_some_and(|text| text.contains(&format!(".{alias} is not a function")))
        });
        if unchanged_error {
            continue;
        }
        let spelled = run_checked(
            &common::Case {
                title: record.id.clone(),
                source: respelled(&record.code),
                expected,
            },
            count,
        );
        assert_eq!(written, spelled, "{}", record.id);
        respelled_records += 1;
    }
    assert_eq!(calls, 16);
    assert_eq!(respelled_records, 10);
}

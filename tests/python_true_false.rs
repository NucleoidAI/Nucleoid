mod common;

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::lexer::{Keyword, Token, tokenize};
use nucleoid::lang::ast::{Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;

const SPEC_TITLES: [&str; 5] = [
    "Nucleoid reads Python's True and False as the booleans in value positions",
    "Nucleoid takes True and False as literal parameter defaults and class parameters",
    "Nucleoid reads True and False in class level rules and rolls back a failed statement",
    "Nucleoid lets bindings named True and False win without a dependency",
    "Nucleoid keeps True and False as their text in word positions",
];
const REFERENCE_TITLE: &str =
    "Nucleoid reads Python's True and False as booleans until a binding takes the name";
const README_TITLE: &str = "True and False keep a feature switch's theme and features live";
const EXAMPLES_TITLE: &str = "Python's booleans keep every room's heating decision live";

const NAMES: [(&str, &str, &str); 2] = [("True", "true", "Trux"), ("False", "false", "Falsx")];

const NEAR_MISSES: [&str; 12] = [
    "TRUE", "FALSE", "tRue", "fALSE", "Yes", "No", "T", "F", "Nil", "NULL", "NaN", "Infinity",
];

#[derive(Deserialize)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Value,
    Literal,
    Word,
    Other,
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

fn shape(source: &str) -> String {
    format!("{:?}", tree(source))
}

fn uses_names(source: &str) -> bool {
    let tokens = tokenize(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    let named = tokens.iter().any(|spanned| {
        matches!(&spanned.token, Token::Identifier(name) if name == "True" || name == "False")
    });
    let written = shape(source);
    named || written.contains("Identifier(\"True\")") || written.contains("Identifier(\"False\")")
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

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<String, String> {
    match runtime.run(source) {
        Ok(value) => Ok(renumbered(&runtime.serialize_json(&value).unwrap())),
        Err(error) => Err(renumbered(&error.to_string())),
    }
}

fn outcome(source: &str) -> Result<String, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn value_of(source: &str) -> serde_json::Value {
    let text = outcome(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    serde_json::from_str(&text).unwrap()
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = Runtime::new()
        .run(source)
        .expect_err(&format!("{source} raises"));
    (error.kind(), error.message(), error.position())
}

fn run_counted(case: &common::Case, assertions: usize) -> (String, usize) {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    (
        renumbered(&runtime.serialize_json(&value).unwrap()),
        runtime.assertions_run(),
    )
}

fn with_name(template: &str, name: &str, other: &str) -> String {
    template.replace("NAME", name).replace("OTHER", other)
}

fn twin_spelled(text: &str) -> String {
    let mut spelled = text.to_string();
    for (name, _, twin) in NAMES {
        spelled = spelled.replace(twin, name);
    }
    spelled
}

fn offset(source: &str, position: Position) -> usize {
    let start: usize = source
        .split_inclusive('\n')
        .take(position.line - 1)
        .map(str::len)
        .sum();
    let column: usize = source[start..]
        .chars()
        .take(position.column - 1)
        .map(char::len_utf8)
        .sum();
    start + column
}

fn keywords(source: &str) -> Vec<(usize, bool)> {
    let tokens = tokenize(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    tokens
        .into_iter()
        .filter_map(|spanned| match spanned.token {
            Token::Keyword(Keyword::True) => Some((offset(source, spanned.position), true)),
            Token::Keyword(Keyword::False) => Some((offset(source, spanned.position), false)),
            _ => None,
        })
        .collect()
}

fn respelled(source: &str, chosen: &[(usize, bool)]) -> String {
    let mut text = source.to_string();
    for (at, value) in chosen {
        let (lower, upper) = if *value {
            ("true", "True")
        } else {
            ("false", "False")
        };
        assert_eq!(text.get(*at..at + lower.len()), Some(lower), "{source}");
        text.replace_range(*at..at + lower.len(), upper);
    }
    text
}

fn words(written: &str) -> usize {
    ["operator: Is,", "operator: IsNot,", "operator: Word,"]
        .iter()
        .map(|word| written.matches(word).count())
        .sum()
}

fn lowered(written: &str) -> String {
    written
        .replace("Identifier(\"True\")", "Bool(true)")
        .replace("Identifier(\"False\")", "Bool(false)")
}

fn place(source: &str, keyword: (usize, bool)) -> Place {
    let original = shape(source);
    let Ok(statements) = parse(&respelled(source, &[keyword])) else {
        return Place::Other;
    };
    let spelled = format!("{statements:?}");
    if spelled == original {
        Place::Literal
    } else if words(&spelled) > words(&original) {
        Place::Word
    } else if lowered(&spelled) == original {
        Place::Value
    } else {
        Place::Other
    }
}

fn lowercase_names(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut word = String::new();
    for character in text.chars().map(Some).chain([None]) {
        if let Some(letter) = character.filter(|letter| letter.is_alphanumeric() || *letter == '_')
        {
            word.push(letter);
            continue;
        }
        result.push_str(match word.as_str() {
            "True" => "true",
            "False" => "false",
            other => other,
        });
        word.clear();
        result.extend(character);
    }
    result
}

fn equivalent(source: &str, title: &str, expected: Option<String>) -> Option<(usize, usize)> {
    let values: Vec<(usize, bool)> = keywords(source)
        .into_iter()
        .filter(|keyword| place(source, *keyword) == Place::Value)
        .collect();
    if values.is_empty() {
        return None;
    }
    let spelled = respelled(source, &values);
    assert_eq!(lowered(&shape(&spelled)), shape(source), "{title}");
    assert_eq!(words(&shape(&spelled)), words(&shape(source)), "{title}");
    let count = common::assertions::protected_assertions(&tree(source)).len();
    let (written, assertions) = run_counted(
        &common::Case {
            title: title.to_string(),
            source: source.to_string(),
            expected,
        },
        count,
    );
    let mut runtime = Runtime::new();
    let capitalized = outcome_in(&mut runtime, &spelled);
    let renderings = runtime.take_assertions();
    for failure in &renderings {
        let (wanted, got) = (failure.expected.to_string(), failure.actual.to_string());
        assert_ne!(wanted, got, "{title}");
        assert_eq!(lowercase_names(&got), lowercase_names(&wanted), "{title}");
    }
    assert_eq!(runtime.assertions_run(), assertions, "{title}");
    if !source.contains("Date") {
        assert_eq!(
            capitalized.map(|value| lowercase_names(&value)),
            Ok(lowercase_names(&written)),
            "{title}"
        );
    }
    Some((values.len(), renderings.len()))
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-python-true-false-{label}-{}.nuc",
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

fn repl(source: &str) -> Output {
    use std::io::Write as _;

    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .arg("--plain")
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
fn only_the_new_cases_use_the_names_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(uses_names(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        let (_, run) = run_counted(case, count);
        assert_eq!(run, count, "{}", case.title);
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
    for case in common::snippets(include_str!("../README.md"), "README.md") {
        assert!(!uses_names(&case.source), "{}", case.title);
    }
    assert_eq!(written, 8);
    assert_eq!(assertions, 28);
    assert_eq!(cases, 1771);
}

#[test]
fn the_new_cases_stand_before_the_range_and_sorting_cases() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    let titles: Vec<&str> = spec.iter().map(|case| case.title.as_str()).collect();
    let first = titles
        .iter()
        .position(|title| *title == SPEC_TITLES[0])
        .unwrap();
    assert_eq!(titles[first..first + 5], SPEC_TITLES);
    assert_eq!(
        titles[first - 1],
        "Nucleoid validates repeated unknown constructor arguments before any value"
    );
    assert_eq!(
        titles[first + 5],
        "Nucleoid builds half-open and closed integer ranges"
    );
    for (cases, title, previous, following) in [
        (
            &reference,
            REFERENCE_TITLE,
            "Nucleoid writes class conditions with any and their rules with all",
            "Nucleoid sorts lists and populations by key with sortBy",
        ),
        (
            &readme,
            README_TITLE,
            "Any and all state a class condition and the rule it guards",
            "Sorting by key keeps a live agenda while the list keeps its order",
        ),
        (
            &examples,
            EXAMPLES_TITLE,
            "Any and all keep every shelf's reorder rule live",
            "Sorting by key keeps every courier's route in order of distance",
        ),
    ] {
        let index = cases.iter().position(|case| case.title == title).unwrap();
        assert_eq!(cases[index - 1].title, previous);
        assert_eq!(cases[index + 1].title, following);
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let self_parameters = specification
        .find("\n## Python-style self parameters\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Python-style True and False\n")
        .expect("the specification states Python-style True and False");
    let anchors = specification
        .find("\n## Class-level state version anchors\n")
        .unwrap();
    assert!(self_parameters < before.len() && before.len() < anchors);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    for title in [SPEC_TITLES[0], SPEC_TITLES[4]] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("[NUC 234](docs/nuc-0234.md)"));
    assert!(include_str!("../FEATURES.md").contains("[NUC 234](docs/nuc-0234.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 234](nuc-0234.md)"));
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Python-style True and False\n\n```\n")
        .expect("the language reference documents True and False");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once('\n').unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[true, \"boolean\"]"));
    for line in [
        "True  False                            true and false where nothing binds the name (NUC 234)",
        "def f(on = True)  enum E: A = False    literal defaults and enum values take them too",
        "if flag is True:                       a word: compares with the text \"True\"; write true or ==",
        "[Python-style True and False](#python-style-true-and-false)",
        "[root contract](../nucleoid.spec.md#python-style-true-and-false)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    assert!(grammar.contains(
        "      | 'True'                            /* ParameterDefault::Bool(true) */\n      | 'False'                           /* ParameterDefault::Bool(false) */\n"
    ));
    assert!(
        grammar.contains(
            " * - 'True' and 'False' are NAME tokens, never spellings of TRUE and FALSE,\n"
        )
    );
}

#[test]
fn the_capitalized_spelling_reads_as_the_keyword_in_every_value_position_of_the_corpus() {
    let mut programs = 0;
    let mut respelled_tokens = 0;
    let mut renderings = 0;
    let mut places = [0_usize; 4];
    for (_, cases) in documents() {
        for case in cases {
            if own_titles().any(|title| title == case.title) {
                continue;
            }
            for keyword in keywords(&case.source) {
                let index = match place(&case.source, keyword) {
                    Place::Value => 0,
                    Place::Literal => 1,
                    Place::Word => 2,
                    Place::Other => 3,
                };
                places[index] += 1;
            }
            if let Some((count, rendered)) =
                equivalent(&case.source, &case.title, case.expected.clone())
            {
                programs += 1;
                respelled_tokens += count;
                renderings += rendered;
            }
        }
    }
    assert_eq!(places[0], respelled_tokens);
    assert_eq!(
        (
            programs,
            respelled_tokens,
            renderings,
            places[1],
            places[2],
            places[3]
        ),
        (429, 1706, 2, 3, 2, 0)
    );
}

#[test]
fn the_capitalized_spelling_reads_as_the_keyword_in_generated_programs() {
    let templates = [
        "x = B\nx",
        "[B, C]",
        "{a: B, b: C}.b",
        "f = v => v\nf(B)",
        "def g() => B\ng()",
        "def h():\n    return B\nh()",
        "if B:\n    r = 1\nelse:\n    r = 2\nr",
        "n = 0\nwhile B and n < 2:\n    n = n + 1\nn",
        "B ? 1 : 2",
        "1 if B else 2",
        "[i for i in [1, 2] if B]",
        "(lambda a: B)(1)",
        "typeof B",
        "[B == true, B === false, B != C]",
        "[not B, !C, B and C, B or C, B && C, B || C, B ?? 1]",
        "[B + 1, C * 2, String(B), Number(C)]",
        "[B].includes(C)",
        "class Item(this.v)\n$Item.flag = B\nItem(1).flag",
        "xs = [1, 2]\nys = xs.map(x -> B)\nxs.push(3)\nys",
        "x = B\ny = x\ny",
        "assert(B, B)\n1",
        "x is (B)\nx",
        "x := B\nx",
        "x = [B, C, B]\nx.filter(v -> v)",
        "o = {}\no.p = B\no.p",
        "B.toString()",
        "[B.value, C.value]",
        "x = 1\nx is not B\nx",
        "repeat 2:\n    last = B\nlast",
    ];
    let mut programs = 0;
    for template in templates {
        for b in ["true", "false"] {
            for c in ["true", "false"] {
                let lower = template.replace('B', b).replace('C', c);
                let upper = template
                    .replace('B', &format!("{}{}", b[..1].to_uppercase(), &b[1..]))
                    .replace('C', &format!("{}{}", c[..1].to_uppercase(), &c[1..]));
                assert_ne!(lower, upper, "{template}");
                assert_eq!(outcome(&upper), outcome(&lower), "{upper}");
                programs += 1;
            }
        }
    }
    assert_eq!(programs, 116);
}

#[test]
fn every_binding_of_the_names_wins_as_a_binding_of_any_name_does() {
    let templates = [
        "def pick(NAME):\n    return NAME\npick(5)",
        "f = (NAME) => NAME * 2\nf(4)",
        "f = lambda NAME: NAME + 1\nf(1)",
        "[NAME for NAME in [1, 2]]",
        "total = 0\nfor NAME in [1, 2]:\n    total = total + NAME\ntotal",
        "NAME = 3\nNAME + 1",
        "NAME := 4\n[NAME, typeof NAME]",
        "{NAME} = {NAME: 7}\nNAME",
        "class NAME\nNAME",
        "enum NAME: A, B\nNAME.B",
        "def NAME() => 9\nNAME()",
        "class Box(this.NAME)\nBox(5).NAME",
        "o = {NAME: 1}\n[o.NAME, o[\"NAME\"]]",
        "class Order(this.NAME)\n$Order.copy = .NAME\nOrder(6).copy",
        "class C:\n    def m(self, NAME):\n        return NAME\nC().m(3)",
        "try:\n    throw 5\ncatch NAME:\n    r = NAME\nr",
        "any NAME in [1, 2]: NAME > 1",
        "NAME = 2\nx = NAME * 10\nNAME = 3\nx",
        "NAME = 1\ndelete NAME",
        "NAME = 0\nx = NAME\ndelete NAME\nx",
        "q = 1\nNAME = 0\nx = q + NAME\ndelete NAME\nq = 2\nx",
        "q = 1\nx = q > 1 ? NAME : (q is NAME)\nq = 2\nx",
        "x is NAME\nNAME = 5\nx",
        "x is NAME\nNAME = 5\ndelete NAME\nx",
    ];
    for template in templates {
        for (name, _, twin) in NAMES {
            let written = with_name(template, name, "");
            let neutral = with_name(template, twin, "");
            assert_eq!(
                outcome(&written),
                outcome(&neutral)
                    .map(|value| twin_spelled(&value))
                    .map_err(|error| twin_spelled(&error)),
                "{written}"
            );
        }
    }
}

#[test]
fn an_unbound_name_reads_the_boolean_without_a_dependency() {
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(&mut runtime, "x = True\ny = [False, x]\ny"),
        Ok("[false,true]".into())
    );
    for name in ["x", "y"] {
        let node = runtime.graph.retrieve(&NodeKey::variable(name)).unwrap();
        let reads: Vec<String> = node.dependencies.iter().map(ToString::to_string).collect();
        assert_eq!(
            reads,
            if name == "y" {
                vec!["x".to_string()]
            } else {
                Vec::new()
            },
            "{name}"
        );
    }
    assert!(runtime.graph.retrieve(&NodeKey::variable("True")).is_none());
    assert!(
        runtime
            .graph
            .retrieve(&NodeKey::variable("False"))
            .is_none()
    );
    assert_eq!(
        outcome_in(&mut runtime, "True = 0\nFalse = 1\n[x, y, True, False]"),
        Ok("[true,[false,true],0.0,1.0]".into())
    );
    assert_eq!(
        outcome_in(&mut runtime, "delete True\ndelete False\n[x, True, False]"),
        Ok("[true,true,false]".into())
    );
    assert_eq!(
        outcome("y = Math.abs(-2)\nMath = 3\n[y, Math]"),
        Ok("[2.0,3.0]".into())
    );
    assert_eq!(
        outcome("y = True\nTrue = 3\n[y, True]"),
        Ok("[true,3.0]".into())
    );
}

#[test]
fn a_word_reading_of_the_name_defers_its_value_reads_in_later_propagations() {
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(&mut runtime, "q = 1\nx = [q, q is True, True]\nx"),
        Ok("[1.0,false,true]".into())
    );
    assert_eq!(
        outcome_in(&mut runtime, "q = 2\nx"),
        Ok("[2.0,false,null]".into())
    );
    assert_eq!(
        outcome_in(&mut runtime, "True = 7\nx"),
        Ok("[2.0,false,7.0]".into())
    );
    assert_eq!(
        outcome("q = 1\nw = (q is True)\nx = [w, True]\nq = 2\n[w, x]"),
        Ok("[false,[false,true]]".into())
    );
    assert_eq!(
        outcome("q = 1\nx = q > 1 ? True : (q is True)\nq = 2\nx"),
        Ok("null".into())
    );
    assert_eq!(
        outcome(
            "class Order\n$Order.paid = [(.total is True), True]\no = Order(total = 1)\nfirst := o.paid\no.total = 2\n[first, o.paid]"
        ),
        Ok("[[false,true],[false,null]]".into())
    );
    assert_eq!(
        outcome(
            "class Order\no = Order(total = 1)\n$Order.paid = [(.total is True), True]\no.paid"
        ),
        Ok("[false,true]".into())
    );
}

#[test]
fn every_word_position_keeps_the_text_of_the_name() {
    let templates = [
        "x is NAME\nx",
        "o = {}\no.p is NAME\no.p",
        "flag = true\nx is NAME if flag else OTHER\nx",
        "flag = false\nx is NAME if flag else OTHER\nx",
        "x is [NAME, OTHER, 1]\nx",
        "x is {k: NAME}\nx.k",
        "class P(this.v)\nx is P(v=NAME)\nx.v",
        "flag = true\nr = (flag is NAME)\nr",
        "flag = false\nr = (flag is not NAME)\nr",
        "flag = true\nif flag is NAME:\n    r = 1\nelse:\n    r = 2\nr",
        "[true is NAME, false is not NAME]",
        "class Thing(this.v)\n$Thing.same = ($Thing.v is NAME)\nThing(1).same",
        "x is NAME\nNAME = 1\nx",
        "x is [NAME]\nNAME = 2\ndelete NAME\nx",
    ];
    for template in templates {
        for (name, _, twin) in NAMES {
            let other = if name == "True" { "False" } else { "True" };
            let other_twin = if name == "True" { "Falsx" } else { "Trux" };
            let written = with_name(template, name, other);
            let neutral = with_name(template, twin, other_twin);
            assert_eq!(
                outcome(&written),
                outcome(&neutral)
                    .map(|value| twin_spelled(&value))
                    .map_err(|error| twin_spelled(&error)),
                "{written}"
            );
        }
    }
    assert_eq!(value_of("state is True\nstate"), serde_json::json!("True"));
    assert_eq!(
        value_of("flag = true\n(flag is True)"),
        serde_json::json!(false)
    );
    assert_eq!(
        value_of("flag = false\n(flag is not False)"),
        serde_json::json!(true)
    );
    assert_eq!(
        value_of("flag = true\n[flag is true, flag == True]"),
        serde_json::json!([true, true])
    );
}

#[test]
fn literal_positions_take_the_names_as_the_lowercase_literals() {
    let forms = [
        "def greet(name, loud = B):\n    return loud\ngreet(\"a\")",
        "def greet(name, loud = B) => loud\ngreet(\"a\")",
        "def greet(name: str, loud: bool = B) => loud\ngreet(\"a\")",
        "shout = (text, loud = B) => loud\nshout(\"a\")",
        "quiet = function(text, loud = B) { return loud }\nquiet(\"a\")",
        "function q(text, loud = B) { return loud }\nq(\"a\")",
        "class Flag(this.on = B)\nFlag().on",
        "class Flag(on = B):\n    this.on = on\nFlag().on",
        "class Lamp:\n    def __init__(self, on = B):\n        self.on = on\nLamp().on",
        "class Lamp:\n    def init(on = B):\n        this.on = on\nLamp().on",
        "class Lamp:\n    def m(self, on = B) => on\nLamp().m()",
        "enum Mode: ON = B, OFF = 2\nMode.ON",
        "enum Mode:\n    ON = B\n    OFF = 2\nMode.ON",
        "B = 9\ndef f(a = B) => a\nf()",
    ];
    let mut compared = 0;
    for form in forms {
        for (name, lower, _) in NAMES {
            let written = form.replace('B', name);
            let spelled = form.replace('B', lower);
            if form.starts_with("B = 9") {
                let tail = |source: &str| source.split_once('\n').unwrap().1.to_string();
                assert_eq!(shape(&tail(&written)), shape(&tail(&spelled)), "{written}");
                assert_eq!(
                    value_of(&written),
                    serde_json::json!(name == "True"),
                    "{written}"
                );
            } else {
                assert_eq!(shape(&written), shape(&spelled), "{written}");
                assert_eq!(outcome(&written), outcome(&spelled), "{written}");
            }
            compared += 1;
        }
    }
    assert_eq!(compared, 28);
    for signed in [
        "def f(a = -B) => a",
        "def f(a = +B) => a",
        "class Flag(this.on = -B)",
        "enum Mode: ON = -B, OFF = 2",
        "enum Mode: ON = +B, OFF = 2",
        "f = (a = -B) => a",
        "def f(a = B + 1) => a",
        "def f(a = (B)) => a",
        "def f(a = [B]) => a",
        "def f name, loud = B => loud",
        "def f name loud = B => loud",
        "g = lambda a = B: a",
        "enum Mode: ON = B",
        "enum Mode: ON = B + 1, OFF = 2",
        "class Lamp:\n    def __init__(self, on = -B):\n        self.on = on",
    ] {
        for (name, lower, _) in NAMES {
            let written = signed.replace('B', name);
            let spelled = signed.replace('B', lower);
            let (kind, message, position) = failure(&written);
            let (accepted_kind, accepted_message, accepted_position) = failure(&spelled);
            assert_eq!(kind, ErrorKind::Syntax, "{written}");
            assert_eq!(kind, accepted_kind, "{written}");
            assert_eq!(position, accepted_position, "{written}");
            if !message.contains(name) {
                assert_eq!(message, accepted_message, "{written}");
            }
        }
    }
}

#[test]
fn other_reads_of_the_names_keep_their_paths() {
    for (source, expected) in [
        (
            "True()",
            Err("ReferenceError: True is not defined (line 1, column 1)"),
        ),
        (
            "False(1)",
            Err("ReferenceError: False is not defined (line 1, column 1)"),
        ),
        (
            "$True",
            Err("ReferenceError: True is not defined (line 1, column 1)"),
        ),
        (
            "every True.x = 1",
            Err("ReferenceError: True is not defined (line 1, column 1)"),
        ),
        (
            "why True",
            Err("ReferenceError: True is not defined (line 1, column 1)"),
        ),
        (
            "affects False",
            Err("ReferenceError: False is not defined (line 1, column 1)"),
        ),
        (
            "True |> isolated",
            Err("ReferenceError: True is not defined (line 1, column 1)"),
        ),
        (
            "True.x = 1",
            Err("TypeError: Cannot assign 'x' on boolean (line 1, column 1)"),
        ),
        ("delete True", Ok("false")),
        ("[True.value, False.value]", Ok("[true,false]")),
        ("[True.toString(), False.x]", Ok("[\"true\",null]")),
        (
            "[typeof True, typeof False]",
            Ok("[\"boolean\",\"boolean\"]"),
        ),
        ("True += 1\nTrue", Ok("2.0")),
        ("True ||= 5\n[True, False]", Ok("[true,false]")),
        ("[True / 2, False / 2]", Ok("[0.5,0.0]")),
        ("x = True@first\nx", Ok("null")),
        ("x is @True\nx", Ok("true")),
        ("x = 1\nx is not True\nx", Ok("false")),
        (
            "[f\"{True}\", `${False}`, \"${True}\", \"{{False}}\"]",
            Ok("[\"true\",\"false\",\"true\",\"false\"]"),
        ),
    ] {
        assert_eq!(
            outcome(source),
            expected.map(str::to_string).map_err(str::to_string),
            "{source}"
        );
    }
    assert_eq!(value_of("True@first"), serde_json::Value::Null);
    for (name, lower, _) in NAMES {
        assert_eq!(
            outcome(&format!("{name} = {lower}\n[{name}, typeof {name}]")),
            outcome(&format!("x = {lower}\n[x, typeof x]"))
        );
    }
}

#[test]
fn near_misses_keep_their_accepted_errors_and_positions() {
    for near in NEAR_MISSES {
        for (template, line) in [
            ("NAME", 1),
            ("x = [1, NAME]", 1),
            ("a = 1\nb = a + NAME", 2),
        ] {
            let source = template.replace("NAME", near);
            assert_eq!(
                failure(&source),
                (
                    ErrorKind::Reference,
                    format!("{near} is not defined"),
                    Some(Position::new(line, 1))
                ),
                "{source}"
            );
        }
        assert_eq!(
            failure(&format!("def f(a = {near}) => a")).0,
            ErrorKind::Syntax,
            "{near}"
        );
    }
    assert_eq!(
        outcome("[None, typeof None]"),
        outcome("[null, typeof null]")
    );
    for (source, accepted) in [
        ("def f(a = TRUE) => a", "def f(a = Trux) => a"),
        ("enum Mode: ON = Yes", "enum Mode: ON = Trux"),
    ] {
        assert_eq!(failure(source), failure(accepted), "{source}");
    }
}

#[test]
fn outside_literal_positions_the_names_parse_as_any_other_name() {
    let forms = [
        "x = NAME",
        "NAME = 1",
        "f(NAME)",
        "f(a = NAME)",
        "o = {a: NAME}",
        "o = {NAME: 1}",
        "o.NAME",
        "o.NAME = 2",
        "x is NAME",
        "x is not NAME",
        "flag = (x is NAME)",
        "if x is NAME: pass",
        "NAME()",
        "$NAME",
        "why NAME",
        "delete NAME",
        "typeof NAME",
        "NAME@first",
        "NAME / 2 / 1",
        "x = [NAME, 1]",
        "def f(a) => NAME",
        "enum NAME: A, B",
        "def NAME(): pass",
        "for NAME in xs: pass",
        "lambda NAME: NAME",
        "NAME += 1",
        "NAME := 1",
        "{NAME} = o",
        "class C(this.NAME)",
        "$C.v = .NAME",
        "x is NAME if c else NAME",
        "x is [NAME]",
        "every NAME.x = 1",
        "x = NAME ? 1 : 2",
        "x = 1 if NAME else 2",
        "[v for v in xs if NAME]",
        "def f name, loud = NAME => loud",
        "g = lambda a = NAME: a",
        "f\"{NAME}\"",
        "x = `${NAME}`",
    ];
    for form in forms {
        for (name, _, twin) in NAMES {
            let written = form.replace("NAME", name);
            let neutral = form.replace("NAME", twin);
            match (parse(&written), parse(&neutral)) {
                (Ok(spelled), Ok(other)) => {
                    assert_eq!(
                        format!("{spelled:?}"),
                        twin_spelled(&format!("{other:?}")),
                        "{written}"
                    );
                }
                (Err(spelled), Err(other)) => {
                    assert_eq!(
                        spelled.to_string(),
                        twin_spelled(&other.to_string()),
                        "{written}"
                    );
                }
                (spelled, other) => panic!("{written}: {spelled:?} against {other:?}"),
            }
        }
    }
}

#[test]
fn files_json_graphs_checks_and_repl_sessions_read_the_booleans() {
    let file = SourceFile::new("file");
    let program =
        "ready = True\nflags = [ready, False]\nlabel = f\"{ready}\"\n[flags, label, typeof False]";
    for newline in ["\n", "\r\n"] {
        let source = program.replace('\n', newline);
        for (options, expected) in [
            (&[][..], "true,false,true,boolean\n"),
            (&["--json"][..], "[[true,false],\"true\",\"boolean\"]\n"),
        ] {
            let output = file.run(&source, options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            assert_eq!(
                String::from_utf8(output.stdout).unwrap(),
                expected,
                "{options:?}"
            );
        }
        let check = file.run(&source, &["--check"]);
        assert!(check.status.success(), "{check:?}");
        let graph = file.run(&source, &["--graph"]);
        assert!(graph.status.success(), "{graph:?}");
        let shown = String::from_utf8(graph.stdout).unwrap();
        assert!(shown.contains("flags [variable]"), "{shown}");
        assert!(!shown.contains("True"), "{shown}");
    }
    let failing = file.run("x = TRUE", &["--json"]);
    assert!(!failing.status.success());
    assert_eq!(
        String::from_utf8(failing.stderr).unwrap(),
        "ReferenceError: TRUE is not defined (line 1, column 1)\n"
    );
    let session = repl("x = True\n[x, False]\ntypeof False\nTrue()\nx is True\nx\n");
    assert!(session.status.success(), "{session:?}");
    let stdout = String::from_utf8(session.stdout).unwrap();
    let results: Vec<&str> = stdout
        .lines()
        .skip_while(|line| !line.starts_with("Type .help"))
        .skip(1)
        .collect();
    assert_eq!(results, ["true", "true,false", "boolean", "True", "True"]);
    assert_eq!(
        String::from_utf8(session.stderr).unwrap(),
        "ReferenceError: True is not defined (line 1, column 1)\n"
    );
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.234.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut named = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-234-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        let expected = record.returns.clone();
        assert!(expected.is_some(), "{}", record.id);
        if uses_names(&record.code) {
            named += 1;
        }
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        run_counted(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected,
            },
            count,
        );
    }
    assert_eq!(named, 12);
}

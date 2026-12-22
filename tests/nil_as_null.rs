mod common;

use std::cmp::Reverse;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::lexer::{Keyword, Token, tokenize};
use nucleoid::lang::ast::{Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid reads nil as null in value positions",
    "Nucleoid takes nil as a literal parameter default and class parameter",
    "Nucleoid reads nil in class-level rules and rolls back failed statements",
    "Nucleoid lets bindings named nil win and keeps nil as a word",
];
const REFERENCE_TITLE: &str = "Nucleoid reads nil as null until a binding takes the name";
const README_TITLE: &str = "A nil token keeps a Go-style sign-in check and its default live";
const EXAMPLES_TITLE: &str = "A nil default keeps every user's contact live";

const NAME: &str = "nil";
const TWIN: &str = "nyl";
const SPELLINGS: [&str; 3] = ["null", "None", "undefined"];

const NEAR_MISSES: [&str; 12] = [
    "Nil", "NIL", "nIl", "Nill", "NULL", "Null", "nul", "nill", "nils", "none", "NONE", "nullptr",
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

fn index_of(cases: &[common::Case], title: &str) -> usize {
    cases
        .iter()
        .position(|case| case.title == title)
        .unwrap_or_else(|| panic!("{title}"))
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn shape(source: &str) -> String {
    format!("{:?}", tree(source))
}

fn uses_name(source: &str) -> bool {
    let tokens = tokenize(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    let named = tokens
        .iter()
        .any(|spanned| matches!(&spanned.token, Token::Identifier(name) if name == NAME));
    named || shape(source).contains("Identifier(\"nil\")")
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

fn respelled_words(text: &str, from: &str, to: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut word = String::new();
    for character in text.chars().map(Some).chain([None]) {
        if let Some(letter) = character.filter(|letter| letter.is_alphanumeric() || *letter == '_')
        {
            word.push(letter);
            continue;
        }
        result.push_str(if word == from { to } else { &word });
        word.clear();
        result.extend(character);
    }
    result
}

fn renamed(text: &str) -> String {
    respelled_words(text, NAME, TWIN)
}

fn twin_spelled(text: &str) -> String {
    respelled_words(text, TWIN, NAME)
}

fn null_names(text: &str) -> String {
    respelled_words(text, NAME, "null")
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

fn keywords(source: &str) -> Vec<(usize, &'static str)> {
    let tokens = tokenize(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    tokens
        .into_iter()
        .filter(|spanned| matches!(spanned.token, Token::Keyword(Keyword::Null)))
        .map(|spanned| {
            let at = offset(source, spanned.position);
            let spelling = SPELLINGS
                .into_iter()
                .find(|spelling| source[at..].starts_with(spelling))
                .unwrap_or_else(|| panic!("{source}: the keyword at {at}"));
            (at, spelling)
        })
        .collect()
}

fn respelled(source: &str, chosen: &[(usize, &str)]) -> String {
    let mut ordered = chosen.to_vec();
    ordered.sort_by_key(|keyword| Reverse(keyword.0));
    let mut text = source.to_string();
    for (at, spelling) in ordered {
        assert_eq!(
            text.get(at..at + spelling.len()),
            Some(spelling),
            "{source}"
        );
        text.replace_range(at..at + spelling.len(), NAME);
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
    written.replace("Identifier(\"nil\")", "Null")
}

fn place(source: &str, keyword: (usize, &str)) -> Place {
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

fn equivalent(source: &str, title: &str, expected: Option<String>) -> Option<(usize, usize)> {
    let values: Vec<(usize, &str)> = keywords(source)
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
    let named = outcome_in(&mut runtime, &spelled);
    let renderings = runtime.take_assertions();
    for failure in &renderings {
        let (wanted, got) = (failure.expected.to_string(), failure.actual.to_string());
        assert_ne!(wanted, got, "{title}");
        assert_eq!(null_names(&got), null_names(&wanted), "{title}");
    }
    assert_eq!(runtime.assertions_run(), assertions, "{title}");
    if !source.contains("Date") {
        assert_eq!(
            named.map(|value| null_names(&value)),
            Ok(null_names(&written)),
            "{title}"
        );
    }
    Some((values.len(), renderings.len()))
}

fn mapped(template: &str, position: Option<Position>) -> Option<Position> {
    let at = template.find("SLOT").unwrap();
    let line = template[..at].matches('\n').count() + 1;
    let column = template[..at].rsplit('\n').next().unwrap().chars().count() + 1;
    position.map(|position| {
        if position.line == line && position.column > column {
            Position::new(line, position.column + NAME.len() - "null".len())
        } else {
            position
        }
    })
}

fn unbound(source: &str) -> (ErrorKind, String) {
    let (kind, message, _) = failure(source);
    (kind, message)
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-nil-as-null-{label}-{}.nuc",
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
fn only_the_new_cases_read_the_unbound_name_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    let mut bound = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        let named = uses_name(&case.source);
        assert!(named || !new, "{}", case.title);
        if !named {
            continue;
        }
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        let (value, run) = run_counted(case, count);
        assert_eq!(run, count, "{}", case.title);
        if new {
            written += 1;
            assert!(count > 0, "{} asserts its behavior", case.title);
            assert!(case.expected.is_some(), "{} declares a return", case.title);
            assertions += count;
            continue;
        }
        bound += 1;
        let mut runtime = Runtime::new();
        let neutral = outcome_in(&mut runtime, &renamed(&case.source));
        assert!(runtime.take_assertions().is_empty(), "{}", case.title);
        assert_eq!(runtime.assertions_run(), run, "{}", case.title);
        assert_eq!(
            neutral.map(|value| twin_spelled(&value)),
            Ok(value),
            "{}",
            case.title
        );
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
        assert!(!uses_name(&case.source), "{}", case.title);
    }
    assert_eq!((written, assertions, bound, cases), (7, 19, 2, 1759));
}

#[test]
fn the_new_cases_stand_after_the_nullish_cases() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    let own: Vec<usize> = SPEC_TITLES
        .iter()
        .map(|title| index_of(&spec, title))
        .collect();
    assert!(own.windows(2).all(|pair| pair[0] < pair[1]), "{own:?}");
    assert!(
        index_of(
            &spec,
            "Nucleoid fills nullish values with one-shot assignments"
        ) < own[0]
    );
    assert!(
        index_of(
            &spec,
            "Nucleoid counts direct inputs in reasoning selections"
        ) > own[3]
    );
    for (cases, title, previous, following) in [
        (
            &reference,
            REFERENCE_TITLE,
            "Nucleoid supplies defaults with nullish coalescing",
            "Nucleoid reads instance lists with ranges and list queries",
        ),
        (
            &readme,
            README_TITLE,
            "Nullish coalescing defaults unknown values and keeps zero",
            "Instance lists slice like lists and answer live queries",
        ),
        (
            &examples,
            EXAMPLES_TITLE,
            "Nullish coalescing fills missing fields of live class records",
            "Live leaderboards read instance lists by range and position",
        ),
    ] {
        let at = index_of(cases, title);
        assert!(index_of(cases, previous) < at, "{title}");
        assert!(index_of(cases, following) > at, "{title}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let python = specification
        .find("\n## Python-style True and False\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Nil as null\n")
        .expect("the specification states nil as null");
    let anchors = specification
        .find("\n## Class-level state version anchors\n")
        .unwrap();
    assert!(python < before.len() && before.len() < anchors);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    for title in [SPEC_TITLES[0], SPEC_TITLES[3]] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("[NUC 237](docs/nuc-0237.md)"));
    for (document, link, contract_link) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 237](docs/nuc-0237.md)",
            "(nucleoid.spec.md#nil-as-null)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 237](nuc-0237.md)",
            "(../nucleoid.spec.md#nil-as-null)",
        ),
    ] {
        let document = document.replace("\r\n", "\n");
        let nullish = document.find("\n## Nullish coalescing\n").unwrap();
        let (before, section) = document.split_once("\n## Nil as null\n").unwrap();
        let ranges = document
            .find("\n## Instance list ranges and list queries\n")
            .unwrap();
        assert!(nullish < before.len() && before.len() < ranges);
        let (section, _) = section.split_once("\n## ").unwrap();
        assert!(section.contains(link), "{link}");
        assert!(section.contains(contract_link), "{contract_link}");
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Nil as null\n\n```\n")
        .expect("the language reference documents nil");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once('\n').unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[null, \"null\"]"));
    for line in [
        "nil                                    null where nothing binds the name (NUC 237)",
        "def f(a = nil)  class P(b = nil)       literal defaults and enum values take it too",
        "if value is nil:                       a word: compares with the text \"nil\"; write null or ==",
        "  is `null`, as is `nil` where nothing binds the name\n  ([Nil as null](#nil-as-null)).",
        "[root contract](../nucleoid.spec.md#nil-as-null)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    assert!(grammar.contains(
        "      | NULL\n      | 'nil'                             /* ParameterDefault::Null */\n"
    ));
    assert!(
        grammar.contains(
            " * - 'nil' is a NAME token too, never a spelling of NULL (NUC 237). A '/'\n"
        )
    );
}

#[test]
fn the_name_reads_as_the_keyword_in_every_value_position_of_the_corpus() {
    let mut considered = 0;
    let mut programs = 0;
    let mut respelled_tokens = 0;
    let mut renderings = 0;
    let mut places = [0_usize; 4];
    let mut spellings = [0_usize; 3];
    for (_, cases) in documents() {
        for case in cases {
            if uses_name(&case.source) {
                continue;
            }
            considered += 1;
            for keyword in keywords(&case.source) {
                let index = match place(&case.source, keyword) {
                    Place::Value => 0,
                    Place::Literal => 1,
                    Place::Word => 2,
                    Place::Other => 3,
                };
                places[index] += 1;
                let spelling = SPELLINGS
                    .iter()
                    .position(|spelling| *spelling == keyword.1)
                    .unwrap();
                spellings[spelling] += 1;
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
            considered,
            programs,
            respelled_tokens,
            renderings,
            places[1],
            places[2],
            places[3],
            spellings
        ),
        (1750, 281, 561, 0, 2, 0, 0, [544, 0, 19])
    );
}

#[test]
fn the_name_reads_as_the_keyword_in_generated_programs() {
    let templates = [
        "x = SLOT\nx",
        "[SLOT, 1]",
        "o = {a: 1, b: SLOT}\no.b",
        "o = {a: SLOT}\no",
        "f = v => v\nf(SLOT)",
        "def g() => SLOT\ng()",
        "def h():\n    return SLOT\nh()",
        "def k(a, b) => [a, b]\nk(SLOT, 2)",
        "class Pair(this.a, this.b)\np = Pair(a = SLOT, b = 1)\n[p.a, p.b]",
        "class Box(this.v)\nBox(SLOT).v",
        "if SLOT:\n    r = 1\nelse:\n    r = 2\nr",
        "x = 5\nif x == SLOT:\n    r = 1\nelif SLOT == null:\n    r = 2\nelse:\n    r = 3\nr",
        "n = 0\nwhile SLOT == null and n < 2:\n    n = n + 1\nn",
        "SLOT ? 1 : 2",
        "1 if SLOT else 2",
        "[i for i in [1, 2] if SLOT == null]",
        "[SLOT for i in [1, 2]]",
        "(lambda a: SLOT)(1)",
        "typeof SLOT",
        "[SLOT == null, SLOT === None, SLOT == undefined, SLOT != 0, SLOT === SLOT]",
        "[not SLOT, !SLOT, SLOT and 1, SLOT or 1, SLOT && 1, SLOT || 1, SLOT ?? 1]",
        "[SLOT + 1, SLOT * 2, String(SLOT), Number(SLOT), SLOT > 0, SLOT < 1]",
        "[SLOT].includes(SLOT)",
        "class Item(this.v)\n$Item.flag = SLOT\nItem(1).flag",
        "class Item(this.v)\n$Item.flag = $Item.v if $Item.v > 1 else SLOT\na = Item(1)\nb = Item(2)\na.v = 3\n[a.flag, b.flag]",
        "xs = [1, 2]\nys = xs.map(x -> SLOT)\nxs.push(3)\nys",
        "v = SLOT\nw = v ?? \"d\"\nv = 1\nw",
        "x := SLOT\nx",
        "x is (SLOT)\nx",
        "x = 1\nx is not SLOT\nx",
        "o = {}\no.p = SLOT\no.p",
        "assert(SLOT, SLOT)\n1",
        "repeat 2:\n    last = SLOT\nlast",
        "[f\"a{SLOT}\", `b${SLOT}`, \"c${SLOT}\", \"d{{SLOT}}\"]",
        "x = [3, SLOT, 1]\nx.filter(v -> v != SLOT)",
        "[SLOT.value, typeof SLOT.x]",
        "x = SLOT\nx = 5\nx",
        "labels = [SLOT, \"ready\"]\nlabels",
        "total = SLOT + 1\ntotal",
    ];
    let mut programs = 0;
    for template in templates {
        let written = template.replace("SLOT", NAME);
        let spelled = template.replace("SLOT", "null");
        let accepted = outcome(&spelled);
        assert!(accepted.is_ok(), "{spelled}: {accepted:?}");
        assert_eq!(outcome(&written), accepted, "{written}");
        assert_eq!(
            unbound(&template.replace("SLOT", TWIN)),
            (ErrorKind::Reference, format!("{TWIN} is not defined")),
            "{template}"
        );
        programs += 1;
    }
    assert_eq!(programs, 39);
}

#[test]
fn every_binding_of_the_name_wins_as_a_binding_of_any_name_does() {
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
        let written = with_name(template, NAME, "");
        let neutral = with_name(template, TWIN, "");
        assert_eq!(
            outcome(&written),
            outcome(&neutral)
                .map(|value| twin_spelled(&value))
                .map_err(|error| twin_spelled(&error)),
            "{written}"
        );
    }
    assert_eq!(
        outcome("nil = 0\nx = nil\ndelete nil\n[x, nil]"),
        Ok("[null,null]".into())
    );
    assert_eq!(
        outcome("q = 1\nnil = 0\nx = q + nil\ndelete nil\nq = 2\n[x, q + nil]"),
        Ok("[null,2.0]".into())
    );
}

#[test]
fn an_unbound_name_reads_null_without_a_dependency() {
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(&mut runtime, "x = nil\ny = [nil, 1]\nz = x ?? 2\n[x, y, z]"),
        Ok("[null,[null,1.0],2.0]".into())
    );
    for (name, reads) in [("x", &[][..]), ("y", &[][..]), ("z", &["x"][..])] {
        let node = runtime.graph.retrieve(&NodeKey::variable(name)).unwrap();
        let found: Vec<String> = node.dependencies.iter().map(ToString::to_string).collect();
        assert_eq!(found, reads, "{name}");
    }
    assert!(runtime.graph.retrieve(&NodeKey::variable(NAME)).is_none());
    assert_eq!(
        outcome_in(&mut runtime, "nil = 0\nw = nil\n[x, y, z, nil, w]"),
        Ok("[null,[null,1.0],2.0,0.0,0.0]".into())
    );
    assert_eq!(
        outcome_in(&mut runtime, "delete nil\n[x, y, nil, typeof nil]"),
        Ok("[null,[null,1.0],null,\"null\"]".into())
    );
    assert_eq!(
        outcome("y = Math.abs(-2)\nMath = 3\n[y, Math]"),
        Ok("[2.0,3.0]".into())
    );
    assert_eq!(
        outcome("y = nil\nnil = 3\n[y, nil]"),
        Ok("[null,3.0]".into())
    );
    assert_eq!(
        value_of("x = nil\ny = [nil, x]\ny"),
        serde_json::Value::Null
    );
    let constant = "a = [nil, 1]\nb = nil + 1\nn = null\nc = [n, 1]\nd = n + 1\n[a, b, c, d]";
    assert_eq!(
        value_of(constant),
        serde_json::json!([[null, 1.0], 1.0, null, null])
    );
    assert_eq!(
        value_of(constant),
        value_of(&constant.replace(NAME, "null"))
    );
}

#[test]
fn a_word_reading_of_the_name_defers_its_value_reads_in_later_propagations() {
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(&mut runtime, "q = 1\nx = [q, q is nil, typeof nil, nil]\nx"),
        Ok("[1.0,false,\"null\",null]".into())
    );
    assert_eq!(
        outcome_in(&mut runtime, "q = 2\nx"),
        Ok("[2.0,false,\"undefined\",null]".into())
    );
    assert_eq!(
        outcome_in(&mut runtime, "nil = 7\nx"),
        Ok("[2.0,false,\"number\",7.0]".into())
    );
    assert_eq!(
        outcome("q = 1\nw = (q is nil)\nx = [w, typeof nil]\nq = 2\n[w, x]"),
        Ok("[false,[false,\"null\"]]".into())
    );
    assert_eq!(
        outcome("q = 1\nx = q > 1 ? nil : (q is nil)\nq = 2\nx"),
        Ok("null".into())
    );
    assert_eq!(
        outcome(
            "class Order\n$Order.paid = [(.total is nil), typeof nil]\no = Order(total = 1)\nfirst := o.paid\no.total = 2\n[first, o.paid]"
        ),
        Ok("[[false,\"null\"],[false,\"undefined\"]]".into())
    );
    assert_eq!(
        outcome(
            "class Order\no = Order(total = 1)\n$Order.paid = [(.total is nil), typeof nil]\no.paid"
        ),
        Ok("[false,\"null\"]".into())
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
        "flag = null\nr = (flag is NAME)\nr",
        "flag = null\nr = (flag is not NAME)\nr",
        "flag = null\nif flag is NAME:\n    r = 1\nelse:\n    r = 2\nr",
        "[null is NAME, null is not NAME]",
        "class Thing(this.v)\n$Thing.same = ($Thing.v is NAME)\nThing(null).same",
        "x is NAME\nNAME = 1\nx",
        "x is [NAME]\nNAME = 2\ndelete NAME\nx",
    ];
    for template in templates {
        let written = with_name(template, NAME, "other");
        let neutral = with_name(template, TWIN, "other");
        assert_eq!(
            outcome(&written),
            outcome(&neutral)
                .map(|value| twin_spelled(&value))
                .map_err(|error| twin_spelled(&error)),
            "{written}"
        );
    }
    assert_eq!(value_of("state is nil\nstate"), serde_json::json!("nil"));
    assert_eq!(
        value_of("items is [nil, 2]\nitems"),
        serde_json::json!(["nil", 2.0])
    );
    assert_eq!(
        value_of("flag = null\n[flag is nil, flag is not nil]"),
        serde_json::json!([false, true])
    );
    assert_eq!(
        value_of("flag = null\n[flag is null, flag is None, flag == nil]"),
        serde_json::json!([true, true, true])
    );
    for (source, value) in [
        ("x = 1\nx is not nil\nx", serde_json::json!(true)),
        ("x is not nil\nx", serde_json::json!(true)),
        ("x is @nil\nx", serde_json::Value::Null),
        ("x = 1\nx is (nil)\nx", serde_json::Value::Null),
    ] {
        assert_eq!(value_of(source), value, "{source}");
        assert_eq!(
            unbound(&renamed(source)),
            (ErrorKind::Reference, format!("{TWIN} is not defined")),
            "{source}"
        );
    }
}

#[test]
fn literal_positions_take_the_name_as_the_null_literal() {
    let forms = [
        "def greet(name, title = SLOT):\n    return title\ngreet(\"a\")",
        "def greet(name, title = SLOT) => title\ngreet(\"a\")",
        "def greet(name: str, title: str = SLOT) => title\ngreet(\"a\")",
        "shout = (text, suffix = SLOT) => suffix\nshout(\"a\")",
        "quiet = function(text, suffix = SLOT) { return suffix }\nquiet(\"a\")",
        "function q(text, suffix = SLOT) { return suffix }\nq(\"a\")",
        "class Box(this.v = SLOT)\nBox().v",
        "class Contact(name, phone = SLOT):\n    this.phone = phone\nContact(\"a\").phone",
        "class Lamp:\n    def __init__(self, on = SLOT):\n        self.on = on\nLamp().on",
        "class Lamp:\n    def init(on = SLOT):\n        this.on = on\nLamp().on",
        "class Lamp:\n    def m(self, on = SLOT) => on\nLamp().m()",
        "class Pair(a = SLOT, b = 1)\np = Pair()\n[p.a, p.b]",
        "enum Slot: EMPTY = SLOT, FULL = 1\n[Slot.EMPTY, Slot.FULL]",
        "enum Slot:\n    EMPTY = SLOT\n    FULL = 1\n[Slot.EMPTY, Slot.FULL]",
    ];
    for form in forms {
        let written = form.replace("SLOT", NAME);
        let spelled = form.replace("SLOT", "null");
        assert_eq!(shape(&written), shape(&spelled), "{written}");
        assert_eq!(outcome(&written), outcome(&spelled), "{written}");
        assert!(outcome(&spelled).is_ok(), "{spelled}");
        assert_eq!(
            failure(&form.replace("SLOT", TWIN)).0,
            ErrorKind::Syntax,
            "{form}"
        );
    }
    let tail = |source: &str| source.split_once('\n').unwrap().1.to_string();
    let bound = "nil = 9\ndef f(a = nil) => a\nf()";
    assert_eq!(shape(&tail(bound)), shape("def f(a = null) => a\nf()"));
    assert_eq!(value_of(bound), serde_json::Value::Null);
    for signed in [
        "def f(a = -SLOT) => a",
        "def f(a = +SLOT) => a",
        "class Box(this.v = -SLOT)",
        "enum Mode: ON = -SLOT, OFF = 2",
        "enum Mode: ON = +SLOT, OFF = 2",
        "f = (a = -SLOT) => a",
        "def f(a = SLOT + 1) => a",
        "def f(a = (SLOT)) => a",
        "def f(a = [SLOT]) => a",
        "def f name, loud = SLOT => loud",
        "def f name loud = SLOT => loud",
        "g = lambda a = SLOT: a",
        "enum Mode: ON = SLOT",
        "enum Mode: ON = SLOT + 1, OFF = 2",
        "class Lamp:\n    def __init__(self, on = -SLOT):\n        self.on = on",
    ] {
        let written = signed.replace("SLOT", NAME);
        let spelled = signed.replace("SLOT", "null");
        let (kind, message, position) = failure(&written);
        let (accepted_kind, accepted_message, accepted_position) = failure(&spelled);
        assert_eq!(kind, ErrorKind::Syntax, "{written}");
        assert_eq!(kind, accepted_kind, "{written}");
        assert_eq!(position, mapped(signed, accepted_position), "{written}");
        assert_eq!(null_names(&message), accepted_message, "{written}");
    }
    assert_eq!(
        failure("pair = 1, 2\ndef f(a = nyl) => a"),
        (
            ErrorKind::Syntax,
            "Unexpected ','".to_string(),
            Some(Position::new(1, 11))
        )
    );
    let masked = "pair = 1, 2\ndef f(a = nil) => a\n[pair, f()]";
    assert_eq!(outcome(masked), Ok("[[1.0,2.0],null]".into()));
    assert_eq!(outcome(masked), outcome(&masked.replace(NAME, "null")));
}

#[test]
fn programs_that_caught_the_error_now_read_null() {
    let caught = "try:\n    x = nil\ncatch:\n    x = 9\nx";
    assert_eq!(value_of(caught), serde_json::Value::Null);
    assert_eq!(value_of(&renamed(caught)), serde_json::json!(9.0));
    let rule = "class Order(total):\n    this.total = total\n$Order.discount = $Order.total / 10 if $Order.total > 100 else nil\nsmall = Order(50)\nlarge = Order(500)\n[small.discount, large.discount]";
    assert_eq!(value_of(rule), serde_json::json!([null, 50.0]));
    assert_eq!(
        failure(&renamed(rule)),
        (
            ErrorKind::Reference,
            format!("{TWIN} is not defined"),
            Some(Position::new(3, 1))
        )
    );
    let rolled = "class Order(total):\n    this.total = total\n$Order.note = \"big\" if $Order.total > 100 else nil\no = Order(200)\ntry:\n    o.total = 50\n    o.total = missing\ncatch:\n    pass\n[o.total, o.note]";
    assert_eq!(value_of(rolled), serde_json::json!([200.0, "big"]));
}

#[test]
fn other_reads_of_the_name_keep_their_paths() {
    for (source, expected) in [
        (
            "nil()",
            Err("ReferenceError: nil is not defined (line 1, column 1)"),
        ),
        (
            "nil(1)",
            Err("ReferenceError: nil is not defined (line 1, column 1)"),
        ),
        (
            "$nil",
            Err("ReferenceError: nil is not defined (line 1, column 1)"),
        ),
        (
            "every nil.x = 1",
            Err("ReferenceError: nil is not defined (line 1, column 1)"),
        ),
        (
            "why nil",
            Err("ReferenceError: nil is not defined (line 1, column 1)"),
        ),
        (
            "affects nil",
            Err("ReferenceError: nil is not defined (line 1, column 1)"),
        ),
        (
            "nil |> isolated",
            Err("ReferenceError: nil is not defined (line 1, column 1)"),
        ),
        (
            "nil.x = 1",
            Err("ReferenceError: nil is not defined (line 1, column 1)"),
        ),
        (
            "for c of nil: pass",
            Err("TypeError: nil is not iterable (line 1, column 1)"),
        ),
        ("delete nil", Ok("false")),
        ("[nil.value, nil.x, nil.toString()]", Ok("[null,null,null]")),
        (
            "[typeof nil, typeof nil.x, typeof None, typeof undefined]",
            Ok("[\"null\",\"undefined\",\"null\",\"null\"]"),
        ),
        ("nil += 1\nnil", Ok("1.0")),
        ("nil ||= 5\nnil", Ok("5.0")),
        ("x = nil@first\nx", Ok("null")),
        ("x = {a: 1, ...nil}\nx", Ok("{\"a\":1.0}")),
        ("x = nil\nx.y", Ok("null")),
        (
            "[f\"{nil}\", `${nil}`, \"${nil}\", \"{{nil}}\"]",
            Ok("[\"null\",\"null\",\"null\",\"null\"]"),
        ),
        (
            "[nil == null, nil === None, nil == undefined, nil === null, nil != 0]",
            Ok("[true,true,true,true,true]"),
        ),
        (
            "class Order\n$Order.note = nil\no = Order()\n[o.note, (why o.note)[0].rule]",
            Ok("[null,\"$Order.note = nil\"]"),
        ),
        ("[nil / 2, (null) / 2]", Ok("[0.0,0.0]")),
        ("x = nil / 2 / 1\nx", Ok("0.0")),
    ] {
        assert_eq!(
            outcome(source),
            expected.map(str::to_string).map_err(str::to_string),
            "{source}"
        );
    }
    assert_eq!(value_of("nil@first"), serde_json::Value::Null);
    assert_eq!(
        outcome("null.x = 1"),
        Err("ReferenceError: null is not defined (line 1, column 1)".into())
    );
    assert_eq!(
        outcome("for c of null: pass"),
        Err("TypeError: null is not iterable (line 1, column 1)".into())
    );
    assert_ne!(
        lowered(&shape("x = nil / 2 / 1")),
        shape("x = null / 2 / 1")
    );
    assert_eq!(
        shape("x = nil / 2 / 1"),
        twin_spelled(&shape("x = nyl / 2 / 1"))
    );
    assert_eq!(
        outcome("nil = null\n[nil, typeof nil]"),
        outcome("x = null\n[x, typeof x]")
    );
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
        for literal in ["def f(a = NAME) => a", "enum Mode: ON = NAME, OFF = 2"] {
            let source = literal.replace("NAME", near);
            assert_eq!(failure(&source).0, ErrorKind::Syntax, "{source}");
        }
    }
    for spelling in ["None", "undefined"] {
        assert_eq!(
            outcome(&format!(
                "[{spelling}, typeof {spelling}, {spelling} == nil]"
            )),
            outcome("[null, typeof null, null == null]")
        );
    }
    for (source, accepted) in [
        ("def f(a = Nil) => a", "def f(a = nyl) => a"),
        (
            "enum Mode: ON = NIL, OFF = 2",
            "enum Mode: ON = nyl, OFF = 2",
        ),
    ] {
        assert_eq!(failure(source), failure(accepted), "{source}");
    }
}

#[test]
fn outside_literal_positions_the_name_parses_as_any_other_name() {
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
        let written = form.replace("NAME", NAME);
        let neutral = form.replace("NAME", TWIN);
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

#[test]
fn files_json_graphs_checks_and_repl_sessions_read_null() {
    let file = SourceFile::new("file");
    let program = "ready = nil\nflags = [nil, 1]\nlabel = f\"{nil}\"\n[flags, label, typeof ready]";
    for newline in ["\n", "\r\n"] {
        let source = program.replace('\n', newline);
        for (options, expected) in [
            (&[][..], "null,1,null,null\n"),
            (&["--json"][..], "[[null,1.0],\"null\",\"null\"]\n"),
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
        assert!(shown.contains("logic graph (3 nodes)"), "{shown}");
        assert!(shown.contains("flags [variable]"), "{shown}");
        assert!(!shown.contains(NAME), "{shown}");
    }
    let failing = file.run("x = NIL", &["--json"]);
    assert!(!failing.status.success());
    assert_eq!(
        String::from_utf8(failing.stderr).unwrap(),
        "ReferenceError: NIL is not defined (line 1, column 1)\n"
    );
    let session = "x = nil\ntypeof nil\n[nil, 1]\nnil()\nx is nil\nx\n";
    for (options, feed, expected) in [
        (
            &["--plain"][..],
            "\n",
            ["null", "null", "null,1", "nil", "nil"],
        ),
        (
            &["--plain"][..],
            "\r\n",
            ["null", "null", "null,1", "nil", "nil"],
        ),
        (
            &["--plain", "--json"][..],
            "\n",
            ["null", "\"null\"", "[null,1.0]", "\"nil\"", "\"nil\""],
        ),
    ] {
        let output = repl(&session.replace('\n', feed), options);
        assert!(output.status.success(), "{output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        let results: Vec<&str> = stdout
            .lines()
            .skip_while(|line| !line.starts_with("Type .help"))
            .skip(1)
            .collect();
        assert_eq!(results, expected, "{options:?}");
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            "ReferenceError: nil is not defined (line 1, column 1)\n"
        );
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.237.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut named = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-237-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        let expected = record.returns.clone();
        assert!(expected.is_some(), "{}", record.id);
        if uses_name(&record.code) {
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

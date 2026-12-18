mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{
    BinaryOp, Expr, Quantifier, Stmt, parse, parse_expression, parse_program,
};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid picks the first and last list items that meet a condition",
    "Nucleoid reads a function parameter in place in first and last descriptions",
    "Nucleoid applies first and last descriptions in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str =
    "Nucleoid refers to the first and last instances that meet a condition";
const README_TITLE: &str = "Last descriptions find the newest book on every shelf";
const EXAMPLES_TITLE: &str = "First descriptions give every parcel the first van with room for it";

struct Counterpart {
    title: &'static str,
    spelling: &'static str,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        spelling: "queue = [\"ana\", \"bo\", \"cy\", \"dan\"]\npaid = [\"bo\", \"dan\"]\nhits = those p in queue: p in paid\nhead, = hits\ntail = hits[-1]\nassert: [head, tail], [\"bo\", \"dan\"]\npaid.push(\"ana\")\nassert: head, \"ana\"\nqueue = [\"cy\", \"bo\"]\nassert: [head, tail], [\"bo\", \"bo\"]\npaid = []\n[head, tail]",
    },
    Counterpart {
        title: SPEC_TITLES[1],
        spelling: "class Order\na = Order(total=30)\nb = Order(total=80)\nc = Order(total=60)\ndef over limit => those o in Order: o.total > limit\ndef oldest limit => over(limit)[0]\ndef newest limit => over(limit)[-1]\nassert: [oldest(50), newest(50), oldest(20), newest(20)], [b, c, a, c]\nb.total = 10\nassert: [oldest(50), newest(70)], [c, null]",
    },
    Counterpart {
        title: SPEC_TITLES[2],
        spelling: "class Customer\nclass Order\nana = Customer()\nbo = Customer()\na = Order(buyer=ana, total=30)\n$Customer.latest = Order.last(o -> o.buyer == $Customer)\n$Customer.big = Order.first(o -> o.buyer == $Customer && o.total > 50)\nb = Order(buyer=ana, total=80)\nassert: [ana.latest, ana.big, bo.latest], [b, b, null]\ntry: b.buyer = bo; assert: [ana.latest, bo.big], [a, b]; throw 1 catch: assert: error, 1\nassert: [ana.latest, bo.latest], [b, null]\nc = Order(buyer=bo, total=60)\nassert: [bo.latest, bo.big], [c, c]\nb.total = 40\nana.big",
    },
    Counterpart {
        title: REFERENCE_TITLE,
        spelling: "class Train\na = Train(at=8)\nb = Train(at=10)\nc = Train(at=17)\nearly, = those t in Train: t.at > 9\nlate = Train.last(t -> t.at < 18)\nassert: [early, late], [b, c]\nc.at = 20\nassert: [early, late], [b, b]\na.at = 18\nb.at = 18\n[early, late]",
    },
    Counterpart {
        title: README_TITLE,
        spelling: "class Book\nclass Shelf:\n    def newest() => (those b in Book: b.shelf == this)[-1]\ntop = Shelf()\nlow = Shelf()\ndune = Book(shelf=top)\nemma = Book(shelf=top)\nassert: [top.newest(), low.newest()], [emma, null]\nemma.shelf = low\ntop.newest() == dune",
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        spelling: "class Van\nclass Parcel\nsmall = Van(room=2)\nbig = Van(room=9)\nParcel(size=1)\nParcel(size=5)\nplan = [(those v in Van: v.room >= p.size)[0] for p in Parcel]\nassert: plan, [small, big]\nsmall.room = 6\nassert: plan, [small, small]\nParcel(size=12)\nplan",
    },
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

fn lexer_tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn ordinal_nodes(source: &str) -> usize {
    parse(source).map_or(0, |statements| {
        let tree = format!("{statements:?}");
        tree.matches("quantifier: First").count() + tree.matches("quantifier: Last").count()
    })
}

fn writes_ordinal(source: &str) -> bool {
    ordinal_nodes(source) > 0
}

fn name(name: &str) -> Expr {
    Expr::Identifier(name.to_string())
}

fn number(value: f64) -> Expr {
    Expr::Number(value)
}

fn binary(operator: BinaryOp, left: Expr, right: Expr) -> Expr {
    Expr::Binary {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn quantified(quantifier: Quantifier, binder: &str, collection: Expr, condition: Expr) -> Expr {
    Expr::Quantified {
        quantifier,
        binder: binder.to_string(),
        collection: Box::new(collection),
        condition: Box::new(condition),
    }
}

fn expression(source: &str) -> Expr {
    parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn integral(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => json!(float as i64),
            _ => serde_json::Value::Number(number),
        },
        serde_json::Value::String(text) if text.starts_with("obj:") => json!("obj:#"),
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

fn json_of(runtime: &Runtime, value: &Value) -> serde_json::Value {
    integral(serde_json::from_str(&runtime.serialize_json(value).unwrap()).unwrap())
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => Ok(json_of(runtime, &value)),
        Err(error) => Err(error.to_string()),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn evaluate(source: &str) -> serde_json::Value {
    outcome(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn failure(source: &str) -> String {
    Runtime::new()
        .run(source)
        .expect_err("the program raises an error")
        .to_string()
}

fn syntax_error(source: &str) -> String {
    parse(source)
        .expect_err("the program does not parse")
        .to_string()
}

fn checked(runtime: &mut Runtime, source: &str) -> serde_json::Value {
    let count = common::assertions::protected_assertions(&tree(source)).len();
    let before = runtime.assertions_run();
    let value = common::check_with_count(
        runtime,
        &common::Case {
            title: "first and last description".to_string(),
            source: source.to_string(),
            expected: None,
        },
        count,
    )
    .unwrap_or_else(|reason| panic!("{source}\n{reason}"));
    assert_eq!(runtime.assertions_run() - before, count, "{source}");
    json_of(runtime, &value)
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    json_of(&runtime, &value)
}

fn described(source: &str, expected: &serde_json::Value) {
    assert!(writes_ordinal(source), "{source}");
    assert_eq!(evaluate(source), *expected, "{source}");
}

fn same_run(written: &str, spelled: &str) -> Result<serde_json::Value, String> {
    assert!(writes_ordinal(written), "{written}");
    assert!(!writes_ordinal(spelled), "{spelled}");
    let result = outcome(written);
    assert_eq!(result, outcome(spelled), "{written}");
    result
}

fn steps(source: &str) -> u64 {
    (1..=1_000)
        .find(|&limit| {
            let mut runtime = Runtime::new();
            runtime.set_step_limit(NonZeroU64::new(limit));
            runtime.run(source).is_ok()
        })
        .unwrap_or_else(|| panic!("{source} needs more than 1,000 steps"))
}

fn dependency_set(runtime: &Runtime, key: &NodeKey) -> Vec<String> {
    let mut names: Vec<String> = runtime
        .graph
        .retrieve(key)
        .unwrap_or_else(|| panic!("{key:?} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .collect();
    names.sort();
    names
}

fn sorted(names: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = names.iter().map(ToString::to_string).collect();
    names.sort();
    names
}

fn found(value: Option<&i64>) -> serde_json::Value {
    value.map_or(serde_json::Value::Null, |value| json!(value))
}

fn shown(members: &[Option<i64>]) -> String {
    let items: Vec<String> = members
        .iter()
        .map(|member| member.map_or_else(|| "null".to_string(), |value| value.to_string()))
        .collect();
    format!("[{}]", items.join(", "))
}

fn walked(
    members: &[Option<i64>],
    from_the_end: bool,
    test: Test,
) -> (serde_json::Value, serde_json::Value) {
    let mut order: Vec<Option<i64>> = members.to_vec();
    if from_the_end {
        order.reverse();
    }
    let mut read_null = false;
    for member in order {
        read_null |= member.is_none();
        if test.holds_member(member) {
            let value = member.map_or(serde_json::Value::Null, |value| json!(value));
            let stored = if read_null {
                serde_json::Value::Null
            } else {
                value.clone()
            };
            return (value, stored);
        }
    }
    (serde_json::Value::Null, serde_json::Value::Null)
}

fn shifted(message: &str) -> String {
    let Some((before, rest)) = message.split_once("(line ") else {
        return message.to_string();
    };
    let (line, after) = rest.split_once(',').unwrap();
    let line: usize = line.parse().unwrap();
    format!("{before}(line {},{after}", line + 1)
}

struct Generator(u64);

impl Generator {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % bound
    }

    fn values(&mut self, longest: u64, largest: u64) -> Vec<i64> {
        let length = self.below(longest + 1);
        (0..length)
            .map(|_| i64::try_from(self.below(largest + 1)).unwrap())
            .collect()
    }
}

#[derive(Clone, Copy, Debug)]
enum Test {
    Above(i64),
    Equal(i64),
    Even,
    Other(i64),
}

impl Test {
    fn pick(generator: &mut Generator) -> Self {
        let bound = i64::try_from(generator.below(5)).unwrap();
        match generator.below(4) {
            0 => Test::Above(bound),
            1 => Test::Equal(bound),
            2 => Test::Even,
            _ => Test::Other(bound),
        }
    }

    fn source(self, binder: &str) -> String {
        match self {
            Test::Above(bound) => format!("{binder} > {bound}"),
            Test::Equal(bound) => format!("{binder} == {bound}"),
            Test::Even => format!("{binder} % 2 == 0"),
            Test::Other(bound) => format!("{binder} != {bound}"),
        }
    }

    fn holds(self, value: i64) -> bool {
        match self {
            Test::Above(bound) => value > bound,
            Test::Equal(bound) => value == bound,
            Test::Even => value % 2 == 0,
            Test::Other(bound) => value != bound,
        }
    }

    fn holds_member(self, member: Option<i64>) -> bool {
        match member {
            Some(value) => self.holds(value),
            None => matches!(self, Test::Even | Test::Other(_)),
        }
    }
}

#[test]
fn only_the_new_cases_write_first_or_last_descriptions_and_they_run_every_assertion() {
    let documents = documents();
    let mut written = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_ordinal(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        assert_eq!(
            case.expected.is_some(),
            case.title != SPEC_TITLES[1],
            "{}",
            case.title
        );
        run_checked(case, count);
    }
    for title in own_titles() {
        let matching = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .filter(|case| case.title == title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    assert_eq!(written, own_titles().count());
}

#[test]
fn every_new_case_runs_as_its_accepted_counterpart_in_fewer_tokens() {
    let documents = documents();
    for counterpart in &COUNTERPARTS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == counterpart.title)
            .unwrap_or_else(|| panic!("{} is in its document", counterpart.title));
        assert!(
            !writes_ordinal(counterpart.spelling),
            "{}",
            counterpart.title
        );
        assert!(
            lexer_tokens(&case.source) < lexer_tokens(counterpart.spelling),
            "{}",
            counterpart.title
        );
        assert_eq!(
            common::assertions::protected_assertions(&tree(counterpart.spelling)),
            common::assertions::protected_assertions(&tree(&case.source)),
            "{}",
            counterpart.title
        );
        let assertions = common::assertions::protected_assertions(&tree(&case.source)).len();
        let accepted = common::Case {
            title: case.title.clone(),
            source: counterpart.spelling.to_string(),
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions),
            run_checked(&accepted, assertions),
            "{}",
            counterpart.title
        );
    }
}

#[test]
fn the_new_cases_stand_after_nuc_199_and_before_nuc_201() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid applies semicolon rows in a class level rule and rolls back a failed statement",
            "Nucleoid picks the properties of a found instance into a live record",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid writes a grid row by row with semicolons and keeps it live",
            "Nucleoid picks properties of an instance into a live record",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Semicolon rows lay out a grid that follows its fill color",
            "Property picks keep a public view of every user",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Semicolon rows draw a live image of every shape",
            "Property picks give every robot a live position",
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
            positions.windows(2).all(|pair| pair[0] + 1 == pair[1]),
            "{}",
            own[0]
        );
        assert_eq!(position(previous) + 1, positions[0], "{}", own[0]);
        assert_eq!(
            positions[positions.len() - 1] + 1,
            position(following),
            "{}",
            own[0]
        );
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### First and last descriptions\n\n```\n")
        .expect("the language reference documents first and last descriptions");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        Some(format!("`{}`", case.expected.as_deref().unwrap())),
        section
            .split_once("; it returns ")
            .and_then(|(_, rest)| rest.split_once(".\n"))
            .map(|(returned, _)| returned.to_string())
    );
    for line in [
        "[NUC 232](nuc-0232.md)",
        "first name in collection: condition   the first member that meets the condition, else null (NUC 232)",
        "last name in collection: condition    the last member that meets the condition, else null (NUC 232)",
        "[first and last descriptions](../nucleoid.spec.md#first-and-last-descriptions)",
        "| A `first` or `last` description over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let plural = reference.find("\n### Plural descriptions\n").unwrap();
    let ordinal = reference
        .find("\n### First and last descriptions\n")
        .unwrap();
    let hypotheticals = reference.find("\n### Hypotheticals\n").unwrap();
    assert!(plural < ordinal && ordinal < hypotheticals);
    let those = reference
        .find("\nthose x in xs, y in ys: condition ")
        .unwrap();
    let first = reference
        .find("\nfirst name in collection: condition ")
        .unwrap();
    let grouped = reference
        .find("\n(all name in collection: condition) ")
        .unwrap();
    assert!(those < first && first < grouped);
    assert!(include_str!("../FEATURES.md").contains("[NUC 232](docs/nuc-0232.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 232](nuc-0232.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let plural = specification.find("\n## Plural descriptions\n").unwrap();
    let paths = specification
        .find("\n## Transitive property paths\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## First and last descriptions\n")
        .expect("the specification states first and last descriptions");
    assert!(plural < before.len() && before.len() < paths);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/first_and_last_descriptions.rs`"));
    assert!(contract.contains("[NUC 232](docs/nuc-0232.md)"));
    assert!(!contract.contains("```"));
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    assert!(grammar.contains(
        "ordinalDescription\n    ::= ('first' | 'last') name IN clauseExpression COLON expression"
    ));
    assert!(grammar.contains("| ordinalDescription"));
    assert!(grammar.contains("'{{(first x in xs: x)}}' (NUC 232)"));
}

#[test]
fn a_description_builds_one_quantified_node_that_renders_grouped() {
    for (quantifier, word) in [(Quantifier::First, "first"), (Quantifier::Last, "last")] {
        assert_eq!(quantifier.as_str(), word);
        let expected = quantified(
            quantifier,
            "v",
            name("xs"),
            binary(BinaryOp::Greater, name("v"), number(4.0)),
        );
        assert_eq!(expression(&format!("({word} v in xs: v > 4)")), expected);
        assert_eq!(expression(&format!("({word} v in xs:v>4)")), expected);
        assert_eq!(expected.to_string(), format!("({word} v in xs:v>4)"));
        let tokens = tokenize(&format!("{word} x in xs")).unwrap();
        assert_eq!(
            Quantifier::starting(&tokens[0].token, &tokens[1].token, &tokens[2].token),
            None,
            "{word}"
        );
    }
    for (source, canonical) in [
        ("r = first v in xs: v > 0", "r=(first v in xs:v>0)"),
        ("r = last v in xs: v > 0", "r=(last v in xs:v>0)"),
        (
            "r = first o in Order: o.late && o.paid",
            "r=(first o in Order:o.late&&o.paid)",
        ),
        (
            "r = last t in Team: first w in Worker: w.team == t",
            "r=(last t in Team:(first w in Worker:w.team==t))",
        ),
        (
            "r = all t in Team: (last w in Worker: w.team == t).busy",
            "r=(all t in Team:(last w in Worker:w.team==t).busy)",
        ),
        (
            "r = first s in why c |> stated: s.holds < 0",
            "r=(first s in c|>why|>stated:s.holds<0)",
        ),
        (
            "r = (first v in xs: v > 0) ?? 0",
            "r=((first v in xs:v>0)??0)",
        ),
        (
            "r = (last c in C: c.id == 7).name",
            "r=(last c in C:c.id==7).name",
        ),
        ("r = !(first v in xs: v)", "r=!(first v in xs:v)"),
        (
            "r = first m in e.manager+: m.level > 3",
            "r=(first m in e.manager+:m.level>3)",
        ),
        (
            "r = last v in (those w in xs: w > 1): v < 4",
            "r=(last v in (those w in xs:w>1):v<4)",
        ),
    ] {
        let statements = tree(source);
        assert!(writes_ordinal(source), "{source}");
        assert_eq!(generate_all(&statements), canonical, "{source}");
        assert_eq!(tree(canonical), statements, "{source}");
    }
}

#[test]
fn first_and_last_find_what_an_independent_walk_finds() {
    let mut generator = Generator(232);
    for _ in 0..120 {
        let values = generator.values(6, 5);
        let members: Vec<Option<i64>> = values
            .iter()
            .map(|&value| (generator.below(5) > 0).then_some(value))
            .collect();
        let test = Test::pick(&mut generator);
        let condition = test.source("v");
        let setup = format!("xs = {}\n", shown(&members));
        for (word, from_the_end, method) in [("first", false, "find"), ("last", true, "findLast")] {
            let (value, stored) = walked(&members, from_the_end, test);
            assert_eq!(
                evaluate(&format!("{setup}{word} v in xs: {condition}")),
                value,
                "{setup}{word} {test:?}"
            );
            assert_eq!(
                evaluate(&format!("{setup}r = {word} v in xs: {condition}\nr")),
                stored,
                "{setup}{word} {test:?}"
            );
            assert_eq!(
                evaluate(&format!(
                    "{setup}({word} v in xs: {condition}) == xs.{method}(v -> {condition})"
                )),
                json!(true),
                "{setup}{word} {test:?}"
            );
            assert_eq!(
                evaluate(&format!(
                    "{setup}({word} v in xs: {condition}) == xs.{word}(v -> {condition})"
                )),
                json!(true),
                "{setup}{word} {test:?}"
            );
            assert_eq!(
                evaluate(&format!(
                    "xs = null\nr = {word} v in xs: {condition}\n[r, {word} v in xs: {condition}]"
                )),
                json!([null, null]),
                "{word} {test:?}"
            );
        }
        let earliest = found(values.iter().find(|&&value| test.holds(value)));
        let latest = found(values.iter().rev().find(|&&value| test.holds(value)));
        let population: String = values
            .iter()
            .map(|value| format!("C(n={value})\n"))
            .collect();
        for (word, expected) in [("first", &earliest), ("last", &latest)] {
            assert_eq!(
                evaluate(&format!(
                    "class C\n{population}x = {word} c in C: {}\nx == null ? null : x.n",
                    test.source("c.n")
                )),
                *expected,
                "{population}{word} {test:?}"
            );
        }
    }
}

#[test]
fn the_walk_stops_at_the_member_it_finds() {
    for (source, expected) in [
        (
            "xs = [5, 0]\nfirst v in xs: v == 0 ? throw \"zero\" : v > 4",
            Ok(json!(5)),
        ),
        (
            "xs = [5, 0]\nlast v in xs: v == 0 ? throw \"zero\" : v > 4",
            Err("zero (line 2, column 1)"),
        ),
        (
            "xs = [1, 0, 5]\nfirst v in xs: v == 0 ? throw \"zero\" : v > 4",
            Err("zero (line 2, column 1)"),
        ),
        (
            "xs = [0, 5, 1]\nlast v in xs: v == 0 ? throw \"zero\" : v > 4",
            Ok(json!(5)),
        ),
        ("xs = [5, 5]\nr = first v in xs: v == 5\nr", Ok(json!(5))),
        (
            "class C\na = C(n=1)\nb = C(n=1)\n[(first c in C: c.n == 1) == a, (last c in C: c.n == 1) == b]",
            Ok(json!([true, true])),
        ),
        (
            "xs = [[1], [2, 3], [4]]\nr = first v in xs: v.push(9) > 2\n[r, xs]",
            Ok(json!([[2, 3], [[1], [2, 3], [4]]])),
        ),
        (
            "xs = [[1], [2, 3], [4]]\nr = last v in xs: v.push(9) > 1\n[r, xs]",
            Ok(json!([[4], [[1], [2, 3], [4]]])),
        ),
        (
            "xs = [[1], [2, 3], [4]]\n[first v in xs: v.push(9) > 1, last v in xs: v.push(9) > 2, xs]",
            Ok(json!([[1], [2, 3], [[1], [2, 3], [4]]])),
        ),
    ] {
        assert!(writes_ordinal(source), "{source}");
        assert_eq!(
            outcome(source),
            expected.map_err(ToString::to_string),
            "{source}"
        );
    }
    for (written, spelled) in [
        ("first x in [1, 2, 3]: true", "any x in [1, 2, 3]: true"),
        ("first x in [1, 2, 3]: false", "all x in [1, 2, 3]: true"),
        ("last x in [1, 2, 3]: x < 3", "any x in [3, 2, 1]: x < 3"),
        ("last x in [1, 2, 3]: x > 5", "all x in [1, 2, 3]: true"),
        ("first x in [1, 2, 3]: x == 2", "any x in [1, 2, 3]: x == 2"),
    ] {
        assert_eq!(steps(written), steps(spelled), "{written}");
    }
    let values: Vec<String> = (0..2_000).map(|value| value.to_string()).collect();
    let long = format!("xs = [{}]\n", values.join(", "));
    assert!(steps(&format!("{long}first x in xs: x == 1")) < steps(&format!("{long}r = 1")) + 10);
    assert!(steps(&format!("{long}last x in xs: x == 1998")) < steps(&format!("{long}r = 1")) + 10);
}

#[test]
fn collections_follow_the_quantifier_rules_for_null_and_other_values() {
    for (source, expected) in [
        ("xs = null\nr = first v in xs: v > 9\nr", Ok(json!(null))),
        ("r = last v in undefined: v\nr", Ok(json!(null))),
        (
            "xs = null\nr = (first v in xs: v > 9) ?? 0\nr",
            Ok(json!(0)),
        ),
        ("r = first v in []: true\nr", Ok(json!(null))),
        ("class C\nr = last c in C: true\nr", Ok(json!(null))),
        (
            "xs = [1, 5]\nr = (last v in xs: v > 9) ?? 0\nr",
            Ok(json!(0)),
        ),
        ("r = first v in [null, 5]: v > 4\nr", Ok(json!(null))),
        ("first v in [null, 5]: v > 4", Ok(json!(5))),
        ("r = last v in [null, 5]: v > 4\nr", Ok(json!(5))),
        ("r = last v in [5, null]: v > 4\nr", Ok(json!(null))),
        (
            "r = first v in [[1], [2, 3]]: v.length > 1\nr",
            Ok(json!([2, 3])),
        ),
        (
            "first x in \"ab\": true",
            Err("TypeError: \"ab\" is not a collection (line 1, column 1)"),
        ),
        (
            "q = 5\nlast x in q: true",
            Err("TypeError: q is not a collection (line 2, column 1)"),
        ),
        (
            "r = first v in {a: 1}: v",
            Err("TypeError: {\"a\":1} is not a collection (line 1, column 1)"),
        ),
        (
            "first x in missing: true",
            Err("ReferenceError: missing is not defined (line 1, column 1)"),
        ),
        (
            "last x in [1]: missing",
            Err("ReferenceError: missing is not defined (line 1, column 1)"),
        ),
    ] {
        assert!(writes_ordinal(source), "{source}");
        assert_eq!(
            outcome(source),
            expected.map_err(ToString::to_string),
            "{source}"
        );
    }
    for (written, spelled) in [
        ("q = 5\nr = first x in q: x", "q = 5\nr = the x in q: x"),
        (
            "q = \"ab\"\nr = last x in q: x",
            "q = \"ab\"\nr = the x in q: x",
        ),
        ("r = first x in missing: x", "r = the x in missing: x"),
        (
            "xs = null\nr = last x in xs: x\nr",
            "xs = null\nr = the x in xs: x\nr",
        ),
    ] {
        assert_eq!(same_run(written, spelled), outcome(spelled), "{written}");
    }
}

#[test]
fn conditions_read_binders_parameters_this_and_class_level_instances() {
    for (source, expected) in [
        (
            "xs = [1, 2, 3, 4]\nks = [1, 3]\nks.map(k -> first v in xs: v > k)",
            json!([2, 4]),
        ),
        (
            "xs = [1, 2, 3, 4]\ndef f(k):\n    m = k + 1\n    return last v in xs: v < m\nf(2)",
            json!(2),
        ),
        (
            "xs = [1, 2, 3, 4]\nall k in [1, 2]: (first v in xs: v > k) == k + 1",
            json!(true),
        ),
        (
            "xs = [1, 2, 3, 4]\nfirst v in (those w in xs: w > 1): v > 2",
            json!(3),
        ),
        (
            "xs = [1, 2, 3, 4]\nthe k in [1, 2, 3]: (last v in xs: v < k) == 1",
            json!(2),
        ),
        (
            "class Box(limit):\n    this.limit = limit\n    def pick(xs) => first x in xs: x > this.limit\nb = Box(3)\n[b.pick([1, 5, 9]), b.pick([2])]",
            json!([5, null]),
        ),
        (
            "class Box(limit):\n    self.limit = limit\n    def pick(xs) => last x in xs: x > self.limit\nb = Box(3)\nb.pick([1, 5, 9, 2])",
            json!(9),
        ),
        (
            "class Box\n$Box.big = first v in $Box.items: v > $Box.min\nb = Box(items=[1, 5, 9], min=4)\nb.min = 6\nb.big",
            json!(9),
        ),
        ("x = 7\nr = first x in [1, 2]: x > 1\n[r, x]", json!([2, 7])),
        (
            "xs = [1, 2]\nfirst x in xs: exactly 1 y in xs: y > x",
            json!(1),
        ),
        ("xs = [1, 2]\nlast x in xs: none y in xs: y > x", json!(2)),
        ("xs = [1, 2]\nfirst x in xs: the y in xs: y > x", json!(1)),
        (
            "class Van\nclass Parcel\nsmall = Van(room=2)\nbig = Van(room=9)\nParcel(size=5)\nParcel.map(p -> first v in Van: v.room >= p.size)[0] == big",
            json!(true),
        ),
    ] {
        described(source, &expected);
    }
    assert_eq!(
        failure("r = first x in [1]: x\nx"),
        "ReferenceError: x is not defined (line 2, column 1)"
    );
    assert_eq!(
        same_run(
            "xs = [1]\nf = v -> v > x\nr = first x in xs: f(x)\nr",
            "xs = [1]\nf = v -> v > x\nr = any x in xs: f(x)\nr"
        ),
        Err("ReferenceError: x is not defined (line 3, column 1)".to_string())
    );
    for (callback, message) in [
        (
            "class Order\nOrder(total=30)\ndef f(limit) => Order.find(o -> o.total > limit)\nf(10)",
            "ReferenceError: limit is not defined (line 4, column 1)",
        ),
        (
            "class Van\nclass Parcel\nVan(room=2)\nParcel(size=1)\nParcel.map(p -> Van.find(v -> v.room >= p.size))",
            "ReferenceError: p is not defined (line 5, column 1)",
        ),
        (
            "class Book\nclass Shelf:\n    def newest() => Book.findLast(b -> b.shelf == this)\ntop = Shelf()\nBook(shelf=top)\ntop.newest()",
            "ReferenceError: this is not defined (line 6, column 1)",
        ),
    ] {
        assert_eq!(failure(callback), message, "{callback}");
    }
    assert_eq!(
        evaluate("class C\nxs = [1, 5]\na = C(k=2)\n$C.p = xs.find(v -> v > $C.k)\na.p"),
        json!(5)
    );
}

#[test]
fn class_level_rules_bind_the_binder_and_check_everything_else() {
    for (rule, expected) in [
        (
            "$C.p = first x in C: x.k == missing",
            Err("ReferenceError: missing is not defined"),
        ),
        (
            "$C.p = last x in missing: x",
            Err("ReferenceError: missing is not defined"),
        ),
        ("$C.p = first x in C: x.p", Ok(serde_json::Value::Null)),
    ] {
        for population in ["", "C(k=1)\n"] {
            let written = format!("class C\n{population}{rule}");
            let described = written
                .replace("first x", "the x")
                .replace("last x", "the x");
            assert!(writes_ordinal(&written), "{written}");
            let line = 2 + population.lines().count();
            let result = outcome(&written);
            assert_eq!(result, outcome(&described), "{written}");
            assert_eq!(
                result,
                expected
                    .clone()
                    .map_err(|message| format!("{message} (line {line}, column 1)")),
                "{written}"
            );
        }
    }
    assert_eq!(
        same_run(
            "class C\nxs = [1]\n$C.p = last v in xs: v > $C.p",
            "class C\nxs = [1]\n$C.p = the v in xs: v > $C.p"
        ),
        Err("TypeError: Circular Dependency (line 3, column 1)".to_string())
    );
    for (program, expected) in [
        (
            "class S\na = S(size=2)\n$S.next = first o in S: o.size > $S.size\nb = S(size=5)\nc = S(size=3)\n[a.next == b, b.next, c.next == b]",
            json!([true, null, true]),
        ),
        (
            "class S\na = S(size=2)\n$S.prior = last o in S: o.size < $S.size\nb = S(size=5)\nc = S(size=3)\n[a.prior, b.prior == c, c.prior == a]",
            json!([null, true, true]),
        ),
    ] {
        described(program, &expected);
    }
}

#[test]
fn first_and_last_descriptions_stay_live_and_depend_on_what_the_walk_reads() {
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(
            &mut runtime,
            "xs = [1, 5, 7]\nk = 2\nr = first v in xs: v > k\nr"
        ),
        Ok(json!(5))
    );
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("r")),
        sorted(&["k", "xs"])
    );
    for (probe, expected) in [
        ("k = 5\nr", json!(7)),
        ("xs.push(6)\nr", json!(7)),
        ("k = 0\nr", json!(1)),
        ("xs = null\nr", json!(null)),
        ("xs = [4, 0]\nr", json!(4)),
        ("(why r)[0].rule", json!("r = (first v in xs:v>k)")),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(
            &mut runtime,
            "class C\na = C(n=1)\nb = C(n=5)\nc = C(n=7)\nearly = first x in C: x.n > 4\nlate = last x in C: x.n > 4\n[early == b, late == c]"
        ),
        Ok(json!([true, true]))
    );
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("early")),
        sorted(&["$C", "a.n", "b.n"])
    );
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("late")),
        sorted(&["$C", "c.n"])
    );
    for (probe, expected) in [
        ("(why late)[0].rule", json!("late = (last x in C:x.n>4)")),
        ("(why late).map(s => s.node)", json!(["late", "$C", "c.n"])),
        ("(affects b.n).map(s => s.node)", json!(["early"])),
        ("c.n = 0\nlate == b", json!(true)),
        ("a.n = 9\nearly == a", json!(true)),
        ("d = C(n=8)\n(last x in C: x.n > 4) == d", json!(true)),
        ("[early.n, late.n]", json!([9, 8])),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("late")),
        sorted(&["$C", "d.n"])
    );
}

#[test]
fn failed_statements_roll_back_and_suppose_value_and_value_assignment_keep_their_meaning() {
    let initial = r#"
def check(value):
    if value < 0:
        throw "NEGATIVE"
    return value > 5
xs = [1]
big = first x in xs: check(x)
class Item(qty):
    this.qty = qty
item = Item(2)
large = last i in Item: check(i.qty)
assert(big, null)
assert(large, null)
"#;
    let mut actual = Runtime::new();
    checked(&mut actual, initial);
    let mut control = Runtime::new();
    checked(&mut control, initial);
    for (source, thrown) in [
        ("xs = [1, -1]", "NEGATIVE"),
        ("item.qty = -1", "NEGATIVE"),
        ("other = Item(-3)", "NEGATIVE"),
        ("xs.push(-9)", "NEGATIVE"),
        ("mid = Item(9)\nthrow \"ROLLBACK\"", "ROLLBACK"),
    ] {
        let error = actual.run(source).unwrap_err();
        assert_eq!(
            error.thrown_value(),
            Some(&Value::String(thrown.to_string())),
            "{source}"
        );
        runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    }
    let error = actual.run("broken = first x in missing: x").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    let error = actual.run("broken = last x in 5: x").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "5 is not a collection");
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    checked(
        &mut actual,
        "mid = Item(9)\nassert(large, mid)\nmid.qty = 4\nassert(large, null)\nxs.push(7)\nassert(big, 7)",
    );
    for (source, expected) in [
        (
            "class Seat\na = Seat(taken=false)\nfree = first s in Seat: !s.taken\ntry: a.taken = true; assert: free, null; throw 1 catch: assert: error, 1\n[free == a, a.taken]",
            json!([true, false]),
        ),
        (
            "class Part\nPart(bad=false)\nbad = last q in Part: q.bad\nlater = suppose: Part(bad=true); bad != null\n[later, bad, Part.length]",
            json!([true, null, 1]),
        ),
        (
            "xs = [1, 2]\nr = suppose: xs.push(9); last x in xs: x > 1\n[r, last x in xs: x > 1]",
            json!([9, 2]),
        ),
        (
            "limit = 5\nxs = [1, 6]\nr = first x in xs: x > limit.value\nlimit = 0\nkept = r\nlimit = 9\n[kept, r]",
            json!([6, 6]),
        ),
        (
            "xs = [1, 6]\ncap = 5\nr = last x in xs.value: x > cap\nxs.push(9)\nkept = r.value\ncap = 0\n[kept, r]",
            json!([6, 9]),
        ),
        (
            "xs = [1, 5]\nr := last v in xs: v > 0\nxs.push(9)\ns = last v in xs: v > 0\n[r, s]",
            json!([5, 9]),
        ),
        ("xs = [1, 5]\nr = first v in xs: v > 4\nr.value", json!(5)),
    ] {
        let mut runtime = Runtime::new();
        assert!(writes_ordinal(source), "{source}");
        assert_eq!(checked(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn first_and_last_descriptions_over_selections_are_reasoning_observers() {
    let mut runtime = Runtime::new();
    let _: Result<serde_json::Value, String> = outcome_in(
        &mut runtime,
        "a = 1\nb = a + 2\nc = b * 2\nfound = first s in why c: s.holds == 3\nplain = last v in [a, b]: v > 0",
    );
    for (probe, expected) in [
        ("(affects a).map(s => s.node)", json!(["b", "plain", "c"])),
        ("(why found).length", json!(0)),
        ("(why plain).map(s => s.node)", json!(["plain", "a", "b"])),
        (
            "(why plain)[0].rule",
            json!("plain = (last v in [a,b]:v>0)"),
        ),
        ("[found.node, plain]", json!(["b", 3])),
        ("d = -5\nb = a + d\n[found, plain]", json!([null, 1])),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
}

#[test]
fn first_and_last_descriptions_stand_wherever_quantifiers_stand() {
    for (source, expected) in [
        (
            "xs = [1, 5, 2, 7]\nif first v in xs: v > 4:\n    y = 1\nelse:\n    y = 2\ny",
            json!(1),
        ),
        (
            "xs = [1, 5, 2, 7]\nif last v in xs: v > 4\n    y = 1\nelse\n    y = 2\ny",
            json!(1),
        ),
        (
            "if first v in [0, 5]: v < 1:\n    y = 1\nelse:\n    y = 2\ny",
            json!(2),
        ),
        (
            "xs = [1, 5, 2, 7]\nif false:\n    y = 0\nelse if first v in xs: v > 6:\n    y = 3\ny",
            json!(3),
        ),
        (
            "xs = [1, 2]\nif false:\n    r = 1\nelse last v in xs: v > 1:\n    r = 4\nr",
            json!(4),
        ),
        (
            "xs = [1, 5, 2, 7]\nn = 0\nwhile first v in xs: v > n:\n    n = n + 3\nn",
            json!(9),
        ),
        (
            "def f():\n    return last v in [1, 2]: v > 0\nf()",
            json!(2),
        ),
        ("assert: first v in [1, 2]: v > 1, 2", json!(null)),
        ("f = n -> n * 2\nf(first v in [1, 5]: v > 4)", json!(10)),
        (
            "xs = [1, 5, 2, 7]\n[first v in xs: v > 4, last v in xs: v > 4]",
            json!([5, 7]),
        ),
        (
            "xs = [1, 5, 2, 7]\no = {a: first v in xs: v > 4, b: 2}\no.a",
            json!(5),
        ),
        (
            "xs = [1, 5, 2, 7]\nys = [10, 20, 30, 40, 50, 60, 70, 80]\nys[first v in xs: v > 4]",
            json!(60),
        ),
        (
            "xs = [1, 5, 2, 7]\nc = true\nc ? first v in xs: v > 4 : 0",
            json!(5),
        ),
        (
            "xs = [1, 5, 2, 7]\nf = k -> first v in xs: v > k\n[f(1), f(5), f(7)]",
            json!([5, 7, null]),
        ),
        (
            "xs = [1, 5, 2, 7]\nf = lambda k: last v in xs: v < k\n[f(3), f(6), f(1)]",
            json!([2, 2, null]),
        ),
        (
            "xs = [1, 5, 2, 7]\ndef f(k) => first v in xs: v >= k\n[f(2), f(6), f(8)]",
            json!([5, 7, null]),
        ),
        (
            "class C\na = C(k=3)\nb = C(k=6)\nxs = [1, 5, 2, 7]\n$C.p = first v in xs: v > $C.k\n[a.p, b.p]",
            json!([5, 7]),
        ),
        (
            "grid = [[1], [2, 3]]\n[all v in (first row in grid: row.length > 1): v > 1, (last row in grid: row.length > 0)[0]]",
            json!([true, 2]),
        ),
        (
            "xs = [1, 5, 2, 7]\nexactly 1 x in xs: first w in xs: w > x",
            json!(false),
        ),
        ("xs = [1, 5]\n`${(first x in xs: x > 1)}`", json!("5")),
        ("xs = [1, 5]\nf\"{(last x in xs: x > 0)}\"", json!("5")),
        ("xs = [1, 5, 2, 7]\nfirst v in xs: v > 9 ?? 0", json!(null)),
        (
            "xs = [1, 5]\nx = true\ny = false\nx and first v in xs: v > 0 and y",
            json!(null),
        ),
        (
            "class Customer\nCustomer(vip=false, name=\"a\")\nCustomer(vip=true, name=\"b\")\n(first c in Customer: c.vip).name",
            json!("b"),
        ),
        (
            "xs = [1, 5, 2, 7]\n[first v in xs: v > k for k in [0, 5, 7]]",
            json!([1, 7, null]),
        ),
        (
            "xs = [{ok: true, n: 1}, {ok: false, n: 5}, {ok: true, n: 7}]\n(first x in xs.filter(.ok): x.n > 1).n",
            json!(7),
        ),
    ] {
        described(source, &expected);
    }
}

#[test]
fn transitive_paths_give_first_and_last_descriptions_their_chain() {
    let chain = "class Employee\nceo = Employee(name=\"Mia\", level=5, remote=false)\nvp = Employee(name=\"Raj\", level=4, remote=true, manager=ceo)\nlead = Employee(name=\"Ida\", level=2, remote=true, manager=vp)\ndev = Employee(name=\"Tom\", level=1, remote=false, manager=lead)\n";
    for (probe, expected) in [
        ("(first m in dev.manager+: m.level >= 4).name", json!("Raj")),
        ("(last m in dev.manager+: m.remote).name", json!("Raj")),
        ("(first m in dev.manager*: !m.remote).name", json!("Tom")),
        ("(last m in dev.manager*: !m.remote).name", json!("Mia")),
        ("first m in dev.manager+: m.level > 9", json!(null)),
    ] {
        let source = format!("{chain}{probe}");
        described(&source, &expected);
    }
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(
            &mut runtime,
            &format!("{chain}approver = first m in dev.manager+: m.level >= 4\napprover.name")
        ),
        Ok(json!("Raj"))
    );
    assert_eq!(
        outcome_in(&mut runtime, "vp.level = 3\napprover.name"),
        Ok(json!("Mia"))
    );
}

#[test]
fn the_accepted_readings_of_the_words_stay() {
    let probe = "seen = first q in [7]: q > 0\n";
    for (source, expected) in [
        (
            "xs = [1, 2]\nfirst = 5\nv = 2\nfirst v in xs",
            Ok(json!(true)),
        ),
        (
            "xs = [1, 2]\nr = first v in xs",
            Err("ReferenceError: first is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = last v in xs",
            Err("ReferenceError: last is not defined (line 2, column 1)"),
        ),
        (
            "first = 5\nr = first x: x\nr",
            Err("ReferenceError: Missing definition (line 2, column 11)"),
        ),
        (
            "r = first x in xs if x > 1: x",
            Err("ReferenceError: first is not defined (line 1, column 1)"),
        ),
        ("first = 5\nlast = 6\nfirst + last", Ok(json!(11))),
        ("def first(n) => n + 1\nfirst(2)", Ok(json!(3))),
        ("o = {first: 1, last: 2}\no.first + o.last", Ok(json!(3))),
        ("class C\nc = C(first=1)\nc.first", Ok(json!(1))),
        (
            "xs = [1, 5, 2, 7]\n[xs.first(v -> v > 4), xs.last(v -> v > 4)]",
            Ok(json!([5, 7])),
        ),
        ("xs = [3, 4]\n[xs.first(), xs.last()]", Ok(json!([3, 4]))),
        (
            "class C\nC(n=1)\nC(n=2)\nns = []\nfor first in C:\n    ns.push(first.n)\nns",
            Ok(json!([1, 2])),
        ),
        ("First = 4\nLast = 5\nFirst + Last", Ok(json!(9))),
        ("x = 1\nx = 2\nx@first", Ok(json!(1))),
        (
            "class Human\n$Human is first\nh = Human()\nh.first",
            Ok(json!(true)),
        ),
        (
            "n = 0\nrepeat 3 as first:\n    n = n + first\nn",
            Ok(json!(3)),
        ),
        ("xs = [1, 2]\nall first in xs: first > 0", Ok(json!(true))),
        ("xs = [1, 2]\nany last in xs: last > 1", Ok(json!(true))),
        (
            "first x in lambda: x",
            Err("ReferenceError: first is not defined (line 1, column 1)"),
        ),
        (
            "first = 1\nxs = [1, 5, 2, 7]\nexactly first x in xs: x > 6",
            Ok(json!(true)),
        ),
        (
            "a = {last: 2}\nxs = [1, 5, 2, 7]\nat least a.last x in xs: x > 4",
            Ok(json!(true)),
        ),
        (
            "first = \"T\"\nxs = [1, 5]\n`${first x in xs: x > 1}`",
            Ok(json!("T")),
        ),
        (
            "xs = [1, 5]\n\"{{first x in xs: x}}\"",
            Ok(json!("{{first x in xs: x}}")),
        ),
        (
            "xs = [1, 5]\n\"{{(last x in xs: x > 1)}}\"",
            Ok(json!("{{(last x in xs: x > 1)}}")),
        ),
        (
            "xs = [1, 5]\nFirst v in xs: v > 4",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 12)"),
        ),
    ] {
        assert!(!writes_ordinal(source), "{source}");
        let expected = expected.map_err(ToString::to_string);
        assert_eq!(outcome(source), expected, "{source}");
        let reaching = format!("{probe}{source}");
        let parsed = !matches!(&expected, Err(message) if message.starts_with("SyntaxError"));
        assert_eq!(ordinal_nodes(&reaching), usize::from(parsed), "{reaching}");
        let shifted_expected = expected.clone().map_err(|message| shifted(&message));
        assert_eq!(outcome(&reaching), shifted_expected, "{reaching}");
    }
    let alone = "class Foo\nfirst x in all Foo: c";
    assert!(!writes_ordinal(alone));
    assert_eq!(
        outcome(alone),
        Err("ReferenceError: first is not defined (line 2, column 1)".to_string())
    );
    assert_eq!(expression("first x in xs: x"), name("first"));
    assert_eq!(expression("last x in xs: x"), name("last"));
    let program = "class Foo\nxs = [1]\nr = last v in xs: v > 0\nfirst x in all Foo: c";
    assert_eq!(ordinal_nodes(program), 2);
    assert_eq!(evaluate(program), json!(null));
}

#[test]
fn malformed_descriptions_report_where_the_parser_stops() {
    for (source, expected) in [
        (
            "ok = first v in xs:",
            "SyntaxError: Unexpected end of input (line 1, column 20)",
        ),
        (
            "ok = first v in xs:\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "r = (last v in xs: )\n",
            "SyntaxError: Unexpected ')' (line 1, column 20)",
        ),
        (
            "r = first v in xs: v > 1 )\n",
            "SyntaxError: Unexpected ')' (line 1, column 26)",
        ),
        (
            "first a, b in xs: a < b",
            "SyntaxError: Unexpected ',' (line 1, column 10)",
        ),
        (
            "first v in xs, w in ys: v",
            "SyntaxError: Unexpected ',' (line 1, column 16)",
        ),
        (
            "xs = [1, 5, 2, 7]\nr = first v in xs: v > 1, 2",
            "SyntaxError: Unexpected ',' (line 2, column 27)",
        ),
        (
            "xs = [1]\nr = first v in xs: v > 0\ny = )\n",
            "SyntaxError: Unexpected ')' (line 3, column 5)",
        ),
        (
            "xs = [1]\nr = first v in xs: v >",
            "SyntaxError: Unexpected end of input (line 2, column 23)",
        ),
        (
            "xs = [1]\nr = first v in xs: v >\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "xs = [1]\nr = first v in xs\ny = )\n",
            "SyntaxError: Unexpected ')' (line 3, column 5)",
        ),
        (
            "xs = [1, 5]\ndef g(a, b) => a + b\nr = first v in xs: v > 1\ny = g(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 4, column 8)",
        ),
    ] {
        assert_eq!(syntax_error(source), expected, "{source}");
    }
    assert_eq!(
        failure("xs = [1, 5]\n(first v in xs: v > 4) = 3"),
        "SyntaxError: Cannot assign to (first v in xs:v>4) (line 2, column 1)"
    );
    assert_eq!(
        evaluate("xs = [1, 5]\ndef g(a, b) => [a, b]\nr = the v in xs: v > 1\ny = g(1; 2)\nr"),
        json!(5)
    );
}

#[test]
fn long_lists_and_deep_nesting_stay_fast_and_bounded() {
    let started = Instant::now();
    let values: Vec<String> = (0..20_000).map(|value| value.to_string()).collect();
    let source = format!(
        "xs = [{}]\n[first v in xs: v > 3, last v in xs: v < 19996, first v in xs: v > 99999]",
        values.join(", ")
    );
    assert_eq!(evaluate(&source), json!([4, 19995, null]));
    let mut nested = "true".to_string();
    for _ in 0..20 {
        nested = format!("(first x in [1]: {nested})");
    }
    assert_eq!(evaluate(&format!("r = {nested}\nr")), json!(1));
    for _ in 0..50 {
        nested = format!("(last x in [1]: {nested})");
    }
    assert!(Runtime::new().run(&format!("r = {nested}\nr")).is_err());
    assert!(
        started.elapsed() < Duration::from_secs(60),
        "{:?}",
        started.elapsed()
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-first-and-last-descriptions-{label}-{}.nuc",
            std::process::id()
        ));
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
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
fn files_graphs_and_repl_sessions_read_first_and_last_descriptions() {
    let file = SourceFile::new("file");
    for (program, spelled, expected) in [
        (
            "xs = [1, 5, 9]\nhit = first x in xs: x > 4\nxs = [1, 7]\nhit",
            "xs = [1, 5, 9]\nhit = xs.find(x -> x > 4)\nxs = [1, 7]\nhit",
            "7.0\n",
        ),
        (
            "class Order\na = Order(late=false)\nlate = last o in Order: o.late\nb = Order(late=true)\nlate == b",
            "class Order\na = Order(late=false)\nlate = Order.findLast(o -> o.late)\nb = Order(late=true)\nlate == b",
            "true\n",
        ),
    ] {
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--json", "--graph"][..],
        ] {
            let written = file.run(program, options);
            let accepted = file.run(spelled, options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, accepted.stdout, "{options:?}");
        }
        assert_eq!(
            String::from_utf8(file.run(program, &["--json"]).stdout).unwrap(),
            expected
        );
    }
    let graph = String::from_utf8(
        file.run(
            "class Order\na = Order(late=false)\nlate = last o in Order: o.late\nb = Order(late=true)\nlate == b",
            &["--graph"],
        )
        .stdout,
    )
    .unwrap();
    assert!(
        graph.contains("  late [variable]\n    reads    $Order, b.late\n"),
        "{graph}"
    );
    let failed = file.run("ok = first v in [1]:\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "SyntaxError: Unexpected end of line (line 2, column 1)\n"
    );
    let session = "xs = [1, 2, 3]\nhit = last x in xs: x > 1\nhit\nxs.push(9)\nhit\nif first x in xs: x > 5\n    state = \"found\"\n\nstate\nif false\n    state = \"never\"\nelse last x in xs: x > 8\n    state = \"else\"\n\nstate\nif exactly 1 y in [1]: first x in xs: x > 8\n    state = \"counted\"\n\nstate\nfirst x in xs: )\nhit\n.exit\n";
    let accepted_session = "xs = [1, 2, 3]\nhit = xs.findLast(x -> x > 1)\nhit\nxs.push(9)\nhit\nif xs.find(x -> x > 5)\n    state = \"found\"\n\nstate\nif false\n    state = \"never\"\nelse xs.findLast(x -> x > 8)\n    state = \"else\"\n\nstate\nif exactly 1 y in [1]: xs.find(x -> x > 8)\n    state = \"counted\"\n\nstate\nxs.find(x -> )\nhit\n.exit\n";
    let counting =
        "first = 0\nxs = [1, 2]\nif exactly first x in xs: x > 5\n    r = 1\n\nr\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[1.0,2.0,3.0]\n3.0\n3.0\n4.0\n9.0\n\"found\"\n\"found\"\n\"else\"\n\"else\"\n\"counted\"\n\"counted\"\n9.0\n"
            } else {
                "1,2,3\n3\n3\n4\n9\nfound\nfound\nelse\nelse\ncounted\ncounted\n9\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Unexpected ')' (line 1, column 16)\n",
                "{options:?}"
            );
            let counted = repl(&counting.replace('\n', newline), options);
            assert!(counted.stderr.is_empty(), "{options:?} {counted:?}");
            let counted = String::from_utf8(counted.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "0.0\n[1.0,2.0]\n1.0\n1.0\n"
            } else {
                "0\n1,2\n1\n1\n"
            };
            assert!(counted.ends_with(expected), "{options:?} {counted}");
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.232.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut paths = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-232-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(writes_ordinal(&record.code), "{}", record.id);
        paths += usize::from(record.code.contains(".manager+:"));
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        run_checked(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        );
    }
    assert_eq!(paths, 2);
}

#[test]
fn the_specification_cases_run_statement_by_statement_as_one_program() {
    let spec = common::cases(include_str!("../nucleoid.spec.md"));
    for title in SPEC_TITLES {
        let case = spec.iter().find(|case| case.title == title).unwrap();
        let mut runtime = Runtime::new();
        let mut last = Value::Undefined;
        let mut statements = 0;
        for line in case
            .source
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        {
            last = runtime
                .run(line)
                .unwrap_or_else(|error| panic!("{title}: {line}: {error}"));
            statements += 1;
        }
        assert!(statements >= 8, "{title}");
        assert!(runtime.take_assertions().is_empty(), "{title}");
        assert_eq!(
            runtime.assertions_run(),
            common::assertions::protected_assertions(&tree(&case.source)).len(),
            "{title}"
        );
        let whole = run_checked(
            case,
            common::assertions::protected_assertions(&tree(&case.source)).len(),
        );
        if case.expected.is_some() {
            assert_eq!(json_of(&runtime, &last), whole, "{title}");
        }
    }
}

#[test]
fn parse_program_and_parse_expression_read_the_same_nodes() {
    let program = parse_program("r = first x in [1]: x").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: expression("(first x in [1]: x)"),
        }]
    );
    let both = parse_program("r = first x in xs: x\ns = last x in xs: x").unwrap();
    assert_eq!(both.positions, [Position::new(1, 1), Position::new(2, 1)]);
    assert_eq!(
        both.statements[1],
        Stmt::Assign {
            target: name("s"),
            value: expression("(last x in xs: x)"),
        }
    );
    assert_eq!(
        expression("[first x in xs: x, last y in ys: y]"),
        Expr::List(vec![
            expression("(first x in xs: x)"),
            expression("(last y in ys: y)"),
        ])
    );
    assert_eq!(
        expression("(first x in xs: x && true)"),
        expression("(first x in xs: (x && true))")
    );
    assert_eq!(
        expression("(last x in xs: x) )"),
        expression("(last x in xs: x)")
    );
}

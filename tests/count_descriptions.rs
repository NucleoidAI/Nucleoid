mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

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
    "Nucleoid counts the list items that meet a condition and counts equal items apart",
    "Nucleoid reads a function parameter in place in count descriptions",
    "Nucleoid applies count descriptions in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str =
    "Nucleoid counts the instances that meet a condition with a count description";
const FEATURES_TITLE: &str =
    "Count descriptions tell how many players of every team are fit or hurt";
const EXAMPLES_TITLE: &str = "Count descriptions tally the votes of every candidate";

struct Counterpart {
    title: &'static str,
    spelling: &'static str,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        spelling: "ages = [8, 70, 35, 8]\nsenior = 65\ndiscounted = ages.count(a -> a < 12 || a >= senior)\nassert: discounted, 3\nages.push(66)\nassert: discounted, 4\nsenior = 75\nassert: discounted, 2\nages = []\nassert: discounted, 0\nages = [5, 40, 5]\ndiscounted",
    },
    Counterpart {
        title: SPEC_TITLES[1],
        spelling: "class Order\nOrder(total=30)\nb = Order(total=80)\ndef over limit => (those o in Order: o.total > limit).length\ndef under limit => (those o in Order: o.total < limit).length\nassert: [over(50), under(50), over(90)], [1, 1, 0]\nOrder(total=60)\nb.total = 40\nassert: [over(50), under(50)], [1, 2]",
    },
    Counterpart {
        title: SPEC_TITLES[2],
        spelling: "class Project\nclass Task\nweb = Project()\napp = Project()\na = Task(project=web, done=false)\n$Project.open = Task.count(t -> t.project == $Project && !t.done)\nb = Task(project=web, done=false)\nc = Task(project=app, done=true)\nassert: [web.open, app.open], [2, 0]\ntry: a.done = true; assert: web.open, 1; throw 1 catch: assert: error, 1\nassert: web.open, 2\nc.done = false\nb.project = app\nassert: [web.open, app.open], [1, 2]\nweb.open",
    },
    Counterpart {
        title: REFERENCE_TITLE,
        spelling: "class Room\nRoom(beds=2, guests=2)\nloft = Room(beds=3, guests=1)\nfull = Room.count(r -> r.guests >= r.beds)\nassert: full, 1\nRoom(beds=1, guests=1)\nloft.guests = 3\nassert: full, 3\nloft.beds = 4\nfull",
    },
    Counterpart {
        title: FEATURES_TITLE,
        spelling: "class Player\nclass Team:\n    def fit() => (those p in Player: p.team == this && !p.hurt).length\n    def hurt() => (those p in Player: p.team == this && p.hurt).length\nred = Team()\nblue = Team()\nPlayer(team=red, hurt=false)\nbo = Player(team=red, hurt=true)\nassert: [red.fit(), red.hurt(), blue.fit()], [1, 1, 0]\nbo.hurt = false\nPlayer(team=blue, hurt=true)\n[red.fit(), red.hurt(), blue.hurt()]",
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        spelling: "class Candidate\nclass Ballot\nana = Candidate()\nbo = Candidate()\nBallot(pick=ana)\nBallot(pick=bo)\nlate = Ballot(pick=ana)\ntally = [(those b in Ballot: b.pick == c).length for c in Candidate]\nassert: tally, [2, 1]\nlate.pick = bo\nassert: tally, [1, 2]\nCandidate()\ntally",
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
            "features",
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
        .chain([REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE])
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

fn count_nodes(source: &str) -> usize {
    parse(source).map_or(0, |statements| {
        format!("{statements:?}")
            .matches("quantifier: Count")
            .count()
    })
}

fn writes_count(source: &str) -> bool {
    count_nodes(source) > 0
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

fn counted(binder: &str, collection: Expr, condition: Expr) -> Expr {
    Expr::Quantified {
        quantifier: Quantifier::Count,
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
    let serialized = runtime
        .serialize_json(value)
        .unwrap_or_else(|error| panic!("{value:?} serializes: {error}"));
    integral(
        serde_json::from_str(&serialized)
            .unwrap_or_else(|error| panic!("{serialized} is JSON: {error}")),
    )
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
            title: "count description".to_string(),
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
    assert!(writes_count(source), "{source}");
    assert_eq!(evaluate(source), *expected, "{source}");
}

fn same_run(written: &str, spelled: &str) -> Result<serde_json::Value, String> {
    assert!(writes_count(written), "{written}");
    assert!(!writes_count(spelled), "{spelled}");
    let result = outcome(written);
    assert_eq!(result, outcome(spelled), "{written}");
    result
}

fn steps(source: &str) -> u64 {
    let succeeds = |limit: u64| {
        let mut runtime = Runtime::new();
        runtime.set_step_limit(NonZeroU64::new(limit));
        runtime.run(source).is_ok()
    };
    let (mut failing, mut passing) = (0, 100_000);
    assert!(succeeds(passing), "{source} runs within {passing} steps");
    while passing - failing > 1 {
        let middle = failing + (passing - failing) / 2;
        if succeeds(middle) {
            passing = middle;
        } else {
            failing = middle;
        }
    }
    passing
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

fn shown(members: &[Option<i64>]) -> String {
    let items: Vec<String> = members
        .iter()
        .map(|member| member.map_or_else(|| "null".to_string(), |value| value.to_string()))
        .collect();
    format!("[{}]", items.join(", "))
}

fn tallied(members: &[Option<i64>], test: Test) -> (serde_json::Value, serde_json::Value) {
    let holding = members
        .iter()
        .filter(|&&member| test.holds_member(member))
        .count();
    let stored = if members.iter().any(Option::is_none) {
        serde_json::Value::Null
    } else {
        json!(holding)
    };
    (json!(holding), stored)
}

fn shifted(message: &str) -> String {
    let Some((before, rest)) = message.split_once("(line ") else {
        return message.to_string();
    };
    let (line, after) = rest
        .split_once(',')
        .unwrap_or_else(|| panic!("{message} names a column"));
    let line: usize = line
        .parse()
        .unwrap_or_else(|error| panic!("{message} names a line: {error}"));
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

    fn small(&mut self, bound: u64) -> i64 {
        i64::try_from(self.below(bound)).unwrap_or_else(|error| panic!("{bound}: {error}"))
    }

    fn values(&mut self, longest: u64, largest: u64) -> Vec<i64> {
        let length = self.below(longest + 1);
        (0..length).map(|_| self.small(largest + 1)).collect()
    }
}

#[derive(Clone, Copy, Debug)]
enum Test {
    Above(i64),
    Equal(i64),
    Even,
    Other(i64),
    Between(i64, i64),
}

impl Test {
    fn pick(generator: &mut Generator) -> Self {
        let bound = generator.small(5);
        match generator.below(5) {
            0 => Test::Above(bound),
            1 => Test::Equal(bound),
            2 => Test::Even,
            3 => Test::Other(bound),
            _ => Test::Between(bound, bound + generator.small(3)),
        }
    }

    fn source(self, binder: &str) -> String {
        match self {
            Test::Above(bound) => format!("{binder} > {bound}"),
            Test::Equal(bound) => format!("{binder} == {bound}"),
            Test::Even => format!("{binder} % 2 == 0"),
            Test::Other(bound) => format!("{binder} != {bound}"),
            Test::Between(low, high) => format!("{binder} >= {low} && {binder} <= {high}"),
        }
    }

    fn holds(self, value: i64) -> bool {
        match self {
            Test::Above(bound) => value > bound,
            Test::Equal(bound) => value == bound,
            Test::Even => value % 2 == 0,
            Test::Other(bound) => value != bound,
            Test::Between(low, high) => (low..=high).contains(&value),
        }
    }

    fn holds_member(self, member: Option<i64>) -> bool {
        match member {
            Some(value) => self.holds(value),
            None => match self {
                Test::Above(bound) => 0 > bound,
                Test::Equal(_) => false,
                Test::Even | Test::Other(_) => true,
                Test::Between(low, high) => (low..=high).contains(&0),
            },
        }
    }
}

#[test]
fn only_the_new_cases_write_count_descriptions_and_they_run_every_assertion() {
    let documents = documents();
    let mut written = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_count(&case.source), new, "{}", case.title);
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
        assert!(!writes_count(counterpart.spelling), "{}", counterpart.title);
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
fn the_new_cases_stand_after_the_indexed_repeat_loops_and_before_list_repetition() {
    let [(_, spec), (_, reference), (_, features), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid carries a row and an offset across the passes of an indexed repeat loop in a function",
            "Nucleoid repeats the items of a list a live number of times with repeat",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid builds linked steps with an indexed repeat loop and keeps the last index",
            "Nucleoid tiles a grid across and down with repeat",
        ),
        (
            &features,
            &[FEATURES_TITLE][..],
            "An indexed repeat loop pairs every player with each one listed before",
            "Repeat keeps a training plan live across its weeks",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "An indexed repeat loop pairs each closing bracket with its opening one",
            "Repeat keeps the turn order of every round live",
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
        .split_once("### Count descriptions\n\n```\n")
        .expect("the language reference documents count descriptions");
    let (example, _) = section.split_once("```").expect("the example block closes");
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case
        .source
        .trim()
        .split_once("\n\n")
        .expect("the case has a title line");
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected
            .as_deref()
            .map(|expected| format!("`{expected}`")),
        section
            .split_once("; it returns ")
            .and_then(|(_, rest)| rest.split_once(".\n"))
            .map(|(returned, _)| returned.to_string())
    );
    for line in [
        "[NUC 235](nuc-0235.md)",
        "count name in collection: condition   the number of members that meet the condition (NUC 235)",
        "[count descriptions](../nucleoid.spec.md#count-descriptions)",
        "| A `count` description over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let position = |text: &str, needle: &str| {
        text.find(needle)
            .unwrap_or_else(|| panic!("{needle:?} is in its document"))
    };
    let ordinal = position(&reference, "\n### First and last descriptions\n");
    let count = position(&reference, "\n### Count descriptions\n");
    let hypotheticals = position(&reference, "\n### Hypotheticals\n");
    assert!(ordinal < count && count < hypotheticals);
    let last = position(&reference, "\nlast name in collection: condition ");
    let tally = position(&reference, "\ncount name in collection: condition ");
    let grouped = position(&reference, "\n(all name in collection: condition) ");
    assert!(last < tally && tally < grouped);
    assert!(include_str!("../FEATURES.md").contains("[NUC 235](docs/nuc-0235.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 235](nuc-0235.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let ordinal = position(&specification, "\n## First and last descriptions\n");
    let paths = position(&specification, "\n## Transitive property paths\n");
    let (before, contract) = specification
        .split_once("\n## Count descriptions\n")
        .expect("the specification states count descriptions");
    assert!(ordinal < before.len() && before.len() < paths);
    let (contract, _) = contract
        .split_once("\n## ")
        .expect("a section follows the contract");
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/count_descriptions.rs`"));
    assert!(contract.contains("[NUC 235](docs/nuc-0235.md)"));
    assert!(!contract.contains("```"));
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    assert!(
        grammar.contains(
            "countDescription\n    ::= 'count' name IN clauseExpression COLON expression"
        )
    );
    assert!(grammar.contains("| countDescription"));
    assert!(grammar.contains("'{{(count x in xs: x)}}' (NUC 235)"));
}

#[test]
fn a_description_builds_one_quantified_node_that_renders_grouped() {
    assert_eq!(Quantifier::Count.as_str(), "count");
    let expected = counted(
        "v",
        name("xs"),
        binary(BinaryOp::Greater, name("v"), number(4.0)),
    );
    assert_eq!(expression("(count v in xs: v > 4)"), expected);
    assert_eq!(expression("(count v in xs:v>4)"), expected);
    assert_eq!(expected.to_string(), "(count v in xs:v>4)");
    let tokens = tokenize("count x in xs").expect("the words lex");
    assert_eq!(
        Quantifier::starting(&tokens[0].token, &tokens[1].token, &tokens[2].token),
        None
    );
    for (source, canonical) in [
        ("n = count v in xs: v > 0", "n=(count v in xs:v>0)"),
        (
            "n = count o in Order: o.late && o.paid",
            "n=(count o in Order:o.late&&o.paid)",
        ),
        (
            "n = count t in Team: count w in Worker: w.team == t",
            "n=(count t in Team:(count w in Worker:w.team==t))",
        ),
        (
            "n = all t in Team: (count w in Worker: w.team == t) > 1",
            "n=(all t in Team:(count w in Worker:w.team==t)>1)",
        ),
        (
            "n = count s in why c |> stated: s.holds < 0",
            "n=(count s in c|>why|>stated:s.holds<0)",
        ),
        ("n = (count v in xs: v > 0) * 2", "n=(count v in xs:v>0)*2"),
        ("n = -(count v in xs: v)", "n=-(count v in xs:v)"),
        (
            "n = count m in e.manager+: m.level > 3",
            "n=(count m in e.manager+:m.level>3)",
        ),
        (
            "n = count v in (those w in xs: w > 1): v < 4",
            "n=(count v in (those w in xs:w>1):v<4)",
        ),
        (
            "n = count v in xs: first w in ys: w > v",
            "n=(count v in xs:(first w in ys:w>v))",
        ),
        (
            "n = count count in xs: count > 1",
            "n=(count count in xs:count>1)",
        ),
    ] {
        let statements = tree(source);
        assert!(writes_count(source), "{source}");
        assert_eq!(generate_all(&statements), canonical, "{source}");
        assert_eq!(tree(canonical), statements, "{source}");
    }
}

#[test]
fn count_descriptions_count_what_an_independent_oracle_counts() {
    let mut generator = Generator(235);
    for _ in 0..120 {
        let values = generator.values(7, 5);
        let members: Vec<Option<i64>> = values
            .iter()
            .map(|&value| (generator.below(5) > 0).then_some(value))
            .collect();
        let test = Test::pick(&mut generator);
        let condition = test.source("v");
        let setup = format!("xs = {}\n", shown(&members));
        let (value, stored) = tallied(&members, test);
        assert_eq!(
            evaluate(&format!("{setup}count v in xs: {condition}")),
            value,
            "{setup}{test:?}"
        );
        assert_eq!(
            evaluate(&format!("{setup}r = count v in xs: {condition}\nr")),
            stored,
            "{setup}{test:?}"
        );
        for spelled in [
            format!("(those v in xs: {condition}).length"),
            format!("xs.count(v -> {condition})"),
            format!("xs.filter(v -> {condition}).length"),
        ] {
            assert_eq!(
                evaluate(&format!("{setup}(count v in xs: {condition}) == {spelled}")),
                json!(true),
                "{setup}{spelled}"
            );
        }
        let population: String = values
            .iter()
            .map(|value| format!("C(n={value})\n"))
            .collect();
        let holding = values.iter().filter(|&&value| test.holds(value)).count();
        let class_condition = test.source("c.n");
        assert_eq!(
            evaluate(&format!(
                "class C\n{population}n = count c in C: {class_condition}\n[n, C.count(c -> {class_condition})]"
            )),
            json!([holding, holding]),
            "{population}{test:?}"
        );
    }
    for (source, expected) in [
        ("count v in []: true", json!(0)),
        ("class C\ncount c in C: true", json!(0)),
        ("count v in [8, 8, 8]: v == 8", json!(3)),
        ("count v in [0, \"\", null, false, 1, \"a\"]: v", json!(2)),
        ("xs = [1, 5, 2, 7]\nn = count v in xs: v > 9\nn", json!(0)),
        (
            "xs = [1, 5, 2, 7]\n[count v in xs: v > 4, typeof (count v in xs: v > 4)]",
            json!([2, "number"]),
        ),
    ] {
        described(source, &expected);
    }
}

#[test]
fn every_member_is_tested_and_an_error_on_any_member_propagates() {
    for (source, expected) in [
        (
            "xs = [5, 0]\ncount v in xs: v == 0 ? throw \"zero\" : v > 4",
            Err("zero (line 2, column 1)"),
        ),
        (
            "xs = [0, 5]\ncount v in xs: v == 0 ? throw \"zero\" : v > 4",
            Err("zero (line 2, column 1)"),
        ),
        (
            "xs = [1, 5]\ncount v in xs: v == 0 ? throw \"zero\" : v > 4",
            Ok(json!(1)),
        ),
        (
            "xs = [1, 2]\ncount v in xs: v > 1 ? missing : false",
            Err("ReferenceError: missing is not defined (line 2, column 1)"),
        ),
        (
            "xs = [[1], [2, 3], [4]]\nr = count v in xs: v.push(9) > 2\n[r, xs]",
            Ok(json!([1, [[1], [2, 3], [4]]])),
        ),
        (
            "class C\na = C(n=1)\nb = C(n=1)\ncount c in C: c.n == 1",
            Ok(json!(2)),
        ),
    ] {
        assert!(writes_count(source), "{source}");
        assert_eq!(
            outcome(source),
            expected.map_err(ToString::to_string),
            "{source}"
        );
    }
    for (written, spelled) in [
        ("count x in [1, 2, 3]: true", "all x in [1, 2, 3]: true"),
        ("count x in [1, 2, 3]: false", "all x in [1, 2, 3]: true"),
        ("count x in [1, 2, 3]: x == 1", "all x in [1, 2, 3]: x > 0"),
        ("count x in []: true", "all x in []: true"),
        (
            "class C\nC()\nC()\ncount c in C: true",
            "class C\nC()\nC()\nall c in C: true",
        ),
    ] {
        assert_eq!(steps(written), steps(spelled), "{written}");
    }
    let values: Vec<String> = (0..2_000).map(|value| value.to_string()).collect();
    let long = format!("xs = [{}]\n", values.join(", "));
    assert_eq!(
        steps(&format!("{long}count x in xs: x == 1")),
        steps(&format!("{long}all x in xs: x >= 0"))
    );
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(3));
    let error = runtime
        .run("count v in [1, 2, 3, 4, 5]: v > 0")
        .expect_err("five tests take more than three steps");
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(
        error.to_string(),
        "TypeError: Step limit exceeded (line 1, column 1)"
    );
}

#[test]
fn collections_follow_the_plural_description_rules_for_null_and_other_values() {
    for (source, expected) in [
        ("xs = null\nr = count v in xs: v > 9\nr", Ok(json!(null))),
        ("r = count v in undefined: v\nr", Ok(json!(null))),
        (
            "xs = null\nr = (count v in xs: v > 9) ?? 0\nr",
            Ok(json!(0)),
        ),
        ("r = count v in []: true\nr", Ok(json!(0))),
        ("class C\nr = count c in C: true\nr", Ok(json!(0))),
        ("r = count v in [null, 5]: v > 4\nr", Ok(json!(null))),
        ("count v in [null, 5]: v > 4", Ok(json!(1))),
        ("r = count v in [5, null]: v > 4\nr", Ok(json!(null))),
        (
            "r = count v in [[1], [2, 3]]: v.length > 1\nr",
            Ok(json!(1)),
        ),
        (
            "count x in \"ab\": true",
            Err("TypeError: \"ab\" is not a collection (line 1, column 1)"),
        ),
        (
            "q = 5\ncount x in q: true",
            Err("TypeError: q is not a collection (line 2, column 1)"),
        ),
        (
            "r = count v in {a: 1}: v",
            Err("TypeError: {\"a\":1} is not a collection (line 1, column 1)"),
        ),
        (
            "count x in missing: true",
            Err("ReferenceError: missing is not defined (line 1, column 1)"),
        ),
        (
            "count x in [1]: missing",
            Err("ReferenceError: missing is not defined (line 1, column 1)"),
        ),
    ] {
        assert!(writes_count(source), "{source}");
        assert_eq!(
            outcome(source),
            expected.map_err(ToString::to_string),
            "{source}"
        );
    }
    for (written, spelled, expected) in [
        (
            "q = 5\nr = count x in q: x",
            "q = 5\nr = those x in q: x",
            Err("TypeError: q is not a collection (line 2, column 1)"),
        ),
        (
            "q = \"ab\"\nr = count x in q: x",
            "q = \"ab\"\nr = those x in q: x",
            Err("TypeError: q is not a collection (line 2, column 1)"),
        ),
        (
            "r = count x in missing: x",
            "r = those x in missing: x",
            Err("ReferenceError: missing is not defined (line 1, column 1)"),
        ),
        (
            "xs = null\nr = count x in xs: x\nr",
            "xs = null\nr = those x in xs: x\nr",
            Ok(json!(null)),
        ),
        (
            "xs = null\ncount x in xs: x",
            "xs = null\nthose x in xs: x",
            Ok(json!(null)),
        ),
    ] {
        assert_eq!(
            same_run(written, spelled),
            expected.map_err(ToString::to_string),
            "{written}"
        );
    }
}

#[test]
fn conditions_read_binders_parameters_this_and_class_level_instances() {
    for (source, expected) in [
        (
            "xs = [1, 2, 3, 4]\nks = [1, 3]\nks.map(k -> count v in xs: v > k)",
            json!([3, 1]),
        ),
        (
            "xs = [1, 2, 3, 4]\ndef f(k):\n    m = k + 1\n    return count v in xs: v < m\nf(2)",
            json!(2),
        ),
        (
            "xs = [1, 2, 3, 4]\nall k in [1, 2]: (count v in xs: v > k) == 4 - k",
            json!(true),
        ),
        (
            "xs = [1, 2, 3, 4]\ncount v in (those w in xs: w > 1): v > 2",
            json!(2),
        ),
        (
            "xs = [1, 2, 3, 4]\nthe k in [1, 2, 3]: (count v in xs: v < k) == 1",
            json!(2),
        ),
        (
            "class Box(limit):\n    this.limit = limit\n    def big(xs) => count x in xs: x > this.limit\nb = Box(3)\n[b.big([1, 5, 9]), b.big([2])]",
            json!([2, 0]),
        ),
        (
            "class Box(limit):\n    self.limit = limit\n    def big(xs) => count x in xs: x > self.limit\nb = Box(3)\nb.big([1, 5, 9, 2])",
            json!(2),
        ),
        (
            "class Box\n$Box.big = count v in $Box.items: v > $Box.min\nb = Box(items=[1, 5, 9], min=4)\nb.min = 6\nb.big",
            json!(1),
        ),
        ("x = 7\nr = count x in [1, 2]: x > 1\n[r, x]", json!([1, 7])),
        (
            "xs = [1, 2]\ncount x in xs: exactly 1 y in xs: y > x",
            json!(1),
        ),
        ("xs = [1, 2]\ncount x in xs: none y in xs: y > x", json!(1)),
        (
            "xs = [1, 5, 2, 7]\nexactly 1 x in xs: count w in xs: w > x",
            json!(false),
        ),
        (
            "class Candidate\nclass Ballot\nana = Candidate()\nBallot(pick=ana)\nCandidate.map(c -> count b in Ballot: b.pick == c)",
            json!([1]),
        ),
    ] {
        described(source, &expected);
    }
    assert_eq!(
        failure("r = count x in [1]: x\nx"),
        "ReferenceError: x is not defined (line 2, column 1)"
    );
    assert_eq!(
        same_run(
            "xs = [1]\nf = v -> v > x\nr = count x in xs: f(x)\nr",
            "xs = [1]\nf = v -> v > x\nr = any x in xs: f(x)\nr"
        ),
        Err("ReferenceError: x is not defined (line 3, column 1)".to_string())
    );
    for (callback, message) in [
        (
            "class Order\nOrder(total=30)\ndef f(limit) => Order.count(o -> o.total > limit)\nf(10)",
            "ReferenceError: limit is not defined (line 4, column 1)",
        ),
        (
            "class Candidate\nclass Ballot\nana = Candidate()\nBallot(pick=ana)\nCandidate.map(c -> Ballot.count(b -> b.pick == c))",
            "ReferenceError: c is not defined (line 5, column 1)",
        ),
        (
            "class Player\nclass Team:\n    def hurt() => Player.count(p -> p.team == this && p.hurt)\nred = Team()\nPlayer(team=red, hurt=true)\nred.hurt()",
            "ReferenceError: this is not defined (line 6, column 1)",
        ),
    ] {
        assert_eq!(failure(callback), message, "{callback}");
    }
    assert_eq!(
        evaluate("class C\nxs = [1, 5]\na = C(k=2)\n$C.p = xs.count(v -> v > $C.k)\na.p"),
        json!(1)
    );
}

#[test]
fn class_level_rules_bind_the_binder_and_check_everything_else() {
    for (rule, expected) in [
        (
            "$C.p = count x in C: x.k == missing",
            Err("ReferenceError: missing is not defined"),
        ),
        (
            "$C.p = count x in missing: x",
            Err("ReferenceError: missing is not defined"),
        ),
        ("$C.p = count x in C: x.p", Ok(serde_json::Value::Null)),
    ] {
        for population in ["", "C(k=1)\n"] {
            let written = format!("class C\n{population}{rule}");
            let plural = written.replace("count x", "those x");
            assert!(writes_count(&written), "{written}");
            let line = 2 + population.lines().count();
            let result = outcome(&written);
            assert_eq!(result, outcome(&plural), "{written}");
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
            "class C\nxs = [1]\n$C.p = count v in xs: v > $C.p",
            "class C\nxs = [1]\n$C.p = those v in xs: v > $C.p"
        ),
        Err("TypeError: Circular Dependency (line 3, column 1)".to_string())
    );
    for (program, expected) in [
        (
            "class S\na = S(size=2)\n$S.bigger = count o in S: o.size > $S.size\nb = S(size=5)\nc = S(size=3)\n[a.bigger, b.bigger, c.bigger]",
            json!([2, 0, 1]),
        ),
        (
            "class S\na = S(size=2)\n$S.bigger = count o in S: o.size > $S.size\nb = S(size=5)\nb.size = 1\n[a.bigger, b.bigger]",
            json!([0, 1]),
        ),
    ] {
        described(program, &expected);
    }
}

#[test]
fn count_descriptions_stay_live_and_depend_on_every_member_they_test() {
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(
            &mut runtime,
            "xs = [1, 5, 7]\nk = 2\nn = count v in xs: v > k\nn"
        ),
        Ok(json!(2))
    );
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("n")),
        sorted(&["k", "xs"])
    );
    for (probe, expected) in [
        ("k = 5\nn", json!(1)),
        ("xs.push(6)\nn", json!(2)),
        ("k = 0\nn", json!(4)),
        ("xs = null\nn", json!(null)),
        ("xs = []\nn", json!(0)),
        ("xs = [4, 0]\nn", json!(1)),
        ("(why n)[0].rule", json!("n = (count v in xs:v>k)")),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(
            &mut runtime,
            "class C\na = C(n=1)\nb = C(n=5)\nc = C(n=7)\nbig = count x in C: x.n > 4\nbig"
        ),
        Ok(json!(2))
    );
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("big")),
        sorted(&["$C", "a.n", "b.n", "c.n"])
    );
    for (probe, expected) in [
        ("(why big)[0].rule", json!("big = (count x in C:x.n>4)")),
        (
            "(why big).map(s => s.node)",
            json!(["big", "$C", "a.n", "b.n", "c.n"]),
        ),
        ("(affects a.n).map(s => s.node)", json!(["big"])),
        ("a.n = 9\nbig", json!(3)),
        ("c.n = 0\nbig", json!(2)),
        ("d = C(n=8)\nbig", json!(3)),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("big")),
        sorted(&["$C", "a.n", "b.n", "c.n", "d.n"])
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
big = count x in xs: check(x)
class Item(qty):
    this.qty = qty
item = Item(2)
large = count i in Item: check(i.qty)
assert(big, 0)
assert(large, 0)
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
        let error = actual
            .run(source)
            .expect_err("the statement fails and rolls back");
        assert_eq!(
            error.thrown_value(),
            Some(&Value::String(thrown.to_string())),
            "{source}"
        );
        runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    }
    let error = actual
        .run("broken = count x in missing: x")
        .expect_err("the collection is not defined");
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    let error = actual
        .run("broken = count x in 5: x")
        .expect_err("a number is not a collection");
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "5 is not a collection");
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    checked(
        &mut actual,
        "mid = Item(9)\nassert(large, 1)\nmid.qty = 4\nassert(large, 0)\nxs.push(7)\nassert(big, 1)",
    );
    for (source, expected) in [
        (
            "class Seat\na = Seat(taken=false)\nfree = count s in Seat: !s.taken\ntry: a.taken = true; assert: free, 0; throw 1 catch: assert: error, 1\n[free, a.taken]",
            json!([1, false]),
        ),
        (
            "class Part\nPart(bad=false)\nbad = count q in Part: q.bad\nlater = suppose: Part(bad=true); bad\n[later, bad, Part.length]",
            json!([1, 0, 1]),
        ),
        (
            "xs = [1, 2]\nr = suppose: xs.push(9); count x in xs: x > 1\n[r, count x in xs: x > 1]",
            json!([2, 1]),
        ),
        (
            "limit = 5\nxs = [1, 6]\nr = count x in xs: x > limit.value\nlimit = 0\nkept = r\nlimit = 9\n[kept, r]",
            json!([1, 1]),
        ),
        (
            "xs = [1, 6]\ncap = 5\nr = count x in xs.value: x > cap\nxs.push(9)\nkept = r.value\ncap = 0\n[kept, r]",
            json!([1, 3]),
        ),
        (
            "xs = [1, 5]\nn := count v in xs: v > 0\nxs.push(9)\nm = count v in xs: v > 0\n[n, m]",
            json!([2, 3]),
        ),
        ("xs = [1, 5]\nr = count v in xs: v > 4\nr.value", json!(1)),
    ] {
        let mut runtime = Runtime::new();
        assert!(writes_count(source), "{source}");
        assert_eq!(checked(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn count_descriptions_over_selections_are_reasoning_observers() {
    let mut runtime = Runtime::new();
    let _: Result<serde_json::Value, String> = outcome_in(
        &mut runtime,
        "a = 1\nb = a + 2\nc = b * 2\nfound = count s in why c: s.holds == 3\nplain = count v in [a, b]: v > 0",
    );
    for (probe, expected) in [
        ("(affects a).map(s => s.node)", json!(["b", "plain", "c"])),
        ("(why found).length", json!(0)),
        ("(why plain).map(s => s.node)", json!(["plain", "a", "b"])),
        (
            "(why plain)[0].rule",
            json!("plain = (count v in [a,b]:v>0)"),
        ),
        ("[found, plain]", json!([1, 2])),
        ("d = -5\nb = a + d\n[found, plain]", json!([0, 1])),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
}

#[test]
fn count_descriptions_stand_wherever_quantifiers_stand() {
    for (source, expected) in [
        (
            "xs = [1, 5, 2, 7]\nif count v in xs: v > 4:\n    y = 1\nelse:\n    y = 2\ny",
            json!(1),
        ),
        (
            "xs = [1, 5, 2, 7]\nif count v in xs: v > 4\n    y = 1\nelse\n    y = 2\ny",
            json!(1),
        ),
        (
            "if count v in [0, 5]: v > 9:\n    y = 1\nelse:\n    y = 2\ny",
            json!(2),
        ),
        (
            "xs = [1, 5, 2, 7]\nif false:\n    y = 0\nelse if count v in xs: v > 6:\n    y = 3\ny",
            json!(3),
        ),
        (
            "xs = [1, 2]\nif false:\n    r = 1\nelse count v in xs: v > 1:\n    r = 4\nr",
            json!(4),
        ),
        (
            "xs = [1, 5, 2, 7]\nn = 0\nwhile count v in xs: v > n:\n    n = n + 3\nn",
            json!(9),
        ),
        (
            "def f():\n    return count v in [1, 2]: v > 0\nf()",
            json!(2),
        ),
        ("assert: count v in [1, 2]: v > 1, 1", json!(null)),
        ("f = n -> n * 2\nf(count v in [1, 5]: v > 0)", json!(4)),
        (
            "xs = [1, 5, 2, 7]\n[count v in xs: v > 4, count v in xs: v > 9]",
            json!([2, 0]),
        ),
        (
            "xs = [1, 5, 2, 7]\no = {a: count v in xs: v > 4, b: 2}\no.a",
            json!(2),
        ),
        (
            "xs = [1, 5, 2, 7]\nys = [10, 20, 30]\nys[count v in xs: v > 4]",
            json!(30),
        ),
        (
            "xs = [1, 5, 2, 7]\nc = true\nc ? count v in xs: v > 4 : 0",
            json!(2),
        ),
        (
            "xs = [1, 5, 2, 7]\nf = k -> count v in xs: v > k\n[f(1), f(5), f(7)]",
            json!([3, 1, 0]),
        ),
        (
            "xs = [1, 5, 2, 7]\nf = lambda k: count v in xs: v < k\n[f(3), f(6), f(1)]",
            json!([2, 3, 0]),
        ),
        (
            "xs = [1, 5, 2, 7]\ndef f(k) => count v in xs: v >= k\n[f(2), f(6), f(8)]",
            json!([3, 1, 0]),
        ),
        (
            "class C\na = C(k=3)\nb = C(k=6)\nxs = [1, 5, 2, 7]\n$C.p = count v in xs: v > $C.k\n[a.p, b.p]",
            json!([2, 1]),
        ),
        (
            "grid = [[1], [2, 3]]\n[count row in grid: row.length > 1, all v in grid: (count w in v: w > 0) > 0]",
            json!([1, true]),
        ),
        ("xs = [1, 5]\n`${(count x in xs: x > 1)}`", json!("1")),
        ("xs = [1, 5]\nf\"{(count x in xs: x > 0)}\"", json!("2")),
        (
            "xs = [1, 5, 2, 7]\nx = true\ny = false\nx and count v in xs: v > 0 and y",
            json!(0),
        ),
        (
            "xs = [1, 5, 2, 7]\n[count v in xs: v > k for k in [0, 5, 7]]",
            json!([4, 1, 0]),
        ),
        (
            "xs = [{ok: true, n: 1}, {ok: false, n: 5}, {ok: true, n: 7}]\ncount x in xs.filter(.ok): x.n > 1",
            json!(1),
        ),
        (
            "class Employee\nceo = Employee(level=5)\nvp = Employee(level=4, manager=ceo)\ndev = Employee(level=1, manager=vp)\ncount m in dev.manager+: m.level >= 4",
            json!(2),
        ),
    ] {
        described(source, &expected);
    }
}

#[test]
fn the_accepted_readings_of_the_word_stay() {
    let probe = "seen = count q in [7]: q > 0\n";
    for (source, expected) in [
        (
            "xs = [1, 2]\ncount = 5\nv = 2\ncount v in xs",
            Ok(json!(true)),
        ),
        (
            "xs = [1, 2]\nn = count v in xs",
            Err("ReferenceError: count is not defined (line 2, column 1)"),
        ),
        (
            "xs = [1, 2]\nn = count v in xs if v > 1: v",
            Err("ReferenceError: count is not defined (line 2, column 1)"),
        ),
        ("count = 5\ncount + 1", Ok(json!(6))),
        ("def count(n) => n + 1\ncount(2)", Ok(json!(3))),
        ("o = {count: 1}\no.count", Ok(json!(1))),
        ("class C\nc = C(count=1)\nc.count", Ok(json!(1))),
        (
            "xs = [1, 5, 2, 7]\n[xs.count(v -> v > 4), (those v in xs: v > 4).length]",
            Ok(json!([2, 2])),
        ),
        (
            "class Worker\nWorker(lead=true, hours=50)\nWorker(lead=false, hours=30)\n[Worker.count(.lead), Worker.count(w -> w.hours > 40)]",
            Ok(json!([1, 1])),
        ),
        (
            "class C\nC(n=1)\nC(n=2)\nns = []\nfor count in C:\n    ns.push(count.n)\nns",
            Ok(json!([1, 2])),
        ),
        ("Count = 4\nCount + 1", Ok(json!(5))),
        (
            "class Human\n$Human is count\nh = Human()\nh.count",
            Ok(json!(true)),
        ),
        (
            "n = 0\nrepeat 3 as count:\n    n = n + count\nn",
            Ok(json!(3)),
        ),
        ("xs = [1, 2]\nall count in xs: count > 0", Ok(json!(true))),
        (
            "count x in lambda: x",
            Err("ReferenceError: count is not defined (line 1, column 1)"),
        ),
        (
            "count = 1\nxs = [1, 5, 2, 7]\nexactly count x in xs: x > 6",
            Ok(json!(true)),
        ),
        (
            "a = {count: 2}\nxs = [1, 5, 2, 7]\nat least a.count x in xs: x > 4",
            Ok(json!(true)),
        ),
        (
            "count = \"T\"\nxs = [1, 5]\n`${count x in xs: x > 1}`",
            Ok(json!("T")),
        ),
        (
            "xs = [1, 5]\n\"{{count x in xs: x}}\"",
            Ok(json!("{{count x in xs: x}}")),
        ),
        (
            "xs = [1, 5]\n\"{{(count x in xs: x > 1)}}\"",
            Ok(json!("{{(count x in xs: x > 1)}}")),
        ),
        (
            "xs = [1, 5, 2, 7]\nCount v in xs: v > 4",
            Err("SyntaxError: Unexpected keyword 'in' (line 2, column 12)"),
        ),
        (
            "xs = [1, 5, 2, 7]\nn = count of xs",
            Err("SyntaxError: Unexpected keyword 'of' (line 2, column 14)"),
        ),
        (
            "xs = [1, 5, 2, 7]\nn = number of xs",
            Err("SyntaxError: Unexpected keyword 'of' (line 2, column 15)"),
        ),
        (
            "xs = [1, 5, 2, 7]\nn = count v in xs if v > 4",
            Err("SyntaxError: Expected ':' but found end of input (line 2, column 27)"),
        ),
        (
            "class Worker\nWorker(hours=50)\nWorker.count(.hours > 40)",
            Err("SyntaxError: Unexpected '.' (line 3, column 15)"),
        ),
        (
            "count a, b in xs: a < b",
            Err("SyntaxError: Unexpected ',' (line 1, column 10)"),
        ),
        (
            "count v in xs, w in ys: v",
            Err("SyntaxError: Unexpected ',' (line 1, column 16)"),
        ),
    ] {
        assert!(!writes_count(source), "{source}");
        let expected = expected.map_err(ToString::to_string);
        assert_eq!(outcome(source), expected, "{source}");
        let reaching = format!("{probe}{source}");
        let parsed = !matches!(&expected, Err(message) if message.starts_with("SyntaxError"));
        assert_eq!(count_nodes(&reaching), usize::from(parsed), "{reaching}");
        let shifted_expected = expected.clone().map_err(|message| shifted(&message));
        assert_eq!(outcome(&reaching), shifted_expected, "{reaching}");
    }
    let alone = "class Foo\ncount x in all Foo: c";
    assert!(!writes_count(alone));
    assert_eq!(
        outcome(alone),
        Err("ReferenceError: count is not defined (line 2, column 1)".to_string())
    );
    assert_eq!(expression("count x in xs: x"), name("count"));
    let program = "class Foo\nxs = [1]\nn = count v in xs: v > 0\ncount x in all Foo: c";
    assert_eq!(count_nodes(program), 2);
    assert_eq!(evaluate(program), json!(0));
    let ordinal = "class Foo\nxs = [1, 5]\nr = first v in xs: v > 0\ncount x in all Foo: c\nr";
    assert_eq!(count_nodes(ordinal), 0);
    assert_eq!(
        outcome(ordinal),
        Err("ReferenceError: count is not defined (line 4, column 1)".to_string())
    );
}

#[test]
fn malformed_descriptions_report_where_the_parser_stops() {
    for (source, expected) in [
        (
            "ok = count v in xs:",
            "SyntaxError: Unexpected end of input (line 1, column 20)",
        ),
        (
            "ok = count v in xs:\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "r = (count v in xs: )\n",
            "SyntaxError: Unexpected ')' (line 1, column 21)",
        ),
        (
            "r = count v in xs: v > 1 )\n",
            "SyntaxError: Unexpected ')' (line 1, column 26)",
        ),
        (
            "xs = [1, 5, 2, 7]\nr = count v in xs: v > 1, 2",
            "SyntaxError: Unexpected ',' (line 2, column 27)",
        ),
        (
            "xs = [1]\nr = count v in xs: v > 0\ny = )\n",
            "SyntaxError: Unexpected ')' (line 3, column 5)",
        ),
        (
            "xs = [1]\nr = count v in xs: v >",
            "SyntaxError: Unexpected end of input (line 2, column 23)",
        ),
        (
            "xs = [1]\nr = count v in xs: v >\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "xs = [1]\nr = count v in xs\ny = )\n",
            "SyntaxError: Unexpected ')' (line 3, column 5)",
        ),
        (
            "xs = [1, 5]\ndef g(a, b) => a + b\nr = count v in xs: v > 1\ny = g(1; 2)",
            "SyntaxError: Expected ')' but found ';' (line 4, column 8)",
        ),
        (
            "xs = [1, 5, 2, 7]\nn = [count v in xs: v > 4",
            "SyntaxError: Expected ']' but found end of input (line 2, column 26)",
        ),
        (
            "xs = [1, 5, 2, 7]\nn = (count v in xs: v > 4",
            "SyntaxError: Expected ')' but found end of input (line 2, column 26)",
        ),
        (
            "xs = [1, 5, 2, 7]\nif count v in xs: y = 1\ny",
            "SyntaxError: Expected ':' but found end of line (line 2, column 23)",
        ),
        (
            "xs = [1, 5, 2, 7]\nc = true\nif c ? count v in xs : 2\n    y = 1\ny",
            "SyntaxError: Expected ':' but found end of line (line 3, column 24)",
        ),
        (
            "xs = [1, 5, 2, 7]\nif count v in xs\n    y = 1\ny",
            "SyntaxError: Expected ':' but found identifier 'v' (line 2, column 10)",
        ),
        (
            "x = 1, 2\ny = )\nz = `count`",
            "SyntaxError: Unexpected ')' (line 2, column 5)",
        ),
        (
            "x = 1, 2\ny = )\nz = f\"account\"",
            "SyntaxError: Unexpected ')' (line 2, column 5)",
        ),
        (
            "x = 1, 2\ny = )\nz = \"count\"",
            "SyntaxError: Unexpected ',' (line 1, column 8)",
        ),
        (
            "x = 1, 2\ny = )",
            "SyntaxError: Unexpected ',' (line 1, column 8)",
        ),
        (
            "x = 1, 2,\nz = `count`",
            "SyntaxError: Unexpected ',' (line 1, column 8)",
        ),
    ] {
        assert_eq!(syntax_error(source), expected, "{source}");
    }
    for (source, expected) in [
        (
            "xs = [1, 5]\n(count v in xs: v > 4) = 3",
            "SyntaxError: Cannot assign to (count v in xs:v>4) (line 2, column 1)",
        ),
        (
            "xs = [1, 5]\ndelete (count v in xs: v)",
            "SyntaxError: Cannot delete (count v in xs:v) (line 2, column 1)",
        ),
        (
            "xs = [1, 5]\n(count v in xs: v) += 1",
            "SyntaxError: Invalid compound assignment target (line 2, column 20)",
        ),
        (
            "xs = [1, 5]\n(count v in xs: v) := 1",
            "SyntaxError: Invalid value assignment target (line 2, column 20)",
        ),
        (
            "xs = [1, 5]\n(count v in xs: v) ??= 1",
            "SyntaxError: Unexpected '=' (line 2, column 24)",
        ),
        (
            "xs = [1, 5]\n(count v in xs: v)@previous",
            "TypeError: State versions require a variable or object property (line 2, column 1)",
        ),
        (
            "xs = [1, 5]\n(count v in xs: v) |> why",
            "TypeError: Cannot explain (count v in xs:v) (line 2, column 1)",
        ),
        (
            "class P\nP(x=1)\n$P.x = count q in P: $P.x > 1",
            "TypeError: Circular Dependency (line 3, column 1)",
        ),
        (
            "xs = [1, 5, 2, 7]\nn = the count v in xs: v > 4",
            "ReferenceError: the is not defined (line 2, column 1)",
        ),
        (
            "xs = [1, 5, 2, 7]\nn = count v in count w in xs: w: v",
            "TypeError: (count w in xs:w) is not a collection (line 2, column 1)",
        ),
    ] {
        assert_eq!(failure(source), expected, "{source}");
    }
    assert_eq!(
        evaluate("xs = [1, 5]\ndef g(a, b) => [a, b]\nr = the v in xs: v > 1\ny = g(1; 2)\nr"),
        json!(5)
    );
}

#[test]
fn long_lists_and_deep_nesting_stay_bounded() {
    let values: Vec<String> = (0..20_000).map(|value| value.to_string()).collect();
    let source = format!(
        "xs = [{}]\n[count v in xs: v > 3, count v in xs: v % 2 == 0, count v in xs: v > 99999]",
        values.join(", ")
    );
    assert_eq!(evaluate(&source), json!([19_996, 10_000, 0]));
    let mut nested = "true".to_string();
    for _ in 0..20 {
        nested = format!("(count x in [1]: {nested})");
    }
    assert_eq!(evaluate(&format!("r = {nested}\nr")), json!(1));
    for _ in 0..50 {
        nested = format!("(count x in [1]: {nested})");
    }
    assert!(Runtime::new().run(&format!("r = {nested}\nr")).is_err());
    let levels = |depth: usize| {
        format!(
            "r = {}true{}\nr",
            "(count v in [1]: ".repeat(depth),
            ")".repeat(depth)
        )
    };
    assert_eq!(evaluate(&levels(30)), json!(1));
    for depth in [31, 32] {
        assert_eq!(
            syntax_error(&levels(depth)),
            "SyntaxError: Expected ')' but found identifier 'v' (line 1, column 522)"
        );
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-count-descriptions-{label}-{}.nuc",
            std::process::id()
        ));
        std::fs::write(&path, "")
            .unwrap_or_else(|error| panic!("{} is writable: {error}", path.display()));
        Self(path)
    }

    fn run(&self, source: &str, options: &[&str]) -> Output {
        std::fs::write(&self.0, source)
            .unwrap_or_else(|error| panic!("{} is writable: {error}", self.0.display()));
        Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .args(options)
            .arg(&self.0)
            .output()
            .unwrap_or_else(|error| panic!("the binary runs: {error}"))
    }
}

impl Drop for SourceFile {
    fn drop(&mut self) {
        let _: std::io::Result<()> = std::fs::remove_file(&self.0);
    }
}

fn repl(source: &str, options: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .args(options)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| panic!("the binary starts: {error}"));
    child
        .stdin
        .take()
        .expect("the session has an input")
        .write_all(source.as_bytes())
        .unwrap_or_else(|error| panic!("the session reads its input: {error}"));
    child
        .wait_with_output()
        .unwrap_or_else(|error| panic!("the session ends: {error}"))
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|error| panic!("the output is UTF-8: {error}"))
}

#[test]
fn files_and_graphs_read_count_descriptions() {
    let file = SourceFile::new("file");
    for (program, spelled, expected) in [
        (
            "xs = [1, 5, 9]\nhits = count x in xs: x > 4\nxs = [1, 7]\nhits",
            "xs = [1, 5, 9]\nhits = xs.count(x -> x > 4)\nxs = [1, 7]\nhits",
            "1.0\n",
        ),
        (
            "class Order\na = Order(late=false)\nlate = count o in Order: o.late\nb = Order(late=true)\nlate",
            "class Order\na = Order(late=false)\nlate = Order.count(o -> o.late)\nb = Order(late=true)\nlate",
            "1.0\n",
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
        assert_eq!(text(file.run(program, &["--json"]).stdout), expected);
    }
    let graph = text(
        file.run(
            "class Order\na = Order(late=false)\nlate = count o in Order: o.late\nb = Order(late=true)\nlate",
            &["--graph"],
        )
        .stdout,
    );
    assert!(
        graph.contains("  late [variable]\n    reads    $Order, a.late, b.late\n"),
        "{graph}"
    );
    let failed = file.run("ok = count v in [1]:\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        text(failed.stderr),
        "SyntaxError: Unexpected end of line (line 2, column 1)\n"
    );
}

#[test]
fn interactive_sessions_read_count_descriptions_and_buffer_their_headers() {
    let session = "xs = [1, 2, 3]\nhits = count x in xs: x > 1\nhits\nxs.push(9)\nhits\nif count x in xs: x > 5\n    state = \"found\"\n\nstate\nif false\n    state = \"never\"\nelse count x in xs: x > 8\n    state = \"else\"\n\nstate\nif exactly 1 y in [1]: count x in xs: x > 8\n    state = \"counted\"\n\nstate\ncount x in xs: )\nhits\n.exit\n";
    let accepted_session = "xs = [1, 2, 3]\nhits = xs.count(x -> x > 1)\nhits\nxs.push(9)\nhits\nif xs.count(x -> x > 5)\n    state = \"found\"\n\nstate\nif false\n    state = \"never\"\nelse xs.count(x -> x > 8)\n    state = \"else\"\n\nstate\nif exactly 1 y in [1]: xs.count(x -> x > 8)\n    state = \"counted\"\n\nstate\nxs.count(x -> )\nhits\n.exit\n";
    let names = "count = 2\nxs = [1, 5, 2, 7]\nif exactly count x in xs: x > 4\n    r = 1\n\nr\nif count > 1:\n    r = 2\n\nr\nwhile count < 3:\n    count = count + 1\n\ncount\nfor count in xs:\n    r = count\n\nr\ndef count(x):\n    return x + 1\n\ncount(2)\n.exit\n";
    let unpaired = "xs = [1, 5, 2, 7]\nif count v in xs\n    y = 1\n\ny\nc = true\nif c ? count v in xs : 2\n    z = 2\n\nz\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        let json = options.contains(&"--json");
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = text(output.stdout);
            let expected = if json {
                "[1.0,2.0,3.0]\n2.0\n2.0\n4.0\n3.0\n\"found\"\n\"found\"\n\"else\"\n\"else\"\n\"counted\"\n\"counted\"\n3.0\n"
            } else {
                "1,2,3\n2\n2\n4\n3\nfound\nfound\nelse\nelse\ncounted\ncounted\n3\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            assert_eq!(
                text(output.stderr),
                "SyntaxError: Unexpected ')' (line 1, column 16)\n",
                "{options:?}"
            );
            let named = repl(&names.replace('\n', newline), options);
            assert!(named.stderr.is_empty(), "{options:?} {named:?}");
            let named = text(named.stdout);
            let expected = if json {
                "2.0\n[1.0,5.0,2.0,7.0]\n1.0\n1.0\n2.0\n2.0\nnull\n3.0\nnull\n2.0\nnull\n3.0\n"
            } else {
                "2\n1,5,2,7\n1\n1\n2\n2\nnull\n3\nnull\n2\nnull\n3\n"
            };
            assert!(named.ends_with(expected), "{options:?} {named}");
            let unpaired = repl(&unpaired.replace('\n', newline), options);
            assert_eq!(
                text(unpaired.stderr),
                "SyntaxError: Expected ':' but found identifier 'v' (line 1, column 10)\nSyntaxError: Expected ':' but found end of line (line 1, column 24)\n",
                "{options:?}"
            );
            let expected = if json {
                "[1.0,5.0,2.0,7.0]\n1.0\n1.0\ntrue\n2.0\n2.0\n"
            } else {
                "1,5,2,7\n1\n1\ntrue\n2\n2\n"
            };
            let unpaired = text(unpaired.stdout);
            assert!(unpaired.ends_with(expected), "{options:?} {unpaired}");
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.235.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|error| panic!("{line}: {error}")))
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-235-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(writes_count(&record.code), "{}", record.id);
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
}

#[test]
fn the_specification_cases_run_statement_by_statement_as_one_program() {
    let spec = common::cases(include_str!("../nucleoid.spec.md"));
    for title in SPEC_TITLES {
        let case = spec
            .iter()
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is in the specification"));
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
        let assertions = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert_eq!(runtime.assertions_run(), assertions, "{title}");
        let whole = run_checked(case, assertions);
        if case.expected.is_some() {
            assert_eq!(json_of(&runtime, &last), whole, "{title}");
        }
    }
}

#[test]
fn parse_program_and_parse_expression_read_the_same_nodes() {
    let program = parse_program("n = count x in [1]: x").expect("the program parses");
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("n"),
            value: expression("(count x in [1]: x)"),
        }]
    );
    let both =
        parse_program("r = first x in xs: x\nn = count x in xs: x").expect("the program parses");
    assert_eq!(both.positions, [Position::new(1, 1), Position::new(2, 1)]);
    assert_eq!(
        both.statements[1],
        Stmt::Assign {
            target: name("n"),
            value: expression("(count x in xs: x)"),
        }
    );
    assert_eq!(
        expression("[count x in xs: x, count y in ys: y]"),
        Expr::List(vec![
            expression("(count x in xs: x)"),
            expression("(count y in ys: y)"),
        ])
    );
    assert_eq!(
        expression("(count x in xs: x && true)"),
        expression("(count x in xs: (x && true))")
    );
    assert_eq!(
        expression("(count x in xs: x) )"),
        expression("(count x in xs: x)")
    );
}

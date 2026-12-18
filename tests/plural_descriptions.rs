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
    BinaryOp, BinderGroup, Expr, Quantifier, Stmt, parse, parse_expression, parse_program,
};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid lists the list items that meet a condition with a plural description and keeps equal items",
    "Nucleoid reads a function parameter in place in a plural description",
    "Nucleoid applies plural descriptions in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str =
    "Nucleoid lists the instances that meet a condition with a plural description";
const README_TITLE: &str = "Plural descriptions pair every project with its late tasks";
const EXAMPLES_TITLE: &str =
    "Plural descriptions check that every desk serves its visitors in order of arrival";

struct Counterpart {
    title: &'static str,
    spelling: &'static str,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        spelling: "temps = [21, 30, 18, 30]\nhigh = 25\nalerts = temps.filter(t -> t < 20 || t > high)\nassert: alerts, [30, 18, 30]\ntemps.push(19)\nhigh = 30\nassert: alerts, [18, 19]\ntemps = null\nassert: alerts, null\ntemps = [35, 22, 35]\nalerts",
    },
    Counterpart {
        title: SPEC_TITLES[1],
        spelling: "class Order\na = Order(total=30)\nb = Order(total=80)\ndef over(limit): h = limit; return Order.filter(o -> o.total > h)\nassert: [over(50), over(20)], [[b], [a, b]]\nc = Order(total=60)\nb.total = 10\nassert: [over(50), over(20)], [[c], [a, c]]",
    },
    Counterpart {
        title: SPEC_TITLES[2],
        spelling: "class Team\nclass Worker\nred = Team()\nblue = Team()\nlimit = 40\nana = Worker(team=red, hours=45)\n$Team.over = Worker.filter(w -> w.team == $Team && w.hours > limit)\nbo = Worker(team=blue, hours=50)\nassert: [red.over, blue.over], [[ana], [bo]]\ntry: limit = 50; assert: blue.over, []; throw 1 catch: assert: error, 1\nassert: blue.over, [bo]\nana.team = blue\nassert: blue.over, [ana, bo]\nred.over",
    },
    Counterpart {
        title: REFERENCE_TITLE,
        spelling: "class Product\ntea = Product(stock=3, min=5)\njam = Product(stock=1, min=1)\nreorder = Product.filter(p -> p.stock < p.min)\nassert: reorder, [tea]\nsalt = Product(stock=9, min=7)\njam.stock = 0\nassert: reorder, [tea, jam]\nsalt.stock = 6\nreorder.length",
    },
    Counterpart {
        title: README_TITLE,
        spelling: "class Project\nclass Task\ndraft = Task(due=5)\ntests = Task(due=9)\nsite = Project(deadline=8, tasks=[draft, tests])\napp = Project(deadline=4, tasks=[draft])\n$Project.late = [{p: $Project, t} for t in .tasks if t.due > .deadline]\nlate = Project.flatMap(.late)\nassert: late, [{p: site, t: tests}, {p: app, t: draft}]\ntests.due = 7\napp.tasks.push(tests)\nassert: late, [{p: app, t: draft}, {p: app, t: tests}]\nProject(deadline=6, tasks=[tests])\nlate.length",
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        spelling: "class Desk\nclass Visitor\nfront = Desk(queue=[])\n$Desk.ok = Visitor.filter(v -> v.desk == $Desk) == .queue\nfair = Desk.every(.ok)\nassert: fair, true\nana = Visitor(desk=front)\nassert: fair, false\nfront.queue.push(ana)\nassert: fair, true\nfront.queue = [Visitor(desk=front), ana]\nfair",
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

fn plural_nodes(source: &str) -> usize {
    parse(source).map_or(0, |statements| {
        format!("{statements:?}")
            .matches("Plural { groups: [")
            .count()
    })
}

fn writes_plural(source: &str) -> bool {
    plural_nodes(source) > 0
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

fn expression(source: &str) -> Expr {
    parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn plural_parts(expression: &Expr) -> (&[BinderGroup], &Expr) {
    match expression {
        Expr::Plural { groups, condition } => (groups, condition),
        other => panic!("{other:?} is not a plural description"),
    }
}

fn group_sources(groups: &[BinderGroup]) -> Vec<(String, String)> {
    groups
        .iter()
        .map(|group| (group.binder.clone(), group.collection.to_string()))
        .collect()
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
            title: "plural description".to_string(),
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
    assert!(writes_plural(source), "{source}");
    assert_eq!(evaluate(source), *expected, "{source}");
}

fn same_run(written: &str, spelled: &str) -> Result<serde_json::Value, String> {
    assert!(writes_plural(written), "{written}");
    assert!(!writes_plural(spelled), "{spelled}");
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

fn list(values: &[i64]) -> String {
    let items: Vec<String> = values.iter().map(ToString::to_string).collect();
    format!("[{}]", items.join(", "))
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
}

#[derive(Clone, Copy, Debug)]
enum Pair {
    Below,
    Sum(i64),
    Same,
    Apart,
}

impl Pair {
    fn pick(generator: &mut Generator) -> Self {
        let bound = i64::try_from(generator.below(9)).unwrap();
        match generator.below(4) {
            0 => Pair::Below,
            1 => Pair::Sum(bound),
            2 => Pair::Same,
            _ => Pair::Apart,
        }
    }

    fn source(self) -> String {
        match self {
            Pair::Below => "x < y".to_string(),
            Pair::Sum(bound) => format!("x + y == {bound}"),
            Pair::Same => "x == y".to_string(),
            Pair::Apart => "x != y".to_string(),
        }
    }

    fn holds(self, x: i64, y: i64) -> bool {
        match self {
            Pair::Below => x < y,
            Pair::Sum(bound) => x + y == bound,
            Pair::Same => x == y,
            Pair::Apart => x != y,
        }
    }
}

#[test]
fn only_the_new_cases_write_plural_descriptions_and_they_run_every_assertion() {
    let documents = documents();
    let mut written = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_plural(&case.source), new, "{}", case.title);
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
            !writes_plural(counterpart.spelling),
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
fn the_new_cases_stand_after_nuc_201_and_before_nuc_202() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid picks properties in a class level rule and rolls back a failed statement",
            "Nucleoid reads a lambda parameter in place in a most quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid picks properties of an instance into a live record",
            "Nucleoid states that most instances meet a condition with most",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Property picks keep a public view of every user",
            "Most quantifiers stop most sensors from running over their limits",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Property picks give every robot a live position",
            "Most quantifiers find the party that holds most seats",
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
        .split_once("### Plural descriptions\n\n```\n")
        .expect("the language reference documents plural descriptions");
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
            .and_then(|(_, rest)| rest.split_once('.'))
            .map(|(returned, _)| returned.to_string())
    );
    for line in [
        "[NUC 228](nuc-0228.md)",
        "those name in collection: condition   a new list of the members that meet the condition (NUC 228)",
        "those x in xs, y in ys: condition     one record {x, y} per pair of members that meets it (NUC 228)",
        "[plural descriptions](../nucleoid.spec.md#plural-descriptions)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let distinct = reference.find("\n### All-distinct quantifiers\n").unwrap();
    let plural = reference.find("\n### Plural descriptions\n").unwrap();
    let hypotheticals = reference.find("\n### Hypotheticals\n").unwrap();
    assert!(distinct < plural && plural < hypotheticals);
    assert!(include_str!("../FEATURES.md").contains("[NUC 228](docs/nuc-0228.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 228](nuc-0228.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let distinct = specification
        .find("\n## All-distinct quantifiers\n")
        .unwrap();
    let paths = specification
        .find("\n## Transitive property paths\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Plural descriptions\n")
        .expect("the specification states plural descriptions");
    assert!(distinct < before.len() && before.len() < paths);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/plural_descriptions.rs`"));
    assert!(contract.contains("[NUC 228](docs/nuc-0228.md)"));
    assert!(!contract.contains("```"));
    let grammar = include_str!("../docs/nucleoid.ebnf");
    assert!(grammar.contains(
        "pluralDescription\n    ::= 'those' name IN clauseExpression (COMMA name IN clauseExpression)* COLON expression"
    ));
    assert!(grammar.contains("| pluralDescription"));
}

#[test]
fn a_description_builds_one_plural_node_that_renders_grouped() {
    let single = expression("(those v in xs: v > 4)");
    let (groups, condition) = plural_parts(&single);
    assert_eq!(group_sources(groups), [("v".to_string(), "xs".to_string())]);
    assert_eq!(groups[0].collection, name("xs"));
    assert_eq!(
        *condition,
        binary(BinaryOp::Greater, name("v"), number(4.0))
    );
    assert_eq!(expression("(those v in xs:v>4)"), single);
    assert_eq!(single.to_string(), "(those v in xs:v>4)");
    let paired = expression("(those x in xs, y in ys: x < y)");
    let (groups, condition) = plural_parts(&paired);
    assert_eq!(
        group_sources(groups),
        [
            ("x".to_string(), "xs".to_string()),
            ("y".to_string(), "ys".to_string())
        ]
    );
    assert_eq!(*condition, binary(BinaryOp::Less, name("x"), name("y")));
    assert_eq!(paired.to_string(), "(those x in xs,y in ys:x<y)");
    let repeated = expression("(those x in [1, 2], x in [3, 4]: x > 3)");
    assert_eq!(
        group_sources(plural_parts(&repeated).0),
        [
            ("x".to_string(), "[1,2]".to_string()),
            ("x".to_string(), "[3,4]".to_string())
        ]
    );
    for (source, canonical) in [
        ("r = those v in xs: v > 0", "r=(those v in xs:v>0)"),
        (
            "r = those o in Order: o.late && o.paid",
            "r=(those o in Order:o.late&&o.paid)",
        ),
        (
            "r = those x in xs, y in ys: x < y",
            "r=(those x in xs,y in ys:x<y)",
        ),
        (
            "r = those t in Team, w in t.members: w.hours > t.limit",
            "r=(those t in Team,w in t.members:w.hours>t.limit)",
        ),
        (
            "r = those v in f(a, b), w in ws: v",
            "r=(those v in f(a,b),w in ws:v)",
        ),
        (
            "r = those t in Team: those w in Worker: w.team == t",
            "r=(those t in Team:(those w in Worker:w.team==t))",
        ),
        (
            "r = all t in Team: (those w in Worker: w.team == t).length > 1",
            "r=(all t in Team:(those w in Worker:w.team==t).length>1)",
        ),
        (
            "r = those s in why c |> stated: s.holds < 0",
            "r=(those s in c|>why|>stated:s.holds<0)",
        ),
        (
            "r = (those v in xs: v > 0) ?? []",
            "r=((those v in xs:v>0)??[])",
        ),
        (
            "r = (those c in C: c.id == 7).length",
            "r=(those c in C:c.id==7).length",
        ),
        ("r = !(those v in xs: v)", "r=!(those v in xs:v)"),
        (
            "r = those x in [1, 2], x in [3, 4]: x > 3",
            "r=(those x in [1,2],x in [3,4]:x>3)",
        ),
    ] {
        let statements = tree(source);
        assert!(writes_plural(source), "{source}");
        assert_eq!(generate_all(&statements), canonical, "{source}");
        assert_eq!(tree(canonical), statements, "{source}");
    }
    for window in ["those x in xs", "those those in xs", "those Order in xs"] {
        let tokens = tokenize(window).unwrap();
        assert_eq!(
            Quantifier::starting(&tokens[0].token, &tokens[1].token, &tokens[2].token),
            None,
            "{window}"
        );
    }
}

#[test]
fn a_description_lists_what_an_independent_filter_lists() {
    let mut generator = Generator(228);
    for _ in 0..80 {
        let values = generator.values(6, 5);
        let test = Test::pick(&mut generator);
        let condition = test.source("v");
        let expected: Vec<i64> = values
            .iter()
            .copied()
            .filter(|&value| test.holds(value))
            .collect();
        let setup = format!("xs = {}\n", list(&values));
        assert_eq!(
            evaluate(&format!("{setup}those v in xs: {condition}")),
            json!(expected),
            "{setup}{test:?}"
        );
        assert_eq!(
            evaluate(&format!("{setup}r = those v in xs: {condition}\nr")),
            json!(expected),
            "{setup}{test:?}"
        );
        assert_eq!(
            evaluate(&format!(
                "{setup}(those v in xs: {condition}) == xs.filter(v -> {condition})"
            )),
            json!(true),
            "{setup}{test:?}"
        );
        let population: String = values
            .iter()
            .map(|value| format!("C(n={value})\n"))
            .collect();
        assert_eq!(
            evaluate(&format!(
                "class C\n{population}(those c in C: {}).map(c -> c.n)",
                test.source("c.n")
            )),
            json!(expected),
            "{population}{test:?}"
        );
    }
}

#[test]
fn several_groups_list_one_record_per_tuple_in_nested_order() {
    let mut generator = Generator(2280);
    for _ in 0..60 {
        let xs = generator.values(4, 4);
        let ys = generator.values(4, 4);
        let pair = Pair::pick(&mut generator);
        let condition = pair.source();
        let mut expected = Vec::new();
        for &x in &xs {
            for &y in &ys {
                if pair.holds(x, y) {
                    expected.push(json!({"x": x, "y": y}));
                }
            }
        }
        let setup = format!("xs = {}\nys = {}\n", list(&xs), list(&ys));
        assert_eq!(
            evaluate(&format!("{setup}those x in xs, y in ys: {condition}")),
            json!(expected),
            "{setup}{condition}"
        );
        let witnessed = !expected.is_empty();
        assert_eq!(
            evaluate(&format!(
                "{setup}[(those x in xs, y in ys: {condition}).length > 0, any x in xs, y in ys: {condition}]"
            )),
            json!([witnessed, witnessed]),
            "{setup}{condition}"
        );
        let zs = generator.values(3, 8);
        let mut triples = Vec::new();
        for &x in &xs {
            for &y in &ys {
                for &z in &zs {
                    if x + y == z {
                        triples.push(json!({"x": x, "y": y, "z": z}));
                    }
                }
            }
        }
        assert_eq!(
            evaluate(&format!(
                "{setup}zs = {}\nr = those x in xs, y in ys, z in zs: x + y == z\nr",
                list(&zs)
            )),
            json!(triples),
            "{setup}{zs:?}"
        );
        let threshold = i64::try_from(generator.below(5)).unwrap();
        let rows: Vec<Option<Vec<i64>>> = (0..generator.below(4))
            .map(|_| (generator.below(5) > 0).then(|| generator.values(3, 6)))
            .collect();
        let rendered: Vec<String> = rows
            .iter()
            .map(|row| row.as_deref().map_or("null".to_string(), list))
            .collect();
        let mut nested = Vec::new();
        for row in rows.iter().flatten() {
            for &value in row {
                if value > threshold {
                    nested.push(json!({"row": row, "v": value}));
                }
            }
        }
        assert_eq!(
            evaluate(&format!(
                "rows = [{}]\nthose row in rows, v in row: v > {threshold}",
                rendered.join(", ")
            )),
            json!(nested),
            "{rendered:?}"
        );
    }
    assert_eq!(
        evaluate("those x in [2, 1], y in [\"a\", \"b\"]: true"),
        json!([
            {"x": 2, "y": "a"},
            {"x": 2, "y": "b"},
            {"x": 1, "y": "a"},
            {"x": 1, "y": "b"}
        ])
    );
}

#[test]
fn records_are_new_plain_objects_named_after_their_binders() {
    for (source, expected) in [
        (
            "r = those y in [1], x in [2]: true\nseen = []\nfor key, value of r[0]:\n    seen.push(key)\nseen",
            json!(["y", "x"]),
        ),
        (
            "r = those x in [1, 2], y in [3], x in [4]: true\nseen = []\nfor key, value of r[0]:\n    seen.push(key + \"=\" + value)\nseen",
            json!(["x=4", "y=3"]),
        ),
        (
            "those x in [1, 2], x in [3, 4]: x > 3",
            json!([{"x": 4}, {"x": 4}]),
        ),
        (
            "r = those x in [1, 2], y in [1, 2]: x < y\nr[0].x + r[0].y",
            json!(3),
        ),
        (
            "(those x in [1], y in [2]: true) == (those x in [1], y in [2]: true)",
            json!(false),
        ),
        (
            "xs = [1, 5]\n(those v in xs: true) == (those v in xs: true)",
            json!(true),
        ),
        (
            "xs = [1, 2, 3]\nout = []\nfor p in those a in xs, b in xs: a < b:\n    out.push(p)\n[out, (those a in xs, b in xs: a < b).map(p -> p.a * 10 + p.b)]",
            json!([[], [12, 13, 23]]),
        ),
        (
            "class C\na = C(n=1)\nb = C(n=2)\n[(those c in C: c.n == 2)[0] == b, (those c in C, d in C: c.n < d.n)[0].d == b]",
            json!([true, true]),
        ),
        (
            "rows = [[1], [2, 3]]\nr = those row in rows: row.length > 1\n[r[0] == rows[1], r]",
            json!([true, [[2, 3]]]),
        ),
        ("those v in [1, 1, 2]: v == 1", json!([1, 1])),
        ("those v in [null, 1, null]: v == null", json!([null, null])),
    ] {
        described(source, &expected);
    }
}

#[test]
fn collections_follow_the_quantifier_rules_for_null_and_other_values() {
    for (source, expected) in [
        ("xs = null\nr = those v in xs: v > 9\nr", Ok(json!(null))),
        ("r = those v in undefined: v\nr", Ok(json!(null))),
        (
            "xs = null\nr = (those v in xs: v > 9) ?? []\nr",
            Ok(json!([])),
        ),
        ("those x in null, y in [1]: true", Ok(json!(null))),
        (
            "r = those x in undefined, y in [1]: true\nr",
            Ok(json!(null)),
        ),
        ("those x in [1, 2], y in undefined: true", Ok(json!([]))),
        (
            "class T\nt1 = T(ms=[1, 2])\nt2 = T(ms=null)\nt3 = T()\n(those t in T, m in t.ms: m > 1).map(r -> r.m)",
            Ok(json!([2])),
        ),
        ("r = those v in [null, 1]: v\nr", Ok(json!(null))),
        ("those v in [null, 1]: v", Ok(json!([1]))),
        (
            "those x in \"ab\": true",
            Err("TypeError: \"ab\" is not a collection (line 1, column 1)"),
        ),
        (
            "q = 5\nthose x in q: true",
            Err("TypeError: q is not a collection (line 2, column 1)"),
        ),
        (
            "class T\nt1 = T(ms=[1, 2])\nt2 = T(ms=3)\nr = those t in T, m in t.ms: m > 1",
            Err("TypeError: t.ms is not a collection (line 4, column 1)"),
        ),
        (
            "those x in missing: true",
            Err("ReferenceError: missing is not defined (line 1, column 1)"),
        ),
        (
            "those x in [1]: missing",
            Err("ReferenceError: missing is not defined (line 1, column 1)"),
        ),
        (
            "xs = [1, 2]\nr = those x in xs, y in missing: true",
            Err("ReferenceError: missing is not defined (line 2, column 1)"),
        ),
    ] {
        assert!(writes_plural(source), "{source}");
        assert_eq!(
            outcome(source),
            expected.map_err(ToString::to_string),
            "{source}"
        );
    }
    for (written, spelled) in [
        ("q = 5\nr = those x in q: x", "q = 5\nr = any x in q: x"),
        (
            "q = \"ab\"\nr = those x in [1], y in q: x",
            "q = \"ab\"\nr = any x in [1], y in q: x",
        ),
        ("r = those x in missing: x", "r = any x in missing: x"),
    ] {
        assert!(same_run(written, spelled).is_err(), "{written}");
    }
}

#[test]
fn binding_a_member_spends_one_step_at_every_level() {
    for (written, spelled) in [
        ("those x in [1, 2, 3]: true", "all x in [1, 2, 3]: true"),
        ("those x in [1, 2, 3]: false", "all x in [1, 2, 3]: true"),
        (
            "those x in [1, 2], y in [3, 4]: true",
            "any x in [1, 2], y in [3, 4]: false",
        ),
        (
            "those x in [1, 2], y in null: true",
            "any x in [1, 2], y in null: true",
        ),
        (
            "those x in [1, 2], y in [3], z in [4, 5]: x < z",
            "any x in [1, 2], y in [3], z in [4, 5]: false",
        ),
    ] {
        assert_eq!(steps(written), steps(spelled), "{written}");
    }
}

#[test]
fn conditions_read_binders_parameters_this_and_class_level_instances() {
    for (source, expected) in [
        (
            "xs = [1, 2, 3, 4]\nks = [1, 3]\nks.map(k -> (those v in xs: v > k).length)",
            json!([3, 1]),
        ),
        (
            "xs = [1, 2, 3, 4]\ndef f(k):\n    m = k + 1\n    return those v in xs: v > m\nf(1)",
            json!([3, 4]),
        ),
        (
            "xs = [1, 2, 3, 4]\nall k in [1, 2]: (those v in xs: v > k).length >= 2",
            json!(true),
        ),
        (
            "xs = [1, 2, 3, 4]\nthose v in (those w in xs: w > 1): v < 4",
            json!([2, 3]),
        ),
        (
            "xs = [1, 2, 3, 4]\nthe k in [1, 2, 3]: (those v in xs: v > k).length == 2",
            json!(2),
        ),
        (
            "class Box(limit):\n    this.limit = limit\n    def picks(xs) => those x in xs: x > this.limit\nb = Box(3)\n[b.picks([1, 5, 9]), b.picks([2])]",
            json!([[5, 9], []]),
        ),
        (
            "class Box\n$Box.big = those v in $Box.items: v > $Box.min\nb = Box(items=[1, 5, 9], min=4)\nb.min = 6\nb.big",
            json!([9]),
        ),
        (
            "groups = [[1, 2], [5]]\ngroups.map(g -> those v in g: v > g.length)",
            json!([[], [5]]),
        ),
        (
            "x = 7\nr = those x in [1, 2]: x > 1\n[r, x]",
            json!([[2], 7]),
        ),
        (
            "xs = [1, 2, 3]\nys = [2]\nr = those x in xs: x in ys\nr",
            json!([2]),
        ),
        (
            "xs = [1, 2, 3]\nys = [2]\nr = those x in xs: x not in ys\nr",
            json!([1, 3]),
        ),
        (
            "A = [[1], [2, 0]]\nthose a in A: (those b in a: b > 1).length",
            json!([[2, 0]]),
        ),
        (
            "xs = [1, 2]\nthose x in xs: exactly 1 y in xs: y > x",
            json!([1]),
        ),
        (
            "xs = [1, 2]\nthose x in xs: none y in xs: y > x",
            json!([2]),
        ),
        ("xs = [1, 2]\nthose x in xs: the y in xs: y > x", json!([1])),
        (
            "xs = [1, 2, 3]\nr = those x in xs, y in xs: x + y == 4\nr.map(p -> p.x)",
            json!([1, 2, 3]),
        ),
        (
            "rows = [[1, 5], [7]]\nk = 2\nr = those row in rows, v in row: v > k * row.length\nr.map(p -> p.v)",
            json!([5, 7]),
        ),
    ] {
        described(source, &expected);
    }
    assert_eq!(
        failure("r = those x in [1]: x\nx"),
        "ReferenceError: x is not defined (line 2, column 1)"
    );
    assert_eq!(
        same_run(
            "xs = [1]\nf = v -> v > x\nr = those x in xs: f(x)\nr",
            "xs = [1]\nf = v -> v > x\nr = any x in xs: f(x)\nr"
        ),
        Err("ReferenceError: x is not defined (line 3, column 1)".to_string())
    );
}

#[test]
fn class_level_rules_bind_the_binders_and_check_everything_else() {
    for (rule, expected) in [
        (
            "$C.p = those x in C: x.k == missing",
            Err("ReferenceError: missing is not defined"),
        ),
        (
            "$C.p = those x in missing: x",
            Err("ReferenceError: missing is not defined"),
        ),
        (
            "$C.p = those x in C, y in x.ks: y == missing",
            Err("ReferenceError: missing is not defined"),
        ),
        ("$C.p = those x in C: x.p", Ok(serde_json::Value::Null)),
    ] {
        for population in ["", "C(k=1)\n"] {
            let written = format!("class C\n{population}{rule}");
            let any = written.replace("those x", "any x");
            assert!(writes_plural(&written), "{written}");
            let line = 2 + population.lines().count();
            let result = outcome(&written);
            assert_eq!(result, outcome(&any), "{written}");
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
            "class C\n$C.a = those x in [1]: $C.b\n$C.b = $C.a",
            "class C\n$C.a = all x in [1]: $C.b\n$C.b = $C.a"
        ),
        Err("TypeError: Circular Dependency (line 3, column 1)".to_string())
    );
    for (program, expected) in [
        (
            "class S\na = S(size=2)\nb = S(size=5)\nif (those o in S: o.size > $S.size).length == 1:\n    $S.second = true\n[a.second, b.second]",
            json!([true, null]),
        ),
        (
            "class S\na = S(size=2)\n$S.above = those o in S: o.size > $S.size\nb = S(size=5)\nc = S(size=3)\n[a.above.length, b.above.length, c.above[0] == b]",
            json!([2, 0, true]),
        ),
        (
            "class Team\n$Team.overloaded = those m in $Team.members: m.tasks > $Team.limit\nops = Team(limit=3, members=[{name: \"Ida\", tasks: 5}, {name: \"Raj\", tasks: 2}])\nops.limit = 1\nops.overloaded.map(m -> m.name)",
            json!(["Ida", "Raj"]),
        ),
    ] {
        described(program, &expected);
    }
}

#[test]
fn plural_descriptions_stay_live_and_depend_on_what_they_read() {
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(
            &mut runtime,
            "xs = [1, 5]\nk = 2\nr = those v in xs: v > k\nr"
        ),
        Ok(json!([5]))
    );
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("r")),
        sorted(&["k", "xs"])
    );
    assert_eq!(
        outcome_in(&mut runtime, "k = 0\nxs.push(3)\nr"),
        Ok(json!([1, 5, 3]))
    );
    assert_eq!(outcome_in(&mut runtime, "xs = null\nr"), Ok(json!(null)));
    assert_eq!(outcome_in(&mut runtime, "xs = [4, 0]\nr"), Ok(json!([4])));
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(
            &mut runtime,
            "class Order\na = Order(late=false)\nlate = those o in Order: o.late\nb = Order(late=true)\nlate[0] == b"
        ),
        Ok(json!(true))
    );
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("late")),
        sorted(&["$Order", "a.late", "b.late"])
    );
    for (probe, expected) in [
        (
            "(why late)[0].rule",
            json!("late = (those o in Order:o.late)"),
        ),
        (
            "(why late).map(s => s.node)",
            json!(["late", "$Order", "a.late", "b.late"]),
        ),
        ("(affects a.late).map(s => s.node)", json!(["late"])),
        ("a.late = true\nlate.length", json!(2)),
        ("Order(late=true)\nlate.length", json!(3)),
        ("b.late = false\nlate[0] == a", json!(true)),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(
            &mut runtime,
            "class T\nt1 = T(ms=[1, 2])\nt2 = T()\nr = those t in T, m in t.ms: m > 1\nr.length"
        ),
        Ok(json!(1))
    );
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("r")),
        sorted(&["$T", "t1.ms", "t2.ms"])
    );
    for (probe, expected) in [
        ("t2.ms = [5]\nr.length", json!(2)),
        ("t1.ms.push(7)\nr.length", json!(3)),
        ("T(ms=[9])\nr.map(p -> p.m)", json!([2, 7, 5, 9])),
        ("(why r)[0].rule", json!("r = (those t in T,m in t.ms:m>1)")),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
}

#[test]
fn failed_statements_roll_back_and_suppose_and_value_keep_their_meaning() {
    let initial = r#"
def check(value):
    if value < 0:
        throw "NEGATIVE"
    return value > 5
xs = [1]
big = those x in xs: check(x)
class Item(qty):
    this.qty = qty
item = Item(2)
large = those i in Item: check(i.qty)
pairs = those i in Item, x in xs: check(i.qty + x)
assert(big, [])
assert(large, [])
assert(pairs, [])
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
    let error = actual.run("broken = those x in missing: x").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    let error = actual
        .run("broken = those x in [1], y in 5: x")
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "5 is not a collection");
    runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    checked(
        &mut actual,
        "mid = Item(9)\nassert(large, [mid])\nassert(pairs.length, 1)\nmid.qty = 4\nassert(large, [])\nassert(pairs, [])\nxs.push(7)\nassert(big, [7])\nassert(pairs.length, 2)",
    );
    for (source, expected) in [
        (
            "class Seat\na = Seat(taken=false)\nfree = those s in Seat: !s.taken\ntry: a.taken = true; assert: free, []; throw 1 catch: assert: error, 1\n[free.length, a.taken]",
            json!([1, false]),
        ),
        (
            "class Part\nPart(bad=false)\nbad = those q in Part: q.bad\nlater = suppose: Part(bad=true); bad.length\n[later, bad, Part.length]",
            json!([1, [], 1]),
        ),
        (
            "xs = [1, 2]\nr = suppose: xs.push(9); those x in xs: x > 1\n[r, those x in xs: x > 1]",
            json!([[2, 9], [2]]),
        ),
        (
            "limit = 5\nxs = [1, 6]\nr = those x in xs: x > limit.value\nlimit = 0\nkept = r\nlimit = 9\n[kept, r]",
            json!([[6], [6]]),
        ),
        (
            "xs = [1, 6]\ncap = 5\nr = those x in xs.value: x > cap\nxs.push(9)\nkept = r.value\ncap = 7\n[kept, r]",
            json!([[6], [9]]),
        ),
        (
            "xs = [1, 6]\nys = [2]\nr = those x in xs, y in ys.value: x > y\nys.push(5)\nkept = r.value\nxs.push(9)\n[kept.length, r.length]",
            json!([1, 4]),
        ),
    ] {
        let mut runtime = Runtime::new();
        assert!(writes_plural(source), "{source}");
        assert_eq!(checked(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn plural_descriptions_over_selections_are_reasoning_observers() {
    let mut runtime = Runtime::new();
    let _: Result<serde_json::Value, String> = outcome_in(
        &mut runtime,
        "a = 1\nb = a + 2\nc = b * 2\nfound = those s in why c: s.holds == 3\nplain = those v in [a, b]: v > 2",
    );
    for (probe, expected) in [
        ("(affects a).map(s => s.node)", json!(["b", "plain", "c"])),
        ("(why found).length", json!(0)),
        ("(why plain).map(s => s.node)", json!(["plain", "a", "b"])),
        (
            "(why plain)[0].rule",
            json!("plain = (those v in [a,b]:v>2)"),
        ),
        ("(model |> stated).map(s => s.node)", json!(["a"])),
        ("[found.map(s => s.node), plain]", json!([["b"], [3]])),
        ("d = -5\nb = a + d\n[found, plain]", json!([[], []])),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
}

#[test]
fn plural_descriptions_stand_wherever_quantifiers_stand() {
    for (source, expected) in [
        (
            "xs = [1, 2]\nif (those v in xs: v > 5).length:\n    r = 1\nelse:\n    r = 2\nr",
            json!(2),
        ),
        (
            "xs = [1, 2]\nif those v in xs: v > 5:\n    r = \"ran\"\nr",
            json!("ran"),
        ),
        (
            "xs = [1, 2]\nif those v in xs: v > 5\n    r = 5\nr",
            json!(5),
        ),
        (
            "xs = [1, 2]\nif false:\n    r = 1\nelse if (those v in xs: v > 1).length:\n    r = 2\nr",
            json!(2),
        ),
        (
            "xs = [1, 2]\nif false:\n    r = 1\nelse those v in xs: v > 1:\n    r = 4\nr",
            json!(4),
        ),
        (
            "n = 0\nwhile (those v in [1, 2, 3]: v > n).length:\n    n += 1\nn",
            json!(3),
        ),
        (
            "class Job\nJob(name=\"a\", hours=3)\nJob(name=\"b\", hours=9)\nnames = []\nfor job in those j in Job: j.hours > 8:\n    names.push(job.name)\nnames",
            json!(["b"]),
        ),
        (
            "def f():\n    return those v in [1, 2]: v > 1\nf()",
            json!([2]),
        ),
        ("assert: those v in [1, 2]: v > 1, [2]", json!(null)),
        (
            "f = l -> l.length\nf(those v in [1, 2, 3]: v > 1)",
            json!(2),
        ),
        ("[those v in [1, 2]: v > 1, 0]", json!([[2], 0])),
        ("o = {big: those v in [1, 2]: v > 1}\no.big", json!([2])),
        ("[7, 8][(those v in [0, 1]: v > 0).length]", json!(8)),
        ("c = true\nc ? those v in [1, 2]: v > 1 : []", json!([2])),
        ("f = k -> those v in [1, 2, 3]: v > k\nf(1)", json!([2, 3])),
        (
            "f = lambda k: those v in [1, 2, 3]: v > k\nf(2)",
            json!([3]),
        ),
        (
            "def f(k) => those v in [1, 2, 3]: v > k\nf(0)",
            json!([1, 2, 3]),
        ),
        ("all x in those v in [1, 2, 3]: v > 1: x > 1", json!(true)),
        (
            "any x in [1, 2]: (those v in [1, 2, 3]: v > x).length == 1",
            json!(true),
        ),
        ("xs = [1, 5]\n`${(those x in xs: x > 1)}`", json!("5")),
        ("xs = [1, 5]\nf\"{(those x in xs: x > 1)}\"", json!("[5]")),
        (
            "xs = [1, 5, 2, 7]\nthose v in xs: v > 1 ?? 0",
            json!([5, 2, 7]),
        ),
        (
            "f = (a, b) -> [a, b, 9]\nws = [1, 2]\n(those v in f(4, 5), w in ws: v > w + 6).map(p -> p.w)",
            json!([1, 2]),
        ),
    ] {
        described(source, &expected);
    }
}

#[test]
fn the_accepted_readings_of_the_word_stay() {
    for (source, expected) in [
        (
            "xs = [1, 2]\nthose = 5\nv = 2\nthose v in xs",
            Ok(json!(true)),
        ),
        (
            "those = 5\nr = those x: x\nr",
            Err("ReferenceError: Missing definition (line 2, column 11)"),
        ),
        (
            "those = 5\nxs = [1, 2]\nr = those x in xs if x > 1: x\nr",
            Err("ReferenceError: x is not defined (line 3, column 11)"),
        ),
        (
            "r = those x in xs if x > 1: x",
            Err("ReferenceError: those is not defined (line 1, column 1)"),
        ),
        ("those = 5\nthose + 1", Ok(json!(6))),
        ("those = n -> n * 2\nthose(2)", Ok(json!(4))),
        ("x = {those: 3}\nx.those", Ok(json!(3))),
        ("Those = 4\nThose", Ok(json!(4))),
        ("xs = [1, 2]\nall those in xs: those > 0", Ok(json!(true))),
        (
            "those x in lambda: x",
            Err("ReferenceError: those is not defined (line 1, column 1)"),
        ),
        (
            "those = 0\nxs = [1, 2]\nexactly those x in xs: x > 5",
            Ok(json!(true)),
        ),
        (
            "those x in all Foo: c",
            Err("ReferenceError: those is not defined (line 1, column 1)"),
        ),
        (
            "those = \"T\"\nxs = [1, 5]\n`${those x in xs: x > 1}`",
            Ok(json!("T")),
        ),
        (
            "xs = [1, 5]\n\"{{those x in xs: x}}\"",
            Ok(json!("{{those x in xs: x}}")),
        ),
        (
            "xs = [1, 5]\n\"{{(those x in xs: x > 1)}}\"",
            Ok(json!("{{(those x in xs: x > 1)}}")),
        ),
    ] {
        assert!(!writes_plural(source), "{source}");
        assert_eq!(
            outcome(source),
            expected.map_err(ToString::to_string),
            "{source}"
        );
    }
    assert_eq!(expression("those x in xs: x"), name("those"));
    let program = "class Foo\nxs = [1]\nr = those v in xs: v > 0\nthose x in all Foo: c";
    assert_eq!(plural_nodes(program), 2);
    assert_eq!(evaluate(program), json!([]));
}

#[test]
fn malformed_plural_descriptions_report_where_the_parser_stops() {
    for (source, expected) in [
        (
            "ok = those v in xs:",
            "SyntaxError: Unexpected end of input (line 1, column 20)",
        ),
        (
            "ok = those v in xs:\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "r = (those v in xs: )\n",
            "SyntaxError: Unexpected ')' (line 1, column 21)",
        ),
        (
            "r = those v in xs: v > 1 )\n",
            "SyntaxError: Unexpected ')' (line 1, column 26)",
        ),
        (
            "those v in xs, w: v",
            "SyntaxError: Unexpected ',' (line 1, column 16)",
        ),
        (
            "those v in xs, w in xs,: v",
            "SyntaxError: Unexpected ',' (line 1, column 16)",
        ),
        (
            "those a, b in xs: a < b",
            "SyntaxError: Unexpected ',' (line 1, column 10)",
        ),
        (
            "r = those v in xs, w in xs if v > 1: v",
            "SyntaxError: Unexpected ',' (line 1, column 20)",
        ),
        (
            "r = those v in xs if v > 1, w in xs: v",
            "SyntaxError: Expected ':' but found ',' (line 1, column 27)",
        ),
        (
            "those v in : v",
            "SyntaxError: Unexpected ':' (line 1, column 14)",
        ),
    ] {
        assert_eq!(syntax_error(source), expected, "{source}");
    }
    assert_eq!(
        failure("xs = [1, 5]\n(those v in xs: v) = 5"),
        "SyntaxError: Cannot assign to (those v in xs:v) (line 2, column 1)"
    );
}

#[test]
fn long_groups_and_deep_nesting_stay_fast_and_bounded() {
    let started = Instant::now();
    let groups: Vec<String> = (0..70)
        .map(|index| format!("a{index} in [{index}]"))
        .collect();
    let source = format!("r = those {}: true\nr.length", groups.join(", "));
    assert_eq!(evaluate(&source), json!(1));
    let mut nested = "[1]".to_string();
    for _ in 0..20 {
        nested = format!("(those x in {nested}: true)");
    }
    assert_eq!(evaluate(&format!("r = {nested}\nr")), json!([1]));
    for _ in 0..50 {
        nested = format!("(those x in {nested}: true)");
    }
    assert!(Runtime::new().run(&format!("r = {nested}\nr")).is_err());
    let values: Vec<String> = (0..200).map(|value| value.to_string()).collect();
    let values = values.join(", ");
    assert_eq!(
        evaluate(&format!(
            "xs = [{values}]\n(those x in xs, y in xs: x + y == 199).length"
        )),
        json!(200)
    );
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
            "nucleoid-plural-descriptions-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_read_plural_descriptions() {
    let file = SourceFile::new("file");
    for (program, spelled, expected) in [
        (
            "xs = [1, 5, 9]\nbig = those x in xs: x > 4\nxs = [1, 5]\nbig",
            "xs = [1, 5, 9]\nbig = xs.filter(x -> x > 4)\nxs = [1, 5]\nbig",
            "[5.0]\n",
        ),
        (
            "class Order\na = Order(late=false)\nlate = those o in Order: o.late\nb = Order(late=true)\nlate[0] == b",
            "class Order\na = Order(late=false)\nlate = Order.filter(o -> o.late)\nb = Order(late=true)\nlate[0] == b",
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
            "class Order\na = Order(late=false)\nlate = those o in Order: o.late\nb = Order(late=true)\nlate.length",
            &["--graph"],
        )
        .stdout,
    )
    .unwrap();
    assert!(
        graph.contains("  late [variable]\n    reads    $Order, a.late, b.late\n"),
        "{graph}"
    );
    let pairs = file.run(
        "xs = [1, 5]\nys = [5, 2]\npairs = those x in xs, y in ys: x == y\nxs.push(2)\npairs.length",
        &["--json", "--graph"],
    );
    let pairs = String::from_utf8(pairs.stdout).unwrap();
    assert!(pairs.starts_with("2.0\n"), "{pairs}");
    assert!(
        pairs.contains("  pairs [variable]\n    reads    xs, ys\n"),
        "{pairs}"
    );
    let failed = file.run("ok = those v in [1]:\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "SyntaxError: Unexpected end of line (line 2, column 1)\n"
    );
    let session = "xs = [1, 2, 3]\nbig = those x in xs: x > 1\nbig\nxs.push(9)\nbig\nif those x in xs: x > 5\n    state = \"listed\"\n\nstate\nif false\n    state = \"never\"\nelse those x in xs: x > 8\n    state = \"else\"\n\nstate\nif exactly 1 y in [1]: those x in xs: x > 8\n    state = \"counted\"\n\nstate\nthose x in xs: )\nbig\n.exit\n";
    let accepted_session = "xs = [1, 2, 3]\nbig = xs.filter(x -> x > 1)\nbig\nxs.push(9)\nbig\nif xs.filter(x -> x > 5)\n    state = \"listed\"\n\nstate\nif false\n    state = \"never\"\nelse xs.filter(x -> x > 8)\n    state = \"else\"\n\nstate\nif exactly 1 y in [1]: xs.filter(x -> x > 8)\n    state = \"counted\"\n\nstate\nxs.filter(x -> )\nbig\n.exit\n";
    let counting =
        "those = 0\nxs = [1, 2]\nif exactly those x in xs: x > 5\n    r = 1\n\nr\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[1.0,2.0,3.0]\n[2.0,3.0]\n[2.0,3.0]\n4.0\n[2.0,3.0,9.0]\n\"listed\"\n\"listed\"\n\"else\"\n\"else\"\n\"counted\"\n\"counted\"\n[2.0,3.0,9.0]\n"
            } else {
                "1,2,3\n2,3\n2,3\n4\n2,3,9\nlisted\nlisted\nelse\nelse\ncounted\ncounted\n2,3,9\n"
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
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.228.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-228-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(writes_plural(&record.code), "{}", record.id);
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
    let program = parse_program("r = those x in [1]: x").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: expression("(those x in [1]: x)"),
        }]
    );
    let paired = parse_program("r = those x in xs, y in ys: x < y\nr").unwrap();
    assert_eq!(paired.positions, [Position::new(1, 1), Position::new(2, 1)]);
    assert_eq!(
        paired.statements[0],
        Stmt::Assign {
            target: name("r"),
            value: expression("(those x in xs, y in ys: x < y)"),
        }
    );
    assert_eq!(
        expression("[those x in xs: x, those y in ys: y]"),
        Expr::List(vec![
            expression("(those x in xs: x)"),
            expression("(those y in ys: y)"),
        ])
    );
    assert_eq!(
        expression("(those x in xs: x && true)"),
        expression("(those x in xs: (x && true))")
    );
    assert_eq!(
        expression("(those x in xs: x) )"),
        expression("(those x in xs: x)")
    );
}

mod common;

use std::collections::HashSet;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, Repetition, Stmt, parse, parse_expression, parse_program};
use nucleoid::{Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid follows several properties to any depth with a multi-property path and keeps it live",
    "Nucleoid follows a list property and a single property breadth first and lists each value once",
    "Nucleoid derives ancestors over two properties in a class level rule and rolls back a cycle that a rule rejects",
];
const REFERENCE_TITLE: &str = "Nucleoid follows doors and stairs around a ring of rooms back to its start with a multi-property path";
const README_TITLE: &str =
    "Multi-property paths keep a release ready as its tasks and blockers change";
const EXAMPLES_TITLE: &str =
    "Multi-property paths list the stops a trip reaches by train, bus or ferry, nearest first";

const FAMILY: &str = "class P\nd = P(name=\"d\")\nc = P(name=\"c\")\nb = P(name=\"b\", father=d)\na = P(name=\"a\", mother=b, father=c)\n";
const HELPERS: &str = "reach = s -> (n = s.concat(s.flatMap(p -> [p.mother, p.father])).filter(p -> p).distinct()) == s ? s : reach(n)\nup = p -> reach([p.mother, p.father].filter(q -> q))\nkin = p -> reach([p])\n";

struct Counterpart {
    title: &'static str,
    spelling: &'static str,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        spelling: "class Person\ne = Person()\nd = Person(mother=e)\nc = Person()\nb = Person()\na = Person(mother=b, father=c)\nbfs = l -> l.length ? l.concat(bfs(l.flatMap(p -> [p.mother ?? 0, p.father]).filter(p -> p))) : l\nfamily = bfs([a])\nassert: family, [a, b, c]\nb.father = d\nassert: family, [a, b, c, d, e]\nd.mother = null\nfamily",
    },
    Counterpart {
        title: SPEC_TITLES[1],
        spelling: "class Module\ncore = Module()\nlog = Module(base=core)\nhttp = Module(uses=[log])\ndb = Module(base=log)\napp = Module(uses=[http, db])\nbfs = l -> l.length ? l.concat(bfs(l.flatMap(m -> (m.uses ?? []).concat(m.base ?? [])))) : l\nneeds = bfs([app]).slice(1).distinct()\nassert: needs, [http, db, log, core]\napp.base = core\nneeds",
    },
    Counterpart {
        title: SPEC_TITLES[2],
        spelling: "class Person\nreach = s -> (n = s.concat(s.flatMap(p -> [p.mother, p.father])).filter(p -> p).distinct()) == s ? s : reach(n)\n$Person.ancestors = reach([.mother, .father])\nc = Person()\nb = Person(father=c)\na = Person(mother=b)\nif a in a.ancestors: throw \"a is its own ancestor\"\nassert: a.ancestors, [b, c]\ntry: c.mother = a catch: assert: [error, c.ancestors], [\"a is its own ancestor\", []]\nd = Person()\na.father = d\na.ancestors",
    },
    Counterpart {
        title: REFERENCE_TITLE,
        spelling: "class Room\nattic = Room()\nden = Room()\nhall = Room(doors=[den], stairs=attic)\nden.doors = [hall]\n$Room.kin = [.doors, .stairs].flat()\nrooms = hall.kin+\nassert: rooms, [den, attic, hall]\nroof = Room()\nattic.stairs = roof\nrooms.length",
    },
    Counterpart {
        title: README_TITLE,
        spelling: "class Task\nreview = Task(done=true)\ncode = Task()\nrelease = Task(tasks=[code], blockedBy=review)\n$Task.kin = [.tasks, .blockedBy].flat()\nready = all t in release.kin+: t.done\nassert: ready, false\ncode.done = true\nassert: ready, true\nspec = Task()\nreview.blockedBy = spec\nready",
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        spelling: "class Stop\nisle = Stop()\npier = Stop(ferry=isle)\nzoo = Stop()\nmall = Stop(bus=pier)\npark = Stop(trains=[mall], bus=zoo)\nmall.trains = [park]\n$Stop.kin = [.trains, .bus ?? [], .ferry].flat()\ntrip = park.kin+\nassert: trip, [mall, zoo, park, pier, isle]\nmall.bus = null\ntrip.length",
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

fn debug_count(source: &str, marker: &str) -> usize {
    parse(source).map_or(0, |statements| {
        format!("{statements:?}").matches(marker).count()
    })
}

fn group_nodes(source: &str) -> usize {
    debug_count(source, "TransitiveGroup {")
}

fn path_nodes(source: &str) -> usize {
    debug_count(source, "Transitive {")
}

fn name(name: &str) -> Expr {
    Expr::Identifier(name.to_string())
}

fn expression(source: &str) -> Expr {
    parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn group(object: Expr, properties: &[&str], repetition: Repetition) -> Expr {
    Expr::TransitiveGroup {
        object: Box::new(object),
        properties: properties.iter().map(ToString::to_string).collect(),
        repetition,
    }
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
            title: "multi-property path".to_string(),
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

fn same_run(written: &str, spelled: &str) -> serde_json::Value {
    assert!(group_nodes(written) > 0, "{written}");
    assert_eq!(group_nodes(spelled), 0, "{spelled}");
    let result = outcome(written);
    assert_eq!(result, outcome(spelled), "{written}");
    result.unwrap_or_else(|error| panic!("{written}: {error}"))
}

fn anonymous(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("obj:") {
        result.push_str(&rest[..at + 4]);
        rest = &rest[at + 4..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 {
            result.push('#');
        }
        rest = &rest[digits..];
    }
    result.push_str(rest);
    result
}

fn settled(source: &str) -> Result<String, String> {
    match outcome(source) {
        Ok(value) => Ok(anonymous(&value.to_string())),
        Err(error) => Err(anonymous(match error.find(" (line ") {
            Some(at) => &error[..at],
            None => &error,
        })),
    }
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

#[test]
fn only_the_new_cases_write_groups_and_they_run_every_assertion() {
    let documents = documents();
    let mut written = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(group_nodes(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        assert_eq!(path_nodes(&case.source), 0, "{}", case.title);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        assert!(case.expected.is_some(), "{} declares a return", case.title);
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
        assert_eq!(
            group_nodes(counterpart.spelling),
            0,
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
fn the_new_cases_stand_after_nuc_179_and_before_nuc_180() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid derives ancestors in a class level rule and rolls back a cycle that a rule rejects",
            "Nucleoid reads cells, columns, blocks and parts of rows with multi-axis subscripts",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid follows a ring of references around to its start with transitive paths",
            "Nucleoid reads a column that a function parameter chooses with a multi-axis subscript",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Transitive paths keep a site ready as its links change",
            "Multi-axis subscripts read the down words of a crossword",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Transitive paths list the stations a trip reaches, nearest first",
            "Multi-axis subscripts cut a picture into tiles",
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
        .split_once("### Multi-property transitive paths\n\n```\n")
        .expect("the language reference documents multi-property paths");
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
        "[NUC 226](nuc-0226.md)",
        "name.(p, q)+                           every value p or q reaches, nearest first, each once (NUC 226)",
        "name.(p, q)*                           name's value first, then every value p or q reaches (NUC 226)",
        "[multi-property transitive paths](../nucleoid.spec.md#multi-property-transitive-paths)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let paths = reference.find("\n### Transitive property paths\n").unwrap();
    let groups = reference
        .find("\n### Multi-property transitive paths\n")
        .unwrap();
    let receivers = reference
        .find("\n### Implicit receiver properties\n")
        .unwrap();
    assert!(paths < groups && groups < receivers);
    assert!(include_str!("../FEATURES.md").contains("[NUC 226](docs/nuc-0226.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 226](nuc-0226.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let single = specification
        .find("\n## Transitive property paths\n")
        .unwrap();
    let membership = specification.find("\n## Membership tests\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## Multi-property transitive paths\n")
        .expect("the specification states multi-property paths");
    assert!(single < before.len() && before.len() < membership);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/multi_property_paths.rs`"));
    assert!(contract.contains("[NUC 226](docs/nuc-0226.md)"));
}

#[test]
fn each_group_builds_one_node_that_reads_back_as_written() {
    let both = ["mother", "father"];
    for (source, object, names, repetition) in [
        ("a.(mother, father)+", "a", &both[..], Repetition::OneOrMore),
        (
            "a.(mother, father)*",
            "a",
            &both[..],
            Repetition::ZeroOrMore,
        ),
        ("a.(mother,father)+", "a", &both[..], Repetition::OneOrMore),
        (
            "a.( mother , father )*",
            "a",
            &both[..],
            Repetition::ZeroOrMore,
        ),
        (
            "a.(mother, father,)+",
            "a",
            &both[..],
            Repetition::OneOrMore,
        ),
        (
            "a.(mother,\n    father)*",
            "a",
            &both[..],
            Repetition::ZeroOrMore,
        ),
        (
            "a.(mother, mother, father)+",
            "a",
            &["mother", "mother", "father"][..],
            Repetition::OneOrMore,
        ),
        (
            "a.(p, q, r, s)*",
            "a",
            &["p", "q", "r", "s"][..],
            Repetition::ZeroOrMore,
        ),
        (
            "a.(is, the, while)+",
            "a",
            &["is", "the", "while"][..],
            Repetition::OneOrMore,
        ),
        (
            "this.(next, prev)+",
            "this",
            &["next", "prev"][..],
            Repetition::OneOrMore,
        ),
        (
            "$P.(mother, father)*",
            "$P",
            &both[..],
            Repetition::ZeroOrMore,
        ),
        (
            "o.k.(mother, father)+",
            "o.k",
            &both[..],
            Repetition::OneOrMore,
        ),
        (
            "f(1).(mother, father)*",
            "f(1)",
            &both[..],
            Repetition::ZeroOrMore,
        ),
        (
            "xs[0].(mother, father)+",
            "xs[0]",
            &both[..],
            Repetition::OneOrMore,
        ),
        (
            "(n ?? o).(mother, father)+",
            "(n ?? o)",
            &both[..],
            Repetition::OneOrMore,
        ),
        (
            "a@previous.(mother, father)*",
            "a@previous",
            &both[..],
            Repetition::ZeroOrMore,
        ),
        (
            "[a, b].(mother, father)+",
            "[a, b]",
            &both[..],
            Repetition::OneOrMore,
        ),
        (
            "null.(mother, father)*",
            "null",
            &both[..],
            Repetition::ZeroOrMore,
        ),
        (
            "(a.p+).(mother, father)+",
            "(a.p+)",
            &both[..],
            Repetition::OneOrMore,
        ),
        (
            "(a.(p, q)*).(mother, father)+",
            "(a.(p, q)*)",
            &both[..],
            Repetition::OneOrMore,
        ),
    ] {
        let written = expression(source);
        assert_eq!(
            written,
            group(expression(object), names, repetition),
            "{source}"
        );
        assert_eq!(expression(&written.to_string()), written, "{source}");
    }
    for (source, single) in [
        ("a.(mother)+", "a.mother+"),
        ("a.(mother)*", "a.mother*"),
        ("a.(mother,)+", "a.mother+"),
        ("a.(\n    mother\n)*", "a.mother*"),
        ("$P.(mother)+", "$P.mother+"),
    ] {
        assert_eq!(expression(source), expression(single), "{source}");
        assert_eq!(expression(source).to_string(), single, "{source}");
    }
    for (source, rendered) in [
        ("a.(mother, father)+", "a.(mother,father)+"),
        ("a.(mother, father,)*", "a.(mother,father)*"),
        ("a.(mother, mother, father)+", "a.(mother,mother,father)+"),
        ("a.(mother,\n    father)*", "a.(mother,father)*"),
    ] {
        assert_eq!(expression(source).to_string(), rendered, "{source}");
    }
}

const CONTEXTS: [&str; 37] = [
    "P+",
    "(P+).length",
    "(P+)[0]",
    "(P+)(1)",
    "(P+)@previous",
    "(P+).up*",
    "P*.k+",
    "P+.length",
    "-P+",
    "!P*",
    "typeof P+",
    "sum of P*",
    "delete P+",
    "(P+) + 1",
    "1 + P+",
    "P* * 2",
    "P+ ** 2",
    "2 ** P+",
    "P+ == b",
    "P+ && c",
    "c || P*",
    "P+ ?? c",
    "(x in P+)",
    "((P+) in xs)",
    "((P+) not in xs)",
    "(x not in P*)",
    "((P+) is w)",
    "((P*) is not w)",
    "((P+) is 1)",
    "(x is P+)",
    "(-P+) + 1",
    "(2 * P+) + 1",
    "[P+, P*]",
    "f(P+)",
    "{k: P+}",
    "(all z in P+: z)",
    "(exactly (P+) z in P*: z)",
];

#[test]
fn a_group_takes_parentheses_wherever_a_single_property_path_takes_them() {
    for context in CONTEXTS {
        let single = expression(&context.replace('P', "a.parent"));
        let written = expression(&context.replace('P', "a.(parent, guardian)"));
        let rendered = written.to_string();
        assert_eq!(
            rendered,
            single
                .to_string()
                .replace("a.parent", "a.(parent,guardian)"),
            "{context}"
        );
        assert_eq!(expression(&rendered), written, "{context}");
    }
}

const ROUND_TRIP_PRELUDE: &str = "class C\nw = C()\nv = C(k=w, j=[w])\no = C(k=v, j=[v, w], length=2)\nn = 2\nxs = [o]\na = o\nc = false\nf = z -> o\n";

const ROUND_TRIP_CONTEXTS: [&str; 40] = [
    "PATH",
    "-PATH",
    "!PATH",
    "typeof PATH",
    "sum of PATH",
    "max of PATH",
    "(PATH) + 1",
    "(2 * (PATH)) + 1",
    "(2 ** PATH) + 1",
    "1 + PATH",
    "(PATH) * 2",
    "(PATH) ** 2",
    "PATH == []",
    "[] == PATH",
    "PATH != []",
    "PATH && c",
    "c || PATH",
    "PATH ?? 1",
    "1 ?? PATH",
    "o in PATH",
    "PATH in xs",
    "o not in PATH",
    "((PATH) is w)",
    "((PATH) is not w)",
    "(1 is not PATH)",
    "PATH ? 1 : 2",
    "c ? PATH : 2",
    "(PATH).length",
    "(PATH)[0]",
    "(PATH)@previous",
    "(PATH).k+",
    "(PATH).(k, j)*",
    "(PATH).value",
    "[PATH, 1]",
    "f(PATH)",
    "{k: PATH, j: 1}",
    "(all z in PATH: z)",
    "(any z in PATH: z)",
    "(exactly 1 z in PATH: z)",
    "`${PATH}`",
];

fn round_trip_groups() -> Vec<String> {
    let mut groups = Vec::new();
    for object in [
        "a",
        "o.k",
        "f(1)",
        "xs[0]",
        "this",
        "$C",
        "null",
        "[1, 2]",
        "C",
        "(n ?? o)",
        "a@previous",
        "(a.k+)",
    ] {
        for names in ["(k, j)", "(j, length, k)", "(k, k,)"] {
            for suffix in ["+", "*"] {
                groups.push(format!("{object}.{names}{suffix}"));
            }
        }
    }
    groups
}

fn assigned_value(statements: &[Stmt]) -> Option<Expr> {
    statements
        .iter()
        .rev()
        .find_map(|statement| match statement {
            Stmt::Assign {
                target: Expr::Identifier(target),
                value,
            } if target == "r" => Some(value.clone()),
            _ => None,
        })
}

#[test]
fn every_group_reads_back_as_the_same_group_and_runs_the_same() {
    let mut covered = 0;
    let mut failures = Vec::new();
    let groups = round_trip_groups();
    for written_group in &groups {
        for context in ROUND_TRIP_CONTEXTS {
            let source = format!(
                "{ROUND_TRIP_PRELUDE}r = {}\nr",
                context.replace("PATH", written_group)
            );
            let written = match parse(&source).map(|statements| assigned_value(&statements)) {
                Ok(Some(written)) if format!("{written:?}").contains("TransitiveGroup {") => {
                    written
                }
                other => {
                    failures.push(format!("no group: {source:?} {other:?}"));
                    continue;
                }
            };
            let rendered = written.to_string();
            let again = format!("{ROUND_TRIP_PRELUDE}r = {rendered}\nr");
            match parse(&again).map(|statements| assigned_value(&statements)) {
                Ok(Some(read)) if read == written => {}
                other => {
                    failures.push(format!("{source:?} renders {rendered:?}: {other:?}"));
                    continue;
                }
            }
            if settled(&again) != settled(&source) {
                failures.push(format!("{source:?} runs differently as {rendered:?}"));
            }
            covered += 1;
        }
    }
    assert!(failures.is_empty(), "{}\n{failures:#?}", failures.len());
    assert_eq!(covered, groups.len() * ROUND_TRIP_CONTEXTS.len());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Item {
    Object(usize),
    Number(usize),
    Null,
}

#[derive(Clone, Debug)]
enum Link {
    Absent,
    One(Item),
    Many(Vec<Item>),
}

const NAMES: [&str; 3] = ["p", "q", "r"];

struct Lcg(u64);

impl Lcg {
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % u64::try_from(bound).unwrap()).unwrap()
    }

    fn item(&mut self, size: usize) -> Item {
        match self.below(8) {
            0 => Item::Null,
            1 => Item::Number(self.below(3)),
            _ => Item::Object(self.below(size)),
        }
    }

    fn link(&mut self, size: usize) -> Link {
        match self.below(6) {
            0 => Link::Absent,
            1 => Link::One(Item::Null),
            2..=3 => Link::One(self.item(size)),
            _ => {
                let length = self.below(4);
                Link::Many((0..length).map(|_| self.item(size)).collect())
            }
        }
    }
}

fn shown(item: Item) -> String {
    match item {
        Item::Object(index) => format!("o{index}"),
        Item::Number(number) => number.to_string(),
        Item::Null => "null".to_string(),
    }
}

fn assignment(index: usize, name: usize, link: &Link) -> Option<String> {
    let value = match link {
        Link::Absent => return None,
        Link::One(item) => shown(*item),
        Link::Many(items) => format!(
            "[{}]",
            items
                .iter()
                .map(|item| shown(*item))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    Some(format!("o{index}.{} = {value}\n", NAMES[name]))
}

fn graph_program(links: &[Vec<Link>]) -> String {
    let mut source = String::from("class N\n");
    for index in 0..links.len() {
        writeln!(source, "o{index} = N(name=\"o{index}\")").unwrap();
    }
    for (index, row) in links.iter().enumerate() {
        for (name, link) in row.iter().enumerate() {
            source.extend(assignment(index, name, link));
        }
    }
    source
}

struct Walk {
    listed: Vec<Item>,
    reads: Vec<String>,
}

fn oracle(links: &[Vec<Link>], names: &[usize], star: bool) -> Walk {
    let start = Item::Object(0);
    let mut walk = Walk {
        listed: Vec::new(),
        reads: vec!["o0".to_string()],
    };
    let mut seen: HashSet<Item> = HashSet::new();
    if star {
        seen.insert(start);
        walk.listed.push(start);
    } else {
        for &name in names {
            step(links, &mut walk, &mut seen, start, name);
        }
    }
    let mut followed = 0;
    while followed < walk.listed.len() {
        let from = walk.listed[followed];
        for &name in names {
            step(links, &mut walk, &mut seen, from, name);
        }
        followed += 1;
    }
    walk.reads.sort();
    walk.reads.dedup();
    walk
}

fn step(links: &[Vec<Link>], walk: &mut Walk, seen: &mut HashSet<Item>, from: Item, name: usize) {
    let Item::Object(index) = from else {
        return;
    };
    walk.reads.push(format!("o{index}.{}", NAMES[name]));
    let items = match &links[index][name] {
        Link::Absent => Vec::new(),
        Link::One(item) => vec![*item],
        Link::Many(items) => items.clone(),
    };
    for item in items {
        if item != Item::Null && seen.insert(item) {
            walk.listed.push(item);
        }
    }
}

fn listed_once(lists: &serde_json::Value) -> bool {
    lists.as_array().is_some_and(|lists| {
        lists.iter().all(|list| {
            list.as_array().is_some_and(|items| {
                let distinct: HashSet<String> = items.iter().map(ToString::to_string).collect();
                distinct.len() == items.len()
            })
        })
    })
}

fn listed_json(items: &[Item]) -> serde_json::Value {
    serde_json::Value::Array(
        items
            .iter()
            .map(|item| match item {
                Item::Object(index) => json!(format!("o{index}")),
                Item::Number(number) => json!(number),
                Item::Null => json!(null),
            })
            .collect(),
    )
}

#[test]
fn groups_list_what_an_independent_breadth_first_walk_lists() {
    let mut rng = Lcg(0x5eed_0226);
    let mut compared = 0;
    for _ in 0..160 {
        let size = 2 + rng.below(6);
        let mut links: Vec<Vec<Link>> = (0..size)
            .map(|_| NAMES.iter().map(|_| rng.link(size)).collect())
            .collect();
        let count = 2 + rng.below(2);
        let names: Vec<usize> = (0..count).map(|_| rng.below(NAMES.len())).collect();
        let written = names
            .iter()
            .map(|name| NAMES[*name])
            .collect::<Vec<_>>()
            .join(", ");
        let program = graph_program(&links);
        let mut runtime = Runtime::new();
        runtime
            .run(&program)
            .unwrap_or_else(|error| panic!("{program}: {error}"));
        let query = format!(
            "x = o0.({written})+\ny = o0.({written})*\n[x.map(v -> v.name ?? v), y.map(v -> v.name ?? v)]"
        );
        let plus = oracle(&links, &names, false);
        let star = oracle(&links, &names, true);
        let listed = outcome_in(&mut runtime, &query)
            .unwrap_or_else(|error| panic!("{program}{query}: {error}"));
        assert!(listed_once(&listed), "{program}{query}");
        assert_eq!(
            listed,
            json!([listed_json(&plus.listed), listed_json(&star.listed)]),
            "{program}{query}"
        );
        assert_eq!(
            dependency_set(&runtime, &NodeKey::variable("x")),
            plus.reads,
            "{program}"
        );
        assert_eq!(
            dependency_set(&runtime, &NodeKey::variable("y")),
            star.reads,
            "{program}"
        );
        let target = rng.below(size);
        let name = rng.below(NAMES.len());
        let link = loop {
            let link = rng.link(size);
            if !matches!(link, Link::Absent) {
                break link;
            }
        };
        let change = assignment(target, name, &link).unwrap();
        links[target][name] = link;
        let plus = oracle(&links, &names, false);
        let star = oracle(&links, &names, true);
        let listed = outcome_in(
            &mut runtime,
            &format!("{change}[x.map(v -> v.name ?? v), y.map(v -> v.name ?? v)]"),
        )
        .unwrap_or_else(|error| panic!("{program}{query}\n{change}: {error}"));
        assert!(listed_once(&listed), "{program}{query}\n{change}");
        assert_eq!(
            listed,
            json!([listed_json(&plus.listed), listed_json(&star.listed)]),
            "{program}{query}\n{change}"
        );
        assert_eq!(
            dependency_set(&runtime, &NodeKey::variable("x")),
            plus.reads,
            "{change}"
        );
        assert_eq!(
            dependency_set(&runtime, &NodeKey::variable("y")),
            star.reads,
            "{change}"
        );
        compared += 1;
    }
    assert_eq!(compared, 160);
}

#[test]
fn groups_stay_live_and_depend_on_every_link_they_read() {
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(
            &mut runtime,
            &format!("{FAMILY}line = a.(mother, father)+\nline.map(p -> p.name)")
        ),
        Ok(json!(["b", "c", "d"]))
    );
    let reads = [
        "a", "a.mother", "a.father", "b.mother", "b.father", "c.mother", "c.father", "d.mother",
        "d.father",
    ];
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("line")),
        sorted(&reads)
    );
    outcome_in(&mut runtime, "b.father = null").unwrap();
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("line")),
        sorted(&reads[..7])
    );
    assert_eq!(
        outcome_in(
            &mut runtime,
            "c.mother = P(name=\"e\")\nline.map(p -> p.name)"
        ),
        Ok(json!(["b", "c", "e"]))
    );
    assert_eq!(
        outcome_in(
            &mut runtime,
            "b.father = d\nd.mother = P(name=\"f\")\nline.map(p -> p.name)"
        ),
        Ok(json!(["b", "c", "d", "e", "f"]))
    );
    assert_eq!(
        same_run(
            &format!(
                "{FAMILY}line = a.(mother, father)*\ne = P(name=\"e\")\nd.father = e\nline.map(p -> p.name)"
            ),
            &format!(
                "{FAMILY}{HELPERS}line = kin(a)\ne = P(name=\"e\")\nd.father = e\nline.map(p -> p.name)"
            ),
        ),
        json!(["a", "b", "c", "d", "e"])
    );
    let mut explained: Vec<String> = serde_json::from_value(evaluate(&format!(
        "{FAMILY}line = a.(mother, father)*\n(why line).map(s -> s.node)"
    )))
    .unwrap();
    explained.sort();
    assert_eq!(
        explained,
        sorted(&["line", "a", "a.mother", "a.father", "b.father"])
    );
    assert_eq!(
        evaluate(&format!(
            "{FAMILY}line = a.(mother, father)*\n(why line)[0].rule"
        )),
        json!("line = a.(mother,father)*")
    );
    assert_eq!(
        evaluate(&format!(
            "{FAMILY}$P.up = $P.(mother, father)+\n(why a.up)[0].rule"
        )),
        json!("$P.up = $P.(mother,father)+")
    );
    assert_eq!(
        evaluate(&format!("{FAMILY}n = null\nx = n.(mother, father)+\nx")),
        json!(null)
    );
    assert_eq!(
        evaluate(&format!(
            "{FAMILY}o = {{}}\n[null.(mother, father)*, o.missing.(mother, father)+, o.missing.(mother, father)*]"
        )),
        json!([[], [], []])
    );
}

#[test]
fn class_level_rules_hold_groups_without_a_circular_dependency() {
    let ring = "class P\n$P.anc = $P.(mother, father)+\nc = P(name=\"c\")\nb = P(name=\"b\", father=c)\na = P(name=\"a\", mother=b)\n";
    assert_eq!(
        same_run(
            &format!("{ring}c.mother = a\n[a.anc, b.anc, c.anc].map(l -> l.map(p -> p.name))"),
            &format!(
                "class P\n{HELPERS}$P.anc = up($P)\nc = P(name=\"c\")\nb = P(name=\"b\", father=c)\na = P(name=\"a\", mother=b)\nc.mother = a\n[a.anc, b.anc, c.anc].map(l -> l.map(p -> p.name))"
            ),
        ),
        json!([["b", "c", "a"], ["c", "a", "b"], ["a", "b", "c"]])
    );
    assert_eq!(
        evaluate(&format!(
            "{FAMILY}$P.depth = ($P.(mother, father)+).length\n[a.depth, b.depth, c.depth, d.depth]"
        )),
        json!([3, 1, 0, 0])
    );
    assert_eq!(
        failure("class P\n$P.x = $P.(x, y)+\nP()\n1"),
        failure("class P\n$P.x = $P.x\nP()\n1")
    );
    assert_eq!(
        same_run(
            &format!(
                "{FAMILY}$P.line = $P.(mother, father)*\ne = P(name=\"e\")\nc.mother = e\na.line.map(p -> p.name)"
            ),
            &format!(
                "{FAMILY}{HELPERS}$P.line = kin($P)\ne = P(name=\"e\")\nc.mother = e\na.line.map(p -> p.name)"
            ),
        ),
        json!(["a", "b", "c", "d", "e"])
    );
}

#[test]
fn failed_statements_roll_back_and_suppose_and_value_keep_their_meaning() {
    let mut runtime = Runtime::new();
    checked(&mut runtime, FAMILY);
    checked(&mut runtime, "line = a.(mother, father)*");
    assert_eq!(
        checked(
            &mut runtime,
            "try: c.mother = P(name=\"e\"); assert: line.length, 5; throw \"x\" catch: assert: error, \"x\"\nline.length"
        ),
        json!(4)
    );
    assert_eq!(
        checked(
            &mut runtime,
            "suppose: d.mother = a; assert: [line.length, (b.(mother, father)+).map(p -> p.name)], [4, [\"d\", \"a\", \"b\", \"c\"]]\n[line.length, (b.(mother, father)+).length]"
        ),
        json!([4, 1])
    );
    assert_eq!(
        checked(
            &mut runtime,
            "x = (a.(mother, father)+).value\ne = P(name=\"e\")\nc.mother = e\n[x.length, (a.(mother, father)+).length, line.length]"
        ),
        json!([3, 4, 5])
    );
    assert_eq!(
        evaluate(&format!(
            "{FAMILY}r = suppose c.father = a:\n    (a.(mother, father)+).length\n[r, (a.(mother, father)+).length]"
        )),
        json!([4, 3])
    );
    assert_eq!(
        evaluate(&format!(
            "{FAMILY}line = a.(mother, father)+\ntry:\n    b.mother = P(name=\"x\")\n    nothere.y = 1\ncatch:\n    0\nline.map(p -> p.name)"
        )),
        json!(["b", "c", "d"])
    );
}

#[test]
fn groups_stand_wherever_an_operand_stands() {
    for (written, spelled) in [
        ("a.(mother, father)+", "up(a)"),
        ("x = a.(mother, father)+\nx", "x = up(a)\nx"),
        ("x := a.(mother, father)*\nx", "x := kin(a)\nx"),
        (
            "def f(p):\n    return p.(mother, father)+\nf(a)",
            "def f(p):\n    return up(p)\nf(a)",
        ),
        (
            "assert: a.(mother, father)+, [b, c, d]\n1",
            "assert: up(a), [b, c, d]\n1",
        ),
        (
            "g = (x, y) -> x.concat(y)\ng(a.(mother, father)+, a.(mother, father)*)",
            "g = (x, y) -> x.concat(y)\ng(up(a), kin(a))",
        ),
        (
            "[a.(mother, father)+, a.(mother, father)*]",
            "[up(a), kin(a)]",
        ),
        (
            "o = {k: a.(mother, father)+, j: a.(mother, father)*}\n[o.k, o.j]",
            "o = {k: up(a), j: kin(a)}\n[o.k, o.j]",
        ),
        (
            "r = 0\nif a.(mother, father)+: r = 1\nr",
            "r = 0\nif up(a): r = 1\nr",
        ),
        (
            "r = 0\nif false:\n    r = 1\nelif a.(mother, father)+:\n    r = 2\nr",
            "r = 0\nif false:\n    r = 1\nelif up(a):\n    r = 2\nr",
        ),
        (
            "k = 0\nwhile (a.(mother, father)*).length > k: k += 1\nk",
            "k = 0\nwhile kin(a).length > k: k += 1\nk",
        ),
        ("a.(mother, father)+ ? 1 : 2", "up(a) ? 1 : 2"),
        (
            "n = []\nfor p in a.(mother, father)+: n.push(p.name)\nn",
            "n = []\nfor p in up(a): n.push(p.name)\nn",
        ),
        (
            "n = 0\nfor p in a.(mother, father)* if p.name != \"b\":\n    n += 1\nn",
            "n = 0\nfor p in kin(a) if p.name != \"b\":\n    n += 1\nn",
        ),
        (
            "all p in a.(mother, father)+: p.name != \"a\"",
            "all p in up(a): p.name != \"a\"",
        ),
        (
            "any p in a.(mother, father)*: p.name == \"a\"",
            "any p in kin(a): p.name == \"a\"",
        ),
        (
            "exactly 1 p in a.(mother, father)*: p.name == \"b\"",
            "exactly 1 p in kin(a): p.name == \"b\"",
        ),
        (
            "none p in a.(mother, father)+: p.name == \"a\"",
            "none p in up(a): p.name == \"a\"",
        ),
        (
            "exactly (a.(mother, father)+).length p in a.(mother, father)*: p.name != \"a\"",
            "exactly up(a).length p in kin(a): p.name != \"a\"",
        ),
        (
            "`${a.(mother, father)+} and ${(a.(mother, father)*).length}`",
            "`${up(a)} and ${kin(a).length}`",
        ),
        (
            "class Box:\n    def f(p):\n        return p.(mother, father)+\nBox().f(a)",
            "class Box:\n    def f(p):\n        return up(p)\nBox().f(a)",
        ),
        (
            "h = (p) => p.(mother, father)*\nh(b)",
            "h = (p) => kin(p)\nh(b)",
        ),
        (
            "h = lambda p: p.(mother, father)+\nh(a)",
            "h = lambda p: up(p)\nh(a)",
        ),
        (
            "h = function(p) { return p.(mother, father)+ }\nh(a)",
            "h = function(p) { return up(p) }\nh(a)",
        ),
        (
            "[p.name for p in a.(mother, father)*]",
            "[p.name for p in kin(a)]",
        ),
        ("a.(mother, father)+ == [b, c, d]", "up(a) == [b, c, d]"),
        ("a.(mother, father)+ != []", "up(a) != []"),
        ("a.(mother, father)+ && 1", "up(a) && 1"),
        ("a.(mother, father)+ || 1", "up(a) || 1"),
        ("a.(mother, father)+ ?? 1", "up(a) ?? 1"),
        (
            "[b in a.(mother, father)+, a in a.(mother, father)+, a in a.(mother, father)*]",
            "[b in up(a), a in up(a), a in kin(a)]",
        ),
        (
            "[c not in a.(mother, father)+, a not in a.(mother, father)+]",
            "[c not in up(a), a not in up(a)]",
        ),
        (
            "[(a.(mother, father)+) not in [[]], (a.(mother, father)*) in [[a, b, c, d]]]",
            "[up(a) not in [[]], kin(a) in [[a, b, c, d]]]",
        ),
        ("a.(mother, father)+.length", "up(a).length"),
        ("(a.(mother, father)+)[1].name", "up(a)[1].name"),
        (
            "r = suppose c.father = P(name=\"e\"):\n    (a.(mother, father)+).length\nr",
            "r = suppose c.father = P(name=\"e\"):\n    up(a).length\nr",
        ),
        (
            "class Q\nq = Q(up=a.(mother, father)+, n=1)\n[q.up, q.n]",
            "class Q\nq = Q(up=up(a), n=1)\n[q.up, q.n]",
        ),
        (
            "sum of (a.(mother, father)*).map(p -> 1)",
            "sum of kin(a).map(p -> 1)",
        ),
        (
            "[1, a.(mother, father)+.length if true]",
            "[1, up(a).length if true]",
        ),
    ] {
        same_run(
            &format!("{FAMILY}{written}"),
            &format!("{FAMILY}{HELPERS}{spelled}"),
        );
    }
    for (written, expected) in [
        (
            "class M:\n    def up():\n        return this.(mother, father)+\n",
            json!(2),
        ),
        (
            "class M:\n    def up(self):\n        return self.(mother, father)+\n",
            json!(2),
        ),
    ] {
        assert_eq!(
            evaluate(&format!(
                "{written}c = M()\nb = M(father=c)\na = M(mother=b)\na.up().length"
            )),
            expected,
            "{written}"
        );
    }
}

#[test]
fn templates_interpolate_a_group_as_the_same_list_and_mustaches_stay_text() {
    for (written, listed) in [
        ("f\"{a.(mother, father)+}\"", "f\"{[b, c, d]}\""),
        (
            "f\"{a.(mother, father)*} and {(a.(mother, father)+).length}\"",
            "f\"{[a, b, c, d]} and {[b, c, d].length}\"",
        ),
        ("\"${a.(mother, father)+}\"", "\"${[b, c, d]}\""),
        (
            "x = a.(mother, father)*\n\"$x\"",
            "x = [a, b, c, d]\n\"$x\"",
        ),
        ("`${a.(mother, father)+}`", "`${[b, c, d]}`"),
    ] {
        let written = format!("{FAMILY}{written}");
        let listed = format!("{FAMILY}{listed}");
        assert!(group_nodes(&written) > 0, "{written}");
        assert_eq!(group_nodes(&listed), 0, "{listed}");
        assert_eq!(settled(&written), settled(&listed), "{written}");
    }
    for text in [
        "\"x {{ a.(mother, father)+ }} y\"",
        "`x {{ a.(mother, father)* }} y`",
    ] {
        let source = format!("{FAMILY}{text}");
        assert_eq!(group_nodes(&source), 0, "{source}");
        assert_eq!(
            evaluate(&source),
            json!(text[1..text.len() - 1].to_string()),
            "{source}"
        );
    }
}

fn property_error(source: &str) -> String {
    let (line, text) = source
        .lines()
        .enumerate()
        .filter(|(_, text)| text.contains(".("))
        .last()
        .unwrap();
    format!(
        "SyntaxError: Expected a property but found '(' (line {}, column {})",
        line + 1,
        text.find(".(").unwrap() + 3
    )
}

#[test]
fn every_other_spelling_keeps_its_accepted_error() {
    for form in [
        "()+",
        "()*",
        "(mother father)+",
        "(,mother)+",
        "(mother,,father)+",
        "(mother, father",
        "(class, if)+",
        "(null, x)+",
        "(None, x)*",
        "(undefined, x)+",
        "(this, x)+",
        "(self, x)*",
        "(true, x)+",
        "(value, x)+",
        "(x, value)*",
        "(\"mother\", father)+",
        "([k])+",
        "(1, x)+",
        "($P, x)+",
        "((mother, father))+",
        "(mother, (father))+",
        "(mother, father)",
        "(mother, father) +",
        "(mother, father)\t*",
        "(mother, father)/*c*/+",
        "(mother, father)?",
        "(mother, father)++",
        "(mother, father)**2",
        "(mother, father)+ 1",
        "(mother, father)+[0]",
        "(mother, father)+(x)",
        "(mother, father)+-1",
        "(mother, father)* x",
        "(mother, father)+ why",
        "(mother, father)+ not true",
        "(mother, father)+ \"x\"",
        "(mother, father)+.5",
    ] {
        for prelude in ["", "y = a.(mother, father)+\n"] {
            let source = format!("{FAMILY}x = 1\n{prelude}r = a.{form}\n");
            let error = property_error(&source);
            assert_eq!(syntax_error(&source), error, "{source}");
            assert_eq!(failure(&source), error, "{source}");
        }
    }
    for written in [
        "xs = []\nr = a.(mother, father)+ not in xs\n",
        "w = 1\nr = a.(mother, father)+ is w\n",
        "w = 1\nr = a.(mother, father)+ is not w\n",
        "class Q\nq = Q(up=a.(mother, father)+ n=1)\n",
        "xs = [\n    a.(mother, father)+\n    b\n]\n",
    ] {
        let source = format!("{FAMILY}{written}");
        assert_eq!(syntax_error(&source), property_error(&source), "{source}");
    }
    assert_eq!(
        syntax_error("a = {}\nr = a.(mother|father)+\n"),
        "SyntaxError: Unexpected character '|' (line 2, column 14)"
    );
    for source in [
        "class P\n$P.up = .(mother, father)+\n",
        "class P\n$P.up = $P.(mother, father)+.length\n",
    ] {
        assert!(
            syntax_error(source).starts_with("SyntaxError: "),
            "{source}"
        );
        assert_eq!(group_nodes(source), 0, "{source}");
    }
    assert_eq!(
        syntax_error("class P\n$P.up = .(mother, father)+\n"),
        "SyntaxError: Unexpected '.' (line 2, column 10)"
    );
    assert_eq!(
        syntax_error("class P\n$P.n = $P.(mother, father)+.length\n"),
        property_error("class P\n$P.n = $P.(mother, father)+.length\n")
    );
    assert_eq!(
        evaluate(&format!(
            "{FAMILY}$P.n = ($P.(mother, father)+).length\n[a.n, b.n]"
        )),
        json!([3, 1])
    );
}

#[test]
fn the_accepted_readings_of_neighboring_forms_stay() {
    for (written, expected) in [
        ("\"a.(mother, father)+\"", json!("a.(mother, father)+")),
        ("r = 1 # a.(mother, father)+\nr", json!(1)),
        ("/a.(m|f)+/.test(\"a.mf\")", json!(true)),
        ("(a.mother).father.name", json!("d")),
        ("o = {f: v -> v}\no.f(1)", json!(1)),
        ("[a].map(p -> p.mother.name)", json!(["b"])),
        ("(a.mother+).map(p -> p.name)", json!(["b"])),
        ("(a.father*).map(p -> p.name)", json!(["a", "c"])),
        ("r = a.mother + 1\nr", json!(null)),
        ("a.mother.father+ 1", json!(null)),
        ("o = {k: [1, 2]}\no.k.map(v -> v * 2)", json!([2, 4])),
    ] {
        let source = format!("{FAMILY}{written}");
        assert_eq!(group_nodes(&source), 0, "{source}");
        assert_eq!(evaluate(&source), expected, "{source}");
    }
}

#[test]
fn groups_combine_with_what_every_earlier_parse_run_reads() {
    for (written, expected) in [
        ("a.kin is (a.(mother, father)+).length\na.kin", json!(3)),
        (
            "a.kind is ancestor\nk = 0\nwhile (a.(mother, father)+).length > k: k += 1\n[k, a.kind]",
            json!([3, "ancestor"]),
        ),
        (
            "[p.name for p in a.(mother, father)* if p.name != \"b\"]",
            json!(["a", "c", "d"]),
        ),
        (
            "(a.(mother, father)*).map(.name)",
            json!(["a", "b", "c", "d"]),
        ),
        (
            "[x for x in 0..<(a.(mother, father)+).length]",
            json!([0, 1, 2]),
        ),
        ("o = {1: a.(mother, father)+}\no[\"1\"].length", json!(3)),
        (
            "line = a.(mother, father)+\n(line |> why |> isolated |> nodes).length",
            json!(0),
        ),
        (
            "exactly 3 p in a.(mother, father)*: p.name != \"c\"",
            json!(true),
        ),
        (
            "xs = [\n    (a.(mother, father)+)\n    2\n]\n[xs.length, xs[0].length]",
            json!([2, 3]),
        ),
        (
            "xs = [\n    a.(mother, father)+.length\n    a.(mother, father)*.length\n]\nxs",
            json!([3, 4]),
        ),
        (
            "$P.up = $P.(mother, father)+\n[a.up.length, b.up.length]",
            json!([3, 1]),
        ),
        (
            "class Q\nq = Q(up=(a.(mother, father)+) n=1)\n[q.up.length, q.n]",
            json!([3, 1]),
        ),
        (
            "class Box:\n    def f(self, p):\n        return p.(mother, father)*\nBox().f(a).length",
            json!(4),
        ),
        (
            "at least 2 p in a.(mother, father)*: p.name != \"a\"",
            json!(true),
        ),
        (
            "none p in a.(mother, father)+: p.name == \"a\"",
            json!(true),
        ),
        (
            "(the p in a.(mother, father)+: p.name == \"d\").name",
            json!("d"),
        ),
        ("all distinct p in a.(mother, father)*: p.name", json!(true)),
        (
            "at least 50% p in a.(mother, father)*: p.name != \"a\"",
            json!(true),
        ),
        (
            "most p in a.(mother, father)*: p.name != \"a\"",
            json!(true),
        ),
        ("[1, a.(mother, father)+.length if true]", json!([1, 3])),
        (
            "r = [1; 2]\n[r, (a.(mother, father)+).length]",
            json!([[[1], [2]], 3]),
        ),
        (
            "all p in a.(mother, father)+ if p.name != \"c\": p.name != \"a\"",
            json!(true),
        ),
        (
            "all p in a.(mother, father)+, q in a.(mother, father)*: p != q || p.name != \"z\"",
            json!(true),
        ),
        (
            "f = function() { return (a.(mother, father)+).length, 1 }\nf()",
            json!([3, 1]),
        ),
        (
            "o = {x: 1}\n[o.{x}, (a.(mother, father)+).length]",
            json!([{"x": 1}, 3]),
        ),
        (
            "repeat 2 as i: pass\n(a.(mother, father)+).length",
            json!(3),
        ),
        (
            "y = {**{k: 1}}\n[y.k, (a.(mother, father)+).length]",
            json!([1, 3]),
        ),
        (
            "r = a ?? throw \"x\"\n(a.(mother, father)+).length",
            json!(3),
        ),
        (
            "g = ([p, q]) -> p + q\n[g([1, 2]), (a.(mother, father)+).length]",
            json!([3, 3]),
        ),
        (
            "grid = [[1, 2], [3, 4]]\n[grid[1, 0], (a.(mother, father)+).length]",
            json!([3, 3]),
        ),
        ("f = x -> x\nf(a.(mother, father)+\n).length", json!(3)),
    ] {
        let program = format!("{FAMILY}{written}");
        assert!(group_nodes(&program) > 0, "{program}");
        assert_eq!(evaluate(&program), expected, "{program}");
    }
}

#[test]
fn malformed_programs_report_where_the_parser_stops() {
    for (source, error) in [
        (
            "a = {}\nr = a.(p, q)+ )\n",
            "SyntaxError: Unexpected ')' (line 2, column 15)",
        ),
        (
            "x = )\ny = a.(p, q)+\n",
            "SyntaxError: Unexpected ')' (line 1, column 5)",
        ),
        (
            "a = {}\nx = a.(p, q)+\ny = )\n",
            "SyntaxError: Unexpected ')' (line 3, column 5)",
        ),
        (
            "a = {}\nx = a.(p, q)+\ny = a.(p q)+\n",
            "SyntaxError: Expected a property but found '(' (line 3, column 8)",
        ),
        (
            "a = {}\n`${a.(p, q)+`\n",
            "SyntaxError: Unterminated template expression (line 2, column 1)",
        ),
        (
            "a = {}\nr = a.(p, q)+ += 1\n",
            "SyntaxError: Invalid compound assignment target (line 2, column 15)",
        ),
        (
            "a = {}\nr = a.(p, q)+ := 1\n",
            "SyntaxError: Invalid value assignment target (line 2, column 15)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
    }
    for (written, spelled, group_error, call_error) in [
        (
            "a.(mother, father)+ = 1",
            "f() = 1",
            "SyntaxError: Cannot assign to a.(mother,father)+",
            "SyntaxError: Cannot assign to f()",
        ),
        (
            "delete a.(mother, father)+",
            "delete f()",
            "SyntaxError: Cannot delete a.(mother,father)+",
            "SyntaxError: Cannot delete f()",
        ),
        (
            "x = a.(mother, father)+@previous\nx",
            "x = f()@previous\nx",
            "TypeError: State versions require a variable or object property",
            "TypeError: State versions require a variable or object property",
        ),
        (
            "a.(mother, father)+ |> why",
            "f() |> why",
            "TypeError: Cannot explain a.(mother,father)+",
            "TypeError: Cannot explain f()",
        ),
    ] {
        let prelude = format!("{FAMILY}f = () -> [b]\n");
        assert_eq!(
            settled(&format!("{prelude}{written}")),
            Err(group_error.to_string()),
            "{written}"
        );
        assert_eq!(
            settled(&format!("{prelude}{spelled}")),
            Err(call_error.to_string()),
            "{spelled}"
        );
    }
    let long = format!(
        "class N\na = N()\na.k = a\nr = a{}\nr.length",
        ".(k, j)+".repeat(200)
    );
    assert!(
        syntax_error(&long).starts_with("SyntaxError: Expression has too many parts (line 4, "),
        "{}",
        syntax_error(&long)
    );
    let fitting = format!(
        "class N\na = N()\na.k = a\nr = a{}\nr.length",
        ".(k, j)+".repeat(100)
    );
    assert_eq!(evaluate(&fitting), json!(0));
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "nucleoid-multi-property-paths-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_read_groups() {
    let file = SourceFile::new("file");
    let program = format!(
        "{FAMILY}line = a.(mother, father)+\ne = P(name=\"e\")\nc.father = e\nline.map(p -> p.name)"
    );
    let spelled = format!(
        "{FAMILY}{HELPERS}line = up(a)\ne = P(name=\"e\")\nc.father = e\nline.map(p -> p.name)"
    );
    for (options, expected) in [
        (&[][..], "b,c,d,e\n"),
        (&["--json"][..], "[\"b\",\"c\",\"d\",\"e\"]\n"),
    ] {
        let written = file.run(&program, options);
        let accepted = file.run(&spelled, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(written.stderr.is_empty(), "{options:?} {written:?}");
        assert_eq!(written.stdout, accepted.stdout, "{options:?}");
        assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
    }
    let graphed = format!("{FAMILY}line = a.(mother, father)+\nb.father = null\nline");
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(&graphed, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(
            graph.contains(
                "  line [variable]\n    reads    a, a.mother, a.father, b.mother, b.father, c.mother, c.father\n"
            ),
            "{graph}"
        );
    }
    let failed = file.run("a = {}\nline = a.(p, q)+ )\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "SyntaxError: Unexpected ')' (line 2, column 18)\n"
    );
    let session = format!(
        "{HELPERS}{FAMILY}names = []\nfor p in a.(mother, father)+:\n    names.push(p.name)\n\nnames\nr = 0\nif a.(mother, father)*\n    r = 1\n\nr\nline = a.(mother, father)+\nline.length\nc.father = P(name=\"e\")\nline.length\na.(mother, father)+ )\n.exit\n"
    );
    let accepted_session = format!(
        "{HELPERS}{FAMILY}names = []\nfor p in up(a):\n    names.push(p.name)\n\nnames\nr = 0\nif kin(a)\n    r = 1\n\nr\nline = up(a)\nline.length\nc.father = P(name=\"e\")\nline.length\nup(a) )\n.exit\n"
    );
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let (names, last) = if options.contains(&"--json") {
                ("\n[\"b\",\"c\",\"d\"]\n", "\n4.0\n")
            } else {
                ("\nb,c,d\n", "\n4\n")
            };
            assert!(stdout.contains(names), "{options:?} {stdout}");
            assert!(stdout.ends_with(last), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Unexpected ')' (line 1, column 21)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.226.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-226-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(group_nodes(&record.code) > 0, "{}", record.id);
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
fn the_specification_cases_serialize_every_statement() {
    let spec = common::cases(include_str!("../nucleoid.spec.md"));
    for title in SPEC_TITLES {
        let case = spec.iter().find(|case| case.title == title).unwrap();
        let mut runtime = Runtime::new();
        let mut statements = 0;
        for line in case
            .source
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        {
            let value = runtime
                .run(line)
                .unwrap_or_else(|error| panic!("{title}: {line}: {error}"));
            runtime
                .serialize_json(&value)
                .unwrap_or_else(|error| panic!("{title}: {line}: {error}"));
            statements += 1;
        }
        assert!(statements > 8, "{title}");
        assert!(runtime.take_assertions().is_empty(), "{title}");
    }
}

#[test]
fn parse_program_and_parse_expression_read_the_same_nodes() {
    let both = ["mother", "father"];
    let program = parse_program("r = a.(mother, father)+").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: group(name("a"), &both, Repetition::OneOrMore),
        }]
    );
    assert_eq!(
        expression("a.(mother, father)*"),
        group(name("a"), &both, Repetition::ZeroOrMore)
    );
    assert_eq!(
        expression("a.(mother, father)+ )"),
        group(name("a"), &both, Repetition::OneOrMore)
    );
    assert!(parse("a.(mother, father)+ )").is_err());
    assert!(parse_expression("a.(mother, father)+ 1").is_err());
    assert!(parse_expression("a.(mother, father)").is_err());
    assert_eq!(
        expression("a.(mother, father)+ == b"),
        expression("(a.(mother, father)+) == b")
    );
}

#[test]
fn long_chains_and_cycles_end_within_the_bound() {
    let chain = "class N\nfirst = N()\nn = first\nk = 0\nwhile k < 1000:\n    m = N()\n    n.left = m\n    o = N()\n    m.right = o\n    n := o\n    k += 1\n";
    let started = Instant::now();
    assert_eq!(
        evaluate(&format!(
            "{chain}[(first.(left, right)+).length, (first.(left, right)*).length, (first.(right, left)+).length]"
        )),
        json!([2000, 2001, 2000])
    );
    assert_eq!(
        evaluate(&format!(
            "{chain}n.left = first\n(first.(left, right)+).length"
        )),
        json!(2001)
    );
    assert!(
        started.elapsed() < Duration::from_secs(60),
        "{:?}",
        started.elapsed()
    );
}

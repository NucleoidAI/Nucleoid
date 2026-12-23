mod common;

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
    "Nucleoid follows a property to any depth with a transitive path and keeps it live",
    "Nucleoid lists what a list property reaches breadth first and each value once",
    "Nucleoid derives ancestors in a class level rule and rolls back a cycle that a rule rejects",
];
const REFERENCE_TITLE: &str =
    "Nucleoid follows a ring of references around to its start with transitive paths";
const README_TITLE: &str = "Transitive paths keep a site ready as its links change";
const EXAMPLES_TITLE: &str = "Transitive paths list the stations a trip reaches, nearest first";

const CHAIN: &str = "class Person\nc = Person(name=\"c\")\nb = Person(name=\"b\", parent=c)\na = Person(name=\"a\", parent=b)\n";
const UP: &str = "up = p -> p ? [p].concat(up(p.parent)) : []\n";
const CARRY: &str =
    "carry = (p, out) -> p && p not in out ? carry(p.parent, out.concat(p)) : out\n";
const LEVELS: &str =
    "levels = l -> l.length ? l.concat(levels(l.flatMap(n -> n.kids ?? []))) : []\n";
const TREE: &str = "class T\nd = T(name=\"d\")\nc = T(name=\"c\")\nb = T(name=\"b\", kids=[d])\na = T(name=\"a\", kids=[b, c])\n";

struct Counterpart {
    title: &'static str,
    spelling: &'static str,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        spelling: "class Person\nd = Person()\nc = Person(parent=d)\nb = Person()\na = Person(parent=b)\nup = p -> p ? [p].concat(up(p.parent)) : []\nline = up(a)\nassert: line, [a, b]\nb.parent = c\nassert: line, [a, b, c, d]\nc.parent = null\nup(a)",
        before: 103,
        after: 77,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        spelling: "class Part\nbolt = Part()\nspoke = Part()\nfork = Part(parts=[bolt])\nwheel = Part(parts=[spoke])\nframe = Part(parts=[fork])\nbike = Part(parts=[frame, wheel])\nbfs = l -> l.length ? l.concat(bfs(l.flatMap(n -> n.parts ?? []))) : []\ninside = bfs(bike.parts)\nassert: inside, [frame, wheel, fork, spoke, bolt]\nwheel.parts = [bolt, spoke]\ninside.distinct()",
        before: 134,
        after: 95,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        spelling: "class Person\nup = (p, out) -> p && p not in out ? up(p.parent, out.concat(p)) : out\n$Person.ancestors = up($Person.parent, [])\nc = Person()\nb = Person(parent=c)\na = Person(parent=b)\nif a in a.ancestors: throw \"a is its own ancestor\"\nassert: a.ancestors, [b, c]\ntry: c.parent = a catch: assert: [error, c.ancestors], [\"a is its own ancestor\", []]\nd = Person()\nc.parent = d\nb.ancestors",
        before: 135,
        after: 99,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        spelling: "class Player\ncy = Player()\nbo = Player(next=cy)\nana = Player(next=bo)\ncy.next = ana\nup = (p, out) -> p in out ? out : up(p.next, out.concat(p))\nturns = up(ana, [])\nafter = up(ana.next, [])\nassert: [turns, after], [[ana, bo, cy], [bo, cy, ana]]\ndee = Player(next=ana)\ncy.next = dee\n[turns.length, after.length]",
        before: 133,
        after: 97,
    },
    Counterpart {
        title: README_TITLE,
        spelling: "class Page\nabout = Page(live=true)\nhome = Page(links=[about])\nok = (p, seen) -> all d in p.links ?? []: d in seen || d.live && ok(d, seen.concat(d))\nready = ok(home, [])\nassert: ready, true\nabout.links = [home]\nassert: ready, false\nhome.live = true\nready",
        before: 98,
        after: 64,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        spelling: "class Station\ndock = Station()\nmill = Station()\nport = Station(links=[mill, dock])\npark = Station(links=[port])\nmill.links = [park]\nstep = s -> s.concat(s.flatMap(r -> r.links ?? [])).distinct()\nreach = s -> step(s) == s ? s : reach(step(s))\ntrip = reach(park.links)\nassert: trip, [port, mill, dock, park]\nport.links = [mill]\ntrip.length",
        before: 129,
        after: 79,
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

fn path_nodes(source: &str) -> usize {
    parse(source).map_or(0, |statements| {
        format!("{statements:?}").matches("Transitive {").count()
    })
}

fn name(name: &str) -> Expr {
    Expr::Identifier(name.to_string())
}

fn expression(source: &str) -> Expr {
    parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn path(object: Expr, property: &str, repetition: Repetition) -> Expr {
    Expr::Transitive {
        object: Box::new(object),
        property: property.to_string(),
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
            title: "transitive path".to_string(),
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
    assert!(path_nodes(written) > 0, "{written}");
    assert_eq!(path_nodes(spelled), 0, "{spelled}");
    let result = outcome(written);
    assert_eq!(result, outcome(spelled), "{written}");
    result.unwrap_or_else(|error| panic!("{written}: {error}"))
}

fn dependency_set(runtime: &Runtime, key: &NodeKey) -> Vec<String> {
    let mut names: Vec<String> = runtime
        .graph
        .retrieve(key)
        .unwrap_or_else(|| panic!("{key:?} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .map(|name| match name.strip_prefix("obj:") {
            Some(tail) => {
                let digits = tail.chars().take_while(char::is_ascii_digit).count();
                format!("obj:#{}", &tail[digits..])
            }
            None => name,
        })
        .collect();
    names.sort();
    names
}

#[test]
fn only_the_new_cases_write_paths_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(path_nodes(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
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
    assert_eq!(written, 6);
    assert_eq!(assertions, 9);
    assert_eq!(cases, 1771);
}

#[test]
fn every_new_case_runs_as_its_accepted_counterpart() {
    let documents = documents();
    for counterpart in &COUNTERPARTS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == counterpart.title)
            .unwrap_or_else(|| panic!("{} is in its document", counterpart.title));
        assert!(path_nodes(&case.source) > 0, "{}", counterpart.title);
        assert_eq!(path_nodes(counterpart.spelling), 0, "{}", counterpart.title);
        assert_eq!(
            lexer_tokens(&case.source),
            counterpart.after,
            "{}",
            counterpart.title
        );
        assert_eq!(
            lexer_tokens(counterpart.spelling),
            counterpart.before,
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
fn the_new_cases_stand_after_nuc_175_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid rolls back an instance built with named arguments when a label repeats",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid separates named arguments by spaces or line breaks",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Named arguments describe each room without commas",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Named arguments keep a reading list without commas",
            "Counting quantifiers keep every room within its beds",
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
        .split_once("### Transitive property paths\n\n```\n")
        .expect("the language reference documents transitive paths");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[4,4]"));
    for line in [
        "[NUC 179](nuc-0179.md)",
        "name.prop+                             every value prop reaches, nearest first, each once (NUC 179)",
        "name.prop*                             name's value first, then every value prop reaches (NUC 179)",
        "[transitive property paths](../nucleoid.spec.md#transitive-property-paths)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let deletion = reference.find("\n### Null, value, and deletion\n").unwrap();
    let paths = reference.find("\n### Transitive property paths\n").unwrap();
    let receivers = reference
        .find("\n### Implicit receiver properties\n")
        .unwrap();
    let rules = reference.find("\n## 6. Class-Level Rules\n").unwrap();
    assert!(deletion < paths && paths < receivers && receivers < rules);
    assert!(include_str!("../FEATURES.md").contains("[NUC 179](docs/nuc-0179.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 179](nuc-0179.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let counting = specification.find("\n## Counting quantifiers\n").unwrap();
    let membership = specification.find("\n## Membership tests\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## Transitive property paths\n")
        .expect("the specification states transitive paths");
    assert!(counting < before.len() && before.len() < membership);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/transitive_property_paths.rs`"));
    assert!(contract.contains("[NUC 179](docs/nuc-0179.md)"));
}

#[test]
fn each_form_builds_one_node_that_renders_as_written() {
    for (source, object, property, repetition) in [
        ("a.parent+", "a", "parent", Repetition::OneOrMore),
        ("a.parent*", "a", "parent", Repetition::ZeroOrMore),
        ("this.next+", "this", "next", Repetition::OneOrMore),
        ("$P.parent*", "$P", "parent", Repetition::ZeroOrMore),
        ("o.k.parent+", "o.k", "parent", Repetition::OneOrMore),
        ("f(1).up*", "f(1)", "up", Repetition::ZeroOrMore),
        ("xs[0].up+", "xs[0]", "up", Repetition::OneOrMore),
        ("(n ?? o).up+", "(n ?? o)", "up", Repetition::OneOrMore),
        ("a@previous.up*", "a@previous", "up", Repetition::ZeroOrMore),
        ("a.class+", "a", "class", Repetition::OneOrMore),
        ("a.in*", "a", "in", Repetition::ZeroOrMore),
        ("a.self+", "a", "this", Repetition::OneOrMore),
        ("a.elif*", "a", "else", Repetition::ZeroOrMore),
        ("\"s\".length+", "\"s\"", "length", Repetition::OneOrMore),
        ("[1, 2].length*", "[1, 2]", "length", Repetition::ZeroOrMore),
        ("null.up+", "null", "up", Repetition::OneOrMore),
    ] {
        let written = expression(source);
        assert_eq!(
            written,
            path(expression(object), property, repetition),
            "{source}"
        );
        assert_eq!(expression(&written.to_string()), written, "{source}");
    }
    assert_eq!(expression("a.parent+").to_string(), "a.parent+");
    assert_eq!(expression("a.parent*").to_string(), "a.parent*");
    assert_eq!(Repetition::OneOrMore.as_str(), "+");
    assert_eq!(Repetition::ZeroOrMore.as_str(), "*");
    assert_eq!(
        expression("(a.parent+).up*"),
        path(
            path(name("a"), "parent", Repetition::OneOrMore),
            "up",
            Repetition::ZeroOrMore
        )
    );
    for (source, rendered) in [
        ("(a.parent+).length", "(a.parent+).length"),
        ("(a.parent+)[0]", "(a.parent+)[0]"),
        ("(a.parent+)(1)", "(a.parent+)(1)"),
        ("(a.parent+)@previous", "(a.parent+)@previous"),
        ("(a.parent+).up*", "(a.parent+).up*"),
        ("-a.parent+", "-(a.parent+)"),
        ("!a.parent*", "!(a.parent*)"),
        ("typeof a.parent+", "typeof (a.parent+)"),
        ("sum of a.parent*", "sum of (a.parent*)"),
        ("delete a.parent+", "delete (a.parent+)"),
        ("(a.parent+) + 1", "(a.parent+)+1"),
        ("1 + a.parent+", "1+(a.parent+)"),
        ("a.parent* * 2", "(a.parent*)*2"),
        ("a.parent+ ** 2", "(a.parent+)**2"),
        ("2 ** a.parent+", "2**(a.parent+)"),
        ("a.parent+ == b", "(a.parent+)==b"),
        ("a.parent+ && c", "a.parent+&&c"),
        ("c || a.parent*", "c||a.parent*"),
        ("a.parent+ ?? c", "(a.parent+??c)"),
        ("(x in a.parent+)", "(x in a.parent+)"),
        ("((a.parent+) in xs)", "((a.parent+) in xs)"),
        ("((a.parent+) not in xs)", "((a.parent+) not in xs)"),
        ("(x not in a.parent*)", "(x not in a.parent*)"),
        ("((a.parent+) is w)", "((a.parent+) is w)"),
        ("((a.parent*) is not w)", "((a.parent*) is not w)"),
        ("((a.parent+) is 1)", "(a.parent+)==1"),
        ("(x is a.parent+)", "x==(a.parent+)"),
        ("(-a.parent+) + 1", "-(a.parent+)+1"),
        ("(2 * a.parent+) + 1", "2*(a.parent+)+1"),
        ("(2 ** a.parent+) + 1", "2**(a.parent+)+1"),
        ("[a.parent+, a.parent*]", "[a.parent+,a.parent*]"),
        ("f(a.parent+)", "f(a.parent+)"),
        ("(all z in a.parent+: z)", "(all z in a.parent+:z)"),
        (
            "(exactly (a.parent+) z in a.parent*: z)",
            "(exactly (a.parent+) z in a.parent*:z)",
        ),
    ] {
        let written = expression(source);
        assert_eq!(written.to_string(), rendered, "{source}");
        assert_eq!(expression(rendered), written, "{source}");
    }
}

const ROUND_TRIP_PRELUDE: &str =
    "n = 2\no = {k: 1, j: [3]}\nxs = [o]\na = o\nc = false\nclass C\nf = v -> o\n";

const ROUND_TRIP_CONTEXTS: [&str; 75] = [
    "PATH",
    "-PATH",
    "+PATH",
    "!PATH",
    "not PATH",
    "typeof PATH",
    "sum of PATH",
    "max of PATH",
    "min of PATH",
    "mode of PATH",
    "delete PATH",
    "why PATH",
    "affects PATH",
    "stated PATH",
    "derived PATH",
    "(PATH) + 1",
    "(-PATH) + 1",
    "(!PATH) == c",
    "(typeof PATH) + 1",
    "(sum of PATH) + 1",
    "(delete PATH) + 1",
    "(2 * (PATH)) + 1",
    "(2 - (PATH)) - 1",
    "(2 ** PATH) + 1",
    "1 + PATH",
    "(PATH) * 2",
    "2 * PATH",
    "(PATH) - 1",
    "1 - PATH",
    "(PATH) / 2",
    "(PATH) % 2",
    "(PATH) ** 2",
    "2 ** PATH",
    "PATH == []",
    "[] == PATH",
    "PATH != []",
    "PATH < 1",
    "1 < PATH",
    "PATH >= 1",
    "PATH && c",
    "c && PATH",
    "PATH || c",
    "c || PATH",
    "PATH ?? 1",
    "1 ?? PATH",
    "1 in PATH",
    "PATH in xs",
    "1 not in PATH",
    "(PATH) not in xs",
    "((PATH) is w)",
    "((PATH) is not w)",
    "((PATH) is 1)",
    "(1 is not PATH)",
    "PATH ? 1 : 2",
    "c ? PATH : 2",
    "c ? 1 : PATH",
    "(PATH).length",
    "(PATH)[0]",
    "(PATH)(1)",
    "(PATH)@previous",
    "(PATH).k+",
    "(PATH).j*",
    "(PATH).value",
    "[PATH]",
    "[PATH, 1]",
    "[1, PATH]",
    "f(PATH)",
    "f(PATH, 1)",
    "{k: PATH}",
    "{k: PATH, j: 1}",
    "(all z in PATH: z)",
    "(any z in PATH: z)",
    "(exactly 1 z in PATH: z)",
    "(exactly (PATH) z in xs: z)",
    "`${PATH}`",
];

fn round_trip_paths() -> Vec<String> {
    let objects = [
        "a",
        "o.k",
        "f(1)",
        "xs[0]",
        "this",
        "$C",
        "null",
        "\"s\"",
        "[1, 2]",
        "C",
        "(n ?? o)",
        "(c ? o : a)",
        "({k: o})",
        "a@previous",
        "(a.k+)",
    ];
    let mut paths = Vec::new();
    for object in objects {
        for property in ["k", "class", "length"] {
            for suffix in ["+", "*"] {
                paths.push(format!("{object}.{property}{suffix}"));
            }
        }
    }
    paths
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

fn takes_a_stage(written_path: &str) -> bool {
    !["this.", "null.", "\"s\".", "[1, 2]."]
        .iter()
        .any(|object| written_path.starts_with(object))
}

#[test]
fn every_path_reads_back_as_the_same_path() {
    let paths = round_trip_paths();
    let mut covered = 0;
    let mut failures = Vec::new();
    for written_path in &paths {
        for context in ROUND_TRIP_CONTEXTS {
            let staged = ["why ", "affects ", "stated ", "derived "]
                .iter()
                .any(|stage| context.starts_with(stage));
            if staged && !takes_a_stage(written_path) {
                assert!(
                    path_nodes(&format!(
                        "{ROUND_TRIP_PRELUDE}r = {}\nr",
                        context.replace("PATH", written_path)
                    )) <= 1
                );
                continue;
            }
            let source = format!(
                "{ROUND_TRIP_PRELUDE}r = {}\nr",
                context.replace("PATH", written_path)
            );
            let written = match parse(&source).map(|statements| assigned_value(&statements)) {
                Ok(Some(written)) if format!("{written:?}").contains("Transitive {") => written,
                other => {
                    failures.push(format!("no path: {source:?} {other:?}"));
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
    assert_eq!((paths.len(), covered), (90, 6654));
}

#[test]
fn paths_list_reached_values_breadth_first_and_each_once() {
    let breadth = same_run(
        &format!("{TREE}(a.kids+).map(t -> t.name)"),
        &format!("{TREE}{LEVELS}levels(a.kids).map(t -> t.name)"),
    );
    assert_eq!(breadth, json!(["b", "c", "d"]));
    assert_eq!(
        same_run(
            &format!("{TREE}(a.kids*).map(t -> t.name)"),
            &format!("{TREE}{LEVELS}levels([a]).map(t -> t.name)"),
        ),
        json!(["a", "b", "c", "d"])
    );
    let diamond = format!("{TREE}c.kids = [d]\n");
    assert_eq!(
        same_run(
            &format!("{diamond}(a.kids+).map(t -> t.name)"),
            &format!("{diamond}{LEVELS}levels(a.kids).distinct().map(t -> t.name)"),
        ),
        json!(["b", "c", "d"])
    );
    assert_eq!(
        evaluate(&format!("{diamond}{LEVELS}levels(a.kids).map(t -> t.name)")),
        json!(["b", "c", "d", "d"])
    );
    let ring = format!("{CHAIN}c.parent = a\n");
    assert_eq!(
        same_run(
            &format!("{ring}[(a.parent+).map(p -> p.name), (a.parent*).map(p -> p.name)]"),
            &format!(
                "{ring}{CARRY}[carry(a.parent, []).map(p -> p.name), carry(a, []).map(p -> p.name)]"
            ),
        ),
        json!([["b", "c", "a"], ["a", "b", "c"]])
    );
    let looped = "class Person\na = Person(name=\"a\")\na.parent = a\n";
    assert_eq!(
        same_run(
            &format!("{looped}[(a.parent+).length, (a.parent*).length]"),
            &format!("{looped}{CARRY}[carry(a.parent, []).length, carry(a, []).length]"),
        ),
        json!([1, 1])
    );
    let back = "class Person\nb = Person()\na = Person(parent=b)\nb.parent = a\n";
    assert_eq!(evaluate(&format!("{back}(a.parent*).length")), json!(2));
    assert_eq!(
        evaluate(&format!(
            "{CHAIN}b.parent = null\n[(a.parent+).length, (a.parent*).length]"
        )),
        json!([1, 2])
    );
    assert_eq!(
        evaluate(&format!(
            "{TREE}a.kids = [null, b, null, c]\n(a.kids+).map(t -> t.name)"
        )),
        json!(["b", "c", "d"])
    );
    assert_eq!(
        evaluate(
            "class N\nz = N(v=1)\ny = N(kids=[z, [1, 2], null, z, 5, \"s\"])\nx = N(kids=[y, z])\n(x.kids+).length"
        ),
        json!(5)
    );
    assert_eq!(
        evaluate(
            "class N\nz = N(v=1)\ny = N(kids=[z, [1, 2], null, z, 5, \"s\"])\nx = N(kids=[y, z])\n(x.kids+)[2]"
        ),
        json!([1, 2])
    );
    assert_eq!(
        evaluate("o = {links: [{n: 1}, {n: 1}]}\n[(o.links+).length, o.links.distinct().length]"),
        json!([2, 1])
    );
    assert_eq!(
        evaluate("o = {links: [1, 1, \"1\", [1], [1], true, 2]}\n[o.links+, o.links.distinct()]"),
        json!([[1, "1", [1], true, 2], [1, "1", [1], true, 2]])
    );
    assert_eq!(
        evaluate(
            "f = v -> v\no = {links: [0 / 0, 0 / 0, f, f, /a/, /a/]}\n[(o.links+).length, o.links.distinct().length]"
        ),
        json!([6, 6])
    );
    assert_eq!(
        evaluate(
            "class N\nb = N()\na = N(k=[b, 0 / 0])\nb.k = [a, 0 / 0]\n[(a.k+).length, (a.k*).length]"
        ),
        json!([5, 4])
    );
    assert_eq!(
        evaluate("[\"abc\".length+, \"abc\".length*, [1, 2].length+, [1, 2].length*]"),
        json!([[3], ["abc", 3], [2], [[1, 2], 2]])
    );
    assert_eq!(
        evaluate("five = 5\n[five.parent+, five.parent*]"),
        json!([[], [5]])
    );
    assert_eq!(
        evaluate("class P\nP()\nP()\n[P.length+, P.length* == [P, 2]]"),
        json!([[2], true])
    );
    assert_eq!(
        evaluate("class P\nP()\nx = P.length+\ny = [P.length]\nP()\n[x, y]"),
        json!([[2], [2]])
    );
    assert_eq!(
        evaluate("n = null\no = {}\n[n.parent+, n.parent*, o.missing.parent+, o.missing.parent*]"),
        json!([[], [], [], []])
    );
    assert_eq!(
        evaluate(&format!(
            "{CHAIN}xs := a.parent+\nxs.push(1)\n[xs.length, (a.parent+).length]"
        )),
        json!([3, 2])
    );
}

#[test]
fn paths_stay_live_and_depend_on_every_link_they_read() {
    let mut runtime = Runtime::new();
    assert_eq!(
        outcome_in(
            &mut runtime,
            &format!("{CHAIN}line = a.parent+\nline.map(p -> p.name)")
        ),
        Ok(json!(["b", "c"]))
    );
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("line")),
        ["a", "a.parent", "b.parent", "c.parent"]
    );
    outcome_in(&mut runtime, "b.parent = null").unwrap();
    assert_eq!(
        dependency_set(&runtime, &NodeKey::variable("line")),
        ["a", "a.parent", "b.parent"]
    );
    assert_eq!(
        outcome_in(&mut runtime, "c.parent = Person(name=\"x\")\nline.length"),
        Ok(json!(1))
    );
    assert_eq!(
        outcome_in(
            &mut runtime,
            "b.parent = c\nd = Person(name=\"d\")\nc.parent.parent = d\nline.map(p -> p.name)"
        ),
        Ok(json!(["b", "c", "x", "d"]))
    );
    let source = format!(
        "{CHAIN}above = a.parent+\nx = a.parent.parent.parent\nc.parent = null\n[above.length, x]"
    );
    assert_eq!(evaluate(&source), json!([2, null]));
    assert_eq!(
        evaluate(&format!(
            "{CHAIN}above = a.parent+\nx = a.parent.parent.parent\n[above.length, x]"
        )),
        json!([2, null])
    );
    assert_eq!(
        same_run(
            &format!(
                "{CHAIN}ancestors = a.parent+\nd = Person(name=\"d\")\nc.parent = d\nancestors.map(p -> p.name)"
            ),
            &format!(
                "{CHAIN}{UP}ancestors = up(a.parent)\nd = Person(name=\"d\")\nc.parent = d\nancestors.map(p -> p.name)"
            ),
        ),
        json!(["b", "c", "d"])
    );
    assert_eq!(
        evaluate(&format!(
            "{CHAIN}line = a.parent*\n(why line).map(s -> s.node)"
        )),
        json!(["line", "a", "a.parent", "b.parent"])
    );
    assert_eq!(
        evaluate(&format!("{CHAIN}line = a.parent*\n(why line)[0].rule")),
        json!("line = a.parent*")
    );
    assert_eq!(
        evaluate(
            "class P\n$P.up = $P.parent+\nc = P()\nb = P(parent=c)\na = P(parent=b)\n(why a.up)[0].rule"
        ),
        json!("$P.up = $P.parent+")
    );
}

#[test]
fn class_level_rules_hold_paths_without_a_circular_dependency() {
    let ring = "class Person\n$Person.ancestors = $Person.parent+\nc = Person(name=\"c\")\nb = Person(name=\"b\", parent=c)\na = Person(name=\"a\", parent=b)\n";
    assert_eq!(
        same_run(
            &format!(
                "{ring}c.parent = a\n[a.ancestors, b.ancestors, c.ancestors].map(l -> l.map(p -> p.name))"
            ),
            &format!(
                "class Person\n{CARRY}$Person.ancestors = carry($Person.parent, [])\nc = Person(name=\"c\")\nb = Person(name=\"b\", parent=c)\na = Person(name=\"a\", parent=b)\nc.parent = a\n[a.ancestors, b.ancestors, c.ancestors].map(l -> l.map(p -> p.name))"
            ),
        ),
        json!([["b", "c", "a"], ["c", "a", "b"], ["a", "b", "c"]])
    );
    assert_eq!(
        failure(
            "class Person\n$Person.ancestors = $Person.parent ? [$Person.parent].concat($Person.parent.ancestors) : []\nc = Person()\nb = Person(parent=c)\na = Person(parent=b)\nc.parent = a\na.ancestors.length"
        ),
        "TypeError: Circular Dependency (line 6, column 1)"
    );
    assert_eq!(
        failure("class P\n$P.x = $P.x+\nP()\n1"),
        failure("class P\n$P.x = $P.x\nP()\n1")
    );
    assert_eq!(
        tree("class Person\n$Person.up = .parent+\n$Person.line = .parent*"),
        tree("class Person\n$Person.up = $Person.parent+\n$Person.line = $Person.parent*")
    );
    assert_eq!(
        evaluate(&format!(
            "{CHAIN}$Person.depth = ($Person.parent+).length\n[a.depth, b.depth, c.depth]"
        )),
        json!([2, 1, 0])
    );
    assert_eq!(
        same_run(
            &format!(
                "{CHAIN}$Person.line = $Person.parent*\nd = Person(name=\"d\")\nc.parent = d\na.line.map(p -> p.name)"
            ),
            &format!(
                "{CHAIN}{UP}$Person.line = up($Person)\nd = Person(name=\"d\")\nc.parent = d\na.line.map(p -> p.name)"
            ),
        ),
        json!(["a", "b", "c", "d"])
    );
}

#[test]
fn failed_statements_roll_back_and_suppose_and_value_keep_their_meaning() {
    let mut runtime = Runtime::new();
    checked(&mut runtime, CHAIN);
    checked(&mut runtime, "line = a.parent*");
    assert_eq!(
        checked(
            &mut runtime,
            "try: c.parent = Person(); assert: line.length, 4; throw \"x\" catch: assert: error, \"x\"\nline.length"
        ),
        json!(3)
    );
    assert_eq!(
        checked(
            &mut runtime,
            "suppose: c.parent = a; assert: [line.map(p -> p.name), (a.parent+).map(p -> p.name)], [[\"a\", \"b\", \"c\"], [\"b\", \"c\", \"a\"]]\n[line.length, (a.parent+).length]"
        ),
        json!([3, 2])
    );
    assert_eq!(
        checked(
            &mut runtime,
            "x = (a.parent+).value\nd = Person()\nc.parent = d\n[x.length, (a.parent+).length, line.length]"
        ),
        json!([2, 3, 4])
    );
    assert_eq!(
        evaluate(&format!(
            "{CHAIN}r = suppose c.parent = a:\n    (a.parent+).length\n[r, (a.parent+).length]"
        )),
        json!([3, 2])
    );
    assert_eq!(
        evaluate(&format!(
            "{CHAIN}line = a.parent+\ntry:\n    b.parent = Person(name=\"x\")\n    nothere.y = 1\ncatch:\n    0\nline.map(p -> p.name)"
        )),
        json!(["b", "c"])
    );
}

#[test]
fn the_object_operand_reads_as_any_operand() {
    assert_eq!(
        failure("x = nothere.parent+\nx"),
        failure("x = nothere.parent\nx")
    );
    assert_eq!(
        failure("nothere.parent*"),
        "ReferenceError: nothere is not defined (line 1, column 1)"
    );
    assert_eq!(evaluate("n = null\nx = n.parent+\nx"), json!(null));
    assert_eq!(evaluate("n = null\nx = n.parent\nx"), json!(null));
    assert_eq!(
        evaluate("n = null\n[n.parent+, n.parent*]"),
        json!([[], []])
    );
    assert_eq!(
        evaluate("o = {}\nx = o.missing.parent+\n[x, o.missing.parent*]"),
        json!([[], []])
    );
    assert_eq!(
        failure("f = () -> nothere\nf().parent+"),
        failure("f = () -> nothere\nf().parent")
    );
    assert_eq!(
        evaluate(
            "class N\nc = N()\nb = N(next=c)\nr = N(next=b).next*\n[r.length, (N(next=b).next+).length, N.length]"
        ),
        json!([3, 2, 4])
    );
}

#[test]
fn errors_are_those_of_an_operand_in_the_same_place() {
    for (written, spelled, path_error, call_error) in [
        (
            "a.parent+ = 1",
            "f() = 1",
            "SyntaxError: Cannot assign to a.parent+",
            "SyntaxError: Cannot assign to f()",
        ),
        (
            "delete a.parent+",
            "delete f()",
            "SyntaxError: Cannot delete a.parent+",
            "SyntaxError: Cannot delete f()",
        ),
        (
            "x = a.parent+@previous\nx",
            "x = f()@previous\nx",
            "TypeError: State versions require a variable or object property",
            "TypeError: State versions require a variable or object property",
        ),
        (
            "a.parent+ |> why",
            "f() |> why",
            "TypeError: Cannot explain a.parent+",
            "TypeError: Cannot explain f()",
        ),
    ] {
        let prelude = format!("{CHAIN}f = () -> [b]\n");
        assert!(tree(&format!("{prelude}{written}")).len() > 1, "{written}");
        assert_eq!(
            settled(&format!("{prelude}{written}")),
            Err(path_error.to_string()),
            "{written}"
        );
        assert_eq!(
            settled(&format!("{prelude}{spelled}")),
            Err(call_error.to_string()),
            "{spelled}"
        );
    }
    assert_eq!(
        evaluate(&format!("{CHAIN}`${{a.parent+}}`")),
        json!("[object b],[object c]")
    );
    assert_eq!(evaluate("`${[1, 2]}`"), json!("1,2"));
}

#[test]
fn f_strings_and_string_templates_interpolate_a_path_as_the_same_list() {
    for (written, listed) in [
        ("f\"{a.parent+}\"", "f\"{[b, c]}\""),
        (
            "f\"{a.parent*} and {(a.parent+).length}\"",
            "f\"{[a, b, c]} and {[b, c].length}\"",
        ),
        ("\"${a.parent+}\"", "\"${[b, c]}\""),
        ("x = a.parent*\n\"$x\"", "x = [a, b, c]\n\"$x\""),
    ] {
        let written = format!("{CHAIN}{written}");
        let listed = format!("{CHAIN}{listed}");
        assert!(path_nodes(&written) > 0, "{written}");
        assert_eq!(path_nodes(&listed), 0, "{listed}");
        assert_eq!(settled(&written), settled(&listed), "{written}");
    }
}

#[test]
fn paths_stand_wherever_an_operand_stands() {
    for (written, spelled) in [
        ("a.parent+", "up(a.parent)"),
        ("x = a.parent+\nx", "x = up(a.parent)\nx"),
        ("x := a.parent*\nx", "x := up(a)\nx"),
        (
            "def f(p):\n    return p.parent+\nf(a)",
            "def f(p):\n    return up(p.parent)\nf(a)",
        ),
        (
            "assert: a.parent+, [b, c]\n1",
            "assert: up(a.parent), [b, c]\n1",
        ),
        (
            "g = (x, y) -> x.concat(y)\ng(a.parent+, a.parent*)",
            "g = (x, y) -> x.concat(y)\ng(up(a.parent), up(a))",
        ),
        ("[a.parent+, a.parent*]", "[up(a.parent), up(a)]"),
        (
            "o = {k: a.parent+, j: a.parent*}\n[o.k, o.j]",
            "o = {k: up(a.parent), j: up(a)}\n[o.k, o.j]",
        ),
        (
            "r = 0\nif a.parent+: r = 1\nr",
            "r = 0\nif up(a.parent): r = 1\nr",
        ),
        (
            "r = 0\nif false:\n    r = 1\nelif a.parent+:\n    r = 2\nr",
            "r = 0\nif false:\n    r = 1\nelif up(a.parent):\n    r = 2\nr",
        ),
        (
            "k = 0\nwhile (a.parent*).length > k: k += 1\nk",
            "k = 0\nwhile up(a).length > k: k += 1\nk",
        ),
        ("a.parent+ ? 1 : 2", "up(a.parent) ? 1 : 2"),
        (
            "n = []\nfor p in a.parent+: n.push(p.name)\nn",
            "n = []\nfor p in up(a.parent): n.push(p.name)\nn",
        ),
        (
            "n = 0\nfor p in a.parent* if p.name != \"b\":\n    n += 1\nn",
            "n = 0\nfor p in up(a) if p.name != \"b\":\n    n += 1\nn",
        ),
        (
            "all p in a.parent+: p.name != \"a\"",
            "all p in up(a.parent): p.name != \"a\"",
        ),
        (
            "any p in a.parent*: p.name == \"a\"",
            "any p in up(a): p.name == \"a\"",
        ),
        (
            "exactly 1 p in a.parent*: p.name == \"b\"",
            "exactly 1 p in up(a): p.name == \"b\"",
        ),
        (
            "`${a.parent+} and ${(a.parent*).length}`",
            "`${up(a.parent)} and ${up(a).length}`",
        ),
        (
            "$Person.line = $Person.parent*\na.line.map(p -> p.name)",
            "$Person.line = up($Person)\na.line.map(p -> p.name)",
        ),
        (
            "class Box:\n    def f(p):\n        return p.parent+\nBox().f(a)",
            "class Box:\n    def f(p):\n        return up(p.parent)\nBox().f(a)",
        ),
        ("h = (p) => p.parent*\nh(b)", "h = (p) => up(p)\nh(b)"),
        (
            "h = lambda p: p.parent+\nh(a)",
            "h = lambda p: up(p.parent)\nh(a)",
        ),
        (
            "h = function(p) { return p.parent+ }\nh(a)",
            "h = function(p) { return up(p.parent) }\nh(a)",
        ),
        ("[p.name for p in a.parent*]", "[p.name for p in up(a)]"),
        ("a.parent+ == [b, c]", "up(a.parent) == [b, c]"),
        ("a.parent+ != []", "up(a.parent) != []"),
        ("a.parent+ && 1", "up(a.parent) && 1"),
        ("a.parent+ || 1", "up(a.parent) || 1"),
        ("a.parent+ ?? 1", "up(a.parent) ?? 1"),
        ("a.parent+ ** 2", "up(a.parent) ** 2"),
        (
            "[b in a.parent+, a in a.parent+, a in a.parent*]",
            "[b in up(a.parent), a in up(a.parent), a in up(a)]",
        ),
        (
            "[c not in a.parent+, a not in a.parent+]",
            "[c not in up(a.parent), a not in up(a.parent)]",
        ),
        ("a.parent+.length", "up(a.parent).length"),
        ("(a.parent+)[1].name", "up(a.parent)[1].name"),
        (
            "r = suppose c.parent = Person(name=\"d\"):\n    (a.parent+).length\nr",
            "r = suppose c.parent = Person(name=\"d\"):\n    up(a.parent).length\nr",
        ),
        (
            "class Q\nq = Q(up=a.parent+, n=1)\n[q.up, q.n]",
            "class Q\nq = Q(up=up(a.parent), n=1)\n[q.up, q.n]",
        ),
        ("sum of (a.parent*).map(p -> 1)", "sum of up(a).map(p -> 1)"),
    ] {
        same_run(
            &format!("{CHAIN}{written}"),
            &format!("{CHAIN}{UP}{spelled}"),
        );
    }
}

#[test]
fn methods_read_paths_over_their_receivers() {
    for (written, expected) in [
        ("class P:\n    def up() => .parent+\n", json!(2)),
        (
            "class P:\n    def up():\n        return this.parent+\n",
            json!(2),
        ),
        (
            "class P:\n    def up(self):\n        return self.parent+\n",
            json!(2),
        ),
    ] {
        assert_eq!(
            evaluate(&format!(
                "{written}c = P()\nb = P(parent=c)\na = P(parent=b)\na.up().length"
            )),
            expected,
            "{written}"
        );
    }
}

const U_PROGRAMS: [(&str, &str, &str); 27] = [
    ("", "(a.parent+\n-1)", "null"),
    ("$Person.n = $Person.parent+.length\n", "a.n", "null"),
    ("", "a.parent + 1", "null"),
    ("", "a.parent* 2", "null"),
    ("", "`${a.parent}`", "\"[object b]\""),
    ("parent = 1\n", "parent+ 1", "2"),
    ("", "[a.parent+\nb]", "[null]"),
    ("", "a.parent+[0]", "null"),
    ("", "a.parent+ +1", "null"),
    ("", "a.parent+-1", "null"),
    ("", "a.parent+!a", "null"),
    ("", "a.parent+(1)", "null"),
    ("", "a.parent*(2)", "null"),
    ("", "a.parent+\"x\"", "\"[object b]x\""),
    ("", "a.parent+.5", "null"),
    ("f = v -> v\n", "f(a.parent+\n1)", "null"),
    ("x = 1\n", "a.parent+ why x", "null"),
    ("", "a.parent+ not true", "null"),
    ("", "a.parent+ new Person()", "null"),
    ("", "a.parent+ [b]", "null"),
    ("", "a.parent+ {}", "null"),
    ("", "a.parent+/x/", "null"),
    ("", "a.parent*-1", "null"),
    ("x = 2\n", "a.parent* x", "null"),
    ("", "a.parent+`t`", "\"[object b]t\""),
    ("", "a.parent+ $Person", "null"),
    (
        "class Box:\n    def f():\n        return this.parent+.length\nq = Box()\nq.parent = 2\nq.length = 3\n",
        "q.f()",
        "5",
    ),
];

#[test]
fn the_accepted_readings_of_a_following_operand_stay() {
    for (setup, line, expected) in U_PROGRAMS {
        let program = format!("{CHAIN}{setup}{line}");
        assert_eq!(path_nodes(&program), 0, "{program}");
        let expected: serde_json::Value = serde_json::from_str(expected).unwrap();
        assert_eq!(evaluate(&program), expected, "{program}");
        let mixed = format!("{CHAIN}{setup}got = {line}\ny = a.parent+\n[got, y.length]");
        let accepted = format!("{CHAIN}{setup}got = {line}\ny = [b, c]\n[got, y.length]");
        assert_eq!(path_nodes(&mixed), 1, "{mixed}");
        assert_eq!(path_nodes(&accepted), 0, "{accepted}");
        assert_eq!(outcome(&mixed), outcome(&accepted), "{mixed}");
    }
    assert_eq!(evaluate("xs = [\n    1 +\n    2\n]\nxs"), json!([3]));
    assert_eq!(
        evaluate(&format!(
            "{CHAIN}xs = [\n    a.parent+\n    b\n]\nxs.length"
        )),
        json!(1)
    );
    let named = format!("{CHAIN}class Q\nq = Q(up=a.parent+ n=1)\nq.up");
    assert_eq!(path_nodes(&named), 0);
    assert_eq!(
        failure(&named),
        "SyntaxError: Cannot assign to a.parent+n (line 6, column 1)"
    );
    assert_eq!(
        evaluate(&format!(
            "{CHAIN}xs = [[b, c]]\n[(a.parent+) not in xs, (a.parent+) in xs]"
        )),
        json!([false, true])
    );
}

#[test]
fn malformed_paths_report_where_the_parser_stops() {
    for (source, error) in [
        (
            "a = {}\na.parent +\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\na.parent++\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\na.class +\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\na.undefined +\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\nx = a.null     +\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\nx = a.null\t\t\t\t\t+\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\nx = a.null/*a*/+\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\nx = a.None     *\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\nx = a.null+\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\nx = a.None*\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\nx = a.undefined+\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\ny = a.parent+\nx = a.null     +\n",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
        ),
        (
            "a = {}\ny = a.parent+\nx = a.null\t\t\t\t\t+\n",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
        ),
        (
            "a = {}\ny = a.parent+\nx = a.null/*a*/+\n",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
        ),
        (
            "a = {}\ny = a.parent+\nx = a.None     *\n",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
        ),
        (
            "a = {}\ny = a.parent+\nx = a.null+\n",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
        ),
        (
            "a = {}\ny = a.parent+\nx = a.undefined*\n",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
        ),
        (
            "a = {}\nx = (a.parent\n             +)\nx\n",
            "SyntaxError: Unexpected ')' (line 3, column 15)",
        ),
        (
            "a = {}\nx = a.parent+\ny = a.parent +\n",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
        ),
        (
            "a = {}\nx = a.parent+\ny = a.class +\n",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
        ),
        (
            "a = {}\nx = a.parent+\ny = (a.parent)+\n",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
        ),
        (
            "a = {}\nx = a.parent+\ny = a.value+\n",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
        ),
        (
            "a = {}\nx = a.parent+\ny = (a.parent\n             +)\n",
            "SyntaxError: Unexpected ')' (line 4, column 15)",
        ),
        (
            "a = {}\n(a.parent)+\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\na[\"parent\"]+\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {p: 1}\na.parent()+\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\na.value+\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "xs = [1]\nxs.map(.value+)\n",
            "SyntaxError: Unexpected '.' (line 2, column 9)",
        ),
        (
            "a = {}\n`${a.parent+`\n",
            "SyntaxError: Unterminated template expression (line 2, column 1)",
        ),
        (
            "a = {}\na.parent+ (1, )\n",
            "SyntaxError: Expected ')' but found ',' (line 2, column 13)",
        ),
        (
            "a = {}\na.parent+[\n",
            "SyntaxError: Unexpected end of input (line 3, column 1)",
        ),
        (
            "a = {}\na.parent**\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "a = {}\nxs = []\na.parent+ not in xs\n",
            "SyntaxError: Unexpected keyword 'in' (line 3, column 18)",
        ),
        (
            "class P\na = P()\na.parent+ += 1\n",
            "SyntaxError: Unexpected '+=' (line 3, column 14)",
        ),
        (
            "a = {}\nx = a.parent +\nx\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "class P\nb = P()\na = P(parent=b)\n{k: a.parent+, m: 1}.k.length\n",
            "SyntaxError: Unexpected ':' (line 4, column 5)",
        ),
        (
            "a = {}\na.parent+ )\n",
            "SyntaxError: Unexpected ')' (line 2, column 11)",
        ),
        (
            "x = )\ny = a.parent+\n",
            "SyntaxError: Unexpected ')' (line 1, column 5)",
        ),
        (
            "a = {}\nx = a.parent+\ny = )\n",
            "SyntaxError: Unexpected ')' (line 3, column 5)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
    }
    let long = format!(
        "class N\na = N()\na.k = a\nr = a{}\nr.length",
        ".k+".repeat(200)
    );
    assert_eq!(
        syntax_error(&long),
        "SyntaxError: Expression has too many parts (line 4, column 390)"
    );
    let fitting = format!(
        "class N\na = N()\na.k = a\nr = a{}\nr.length",
        ".k+".repeat(100)
    );
    assert_eq!(evaluate(&fitting), json!(0));
}

#[test]
fn every_parse_pass_reads_paths() {
    for (written, expected) in [
        ("a.kin is (a.parent+).length\na.kin", json!(2)),
        (
            "a.kind is ancestor\nk = 0\nwhile (a.parent+).length > k: k += 1\n[k, a.kind]",
            json!([2, "ancestor"]),
        ),
        (
            "[p.name for p in a.parent* if p.name != \"b\"]",
            json!(["a", "c"]),
        ),
        ("(a.parent*).map(.name)", json!(["a", "b", "c"])),
        ("[(a.parent*).filter(> 2).length]", json!([0])),
        ("[x for x in 0..<(a.parent+).length]", json!([0, 1])),
        ("o = {1: a.parent+}\no[\"1\"].length", json!(2)),
        (
            "line = a.parent+\n(line |> why |> isolated |> nodes).length",
            json!(0),
        ),
        ("exactly 2 p in a.parent*: p.name != \"c\"", json!(true)),
        (
            "xs = [\n    (a.parent+)\n    2\n]\n[xs.length, xs[0].length]",
            json!([2, 2]),
        ),
        (
            "xs = [\n    a.parent+.length\n    a.parent*.length\n]\nxs",
            json!([2, 3]),
        ),
        (
            "$Person.up = .parent+\n[a.up.length, b.up.length]",
            json!([2, 1]),
        ),
        (
            "class Q\nq = Q(up=(a.parent+) n=1)\n[q.up.length, q.n]",
            json!([2, 1]),
        ),
        (
            "class Box:\n    def f(self, p):\n        return p.parent*\nBox().f(a).length",
            json!(3),
        ),
        (
            "f = x -> x\nf(a.parent+\n)",
            json!([{"id": "b", "name": "b", "parent": {"id": "c", "name": "c"}}, {"id": "c", "name": "c"}]),
        ),
    ] {
        let program = format!("{CHAIN}{written}");
        assert!(path_nodes(&program) > 0, "{program}");
        assert_eq!(evaluate(&program), expected, "{program}");
    }
}

#[test]
fn the_object_and_the_property_are_any_that_a_member_access_takes() {
    assert_eq!(
        evaluate(
            "class P\nb = P()\na = P(next=b)\nb.next = a\na.class = b\nb.class = a\n[(a.class+).length, (a.next*).length]"
        ),
        json!([2, 2])
    );
    assert_eq!(
        evaluate(&format!(
            "{CHAIN}g = () -> a\n[((a.parent+)[0].parent+).length, g().parent*.length]"
        )),
        json!([1, 3])
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "nucleoid-transitive-property-paths-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_read_paths() {
    let file = SourceFile::new("file");
    let program = format!(
        "{CHAIN}line = a.parent+\nd = Person(name=\"d\")\nc.parent = d\nline.map(p -> p.name)"
    );
    let spelled = format!(
        "{CHAIN}{UP}line = up(a.parent)\nd = Person(name=\"d\")\nc.parent = d\nline.map(p -> p.name)"
    );
    for (options, expected) in [
        (&[][..], "b,c,d\n"),
        (&["--json"][..], "[\"b\",\"c\",\"d\"]\n"),
    ] {
        let written = file.run(&program, options);
        let accepted = file.run(&spelled, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(written.stderr.is_empty(), "{options:?} {written:?}");
        assert_eq!(written.stdout, accepted.stdout, "{options:?}");
        assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
    }
    let graphed = format!("{CHAIN}line = a.parent+\nb.parent = null\nline");
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(&graphed, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        assert!(
            graph.contains("  line [variable]\n    reads    a, a.parent, b.parent\n"),
            "{graph}"
        );
    }
    let failed = file.run("a = {}\nline = a.parent+ )\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "SyntaxError: Unexpected ')' (line 2, column 18)\n"
    );
    let session = format!(
        "{UP}{CHAIN}names = []\nfor p in a.parent+:\n    names.push(p.name)\n\nnames\nr = 0\nif a.parent*\n    r = 1\n\nr\nline = a.parent+\nline.length\nc.parent = Person(name=\"d\")\nline.length\na.parent+ )\n.exit\n"
    );
    let accepted_session = format!(
        "{UP}{CHAIN}names = []\nfor p in up(a.parent):\n    names.push(p.name)\n\nnames\nr = 0\nif up(a)\n    r = 1\n\nr\nline = up(a.parent)\nline.length\nc.parent = Person(name=\"d\")\nline.length\nup(a.parent) )\n.exit\n"
    );
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let (names, last) = if options.contains(&"--json") {
                ("\n[\"b\",\"c\"]\n", "\n3.0\n")
            } else {
                ("\nb,c\n", "\n3\n")
            };
            assert!(stdout.contains(names), "{options:?} {stdout}");
            assert!(stdout.ends_with(last), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Unexpected ')' (line 1, column 11)\n",
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.179.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-179-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(path_nodes(&record.code) > 0, "{}", record.id);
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
    let program = parse_program("r = a.parent+").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: path(name("a"), "parent", Repetition::OneOrMore),
        }]
    );
    assert_eq!(
        expression("a.parent*"),
        path(name("a"), "parent", Repetition::ZeroOrMore)
    );
    assert_eq!(
        expression("a.parent+ )"),
        path(name("a"), "parent", Repetition::OneOrMore)
    );
    assert!(parse("a.parent+ )").is_err());
    assert_eq!(expression("a.parent+ 1"), expression("a.parent + 1"));
    assert_eq!(expression("a.parent* x"), expression("a.parent * x"));
    assert_eq!(expression("exactly 1 x in xs: x"), name("exactly"));
    assert_eq!(expression("a.parent+ == b"), expression("(a.parent+) == b"));
}

#[test]
fn long_chains_and_cycles_end_within_the_bound() {
    let chain = "class N\nfirst = N()\nn = first\nk = 0\nwhile k < 2000:\n    m = N()\n    n.next = m\n    n := m\n    k += 1\n";
    let started = Instant::now();
    assert_eq!(
        evaluate(&format!(
            "{chain}[(first.next+).length, (first.next*).length]"
        )),
        json!([2000, 2001])
    );
    assert_eq!(
        failure(&format!(
            "{chain}def up(p) => p ? [p].concat(up(p.next)) : []\nup(first.next).length"
        )),
        "TypeError: Maximum expression depth exceeded (line 11, column 1)"
    );
    assert_eq!(
        evaluate(&format!("{chain}n.next = first\n(first.next+).length")),
        json!(2001)
    );
    assert!(
        started.elapsed() < Duration::from_secs(60),
        "{:?}",
        started.elapsed()
    );
}

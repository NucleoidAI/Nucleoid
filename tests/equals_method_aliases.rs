mod common;

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::parse;
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid compares strings numbers booleans and lists with equals and Equals and keeps each comparison live",
    "Nucleoid compares with equals as strict equality without converting between kinds",
    "Nucleoid uses equals in class level rules and lambdas and keeps a class's own equals method",
];
const REFERENCE_TITLE: &str = "Nucleoid keeps a login check live with equals and Equals";
const FEATURES_TITLE: &str =
    "Equals names keep a sign-up form's password match and its chosen channels live";
const EXAMPLES_TITLE: &str =
    "Equals names keep a warehouse's arrived shipments and late orders live";

const SPELLINGS: [&str; 2] = ["equals", "Equals"];

type Counterparts = &'static [(&'static str, &'static str)];

const COUNTERPARTS: [(&str, Counterparts); 6] = [
    (
        SPEC_TITLES[0],
        &[
            (
                "isAdmin = name.equals(\"admin\")",
                "isAdmin = (name === \"admin\")",
            ),
            ("atTop = level.Equals(5)", "atTop = (level === 5)"),
            (
                "same = flags.equals([true, false])",
                "same = (flags === [true, false])",
            ),
            (
                "[isAdmin, atTop, same, (level > 4).Equals(true)]",
                "[isAdmin, atTop, same, ((level > 4) === true)]",
            ),
        ],
    ),
    (
        SPEC_TITLES[1],
        &[
            (
                "assert: [\"1\".equals(1), (1).equals(1.0), (0).Equals(-0), Number.NaN.equals(Number.NaN)], [false, true, true, false]",
                "assert: [(\"1\" === 1), ((1) === 1.0), ((0) === -0), (Number.NaN === Number.NaN)], [false, true, true, false]",
            ),
            (
                "assert: [xs.equals([1, [2, \"3\"]]), xs.Equals([1, [2, 3]]), true.equals(1), \"\".equals(null)], [true, false, false, false]",
                "assert: [(xs === [1, [2, \"3\"]]), (xs === [1, [2, 3]]), (true === 1), (\"\" === null)], [true, false, false, false]",
            ),
            (
                "[xs[1].equals([2, \"3\"]), xs[0].Equals(1)]",
                "[(xs[1] === [2, \"3\"]), (xs[0] === 1)]",
            ),
        ],
    ),
    (
        SPEC_TITLES[2],
        &[
            (
                "$User.admin = $User.name.equals(\"admin\")",
                "$User.admin = ($User.name === \"admin\")",
            ),
            (
                "admins = User.filter(u -> u.name.Equals(\"admin\"))",
                "admins = User.filter(u -> (u.name === \"admin\"))",
            ),
            (
                "[b.admin, admins.length, p.equals(q), [p.x, p.y].equals([q.x, q.y])]",
                "[b.admin, admins.length, p.equals(q), ([p.x, p.y] === [q.x, q.y])]",
            ),
        ],
    ),
    (
        REFERENCE_TITLE,
        &[
            (
                "admin = user.equals(\"admin\")",
                "admin = (user === \"admin\")",
            ),
            (
                "editor = roles.Equals([\"viewer\", \"editor\"])",
                "editor = (roles === [\"viewer\", \"editor\"])",
            ),
            (
                "[admin, editor, roles.length.equals(2)]",
                "[admin, editor, (roles.length === 2)]",
            ),
        ],
    ),
    (
        FEATURES_TITLE,
        &[
            (
                "matches = password.equals(confirm)",
                "matches = (password === confirm)",
            ),
            (
                "defaults = chosen.Equals([\"email\"])",
                "defaults = (chosen === [\"email\"])",
            ),
        ],
    ),
    (
        EXAMPLES_TITLE,
        &[(
            "$Shipment.arrived = $Shipment.scanned.equals($Shipment.expected)",
            "$Shipment.arrived = ($Shipment.scanned === $Shipment.expected)",
        )],
    ),
];

const RECORD_COUNTERPARTS: [(&str, &str); 11] = [
    ("name.equals(\"admin\")", "(name === \"admin\")"),
    ("n.Equals(2.5)", "(n === 2.5)"),
    (
        "[1, [2, 3]].equals([1, [2, 3]])",
        "([1, [2, 3]] === [1, [2, 3]])",
    ),
    (
        "[\"1\".equals(1), (1).equals(true), \"true\".Equals(true)]",
        "[(\"1\" === 1), (1 === true), (\"true\" === true)]",
    ),
    (
        "[(1).equals(1.0), (0).equals(-0)]",
        "[(1 === 1.0), (0 === -0)]",
    ),
    (
        "Number.NaN.equals(Number.NaN)",
        "(Number.NaN === Number.NaN)",
    ),
    (
        "isAdmin = role.equals(\"admin\")",
        "isAdmin = (role === \"admin\")",
    ),
    (
        "$Task.done = $Task.status.Equals(\"done\")",
        "$Task.done = ($Task.status === \"done\")",
    ),
    (
        "words.filter(w -> w.equals(\"a\")).length",
        "words.filter(w -> (w === \"a\")).length",
    ),
    ("if command.equals(\"stop\"):", "if (command === \"stop\"):"),
    (
        "mark(\"r\").equals(mark(\"a\"))",
        "(mark(\"r\") === mark(\"a\"))",
    ),
];

const GRID_SETUP: &str = "n = 5\ns = \"hi\"\nflag = true\nxs = [1, [2, \"3\"]]\no = {a: 1}\nbox = {}\nclass Item\nit = Item(v=1)\nd = Date(0)\nf = (x) -> x\nr = /a/\n";

const RECEIVERS: [&str; 26] = [
    "5",
    "0",
    "-0",
    "1.5",
    "0.1 + 0.2",
    "Number.NaN",
    "1 / 0",
    "n",
    "\"hi\"",
    "\"\"",
    "\"5\"",
    "\"true\"",
    "\"Hi\"",
    "s",
    "true",
    "false",
    "n > 3",
    "flag",
    "[]",
    "[1, 2]",
    "[1, [2, \"3\"]]",
    "xs",
    "[null]",
    "[o]",
    "[it]",
    "[\"5\"]",
];

const OTHER_ARGUMENTS: [&str; 14] = [
    "null",
    "undefined",
    "box.missing",
    "o",
    "{a: 1}",
    "it",
    "Item",
    "d",
    "f",
    "r",
    "[1, 2.0]",
    "[\"1\", 2]",
    "[{a: 1}]",
    "[Item(v=1)]",
];

const CONTEXT_PAIRS: [(&str, &str); 6] = [
    ("\"hi\"", "s"),
    ("xs", "[1, [2, \"3\"]]"),
    ("5", "\"5\""),
    ("n > 3", "true"),
    ("Number.NaN", "Number.NaN"),
    ("[o]", "[{a: 1}]"),
];

const CONTEXTS: [&str; 13] = [
    "CALL",
    "t = CALL\nt",
    "def g() => CALL\ng()",
    "[CALL]",
    "typeof CALL",
    "!CALL",
    "CALL ? 1 : 2",
    "'<${CALL}>'",
    "[0].map(z -> CALL)",
    "[0, 1].filter(z -> CALL).length",
    "[0].some(z -> CALL)",
    "[0].every(z -> CALL)",
    "t = 0\nr = suppose t = 1: CALL\nr",
];

const CONDITION: &str = "k = 0\nif CALL:\n    k = 1\nk";

const FORM_SETUP: &str = "xs = [1]\nxs = [1, 2]\nn = 5\nn = 6\nbox = {s: \"x\", n: 7, xs: [4]}\ndef pick() => [7, 8]\nwords = \"a,b\"\n";

const FORMS: [(&str, &str, &str); 30] = [
    ("CALL", "\"x\"", "\"x\""),
    ("CALL", "5", "5"),
    ("CALL", "true", "true"),
    ("CALL", "[4]", "[4]"),
    ("CALL", "box.s", "\"x\""),
    ("CALL", "box.n", "7"),
    ("CALL", "box.xs", "[4]"),
    ("CALL", "[\"a\", \"b\"][1]", "\"b\""),
    ("CALL", "[1, 2, 3][0:2]", "[1, 2]"),
    ("CALL", "\"hello\"[1:3]", "\"el\""),
    ("CALL", "pick()", "[7, 8]"),
    ("CALL", "pick()[0]", "7"),
    ("CALL", "words.split(\",\")", "[\"a\", \"b\"]"),
    ("CALL", "xs.map(x -> x * 2)", "[2, 4]"),
    ("CALL", "xs.filter(x -> x > 1)", "[2]"),
    ("CALL", "(1..=3)", "[1, 2, 3]"),
    ("CALL", "(0..<2)", "[0, 1]"),
    ("CALL", "xs.value", "[1, 2]"),
    ("CALL", "n.value", "6"),
    ("CALL", "xs@first", "[1]"),
    ("CALL", "xs@previous", "[1]"),
    ("CALL", "xs@last", "xs"),
    ("CALL", "xs@0", "[1]"),
    ("CALL", "'${n}'", "\"6\""),
    ("CALL", "(n > 5 ? \"big\" : \"small\")", "\"big\""),
    ("CALL", "(typeof n)", "\"number\""),
    (
        "class User:\n    def check(v) => CALL\n[User(name=\"a\").check(\"a\"), User(name=\"b\").check(\"a\")]",
        "this.name",
        "v",
    ),
    (
        "def same(a, b) => CALL\n[same([1, 2], [1, 2]), same(\"x\", \"y\"), same(1, 1.0), same(true, false)]",
        "a",
        "b",
    ),
    ("[1, 2, 3].map(v -> CALL)", "v", "2"),
    (
        "class User\n$User.admin = CALL\nUser(name=\"admin\")\nUser(name=\"bob\")\nUser.map(u -> u.admin)",
        "$User.name",
        "\"admin\"",
    ),
];

#[derive(Deserialize)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn documents() -> Vec<common::Case> {
    let mut cases = common::cases(include_str!("../nucleoid.spec.md"));
    cases.extend(common::cases(include_str!("reference.md")));
    cases.extend(common::snippets(
        include_str!("../FEATURES.md"),
        "FEATURES.md",
    ));
    cases.extend(common::snippets(
        include_str!("../docs/examples.md"),
        "docs/examples.md",
    ));
    cases
}

fn own_case(title: &str) -> common::Case {
    let mut matching = documents()
        .into_iter()
        .filter(|case| case.title == title)
        .collect::<Vec<_>>();
    assert_eq!(matching.len(), 1, "{title} is in its document once");
    matching.remove(0)
}

fn assertion_count(source: &str) -> usize {
    let statements = parse(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    common::assertions::protected_assertions(&statements).len()
}

fn alias_calls(source: &str) -> usize {
    SPELLINGS
        .iter()
        .map(|spelling| source.matches(&format!(".{spelling}(")).count())
        .sum()
}

fn twin_of(source: &str, lines: &[(&str, &str)]) -> String {
    let mut twin = source.to_string();
    for (written, spelled) in lines {
        assert_eq!(twin.matches(written).count(), 1, "{written}");
        assert!(alias_calls(written) > 0, "{written}");
        assert!(spelled.contains("==="), "{spelled}");
        twin = twin.replacen(written, spelled, 1);
    }
    twin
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

fn normalized(runtime: &Runtime, value: &Value) -> serde_json::Value {
    let json = renumbered(&runtime.serialize_json(value).unwrap());
    integral(serde_json::from_str(&json).unwrap())
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => Ok(normalized(runtime, &value)),
        Err(error) => Err(renumbered(&error.to_string())),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn graph_shape(runtime: &Runtime) -> String {
    let nodes: Vec<String> = runtime
        .graph
        .nodes()
        .map(|node| {
            let reads: Vec<String> = node.dependencies.iter().map(ToString::to_string).collect();
            let updates: Vec<String> = node.dependents.iter().map(ToString::to_string).collect();
            format!("{} [{}] {reads:?} {updates:?}", node.key, node.kind)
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

fn run_checked(case: &common::Case, assertions: usize) -> (serde_json::Value, String) {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    (normalized(&runtime, &value), graph_shape(&runtime))
}

fn gives_as_twin(alias: &str, twin: &str) -> serde_json::Value {
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    let result = outcome_in(&mut written, alias);
    assert_eq!(result, outcome_in(&mut spelled, twin), "{alias}");
    assert_eq!(graph_shape(&written), graph_shape(&spelled), "{alias}");
    result.unwrap_or_else(|error| panic!("{alias}: {error}"))
}

fn steps_as_twin(steps: &[(&str, &str)]) -> usize {
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    for (alias, twin) in steps {
        assert_eq!(
            outcome_in(&mut written, alias),
            outcome_in(&mut spelled, twin),
            "{alias}"
        );
        assert_eq!(graph_shape(&written), graph_shape(&spelled), "{alias}");
    }
    steps.len()
}

#[test]
fn every_new_case_runs_its_assertions_and_gives_what_its_strict_equality_twin_gives() {
    let mut calls = 0;
    let mut assertions = 0;
    for (title, lines) in COUNTERPARTS {
        let case = own_case(title);
        let count = assertion_count(&case.source);
        assert!(count > 0, "{title} asserts its behavior");
        assert!(case.expected.is_some(), "{title} declares its return");
        let twin = common::Case {
            title: format!("{title}, spelled with ==="),
            source: twin_of(&case.source, lines),
            expected: case.expected.clone(),
        };
        assert_eq!(assertion_count(&twin.source), count, "{title}");
        assert_eq!(
            run_checked(&case, count),
            run_checked(&twin, count),
            "{title}"
        );
        calls += alias_calls(&case.source) - alias_calls(&twin.source);
        assertions += count;
    }
    assert_eq!(calls, 23);
    assert_eq!(assertions, 7);
}

#[test]
fn each_respelled_comparison_decides_its_case() {
    let mut decided = 0;
    for (title, lines) in COUNTERPARTS {
        let case = own_case(title);
        let count = assertion_count(&case.source);
        let twin = twin_of(&case.source, lines);
        for (_, spelled) in lines {
            let negated = spelled.replace("===", "!==");
            let mutant = common::Case {
                title: format!("{title}, negating {spelled}"),
                source: twin.replacen(spelled, &negated, 1),
                expected: case.expected.clone(),
            };
            assert!(
                common::check_with_count(&mut Runtime::new(), &mutant, count).is_err(),
                "{}",
                mutant.title
            );
            decided += 1;
        }
    }
    assert_eq!(decided, 16);
}

#[test]
fn each_spelling_gives_strict_equality_over_the_value_grid() {
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    written.run(GRID_SETUP).unwrap();
    spelled.run(GRID_SETUP).unwrap();
    let mut agreed = 0;
    let mut equal = 0;
    for receiver in RECEIVERS {
        for argument in RECEIVERS.iter().chain(OTHER_ARGUMENTS.iter()) {
            let twin = format!("({receiver}) === ({argument})");
            let expected = spelled.run(&twin).unwrap();
            let Value::Bool(holds) = expected else {
                panic!("{twin} gives a boolean");
            };
            for spelling in SPELLINGS {
                let call = format!("({receiver}).{spelling}({argument})");
                assert_eq!(written.run(&call).unwrap(), Value::Bool(holds), "{call}");
                agreed += 1;
                equal += usize::from(holds);
            }
        }
    }
    assert_eq!(agreed, 2 * 26 * 40);
    assert!(equal > 2 * 26 && equal < agreed / 4, "{equal}");
}

#[test]
fn each_spelling_gives_strict_equality_in_every_context() {
    let mut agreed = 0;
    for (receiver, argument) in CONTEXT_PAIRS {
        let twin = format!("(({receiver}) === ({argument}))");
        for context in CONTEXTS {
            for spelling in SPELLINGS {
                let call = format!("({receiver}).{spelling}({argument})");
                gives_as_twin(
                    &format!("{GRID_SETUP}{}", context.replace("CALL", &call)),
                    &format!("{GRID_SETUP}{}", context.replace("CALL", &twin)),
                );
                agreed += 1;
            }
        }
        for spelling in SPELLINGS {
            let call = format!("({receiver}).{spelling}({argument})");
            let written = outcome(&format!("{GRID_SETUP}{}", CONDITION.replace("CALL", &call)));
            let spelled = outcome(&format!("{GRID_SETUP}{}", CONDITION.replace("CALL", &twin)));
            assert_eq!(written, spelled, "{call}");
            agreed += 1;
        }
        let expected = outcome(&format!("{GRID_SETUP}{twin}")).unwrap();
        for spelling in SPELLINGS {
            let source = format!(
                "{GRID_SETUP}assert: ({receiver}).{spelling}({argument}), {expected}\nassert(({receiver}).{spelling}({argument}), {expected})\n1"
            );
            let mut runtime = Runtime::new();
            assert_eq!(outcome_in(&mut runtime, &source), Ok(json!(1)), "{source}");
            assert_eq!(runtime.assertions_run(), 2, "{source}");
            assert!(runtime.take_assertions().is_empty(), "{source}");
        }
    }
    assert_eq!(agreed, 6 * (13 + 1) * 2);
}

#[test]
fn every_way_of_writing_the_receiver_compares_it() {
    let mut forms = 0;
    for (template, receiver, argument) in FORMS {
        for spelling in SPELLINGS {
            let alias = template.replace("CALL", &format!("{receiver}.{spelling}({argument})"));
            let twin = template.replace("CALL", &format!("(({receiver}) === ({argument}))"));
            let result = gives_as_twin(
                &format!("{FORM_SETUP}{alias}"),
                &format!("{FORM_SETUP}{twin}"),
            );
            assert!(result.to_string().contains("true"), "{alias}: {result}");
            forms += 1;
        }
    }
    assert_eq!(forms, 60);
    assert_eq!(outcome("Math = 5\nMath.equals(5)"), Ok(json!(true)));
    assert_eq!(outcome("Math = 5\nMath.Equals(6)"), Ok(json!(false)));
}

#[test]
fn the_receiver_is_evaluated_before_the_argument_and_their_errors_propagate() {
    let tick = "marks = []\ndef tick(v):\n    marks.push(v)\n    return v\n";
    for spelling in SPELLINGS {
        assert_eq!(
            gives_as_twin(
                &format!("{tick}r = tick(\"r\").{spelling}(tick(\"a\"))\n[r, marks]"),
                &format!("{tick}r = (tick(\"r\") === tick(\"a\"))\n[r, marks]"),
            ),
            json!([false, ["r", "a"]])
        );
        assert_eq!(
            gives_as_twin(
                &format!("{tick}[tick([1]).{spelling}(tick([1])), marks]"),
                &format!("{tick}[(tick([1]) === tick([1])), marks]"),
            ),
            json!([true, [[1], [1]]])
        );
    }
    let boom = "def boom(label): throw label\n";
    for (alias, twin, thrown) in [
        (
            "boom(\"r\").equals(boom(\"a\"))",
            "boom(\"r\") === boom(\"a\")",
            "r",
        ),
        ("\"a\".Equals(boom(\"a\"))", "\"a\" === boom(\"a\")", "a"),
        ("(1).equals(boom(\"a\"))", "1 === boom(\"a\")", "a"),
        ("true.Equals(boom(\"a\"))", "true === boom(\"a\")", "a"),
        ("[1].equals(boom(\"a\"))", "[1] === boom(\"a\")", "a"),
    ] {
        let written = format!("{boom}try: {alias} catch: error");
        let spelled = format!("{boom}try: {twin} catch: error");
        assert_eq!(outcome(&written), Ok(json!(thrown)), "{written}");
        assert_eq!(outcome(&written), outcome(&spelled), "{written}");
    }
}

#[test]
fn declarations_record_the_dependencies_of_strict_equality() {
    let mut steps = 0;
    for program in [
        &[
            ("name = \"guest\"", "name = \"guest\""),
            ("ok = name.equals(\"admin\")", "ok = (name === \"admin\")"),
            ("first = ok", "first = ok"),
            ("name = \"admin\"", "name = \"admin\""),
            ("[first, ok]", "[first, ok]"),
        ][..],
        &[
            ("xs = [1]", "xs = [1]"),
            ("ys = [1, 2]", "ys = [1, 2]"),
            ("same = xs.Equals(ys)", "same = (xs === ys)"),
            ("xs.push(2)", "xs.push(2)"),
            ("same", "same"),
            ("ys.pop()", "ys.pop()"),
            ("same", "same"),
        ][..],
        &[
            ("box = {n: 7}", "box = {n: 7}"),
            ("limit = 8", "limit = 8"),
            ("hit = box.n.equals(limit)", "hit = (box.n === limit)"),
            ("box.n = 8", "box.n = 8"),
            ("hit", "hit"),
            ("limit = 9", "limit = 9"),
            ("hit", "hit"),
        ][..],
        &[
            ("class Item", "class Item"),
            ("Item(v=1)", "Item(v=1)"),
            (
                "all = Item.map(i -> i.v).equals([1, 2])",
                "all = (Item.map(i -> i.v) === [1, 2])",
            ),
            ("Item(v=2)", "Item(v=2)"),
            ("all", "all"),
        ][..],
        &[
            ("class User", "class User"),
            (
                "$User.admin = $User.name.Equals(\"admin\")",
                "$User.admin = ($User.name === \"admin\")",
            ),
            ("a = User(name=\"admin\")", "a = User(name=\"admin\")"),
            ("b = User(name=\"bob\")", "b = User(name=\"bob\")"),
            ("b.name = \"admin\"", "b.name = \"admin\""),
            ("User.map(u -> u.admin)", "User.map(u -> u.admin)"),
        ][..],
        &[
            ("n = 3", "n = 3"),
            ("big = (n > 2).equals(true)", "big = ((n > 2) === true)"),
            ("n = 1", "n = 1"),
            ("assert: big, false", "assert: big, false"),
        ][..],
    ] {
        steps += steps_as_twin(program);
    }
    assert_eq!(steps, 34);
    let mut runtime = Runtime::new();
    runtime
        .run("n = 5\nxs = [1]\nbox = {s: \"x\"}\na = n.equals(5)\nb = xs.Equals([n])\nc = box.s.equals(n)")
        .unwrap();
    assert_eq!(dependencies(&runtime, "a"), "n");
    assert_eq!(dependencies(&runtime, "b"), "xs,n");
    assert_eq!(dependencies(&runtime, "c"), "box,obj:0.s,n");
}

#[test]
fn comparisons_stay_live_roll_back_and_follow_instances_created_before_and_after() {
    for (alias, twin, expected) in [
        (
            "role = \"guest\"\nok = role.equals(\"admin\")\nrole = \"admin\"\nok",
            "role = \"guest\"\nok = (role === \"admin\")\nrole = \"admin\"\nok",
            json!(true),
        ),
        (
            "class User\nUser(name=\"admin\")\n$User.admin = $User.name.equals(\"admin\")\nUser(name=\"bob\")\nUser.map(u -> u.admin)",
            "class User\nUser(name=\"admin\")\n$User.admin = ($User.name === \"admin\")\nUser(name=\"bob\")\nUser.map(u -> u.admin)",
            json!([true, false]),
        ),
        (
            "bad = false\ndef check(v):\n    if bad:\n        throw \"bad value\"\n    return v\nx = 1\nok = x.Equals(check(1))\ntry: bad = true catch: [error, bad, ok]",
            "bad = false\ndef check(v):\n    if bad:\n        throw \"bad value\"\n    return v\nx = 1\nok = (x === check(1))\ntry: bad = true catch: [error, bad, ok]",
            json!(["bad value", false, true]),
        ),
        (
            "name = \"guest\"\nok := name.equals(\"guest\")\nname = \"admin\"\n[ok, name.equals(\"guest\")]",
            "name = \"guest\"\nok := (name === \"guest\")\nname = \"admin\"\n[ok, (name === \"guest\")]",
            json!([true, false]),
        ),
        (
            "name = \"guest\"\nok = name.value.Equals(\"guest\")\nname = \"admin\"\nok",
            "name = \"guest\"\nok = (name.value === \"guest\")\nname = \"admin\"\nok",
            json!(true),
        ),
        (
            "name = \"guest\"\nok = name.equals(\"admin\")\nr = suppose name = \"admin\": ok\n[r, ok]",
            "name = \"guest\"\nok = (name === \"admin\")\nr = suppose name = \"admin\": ok\n[r, ok]",
            json!([true, false]),
        ),
        (
            "name = \"guest\"\nr = suppose name = \"admin\": name.Equals(\"admin\")\n[r, name.equals(\"admin\")]",
            "name = \"guest\"\nr = suppose name = \"admin\": (name === \"admin\")\n[r, (name === \"admin\")]",
            json!([true, false]),
        ),
        (
            "xs = [1, 2]\nxs.push(3)\n[xs@first.equals([1, 2]), xs.Equals([1, 2, 3])]",
            "xs = [1, 2]\nxs.push(3)\n[(xs@first === [1, 2]), (xs === [1, 2, 3])]",
            json!([true, true]),
        ),
        (
            "s = \"a\"\ns .= equals(\"a\")\ns",
            "s = \"a\"\ns = (s === \"a\")\ns",
            json!(true),
        ),
    ] {
        assert_eq!(gives_as_twin(alias, twin), expected, "{alias}");
    }
}

#[test]
fn why_and_affects_show_the_call_as_written() {
    for spelling in SPELLINGS {
        let rule = format!("ok = name.{spelling}(\"admin\")");
        let program = format!("name = \"guest\"\n{rule}\n");
        assert_eq!(
            outcome(&format!("{program}why ok")),
            Ok(json!([
                {"from": ["name"], "holds": false, "node": "ok", "rule": rule, "state": "derived"},
                {"from": [], "holds": "guest", "node": "name", "rule": "name = \"guest\"", "state": "stated"}
            ]))
        );
        assert_eq!(
            outcome(&format!("{program}affects name")),
            Ok(json!([
                {"from": ["name"], "holds": false, "node": "ok", "rule": rule, "state": "derived"}
            ]))
        );
    }
}

#[test]
fn a_standing_call_reads_its_name_on_each_evaluation() {
    for spelling in SPELLINGS {
        let standing = format!("x = 1\nok = x.{spelling}(1)\n");
        for (written, expected) in [
            ("x = \"1\"", json!(false)),
            ("x = 1.0", json!(true)),
            ("x = [1]", json!(false)),
            ("x = true", json!(false)),
            ("x = {a: 1}", json!(null)),
            ("class K\nx = K()", json!(null)),
            ("x = null", json!(null)),
        ] {
            let source = format!("{standing}{written}\nok");
            assert_eq!(outcome(&source), Ok(expected), "{source}");
        }
    }
}

#[test]
fn objects_instances_members_and_missing_receivers_keep_their_readings() {
    for (source, expected) in [
        (
            "class P:\n    pass\np = P()\n[p.equals(p), typeof p.equals(p), p.Equals(1)]",
            json!([null, "undefined", null]),
        ),
        (
            "o = {a: 1}\n[o.equals(o), typeof o.Equals(o)]",
            json!([null, "undefined"]),
        ),
        ("[null.equals(1), null.Equals(null)]", json!([null, null])),
        (
            "marks = []\ndef tick(v):\n    marks.push(v)\n    return v\nx = null\n[x.equals(tick(1)), x.Equals(tick(2)), marks]",
            json!([null, null, []]),
        ),
        ("o = {equals: (x) -> 42}\no.equals(1)", json!(42)),
        ("o = {Equals: (x) -> x * 2}\no.Equals(4)", json!(8)),
        (
            "class P:\n    def equals(other) => 99\np = P()\np.equals(1)",
            json!(99),
        ),
        (
            "class P:\n    def Equals(other) => \"mine\"\np = P()\np.Equals(p)",
            json!("mine"),
        ),
        (
            "class User\n$User.same = $User.equals(1)\nu = User()\n[typeof u.same, u.same]",
            json!(["null", null]),
        ),
        (
            "s = \"a\"\n[s.equals, typeof s.Equals, typeof [1].equals, typeof (1).equals]",
            json!([null, "undefined", "undefined", "undefined"]),
        ),
        ("xs = [\"a\", \"b\"]\nxs.map(.equals)", json!([null, null])),
        (
            "s = \"a\"\nf = s.Equals\n[f, f(\"a\")]",
            json!([null, null]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn a_call_without_an_argument_keeps_the_error_of_an_unknown_method() {
    for (source, message) in [
        (
            "name = \"admin\"\nname.equals()",
            "admin.equals is not a function",
        ),
        ("n = 1\nn.Equals()", "number.Equals is not a function"),
        (
            "done = true\ndone.equals()",
            "boolean.equals is not a function",
        ),
        ("xs = [1]\nxs.Equals()", "xs.Equals is not a function"),
    ] {
        let error = Runtime::new()
            .run(source)
            .expect_err(&format!("{source} raises"));
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), message, "{source}");
        assert_eq!(error.position(), Some(Position::new(2, 1)), "{source}");
    }
}

#[test]
fn the_public_runtime_returns_booleans() {
    let mut runtime = Runtime::new();
    for (source, holds) in [
        ("\"a\".equals(\"a\")", true),
        ("(1).Equals(\"1\")", false),
        ("[1, [2]].equals([1, [2]])", true),
        ("false.Equals(false)", true),
        ("(0 / 0).equals(0 / 0)", false),
    ] {
        assert_eq!(runtime.run(source).unwrap(), Value::Bool(holds), "{source}");
    }
}

#[test]
fn the_documents_show_the_cases_they_name() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Equals method aliases\n\n```\n")
        .expect("the language reference documents the equals aliases");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[true,true,true]"));
    for line in [
        "value.equals(other)                    Java, Kotlin and Scala spelling: exactly value === other, on numbers, strings, booleans and lists, with one argument (NUC 261)",
        "value.Equals(other)                    C# spelling: exactly value === other, on the same receivers, with one argument (NUC 261)",
        "[root contract](../nucleoid.spec.md#equals-method-aliases)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    for (document, link, contract) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 261](docs/nuc-0261.md)",
            "(nucleoid.spec.md#equals-method-aliases)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 261](nuc-0261.md)",
            "(../nucleoid.spec.md#equals-method-aliases)",
        ),
    ] {
        assert!(document.contains(link), "{link}");
        assert!(document.contains(contract), "{contract}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Equals method aliases\n")
        .expect("the specification states the equals aliases");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for text in [
        format!("`{first}`"),
        format!("`{last}`"),
        "[NUC 261](docs/nuc-0261.md)".to_string(),
        "`tests/equals_method_aliases.rs`".to_string(),
    ] {
        assert!(contract.contains(&text), "{text}");
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-equals-method-aliases-{label}-{}.nuc",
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
            .env_remove("TERM")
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
        .env_remove("TERM")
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

fn lines(bytes: &[u8]) -> Vec<String> {
    std::str::from_utf8(bytes)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn files_graphs_states_checks_and_repl_sessions_compare_as_strict_equality() {
    let file = SourceFile::new("file");
    let program = "name = \"guest\"\nok = name.equals(\"admin\")\nfirst = ok\nsame = [1, 2].Equals([1, 2])\nname = \"admin\"\n[first, ok, same]";
    let twin = "name = \"guest\"\nok = (name === \"admin\")\nfirst = ok\nsame = ([1, 2] === [1, 2])\nname = \"admin\"\n[first, ok, same]";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "true,true,true"),
            (&["--json"][..], "[true,true,true]"),
            (&["--graph"][..], "true,true,true"),
            (&["--state"][..], "true,true,true"),
        ] {
            let written = file.run(&program.replace('\n', newline), options);
            let spelled = file.run(&twin.replace('\n', newline), options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(
                lines(&written.stdout),
                lines(&spelled.stdout),
                "{options:?}"
            );
            assert_eq!(
                lines(&written.stdout).first().map(String::as_str),
                Some(expected)
            );
        }
        let checked = file.run(&program.replace('\n', newline), &["--check"]);
        assert!(checked.status.success(), "{checked:?}");
        assert!(checked.stdout.is_empty() && checked.stderr.is_empty());
    }
    let graph = file.run(
        "n = 4\nflag = 0\nif n.equals(5):\n    flag = 1\nn = 5\nflag",
        &["--graph"],
    );
    assert!(graph.status.success(), "{graph:?}");
    let shown = lines(&graph.stdout);
    for line in [
        "1",
        "    updates  if(n.equals(5))",
        "  if(n.equals(5)) [if]",
        "    reads    n",
    ] {
        assert!(shown.iter().any(|shown| shown == line), "{line} {shown:?}");
    }
    let session = "name = \"guest\"\nok = name.equals(\"admin\")\nname = \"admin\"\nok\n[1, 2].Equals([1, 2])\n.state\n.exit\n";
    let spelled_session = "name = \"guest\"\nok = (name === \"admin\")\nname = \"admin\"\nok\n([1, 2] === [1, 2])\n.state\n.exit\n";
    for (options, expected, state) in [
        (
            &["--plain"][..],
            ["guest", "false", "admin", "true", "true"],
            "  ok = true",
        ),
        (
            &["--plain", "--json"][..],
            ["\"guest\"", "false", "\"admin\"", "true", "true"],
            "{\"classes\":[],\"variables\":[{\"name\":\"name\",\"value\":\"admin\"},{\"name\":\"ok\",\"value\":true}]}",
        ),
    ] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let spelled = repl(&spelled_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            assert_eq!(lines(&output.stdout), lines(&spelled.stdout), "{options:?}");
            let shown = lines(&output.stdout);
            let start = shown
                .iter()
                .position(|line| line == expected[0])
                .unwrap_or_else(|| panic!("{options:?} {shown:?}"));
            assert_eq!(
                shown.get(start..start + 5),
                Some(&expected.map(String::from)[..])
            );
            assert!(shown.iter().any(|line| line == state), "{shown:?}");
        }
    }
}

#[test]
fn the_synthesized_records_run_their_returns_as_their_strict_equality_twins() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.261.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut twins = RECORD_COUNTERPARTS.iter();
    let mut calls = 0;
    let mut rules = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-261-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(alias_calls(&record.code) > 0, "{}", record.id);
        calls += alias_calls(&record.code);
        let case = common::Case {
            title: record.id.clone(),
            source: record.code.clone(),
            expected: record.returns.clone(),
        };
        let count = assertion_count(&record.code);
        let (value, graph) = run_checked(&case, count);
        let keeps_its_method = record.code.contains("def equals(other)");
        if keeps_its_method {
            continue;
        }
        let pair = twins
            .next()
            .unwrap_or_else(|| panic!("{} has a twin", record.id));
        let twin = common::Case {
            title: format!("{}, spelled with ===", record.id),
            source: twin_of(&record.code, &[*pair]),
            expected: record.returns.clone(),
        };
        let (spelled_value, spelled_graph) = run_checked(&twin, count);
        assert_eq!(value, spelled_value, "{}", record.id);
        if graph.contains("[if]") {
            assert!(
                graph.contains("if(command.equals(\"stop\")) [if]"),
                "{graph}"
            );
            rules += 1;
        } else {
            assert_eq!(graph, spelled_graph, "{}", record.id);
        }
    }
    assert!(twins.next().is_none());
    assert_eq!(calls, 15);
    assert_eq!(rules, 1);
}

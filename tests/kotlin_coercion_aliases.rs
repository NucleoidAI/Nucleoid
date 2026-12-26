mod common;

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::parse;
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid keeps a reading within live bounds with coerceIn coerceAtLeast and coerceAtMost",
    "Nucleoid coerces numbers exactly as Math.clamp Math.max and Math.min do",
    "Nucleoid uses coerceIn in class level rules functions and lambdas and rolls back failed updates",
];
const REFERENCE_TITLE: &str =
    "Nucleoid keeps a thermostat setpoint within live limits with coerceIn";
const FEATURES_TITLE: &str = "Coercion names keep a game's health bar and speed within live limits";
const EXAMPLES_TITLE: &str = "Coercion names keep every drone's reserve charge within live limits";

const NAMES: [&str; 3] = ["coerceIn", "coerceAtLeast", "coerceAtMost"];

type Counterparts = &'static [(&'static str, &'static str)];

const COUNTERPARTS: [(&str, Counterparts); 6] = [
    (
        SPEC_TITLES[0],
        &[
            (
                "level = reading.coerceIn(low, high)",
                "level = Math.clamp(reading, low, high)",
            ),
            (
                "floor = reading.coerceAtLeast(low)",
                "floor = Math.max(reading, low)",
            ),
            (
                "cap = reading.coerceAtMost(high)",
                "cap = Math.min(reading, high)",
            ),
        ],
    ),
    (
        SPEC_TITLES[1],
        &[
            (
                "xs.map(v -> v.coerceIn(0, 10))",
                "xs.map(v -> Math.clamp(v, 0, 10))",
            ),
            (
                "xs.map(v -> v.coerceAtLeast(1))",
                "xs.map(v -> Math.max(v, 1))",
            ),
            (
                "xs.map(v -> v.coerceAtMost(1))",
                "xs.map(v -> Math.min(v, 1))",
            ),
            (
                "[x.coerceIn(3, 1), x.coerceIn(\"6\", \" 9 \"), x.coerceAtLeast([8]), x.coerceAtMost(Date(2))]",
                "[Math.clamp(x, 3, 1), Math.clamp(x, \"6\", \" 9 \"), Math.max(x, [8]), Math.min(x, Date(2))]",
            ),
            (
                "[String(x.coerceIn(Number.NaN, 9)), String(Number.NaN.coerceAtLeast(1))]",
                "[String(Math.clamp(x, Number.NaN, 9)), String(Math.max(Number.NaN, 1))]",
            ),
            (
                "[(1 / 0).coerceAtMost(3), (-1 / 0).coerceIn(-2, 2)]",
                "[Math.min(1 / 0, 3), Math.clamp(-1 / 0, -2, 2)]",
            ),
        ],
    ),
    (
        SPEC_TITLES[2],
        &[
            (
                "$Tank.level = $Tank.raw.coerceIn(0, limit($Tank.size))",
                "$Tank.level = Math.clamp($Tank.raw, 0, limit($Tank.size))",
            ),
            (
                "(tank.level + amount).coerceAtMost(tank.size)",
                "Math.min(tank.level + amount, tank.size)",
            ),
            (
                "Tank.map(t -> t.raw.coerceAtLeast(0))",
                "Tank.map(t -> Math.max(t.raw, 0))",
            ),
        ],
    ),
    (
        REFERENCE_TITLE,
        &[
            (
                "setpoint = requested.coerceIn(minimum, maximum)",
                "setpoint = Math.clamp(requested, minimum, maximum)",
            ),
            (
                "heating = setpoint.coerceAtLeast(20)",
                "heating = Math.max(setpoint, 20)",
            ),
            (
                "cooling = setpoint.coerceAtMost(22)",
                "cooling = Math.min(setpoint, 22)",
            ),
        ],
    ),
    (
        FEATURES_TITLE,
        &[
            (
                "shown = health.coerceIn(0, maxHealth)",
                "shown = Math.clamp(health, 0, maxHealth)",
            ),
            (
                "moving = speed.coerceAtLeast(0)",
                "moving = Math.max(speed, 0)",
            ),
            (
                "capped = (speed * 3).coerceAtMost(10)",
                "capped = Math.min(speed * 3, 10)",
            ),
        ],
    ),
    (
        EXAMPLES_TITLE,
        &[
            (
                "$Drone.reserve = $Drone.charge.coerceIn(minimum, 100)",
                "$Drone.reserve = Math.clamp($Drone.charge, minimum, 100)",
            ),
            (
                "$Drone.spare = ($Drone.charge - minimum).coerceAtLeast(0)",
                "$Drone.spare = Math.max($Drone.charge - minimum, 0)",
            ),
        ],
    ),
];

const SHADOWED: (&str, &str) = (SPEC_TITLES[1], "[x.coerceIn(0, 4), Math.clamp(x, 0, 4)]");

const RECORD_COUNTERPARTS: [(&str, &str); 11] = [
    ("percent.coerceIn(0, 100)", "Math.clamp(percent, 0, 100)"),
    ("count.coerceAtLeast(0)", "Math.max(count, 0)"),
    ("speed.coerceAtMost(limit)", "Math.min(speed, limit)"),
    (
        "[(5).coerceIn(1, 9), (5).coerceAtLeast(2), (5).coerceAtMost(8)]",
        "[Math.clamp(5, 1, 9), Math.max(5, 2), Math.min(5, 8)]",
    ),
    ("x.coerceIn(9, 1)", "Math.clamp(x, 9, 1)"),
    (
        "[(5).coerceIn(\"6\", \"9\"), (5).coerceAtLeast([8]), (5).coerceAtMost(true)]",
        "[Math.clamp(5, \"6\", \"9\"), Math.max(5, [8]), Math.min(5, true)]",
    ),
    (
        "[String(Number.NaN.coerceIn(0, 10)), String((5).coerceAtLeast(Number.NaN))]",
        "[String(Math.clamp(Number.NaN, 0, 10)), String(Math.max(5, Number.NaN))]",
    ),
    (
        "shown = level.coerceIn(0, high)",
        "shown = Math.clamp(level, 0, high)",
    ),
    (
        "$Gauge.shown = $Gauge.raw.coerceIn(0, 100)",
        "$Gauge.shown = Math.clamp($Gauge.raw, 0, 100)",
    ),
    ("v -> v.coerceAtLeast(0)", "v -> Math.max(v, 0)"),
    (
        "level = (15).coerceIn(0, limit(size))",
        "level = Math.clamp(15, 0, limit(size))",
    ),
];

const GRID_SETUP: &str = "n = 5\nbox = {}\nclass Item\nit = Item(v=1)\nf = (x) -> x\nr = /a/\n";

const RECEIVERS: [&str; 13] = [
    "5",
    "0",
    "-0",
    "-5",
    "1.5",
    "0.1 + 0.2",
    "Number.NaN",
    "1 / 0",
    "-1 / 0",
    "1e308",
    "5e-324",
    "-5e-324",
    "n",
];

const BOUNDS: [&str; 28] = [
    "1",
    "3",
    "-2",
    "0",
    "-0",
    "2.5",
    "Number.NaN",
    "1 / 0",
    "-1 / 0",
    "null",
    "true",
    "false",
    "\"1\"",
    "\" 2 \"",
    "\"abc\"",
    "\"\"",
    "[]",
    "[2]",
    "[1, 2]",
    "Date(0)",
    "Date(5)",
    "box.missing",
    "{}",
    "it",
    "Item",
    "f",
    "r",
    "n",
];

const CONTEXT_CALLS: [(&str, &str, &str); 6] = [
    ("5", "coerceIn", "1, 3"),
    ("n", "coerceAtLeast", "7"),
    ("-0", "coerceAtMost", "0"),
    ("Number.NaN", "coerceIn", "0, 1"),
    ("2.5", "coerceIn", "\"3\", [9]"),
    ("1 / 0", "coerceAtMost", "box.missing"),
];

const CONTEXTS: [&str; 16] = [
    "CALL",
    "t = CALL\nt",
    "def g() => CALL\ng()",
    "[CALL]",
    "typeof CALL",
    "-(CALL)",
    "CALL + 1",
    "CALL > 2 ? 1 : 2",
    "'<${CALL}>'",
    "[0].map(z -> CALL)",
    "[0, 1].filter(z -> CALL > 2).length",
    "[0].find(z -> CALL > 2)",
    "[0].some(z -> CALL > 2)",
    "[0].every(z -> CALL > 2)",
    "t = 0\nr = suppose t = 1: CALL\nr",
    "try:\n    t = CALL\nexcept:\n    t = \"caught\"\nt",
];

const CONDITION: &str = "k = 0\nif CALL > 2:\n    k = 1\nk";

const FORM_SETUP: &str =
    "x = 5\nx = 12\nbox = {n: 12, xs: [7, -2]}\nxs = [7, -2]\ndef pick() => -8\n";

const FORMS: [(&str, &str, &str); 21] = [
    ("CALL", "12", "12"),
    ("CALL", "12.5", "12.5"),
    ("CALL", "(-12)", "(-12)"),
    ("CALL", "x", "x"),
    ("CALL", "box.n", "box.n"),
    ("CALL", "box.xs[1]", "box.xs[1]"),
    ("CALL", "xs[0]", "xs[0]"),
    ("CALL", "pick()", "pick()"),
    ("CALL", "xs.length", "xs.length"),
    ("CALL", "xs.map(v -> v * 2)[0]", "xs.map(v -> v * 2)[0]"),
    ("CALL", "x.value", "x.value"),
    ("CALL", "x@first", "x@first"),
    ("CALL", "x@previous", "x@previous"),
    ("CALL", "x@last", "x@last"),
    ("CALL", "(x > 3 ? 20 : -20)", "(x > 3 ? 20 : -20)"),
    ("CALL", "Math.abs(-12)", "Math.abs(-12)"),
    (
        "class Tank:\n    def shown(v) => CALL\n[Tank(raw=12).shown(1), Tank(raw=-3).shown(1)]",
        "this.raw",
        "this.raw",
    ),
    (
        "class Tank:\n    def shown(v) => CALL\n[Tank(raw=12).shown(1), Tank(raw=-3).shown(1)]",
        ".raw",
        "this.raw",
    ),
    ("def f(a, b) => CALL\n[f(12, 0), f(-3, 0)]", "a", "a"),
    ("[12, -3].map(v -> CALL)", "v", "v"),
    (
        "class Tank\n$Tank.level = CALL\nTank(raw=12)\nTank(raw=-3)\nTank.map(t -> t.level)",
        "$Tank.raw",
        "$Tank.raw",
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
    NAMES
        .iter()
        .map(|name| source.matches(&format!(".{name}(")).count())
        .sum()
}

fn math_calls(source: &str) -> usize {
    ["Math.clamp(", "Math.max(", "Math.min("]
        .iter()
        .map(|call| source.matches(call).count())
        .sum()
}

fn twin_of(source: &str, lines: &[(&str, &str)]) -> String {
    let mut twin = source.to_string();
    for (written, spelled) in lines {
        assert_eq!(twin.matches(written).count(), 1, "{written}");
        assert!(alias_calls(written) > 0, "{written}");
        assert_eq!(alias_calls(spelled), 0, "{spelled}");
        assert_eq!(math_calls(spelled), alias_calls(written), "{spelled}");
        twin = twin.replacen(written, spelled, 1);
    }
    twin
}

fn uncoerced(line: &str) -> String {
    let mut result = line.to_string();
    for name in NAMES {
        let opener = format!(".{name}(");
        while let Some(start) = result.find(&opener) {
            let arguments = start + opener.len();
            let mut depth = 1;
            let mut end = arguments;
            for (offset, character) in result[arguments..].char_indices() {
                depth += match character {
                    '(' => 1,
                    ')' => -1,
                    _ => 0,
                };
                if depth == 0 {
                    end = arguments + offset + 1;
                    break;
                }
            }
            assert!(end > arguments, "{line} closes its call");
            result.replace_range(start..end, "");
        }
    }
    result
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

fn same_value(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => left.to_bits() == right.to_bits(),
        _ => left == right,
    }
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

fn math_twin(receiver: &str, name: &str, arguments: &str) -> String {
    let operation = match name {
        "coerceIn" => "clamp",
        "coerceAtLeast" => "max",
        "coerceAtMost" => "min",
        other => panic!("{other} has no Math twin"),
    };
    format!("Math.{operation}({receiver}, {arguments})")
}

#[test]
fn every_new_case_runs_its_assertions_and_gives_what_its_math_twin_gives() {
    let mut calls = 0;
    let mut kept = 0;
    let mut assertions = 0;
    for (title, lines) in COUNTERPARTS {
        let case = own_case(title);
        let count = assertion_count(&case.source);
        assert!(count > 0, "{title} asserts its behavior");
        assert!(case.expected.is_some(), "{title} declares its return");
        let twin = common::Case {
            title: format!("{title}, spelled with Math"),
            source: twin_of(&case.source, lines),
            expected: case.expected.clone(),
        };
        assert_eq!(assertion_count(&twin.source), count, "{title}");
        assert_eq!(
            run_checked(&case, count),
            run_checked(&twin, count),
            "{title}"
        );
        calls += alias_calls(&case.source);
        kept += alias_calls(&twin.source);
        assertions += count;
    }
    assert_eq!(calls, 26);
    assert_eq!(kept, 1);
    assert_eq!(assertions, 13);
}

#[test]
fn removing_the_coercion_from_any_line_fails_its_case() {
    let mut decided = 0;
    for (title, lines) in COUNTERPARTS {
        let case = own_case(title);
        let count = assertion_count(&case.source);
        let unpaired = (title == SHADOWED.0).then_some(SHADOWED.1);
        for written in lines.iter().map(|(written, _)| *written).chain(unpaired) {
            let removed = uncoerced(written);
            assert_eq!(alias_calls(&removed), 0, "{removed}");
            assert_eq!(case.source.matches(written).count(), 1, "{written}");
            let mutant = common::Case {
                title: format!("{title}, without the coercion of {written}"),
                source: case.source.replacen(written, &removed, 1),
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
    assert_eq!(decided, 21);
}

#[test]
fn each_name_gives_its_math_operation_over_the_value_grid() {
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    written.run(GRID_SETUP).unwrap();
    spelled.run(GRID_SETUP).unwrap();
    let mut counts = [0_usize; 4];
    for receiver in RECEIVERS {
        let same = spelled.run(&format!("({receiver})")).unwrap();
        for lower in BOUNDS {
            let mut calls = vec![
                ("coerceAtLeast", lower.to_string()),
                ("coerceAtMost", lower.to_string()),
            ];
            for upper in BOUNDS {
                calls.push(("coerceIn", format!("{lower}, {upper}")));
            }
            for (name, arguments) in calls {
                let call = format!("({receiver}).{name}({arguments})");
                let twin = math_twin(&format!("({receiver})"), name, &arguments);
                let actual = written.run(&call).unwrap();
                let expected = spelled.run(&twin).unwrap();
                assert!(
                    same_value(&actual, &expected),
                    "{call}: {actual:?} {expected:?}"
                );
                let category = match &actual {
                    Value::Undefined => 0,
                    Value::Number(number) if number.is_nan() => 1,
                    _ if same_value(&actual, &same) => 2,
                    _ => 3,
                };
                counts[category] += 1;
            }
        }
    }
    assert_eq!(counts.iter().sum::<usize>(), 13 * 28 * (28 + 2));
    assert!(
        counts.iter().all(|count| *count > RECEIVERS.len()),
        "{counts:?}"
    );
}

#[test]
fn each_name_gives_its_math_operation_in_every_context() {
    let mut agreed = 0;
    for (receiver, name, arguments) in CONTEXT_CALLS {
        let call = format!("({receiver}).{name}({arguments})");
        let twin = math_twin(&format!("({receiver})"), name, arguments);
        for context in CONTEXTS {
            gives_as_twin(
                &format!("{GRID_SETUP}{}", context.replace("CALL", &call)),
                &format!("{GRID_SETUP}{}", context.replace("CALL", &twin)),
            );
            agreed += 1;
        }
        let written = outcome(&format!("{GRID_SETUP}{}", CONDITION.replace("CALL", &call)));
        let spelled = outcome(&format!("{GRID_SETUP}{}", CONDITION.replace("CALL", &twin)));
        assert!(written.is_ok(), "{call}: {written:?}");
        assert_eq!(written, spelled, "{call}");
        agreed += 1;
        let expected = outcome(&format!("{GRID_SETUP}String({twin})")).unwrap();
        let source = format!(
            "{GRID_SETUP}assert: String({call}), {expected}\nassert(String({call}), {expected})\n1"
        );
        let mut runtime = Runtime::new();
        assert_eq!(outcome_in(&mut runtime, &source), Ok(json!(1)), "{source}");
        assert_eq!(runtime.assertions_run(), 2, "{source}");
        assert!(runtime.take_assertions().is_empty(), "{source}");
    }
    assert_eq!(agreed, 6 * (16 + 1));
}

#[test]
fn every_way_of_writing_the_receiver_coerces_it() {
    let mut forms = 0;
    for (template, receiver, twin_receiver) in FORMS {
        for (name, arguments) in [
            ("coerceIn", "0, 10"),
            ("coerceAtLeast", "0"),
            ("coerceAtMost", "10"),
        ] {
            let alias = template.replace("CALL", &format!("{receiver}.{name}({arguments})"));
            let twin = template.replace("CALL", &math_twin(twin_receiver, name, arguments));
            let result = gives_as_twin(
                &format!("{FORM_SETUP}{alias}"),
                &format!("{FORM_SETUP}{twin}"),
            );
            assert!(result.is_number() || result.is_array(), "{alias}: {result}");
            forms += 1;
        }
    }
    assert_eq!(forms, 63);
    assert_eq!(outcome("Math = 5\nMath.coerceIn(1, 3)"), Ok(json!(3)));
    assert_eq!(outcome("x = 5\nx.coerceIn(1, 3; 4, 6)"), Ok(json!([3, 5])));
    assert_eq!(
        outcome("x = 5\n[x.coerceIn(1, 3,), x.coerceAtLeast(7,)]"),
        Ok(json!([3, 7]))
    );
    assert_eq!(
        outcome(
            "x = 12\n[x.coerceIn(0, 10).coerceAtLeast(11), x.coerceAtMost(3).toString(), x.coerceAtLeast(0).equals(12)]"
        ),
        Ok(json!([11, "3", true]))
    );
}

#[test]
fn the_receiver_is_evaluated_before_the_bounds_and_their_errors_propagate() {
    let tick = "marks = []\ndef tick(v):\n    marks.push(v)\n    return v\n";
    assert_eq!(
        gives_as_twin(
            &format!("{tick}r = tick(5).coerceIn(tick(1), tick(3))\n[r, marks]"),
            &format!("{tick}r = Math.clamp(tick(5), tick(1), tick(3))\n[r, marks]"),
        ),
        json!([3, [5, 1, 3]])
    );
    assert_eq!(
        gives_as_twin(
            &format!(
                "{tick}[tick(-4).coerceAtLeast(tick(0)), tick(9).coerceAtMost(tick(2)), marks]"
            ),
            &format!("{tick}[Math.max(tick(-4), tick(0)), Math.min(tick(9), tick(2)), marks]"),
        ),
        json!([0, 2, [-4, 0, 9, 2]])
    );
    let boom = "def boom(label): throw label\n";
    for (alias, twin, thrown) in [
        (
            "boom(\"r\").coerceIn(boom(\"a\"), boom(\"b\"))",
            "Math.clamp(boom(\"r\"), boom(\"a\"), boom(\"b\"))",
            "r",
        ),
        (
            "(5).coerceIn(boom(\"a\"), boom(\"b\"))",
            "Math.clamp(5, boom(\"a\"), boom(\"b\"))",
            "a",
        ),
        (
            "(5).coerceIn(1, boom(\"b\"))",
            "Math.clamp(5, 1, boom(\"b\"))",
            "b",
        ),
        (
            "(5).coerceAtLeast(boom(\"a\"))",
            "Math.max(5, boom(\"a\"))",
            "a",
        ),
        (
            "(5).coerceAtMost(boom(\"a\"))",
            "Math.min(5, boom(\"a\"))",
            "a",
        ),
    ] {
        let written = format!("{boom}try: {alias} catch: error");
        let spelled = format!("{boom}try: {twin} catch: error");
        assert_eq!(outcome(&written), Ok(json!(thrown)), "{written}");
        assert_eq!(outcome(&written), outcome(&spelled), "{written}");
    }
}

#[test]
fn declarations_record_the_dependencies_of_the_math_operations() {
    let mut steps = 0;
    for program in [
        &[
            ("raw = 12", "raw = 12"),
            ("low = 0", "low = 0"),
            ("high = 10", "high = 10"),
            (
                "level = raw.coerceIn(low, high)",
                "level = Math.clamp(raw, low, high)",
            ),
            ("first = level.value", "first = level.value"),
            ("raw = -3", "raw = -3"),
            ("low = -1", "low = -1"),
            ("high = -2", "high = -2"),
            ("[first, level]", "[first, level]"),
        ][..],
        &[
            ("box = {n: 7}", "box = {n: 7}"),
            ("floor = 8", "floor = 8"),
            (
                "hit = box.n.coerceAtLeast(floor)",
                "hit = Math.max(box.n, floor)",
            ),
            ("box.n = 9", "box.n = 9"),
            ("hit", "hit"),
            ("floor = 11", "floor = 11"),
            ("hit", "hit"),
        ][..],
        &[
            ("xs = [4, 9]", "xs = [4, 9]"),
            (
                "cap = xs.length.coerceAtMost(3)",
                "cap = Math.min(xs.length, 3)",
            ),
            ("xs.push(1)", "xs.push(1)"),
            ("cap", "cap"),
            ("xs.push(2)", "xs.push(2)"),
            ("cap", "cap"),
        ][..],
        &[
            ("class Tank", "class Tank"),
            (
                "$Tank.level = $Tank.raw.coerceIn(0, $Tank.size)",
                "$Tank.level = Math.clamp($Tank.raw, 0, $Tank.size)",
            ),
            ("a = Tank(raw=12, size=10)", "a = Tank(raw=12, size=10)"),
            ("b = Tank(raw=-3, size=10)", "b = Tank(raw=-3, size=10)"),
            ("a.size = 20", "a.size = 20"),
            ("b.raw = 4", "b.raw = 4"),
            ("Tank.map(t -> t.level)", "Tank.map(t -> t.level)"),
        ][..],
        &[
            ("o = {}", "o = {}"),
            (
                "y = (5).coerceAtLeast(o.missing)",
                "y = Math.max(5, o.missing)",
            ),
            ("first = y.value", "first = y.value"),
            ("o.missing = 9", "o.missing = 9"),
            ("[first, y]", "[first, y]"),
        ][..],
        &[
            ("lo = null", "lo = null"),
            ("y = (5).coerceAtLeast(lo)", "y = Math.max(5, lo)"),
            ("first = y.value", "first = y.value"),
            ("lo = 7", "lo = 7"),
            ("[first, y]", "[first, y]"),
        ][..],
    ] {
        steps += steps_as_twin(program);
    }
    assert_eq!(steps, 39);
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    written
        .run("n = 5\nlo = 1\nbox = {hi: 3}\na = n.coerceIn(lo, box.hi)\nb = n.coerceAtLeast(lo)\nc = box.hi.coerceAtMost(n)")
        .unwrap();
    spelled
        .run("n = 5\nlo = 1\nbox = {hi: 3}\na = Math.clamp(n, lo, box.hi)\nb = Math.max(n, lo)\nc = Math.min(box.hi, n)")
        .unwrap();
    for name in ["a", "b", "c"] {
        let reads = dependencies(&written, name);
        assert!(!reads.is_empty(), "{name}");
        assert_eq!(reads, dependencies(&spelled, name), "{name}");
    }
}

#[test]
fn coercions_stay_live_roll_back_and_follow_instances_created_before_and_after() {
    for (alias, twin, expected) in [
        (
            "reading = 140\nlevel = reading.coerceIn(0, 100)\nreading = 70\nlevel",
            "reading = 140\nlevel = Math.clamp(reading, 0, 100)\nreading = 70\nlevel",
            json!(70),
        ),
        (
            "class Tank\nTank(raw=12)\n$Tank.level = $Tank.raw.coerceIn(0, 10)\nTank(raw=-3)\nTank.map(t -> t.level)",
            "class Tank\nTank(raw=12)\n$Tank.level = Math.clamp($Tank.raw, 0, 10)\nTank(raw=-3)\nTank.map(t -> t.level)",
            json!([10, 0]),
        ),
        (
            "bad = false\ndef check(v):\n    if bad:\n        throw \"bad value\"\n    return v\nx = 12\nok = x.coerceIn(0, check(10))\ntry: bad = true catch: [error, bad, ok]",
            "bad = false\ndef check(v):\n    if bad:\n        throw \"bad value\"\n    return v\nx = 12\nok = Math.clamp(x, 0, check(10))\ntry: bad = true catch: [error, bad, ok]",
            json!(["bad value", false, 10]),
        ),
        (
            "x = 12\nlo = 0\nhi = 10\ny := x.coerceIn(lo, hi)\nx = -4\n[y, x.coerceIn(lo, hi)]",
            "x = 12\nlo = 0\nhi = 10\ny := Math.clamp(x, lo, hi)\nx = -4\n[y, Math.clamp(x, lo, hi)]",
            json!([10, 0]),
        ),
        (
            "x = 12\ny = x.value.coerceIn(0, 10)\nx = -4\ny",
            "x = 12\ny = Math.clamp(x.value, 0, 10)\nx = -4\ny",
            json!(10),
        ),
        (
            "x = 12\ny = x.coerceIn(0, 10)\nr = suppose x = 4: y\n[r, y]",
            "x = 12\ny = Math.clamp(x, 0, 10)\nr = suppose x = 4: y\n[r, y]",
            json!([4, 10]),
        ),
        (
            "x = 12\nr = suppose x = 4: x.coerceIn(0, 10)\n[r, x.coerceIn(0, 10)]",
            "x = 12\nr = suppose x = 4: Math.clamp(x, 0, 10)\n[r, Math.clamp(x, 0, 10)]",
            json!([4, 10]),
        ),
        (
            "x = 5\nx = 12\nx = -4\n[x@first.coerceIn(0, 10), x@previous.coerceAtMost(10), x@last.coerceAtLeast(0)]",
            "x = 5\nx = 12\nx = -4\n[Math.clamp(x@first, 0, 10), Math.min(x@previous, 10), Math.max(x@last, 0)]",
            json!([5, 10, 0]),
        ),
        (
            "x = 12\nx .= coerceIn(0, 10)\nx",
            "x = 12\nx = Math.clamp(x, 0, 10)\nx",
            json!(10),
        ),
    ] {
        assert_eq!(gives_as_twin(alias, twin), expected, "{alias}");
    }
}

#[test]
fn why_and_affects_show_the_call_as_written() {
    let program = "raw = 12\nlow = 0\nhigh = 10\nlevel = raw.coerceIn(low, high)\n";
    let rule = "level = raw.coerceIn(low,high)";
    assert_eq!(
        outcome(&format!("{program}why level")),
        Ok(json!([
            {"from": ["raw", "low", "high"], "holds": 10, "node": "level", "rule": rule, "state": "derived"},
            {"from": [], "holds": 12, "node": "raw", "rule": "raw = 12", "state": "stated"},
            {"from": [], "holds": 0, "node": "low", "rule": "low = 0", "state": "stated"},
            {"from": [], "holds": 10, "node": "high", "rule": "high = 10", "state": "stated"}
        ]))
    );
    assert_eq!(
        outcome(&format!("{program}affects raw")),
        Ok(json!([
            {"from": ["raw", "low", "high"], "holds": 10, "node": "level", "rule": rule, "state": "derived"}
        ]))
    );
    for (name, arguments, shown, holds) in [
        ("coerceIn", "0, 10", "0,10", 10),
        ("coerceAtLeast", "5", "5", 12),
        ("coerceAtMost", "5", "5", 5),
    ] {
        let source = format!("n = 12\ny = n.{name}({arguments})\nwhy y");
        assert_eq!(
            outcome(&source),
            Ok(json!([
                {"from": ["n"], "holds": holds, "node": "y", "rule": format!("y = n.{name}({shown})"), "state": "derived"},
                {"from": [], "holds": 12, "node": "n", "rule": "n = 12", "state": "stated"}
            ])),
            "{source}"
        );
    }
}

#[test]
fn a_standing_call_reads_its_name_on_each_evaluation() {
    let standing = "x = 5\ny = x.coerceIn(1, 3)\n";
    for (written, expected) in [
        ("x = 2", json!(2)),
        ("x = 1.5", json!(1.5)),
        ("x = -1 / 0", json!(1)),
        ("x = {a: 1}", json!(null)),
        ("class K\nx = K()", json!(null)),
        ("x = null", json!(null)),
    ] {
        let source = format!("{standing}{written}\ny");
        assert_eq!(outcome(&source), Ok(expected), "{source}");
    }
    assert_eq!(
        outcome(
            "x = 5\ny = x.coerceIn(1, 3)\nx = {}\na = y.value\nx = 2\nb = y.value\nx = null\n[a, b, y]"
        ),
        Ok(json!([null, 2, null]))
    );
}

#[test]
fn objects_instances_members_and_missing_receivers_keep_their_readings() {
    for (source, expected) in [
        (
            "class P:\n    pass\np = P()\n[p.coerceIn(1, 3), typeof p.coerceAtLeast(1), p.coerceAtMost(1)]",
            json!([null, "undefined", null]),
        ),
        (
            "o = {a: 1}\n[o.coerceIn(1, 3), typeof o.coerceAtMost(1)]",
            json!([null, "undefined"]),
        ),
        (
            "[null.coerceIn(1, 3), null.coerceAtLeast(1)]",
            json!([null, null]),
        ),
        (
            "o = {}\n[o.missing.coerceIn(1, 3), o.missing.coerceAtMost(1)]",
            json!([null, null]),
        ),
        (
            "marks = []\ndef tick(v):\n    marks.push(v)\n    return v\nx = null\n[x.coerceIn(tick(1), tick(2)), x.coerceAtMost(tick(3)), marks]",
            json!([null, null, []]),
        ),
        (
            "o = {coerceIn: (a, b) -> a + b}\no.coerceIn(1, 3)",
            json!(4),
        ),
        (
            "o = {coerceAtLeast: (a) -> a * 2}\no.coerceAtLeast(4)",
            json!(8),
        ),
        (
            "class P:\n    def coerceIn(a, b) => 99\np = P()\np.coerceIn(1, 3)",
            json!(99),
        ),
        (
            "class P:\n    def coerceAtMost(a) => \"mine\"\np = P()\np.coerceAtMost(1)",
            json!("mine"),
        ),
        (
            "class Tank\n$Tank.shown = $Tank.coerceIn(0, 10)\nt = Tank()\n[typeof t.shown, t.shown]",
            json!(["null", null]),
        ),
        (
            "x = 5\n[x.coerceIn, typeof x.coerceAtLeast, typeof (1).coerceAtMost]",
            json!([null, "undefined", "undefined"]),
        ),
        ("xs = [1, 2]\nxs.map(.coerceIn)", json!([null, null])),
        ("x = 5\nf = x.coerceIn\n[f, f(1, 3)]", json!([null, null])),
        (
            "def coerceIn(a, b, c) => \"mine\"\ncoerceAtLeast = 7\n[coerceIn(5, 1, 3), coerceAtLeast]",
            json!(["mine", 7]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn the_aliases_never_read_the_name_math() {
    for (source, expected) in [
        (
            "Math = {clamp: (v, low, high) -> 99, max: (a, b) -> 98, min: (a, b) -> 97}\nx = 5\n[x.coerceIn(1, 3), x.coerceAtLeast(7), x.coerceAtMost(3), Math.clamp(x, 1, 3)]",
            json!([3, 7, 3, 99]),
        ),
        (
            "def f(Math) => [(5).coerceIn(0, 4), Math.clamp(5, 0, 4)]\nf({clamp: (a, b, c) -> 99})",
            json!([4, 99]),
        ),
        (
            "class Math\nx = 5\n[x.coerceIn(1, 3), Math.clamp(x, 1, 3)]",
            json!([3, 3]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn a_call_without_an_argument_keeps_the_error_of_an_unknown_method() {
    let error = Runtime::new()
        .run("x = 5\nx.coerceIn()")
        .expect_err("a call without an argument raises");
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "number.coerceIn is not a function");
    assert_eq!(error.position(), Some(Position::new(2, 1)));
}

#[test]
fn the_public_runtime_returns_numbers() {
    let mut runtime = Runtime::new();
    for (source, expected) in [
        ("(5).coerceIn(1, 3)", 3.0),
        ("(-5).coerceAtLeast(0)", 0.0),
        ("(5).coerceAtMost(3)", 3.0),
        ("(5).coerceIn(9, 1)", 1.0),
        ("(1 / 0).coerceAtMost(3)", 3.0),
    ] {
        assert!(
            same_value(&runtime.run(source).unwrap(), &Value::Number(expected)),
            "{source}"
        );
    }
    let Value::Number(number) = runtime.run("Number.NaN.coerceIn(0, 1)").unwrap() else {
        panic!("a NaN receiver gives a number");
    };
    assert!(number.is_nan());
}

#[test]
fn the_documents_show_the_cases_they_name() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Kotlin coercion method aliases\n\n```\n")
        .expect("the language reference documents the coercion aliases");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[16,20,16]"));
    for line in [
        "value.coerceIn(lower, upper)           Kotlin spelling on numbers: exactly Math.clamp(value, lower, upper), with two arguments only (NUC 266)",
        "value.coerceAtLeast(lower)             Kotlin spelling on numbers: exactly Math.max(value, lower), with one argument only (NUC 266)",
        "value.coerceAtMost(upper)              Kotlin spelling on numbers: exactly Math.min(value, upper), with one argument only (NUC 266)",
        "instance `coerceIn(lower, upper)`, `coerceAtLeast(lower)` and `coerceAtMost(upper)`, exactly `Math.clamp(number, lower, upper)`, `Math.max(number, lower)` and `Math.min(number, upper)` ([NUC 266](nuc-0266.md))",
        "[root contract](../nucleoid.spec.md#kotlin-coercion-method-aliases)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    for (document, link, contract) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 266](docs/nuc-0266.md)",
            "(nucleoid.spec.md#kotlin-coercion-method-aliases)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 266](nuc-0266.md)",
            "(../nucleoid.spec.md#kotlin-coercion-method-aliases)",
        ),
    ] {
        assert!(document.contains(link), "{link}");
        assert!(document.contains(contract), "{contract}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Kotlin coercion method aliases\n")
        .expect("the specification states the coercion aliases");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for text in [
        format!("`{first}`"),
        format!("`{last}`"),
        "[NUC 266](docs/nuc-0266.md)".to_string(),
        "`tests/kotlin_coercion_aliases.rs`".to_string(),
    ] {
        assert!(contract.contains(&text), "{text}");
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-kotlin-coercion-aliases-{label}-{}.nuc",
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
        if let Err(error) = std::fs::remove_file(&self.0) {
            eprintln!("{} stays: {error}", self.0.display());
        }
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
fn files_graphs_states_checks_and_repl_sessions_match_the_math_spelling() {
    let file = SourceFile::new("file");
    let program = "raw = 12\nlow = 0\nhigh = 10\nlevel = raw.coerceIn(low, high)\nfloor = raw.coerceAtLeast(14)\ncap = raw.coerceAtMost(low)\nfirst = level.value\nraw = -3\n[first, level, floor, cap]";
    let twin = "raw = 12\nlow = 0\nhigh = 10\nlevel = Math.clamp(raw, low, high)\nfloor = Math.max(raw, 14)\ncap = Math.min(raw, low)\nfirst = level.value\nraw = -3\n[first, level, floor, cap]";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "10,0,14,-3"),
            (&["--json"][..], "[10.0,0.0,14.0,-3.0]"),
            (&["--graph"][..], "10,0,14,-3"),
            (&["--state"][..], "10,0,14,-3"),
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
        "n = 4\nflag = 0\nif n.coerceAtLeast(5) > 5:\n    flag = 1\nn = 7\nflag",
        &["--graph"],
    );
    assert!(graph.status.success(), "{graph:?}");
    let shown = lines(&graph.stdout);
    for line in [
        "1",
        "    updates  if(n.coerceAtLeast(5)>5)",
        "  if(n.coerceAtLeast(5)>5) [if]",
        "    reads    n",
    ] {
        assert!(shown.iter().any(|shown| shown == line), "{line} {shown:?}");
    }
    let session = "raw = 12\nlevel = raw.coerceIn(0, 10)\nraw = -3\nlevel\n(5).coerceAtMost(3)\n.state\n.exit\n";
    let spelled_session = "raw = 12\nlevel = Math.clamp(raw, 0, 10)\nraw = -3\nlevel\nMath.min(5, 3)\n.state\n.exit\n";
    for (options, expected, state) in [
        (
            &["--plain"][..],
            ["12", "10", "-3", "0", "3"],
            "  level = 0.0",
        ),
        (
            &["--plain", "--json"][..],
            ["12.0", "10.0", "-3.0", "0.0", "3.0"],
            "{\"classes\":[],\"variables\":[{\"name\":\"raw\",\"value\":-3.0},{\"name\":\"level\",\"value\":0.0}]}",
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
fn the_synthesized_records_run_their_returns_as_their_math_twins() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.266.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut twins = RECORD_COUNTERPARTS.iter();
    let mut calls = 0;
    let mut bound = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-266-{:04}", index + 1));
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
        if record.code.starts_with("Math = ") {
            bound += 1;
            continue;
        }
        let pair = twins
            .next()
            .unwrap_or_else(|| panic!("{} has a twin", record.id));
        let twin = common::Case {
            title: format!("{}, spelled with Math", record.id),
            source: twin_of(&record.code, &[*pair]),
            expected: record.returns.clone(),
        };
        let (spelled_value, spelled_graph) = run_checked(&twin, count);
        assert_eq!(value, spelled_value, "{}", record.id);
        assert_eq!(graph, spelled_graph, "{}", record.id);
    }
    assert!(twins.next().is_none());
    assert_eq!(calls, 17);
    assert_eq!(bound, 1);
}

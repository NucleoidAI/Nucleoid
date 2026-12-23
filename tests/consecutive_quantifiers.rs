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
use nucleoid::lang::ast::quantified::Quantified;
use nucleoid::lang::ast::{
    BinaryOp, Expr, LogicalOp, Quantifier, Stmt, parse, parse_expression, parse_program,
};
use nucleoid::scope::Scope;
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid keeps consecutive quantifiers live over a list and a class's instances",
    "Nucleoid reads an enclosing binder in the condition of a consecutive quantifier",
    "Nucleoid applies consecutive quantifiers in class level rules and rolls back a failed statement",
];
const REFERENCE_TITLE: &str =
    "Nucleoid states that every two neighbors meet a condition with all consecutive";
const FEATURES_TITLE: &str =
    "Consecutive quantifiers tell when no two neighboring tiles share a color";
const EXAMPLES_TITLE: &str = "Consecutive quantifiers find the ridges that rise to a summit";
const CONTROL: &str = "successions";

struct Counterpart {
    document: usize,
    title: &'static str,
    source: &'static str,
    quantifiers: usize,
    assertions: usize,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        document: 0,
        title: SPEC_TITLES[0],
        source: "class Stop(this.km)\nxs = 3, 6, 8, 7\ngentle = max of xs[1:].zip(xs, (-)) <= 3\ndoubled = any w in xs.windows(2): w[1] == w[0] * 2\nspaced = all w in Stop.windows(2): w[1].km - w[0].km >= 10\nassert: [gentle, doubled, spaced], [true, true, true]\ndepot = Stop(5)\nStop(12)\nxs.push(11)\nassert: [gentle, doubled, spaced], [false, true, false]\ndepot.km = 2\nxs.pop()\nassert: [gentle, doubled, spaced], [true, true, true]\nxs.shift()\nStop(20)\n[gentle, doubled, spaced]",
        quantifiers: 3,
        assertions: 3,
        before: 194,
        after: 176,
    },
    Counterpart {
        document: 0,
        title: SPEC_TITLES[1],
        source: "class Runner(this.laps, this.fade)\nann = Runner([61, 63, 62], 2)\nRunner([58, 59, 60], 1)\nsteady = all r in Runner: max of r.laps[1:].zip(r.laps, (-)) <= r.fade\nassert: steady, true\nann.laps.push(66)\nassert: steady, false\nann.fade = 4\nassert: steady, true\nRunner([64, 70], 5)\nsteady",
        quantifiers: 1,
        assertions: 3,
        before: 117,
        after: 113,
    },
    Counterpart {
        document: 0,
        title: SPEC_TITLES[2],
        source: "class Stop(this.km)\nclass Route\na = Stop(0)\nb = Stop(40)\nc = Stop(70)\nline = Route(stops=[a, b, c] gap=50)\n$Route.linked = .stops.windows(2).every([s, t] -> t.km - s.km <= .gap)\nspread = all w in Stop.windows(2): w[1].km - w[0].km >= 20\nassert: [line.linked, spread], [true, true]\nassert: (why line.linked).map(e -> e.node), [\"line.linked\", \"line.stops\", \"b.km\", \"a.km\", \"line.gap\", \"c.km\"]\ntry: c.km = 130; assert: [line.linked, spread], [false, true]; throw 1 catch: assert: error, 1\nassert: [line.linked, spread], [true, true]\nStop(80)\nexpress = Route(stops=[a, c] gap=60)\n[line.linked, express.linked, spread]",
        quantifiers: 2,
        assertions: 5,
        before: 240,
        after: 231,
    },
    Counterpart {
        document: 1,
        title: REFERENCE_TITLE,
        source: "temps = 12, 14, 13, 17\np = temps.windows(2)\nsteady = k -> all w in p: max of w - min of w <= k\ncrosses = k -> any w in p: k > w[0] and <= w[1]\nassert: [steady(2), steady(4), crosses(15)], [false, true, true]\ntemps.pop()\nassert: [steady(2), crosses(15)], [true, false]\ntemps.push(10)\n[steady(2), steady(3), crosses(13)]",
        quantifiers: 2,
        assertions: 2,
        before: 136,
        after: 131,
    },
    Counterpart {
        document: 2,
        title: FEATURES_TITLE,
        source: "tiles = \"red\", \"blue\", \"red\", \"green\"\nalternating = true not in tiles[1:].zip(tiles, (==))\nassert: alternating, true\ntiles.push(\"green\")\nassert: alternating, false\ntiles.pop()\ntiles.push(\"blue\")\nalternating",
        quantifiers: 1,
        assertions: 2,
        before: 63,
        after: 59,
    },
    Counterpart {
        document: 3,
        title: EXAMPLES_TITLE,
        source: "class Ridge\nnorth = Ridge(heights=[2, 5, 3])\neast = Ridge(heights=[1, 2, 4])\nsummits = Ridge.filter(r -> r.heights.windows(3).some([a, b, c] -> b > a and > c))\nassert: summits, [north]\neast.heights.push(3)\nassert: summits, [north, east]\nnorth.heights.shift()\nsummits",
        quantifiers: 1,
        assertions: 2,
        before: 105,
        after: 98,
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

fn documents() -> [Vec<common::Case>; 4] {
    [
        common::cases(include_str!("../nucleoid.spec.md")),
        common::cases(include_str!("reference.md")),
        common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
    ]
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

fn consecutive_nodes(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("Consecutive {")
        .count()
}

fn name(name: &str) -> Expr {
    Expr::Identifier(name.to_string())
}

fn expression(source: &str) -> Expr {
    parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn consecutive(quantifier: Quantifier, names: &[&str], collection: Expr, condition: Expr) -> Expr {
    Expr::Consecutive {
        quantifier,
        binders: names.iter().map(ToString::to_string).collect(),
        collection: Box::new(collection),
        condition: Box::new(condition),
    }
}

fn binary(operator: BinaryOp, left: Expr, right: Expr) -> Expr {
    Expr::Binary {
        operator,
        left: Box::new(left),
        right: Box::new(right),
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

fn written(source: &str) -> serde_json::Value {
    assert!(consecutive_nodes(source) > 0, "{source}");
    evaluate(source)
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    json_of(&runtime, &value)
}

fn checked(runtime: &mut Runtime, source: &str) -> serde_json::Value {
    let count = common::assertions::protected_assertions(&tree(source)).len();
    let case = common::Case {
        title: "consecutive quantifier".to_string(),
        source: source.to_string(),
        expected: None,
    };
    let before = runtime.assertions_run();
    let value = common::check_with_count(runtime, &case, count)
        .unwrap_or_else(|reason| panic!("{source}\n{reason}"));
    assert_eq!(runtime.assertions_run() - before, count, "{source}");
    json_of(runtime, &value)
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

fn windowed(word: &str, names: &[&str], collection: &str, condition: &str) -> String {
    let method = if word == "any" { "some" } else { "every" };
    format!(
        "{collection}.windows({}).{method}([{}] -> {condition})",
        names.len(),
        names.join(", ")
    )
}

fn quantifier(word: &str, names: &[&str], collection: &str, condition: &str) -> String {
    format!(
        "{word} consecutive {} in {collection}: {condition}",
        names.join(", ")
    )
}

fn controlled(text: &str) -> String {
    text.replace(CONTROL, "consecutive")
}

fn accepted_reading(source: &str) {
    let control = source.replace("consecutive", CONTROL);
    let tokens = tokenize(source).map(|tokens| format!("{tokens:?}"));
    let control_tokens = tokenize(&control).map(|tokens| controlled(&format!("{tokens:?}")));
    assert_eq!(
        tokens.map_err(|error| error.to_string()),
        control_tokens.map_err(|error| controlled(&error.to_string())),
        "{source}"
    );
    let parsed = parse(source).map(|statements| format!("{statements:?}"));
    assert!(parsed.is_ok(), "{source}");
    let control_parsed = parse(&control).map(|statements| controlled(&format!("{statements:?}")));
    assert_eq!(
        parsed.map_err(|error| error.to_string()),
        control_parsed.map_err(|error| controlled(&error.to_string())),
        "{source}"
    );
    assert_eq!(
        format!("{:?}", outcome(source)),
        controlled(&format!("{:?}", outcome(&control))),
        "{source}"
    );
    let expression = parse_expression(source).map(|expression| format!("{expression:?}"));
    let control_expression =
        parse_expression(&control).map(|expression| controlled(&format!("{expression:?}")));
    assert_eq!(
        expression.map_err(|error| error.to_string()),
        control_expression.map_err(|error| controlled(&error.to_string())),
        "{source}"
    );
}

#[test]
fn every_new_case_runs_as_its_accepted_counterpart() {
    let documents = documents();
    for counterpart in &COUNTERPARTS {
        let case = documents[counterpart.document]
            .iter()
            .find(|case| case.title == counterpart.title)
            .unwrap_or_else(|| panic!("{} is in its document", counterpart.title));
        let spelling = counterpart.source;
        assert_eq!(consecutive_nodes(&case.source), counterpart.quantifiers);
        assert_eq!(consecutive_nodes(spelling), 0, "{}", counterpart.title);
        assert_eq!(lexer_tokens(&case.source), counterpart.after);
        assert_eq!(lexer_tokens(spelling), counterpart.before);
        assert!(counterpart.after <= counterpart.before);
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(assertions.len(), counterpart.assertions, "{}", case.title);
        assert_eq!(
            common::assertions::protected_assertions(&tree(spelling)),
            assertions,
            "{}",
            counterpart.title
        );
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        let accepted = common::Case {
            title: case.title.clone(),
            source: spelling.to_string(),
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions.len()),
            run_checked(&accepted, assertions.len()),
            "{}",
            counterpart.title
        );
    }
}

#[test]
fn the_documents_state_consecutive_quantifiers() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Consecutive quantifiers\n\n```\n")
        .expect("the language reference documents consecutive quantifiers");
    let (example, _) = section.split_once("```").unwrap();
    let case = documents()[1]
        .iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .map(|case| case.source.clone())
        .expect("the reference case is in the executable reference");
    let (_, source) = case.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    for line in [
        "[NUC 251](nuc-0251.md)",
        "all consecutive a, b in coll: cond    true when cond holds for every two consecutive members (NUC 251)",
        "every consecutive a, b in coll: cond  the same quantifier as all consecutive (NUC 251)",
        "any consecutive a, b in coll: cond    true when cond holds for some two consecutive members (NUC 251)",
        "[consecutive quantifiers](../nucleoid.spec.md#consecutive-quantifiers)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    assert!(include_str!("../FEATURES.md").contains("[NUC 251](docs/nuc-0251.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 251](nuc-0251.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Consecutive quantifiers\n")
        .expect("the specification states consecutive quantifiers");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for line in [
        format!("`{first}`"),
        format!("`{last}`"),
        "`tests/consecutive_quantifiers.rs`".to_string(),
        "[NUC 251](docs/nuc-0251.md)".to_string(),
        "`if all consecutive a, b in xs: b > a:`".to_string(),
        "`if (all consecutive a, b in xs: b > a)`".to_string(),
    ] {
        assert!(contract.contains(&line), "{line}");
    }
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    for line in [
        "consecutiveQuantifier\n    ::= (ALL | EVERY | ANY) 'consecutive' name (COMMA name)+ IN clauseExpression COLON expression ",
        "      | consecutiveQuantifier ",
    ] {
        assert!(grammar.contains(line), "{line}");
    }
}

#[test]
fn a_consecutive_quantifier_builds_one_node_that_renders_grouped() {
    let condition = binary(BinaryOp::Greater, name("b"), name("a"));
    let all = consecutive(Quantifier::All, &["a", "b"], name("xs"), condition.clone());
    assert_eq!(expression("(all consecutive a, b in xs: b > a)"), all);
    assert_eq!(expression("(every consecutive a, b in xs: b > a)"), all);
    assert_eq!(expression("(all consecutive a,b in xs:b>a)"), all);
    assert_eq!(all.to_string(), "(all consecutive a,b in xs:b>a)");
    let any = consecutive(Quantifier::Any, &["a", "b", "c"], name("xs"), condition);
    assert_eq!(expression("(any consecutive a, b, c in xs: b > a)"), any);
    assert_eq!(any.to_string(), "(any consecutive a,b,c in xs:b>a)");
    for (source, canonical) in [
        (
            "ok = all consecutive a, b in xs: b - a <= 3",
            "ok=(all consecutive a,b in xs:b-a<=3)",
        ),
        (
            "ok = every consecutive s, t in Stop: t.km > s.km",
            "ok=(all consecutive s,t in Stop:t.km>s.km)",
        ),
        (
            "ok = any consecutive a, b, c in xs: b > a and b > c",
            "ok=(any consecutive a,b,c in xs:b>a&&b>c)",
        ),
        (
            "ok = all r in Runner: all consecutive a, b in r.laps: b - a <= r.fade",
            "ok=(all r in Runner:(all consecutive a,b in r.laps:b-a<=r.fade))",
        ),
        (
            "$Route.linked = all consecutive s, t in $Route.stops: t.km - s.km <= $Route.gap",
            "$Route.linked=(all consecutive s,t in $Route.stops:t.km-s.km<=$Route.gap)",
        ),
        (
            "ok = (all consecutive a, b in xs: b > a) ? 1 : 2",
            "ok=((all consecutive a,b in xs:b>a)?1:2)",
        ),
        (
            "ok = !(any consecutive a, b in xs: a == b)",
            "ok=!(any consecutive a,b in xs:a==b)",
        ),
        (
            "ok = all consecutive consecutive, b in xs: consecutive < b",
            "ok=(all consecutive consecutive,b in xs:consecutive<b)",
        ),
        (
            "ok = all consecutive s, t in why c |> stated: s.holds",
            "ok=(all consecutive s,t in c|>why|>stated:s.holds)",
        ),
    ] {
        let statements = tree(source);
        assert_eq!(generate_all(&statements), canonical, "{source}");
        assert_eq!(tree(canonical), statements, "{source}");
    }
}

#[test]
fn three_names_stand_at_statement_level_after_assignments_and_returns() {
    let xs = "xs = [1, 4, 6, 2]\n";
    for (source, expected) in [
        ("r = all consecutive a, b, c in xs: c > a\nr", json!(false)),
        ("r = any consecutive a, b, c in xs: c > a\nr", json!(true)),
        (
            "def peak():\n    return any consecutive a, b, c in xs: b > a and b > c\npeak()",
            json!(true),
        ),
        (
            "f = () -> every consecutive a, b, c in xs: c > a\nf()",
            json!(false),
        ),
        (
            "def g() => any consecutive a, b, c, d in xs: d < c\ng()",
            json!(true),
        ),
    ] {
        let program = format!("{xs}{source}");
        assert_eq!(written(&program), expected, "{program}");
    }
    assert_eq!(
        tree("r = all consecutive a, b, c in xs: c > a"),
        vec![Stmt::Assign {
            target: name("r"),
            value: consecutive(
                Quantifier::All,
                &["a", "b", "c"],
                name("xs"),
                binary(BinaryOp::Greater, name("c"), name("a"))
            ),
        }]
    );
}

#[test]
fn consecutive_quantifiers_give_what_windows_every_and_some_give() {
    let collections = [
        ("", "[]"),
        ("", "[7]"),
        ("", "[1, 2]"),
        ("", "[1, 2, 3, 4]"),
        ("", "[3, 1, 4, 1, 5]"),
        ("", "[\"a\", \"b\", \"b\"]"),
        ("", "[true, false, true]"),
        ("", "[1, null, 3]"),
        ("", "[null, null]"),
        ("o = {}\n", "[1, o.k, 2]"),
        ("n = 0 / 0\n", "[n, 1, n]"),
        ("", "[[1], [1], [2]]"),
        ("", "[{v: 1}, {v: 1}, {v: 2}]"),
        ("f = x -> x\n", "[f, f, f]"),
        ("class P\n", "P"),
        ("class P\nP(v=1)\n", "P"),
        ("class P\nP(v=1)\nP(v=3)\nP(v=2)\n", "P"),
        ("class P\nP(v=1)\nP(v=null)\nP(v=2)\n", "P"),
        ("xs = null\n", "xs"),
        ("o = {}\n", "o.k"),
    ];
    let conditions: [(&[&str], &str); 10] = [
        (&["a", "b"], "b > a"),
        (&["a", "b"], "a == b"),
        (&["a", "b"], "a != b"),
        (&["a", "b"], "a"),
        (&["a", "b"], "b.v > a.v"),
        (&["a", "b"], "true"),
        (&["a", "b"], "false"),
        (&["a", "b", "c"], "b > a and b > c"),
        (&["a", "b", "c"], "a == c"),
        (&["a", "b", "c", "d"], "true"),
    ];
    let mut compared = 0;
    for (setup, collection) in collections {
        for (names, condition) in conditions {
            for word in ["all", "every", "any"] {
                let quantified = quantifier(word, names, collection, condition);
                let spelled = windowed(word, names, collection, condition);
                for shape in [
                    "r = (@)\n[r, (why r).map(e -> e.node)]",
                    "(@)",
                    "seen = []\nr = [(@)]\nr",
                ] {
                    let written = format!("{setup}{}", shape.replace('@', &quantified));
                    let spelling = format!("{setup}{}", shape.replace('@', &spelled));
                    assert!(consecutive_nodes(&written) > 0, "{written}");
                    assert_eq!(outcome(&written), outcome(&spelling), "{written}");
                    compared += 1;
                }
            }
        }
    }
    assert_eq!(compared, 1_800);
    for (source, expected) in [
        ("all consecutive a, b in [1, 4, 6, 7]: b > a", json!(true)),
        (
            "any consecutive a, b in [1, 4, 6, 7]: b - a == 1",
            json!(true),
        ),
        (
            "all consecutive a, b in [1, 4, 6, 7]: b - a <= 2",
            json!(false),
        ),
        (
            "(any consecutive a, b, c in [1, 4, 3]: b > a and b > c)",
            json!(true),
        ),
        ("all consecutive a, b in []: false", json!(true)),
        ("any consecutive a, b in [5]: true", json!(false)),
        ("(all consecutive a, b, c in [1, 2]: false)", json!(true)),
        ("(any consecutive a, b, c in [1, 2]: true)", json!(false)),
    ] {
        assert_eq!(written(source), expected, "{source}");
    }
}

#[test]
fn runs_are_visited_in_order_and_the_deciding_run_stops_the_walk() {
    let logged = "calls = []\ndef k(a, b):\n    calls.push([a, b])\n    return b > a\n";
    for (source, expected) in [
        (
            "[all consecutive a, b in [1, 2, 0, 4]: k(a, b), calls]",
            json!([false, [[1, 2], [2, 0]]]),
        ),
        (
            "[any consecutive a, b in [3, 2, 5, 1]: k(a, b), calls]",
            json!([true, [[3, 2], [2, 5]]]),
        ),
        (
            "[all consecutive a, b in [1, 2, 3]: k(a, b), calls]",
            json!([true, [[1, 2], [2, 3]]]),
        ),
        (
            "[any consecutive a, b in [3, 2, 1]: k(a, b), calls]",
            json!([false, [[3, 2], [2, 1]]]),
        ),
        (
            "[(all consecutive a, b, c in [1, 2]: k(a, b)), (any consecutive a, b, c in [1, 2]: k(a, b)), calls]",
            json!([true, false, []]),
        ),
        (
            "[(all consecutive a, b, c in [1, 2, 3, 0]: k(a, c)), calls]",
            json!([false, [[1, 3], [2, 0]]]),
        ),
        (
            "class C\nC(k=2)\nC(k=1)\nC(k=3)\n[every consecutive c, d in C: k(c.k, d.k), calls]",
            json!([false, [[2, 1]]]),
        ),
    ] {
        let program = format!("{logged}{source}");
        assert_eq!(written(&program), expected, "{program}");
    }
    let thrown = "def boom(v):\n    if v == 9:\n        throw \"boom\"\n    return true\n";
    assert_eq!(
        written(&format!(
            "{thrown}all consecutive a, b in [2, 1, 9]: b > a and boom(b)"
        )),
        json!(false)
    );
    assert_eq!(
        written(&format!(
            "{thrown}any consecutive a, b in [1, 2, 9]: b > a and boom(b)"
        )),
        json!(true)
    );
    let raised = format!("{thrown}all consecutive a, b in [1, 2, 9]: b > a and boom(b)");
    assert!(consecutive_nodes(&raised) > 0);
    assert_eq!(
        outcome(&raised),
        outcome(&format!("{thrown}any v in [2, 9]: not boom(v)"))
    );
    assert!(outcome(&raised).is_err());
    for (source, expected) in [
        (
            "xs = [1, 2, 3]\nseen = []\nr = [all consecutive a, b in xs: seen.push(a) > 0 and xs.push(9) > 0]\n[r, seen, xs]",
            json!([[true], [1, 2], [1, 2, 3, 9, 9]]),
        ),
        (
            "xs = [1, 2, 3]\nseen = []\nr = [all consecutive a, b in xs: seen.push(b) > 0 and xs.pop() > 0]\n[r, seen, xs]",
            json!([[true], [2, 3], [1]]),
        ),
    ] {
        assert_eq!(written(source), expected, "{source}");
        let spelled = source.replace(
            "all consecutive a, b in xs: ",
            "xs.windows(2).every([a, b] -> ",
        );
        let spelled = spelled.replace("> 0]\n", "> 0)]\n");
        assert_eq!(outcome(&spelled), Ok(expected), "{spelled}");
    }
}

#[test]
fn each_run_spends_one_step_as_a_test_of_all_does() {
    let smallest = |source: &str| {
        (1..=64)
            .find(|limit| {
                let mut runtime = Runtime::new();
                runtime.set_step_limit(NonZeroU64::new(*limit));
                runtime.run(source).is_ok()
            })
            .unwrap_or_else(|| panic!("{source} runs within 64 steps"))
    };
    for (members, items) in [(0, "[]"), (1, "[1]"), (2, "[1, 2]"), (5, "[1, 2, 3, 4, 5]")] {
        let runs = if members > 1 { members - 1 } else { 0 };
        let tests = format!(
            "[{}]",
            (0..runs).map(|_| "1").collect::<Vec<_>>().join(", ")
        );
        let source = format!("r = all consecutive a, b in {items}: true\nr");
        assert!(consecutive_nodes(&source) > 0);
        assert_eq!(
            smallest(&source),
            smallest(&format!("r = all x in {tests}: true\nr")),
            "{source}"
        );
    }
}

#[test]
fn null_collections_store_null_and_other_values_are_not_collections() {
    for source in [
        "xs = null\nok = all consecutive a, b in xs: a < b\nok",
        "ok = any consecutive a, b in null: a\nok",
        "o = {}\nok = every consecutive a, b in o.items: a\nok",
        "o = {}\nok = (all consecutive a, b, c in o.items: a)\nok",
    ] {
        assert_eq!(written(source), json!(null), "{source}");
    }
    for collection in ["5", "\"ab\"", "{a: 1}", "true"] {
        let source = format!("all consecutive a, b in {collection}: a");
        assert!(consecutive_nodes(&source) > 0, "{source}");
        let error = outcome(&source).unwrap_err();
        assert_eq!(
            Err(error.clone()),
            outcome(&format!("all v in {collection}: v")),
            "{source}"
        );
        assert!(error.starts_with("TypeError: "), "{error}");
        assert!(error.contains(" is not a collection"), "{error}");
    }
}

#[test]
fn null_members_settle_as_the_windows_callback_does() {
    for (members, expected) in [
        ("[1, null, 3]", json!([null, null, false])),
        ("[null, null]", json!([null, null, false])),
        ("[1, 2]", json!([true, true, true])),
        ("[2, 1, null]", json!([false, false, false])),
    ] {
        let source = format!(
            "xs = {members}\nr = all consecutive a, b in xs: b > a\ns = xs.windows(2).every([a, b] -> b > a)\nt = all w in xs.windows(2): w[1] > w[0]\n[r, s, t]"
        );
        assert_eq!(written(&source), expected, "{source}");
    }
}

#[test]
fn conditions_read_binders_parameters_this_and_class_level_instances() {
    for (source, expected) in [
        (
            "qs = [1, 2]\nxs = [1, 3, 6]\nall q in qs: all consecutive a, b in xs: b - a >= q",
            json!(true),
        ),
        (
            "qs = [2, 3]\nxs = [1, 3, 6]\nall q in qs: all consecutive a, b in xs: b - a >= q",
            json!(false),
        ),
        (
            "def spaced(xs, gap) => all consecutive a, b in xs: b - a >= gap\n[spaced([1, 4], 3), spaced([1, 2], 3), spaced([], 3)]",
            json!([true, false, true]),
        ),
        (
            "within = k -> any consecutive a, b in [1, 5, 6]: b - a <= k\n[within(1), within(0)]",
            json!([true, false]),
        ),
        (
            "class Box(m):\n    this.m = m\n    def even(xs) => all consecutive a, b in xs: b - a == this.m\nb = Box(2)\n[b.even([1, 3, 5]), b.even([1, 2])]",
            json!([true, false]),
        ),
        (
            "class Box(m):\n    self.m = m\n    def even(self, xs): return all consecutive a, b in xs: b - a == self.m\nb = Box(2)\n[b.even([1, 3, 5]), b.even([1, 2])]",
            json!([true, false]),
        ),
        (
            "def even(xs):\n    m = 3\n    return all consecutive a, b in xs: b - a == m\n[even([1, 4, 7]), even([1, 2])]",
            json!([true, false]),
        ),
        (
            "class R\n$R.ok = all consecutive a, b in $R.xs: b - a >= $R.gap\nr = R(xs=[1, 3, 6], gap=2)\ns = R(xs=[1, 2], gap=2)\n[r.ok, s.ok]",
            json!([true, false]),
        ),
        (
            "class Shape\na = Shape(size=1)\nb = Shape(size=4)\n$Shape.fits = all consecutive p, q in Shape: q.size - p.size <= $Shape.size\nc = Shape(size=6)\n[a.fits, b.fits, c.fits]",
            json!([false, true, true]),
        ),
        (
            "a = 7\nr = all consecutive a, b in [1, 2]: b > a\n[r, a]",
            json!([true, 7]),
        ),
        (
            "class Bidder\nBidder(bids=[3, 5])\nBidder(bids=[4, 4])\nr = [0, 1].map(k -> all consecutive b, c in Bidder: c.bids[k] > b.bids[k])\nr",
            json!([true, false]),
        ),
    ] {
        assert_eq!(written(source), expected, "{source}");
    }
    for (source, spelled) in [
        (
            "qs = [1]\nxs = [1, 3]\nall q in qs: all consecutive a, b in xs: b - a >= q",
            "qs = [1]\nxs = [1, 3]\nall q in qs: xs.windows(2).every([a, b] -> b - a >= q)",
        ),
        (
            "f = q -> all consecutive a, b in [1, 3]: b - a >= q\nf(1)",
            "f = q -> [1, 3].windows(2).every([a, b] -> b - a >= q)\nf(1)",
        ),
        (
            "class Box(m):\n    this.m = m\n    def even(xs) => all consecutive a, b in xs: b - a == this.m\nBox(2).even([1, 3])",
            "class Box(m):\n    this.m = m\n    def even(xs) => xs.windows(2).every([a, b] -> b - a == this.m)\nBox(2).even([1, 3])",
        ),
    ] {
        assert_eq!(written(source), json!(true), "{source}");
        let error = outcome(spelled).unwrap_err();
        assert!(error.starts_with("ReferenceError: "), "{error}");
        assert!(error.contains(" is not defined"), "{error}");
    }
    let unbound = "r = all consecutive a, b in [1, 2]: b > a\na";
    assert!(consecutive_nodes(unbound) > 0);
    assert_eq!(outcome(unbound), outcome("r = all a in [1, 2]: a > 0\na"));
    assert!(outcome(unbound).is_err());
    let hidden = "xs = [1, 2]\nf = () -> a\nr = all consecutive a, b in xs: f()\nr";
    assert!(consecutive_nodes(hidden) > 0);
    assert_eq!(
        outcome(hidden),
        outcome("xs = [1, 2]\nf = () -> a\nr = any a in xs: f()\nr")
    );
    assert!(outcome(hidden).is_err());
}

#[test]
fn consecutive_quantifiers_stay_live_and_explain_themselves() {
    let mut runtime = Runtime::new();
    let initial = "class Stop\na = Stop(km=1)\nb = Stop(km=5)\nc = Stop(km=9)\nxs = [1, 3, 6]\nspaced = all consecutive s, t in Stop: t.km - s.km >= 4\nrising = every consecutive x, y in xs: y > x\n[spaced, rising]";
    assert_eq!(consecutive_nodes(initial), 2);
    assert_eq!(outcome_in(&mut runtime, initial), Ok(json!([true, true])));
    let spaced = NodeKey::variable("spaced");
    let rising = NodeKey::variable("rising");
    for (step, expected, reads) in [
        (
            "[spaced, rising]",
            json!([true, true]),
            &["$Stop", "a.km", "b.km", "c.km"][..],
        ),
        (
            "b.km = 3\n[spaced, rising]",
            json!([false, true]),
            &["$Stop", "a.km", "b.km"][..],
        ),
        (
            "xs = [1, 5, 2]\n[spaced, rising]",
            json!([false, false]),
            &["$Stop", "a.km", "b.km"][..],
        ),
        (
            "d = Stop(km=13)\n[spaced, rising]",
            json!([false, false]),
            &["$Stop", "a.km", "b.km"][..],
        ),
        (
            "b.km = 5\n[spaced, rising]",
            json!([true, false]),
            &["$Stop", "a.km", "b.km", "c.km", "d.km"][..],
        ),
        (
            "xs = [7]\n[spaced, rising]",
            json!([true, true]),
            &["$Stop", "a.km", "b.km", "c.km", "d.km"][..],
        ),
        (
            "c.km = 8\n[spaced, rising]",
            json!([false, true]),
            &["$Stop", "a.km", "b.km", "c.km"][..],
        ),
    ] {
        assert_eq!(outcome_in(&mut runtime, step), Ok(expected), "{step}");
        assert_eq!(dependency_set(&runtime, &spaced), reads, "{step}");
        assert_eq!(dependency_set(&runtime, &rising), ["xs"], "{step}");
    }
    for (probe, expected) in [
        (
            "(why spaced)[0].rule",
            json!("spaced = (all consecutive s,t in Stop:t.km-s.km>=4)"),
        ),
        (
            "(why rising)[0].rule",
            json!("rising = (all consecutive x,y in xs:y>x)"),
        ),
        (
            "(why spaced).map(s => s.node)",
            json!(["spaced", "$Stop", "b.km", "a.km", "c.km"]),
        ),
        ("(affects a.km).map(s => s.node)", json!(["spaced"])),
        ("(affects d.km).map(s => s.node)", json!([])),
        ("(affects xs).map(s => s.node)", json!(["rising"])),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
    }
    let mut spelled = Runtime::new();
    let spelling = initial
        .replace(
            "all consecutive s, t in Stop: t.km - s.km >= 4",
            "Stop.windows(2).every([s, t] -> t.km - s.km >= 4)",
        )
        .replace(
            "every consecutive x, y in xs: y > x",
            "xs.windows(2).every([x, y] -> y > x)",
        );
    assert_eq!(outcome_in(&mut spelled, &spelling), Ok(json!([true, true])));
    for step in [
        "b.km = 3",
        "xs = [1, 5, 2]",
        "d = Stop(km=13)",
        "b.km = 5",
        "xs = [7]",
        "c.km = 8",
    ] {
        let _: Result<serde_json::Value, String> = outcome_in(&mut spelled, step);
    }
    assert_eq!(
        dependency_set(&spelled, &spaced),
        dependency_set(&runtime, &spaced)
    );
    assert_eq!(
        dependency_set(&spelled, &rising),
        dependency_set(&runtime, &rising)
    );
    for probe in [
        "(why spaced).map(s => s.node)",
        "(affects a.km).map(s => s.node)",
        "(affects xs).map(s => s.node)",
        "[spaced, rising]",
    ] {
        assert_eq!(
            outcome_in(&mut spelled, probe),
            outcome_in(&mut runtime, probe),
            "{probe}"
        );
    }
}

#[test]
fn class_level_rules_validate_as_quantifiers_and_failed_statements_roll_back() {
    for word in ["all", "any"] {
        for (collection, condition) in [
            ("C", "x.k == missing"),
            ("C", "missing"),
            ("C", "x.k < 0 and missing"),
            ("missing", "x"),
        ] {
            for population in ["", "C(k=1)\n", "C(k=1)\nC(k=2)\n"] {
                let declared =
                    |rule: String| format!("class C\n{population}$C.p = {rule}\nC.map(c -> c.p)");
                let source = declared(quantifier(word, &["x", "y"], collection, condition));
                assert!(consecutive_nodes(&source) > 0, "{source}");
                let error = outcome(&source).unwrap_err();
                assert!(
                    error.starts_with("ReferenceError: missing is not defined"),
                    "{error}"
                );
                assert_eq!(
                    Err(error),
                    outcome(&declared(format!("{word} x in {collection}: {condition}"))),
                    "{source}"
                );
            }
        }
        for condition in ["x.p", "y.p", "$C.k < y.k", "x.k < y.k"] {
            for population in [
                "",
                "C(k=1)\n",
                "C(k=1)\nC(k=2)\n",
                "C(k=2)\nC(k=1)\nC(k=3)\n",
            ] {
                for tail in ["C.map(c -> c.p)", "C(k=0)\nC.map(c -> c.p)"] {
                    let declared =
                        |rule: String| format!("class C\n{population}$C.p = {rule}\n{tail}");
                    let source = declared(quantifier(word, &["x", "y"], "C", condition));
                    assert!(consecutive_nodes(&source) > 0, "{source}");
                    assert_eq!(
                        outcome(&source),
                        outcome(&declared(windowed(word, &["x", "y"], "C", condition))),
                        "{source}"
                    );
                }
            }
        }
    }
    for collection in ["[]", "[1]", "[1, 2]"] {
        let cycle = |rule: String| format!("class C\nC(k=1)\n$C.a = $C.b\n$C.b = {rule}");
        let source = cycle(quantifier("all", &["x", "y"], collection, "$C.a"));
        assert!(consecutive_nodes(&source) > 0, "{source}");
        assert_eq!(
            outcome(&source),
            Err("TypeError: Circular Dependency (line 4, column 1)".to_string()),
            "{source}"
        );
        assert_eq!(
            outcome(&source),
            outcome(&cycle(format!("any x in {collection}: $C.a"))),
            "{source}"
        );
    }
    let initial = "def check(a, b):\n    if b < 0:\n        throw \"NEGATIVE\"\n    return b >= a\nxs = [1, 4]\nrising = all consecutive a, b in xs: check(a, b)\nclass Item(qty):\n    this.qty = qty\nfirst = Item(1)\nitem = Item(4)\nordered = all consecutive i, j in Item: check(i.qty, j.qty)\nassert(rising, true)\nassert(ordered, true)";
    let failing = [
        ("xs = [1, -1]", "NEGATIVE"),
        ("xs = [1, 4, -1]", "NEGATIVE"),
        ("item.qty = -1", "NEGATIVE"),
        ("other = Item(-3)", "NEGATIVE"),
        ("mid = Item(7)\nthrow \"ROLLBACK\"", "ROLLBACK"),
    ];
    let mut actual = Runtime::new();
    checked(&mut actual, initial);
    let mut control = Runtime::new();
    checked(&mut control, initial);
    for (source, thrown) in failing {
        let error = actual.run(source).unwrap_err();
        assert_eq!(
            error.thrown_value(),
            Some(&Value::String(thrown.to_string())),
            "{source}"
        );
        runtime_equivalence::assert_equivalent(&actual, None, &control, None);
    }
    let settled = "xs = [2, 1, -1]\nassert(rising, false)\nxs = [1, 4]\nassert(rising, true)\nmid = Item(7)\nassert(ordered, true)\nmid.qty = 2\nassert(ordered, false)\nfirst.qty = 5\nassert(ordered, false)\nmid.qty = -5\nassert(ordered, false)";
    checked(&mut actual, settled);
    let mut witness = Runtime::new();
    checked(&mut witness, initial);
    for (source, _) in failing {
        assert!(witness.run(source).is_err(), "{source}");
    }
    checked(&mut witness, settled);
    runtime_equivalence::assert_equivalent(&actual, None, &witness, None);
    let error = actual.run("first.qty = 1").unwrap_err();
    assert_eq!(
        error.thrown_value(),
        Some(&Value::String("NEGATIVE".to_string()))
    );
    runtime_equivalence::assert_equivalent(&actual, None, &witness, None);
    for (source, expected) in [
        (
            "class Seat\na = Seat(row=1)\nb = Seat(row=2)\nordered = all consecutive s, t in Seat: t.row > s.row\ntry: b.row = 0; assert: ordered, false; throw 1 catch: assert: error, 1\n[ordered, b.row]",
            json!([true, 2]),
        ),
        (
            "class Part\nPart(tag=1)\nPart(tag=2)\nrising = all consecutive p, q in Part: q.tag > p.tag\nlater = suppose: Part(tag=0); rising\n[later, rising, Part.length]",
            json!([false, true, 2]),
        ),
        (
            "limit = 5\nxs = [6, 12]\nr = all consecutive a, b in xs: b - a > limit.value\nlimit = 6\nkept = r.value\nxs.push(13)\n[kept, r]",
            json!([true, false]),
        ),
        (
            "xs = [1, 4]\ngap = 3\nr = all consecutive a, b in xs.value: b - a == gap\nxs.push(5)\nkept = r.value\ngap = 2\n[kept, r]",
            json!([true, false]),
        ),
    ] {
        let mut runtime = Runtime::new();
        assert!(consecutive_nodes(source) > 0, "{source}");
        assert_eq!(checked(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn consecutive_quantifiers_over_selections_are_reasoning_observers() {
    let mut runtime = Runtime::new();
    let program = "a = 1\nb = a + 2\nc = b * 2\nstep = all consecutive s, t in why c: s.holds and t.holds\nspelled = (why c).windows(2).every([s, t] -> s.holds and t.holds)\nplain = all consecutive u, v in [a, b]: v > u\naccepted = [a, b].windows(2).every([u, v] -> v > u)";
    assert_eq!(consecutive_nodes(program), 2);
    assert_eq!(outcome_in(&mut runtime, program), Ok(json!(true)));
    for (probe, expected) in [
        ("[step, plain]", json!([true, true])),
        (
            "(affects a).map(s => s.node)",
            json!(["b", "plain", "accepted", "c"]),
        ),
        ("[(why step).length, (why spelled).length]", json!([0, 0])),
        ("(why plain).map(s => s.node)", json!(["plain", "a", "b"])),
        (
            "(why accepted).map(s => s.node)",
            json!(["accepted", "a", "b"]),
        ),
        (
            "(why plain)[0].rule",
            json!("plain = (all consecutive u,v in [a,b]:v>u)"),
        ),
        ("a = 0\n[step, plain]", json!([false, true])),
        ("b = a - 1\n[step, plain]", json!([false, false])),
        ("b = 5\n[step, plain]", json!([true, true])),
        ("c = 0\n[step, plain]", json!([true, true])),
    ] {
        assert_eq!(outcome_in(&mut runtime, probe), Ok(expected), "{probe}");
        assert_eq!(
            outcome_in(&mut runtime, "[step, plain]"),
            outcome_in(&mut runtime, "[spelled, accepted]"),
            "{probe}"
        );
    }
}

#[test]
fn consecutive_quantifiers_stand_wherever_all_stands() {
    let xs = "xs = [1, 4, 6, 7]\n";
    for (source, expected) in [
        ("r = all consecutive a, b in xs: b > a\nr", json!(true)),
        (
            "assert: all consecutive a, b in xs: b > a, true\n\"ok\"",
            json!("ok"),
        ),
        (
            "assert(all consecutive a, b in xs: b > a, true)\n\"ok\"",
            json!("ok"),
        ),
        (
            "[all consecutive a, b in xs: b > a, any consecutive a, b in xs: b == a + 1]",
            json!([true, true]),
        ),
        (
            "r = {k: all consecutive a, b in xs: b > a, j: 2}\n[r.k, r.j]",
            json!([true, 2]),
        ),
        (
            "r = [0, 1][all consecutive a, b in xs: b > a ? 1 : 0]\nr",
            json!(1),
        ),
        (
            "r = (all consecutive a, b in xs: b > a) ? \"a\" : \"b\"\nr",
            json!("a"),
        ),
        ("String(all consecutive a, b in xs: b > a)", json!("true")),
        ("r = !(all consecutive a, b in xs: b > a)\nr", json!(false)),
        (
            "r = (all consecutive a, b in xs:\n    b > a)\nr",
            json!(true),
        ),
        (
            "r = (all consecutive a,\n    b in xs: b > a)\nr",
            json!(true),
        ),
        (
            "if all consecutive a, b in xs: b > a:\n    r = 1\nelse:\n    r = 2\nr",
            json!(1),
        ),
        (
            "if all consecutive a, b in xs: b > a\n    r = 1\nr",
            json!(1),
        ),
        (
            "if (all consecutive a, b in xs: b > a)\n    r = 1\nr",
            json!(1),
        ),
        ("if every consecutive a, b in xs: b > a: r = 1\nr", json!(1)),
        (
            "if every consecutive a, b in xs: b > a\n    r = 1\nr",
            json!(1),
        ),
        (
            "if false:\n    r = 1\nelse if any consecutive a, b in xs: b > a\n    r = 2\nr",
            json!(2),
        ),
        (
            "if false:\n    r = 1\nelse every consecutive a, b in xs: b > a\n    r = 2\nr",
            json!(2),
        ),
        (
            "if false:\n    r = 1\nelse every consecutive a, b in xs: b > a:\n    r = 2\nr",
            json!(2),
        ),
        (
            "if false:\n    r = 1\nelif all consecutive a, b in xs: b > a:\n    r = 2\nr",
            json!(2),
        ),
        (
            "while all consecutive a, b in xs: b > a:\n    xs.push(xs.length)\nxs",
            json!([1, 4, 6, 7, 4]),
        ),
        (
            "while not any consecutive a, b in xs: a == b:\n    xs.push(xs[xs.length - 1])\nxs",
            json!([1, 4, 6, 7, 7]),
        ),
        ("`${(all consecutive a, b in xs: b > a)}`", json!("true")),
        ("\"${(all consecutive a, b in xs: b > a)}\"", json!("true")),
        ("f\"{(all consecutive a, b in xs: b > a)}\"", json!("true")),
        (
            "r = [x for x in xs if all consecutive a, b in xs: b > a]\nr",
            json!([1, 4, 6, 7]),
        ),
        (
            "class G\nG(a=1)\nG(a=4)\nr = []\nfor g in G if any consecutive p, q in G: q.a - p.a == g.a - 1: r.push(g.a)\nr",
            json!([4]),
        ),
        (
            "f = () => all consecutive a, b in xs: b > a\nf()",
            json!(true),
        ),
        (
            "def g():\n    return all consecutive a, b in xs: b > a\ng()",
            json!(true),
        ),
        (
            "r = all v in xs: all consecutive a, b in xs: b > a\nr",
            json!(true),
        ),
        (
            "r = all consecutive a, b in xs: all v in xs: v > 0 and b > a\nr",
            json!(true),
        ),
        (
            "r = all consecutive a, b in xs: all consecutive c, d in xs: d > c and b > a\nr",
            json!(true),
        ),
        (
            "r = any b in [all consecutive a, c in xs: c > a]: b\nr",
            json!(true),
        ),
        (
            "r = all consecutive a, b in [x for x in xs if x > 1]: b > a\nr",
            json!(true),
        ),
        ("not any consecutive a, b in xs: a == b", json!(true)),
        (
            "ys = [{k: 1, j: 0}, {k: 0, j: 1}]\nx = true\nx and all consecutive a, b in ys: a.k < b.k or b.j",
            json!(true),
        ),
        (
            "all consecutive a, b in xs.filter(x -> x > 3): b - a < 3",
            json!(true),
        ),
        (
            "r = all consecutive consecutive, b in xs: consecutive < b\nr",
            json!(true),
        ),
        (
            "class Foo\nFoo(c=1)\nr = all consecutive a, b in xs: b > a\ns = all consecutive x, y in all Foo: c\n[r, s]",
            json!([true, true]),
        ),
        (
            "r = all consecutive a, b in xs: b > a\ns = `${r}`\ns",
            json!("true"),
        ),
    ] {
        let program = format!("{xs}{source}");
        assert_eq!(written(&program), expected, "{program}");
    }
    for (source, expected) in [
        (
            "xs = [1, 6]\n(all consecutive a, b in xs: a < b) = 1",
            "SyntaxError: Cannot assign to (all consecutive a,b in xs:a<b) (line 2, column 1)",
        ),
        (
            "xs = [1, 6]\ndelete all consecutive a, b in xs: a < b",
            "SyntaxError: Cannot delete (all consecutive a,b in xs:a<b) (line 2, column 1)",
        ),
    ] {
        assert!(consecutive_nodes(source) > 0, "{source}");
        assert_eq!(outcome(source), Err(expected.to_string()), "{source}");
    }
    assert_eq!(
        written("xs = [1, 6]\nr = all consecutive a, b in xs: a = 3\n[r, xs]"),
        json!([true, [1, 6]])
    );
    let program = parse_program("xs = [1, 6]\nr = (all consecutive a, b in xs: b > a)\nr").unwrap();
    assert_eq!(
        program.positions,
        [
            Position::new(1, 1),
            Position::new(2, 1),
            Position::new(3, 1)
        ]
    );
}

#[test]
fn every_parse_run_reads_consecutive_quantifiers_beside_its_own_forms() {
    for (source, expected) in [
        (
            "xs = [1, 2]\nr = all consecutive a, b in xs: b > a\nr",
            json!(true),
        ),
        (
            "xs = [1, 2]\ng = (+)\nr = all consecutive a, b in xs: b > a\n[g(1, 2), r]",
            json!([3, true]),
        ),
        (
            "xs = [1, 2]\nr = [one v in xs: v > 1, all consecutive a, b in xs: b > a]\nr",
            json!([true, true]),
        ),
        (
            "xs = [1, 2]\nr = [none v in xs: v > 5, any consecutive a, b in xs: b < a]\nr",
            json!([true, false]),
        ),
        (
            "xs = [1, 2]\ndef f(a) => a\nr = f(all consecutive a, b in xs: b > a; any consecutive a, b in xs: b < a)\nr",
            json!([true, false]),
        ),
        (
            "xs = [1, 2]\nr = [the v in xs: v > 1, all consecutive a, b in xs: b > a, most v in xs: v > 0]\nr",
            json!([2, true, true]),
        ),
        (
            "xs = [1, 2]\nr = `${(all consecutive a, b in xs: b > a)} ${(one v in xs: v > 1)}`\nr",
            json!("true true"),
        ),
        (
            "xs = [1, 1]\nr = [all equal v in xs: v, all consecutive a, b in xs: a == b, all distinct v in xs: v]\nr",
            json!([true, true, false]),
        ),
        (
            "k = 0\nsolve k in [1, 2, 3]: all consecutive a, b in [0, k, 3]: b > a\nk",
            json!(1),
        ),
        (
            "def f(a) => a\nk = 0\nsolve k in [5, 6]: k > 5\nr = f(all consecutive a, b in [1, 2]: b > a; k)\nr",
            json!([true, 6]),
        ),
        (
            "k = 0\nmaximize k in [3, 2, 1]: all consecutive a, b in [0, k, 3]: b > a\nk",
            json!(2),
        ),
        (
            "def f(a) => a\nk = 0\nminimize k in [6, 5]: k\nr = f(all consecutive a, b in [1, 2]: b > a; k)\nr",
            json!([true, 5]),
        ),
    ] {
        assert_eq!(written(source), expected, "{source}");
    }
}

#[test]
fn the_accepted_readings_of_the_word_stay() {
    for source in [
        "xs = [1, 2]\nall consecutive in xs: consecutive > 0",
        "xs = [1, 2]\nr = every consecutive in xs: consecutive > 1\nr",
        "xs = [1, 2]\nr = any consecutive in xs: consecutive > 1\nr",
        "xs = [1, 2]\nr = all distinct consecutive in xs: consecutive\nr",
        "consecutive = 2\nconsecutive + 1",
        "def consecutive(a, b) => a + 1 == b\nconsecutive(1, 2)",
        "class consecutive\nconsecutive()",
        "class consecutive\nall consecutive",
        "class consecutive\nconsecutive(k=1)\nr = any consecutive\nr",
        "o = {consecutive: 1}\no.consecutive",
        "o = {}\no.consecutive = [1, 2]\no.consecutive.length",
        "class C:\n    def consecutive(self): return 1\nC().consecutive()",
        "xs = [{consecutive: 1}, {consecutive: 2}]\nxs.map(.consecutive)",
        "xs = [1, 2]\nr = [all consecutive in xs: consecutive > 0, any consecutive in xs: consecutive > 1]\nr",
        "all = 7\nxs = [1, 1]\n`${all consecutive a, b in xs: a <= b}`",
        "any = 8\nxs = [1, 1]\n`${any consecutive a, b in xs: a <= b}`",
        "xs = [1, 1]\n\"{{all consecutive a, b in xs: a <= b}}\"",
        "xs = [1, 1]\n\"{{(all consecutive a, b in xs: a <= b)}}\"",
        "xs = [1, 1]\n'{{(any consecutive a, b in xs: a <= b)}}'",
    ] {
        accepted_reading(source);
    }
    for source in [
        "all consecutive a, b in xs: b > a",
        "every consecutive a, b in xs: b > a",
        "any consecutive a, b, c in xs: b > a",
    ] {
        assert_eq!(
            expression(source),
            Expr::ClassRef("consecutive".to_string()),
            "{source}"
        );
    }
    assert_eq!(
        evaluate(
            "xs = [1, 1]\n[\"{{all consecutive a, b in xs: a <= b}}\", \"{{(all consecutive a, b in xs: a <= b)}}\"]"
        ),
        json!([
            "{{all consecutive a, b in xs: a <= b}}",
            "{{(all consecutive a, b in xs: a <= b)}}"
        ])
    );
    assert_eq!(
        evaluate(
            "all = 7\nxs = [1, 1]\n[`${all consecutive a, b in xs: a <= b}`, `${(all consecutive a, b in xs: a <= b)}`]"
        ),
        json!(["7", "true"])
    );
}

#[test]
fn a_tree_the_parser_never_builds_is_not_a_quantifier() {
    let condition = binary(BinaryOp::Greater, name("b"), name("a"));
    for node in [
        consecutive(
            Quantifier::None,
            &["a", "b"],
            name("missing"),
            condition.clone(),
        ),
        consecutive(
            Quantifier::Distinct,
            &["a", "b"],
            name("missing"),
            condition.clone(),
        ),
        consecutive(
            Quantifier::Equal,
            &["a", "b"],
            name("missing"),
            condition.clone(),
        ),
        consecutive(
            Quantifier::One,
            &["a", "b"],
            name("missing"),
            condition.clone(),
        ),
        consecutive(Quantifier::All, &["a"], name("missing"), condition.clone()),
        consecutive(Quantifier::Any, &[], name("missing"), condition.clone()),
        consecutive(
            Quantifier::All,
            &["a", "a"],
            name("missing"),
            condition.clone(),
        ),
        consecutive(
            Quantifier::Any,
            &["a", "b", "a"],
            name("missing"),
            condition.clone(),
        ),
    ] {
        let mut runtime = Runtime::new();
        let mut scope = Scope::new();
        let error = Quantified::new(&node)
            .resolve(&mut runtime, &mut scope)
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{node}");
        assert_eq!(
            error.to_string(),
            format!("TypeError: {node} is not a quantifier"),
            "{node}"
        );
    }
    let valid = consecutive(Quantifier::All, &["a", "b"], name("missing"), condition);
    let mut runtime = Runtime::new();
    let error = Quantified::new(&valid)
        .resolve(&mut runtime, &mut Scope::new())
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-consecutive-quantifiers-{label}-{}.nuc",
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

fn piped(source: &str, options: &[&str]) -> Output {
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

fn lines(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::to_string)
        .collect()
}

fn same_output(written: &Output, spelling: &Output, label: &str) {
    assert_eq!(written.status.code(), spelling.status.code(), "{label}");
    assert_eq!(lines(&written.stdout), lines(&spelling.stdout), "{label}");
    assert_eq!(lines(&written.stderr), lines(&spelling.stderr), "{label}");
}

#[test]
fn files_modes_and_piped_sessions_read_consecutive_quantifiers() {
    let file = SourceFile::new("file");
    for (setup, declaration, tail) in [
        (
            "xs = [1, 4, 6]\n",
            ("ok", "all", &["a", "b"][..], "xs", "b > a"),
            "xs.push(3)\nok",
        ),
        (
            "class Stop\na = Stop(km=1)\n",
            ("spaced", "any", &["s", "t"][..], "Stop", "t.km - s.km > 2"),
            "Stop(km=5)\nspaced",
        ),
        (
            "xs = [1, 6, 2]\n",
            ("peak", "any", &["a", "b", "c"][..], "xs", "b > a and b > c"),
            "xs.unshift(9)\npeak",
        ),
        (
            "xs = [1, 6]\n",
            ("ok", "every", &["a", "b"][..], "xs", "b.foo()"),
            "ok",
        ),
    ] {
        let (variable, word, names, collection, condition) = declaration;
        let written = format!(
            "{setup}{variable} = {}\n{tail}",
            quantifier(word, names, collection, condition)
        );
        let spelling = format!(
            "{setup}{variable} = {}\n{tail}",
            windowed(word, names, collection, condition)
        );
        assert!(consecutive_nodes(&written) > 0, "{written}");
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--json", "--graph"][..],
            &["--state"][..],
            &["--dot"][..],
            &["--check"][..],
            &["--error-format", "json"][..],
            &["--now", "1700000000000"][..],
        ] {
            same_output(
                &file.run(&written, options),
                &file.run(&spelling, options),
                &format!("{options:?} {written}"),
            );
        }
        same_output(
            &piped(&written, &["--stdin"]),
            &piped(&spelling, &["--stdin"]),
            &written,
        );
    }
    let ran = file.run(
        "xs = [1, 4, 6]\nok = all consecutive a, b in xs: b > a\nok",
        &[],
    );
    assert!(ran.status.success(), "{ran:?}");
    assert_eq!(lines(&ran.stdout), ["true"]);
    let undefined = file.run("all consecutive a, b in null: a", &[]);
    assert!(undefined.status.success(), "{undefined:?}");
    assert_eq!(lines(&undefined.stdout), ["undefined"]);
    let session = "xs = [1, 4, 6]\nok = CONSECUTIVE\nok\nxs.push(5)\nok\nxs.pop()\nif CONSECUTIVE:\n    state = \"colon\"\n\nstate\nif (CONSECUTIVE)\n    state = \"grouped\"\n\nstate\nif false\n    state = \"never\"\nelse if CONSECUTIVE:\n    state = \"else\"\n\nstate\nn = 0\nwhile CONSECUTIVE:\n    n = n + 1\n    xs.push(n)\n\nn\nok\n.exit\n";
    let written = session.replace("CONSECUTIVE", "all consecutive a, b in xs: b > a");
    let spelling = session.replace("CONSECUTIVE", "xs.windows(2).every([a, b] -> b > a)");
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = piped(&written.replace('\n', newline), options);
            let accepted = piped(&spelling.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            same_output(&output, &accepted, &format!("{options:?}"));
            let printed = lines(&output.stdout);
            let expected = if options.contains(&"--json") {
                [
                    "[1.0,4.0,6.0]",
                    "true",
                    "true",
                    "4.0",
                    "false",
                    "5.0",
                    "\"colon\"",
                    "\"colon\"",
                    "\"grouped\"",
                    "\"grouped\"",
                    "\"else\"",
                    "\"else\"",
                    "0.0",
                    "null",
                    "1.0",
                    "false",
                ]
            } else {
                [
                    "1,4,6", "true", "true", "4", "false", "5", "colon", "colon", "grouped",
                    "grouped", "else", "else", "0", "null", "1", "false",
                ]
            };
            assert!(
                printed.ends_with(&expected.map(String::from)),
                "{options:?} {printed:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.251.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-251-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(consecutive_nodes(&record.code) > 0, "{}", record.id);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        assert!(count > 0, "{}", record.id);
        let case = common::Case {
            title: record.id.clone(),
            source: record.code.clone(),
            expected: record.returns.clone(),
        };
        let _: serde_json::Value = run_checked(&case, count);
    }
}

#[test]
fn parse_program_and_parse_expression_read_the_same_nodes() {
    let program = parse_program("r = all consecutive a, b in [1]: a").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: expression("(all consecutive a, b in [1]: a)"),
        }]
    );
    assert_eq!(
        expression("(any consecutive a, b in [1, 2]: a) && true"),
        Expr::Logical {
            operator: LogicalOp::And,
            left: Box::new(consecutive(
                Quantifier::Any,
                &["a", "b"],
                Expr::List(vec![Expr::Number(1.0), Expr::Number(2.0)]),
                name("a")
            )),
            right: Box::new(Expr::Bool(true)),
        }
    );
    assert_eq!(
        expression("(all consecutive a, b in xs: a && true)"),
        consecutive(
            Quantifier::All,
            &["a", "b"],
            name("xs"),
            expression("a && true")
        )
    );
    assert_eq!(
        expression("[all consecutive a, b in xs: a, all equal y in ys: y]"),
        Expr::List(vec![
            consecutive(Quantifier::All, &["a", "b"], name("xs"), name("a")),
            Expr::Quantified {
                quantifier: Quantifier::Equal,
                binder: "y".to_string(),
                collection: Box::new(name("ys")),
                condition: Box::new(name("y")),
            },
        ])
    );
    assert_eq!(
        parse_program("every consecutive a, b in xs: a")
            .unwrap()
            .statements,
        vec![Stmt::Expression(consecutive(
            Quantifier::All,
            &["a", "b"],
            name("xs"),
            name("a")
        ))]
    );
}

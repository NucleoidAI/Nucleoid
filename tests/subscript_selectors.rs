mod common;

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, FunctionBody, Stmt, parse, parse_expression};
use nucleoid::{ErrorKind, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const ITEMS: [&str; 7] = [
    "[[1, 2, 3], [4, 5, 6]]",
    "[\"abc\", \"de\", \"\"]",
    "[{a: 1, b: [2, 3]}, {a: 4, b: [5]}, {}]",
    "[[[1, 2], [3, 4]], [[5, 6], [7, 8]]]",
    "[null, [7], 8, true, \"x\"]",
    "[[1], [], [[2, [3]]]]",
    "[[\"ab\", \"cd\"], [\"ef\"]]",
];

const SUBSCRIPTS: [&str; 18] = [
    "[0]",
    "[1]",
    "[-1]",
    "[5]",
    "[1:]",
    "[:-1]",
    "[::2]",
    "[::-1]",
    "[k]",
    "[k - 1]",
    "[0][0]",
    "[-1][-1]",
    "[0][1][0]",
    "[:, 0]",
    "[0, 1]",
    "[1:, ::-1]",
    "[\"a\"]",
    "[\"b\"][k - 1]",
];

const STACK: usize = 64 * 1024 * 1024;

type Outcome = Result<serde_json::Value, (ErrorKind, String)>;

#[derive(Deserialize)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn normal(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => json!(number.as_f64().unwrap()),
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().map(normal).collect())
        }
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, normal(value)))
                .collect(),
        ),
        other => other,
    }
}

fn json_of(runtime: &Runtime, value: &Value) -> serde_json::Value {
    normal(serde_json::from_str(&runtime.serialize_json(value).unwrap()).unwrap())
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Outcome {
    match runtime.run(source) {
        Ok(value) => Ok(json_of(runtime, &value)),
        Err(error) => Err((error.kind(), error.message())),
    }
}

fn outcome(source: &str) -> Outcome {
    outcome_in(&mut Runtime::new(), source)
}

fn evaluate(source: &str) -> serde_json::Value {
    outcome(source).unwrap_or_else(|error| panic!("{source}: {error:?}"))
}

fn checked(runtime: &mut Runtime, source: &str) {
    let count = common::assertions::protected_assertions(&parse(source).unwrap()).len();
    let before = runtime.assertions_run();
    common::check_with_count(
        runtime,
        &common::Case {
            title: "subscript selector regression".to_string(),
            source: source.to_string(),
            expected: None,
        },
        count,
    )
    .unwrap_or_else(|reason| panic!("{source}\n{reason}"));
    assert_eq!(runtime.assertions_run() - before, count, "{source}");
}

fn dependencies(runtime: &Runtime, name: &str) -> BTreeSet<String> {
    runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap_or_else(|| panic!("{name} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn keys(runtime: &Runtime) -> Vec<String> {
    runtime
        .graph
        .nodes()
        .map(|node| node.key.to_string())
        .collect()
}

fn only_function(statements: &[Stmt]) -> &Expr {
    let [Stmt::Expression(Expr::Call { arguments, .. })] = statements else {
        panic!("{statements:?}");
    };
    let [.., argument] = arguments.as_slice() else {
        panic!("{arguments:?}");
    };
    argument
}

fn body(argument: &Expr) -> &Expr {
    let Expr::Function(function) = argument else {
        panic!("{argument:?}");
    };
    let FunctionBody::Expression(body) = &function.body else {
        panic!("{function:?}");
    };
    body
}

#[test]
fn subscript_selectors_parse_to_functions_of_one_unnamed_parameter() {
    let statements = parse("f(1, .[k][-1:])").unwrap();
    let selector = only_function(&statements);
    let Expr::Function(function) = selector else {
        panic!("{selector:?}");
    };
    assert!(function.name.is_none());
    let [parameter] = function.parameters.as_slice() else {
        panic!("{function:?}");
    };
    assert!(parameter.type_name.is_none() && parameter.default.is_none() && !parameter.rest);
    assert!(
        tokenize(&parameter.name)
            .unwrap()
            .iter()
            .all(|spanned| spanned.token == Token::Eof)
    );
    let lambda = parse("f(1, v -> v[k][-1:])").unwrap();
    assert_eq!(
        format!("v{}", body(selector)),
        body(only_function(&lambda)).to_string()
    );
    assert_eq!(generate(&statements[0]), "f(1,.[k][-1:])");
    for spelling in [
        "f(1, . [k][-1:])",
        "f(1,\n    .[k]\n    [-1:]\n)",
        "f(1, .[k] # step\n    [-1:])",
        "f(1, .[k][-1:],)",
        "f(1, .[k] /* step */ [-1:])",
    ] {
        assert_eq!(parse(spelling).unwrap(), statements, "{spelling:?}");
    }
    assert_eq!(
        parse_expression("xs.map(.[0])").unwrap().to_string(),
        "xs.map(.[0])"
    );
    for (selector, lambda) in [
        ("f(.[0, 1])", "f(v -> v[0][1])"),
        ("f(.[:, 0])", "f(v -> v[:, 0])"),
        ("f(.[1:, ::-1])", "f(v -> v[1:, ::-1])"),
    ] {
        let written = parse(selector).unwrap();
        let spelled = parse(lambda).unwrap();
        assert_eq!(
            format!("v{}", body(only_function(&written))),
            body(only_function(&spelled)).to_string(),
            "{selector}"
        );
    }
}

#[test]
fn subscript_selectors_return_what_the_lambda_returns() {
    for items in ITEMS {
        for subscript in SUBSCRIPTS {
            let setup = format!("k = 1\nitems = {items}\n");
            for (selector, lambda) in [
                (
                    format!("items.map(.{subscript})"),
                    format!("items.map(item -> item{subscript})"),
                ),
                (
                    format!("found = items.filter(.{subscript})\nfound"),
                    format!("found = items.filter(item -> item{subscript})\nfound"),
                ),
                (
                    format!("items.findIndex(.{subscript})"),
                    format!("items.findIndex(item -> item{subscript})"),
                ),
            ] {
                assert_eq!(
                    outcome(&format!("{setup}{selector}")),
                    outcome(&format!("{setup}{lambda}")),
                    "{items} {selector}"
                );
            }
        }
    }
    assert_eq!(
        evaluate(
            "rows = [[3, \"c\"], [1, \"a\"]]\n[rows.map(.[1]), rows.minBy(.[0]), rows.map(.[0][0])]"
        ),
        json!([["c", "a"], [1.0, "a"], [null, null]])
    );
}

fn longest_selectors() {
    for (first, more) in [("[0]", 126), ("[:, 0]", 125)] {
        let subscripts = format!("{first}{}", "[0]".repeat(more));
        let setup = "items = [[[\"ab\"]], [[\"cd\"]]]\n";
        let selector = outcome(&format!("{setup}items.map(.{subscripts})"));
        assert_eq!(selector, Ok(json!(["a", "c"])), "{first}");
        assert_eq!(
            selector,
            outcome(&format!("{setup}items.map(item -> item{subscripts})")),
            "{first}"
        );
    }
}

#[test]
fn subscript_selectors_hold_as_many_subscripts_as_the_lambda_spelling() {
    thread::Builder::new()
        .stack_size(STACK)
        .spawn(longest_selectors)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn subscript_selectors_take_only_their_first_argument() {
    assert_eq!(evaluate("def call(g) => g()\ncall(.[0])"), json!(null));
    assert_eq!(
        evaluate("def call(g) => g([1, 2], [3, 4])\ncall(.[-1])"),
        normal(json!(2))
    );
    let items = "xs = [[2, \"b\"], [1, \"a\"], [3, \"c\"]]";
    for (selector, lambda) in [
        ("xs.sort(.[0])", "xs.sort(item -> item[0])"),
        (
            "xs.reduce(.[0], [[9]])",
            "xs.reduce(item -> item[0], [[9]])",
        ),
        ("xs.forEach(.[0])", "xs.forEach(item -> item[0])"),
        ("xs.sortBy(.[1])", "xs.sortBy(item -> item[1])"),
    ] {
        assert_eq!(
            outcome(&format!("{items}\n{selector}")),
            outcome(&format!("{items}\n{lambda}")),
            "{selector}"
        );
    }
    assert_eq!(
        evaluate("def id(g) => g\n[typeof id(.[0]), String(id(.[0])), `${id(.[0])}`, [id(.[0])]]"),
        json!(["Function", "[function]", "[function]", ["[function]"]])
    );
}

#[test]
fn subscript_selectors_stand_in_every_argument_list() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        r#"def call(value, key) => key(value)
def apply(key, value) => key(value)
def middle(a, key, value) => key(value)
def id(key) => key
class Box(key): this.key = key
class Base(key): this.key = key
class Child(seed): Base
    def init(seed):
        super(.[1])
class Shelf(rows):
    this.rows = rows
    def heaviest(): return this.rows.maxBy(.[1])
$Shelf.lightest = $Shelf.rows.minBy(.[1])
reader = list -> list.map(.[0])
def firsts(list):
    return list.map(.[0])
tools = {apply: (key, value) -> key(value)}
rows = [["a", 2], ["b", 9], ["c", 4]]
assert: call([5, 6], .[1]), 6
assert: apply(.[0], [7, 8]), 7
assert: middle(1, .[-1], [3, 4]), 4
assert: tools.apply(.[1], [1, 2]), 2
assert: id(.[1:])([1, 2, 3]), [2, 3]
assert: Box(.[0]).key([10, 11]), 10
assert: new Box(.[1]).key([10, 11]), 11
assert: Child(1).key([12, 13]), 13
assert: rows.map(.[0]), rows.map(row -> row[0])
assert: rows.map(.[0]; .[1]), [rows.map(row -> row[0]), rows.map(row -> row[1])]
assert: call(call([[1, 2], [3]], .[0]), .[-1]), 2
assert: reader(rows), ["a", "b", "c"]
assert: firsts(rows), reader(rows)
assert: Shelf(rows).heaviest(), ["b", 9]
assert: Shelf(rows).lightest, ["a", 2]
assert(rows.maxBy(.[1]), ["b", 9])
assert: `${rows.map(.[0])}`, `${rows.map(row -> row[0])}`
assert: f"{rows.map(.[0])}", f"{rows.map(row -> row[0])}"
assert: "${rows.map(.[0])}", "${rows.map(row -> row[0])}"
assert: '${rows.map(.[0])}', '${rows.map(row -> row[0])}'
assert: [g.maxBy(.[1]) for g in [rows, rows[:1]]], [["b", 9], ["a", 2]]
assert: [v for v in rows.map(.[1]) if v > 3], [9, 4]
heavy = all g in [rows, rows[1:]]: g.maxBy(.[1])[1] == 9
light = any v in rows.map(.[1]): v < 3
assert: [heavy, light], [true, true]
"#,
    );
    checked(
        &mut runtime,
        r#"flags = []
if rows.some(.[1]):
    flags.push("if")
queue = [[true], [false], [true]]
while queue.count(.[0]) > 1:
    queue.shift()
heaviest = rows.maxBy(.[1])
note = "many" if rows.count(.[1]) > 2 else "few"
pick = rows.some(.[2]) ? "yes" : "no"
assert: [flags, queue.length, heaviest, note, pick], [["if"], 2, ["b", 9], "many", "no"]
"#,
    );
}

#[test]
fn subscript_selectors_keep_the_dependencies_and_liveness_of_the_lambda() {
    let program = |low: &str, names: &str, tails: &str| {
        format!(
            "rows = [[3, \"cy\"], [1, \"ann\"], [2, \"bo\"]]\nk = 0\nlow = rows.minBy({low})\nnames = rows.map({names})\ntails = rows.map({tails})"
        )
    };
    let mut selector = Runtime::new();
    checked(&mut selector, &program(".[k]", ".[1][0]", ".[-1][1:]"));
    let mut lambda = Runtime::new();
    checked(
        &mut lambda,
        &program("row -> row[k]", "row -> row[1][0]", "row -> row[-1][1:]"),
    );
    let probe = "[low, names, tails]";
    let explained = "[(why low).map(e -> e.node), (why names).map(e -> e.node), (why low)[0].from]";
    for step in [
        "",
        "k = 1",
        "rows.push([0, \"dee\"])",
        "rows.shift()",
        "rows.push([5, \"al\"])",
        "rows.pop()",
        "k = 0",
    ] {
        if !step.is_empty() {
            assert_eq!(
                outcome_in(&mut selector, step),
                outcome_in(&mut lambda, step),
                "{step}"
            );
        }
        assert_eq!(
            outcome_in(&mut selector, probe),
            outcome_in(&mut lambda, probe),
            "after {step}"
        );
        assert_eq!(
            outcome_in(&mut selector, explained),
            outcome_in(&mut lambda, explained),
            "after {step}"
        );
        for name in ["low", "names", "tails"] {
            assert_eq!(
                dependencies(&selector, name),
                dependencies(&lambda, name),
                "{name} after {step}"
            );
        }
    }
    assert_eq!(
        outcome_in(&mut selector, probe),
        Ok(normal(json!([
            [0, "dee"],
            ["a", "b", "d"],
            ["nn", "o", "ee"]
        ])))
    );
    assert_eq!(
        outcome_in(&mut selector, explained),
        Ok(json!([
            ["low", "rows", "k"],
            ["names", "rows"],
            ["rows", "k"]
        ]))
    );
}

#[test]
fn subscript_selectors_stay_live_in_class_level_rules_and_roll_back() {
    let steps: [(&str, &str); 9] = [
        ("class Shape(points): this.points = points", ""),
        (
            "$Shape.top = $Shape.points.minBy(.[1])",
            "$Shape.top = $Shape.points.minBy(point -> point[1])",
        ),
        (
            "$Shape.xs = $Shape.points.map(.[0])",
            "$Shape.xs = $Shape.points.map(point -> point[0])",
        ),
        ("bar = Shape([[2, 1], [0, 1], [1, 1]])", ""),
        ("hook = Shape([[3, 4], [3, 2], [2, 4]])", ""),
        ("hook.points.push([5, 0])", ""),
        ("bar.points.shift()", ""),
        ("hook.points.pop()", ""),
        ("hook.points = [[4, 4]]", ""),
    ];
    let probe = "[bar.top, bar.xs, hook.top, hook.xs, (why hook.top).map(e -> e.node)]";
    let mut selector = Runtime::new();
    let mut lambda = Runtime::new();
    for (step, spelled) in steps {
        let other = if spelled.is_empty() { step } else { spelled };
        assert_eq!(
            outcome_in(&mut selector, step),
            outcome_in(&mut lambda, other),
            "{step}"
        );
        assert_eq!(
            outcome_in(&mut selector, probe),
            outcome_in(&mut lambda, probe),
            "after {step}"
        );
    }
    assert_eq!(
        outcome_in(&mut selector, "[bar.top, hook.top, hook.xs]"),
        Ok(normal(json!([[0, 1], [4, 4], [4]])))
    );
    checked(
        &mut selector,
        r#"def capped(point):
    if point[1] > 50:
        throw "TOO_TALL"
    return point
legs = [["oslo", 12], ["bergen", 46]]
tallest = capped(legs.maxBy(.[1]))
shortest = legs.minBy(.[1])
failure = ""
try:
    legs.push(["tromso", 115])
catch error:
    failure = error
assert: [failure, tallest, shortest, legs.length], ["TOO_TALL", ["bergen", 46], ["oslo", 12], 2]
suppose:
    legs.push(["alta", 8])
    assert: [tallest, shortest], [["bergen", 46], ["alta", 8]]
assert: [shortest, legs.length], [["oslo", 12], 2]
"#,
    );
    let failed = selector.run("legs.push([\"vardo\", 99])").unwrap_err();
    assert_eq!(
        failed.thrown_value(),
        Some(&Value::String("TOO_TALL".to_string()))
    );
    assert_eq!(
        outcome_in(&mut selector, "[tallest, shortest, legs.length]"),
        Ok(normal(json!([["bergen", 46], ["oslo", 12], 2])))
    );
}

#[test]
fn subscript_selectors_render_as_written() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        r#"rows = [["a", 2, [5, 6]], ["b", 9, [7]]]
grid = [[[1, 2], [3, 4]]]
k = 1
heaviest = rows.maxBy(.[1])
lasts = rows.map(.[-1][-1])
tails = rows.map(.[1:])
odds = rows.map(.[::2])
picked = rows.map(.[k])
columns = grid.map(.[:, 0])
corners = grid.map(.[0, 1])
def id(g) => g
key := id(.[0][1:])
if rows.some(.[1]):
    flag = true
if rows.some(.[k - 1]):
    flag = true
"#,
    );
    assert_eq!(
        outcome_in(
            &mut runtime,
            "[(why heaviest)[0].rule, (why lasts)[0].rule, (why tails)[0].rule, (why odds)[0].rule, (why picked)[0].rule, (why columns)[0].rule, (why corners)[0].rule, (why key)[0].rule]"
        ),
        Ok(json!([
            "heaviest = rows.maxBy(.[1])",
            "lasts = rows.map(.[-1][-1])",
            "tails = rows.map(.[1:])",
            "odds = rows.map(.[::2])",
            "picked = rows.map(.[k])",
            "columns = grid.map(.[:,0])",
            "corners = grid.map(.[0][1])",
            "key = .[0][1:]"
        ]))
    );
    assert_eq!(
        outcome_in(&mut runtime, "(affects k).map(s -> s.rule)"),
        Ok(json!(["picked = rows.map(.[k])", "if(rows.some(.[k-1]))"]))
    );
    let graph_keys = keys(&runtime);
    for key in ["if(rows.some(.[1]))", "if(rows.some(.[k-1]))"] {
        assert!(
            graph_keys.iter().any(|found| found == key),
            "{key}: {graph_keys:?}"
        );
    }
    for key in &graph_keys {
        assert!(!key.is_empty() && !key.starts_with('.'), "{key}");
        assert!(!key.contains("function()"), "{key}");
    }
    assert!(!runtime.state.has_variable(""));
    assert_eq!(
        evaluate(
            "def f(x) => x\nmessage = \"\"\ntry:\n    f(1, .[0])(2)\ncatch error:\n    message = error\nmessage"
        ),
        json!("TypeError: f(1,.[0]) is not a function")
    );
    for source in [
        "xs.map(.[0])",
        "xs.map(.[-1][1:])",
        "xs.map(.[:, 0])",
        "f(.[k - 1], .a, .[0][1:])",
        "xs.map(.[::-1]).filter(.[0])",
    ] {
        let statements = parse(source).unwrap();
        let rendered = generate(&statements[0]);
        assert_eq!(
            parse(&rendered).unwrap(),
            statements,
            "{source} as {rendered}"
        );
    }
    let mut lambdas = Runtime::new();
    checked(
        &mut lambdas,
        "xs = [[false, true]]\nif xs.some(x -> x[1]):\n    flag = 1\nif xs.some(x -> x[0]):\n    flag = 1",
    );
    let mut selectors = Runtime::new();
    checked(
        &mut selectors,
        "xs = [[false, true]]\nif xs.some(.[1]):\n    flag = 1\nif xs.some(.[0]):\n    flag = 1",
    );
    let conditions = |runtime: &Runtime| {
        keys(runtime)
            .iter()
            .filter(|key| key.starts_with("if("))
            .count()
    };
    assert_eq!((conditions(&lambdas), conditions(&selectors)), (1, 2));
}

#[test]
fn accepted_readings_stand_beside_subscript_selectors() {
    let accepted = r#"people = [{name: "ann", age: 31}, {name: "bo", age: 25}]
nums = [3, 1, 2]
grid = [[1, 2], [3, 4]]
xs = [[5, 6]]
x = 1
"#;
    let parts = [
        "people.map(.name)",
        "nums.filter(> 1)",
        "nums.reduce((+))",
        "nums.sort((-))",
        "grid[:, 0]",
        "\"{{xs.map(.[0])}}\"",
        "\"$xs.map(.[0])\"",
        "`${x |> why .[0]}`",
        "`${x |> why .a}`",
    ];
    let joined = parts.join(", ");
    let alone = evaluate(&format!("{accepted}[{joined}]"));
    let beside = evaluate(&format!("{accepted}[{joined}, xs.map(.[0])]"));
    let [selectors @ .., why_subscript, why_member] = alone.as_array().unwrap().as_slice() else {
        panic!("{alone}");
    };
    let [same @ .., why_subscript_beside, why_member_beside, added] =
        beside.as_array().unwrap().as_slice()
    else {
        panic!("{beside}");
    };
    assert_eq!(same, selectors);
    assert_eq!(added, &normal(json!([5])));
    assert_eq!(
        selectors,
        normal(json!([
            ["ann", "bo"],
            [3, 2],
            6,
            [1, 2, 3],
            [1, 3],
            "{{xs.map(.[0])}}",
            "[[5,6]].map(.[0])"
        ]))
        .as_array()
        .unwrap()
        .as_slice()
    );
    for read in [
        why_subscript,
        why_member,
        why_subscript_beside,
        why_member_beside,
    ] {
        assert!(read.as_str().unwrap().starts_with("[object "), "{read}");
    }
    for (prefix, read) in [
        ("x |> nodes(.[0])", "x |> nodes"),
        ("x |> why .[0]", "x |> why"),
    ] {
        assert_eq!(
            parse_expression(prefix).unwrap(),
            parse_expression(read).unwrap(),
            "{prefix}"
        );
    }
    assert_eq!(
        parse("xs.map(.a)\nxs.map(.[0])").unwrap()[0],
        parse("xs.map(.a)").unwrap()[0]
    );
    assert_eq!(
        parse("cells.filter(!= 0)\nxs.map(.[0])").unwrap()[0],
        parse("cells.filter(!= 0)").unwrap()[0]
    );
    assert_eq!(
        parse("grid[:, 1:]\nxs.map(.[0])").unwrap()[0],
        parse("grid[:, 1:]").unwrap()[0]
    );
}

#[test]
fn cli_runs_subscript_selector_files_with_json_and_graph_output() {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("subscript_selectors");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("rows.nuc");
    fs::write(
        &path,
        "rows = [[\"a\", 2], [\"b\", 9]]\nif rows.some(.[1]):\n    flag = true\nheaviest = rows.maxBy(.[1])\nrows.push([\"c\", 12])\nheaviest[1]\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .args(["--json", "--graph"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.lines().next(), Some("12.0"));
    assert!(stdout.contains("if(rows.some(.[1]))"), "{stdout}");
    assert!(!stdout.contains("function()"), "{stdout}");
}

#[test]
fn repl_buffers_subscript_selector_lines_and_keeps_dot_commands() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            b"rows = [[\"a\", 5], [\"b\", 9]]\n.json on\ndef top(list):\n    return list.maxBy(\n        .[1]\n    )\n\ntop(rows)\n[rows.map(.[0]), rows.map(.[1]; .[0])]\nranked = rows.map(.[-1])\n(why ranked)[0].rule\n.exit\n",
        )
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("json on."), "{stdout}");
    assert!(stdout.lines().any(|line| line == "[\"b\",9.0]"), "{stdout}");
    assert!(
        stdout
            .lines()
            .any(|line| line == "[[\"a\",\"b\"],[[5.0,9.0],[\"a\",\"b\"]]]"),
        "{stdout}"
    );
    assert!(
        stdout
            .lines()
            .any(|line| line == "\"ranked = rows.map(.[-1])\""),
        "{stdout}"
    );
}

fn holds_subscript_selector(source: &str) -> bool {
    tokenize(source).unwrap().windows(3).any(|window| {
        matches!(
            window[0].token,
            Token::LeftParen | Token::Comma | Token::Semicolon
        ) && window[1].token == Token::Dot
            && window[2].token == Token::LeftBracket
    })
}

#[test]
fn the_synthesized_records_run_their_returns_and_hold_a_subscript_selector() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.286.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-286-{:04}", index + 1));
        assert!(holds_subscript_selector(&record.code), "{}", record.id);
        let count = common::assertions::protected_assertions(&parse(&record.code).unwrap()).len();
        let mut runtime = Runtime::new();
        let case = common::Case {
            title: record.description.clone(),
            source: record.code.clone(),
            expected: record.returns.clone(),
        };
        common::check_with_count(&mut runtime, &case, count)
            .unwrap_or_else(|reason| panic!("{}: {reason}", record.id));
        assert_eq!(runtime.assertions_run(), count, "{}", record.id);
    }
}

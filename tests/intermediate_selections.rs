use std::collections::HashSet;

use nucleoid::graph::{NodeKey, ShapeKey};
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, parse, parse_expression};
use nucleoid::reasoning::Stage;
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde_json::{Value as Json, json};

const CHAIN: &str = "a = 1\nb = a + 1\nc = b + 1\nd = c + 1\ne = d + 1\n";
const FORK: &str = "base = 2\nleft = base * 3\nright = base + 4\ntotal = left + right\nidle = 6\n";

fn run(runtime: &mut Runtime, source: &str) -> Json {
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap()
}

fn shapes(runtime: &Runtime, name: &str) -> HashSet<ShapeKey> {
    runtime
        .graph
        .shape_dependencies(&NodeKey::variable(name))
        .cloned()
        .collect()
}

#[test]
fn only_a_pipeline_stage_lowers_the_name_and_bindings_shadow_it_before_source_lookup() {
    assert!(matches!(
        &tokenize("intermediates").unwrap()[0].token,
        Token::Identifier(name) if name == "intermediates"
    ));
    assert_eq!(Stage::from_name("intermediates"), None);
    let stage = parse_expression("a |> intermediates").unwrap();
    assert_eq!(
        stage,
        Expr::Reason {
            source: Box::new(Expr::Identifier("a".into())),
            stage: Stage::Intermediates,
        }
    );
    assert_eq!(stage.to_string(), "a|>intermediates");
    assert_eq!(
        run(
            &mut Runtime::new(),
            "def intermediates(intermediates) => intermediates + 1\nintermediates(4)"
        ),
        json!(5.0)
    );
    for binding in [
        "intermediates = 1\nmissing |> intermediates",
        "class intermediates\nmissing |> intermediates",
        "def intermediates() => 1\nmissing |> intermediates",
        "def f(intermediates) => missing |> intermediates\nf(0)",
        "def f():\n    intermediates = 1\n    return missing |> intermediates\nf()",
    ] {
        let error = Runtime::new().run(binding).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{binding}");
        assert_eq!(error.message(), "intermediates is not an operation");
    }
    for source in ["intermediates(3)", "intermediates a"] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Reference);
        assert_eq!(error.message(), "intermediates is not defined");
    }
}

#[test]
fn earlier_parses_keep_ignored_suffixes_runtime_errors_and_diagnostics() {
    for source in [
        "`v ${[1\n2] trailing |> intermediates}`",
        "`v ${{price 1}.price trailing |> intermediates}`",
        "x = 1\nonly = x |> isolated\n`v ${x why x |> intermediates}`",
        "maximize y in [1, 3]: y\n`v ${y ignored |> intermediates}`",
        "x = 1\nok = x in [1] or in [2]\n`v ${x why x |> intermediates}`",
    ] {
        let control = source.replace(" |> intermediates", "");
        assert_eq!(parse(source).unwrap(), parse(&control).unwrap(), "{source}");
        assert_eq!(
            run(&mut Runtime::new(), source),
            run(&mut Runtime::new(), &control),
            "{source}"
        );
    }
    assert_eq!(
        parse_expression("x in xs or in ys |> intermediates").unwrap(),
        Expr::Identifier("x".into())
    );
    let source = "x = 1\nok = x in [1] or in [2]\n`v ${missing why x |> intermediates}`";
    let error = Runtime::new().run(source).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    assert_eq!(error.position(), Some(Position::new(3, 1)));
    for malformed in [
        "a |> intermediates |> unknown",
        "`v ${a |> intermediates |> depth()}`",
        "model |> intermediates()",
    ] {
        let error = parse(malformed).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type);
        assert_eq!(error.message(), "intermediates is not an operation");
        assert_eq!(error.position(), None);
    }
}

#[test]
fn the_new_stage_composes_with_earlier_runs_and_interpolations_but_not_mustache_text() {
    let mut runtime = Runtime::new();
    runtime.run(FORK).unwrap();
    for (program, expected) in [
        (
            "ok = base in [2] or in [4]\n[ok, model |> intermediates |> isolated |> nodes]",
            json!([true, ["left", "right"]]),
        ),
        (
            "[{v 1 + (why total |> intermediates).length}\n{w 1 + (1..<3).length}]",
            json!([{"v":3.0}, {"w":3.0}]),
        ),
        (
            "x, y = why total |> intermediates |> holds\n[x, y]",
            json!([6.0, 6.0]),
        ),
        ("`n ${(why total |> intermediates).length}`", json!("n 2")),
        (r#"f"{(why total |> intermediates).length}""#, json!("2")),
        (
            r#""{{model |> intermediates}}""#,
            json!("{{model |> intermediates}}"),
        ),
    ] {
        assert_eq!(run(&mut runtime, program), expected, "{program}");
    }
}

#[test]
fn both_ends_belong_to_the_same_selection_and_equal_values_keep_distinct_records() {
    let mut runtime = Runtime::new();
    runtime.run(FORK).unwrap();
    let steps = run(&mut runtime, "why total |> intermediates");
    assert_eq!(
        steps,
        json!([
            {"node":"left","holds":6.0,"from":["base"],"rule":"left = base*3","state":"derived"},
            {"node":"right","holds":6.0,"from":["base"],"rule":"right = base+4","state":"derived"}
        ])
    );
    assert_eq!(
        steps,
        run(
            &mut runtime,
            "why total |> except(why total |> origins) |> except(why total |> outcomes)"
        )
    );
    for source in [
        "why total |> derived |> intermediates",
        "model |> isolated |> intermediates",
        "left |> intermediates",
        "stored = why total |> intermediates\nstored |> intermediates",
    ] {
        assert_eq!(run(&mut runtime, source), json!([]), "{source}");
    }
}

#[test]
fn ranking_and_walk_direction_survive_without_reevaluating_the_source() {
    let mut runtime = Runtime::new();
    runtime.run(CHAIN).unwrap();
    for (query, expected) in [
        ("why e |> intermediates |> nodes", json!(["d", "c", "b"])),
        (
            "why e |> intermediates |> depth(2) |> distances",
            json!([1.0, 2.0]),
        ),
        (
            "affects a |> intermediates |> path(e) |> distances",
            json!([2.0, 3.0]),
        ),
        ("affects a |> intermediates |> path(a) |> nodes", json!([])),
        (
            "why e |> intermediates |> path(a) |> distances",
            json!([1.0, 2.0, 3.0]),
        ),
        (
            "why e |> intermediates |> intermediates |> nodes",
            json!(["c"]),
        ),
        (
            "why e |> intermediates |> except(c) |> nodes",
            json!(["d", "b"]),
        ),
    ] {
        assert_eq!(run(&mut runtime, query), expected, "{query}");
    }
    let bounded = "hits = []
def bound():
    hits.push(5)
    return 3
[why e |> depth(bound()) |> intermediates |> nodes, hits]";
    assert_eq!(run(&mut runtime, bounded), json!([["d", "c"], [5.0]]));
    assert!(matches!(
        runtime
            .run("why e |> depth(null) |> intermediates")
            .unwrap(),
        Value::Undefined
    ));
}

#[test]
fn omitted_nodes_remain_observed_on_equal_value_rewiring_and_rollback() {
    let mut runtime = Runtime::new();
    let source = "a |> union(c) |> union(e)";
    let queries = format!(
        "{CHAIN}keep = {source} |> intermediates |> nodes\ncontrol = {source} |> except({source} |> origins) |> except({source} |> outcomes) |> nodes\n[keep, control]"
    );
    assert_eq!(run(&mut runtime, &queries), json!([["c"], ["c"]]));
    let original = shapes(&runtime, "keep");
    assert_eq!(original, shapes(&runtime, "control"));
    for name in ["a", "b", "c", "d", "e"] {
        assert!(original.contains(&ShapeKey::Node(NodeKey::variable(name))));
    }
    let attempt = "try:
    b = 2
    throw keep.length
catch err: seen = err
[seen, keep]";
    assert_eq!(run(&mut runtime, attempt), json!([0.0, ["c"]]));
    assert_eq!(shapes(&runtime, "keep"), original);
    for (edit, expected) in [
        ("b = 2", json!([])),
        ("b = a + 1", json!(["c"])),
        ("d = 4", json!([])),
        ("d = c + 1", json!(["c"])),
    ] {
        assert_eq!(run(&mut runtime, &format!("{edit}\nkeep")), expected);
        assert_eq!(run(&mut runtime, "control"), expected);
        assert_eq!(shapes(&runtime, "keep"), shapes(&runtime, "control"));
    }
    assert_eq!(shapes(&runtime, "keep"), original);
}

#[test]
fn empty_results_wake_on_new_inputs_and_observers_cut_off_paths() {
    let mut runtime = Runtime::new();
    runtime
        .run("middle = model |> intermediates |> nodes")
        .unwrap();
    assert!(shapes(&runtime, "middle").contains(&ShapeKey::Model));
    assert_eq!(
        run(&mut runtime, &format!("{CHAIN}middle")),
        json!(["b", "c", "d"])
    );
    let missing = "class Holder
h = Holder()
b = h.input + 1
inside = h.input |> union(c) |> union(d) |> intermediates |> nodes
inside";
    assert_eq!(run(&mut runtime, missing), json!([]));
    assert_eq!(run(&mut runtime, "h.input = 1\ninside"), json!(["c"]));
    assert_eq!(run(&mut runtime, "delete h.input\ninside"), json!([]));
    let observer = "b = a + 1
watch = b |> why
n = watch.length
m = n * 2
cut = a |> union(n) |> union(m) |> intermediates |> nodes
cut";
    assert_eq!(run(&mut runtime, observer), json!([]));
    assert_eq!(run(&mut runtime, "n = b\ncut"), json!(["n"]));
}

#[test]
fn a_positive_length_return_path_can_make_a_single_step_intermediate() {
    let mut runtime = Runtime::new();
    let cycle = "class Box(width, height):
    this.width = width
    this.height = height
$Box.width = $Box.height@first
$Box.height = $Box.width@first
box = Box(3, 2)
selected = box.width |> intermediates |> nodes
[selected, box.width |> intermediates |> distances]";
    assert_eq!(run(&mut runtime, cycle), json!([["box.width"], [0.0]]));
    assert_eq!(run(&mut runtime, "$Box.height = 5\nselected"), json!([]));
    assert_eq!(
        run(&mut runtime, "$Box.height = $Box.width@first\nselected"),
        json!(["box.width"])
    );
}

#[test]
fn intermediates_use_the_selection_left_by_diff_and_state_filters() {
    let source = "price = 2
cost = price * 3
items = [cost, cost + 1]
total = items[0] + items[1]
odd = total % 2
suppose price = 5:
    [why odd |> diff |> derived |> intermediates |> entries,
     why odd |> diff |> derived |> intermediates |> distances]";
    assert_eq!(
        run(&mut Runtime::new(), source),
        json!([[["items", [15.0, 16.0]]], [2.0]])
    );
}

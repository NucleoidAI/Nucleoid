use std::collections::HashSet;

use nucleoid::graph::{NodeKey, ShapeKey};
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, parse, parse_expression};
use nucleoid::reasoning::Stage;
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde_json::{Value as Json, json};

const FLOW: &str = "a = 2\nb = 2\nc = a + b\nd = c + c\ne = d + b";

fn run(runtime: &mut Runtime, source: &str) -> Json {
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap()
}

#[test]
fn all_steps_see_the_same_pre_filter_membership_in_either_order() {
    let mut runtime = Runtime::new();
    runtime.run(FLOW).unwrap();
    for source in [
        "model |> frontier",
        "why e |> frontier",
        "a |> union(b) |> union(c) |> frontier",
        "c |> union(b) |> union(a) |> frontier |> distances",
    ] {
        assert_eq!(run(&mut runtime, source), json!([]), "{source}");
    }
    let steps = run(&mut runtime, "why e |> except(b) |> frontier");
    assert_eq!(
        steps,
        json!([
            {"node":"e","holds":10.0,"rule":"e = d+b","state":"derived","from":["d","b"]},
            {"node":"c","holds":4.0,"rule":"c = a+b","state":"derived","from":["a","b"]}
        ])
    );
    assert_eq!(
        steps,
        run(
            &mut runtime,
            "[s for s in why e |> except(b) if any k in s.from: k !in (why e |> except(b) |> nodes)]"
        )
    );
    assert_eq!(
        run(&mut runtime, "why e |> except(b) |> frontier |> edges"),
        json!([["d", "e"], ["b", "e"], ["a", "c"], ["b", "c"]])
    );
    assert_eq!(
        run(
            &mut runtime,
            "peer = b + a\npeer |> union(c) |> union(a) |> frontier |> entries"
        ),
        json!([["peer", 4.0], ["c", 4.0]])
    );
}

#[test]
fn successive_frontiers_recheck_membership_without_renumbering_steps() {
    let mut runtime = Runtime::new();
    runtime.run(FLOW).unwrap();
    let first = "a |> union(affects a) |> frontier";
    let second = format!("{first} |> union(why c) |> frontier");
    for (selection, expected) in [
        (first, json!([["c", "e"], [1.0, 3.0]])),
        (second.as_str(), json!([["e"], [3.0]])),
    ] {
        let query = format!("[{selection} |> nodes, {selection} |> distances]");
        assert_eq!(run(&mut runtime, &query), expected, "{query}");
    }
}

#[test]
fn the_walk_direction_and_original_distances_survive_filtering() {
    let mut runtime = Runtime::new();
    runtime.run(FLOW).unwrap();
    for (query, expected) in [
        (
            "why e |> except(b) |> frontier |> distances",
            json!([0.0, 2.0]),
        ),
        ("affects a |> frontier |> distances", json!([1.0, 3.0])),
        (
            "why e |> except(b) |> frontier |> path(d) |> nodes",
            json!(["e"]),
        ),
        ("affects a |> frontier |> path(d) |> nodes", json!(["c"])),
        (
            "affects a |> frontier |> path(d) |> distances",
            json!([1.0]),
        ),
        ("affects a |> frontier |> depth(2) |> nodes", json!(["c"])),
        ("why e |> depth(1) |> frontier |> nodes", json!(["d"])),
        ("why e |> frontier |> depth(1) |> nodes", json!([])),
        ("d |> frontier |> indegrees", json!([1.0])),
        ("c |> frontier |> why |> nodes", json!(["c", "a", "b"])),
        (
            "c |> frontier |> union(why c) |> frontier |> nodes",
            json!([]),
        ),
        (
            "suppose a = 3: why e |> diff |> frontier |> holds",
            json!([12.0, 5.0]),
        ),
        (
            "stored = affects a |> frontier\nstored |> frontier",
            json!([]),
        ),
    ] {
        assert_eq!(run(&mut runtime, query), expected, "{query}");
    }
    for query in [
        "why e |> depth(null) |> frontier",
        "affects a |> except(d |> depth(null)) |> frontier |> nodes",
    ] {
        assert!(matches!(runtime.run(query).unwrap(), Value::Undefined));
    }
}

#[test]
fn the_source_runs_once_and_a_limit_cannot_replace_already_recorded_inputs() {
    let mut runtime = Runtime::new();
    runtime.run(FLOW).unwrap();
    let source = "hits = []
class Box
box = Box()
box.sum = a + b
def pick():
    hits.push(1)
    return box
def limit():
    hits.push(2)
    c = 4
    return 1
[pick().sum |> frontier |> nodes, why d |> depth(limit()) |> frontier |> edges, c |> frontier, hits]";
    assert_eq!(
        run(&mut runtime, source),
        json!([["box.sum"], [["a", "c"], ["b", "c"]], [], [1.0, 2.0]])
    );
}

fn check_reads(runtime: &Runtime, observer: &str, expected: &[&str]) {
    let key = NodeKey::variable(observer);
    let node = runtime.graph.retrieve(&key).unwrap();
    let reads: HashSet<_> = node.dependencies.iter().cloned().collect();
    let shapes: HashSet<_> = runtime.graph.shape_dependencies(&key).cloned().collect();
    let inputs: HashSet<_> = expected.iter().copied().map(NodeKey::variable).collect();
    assert_eq!(reads, inputs);
    assert_eq!(shapes, inputs.into_iter().map(ShapeKey::Node).collect());
}

#[test]
fn only_recorded_inputs_count_and_the_filter_does_not_observe_outside_nodes() {
    let mut runtime = Runtime::new();
    let source = "inside = 9
outside = 9
flag = true
cost = flag ? inside : outside
boundary = cost |> union(inside) |> union(flag) |> frontier |> holds
boundary";
    let selected = ["cost", "inside", "flag"];
    assert_eq!(run(&mut runtime, source), json!([]));
    check_reads(&runtime, "boundary", &selected);
    assert_eq!(run(&mut runtime, "flag = false\nboundary"), json!([9.0]));
    check_reads(&runtime, "boundary", &selected);
    assert_eq!(run(&mut runtime, "outside = 7\nboundary"), json!([7.0]));
    assert_eq!(run(&mut runtime, "flag = true\nboundary"), json!([]));
}

#[test]
fn rollback_restores_the_empty_result_and_every_source_observation() {
    let mut runtime = Runtime::new();
    let setup = "net = 7
fee = 1
extra = 1
total = net + 1
receipt = total * 2
gaps = why receipt |> except(fee) |> frontier |> entries
gaps";
    let initial = ["receipt", "total", "net", "fee"];
    assert_eq!(run(&mut runtime, setup), json!([]));
    check_reads(&runtime, "gaps", &initial);
    let rollback = "try:
    total = net + fee + extra - 1
    throw gaps.length
catch err: during = err
[during, gaps]";
    assert_eq!(run(&mut runtime, rollback), json!([1.0, []]));
    check_reads(&runtime, "gaps", &initial);
    assert_eq!(
        run(&mut runtime, "total = net + fee + extra - 1\ngaps"),
        json!([["total", 8.0]])
    );
    check_reads(
        &runtime,
        "gaps",
        &["receipt", "total", "net", "fee", "extra"],
    );
    assert_eq!(
        run(&mut runtime, "extra = 3\ngaps"),
        json!([["total", 10.0]])
    );
    assert_eq!(run(&mut runtime, "total = net + 3\ngaps"), json!([]));
    check_reads(&runtime, "gaps", &initial);
}

#[test]
fn pending_inputs_and_missing_steps_follow_model_and_property_changes() {
    let mut runtime = Runtime::new();
    let setup = "allGaps = model |> frontier |> nodes
class Meter
m = Meter()
waiting = m.reading |> frontier |> nodes
base = 4
low = m.reading + 1
[allGaps, waiting]";
    assert_eq!(run(&mut runtime, setup), json!([["low"], []]));
    assert!(
        runtime
            .graph
            .shape_dependencies(&NodeKey::variable("allGaps"))
            .any(|shape| shape == &ShapeKey::Model)
    );
    assert_eq!(
        run(&mut runtime, "m.reading = base * 2\n[allGaps, waiting]"),
        json!([[], ["m.reading"]])
    );
    assert_eq!(
        run(&mut runtime, "delete m.reading\n[allGaps, waiting]"),
        json!([["low"], []])
    );
}

#[test]
fn a_cycle_crosses_the_boundary_only_when_a_direct_input_is_absent() {
    let cycle = "class Box(width, height):
    this.width = width
    this.height = height
$Box.width = $Box.height@first
$Box.height = $Box.width@first
box = Box(3, 2)
[box.width |> frontier |> nodes, why box.width |> frontier |> distances]";
    assert_eq!(run(&mut Runtime::new(), cycle), json!([["box.width"], []]));
}

#[test]
fn frontier_is_an_ordinary_identifier_except_after_the_pipe() {
    assert!(matches!(
        &tokenize("frontier").unwrap()[0].token,
        Token::Identifier(name) if name == "frontier"
    ));
    assert_eq!(Stage::from_name("frontier"), None);
    let stage = parse_expression("a |> frontier").unwrap();
    assert_eq!(
        stage,
        Expr::Reason {
            source: Box::new(Expr::Identifier("a".into())),
            stage: Stage::Frontier,
        }
    );
    assert_eq!(stage.to_string(), "a|>frontier");
    assert_eq!(
        parse_expression("a || b |> frontier ?? c").unwrap(),
        parse_expression("((a || b) |> frontier) ?? c").unwrap()
    );
    assert_eq!(parse("model |> frontier(1)").unwrap().len(), 2);
    let names = "def frontier(frontier) => frontier + 1
o = {frontier: 4}
frontier(o.frontier)";
    assert_eq!(run(&mut Runtime::new(), names), json!(5.0));
    for source in ["frontier(1)", "frontier a"] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Reference);
        assert_eq!(error.message(), "frontier is not defined");
    }
}

#[test]
fn operation_checks_precede_the_source_and_projections_still_end_pipelines() {
    for source in [
        "frontier = 1\nmissing |> frontier",
        "def frontier() => 1\nmissing |> frontier",
        "class frontier\nmissing |> frontier",
        "def f(frontier) => missing |> frontier\nf(0)",
        "def f():\n    frontier = 1\n    return missing |> frontier\nf()",
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), "frontier is not an operation");
    }
    for (source, message) in [
        ("1 |> frontier", "Cannot explain 1"),
        ("why e |> nodes |> frontier", "Cannot explain e|>why|>nodes"),
        (
            "nodes = 1\nfrontier = 1\nmissing |> frontier |> nodes",
            "nodes is not an operation",
        ),
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), message);
    }
    let error = Runtime::new().run("missing |> frontier").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
}

#[test]
fn earlier_successes_keep_ignored_suffixes_and_runtime_failures() {
    for stage in ["isolated", "intermediates", "junctions"] {
        let head = format!("model |> {stage}");
        let source = format!("{head} if model |> frontier else []");
        assert_eq!(
            parse_expression(&source).unwrap(),
            parse_expression(&head).unwrap()
        );
        assert_eq!(
            parse(&source).unwrap(),
            parse(&format!("model |> frontier ? ({head}) : []")).unwrap()
        );
    }
    assert_eq!(
        parse_expression("x in xs or in ys |> frontier").unwrap(),
        Expr::Identifier("x".into())
    );
    for (source, result) in [
        ("`v ${[1\n2] trailing |> frontier}`", "v 1,2"),
        ("`v ${{price 1}.price trailing |> frontier}`", "v 1"),
        (
            "x = 1\nmid = model |> intermediates\njoin = model |> junctions\n`v ${x why x |> frontier}`",
            "v 1",
        ),
    ] {
        assert_eq!(
            parse(source).unwrap(),
            parse(&source.replace(" |> frontier", "")).unwrap()
        );
        assert_eq!(run(&mut Runtime::new(), source), json!(result));
    }
    let source = "x = 1
only = x |> isolated
ok = x in [1] or in [2]
mid = model |> intermediates
join = model |> junctions
`v ${missing why x |> frontier}`";
    let error = Runtime::new().run(source).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    assert_eq!(error.position(), Some(Position::new(6, 1)));
}

#[test]
fn a_failed_final_retry_keeps_original_errors_and_chain_limits() {
    for (source, name) in [
        ("model |> frontier()", "frontier"),
        ("`v ${a |> frontier |> depth()}`", "frontier"),
        ("a |> frontier |> unknown", "frontier"),
        ("a |> junctions |> frontier |> unknown", "junctions"),
        (
            "a |> intermediates |> junctions |> frontier |> unknown",
            "intermediates",
        ),
        ("a |> isolated |> frontier()", "isolated"),
        ("a |> Frontier", "Frontier"),
    ] {
        let error = parse(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), format!("{name} is not an operation"));
        assert_eq!(error.position(), None);
    }
    let error = parse("ok = x in [1] or in [2]\nx |> frontier |> unknown").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax);
    assert_eq!(error.message(), "Unexpected keyword 'in'");
    assert_eq!(error.position(), Some(Position::new(1, 21)));
    let chain = format!("model{}", " |> frontier".repeat(128));
    parse(&chain).unwrap();
    let error = parse(&format!("{chain} |> frontier")).unwrap_err();
    assert_eq!(error.message(), "frontier is not an operation");
}

#[test]
fn the_final_retry_carries_all_stage_readings_into_probes_and_interpolations() {
    for (source, expected) in [
        (
            "ok = a in [1] or in [2]\n[ok, why e |> intermediates |> junctions |> frontier |> isolated |> nodes]",
            json!([true, ["c"]]),
        ),
        (
            "affects a |> frontier |> junctions |> intermediates |> nodes",
            json!([]),
        ),
        (
            "x, y = affects a |> frontier |> holds\n[x, y]",
            json!([4.0, 10.0]),
        ),
        (
            "flag = 0\nwhile flag is 0 and (affects a |> frontier).length is 2: flag = 1\nflag",
            json!(1.0),
        ),
        (
            "`n ${(why e |> depth(1) |> frontier).length}`",
            json!("n 1"),
        ),
        (r#"f"{(affects a |> frontier).length}""#, json!("2")),
        (
            r#""${(affects a |> frontier |> junctions).length}""#,
            json!("2"),
        ),
        (
            r#"[c |> frontier |> nodes, "{{model |> frontier}}"]"#,
            json!([["c"], "{{model |> frontier}}"]),
        ),
    ] {
        let mut runtime = Runtime::new();
        runtime.run(FLOW).unwrap();
        assert_eq!(run(&mut runtime, source), expected, "{source}");
    }
}

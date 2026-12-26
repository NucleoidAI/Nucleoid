use std::collections::HashSet;

use nucleoid::graph::{NodeKey, ShapeKey};
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, parse, parse_expression};
use nucleoid::reasoning::Stage;
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde_json::{Value as Json, json};

fn model() -> Runtime {
    let mut runtime = Runtime::new();
    runtime
        .run("a = 2\nb = 2\nc = a + b\nd = c + c\ne = d + b")
        .unwrap();
    runtime
}

fn run(runtime: &mut Runtime, source: &str) -> Json {
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap()
}

#[test]
fn mark_all_readers_once_even_with_overlapping_groups_and_equal_values() {
    let mut runtime = Runtime::new();
    let setup = "rate = 2
fee = 2
low = rate + rate
high = rate + fee
side = fee * 2
both = fee + rate
line = low + 1
item = high + 1";
    runtime.run(setup).unwrap();
    assert_eq!(
        run(
            &mut runtime,
            "side |> union(low) |> union(high) |> union(both) |> union(line) |> siblings"
        ),
        json!([
            {"node":"side","holds":4.0,"rule":"side = fee*2","state":"derived","from":["fee"]},
            {"node":"low","holds":4.0,"rule":"low = rate+rate","state":"derived","from":["rate"]},
            {"node":"high","holds":4.0,"rule":"high = rate+fee","state":"derived","from":["rate","fee"]},
            {"node":"both","holds":4.0,"rule":"both = fee+rate","state":"derived","from":["fee","rate"]}
        ])
    );
    assert_eq!(
        run(
            &mut runtime,
            "low |> union(high) |> union(side) |> siblings |> siblings |> nodes"
        ),
        json!(["low", "high", "side"])
    );
    for source in [
        "low |> siblings",
        "low |> union(low) |> siblings",
        "low |> union(side) |> siblings",
        "line |> union(item) |> siblings",
        "why low |> siblings",
        "model |> stated |> siblings",
    ] {
        assert_eq!(run(&mut runtime, source), json!([]), "{source}");
    }
}

#[test]
fn a_shared_input_can_lie_outside_the_walk_but_both_readers_must_remain() {
    let mut runtime = model();
    for (source, expected) in [
        ("affects a |> siblings |> nodes", json!(["c", "e"])),
        ("why e |> siblings |> nodes", json!(["e", "c"])),
        (
            "why e |> xor(b) |> siblings |> edges",
            json!([["d", "e"], ["b", "e"], ["a", "c"], ["b", "c"]]),
        ),
        ("why e |> except(c) |> siblings", json!([])),
        ("why e |> siblings |> except(c) |> siblings", json!([])),
        ("why e |> depth(1) |> siblings", json!([])),
        ("why e |> siblings |> depth(1) |> nodes", json!(["e"])),
        (
            "suppose a = 3: why e |> diff |> siblings |> entries",
            json!([["e", 12.0], ["c", 5.0]]),
        ),
    ] {
        assert_eq!(run(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn frontier_and_siblings_each_filter_the_steps_left_by_the_other() {
    let mut runtime = model();
    for (selection, expected) in [
        (
            "why e |> except(a) |> frontier |> siblings",
            json!([[], []]),
        ),
        (
            "why e |> except(a) |> siblings |> frontier",
            json!([["e", "c"], [0.0, 2.0]]),
        ),
        (
            "affects a |> frontier |> siblings",
            json!([["c", "e"], [1.0, 3.0]]),
        ),
    ] {
        let query = format!("[{selection} |> nodes, {selection} |> distances]");
        assert_eq!(run(&mut runtime, &query), expected, "{selection}");
    }
}

#[test]
fn filtering_keeps_distances_and_direction_until_the_next_walk() {
    let mut runtime = model();
    for (source, expected) in [
        ("why e |> siblings |> distances", json!([0.0, 2.0])),
        ("affects a |> siblings |> distances", json!([1.0, 3.0])),
        ("why e |> siblings |> path(d) |> nodes", json!(["e"])),
        ("affects a |> siblings |> path(d) |> nodes", json!(["c"])),
        ("why e |> siblings |> path(d) |> distances", json!([0.0])),
        (
            "affects a |> siblings |> path(d) |> distances",
            json!([1.0]),
        ),
        (
            "affects a |> depth(2) |> union(why e) |> siblings |> distances",
            json!([1.0, 0.0]),
        ),
        (
            "affects a |> depth(2) |> union(why e) |> siblings |> path(d) |> nodes",
            json!(["c"]),
        ),
        (
            "why e |> siblings |> intersect(affects a) |> distances",
            json!([0.0, 2.0]),
        ),
        ("why e |> siblings |> affects |> nodes", json!(["d", "e"])),
        (
            "affects a |> siblings |> why |> nearest |> nodes",
            json!(["c", "e"]),
        ),
    ] {
        assert_eq!(run(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn a_cycle_alone_is_not_a_shared_input() {
    let source = "class Box(width, height):
    this.width = width
    this.height = height
$Box.width = $Box.height@first
$Box.height = $Box.width@first
box = Box(3, 2)
third = box.width + 1
[why box.width |> siblings, affects box.width |> siblings |> nodes,
 affects box.width |> siblings |> distances]";
    assert_eq!(
        run(&mut Runtime::new(), source),
        json!([[], ["box.height", "third"], [1.0, 1.0]])
    );
}

#[test]
fn effects_run_once_and_a_later_rewire_cannot_change_the_recorded_inputs() {
    let source = "hits = []
class Box
box = Box()
base = 3
tax = base + 1
fee = base + 2
box.bill = tax + fee
box.tax = base + 1
def pick(n):
    hits.push(n)
    return box
def limit():
    hits.push(3)
    fee = 5
    return 1
[pick(1).tax |> union(fee) |> siblings |> nodes,
 pick(2).bill |> why |> depth(limit()) |> siblings |> edges,
 box.bill |> why |> siblings |> nodes, hits]";
    assert_eq!(
        run(&mut Runtime::new(), source),
        json!([
            ["box.tax", "fee"],
            [["base", "tax"], ["base", "fee"]],
            [],
            [1.0, 2.0, 3.0]
        ])
    );
}

fn check_reads(runtime: &Runtime, observer: &str, expected: &[&str]) {
    let key = NodeKey::variable(observer);
    let node = runtime.graph.retrieve(&key).unwrap();
    let reads: HashSet<_> = node.dependencies.iter().map(NodeKey::as_str).collect();
    let shapes: HashSet<_> = runtime
        .graph
        .shape_dependencies(&key)
        .map(|shape| match shape {
            ShapeKey::Node(node) => node.as_str(),
            other => panic!("unexpected observation {other:?}"),
        })
        .collect();
    assert_eq!(reads, expected.iter().copied().collect(), "{observer}");
    assert_eq!(shapes, reads, "{observer}");
}

#[test]
fn rewiring_and_rollback_keep_all_and_only_source_observations() {
    let mut runtime = Runtime::new();
    let source = "base = 4
alt = 4
tax = base + 1
fee = alt + 2
copy = fee + 1
total = tax + fee
subset = tax |> union(copy) |> union(fee) |> siblings |> holds
full = why total |> depth(1) |> siblings |> distances
[subset, full]";
    let subset = ["tax", "copy", "fee"];
    let full = ["total", "tax", "fee", "base", "alt"];
    assert_eq!(run(&mut runtime, source), json!([[], []]));
    check_reads(&runtime, "subset", &subset);
    check_reads(&runtime, "full", &full);
    let rollback = "try:
    fee = base + 2
    throw [subset.length, full.length]
catch err: during = err
[during, subset, full]";
    assert_eq!(run(&mut runtime, rollback), json!([[2.0, 2.0], [], []]));
    check_reads(&runtime, "subset", &subset);
    check_reads(&runtime, "full", &full);
    assert_eq!(
        run(&mut runtime, "fee = base + 2\n[total, subset, full]"),
        json!([11.0, [5.0, 6.0], [1.0, 1.0]])
    );
    check_reads(&runtime, "subset", &subset);
    check_reads(&runtime, "full", &["total", "tax", "fee", "base"]);
    assert_eq!(run(&mut runtime, "base = 5\nsubset"), json!([6.0, 7.0]));
    assert_eq!(
        run(&mut runtime, "fee = alt + 3\n[subset, full]"),
        json!([[], []])
    );
    check_reads(&runtime, "full", &full);
}

#[test]
fn only_the_active_branch_contributes_and_late_shadowing_rolls_back_a_refresh() {
    let mut runtime = Runtime::new();
    let source = "base = 2
copy = 2
flag = true
x = base + 1
y = flag ? copy + 1 : base + 1
peers = x |> union(y) |> siblings |> nodes
peers";
    assert_eq!(run(&mut runtime, source), json!([]));
    assert_eq!(
        run(&mut runtime, "flag = false\n[x, y, peers]"),
        json!([3.0, 3.0, ["x", "y"]])
    );
    runtime.run("siblings = 0").unwrap();
    let error = runtime.run("flag = true").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "siblings is not an operation");
    assert_eq!(
        run(&mut runtime, "[flag, peers]"),
        json!([false, ["x", "y"]])
    );
    assert_eq!(
        run(&mut runtime, "delete siblings\nflag = true\npeers"),
        json!([])
    );
}

#[test]
fn empty_model_and_missing_property_subscriptions_survive_filtering() {
    let mut runtime = Runtime::new();
    assert_eq!(
        run(&mut runtime, "peers = model |> siblings |> nodes"),
        json!([])
    );
    assert!(
        runtime
            .graph
            .shape_dependencies(&NodeKey::variable("peers"))
            .any(|shape| shape == &ShapeKey::Model)
    );
    let setup = "class Meter
m = Meter()
base = 4
amount = base + 1
focus = m.rate |> union(amount) |> siblings |> nodes
[peers, focus]";
    assert_eq!(run(&mut runtime, setup), json!([[], []]));
    assert_eq!(
        run(&mut runtime, "m.rate = base * 2\n[peers, focus]"),
        json!([["amount", "m.rate"], ["m.rate", "amount"]])
    );
    assert_eq!(
        run(&mut runtime, "delete m.rate\n[peers, focus]"),
        json!([[], []])
    );
}

#[test]
fn an_undefined_selection_is_not_an_empty_selection_or_a_saved_walk() {
    let mut runtime = model();
    for source in [
        "why e |> depth(null) |> siblings",
        "affects a |> union(c |> depth(null)) |> siblings |> nodes",
    ] {
        assert!(matches!(runtime.run(source).unwrap(), Value::Undefined));
    }
    let stored = "stored = why e |> siblings
[stored.length, stored |> siblings, affects e |> siblings |> distances]";
    assert_eq!(run(&mut runtime, stored), json!([2.0, [], []]));
}

#[test]
fn siblings_remains_a_name_outside_the_argument_free_stage() {
    assert_eq!(
        tokenize("siblings").unwrap()[0].token,
        Token::Identifier("siblings".into())
    );
    assert_eq!(Stage::from_name("siblings"), None);
    let query = parse_expression("a |> siblings").unwrap();
    assert_eq!(
        query,
        Expr::Reason {
            stage: Stage::Siblings,
            source: Box::new(Expr::Identifier("a".into())),
        }
    );
    assert_eq!(query.to_string(), "a|>siblings");
    assert_eq!(
        parse_expression("a || b |> siblings ?? c").unwrap(),
        parse_expression("((a || b) |> siblings) ?? c").unwrap()
    );
    assert_eq!(parse("model |> siblings(1)").unwrap().len(), 2);
    assert_eq!(parse("siblings a").unwrap().len(), 2);
    let names = "def siblings(siblings) => siblings + 1
item = {siblings: 4}
siblings(item.siblings)";
    assert_eq!(run(&mut Runtime::new(), names), json!(5.0));
}

#[test]
fn bindings_are_checked_from_the_end_before_the_source() {
    for source in [
        "siblings = 1\nmissing |> siblings",
        "def siblings() => 1\nmissing |> siblings",
        "class siblings\nmissing |> siblings",
        "def f(siblings) => missing |> siblings\nf(0)",
        "def f():\n    siblings = 1\n    return missing |> siblings\nf()",
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), "siblings is not an operation");
        assert_eq!(
            error.position(),
            Some(Position::new(source.lines().count(), 1))
        );
    }
    for (source, message) in [
        (
            "nodes = 1\nsiblings = 1\nmissing |> siblings |> nodes",
            "nodes is not an operation",
        ),
        ("1 |> siblings", "Cannot explain 1"),
        ("why e |> nodes |> siblings", "Cannot explain e|>why|>nodes"),
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), message);
    }
    let error = Runtime::new().run("missing |> siblings").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
}

#[test]
fn earlier_successes_keep_ignored_suffixes_and_runtime_failures() {
    for stage in [
        "isolated",
        "intermediates",
        "junctions",
        "frontier",
        "nearest",
        "farthest",
    ] {
        let head = format!("model |> {stage}");
        let source = format!("{head} if model |> siblings else []");
        assert_eq!(
            parse_expression(&source).unwrap(),
            parse_expression(&head).unwrap()
        );
        assert_eq!(
            parse(&source).unwrap(),
            parse(&format!("model |> siblings ? ({head}) : []")).unwrap()
        );
    }
    assert_eq!(
        parse_expression("x in xs or in ys |> siblings").unwrap(),
        Expr::Identifier("x".into())
    );
    for (source, expected) in [
        ("`v ${[1\n2] trailing |> siblings}`", "v 1,2"),
        ("`v ${{price 1}.price trailing |> siblings}`", "v 1"),
        (
            "x = 1\ny = model |> farthest\n`v ${x why x |> siblings}`",
            "v 1",
        ),
    ] {
        assert_eq!(
            parse(source).unwrap(),
            parse(&source.replace(" |> siblings", "")).unwrap()
        );
        assert_eq!(run(&mut Runtime::new(), source), json!(expected));
    }
    let source = "x = 1\ny = model |> farthest\n`v ${missing why x |> siblings}`";
    let error = Runtime::new().run(source).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    assert_eq!(error.position(), Some(Position::new(3, 1)));
}

#[test]
fn distance_extremes_retry_together_before_siblings() {
    for (source, expected) in [
        (
            "model |> nearest if model |> farthest else [] if model |> siblings else []",
            "model |> farthest ? (model |> nearest) : []",
        ),
        (
            "model |> siblings if model |> nearest |> farthest else []",
            "model |> nearest |> farthest ? (model |> siblings) : []",
        ),
    ] {
        assert_eq!(
            parse_expression(source).unwrap(),
            parse_expression(expected).unwrap(),
            "{source}"
        );
    }
}

#[test]
fn a_failed_retry_reports_the_original_error_and_keeps_the_chain_bound() {
    for (source, name) in [
        ("model |> siblings()", "siblings"),
        ("a |> Siblings", "Siblings"),
        ("a |> siblings |> unknown", "siblings"),
        ("a |> nearest |> siblings |> unknown", "nearest"),
        ("a |> farthest |> siblings |> depth()", "farthest"),
        (
            "a |> frontier |> nearest |> siblings |> unknown",
            "frontier",
        ),
        ("a |> isolated |> siblings()", "isolated"),
    ] {
        let error = parse(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), format!("{name} is not an operation"));
        assert_eq!(error.position(), None);
    }
    let error = parse("ok = x in [1] or in [2]\nx |> siblings |> unknown").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax);
    assert_eq!(error.message(), "Unexpected keyword 'in'");
    assert_eq!(error.position(), Some(Position::new(1, 21)));
    let chain = format!("model{}", " |> siblings".repeat(128));
    parse(&chain).unwrap();
    let error = parse(&format!("{chain} |> siblings")).unwrap_err();
    assert_eq!(error.message(), "siblings is not an operation");
}

#[test]
fn the_last_retry_preserves_lines_and_reaches_probes_and_interpolations_but_not_mustaches() {
    for (source, expected) in [
        (
            "[affects a |> siblings |> farthest |> nodes\nwhy e |> junctions |> frontier |> nearest |> siblings |> nodes]",
            json!([["e"], []]),
        ),
        (
            "ok = a in [1] or in [2]\n[ok, why e |> intermediates |> junctions |> frontier |> farthest |> isolated |> nearest |> siblings |> nodes]",
            json!([true, []]),
        ),
        (
            "x, y = affects a |> siblings |> holds\n[x, y]",
            json!([4.0, 10.0]),
        ),
        (
            "flag = 0\nwhile flag is 0 and (affects a |> siblings).length is 2: flag = 1\nflag",
            json!(1.0),
        ),
        ("`n ${(why e |> siblings).length}`", json!("n 2")),
        (r#"f"{(why e |> siblings).length}""#, json!("2")),
        (r#""${(why e |> siblings).length}""#, json!("2")),
        (
            r#"[why e |> siblings |> nodes, "{{model |> siblings}}"]"#,
            json!([["e", "c"], "{{model |> siblings}}"]),
        ),
    ] {
        assert_eq!(run(&mut model(), source), expected, "{source}");
    }
}

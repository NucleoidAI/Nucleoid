use std::collections::HashSet;

use nucleoid::graph::{NodeKey, ShapeKey};
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, parse, parse_expression};
use nucleoid::reasoning::Stage;
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde_json::{Value as Json, json};

const FLOW: &str = "a = 1\nb = 1\nc = a + b\nd = c + c\ne = d + b\n";

fn run(runtime: &mut Runtime, source: &str) -> Json {
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap()
}

#[test]
fn junctions_keep_records_in_order_not_distinct_values_or_textual_reads() {
    let mut runtime = Runtime::new();
    let setup = "a = 2
b = 2
left = a + b
right = a * b
echo = left + left
total = left + right + echo";
    runtime.run(setup).unwrap();
    let steps = run(&mut runtime, "why total |> junctions");
    assert_eq!(
        steps,
        json!([
            {"node":"total","holds":16.0,"rule":"total = left+right+echo","state":"derived","from":["left","right","echo"]},
            {"node":"left","holds":4.0,"rule":"left = a+b","state":"derived","from":["a","b"]},
            {"node":"right","holds":4.0,"rule":"right = a*b","state":"derived","from":["a","b"]}
        ])
    );
    assert_eq!(
        steps,
        run(&mut runtime, "(why total).filter(s -> s.from.length > 1)")
    );
    assert_eq!(
        run(&mut runtime, "why total |> junctions |> indegrees"),
        json!([3.0, 2.0, 2.0])
    );
    assert_eq!(
        run(&mut runtime, "why total |> depth(0) |> junctions |> edges"),
        json!([["left", "total"], ["right", "total"], ["echo", "total"]])
    );
    assert_eq!(
        run(
            &mut runtime,
            "why total |> except(why right) |> junctions |> nodes"
        ),
        json!(["total", "left"])
    );
    assert_eq!(run(&mut runtime, "echo |> junctions"), json!([]));
}

#[test]
fn downstream_walks_filters_and_paths_use_the_retained_steps_and_original_ranks() {
    let mut runtime = Runtime::new();
    runtime.run(FLOW).unwrap();
    for (query, expected) in [
        ("why e |> junctions |> distances", json!([0.0, 2.0])),
        ("affects a |> junctions |> distances", json!([1.0, 3.0])),
        ("affects a |> junctions |> path(d) |> nodes", json!(["c"])),
        (
            "affects a |> junctions |> path(d) |> distances",
            json!([1.0]),
        ),
        ("why e |> junctions |> path(d) |> nodes", json!(["e"])),
        ("why e |> junctions |> path(d) |> distances", json!([0.0])),
        ("why e |> junctions |> depth(1) |> nodes", json!(["e"])),
        ("c |> junctions |> why |> nodes", json!(["c", "a", "b"])),
        ("c |> isolated |> junctions |> distances", json!([0.0])),
        (
            "why e |> junctions |> junctions |> nodes",
            json!(["e", "c"]),
        ),
        (
            "why e |> junctions |> intersect(why c |> junctions) |> nodes",
            json!(["c"]),
        ),
        (
            "suppose a = 3: why e |> diff |> junctions |> entries",
            json!([["e", 9.0], ["c", 4.0]]),
        ),
        (
            "stored = why e |> junctions\nstored |> junctions",
            json!([]),
        ),
    ] {
        assert_eq!(run(&mut runtime, query), expected, "{query}");
    }
    assert!(matches!(
        runtime.run("why e |> depth(null) |> junctions").unwrap(),
        Value::Undefined
    ));
}

#[test]
fn each_source_is_evaluated_once_even_for_ranked_selections() {
    let source = "hits = []
class Box
box = Box()
box.sum = a + b
def pick():
    hits.push(1)
    return box
def limit():
    hits.push(2)
    return 2
[pick().sum |> junctions |> nodes, why e |> depth(limit()) |> junctions |> holds, hits]";
    assert_eq!(
        run(&mut Runtime::new(), &format!("{FLOW}{source}")),
        json!([["box.sum"], [5.0, 2.0], [1.0, 2.0]])
    );
}

fn check_observations(runtime: &Runtime, expected: &[&str]) {
    let key = NodeKey::variable("joins");
    let node = runtime.graph.retrieve(&key).unwrap();
    let reads: HashSet<_> = node.dependencies.iter().cloned().collect();
    let shapes: HashSet<_> = runtime.graph.shape_dependencies(&key).cloned().collect();
    let inputs: HashSet<_> = expected.iter().copied().map(NodeKey::variable).collect();
    assert_eq!(reads, inputs);
    assert_eq!(shapes, inputs.into_iter().map(ShapeKey::Node).collect());
}

#[test]
fn rejected_steps_keep_value_and_shape_reads_even_across_rollback() {
    let mut runtime = Runtime::new();
    let setup = "price = 7
fee = 1
total = price + 1
receipt = total * 2
joins = why receipt |> junctions |> entries
joins";
    let initial = ["receipt", "total", "price"];
    assert_eq!(run(&mut runtime, setup), json!([]));
    check_observations(&runtime, &initial);
    let undo = "try:
    total = price + fee
    throw joins.length
catch err: during = err
[during, joins]";
    assert_eq!(run(&mut runtime, undo), json!([1.0, []]));
    check_observations(&runtime, &initial);
    assert_eq!(
        run(&mut runtime, "total = price + fee\njoins"),
        json!([["total", 8.0]])
    );
    check_observations(&runtime, &["receipt", "total", "price", "fee"]);
    assert_eq!(run(&mut runtime, "fee = 2\njoins"), json!([["total", 9.0]]));
    assert_eq!(run(&mut runtime, "total = price + 2\njoins"), json!([]));
    check_observations(&runtime, &initial);
}

#[test]
fn an_empty_model_or_missing_property_can_acquire_a_junction() {
    let mut runtime = Runtime::new();
    let setup = "allJoins = model |> junctions |> nodes
class Holder
h = Holder()
chosen = h.total |> junctions |> nodes
flag = true
fee = 2
h.total = flag ? 2 : fee
[allJoins, chosen]";
    assert_eq!(run(&mut runtime, setup), json!([[], []]));
    assert_eq!(
        run(&mut runtime, "flag = false\n[allJoins, chosen]"),
        json!([["h.total"], ["h.total"]])
    );
    assert_eq!(
        run(&mut runtime, "delete h.total\n[allJoins, chosen]"),
        json!([[], []])
    );
    assert_eq!(
        run(&mut runtime, "h.total = fee + flag\nchosen"),
        json!(["h.total"])
    );
}

#[test]
fn the_name_is_an_identifier_and_only_the_stage_lowers() {
    assert!(matches!(
        &tokenize("junctions").unwrap()[0].token,
        Token::Identifier(name) if name == "junctions"
    ));
    assert_eq!(Stage::from_name("junctions"), None);
    let stage = parse_expression("a |> junctions").unwrap();
    assert_eq!(
        stage,
        Expr::Reason {
            source: Box::new(Expr::Identifier("a".into())),
            stage: Stage::Junctions,
        }
    );
    assert_eq!(stage.to_string(), "a|>junctions");
    assert_eq!(
        parse_expression("a || b |> junctions ?? c").unwrap(),
        parse_expression("((a || b) |> junctions) ?? c").unwrap()
    );
    assert_eq!(parse("model |> junctions(1)").unwrap().len(), 2);
    let names = "def junctions(junctions) => junctions + 1
o = {junctions: 4}
junctions(o.junctions)";
    assert_eq!(run(&mut Runtime::new(), names), json!(5.0));
    for source in ["junctions(3)", "junctions a"] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Reference);
        assert_eq!(error.message(), "junctions is not defined");
    }
}

#[test]
fn shadowing_uses_normal_stage_precedence_before_selecting_the_source() {
    for source in [
        "junctions = 1\nmissing |> junctions",
        "def junctions() => 1\nmissing |> junctions",
        "class junctions\nmissing |> junctions",
        "def f(junctions) => missing |> junctions\nf(0)",
        "def f():\n    junctions = 1\n    return missing |> junctions\nf()",
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), "junctions is not an operation");
    }
    for (source, message) in [
        ("1 |> junctions", "Cannot explain 1"),
        (
            "why e |> nodes |> junctions",
            "Cannot explain e|>why|>nodes",
        ),
        (
            "nodes = 1\njunctions = 1\nmissing |> junctions |> nodes",
            "nodes is not an operation",
        ),
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), message);
    }
    let error = Runtime::new().run("missing |> junctions").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
}

#[test]
fn earlier_runs_win_even_with_ignored_suffixes_and_runtime_errors() {
    for source in [
        "`v ${[1\n2] trailing |> junctions}`",
        "`v ${{price 1}.price trailing |> junctions}`",
        "x = 1\nmid = model |> intermediates\n`v ${x why x |> junctions}`",
        "x = 1\nonly = x |> isolated\nok = x in [1] or in [2]\nmid = model |> intermediates\n`v ${x why x |> junctions}`",
    ] {
        let control = source.replace(" |> junctions", "");
        assert_eq!(parse(source).unwrap(), parse(&control).unwrap(), "{source}");
        assert_eq!(
            run(&mut Runtime::new(), source),
            run(&mut Runtime::new(), &control)
        );
    }
    assert_eq!(
        parse_expression("x in xs or in ys |> junctions").unwrap(),
        Expr::Identifier("x".into())
    );
    let source = "x = 1
only = x |> isolated
ok = x in [1] or in [2]
mid = model |> intermediates
`v ${missing why x |> junctions}`";
    let error = Runtime::new().run(source).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    assert_eq!(error.position(), Some(Position::new(5, 1)));
}

#[test]
fn a_successful_intermediates_retry_wins_even_after_probing_a_junctions_condition() {
    let source = "model |> intermediates if model |> junctions else []";
    assert_eq!(
        parse_expression(source).unwrap(),
        parse_expression("model |> intermediates").unwrap()
    );
    assert_eq!(
        parse(source).unwrap(),
        parse("model |> junctions ? (model |> intermediates) : []").unwrap()
    );
}

#[test]
fn failed_retries_preserve_the_first_diagnostic_and_the_chain_limit() {
    for (source, name) in [
        ("model |> junctions()", "junctions"),
        ("`v ${a |> junctions |> depth()}`", "junctions"),
        ("a |> junctions |> unknown", "junctions"),
        (
            "a |> intermediates |> junctions |> unknown",
            "intermediates",
        ),
        ("a |> isolated |> junctions()", "isolated"),
        ("a |> Junctions", "Junctions"),
    ] {
        let error = parse(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), format!("{name} is not an operation"));
        assert_eq!(error.position(), None);
    }
    let error = parse("ok = x in [1] or in [2]\nx |> junctions |> unknown").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax);
    assert_eq!(error.message(), "Unexpected keyword 'in'");
    assert_eq!(error.position(), Some(Position::new(1, 21)));
    let chain = format!("model{}", " |> junctions".repeat(128));
    parse(&chain).unwrap();
    let error = parse(&format!("{chain} |> junctions")).unwrap_err();
    assert_eq!(error.message(), "junctions is not an operation");
}

#[test]
fn one_retry_composes_both_orders_with_probes_and_interpolations() {
    let mut runtime = Runtime::new();
    runtime.run(FLOW).unwrap();
    for (source, expected) in [
        (
            "ok = a in [1] or in [3]\n[ok, why e |> intermediates |> junctions |> isolated |> nodes]",
            json!([true, ["c"]]),
        ),
        ("why e |> junctions |> intermediates |> nodes", json!([])),
        (
            "x, y = why e |> junctions |> holds\n[x, y]",
            json!([5.0, 2.0]),
        ),
        (
            "flag = 0\nwhile flag is 0 and (why e |> junctions).length is 2: flag = 1\nflag",
            json!(1.0),
        ),
        (
            "[{v 1 + (why e |> junctions).length}\n{w 1 + (1..<3).length}]",
            json!([{"v":3.0}, {"w":3.0}]),
        ),
        ("`n ${(why e |> junctions).length}`", json!("n 2")),
        (
            "[`n ${(why e |> intermediates |> junctions).length}`, why e |> junctions |> nodes]",
            json!(["n 1", ["e", "c"]]),
        ),
        (r#"f"{(why e |> junctions).length}""#, json!("2")),
        (r#""${(why e |> junctions).length}""#, json!("2")),
        (
            r#"[c |> junctions |> nodes, "{{model |> junctions}}"]"#,
            json!([["c"], "{{model |> junctions}}"]),
        ),
    ] {
        assert_eq!(run(&mut runtime, source), expected, "{source}");
    }
}

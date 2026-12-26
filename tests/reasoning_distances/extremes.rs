use std::collections::HashSet;

use nucleoid::graph::{NodeKey, ShapeKey};
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, parse, parse_expression};
use nucleoid::reasoning::Stage;
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde_json::json;

use super::json_of as run;

fn model() -> Runtime {
    let mut runtime = Runtime::new();
    let source = "a = 2
b = 2
c = a + b
d = c + 2
e = d + b
side = a + 2
tip = side + 2
top = e + tip";
    runtime.run(source).unwrap();
    runtime
}

#[test]
fn nonadjacent_ties_keep_records_and_walk_order_in_both_directions() {
    let mut runtime = model();
    assert_eq!(
        run(&mut runtime, "why top |> distances"),
        json!([0.0, 1.0, 1.0, 2.0, 3.0, 2.0, 2.0, 3.0])
    );
    assert_eq!(
        run(&mut runtime, "why top |> farthest"),
        json!([
            {"node":"a","holds":2.0,"rule":"a = 2","state":"stated","from":[]},
            {"node":"c","holds":4.0,"rule":"c = a+b","state":"derived","from":["a","b"]}
        ])
    );
    assert_eq!(
        run(&mut runtime, "affects a |> farthest |> nodes"),
        json!(["top", "e"])
    );
    assert_eq!(
        run(&mut runtime, "affects a |> depth(2) |> farthest |> entries"),
        json!([["tip", 6.0], ["d", 6.0]])
    );
}

#[test]
fn filters_use_remaining_distances_and_only_a_new_walk_resets_them() {
    let mut runtime = model();
    for (query, expected) in [
        ("why top |> stated |> nearest |> nodes", json!(["b"])),
        ("why top |> nearest |> stated", json!([])),
        (
            "why top |> depth(2) |> farthest |> nodes",
            json!(["side", "d", "b"]),
        ),
        ("why top |> farthest |> depth(2)", json!([])),
        ("why top |> farthest |> path(b) |> distances", json!([3.0])),
        ("affects a |> nearest |> path(e) |> nodes", json!(["c"])),
        (
            "why top |> farthest |> nearest |> edges",
            json!([["a", "c"], ["b", "c"]]),
        ),
        (
            "affects a |> nearest |> why |> farthest |> nodes",
            json!(["a", "b"]),
        ),
        (
            "suppose a = 3: why top |> diff |> farthest |> nodes",
            json!(["a", "c"]),
        ),
    ] {
        assert_eq!(run(&mut runtime, query), expected, "{query}");
    }
}

#[test]
fn sets_keep_each_steps_own_distance_and_the_left_walk_direction() {
    let mut runtime = model();
    for (query, expected) in [
        (
            "affects a |> union(why top) |> farthest |> nodes",
            json!(["top", "e", "a"]),
        ),
        (
            "affects a |> union(why top) |> farthest |> path(e) |> nodes",
            json!(["e", "a"]),
        ),
        (
            "why e |> xor(why side) |> nearest |> nodes",
            json!(["e", "side"]),
        ),
        (
            "why e |> intersect(why c) |> nearest |> nodes",
            json!(["b"]),
        ),
        (
            "why top |> except(why top |> farthest) |> farthest |> nodes",
            json!(["side", "d", "b"]),
        ),
        (
            "why top |> farthest |> union(why e) |> nearest |> nodes",
            json!(["e"]),
        ),
    ] {
        assert_eq!(run(&mut runtime, query), expected, "{query}");
    }
}

#[test]
fn a_union_with_the_model_only_assigns_zero_to_unwalked_steps() {
    let mut runtime = model();
    for (stage, expected) in [
        ("nearest", json!([["a", "b"], [0.0, 0.0]])),
        ("farthest", json!([["top", "e"], [3.0, 3.0]])),
    ] {
        let selection = format!("affects a |> union(model) |> {stage}");
        let query = format!("[{selection} |> nodes, {selection} |> distances]");
        assert_eq!(run(&mut runtime, &query), expected, "{stage}");
    }
}

#[test]
fn zero_distance_empty_and_undefined_selections_are_distinct() {
    let mut runtime = model();
    for stage in ["nearest", "farthest"] {
        for selection in ["a", "b |> union(a)", "model", "affects top"] {
            let query = format!("{selection} |> {stage} |> entries");
            assert_eq!(
                run(&mut runtime, &query),
                run(&mut runtime, &format!("{selection} |> entries")),
                "{query}"
            );
        }
        for selection in ["why e |> depth(null)", "a |> union(b |> depth(null))"] {
            let query = format!("{selection} |> {stage} |> nodes");
            assert!(matches!(runtime.run(&query).unwrap(), Value::Undefined));
        }
    }
    let source = "stored = why top |> farthest
[stored.length, stored |> nearest |> nodes, stored |> farthest |> distances]";
    assert_eq!(run(&mut runtime, source), json!([2.0, [], []]));
}

#[test]
fn a_live_limit_and_a_frozen_one_choose_different_layers() {
    let source = "level = 0
live = why top |> depth(level) |> farthest |> nodes
fixed = why top |> depth(level.value) |> farthest |> nodes
level = 1
[live, fixed]";
    assert_eq!(run(&mut model(), source), json!([["e", "tip"], ["top"]]));
}

#[test]
fn affects_counts_the_shortest_nonempty_return_path_around_a_cycle() {
    let source = "class Box(width, height):
    this.width = width
    this.height = height
$Box.width = $Box.height@first
$Box.height = $Box.width@first
box = Box(3, 2)
[why box.width |> nearest |> nodes, affects box.width |> nearest |> nodes,
 affects box.width |> farthest |> nodes, affects box.width |> farthest |> distances]";
    assert_eq!(
        run(&mut Runtime::new(), source),
        json!([["box.width"], ["box.height"], ["box.width"], [2.0]])
    );
}

#[test]
fn source_and_limit_run_once_and_rewiring_does_not_rerank_a_completed_walk() {
    let source = "hits = []
class Meter
m = Meter()
a = 5
b = a + 1
m.tip = b + 1
def pick():
    hits.push(1)
    return m
def limit():
    hits.push(2)
    b = 6
    return 2
[pick().tip |> why |> depth(limit()) |> farthest |> nearest |> entries,
 m.tip |> why |> farthest |> entries, hits]";
    assert_eq!(
        run(&mut Runtime::new(), source),
        json!([[["a", 5.0]], [["b", 6.0]], [1.0, 2.0]])
    );
}

fn check_observations(runtime: &Runtime, inputs: &[&str]) {
    let expected: HashSet<_> = inputs.iter().copied().map(NodeKey::variable).collect();
    let expected_shapes: HashSet<_> = expected.iter().cloned().map(ShapeKey::Node).collect();
    for name in ["facts", "layers"] {
        let key = NodeKey::variable(name);
        let observer = runtime.graph.retrieve(&key).unwrap();
        let reads: HashSet<_> = observer.dependencies.iter().cloned().collect();
        let shapes: HashSet<_> = runtime.graph.shape_dependencies(&key).cloned().collect();
        assert_eq!(reads, expected, "{name}");
        assert_eq!(shapes, expected_shapes, "{name}");
    }
}

#[test]
fn equal_valued_edits_and_rollback_preserve_observations_of_discarded_steps() {
    let mut runtime = Runtime::new();
    let setup = "a = 2
b = 2
sum = a + b
fee = 2
bill = sum + fee
facts = why bill |> stated |> nearest |> nodes
layers = why bill |> farthest |> entries
[facts, layers]";
    let initial = ["bill", "sum", "fee", "a", "b"];
    assert_eq!(
        run(&mut runtime, setup),
        json!([["fee"], [["a", 2.0], ["b", 2.0]]])
    );
    check_observations(&runtime, &initial);
    let update = "try:
    bill = sum + 2
    throw facts.length
catch err: during = err
[during, facts, layers]";
    assert_eq!(
        run(&mut runtime, update),
        json!([2.0, ["fee"], [["a", 2.0], ["b", 2.0]]])
    );
    check_observations(&runtime, &initial);
    assert_eq!(
        run(&mut runtime, "bill = sum + a\n[bill, facts, layers]"),
        json!([6.0, ["a"], [["b", 2.0]]])
    );
    check_observations(&runtime, &["bill", "sum", "a", "b"]);
    assert_eq!(run(&mut runtime, "b = 5\nlayers"), json!([["b", 5.0]]));
}

#[test]
fn an_empty_model_and_a_missing_property_keep_their_subscriptions() {
    let mut runtime = Runtime::new();
    assert_eq!(
        run(&mut runtime, "allSteps = model |> nearest |> nodes"),
        json!([])
    );
    let source = "class Meter
m = Meter()
keys = m.source |> why |> farthest |> nodes
base = 3
[keys, allSteps]";
    let absent = json!([[], ["$Meter", "m", "base"]]);
    assert_eq!(run(&mut runtime, source), absent);
    assert_eq!(
        run(&mut runtime, "m.source = base + 1\n[keys, allSteps]"),
        json!([["base"], ["$Meter", "m", "base", "m.source"]])
    );
    assert_eq!(
        run(&mut runtime, "delete m.source\n[keys, allSteps]"),
        absent
    );
}

#[test]
fn only_pipeline_stages_give_these_identifiers_special_meaning() {
    for (name, stage) in [("nearest", Stage::Nearest), ("farthest", Stage::Farthest)] {
        assert_eq!(
            tokenize(name).unwrap()[0].token,
            Token::Identifier(name.into())
        );
        assert_eq!(Stage::from_name(name), None);
        let query = parse_expression(&format!("a |> {name}")).unwrap();
        assert_eq!(
            query,
            Expr::Reason {
                stage,
                source: Box::new(Expr::Identifier("a".into())),
            }
        );
        assert_eq!(query.to_string(), format!("a|>{name}"));
        assert_eq!(
            parse_expression(&format!("a || b |> {name} ?? c")).unwrap(),
            parse_expression(&format!("((a || b) |> {name}) ?? c")).unwrap()
        );
        assert_eq!(parse(&format!("model |> {name}(1)")).unwrap().len(), 2);
        assert_eq!(parse(&format!("{name} a")).unwrap().len(), 2);
    }
    let names = "def nearest(farthest) => farthest + 1
o = {nearest: 4}
o.farthest = 6
[nearest(o.nearest), o.farthest |> farthest |> holds]";
    assert_eq!(run(&mut Runtime::new(), names), json!([5.0, [6.0]]));
    let members = "enum Distance: nearest, farthest
[Distance.nearest, Distance.farthest]";
    assert_eq!(
        run(&mut Runtime::new(), members),
        json!(["nearest", "farthest"])
    );
}

#[test]
fn late_shadowing_rolls_back_the_change_that_refreshes_a_selection() {
    for stage in ["nearest", "farthest"] {
        let mut runtime = Runtime::new();
        let setup = format!("base = 4\nlive = why base |> {stage} |> holds\n{stage} = 0");
        runtime.run(&setup).unwrap();
        let error = runtime.run("base = 6").unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type);
        assert_eq!(error.message(), format!("{stage} is not an operation"));
        assert_eq!(run(&mut runtime, "[base, live]"), json!([4.0, [4.0]]));
        let resume = format!("delete {stage}\nbase = 7\nlive");
        assert_eq!(run(&mut runtime, &resume), json!([7.0]));
    }
}

#[test]
fn bindings_shadow_in_reverse_stage_order_before_source_selection() {
    for name in ["nearest", "farthest"] {
        for source in [
            format!("{name} = 1\nmissing |> {name}"),
            format!("def {name}() => 1\nmissing |> {name}"),
            format!("class {name}\nmissing |> {name}"),
            format!("def f({name}) => missing |> {name}\nf(0)"),
            format!("def f():\n    {name} = 1\n    return missing |> {name}\nf()"),
        ] {
            let error = Runtime::new().run(&source).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{source}");
            assert_eq!(error.message(), format!("{name} is not an operation"));
            assert_eq!(
                error.position(),
                Some(Position::new(source.lines().count(), 1))
            );
        }
    }
    for (source, message) in [
        (
            "nearest = 1\nfarthest = 1\nmissing |> nearest |> farthest",
            "farthest is not an operation",
        ),
        (
            "nodes = 1\nnearest = 1\nmissing |> nearest |> nodes",
            "nodes is not an operation",
        ),
        ("1 |> nearest", "Cannot explain 1"),
        ("why x |> holds |> nearest", "Cannot explain x|>why|>holds"),
        (
            "affects a |> distances |> farthest",
            "Cannot explain a|>affects|>distances",
        ),
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), message);
    }
    let error = Runtime::new().run("missing |> farthest").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
}

#[test]
fn earlier_successes_keep_ignored_suffixes_and_execution_errors() {
    for name in ["nearest", "farthest"] {
        for stage in ["isolated", "intermediates", "junctions", "frontier"] {
            let head = format!("model |> {stage}");
            let source = format!("{head} if model |> {name} else []");
            assert_eq!(
                parse_expression(&source).unwrap(),
                parse_expression(&head).unwrap()
            );
            assert_eq!(
                parse(&source).unwrap(),
                parse(&format!("model |> {name} ? ({head}) : []")).unwrap()
            );
        }
        assert_eq!(
            parse_expression(&format!("x in xs or in ys |> {name}")).unwrap(),
            Expr::Identifier("x".into())
        );
    }
    let earlier = "x = 1\ny = model |> frontier\n`v ${x why x |> nearest}`";
    assert_eq!(
        parse(earlier).unwrap(),
        parse(&earlier.replace(" |> nearest", "")).unwrap()
    );
    assert_eq!(run(&mut Runtime::new(), earlier), json!("v 1"));
    let failure = "x = 1\ny = model |> frontier\n`v ${missing why x |> farthest}`";
    let error = Runtime::new().run(failure).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    assert_eq!(error.position(), Some(Position::new(3, 1)));
}

#[test]
fn failed_retries_preserve_the_original_diagnostic_and_chain_bound() {
    for (source, name) in [
        ("model |> nearest()", "nearest"),
        ("model |> Farthest", "Farthest"),
        ("why top |> farthest |> unknown", "farthest"),
        ("a |> frontier |> nearest |> unknown", "frontier"),
        ("a |> junctions |> farthest |> depth()", "junctions"),
        ("a |> isolated |> frontier |> nearest()", "isolated"),
    ] {
        let error = parse(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type);
        assert_eq!(error.message(), format!("{name} is not an operation"));
        assert_eq!(error.position(), None);
    }
    let error = parse("ok = x in [1] or in [2]\nx |> nearest |> unknown").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax);
    assert_eq!(error.message(), "Unexpected keyword 'in'");
    assert_eq!(error.position(), Some(Position::new(1, 21)));
    let chain = format!("model{}", " |> nearest |> farthest".repeat(64));
    parse(&chain).unwrap();
    let error = parse(&format!("{chain} |> nearest")).unwrap_err();
    assert_eq!(error.message(), "nearest is not an operation");
}

#[test]
fn an_extreme_encountered_first_enables_earlier_stages_and_keeps_physical_lines() {
    let source = "[why top |> farthest |> frontier |> nodes
why top |> intermediates |> junctions |> nearest |> nodes]";
    assert_eq!(run(&mut model(), source), json!([["c"], ["e"]]));
}

#[test]
fn one_retry_supports_both_stages_in_probes_and_templates_but_not_mustaches() {
    for (source, expected) in [
        (
            "ok = a in [1] or in [2]\n[ok, why top |> intermediates |> junctions |> frontier |> farthest |> isolated |> nearest |> nodes]",
            json!([true, ["c"]]),
        ),
        (
            "x, y = why top |> farthest |> holds\n[x, y]",
            json!([2.0, 4.0]),
        ),
        (
            "flag = 0\nwhile flag is 0 and (why top |> farthest).length is 2: flag = 1\nflag",
            json!(1.0),
        ),
        ("`n ${(why top |> farthest).length}`", json!("n 2")),
        (r#"f"{(affects a |> nearest).length}""#, json!("2")),
        (
            r#""${(affects a |> nearest |> frontier).length}""#,
            json!("2"),
        ),
        (
            r#"[a |> nearest |> farthest |> nodes, "{{model |> nearest}}", "{{model |> farthest}}"]"#,
            json!([["a"], "{{model |> nearest}}", "{{model |> farthest}}"]),
        ),
    ] {
        assert_eq!(run(&mut model(), source), expected, "{source}");
    }
}

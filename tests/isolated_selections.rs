mod common;

use nucleoid::graph::{NodeKey, ShapeKey};
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, parse, parse_expression};
use nucleoid::reasoning::{Stage, is_reasoning};
use nucleoid::{ErrorKind, Runtime, Value};
use serde_json::{Value as Json, json};

fn checked(runtime: &mut Runtime, source: &str) -> Value {
    let count = common::assertions::protected_assertions(&parse(source).unwrap()).len();
    let before = runtime.assertions_run();
    let value = common::check_with_count(
        runtime,
        &common::Case {
            title: "isolated selection".to_string(),
            source: source.to_string(),
            expected: None,
        },
        count,
    )
    .unwrap_or_else(|reason| panic!("{source}\n{reason}"));
    assert_eq!(runtime.assertions_run() - before, count, "{source}");
    value
}

fn outcome(runtime: &mut Runtime, source: &str) -> Json {
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    assert!(runtime.take_assertions().is_empty(), "{source}");
    serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap()
}

fn shapes(runtime: &Runtime, name: &str) -> Vec<String> {
    let mut shapes: Vec<String> = runtime
        .graph
        .shape_dependencies(&NodeKey::variable(name))
        .filter(|shape| matches!(shape, ShapeKey::Node(_) | ShapeKey::Model))
        .map(|shape| format!("{shape:?}"))
        .collect();
    shapes.sort();
    shapes
}

#[test]
fn isolated_is_only_a_contextual_stage_and_bindings_keep_their_readings() {
    assert!(matches!(
        tokenize("isolated").unwrap().first().map(|token| &token.token),
        Some(Token::Identifier(name)) if name == "isolated"
    ));
    assert!(Stage::from_name("isolated").is_none());
    assert_eq!(
        parse_expression("base |> isolated").unwrap(),
        Expr::Reason {
            stage: Stage::Isolated,
            source: Box::new(Expr::Identifier("base".to_string())),
        }
    );
    checked(
        &mut Runtime::new(),
        "isolated = 7\nrecord = {isolated: isolated}\nassert(record.isolated, 7)\n1",
    );
    checked(
        &mut Runtime::new(),
        "def isolated(isolated) => isolated + 1\nassert(isolated(4), 5)\n1",
    );
    checked(
        &mut Runtime::new(),
        "base = 3\nclass Record\nrecord = Record()\nrecord.isolated = 8\nassert(record.isolated, 8)\nassert(base |> isolated |> holds, [3])\n1",
    );
    for binding in ["isolated = 4", "def isolated() => 4", "class isolated"] {
        let error = Runtime::new()
            .run(&format!("base = 1\n{binding}\nbase |> isolated"))
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type);
        assert_eq!(error.message(), "isolated is not an operation");
    }
    for body in [
        "def choose(isolated):\n    return base |> isolated\nchoose(0)",
        "def choose():\n    isolated = 0\n    return base |> isolated\nchoose()",
    ] {
        checked(
            &mut Runtime::new(),
            &format!(
                "base = 1\ntry:\n    {}\ncatch error:\n    message = error\nassert(message, TypeError(\"isolated is not an operation\"))\nassert(base |> isolated |> holds, [1])\n1",
                body.replace('\n', "\n    ")
            ),
        );
    }
    checked(
        &mut Runtime::new(),
        "base = 1\npacket = ({size 1 + (base |> isolated).length})\nassert(packet.size, 2)\nassert(`n ${(base |> isolated).length}`, \"n 1\")\n1",
    );
    let error = Runtime::new().run("isolated(1)").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "isolated is not defined");
    let default = parse("def read(x = a |> isolated) => x").unwrap_err();
    assert_eq!(default.kind(), ErrorKind::Syntax);
    assert_eq!(
        default.message(),
        "Expected a scalar literal parameter default"
    );
}

#[test]
fn legacy_whole_input_retries_and_ignored_suffixes_keep_their_ast_and_behavior() {
    for (source, expected) in [
        ("a = 1\nb = a + 1\n`v ${b why b |> isolated}`", json!("v 2")),
        ("`v ${(1 is 1) trailing |> isolated}`", json!("v true")),
        (
            "`v ${[n for n in [1, 2]] trailing |> isolated}`",
            json!("v 1,2"),
        ),
        ("`v ${[1\n2] trailing |> isolated}`", json!("v 1,2")),
        ("`v ${(1..<3) trailing |> isolated}`", json!("v 1,2")),
    ] {
        let control = source.replace(" |> isolated", "");
        assert_eq!(parse(source).unwrap(), parse(&control).unwrap(), "{source}");
        assert_eq!(outcome(&mut Runtime::new(), source), expected, "{source}");
        assert_eq!(
            outcome(&mut Runtime::new(), source),
            outcome(&mut Runtime::new(), &control),
            "{source}"
        );
    }
    let source = "`v ${(missing is 1) trailing |> isolated}`";
    let control = source.replace(" |> isolated", "");
    assert_eq!(parse(source).unwrap(), parse(&control).unwrap());
    let error = Runtime::new().run(source).unwrap_err();
    let original = Runtime::new().run(&control).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), original.message());
    assert_eq!(error.position(), original.position());
    let number_led = "`v ${{a 1} trailing |> isolated}`";
    assert_eq!(
        parse(number_led).unwrap(),
        parse(&number_led.replace(" |> isolated", "")).unwrap()
    );
    checked(
        &mut Runtime::new(),
        "a = 1\nchosen = a |> why\nassert(chosen |> origins |> nodes, [])\n1",
    );
}

#[test]
fn isolation_uses_both_original_ends_and_preserves_every_kept_field_and_identity() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "base = 2\nderived = base + 3\nfree = 9\nspare = 9\nsolo = model |> isolated\nassert(solo.map(s -> s.node), [\"free\", \"spare\"])\nassert(solo.map(s -> s.holds), [9, 9])\nassert(solo.map(s -> s.rule), [\"free = 9\", \"spare = 9\"])\nassert(solo.map(s -> s.state), [\"stated\", \"stated\"])\nassert(solo.map(s -> s.from), [[], []])\nassert(model |> origins |> outcomes |> nodes, [\"base\", \"free\", \"spare\"])\none = derived |> isolated\nassert(one.map(s -> s.state), [\"derived\"])\nassert(one[0].from, [\"base\"])\nassert(one[0].rule, \"derived = base+3\")\nassert(base |> isolated |> holds, [2])\n1",
    );
    assert_eq!(
        outcome(&mut runtime, "model |> isolated"),
        outcome(
            &mut runtime,
            "model |> origins |> intersect(model |> outcomes)"
        )
    );
    assert_eq!(
        outcome(&mut runtime, "derived |> isolated"),
        outcome(
            &mut runtime,
            "derived |> origins |> intersect(derived |> outcomes)"
        )
    );
    assert_eq!(
        outcome(&mut runtime, "model |> isolated |> edges"),
        json!([])
    );
    assert_eq!(
        outcome(&mut runtime, "model |> isolated |> indegrees"),
        json!([0.0, 0.0])
    );
}

#[test]
fn ranked_retention_preserves_distances_direction_paths_and_composition() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "base = 1\nmid = base + 1\ntop = mid + 1\nside = 9\nleaf = side + 1",
    );
    let selected = "top |> why |> depth(0) |> union(side |> affects |> depth(1)) |> isolated";
    for (suffix, expected) in [
        ("nodes", json!(["top", "leaf"])),
        ("distances", json!([0.0, 1.0])),
        ("depth(0) |> nodes", json!(["top"])),
        ("depth(1) |> distances", json!([0.0, 1.0])),
        ("path(base) |> nodes", json!(["top"])),
        ("path(side) |> distances", json!([1.0])),
        ("derived |> nodes", json!(["top", "leaf"])),
        ("intersect(leaf) |> holds", json!([10.0])),
        ("except(top) |> distances", json!([1.0])),
        ("xor(top) |> nodes", json!(["leaf"])),
    ] {
        assert_eq!(
            outcome(&mut runtime, &format!("{selected} |> {suffix}")),
            expected
        );
    }
    let forward = "base |> affects |> depth(1) |> union(side |> affects |> depth(1)) |> isolated";
    assert_eq!(
        outcome(&mut runtime, &format!("{forward} |> distances")),
        json!([1.0, 1.0])
    );
    assert_eq!(
        outcome(&mut runtime, &format!("{forward} |> path(top) |> nodes")),
        json!(["mid"])
    );
    assert_eq!(
        outcome(&mut runtime, &format!("{forward} |> path(base) |> nodes")),
        json!([])
    );
    assert_eq!(
        outcome(&mut runtime, &format!("{forward} |> why |> nodes")),
        json!(["mid", "leaf", "side", "base"])
    );
}

#[test]
fn empty_model_missing_nodes_and_undefined_limits_keep_live_subscriptions() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "lonely = model |> isolated\nassert(lonely, [])\n1",
    );
    assert!(
        runtime
            .graph
            .shape_dependencies(&NodeKey::variable("lonely"))
            .any(|shape| shape == &ShapeKey::Model)
    );
    checked(
        &mut runtime,
        "base = 1\nassert(lonely.map(s -> s.node), [\"base\"])\nderived = base + 1\nassert(lonely, [])\nderived = 2\nassert(lonely.map(s -> s.node), [\"base\", \"derived\"])\nclass Holder\nholder = Holder()\nwaiting = holder.missing |> isolated\nassert(waiting, [])\nholder.missing = 7\nassert(waiting |> nodes, [])\nassert(waiting.map(s -> s.node), [\"holder.missing\"])\nlimit = null\nlayers = holder.missing |> why |> depth(limit) |> isolated\nassert(layers, null)\nlimit = 0\nassert(layers.map(s -> s.node), [\"holder.missing\"])\nassert(model |> except(model) |> isolated |> nodes, [])\n1",
    );
    assert!(shapes(&runtime, "waiting").contains(&"Node(NodeKey(\"holder.missing\"))".to_string()));
    let error = Runtime::new().run("absent |> isolated").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "absent is not defined");
}

#[test]
fn hidden_paths_are_observed_but_reasoning_observers_cut_them_off() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "a = 1\nb = a + 1\nwatch = b |> why\nn = watch.length\nm = n * 2\nfree = 7\nchosen = model |> except(b) |> except(m) |> isolated\nassert(chosen.map(s -> s.node), [\"a\", \"n\", \"free\"])\nassert(chosen.map(s -> s.holds), [1, 2, 7])\nassert(watch |> isolated |> nodes, [])\ncontrol = model |> except(b) |> except(m) |> origins |> intersect(model |> except(b) |> except(m) |> outcomes)\n1",
    );
    for name in ["chosen", "watch"] {
        assert!(
            runtime
                .graph
                .retrieve(&NodeKey::variable(name))
                .and_then(|node| node.node.as_ref())
                .is_some_and(is_reasoning)
        );
    }
    assert_eq!(shapes(&runtime, "chosen"), shapes(&runtime, "control"));
    assert!(shapes(&runtime, "chosen").contains(&"Node(NodeKey(\"b\"))".to_string()));
    checked(
        &mut runtime,
        "b = 2\nassert(chosen.map(s -> s.node), [\"a\", \"n\", \"free\"])\nassert(chosen.map(s -> s.holds), [1, 1, 7])\n1",
    );
}

#[test]
fn positive_length_self_cycles_and_rule_governed_steps_follow_accepted_graph_ends() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "class Box(width, height):\n    this.width = width\n    this.height = height\n$Box.width = $Box.height@first\n$Box.height = $Box.width@first\nbox = Box(3, 2)\ncycle = box.width |> isolated\nassert(cycle, [])\nassert(box.width |> why |> isolated |> nodes, [])\nassert(box.width |> depth(0) |> isolated |> distances, [])\n$Box.height = 5\nassert(cycle.map(s -> s.node), [\"box.width\"])\nassert(cycle[0].state, \"derived\")\n$Box.height = $Box.width@first\nassert(cycle, [])\n$Box.width = $Box.width@first\nassert(box.width |> isolated |> nodes, [\"box.width\"])\nclass Fact\n$Fact.fixed = 7\nfact = Fact()\nassert(fact.fixed |> isolated |> holds, [7])\nassert((fact.fixed |> isolated)[0].state, \"derived\")\nassert((fact.fixed |> isolated)[0].from, [])\n1",
    );
    assert_eq!(
        outcome(&mut runtime, "fact.fixed |> isolated"),
        outcome(
            &mut runtime,
            "fact.fixed |> origins |> intersect(fact.fixed |> outcomes)"
        )
    );
}

#[test]
fn equal_value_hidden_path_rewiring_and_rollback_restore_original_observations() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "start = 1\nmiddle = start + 1\nfinish = middle + 1\nfree = 7\ndetached = start |> union(finish) |> union(free) |> isolated\nassert(detached.map(s -> s.node), [\"free\"])\n1",
    );
    let original = shapes(&runtime, "detached");
    assert!(original.contains(&"Node(NodeKey(\"middle\"))".to_string()));
    checked(
        &mut runtime,
        "try:\n    middle = 2\n    rejected = 1 |> isolated\ncatch error:\n    message = error\nassert(message, TypeError(\"Cannot explain 1\"))\nassert(middle, 2)\nassert(detached.map(s -> s.node), [\"free\"])\n1",
    );
    assert_eq!(shapes(&runtime, "detached"), original);
    checked(
        &mut runtime,
        "middle = 2\nassert(detached.map(s -> s.node), [\"start\", \"finish\", \"free\"])\nassert(detached.map(s -> s.holds), [1, 3, 7])\nmiddle = start + 1\nassert(detached.map(s -> s.node), [\"free\"])\ndelete middle\nassert(detached.map(s -> s.node), [\"start\", \"finish\", \"free\"])\nassert(detached.map(s -> s.holds), [1, null, 7])\nmiddle = start + 1\nassert(detached.map(s -> s.node), [\"free\"])\n1",
    );
    assert_eq!(shapes(&runtime, "detached"), original);
}

use std::path::Path;

use super::*;

fn nested(depth: usize) -> Value {
    let mut value = Value::Number(1.0);
    for _ in 0..depth {
        value = Value::List(vec![value]);
    }
    value
}

fn line(record: &Record) -> serde_json::Value {
    let line = record.to_string();
    assert!(!line.contains('\n'), "{line}");
    let parsed: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(parsed.to_string(), line);
    parsed
}

#[test]
fn values_serialize_exactly_as_json_output_prints_them() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Item\nitem = Item(name=\"lamp\", tags=[\"a\", {deep: [1, null]}])")
        .unwrap();
    for source in [
        "\"text with \\\"quotes\\\", \\\\ and \\n\"",
        "\"ünïcødé ✓ 🌿\"",
        "0.1 + 0.2",
        "-0",
        "1e300",
        "1 / 0",
        "true",
        "null",
        "undefined",
        "[1, \"two\", [3, [false]], null]",
        "plain = {a: 1, b: {c: [1, 2]}}\nplain",
        "item",
        "[item, {nested: item}]",
        "Item",
        "Date(0)",
        "/a+b/",
        "(x) => x",
        "[]",
        "empty = {}\nempty",
    ] {
        let value = runtime.run(source).unwrap();
        let expected = runtime.serialize_json(&value).unwrap();
        assert_eq!(serialize(&runtime, &value), Some(expected), "{source}");
    }
}

#[test]
fn numbers_keep_the_digits_that_json_output_prints() {
    let mut runtime = Runtime::new();
    for source in [
        "941.3004193968255",
        "240.66300012702501",
        "0.0009577312039639913",
        "[0.9234413836388615, [20595.871281932654]]",
        "measure = {value: 99309593.94666341}\nmeasure",
    ] {
        let value = runtime.run(source).unwrap();
        let expected = runtime.serialize_json(&value).unwrap();
        assert_eq!(
            serialize(&runtime, &value).as_ref(),
            Some(&expected),
            "{source}"
        );
        let line = Record::new(Kind::Error(ErrorKind::Thrown), Origin::Stdin, &value)
            .with("value", &runtime, &value)
            .to_string();
        assert!(
            line.ends_with(&format!(",\"value\":{expected}}}")),
            "{line}"
        );
    }
}

#[test]
fn values_without_a_faithful_serialization_are_left_out() {
    let mut runtime = Runtime::new();
    runtime.run("loop = {}\nloop.self = loop").unwrap();
    let circular = runtime.run("[1, loop]").unwrap();
    assert!(runtime.serialize_json(&circular).is_err());
    assert_eq!(serialize(&runtime, &circular), None);

    let error = runtime.run("thrown = {a: 1}\nthrow [thrown]").unwrap_err();
    let rolled_back = error.thrown_value().unwrap();
    assert_eq!(runtime.serialize_json(rolled_back).unwrap(), "[{}]");
    assert_eq!(serialize(&runtime, rolled_back), None);

    let deepest = nested(MAX_VALUE_NESTING);
    assert_eq!(
        serialize(&runtime, &deepest),
        runtime.serialize_json(&deepest).ok()
    );
    for depth in [MAX_VALUE_NESTING + 1, MAX_VALUE_NESTING + 2, 300] {
        let deeper = nested(depth);
        assert!(runtime.serialize_json(&deeper).is_ok());
        assert_eq!(serialize(&runtime, &deeper), None, "{depth}");
    }
}

#[test]
fn nesting_counts_arrays_and_objects() {
    for (json, depth) in [
        ("1", 0),
        ("\"[[{}]]\"", 0),
        ("[]", 1),
        ("{}", 1),
        ("[1, [2, {\"a\": [3]}], {}]", 4),
        ("{\"a\": {\"b\": []}, \"c\": 1}", 3),
    ] {
        let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(nesting(&parsed), depth, "{json}");
    }
    let line = Record::new(Kind::Error(ErrorKind::Thrown), Origin::Stdin, "1")
        .with("value", &Runtime::new(), &nested(MAX_VALUE_NESTING))
        .to_string();
    let parsed: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(nesting(&parsed), MAX_LINE_NESTING);
}

#[test]
fn a_cycle_through_held_objects_ends_the_object_walk() {
    let mut runtime = Runtime::new();
    let cycle = runtime
        .run("a = {}\nb = {a: a}\na.b = b\n[a, [b, [a]]]")
        .unwrap();
    assert!(holds_every_object(&runtime, &cycle));
    assert!(!holds_every_object(
        &runtime,
        &Value::List(vec![cycle, Value::Object("missing".into())])
    ));
}

#[test]
fn records_are_one_compact_line_of_members_in_alphabetical_order() {
    let runtime = Runtime::new();
    let origin = Origin::File(Path::new("dir/a \"b\".nuc"));
    let failure = AssertionFailure {
        expected: Value::List(vec![Value::Number(1.0), Value::string("x\ty")]),
        actual: Value::Null,
    };
    let record = Record::new(Kind::Assertion, origin, Comparison(&failure))
        .with("expected", &runtime, &failure.expected)
        .with("actual", &runtime, &failure.actual);
    assert_eq!(
        record.to_string(),
        "{\"actual\":null,\"expected\":[1.0,\"x\\ty\"],\"kind\":\"AssertionFailure\",\
         \"message\":\"expected 1,x\\ty, got null\",\"source\":\"dir/a \\\"b\\\".nuc\"}"
    );
    let parsed = line(&record);
    assert_eq!(parsed["source"], origin.to_string());

    let placed = line(
        &Record::new(Kind::Error(ErrorKind::Thrown), Origin::Stdin, "boom")
            .at(Some(Position::new(2, 7)))
            .with("value", &runtime, &Value::string("boom")),
    );
    let names: Vec<&str> = placed
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        names,
        ["column", "kind", "line", "message", "source", "value"]
    );
    assert_eq!(placed["line"], 2);
    assert_eq!(placed["column"], 7);

    let unplaced = line(&Record::new(Kind::Render, Origin::Stdin, "x").at(None));
    assert!(unplaced.get("line").is_none() && unplaced.get("column").is_none());
}

#[test]
fn each_kind_names_its_diagnostic_once() {
    let kinds = [
        Kind::Read,
        Kind::Error(ErrorKind::Syntax),
        Kind::Error(ErrorKind::Reference),
        Kind::Error(ErrorKind::Type),
        Kind::Error(ErrorKind::Thrown),
        Kind::Render,
        Kind::Assertion,
    ];
    let names: HashSet<&str> = kinds.iter().map(|kind| kind.as_str()).collect();
    assert_eq!(names.len(), kinds.len());
    for kind in [
        ErrorKind::Syntax,
        ErrorKind::Reference,
        ErrorKind::Type,
        ErrorKind::Thrown,
    ] {
        assert_eq!(Kind::Error(kind).as_str(), kind.to_string());
    }
}

fn traced_record(source: &str) -> Record {
    let mut runtime = Runtime::new();
    runtime.set_error_traces(true);
    let error = runtime.run(source).unwrap_err();
    Record::new(Kind::Error(error.kind()), Origin::Stdin, error.message())
        .with_trace(&runtime, &error)
}

#[test]
fn the_deepest_value_of_a_trace_fills_a_line_to_its_nesting_limit() {
    for (levels, nested) in [(124, MAX_LINE_NESTING), (125, 3)] {
        let source = format!(
            "deep = []\nrepeat {}: deep = [deep]\nx = \"none\"\nif x != \"none\": throw 1\nx = deep",
            levels - 1
        );
        assert_eq!(nesting(&line(&traced_record(&source))), nested, "{levels}");
    }
}

#[test]
fn a_step_holds_the_digits_that_json_output_prints() {
    let number = "941.3004193968255";
    let record = traced_record(&format!("x = 0\nif x != 0: throw 1\nx = {number}"));
    let holds = format!("{{\"holds\":{number},\"node\":\"x\",\"step\":\"change\"}}");
    assert!(record.to_string().contains(&holds), "{record}");
}

#[test]
fn every_error_format_reads_back_from_the_name_it_displays() {
    for format in ErrorFormat::value_variants() {
        let name = format.to_string();
        assert_ne!(name, "");
        assert_eq!(ErrorFormat::from_str(&name, false), Ok(*format), "{name}");
    }
}

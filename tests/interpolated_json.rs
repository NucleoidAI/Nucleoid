mod common;

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::parse;
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;

const SPEC_TITLES: [&str; 6] = [
    "Nucleoid renders interpolated lists and objects as JSON",
    "Nucleoid renders instances in interpolations as JSON objects of their properties",
    "Nucleoid renders values JSON cannot hold as JSON.stringify does",
    "Nucleoid keeps JSON interpolations live as lists, objects and populations change",
    "Nucleoid leaves the declared property out of an instance's own JSON",
    "Nucleoid raises TypeError for circular structures in JSON interpolations",
];
const REFERENCE_TITLE: &str = "Nucleoid interpolates lists and objects as JSON";
const README_TITLE: &str = "JSON interpolations show a board's grid in its summary";
const EXAMPLES_TITLE: &str = "JSON interpolations keep a stock report live";
const CIRCULAR: &str = "Converting circular structure to JSON";
const TOO_DEEP: &str = "Maximum expression depth exceeded";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn documents() -> [(&'static str, Vec<common::Case>); 4] {
    [
        ("spec", common::cases(include_str!("../nucleoid.spec.md"))),
        ("reference", common::cases(include_str!("reference.md"))),
        (
            "readme",
            common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        ),
        (
            "examples",
            common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
        ),
    ]
}

fn own_titles(document: &str) -> Vec<&'static str> {
    match document {
        "spec" => SPEC_TITLES.to_vec(),
        "reference" => vec![REFERENCE_TITLE],
        "readme" => vec![README_TITLE],
        _ => vec![EXAMPLES_TITLE],
    }
}

fn interpolates(source: &str) -> bool {
    tokenize(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .iter()
        .any(|spanned| matches!(spanned.token, Token::FString(_) | Token::StringTemplate(_)))
}

fn text(source: &str) -> String {
    let mut runtime = Runtime::new();
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    assert!(runtime.take_assertions().is_empty(), "{source}");
    value.to_string()
}

fn read(runtime: &mut Runtime, name: &str) -> String {
    runtime.run(name).unwrap().to_string()
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = Runtime::new()
        .run(source)
        .expect_err("the program raises an error");
    (error.kind(), error.message(), error.position())
}

fn both_forms(setup: &str, value: &str) -> [String; 2] {
    [
        text(&format!("{setup}f\"{{ {value} }}\"")),
        text(&format!("{setup}\"${{ {value} }}\"")),
    ]
}

fn reads(runtime: &Runtime, name: &str) -> Vec<String> {
    runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap_or_else(|| panic!("{name} is in the graph"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn observes(runtime: &Runtime, name: &str) -> Vec<String> {
    runtime
        .graph
        .shape_dependencies(&NodeKey::variable(name))
        .map(ToString::to_string)
        .collect()
}

#[test]
fn the_new_cases_interpolate_and_run_every_assertion() {
    let mut own = 0;
    for (document, cases) in documents() {
        let titles = own_titles(document);
        for case in cases
            .iter()
            .filter(|case| titles.contains(&case.title.as_str()))
        {
            own += 1;
            assert!(interpolates(&case.source), "{}", case.title);
            let assertions =
                common::assertions::protected_assertions(&parse(&case.source).unwrap()).len();
            assert!(assertions > 0, "{}", case.title);
            common::check_with_assertions(case, assertions)
                .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
        }
    }
    assert_eq!(own, SPEC_TITLES.len() + 3);
}

#[test]
fn the_new_cases_stand_after_nuc_177_and_before_nuc_157() {
    for (document, cases) in documents() {
        let (previous, following) = match document {
            "spec" => (
                "Nucleoid keeps quoted text in literal-only positions",
                "Nucleoid pads strings with Python's and Ruby's rjust and ljust",
            ),
            "reference" => (
                "Nucleoid interpolates f-strings and string templates",
                "Nucleoid pads strings with rjust, ljust, PadLeft and PadRight",
            ),
            "readme" => (
                "F-strings and string templates keep a shop's price tags live",
                "Padding aliases keep a help desk's ticket board aligned",
            ),
            _ => (
                "F-strings and string templates keep a weather report live",
                "Padding aliases keep every order's receipt line aligned",
            ),
        };
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{document}: {title}"))
        };
        let positions: Vec<usize> = own_titles(document)
            .iter()
            .map(|title| position(title))
            .collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "{document}"
        );
        assert!(position(previous) < positions[0], "{document}");
        assert!(
            positions[positions.len() - 1] < position(following),
            "{document}"
        );
    }
}

#[test]
fn the_reference_documents_state_the_json_reading() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Interpolated lists and objects as JSON (NUC 178)\n")
        .expect("the language reference documents the JSON reading");
    let (_, example) = section.split_once("```\n").unwrap();
    let (example, _) = example.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    for line in example.lines() {
        assert!(case.source.contains(line), "{line}");
    }
    for line in [
        "[Interpolated lists and objects as JSON](#interpolated-lists-and-objects-as-json-nuc-178)",
        "| A circular list or object in an f-string or a quoted string template, such as an instance that holds itself | `Converting circular structure to JSON` |",
        "| A list or object in an f-string or a quoted string template nested inside 192 other lists and objects | `Maximum expression depth exceeded` |",
        "Full detail: [NUC 178](nuc-0178.md).",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    assert!(!reference.contains("Cannot interpolate"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Interpolated lists and objects as JSON\n")
        .expect("the specification states the JSON reading");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/interpolated_json.rs`"));
    assert!(contract.contains("[NUC 178](docs/nuc-0178.md)"));
    assert!(specification.contains("(#interpolated-lists-and-objects-as-json)"));
    assert!(include_str!("../FEATURES.md").contains("[NUC 178](docs/nuc-0178.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 178](nuc-0178.md)"));
}

#[test]
fn lists_objects_and_instances_render_as_compact_json() {
    let setup =
        "class Box(w):\n    this.w = w\nbox = Box(4)\nenum Level:\n    Low = 1\n    High = 'h'\n";
    for (value, json) in [
        ("[[2, 2], [2, 3]]", "[[2,2],[2,3]]"),
        ("[1, 'a', [true, null], 2.5]", "[1,\"a\",[true,null],2.5]"),
        ("{b: 1, a: [], c: {}}", "{\"b\":1,\"a\":[],\"c\":{}}"),
        ("box", "{\"id\":\"box\",\"w\":4}"),
        (
            "[box, {box: box}]",
            "[{\"id\":\"box\",\"w\":4},{\"box\":{\"id\":\"box\",\"w\":4}}]",
        ),
        ("Box.list()", "[{\"id\":\"box\",\"w\":4}]"),
        ("Level", "{\"Low\":1,\"High\":\"h\"}"),
        ("[]", "[]"),
        ("{}", "{}"),
    ] {
        for rendered in both_forms(setup, value) {
            assert_eq!(rendered, json, "{value}");
        }
    }
    assert_eq!(
        text(&format!("{setup}\"$box and ${{box.w}}\"")),
        "{\"id\":\"box\",\"w\":4} and 4"
    );
    assert_eq!(
        text("grid = [[2, 2], [2, 3]]\nf'Object grid {grid} contains more than one color'"),
        "Object grid [[2,2],[2,3]] contains more than one color"
    );
}

#[test]
fn numbers_keep_their_template_text_and_non_finite_numbers_render_null() {
    for (value, json) in [
        ("[2, 2.0, -3, 0.1, 1.5e3]", "[2,2,-3,0.1,1500]"),
        (
            "[1e21, 1e-7, 123456789012]",
            "[1000000000000000000000,0.0000001,123456789012]",
        ),
        ("[-0, 0]", "[0,0]"),
        ("[0 / 0, 1 / 0, -1 / 0]", "[null,null,null]"),
        (
            "{n: 0 / 0, i: -1 / 0, z: -0}",
            "{\"n\":null,\"i\":null,\"z\":0}",
        ),
    ] {
        for rendered in both_forms("", value) {
            assert_eq!(rendered, json, "{value}");
        }
    }
    for number in ["2", "2.5", "1e21", "1e-7", "-0", "-12.25"] {
        let template = text(&format!("`${{{number}}}`"));
        assert_eq!(
            text(&format!("f\"{{[{number}]}}\"")),
            format!("[{template}]")
        );
    }
}

#[test]
fn strings_inside_json_take_the_escapes_of_json_stringify() {
    let codes: Vec<String> = (0..32).map(|code: u32| code.to_string()).collect();
    let source = format!(
        "s = String.fromCharCode({}) + String.fromCharCode(34, 92, 127, 47, 8232) + 'é😀'\nf\"{{[s]}}\"",
        codes.join(", ")
    );
    let expected = concat!(
        "[\"",
        "\\u0000\\u0001\\u0002\\u0003\\u0004\\u0005\\u0006\\u0007",
        "\\b\\t\\n\\u000b\\f\\r\\u000e\\u000f",
        "\\u0010\\u0011\\u0012\\u0013\\u0014\\u0015\\u0016\\u0017",
        "\\u0018\\u0019\\u001a\\u001b\\u001c\\u001d\\u001e\\u001f",
        "\\\"\\\\\u{7f}/\u{2028}é😀",
        "\"]",
    );
    assert_eq!(text(&source), expected);
    assert_eq!(
        text("o = {'a\"b': 'a\"b'}\nf\"{o}\""),
        "{\"a\\\"b\":\"a\\\"b\"}"
    );
}

#[test]
fn values_json_cannot_hold_follow_json_stringify() {
    let setup = "class Box\ndef double(x) => x * 2\nblank = {}\nepoch = Date(0)\n";
    for (value, json) in [
        (
            "[blank.missing, double, Box, (x) => x, null]",
            "[null,null,null,null,null]",
        ),
        (
            "{u: blank.missing, f: double, c: Box, l: (x) => x, n: null, k: 1}",
            "{\"n\":null,\"k\":1}",
        ),
        ("[epoch, /a+/]", "[\"1970-01-01T00:00:00.000Z\",{}]"),
        (
            "{at: Date(86400000), pattern: /b/}",
            "{\"at\":\"1970-01-02T00:00:00.000Z\",\"pattern\":{}}",
        ),
    ] {
        for rendered in both_forms(setup, value) {
            assert_eq!(rendered, json, "{value}");
        }
    }
    assert_eq!(
        text(&format!("{setup}f\"{{[epoch]}}\"")),
        format!("[\"{}\"]", text(&format!("{setup}epoch.toJSON()")))
    );
}

#[test]
fn other_values_and_template_literals_render_as_before() {
    let setup = "class Box(w):\n    this.w = w\nbox = Box(4)\nxs = [1, [2, 3]]\nquote = 'say \"hi\"'\ndef double(x) => x * 2\n";
    for value in [
        "quote",
        "2.5",
        "true",
        "null",
        "Box",
        "Date(0)",
        "/a+/",
        "double",
        "0 / 0",
        "xs.length",
        "box.w",
        "xs.join('-')",
    ] {
        let template = text(&format!("{setup}`${{{value}}}`"));
        for rendered in both_forms(setup, value) {
            assert_eq!(rendered, template, "{value}");
        }
    }
    assert_eq!(text(&format!("{setup}f\"{{quote}}\"")), "say \"hi\"");
    assert_eq!(
        text(&format!("{setup}`${{xs}} ${{box}}`")),
        "1,2,3 [object box]"
    );
}

#[test]
fn an_instance_renders_its_entries_in_the_order_for_of_visits_them() {
    let mut runtime = Runtime::new();
    let source = "class Item(name):\n    this.name = name\n$Item.code = $Item.name.length\npen = Item('pen')\npen.price = 2\nkeys = []\nfor key, value of pen:\n    keys.push(key)\nf\"{keys}\"";
    assert_eq!(
        runtime.run(source).unwrap().to_string(),
        "[\"id\",\"name\",\"code\",\"price\"]"
    );
    assert_eq!(
        read(&mut runtime, "f\"{pen}\""),
        "{\"id\":\"pen\",\"name\":\"pen\",\"code\":3,\"price\":2}"
    );
    let pen = runtime.run("pen").unwrap();
    assert_eq!(
        runtime.serialize_json(&pen).unwrap(),
        "{\"code\":3.0,\"id\":\"pen\",\"name\":\"pen\",\"price\":2.0}"
    );
}

#[test]
fn circular_structures_raise_type_error_while_repeated_objects_render_again() {
    let setup = "class Node(n):\n    this.n = n\na = Node(1)\nb = Node(2)\n";
    for (program, line) in [
        ("a.me = a\nf\"{a}\"", 6),
        ("a.peer = b\nb.peer = a\n\"$b\"", 7),
        ("a.list = [1, [a]]\nf\"{[a]}\"", 6),
        ("a.peer = {inner: a}\n\"${ {top: a} }\"", 6),
    ] {
        assert_eq!(
            failure(&format!("{setup}{program}")),
            (
                ErrorKind::Type,
                CIRCULAR.to_string(),
                Some(Position::new(line, 1))
            ),
            "{program}"
        );
    }
    assert_eq!(
        text(&format!("{setup}a.peer = b\nf\"{{[a, b, {{x: b}}]}}\"")),
        "[{\"id\":\"a\",\"n\":1,\"peer\":{\"id\":\"b\",\"n\":2}},{\"id\":\"b\",\"n\":2},{\"x\":{\"id\":\"b\",\"n\":2}}]"
    );
    let mut runtime = Runtime::new();
    runtime
        .run(&format!("{setup}a.next = b\nchain = f\"{{a}}\"\ncount = 1"))
        .unwrap();
    let error = runtime.run("count = 2\nb.next = a").unwrap_err();
    assert_eq!(
        (error.kind(), error.message(), error.position()),
        (
            ErrorKind::Type,
            CIRCULAR.to_string(),
            Some(Position::new(2, 1))
        )
    );
    let state = runtime.run("[count, b.next, chain]").unwrap();
    assert_eq!(
        runtime.serialize_json(&state).unwrap(),
        "[1.0,null,\"{\\\"id\\\":\\\"a\\\",\\\"n\\\":1,\\\"next\\\":{\\\"id\\\":\\\"b\\\",\\\"n\\\":2}}\"]"
    );
}

#[test]
fn lists_and_objects_render_192_levels_deep_and_raise_beyond() {
    let nested = |levels: usize, start: &str, wrap: &str| {
        format!(
            "x = {start}\ni = 1\nwhile i < {levels}:\n    x = {wrap}\n    i = i + 1\nf\"{{x}}\""
        )
    };
    let lists = "[".repeat(192) + &"]".repeat(192);
    assert_eq!(text(&nested(192, "[]", "[x]")), lists);
    let objects = "{\"k\":".repeat(191) + "{}" + &"}".repeat(191);
    assert_eq!(text(&nested(192, "{}", "{k: x}")), objects);
    let filled = "[".repeat(192) + "1" + &"]".repeat(192);
    assert_eq!(text(&nested(192, "[1]", "[x]")), filled);
    for program in [
        nested(193, "[]", "[x]"),
        nested(193, "{}", "{k: x}"),
        nested(97, "[]", "{k: [x]}"),
    ] {
        let (kind, message, _) = failure(&program);
        assert_eq!((kind, message.as_str()), (ErrorKind::Type, TOO_DEEP));
    }
    let mut runtime = Runtime::new();
    runtime.run(&nested(192, "[]", "[x]")).unwrap();
    runtime.run("shown = f\"{x}\".length").unwrap();
    let error = runtime.run("x = [x]").unwrap_err();
    assert_eq!(
        (error.kind(), error.message()),
        (ErrorKind::Type, TOO_DEEP.to_string())
    );
    assert_eq!(read(&mut runtime, "shown"), "384");
}

#[test]
fn a_rendering_reads_and_observes_what_an_object_spread_does() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Box(w):\n    this.w = w\nbox = Box(4)\nbox.tags = [1]\nt = f\"{box}\"\ns = {...box}")
        .unwrap();
    assert_eq!(reads(&runtime, "t"), ["box", "box.id", "box.w", "box.tags"]);
    assert_eq!(reads(&runtime, "t"), reads(&runtime, "s"));
    assert_eq!(observes(&runtime, "t"), ["{...box}"]);
    assert_eq!(observes(&runtime, "t"), observes(&runtime, "s"));
    for (change, expected) in [
        ("box.w = 5", "{\"id\":\"box\",\"w\":5,\"tags\":[1]}"),
        (
            "box.tags.push(2)",
            "{\"id\":\"box\",\"w\":5,\"tags\":[1,2]}",
        ),
        (
            "box.h = 1",
            "{\"id\":\"box\",\"w\":5,\"tags\":[1,2],\"h\":1}",
        ),
        ("delete box.h", "{\"id\":\"box\",\"w\":5,\"tags\":[1,2]}"),
    ] {
        runtime.run(change).unwrap();
        assert_eq!(read(&mut runtime, "t"), expected, "{change}");
    }
    let affected = runtime
        .run("(box.w |> affects).map(step -> step.node)")
        .unwrap();
    assert_eq!(runtime.serialize_json(&affected).unwrap(), "[\"t\",\"s\"]");
}

#[test]
fn renderings_follow_lists_populations_and_conditions() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Box(w):\n    this.w = w\nb = Box(4)\nxs = [1, 2]\nlisted = f\"{xs}\"\nlisting = \"${Box.list()}\"\nif f\"{xs}\" == \"[1,2,3]\":\n    grown = true")
        .unwrap();
    runtime.run("xs.push(3)").unwrap();
    assert_eq!(read(&mut runtime, "listed"), "[1,2,3]");
    assert_eq!(read(&mut runtime, "grown"), "true");
    runtime.run("c = Box(5)").unwrap();
    assert_eq!(
        read(&mut runtime, "listing"),
        "[{\"id\":\"b\",\"w\":4},{\"id\":\"c\",\"w\":5}]"
    );
    runtime.run("c.w = 6").unwrap();
    assert_eq!(
        read(&mut runtime, "listing"),
        "[{\"id\":\"b\",\"w\":4},{\"id\":\"c\",\"w\":6}]"
    );
    runtime.run("Box.remove(b)").unwrap();
    assert_eq!(read(&mut runtime, "listing"), "[{\"id\":\"c\",\"w\":6}]");
}

#[test]
fn a_declaration_leaves_out_the_property_it_assigns_as_a_spread_does() {
    let rules = "class Box(w):\n    this.w = w\n";
    let mut runtime = Runtime::new();
    runtime
        .run(&format!("{rules}$Box.json = f\"{{$Box}}\"\nb = Box(4)"))
        .unwrap();
    assert_eq!(read(&mut runtime, "b.json"), "{\"id\":\"b\",\"w\":4}");
    runtime.run("b.w = 9").unwrap();
    assert_eq!(read(&mut runtime, "b.json"), "{\"id\":\"b\",\"w\":9}");
    let mut top = Runtime::new();
    top.run(&format!("{rules}b = Box(4)\nb.label = \"box $b\"\nb.w = 5"))
        .unwrap();
    assert_eq!(read(&mut top, "b.label"), "box {\"id\":\"b\",\"w\":5}");
    for (pair, line) in [
        ("$Box.a = f\"{$Box}\"\n$Box.b = f\"{$Box}\"\nb = Box(4)", 5),
        ("$Box.a = f\"{$Box}\"\n$Box.b = {...$Box}\nb = Box(4)", 5),
        ("$Box.a = {...$Box}\n$Box.b = {...$Box}\nb = Box(4)", 5),
        (
            "$Box.json = f\"{$Box}\"\nb = Box(4)\nb.label = \"box $b\"",
            5,
        ),
    ] {
        assert_eq!(
            failure(&format!("{rules}{pair}")),
            (
                ErrorKind::Type,
                "Circular Dependency".to_string(),
                Some(Position::new(line, 1))
            ),
            "{pair}"
        );
    }
}

#[test]
fn value_snapshots_freeze_lists_while_instance_references_follow_their_properties() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Box(w):\n    this.w = w\nb = Box(4)\nxs = [1]\nlist = f\"{xs.value}\"\nboxed = f\"{b.value}\"\ncopy = {...b.value}")
        .unwrap();
    runtime.run("xs.push(2)").unwrap();
    assert_eq!(read(&mut runtime, "list"), "[1]");
    runtime.run("b.w = 8").unwrap();
    assert_eq!(read(&mut runtime, "boxed"), "{\"id\":\"b\",\"w\":8}");
    assert_eq!(read(&mut runtime, "copy.w"), "8");
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let source = include_str!("../dataset/nucleoid.synth.178.jsonl").replace("\r\n", "\n");
    let records: Vec<Record> = source
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 14);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-178-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(interpolates(&record.code), "{}", record.id);
        let count = common::assertions::protected_assertions(&parse(&record.code).unwrap()).len();
        assert!(count > 0, "{}", record.id);
        common::check_with_assertions(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        )
        .unwrap_or_else(|reason| panic!("{}: {reason}", record.id));
    }
}

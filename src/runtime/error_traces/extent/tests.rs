use super::*;
use crate::runtime::Runtime;

const LEVELS: usize = 40;
const SHORTEST_FORMS: [&str; 17] = [
    "null",
    "true",
    "7",
    "Date(0)",
    "Room",
    "twice",
    "\"\"",
    "\"\u{e9}\u{2713}\"",
    "[]",
    "[\"\"]",
    "[\"\", \"\"]",
    "[[[]], [7, null]]",
    "{}",
    "{\"\": \"\"}",
    "{a: 7}",
    "{a: [], bc: {\"\": [{}, true]}}",
    "{none: missing({}), a: twice}",
];
const LONGER_FORMS: [&str; 5] = [
    "false",
    "-0.25",
    "Date(1500)",
    "\"\\n\\\"\"",
    "[{a: false}, \"\\t\"]",
];

fn text(character: char, length: usize) -> Value {
    Value::String(character.to_string().repeat(length))
}

fn nested(levels: usize) -> Value {
    (0..levels).fold(Value::Null, |value, _| Value::List(vec![value]))
}

fn world() -> Runtime {
    let mut runtime = Runtime::new();
    runtime
        .run("class Room\ndef twice(n) => n * 2\ndef missing(n) => n.none")
        .unwrap();
    runtime
}

fn item(runtime: &mut Runtime, source: &str) -> Value {
    runtime.run(&format!("item = {source}\nitem")).unwrap()
}

fn json_length(runtime: &Runtime, value: &Value) -> usize {
    runtime.serialize_json(value).unwrap().chars().count()
}

fn counted(runtime: &Runtime, value: &Value) -> usize {
    let mut extent = Extent::reading(&runtime.state);
    extent.pending.push((value, 0));
    while let Some((next, nesting)) = extent.pending.pop() {
        assert!(extent.admits(next, nesting));
    }
    extent.characters
}

#[test]
fn a_text_fits_by_its_characters_not_its_bytes() {
    let longest = MAX_VALUE_LENGTH - "\"\"".len();
    for character in ['a', 'ü', '✓', '🌿'] {
        assert!(may_fit(&text(character, longest)), "{character}");
        for beyond in [longest + 1, 5 * MAX_VALUE_LENGTH] {
            assert!(!may_fit(&text(character, beyond)), "{character}");
        }
    }
}

#[test]
fn the_texts_of_a_value_count_together() {
    let half = MAX_VALUE_LENGTH / 2;
    let rest = half - "[\"\",\"\"]".len();
    let mut runtime = Runtime::new();
    for (more, fitting) in [(0, true), (1, false)] {
        let texts = vec![text('a', half), text('b', rest + more)];
        assert_eq!(may_fit(&Value::List(texts)), fitting);

        let quoted = "a".repeat(MAX_VALUE_LENGTH - "\"\"".len() + more);
        let pattern = runtime.run(&format!("/{quoted}/")).unwrap();
        assert_eq!(may_fit(&pattern), fitting);
        assert_eq!(may_fit(&Value::Class(quoted)), fitting);

        let name = "a".repeat(MAX_VALUE_LENGTH - "{\"\":1.0}".len() + more);
        let object = runtime.run(&format!("o = {{\"{name}\": 1}}\no")).unwrap();
        assert_eq!(fits(&object, &runtime.state), fitting);

        let name = "a".repeat(MAX_VALUE_LENGTH - "{\"\":{}}".len() + more);
        let outer = runtime
            .run(&format!("o = {{\"{name}\": {{}}}}\no"))
            .unwrap();
        assert_eq!(fits(&outer, &runtime.state), fitting);

        let beside = text('a', MAX_VALUE_LENGTH - "[\"\",{}]".len() + more);
        assert_eq!(may_fit(&Value::List(vec![beside, object])), fitting);
    }
}

#[test]
fn a_value_that_is_far_too_long_is_refused_without_being_read() {
    let list = Value::List(vec![Value::Null; MAX_VALUE_LENGTH]);
    let mut extent = Extent::default();
    assert!(!extent.admits(&list, 0));
    assert_eq!(extent.pending.capacity(), 0);

    let least = 2 * MAX_VALUE_LENGTH;
    let long = text('a', MAX_CHARACTER_BYTES * least);
    let mut extent = Extent::default();
    assert!(!extent.admits(&long, 0));
    assert_eq!(extent.characters, "\"\"".len() + least);

    let names = ["a", "b", "c"].map(|name| format!("\"{}\": 1", name.repeat(9_000)));
    let mut runtime = Runtime::new();
    let object = runtime
        .run(&format!("o = {{{}}}\no", names.join(", ")))
        .unwrap();
    let mut extent = Extent::reading(&runtime.state);
    assert!(!extent.admits(&object, 0));
    assert_eq!(extent.pending.len(), 2);
}

#[test]
fn a_list_is_refused_when_its_items_and_what_waits_leave_no_room() {
    for (waiting, items, fitting) in [
        (0, 3_333, true),
        (0, 3_334, false),
        (3_000, 333, true),
        (3_000, 334, false),
    ] {
        let list = Value::List(vec![Value::List(Vec::new()); items]);
        let mut extent = Extent {
            characters: waiting * ",".len(),
            pending: vec![(&Value::Null, 1); waiting],
            ..Extent::default()
        };
        assert_eq!(extent.admits(&list, 1), fitting, "{waiting} {items}");
        let read = if fitting { items } else { 0 };
        assert_eq!(extent.pending.len(), waiting + read, "{waiting} {items}");
    }
}

#[test]
fn what_is_counted_is_never_more_than_the_json() {
    let mut runtime = world();
    for source in SHORTEST_FORMS {
        let value = item(&mut runtime, source);
        let length = json_length(&runtime, &value);
        assert_eq!(counted(&runtime, &value), length, "{source}");
    }
    for source in LONGER_FORMS {
        let value = item(&mut runtime, source);
        let length = json_length(&runtime, &value);
        assert!(counted(&runtime, &value) < length, "{source}");
    }
}

#[test]
fn a_value_that_does_not_fit_is_too_long_as_json() {
    let mut runtime = world();
    let sources = [&SHORTEST_FORMS[..], &LONGER_FORMS[..]].concat();
    let mut left_out = 0;
    for (index, first) in sources.iter().enumerate() {
        for second in &sources[index..] {
            for source in [
                format!("[{first}, {second}]"),
                format!("{{\"\": {first}, ab: {second}}}"),
            ] {
                let value = item(&mut runtime, &source);
                let length = json_length(&runtime, &value) + ",".len();
                let most = (MAX_VALUE_LENGTH - 1) / length;
                for count in [most, most + 1] {
                    let list = Value::List(vec![value.clone(); count]);
                    let json = json_length(&runtime, &list);
                    assert_eq!(json > MAX_VALUE_LENGTH, count > most, "{source} {count}");
                    if !fits(&list, &runtime.state) {
                        left_out += 1;
                        assert!(json > MAX_VALUE_LENGTH, "{source} {count} {json}");
                    }
                }
            }
        }
    }
    assert!(left_out > 0);
}

#[test]
fn lists_and_objects_fit_up_to_the_same_nesting() {
    assert!(may_fit(&nested(MAX_VALUE_NESTING)));
    assert!(!may_fit(&nested(MAX_VALUE_NESTING + 1)));

    let mut runtime = Runtime::new();
    let mut held = runtime.run("d = {}\nd").unwrap();
    for level in 2..=MAX_VALUE_NESTING + 1 {
        assert!(fits(&held, &runtime.state), "{level}");
        held = runtime.run("d = {d: d}\nd").unwrap();
    }
    assert!(!fits(&held, &runtime.state));
    assert!(may_fit(&held));
}

#[test]
fn an_object_fits_when_it_is_held_and_ends() {
    let mut runtime = Runtime::new();
    let circular = runtime.run("c = {n: 1}\nc.self = c\nc").unwrap();
    assert!(!fits(&circular, &runtime.state));

    let removed = runtime.run("class Item\nItem()").unwrap();
    assert!(fits(&removed, &runtime.state));
    runtime.run("Item.clear()").unwrap();
    assert!(!fits(&removed, &runtime.state));
    assert!(!fits(&Value::List(vec![removed]), &runtime.state));
}

#[test]
fn objects_that_share_objects_are_measured_in_bounded_time() {
    let mut runtime = Runtime::new();
    let tree = runtime
        .run(&format!("b = {{}}\nrepeat {LEVELS}: b = {{l: b, r: b}}\nb"))
        .unwrap();
    assert!(!fits(&tree, &runtime.state));
    let list = runtime
        .run(&format!("c = []\nrepeat {LEVELS}: c = {{l: c, r: c}}\nc"))
        .unwrap();
    assert!(!fits(&list, &runtime.state));
}

#[test]
fn properties_without_a_value_show_nothing_but_are_limited() {
    let mut runtime = Runtime::new();
    let object = runtime.run("o = {n: 1}\no").unwrap();
    let Value::Object(id) = &object else {
        panic!("{object}");
    };
    for (properties, fitting) in [
        (MAX_VALUE_PROPERTIES, true),
        (MAX_VALUE_PROPERTIES + 1, false),
    ] {
        let held = runtime.state.object_mut(id).unwrap();
        for number in 1..properties {
            let name = format!("missing {number}");
            held.properties.insert(name, Value::Undefined);
        }
        assert_eq!(held.properties.len(), properties);
        assert_eq!(fits(&object, &runtime.state), fitting, "{properties}");
        assert_eq!(runtime.serialize_json(&object).unwrap(), "{\"n\":1.0}");
    }
}

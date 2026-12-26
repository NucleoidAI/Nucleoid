mod common;

use nucleoid::builtins;
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde_json::json;

#[test]
fn literal_matches_start_at_scalar_offsets_in_both_directions() {
    for (text, needle, first, last) in [
        ("🪁ababa", "aba", 1, 3),
        ("é🪁é🪁é", "é🪁é", 0, 2),
        ("a...b", "..", 1, 2),
        ("aAa", "A", 1, 1),
        ("e\u{301}", "é", -1, -1),
        ("e\u{301}🪁", "", 0, 3),
        ("a\0b\0", "\0", 1, 3),
        ("ab", "abc", -1, -1),
        ("", "x", -1, -1),
        ("", "", 0, 0),
    ] {
        let arguments = [Value::string(needle)];
        for (name, expected) in [("indexOf", first), ("find", first), ("lastIndexOf", last)] {
            assert_eq!(
                builtins::string_method(text, name, &arguments).unwrap(),
                Value::number(expected),
                "{text:?}.{name}({needle:?})"
            );
        }
    }
}

#[test]
fn both_search_directions_follow_changes_in_needle_type() {
    let mut run = common::runner();
    run(r#"text = "🪁42-42"
part = "-"
positions = [text.indexOf(part), text.find(part), text.lastIndexOf(part)]
assert(positions, [3, 3, 3])
part = 42
assert(positions, [1, 1, 4])
part = []
assert(positions, [0, 0, 6])"#);
}

#[test]
fn omission_and_missing_properties_differ_from_the_undefined_keyword() {
    let mut run = common::runner();
    run(r#"probe = {}
text = "null-undefined-null-undefined"
assert(text.lastIndexOf(), 20)
assert(text.lastIndexOf(undefined), 15)
assert(text.lastIndexOf(null), 15)
cut = text.lastIndexOf(probe.part)
assert(cut, 20)
probe.part = null
assert(cut, null)
probe.part = "null"
assert(cut, 15)
delete probe.part
assert(cut, 20)"#);
}

#[test]
fn nonstring_needles_are_text_not_patterns_or_callbacks() {
    let mut run = common::runner();
    run(r#"assert("x-21-2".lastIndexOf(-2), 4)
assert("true/true".lastIndexOf(true), 5)
assert("1,2,1,2".lastIndexOf([1, 2]), 4)
assert("/a*/a".lastIndexOf(/a*/), 0)
assert("[function][function]".lastIndexOf(x -> missing), 10)"#);
}

#[test]
fn receiver_and_arguments_run_once_in_order_even_on_a_miss() {
    let mut run = common::runner();
    assert_eq!(
        run(r#"events = []
def mark(x):
    events.push(x)
    return x
[mark("ababa").lastIndexOf(mark("aba"), mark(0), mark(1)), "".lastIndexOf(mark("z"), mark(2)), events]"#),
        json!([2, -1, ["ababa", "aba", 0, 1, "z", 2]])
    );
    assert_eq!(
        run(r#"box = {text: "ababa", part: "aba"}
[box.text.lastIndexOf(box.part, box.text = "new", box.part = "w"), box.text, box.part]"#),
        json!([2, "new", "w"])
    );
}

#[test]
fn the_first_argument_error_stops_the_call_and_rolls_back_effects() {
    let mut runtime = Runtime::new();
    runtime.run("events = []").unwrap();
    let error = runtime
        .run(
            r#"
"abc".lastIndexOf("z", events.push(1), missing, (1).bad())"#,
        )
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    assert_eq!(error.position(), Some(Position::new(2, 1)));
    assert_eq!(runtime.run("events").unwrap(), Value::List(Vec::new()));
}

#[test]
fn live_search_tracks_even_ignored_arguments_and_recovers_after_rollback() {
    let mut run = common::runner();
    run(r#"text = "ababa"
part = "aba"
extra = 0
start = text.lastIndexOf(part, extra)
assert(start, 2)
assert(why start |> nodes, ["start", "text", "part", "extra"])
extra = null
assert(start, null)
extra = 1
assert(start, 2)
try:
    text = "abc"
    throw start
catch e: seen = e
assert(seen, -1)
assert([text, start], ["ababa", 2])
part = "ba"
assert(start, 3)"#);
}

#[test]
fn live_calls_dispatch_on_the_current_receiver() {
    let mut run = common::runner();
    run(r#"xs = ["aba", "x"]
i = xs.lastIndexOf("aba")
assert(i, 0)
xs = "ababa"
assert(i, 2)
try: xs = 3 catch e: problem = e
assert(problem, TypeError("number.lastIndexOf is not a function"))
assert([xs, i], ["ababa", 2])
xs = ["x", "aba"]
assert(i, 1)"#);
}

#[test]
fn native_calls_no_longer_enter_the_missing_method_fallback() {
    let mut run = common::runner();
    assert_eq!(
        run(r#"events = []
answer = -1
try: answer = "ababa".lastIndexOf("aba", events.push(0))
catch e: answer = 42
[answer, events]"#),
        json!([2, [0]])
    );
}

#[test]
fn user_calls_population_and_list_searches_keep_their_meanings() {
    let mut run = common::runner();
    run(r#"def lastIndexOf(x) => x * 3
class Tag:
    def lastIndexOf(x) => x + 9
a = Tag()
b = Tag()
obj = {lastIndexOf: x -> x + 7}
assert(lastIndexOf(2), 6)
assert(b.lastIndexOf(2), 11)
assert(obj.lastIndexOf(2), 9)
assert(Tag.lastIndexOf(b), 1)
assert([1, "1"].lastIndexOf(1), 0)
assert([[1], [1]].lastIndexOf([1]), 1)"#);
}

#[test]
fn reads_nullish_receivers_and_unsupported_calls_are_unchanged() {
    let (mut run, mut fail) = common::runners();
    run(r#"probe = {}
none = null
assert(typeof none.lastIndexOf(missing), "undefined")
assert(typeof probe.absent.lastIndexOf(missing), "undefined")
assert(typeof "abc".lastIndexOf, "undefined")
assert("abc"["lastIndexOf"], "a")"#);
    for (call, name) in [
        (r#""abc".LastIndexOf("a")"#, "abc.LastIndexOf"),
        (r#""abc".rfind("a")"#, "abc.rfind"),
        (r#"String.lastIndexOf("a")"#, "String.lastIndexOf"),
        ("true.lastIndexOf(1)", "boolean.lastIndexOf"),
    ] {
        let message = format!("TypeError: {name} is not a function");
        assert_eq!(fail(call), message.as_str(), "{call}");
    }
}

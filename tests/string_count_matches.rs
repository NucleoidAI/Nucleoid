mod common;

use nucleoid::builtins;
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde_json::json;

fn texts(letters: &[&str], longest: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut shorter = all.clone();
    for _ in 0..longest {
        shorter = shorter
            .iter()
            .flat_map(|text| letters.iter().map(move |letter| format!("{text}{letter}")))
            .collect();
        all.extend(shorter.iter().cloned());
    }
    all
}

#[test]
fn literal_matches_are_counted_once_without_overlap() {
    for (text, needle, expected) in [
        ("aaaaa", "aa", 2),
        ("aaaaa", "aaa", 1),
        ("ababa", "aba", 1),
        ("abaaba", "aba", 2),
        ("é🪁é🪁é", "é🪁é", 1),
        ("a...b", ".", 3),
        ("a...b", "..", 1),
        ("[name] [name]", "[name]", 2),
        ("aAa", "A", 1),
        ("e\u{301}", "é", 0),
        ("a\0b\0", "\0", 2),
        ("ab", "abc", 0),
        ("", "x", 0),
    ] {
        assert_eq!(
            builtins::string_method(text, "countMatches", &[Value::string(needle)]).unwrap(),
            Value::number(expected),
            "{text:?}.countMatches({needle:?})"
        );
    }
}

#[test]
fn an_empty_needle_matches_at_every_scalar_boundary() {
    for (text, expected) in [
        ("", 1),
        ("a", 2),
        ("🪁é", 3),
        ("e\u{301}🪁", 4),
        ("👩\u{200d}👧", 4),
    ] {
        assert_eq!(
            builtins::string_method(text, "countMatches", &[Value::string("")]).unwrap(),
            Value::number(expected),
            "{text:?}"
        );
    }
}

#[test]
fn the_count_is_the_number_of_replacements_that_replace_all_makes() {
    let letters = ["a", "é", "🪁"];
    let needles = texts(&letters, 3);
    let mut compared = 0;
    for text in texts(&letters, 6) {
        for needle in &needles {
            let count =
                builtins::string_method(&text, "countMatches", &[Value::string(needle)]).unwrap();
            let replaced = builtins::string_method(
                &text,
                "replaceAll",
                &[Value::string(needle), Value::string("|")],
            )
            .unwrap();
            let marks = replaced.to_string().matches('|').count();
            assert_eq!(count, Value::number(marks as f64), "{text:?} {needle:?}");
            compared += 1;
        }
    }
    assert_eq!(compared, 43_720);
}

#[test]
fn a_live_count_follows_the_text_and_the_kind_of_the_needle() {
    let mut run = common::runner();
    run(r#"text = "🪁42-424"
part = "-"
hits = text.countMatches(part)
assert(hits, 1)
part = 42
assert(hits, 2)
part = [4]
assert(hits, 3)
part = []
assert(hits, 8)
text = "4"
assert(hits, 2)"#);
}

#[test]
fn omission_and_missing_properties_differ_from_the_undefined_keyword() {
    let mut run = common::runner();
    run(r#"probe = {}
text = "null-undefined-null-undefined-null"
assert(text.countMatches(), 2)
assert(text.countMatches(undefined), 3)
assert(text.countMatches(null), 3)
hits = text.countMatches(probe.part)
assert(hits, 2)
probe.part = null
assert(hits, null)
probe.part = "null"
assert(hits, 3)
delete probe.part
assert(hits, 2)"#);
}

#[test]
fn nonstring_needles_are_text_not_patterns_or_callbacks() {
    let mut run = common::runner();
    run(r#"assert("x-21-2".countMatches(-2), 2)
assert("true/true".countMatches(true), 2)
assert("1,2,1,2".countMatches([1, 2]), 2)
assert("/a*/aaa".countMatches(/a*/), 1)
assert("[function][function]".countMatches(x -> missing), 2)"#);
}

#[test]
fn receiver_and_arguments_run_once_in_order_even_on_a_miss() {
    let mut run = common::runner();
    assert_eq!(
        run(r#"events = []
def mark(x):
    events.push(x)
    return x
[mark("abab").countMatches(mark("ab"), mark(0), mark(1)), "".countMatches(mark("z"), mark(2)), events]"#),
        json!([2, 0, ["abab", "ab", 0, 1, "z", 2]])
    );
    assert_eq!(
        run(r#"box = {text: "ababa", part: "a"}
[box.text.countMatches(box.part, box.text = "new", box.part = "w"), box.text, box.part]"#),
        json!([3, "new", "w"])
    );
}

#[test]
fn the_first_argument_error_stops_the_call_and_rolls_back_effects() {
    let mut runtime = Runtime::new();
    runtime.run("events = []\ndef stop(x): throw x").unwrap();
    let error = runtime
        .run(
            r#"
"abc".countMatches("z", events.push(1), missing, (1).bad())"#,
        )
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    assert_eq!(error.position(), Some(Position::new(2, 1)));
    let error = runtime
        .run(r#""abc".countMatches("z", events.push(1), stop(events.length), missing)"#)
        .unwrap_err();
    assert_eq!(error.thrown_value(), Some(&Value::number(1)));
    assert_eq!(runtime.run("events").unwrap(), Value::List(Vec::new()));
}

#[test]
fn a_live_count_tracks_ignored_arguments_and_recovers_after_rollback() {
    let mut run = common::runner();
    run(r#"text = "ababa"
part = "ab"
extra = 0
hits = text.countMatches(part, extra)
assert(hits, 2)
assert(why hits |> nodes, ["hits", "text", "part", "extra"])
extra = null
assert(hits, null)
extra = 1
assert(hits, 2)
try:
    text = "abc"
    throw hits
catch e: seen = e
assert(seen, 1)
assert([text, hits], ["ababa", 2])
text = "abababa"
assert(hits, 3)
part = "a"
assert(hits, 4)"#);
}

#[test]
fn a_live_count_drops_the_inputs_it_no_longer_reads() {
    let mut run = common::runner();
    run(r#"text = "a-b-ab"
dash = "-"
pair = "ab"
split = true
hits = text.countMatches(split ? dash : pair)
assert(hits, 2)
assert(why hits |> nodes, ["hits", "text", "split", "dash"])
split = false
assert(hits, 1)
assert(why hits |> nodes, ["hits", "text", "split", "pair"])
pair = "b"
assert(hits, 2)"#);
}

#[test]
fn a_failed_update_restores_the_inputs_of_a_live_count() {
    let mut run = common::runner();
    run(r#"text = "a-b-ab-"
dash = "-"
pair = "ab"
split = true
hits = text.countMatches(split ? dash : pair)
assert(hits, 3)
try:
    split = false
    throw hits
catch e: seen = e
assert(seen, 1)
assert(hits, 3)
assert(why hits |> nodes, ["hits", "text", "split", "dash"])
dash = "a"
assert(hits, 2)"#);
}

#[test]
fn a_class_rule_refuses_a_text_with_too_many_matches() {
    let mut run = common::runner();
    run(r#"class Post(body):
    this.body = body
$Post.links = $Post.body.countMatches("http://")
if $Post.links > 2: throw "too many links"
first = Post("see http://a.io")
try: first.body = "http://a http://b http://c" catch e: refused = e
assert(refused, "too many links")
assert([first.body, first.links], ["see http://a.io", 1])
second = Post("http://b http://c")
assert([first.links, second.links], [1, 2])"#);
}

#[test]
fn live_calls_dispatch_on_the_current_receiver() {
    let mut run = common::runner();
    run(r#"class Shelf:
    def countMatches(part) => part.length * 10
source = Shelf()
hits = source.countMatches("ab")
assert(hits, 20)
source = "ab-ab"
assert(hits, 2)
try: source = 3 catch e: problem = e
assert(problem, TypeError("number.countMatches is not a function"))
assert([source, hits], ["ab-ab", 2])"#);
}

#[test]
fn a_program_that_caught_the_missing_method_now_gets_the_count() {
    let mut run = common::runner();
    assert_eq!(
        run(r#"events = []
try: "aaaaa".countMatches("aa", events.push(0))
catch: events.push(1)
events"#),
        json!([0])
    );
    assert_eq!(
        run(r#"answer = -1
try: answer = "aaaaa".countMatches("aa")
catch e: answer = 42
answer"#),
        json!(2)
    );
}

#[test]
fn user_calls_and_list_and_population_counts_keep_their_meanings() {
    let mut run = common::runner();
    run(r#"def countMatches(x) => x * 3
class Tag:
    def countMatches(x) => x + 9
a = Tag()
b = Tag()
obj = {countMatches: x -> x + 7}
assert(countMatches(2), 6)
assert(b.countMatches(2), 11)
assert(obj.countMatches(2), 9)
assert(Tag.count(tag -> tag != a), 1)
assert(["a", "b", "a"].count(x -> x == "a"), 2)"#);
}

#[test]
fn reads_nullish_receivers_and_unsupported_calls_are_unchanged() {
    let (mut run, mut fail) = common::runners();
    run(r#"probe = {}
none = null
assert(typeof none.countMatches(missing), "undefined")
assert(typeof probe.absent.countMatches(missing), "undefined")
assert(typeof "abc".countMatches, "undefined")
assert("abc"["countMatches"], "a")"#);
    for (call, name) in [
        (r#"String.countMatches("a")"#, "String.countMatches"),
        ("true.countMatches(1)", "boolean.countMatches"),
    ] {
        let message = format!("TypeError: {name} is not a function");
        assert_eq!(fail(call), message.as_str(), "{call}");
    }
    assert_eq!(
        fail("String.countMatches(missing)"),
        "ReferenceError: missing is not defined"
    );
}

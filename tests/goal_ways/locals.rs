use nucleoid::Runtime;
use serde_json::json;

use super::{built, follow, run};

#[derive(Debug, Clone, Copy)]
struct Local {
    name: &'static str,
    given: [&'static str; 2],
}

const NUMBER: Local = Local {
    name: "n",
    given: ["n = 9", "n = 1"],
};
const OBJECT: Local = Local {
    name: "p",
    given: ["p = P(9)", "p = P(1)"],
};
const FUNCTION: Local = Local {
    name: "h",
    given: ["h = k -> true", "h = k -> false"],
};
const RECEIVER: Local = Local {
    name: "this",
    given: ["m.k = 9", "m.k = 1"],
};

const STEPS: &[&str] = &[
    "n = 9",
    "n = 1",
    "v = 9",
    "v = 1",
    "p = P(9)",
    "h = k -> true",
    "m.k = 9",
    "limit = 1",
    "limit = 2",
    "limit = 7",
    "limit = 12",
    "open = true",
];

const FORMS: &[&str] = &[
    "n > limit",
    "limit < n",
    "n > 3 or open",
    "open or n > 3",
    "limit < 9 and n > limit",
    "limit > 9 or n > 5",
    "n > limit ? true : false",
    "limit > 9 ? true : n > 5",
    "all k in [1, 2]: n > limit",
    "all k in [1, 2]: limit <= k or n > 5",
    "n in [limit, 7]",
    "[n, limit].includes(7)",
    "[n, limit][0] > limit",
    "cells[n] > limit",
    "over(n) > limit",
    "limit > 9 or over(n) > 5",
    "limit > 9 or \"{{n}}\" == \"7\"",
    "not (limit >= n)",
    "(lost ?? n) > limit",
];

const FACTS: &str = "limit = 3
open = false
shut = true
idle = false
lost = null
cells = [1, 2, 3, 4]
def over(k): return k
class Flag(this.up)
f = Flag(false)";

const READ_LATER: &str = "open = false
big = open and n > 3";

const CAUGHT: &str = "limit = 3
open = false
def far():
    try: return limit > 5 or v > limit
    catch e: return false";

fn holders(statement: &str) -> [(String, &'static str); 5] {
    let suite = |target: &str, depth: usize| {
        let break_line = format!("\n{}", "    ".repeat(depth));
        let lines = statement.replace("TARGET", target);
        format!("{break_line}{}", lines.replace('\n', &break_line))
    };
    let (this, that) = (suite("this.up", 1), suite("f.up", 1));
    let deep = suite("this.up", 2);
    [
        (format!("class A(n):{this}\na = A(2)"), "a.up"),
        (format!("def act(n):{that}\nact(2)"), "f.up"),
        (
            format!("class M(this.up):\n    def act(n):{deep}\nm = M(false)\nm.act(2)"),
            "m.up",
        ),
        (format!("for n in [2]:{that}"), "f.up"),
        (format!("try: throw 2\ncatch n:{that}"), "f.up"),
    ]
}

pub(super) fn holds(runtime: &Runtime, text: &str) -> bool {
    runtime
        .clone()
        .run(&format!("judged = {text}\njudged"))
        .is_ok_and(|value| value.truthy())
}

pub(super) fn listed(runtime: &Runtime, goal: &str) -> Vec<Vec<String>> {
    let ways = run(&mut runtime.clone(), &format!("({goal}) |> ways"));
    serde_json::from_value(ways).unwrap()
}

pub(super) fn names(text: &str, name: &str) -> bool {
    let is_word = |beside: Option<char>| beside.is_some_and(char::is_alphanumeric);
    text.match_indices(name).any(|(at, _)| {
        let (before, after) = (&text[..at], &text[at + name.len()..]);
        !is_word(before.chars().next_back()) && !is_word(after.chars().next())
    })
}

fn may_move(way: &[String], step: &str) -> bool {
    let (fact, _) = step.split_once(" = ").unwrap();
    way.iter()
        .any(|condition| condition.contains('(') || names(condition, fact))
}

fn check_promise(model: &str, start: &Runtime, ways: &[Vec<String>], goal: &str) {
    let stated = format!("{} = 5", goal.split(' ').next().unwrap());
    let steps: Vec<&str> = STEPS.iter().copied().chain([stated.as_str()]).collect();
    assert!(!ways.is_empty(), "{goal} has no way\n{model}");
    for way in ways {
        let moves = || steps.iter().filter(|step| may_move(way, step));
        for (first, second) in moves().flat_map(|first| moves().map(move |second| (first, second)))
        {
            let mut after = start.clone();
            for step in [first, second] {
                let is_met =
                    after.run(step).is_ok() && way.iter().all(|condition| holds(&after, condition));
                assert!(
                    !is_met || holds(&after, goal),
                    "{goal}: {way:?} after {first} and {second}\n{model}"
                );
            }
        }
    }
}

fn check_given(model: &str, goal: &str, local: Local) -> Vec<Vec<String>> {
    let before = built(model);
    let ways = listed(&before, goal);
    check_promise(model, &before, &ways, goal);
    for given in local.given {
        let mut start = before.clone();
        if start.run(given).is_ok() {
            check_promise(model, &start, &ways, goal);
        }
    }
    ways
}

fn check_local(model: &str, goal: &str, local: Local) {
    for condition in check_given(model, goal, local).iter().flatten() {
        assert!(
            !names(condition, local.name),
            "{goal}: {condition}\n{model}"
        );
    }
}

fn check_forms(statement: &str) {
    for form in FORMS {
        for (holder, goal) in holders(&statement.replace("FORM", form)) {
            for before in ["", "n = 9\n"] {
                check_local(&format!("{before}{FACTS}\n{holder}"), goal, NUMBER);
            }
        }
    }
}

fn check_followed(model: &str, goal: &str, steps: &[&str]) {
    let query = format!("({goal}) |> ways");
    let mut runtime = built(&format!("{model}\nneeds = {query}"));
    for step in steps {
        if runtime.run(step).is_ok() {
            let fresh = run(&mut runtime.clone(), &query);
            let stored = run(&mut runtime, "needs");
            assert_eq!(stored, fresh, "{goal} after {step}\n{model}");
            check_promise(model, &runtime, &listed(&runtime, goal), goal);
        }
    }
}

#[test]
fn a_rule_that_used_a_local_name_keeps_the_promise() {
    check_forms("TARGET = FORM");
}

#[test]
fn an_if_that_used_a_local_name_keeps_the_promise() {
    check_forms("TARGET = false\nif (FORM): TARGET = true");
    check_forms("TARGET = false\nif shut:\n    if (FORM): TARGET = true");
}

#[test]
fn an_assigned_value_that_used_a_local_name_keeps_the_promise() {
    check_forms("TARGET = false\nif shut: TARGET = FORM");
    check_forms("if idle: TARGET = false\nelse: TARGET = FORM");
}

#[test]
fn a_local_object_or_function_keeps_the_promise() {
    for (local, form, value) in [
        (OBJECT, "p.k > limit", "P(2)"),
        (OBJECT, "limit > 9 or p.k > 5", "P(2)"),
        (FUNCTION, "limit > 9 or h(limit)", "k -> k > 5"),
        (FUNCTION, "limit > 9 or [1, 2].some(h)", "k -> k > 5"),
    ] {
        let name = local.name;
        let model =
            format!("{FACTS}\nclass P(this.k)\nclass A({name}): this.up = {form}\na = A({value})");
        check_local(&model, "a.up", local);
    }
}

#[test]
fn a_receiver_that_a_rule_used_keeps_the_promise() {
    for statement in [
        "q = open or this.k > 5",
        "q = open or over(this.k) > 5",
        "q = over(this.k) > 5 or open",
        "if this.k > 5: q = true",
        "if shut: q = over(this.k) > 5",
    ] {
        let model = format!(
            "{FACTS}\nq = false\nclass M(this.k):\n    def act():\n        {statement}\nm = M(2)\nm.act()"
        );
        check_local(&model, "q", RECEIVER);
    }
}

#[test]
fn a_local_name_that_was_not_read_yet_keeps_the_promise() {
    for statement in [
        "TARGET = open and n > limit",
        "TARGET = false\nif open and n > limit: TARGET = true",
        "TARGET = false\nif open: TARGET = n > limit",
    ] {
        for (holder, goal) in holders(statement) {
            check_given(&format!("{FACTS}\n{holder}"), goal, NUMBER);
        }
    }
}

#[test]
fn what_only_a_local_name_would_define_keeps_the_promise() {
    for condition in ["n > limit", "limit < 9 and n > limit"] {
        let model = format!("{FACTS}\ndef act(n):\n    if {condition}: q = 5\nact(2)");
        if built(&model).run("q > 1 |> ways").is_ok() {
            check_local(&model, "q > 1", NUMBER);
        }
    }
}

#[test]
fn a_stored_query_over_a_local_name_answers_as_a_fresh_one() {
    let steps = [
        "open = null",
        "n = 9",
        "limit = 1",
        "a.up = n > limit",
        "n = 1",
        "limit = 7",
        "a.up = limit > 2",
        "open = true",
        "limit = 2",
    ];
    for form in ["n > limit", "limit > 9 or n > 5", "n > 3 or open"] {
        let model = format!("{FACTS}\nclass A(n): this.up = {form}\na = A(2)");
        check_followed(&model, "a.up and open", &steps);
    }
}

#[test]
fn a_lookup_that_a_function_catches_keeps_the_promise() {
    let steps = [
        "open = true",
        "v = 1",
        "v = 9",
        "limit = 12",
        "limit = 2",
        "delete v",
    ];
    for (statement, goal) in [
        ("x = far()", "x"),
        ("x = far() and limit > 2", "x"),
        ("x = far() or limit > 9", "x"),
        ("x = false\nif far(): x = true", "x"),
        ("x = false\nif limit > 2: x = far()", "x"),
        ("far()", "far() and limit > 1"),
    ] {
        check_followed(&format!("{CAUGHT}\n{statement}"), goal, &steps);
    }
}

#[test]
fn a_name_that_a_constructor_or_function_assigns_is_a_variable() {
    let steps = [("t = 9", json!([[]])), ("limit = 9", json!([["t>limit"]]))];
    follow(
        &format!(
            "{FACTS}\nbase = 2\nclass A(n):\n    t = base + 1\n    this.up = t > limit\na = A(2)"
        ),
        "a.up",
        &steps,
    );
    follow(
        &format!("{FACTS}\nbase = 2\ndef act(n):\n    t = base + 1\n    f.up = t > limit\nact(2)"),
        "f.up",
        &steps,
    );
}

#[test]
fn a_name_that_was_deleted_is_a_missing_condition() {
    let model = "v = 1\nw = 1\nx = v > 3 or w > 3\ny = false\nif v > 3: y = true";
    let missing = json!([["v>3"], ["w>3"]]);
    follow(
        model,
        "x",
        &[
            ("delete v", missing.clone()),
            ("delete w", missing),
            ("w = 9", json!([[]])),
        ],
    );
    follow(
        model,
        "y",
        &[("delete v", json!([["v>3"]])), ("v = 9", json!([[]]))],
    );
}

#[test]
fn a_name_that_was_not_read_yet_is_defined_first() {
    let later = json!([["open", "n>3"]]);
    for assigned in [
        READ_LATER.to_owned(),
        "open = false\nbig = false\nif open and n > 3: big = true".to_owned(),
        "open = false\nbig = false\nif open:\n    if n > 3: big = true".to_owned(),
        "open = false\nbig = false\nif open: big = n > 3".to_owned(),
        "open = false\nclass A(k): this.up = open and n > 3\na = A(2)\nbig = a.up".to_owned(),
    ] {
        follow(
            &assigned,
            "big",
            &[
                ("open = null", later.clone()),
                ("n = 9", json!([["open"]])),
                ("open = true", json!([[]])),
            ],
        );
    }
}

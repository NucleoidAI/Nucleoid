use std::num::NonZeroU64;

use nucleoid::ErrorKind;
use serde_json::{Value as Json, json};

use super::{built, check_each, run};

const SEARCHING: &str = "x = 0
def least():
    solve step in [1, 9]: step > x
    return step
high = least() > 3";

const MAKING: &str = "class Step(n):
    this.n = n
    if x > 3: this.n = 9
x = 0
high = Step(1).n > 3";

const QUERIED: &str = "x = 0
def bump(n):
    x = n
    return true
needs = x > 3 |> ways";

fn within(model: &str, steps: u64, source: &str) -> Json {
    let mut runtime = built(model);
    runtime.set_step_limit(NonZeroU64::new(steps));
    run(&mut runtime, source)
}

#[test]
fn a_goal_that_assigns_what_wakes_it_ends() {
    let asked = [
        "high |> ways",
        "needs = high |> ways\nneeds",
        "needs = high |> ways\nhigh |> ways",
        "needs = high |> ways\nmore = high |> ways\nmore",
        "needs = x > 5 |> ways\nhigh |> ways",
    ];
    let changed = [
        "needs = high |> ways\nx = 7\nneeds",
        "needs = high |> ways\nx = 7\nhigh |> ways",
        "needs = high |> ways\nmore = high |> ways\nx = 7\nmore",
    ];
    let making = asked.map(|source| (MAKING, source));
    let searching = asked.into_iter().chain(changed);
    for (model, source) in searching.map(|source| (SEARCHING, source)).chain(making) {
        let answer = within(model, 5_000, source);
        assert_eq!(answer, json!([["high"]]), "{source}\n{model}");
    }
    let kept = within(
        SEARCHING,
        5_000,
        "needs = high |> ways\nx = 7\n[needs, high, step]",
    );
    assert_eq!(kept, json!([[["high"]], false, 1.0]));
}

#[test]
fn a_statement_does_not_start_itself_while_a_query_reads_it() {
    let model = |price: &str, start: &str, condition: &str| {
        format!(
            "price = {price}
def offer(v):
    solve bid in [v]: true
    return bid
start = {start}
if {condition}: sold = true"
        )
    };
    let absent = model("null", "offer(price)", "offer(price == 5)");
    let shared = model("3", "offer(price)", "offer(price + 1) > 5");
    let alone = model("3", "price", "offer(price + 1) > 5");
    for (model, goal, expected) in [
        (&absent, "start and not sold", json!([["start", "!sold"]])),
        (&shared, "start and sold", json!([["start", "sold"]])),
        (&alone, "sold", json!([["offer(price+1)>5"]])),
        (
            &alone,
            "start and sold",
            json!([["price", "offer(price+1)>5"]]),
        ),
    ] {
        let source = format!("{goal} |> ways");
        assert_eq!(within(model, 5_000, &source), expected, "{goal}\n{model}");
    }
}

#[test]
fn queries_that_wake_each_other_end() {
    let chain: Vec<String> = (1..6)
        .map(|index| format!("q{index} = mark(q{}.length) > 0 |> ways", index - 1))
        .collect();
    let model = format!(
        "x = 0
last = 0
def mark(n):
    last = n + x
    return last
q0 = mark(1) > 5 |> ways
{}",
        chain.join("\n")
    );
    for (source, expected) in [
        ("q0", json!([["mark(1)>5"]])),
        ("q5", json!([[]])),
        ("x = 7\nq0", json!([[]])),
        ("x = 7\nq5", json!([[]])),
        ("last = 7\nq5", json!([[]])),
        ("x = 7\nlast", json!(0.0)),
    ] {
        assert_eq!(within(&model, 20_000, source), expected, "{source}");
    }
}

#[test]
fn a_goal_is_not_judged_by_the_kept_answer_of_a_query() {
    check_each(&[
        (
            QUERIED,
            "bump(5) and needs[0].length == 0",
            json!([["bump(5)&&needs[0].length==0"]]),
        ),
        (
            QUERIED,
            "bump(5) and needs[0].length == 1",
            json!([["bump(5)&&needs[0].length==1"]]),
        ),
        (QUERIED, "bump(5)", json!([[]])),
        (
            &format!("{QUERIED}\nopen = needs[0].length == 1"),
            "bump(5) and open",
            json!([["bump(5)&&open"]]),
        ),
        (
            "class Test(this.n)
x = 5
def probe(n):
    test = Test(n)
    x = 0
    return test.missing[0].length > 0
every Test.missing = .n > x |> ways",
            "probe(1)",
            json!([["probe(1)"]]),
        ),
        (
            "class Test(this.n)
x = 5
def probe(n):
    test = Test(n)
    x = 0
    return test.open
every Test.missing = .n > x |> ways
every Test.open = .missing[0].length > 0",
            "probe(1)",
            json!([["probe(1)"]]),
        ),
        (
            "x = 0
asked = 0
if x > 3: asked = (x > 9 |> ways).length
def bump(n):
    x = n
    return true",
            "bump(5) and (asked ?? 7) == 7",
            json!([["bump(5)&&(asked??7)==7"]]),
        ),
        (
            "x = 0
y = 0
ready = x > 3
needs = ready |> ways
urgent = needs.length > 0 and y > 3",
            "urgent",
            json!([["y>3"]]),
        ),
        (
            "x = 0
y = 0
ready = x > 3
urgent = (ready |> ways).length > 0 and y > 3",
            "urgent",
            json!([["urgent"]]),
        ),
    ]);
    let mut runtime = built(QUERIED);
    let ready = "ready = bump(5) and needs[0].length == 0\nready";
    assert_eq!(run(&mut runtime, ready), json!(true));
    assert_eq!(run(&mut runtime, "needs"), json!([[]]));
}

#[test]
fn a_goal_that_does_not_settle_fails_as_its_declaration_does() {
    let marked = "go = 0
x = 0
y = 0
if go > 2 and y >= 0: x := y + 1
if go > 2 and x > 0: y := x + 1
def mark(n):
    go = n
    return go";
    let mut runtime = built(marked);
    for source in ["c = mark(3) > 1", "mark(3) > 1 |> ways"] {
        let error = runtime.run(source).unwrap_err();
        assert_eq!(error.message(), "Propagation did not settle", "{source}");
        assert_eq!(run(&mut runtime, "[go, x, y]"), json!([0.0, 0.0, 0.0]));
    }
}

#[test]
fn a_part_that_never_settles_is_tried_once_at_full_length() {
    let model = "seen = 0
other = 0
ready = false
def mark(n):
    seen = n
    return n > 3
if seen > 3: other = seen + 1
if other > 4: seen = other";
    let goal = "(ready??[[5].map(mark)[0]].map(mark)[0])";
    let mut runtime = built(model);
    let error = runtime.run("mark(5)").unwrap_err();
    assert_eq!(error.message(), "Propagation did not settle");
    let answer = within(model, 250_000, &format!("{goal} |> ways"));
    assert_eq!(answer, json!([[goal]]));
}

#[test]
fn queries_ask_queries_up_to_a_limit() {
    let asking = |depth: usize| {
        let mut lines = vec!["x = 0\ndef a1(): return (x > 1 |> ways).length".to_owned()];
        lines.extend((2..=depth).map(|level| {
            format!(
                "def a{level}(): return (a{}() > 5 |> ways).length",
                level - 1
            )
        }));
        lines.join("\n")
    };
    assert_eq!(
        within(&asking(3), 5_000, "a3() > 5 |> ways"),
        json!([["a3()>5"]])
    );
    assert_eq!(within(&asking(4), 5_000, "a4()"), json!(1.0));
    for (model, goal) in [
        (asking(4), "a4() > 5"),
        (
            "def again(): return (again() |> ways).length > 0".to_owned(),
            "again()",
        ),
    ] {
        let mut runtime = built(&model);
        runtime.set_step_limit(NonZeroU64::new(5_000));
        let error = runtime.run(&format!("{goal} |> ways")).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{goal}");
        assert_eq!(
            error.message(),
            "ways asks at most 4 queries inside each other",
            "{goal}"
        );
    }
}

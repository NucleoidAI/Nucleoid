use serde_json::json;

use super::{built, check, check_each, follow, run, ways};

const QUIET: &[&str] = &[
    "def next():
    t := x + 1
    return t",
    "def next(): return x.value + 1",
    "def next():
    together:
        t = x + 1
    return t",
    "def next():
    t = suppose:
        x + 1
    return t",
    "def next():
    solve t in [x + 1]: true
    return t",
    "def next():
    try: throw \"none\"
    catch err: return x.value + 1",
    "class Meter(this.start):
    def read():
        t := x + 1
        return t
meter = Meter(1)
def next(): return meter.read()",
    "tools = { next: n => x.value + n }
def next(): return tools.next(1)",
];

const MADE: &[&str] = &[
    "class Step(n):
    this.n = x + n
def next(): return Step(1).n",
    "class Inner(n):
    this.n = x + n
class Outer(n):
    this.n = Inner(n).n
def next(): return Outer(1).n",
];

#[test]
fn a_held_condition_rests_on_what_its_functions_read_silently() {
    for quiet in QUIET.iter().chain(MADE) {
        check(
            &format!("x = 0\n{quiet}"),
            &[
                ("x > 3 and next() < 3", json!([["x>3", "next()<3"]])),
                ("next() > 3", json!([["next()>3"]])),
                ("next() > 0", json!([[]])),
            ],
        );
    }
    let read = "class Cup(this.size)
cup = Cup(1)
rows = { p: 1 }
x = 0
def count():
    n := Cup.length
    return n
def first():
    n := { ...rows }.p
    return n
def at():
    n := [7, 8, 9][x]
    return n";
    check(
        read,
        &[
            (
                "rows.p > 3 and first() < 3",
                json!([["rows.p>3", "first()<3"]]),
            ),
            ("x > 1 and at() < 8", json!([["x>1", "at()<8"]])),
            ("count() > 1", json!([["count()>1"]])),
        ],
    );
    for changing in [
        "def next():
    t := null
    t ??:= x + 1
    return t",
        "class Step(n):
    this.n = n
    if x > 3: this.n = 9
def next(): return Step(1).n",
    ] {
        check(
            &format!("x = 0\n{changing}\ng = next() > 3"),
            &[
                ("x > 3 and next() < 3", json!([["x>3&&next()<3"]])),
                ("next() > 3", json!([["next()>3"]])),
                ("g", json!([["g"]])),
            ],
        );
    }
}

#[test]
fn a_rule_that_does_not_run_again_is_a_fact() {
    let rules = [
        "g = next() > 3",
        "g = false\nif next() > 3: g = true",
        "g = false\nif y == 0: g = next() > 3",
    ];
    for quiet in QUIET.iter().chain(MADE) {
        let model = format!("x = 0\ny = 0\n{quiet}");
        for rule in rules {
            let model = format!("{model}\n{rule}");
            assert_eq!(ways(&model, "g"), json!([["g"]]), "{model}");
        }
        for rule in [
            "$Cup.full = next() > $Cup.size",
            "if next() > $Cup.size: $Cup.full = true",
        ] {
            let model = format!("{model}\nclass Cup(this.size)\ncup = Cup(1)\n{rule}");
            assert_eq!(ways(&model, "cup.full"), json!([["cup.full"]]), "{model}");
        }
    }
    for quiet in QUIET {
        for rule in rules {
            let model = format!("x = 0\ny = 0\n{quiet}\n{rule}");
            let later = run(&mut built(&model), "x = 7\ng");
            assert_eq!(later, json!(false), "{model}");
        }
    }
    check_each(&[
        (
            "x = 0\ny = 0\ndef next(): return y > 0 ? x.value + 1 : 9\ng = next() > 3",
            "g and y > 0",
            json!([["g", "y>0"]]),
        ),
        (
            "class Cup(this.size)
cup = Cup(1)
def count():
    n := Cup.length
    return n
g = count() > 1",
            "g",
            json!([["g"]]),
        ),
        (
            "x = 0
def next():
    theorem known: x >= 0
    return x + 1
g = next() > 3",
            "g",
            json!([["g"]]),
        ),
        (
            "x = 0\ndef next(): return x + 1\ng = next() > 3",
            "g",
            json!([["next()>3"]]),
        ),
        (
            "x = 0
def next():
    t = x + 1
    return t
g = next() > 3",
            "g",
            json!([["next()>3"]]),
        ),
        (
            "class Bolt(this.stock)
class Check(n):
    this.low = n < 5
def low(n): return Check(n).low
if low($Bolt.stock): $Bolt.order = true
bolt = Bolt(9)",
            "bolt.order",
            json!([["low(bolt.stock)"]]),
        ),
    ]);
}

#[test]
fn a_constructor_reads_silently_as_a_whole() {
    let model = "class Step(this.k):
    this.n = x + this.k
x = 0
def next(): return Step(1).n
high = next() > 3";
    check(
        model,
        &[
            ("high", json!([["high"]])),
            ("next() > 3", json!([["next()>3"]])),
        ],
    );
    assert_eq!(run(&mut built(model), "x = 7\nhigh"), json!(true));
}

#[test]
fn a_stored_query_follows_what_is_read_silently() {
    for quiet in QUIET.iter().chain(MADE) {
        let model = format!("x = 0\n{quiet}");
        follow(
            &model,
            "next() > 3",
            &[
                ("", json!([["next()>3"]])),
                ("x = 7", json!([[]])),
                ("x = 1", json!([["next()>3"]])),
            ],
        );
        follow(
            &model,
            "x > 3 and next() < 3",
            &[
                ("", json!([["x>3", "next()<3"]])),
                ("x = 7", json!([["x>3", "next()<3"]])),
            ],
        );
    }
    follow(
        "class Cup(this.size)
cup = Cup(1)
def count():
    n := Cup.length
    return n",
        "count() > 1",
        &[
            ("", json!([["count()>1"]])),
            ("other = Cup(2)", json!([[]])),
            ("delete other.size\ndelete other", json!([["count()>1"]])),
        ],
    );
    follow(
        "rows = { p: 1 }
def first():
    n := { ...rows }.p
    return n",
        "first() > 3",
        &[
            ("", json!([["first()>3"]])),
            ("rows.p = 7", json!([[]])),
            ("rows = { p: 2 }", json!([["first()>3"]])),
        ],
    );
}

#[test]
fn a_stored_query_follows_the_statements_that_its_goal_starts() {
    follow(
        "x = 2
seen = 0
limit = 1
def mark(v):
    seen = v
    return v > 1",
        "mark(x)",
        &[
            ("", json!([[]])),
            ("if seen > 1 and seen > limit: noted = true", json!([[]])),
            ("limit = null", json!([["mark(x)"]])),
            ("limit = 1", json!([[]])),
            (
                "known = null\nif seen > 1 and known: noted = false",
                json!([["mark(x)"]]),
            ),
            ("known = false", json!([[]])),
        ],
    );
}

#[test]
fn a_stored_query_follows_the_facts_that_decide_what_its_goal_starts() {
    follow(
        "stock = 0
level = 0
orders = 0
def fill(n):
    level = n
    return n
filled = fill(stock)
if level == 1: orders = 1
def deliver(n):
    stock = n
    return orders > 0",
        "deliver(1)",
        &[
            ("", json!([[]])),
            ("level = 1\norders = 0", json!([["deliver(1)"]])),
            ("level = 0", json!([[]])),
        ],
    );
}

#[test]
fn a_stored_query_follows_the_statements_that_a_supposed_change_starts() {
    let model = "p = 3
x = 0
class Cup(this.size)
cup = Cup(1)
def trial(v):
    suppose:
        x = 1
        return v";
    let alone = json!([["trial(p>5)"]]);
    let both = json!([["trial(p>5)", "x<3"]]);
    for reader in [
        "z = x",
        "$Cup.size = x",
        "if x > 3: z = 1",
        "every Cup.full = .size > x",
    ] {
        follow(
            model,
            "trial(p > 5) and x < 3",
            &[("", alone.clone()), (reader, both.clone())],
        );
    }
    follow(
        &format!("{model}\nz = x"),
        "trial(p > 5) and x < 3",
        &[
            ("", both.clone()),
            ("z = 5", alone.clone()),
            ("z = x + p", both),
            ("delete z", alone),
        ],
    );
}

#[test]
fn a_goal_that_supposes_a_change_and_reads_a_kept_answer_is_one_condition() {
    let model = |fact: &str, read: &str| {
        format!(
            "x = 0
z = 0
plan = x > 3 |> ways
open = plan[0].length == 1
def trial(v):
    suppose:
        {fact} = v
        return {read}"
        )
    };
    for read in ["plan[0].length == 1", "open"] {
        let supposing = model("x", read);
        assert_eq!(run(&mut built(&supposing), "trial(5)"), json!(false));
        check(
            &supposing,
            &[
                ("trial(5)", json!([["trial(5)"]])),
                (
                    "[2, 5].filter(trial).length == 2",
                    json!([["[2,5].filter(trial).length==2"]]),
                ),
            ],
        );
        follow(
            &supposing,
            "trial(5)",
            &[
                ("", json!([["trial(5)"]])),
                ("x = 7", json!([["trial(5)"]])),
            ],
        );
        let beside = model("z", read);
        assert_eq!(run(&mut built(&beside), "trial(5)"), json!(true));
        check(
            &beside,
            &[
                ("trial(5)", json!([[]])),
                ("[2, 5].filter(trial).length == 2", json!([[]])),
            ],
        );
    }
    let acting = "u = true
s = true
plan = []
if plan[0].length == 1: s = true
def trial(v):
    suppose:
        s = v
        return s";
    for asked in ["trial(u)", "trial(u) and u"] {
        let mut runtime = built(acting);
        let stored = run(&mut runtime, &format!("plan = ({asked}) |> ways\nplan"));
        let fresh = run(&mut runtime, &format!("({asked}) |> ways"));
        assert_eq!(stored, fresh, "{asked}");
    }
}

#[test]
fn a_snapshot_that_the_goal_itself_takes_stays_as_it_is() {
    for (source, expected) in [
        ("needs = x.value > 3 |> ways\nx = 7\nneeds", json!([])),
        (
            "g = x.value > 3\nneeds = g |> ways\nx = 7\n[g, needs]",
            json!([false, [["g"]]]),
        ),
        ("g = x.value > 3 or y > 3\ng |> ways", json!([["y>3"]])),
    ] {
        assert_eq!(
            run(&mut built("x = 0\ny = 0"), source),
            expected,
            "{source}"
        );
    }
    let held = "x = 0\nh = { v: 1 }\nh.v = x + 1";
    assert_eq!(
        ways(held, "x > 3 and h.value.v > 3"),
        json!([["x>3", "h.value.v>3"]])
    );
    let stored = "needs = x > 3 and h.value.v > 3 |> ways\nx = 2\nneeds";
    assert_eq!(run(&mut built(held), stored), json!([["x>3", "h.v>3"]]));
}

#[test]
fn no_condition_names_an_object_that_the_question_makes() {
    let model = |read: &str| {
        format!(
            "class Door(this.open, this.level)
class Probe(n):
    this.low = {read}
def low(): return Probe(1).low
hall = Door(false, 3)
depth = 3"
        )
    };
    let question = "low() == true and hall.open";
    for read in ["hall.level in [9, 0]", "depth < n", "depth < 1 ? n : null"] {
        assert_eq!(
            ways(&model(read), question),
            json!([["low()==true", "hall.open"]]),
            "{read}"
        );
    }
    follow(
        &format!(
            "{}
if $Door.open:
    if (low() ?? 3 <= $Door.level): $Door.shut = false
    else: $Door.shut = true
else: $Door.shut = true",
            model("hall.level in [9, 0]")
        ),
        "not hall.shut",
        &[
            ("", json!([["!hall.shut"]])),
            ("hall.level = 9", json!([["!hall.shut"]])),
        ],
    );
}

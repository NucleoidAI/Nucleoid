use std::collections::BTreeSet;

use nucleoid::graph::{NodeKey, ShapeKey};
use nucleoid::{ErrorKind, Runtime};
use serde_json::json;

use super::{ALARM, LOAN, ORDERS, PEOPLE, built, follow, run};

fn check_reads(runtime: &Runtime, observer: &str, expected: &[&str]) {
    let node = runtime
        .graph
        .retrieve(&NodeKey::variable(observer))
        .unwrap();
    let reads: BTreeSet<&str> = node.dependencies.iter().map(NodeKey::as_str).collect();
    assert_eq!(reads, expected.iter().copied().collect(), "{observer}");
}

fn shapes(runtime: &Runtime, observer: &str) -> BTreeSet<String> {
    let key = NodeKey::variable(observer);
    let observed = runtime.graph.shape_dependencies(&key);
    observed.map(ToString::to_string).collect()
}

#[test]
fn a_stored_query_follows_its_facts() {
    follow(
        LOAN,
        "loan.approved",
        &[
            (
                "",
                json!([["loan.income>5000", "!loan.defaulted"], ["loan.guarantor"]]),
            ),
            (
                "loan.income = 6000",
                json!([["!loan.defaulted"], ["loan.guarantor"]]),
            ),
            ("loan.defaulted = false", json!([[]])),
            (
                "loan.income = null",
                json!([
                    ["loan.income>5000"],
                    ["loan.income!=null", "loan.guarantor"]
                ]),
            ),
            ("loan.guarantor = true\nloan.income = 1", json!([[]])),
        ],
    );
    follow(
        &format!("door = false\nwindow = false\n{ALARM}"),
        "alarm == \"window\"",
        &[
            ("", json!([["window"]])),
            ("door = true", json!([["!door", "window"]])),
            ("window = true", json!([["!door"]])),
            ("door = false", json!([[]])),
        ],
    );
    follow(
        ORDERS,
        "o.gold",
        &[
            ("", json!([["c.vip"]])),
            ("o.customer = d", json!([["d.vip"]])),
            ("d.vip = true", json!([[]])),
            ("o.customer = c", json!([["c.vip"]])),
            ("o.customer = null", json!([["o.customer.vip"]])),
        ],
    );
}

#[test]
fn a_stored_query_follows_the_rules() {
    follow(
        LOAN,
        "loan.approved",
        &[
            ("every Loan.eligible = .income > 3000", json!([[]])),
            (
                "every Loan.eligible = .income > 9000",
                json!([["loan.income>9000"], ["loan.guarantor"]]),
            ),
            (
                "if any Loan.income > 100000: $Loan.guarantor = true",
                json!([["loan.income>9000"]]),
            ),
            (
                "loan.eligible = false",
                json!([["loan.eligible"], ["loan.income>100000"]]),
            ),
        ],
    );
    follow(
        "cold = 20\nheater = false",
        "heater",
        &[
            ("", json!([["heater"]])),
            ("if cold < 10: heater = true", json!([["cold<10"]])),
            (
                "limit = 10\nif cold < limit: heater = true",
                json!([["cold<10"], ["cold<limit"]]),
            ),
            ("if cold < 10: other = true", json!([["cold<limit"]])),
            ("cold = 5", json!([[]])),
        ],
    );
    follow(
        "class Lamp(this.on)
class Room(this.lamp, this.wish)
one = Lamp(false)
two = Lamp(false)
room = Room(one, false)",
        "two.on",
        &[
            ("", json!([["two.on"]])),
            ("if $Room.wish: $Room.lamp.on = true", json!([["two.on"]])),
            ("room.lamp = two", json!([["room.wish"]])),
            (
                "attic = Room(two, false)",
                json!([["room.wish"], ["attic.wish"]]),
            ),
            ("room.lamp = one", json!([["attic.wish"]])),
            (
                "delete attic.lamp\ndelete attic.wish\ndelete attic",
                json!([["two.on"]]),
            ),
        ],
    );
    follow(
        "a = 3\ndef high(v): return v > limit\nlimit = 5\nok = high(a)",
        "ok",
        &[
            ("", json!([["ok"]])),
            ("def high(v): return v > 1", json!([[]])),
            ("def high(v): return v > 7", json!([["ok"]])),
        ],
    );
}

#[test]
fn members_and_facts_that_come_and_go_change_the_answer() {
    follow(
        PEOPLE,
        "any p in Person: p.entry",
        &[
            ("", json!([["ann.member"], ["bob.age>=18"]])),
            (
                "cat = Person(9, false)",
                json!([
                    ["ann.member"],
                    ["bob.age>=18"],
                    ["cat.age>=18", "cat.member"]
                ]),
            ),
            (
                "delete ann.age\ndelete ann.member\ndelete ann.entry\ndelete ann",
                json!([["bob.age>=18"], ["cat.age>=18", "cat.member"]]),
            ),
            ("dan = Person(30, true)", json!([[]])),
        ],
    );
    follow(
        "class Item(this.ok)\na = Item(false)\nb = Item(false)\nbag = [a]",
        "any i in bag: i.ok",
        &[
            ("", json!([["a.ok"]])),
            ("bag = [b, a]", json!([["b.ok"], ["a.ok"]])),
            ("a.ok = true", json!([[]])),
            ("bag = []", json!([["(any i in bag:i.ok)"]])),
        ],
    );
    follow(
        LOAN,
        "loan.approved",
        &[
            (
                "delete loan.guarantor",
                json!([["loan.income>5000", "!loan.defaulted"], ["loan.guarantor"]]),
            ),
            (
                "delete loan.defaulted",
                json!([["loan.income>5000"], ["loan.guarantor"]]),
            ),
        ],
    );
}

#[test]
fn only_what_the_answer_rests_on_is_observed() {
    let mut runtime = built(&format!("{LOAN}\nother = Loan(1, false, false)\nspare = 3"));
    runtime.run("needs = loan.approved |> ways").unwrap();
    let facts = [
        "loan",
        "loan.approved",
        "loan.eligible",
        "loan.guarantor",
        "loan.income",
        "loan.defaulted",
    ];
    check_reads(&runtime, "needs", &facts);
    let rules = facts.iter().map(|key| format!("rules({key})"));
    let expected = rules.chain(["ways()".to_owned()]);
    assert_eq!(shapes(&runtime, "needs"), expected.collect());
    assert!(
        !runtime
            .graph
            .shape_dependencies(&NodeKey::variable("needs"))
            .any(|shape| matches!(shape, ShapeKey::Model))
    );
    runtime
        .run("loan.income = 6000\nloan.defaulted = false")
        .unwrap();
    check_reads(&runtime, "needs", &["loan", "loan.approved"]);
    let short = "a = true\nb = false\nneeds = a or b |> ways";
    let mut held = built(short);
    check_reads(&held, "needs", &["a"]);
    held.run("a = false").unwrap();
    check_reads(&held, "needs", &["a", "b"]);
}

#[test]
fn a_failed_change_leaves_the_stored_answer_and_its_observations() {
    let mut runtime = built(&format!("{LOAN}\nneeds = loan.approved |> ways"));
    let answer = json!([["loan.income>5000", "!loan.defaulted"], ["loan.guarantor"]]);
    let before = (
        run(&mut runtime, "needs"),
        shapes(&runtime, "needs"),
        format!("{:?}", runtime.graph.retrieve(&NodeKey::variable("needs"))),
    );
    assert_eq!(before.0, answer);
    let failed = "try:
    loan.income = 9000
    loan.defaulted = false
    if any Loan.income > 100: $Loan.guarantor = false
    throw needs
catch err: during = err
during";
    assert_eq!(run(&mut runtime, failed), json!([[]]));
    let after = (
        run(&mut runtime, "needs"),
        shapes(&runtime, "needs"),
        format!("{:?}", runtime.graph.retrieve(&NodeKey::variable("needs"))),
    );
    assert_eq!(after, before);
    assert_eq!(
        run(&mut runtime, "loan.income = 9000\nneeds"),
        json!([["!loan.defaulted"], ["loan.guarantor"]])
    );
}

#[test]
fn a_name_that_shadows_the_stage_later_rolls_the_refresh_back() {
    let mut runtime = built("a = false\nneeds = a |> ways\nways = 1");
    let error = runtime.run("a = true").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "ways is not an operation");
    assert_eq!(run(&mut runtime, "[a, needs]"), json!([false, [["a"]]]));
    assert_eq!(
        run(&mut runtime, "delete ways\na = true\nneeds"),
        json!([[]])
    );
}

#[test]
fn a_query_works_inside_rules_worlds_searches_and_callbacks() {
    let mut runtime = built(&format!("{LOAN}\nevery Loan.missing = .approved |> ways"));
    let answer = json!([["loan.income>5000", "!loan.defaulted"], ["loan.guarantor"]]);
    assert_eq!(run(&mut runtime, "loan.missing"), answer);
    assert_eq!(
        run(
            &mut runtime,
            "small = Loan(6000, true, false)\nsmall.missing"
        ),
        json!([["!small.defaulted"], ["small.guarantor"]])
    );
    assert_eq!(
        run(&mut runtime, "loan.guarantor = true\nloan.missing"),
        json!([[]])
    );
    assert_eq!(
        run(
            &mut runtime,
            "loan.guarantor = false\nsuppose:\n    loan.income = 9000\n    loan.missing"
        ),
        json!([["!loan.defaulted"], ["loan.guarantor"]])
    );
    assert_eq!(run(&mut runtime, "loan.missing"), answer);
    let mut search = built("a = false\nb = false");
    for (source, expected) in [
        (
            "solve x in [1, 2, 3]: (a or x > 1 |> ways).length == 1",
            json!(2.0),
        ),
        (
            "maximize x in [1, 2, 3]: (a and x > 2 |> ways)[0].length",
            json!(1.0),
        ),
        (
            "[1, 2].map(n => a or b |> ways)",
            json!([[["a"], ["b"]], [["a"], ["b"]]]),
        ),
        ("def f(): return a |> ways\nf()", json!([["a"]])),
        ("same = (a |> ways)[0][0]\nsame", json!("a")),
        ("a = true\nsame", json!(null)),
    ] {
        assert_eq!(run(&mut search, source), expected, "{source}");
    }
}

#[test]
fn a_word_is_judged_again_once_it_names_a_value() {
    follow(
        "flag = true\nmode is FAST if flag else SLOW",
        "mode == \"go\"",
        &[
            ("", json!([])),
            ("SLOW = \"go\"", json!([["!flag"]])),
            ("FAST = \"wait\"", json!([["FAST==\"go\""], ["!flag"]])),
            ("FAST = \"go\"", json!([[]])),
        ],
    );
}

#[test]
fn a_deleted_name_stays_readable_for_the_rules_that_read_it() {
    follow(
        "a = false\nd = a",
        "d",
        &[("delete a", json!([["a"]])), ("a = true", json!([[]]))],
    );
    follow(
        "b = true\nx = 4\ny = 4\nd = b and (y == 4 or x < 1)",
        "d",
        &[
            ("delete b", json!([["b"]])),
            ("delete x", json!([["b"]])),
            ("y = 5", json!([["b", "y==4"], ["b", "x<1"]])),
            ("x = 0", json!([["b"]])),
            ("b = true", json!([[]])),
        ],
    );
    follow(
        "b = true\nc = false\nd = false\nif b and c: d = true",
        "d",
        &[
            ("delete b", json!([["b", "c"]])),
            ("delete c", json!([["b", "c"]])),
            ("c = true", json!([["b"]])),
            ("b = true", json!([[]])),
        ],
    );
}

#[test]
fn a_stored_query_follows_what_its_goal_hands_on() {
    let model = "x = 0
total = 0
limit = 3
def fill(v):
    total = v
    return v";
    let goal = |second: &str| format!("x > 3 and {second} and [5].map(step)[0] > 3");
    let whole = |second: &str| json!([[format!("x>3&&{second}&&[5].map(step)[0]>3")]]);
    follow(
        &format!(
            "{model}
def step(v): return v"
        ),
        &goal("limit > 3"),
        &[
            ("", json!([["x>3", "limit>3"]])),
            ("step = fill", whole("limit>3")),
            ("limit = 5", whole("limit>3")),
            ("def step(v): return v", json!([["x>3"]])),
        ],
    );
    for before in [
        "",
        "
step = 3",
    ] {
        follow(
            &format!("{model}{before}"),
            &goal("3 > 4"),
            &[
                ("", json!([])),
                ("step = fill", whole("3>4")),
                ("step = 3", json!([])),
            ],
        );
    }
}

#[test]
fn a_variable_that_takes_or_loses_a_function_changes_who_can_assign() {
    let alone = || json!([["flag"]]);
    let both = || json!([["flag", "total<5"]]);
    for call in ["fill(9)", "[9].map(fill)"] {
        let model = format!(
            "total = 0
flag = false
way = false
def bump(v): total = v
def other(v): return v
fill = 3
if flag: {call}"
        );
        follow(
            &model,
            "flag and total < 5",
            &[
                ("", alone()),
                ("fill = bump", both()),
                ("fill = other", alone()),
                ("fill = v => { total = v }", both()),
                ("fill = 4", alone()),
                ("fill = way ? bump : other", alone()),
                ("way = true", both()),
                ("def bump(v): return v", alone()),
                ("def bump(v): total = v", both()),
                ("way = false", alone()),
                ("fill = bump", both()),
                ("delete fill", alone()),
            ],
        );
    }
    for call in ["test(y != 3)", "[y != 3].map(test)[0]"] {
        let model = format!(
            "a = false
y = 0
seen = true
def late(v):
    seen = false
    return v or a
test = late
bad = {call}"
        );
        let through = || json!([["a", "y>3"], ["a!=null", "y>3", "bad==true"]]);
        let alone = || json!([["a", "y>3"], ["bad==true", "y>3"]]);
        follow(
            &model,
            "(a and y != 1 or bad == true) and y > 3",
            &[
                ("", through()),
                ("def late(v): return v", alone()),
                ("def late(v): return v or a", through()),
            ],
        );
    }
}

#[test]
fn an_undone_change_brings_back_what_the_stored_queries_rest_on() {
    let world = |runtime: &Runtime| format!("{:?}\n{:?}", runtime.state, runtime.graph);
    let mut runtime = built(
        "class Room(this.temp, this.open)
every Room.cold = .temp < 18
lobby = Room(15, false)
Room(12, true)
warm = (none r in Room: r.cold) |> ways",
    );
    let named = json!([["lobby.temp>=18", "Room[1].temp>=18"]]);
    assert_eq!(run(&mut runtime, "warm"), named);
    for (change, expected) in [
        ("lobby.temp = 20", json!([["Room[1].temp>=18"]])),
        ("if lobby.open: Room[1].temp = 30", json!([["lobby.open"]])),
        ("every Room.cold = .temp < 10", json!([[]])),
        ("attic = Room(3, false)", json!([["attic.temp>=10"]])),
        (
            "Room(5, true)",
            json!([["attic.temp>=10", "Room[3].temp>=10"]]),
        ),
        ("delete attic.temp\ndelete attic.open", json!(null)),
        ("cold = warm.length\ndelete cold", json!(null)),
        ("warm = lobby.open |> ways", json!([["lobby.open"]])),
    ] {
        let (_, mut log) = runtime.run_undoable(change).unwrap();
        let after = world(&runtime);
        if !expected.is_null() {
            assert_eq!(run(&mut runtime.clone(), "warm"), expected, "{change}");
        }
        let mut plain = runtime.clone();
        log.clone().rollback(&mut plain.state, &mut plain.graph);
        let mut redo = log.rollback_undoable(&mut runtime.state, &mut runtime.graph);
        assert_eq!(world(&runtime), world(&plain), "{change}");
        redo.rollback(&mut runtime.state, &mut runtime.graph);
        assert_eq!(world(&runtime), after, "{change}");
    }
}

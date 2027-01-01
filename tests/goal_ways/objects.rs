use serde_json::json;

use super::binders::asked;
use super::{built, check, check_each, follow, run};

const HOUSES: &str = "class House(this.size, this.owner)
House(1, null)
first := House[0]
again := first
n = 1";

const PEOPLE: &str = "class Person(this.age, this.boss)
ann = Person(50, null)
ann.boss = Person(60, null)
chief := ann.boss";

const LOW: &str = "n = 1
m = 1
changed = false
def low(v): return v + 1";

#[test]
fn an_object_goes_by_a_name_that_the_way_leaves_alone() {
    let grown = format!("{HOUSES}\ngrown = false\nif grown: House(5, null)");
    let sold = format!("{HOUSES}\nsold = false\nif sold: delete spare");
    for (model, goal, expected) in [
        (
            &grown,
            "House.length + n > 4 and x.size > 3",
            json!([["House.length+n>4", "House[0].size>3"]]),
        ),
        (
            &sold,
            "House.length + n > 4 and x.size > 3",
            json!([["House.length+n>4", "first.size>3"]]),
        ),
        (
            &sold,
            "House.length + n > 4 and first != null and x.size > 3",
            json!([["House.length+n>4", "first!=null", "again.size>3"]]),
        ),
        (
            &sold,
            "House.length + n > 4 and first.owner and x.size > 3",
            json!([["House.length+n>4", "first.owner", "again.size>3"]]),
        ),
    ] {
        assert_eq!(asked(model, ("x", "first"), goal), expected, "{goal}");
    }
    let mut runtime = built(&format!(
        "{sold}
def asked(x): return (House.length + n > 4 and x.size > 3) |> ways
needs = asked(House[0])"
    ));
    for (step, name) in [("n = 1", "first"), ("first := null", "again")] {
        assert_eq!(
            run(&mut runtime, &format!("{step}\nneeds")),
            json!([["House.length+n>4", format!("{name}.size>3")]]),
            "{step}"
        );
    }
}

#[test]
fn a_place_names_an_object_only_while_it_holds_it() {
    let given = format!("{PEOPLE}\nbob = Person(70, null)\nann.boss := bob");
    let gone = format!("{PEOPLE}\ndelete ann.boss");
    check_each(&[
        (PEOPLE, "chief.age > 90", json!([["ann.boss.age>90"]])),
        (&given, "chief.age > 90", json!([["Person[1].age>90"]])),
        (&gone, "chief.age > 90", json!([["Person[1].age>90"]])),
        (
            PEOPLE,
            "all p in Person: p.team.boss",
            json!([["ann.team.boss", "Person[1].team.boss"]]),
        ),
    ]);
    follow(
        "class Order\na = Order()\nb = Order()\nchosen = null",
        "any o in Order: o == chosen",
        &[
            ("chosen = 1", json!([["chosen==a"], ["chosen==b"]])),
            ("b = 1", json!([["chosen==a"], ["chosen==Order[1]"]])),
        ],
    );
}

#[test]
fn a_plain_object_goes_by_the_first_place_that_leads_to_it() {
    check_each(&[
        (
            "x = { p: 1 }\nteam := [x, x]",
            "team[1].p > 3",
            json!([["team[0].p>3"]]),
        ),
        (
            "x = { p: 1 }\ny = { p: 2 }\nteam := [x, y]",
            "(none t in team: t.p > 3) and y.p > 5",
            json!([["(none t in team:t.p>3)", "y.p>5"]]),
        ),
        (
            "x = {}\nalias := x\nbox = { alias }",
            "box.open and x.p",
            json!([["box.open", "x.p"]]),
        ),
    ]);
    assert_eq!(
        asked(
            "data = { \"a b\": { p: 1 } }",
            ("k", "data[\"a b\"]"),
            "k.p > 3"
        ),
        json!([["data[\"a b\"].p>3"]])
    );
}

#[test]
fn an_object_that_only_a_parameter_holds_goes_by_the_parameter() {
    let facts = "n = 1\nhost = null";
    for (signature, goal, expected) in [
        (("guest", "{}"), "host == guest", json!([["host==guest"]])),
        (
            ("guest", "{}"),
            "[host][0] == guest or n > 8",
            json!([["[host][0]==guest"], ["[host][0]!=guest", "n>8"]]),
        ),
        (
            ("guests", "[{}]"),
            "guests[0] == host",
            json!([["guests[0]==host"]]),
        ),
        (
            ("guests", "[{}]"),
            "guests.length - n",
            json!([["guests.length-n"]]),
        ),
        (
            ("row, rows", "[{}], [[{ p: 1 }], [{ p: 5 }]]"),
            "any row in rows: row.includes(n)",
            json!([
                ["[rows[0][0]].includes(n)"],
                ["[rows[0][0]].includes(n)!=null", "[rows[1][0]].includes(n)"]
            ]),
        ),
    ] {
        assert_eq!(asked(facts, signature, goal), expected, "{goal}");
    }
    let twice = "n = 1
def size(o): return o.p
def asked(k, l): return (size(l) > n) |> ways
def outer(r): return asked(r, r)";
    assert_eq!(
        run(&mut built(twice), "outer({ p: 1 })"),
        json!([["size(k)>n"]])
    );
}

#[test]
fn a_function_goes_by_its_name_only_while_it_keeps_it() {
    let both = "low(n) > 3 and f(m) > 3";
    let some = "any f in list: f(n) > 5";
    let may_change = format!("{LOW}\nif changed:\n    def low(v): return 9");
    let kept = format!("{LOW}\nlist := [low]");
    let changed = format!("{kept}\ndef low(v): return v + 2");
    for (model, signature, goal, expected) in [
        (LOW, ("f", "low"), both, json!([["low(n)>3", "low(m)>3"]])),
        (&may_change, ("f", "low"), both, json!([])),
        (&kept, ("list", "list"), some, json!([["low(n)>5"]])),
        (&changed, ("list", "list"), some, json!([])),
    ] {
        assert_eq!(asked(model, signature, goal), expected, "{goal}\n{model}");
    }
}

#[test]
fn an_object_without_a_name_gives_no_condition() {
    let mut desk = built("desk = { height: 1 }\nneeds = (desk.value.height > 3) |> ways");
    for (step, expected) in [
        ("desk.height = 2", json!([["desk.height>3"]])),
        ("desk = 0", json!([])),
    ] {
        assert_eq!(
            run(&mut desk, &format!("{step}\nneeds")),
            expected,
            "{step}"
        );
    }
    check(
        "class Order
order = Order()
shelf = {}
open = false
if any item in shelf.items(): item: $Order.ready = open",
        &[("order.ready", json!([["order.ready"]]))],
    );
}

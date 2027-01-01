use serde_json::json;

use super::{built, check, check_each, follow, run};

const SHOP: &str = "paid = false
stock = 10
when paid: stock -= 1";

const ROOMS: &str = "class Room(this.temp, this.fan)
attic = Room(20, false)
cellar = Room(12, false)
when $Room.temp > 30: .fan = true";

#[test]
fn a_way_that_starts_an_event_rule_asks_for_what_its_suite_changes() {
    check(
        SHOP,
        &[
            ("paid", json!([["paid"]])),
            ("paid and stock == 10", json!([["paid", "stock==10"]])),
            ("stock == 10", json!([[]])),
        ],
    );
    let mut runtime = built(SHOP);
    let met = run(
        &mut runtime,
        "paid = true\nafter := stock\nstock = 10\n[after, paid and stock == 10]",
    );
    assert_eq!(met, json!([9.0, true]));
    check(
        "temp = 20
alarm = false
hot = temp > 30
when hot: alarm = true",
        &[("temp > 40 and not alarm", json!([["temp>40", "!alarm"]]))],
    );
}

#[test]
fn an_event_rule_is_known_but_not_worked_through() {
    check_each(&[
        (
            "paid = false\nshipped = false\nwhen paid: shipped = true",
            "shipped",
            json!([["shipped"]]),
        ),
        (
            "alarm = false\nlevel = 0\nlog = 0\nwhen alarm: log = level",
            "level > 3 and log == 0",
            json!([["level>3"]]),
        ),
        (
            "alarm = false\nlevel = 0\nlog = 0\nwhen alarm: log = level",
            "alarm and log == 0",
            json!([["alarm", "log==0"]]),
        ),
        (
            "alarm = false\nlevel = 0\nlog = 0\nwhen alarm: log = level",
            "level > 3 or log > 4",
            json!([["level>3"], ["level!=null", "log>4"]]),
        ),
        (
            "alarm = false
level = 0
log = 0
limit = 3
def low(v): return v < limit
when alarm and level < limit: log = 5",
            "low(level) and log == 0 and alarm",
            json!([["low(level)", "log==0", "alarm"]]),
        ),
    ]);
}

#[test]
fn an_event_rule_has_the_last_word_wherever_it_is_stated() {
    let facts = "a = false\nb = false\nx = 0";
    for model in [
        format!("{facts}\nwhen b: x = 5\nif a: x = 1"),
        format!("{facts}\nif a: x = 1\nwhen b: x = 5"),
    ] {
        check(
            &model,
            &[
                ("x == 1", json!([["a"]])),
                ("x == 1 and b", json!([["x==1", "b"]])),
            ],
        );
    }
    check_each(&[(
        "n = 1\nx = 0\nwhen n > 4: x = 5\nx = n > 3 ? 1 : 0",
        "x == 1",
        json!([["x==1"]]),
    )]);
}

#[test]
fn an_event_rule_of_a_class_acts_for_its_own_instance() {
    check(
        ROOMS,
        &[
            (
                "attic.temp > 35 and not attic.fan",
                json!([["attic.temp>35", "!attic.fan"]]),
            ),
            (
                "attic.temp > 35 and not cellar.fan",
                json!([["attic.temp>35"]]),
            ),
        ],
    );
}

#[test]
fn a_stored_query_follows_the_event_rules() {
    follow(
        "paid = false\nstock = 10",
        "paid and stock == 10",
        &[
            ("", json!([["paid"]])),
            ("when paid: stock -= 1", json!([["paid", "stock==10"]])),
            ("when paid: pass", json!([["paid"]])),
            ("when paid: stock -= 2", json!([["paid", "stock==10"]])),
            ("paid = true", json!([["paid", "stock==10"]])),
            ("stock = 10", json!([[]])),
        ],
    );
    follow(
        ROOMS,
        "cellar.temp > 35 and not cellar.fan",
        &[
            ("", json!([["cellar.temp>35", "!cellar.fan"]])),
            (
                "cellar.temp = 40",
                json!([["cellar.temp>35", "!cellar.fan"]]),
            ),
            ("cellar.fan = false", json!([[]])),
        ],
    );
}

#[test]
fn an_event_rule_can_ask_a_query() {
    let doors = "key = false\ncode = 1\nopens = key or code == 7";
    let mut runtime = built(&format!(
        "{doors}\nsingle = false\nwhen (opens |> ways).length == 1: single = true"
    ));
    assert_eq!(run(&mut runtime, "single"), json!(false));
    assert_eq!(run(&mut runtime, "key = true\nsingle"), json!(true));
    let mut runtime = built(&format!(
        "{doors}\nlost = false\nplan = null\nwhen lost: plan = opens |> ways"
    ));
    assert_eq!(run(&mut runtime, "plan"), json!(null));
    assert_eq!(
        run(&mut runtime, "lost = true\nplan"),
        json!([["key"], ["code==7"]])
    );
}

#[test]
fn a_goal_starts_the_event_rules_in_its_own_world_only() {
    let mut runtime = built(&format!(
        "{SHOP}\ndef pay():\n    paid = true\n    return stock"
    ));
    assert_eq!(run(&mut runtime, "(pay() == 9) |> ways"), json!([[]]));
    assert_eq!(run(&mut runtime, "[paid, stock]"), json!([false, 10.0]));
    assert_eq!(
        run(&mut runtime, "[pay() == 9, paid, stock]"),
        json!([true, true, 9.0])
    );
}

#[test]
fn a_goal_is_one_condition_while_an_event_rule_mentions_what_it_assigns() {
    let model = "level = 1
busy = false
last = 0
def seen(n):
    last = n
    return n > 3";
    check_each(&[
        (
            model,
            "seen(level) or busy",
            json!([["seen(level)"], ["busy"]]),
        ),
        (
            &format!("{model}\nwhen busy and last > 9: loud = true"),
            "seen(level) or busy",
            json!([["seen(level)||busy"]]),
        ),
        (
            "class Door(this.open)
key = false
busy = false
alarms = 0
when $Door.open: alarms += 1",
            "Door(key).open or busy",
            json!([["Door(key).open||busy"]]),
        ),
    ]);
}

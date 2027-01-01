use serde_json::json;

use super::check;
use super::computed::check_kept;

const LISTS: &str = "def pick(l, r): return l > 3 ? r : null
def more(v): return v[0] + 1
def head(v): return v[0]
def later(v):
    item = v[0]
    return item + 1
def part([l, r]): return l
def joined([l, r]): return l + r
def many(v): return v.length + 1
xs = [9, 6]
n = 5
m = 9
x = 1";

const PICKED: &str = "def pick(l, r): return l > 3 ? r : null
n = 1
m = [4]
b = false";

const REACHED: &str = "class Room(this.size)
class Desk(this.room)
def reached(v): return v.room.size
def larger(v): return v.size + 1
def sum(v): return v.size + v.size
den = Room(9)
bare = { name: 1 }
desk = Desk(den)
x = 1";

#[test]
fn a_calculation_over_a_missing_item_has_to_be_known_behind_a_rule() {
    for (value, listed, now) in [
        ("xs[0] + 1", "xs[0]+1", "10"),
        ("1 + xs[0]", "1+xs[0]", "10"),
        ("xs[0] * 2 - 1", "xs[0]*2-1", "17"),
        ("xs[0] ** 2", "xs[0]**2", "81"),
        ("\"a\" + xs[0]", "\"a\"+xs[0]", "\"a9\""),
        ("more(xs)", "more(xs)", "10"),
        ("head(xs) + 1", "head(xs)+1", "10"),
        ("part(xs)", "part(xs)", "9"),
        ("joined(xs)", "joined(xs)", "15"),
        ("many(xs)", "many(xs)", "3"),
        ("xs.length * 2", "xs.length*2", "4"),
        ("xs.sum() * 2", "xs.sum()*2", "30"),
    ] {
        let model = format!("{LISTS}\nif x > 3: kept = {value}");
        let goal = format!("kept != {now}");
        check(
            &model,
            &[(
                &goal,
                json!([["x>3", format!("{listed}!=null"), format!("{listed}!={now}")]]),
            )],
        );
        check_kept(
            &model,
            &goal,
            &[
                "x = 6\nxs = []",
                "x = 6\nxs = [null]",
                "x = 6\nxs = [1]",
                "x = 6\nxs = [[][0]]",
                "x = 6\nxs = [9, 7, 1]",
            ],
        );
    }
    let model = format!("{LISTS}\nif x > 3: kept = xs.length + 1");
    check_kept(&model, "kept != 3", &["x = 6\nxs = 5", "x = 6\nxs = [1]"]);
}

#[test]
fn a_calculation_that_has_a_value_needs_no_second_condition() {
    for (value, listed, now) in [
        ("later(xs)", "later(xs)", "10"),
        ("pick(n, m) + 1", "pick(n,m)+1", "10"),
        ("xs.count(k -> k > 1) * 2", "xs.count((k)=>k>1)*2", "4"),
    ] {
        let model = format!("{LISTS}\nif x > 3: kept = {value}");
        let goal = format!("kept != {now}");
        check(
            &model,
            &[(&goal, json!([["x>3", format!("{listed}!={now}")]]))],
        );
        check_kept(
            &model,
            &goal,
            &["x = 6\nxs = []", "x = 6\nxs = [null]", "x = 6\nn = 1"],
        );
    }
}

#[test]
fn a_membership_in_a_missing_list_has_no_answer() {
    let rules = "early = b ? (4 in pick(n, m)) : 200\nfound = 4 in pick(n, m)";
    let model = format!("{PICKED}\n{rules}");
    let known = json!([["b", "pick(n,m)!=null"]]);
    let absent = json!([["b", "(4 not in pick(n,m))"]]);
    let rows = [
        ("b and (4 in pick(n, m)) < 5", known.clone()),
        ("b and (4 in pick(n, m)) <= 0", absent.clone()),
        ("early <= 0", absent.clone()),
        ("early < 5", known),
        ("b and not found", absent.clone()),
        ("b and found == false", absent),
        ("(4 in pick(n, m)) < 5", json!([["pick(n,m)!=null"]])),
    ];
    check(&model, &[("b and not (4 in pick(n, m))", json!([["b"]]))]);
    check(&model, &rows);
    for (goal, _) in rows {
        check_kept(
            &model,
            &format!("({goal})"),
            &[
                "b = true",
                "b = true\nn = 5",
                "b = true\nn = 5\nm = [1]",
                "b = true\nn = null",
                "b = true\nm = [1]",
            ],
        );
    }
}

#[test]
fn a_property_that_a_function_reads_can_be_missing_when_its_object_changes() {
    let changes = [
        "desk.room = bare",
        "x = 6\ndesk.room = bare",
        "x = 6\nden.size = 1",
        "x = 6\nden.size = null",
        "desk.room = bare\nbare.size = 1",
    ];
    for (condition, listed) in [("x > 3", "x>3"), ("desk.room == bare", "desk.room==bare")] {
        let model = format!("{REACHED}\nif {condition}: kept = reached(desk)");
        check(
            &model,
            &[(
                "kept != 9",
                json!([[listed, "reached(desk)!=null", "reached(desk)!=9"]]),
            )],
        );
        check_kept(&model, "kept != 9", &changes);
    }
    let model = format!("{REACHED}\nif desk.room == bare: kept = larger(desk.room)");
    check(
        &model,
        &[(
            "kept != 10",
            json!([[
                "desk.room==bare",
                "larger(desk.room)!=null",
                "larger(desk.room)!=10"
            ]]),
        )],
    );
    check_kept(&model, "kept != 10", &changes);
    check(
        &format!("{REACHED}\nif x > 3: kept = sum(den)"),
        &[("kept != 18", json!([["x>3", "sum(den)!=18"]]))],
    );
}

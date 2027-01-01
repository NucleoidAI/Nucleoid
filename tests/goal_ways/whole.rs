use serde_json::{Value as Json, json};

use super::locals::{holds, listed, names};
use super::readable::is_met;
use super::{built, check, run, ways};

const CHANGES: [&str; 15] = [
    "limit = 3",
    "limit = 6",
    "limit = 300",
    "limit = null",
    "o1.sum = 300",
    "o1.sum = null",
    "o1.paid = true",
    "o1.paid = false",
    "o2.sum = 400",
    "o2.paid = true",
    "o2.paid = false",
    "o3.sum = 4",
    "o3.sum = 500",
    "o3.paid = true",
    "o3.paid = false",
];

const READINGS: [&str; 11] = [
    "n = null",
    "n = 0",
    "n = 2",
    "n = 4",
    "m = null",
    "m = 0",
    "m = 1",
    "m = 2",
    "m = 7",
    "flag = true",
    "flag = false",
];

const CIRCLE: &str = "class Node(this.up, this.ok)
near = 3
if $Node.ok: $Node.good = true
if any m in Node: m.up == near and m.good: $Node.good = true
n1 = Node(1, false)
n2 = Node(2, false)
n3 = Node(1, false)";

fn orders(sums: [&str; 3], paid: bool) -> String {
    let [first, second, third] = sums;
    format!(
        "limit = 100
class Order(this.sum, this.paid)
class Desk(this.limit)
def twice(o): return o.sum * 2
o1 = Order({first}, {paid})
o2 = Order({second}, {paid})
o3 = Order({third}, {paid})
d1 = Desk(100)"
    )
}

fn read(n: usize) -> String {
    format!("def pick(q, r): return q > 3 ? r : null\nm = 9\nn = {n}\nflag = false")
}

fn check_reached(model: &str, rows: &[(&str, Json)]) {
    check_after(model, &CHANGES, rows);
}

pub(super) fn check_after(model: &str, changes: &[&str], rows: &[(&str, Json)]) {
    check(model, rows);
    let start = built(model);
    for (goal, _) in rows {
        let goal = &format!("({goal})");
        let ways = listed(&start, goal);
        for first in changes {
            for second in changes {
                let mut after = start.clone();
                run(&mut after, &format!("{first}\n{second}"));
                let is_reached = holds(&after, goal);
                let mut has_met_way = false;
                for way in &ways {
                    if !way.iter().all(|condition| is_met(&after, condition)) {
                        continue;
                    }
                    has_met_way = true;
                    let is_named = |change: &str| {
                        let fact = change.split(" = ").next().unwrap();
                        way.iter().any(|condition| names(condition, fact))
                    };
                    assert!(
                        is_reached || !is_named(first) || !is_named(second),
                        "{goal}: {way:?} after {first} and {second}\n{model}"
                    );
                }
                assert!(
                    has_met_way || !is_reached,
                    "{goal} after {first} and {second}: {ways:?}\n{model}"
                );
            }
        }
    }
}

#[test]
fn a_member_that_already_gives_what_is_asked_is_one_condition() {
    let model = orders(["5", "7", "200"], true);
    check_reached(
        &model,
        &[
            (
                "none o in Order: o.sum > limit and o.paid",
                json!([
                    [
                        "!(o1.sum>limit&&o1.paid)",
                        "!(o2.sum>limit&&o2.paid)",
                        "o3.sum<=limit"
                    ],
                    ["!o3.paid"]
                ]),
            ),
            (
                "all o in Order: o.sum <= limit or not o.paid",
                json!([
                    [
                        "o1.sum<=limit||!o1.paid",
                        "o2.sum<=limit||!o2.paid",
                        "o3.sum<=limit"
                    ],
                    ["!o3.paid"]
                ]),
            ),
            (
                "none o in Order: twice(o) > limit and o.paid",
                json!([
                    [
                        "!(twice(o1)>limit&&o1.paid)",
                        "!(twice(o2)>limit&&o2.paid)",
                        "twice(o3)<=limit"
                    ],
                    ["!o3.paid"]
                ]),
            ),
            (
                "limit < 50 and none o in Order: o.sum > limit and o.paid",
                json!([
                    [
                        "limit<50",
                        "!(o1.sum>limit&&o1.paid)",
                        "!(o2.sum>limit&&o2.paid)",
                        "o3.sum<=limit"
                    ],
                    [
                        "limit<50",
                        "!(o1.sum>limit&&o1.paid)",
                        "!(o2.sum>limit&&o2.paid)",
                        "!o3.paid"
                    ]
                ]),
            ),
        ],
    );
}

#[test]
fn a_member_that_is_passed_over_only_has_to_be_readable() {
    let mut model = orders(["5", "7", "8"], false);
    model.push_str("\ndef gone(o): return o.sum > 9 ? o.sum : null");
    check_reached(
        &model,
        &[
            (
                "any o in Order: o.sum > limit and o.paid",
                json!([
                    ["o1.sum>limit", "o1.paid"],
                    ["o2.sum>limit", "o2.paid"],
                    ["o3.sum>limit", "o3.paid"]
                ]),
            ),
            (
                "any o in Order: twice(o) > limit and o.paid",
                json!([
                    ["twice(o1)>limit", "o1.paid"],
                    ["twice(o1)!=null", "twice(o2)>limit", "o2.paid"],
                    [
                        "twice(o1)!=null",
                        "twice(o2)!=null",
                        "twice(o3)>limit",
                        "o3.paid"
                    ]
                ]),
            ),
            (
                "any o in Order: gone(o) > limit and o.paid",
                json!([
                    ["gone(o1)>limit", "o1.paid"],
                    [
                        "(gone(o1)>limit&&o1.paid)!=null",
                        "gone(o2)>limit",
                        "o2.paid"
                    ],
                    [
                        "(gone(o1)>limit&&o1.paid)!=null",
                        "(gone(o2)>limit&&o2.paid)!=null",
                        "gone(o3)>limit",
                        "o3.paid"
                    ]
                ]),
            ),
        ],
    );
    let unknown = orders(["null", "null", "null"], false);
    check_reached(
        &unknown,
        &[(
            "any o in Order: o.sum > limit and o.paid",
            json!([
                ["o1.sum>limit", "o1.paid"],
                ["o1.sum!=null", "o2.sum>limit", "o2.paid"],
                ["o1.sum!=null", "o2.sum!=null", "o3.sum>limit", "o3.paid"]
            ]),
        )],
    );
}

#[test]
fn a_member_that_another_condition_makes_readable_is_not_named() {
    let changes = [
        "o1.sum = 5",
        "o1.sum = 20",
        "o1.sum = null",
        "o1.paid = true",
        "o2.sum = 5",
        "o2.sum = 20",
        "o2.paid = false",
        "d1.least = 0",
        "d1.least = null",
        "d2.least = 0",
        "d2.shut = false",
        "d2.shut = null",
    ];
    check_after(
        "class Order(this.sum, this.paid)
class Desk(this.least, this.shut)
o1 = Order(1, false)
o2 = Order(1, true)
d1 = Desk(9, false)
d2 = Desk(1, true)
every Desk.busy = any o in Order: o.sum > $Desk.least and o.paid",
        &changes,
        &[(
            "any d in Desk: d.busy and not d.shut",
            json!([
                ["o1.sum>d1.least", "o1.paid"],
                ["o2.sum>d1.least"],
                ["o1.paid", "o1.sum>d2.least", "!d2.shut"],
                ["o2.sum>d2.least", "!d2.shut"]
            ]),
        )],
    );
}

#[test]
fn a_member_that_still_has_to_change_keeps_its_alternatives() {
    check_reached(
        &orders(["null", "7", "200"], true),
        &[(
            "none o in Order: o.sum > limit and o.paid",
            json!([
                ["o1.sum<=limit", "!(o2.sum>limit&&o2.paid)", "o3.sum<=limit"],
                ["o1.sum<=limit", "!(o2.sum>limit&&o2.paid)", "!o3.paid"],
                [
                    "o1.sum!=null",
                    "!o1.paid",
                    "!(o2.sum>limit&&o2.paid)",
                    "o3.sum<=limit"
                ],
                ["o1.sum!=null", "!o1.paid", "!o3.paid"]
            ]),
        )],
    );
}

#[test]
fn a_member_keeps_the_way_that_turns_on_its_own_condition() {
    check_after(
        &read(1),
        &READINGS,
        &[
            (
                "n > 0 and ((all w in [1]: pick(n, m)) or m < 1)",
                json!([["n>0", "pick(n,m)"], ["n>0", "!pick(n,m)", "m<1"]]),
            ),
            (
                "n > 0 and ((any w in [1, 2]: pick(n, m) > w) or m < 1)",
                json!([["n>0", "pick(n,m)>1"], ["n>0", "pick(n,m)<=1", "m<1"]]),
            ),
            (
                "n > 0 and ((all w in [1, 2]: pick(n, m) > w) or m < 1)",
                json!([
                    ["n>0", "pick(n,m)>2"],
                    ["n>0", "pick(n,m)<=2", "m<1"],
                    ["n>0", "pick(n,m)>1", "m<1"]
                ]),
            ),
            (
                "n > 0 and ((all w in [1]: pick(n, m) > 2 or flag) or m < 1)",
                json!([
                    ["n>0", "pick(n,m)>2"],
                    ["flag"],
                    ["n>0", "pick(n,m)<=2", "m<1"],
                    ["n>0", "(pick(n,m)>2||flag)!=null", "m<1"]
                ]),
            ),
        ],
    );
    check_after(
        &read(5),
        &READINGS,
        &[(
            "n > 0 and ((none w in [1, 2]: pick(n, m) > w) or m < 1)",
            json!([["n>0", "pick(n,m)<=1"], ["n>0", "pick(n,m)>1", "m<1"]]),
        )],
    );
}

#[test]
fn a_method_keeps_the_way_that_turns_on_its_condition_too() {
    let model = "class Desk(this.day, this.rate):
    def fee(sum):
        return this.day > 3 ? sum : null
sum = 9
d1 = Desk(1, 4)
d2 = Desk(1, 2)
if $Desk.day > 0 and ((all w in [1]: d1.fee(sum)) or sum < 1): $Desk.free = true
if $Desk.day > 0 and ((any w in [1, 2]: d1.fee(sum) > w) or sum < 1): $Desk.open = true";
    check(
        model,
        &[
            (
                "d2.free",
                json!([
                    ["d2.day>0", "d1.fee(sum)"],
                    ["d2.day>0", "!d1.fee(sum)", "sum<1"]
                ]),
            ),
            (
                "d2.open",
                json!([
                    ["d2.day>0", "d1.fee(sum)>1"],
                    ["d2.day>0", "d1.fee(sum)<=1", "sum<1"]
                ]),
            ),
        ],
    );
}

#[test]
fn a_member_with_one_alternative_or_without_a_changed_fact_stays_as_it_is() {
    check_reached(
        &orders(["5", "7", "200"], true),
        &[
            (
                "none o in Order: o.sum > limit",
                json!([["o1.sum<=limit", "o2.sum<=limit", "o3.sum<=limit"]]),
            ),
            (
                "none o in Order: o.sum > 100 and o.paid",
                json!([["o3.sum<=100"], ["!o3.paid"]]),
            ),
        ],
    );
    let mut model = orders(["5", "7", "200"], true);
    model.push_str("\no1.paid = false");
    check_reached(
        &model,
        &[(
            "none o in Order: o.sum > limit and o.paid",
            json!([["!(o2.sum>limit&&o2.paid)", "o3.sum<=limit"], ["!o3.paid"]]),
        )],
    );
}

#[test]
fn a_whole_member_is_named_behind_rules_and_statements() {
    let model = orders(["5", "7", "200"], true);
    let whole = json!([
        [
            "!(o1.sum>limit&&o1.paid)",
            "!(o2.sum>limit&&o2.paid)",
            "o3.sum<=limit"
        ],
        ["!o3.paid"]
    ]);
    check_reached(
        &format!("{model}\nclean = none o in Order: o.sum > limit and o.paid"),
        &[("clean", whole.clone())],
    );
    check(
        &format!("{model}\nif none o in Order: o.sum > limit and o.paid: clean = true"),
        &[("clean", whole)],
    );
    check(
        &format!("{model}\nif none o in Order: o.sum > $Desk.limit and o.paid: $Desk.clean = true"),
        &[(
            "d1.clean",
            json!([
                [
                    "!(o1.sum>d1.limit&&o1.paid)",
                    "!(o2.sum>d1.limit&&o2.paid)",
                    "o3.sum<=d1.limit"
                ],
                ["!o3.paid"]
            ]),
        )],
    );
    check_reached(
        &format!("{model}\nevery Order.big = .sum > limit and .paid"),
        &[(
            "none o in Order: o.big",
            json!([["!o1.big", "!o2.big", "o3.sum<=limit"], ["!o3.paid"]]),
        )],
    );
}

#[test]
fn a_member_can_be_a_list_with_members_of_its_own() {
    let model = "class Order(this.sum, this.paid)
class Shop(this.orders)
limit = 100
o1 = Order(5, false)
o2 = Order(7, false)
o3 = Order(8, false)
o4 = Order(200, true)
s1 = Shop([o1, o2])
s2 = Shop([o3, o4])";
    check(
        model,
        &[(
            "all s in Shop: any o in s.orders: o.sum > limit and o.paid",
            json!([
                [
                    "o1.sum>limit",
                    "o1.paid",
                    "(any o in s2.orders:o.sum>limit&&o.paid)"
                ],
                [
                    "(o1.sum>limit&&o1.paid)!=null",
                    "o2.sum>limit",
                    "o2.paid",
                    "(any o in s2.orders:o.sum>limit&&o.paid)"
                ]
            ]),
        )],
    );
}

#[test]
fn a_member_that_rests_on_the_goal_itself_is_worked_through() {
    check(
        CIRCLE,
        &[(
            "n1.good",
            json!([
                ["n1.ok"],
                ["n1.up!=near", "n2.up==near", "n2.ok"],
                ["n1.up!=near", "n2.up!=near", "n3.up==near", "n3.ok"],
                ["n1.up!=near", "n2.ok", "n3.up==near", "n3.ok"]
            ]),
        )],
    );
}

#[test]
fn everyday_populations_give_as_many_ways_as_members() {
    let population = |values: &dyn Fn(usize) -> String| {
        let orders: Vec<String> = (0..40)
            .map(|index| format!("o{index} = Order({})", values(index)))
            .collect();
        format!(
            "limit = 100\nclass Order(this.sum, this.paid)\n{}",
            orders.join("\n")
        )
    };
    let last_is_big = population(&|index| format!("{}, true", if index == 39 { 200 } else { 5 }));
    let small = population(&|_| "5, false".to_owned());
    let unknown = population(&|_| "null, null".to_owned());
    let count = |model: &str, goal: &str| ways(model, goal).as_array().unwrap().len();
    for goal in [
        "none o in Order: o.sum > limit and o.paid",
        "all o in Order: o.sum <= limit or not o.paid",
    ] {
        assert_eq!(count(&last_is_big, goal), 2, "{goal}");
    }
    for model in [&small, &unknown] {
        let goal = "any o in Order: o.sum > limit and o.paid";
        assert_eq!(count(model, goal), 40, "{model}");
    }
}

use serde_json::{Value as Json, json};

use super::whole::check_after;
use super::{check, ways};

const CHANGES: [&str; 13] = [
    "limit = 3",
    "limit = 300",
    "limit = null",
    "o1.sum = 500\no1.paid = true",
    "o1.sum = 5\no1.paid = false",
    "o2.sum = 500\no2.paid = true",
    "o2.sum = 5\no2.paid = false",
    "o3.sum = 500\no3.paid = true",
    "o3.sum = 5\no3.paid = false",
    "o4.sum = 500\no4.paid = true",
    "o4.sum = 5\no4.paid = false",
    "o1.sum = 5\no1.paid = true\no2.sum = 5\no2.paid = false",
    "o3.sum = 5\no3.paid = false\no4.sum = 200\no4.paid = false",
];

const AMOUNTS: [&str; 11] = [
    "limit = 3",
    "limit = 300",
    "limit = null",
    "o1.sum = 500",
    "o1.sum = 5",
    "o2.sum = 500",
    "o2.sum = 5",
    "o3.sum = 500",
    "o3.sum = 5",
    "o4.sum = 500",
    "o4.sum = 5",
];

fn orders(count: usize, sum: &str, paid: &str) -> String {
    let orders: Vec<String> = (1..=count)
        .map(|place| format!("o{place} = Order({sum}, {paid})"))
        .collect();
    format!(
        "limit = 100
class Order(this.sum, this.paid)
def rich(o): return o.sum > limit
{}",
        orders.join("\n")
    )
}

fn of_all_four(condition: impl Fn(&str) -> String) -> Json {
    let conditions = ["o1", "o2", "o3", "o4"].map(condition);
    json!([conditions])
}

fn past(passed: impl Fn(&str) -> String, decisive: impl Fn(&str) -> Vec<String>) -> Json {
    let orders = ["o1", "o2", "o3", "o4"];
    let ways = orders.iter().enumerate().map(|(place, order)| {
        let before = orders.iter().take(place).map(|order| passed(order));
        before.chain(decisive(order)).collect::<Vec<_>>()
    });
    json!(ways.collect::<Vec<_>>())
}

#[test]
fn up_to_three_waiting_members_are_worked_through() {
    let changes = CHANGES.get(..9).unwrap();
    let changed = json!([
        ["o1.sum<=limit", "o2.sum<=limit", "o3.sum<=limit"],
        ["o1.sum<=limit", "o2.sum<=limit", "!o3.paid"],
        ["o1.sum<=limit", "!o2.paid", "o3.sum<=limit"],
        ["o1.sum<=limit", "!o2.paid", "!o3.paid"],
        ["!o1.paid", "o2.sum<=limit", "o3.sum<=limit"],
        ["!o1.paid", "o2.sum<=limit", "!o3.paid"],
        ["!o1.paid", "!o2.paid", "o3.sum<=limit"],
        ["!o1.paid", "!o2.paid", "!o3.paid"]
    ]);
    check_after(
        &orders(3, "200", "true"),
        changes,
        &[
            ("none o in Order: o.sum > limit and o.paid", changed.clone()),
            ("all o in Order: o.sum <= limit or not o.paid", changed),
        ],
    );
    check_after(
        &orders(3, "null", "null"),
        changes,
        &[(
            "any o in Order: o.sum > limit and o.paid",
            json!([
                ["o1.sum>limit", "o1.paid"],
                ["o1.sum<=limit", "o2.sum>limit", "o2.paid"],
                ["o1.sum!=null", "o1.paid!=null", "o2.sum>limit", "o2.paid"],
                ["o1.sum<=limit", "o2.sum<=limit", "o3.sum>limit", "o3.paid"],
                [
                    "o1.sum<=limit",
                    "o2.sum!=null",
                    "o2.paid!=null",
                    "o3.sum>limit",
                    "o3.paid"
                ],
                [
                    "o1.sum!=null",
                    "o1.paid!=null",
                    "o2.sum<=limit",
                    "o3.sum>limit",
                    "o3.paid"
                ],
                [
                    "o1.sum!=null",
                    "o1.paid!=null",
                    "o2.sum!=null",
                    "o2.paid!=null",
                    "o3.sum>limit",
                    "o3.paid"
                ]
            ]),
        )],
    );
}

#[test]
fn more_than_three_members_that_have_to_change_are_one_condition_each() {
    let none = of_all_four(|o| format!("!({o}.sum>limit&&{o}.paid)"));
    let all = of_all_four(|o| format!("{o}.sum<=limit||!{o}.paid"));
    for (sum, paid) in [("200", "true"), ("null", "null")] {
        check_after(
            &orders(4, sum, paid),
            &CHANGES,
            &[
                ("none o in Order: o.sum > limit and o.paid", none.clone()),
                (
                    "not (any o in Order: o.sum > limit and o.paid)",
                    none.clone(),
                ),
                ("all o in Order: o.sum <= limit or not o.paid", all.clone()),
            ],
        );
    }
    check_after(
        &orders(4, "200", "true"),
        &CHANGES,
        &[(
            "none o in Order: rich(o) and o.paid",
            of_all_four(|o| format!("!(rich({o})&&{o}.paid)")),
        )],
    );
}

#[test]
fn more_than_three_unknown_members_are_passed_over_as_a_whole() {
    let decisive = |o: &str| vec![format!("{o}.sum>limit"), format!("{o}.paid")];
    let any = past(|o| format!("({o}.sum>limit&&{o}.paid)!=null"), decisive);
    let all = past(|o| format!("({o}.sum<=limit||!{o}.paid)!=null"), decisive);
    let mut or_far = any.clone();
    or_far.as_array_mut().unwrap().push(json!(["limit>400"]));
    check_after(
        &orders(4, "null", "null"),
        &CHANGES,
        &[
            ("any o in Order: o.sum > limit and o.paid", any),
            ("not (all o in Order: o.sum <= limit or not o.paid)", all),
            (
                "(any o in Order: o.sum > limit and o.paid) ?? limit > 400",
                or_far,
            ),
        ],
    );
}

#[test]
fn a_member_with_one_alternative_is_worked_through_among_many() {
    check_after(
        &orders(4, "200", "true"),
        &AMOUNTS,
        &[(
            "all o in Order: o.sum <= limit",
            of_all_four(|o| format!("{o}.sum<=limit")),
        )],
    );
    check_after(
        &orders(4, "null", "true"),
        &AMOUNTS,
        &[(
            "any o in Order: o.sum > limit and o.paid",
            past(
                |o| format!("{o}.sum!=null"),
                |o| vec![format!("{o}.sum>limit")],
            ),
        )],
    );
    check_after(
        &orders(4, "5", "true"),
        &AMOUNTS,
        &[(
            "any o in Order: o.sum > limit and o.paid",
            json!([
                ["o1.sum>limit"],
                ["o2.sum>limit"],
                ["o3.sum>limit"],
                ["o4.sum>limit"]
            ]),
        )],
    );
}

#[test]
fn a_condition_that_names_a_member_can_be_a_goal_of_its_own() {
    let mut model = orders(4, "200", "true");
    model.push_str("\nevery Order.big = .sum > limit and .paid");
    check(
        &model,
        &[
            (
                "none o in Order: o.big",
                json!([["!o1.big", "!o2.big", "!o3.big", "!o4.big"]]),
            ),
            ("!o1.big", json!([["o1.sum<=limit"], ["!o1.paid"]])),
            (
                "!(o1.sum>limit&&o1.paid)",
                json!([["o1.sum<=limit"], ["!o1.paid"]]),
            ),
        ],
    );
}

#[test]
fn a_member_that_is_named_tells_the_rule_beside_it() {
    let mut start = orders(4, "null", "null");
    start.push_str("\nevery Order.big = .sum > limit and .paid");
    let goal = "o4.big or (none o in Order: o.big)";
    check_after(
        &start,
        &CHANGES,
        &[(
            goal,
            json!([
                ["o4.sum>limit", "o4.paid"],
                ["!o1.big", "!o2.big", "!o3.big", "!o4.big"]
            ]),
        )],
    );
    check_after(
        &format!("{start}\no5 = Order(1, false)"),
        &CHANGES,
        &[(
            goal,
            json!([
                ["o4.sum>limit", "o4.paid"],
                ["!o4.big", "!o1.big", "!o2.big", "!o3.big", "limit!=null"]
            ]),
        )],
    );
}

#[test]
fn large_populations_answer_whatever_is_known() {
    let count = |sum: &str, paid: &str, goal: &str| {
        ways(&orders(30, sum, paid), goal).as_array().unwrap().len()
    };
    for (sum, paid) in [("200", "true"), ("null", "null")] {
        for goal in [
            "none o in Order: o.sum > limit and o.paid",
            "all o in Order: rich(o) and o.sum < 9 or not o.paid",
        ] {
            assert_eq!(count(sum, paid, goal), 1, "{goal}");
        }
    }
    let goal = "any o in Order: rich(o) and o.paid and o.sum < 900";
    assert_eq!(count("null", "null", goal), 30);
}

#[test]
fn what_one_member_asks_to_decide_is_not_asked_of_the_others() {
    check_after(
        "class Order(this.sum)
def next(o): return o.sum + 1
def small(o): return o.sum > 3 ? o.sum : null
o1 = Order(9)
o2 = Order(9)
o3 = Order(9)
o4 = Order(9)
limit = 5",
        &[
            "limit = 3",
            "limit = null",
            "o1.sum = 4",
            "o1.sum = null",
            "o2.sum = 4",
            "o2.sum = 2",
            "o3.sum = 4",
            "o4.sum = 4",
            "o4.sum = null",
        ],
        &[(
            "any o in Order: next(o) > limit and small(o) < 5",
            past(
                |o| format!("(next({o})>limit&&small({o})<5)!=null"),
                |o| vec![format!("next({o})>limit"), format!("small({o})<5")],
            ),
        )],
    );
}

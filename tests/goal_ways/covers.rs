use serde_json::json;

use super::{check, check_each};

#[test]
fn alternatives_that_share_a_fact_are_all_listed() {
    check_each(&[
        (
            "b = false\ny = 0",
            "(y <= 2 or b) and y",
            json!([["y<=2", "y"], ["y", "b"]]),
        ),
        (
            "a = false\ny = 2\nd = y < 3 or a",
            "y > 2 and d",
            json!([["y>2", "y<3"], ["y>2", "a"]]),
        ),
        (
            "x = 4\ny = 2\nd = (x < 2 and y) or x > y",
            "not d",
            json!([["x>=2", "x<=y"], ["!y", "x<=y"]]),
        ),
        (
            "x = 2\ny = 0",
            "not ((y ? x : 2) and ((x < 5 ? x : y) <= 3))",
            json!([["y", "!x"], ["x<5", "x>3"], ["y>3", "x>=5"]]),
        ),
        (
            "x = 2\ny = 0",
            "not ((y == 5 ? x : 2) and ((x < 5 ? x : y) <= 3))",
            json!([
                ["y==5", "!x"],
                ["x<5", "x>3"],
                ["y==5", "x>=5"],
                ["y!=5", "x>=5", "y>3"]
            ]),
        ),
        (
            "x = 2\nlocked = true\nd = x < 1",
            "(d and null) or (x ? not locked : x <= x)",
            json!([["!locked"], ["!x", "x<=x"]]),
        ),
    ]);
}

#[test]
fn an_unknown_fact_takes_part_in_the_alternatives() {
    check_each(&[
        (
            "b = null\ns = true",
            "not b or (b ?? s)",
            json!([["!b"], ["b"]]),
        ),
        (
            "a = true\nx = null\nd = x",
            "d == d and (d ?? a)",
            json!([["d==d", "x"], ["d==d", "x==null"]]),
        ),
        (
            "a = null\nb = null\nd = (b and a) ?? b != null",
            "d",
            json!([["b"]]),
        ),
        (
            "class P()
p = P()
p.u = false
if $P.n: $P.s := $P.n",
            "p.s <= 5 ?? p.u",
            json!([["p.s<=5"]]),
        ),
    ]);
}

#[test]
fn every_member_of_a_population_keeps_its_own_way() {
    let members = |rules: &str| {
        format!(
            "class M(this.on, this.old)\n{rules}\na = M(false, true)\nb = M(false, true)\nc = M(false, true)"
        )
    };
    let goal = "(any m in M: m.on) and quiet";
    check_each(&[
        (
            &members("every M.loud = .on and .old\nquiet = none m in M: m.loud"),
            goal,
            json!([["a.on", "!a.old"], ["b.on", "!b.old"], ["c.on", "!c.old"]]),
        ),
        (
            &members("quiet = none m in M: m.on and m.old"),
            goal,
            json!([["a.on", "!a.old"], ["b.on", "!b.old"], ["c.on", "!c.old"]]),
        ),
        (
            &members("quiet = true"),
            goal,
            json!([["a.on"], ["b.on"], ["c.on"]]),
        ),
    ]);
}

#[test]
fn a_collection_without_members_is_named_when_nothing_else_helps() {
    check(
        "bag = []\nnumbers = [1, 5]\nclass Item(this.ok)",
        &[
            ("any i in bag: i.ok", json!([["(any i in bag:i.ok)"]])),
            ("any i in Item: i.ok", json!([])),
            ("all i in bag: i > 3", json!([[]])),
            (
                "any i in numbers: i > 7",
                json!([["(any i in numbers:i>7)"]]),
            ),
            (
                "all i in numbers: i > 3",
                json!([["(all i in numbers:i>3)"]]),
            ),
        ],
    );
}

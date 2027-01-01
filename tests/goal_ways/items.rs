use serde_json::json;

use super::check;
use super::whole::check_after;

const FACTS: [&str; 11] = [
    "m = null",
    "m = 0",
    "m = 1",
    "m = 2",
    "m = 4",
    "m = 9",
    "v = null",
    "v = 3",
    "v = 6",
    "flag = true",
    "flag = false",
];

const LISTS: [&str; 5] = [
    "xs = [1, 9]",
    "xs = [null]",
    "xs = []",
    "ys = [9, 9]",
    "ys = [null, 9]",
];

fn lists(m: &str) -> String {
    format!(
        "v = 3
xs = [null, 3]
ys = [3, null]
flag = false
def rate(w): return w ?? 7
def small(v): return v < 3 ? null : v
m = {m}"
    )
}

#[test]
fn a_list_that_reads_an_unknown_value_is_asked_as_it_is_written() {
    check_after(
        &lists("null"),
        &FACTS,
        &[
            (
                "any w in [v, m]: w == 3",
                json!([["(any w in [v,m]:w==3)"]]),
            ),
            (
                "(any w in [v, m]: w == 3) and flag",
                json!([["(any w in [v,m]:w==3)", "flag"]]),
            ),
            (
                "(all w in [v, m]: w != 4) or flag",
                json!([
                    ["(all w in [v,m]:w!=4)"],
                    ["(all w in [v,m]:w!=4)!=null", "flag"]
                ]),
            ),
            (
                "(none w in [v, m]: w == 4) and flag",
                json!([["(none w in [v,m]:w==4)", "flag"]]),
            ),
        ],
    );
    check_after(
        &lists("5"),
        &FACTS,
        &[("(any w in ys: w == 3) and flag", json!([["flag"]]))],
    );
}

#[test]
fn an_unknown_item_that_is_read_ends_a_quantifier() {
    check_after(
        &lists("5"),
        &[FACTS.as_slice(), &LISTS].concat(),
        &[
            ("any w in xs: w > m", json!([["(any w in xs:w>m)"]])),
            (
                "all w in ys: w < m and flag",
                json!([["(all w in ys:w<m&&flag)"]]),
            ),
            (
                "none w in ys: w > m or flag",
                json!([["(none w in ys:w>m||flag)"]]),
            ),
            (
                "any w in xs: rate(w) > m + 6",
                json!([["(any w in xs:rate(w)>m+6)"]]),
            ),
            (
                "any w in xs: (flag ? w : 3) == m",
                json!([["(any w in xs:(flag?w:3)==m)"]]),
            ),
            (
                "any w in [small(v - 1), 4]: w > m",
                json!([["(any w in [small(v-1),4]:w>m)"]]),
            ),
        ],
    );
    check_after(
        &lists("5"),
        &FACTS,
        &[("any w in ys: w > m", json!([["m<3"]]))],
    );
    check(
        &lists("5"),
        &[("any w in [4, small(v - 1)]: w > m", json!([["m<4"]]))],
    );
}

#[test]
fn an_unknown_item_with_a_default_is_worked_through() {
    check_after(
        &lists("5"),
        &FACTS,
        &[(
            "any w in xs: (w ?? 0) > m",
            json!([["(null??0)>m"], ["(3??0)>m"]]),
        )],
    );
}

#[test]
fn a_quantifier_that_ends_at_an_unknown_item_leaves_its_default() {
    check_after(
        &lists("1"),
        &FACTS,
        &[
            (
                "(none w in ys: w > m) ?? flag",
                json!([
                    ["(none w in ys:w>m)"],
                    ["m==null", "flag"],
                    ["m>=3", "flag"]
                ]),
            ),
            (
                "(any w in ys: w > m + 5) ?? flag",
                json!([["m+5<3"], ["flag"]]),
            ),
            (
                "(any w in xs: w > m) ?? flag",
                json!([["(any w in xs:w>m)"], ["flag"]]),
            ),
        ],
    );
}

#[test]
fn a_class_level_if_reads_an_unknown_item_as_it_is() {
    check(
        "class Desk(this.items, this.limit)
if any w in $Desk.items: w < $Desk.limit: $Desk.low = true
d1 = Desk([null, 3], -1)
d2 = Desk([5, null], -4)
d3 = Desk([null, 3], 1)",
        &[
            ("d1.low", json!([["d1.limit>null"]])),
            ("d2.low", json!([["d2.limit>null"]])),
            ("d3.low", json!([[]])),
        ],
    );
}

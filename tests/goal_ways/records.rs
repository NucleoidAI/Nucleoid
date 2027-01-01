use serde_json::json;

use super::{check, check_each, follow};

const PAIR: &str = "o = { p: 1, inner: { q: 1 } }
want = { p: 1, inner: { q: 1 } }
n = 1
none := null
box = { ys: [] }
def over(t, l):
    for name, v in t:
        if v > l: return true
    return false";

const ROWS: &str = "y = { p: 1 }
z = { p: 2 }
rows = [{ o: y }, { o: z }]
def key(r): return r.o";

#[test]
fn a_comparison_by_contents_is_kept_only_where_a_record_can_take_part() {
    check(
        PAIR,
        &[
            (
                "({ ...o } in [want]) and o.inner.q > 3",
                json!([["({...o} in [want])", "o.inner.q>3"]]),
            ),
            (
                "(box.ys not in [[o]]) and o.p > 3",
                json!([["(box.ys not in [[o]])", "o.p>3"]]),
            ),
            ("(n not in [o]) and o.p > 3", json!([["o.p>3"]])),
            ("(none in [{}]) and o.p", json!([["(none in [{}])", "o.p"]])),
        ],
    );
    check(
        "class Item(this.size)\npen = Item(1)\nteam := null\ncopy := { ...pen }",
        &[
            ("(pen in team) and pen.size < 3", json!([["(pen in team)"]])),
            (
                "(pen in [copy]) and Object.keys(pen).length > 3",
                json!([["(pen in [copy])", "Object.keys(pen).length>3"]]),
            ),
        ],
    );
}

#[test]
fn a_key_that_gives_objects_compares_them_by_contents() {
    for call in [
        "distinct((r)=>r.o).length==2",
        "distinct(key).length==2",
        "mode((r)=>r.o)!=null",
        "mode(key)!=null",
    ] {
        check(
            ROWS,
            &[(
                &format!("rows.{call} and y.p > 3"),
                json!([[format!("rows.{call}"), "y.p>3"]]),
            )],
        );
    }
    check(
        ROWS,
        &[(
            "rows.distinct(r => { return r.o }).length == 2 and y.p > 3",
            json!([["rows.distinct(function()).length==2", "y.p>3"]]),
        )],
    );
}

#[test]
fn the_names_or_the_values_of_an_object_are_not_all_that_it_holds() {
    check_each(&[
        (
            "basket = { tea: 1 }
shelf := basket
def wide(o): return Object.keys(o).length > 1",
            "wide(shelf) and basket.tea < 3",
            json!([["wide(shelf)"]]),
        ),
        (
            PAIR,
            "over(o, 9) == false and o.inner.q > 3",
            json!([["o.inner.q>3"]]),
        ),
        (
            "class Cup(this.size, this.lid)
a = Cup(4, null)
b = Cup(5, a)
def holds(t):
    for name, v in t: return true
    return false",
            "holds(b.lid) and b.size > 6",
            json!([["holds(b.lid)", "b.size>6"]]),
        ),
    ]);
    follow(
        "r = 1\nu = (any z in [r]: z.o in [z])",
        "u",
        &[
            ("r = 2", json!([["(any z in [r]:(z.o in [z]))"]])),
            ("r = {}", json!([["u"]])),
        ],
    );
}

#[test]
fn an_index_reads_one_place_of_an_object() {
    check(
        "class Board(this.size)\nboard = Board(9)\ni = 7",
        &[(
            "board[0] > 3 or board[i] > 1",
            json!([["board[0]>3"], ["board[i]>1"]]),
        )],
    );
}

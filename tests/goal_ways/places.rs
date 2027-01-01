use serde_json::json;

use super::computed::check_kept;
use super::{built, check, check_each, follow, run};

const ITEMS: &str = "items = [{ name: \"book\" }, { name: \"pen\" }]
settings = { index: 1 }
pick = items[settings.index].name
same = pick";

const PLACES: &str = "xs = [{ p: 1, k: 1 }, { p: 5, k: 2 }]
key = 2
i = 1
flag = true
book = { amy: { p: 1 }, bob: { p: 5 } }
who = \"bob\"
rows = [[{ p: 1 }], [{ p: 5 }]]
class Box(this.info, this.parts)
box = Box({ p: 1 }, [{ p: 2 }])
Box({ p: 5 }, [{ p: 6 }])
def last(l): return l[1]
item = xs[i]
if flag: chosen = xs[0]
else: chosen = xs[1]";

const CREATED: &str = "base = 5
config = { limit: base }
xs = [{ p: 1 }, { p: 5 }]
ys = xs.map(x => ({ p: x.p + base }))
def plan(t): return t.p > 20";

const UNKNOWN: &str = "class T(this.p)
a = T(1)
b = T(5)
c = T(null)
ys = [a, b]
zs = [{ p: 1 }, { p: 5 }]
i = null
spare = null
def best(o, q): return o.p > q.p ? o : q";

#[test]
fn an_object_without_a_class_is_called_by_the_place_that_holds_it() {
    check(
        ITEMS,
        &[
            (
                "items[settings.index].name != \"pen\"",
                json!([["items[1].name!=\"pen\""]]),
            ),
            ("pick != \"pen\"", json!([["items[1].name!=\"pen\""]])),
            ("same == \"book\"", json!([["items[1].name==\"book\""]])),
            (
                "pick != \"pen\" and settings.index > 0",
                json!([["items[1].name!=\"pen\""]]),
            ),
        ],
    );
    check(
        PLACES,
        &[
            ("xs[i].p > 7", json!([["xs[1].p>7"]])),
            ("item.p > 7", json!([["xs[1].p>7"]])),
            ("chosen.p > 7", json!([["xs[0].p>7"]])),
            ("xs.find(x => x.k == key).p > 7", json!([["xs[1].p>7"]])),
            ("(first x in xs: x.k == key).p > 7", json!([["xs[1].p>7"]])),
            ("xs.slice(i)[0].p > 7", json!([["xs[1].p>7"]])),
            ("(flag ? xs[0] : xs[1]).p > 7", json!([["xs[0].p>7"]])),
            ("last(xs).p > 7", json!([["xs[1].p>7"]])),
            ("book[who].p > 7", json!([["book.bob.p>7"]])),
            ("rows[1][0].p > 7", json!([["rows[1][0].p>7"]])),
            ("box.info.p > 7", json!([["box.info.p>7"]])),
            ("Box[1].info.p > 7", json!([["Box[1].info.p>7"]])),
            ("Box[1].parts[0].p > 7", json!([["Box[1].parts[0].p>7"]])),
        ],
    );
}

#[test]
fn members_without_a_class_are_called_by_their_places() {
    check(
        PLACES,
        &[
            (
                "any x in xs.filter(y => y.k == key): x.p > 7",
                json!([["xs[1].p>7"]]),
            ),
            (
                "any b in Object.values(book): b.p > 7",
                json!([["book.amy.p>7"], ["book.bob.p>7"]]),
            ),
            (
                "any r in rows.flat(): r.p > 7",
                json!([["rows[0][0].p>7"], ["rows[1][0].p>7"]]),
            ),
            (
                "any b in Box: b.info.p > 7",
                json!([["box.info.p>7"], ["Box[1].info.p>7"]]),
            ),
        ],
    );
    let asked = "xs.map(x => (x.p > 7) |> ways)";
    let answer = run(&mut built(PLACES), asked);
    assert_eq!(answer, json!([[["xs[0].p>7"]], [["xs[1].p>7"]]]));
}

#[test]
fn an_object_that_a_rule_creates_is_not_looked_through() {
    check(
        CREATED,
        &[
            ("config.limit < 4", json!([["config.limit<4"]])),
            (
                "config.limit < 4 and base == 5",
                json!([["config.limit<4", "base==5"]]),
            ),
            ("ys[1].p > 20", json!([["ys[1].p>20"]])),
            ("any y in ys: y.p > 20", json!([["(any y in ys:y.p>20)"]])),
            ("plan(ys[0])", json!([["plan(ys[0])"]])),
        ],
    );
    check(
        "price = 5
order = { total: price * 2, paid: true }
order.fine = order.total > 100 and order.paid",
        &[
            ("order.fine", json!([["order.fine"]])),
            ("order.total > 100", json!([["order.total>100"]])),
        ],
    );
    check_kept(CREATED, "config.limit < 4 and base == 5", &["base = 1"]);
}

#[test]
fn a_null_that_is_read_on_the_way_to_an_object_keeps_the_reference() {
    check(
        UNKNOWN,
        &[
            ("ys[i].p > 7", json!([["ys[i].p>7"]])),
            ("zs[i].p > 7", json!([["zs[i].p>7"]])),
            ("ys[i ?? spare].p > 7", json!([["ys[(i??spare)].p>7"]])),
            ("best(c, b).p > 7", json!([["best(c,b).p>7"]])),
            ("best(c, b).p != 5", json!([["best(c,b).p!=5"]])),
        ],
    );
    for goal in ["ys[i].p > 7", "zs[i].p > 7", "best(c, b).p > 7"] {
        let changes = ["a.p = 9", "b.p = 9", "zs[0].p = 9", "i = 1\nb.p = 9"];
        check_kept(UNKNOWN, goal, &changes);
    }
}

#[test]
fn an_absent_property_of_a_place_is_a_condition_of_its_own() {
    check_each(&[
        (
            "config = { limit: 9 }",
            "(config.limit ?? 0) < 4",
            json!([["config.limit<4"], ["config.limit==null"]]),
        ),
        (
            "config = { other: 1 }",
            "(config.limit ?? 9) < 4",
            json!([["config.limit<4"]]),
        ),
    ]);
}

#[test]
fn a_stored_query_follows_an_object_to_another_place() {
    let model = "xs := [{ p: 1, k: 1 }, { p: 5, k: 2 }]
key = 2
item = xs.find(x => x.k == key)
kept = null";
    let steps = [
        ("key = 2", json!([["xs[1].p>7"]])),
        ("xs := [xs[1], xs[0]]", json!([["xs[0].p>7"]])),
        ("key = 1", json!([["xs[1].p>7"]])),
        (
            "xs := [{ p: 2, k: 3 }, xs[0], xs[1]]",
            json!([["xs[2].p>7"]]),
        ),
        ("kept := xs[2]", json!([["xs[2].p>7"]])),
        ("key = 3", json!([["xs[0].p>7"]])),
    ];
    follow(model, "item.p > 7", &steps);
    follow(model, "(first x in xs: x.k == key).p > 7", &steps);
}

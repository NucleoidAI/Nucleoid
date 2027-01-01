use serde_json::json;

use super::computed::check_kept;
use super::{check, follow};

const COPIES: &str = "class T(this.p, this.k)
a = T(5, 1)
before := { ...a }
b = T(5, 1)
want = { p: 9 }
xs = [{ p: 9 }, { p: 1 }]
known = want in xs
class Order(this.tag)
order = Order({ name: \"new\" })
tags = [{ name: \"new\" }]
good = order.tag in tags
every Order.known = $Order.tag in tags";

const LINKS: &str = "x = { p: 5, k: 1 }
y = { p: 1, k: 1 }
r := y
class T(this.p, this.o)
b = T(1, null)
d = T(4, 1)
e = T(5, 2)
o = { k: 5, p: 1 }
z = { ...o, q: 3 }
sum = Object.values(e).sum()";

const LOOPS: &str = "x = { p: 5, k: 1 }
y = { p: 1, k: 1 }
r := y
n = 7
hit = 0
def over(o, m): {
  for k, v in o: {
    if v > m: return true
  }
  return false
}
if over(r, n): hit = 1
class T(this.p)
t = T(1)
every T.large = over($T, 7)";

const KEYS: &str = "class T(this.p, this.k)
a = T(1, 9)
b = T(2, 2)
set = { p: 1, k: 9 }
xs = [{ p: 1, k: 9 }, { p: 3, k: 3 }]
field = \"p\"
flag = true
i = null
pick = xs[i]
def get(o, f): return o[f]
every T.pick = $T[field]";

const TWINS: &str = "class Order(this.id, this.total)
a = Order(\"A\", 5)
b = Order(\"A\", 5)
c = Order(\"C\", 5)
want = { id: \"A\", total: 5 }
twin = a in [b]
def alike(x, y): return x in [y]";

const CELLS: &str = "class Cell(this.key)
r = { n: 5 }
s = { n: 5 }
a = Cell(r)
b = Cell(s)
def key(c): return c.key
def near(x, y): return x.n == y.n
apart = Cell.clusters(c -> c.key).length > 1
named = Cell.clusters(key).length > 1
level = Cell.clusters(c -> c.key.n).length > 1
linked = [r, s].clusters((x, y) -> near(x, y)).length > 1";

const BOXES: &str = "class Order(this.box, this.n)
r = { k: 5 }
s = { k: 5 }
t = { k: 3 }
a = Order(r, 1)
b = Order(s, 2)
c = Order(t, 3)
a.late = false
c.late = false
go = false";

#[test]
fn a_comparison_by_contents_rests_on_the_properties_of_both_sides() {
    let rows = [
        (
            "(a in [before]) and before.p != 5",
            json!([["(a in [before])", "before.p!=5"]]),
        ),
        (
            "not (a in [before]) and a.k == 1",
            json!([["(a not in [before])", "a.k==1"]]),
        ),
        (
            "[a, before].distinct().length > 1 and a.k == 1",
            json!([["[a,before].distinct().length>1", "a.k==1"]]),
        ),
        (
            "(all equal t in [a, before]: t) and a.p > 9",
            json!([["(all equal t in [a,before]:t)", "a.p>9"]]),
        ),
        (
            "T.indexOf(before) == 0 and before.k > 3",
            json!([["T.indexOf(before)==0", "before.k>3"]]),
        ),
        (
            "want in xs and xs[0].p < 3",
            json!([["(want in xs)", "xs[0].p<3"]]),
        ),
    ];
    check(COPIES, &rows);
    check(COPIES, &[("(a in [b]) and b.p > 3", json!([]))]);
    for (goal, _) in &rows {
        let changes = [
            "before.p = 6",
            "a.k = 2",
            "a.p = 10",
            "before.k = 4",
            "xs[0].p = 1",
        ];
        check_kept(COPIES, goal, &changes);
    }
}

#[test]
fn a_rule_that_compares_contents_is_named_and_not_worked_through() {
    check(
        COPIES,
        &[
            ("not known", json!([["!known"]])),
            ("not good", json!([["!good"]])),
            ("not order.known", json!([["!order.known"]])),
        ],
    );
}

#[test]
fn a_reference_that_is_read_as_a_whole_rests_on_every_property() {
    let rows = [
        (
            "Object.values(r).includes(9) and x.p > 3",
            json!([["Object.values(r).includes(9)", "x.p>3"]]),
        ),
        (
            "f\"{r}\".includes(\"9\") and x.p > 3",
            json!([["f\"{r}\".includes(\"9\")", "x.p>3"]]),
        ),
        (
            "(r in [{ p: 9, k: 1 }]) and x.p > 3",
            json!([["(r in [{\"p\":9,\"k\":1}])", "x.p>3"]]),
        ),
        (
            "f\"{b}\".includes(\"9\") and x.p > 3",
            json!([["f\"{b}\".includes(\"9\")", "x.p>3"]]),
        ),
        (
            "Object.entries(r).some(e => e[1] == 9) and x.p > 3",
            json!([["Object.entries(r).some((e)=>e[1]==9)", "x.p>3"]]),
        ),
    ];
    check(LINKS, &rows);
    for (goal, _) in &rows {
        let changes = [
            "r := x\nx.p = 9",
            "x.p = 1\ny.p = 9",
            "r := x\nx.p = 1",
            "b.o = x",
        ];
        check_kept(LINKS, goal, &changes);
    }
}

#[test]
fn an_instance_that_is_read_as_a_whole_rests_on_its_own_properties() {
    check(
        LINKS,
        &[
            (
                "Object.values(d).includes(9) and e.p > 3",
                json!([["Object.values(d).includes(9)"]]),
            ),
            (
                "Object.values(d).includes(9) and d.p > 3",
                json!([["Object.values(d).includes(9)", "d.p>3"]]),
            ),
            (
                "f\"{d}\".includes(\"9\") and e.p > 3",
                json!([["f\"{d}\".includes(\"9\")"]]),
            ),
            ("sum > 9 and e.o > 1", json!([["sum>9", "e.o>1"]])),
            ("z.p > 7 and o.k > 3", json!([["z.p>7", "o.k>3"]])),
            ("z.p > 7 and x.k > 0", json!([["z.p>7", "x.k>0"]])),
            ("d.p > 7 and x.k > 0", json!([["d.p>7"]])),
        ],
    );
}

#[test]
fn a_loop_over_entries_rests_on_the_object_and_is_not_worked_through() {
    let rows = [
        ("over(r, n) and x.p > 3", json!([["over(r,n)", "x.p>3"]])),
        ("over(x, n) and x.k == 1", json!([["over(x,n)", "x.k==1"]])),
        ("hit == 1", json!([["hit==1"]])),
        ("t.large", json!([["t.large"]])),
        ("t.large and t.p == 1", json!([["t.large"]])),
    ];
    check(LOOPS, &rows);
    for (goal, _) in &rows[..2] {
        let changes = ["r := x\nx.p = 1", "x.p = 9", "x.k = 9", "n = 0"];
        check_kept(LOOPS, goal, &changes);
    }
}

#[test]
fn a_computed_key_rests_on_every_property_of_the_object() {
    let rows = [
        ("a[field] > 4 and a.k > 1", json!([["a[field]>4", "a.k>1"]])),
        (
            "set[field] > 4 and set.k > 1",
            json!([["set[field]>4", "set.k>1"]]),
        ),
        (
            "xs[0][field] > 4 and xs[0].k > 1",
            json!([["xs[0][field]>4", "xs[0].k>1"]]),
        ),
        (
            "get(a, field) > 4 and a.k > 1",
            json!([["get(a,field)>4", "a.k>1"]]),
        ),
        (
            "get(set, field) > 4 and set.k > 1",
            json!([["get(set,field)>4", "set.k>1"]]),
        ),
        ("a.pick > 4 and a.k > 1", json!([["a.pick>4", "a.k>1"]])),
        (
            "(any t in T: t[field] > 4) and a.k > 1",
            json!([
                ["a[field]>4", "a.k>1"],
                ["a[field]<=4", "b[field]>4", "a.k>1"]
            ]),
        ),
        (
            "a[flag ? field : \"p\"] > 4 and a.k > 1",
            json!([["a[(flag?field:\"p\")]>4", "a.k>1"]]),
        ),
        (
            "pick[field] > 4 and a.k > 1",
            json!([["pick[field]>4", "a.k>1"]]),
        ),
        (
            "(flag ? a : null)[field] > 4 and b.k > 1",
            json!([["(flag?a:null)[field]>4", "b.k>1"]]),
        ),
    ];
    check(KEYS, &rows);
    for (goal, _) in &rows {
        let moved = "field = \"k\"\n";
        let changes =
            ["a.k = 1", "set.k = 1", "xs[0].k = 1"].map(|change| format!("{moved}{change}"));
        check_kept(KEYS, goal, &changes.each_ref().map(String::as_str));
    }
    check(
        KEYS,
        &[
            ("a[\"p\"] > 4 and a.k > 1", json!([["a[\"p\"]>4"]])),
            ("a[field] > 4 and b.k > 1", json!([["a[field]>4"]])),
        ],
    );
}

#[test]
fn a_stored_query_follows_what_is_read_as_a_whole() {
    follow(
        LINKS,
        "Object.values(r).includes(9) and x.p > 3",
        &[
            (
                "x.p = 9",
                json!([["Object.values(r).includes(9)", "x.p>3"]]),
            ),
            ("r := x", json!([[]])),
            (
                "x.p = 1",
                json!([["Object.values(r).includes(9)", "x.p>3"]]),
            ),
            ("r := d", json!([["Object.values(r).includes(9)", "x.p>3"]])),
        ],
    );
}

#[test]
fn a_way_that_adds_a_property_keeps_what_reads_them_all() {
    let model = "basket = { tea: 1 }
other = { tea: 1 }
r := basket
n = Object.keys(basket).length
class T(this.p)
a = T(1)
twin := { ...a }
fine = (basket.nuts ?? 0) < 5
def wide(o): return Object.keys(o).length > 1";
    let rows = [
        (
            "n < 2 and basket.nuts > 0",
            json!([["n<2", "basket.nuts>0"]]),
        ),
        ("n < 2 and other.nuts > 0", json!([["other.nuts>0"]])),
        ("n < 2 and basket.tea > 3", json!([["basket.tea>3"]])),
        (
            "Object.keys(r).length < 2 and basket.nuts > 0",
            json!([["Object.keys(r).length<2", "basket.nuts>0"]]),
        ),
        (
            "f\"{basket}\".length < 20 and basket.nuts > 0",
            json!([["f\"{basket}\".length<20", "basket.nuts>0"]]),
        ),
        (
            "(a in [twin]) and a.q == 5",
            json!([["(a in [twin])", "a.q==5"]]),
        ),
        (
            "n > 1 and fine",
            json!([["n>1", "basket.nuts<5"], ["n>1", "basket.nuts==null"]]),
        ),
        (
            "wide(r) and (other.nuts ?? 0) < 5",
            json!([["wide(r)", "other.nuts<5"], ["wide(r)", "other.nuts==null"]]),
        ),
        (
            "Object.keys(a).length > 3 and (other.nuts ?? 0) < 5",
            json!([["Object.keys(a).length>3"]]),
        ),
    ];
    check(model, &rows);
    let changes = [
        "basket.nuts = 1",
        "basket.nuts = 9",
        "basket.salt = 9",
        "r := other\nother.nuts = 9",
        "a.q = 5",
    ];
    for (goal, _) in &rows {
        check_kept(model, goal, &changes);
    }
}

#[test]
fn a_stored_query_follows_a_property_that_is_added() {
    let model = "o = { p: 1 }
want = { p: 1 }
k = 1
def over(t, m): {
  for name, v in t: {
    if v > m: return true
  }
  return false
}";
    let kept = json!([["k>3"]]);
    follow(
        model,
        "o in [want] and k > 3",
        &[
            ("k = 1", kept.clone()),
            ("o.z = 9", json!([["(o in [want])", "k>3"]])),
            ("want.z = 9", kept.clone()),
        ],
    );
    follow(
        model,
        "over(o, 5) and k > 3",
        &[
            ("k = 1", json!([["over(o,5)", "k>3"]])),
            ("o.z = 1", json!([["over(o,5)", "k>3"]])),
            ("o.y = 9", kept),
        ],
    );
}

#[test]
fn instances_that_share_an_id_are_compared_by_contents() {
    let rows = [
        ("a in [b]", "(a in [b])"),
        ("want in [b]", "(want in [b])"),
        ("[b].includes(a)", "[b].includes(a)"),
        ("[c, b].indexOf(a) == 1", "[c,b].indexOf(a)==1"),
        (
            "[a, b, c].distinct().length < 3",
            "[a,b,c].distinct().length<3",
        ),
        ("[c, a, b].mode().total == 5", "[c,a,b].mode().total==5"),
        (
            "[a, b, c].clusters(o -> o).length < 3",
            "[a,b,c].clusters((o)=>o).length<3",
        ),
        ("(all equal o in [a, b]: o)", "(all equal o in [a,b]:o)"),
        (
            "not (all distinct o in [a, b]: o)",
            "!(all distinct o in [a,b]:o)",
        ),
        ("(any o in [b]: a in [o])", "(a in [b])"),
        ("alike(a, b)", "alike(a,b)"),
        (
            "(a in [b] ? a : c).id == \"A\"",
            "((a in [b])?a:c).id==\"A\"",
        ),
    ];
    for (goal, condition) in rows {
        let goal = format!("({goal}) and b.total > 7");
        check(TWINS, &[(&goal, json!([[condition, "b.total>7"]]))]);
        check_kept(TWINS, &goal, &["b.total = 8", "b.total = 8\na.total = 8"]);
    }
    check(
        TWINS,
        &[
            (
                "(a not in [b]) and b.total < 3",
                json!([["(a not in [b])", "b.total<3"]]),
            ),
            ("not twin", json!([["!twin"]])),
            ("(a in [c]) and c.total > 7", json!([])),
            ("(a not in [c]) and c.total > 7", json!([["c.total>7"]])),
            (
                "(a in [c] ? a : c).id == \"C\" and c.total > 7",
                json!([["c.total>7"]]),
            ),
        ],
    );
}

#[test]
fn a_stored_query_follows_the_ids_of_what_it_compares() {
    let asked = json!([["(a in [c])", "c.total>7"]]);
    follow(
        TWINS,
        "(a in [c]) and c.total > 7",
        &[
            ("a.total = 8", json!([])),
            ("c.id = \"A\"", asked.clone()),
            ("c.total = 8", json!([[]])),
            ("a.id = \"B\"", json!([])),
            ("a.id = \"A\"\nc.total = 6", asked),
        ],
    );
}

#[test]
fn clusters_compares_its_keys_by_contents() {
    let rows = [
        (
            "[r, s].clusters(t -> t).length < 2",
            "[r,s].clusters((t)=>t).length<2",
        ),
        (
            "Cell.clusters(c -> c.key).length < 2",
            "Cell.clusters((c)=>c.key).length<2",
        ),
        (
            "Cell.clusters(key).length < 2",
            "Cell.clusters(key).length<2",
        ),
        (
            "Cell.clusters((x, y) -> x.key in [y.key]).length < 2",
            "Cell.clusters((x,y)=>(x.key in [y.key])).length<2",
        ),
    ];
    for (goal, condition) in rows {
        let goal = format!("{goal} and s.n > 7");
        check(CELLS, &[(&goal, json!([[condition, "s.n>7"]]))]);
        check_kept(CELLS, &goal, &["s.n = 8", "s.n = 8\nr.n = 8"]);
    }
    let numbers = "Cell.clusters((c)=>c.key.n).length>1";
    let links = "[r,s].clusters((x,y)=>near(x,y)).length>1";
    check(
        CELLS,
        &[
            ("apart", json!([["apart"]])),
            ("named", json!([["named"]])),
            ("level", json!([[numbers]])),
            ("linked", json!([[links]])),
        ],
    );
    follow(
        CELLS,
        "Cell.clusters(c -> c.key).length > 1",
        &[
            ("s.n = 5", json!([["Cell.clusters((c)=>c.key).length>1"]])),
            ("s.n = 8", json!([[]])),
            ("r.n = 8", json!([["Cell.clusters((c)=>c.key).length>1"]])),
        ],
    );
}

#[test]
fn what_a_comparison_by_contents_selects_rests_on_the_contents() {
    let rows = [
        (
            "(all o in Order.filter(o -> o.box in [s]): o.n < 3)",
            "(all o in Order.filter((o)=>(o.box in [s])):o.n<3)",
        ),
        (
            "(any o in Order.filter(o -> o.box in [s]): o.n == 1)",
            "(any o in Order.filter((o)=>(o.box in [s])):o.n==1)",
        ),
        (
            "(none o in Order.distinct(o -> o.box): o.n == 2)",
            "(none o in Order.distinct((o)=>o.box):o.n==2)",
        ),
        (
            "Order.find(o -> o.box in [s]).n == 1",
            "Order.find((o)=>(o.box in [s])).n==1",
        ),
    ];
    for (goal, condition) in rows {
        let goal = format!("{goal} and r.k > 7");
        check(BOXES, &[(&goal, json!([[condition, "r.k>7"]]))]);
        check_kept(BOXES, &goal, &["r.k = 8", "r.k = 8\ns.k = 8"]);
    }
}

#[test]
fn a_target_that_contents_select_is_not_worked_back_to() {
    let late = "Order.find(o -> o.box in [s]).late";
    let found = format!("{BOXES}\nif go: {late} = true");
    let rival = format!("{BOXES}\nif go: c.late = true\nif go: {late} = false");
    let plain = format!("{BOXES}\nif go: Order.find(o -> o.n == 1).late = true");
    for (model, goal, expected) in [
        (&found, "a.late and r.k > 7", json!([["a.late", "r.k>7"]])),
        (&rival, "c.late and t.k > 4", json!([["c.late", "t.k>4"]])),
        (&plain, "a.late and r.k > 7", json!([["go", "r.k>7"]])),
    ] {
        check(model, &[(goal, expected)]);
        let changes = [
            "go = true",
            "r.k = 8\ngo = true",
            "go = true\nr.k = 8",
            "t.k = 5\ngo = true",
        ];
        check_kept(model, goal, &changes);
    }
    follow(
        &found,
        "a.late",
        &[
            ("r.k = 8", json!([["a.late"]])),
            ("go = true", json!([["a.late"]])),
            ("s.k = 8", json!([["a.late"]])),
        ],
    );
}

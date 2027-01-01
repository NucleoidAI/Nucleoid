use nucleoid::Runtime;
use serde_json::{Value as Json, json};

use super::locals::{holds, listed};
use super::{built, check, run};

const FOUND: &str = "def f(v): return v == 3 ? v : null
n = 6
m = 1
x = f(n) != null
y = f(n)
c = false";

const VALUES: [&str; 7] = [
    "n = 0", "n = 1", "n = 3", "n = 9", "n = null", "m = 3", "c = true",
];

const OTHER_VALUES: [&str; 6] = ["n = 0", "n = 3", "n = 9", "m = 3", "m = 9", "c = true"];

const SHOPS: &str = "class Offer(this.price)
class Shop(this.offers)
limit = 10
o1 = Offer(20)
o2 = Offer(30)
s1 = Shop([o1])
s2 = Shop([o2])
def best(s): return s.offers.find(o -> o.price < limit)";

const TRADES: [&str; 10] = [
    "limit = 25",
    "limit = 35",
    "limit = 200",
    "o1.price = 5",
    "o2.price = 5",
    "s1.offers = [o1, o2]",
    "s2.offers = []",
    "limit = null",
    "o1.price = null",
    "o2.price = null",
];
const KNOWN_TRADES: usize = 7;

const PICK: &str = "def pick(l, r): return l > 3 ? r : null
n = 2
v = 0";

const PICKED: [&str; 7] = [
    "n = 1", "n = 5", "n = 9", "n = null", "v = 7", "v = 1", "v = null",
];

const GONE: &str = "def gone(v): return v === 0 ? null : v
x = 0";

const KEPT: [&str; 6] = [
    "x = 0",
    "x = 1",
    "x = -1",
    "x = \"a\"",
    "x = \"\"",
    "x = null",
];

pub(super) fn is_met(runtime: &Runtime, condition: &str) -> bool {
    let unknown = condition.strip_suffix("==null");
    match unknown.filter(|fact| !fact.contains('(')) {
        Some(fact) => run(&mut runtime.clone(), fact).is_null(),
        None => holds(runtime, condition),
    }
}

fn check_covered(model: &str, goal: &str, changes: &[&str]) {
    let start = built(model);
    let ways = listed(&start, goal);
    for first in changes {
        for second in changes {
            let mut after = start.clone();
            run(&mut after, &format!("{first}\n{second}"));
            let mut met = ways
                .iter()
                .filter(|way| way.iter().all(|condition| is_met(&after, condition)));
            assert_eq!(
                met.next().is_some(),
                holds(&after, goal),
                "{goal} after {first} and {second}: {ways:?}\n{model}"
            );
        }
    }
}

pub(super) fn check_all(model: &str, changes: &[&str], rows: &[(&str, Json)]) {
    check(model, rows);
    for (goal, _) in rows {
        check_covered(model, &format!("({goal})"), changes);
    }
}

#[test]
fn a_failed_test_of_null_leads_to_the_next_alternative() {
    let expected = json!([["f(n)!=null"], ["f(n)==null", "n==9"]]);
    for goal in [
        "f(n) != null or n == 9",
        "f(n) is not null or n == 9",
        "not (f(n) == null) or n == 9",
        "not (f(n) == null and n != 9)",
        "x or n == 9",
        "x == true or n == 9",
        "x != false or n == 9",
        "not (not x) or n == 9",
        "(x and c) or x or n == 9",
    ] {
        check_all(FOUND, &VALUES, &[(goal, expected.clone())]);
    }
    check_all(
        &format!("{FOUND}\nn = 1"),
        &VALUES,
        &[
            ("f(n) == null and n == 9", json!([["f(n)==null", "n==9"]])),
            (
                "(not x or c) and n > 2",
                json!([["f(n)==null", "n>2"], ["f(n)!=null", "c", "n>2"]]),
            ),
            (
                "(x == false or c) and n > 2",
                json!([["f(n)==null", "n>2"], ["f(n)!=null", "c", "n>2"]]),
            ),
        ],
    );
}

#[test]
fn a_computed_value_that_fails_leads_to_the_next_alternative() {
    check_all(
        FOUND,
        &VALUES,
        &[
            (
                "f(n) > 2 or n == 9",
                json!([["f(n)>2"], ["f(n)<=2", "n==9"]]),
            ),
            (
                "f(n) > m or n == 9",
                json!([["f(n)>m"], ["f(n)<=m", "n==9"]]),
            ),
            (
                "not (f(n) <= 2) or n == 9",
                json!([["f(n)>2"], ["f(n)<=2", "n==9"]]),
            ),
            (
                "f(n) == 3 or n == 9",
                json!([["f(n)==3"], ["f(n)!=3", "n==9"]]),
            ),
            (
                "f(n) in [1, 3] or n == 9",
                json!([["(f(n) in [1,3])"], ["(f(n) not in [1,3])", "n==9"]]),
            ),
            (
                "f(n) + m > 2 or n == 9",
                json!([["f(n)+m>2"], ["f(n)+m<=2", "n==9"]]),
            ),
        ],
    );
    check_all(
        PICK,
        &PICKED,
        &[
            (
                "pick(n, v) or n < 1",
                json!([["pick(n,v)"], ["!pick(n,v)", "n<1"]]),
            ),
            (
                "(pick(n, v) or v == 7) and n < 9",
                json!([["pick(n,v)", "n<9"], ["!pick(n,v)", "v==7", "n<9"]]),
            ),
        ],
    );
}

#[test]
fn a_condition_that_reads_the_value_stands_for_it() {
    check_all(
        FOUND,
        &VALUES,
        &[
            (
                "f(n) > 5 or f(n) == 1 or n == 9",
                json!([["f(n)>5"], ["f(n)==1"], ["f(n)<=5", "n==9"]]),
            ),
            (
                "f(n) > m or (f(n) > 2 and c)",
                json!([["f(n)>m"], ["f(n)>2", "c"]]),
            ),
            (
                "f(n) > m or f(n) > 2 or n == 9",
                json!([["f(n)>m"], ["f(n)>2"], ["f(n)<=m", "n==9"]]),
            ),
            (
                "f(n) > m or (n == 9 and m < 5)",
                json!([["f(n)>m"], ["f(n)<=m", "n==9", "m<5"]]),
            ),
            (
                "(f(n) < 5 and f(n) > 2) or f(n) != null",
                json!([["f(n)!=null"]]),
            ),
            ("(f(n) > 2 and c) or f(n) != null", json!([["f(n)!=null"]])),
        ],
    );
    check_all(
        &format!("{FOUND}\nn = 3"),
        &VALUES,
        &[
            (
                "f(n) > 5 or (f(n) < 3 and c)",
                json!([["f(n)>5"], ["f(n)<3", "c"]]),
            ),
            (
                "f(n) > 5 or f(n) == null",
                json!([["f(n)>5"], ["f(n)==null"]]),
            ),
        ],
    );
    check_all(
        GONE,
        &KEPT,
        &[
            ("gone(x) > 0 or gone(x)", json!([["gone(x)"]])),
            (
                "gone(x) > 0 or gone(x) == \"a\"",
                json!([["gone(x)>0"], ["gone(x)==\"a\""]]),
            ),
        ],
    );
    check_all(
        &format!("{GONE}\nx = null\nb = 3"),
        &[&KEPT[..], &["b = 1", "b = 9"]].concat(),
        &[(
            "(gone(x) < b or gone(x) != null) and b",
            json!([["gone(x)<b", "b"], ["gone(x)!=null"]]),
        )],
    );
}

#[test]
fn a_condition_of_another_rule_stands_for_the_value() {
    let shared = json!([["f(n)>m"], ["f(n)==1"]]);
    for goal in [
        "a or b",
        "f(n) > m or b",
        "a or (f(n) == 1 and m < 5)",
        "f(n) > m or (f(n) == 1 and m < 5)",
    ] {
        check_all(
            &format!("{FOUND}\na = f(n) > m\nb = f(n) == 1 and m < 5"),
            &VALUES,
            &[(goal, shared.clone())],
        );
    }
    check_all(
        &format!("{FOUND}\na = f(n) > 2 and c\nb = f(n) != null"),
        &VALUES,
        &[("a or b", json!([["f(n)!=null"]]))],
    );
    check_all(
        "class Item(this.price)
class Order(this.items)
def total(o): return o.items.reduce((s, i) -> s + i.price, 0)
i = Item(5)
o = Order([i])
limit = 200
$Order.big = total($Order) > limit
$Order.fair = total($Order) > 100 and limit < 500
$Order.free = $Order.big or $Order.fair",
        &[
            "i.price = 50",
            "i.price = 150",
            "i.price = 250",
            "o.items = []",
            "o.items = [i, i, i]",
            "limit = 20",
            "limit = 120",
        ],
        &[
            ("o.free", json!([["total(o)>limit"], ["total(o)>100"]])),
            (
                "o.big or o.fair",
                json!([["total(o)>limit"], ["total(o)>100"]]),
            ),
        ],
    );
    for start in ["xs = [1]", "xs = [null]", "xs = []"] {
        check_all(
            &format!("flag = false\n{start}"),
            &["xs = [2]", "xs = [9]", "xs = [1]", "flag = true"],
            &[(
                "(all w in [1, 2]: w > 0 and xs[0] > flag + 1) or xs[0] == 9",
                json!([["xs[0]>flag+1"], ["xs[0]==9"]]),
            )],
        );
    }
}

#[test]
fn a_condition_on_a_value_names_what_the_value_rests_on() {
    let orders = "class Item(this.price)
class Order(this.items)
def total(o): return o.items.reduce((s, i) -> s + i.price, 0)
i = Item(5)
o = Order([i])
base = 100
limit = base * 2
g = false";
    let changes = [
        "i.price = 250",
        "i.price = 3500",
        "i.price = null",
        "o.items = []",
        "o.items = [i, i, i]",
        "base = 50",
        "base = 2000",
        "base = null",
        "g = true",
    ];
    check_all(
        orders,
        &changes,
        &[
            (
                "total(o) > 200 or (total(o) > 150 and g)",
                json!([["total(o)>200"], ["total(o)>150", "g"]]),
            ),
            (
                "total(o) > limit or (total(o) > 150 and g)",
                json!([["total(o)>limit"], ["total(o)>150", "g"]]),
            ),
            (
                "total(o) > limit or o.items.length > 2",
                json!([["total(o)>limit"], ["total(o)<=limit", "o.items.length>2"]]),
            ),
        ],
    );
    check_all(
        "def less(l, r):
    if l > 3: return r
x = null
y = null",
        &[
            "x = 0", "x = 5", "x = null", "y = 0", "y = 3", "y = 7", "y = null",
        ],
        &[(
            "(less(x, 5) == (y ?? 5)) or (y ?? 3)",
            json!([
                ["less(x,5)==(y??5)"],
                ["less(x,5)!=(y??5)", "y"],
                ["less(x,5)!=(y??5)", "y==null"]
            ]),
        )],
    );
}

#[test]
fn a_condition_that_stands_for_a_value_loses_no_alternative() {
    check_all(
        "def lost(l, r):
    if l > 3: return r
def pick(l, r): return l > 3 ? r : null
flag = false
n = 1
m = 9
t = (n > 3 ? pick(n, m) : lost(m, n)) > flag + 1",
        &[
            "n = 1",
            "n = 5",
            "n = 9",
            "m = 0",
            "m = 2",
            "m = 9",
            "flag = true",
        ],
        &[
            (
                "(t and flag) or n > 3",
                json!([
                    ["(n>3?pick(n,m):lost(m,n))>flag+1", "flag"],
                    ["(n>3?pick(n,m):lost(m,n))<=flag+1", "n>3"],
                    ["(n>3?pick(n,m):lost(m,n))>flag+1", "n>3"]
                ]),
            ),
            (
                "(t or not ((n > 3 ? pick(n, m) : lost(m, n)) > 5)) and m < 1",
                json!([
                    ["(n>3?pick(n,m):lost(m,n))>flag+1", "m<1"],
                    ["n>3", "pick(n,m)<=5", "m<1"],
                    ["n<=3", "lost(m,n)<=5", "m<1"]
                ]),
            ),
        ],
    );
    check_all(
        "class C(this.q, this.v)
c1 = C(5, 9)
c2 = C(1, 2)
def far(): return C.find(k -> k.q > 3).v
if $C.q > 0 and (far() <= 0 or far() in [0, 9]) and c1.q == 9: $C.f = true
else: $C.f = false
if $C.q > 0 and (C.find(k -> k.q > 3).v <= 0 or C.find(k -> k.q > 3).v in [0, 9]) and c1.q == 9: $C.g = true
else: $C.g = false",
        &[
            "c1.q = 1",
            "c1.q = 9",
            "c1.v = 0",
            "c1.v = 5",
            "c1.v = 9",
            "c2.q = 0",
            "c2.q = 7",
        ],
        &[
            (
                "c2.f",
                json!([
                    ["c2.q>0", "far()<=0", "c1.q==9"],
                    ["c2.q>0", "(far() in [0,9])", "c1.q==9"]
                ]),
            ),
            (
                "c2.g",
                json!([
                    ["c2.q>0", "C.find((k)=>k.q>3).v<=0", "c1.q==9"],
                    ["c2.q>0", "(C.find((k)=>k.q>3).v in [0,9])", "c1.q==9"]
                ]),
            ),
        ],
    );
}

#[test]
fn a_value_inside_a_calculation_follows_its_outcome() {
    check_all(
        &format!("{FOUND}\nb = 4\nz = b > 2"),
        &[
            "n = 0", "n = 3", "n = 9", "n = null", "b = 0", "b = 3", "b = null",
        ],
        &[
            (
                "((f(n) > 2) == z) or n == 9",
                json!([["f(n)>2==z"], ["f(n)>2!=z", "n==9"]]),
            ),
            (
                "f(n) + b > 7 or n == 9",
                json!([["f(n)+b>7"], ["f(n)+b<=7", "n==9"]]),
            ),
            (
                "-f(n) < -2 or n == 9",
                json!([["-f(n)<-2"], ["-f(n)>=-2", "n==9"]]),
            ),
        ],
    );
    check_all(
        PICK,
        &PICKED,
        &[(
            "(not pick(n, v)) >= 0 and n == 1",
            json!([["!pick(n,v)>=0", "n==1"]]),
        )],
    );
    check(
        "x = null",
        &[("((x < 5) and (x != null)) or x", json!([["x<5"], ["x"]]))],
    );
}

#[test]
fn a_value_that_shares_no_fact_adds_no_condition() {
    check_all(
        FOUND,
        &OTHER_VALUES,
        &[
            ("f(n) != null or m == 9", json!([["f(n)!=null"], ["m==9"]])),
            ("f(n) > 2 or m == 9", json!([["f(n)>2"], ["m==9"]])),
            ("x or c", json!([["f(n)!=null"], ["c"]])),
            (
                "f(n) > 2 or (f(n) == null and c)",
                json!([["f(n)>2"], ["c"]]),
            ),
        ],
    );
}

#[test]
fn a_value_that_is_read_has_to_be_known() {
    check_all(
        FOUND,
        &VALUES,
        &[
            ("y or n == 9", json!([["y"], ["y!=null", "n==9"]])),
            ("y > 2 or n == 9", json!([["y>2"], ["y!=null", "n==9"]])),
            ("m > 2 or m == 1", json!([[]])),
        ],
    );
    check(
        "n = 6\nx = null",
        &[("x != null or n == 9", json!([["x!=null"]]))],
    );
}

#[test]
fn a_branch_of_a_class_leads_to_the_next_alternative() {
    check_all(
        "class C(this.q)
c1 = C(6)
def f(v): return v == 3 ? v : null
if f($C.q) != null or $C.q == 9: $C.z = true
else: $C.z = false
if f($C.q) > 2 or $C.q == 9: $C.t = true
else: $C.t = false",
        &["c1.q = 0", "c1.q = 3", "c1.q = 9", "c1.q = null"],
        &[
            (
                "c1.z",
                json!([["f(c1.q)!=null"], ["f(c1.q)==null", "c1.q==9"]]),
            ),
            ("c1.t", json!([["f(c1.q)>2"], ["f(c1.q)<=2", "c1.q==9"]])),
        ],
    );
    check_all(
        &format!(
            "{SHOPS}
if best($Shop) != null or limit > 100: $Shop.cheap = true
else: $Shop.cheap = false"
        ),
        &TRADES[..KNOWN_TRADES],
        &[(
            "s1.cheap",
            json!([["best(s1)!=null"], ["best(s1)==null", "limit>100"]]),
        )],
    );
    check_all(
        &format!("{FOUND}\nif f(n) != null or n == 9: ok = true\nelse: ok = false"),
        &VALUES,
        &[("ok", json!([["f(n)!=null"], ["n==9"]]))],
    );
}

#[test]
fn every_member_can_find_the_value() {
    let ways = |found: &str, first: &str, second: &str| {
        let ways = json!([
            [format!("{first}!=null")],
            [format!("{first}==null"), format!("{second}!=null")],
        ]);
        (found.to_owned(), ways)
    };
    for (found, expected) in [
        ways(
            "s.offers.find(o -> o.price < limit)",
            "s1.offers.find((o)=>o.price<limit)",
            "s2.offers.find((o)=>o.price<limit)",
        ),
        ways(
            "(first o in s.offers: o.price < limit)",
            "(first o in s1.offers:o.price<limit)",
            "(first o in s2.offers:o.price<limit)",
        ),
        ways("best(s)", "best(s1)", "best(s2)"),
    ] {
        for goal in [
            format!("any s in Shop: {found} != null"),
            format!("not (all s in Shop: {found} == null)"),
            format!("not (none s in Shop: {found} != null)"),
        ] {
            check_all(SHOPS, &TRADES, &[(&goal, expected.clone())]);
        }
    }
    check_all(
        SHOPS,
        &TRADES,
        &[
            (
                "any s in Shop: best(s)",
                json!([["best(s1)"], ["!best(s1)", "best(s2)"]]),
            ),
            (
                "(any s in Shop: best(s) != null) or limit > 100",
                json!([
                    ["best(s1)!=null"],
                    ["best(s1)==null", "best(s2)!=null"],
                    ["best(s1)==null", "best(s2)==null", "limit>100"]
                ]),
            ),
            (
                "all s in Shop: best(s) != null",
                json!([["best(s1)!=null", "best(s2)!=null"]]),
            ),
        ],
    );
}

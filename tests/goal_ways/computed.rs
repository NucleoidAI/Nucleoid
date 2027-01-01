use serde_json::json;

use super::locals::{holds, listed};
use super::{built, check, check_each, run};

const PICK: &str = "def pick(l, r): return l > 3 ? r : null
n = 9
v = true
b = true";

const ORDER: &str = "class Order(this.open, this.late)
o = Order(true, false)
b = true";

const NONE_OPEN: &str = "Order.find((x)=>x.open)==null";

const NULLABLE: &str = "def lost(l, r):
    if l > 3: return r
n = 5
m = 9
xs = [9, 2]
prices = {tea: 9}
item = \"tea\"";

const COMPUTED: [(&str, &str, &[&str]); 5] = [
    ("lost(n, m)", "lost(n,m)", &["n = 1", "m = 1", "m = -7"]),
    (
        "xs.find(x -> x != 5)",
        "xs.find((x)=>x!=5)",
        &["xs = []", "xs = [5]", "xs = [1]"],
    ),
    (
        "(first x in xs: x != 5)",
        "(first x in xs:x!=5)",
        &["xs = []", "xs = [5]", "xs = [1]"],
    ),
    ("xs[0]", "xs[0]", &["xs = [null]", "xs = []", "xs = [1]"]),
    (
        "prices[item]",
        "prices[item]",
        &[
            "prices.tea = null",
            "prices.tea = 1",
            "prices = [null]\nitem = 0",
        ],
    ),
];

const ORDERED: [(&str, &[&str]); 5] = [
    ("VALUE < 3", &["<3"]),
    ("VALUE <= 0", &["<=0"]),
    ("not (VALUE > 3)", &["<=3"]),
    ("VALUE >= 0 and VALUE < 3", &[">=0", "<3"]),
    ("VALUE > -5 and VALUE < 3", &[">-5", "<3"]),
];

pub(super) fn check_kept(model: &str, goal: &str, changes: &[&str]) {
    let start = built(model);
    let ways = listed(&start, goal);
    assert!(!ways.is_empty(), "{goal} has no way\n{model}");
    for change in changes {
        let mut after = start.clone();
        run(&mut after, change);
        for way in &ways {
            assert!(
                !way.iter().all(|condition| holds(&after, condition)) || holds(&after, goal),
                "{goal}: {way:?} after {change}\n{model}"
            );
        }
    }
}

#[test]
fn a_value_that_can_be_null_by_itself_has_to_be_known_behind_a_rule() {
    for (value, listed) in [
        ("pick(n, v)", "pick(n,v)"),
        ("[v, n][1]", "[v,n][1]"),
        ("half(v)", "half(v)"),
        ("nested(n)", "nested(n)"),
    ] {
        let model = format!(
            "{PICK}\ndef half(l):\n    if l: return 1\ndef nested(l): return pick(l, 1)\nu = b or {value}"
        );
        check(
            &model,
            &[(
                "not u",
                json!([["!b", format!("{listed}!=null"), format!("!{listed}")]]),
            )],
        );
    }
    for (value, listed) in [
        ("Order.find(x -> x.open)", "Order.find((x)=>x.open)"),
        ("(first x in Order: x.open)", "(first x in Order:x.open)"),
        ("(last x in Order: x.open)", "(last x in Order:x.open)"),
    ] {
        check(
            &format!("{ORDER}\nu = b or {value}"),
            &[(
                "not u",
                json!([["!b", format!("{listed}!=null"), format!("!{listed}")]]),
            )],
        );
    }
    check(
        "class O(this.n, this.v)
def pick(l, r): return l > 3 ? r : null
o = O(9, true)
if not (pick($O.n, $O.v) ?? true): $O.t = true",
        &[("o.t", json!([["pick(o.n,o.v)!=null", "!pick(o.n,o.v)"]]))],
    );
}

#[test]
fn a_value_that_is_never_null_needs_no_second_condition() {
    for (value, listed) in [
        ("whole(v)", "!whole(v)"),
        ("both(v)", "!both(v)"),
        ("filled(n)", "!filled(n)"),
    ] {
        let model = format!(
            "{PICK}
def whole(l):
    if l: return 1
    return 0
def both(l):
    if l: return 1
    else: return 0
def filled(l): return pick(l, 1) ?? 0
u = b or {value}"
        );
        check(&model, &[("not u", json!([["!b", listed]]))]);
    }
    for (value, listed) in [
        ("Order.some(x -> x.open)", "!Order.some((x)=>x.open)"),
        ("(count x in Order: x.open)", "!(count x in Order:x.open)"),
        ("[1, n].includes(9)", "![1,n].includes(9)"),
    ] {
        check(
            &format!("{ORDER}\nn = 9\nu = b or {value}"),
            &[("not u", json!([["!b", listed]]))],
        );
    }
    check(
        ORDER,
        &[
            ("Order.filter(x -> x.open) == null", json!([])),
            ("Order.some(x -> x.open) == null", json!([])),
        ],
    );
}

#[test]
fn a_computed_value_can_be_asked_to_be_null() {
    check(
        ORDER,
        &[
            ("Order.find(x -> x.open) == null", json!([[NONE_OPEN]])),
            ("null == Order.find(x -> x.open)", json!([[NONE_OPEN]])),
            ("Order.find(x -> x.open) is null", json!([[NONE_OPEN]])),
            (
                "not (Order.find(x -> x.open) != null)",
                json!([[NONE_OPEN]]),
            ),
            (
                "not (Order.find(x -> x.open) ?? false)",
                json!([
                    ["Order.find((x)=>x.open)!=null", "!Order.find((x)=>x.open)"],
                    [NONE_OPEN]
                ]),
            ),
            ("Order.find(x -> x.late) == null and not b", json!([["!b"]])),
            (
                "Order.find(x -> x.open and x.late) == null and o.late",
                json!([["Order.find((x)=>x.open&&x.late)==null", "o.late"]]),
            ),
        ],
    );
    check(
        PICK,
        &[
            ("pick(n, v) == null", json!([["pick(n,v)==null"]])),
            (
                "(pick(n, v) ?? 7) == 7",
                json!([["pick(n,v)==7"], ["pick(n,v)==null"]]),
            ),
        ],
    );
    check_each(&[
        (
            &format!("{ORDER}\nbusy = Order.find(x -> x.open) != null"),
            "not busy",
            json!([[NONE_OPEN]]),
        ),
        (
            &format!("{ORDER}\nif Order.find(x -> x.open) == null: free = true"),
            "free",
            json!([[NONE_OPEN]]),
        ),
        (
            &format!("{ORDER}\nfree = Order.find(x -> x.open and x.late) == null"),
            "free and o.late and not b",
            json!([["Order.find((x)=>x.open&&x.late)==null", "o.late", "!b"]]),
        ),
        (
            "class O(this.n, this.v)
def pick(l, r): return l > 3 ? r : null
o = O(9, true)
if pick($O.n, $O.v) == null: $O.t = true",
            "o.t",
            json!([["pick(o.n,o.v)==null"]]),
        ),
        (
            "a = null\nn = 1\nif [a, n][0]: t = 1\nelse: t = n",
            "t == 5 and a",
            json!([["![a,n][0]", "n==5", "a"]]),
        ),
        (
            "class D(this.v)
class C(this.r)
d = D(true)
c = C(null)
n = 1
if c.r.v: t = 1
else: t = n",
            "t == 5 and c.r == d",
            json!([
                ["c.r.v==null", "n==5", "c.r==d"],
                ["!c.r.v", "n==5", "c.r==d"]
            ]),
        ),
    ]);
}

#[test]
fn a_computed_null_passes_a_comparison_and_is_ruled_out_beside_it() {
    for (value, listed, changes) in COMPUTED {
        for (test, expected) in ORDERED {
            let conditions: Vec<String> = ["!=null"]
                .iter()
                .chain(expected)
                .map(|end| format!("{listed}{end}"))
                .collect();
            for (rule, goal) in [
                (
                    format!("low = {value} ?? 200"),
                    test.replace("VALUE", "low"),
                ),
                (
                    String::new(),
                    test.replace("VALUE", &format!("({value} ?? 200)")),
                ),
                (
                    format!(
                        "low = false\nif {value} != null and {}: low = true else: low = false",
                        test.replace("VALUE", value)
                    ),
                    "low".to_owned(),
                ),
            ] {
                let model = format!("{NULLABLE}\n{rule}");
                check(&model, &[(&goal, json!([conditions]))]);
                check_kept(&model, &goal, changes);
            }
        }
    }
}

#[test]
fn a_test_that_a_null_fails_needs_no_second_condition() {
    for (value, listed, changes) in COMPUTED {
        let model = format!("{NULLABLE}\nlow = {value} ?? 1");
        for (goal, end) in [("low > 30", ">30"), ("low == 4", "==4")] {
            check(&model, &[(goal, json!([[format!("{listed}{end}")]]))]);
            check_kept(&model, goal, changes);
        }
    }
    for (value, listed) in [
        ("n", "n"),
        ("prices.tea", "prices.tea"),
        ("Order.find(x -> x.open).late", "o.late"),
        ("n@previous", "n@previous"),
    ] {
        let model = format!("{NULLABLE}\n{ORDER}\nn = 7\no.late = 9\nlow = {value} ?? 200");
        check(&model, &[("low < 3", json!([[format!("{listed}<3")]]))]);
    }
}

#[test]
fn a_computed_null_that_meets_the_goal_keeps_its_own_way() {
    let model = format!("{NULLABLE}\nlow = lost(n, m) ?? 2");
    let known = ["lost(n,m)!=null", "lost(n,m)<5"];
    check(
        &model,
        &[
            ("low < 5", json!([known, ["lost(n,m)==null"]])),
            (
                "low < 5 and lost(n, m) < 5",
                json!([known, ["lost(n,m)==null", "lost(n,m)<5"]]),
            ),
            ("lost(n, m) < 5", json!([["lost(n,m)<5"]])),
        ],
    );
    for goal in ["low < 5", "low < 5 and lost(n, m) < 5", "lost(n, m) < 5"] {
        check_kept(&model, goal, &["n = 1", "m = 1"]);
        let mut after = built(&model);
        run(&mut after, "n = 1");
        assert!(holds(&after, goal), "{goal}");
    }
}

#[test]
fn a_value_stays_unknown_only_where_an_undefined_one_passes_too() {
    for (test, expected) in [
        ("o.r.m < 1", json!([["!(o.r.m<1)", "o.r.v"]])),
        ("o.r.m >= 0", json!([["!(o.r.m>=0)", "o.r.v"]])),
        (
            "o.r.m > 1",
            json!([["o.r.m==null", "o.r.v"], ["!(o.r.m>1)", "o.r.v"]]),
        ),
        (
            "o.r.m == 1",
            json!([["o.r.m==null", "o.r.v"], ["o.r.m!=1", "o.r.v"]]),
        ),
        (
            "o.r.m",
            json!([["o.r.m==null", "o.r.v"], ["!o.r.m", "o.r.v"]]),
        ),
    ] {
        let model = format!(
            "class Ring()
o = Ring()
o.r = null
s = null
if {test}: s = false
else if o.r.v: s = true"
        );
        check(&model, &[("s", expected)]);
    }
}

#[test]
fn a_test_against_a_word_is_one_condition() {
    check_each(&[
        ("flag = true", "flag is True", json!([["(flag is True)"]])),
        ("flag = false", "flag is True", json!([["(flag is True)"]])),
        ("flag = \"True\"", "flag is True", json!([[]])),
        ("flag = true", "flag is not True", json!([[]])),
        (
            "flag = \"True\"",
            "flag is not True",
            json!([["(flag is not True)"]]),
        ),
        ("flag = true", "True is flag", json!([[]])),
        ("flag = false", "True is flag", json!([["flag==True"]])),
        ("flag = false", "flag == True", json!([["flag==True"]])),
    ]);
}

#[test]
fn a_word_that_names_nothing_is_decided_as_its_text() {
    for (chosen, other) in [("True", "False"), ("FAST", "SLOW")] {
        let model = format!("flag = true\nanswer is {chosen} if flag else {other}");
        for (goal, expected) in [
            ("answer == \"yes\"".to_owned(), json!([])),
            (format!("answer == \"{other}\""), json!([["!flag"]])),
            (format!("answer != \"{chosen}\""), json!([["!flag"]])),
            (
                format!("answer in [\"{other}\", \"x\"]"),
                json!([["!flag"]]),
            ),
            (format!("answer is {other}"), json!([["!flag"]])),
            ("not answer".to_owned(), json!([])),
            ("answer == null".to_owned(), json!([])),
            ("answer".to_owned(), json!([[]])),
        ] {
            check(&model, &[(&goal, expected)]);
        }
    }
}

#[test]
fn a_word_that_names_a_value_is_worked_back_like_the_name() {
    let mode = "mode is FAST if flag else SLOW";
    check_each(&[
        (
            &format!("flag = true\nFAST = \"go\"\n{mode}"),
            "mode == \"stop\"",
            json!([["FAST==\"stop\""]]),
        ),
        (
            &format!("flag = true\nFAST = \"go\"\n{mode}"),
            "mode == \"SLOW\"",
            json!([["FAST==\"SLOW\""], ["!flag"]]),
        ),
        (
            &format!("flag = true\nn = 1\nFAST = \"go\" if n > 3 else \"wait\"\n{mode}"),
            "mode == \"go\"",
            json!([["n>3"]]),
        ),
    ]);
}

#[test]
fn a_throw_gives_no_way() {
    check(
        "prices = {tea: 3, cake: 5}
item = \"cake\"
price = prices[item] ?? throw \"no price for \" + item",
        &[
            (
                "price < 5",
                json!([["prices[item]!=null", "prices[item]<5"]]),
            ),
            ("price == null", json!([])),
            (
                "price > 6 or item == \"tea\"",
                json!([["prices[item]>6"], ["prices[item]!=null", "item==\"tea\""]]),
            ),
        ],
    );
    check(
        "a = 4\nb = a > 3 ? a : throw \"small\"",
        &[("b > 5", json!([["a>5"]])), ("b < 3", json!([]))],
    );
}

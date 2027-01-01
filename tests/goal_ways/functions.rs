use serde_json::{Value as Json, json};

use super::readable::check_all;
use super::{built, check, run};

const FACTS: &str = "xs = [1, 2]
n = 1
w = 0
s = false
low = w < 8";

const STEPS: [&str; 6] = ["w = 9", "w = 7", "w = 6", "w = 0", "s = true", "s = false"];

const PLACES: &str = "class C(this.q)
c1 = C(1)
w = C(2)
s = false
low = w.q < 8
limit = 3
def pick(o): return o";

const PLACE_STEPS: [&str; 8] = [
    "w.q = 9",
    "w.q = 7",
    "s = true",
    "s = false",
    "limit = 9",
    "limit = 5",
    "c1.q = 30",
    "w = c1",
];

fn named(text: &str, name: &str) -> String {
    text.replace("NAME", name)
}

fn check_hidden(facts: &str, steps: &[&str], rows: &[(&str, &str, Json)]) {
    for (model, goal, expected) in rows {
        for name in ["w", "other"] {
            check_all(
                &format!("{facts}\n{}", named(model, name)),
                steps,
                &[(&named(goal, name), expected.clone())],
            );
        }
    }
}

#[test]
fn a_function_reads_the_global_behind_its_own_name() {
    check_hidden(
        FACTS,
        &STEPS,
        &[
            (
                "def seek(NAME): return s and xs.some(j -> j < w)",
                "seek(5) and low",
                json!([["seek(5)", "w<8"]]),
            ),
            (
                "def seek(NAME): return s and [1].map(j -> w)[0] > 1",
                "seek(5) and low",
                json!([["seek(5)", "w<8"]]),
            ),
            (
                "def inner(k): return s and w > k
def seek(NAME): return inner(NAME)",
                "seek(5) and low",
                json!([["seek(5)", "w<8"]]),
            ),
            (
                "def inner(k): return s and w > k
def seek(NAME):
    NAME = NAME + 1
    return inner(NAME)",
                "seek(5) and low",
                json!([["seek(5)", "w<8"]]),
            ),
            (
                "def outer(v): return [5].some(NAME -> [6].some(j -> s and w > j))",
                "outer(1) and low",
                json!([["outer(1)", "w<8"]]),
            ),
            (
                "def inner(k): return s and w > k
def seek(v):
    try: throw 5
    catch NAME: return inner(v)",
                "seek(5) and low",
                json!([["seek(5)", "w<8"]]),
            ),
            (
                "class C(this.q)
c1 = C(5)
def inner(k): return s and w > k
def seek(v):
    for NAME in C:
        if inner(NAME.q): return true
    return false",
                "seek(1) and low",
                json!([["seek(1)", "w<8"]]),
            ),
        ],
    );
}

#[test]
fn a_method_or_constructor_reads_the_global_behind_its_own_name() {
    check_hidden(
        FACTS,
        &STEPS,
        &[
            (
                "class M(this.k):
    def act(NAME): return s and [NAME].some(j -> w > j)
m = M(1)",
                "m.act(5) and low",
                json!([["m.act(5)", "w<8"]]),
            ),
            (
                "class A(NAME): this.up = s and [NAME].some(j -> w > j)",
                "A(5).up and low",
                json!([["A(5).up", "w<8"]]),
            ),
            (
                "class A(this.k)
$A.up = s and [1].some(NAME -> [NAME].some(j -> w > j))",
                "A(5).up and low",
                json!([["A(5).up", "w<8"]]),
            ),
            (
                "tools = { read: NAME -> s and [NAME].some(j -> w > j) }",
                "tools.read(5) and low",
                json!([["tools.read(5)", "w<8"]]),
            ),
        ],
    );
}

#[test]
fn a_function_reads_the_global_behind_the_name_of_a_member() {
    check_hidden(
        FACTS,
        &STEPS,
        &[
            (
                "def late(v): return s and w > v",
                "(any NAME in [5]: late(NAME)) and low",
                json!([["late(5)", "w<8"]]),
            ),
            (
                "class M(this.k):
    def act(v): return s and w > v
m = M(1)",
                "(any NAME in [5]: m.act(NAME)) and low",
                json!([["m.act(5)", "w<8"]]),
            ),
            (
                "class D(this.p):
    def ok(): return s and w > this.p",
                "(any NAME in [5]: D(NAME).ok()) and low",
                json!([["D(5).ok()", "w<8"]]),
            ),
            (
                "tools = { read: v -> s and w > v }",
                "(any NAME in [5]: tools.read(NAME)) and low",
                json!([["tools.read(5)", "w<8"]]),
            ),
            (
                "ready = false",
                "(any NAME in [n, 5]: [1].some(j -> s and w > j)) and low",
                json!([["[1].some((j)=>s&&w>j)", "w<8"]]),
            ),
        ],
    );
}

#[test]
fn a_condition_keeps_the_global_of_a_function() {
    check_hidden(
        "xs = [1, 2]
n = 1
w = 9
c = false",
        &["w = 0", "w = 1", "w = 9", "c = true", "xs = [20]"],
        &[(
            "ready = false",
            "(any NAME in [n, 5]: xs.some(j -> j > w)) and c",
            json!([["xs.some((j)=>j>w)", "c"]]),
        )],
    );
    for name in ["w", "other"] {
        let goal = named(
            "goal = c and (any NAME in [1]: xs.some(j -> j > w))\n",
            name,
        );
        let model = format!("xs = [1, 2]\nc = false\n{goal}");
        check(&model, &[("goal", json!([["c", "xs.some((j)=>j>w)"]]))]);
        for (step, holds) in [("w = 0\nc = true", true), ("w = 5\nc = true", false)] {
            let shown = run(
                &mut built(&model),
                &format!("{step}\n[goal, xs.some(j -> j > w)]"),
            );
            assert_eq!(shown, json!([holds, holds]), "{step}\n{model}");
        }
        let error = built(&model)
            .run(&format!(
                "{}|> ways",
                named("(any NAME in [1]: xs.some(j -> j > w)) ", name)
            ))
            .unwrap_err();
        assert_eq!(error.message(), "w is not defined", "{model}");
    }
}

#[test]
fn a_condition_keeps_the_object_that_a_function_reaches() {
    check_hidden(
        PLACES,
        &PLACE_STEPS,
        &[
            (
                "def inner(k): return s and w.q > k.q",
                "(any NAME in [c1]: inner(NAME)) and low",
                json!([["inner(c1)", "w.q<8"]]),
            ),
            (
                "def inner(k): return s and w.q > k.q
def seek(NAME): return inner(NAME)",
                "seek(c1) and low",
                json!([["seek(c1)", "w.q<8"]]),
            ),
        ],
    );
    for (goal, shown) in [
        (
            "not C.some(NAME -> pick(NAME).q > 9 + limit)",
            "!C.some((NAME)=>pick(NAME).q>9+limit)",
        ),
        (
            "not C.some(NAME -> [NAME][0].q > 9 + limit)",
            "!C.some((NAME)=>[NAME][0].q>9+limit)",
        ),
        (
            "xs.every(x -> none NAME in C: pick(NAME).q > 9 + limit)",
            "xs.every((x)=>(none NAME in C:pick(NAME).q>9+limit))",
        ),
    ] {
        for name in ["w", "other"] {
            check_all(
                &format!("{PLACES}\nxs = [1]"),
                &PLACE_STEPS,
                &[(
                    &format!("{} and limit > 8", named(goal, name)),
                    json!([[named(shown, name), "limit>8"]]),
                )],
            );
        }
    }
}

#[test]
fn a_condition_names_the_instance_that_a_function_reads() {
    let model = "class C(this.q)
rows = [[1, 2]]
pairs = [[7, 1]]
$C.big = $C.q > 7 or rows.some(([a, b]) -> a > $C.q)
$C.wide = $C.q > 7 or pairs.some(([a, b], k) -> b > $C.q)
c1 = C(5)";
    check_all(
        model,
        &[
            "c1.q = 0",
            "c1.q = 9",
            "c1.q = 5",
            "rows = [[9, 1]]",
            "pairs = [[1, 9]]",
        ],
        &[
            (
                "c1.big",
                json!([["c1.q>7"], ["c1.q!=null", "rows.some(([a,b])=>a>c1.q)"]]),
            ),
            (
                "c1.wide",
                json!([["c1.q>7"], ["c1.q!=null", "pairs.some(([a,b],k)=>b>c1.q)"]]),
            ),
        ],
    );
}

#[test]
fn an_object_keeps_its_name_beside_a_parameter_of_the_same_name() {
    let orders = "class Order(this.day)
p = Order(2)
o = Order(5)
$Order.first = not Order.some(o -> o.day < $Order.day)
$Order.gift = $Order.first and $Order.day > 3
near = 1
pairs = [[1, 2], [6, 3]]
$Order.fit = $Order.day > 7 or pairs.some(([o, k]) -> k > near + 2 and o > $Order.day)
$Order.lone = $Order.day > 7 or (exactly near o in Order: o.day > $Order.day + 3)";
    let days = [
        "o.day = 1",
        "o.day = 4",
        "p.day = 9",
        "p.day = 4",
        "p.day = 0",
        "near = 0",
        "pairs = [[9, 9]]",
    ];
    check_all(
        orders,
        &days,
        &[
            (
                "o.gift",
                json!([["!Order.some((o2)=>o2.day<o.day)", "o.day>3"]]),
            ),
            (
                "p.gift",
                json!([["!Order.some((o)=>o.day<p.day)", "p.day>3"]]),
            ),
            (
                "o.fit",
                json!([
                    ["o.day>7"],
                    ["o.day!=null", "pairs.some(([o2,k])=>k>near+2&&o2>o.day)"]
                ]),
            ),
            (
                "o.lone",
                json!([
                    ["o.day>7"],
                    ["o.day!=null", "(exactly near o2 in Order:o2.day>o.day+3)"]
                ]),
            ),
        ],
    );
    check_all(
        "class Order(this.day)
p = Order(2)
o = Order(5)
o2 = Order(7)
near = 1
all_near = all k in Order: (at most near o in Order: o.day < k.day)",
        &["near = 2", "near = 0", "o.day = 1", "p.day = 9"],
        &[(
            "all_near",
            json!([[
                "(at most near o in Order:o.day<p.day)",
                "(at most near o3 in Order:o3.day<o.day)",
                "(at most near o in Order:o.day<o2.day)"
            ]]),
        )],
    );
}

#[test]
fn a_label_keeps_its_name() {
    check_all(
        "class A(this.w)
limit = 7",
        &["limit = 20", "limit = 15", "limit = 16"],
        &[(
            "any w in [5]: A(w = w + limit).w > 20",
            json!([["A(w=5+limit).w>20"]]),
        )],
    );
}

#[test]
fn a_function_reads_the_instance_of_the_rule_and_not_the_new_object() {
    for receiver in ["this", "$D"] {
        for maker in [
            format!("class A(n): this.up = [1].some(j -> s and {receiver}.q > 3)\n$D.z = A(t).up"),
            format!(
                "class M(this.k):\n    def act(n): return [1].some(j -> s and {receiver}.q > 3)\nm = M(1)\n$D.z = m.act(t)"
            ),
            format!("tools = {{ act: n -> s and {receiver}.q > 3 }}\n$D.z = tools.act(t)"),
        ] {
            let model =
                format!("s = false\nt = 3\nclass D(this.q)\n{maker}\nd1 = D(1)\nlow = d1.q < 8");
            check(&model, &[("d1.z and low", json!([["d1.z", "d1.q<8"]]))]);
        }
    }
}

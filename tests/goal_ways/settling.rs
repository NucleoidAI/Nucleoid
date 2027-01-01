use serde_json::json;

use super::{ORDERS, built, check, check_each, run, ways};

#[test]
fn a_held_condition_is_listed_once_the_way_moves_what_it_reads() {
    check(
        "room = 30\ncozy = room > 18 and room < 25",
        &[
            ("cozy", json!([["room>18", "room<25"]])),
            ("room < 25 and room > 18", json!([["room<25", "room>18"]])),
        ],
    );
    check(
        "x = true\na = x\nb = not x",
        &[("a and b", json!([])), ("a or b", json!([[]]))],
    );
    check(
        "a = true\nb = true",
        &[
            ("not (a or b)", json!([["!a", "!b"]])),
            ("a and not b", json!([["!b"]])),
        ],
    );
    check(
        "stock = 9\nshelf = stock > 4\nsale = stock < 3 and shelf",
        &[
            ("sale", json!([])),
            ("shelf and stock < 6", json!([["stock>4", "stock<6"]])),
        ],
    );
}

#[test]
fn a_held_condition_is_listed_also_when_its_statement_runs_before_the_move() {
    let siren = "fire = false
armed = true
if fire and armed: siren = true
if fire: armed = false";
    check(siren, &[("siren", json!([["fire", "armed"]]))]);
    let sounds = run(&mut built(siren), "fire = true\n[siren, armed]");
    assert_eq!(sounds, json!([true, false]));
}

#[test]
fn ways_that_cannot_hold_or_ask_for_more_are_dropped() {
    check(
        "x = 1",
        &[
            ("x > 5 and x < 3", json!([])),
            ("x == \"a\" and x == \"b\"", json!([])),
            ("x == 5 and x == \"5\"", json!([["x==5", "x==\"5\""]])),
            ("x > 5 and x > 3", json!([["x>5"]])),
            ("x > 5 or x > 3", json!([["x>3"]])),
            ("x == 4 and x > 3", json!([["x==4"]])),
            ("x == 4 and x != 3", json!([["x==4"]])),
            ("x > 5 and x != null", json!([["x>5"]])),
            ("x > 9 and x or x > 7", json!([["x>7"]])),
        ],
    );
    check(
        "a = 1\nb = 2",
        &[
            ("a > b and b > a", json!([])),
            ("a > b and a >= b", json!([["a>b"]])),
            ("a > b and b < a", json!([["a>b"]])),
            ("a > b or a >= b", json!([["a>=b"]])),
        ],
    );
}

#[test]
fn a_text_below_a_constant_need_not_be_empty() {
    let model = "x = \"c\"";
    check(
        model,
        &[
            ("not x and x < \"b\"", json!([["!x", "x<\"b\""]])),
            ("x < \"b\" and not x", json!([["x<\"b\"", "!x"]])),
            ("x < \"b\" or not x", json!([["x<\"b\""], ["!x"]])),
            ("x < \"b\" and x", json!([["x<\"b\"", "x"]])),
        ],
    );
    let below = run(&mut built(model), "x = \"a\"\n[x < \"b\", not x]");
    assert_eq!(below, json!([true, false]));
}

#[test]
fn a_step_is_taken_back_once_the_way_moves_its_support() {
    check(
        ORDERS,
        &[
            ("o.gold", json!([["c.vip"]])),
            (
                "o.customer == d and o.gold",
                json!([["o.customer==d", "o.customer.vip"]]),
            ),
            (
                "o.gold and o.customer == d",
                json!([["o.customer.vip", "o.customer==d"]]),
            ),
            ("o.customer == c and o.gold", json!([["c.vip"]])),
        ],
    );
    check(
        "class Item(this.ok)\na = Item(false)\nb = Item(false)\nbag = [a]\nfull = true",
        &[
            (
                "(all i in bag: i.ok) and bag.length > 1",
                json!([["(all i in bag:i.ok)", "bag.length>1"]]),
            ),
            (
                "(all i in bag: i.ok) and not full",
                json!([["a.ok", "!full"]]),
            ),
        ],
    );
}

#[test]
fn a_moved_reference_touches_what_rests_on_the_same_property_of_any_object() {
    let cells = "class D(this.v)
every D.y = .v
class C(this.r)
every C.x = .r.v
d1 = D(false)
d2 = D(false)
c1 = C(d1)";
    check(
        cells,
        &[
            (
                "c1.r == d2 and c1.x and not d2.y",
                json!([["c1.r==d2", "c1.r.v", "!d2.v"]]),
            ),
            ("c1.x and not d2.y", json!([["d1.v"]])),
        ],
    );
    let writing = "class D(this.v)
class C(this.r)
d1 = D(true)
d2 = D(true)
c1 = C(d1)
a = false
if a: c1.r.v = false";
    check(
        writing,
        &[
            (
                "c1.r == d2 and a and d2.v",
                json!([["c1.r==d2", "a", "d2.v"]]),
            ),
            ("a and d2.v", json!([["a"]])),
            ("a and d1.v", json!([["a", "d1.v"]])),
        ],
    );
    let totals = "class D(this.w)
class C(this.r)
d1 = D(1)
d2 = D(9)
c1 = C(d1)
total = c1.r.w * 2";
    check(
        totals,
        &[(
            "c1.r == d2 and d2.w > 5 and total < 9",
            json!([["c1.r==d2", "d2.w>5", "total<9"]]),
        )],
    );
}

#[test]
fn a_conclusion_that_would_be_taken_back_is_asked_by_itself() {
    let chosen = "t0 = false
if b: t0 = true
if t0: t1 = \"A\"
else: t1 = \"C\"";
    for now in ["true", "false"] {
        check(
            &format!("b = {now}\n{chosen}"),
            &[("t1 == \"B\" and t0", json!([["t1==\"B\"", "t0"]]))],
        );
    }
    check(
        "class O(this.b)
o = O(false)
o.t = false
if $O.b: $O.t = true
if $O.t: $O.s = \"A\"
else: $O.s = \"C\"",
        &[
            ("o.s == \"B\" and o.t", json!([["o.s==\"B\"", "o.t"]])),
            ("o.s == \"A\" and o.t", json!([["o.b"]])),
        ],
    );
}

#[test]
fn an_unknown_value_that_a_way_makes_known_is_judged_again() {
    let unknown = "p = false\nq = null\nr = false\nx = p and q != 0";
    check_each(&[
        (
            &format!("{unknown}\nif x or p: t = true"),
            "t",
            json!([["p"]]),
        ),
        (
            &format!("{unknown}\nif not x and p: t = true"),
            "t",
            json!([["p"]]),
        ),
        (
            &format!("{unknown}\nt = x or p"),
            "t",
            json!([["p", "q!=null"]]),
        ),
        (
            &format!("{unknown}\nif x or r: t = true"),
            "t and p",
            json!([["p", "q!=0"], ["r", "p"]]),
        ),
        (
            &format!("{unknown}\nif x or r: t = true"),
            "t and q == 5",
            json!([["p", "q==5"], ["r", "q==5"]]),
        ),
        (
            "class O(this.p, this.q)
every O.x = .p and .q != 0
if $O.x or $O.p: $O.t = true
o = O(false, null)",
            "o.t",
            json!([["o.p"]]),
        ),
    ]);
}

#[test]
fn every_statement_that_can_assign_a_fact_can_disturb_it() {
    for disturbing in [
        "if a: b = false",
        "{\n    if a: b = false\n}",
        "if a:\n    { b = false }",
        "if a:\n    for i in [1]: b = false",
        "if a:\n    together:\n        b = false",
        "if a: b &&:= false",
        "if a: b = not b",
        "if a: reset()",
        "if a:\n    if c: b = false",
        "if not a: c = 5 else: b = false",
    ] {
        let model = format!("a = false\nb = true\nc = true\ndef reset(): b = false\n{disturbing}");
        assert_eq!(ways(&model, "a and b"), json!([["a", "b"]]), "{model}");
        assert_eq!(ways(&model, "a"), json!([["a"]]), "{model}");
    }
    let harmless = "a = false\nb = true\nc = true\ndef reset(): c = false\nif a: reset()";
    check(harmless, &[("a and b", json!([["a"]]))]);
    check(
        "a = 1\nb = true\ndef f(v):\n    b = v < 5\n    return v\nd = f(a)",
        &[
            ("a > 8 and b", json!([["a>8", "b"]])),
            ("d > 8 and b", json!([["d>8", "b"]])),
        ],
    );
    check(
        "class Log(this.entry):\n    b = false\na = false\nb = true\nif a: Log(1)",
        &[("a and b", json!([["a", "b"]]))],
    );
}

#[test]
fn a_later_statement_that_gives_another_value_has_to_stay_out() {
    let risk = |score: u32| {
        format!("score = {score}\nif score > 500: risk = \"low\"\nif score > 700: risk = \"none\"")
    };
    check(
        &risk(300),
        &[
            ("risk == \"none\"", json!([["score>700"]])),
            ("risk == \"low\"", json!([["score>500", "score<=700"]])),
        ],
    );
    check(&risk(600), &[("risk == \"low\"", json!([[]]))]);
    check_each(&[
        (
            "a = false\nb = true\nif a: t = 1\nif b: t = 2",
            "t == 1",
            json!([["a"]]),
        ),
        (
            "a = false\nif a: t = 1\nif a and true: t = 2",
            "t == 1",
            json!([["t==1"]]),
        ),
        (
            "a = false\nb = false\nif a: t = true\nif a or b: t = true",
            "t",
            json!([["a"], ["b"]]),
        ),
        (
            "class O(this.paid, this.sent)
if $O.paid: $O.status = \"paid\"
if $O.sent: $O.status = \"sent\"
o = O(false, false)",
            "o.status == \"paid\" and o.sent",
            json!([["o.status==\"paid\"", "o.sent"]]),
        ),
    ]);
}

#[test]
fn a_fact_that_may_not_be_read_wins_no_race() {
    let race = |value: &str| {
        format!("a = null\nx = null\nlamp = null\nif a: lamp = false\nif x: lamp = {value}")
    };
    let through = "a = null\nw = null\nx = w\nlamp = null
if a: lamp = false\nif x: lamp = x < 5 or a";
    let beside = "a = null\nb = false\nx = null\nlamp = null
if a: lamp = false\nif x: lamp = b or a";
    check_each(&[
        (&race("x < 5 or a"), "lamp", json!([["x", "x<5"], ["lamp"]])),
        (
            &race("not (x > 5 and not a)"),
            "lamp",
            json!([["x", "x<=5"], ["lamp"]]),
        ),
        (
            &race("x < 5 ? true : a"),
            "lamp",
            json!([["x", "x<5"], ["x>=5", "a"]]),
        ),
        (through, "lamp", json!([["w", "w<5"], ["lamp"]])),
        (beside, "lamp", json!([["x", "b"], ["x", "a"]])),
    ]);
}

#[test]
fn a_step_that_contradicts_itself_hides_no_other_way() {
    check(
        "open = true\non = 0\ncap = null\nif on: cap = on",
        &[
            ("not cap", json!([["!cap"]])),
            (
                "not (cap and open) and on >= cap",
                json!([["!cap", "on>=cap"], ["!open", "on>=cap"]]),
            ),
        ],
    );
}

#[test]
fn only_the_condition_names_a_standing_statement() {
    check(
        "a = false\nx = 0\ny = 0\nif a: x = 1\nif a: y = 2",
        &[("y == 2", json!([["a"]])), ("x == 1", json!([["x==1"]]))],
    );
}

#[test]
fn a_statement_that_reads_what_it_sets_is_followed_only_when_it_gives_one_answer() {
    check(
        "stock = 9\nordered = false\nif stock < 5 and not ordered: ordered = true",
        &[
            ("ordered", json!([["stock<5"]])),
            ("ordered and stock > 2", json!([["stock<5", "stock>2"]])),
        ],
    );
    check(
        "step = false\nlevel = 0\nif step and level < 5: level = level + 1",
        &[("level == 5", json!([["level==5"]]))],
    );
    check(
        "a = false\ns = false\nif a: s = true else if s: s = false",
        &[("s", json!([["s"]]))],
    );
}

#[test]
fn the_last_assignment_in_a_branch_wins() {
    check_each(&[
        (
            "a = false\nb = false\nif a:\n    t = 1\n    if b: t = 2",
            "t == 1",
            json!([["a"]]),
        ),
        (
            "a = false\nb = true\nif a:\n    t = 1\n    if b: t = 2",
            "t == 1",
            json!([["a", "!b"]]),
        ),
        (
            "a = false\nb = false\nif a:\n    if b: t = 2\n    t = 1",
            "t == 2",
            json!([["t==2"]]),
        ),
        (
            "class Lamp(this.on)
class Room(this.lamp, this.wish)
if $Room.wish: $Room.lamp.on = true
l1 = Lamp(false)
l2 = Lamp(false)
r1 = Room(l1, false)",
            "l1.on",
            json!([["r1.wish"]]),
        ),
        (
            "class Lamp(this.on)
class Room(this.lamp, this.wish)
if $Room.wish: $Room.lamp.on = true
l1 = Lamp(false)
l2 = Lamp(false)
r1 = Room(l1, false)",
            "r1.lamp == l2 and l2.on",
            json!([["r1.lamp==l2", "l2.on"]]),
        ),
    ]);
}

#[test]
fn calls_are_judged_as_the_statement_that_holds_them() {
    let spoiled = "e = true
a = false
b = null
def g(v):
    e = v
    return not v
if e or b: s = true";
    check(
        spoiled,
        &[
            ("g(false) and a", json!([["g(false)&&a"]])),
            ("a or g(false)", json!([["a||g(false)"]])),
        ],
    );
    check(
        &format!("{spoiled}\nr = a and g(false)"),
        &[("r", json!([["a"]]))],
    );
    check(
        "last = 0
def keep(v):
    last = v
    return v > 5
x = 1
ok = keep(x)",
        &[
            ("ok", json!([["ok"]])),
            ("keep(x)", json!([["keep(x)"]])),
            ("keep(x) and last < 3", json!([["keep(x)&&last<3"]])),
        ],
    );
}

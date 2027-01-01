use serde_json::json;

use super::{check, check_each, follow, ways};

const CUPS: &str = "class Cup(this.size)
c1 = Cup(1)
c2 = Cup(1)
x = 1
seen = 0
big = any c in Cup: c.size > 4
if $Cup.size > 4: seen = $Cup.size";

const REORDERS: &str = "class Reorder(this.item, this.open)
class Item(this.stock)
if $Item.stock < 5: Reorder($Item, true)
bolt = Item(9)
busy = any r in Reorder: r.open
pending = false
if $Reorder.open: pending = true";

const PEOPLE: &str = "class Person(this.age)
ann = Person(4)
bob = Person(5)
a = false";

#[test]
fn a_goal_that_changes_what_it_reads_is_one_condition() {
    check(
        CUPS,
        &[
            (
                "Cup(x).size > 3 and Cup.length < 3",
                json!([["Cup(x).size>3&&Cup.length<3"]]),
            ),
            (
                "Cup(x).size > 3 and [c.size for c in Cup].length < 3",
                json!([["Cup(x).size>3&&Cup.map((c)=>c.size).length<3"]]),
            ),
            (
                "Cup(x).size > 3 and (none c in Cup: c.size > 4)",
                json!([["Cup(x).size>3&&(none c in Cup:c.size>4)"]]),
            ),
            (
                "Cup(x).size > 3 and seen < 4",
                json!([["Cup(x).size>3&&seen<4"]]),
            ),
            (
                "Cup(x).size > 3 and not big",
                json!([["Cup(x).size>3&&!big"]]),
            ),
        ],
    );
    let writing = "a = false
x = 6
s1 = 2
e0 = null
e2 = false
e3 = true
s3 = null
def g0(v):
    e0 = v
    return v
def g3(v):
    e3 = v
    return not v
if (a or s1) and e3: s3 = true";
    check(
        writing,
        &[(
            "g0((x in [1, 2, 4]) or a) and g3(e2)",
            json!([["g0((x in [1,2,4])||a)&&g3(e2)"]]),
        )],
    );
}

#[test]
fn a_stored_query_follows_what_its_goal_changes_and_compares() {
    follow(
        "mode = true
low = 1
high = 1
orders = 0
level = mode ? low : high
if level == 1: orders = 1
orders = 0
def start():
    mode = false
    return orders > 0",
        "start()",
        &[
            ("", json!([["start()"]])),
            ("low = 2", json!([[]])),
            ("high = 3", json!([["start()"]])),
        ],
    );
    follow(
        "stock = 0
base = 0
level = 0
orders = 0
def fill(amount):
    level = base + 1
    return amount
filled = fill(stock)
if level == 1: orders = 1
level = 1
orders = 0
def deliver(amount):
    stock = amount
    return orders > 0",
        "deliver(1)",
        &[
            ("", json!([["deliver(1)"]])),
            ("level = 0", json!([[]])),
            ("base = 5", json!([["deliver(1)"]])),
        ],
    );
    follow(
        "class Cart()
cart = Cart()
open = true
busy = false
done = false
if $Cart.packed and open: $Cart.sent = true
if busy: done = cart.sent
def close():
    open = false
    return true",
        "done or (close() and busy)",
        &[
            ("", json!([["done||close()&&busy"]])),
            ("delete cart", json!([["done||close()&&busy"]])),
        ],
    );
}

#[test]
fn a_goal_that_changes_nothing_it_reads_is_split() {
    let cups = "class Cup(this.size)\nc1 = Cup(1)\nx = 1\ny = 2";
    let sized = "x = 1\ndef f(v): return { size: v }";
    check_each(&[
        (
            cups,
            "Cup(x).size > 3 and x < 9",
            json!([["Cup(x).size>3", "x<9"]]),
        ),
        (
            cups,
            "Cup(x).size > 3 and y > 1 and x < 9",
            json!([["Cup(x).size>3", "x<9"]]),
        ),
        (
            sized,
            "f(x).size > 3 and x < 9",
            json!([["f(x).size>3", "x<9"]]),
        ),
    ]);
}

#[test]
fn a_function_that_assigns_a_variable_is_worked_through_where_it_runs_once() {
    let late = |rest: &str| {
        format!(
            "def late(v):
    age = v - 3
    return age > 0
def old(v):
    age = v - 9
    return age > 0
def big(v): return v > 3
x = 1
y = 1
b = true
{rest}"
        )
    };
    let asks = |rest: &str, goal: &str, expected| {
        assert_eq!(ways(&late(rest), goal), expected, "{goal}\n{rest}");
    };
    asks("if late(x): alarm = true", "alarm", json!([["late(x)"]]));
    asks("bad = b and late(x)", "bad", json!([["b", "late(x)"]]));
    asks("", "b and late(x)", json!([["late(x)"]]));
    asks(
        "if big(x) and big(y): alarm = true",
        "alarm",
        json!([["big(x)", "big(y)"]]),
    );
    for twice in [
        "late(x) and late(y)",
        "late(x) or old(y)",
        "late(late(x))",
        "(any v in [x, y]: late(v))",
        "[x, y].every(v => late(v))",
    ] {
        asks(
            &format!("if {twice}: alarm = true"),
            "alarm",
            json!([["alarm"]]),
        );
        asks(&format!("bad = b and {twice}"), "bad", json!([["bad"]]));
        assert_eq!(ways(&late(""), twice).as_array().map(Vec::len), Some(1));
    }
}

#[test]
fn a_variable_that_another_statement_assigns_too_is_not_worked_through() {
    let model = "def late(v):
    age = v - 3
    return age > 0
def big(v):
    last = v
    return v > 3
def none(v): return false
x = 1
y = 1
if late(x): alarm = true";
    follow(
        model,
        "alarm",
        &[
            ("", json!([["late(x)"]])),
            ("if big(y): warn = true", json!([["late(x)"]])),
            ("if big(x) and y > 3: last = 0", json!([["late(x)"]])),
            ("if none(y): warn = true", json!([["late(x)"]])),
            (
                "def none(v):\n    age = 1\n    return false",
                json!([["alarm"]]),
            ),
            ("def none(v): return false", json!([["late(x)"]])),
            ("if y > 3: age = 9", json!([["alarm"]])),
        ],
    );
    for second in ["if late(y): warn = true", "warn = late(y)", "age = y"] {
        let expected = if second == "age = y" {
            json!([["late(x)"]])
        } else {
            json!([["alarm"]])
        };
        assert_eq!(
            ways(&format!("{model}\n{second}"), "alarm"),
            expected,
            "{second}"
        );
    }
    let rule = format!("{model}\nwarn = y > 0 and late(y)");
    assert_eq!(ways(&rule, "warn"), json!([["warn"]]));
    follow(
        "class Order(this.days)
def late(v):
    age = v - 3
    return age > 0
if late($Order.days): $Order.late = true
a = Order(1)",
        "a.late",
        &[
            ("", json!([["late(a.days)"]])),
            ("b = Order(1)", json!([["a.late"]])),
        ],
    );
}

#[test]
fn a_function_whose_assignment_runs_a_statement_it_depends_on_is_not_worked_through() {
    let plain = "level = 0
loud = false
x = 1
def lift(v):
    level = v
    return loud
if lift(x): alarm = true";
    let woken = format!("{plain}\nif level > 2: loud = true");
    assert_eq!(ways(plain, "alarm"), json!([["lift(x)"]]));
    assert_eq!(ways(&woken, "alarm"), json!([["alarm"]]));
    check(
        "a = false
b = false
e1 = false
e2 = true
s2 = false
def g1(v):
    e1 = v
    return v
def g2(v):
    e2 = v
    return e1
if e1: s2 = false else: s2 = g2(a)
if b: s4 = g1(e2)",
        &[("s2", json!([["s2"]]))],
    );
}

#[test]
fn a_statement_whose_condition_assigns_the_fact_is_not_worked_through() {
    let model = |second: &str| {
        format!(
            "x = 0
light = false
quiet = false
def dim(v):
    light = false
    return v
def same(v): return v
if x: light = true
if {second}(x): quiet = true"
        )
    };
    assert_eq!(ways(&model("same"), "light"), json!([["x"]]));
    assert_eq!(ways(&model("dim"), "light"), json!([["light"]]));
    check(
        "class P(this.r)
class Q(this.v)
q1 = Q(true)
q2 = Q(false)
p1 = P(q2)
p2 = P(q1)
x = 0
u = false
def g(v):
    q2.v = false
    return u
if g($P.r):
    $P.s = true
else if x:
    $P.r.v = true",
        &[("p1.r.v", json!([["p1.r.v"]]))],
    );
}

#[test]
fn a_function_that_is_passed_by_name_counts_as_called() {
    let shop = |rest: &str| {
        format!(
            "total = 0
limit = 5
flag = false
x = 1
def fill(v):
    total = v
    return v > 3
def late(v): return v > 3 and limit > 2
def apply(f, v): return f(v)
add = v => {{ total = v }}
same = fill
{rest}"
        )
    };
    for call in [
        "fill(9)",
        "[9].map(fill)",
        "[9].map(add)",
        "[9].map(same)",
        "[9].map(v => fill(v))",
        "apply(fill, 9)",
        "apply(add, 9)",
        "apply(same, 9)",
    ] {
        let model = shop(&format!("if flag: {call}"));
        let expected = json!([["flag", "total<5"]]);
        assert_eq!(ways(&model, "flag and total < 5"), expected, "{call}");
    }
    for call in ["late(x)", "[x].some(late)", "apply(late,x)"] {
        let goal = format!("{call} and limit < 10");
        assert_eq!(ways(&shop(""), &goal), json!([[call, "limit<10"]]));
    }
    for call in [
        "fill(x)",
        "[x].some(fill)",
        "[x].some(same)",
        "apply(fill, x)",
    ] {
        let model = shop(&format!("if {call} and total < 5: alarm = true"));
        assert_eq!(ways(&model, "alarm"), json!([["alarm"]]), "{call}");
    }
}

#[test]
fn a_statement_that_creates_an_instance_touches_its_population() {
    check(
        REORDERS,
        &[
            (
                "bolt.stock < 5 and Reorder.length == 0",
                json!([["bolt.stock<5", "Reorder.length==0"]]),
            ),
            (
                "bolt.stock < 5 and (none r in Reorder: r.open)",
                json!([["bolt.stock<5", "(none r in Reorder:r.open)"]]),
            ),
            (
                "bolt.stock < 5 and not busy",
                json!([["bolt.stock<5", "!(any r in Reorder:r.open)"]]),
            ),
            (
                "bolt.stock < 5 and not pending",
                json!([["bolt.stock<5", "!pending"]]),
            ),
            ("any r in Reorder: r.open", json!([])),
            ("busy", json!([])),
            ("Reorder.length > 0", json!([])),
        ],
    );
    check(
        &format!("{REORDERS}\nReorder(bolt, false)"),
        &[
            ("any r in Reorder: r.open", json!([["Reorder[0].open"]])),
            (
                "bolt.stock < 5 and Reorder[0].open",
                json!([["bolt.stock<5", "Reorder[0].open"]]),
            ),
        ],
    );
}

#[test]
fn a_statement_that_removes_instances_touches_their_population() {
    for removing in [
        "Person.remove(bob)",
        "Person.findOrCreate({ age: 9 })",
        "Person.clear()",
        "\n    delete bob.age\n    delete bob",
    ] {
        let model = format!("{PEOPLE}\nif a: {removing}");
        for (goal, kept) in [
            ("a and Person.length == 2", "Person.length==2"),
            (
                "a and (any p in Person: p.age == 5)",
                "(any p in Person:p.age==5)",
            ),
        ] {
            assert_eq!(ways(&model, goal), json!([["a", kept]]), "{goal}\n{model}");
        }
    }
}

#[test]
fn an_object_that_a_branch_makes_or_binds_is_another_one() {
    let notes = |rest: &str| {
        format!(
            "class Note(this.text)
class Box(this.note)
a = false
b = true
n = Note(\"y\")
m = Note(\"z\")
{rest}"
        )
    };
    let made = notes("if a: n = Note(\"x\")");
    let bound = notes("if a: n = m\nr = n.text == \"y\"\nbox = Box(n)");
    let woken = notes("if $Note.text == \"x\": b = false\nif a: n = Note(\"x\")");
    check_each(&[
        (
            &made,
            "a and n.text == \"y\"",
            json!([["a", "n.text==\"y\""]]),
        ),
        (
            &made,
            "a and Note.length == 2",
            json!([["a", "Note.length==2"]]),
        ),
        (&woken, "a and b", json!([["a", "b"]])),
        (
            &bound,
            "a and n.text == \"y\"",
            json!([["a", "n.text==\"y\""]]),
        ),
        (&bound, "a and r", json!([["a", "n.text==\"y\""]])),
        (&bound, "n == m", json!([["a"]])),
        (
            &bound,
            "a and box.note.text == \"w\"",
            json!([["a", "Note[0].text==\"w\""]]),
        ),
    ]);
    let alarm = "class Alarm(this.level)
x = 3
if x > 5: alarm = Alarm(\"high\") else: alarm = Alarm(\"low\")";
    check(
        alarm,
        &[
            (
                "x > 5 and alarm.level == \"low\"",
                json!([["x>5", "alarm.level==\"low\""]]),
            ),
            (
                "alarm.level == \"high\"",
                json!([["Alarm[0].level==\"high\""]]),
            ),
        ],
    );
}

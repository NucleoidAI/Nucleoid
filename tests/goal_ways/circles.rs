use std::num::NonZeroU64;

use serde_json::{Value as Json, json};

use super::{built, check, follow, run, type_error};

const DOOR: &str = "door = false
key = false
go = false
if key: door = true";

fn declared_around(acting: &str, before: &str, goal: &str) -> [String; 2] {
    let query = format!("plan = {goal} |> ways");
    [
        format!("{before}\n{query}\n{acting}"),
        format!("{before}\nplan = []\n{acting}\n{query}"),
    ]
}

fn answers(model: &str, goal: &str) -> Json {
    let mut runtime = built(model);
    let fresh = run(&mut runtime.clone(), &format!("{goal} |> ways"));
    assert_eq!(run(&mut runtime, "plan"), fresh, "{goal}\n{model}");
    fresh
}

#[test]
fn a_statement_that_acts_on_an_answer_is_not_worked_through() {
    for acting in [
        "if go and plan[0][0] == \"key\": key = true",
        "if go and plan.length > 0: key = true",
        "if go and plan[0].length > 0: door = true",
    ] {
        for model in declared_around(acting, DOOR, "door") {
            assert_eq!(answers(&model, "door"), json!([["key"]]), "{model}");
        }
    }
    let mut runtime = built(&format!(
        "{DOOR}\nplan = door |> ways\nif go and plan[0][0] == \"key\": key = true"
    ));
    assert_eq!(
        run(&mut runtime, "go = true\n[plan, key, door]"),
        json!([[[]], true, true])
    );
}

#[test]
fn an_answer_does_not_decide_which_path_counts() {
    let shop = "day = 2\nwarm = true\nopen = false";
    let acting = "if (day == 3 or plan[0].length == 1) and (warm or plan.length > 1): open = true
else: open = plan[0].length == 1";
    let goal = "(day == 3 and open)";
    for model in declared_around(acting, shop, goal) {
        assert_eq!(answers(&model, goal), json!([["day==3"]]), "{model}");
    }
}

#[test]
fn a_fact_that_becomes_a_rule_on_the_answer_is_judged_anew() {
    let rooms = "class Room(this.clean)\na = Room(false)\nready = false";
    let acting = "if (all r in Room: r.clean) and (plan.length > 1 or a.clean): ready = true";
    for model in declared_around(acting, rooms, "(a.clean or ready)") {
        let expected = json!([["a.clean"], ["a.clean!=null", "ready"]]);
        assert_eq!(answers(&model, "(a.clean or ready)"), expected, "{model}");
    }
    follow(
        "paid = null
known = false
odd = false
def noted(value):
    note := value
    return note",
        "known and paid and not odd",
        &[
            ("", json!([["known", "paid"]])),
            ("odd = known and needs == [[]] and noted(known)", json!([])),
            ("odd = false", json!([["known", "paid"]])),
        ],
    );
}

#[test]
fn what_a_goal_assigns_itself_is_not_read_from_outside() {
    let post = "item = 6
paid = null
sent = false
def send(value):
    sent = true
    return value or sent";
    let unknown = json!([["send(paid)"], ["send(paid)==null", "!paid"]]);
    for (goal, expected) in [
        ("send(item == 1)", json!([[]])),
        ("(send(paid) ?? not paid)", unknown),
    ] {
        for model in declared_around("log = plan.length > 0", post, goal) {
            assert_eq!(answers(&model, goal), expected, "{model}");
        }
    }
}

#[test]
fn what_a_statement_on_the_answer_assigns_too_is_read_from_outside() {
    let post = "item = 6
open = true
sent = false
def send(value):
    sent = true
    return value or sent
def note(value):
    sent = value
    return sent
def repeat(value):
    sent = value
    return value";
    for (acting, goal, expected) in [
        (
            "log = send(plan.length > 0)",
            "send(item == 1)",
            "send(item==1)",
        ),
        (
            "log = note(plan[0].length == 1)",
            "note(true)",
            "note(true)",
        ),
        (
            "log = repeat(open or plan[0].length > 0)",
            "repeat(sent)",
            "repeat(sent)",
        ),
    ] {
        for model in declared_around(acting, post, goal) {
            assert_eq!(answers(&model, goal), json!([[expected]]), "{model}");
        }
    }
}

#[test]
fn a_fact_that_only_an_answer_moves_is_asked_by_itself() {
    let room = "a = false\nb = false\nready = false";
    for condition in ["b and plan.length > 0", "a and plan.length > 0"] {
        let acting = format!("if {condition}: ready = true");
        for model in declared_around(&acting, room, "(a or ready)") {
            let expected = json!([["a"], ["a!=null", "ready"]]);
            assert_eq!(answers(&model, "(a or ready)"), expected, "{model}");
        }
    }
}

#[test]
fn a_goal_that_moves_what_its_own_answer_rests_on_is_one_condition() {
    let stock = "stock = 0
orders = 0
def deliver(n):
    stock = n
    return orders > 0";
    let acting = "if stock > 3 and plan[0].length > 0: orders = 1";
    for (goal, expected) in [
        ("deliver(9)", json!([["deliver(9)"]])),
        ("(orders > 0)", json!([["orders>0"]])),
    ] {
        for model in declared_around(acting, stock, goal) {
            assert_eq!(answers(&model, goal), expected, "{model}");
        }
    }
}

#[test]
fn a_null_that_an_answer_decides_is_not_heard() {
    let post = "sent = false
note = null
tone = 1
def send():
    sent = true
    return true";
    for (acting, expected) in [
        (
            "if sent and plan == [[]] and note > 3: loud = true",
            json!([[]]),
        ),
        (
            "met = plan == [[]]\nif sent and met and note > 3: loud = true",
            json!([[]]),
        ),
        (
            "if sent and tone > 3: loud = true\nif sent and plan == [[]]: tone = null",
            json!([[]]),
        ),
        (
            "met = plan == [[]]\nif sent and note > 3: loud = true",
            json!([["send()"]]),
        ),
        (
            "needs = tone > 3 |> ways\nif sent and needs.length > 0 and note > 3: loud = true",
            json!([["send()"]]),
        ),
    ] {
        for model in declared_around(acting, post, "send()") {
            assert_eq!(answers(&model, "send()"), expected, "{model}");
        }
    }
}

#[test]
fn a_null_beside_an_answer_that_it_cannot_reach_is_heard() {
    let model = "sent = false
seen = false
note = null
def send():
    sent = true
    return true
def look():
    seen = true
    return true
peek = look() |> ways
if sent and peek == [[]] and note > 3: loud = true";
    follow(
        model,
        "send()",
        &[
            ("", json!([["send()"]])),
            ("note = 1", json!([[]])),
            ("note = null", json!([["send()"]])),
        ],
    );
    assert_eq!(run(&mut built(model), "done = send()\ndone"), json!(null));
}

#[test]
fn a_declaration_of_the_goal_can_change_an_answer_on_which_a_statement_acts() {
    let model = "sent = true
def quiet(value):
    copy = value
    return not copy
plan = quiet(sent) |> ways
if plan == [[]]: sent = false
else: sent = true
sent = false";
    let mut runtime = built(model);
    assert_eq!(
        run(
            &mut runtime,
            "[plan, (quiet(sent) |> ways), quiet(sent), sent]"
        ),
        json!([[[]], [[]], true, false])
    );
    assert_eq!(
        run(&mut runtime, "calm = quiet(sent)\n[plan, calm, sent]"),
        json!([[["quiet(sent)"]], false, true])
    );
}

#[test]
fn stored_queries_do_not_judge_each_other_by_what_they_read_last() {
    let goal = "send(sent) or send(not sent)";
    let mut runtime = built(&format!(
        "sent = false
note = 5
def send(v):
    sent = v
    return v
plan = {goal} |> ways
other = send(note > 3) |> ways
if send(other.length > 1): loud = true
delete sent
sent = false"
    ));
    let answers = run(&mut runtime, &format!("[plan, ({goal} |> ways)]"));
    assert_eq!(answers, json!([[[]], [[]]]));
}

#[test]
fn the_order_of_statements_does_not_rest_on_what_an_answer_read_last() {
    let shop = "sale = null\nopen = false\nwarm = false";
    let acting = "if not sale: warm = true
else if plan: warm = sale
if sale: warm = false
else: warm = true
sale = false
open = true";
    let goal = "((open and warm) == false)";
    let expected = json!([["!open", "open==false"], ["open", "warm==false"]]);
    for model in declared_around(acting, shop, goal) {
        assert_eq!(answers(&model, goal), expected, "{model}");
    }
}

#[test]
fn an_answer_that_rests_on_itself_through_a_rule_is_a_circular_dependency() {
    let stock = "stock = 0\norders = 0";
    let query = "plan = orders > 0 |> ways";
    let acting = "if stock > 3 and count > 0: orders = 1";
    let count = "count = plan.length";
    let asked = "more = plan.length > 0 |> ways\ncount = more.length";
    for model in [
        format!("{stock}\n{query}\n{count}\n{acting}"),
        format!("{stock}\n{acting}\n{query}\n{count}"),
        format!("{stock}\n{query}\n{asked}\n{acting}"),
    ] {
        assert_eq!(type_error(&model), "Circular Dependency", "{model}");
    }
}

#[test]
fn a_statement_may_read_an_answer_and_what_its_goal_moves() {
    let shipping = "class Order(this.shipped, this.paid)
o = Order(false, true)
alert = \"\"
def ship(order):
    order.shipped = true
    return order.paid";
    let query = "plan = ship(o) |> ways\nblocked = plan.length == 0";
    let acting = "if o.shipped and blocked: alert = \"no\"";
    for model in [
        format!("{shipping}\n{query}\n{acting}"),
        format!("{shipping}\nblocked = false\n{acting}\n{query}"),
    ] {
        follow(
            &model,
            "ship(o)",
            &[
                ("", json!([[]])),
                ("o.paid = false", json!([["ship(o)"]])),
                ("o.shipped = true", json!([["ship(o)"]])),
                ("o.paid = true", json!([[]])),
            ],
        );
        assert_eq!(
            run(&mut built(&model), "[plan, blocked, alert]"),
            json!([[[]], false, ""])
        );
    }
}

#[test]
fn a_goal_reads_a_stored_answer_like_any_other_fact() {
    let sending = "class Order(this.paid, this.stocked)
every Order.sent = .paid and .stocked
o = Order(false, false)
plan = o.sent |> ways
if plan[0][0] == \"o.paid\": o.paid = true
ready = plan == [[]]";
    check(
        sending,
        &[
            ("o.sent", json!([["o.stocked"]])),
            ("plan == [[]]", json!([["plan==[[]]"]])),
            ("ready and o.paid", json!([["plan==[[]]", "o.paid"]])),
            ("not ready", json!([[]])),
        ],
    );
    follow(
        sending,
        "ready",
        &[
            ("", json!([["plan==[[]]"]])),
            ("o.stocked = true", json!([[]])),
        ],
    );
    check(
        "open = false
armed = false
plan = open |> ways
if armed and plan.length == 1: open = true
alarm = armed and plan.length == 1",
        &[
            ("open", json!([["open"]])),
            ("alarm", json!([["armed", "plan.length==1"]])),
        ],
    );
}

#[test]
fn a_goal_that_has_changed_nothing_is_judged_by_its_present_value() {
    let noting = "stock = 2
seen = 1
open = false
plan = (true or seen > 3) |> ways
def note(n):
    seen = n
    return true
if plan == [[]]: open = true";
    for (goal, expected) in [
        ("stock > 0 or note(5) and open", json!([[]])),
        ("note(5) and open", json!([["note(5)&&open"]])),
        (
            "stock > 3 and note(5) and open",
            json!([["stock>3&&note(5)&&open"]]),
        ),
        (
            "stock > 3 or note(5) and open",
            json!([["stock>3||note(5)&&open"]]),
        ),
    ] {
        follow(
            noting,
            goal,
            &[("", expected.clone()), ("seen = 5", expected)],
        );
    }
}

#[test]
fn an_answer_that_has_read_nothing_is_an_answer_too() {
    let noting = "stock = 2
seen = 1
open = false
def note(n):
    seen = n
    return true";
    let goal = "stock > 3 and note(5) and open";
    let (divided, whole) = (json!([["stock>3"]]), json!([["stock>3&&note(5)&&open"]]));
    for (model, plan) in [
        ("plan = []\nif plan == [[]]: open = true", "plan"),
        (
            "class Desk(this.plan)
desk = Desk([])
if desk.plan == [[]]: open = true",
            "desk.plan",
        ),
        (
            "class Desk(this.plan)
desk = Desk([])
if any Desk.plan == [[]]: open = true",
            "desk.plan",
        ),
    ] {
        let asked = format!("{plan} = (true or seen > 3) |> ways");
        follow(
            &format!("{noting}\n{model}\nopen = true"),
            goal,
            &[
                ("", divided.clone()),
                (&asked, whole.clone()),
                (&format!("{plan} = []"), divided.clone()),
                (&asked, whole.clone()),
                (&format!("delete {plan}"), divided.clone()),
            ],
        );
    }
}

#[test]
fn a_change_settles_before_a_stored_query_answers() {
    let steps = 80;
    let facts: Vec<String> = (0..=steps).map(|step| format!("x{step} = false")).collect();
    let chain: Vec<String> = (0..steps)
        .map(|step| format!("if x{step}: x{} = true", step + 1))
        .collect();
    let mut runtime = built(&format!(
        "{}\nplan = x{steps} |> ways\n{}",
        facts.join("\n"),
        chain.join("\n")
    ));
    assert_eq!(run(&mut runtime, "plan"), json!([["x0"]]));
    runtime.set_step_limit(NonZeroU64::new(1_000));
    assert_eq!(run(&mut runtime, "x0 = true\nplan"), json!([[]]));

    let half_done = "item = 1
flag = false
seen = 0
known = false
open = false
def taken(value):
    if value == null: throw \"no item\"
    return value
def turn():
    flag = true
    return flag and open";
    follow(
        &format!(
            "{half_done}
plan = turn() |> ways
known = item != null
if flag and known: seen = taken(item)"
        ),
        "turn()",
        &[
            ("", json!([["turn()"]])),
            ("item = null", json!([["turn()"]])),
            ("item = 2", json!([["turn()"]])),
            ("open = true", json!([[]])),
        ],
    );
}

#[test]
fn a_model_that_turns_its_answer_against_itself_does_not_settle() {
    for goal in ["x |> ways", "x ? [[]] : []"] {
        let mut runtime = built(&format!(
            "x = true
plan = {goal}
if plan == [[]]: x = false
else: x = true"
        ));
        runtime.set_step_limit(NonZeroU64::new(1_000_000));
        let error = runtime.run("x = true").unwrap_err();
        assert_eq!(error.message(), "Propagation did not settle", "{goal}");
    }
}

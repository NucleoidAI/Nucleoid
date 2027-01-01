use serde_json::{Value as Json, json};

use super::{built, run};

const SHOP: &str = "class Order(this.day, this.items)
p = Order(1, [1, 5])
o = Order(9, [2, 3])
q = Order(4, [7])
near = 2
def gap(o, than): return o - than";

pub(super) fn asked(model: &str, (parameters, arguments): (&str, &str), goal: &str) -> Json {
    let query = format!("def asked({parameters}): return ({goal}) |> ways\nasked({arguments})");
    run(&mut built(model), &query)
}

#[test]
fn a_binder_gives_way_to_a_name_that_its_condition_uses() {
    for (goal, condition) in [
        (
            "exactly near o in Order: gap(o = o.day, than = p.day) > 3",
            "(exactly near o2 in Order:gap(o=o2.day,than=o.day)>3)",
        ),
        (
            "exactly near o in Order: (those j in o.items, o in p.items: o > j + p.day).length > 0",
            "(exactly near o2 in Order:(those j in o2.items,o3 in o.items:o3>j+o.day).length>0)",
        ),
        (
            "exactly near o in Order: o.day > p.day or (all r in o.items, o in Order: o.day > p.day)",
            "(exactly near o2 in Order:o2.day>o.day||(all r in o2.items:(all o3 in Order:o3.day>o.day)))",
        ),
        (
            "exactly near o in Order: (exactly near x in o.items: x > p.day)",
            "(exactly near o2 in Order:(exactly near x in o2.items:x>o.day))",
        ),
        (
            "exactly near o in Order: (exactly o.day x in Order: x.day > p.day)",
            "(exactly near o2 in Order:(exactly o2.day x in Order:x.day>o.day))",
        ),
        (
            "exactly near o in Order: (all consecutive x, y in o.items: y > x + p.day)",
            "(exactly near o2 in Order:(all consecutive x,y in o2.items:y>x+o.day))",
        ),
    ] {
        assert_eq!(
            asked(SHOP, ("p", "o"), goal),
            json!([[condition]]),
            "{goal}"
        );
    }
}

#[test]
fn a_binder_gives_way_to_a_list_that_only_a_local_name_holds() {
    for (goal, condition) in [
        (
            "exactly 1 l in xs: l > k.p + 4",
            "(exactly 1 l2 in xs:l2>l[0].p+4)",
        ),
        (
            "(those l in xs: l > k.p + 4).length > 0",
            "(those l2 in xs:l2>l[0].p+4).length>0",
        ),
        (
            "(first l in xs: l > k.p + 4) == 7",
            "(first l2 in xs:l2>l[0].p+4)==7",
        ),
        (
            "any consecutive l, m in xs: m > l + k.p + 4",
            "(any consecutive l2,m in xs:m>l2+l[0].p+4)",
        ),
        (
            "exactly 1 l in xs: m.length > l + k.p",
            "(exactly 1 l2 in xs:m.length>l2+l[0].p)",
        ),
        ("exactly 1 l in xs: l > 7", "(exactly 1 l in xs:l>7)"),
    ] {
        let model = format!(
            "xs = [1, 5]
def asked(l, m, k): return ({goal}) |> ways
def outer(r): return asked([r], [r, r], r)"
        );
        assert_eq!(
            run(&mut built(&model), "outer({ p: 1 })"),
            json!([[condition]]),
            "{goal}"
        );
    }
}

#[test]
fn a_new_name_of_a_binder_is_used_nowhere_else() {
    let counted = format!("{SHOP}\no2 = 1");
    for (model, signature, goal, condition) in [
        (
            counted.as_str(),
            ("p", "o"),
            "exactly near o in Order: o.day > p.day",
            "(exactly near o3 in Order:o3.day>o.day)",
        ),
        (
            SHOP,
            ("p", "o"),
            "(those o in Order, o2 in Order: o.day > p.day).length > 1",
            "(those o3 in Order,o2 in Order:o3.day>o.day).length>1",
        ),
        (
            SHOP,
            ("p, o2", "o, [5, 6]"),
            "(those o in Order, j in o2: o.day > p.day).length > 1",
            "(those o3 in Order,j in [5,6]:o3.day>o.day).length>1",
        ),
        (
            SHOP,
            ("p", "Order(5, [2])"),
            "exactly near Order in p.items: Order > p.day",
            "(exactly near Order2 in Order[3].items:Order2>Order[3].day)",
        ),
        (
            SHOP,
            ("f", "gap"),
            "exactly near gap in q.items: f(gap, 1) > near",
            "(exactly near gap2 in q.items:gap(gap2,1)>near)",
        ),
    ] {
        assert_eq!(
            asked(model, signature, goal),
            json!([[condition]]),
            "{goal}"
        );
    }
    let plan = format!(
        "{SHOP}
class Plan(this.least):
    this.needs = (exactly near plan in q.items: plan > this.least) |> ways
plan = Plan(9)"
    );
    assert_eq!(
        run(&mut built(&plan), "plan.needs"),
        json!([["(exactly near plan2 in q.items:plan2>plan.least)"]])
    );
}

#[test]
fn a_binder_hides_the_parameter_of_its_name() {
    assert_eq!(
        asked(
            SHOP,
            ("k", "p"),
            "exactly near k in Order: k.day > k.next.day"
        ),
        json!([["(exactly near k in Order:k.day>k.next.day)"]])
    );
}

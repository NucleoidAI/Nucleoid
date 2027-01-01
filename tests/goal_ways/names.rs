use std::num::NonZeroU64;

use serde_json::{Value as Json, json};

use super::{built, check, check_each, follow, run};

const LOANS: &str = "class Loan(this.income)
every Loan.approved = .income > 5000
every Loan.missing = .approved |> ways";

const ADDRESSES: &str = "class Address(this.ok)
every Address.missing = .ok |> ways
class Person(this.name)
ann = Person(\"Ann\")
ann.address = Address(false)
home = []
home.push(ann.address)";

fn both(name: &str) -> Json {
    json!([[[name]], [[name]]])
}

fn check_named(model: &str, goal: &str, steps: &[(&str, &[(&str, &str)])]) {
    let mut runtime = built(model);
    for (step, places) in steps {
        run(&mut runtime, step);
        for (place, name) in *places {
            let asked = format!("[{place}.missing, {place}.{goal} |> ways]");
            assert_eq!(
                run(&mut runtime, &asked),
                both(name),
                "{place} after {step}"
            );
        }
    }
}

#[test]
fn an_instance_without_a_name_is_called_by_its_place() {
    check_named(
        &format!("{LOANS}\nteam = [Loan(1), Loan(2), Loan(3), Loan(4)]"),
        "approved",
        &[
            (
                "team.length",
                &[
                    ("team[0]", "Loan[0].income>5000"),
                    ("team[3]", "Loan[3].income>5000"),
                ],
            ),
            (
                "Loan.remove(team[0])",
                &[
                    ("team[1]", "Loan[0].income>5000"),
                    ("team[2]", "Loan[1].income>5000"),
                    ("team[3]", "Loan[2].income>5000"),
                ],
            ),
            (
                "Loan.removeWhere(l => l.income == 3)",
                &[
                    ("team[1]", "Loan[0].income>5000"),
                    ("team[3]", "Loan[1].income>5000"),
                ],
            ),
            (
                "first = Loan(5)",
                &[
                    ("team[3]", "Loan[1].income>5000"),
                    ("first", "first.income>5000"),
                ],
            ),
            (
                "delete Loan[0].income\ndelete Loan[0].approved\ndelete Loan[0].missing\ndelete Loan[0]",
                &[("team[3]", "Loan[0].income>5000")],
            ),
            (
                "Loan.clear()\nteam.push(Loan(6))",
                &[("team[4]", "Loan[0].income>5000")],
            ),
        ],
    );
}

#[test]
fn a_name_that_holds_another_object_is_not_used_for_it() {
    check_named(
        &format!("{LOANS}\none = Loan(1)\ntwo = Loan(2)\nxs = []\nxs.push(one)\nxs.push(two)"),
        "approved",
        &[
            (
                "xs.length",
                &[
                    ("xs[0]", "one.income>5000"),
                    ("xs[1]", "two.income>5000"),
                    ("one", "one.income>5000"),
                ],
            ),
            (
                "one = two",
                &[
                    ("xs[0]", "Loan[0].income>5000"),
                    ("xs[1]", "two.income>5000"),
                    ("one", "two.income>5000"),
                ],
            ),
            (
                "two = 5",
                &[
                    ("xs[0]", "Loan[0].income>5000"),
                    ("xs[1]", "Loan[1].income>5000"),
                ],
            ),
        ],
    );
    check_named(
        ADDRESSES,
        "ok",
        &[
            (
                "home.length",
                &[
                    ("ann.address", "ann.address.ok"),
                    ("home[0]", "ann.address.ok"),
                ],
            ),
            ("ann.address = null", &[("home[0]", "Address[0].ok")]),
        ],
    );
    check_named(
        ADDRESSES,
        "ok",
        &[("ann = 5", &[("home[0]", "Address[0].ok")])],
    );
}

#[test]
fn a_name_that_nothing_has_defined_yet_is_asked_to_be_known() {
    follow(
        "open = false\nm = 1\nbig = open and (n > 3 or m > 3)",
        "big",
        &[
            ("", json!([["open", "n>3"], ["open", "n!==null", "m>3"]])),
            (
                "n = null",
                json!([["open", "n>3"], ["open", "n!=null", "m>3"]]),
            ),
            ("n = 0", json!([["open", "n>3"], ["open", "m>3"]])),
            ("open = true", json!([["n>3"], ["m>3"]])),
            ("m = 5", json!([[]])),
        ],
    );
}

#[test]
fn a_name_that_nothing_has_defined_yet_does_not_hold() {
    follow(
        "count = 0\nif count: open = true",
        "not open",
        &[
            ("", json!([["!open"]])),
            ("count = 0", json!([["!open"]])),
            ("count = 1", json!([["!open"]])),
            ("open = false", json!([[]])),
            ("delete open", json!([["!open"]])),
            ("count = 0", json!([["!open"]])),
        ],
    );
}

#[test]
fn a_rule_declared_later_names_what_is_there() {
    check_named(
        "class Loan(this.income)
every Loan.approved = .income > 5000
one = Loan(1)
xs = [Loan(2)]",
        "approved",
        &[(
            "every Loan.missing = .approved |> ways",
            &[("one", "one.income>5000"), ("xs[0]", "Loan[1].income>5000")],
        )],
    );
}

#[test]
fn an_enum_member_is_a_constant() {
    let light = "enum Light:
    RED
    GREEN
x = false
light = Light.GREEN if x else Light.RED";
    check(
        light,
        &[
            ("light == Light.GREEN", json!([["x"]])),
            ("light != Light.RED", json!([["x"]])),
            ("light in [Light.GREEN]", json!([["x"]])),
        ],
    );
    let order = "enum Status:
    OPEN
    SHIPPED
class Order(this.sent)
o = Order(false)";
    check_each(&[
        (
            &format!("{order}\nevery Order.status = Status.SHIPPED if .sent else Status.OPEN"),
            "o.status == Status.SHIPPED",
            json!([["o.sent"]]),
        ),
        (
            &format!("{order}\no.status = Status.OPEN"),
            "o.status == Status.SHIPPED",
            json!([["o.status==Status.SHIPPED"]]),
        ),
        (
            &format!("{order}\no.status = Status.OPEN"),
            "o.status in [Status.SHIPPED]",
            json!([["(o.status in [Status.SHIPPED])"]]),
        ),
    ]);
}

#[test]
fn an_arrival_costs_the_same_however_many_there_are() {
    let assigning = |asked: &str| {
        format!(
            "class Loan(this.income)
def scored(income):
    seen = income
    return income > 5000
def rated(income):
    rate = 0.2 if income > 3000 else 0.1
    return income * (1 - rate)
every Loan.missing = {asked} |> ways"
        )
    };
    let calling = "class Loan(this.income)
def large(income): return income > 5000
if large($Loan.income): $Loan.approved = true
every Loan.missing = .approved |> ways";
    for model in [
        LOANS.to_owned(),
        assigning("scored($Loan.income)"),
        assigning("rated($Loan.income) > 4000"),
        calling.to_owned(),
    ] {
        let mut runtime = built(&format!("{model}\nloan = Loan(1)"));
        runtime.set_step_limit(NonZeroU64::new(1_000_000));
        let mut spent = |first: usize| {
            let arrivals: Vec<String> = (first..first + 100)
                .map(|index| format!("loan{index} = Loan(1)"))
                .collect();
            runtime.run(&arrivals.join("\n")).unwrap();
            runtime.step_usage().unwrap().spent()
        };
        let (early, late) = (spent(0), spent(100));
        assert_eq!(early, late, "{model}");
    }
}

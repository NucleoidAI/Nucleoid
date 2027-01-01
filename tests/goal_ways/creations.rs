use serde_json::json;

use super::{built, check, follow, run, ways};

const STEP: &str = "class Step(this.n)";

const BOX: &str = "class Step(this.n)
class Box(v):
    this.step = Step(v)";

const TWIN: &str = "record = { level: 9 }
def twin(o): return [{ id: o.id, n: { level: 9 } }, o]";

#[test]
fn a_goal_that_makes_an_object_follows_the_rules_of_its_class() {
    let ready = format!("{STEP}\nready = false");
    follow(
        &ready,
        "Step(5).far > 3 and ready",
        &[
            ("$Step.far = $Step.n", json!([["ready"]])),
            ("every Step.far = .n - 4", json!([])),
            ("every Step.far = .n - 1", json!([["ready"]])),
            ("delete $Step.far", json!([])),
            (
                "if $Step.n > 4: $Step.far = 9",
                json!([["Step(5).far>3&&ready"]]),
            ),
        ],
    );
    let next = format!("{STEP}\ndef next(n): return Step(n).n > 4");
    follow(
        &next,
        "next(5)",
        &[
            ("next(1)", json!([[]])),
            ("if $Step.n > 3: $Step.n = 1", json!([])),
        ],
    );
}

#[test]
fn an_unknown_value_that_a_new_object_reads_is_heard() {
    let made = "limit = null
class Jump(this.n) extends Step
def next(n):
    Jump(n)
    return true";
    let started = "limit = null
seen = 0
def next(n):
    seen = n
    return true
if seen > 3: Step(9)";
    for model in [made, started] {
        follow(
            &format!("{STEP}\n{model}"),
            "next(5)",
            &[
                ("seen = 0", json!([[]])),
                (
                    "if limit or $Step.n > 90: $Step.far = true",
                    json!([["next(5)"]]),
                ),
                ("limit = 3", json!([[]])),
                ("limit = null", json!([["next(5)"]])),
                (
                    "delete $Step.far\nif limit ?? $Step.n > 90: $Step.far = true",
                    json!([["next(5)"]]),
                ),
            ],
        );
    }
}

#[test]
fn an_instance_that_the_goal_makes_is_new_wherever_it_is_kept() {
    let model = format!(
        "{BOX}
{TWIN}
cup = Step(9)
limit = 7
flag = false
def lift(o):
    o.n = 4
    return true"
    );
    for (value, goal, way) in [
        ("5", "NEW.n > 3 and lift(cup) and flag", "flag"),
        (
            "1",
            "any s in [NEW]: s.n > limit",
            "(any s in [NEW]:s.n>limit)",
        ),
        (
            "record",
            "twin(NEW).distinct().length < 2 and record.level < 3",
            "twin(NEW).distinct().length<2 | record.level<3",
        ),
        (
            "5",
            "[NEW, cup].distinct().length > 1 and cup.n < 3",
            "[NEW,cup].distinct().length>1 | cup.n<3",
        ),
    ] {
        for new in [format!("Step({value})"), format!("Box({value}).step")] {
            let way = way.replace("NEW", &new);
            let way: Vec<&str> = way.split(" | ").collect();
            let goal = goal.replace("NEW", &new);
            assert_eq!(ways(&model, &goal), json!([way]), "{goal}");
        }
    }
    check(
        &model,
        &[(
            "any s in Object.values(Box(1)): s.n > limit",
            json!([["(any s in Object.values(Box(1)):s.n>limit)"]]),
        )],
    );
}

#[test]
fn a_target_rests_on_what_the_rules_of_a_new_instance_read() {
    for (new, step) in [("Step(5)", "o"), ("Box(5)", "o.step")] {
        let model = format!(
            "{BOX}
class Cup(this.n)
c1 = Cup(0)
c2 = Cup(0)
x = 9
limit = 3
open = false
if $Step.n > x: $Step.far = limit
def far(o):
    suppose:
        x = 4
        return {step}.far
def pick(o): return far(o) > 2 ? c1 : c2
if open: pick({new}).n = 3"
        );
        for (limit, reached) in [("3", "c1"), ("1", "c2")] {
            let opened = format!("limit = {limit}\nopen = true\n{reached}.n == 3");
            assert_eq!(run(&mut built(&model), &opened), json!(true), "{model}");
        }
        follow(
            &model,
            "c1.n == 3",
            &[
                ("", json!([["open"]])),
                ("limit = 1", json!([["c1.n==3"]])),
                ("limit = 5", json!([["open"]])),
            ],
        );
        check(
            &model,
            &[("c1.n == 3 and limit < 2", json!([["c1.n==3", "limit<2"]]))],
        );
    }
}

#[test]
fn a_stored_query_follows_what_a_new_instance_holds() {
    let model = format!("{BOX}\n{TWIN}\nready = false");
    for (made, place) in [("Step", ""), ("Box", ".step")] {
        follow(
            &model,
            &format!("Object.keys({made}(5){place}).length > 2 or ready"),
            &[
                ("", json!([["ready"]])),
                ("$Step.far = 1", json!([[]])),
                ("delete $Step.far", json!([["ready"]])),
            ],
        );
        let is_alike = format!("twin({made}(record){place}).distinct().length<2");
        follow(
            &model,
            &format!("{is_alike} or ready"),
            &[
                ("", json!([[]])),
                ("record.level = 1", json!([[is_alike], ["ready"]])),
                ("record.level = 9", json!([[]])),
            ],
        );
    }
}

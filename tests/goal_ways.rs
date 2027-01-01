mod common;

#[path = "goal_ways/binders.rs"]
mod binders;
#[path = "goal_ways/circles.rs"]
mod circles;
#[path = "goal_ways/computed.rs"]
mod computed;
#[path = "goal_ways/contents.rs"]
mod contents;
#[path = "goal_ways/covers.rs"]
mod covers;
#[path = "goal_ways/creations.rs"]
mod creations;
#[path = "goal_ways/crowd.rs"]
mod crowd;
#[path = "goal_ways/cycles.rs"]
mod cycles;
#[path = "goal_ways/documents.rs"]
mod documents;
#[path = "goal_ways/effects.rs"]
mod effects;
#[path = "goal_ways/ending.rs"]
mod ending;
#[path = "goal_ways/events.rs"]
mod events;
#[path = "goal_ways/functions.rs"]
mod functions;
#[path = "goal_ways/held.rs"]
mod held;
#[path = "goal_ways/items.rs"]
mod items;
#[path = "goal_ways/itself.rs"]
mod itself;
#[path = "goal_ways/locals.rs"]
mod locals;
#[path = "goal_ways/losses.rs"]
mod losses;
#[path = "goal_ways/mentions.rs"]
mod mentions;
#[path = "goal_ways/missing.rs"]
mod missing;
#[path = "goal_ways/names.rs"]
mod names;
#[path = "goal_ways/objects.rs"]
mod objects;
#[path = "goal_ways/places.rs"]
mod places;
#[path = "goal_ways/reactivity.rs"]
mod reactivity;
#[path = "goal_ways/readable.rs"]
mod readable;
#[path = "goal_ways/records.rs"]
mod records;
#[path = "goal_ways/returned.rs"]
mod returned;
#[path = "goal_ways/sessions.rs"]
mod sessions;
#[path = "goal_ways/settling.rs"]
mod settling;
#[path = "goal_ways/silent.rs"]
mod silent;
#[path = "goal_ways/statements.rs"]
mod statements;
#[path = "goal_ways/syntax.rs"]
mod syntax;
#[path = "goal_ways/table.rs"]
mod table;
#[path = "goal_ways/texts.rs"]
mod texts;
#[path = "goal_ways/told.rs"]
mod told;
#[path = "goal_ways/whole.rs"]
mod whole;
#[path = "goal_ways/worlds.rs"]
mod worlds;

use std::num::NonZeroU64;

use nucleoid::graph::NodeKey;
use nucleoid::{ErrorKind, Runtime, Value};
use serde_json::{Value as Json, json};

fn shown(runtime: &Runtime, value: &Value) -> Json {
    serde_json::from_str(&runtime.serialize_json(value).unwrap()).unwrap()
}

fn run(runtime: &mut Runtime, source: &str) -> Json {
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    shown(runtime, &value)
}

fn built(model: &str) -> Runtime {
    let mut runtime = Runtime::new();
    runtime
        .run(model)
        .unwrap_or_else(|error| panic!("{model}: {error}"));
    runtime
}

fn ways(model: &str, goal: &str) -> Json {
    run(&mut built(model), &format!("({goal}) |> ways"))
}

fn check(model: &str, rows: &[(&str, Json)]) {
    for (goal, expected) in rows {
        assert_eq!(ways(model, goal), *expected, "{goal}\n{model}");
    }
}

fn check_each(rows: &[(&str, &str, Json)]) {
    for (model, goal, expected) in rows {
        assert_eq!(ways(model, goal), *expected, "{goal}\n{model}");
    }
}

fn follow(model: &str, goal: &str, steps: &[(&str, Json)]) {
    let query = format!("({goal}) |> ways");
    let mut runtime = built(&format!("{model}\nneeds = {query}"));
    for (step, expected) in steps {
        let stored = run(&mut runtime, &format!("{step}\nneeds"));
        assert_eq!(stored, *expected, "{goal} after {step}\n{model}");
        let fresh = run(&mut runtime.clone(), &query);
        assert_eq!(fresh, *expected, "a fresh {goal} after {step}\n{model}");
    }
}

fn digest(runtime: &Runtime) -> (String, Vec<String>) {
    let nodes = runtime.graph.nodes().map(|node| format!("{node:?}"));
    (format!("{:?}", runtime.state), nodes.collect())
}

fn type_error(source: &str) -> String {
    let error = Runtime::new().run(source).expect_err(source);
    assert_eq!(error.kind(), ErrorKind::Type, "{source}: {error}");
    error.message().to_owned()
}

const LOAN: &str = "class Loan(this.income, this.defaulted, this.guarantor)
every Loan.eligible = .income > 5000 and not .defaulted
every Loan.approved = .eligible or .guarantor
loan = Loan(4000, true, false)";

const PEOPLE: &str = "class Person(this.age, this.member)
every Person.entry = .age >= 18 and .member
ann = Person(20, false)
bob = Person(12, true)";

const ORDERS: &str = "class Customer(this.vip)
class Order(this.customer)
every Order.gold = .customer.vip
c = Customer(false)
d = Customer(false)
o = Order(c)";

const ALARM: &str = "if door:
    alarm = \"door\"
else if window:
    alarm = \"window\"
else:
    alarm = \"off\"";

#[test]
fn a_goal_goes_back_to_the_facts_that_are_missing() {
    check(
        LOAN,
        &[
            (
                "loan.approved",
                json!([["loan.income>5000", "!loan.defaulted"], ["loan.guarantor"]]),
            ),
            (
                "loan.eligible",
                json!([["loan.income>5000", "!loan.defaulted"]]),
            ),
            ("not loan.approved", json!([[]])),
            ("loan.income > 3000", json!([[]])),
        ],
    );
    let mut runtime = built(LOAN);
    for met in [
        "loan.income = 6000\n    loan.defaulted = false",
        "loan.guarantor = true",
    ] {
        let world = format!("suppose:\n    {met}\n    loan.approved");
        assert_eq!(run(&mut runtime, &world), json!(true), "{met}");
    }
}

#[test]
fn standing_conditions_conclude_what_they_assign() {
    let fan = "temperature = 20
if temperature > 25:
    fan = true
else:
    fan = false";
    check(
        fan,
        &[
            ("fan", json!([["temperature>25"]])),
            ("not fan", json!([[]])),
        ],
    );
    let heater = "cold = 20\nif cold < 10:\n    heater = true";
    check(heater, &[("heater", json!([["cold<10"]]))]);
    let error = built(heater).run("missing |> ways").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    check(
        "class Order(this.paid, this.sent)
if any Order.paid:
    $Order.status = \"paid\"
if any Order.sent:
    $Order.status = \"shipped\"
o = Order(false, false)",
        &[("o.status == \"shipped\"", json!([["o.sent"]]))],
    );
    for (facts, expected) in [
        ("door = false\nwindow = false\n", json!([["window"]])),
        (
            "door = true\nwindow = false\n",
            json!([["!door", "window"]]),
        ),
    ] {
        let model = format!("{facts}{ALARM}");
        assert_eq!(ways(&model, "alarm == \"window\""), expected, "{facts}");
    }
}

#[test]
fn quantifiers_ask_each_member() {
    check(
        PEOPLE,
        &[
            (
                "all p in Person: p.entry",
                json!([["ann.member", "bob.age>=18"]]),
            ),
            (
                "any p in Person: p.entry",
                json!([["ann.member"], ["bob.age>=18"]]),
            ),
            ("none p in Person: p.entry", json!([[]])),
            ("none p in Person: p.age > 15", json!([["ann.age<=15"]])),
            (
                "not all p in Person: p.age > 10",
                json!([["ann.age<=10"], ["bob.age<=10"]]),
            ),
        ],
    );
}

#[test]
fn the_ways_cover_the_goal_instead_of_splitting_every_case() {
    check(
        "income = 2000
guarantor = false
approved = income > 5000 or (income > 3000 and guarantor)",
        &[(
            "approved",
            json!([["income>5000"], ["income>3000", "guarantor"]]),
        )],
    );
    check_each(&[
        (
            "a = false\nb = false\nc = false",
            "(a or b) and (a or c)",
            json!([["a"], ["b", "c"]]),
        ),
        (
            "class Loan(this.income, this.guarantor)
every Loan.approved = .income > 5000 or .guarantor
loan = Loan(null, false)",
            "loan.approved",
            json!([
                ["loan.income>5000"],
                ["loan.income!=null", "loan.guarantor"]
            ]),
        ),
        (
            "override = 5\nbase = 20\nlimit = override ?? base",
            "limit > 10",
            json!([["override>10"], ["override==null"]]),
        ),
        (
            "score = 600\ngrade = \"A\" if score >= 700 else \"B\"",
            "grade == \"A\"",
            json!([["score>=700"]]),
        ),
    ]);
}

#[test]
fn what_no_rule_explains_is_asked_as_it_stands() {
    check(
        "revenue = 100\ncost = 40\nprofit = revenue - cost\nextra = [cost]",
        &[
            ("profit > 900", json!([["profit>900"]])),
            ("revenue - cost > 900", json!([["revenue-cost>900"]])),
            ("revenue < cost", json!([["revenue<cost"]])),
            ("extra.length > 3", json!([["extra.length>3"]])),
        ],
    );
    check_each(&[
        (
            "class Order(qty):
    this.big = this.size > 5
    this.size = qty
o = Order(1)",
            "o.big",
            json!([["o.size>5"]]),
        ),
        (
            "class Order(this.size):
    this.big = this.size > 5
o = Order(1)",
            "o.big",
            json!([["o.size>5"]]),
        ),
        (
            "count = 0\nstep = false\nif step: count = count + 1",
            "count > 3",
            json!([["count>3"]]),
        ),
        (
            "a = false\nb = null\nif a: b ??:= 4",
            "b == 4",
            json!([["b==4"]]),
        ),
        (
            "a = false\nb = 1\nif a:\n    together:\n        b = 5",
            "b == 5",
            json!([["b==5"]]),
        ),
        (
            "a = false\nb = 1\nif a:\n    b = 5\n    for i in [1, 2]: b = i",
            "b == 5",
            json!([["b==5"]]),
        ),
        (
            "a = false\nb = 1\nif a:\n    b = 4\n    b = 5",
            "b > 4",
            json!([["a"]]),
        ),
        (
            "a = false\nb = 1\nif a:\n    b = 4\n    b = 5",
            "b == 4",
            json!([["b==4"]]),
        ),
        (
            "a = false\nb = false\nc = 1\nif a:\n    if b: c = 5",
            "c == 5",
            json!([["a", "b"]]),
        ),
        (
            "a = false\nb = 7\nc = 1\nif a: c := b",
            "c > 5",
            json!([["a"]]),
        ),
    ]);
}

#[test]
fn a_property_that_a_condition_concludes_can_also_be_stated() {
    let hot = "temperature = 30\nif temperature > 25:\n    fan = true";
    check(hot, &[("not fan", json!([["!fan"]]))]);
    check(
        "temperature = 22\nfan = false\nif temperature > 25:\n    fan = true",
        &[
            ("fan", json!([["temperature>25"]])),
            (
                "fan and temperature < 20",
                json!([["fan", "temperature<20"]]),
            ),
        ],
    );
    check(
        "a = true\nb = false\nif a: b = true\nb = false",
        &[("b", json!([["b"]]))],
    );
    check(
        "temperature = 22
speed = 1
manual = false
if temperature > 25: speed = 6",
        &[
            (
                "speed > 3 or manual",
                json!([["temperature>25"], ["manual"]]),
            ),
            ("speed > 8 or manual", json!([["speed>8"], ["manual"]])),
        ],
    );
}

#[test]
fn rules_that_conclude_each_other_end() {
    check(
        "a = false\nb = false\nif a: b = true\nif b: a = true",
        &[
            ("a", json!([["b"]])),
            ("b", json!([["a"]])),
            ("a and b", json!([["b"]])),
        ],
    );
    check(
        "a = false
b = false
c = false
start = false
if a: b = true
if b: c = true
if c: a = true
if start: b = true",
        &[
            ("a", json!([["start"]])),
            ("b", json!([["start"]])),
            ("c", json!([["start"]])),
            ("a and c", json!([["start"]])),
        ],
    );
    check(
        "class Person(this.friends, this.exposed)
if $Person.exposed:
    $Person.sick = true
if any f in $Person.friends: f.sick:
    $Person.sick = true
ann = Person([], false)
bob = Person([ann], false)
cat = Person([bob], false)
ann.friends = [cat]",
        &[
            (
                "ann.sick",
                json!([["ann.exposed"], ["cat.exposed"], ["bob.exposed"]]),
            ),
            (
                "all p in Person: p.sick",
                json!([["ann.exposed"], ["cat.exposed"], ["bob.exposed"]]),
            ),
        ],
    );
    check_each(&[
        (
            "stock = 9\nordered = false\nif stock < 5 and not ordered: ordered = true",
            "ordered",
            json!([["stock<5"]]),
        ),
        (
            "b = false\nstart = false\na = b or start\nif a: b = true",
            "a and b",
            json!([["start"]]),
        ),
    ]);
}

#[test]
fn a_null_read_is_asked_for_and_never_spoils_the_answer() {
    let mut runtime = built(LOAN);
    let stored = "loan.income = null\nneeds = loan.approved |> ways\nneeds";
    assert_eq!(
        run(&mut runtime, stored),
        json!([
            ["loan.income>5000", "!loan.defaulted"],
            ["loan.income!=null", "loan.guarantor"]
        ])
    );
    let nothing = "a = null\nneeds = a == null |> ways\n[needs, needs.length]";
    assert_eq!(run(&mut Runtime::new(), nothing), json!([[], 0.0]));
}

#[test]
fn a_goal_that_reads_an_unknown_value_holds_neither_way() {
    check(
        "class Box(this.size)\nx = null\ny = 5\nbox = Box(1)",
        &[
            ("x > 5", json!([["x>5"]])),
            ("not (x > 5)", json!([["x<=5"]])),
            ("x == null", json!([])),
            ("y == null", json!([])),
            ("x != null", json!([["x!=null"]])),
            ("box.lid == null", json!([[]])),
            ("(x ?? 1) == 1", json!([[]])),
            ("(y ?? 1) == 1", json!([["y==1"], ["y==null"]])),
        ],
    );
}

#[test]
fn the_query_leaves_no_trace() {
    let model = "last = 0
seen = []
class Cup(this.size)
def touch(v):
    last = v
    seen.push(v)
    Cup(v)
    return v > 5
x = 1
a = false
if touch(3): a = true
b = x > 5 or a
if last > 4: late = true";
    let mut runtime = built(model);
    let before = digest(&runtime);
    for goal in [
        "a",
        "b",
        "a and b",
        "not a",
        "late",
        "touch(x)",
        "touch(x) and Cup(x).size > 3",
    ] {
        runtime.run(&format!("({goal}) |> ways")).unwrap();
        assert_eq!(digest(&runtime), before, "{goal}");
    }
    let failed = "try:
    x = 2
    needs = b |> ways
    throw needs
catch err: caught = err
caught";
    assert_eq!(
        run(&mut runtime, failed),
        run(&mut built(model), "x = 2\nb |> ways")
    );
    assert!(
        runtime
            .graph
            .retrieve(&NodeKey::variable("needs"))
            .is_none()
    );
}

#[test]
fn the_list_ends_at_a_thousand_ways() {
    let model = |count: usize| {
        let flags: Vec<String> = (0..count)
            .map(|index| format!("f{index} = Flag(false)"))
            .collect();
        format!("class Flag(this.up)\n{}", flags.join("\n"))
    };
    let mut runtime = built(&model(1_000));
    let listed = run(&mut runtime, "(any f in Flag: f.up) |> ways");
    assert_eq!(listed.as_array().unwrap().len(), 1_000);
    assert_eq!(listed[999], json!(["f999.up"]));
    let error = built(&model(1_001))
        .run("(any f in Flag: f.up) |> ways")
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "ways lists at most 1000 ways");
    for (groups, choices) in [(10, 2), (3, 30)] {
        let named = |group: usize| (0..choices).map(move |choice| format!("f{group}x{choice}"));
        let facts: Vec<String> = (0..groups)
            .flat_map(named)
            .map(|name| format!("{name} = false"))
            .collect();
        let goal: Vec<String> = (0..groups)
            .map(|group| format!("({})", named(group).collect::<Vec<_>>().join(" or ")))
            .collect();
        let error = built(&facts.join("\n"))
            .run(&format!("({}) |> ways", goal.join(" and ")))
            .unwrap_err();
        assert_eq!(error.message(), "ways lists at most 1000 ways");
    }
}

#[test]
fn the_search_ends_at_its_limit() {
    let members: Vec<String> = (0..32).map(|index| format!("m{index} = M()")).collect();
    let parts: Vec<String> = (0..100).map(|index| format!("m.p{index}")).collect();
    let some = format!("(any m in M: {})", parts.join(" or "));
    let error = built(&format!("class M()\n{}", members.join("\n")))
        .run(&format!("({some} and {some}) |> ways"))
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "ways tries at most 10000000 combinations");
}

#[test]
fn a_long_chain_of_rules_answers() {
    let chain = |link: fn(usize) -> String| -> String {
        let links: Vec<String> = (1..5_000).map(link).collect();
        format!("s0 = false\n{}", links.join("\n"))
    };
    for model in [
        chain(|index| format!("s{index} = s{}", index - 1)),
        chain(|index| format!("s{index} = not s{}", index - 1)),
        chain(|index| format!("s{index} = false\nif s{}: s{index} = true", index - 1)),
    ] {
        let mut runtime = built(&model);
        let goal = if model.contains("not") {
            "not s4999"
        } else {
            "s4999"
        };
        assert_eq!(
            run(&mut runtime, &format!("{goal} |> ways")),
            json!([["s0"]])
        );
    }
}

#[test]
fn a_query_spends_steps() {
    let model = "a = false\nb = a\nc = b\nd = c";
    let mut runtime = built(model);
    runtime.set_step_limit(NonZeroU64::new(3));
    let error = runtime.run("d |> ways").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "Step limit exceeded");
    runtime.set_step_limit(NonZeroU64::new(100));
    assert_eq!(run(&mut runtime, "d |> ways"), json!([["a"]]));
    let caught = "try:\n    d |> ways\ncatch err: a = 5\na";
    runtime.set_step_limit(NonZeroU64::new(4));
    assert_eq!(
        runtime.run(caught).unwrap_err().message(),
        "Step limit exceeded"
    );
}

#[test]
fn deep_expressions_stay_within_the_guards() {
    let deep = |depth: usize| -> Vec<String> {
        let nested =
            |open: &str, close: &str| format!("{}a{}", open.repeat(depth), close.repeat(depth));
        vec![
            nested("(b or ", ")"),
            nested("(b and ", ")"),
            nested("(b ?? ", ")"),
            nested("(b ? b : ", ")"),
            nested("not (", ")"),
            nested("(any x in [", "]: x)"),
            nested("(any x in [b]: x or ", ")"),
            nested("(1 + ", ")"),
            nested("[", "]"),
            nested("f(", ")"),
            nested("(x => ", ")(b)"),
        ]
    };
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || {
            for depth in [8, 48, 200] {
                for goal in deep(depth) {
                    let mut runtime = built("a = false\nb = false\ndef f(v): return v");
                    let mut refusal = |source: String| {
                        let error = runtime.run(&source).err()?;
                        Some(error.message().to_owned())
                    };
                    let stated = refusal(format!("g = {goal}"));
                    let asked = refusal(format!("{goal} |> ways"));
                    assert_eq!(asked, stated, "{goal}");
                    match stated {
                        None => assert!(depth < 200, "{goal}"),
                        Some(message) => {
                            assert!(depth > 8 && message.contains("nested"), "{goal}: {message}")
                        }
                    }
                }
            }
            let long = |operator: &str| vec!["a"; 120].join(operator);
            for goal in [long(" or "), long(" and "), long(" + "), long(" ?? ")] {
                built("a = false").run(&format!("{goal} |> ways")).unwrap();
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn checks_have_different_messages_for_different_mistakes() {
    for (source, message) in [
        ("a = 1\nwhy a |> ways", "Cannot explain a|>why"),
        ("model |> ways", "Cannot explain model"),
        ("a = 1\na |> ways |> nodes", "Cannot explain a|>ways"),
        ("a = 1\na |> ways |> ways", "Cannot explain a|>ways"),
        ("a = 1\na |> why |> ways", "Cannot explain a|>why"),
        ("ways = 1\na |> ways", "ways is not an operation"),
    ] {
        assert_eq!(type_error(source), message, "{source}");
    }
}

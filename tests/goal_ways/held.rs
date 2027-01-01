use serde_json::json;

use super::computed::check_kept;
use super::{check, check_each, follow};

const TOOLS: &str = "x = 1
y = 5
name = \"a\"
i = 0
def low(v): return v + x > 9
def high(v): return v + y > 9
def use(f, v): return f(v)
def go(o, v): return o.run(v)
ops = { a: low, b: high }
fs = [low, high]
class Tool(this.run)
drill = Tool(low)
saw = Tool(high)
s := drill
every Tool.ready = go($Tool, 4)";

const RULES: &str = "cfg = { x: 0 }
z = 3
u = z + 1
y = why cfg.x
class C(this.x)
c = C(0)
def told(o): return (why o.x).length
every C.told = (why cfg.x).length
flag = false
w = flag ? z + 1 : 1
n = (model |> nodes).length";

#[test]
fn a_function_that_data_holds_brings_what_it_reads() {
    let rows = [
        (
            "use(ops[name], 4) and y > 3",
            json!([["use(ops[name],4)", "y>3"]]),
        ),
        ("ops[name](4) and y > 3", json!([["ops[name](4)&&y>3"]])),
        ("use(fs[i], 4) and y > 3", json!([["use(fs[i],4)", "y>3"]])),
        ("s.run(4) and y > 3", json!([["s.run(4)", "y>3"]])),
        ("go(s, 4) and y > 3", json!([["go(s,4)", "y>3"]])),
        ("s.ready and y > 3", json!([["drill.ready", "y>3"]])),
        (
            "fs.some(f => use(f, 4)) and y > 3",
            json!([["fs.some((f)=>use(f,4))", "y>3"]]),
        ),
        (
            "Object.values(ops).some(f => f(4)) and y > 3",
            json!([["Object.values(ops).some((f)=>f(4))", "y>3"]]),
        ),
    ];
    check(TOOLS, &rows);
    for (goal, _) in &rows {
        let changes = [
            "x = 9",
            "name = \"b\"\ny = 1",
            "i = 1\ny = 1",
            "s := saw\ny = 1",
            "x = 9\ny = 1",
        ];
        check_kept(TOOLS, goal, &changes);
    }
}

#[test]
fn a_member_that_is_a_function_is_called_by_its_name() {
    check(
        TOOLS,
        &[
            ("any f in fs: f(4)", json!([["low(4)"], ["high(4)"]])),
            (
                "any f in [low, v => v > y]: f(4)",
                json!([["low(4)"], ["((v)=>v>y)(4)"]]),
            ),
            ("any f in fs: f == low", json!([["(any f in fs:f==low)"]])),
        ],
    );
    check_each(&[(
        "x = 1\ndef low(v): return v + x > 9\nfs := [low]\ndef low(v): return v > x",
        "any f in fs: f(4)",
        json!([["(any f in fs:f(4))"]]),
    )]);
}

#[test]
fn a_stored_query_follows_the_functions_that_data_holds() {
    let both = json!([["s.run(4)", "y>3"]]);
    let one = json!([["s.run(4)"]]);
    follow(
        "x = 1
y = 5
def low(v): return v + x > 9
def high(v): return v + y > 9
class Tool(this.run)
drill = Tool(low)
s := drill
spare = null",
        "s.run(4) and y > 3",
        &[
            ("x = 1", one.clone()),
            ("spare := { run: high }", both.clone()),
            ("spare.run = low", one.clone()),
            ("saw = Tool(high)", both.clone()),
            ("saw.run = 7", one.clone()),
            ("saw.run = [low, high]", both),
            ("saw.run = [low]", one),
        ],
    );
    follow(
        "x = 1
y = 5
def low(v): return v + x > 9
def high(v): return v + y > 9
fs := [low, low]",
        "any f in fs: f(4) and y > 3",
        &[
            ("x = 1", json!([["low(4)"]])),
            ("fs := [low, high]", json!([["low(4)"], ["high(4)", "y>3"]])),
            (
                "def low(v): return v > 9",
                json!([["(any f in fs:f(4)&&y>3)"]]),
            ),
        ],
    );
}

#[test]
fn a_condition_about_the_rules_rests_on_every_fact() {
    check(
        RULES,
        &[
            (
                "cfg.x > 3 and (why cfg.x).length < 1",
                json!([["cfg.x>3", "(cfg.x|>why).length<1"]]),
            ),
            (
                "cfg.x > 3 and y.length < 1",
                json!([["cfg.x>3", "y.length<1"]]),
            ),
            (
                "cfg.x > 3 and (cfg.x |> affects |> nodes).length < 9",
                json!([["cfg.x>3", "(cfg.x|>affects|>nodes).length<9"]]),
            ),
            (
                "cfg.x > 3 and told(cfg) < 1",
                json!([["cfg.x>3", "told(cfg)<1"]]),
            ),
            ("cfg.x > 3 and c.told < 1", json!([["cfg.x>3", "c.told<1"]])),
            ("cfg.x > 3 and n < 90", json!([["cfg.x>3", "n<90"]])),
            (
                "flag and (z |> affects |> nodes).length < 2",
                json!([["flag", "(z|>affects|>nodes).length<2"]]),
            ),
            ("c.x > 3 and cfg.x < 1", json!([["c.x>3"]])),
        ],
    );
    let goal = "cfg.x > 3 and y.length < 1";
    check_kept(RULES, goal, &["cfg.x = 7"]);
    let goal = "flag and (z |> affects |> nodes).length < 2";
    check_kept(RULES, goal, &["flag = true"]);
}

#[test]
fn a_stored_query_follows_a_list_of_functions_that_changes() {
    let both = json!([["s.run(4)", "y>3"]]);
    let one = json!([["s.run(4)"]]);
    follow(
        "x = 1
y = 5
def low(v): return v + x > 9
def high(v): return v + y > 9
class Tool(this.run)
drill = Tool(low)
s := drill
saw = Tool([])",
        "s.run(4) and y > 3",
        &[
            ("saw.run.push(high)", both.clone()),
            ("saw.run.pop()", one.clone()),
            ("saw.run = [low, high]", both.clone()),
            ("saw.run.shift()", both),
            ("saw.run.shift()", one),
        ],
    );
}

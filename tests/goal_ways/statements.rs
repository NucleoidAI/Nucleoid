use serde_json::{Value as Json, json};

use super::{built, check, check_each, follow, run};

fn check_met(model: &str, rows: &[(&str, Json, &str)]) {
    for (goal, expected, changes) in rows {
        let mut runtime = built(model);
        let listed = run(&mut runtime, &format!("({goal}) |> ways"));
        assert_eq!(listed, *expected, "{goal}\n{model}");
        let is_met = run(&mut runtime, &format!("{changes}\n{goal}"));
        assert_eq!(is_met, json!(true), "{goal} after {changes}\n{model}");
    }
}

#[test]
fn a_search_in_a_branch_assigns_its_unknowns() {
    for search in [
        "solve size in [1, 9]: size > 3",
        "maximize size in [1, 9]: size",
        "minimize size in [5, 9]: size",
        "fit()",
    ] {
        check_met(
            &format!(
                "rush = false
size = 0
def fit(): solve size in [4, 9]: true
if rush:
    {search}"
            ),
            &[
                (
                    "rush and size < 3",
                    json!([["rush", "size<3"]]),
                    "rush = true\nsize = 1",
                ),
                (
                    "rush and size > 3",
                    json!([["rush", "size>3"]]),
                    "rush = true",
                ),
            ],
        );
    }
    let cups = "class Cup(this.size, this.full):
    def fill(): solve this.size in [5, 9]: true
cup = Cup(1, false)
rush = false";
    for branch in [
        "if $Cup.full: solve $Cup.size in [5, 9]: $Cup.size > 6",
        "if $Cup.full: solve cup.size in [5, 9]: cup.size > 6",
        "if $Cup.full:\n    for low in [5, 6]: solve cup.size in [low, 9]: true",
        "if $Cup.full: $Cup.fill()",
    ] {
        check_met(
            &format!("{cups}\n{branch}"),
            &[(
                "cup.full and cup.size < 3",
                json!([["cup.full", "cup.size<3"]]),
                "cup.full = true\ncup.size = 2",
            )],
        );
    }
    let otherwise = "rush = true\nsize = 0\nrest = 0\nif rush: rest = 1";
    check_met(
        &format!("{otherwise} else: solve size in [1, 5]: size > 3"),
        &[(
            "not rush and size < 3",
            json!([["!rush", "size<3"]]),
            "rush = false\nsize = 1",
        )],
    );
    check_met(
        &format!("{otherwise} else if rest > 3: solve size in [1, 5]: size > 3"),
        &[(
            "not rush and rest > 3 and size < 3",
            json!([["!rush", "rest>3", "size<3"]]),
            "rush = false\nrest = 4\nsize = 1",
        )],
    );
}

#[test]
fn a_domain_is_read_in_the_world_and_the_goal_of_a_search_is_not() {
    let model = |search: &str| {
        format!(
            "rush = false
size = 0
seen = 0
def mark():
    seen = 9
    return 1
if rush: {search}"
        )
    };
    check_met(
        &model("solve size in [mark(), 5]: size > 3"),
        &[(
            "rush and seen < 3",
            json!([["rush", "seen<3"]]),
            "rush = true\nseen = 1",
        )],
    );
    check_met(
        &model("solve size in [1, 5]: size > 3 and mark() == 1"),
        &[("rush and seen < 3", json!([["rush"]]), "rush = true")],
    );
}

#[test]
fn a_supposed_value_is_assigned_and_its_world_stays_apart() {
    check_met(
        "rush = false
size = 0
extra = 0
if rush:
    size = suppose:
        extra = 5
        size + extra",
        &[
            (
                "rush and size < 3",
                json!([["rush", "size<3"]]),
                "rush = true\nsize = 1",
            ),
            ("rush and extra < 3", json!([["rush"]]), "rush = true"),
        ],
    );
}

#[test]
fn a_definition_in_a_branch_replaces_what_later_calls_use() {
    check_met(
        "rush = false
def rate(): return 1
if rush:
    def rate(): return 9",
        &[(
            "rush and rate() < 3",
            json!([["rush", "rate()<3"]]),
            "rush = true\ndef rate(): return 2",
        )],
    );
    check_met(
        "rush = false
class Box(n):
    this.n = 1
if rush:
    class Box(n):
        this.n = 9",
        &[(
            "rush and Box(0).n < 3",
            json!([["rush", "Box(0).n<3"]]),
            "rush = true\nclass Box(n):\n    this.n = 2\n",
        )],
    );
    check_each(&[
        (
            "rush = false
def rate(): return 1
def raise():
    def rate(): return 9
if rush: raise()",
            "rush and rate() < 3",
            json!([["rush", "rate()<3"]]),
        ),
        (
            "rush = false
def price(n):
    solve best in [n, n + 1]: best > n
    return best
if rush:
    def price(n): return n",
            "rush and price(3) == 4",
            json!([["rush", "price(3)==4"]]),
        ),
        (
            "rush = false
fee = 0
def rate(): return 1
if rush: fee = rate()",
            "rate() > 3 and fee == 0",
            json!([]),
        ),
    ]);
}

#[test]
fn a_stored_query_follows_a_later_definition() {
    follow(
        "def rate(): return 1",
        "rate() < 3",
        &[
            ("", json!([[]])),
            ("def rate(): return 9", json!([])),
            ("def rate(): return 2", json!([[]])),
        ],
    );
    follow(
        "class Box(n):\n    this.n = 1",
        "Box(0).n < 3",
        &[
            ("", json!([[]])),
            ("class Box(n):\n    this.n = 9\n", json!([])),
        ],
    );
    follow(
        "level = 1
rush = false
def rate(v): return v
high = rate(level) > 3",
        "high and level < 9",
        &[
            ("", json!([["rate(level)>3", "level<9"]])),
            (
                "if rush:\n    def rate(v): return 9\n",
                json!([["rate(level)>3", "level<9"]]),
            ),
            (
                "def rate(v): return level + v",
                json!([["rate(level)>3", "level<9"]]),
            ),
        ],
    );
    follow(
        "calm = false
level = 5
def quiet(v): return v < 3
ok = calm and level > 3",
        "ok and quiet(level)",
        &[
            ("", json!([["calm", "level>3", "quiet(level)"]])),
            ("def quiet(v): return v > 3", json!([["calm"]])),
            (
                "if calm:\n    def quiet(v): return false\n",
                json!([["calm", "level>3", "quiet(level)"]]),
            ),
        ],
    );
}

#[test]
fn names_that_a_pattern_assigns_are_facts_of_the_branch() {
    check_met(
        "rush = false\nsize = 0\nif rush: { size } = { size: 5 }",
        &[(
            "rush and size < 3",
            json!([["rush", "size<3"]]),
            "rush = true\nsize = 1",
        )],
    );
    check(
        "rush = false\nsize = 0\nname = 0\nif rush: [size, name] = [5, 6]",
        &[(
            "rush and size < 3 and name < 3",
            json!([["rush", "size<3", "name<3"]]),
        )],
    );
}

#[test]
fn an_undefined_property_is_below_no_bound() {
    let shelves = |test: &str| {
        format!(
            "class Cup(this.clean, this.size)
cup = Cup(false, null)
queue = 0
if $Cup.clean: $Cup.rank = 6
shelf = 0
if queue < 3: shelf = 9 else if {test}: shelf = 6 else: shelf = 7"
        )
    };
    for test in ["cup.rank <= 6", "cup.rank < 7", "cup.rank >= 6"] {
        check_met(
            &shelves(test),
            &[(
                "shelf == 6",
                json!([["queue>=3", "cup.clean"]]),
                "queue = 5\ncup.clean = true",
            )],
        );
    }
    check_met(
        &shelves("cup.size <= 6"),
        &[("shelf == 6", json!([["queue>=3"]]), "queue = 5")],
    );
}

#[test]
fn a_deferred_statement_of_a_branch_runs_last() {
    let model = |deferred: &str| {
        format!(
            "x = 4
done = false
note = null
if x < 3:
    defer:
        {deferred}
    done = true"
        )
    };
    let last = model("done = note");
    check(&last, &[("done", json!([["done"]]))]);
    assert_eq!(run(&mut built(&last), "x = 2\ndone"), json!(null));
    check_met(&model("note = 5"), &[("done", json!([["x<3"]]), "x = 2")]);
}

#[test]
fn a_branch_that_may_return_early_is_not_worked_through() {
    let model = "x = 0
closed = true
size = 0
if x > 3:
    if closed: return
    size = 5";
    check(model, &[("size == 5", json!([["size==5"]]))]);
    let changed = |changes: &str| run(&mut built(model), &format!("{changes}\nsize"));
    assert_eq!(changed("x = 7"), json!(0.0));
    assert_eq!(changed("closed = false\nx = 7"), json!(5.0));
}

#[test]
fn a_statement_that_contradicts_itself_gives_no_way() {
    let goals = [
        (
            "done and stage < 9",
            json!([["done", "stage<9"]]),
            "done = true",
        ),
        ("done or late", json!([["done"], ["late"]]), "done = true"),
    ];
    for statement in [
        "if stage == 0 and stage == 3: done = true",
        "if stage == 3 and (late and stage == 0): done = true",
        "if stage in [0, 6] and not late and stage in [3, 9]: done = true",
        "if stage == 0:\n    if stage == 3: done = true",
    ] {
        let model = format!("done = false\nlate = false\nstage = 3\n{statement}");
        check_met(&model, &goals);
    }
    check_met(
        "open = false
size = 9
known = true
if open: size = 6",
        &[(
            "size <= 6 ? known : size < 0",
            json!([["open"]]),
            "open = true",
        )],
    );
    check_met(
        "score = 95
grade = \"A\" if score >= 90 else (\"B\" if score >= 80 else \"C\")",
        &[(
            "grade == \"B\"",
            json!([["score<90", "score>=80"]]),
            "score = 85",
        )],
    );
}

#[test]
fn a_statement_that_a_later_one_starts_again_runs_last() {
    let model = |later: &str| {
        format!(
            "ready = null
open = true
stock = 1
plan = 0
if ready:
    plan = ready and stock > 3
    stock = 5
if open:
    plan = ready
{later}"
        )
    };
    check(&model("    stock = 0"), &[("plan", json!([["plan"]]))]);
    assert_eq!(
        run(&mut built(&model("    stock = 0")), "ready = true\nplan"),
        json!(false)
    );
    check_met(&model(""), &[("plan", json!([["ready"]]), "ready = true")]);
}

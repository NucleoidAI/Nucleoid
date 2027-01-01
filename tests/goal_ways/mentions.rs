use serde_json::{Value as Json, json};

use super::{built, check, follow, run};

const SEEN: &str = "level = 1
last = 0
busy = false
note = null
def seen(n):
    last = n
    return n > 3";

const GOAL: &str = "seen(level) or busy";

fn whole() -> Json {
    json!([["seen(level)||busy"]])
}

fn split() -> Json {
    json!([["seen(level)"], ["busy"]])
}

#[test]
fn a_goal_is_one_condition_when_a_statement_mentions_what_it_assigns() {
    let mentions = [
        "if busy and (last > 9 or note): loud = true",
        "if busy:\n    if last > 9: loud = true\n    else if note: loud = false",
        "def loudly(k): return k and (last > 9 or note)\nif loudly(busy): loud = true",
        "loudly = k -> k and (last > 9 or note)\nif loudly(busy): loud = true",
        "class Bell(this.k):
    def rings(): return this.k and (last > 9 or note)
bell = Bell(busy)
if bell.rings(): loud = true",
        "kept = busy ? last : 0",
        "{\n    if busy: kept = last\n}",
    ];
    for mention in mentions {
        check(&format!("{SEEN}\n{mention}"), &[(GOAL, whole())]);
    }
    let others = [
        "if busy and note: loud = true",
        "if busy: last = 7",
        "plan = busy and last > 3 |> ways",
    ];
    for other in others {
        check(&format!("{SEEN}\n{other}"), &[(GOAL, split())]);
    }
}

#[test]
fn a_mention_is_a_property_or_a_population_too() {
    let rung = "class Bell(this.k)
bell = Bell(1)
level = 1
busy = false
note = null
def seen(n):
    bell.k = n
    return n > 3
if busy and ($Bell.k > 9 or note): $Bell.loud = true";
    let made = "class Bell(this.k)
level = 1
busy = false
note = null
def seen(n):
    Bell(n)
    return n > 3
if busy and (Bell.length > 9 or note): loud = true";
    for model in [rung, made] {
        check(model, &[(GOAL, whole())]);
    }
}

#[test]
fn an_index_or_a_whole_object_mentions_the_properties_that_it_may_read() {
    let bell = "class Bell(this.k)
bell = Bell(1)
bells = [bell]
key = \"k\"
level = 1
busy = false
note = null
def seen(n):
    bell.k = n
    return n > 3";
    follow(
        bell,
        GOAL,
        &[
            ("if busy and bell[\"m\"] + note > 3: loud = true", split()),
            ("if busy and bells[0] and note > 3: loud = true", split()),
            ("if busy and bell[\"k\"] + note > 3: loud = true", whole()),
        ],
    );
    let mut runtime = built(&format!(
        "{bell}\nif busy and bell[\"k\"] + note > 3: loud = true"
    ));
    let met = format!("busy = true\ndone = {GOAL}\ndone");
    assert_eq!(run(&mut runtime, &met), json!(null));
    let wholes = [
        "if busy and bell[key] + note > 3: loud = true",
        "if busy and (note or 1): loud = \"{{bell}}\"",
        "if busy and (note or 1): loud = { ...bell }",
        "if busy and (note or 1): loud = Object.values(bell)",
    ];
    for every in wholes {
        follow(bell, GOAL, &[("", split()), (every, whole())]);
        let mut runtime = built(&format!("{bell}\n{every}"));
        assert_eq!(run(&mut runtime, &met), json!(null), "{every}");
    }
    check(&format!("{SEEN}\nkept = [1, 2][level]"), &[(GOAL, split())]);
}

#[test]
fn a_statement_that_the_goal_starts_later_can_make_it_unknown() {
    let model = format!("{SEEN}\nif busy and (last > 9 or note): loud = true");
    let mut runtime = built(&format!("{model}\nbusy = true"));
    assert_eq!(
        run(&mut runtime, &format!("done = {GOAL}\ndone")),
        json!(null)
    );
    let ruled = format!("{model}\ndone = {GOAL}");
    check(&ruled, &[("done", split())]);
    let mut runtime = built(&ruled);
    assert_eq!(run(&mut runtime, "busy = true\ndone"), json!(true));
}

#[test]
fn a_stored_query_hears_of_the_first_and_the_last_mention() {
    follow(
        SEEN,
        GOAL,
        &[
            ("", split()),
            ("kept = busy ? last : 0", whole()),
            ("more = busy ? last : 1", whole()),
            ("kept = 5", whole()),
            ("more = 5", split()),
            ("def loudly(k): return note", split()),
            ("if busy and loudly(1): loud = true", split()),
            ("def loudly(k): return last > k", whole()),
            ("def loudly(k): return note", split()),
        ],
    );
}

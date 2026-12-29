use serde_json::{Value, json};

use crate::model::Model;
use crate::protocol::Request;

const ROOMS: &str = r#"
class Room(this.name, this.temp, this.owner = null)
every Room.boss = .owner.name
hall = Room("hall", 18)
lab = Room("lab", 23)
Room("attic", 30)
o = {a: 1}
"#;

const UNSET: &str = "Read, but not set: ";
const NULL: &str = "Null, because a null was read: ";

fn listed<'answer>(answer: &'answer Value, prefix: &str) -> Option<&'answer str> {
    let note = answer["note"].as_str()?;
    let (names, _) = note.strip_prefix(prefix)?.split_once(". ")?;
    Some(names)
}

#[test]
fn a_misspelt_name_is_reported_in_rules_and_questions() {
    for (code, expected) in [
        ("warm = hall.temprature", "`hall.temprature`"),
        ("every Room.cold = .tmp < 10", "`Room.tmp`"),
        ("b = o.b", "`o.b`"),
        ("c = [{d: 1}][0].e", "`.e`"),
        ("hall.temprature", "`hall.temprature`"),
        ("Room.filter(r => r.tmp > 3)", "`Room.tmp`"),
        ("[r.nme for r in Room]", "`Room.nme`"),
        ("count r in Room: r.tmp > 3 and r.door == 1", "`Room.tmp`"),
        ("[hall.p, hall.q, hall.r]", "`hall.p`, `hall.q`, `hall.r`"),
        (
            "[hall.p, hall.q, hall.r, hall.s, hall.t, hall.u, hall.v]",
            "`hall.p`, `hall.q`, `hall.r`, `hall.s`, `hall.t` and 2 more",
        ),
    ] {
        let mut model = Model::new();
        assert!(model.tell(ROOMS).get("error").is_none());
        for _ in 0..2 {
            let answer = model.tell(code);
            assert_eq!(listed(&answer, UNSET), Some(expected), "{code}: {answer}");
        }
    }
}

#[test]
fn a_name_that_another_instance_has_is_not_called_misspelt() {
    for (code, misspelt) in [
        ("hall.window = 2\nlab.window", false),
        ("hall.window = 2\nlab.windw", true),
        ("Room(\"cellar\", depth=3)\nhall.depth", false),
        ("o.b", true),
    ] {
        let mut model = Model::new();
        model.tell(ROOMS);
        let answer = model.tell(code);
        let note = answer["note"].as_str().unwrap();
        assert_eq!(note.contains("spelling"), misspelt, "{code}: {note}");
    }
}

#[test]
fn a_name_that_is_set_or_null_is_not_reported() {
    let mut model = Model::new();
    assert!(model.tell(ROOMS).get("note").is_none());
    for code in [
        "hall.owner",
        "Room.map(.boss)",
        "every Room.style is modern",
        "Class.length",
        "count = Class.length",
        "o.a",
        "p = o.a",
        "list = [{c: 1, d: {e: 2}}]\nlist[0].d.e",
        "every Room.plan = {warm: .temp + 2}\nevery Room.next = .plan.warm\nhall.next",
        "none = null",
        "every Room.cold = .owner == null",
        "free = (hall.owner ?? 0) == 0",
        "hall.owner == null",
        "Room.filter(r => r.temp > 99)",
        "Room(\"cellar\")",
        "why hall.boss",
        "suppose hall.temp = 30: Room.average(.temp)",
        "# how warm is it\nhall.temp",
        "Room.remove(lab)",
    ] {
        let answer = model.tell(code);
        assert!(answer.get("error").is_none(), "{code}: {answer}");
        assert!(answer.get("note").is_none(), "{code}: {answer}");
    }
}

#[test]
fn a_null_that_spreads_is_traced_to_its_source() {
    for (code, expected) in [
        (
            "n = Room.filter(r => r.owner == hall).length",
            "`n` reads `Room.owner`",
        ),
        (
            "every Room.guests = Room.filter(r => r.owner == this)",
            "`Room.guests` reads `Room.owner`",
        ),
        ("free = hall.owner == null", "`free` reads `hall.owner`"),
        ("a = null\nb = a + 1\nc = b + 1", "`b` reads `a`"),
        ("a = null\nhall.temp = a", "`hall.temp` reads `a`"),
    ] {
        let mut model = Model::new();
        model.tell(ROOMS);
        let answer = model.tell(code);
        assert_eq!(listed(&answer, NULL), Some(expected), "{code}: {answer}");
        assert!(model.tell("x = 1").get("note").is_none());
    }
}

#[test]
fn a_misspelt_name_explains_the_nulls_that_follow_from_it() {
    let mut model = Model::new();
    model.tell(ROOMS);
    let answer = model.tell("a = hall.tmp + 1\nb = a + 1");
    assert_eq!(listed(&answer, UNSET), Some("`hall.tmp`"), "{answer}");
    assert!(!answer["note"].as_str().unwrap().contains(NULL));
}

#[test]
fn a_question_leaves_nothing_behind() {
    let mut model = Model::new();
    model.tell(ROOMS);
    let state = Request::State {
        world: "w-test".to_owned(),
    };
    let before = model.answer(state.clone());
    model.tell("Room.filter(r => r.tmp > 3)");
    assert_eq!(model.answer(state), before);
    assert_eq!(model.tell("x = 1")["changed"], json!({ "x": 1 }));
}

use crate::model::Model;

const WORLD: &str = r#"
class Room(this.name, this.temp)
hall = Room("hall", 18)
names = ["a", "b"]
pairs = [[1, 2], [3, 4]]
records = [{size: 1}, {size: 2}]
rooms = [hall]
none = []
o = {a: 1}
n := 0
"#;

fn skipped(code: &str) -> Option<String> {
    let mut model = Model::new();
    model.tell(WORLD);
    let answer = model.tell(code);
    assert!(answer.get("error").is_none(), "{code}: {answer}");
    let note = answer.get("note")?.as_str().unwrap();
    let (headers, _) = note.strip_prefix("Skipped items: ")?.split_once(". ")?;
    Some(headers.to_owned())
}

#[test]
fn a_loop_over_plain_items_is_reported() {
    for (code, headers) in [
        ("for x in names: n := n + 1", "`for x in names`"),
        ("for x in records: n := n + x.size", "`for x in records`"),
        ("for x in pairs: n := n + x[0]", "`for x in pairs`"),
        ("for x in [1, hall]: n := n + 1", "`for x in [1,hall]`"),
        (
            "for k in Object.keys(o): n := n + 1",
            "`for k in Object.keys(o)`",
        ),
        (
            "repeat 2 as i:\n    if n < 9:\n        for x in names: n := n + 1",
            "`for x in names`",
        ),
        (
            "when hall.temp > 10:\n    for x in names: n := n + 1",
            "`for x in names`",
        ),
        (
            "for x in names: n := n + 1\nfor y in pairs: n := n + 1",
            "`for x in names`, `for y in pairs`",
        ),
    ] {
        assert_eq!(skipped(code).as_deref(), Some(headers), "{code}");
    }
}

#[test]
fn a_loop_that_visits_everything_is_not_reported() {
    for code in [
        "for room in Room: n := n + room.temp",
        "for room in rooms: n := n + room.temp",
        "for room in Room.filter(r => r.temp > 10): n := n + room.temp",
        "for x in none: n := n + 1",
        "for letter in \"abc\": n := n + 1",
        "repeat names.length as i: n := n + 1",
    ] {
        assert_eq!(skipped(code), None, "{code}");
    }
}

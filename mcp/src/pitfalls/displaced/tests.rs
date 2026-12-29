use crate::model::Model;

const ROOMS: &str = r#"
class Room(this.name, this.temp)
hall = Room("hall", 18)
lab = Room("lab", 23)
current = hall
o = {a: 1}
"#;

fn note_after(code: &str) -> Option<String> {
    let mut model = Model::new();
    model.tell(ROOMS);
    let answer = model.tell(code);
    assert!(answer.get("error").is_none(), "{code}: {answer}");
    Some(answer.get("note")?.as_str().unwrap().to_owned())
}

#[test]
fn overwriting_the_name_of_an_instance_is_reported() {
    for (code, names, property) in [
        ("hall := hall.temp + 1", "`hall`", "`hall.temp = …`"),
        ("hall = \"warm\"", "`hall`", "`hall.name = …`"),
        ("lab = 1\nhall = 2", "`hall`, `lab`", "`hall.temp = …`"),
    ] {
        let note = note_after(code).unwrap();
        assert!(note.contains(&format!("instance: {names}. ")), "{note}");
        assert!(note.contains(&format!("as in {property}. ")), "{note}");
    }
}

#[test]
fn other_changes_are_not_reported() {
    for code in [
        "hall.temp := 19",
        "hall = lab",
        "current = 5",
        "o = 5",
        "Room.remove(lab)",
    ] {
        assert_eq!(note_after(code), None, "{code}");
    }
}

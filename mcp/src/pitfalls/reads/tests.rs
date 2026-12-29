use nucleoid::{Runtime, statement};

use super::nameless_reads;

const WORLD: &str = r#"
class Room(this.name, this.temp)
hall = Room("hall", 18, floor=1)
class Film(this.length)
Film(90)
"#;

fn reads(code: &str) -> Vec<String> {
    let mut runtime = Runtime::new();
    runtime.run(WORLD).unwrap();
    runtime.run(code).expect(code);
    let program = statement::compile(code).unwrap();
    let reads = nameless_reads(&program.statements, &runtime.state);
    reads.into_iter().collect()
}

#[test]
fn a_property_of_no_instance_is_found() {
    for (code, expected) in [
        ("Room.temp", ["`Room.temp`"].as_slice()),
        ("Room.floor > 0", &["`Room.floor`"]),
        ("Room.hot = .temp > 20", &["`Room.temp`"]),
        ("every Room.hot = Room.temp > 20", &["`Room.temp`"]),
        ("if Room.temp > 40: throw \"too hot\"", &["`Room.temp`"]),
        (
            "if any Room.temp > 40 and Room.name == \"lab\": throw \"too hot\"",
            &["`Room.name`"],
        ),
        (
            "x = Room.temp + 1\n[x, Room.name]",
            &["`Room.temp`", "`Room.name`"],
        ),
    ] {
        assert_eq!(reads(code), expected, "{code}");
    }
}

#[test]
fn a_property_of_some_instance_is_not_reported() {
    for code in [
        "every Room.hot = .temp > 20",
        "if any Room.temp > 40: throw \"too hot\"",
        "if any r in Room: r.temp > 40: throw \"too hot\"",
        "all Room.temp > 10",
        "Room.limit = 5",
        "Room.map(.temp)",
        "Room.sum(.temp)",
        "Room[0].temp",
        "Room.length",
        "Film.length",
        "hall.temp",
        "\"Room.temp\"",
    ] {
        assert_eq!(reads(code), [""; 0], "{code}");
    }
}

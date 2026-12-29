use crate::model::Model;

const WORLD: &str = r#"
class Room(this.name, this.temp)
hall = Room("hall", 18)
xs = [1, 2]
class Shed
"#;

const PITFALLS: &[(&str, usize)] = &[
    ("shed = Shed", 1),
    ("class Box(w)", 1),
    ("class Hall(Room)", 1),
    ("class Box(this.w): area = .w * 2", 0),
    ("hall := 5", 0),
    ("every Room.temp > 0\nhall.temp", 2),
    ("hall.temprature", 0),
    ("hall.why", 1),
    ("hall.temp = null\nwarm = hall.temp + 1", 2),
    ("Room.temp", 3),
    ("xs.max", 3),
    ("hall == \"hall\"", 3),
    ("Room(\"hall\").temp", 1),
    ("for x in xs: x", 0),
];

fn note(code: &str) -> String {
    let mut model = Model::new();
    model.tell(WORLD);
    let answer = model.tell(code);
    let note = answer["note"].as_str();
    note.unwrap_or_else(|| panic!("{code}: {answer}"))
        .to_owned()
}

fn is_program(code: &str) -> bool {
    code.contains([' ', '(']) && !code.contains('…') && !code.ends_with(':')
}

#[test]
fn every_suggested_program_runs() {
    for (pitfall, suggested) in PITFALLS {
        let note = note(pitfall);
        let spans = note.split('`').skip(1).step_by(2);
        let programs = spans.filter(|code| is_program(code) && !pitfall.contains(code));
        let programs: Vec<&str> = programs.collect();
        assert_eq!(programs.len(), *suggested, "{note}");
        for code in programs {
            let mut model = Model::new();
            model.tell(WORLD);
            model.tell("r = hall\np = hall");
            let answer = model.tell(code);
            assert!(answer.get("error").is_none(), "{note}\n{code}: {answer}");
        }
    }
}

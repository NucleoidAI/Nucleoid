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

fn note_after(code: &str) -> Option<String> {
    let mut model = Model::new();
    model.tell(WORLD);
    let answer = model.tell(code);
    assert!(answer.get("error").is_none(), "{code}: {answer}");
    answer["note"].as_str().map(str::to_owned)
}

#[test]
fn a_generator_gets_the_note_of_the_list_or_quantifier_that_says_the_same() {
    for (generator, accepted) in [
        ("sum(r.tmp for r in Room)", "[r.tmp for r in Room].sum()"),
        (
            "any(r.tmp > 20 for r in Room)",
            "(any r in Room: r.tmp > 20)",
        ),
        (
            "max(n for n in hall.parts)",
            "[n for n in hall.parts].max()",
        ),
        (
            "sum(n * hall.floor for n in xs)",
            "[n * hall.floor for n in xs].sum()",
        ),
        (
            "any(Room.temp > n for n in xs)",
            "(any n in xs: Room.temp > n)",
        ),
        ("min(xs.max for n in xs)", "[xs.max for n in xs].min()"),
        ("all(xs.size > n for n in xs)", "(all n in xs: xs.size > n)"),
        (
            "any(r == \"hall\" for r in Room if hall == \"hall\")",
            "(any r in Room if hall == \"hall\": r == \"hall\")",
        ),
        (
            "\", \".join(Room(\"hall\").name for n in xs)",
            "\", \".join([Room(\"hall\").name for n in xs])",
        ),
    ] {
        let [note, expected] =
            [generator, accepted].map(|value| note_after(&format!("x = {value}")));
        assert!(expected.is_some(), "{accepted}");
        assert_eq!(note, expected, "{generator}");
    }
}

#[test]
fn a_generator_that_says_what_it_means_gets_no_note() {
    for code in [
        "x = sum(r.temp for r in Room if r.temp > 0)",
        "x = all(n > m - 5 for n in xs for m of xs)",
        "x = max(xs.length for xs in [\"hall\", \"lab\"])",
        "x = min(xs.temp for xs in Room)",
        "x = any(hall == \"hall\" for hall of Room.map(.name))",
        "x = \", \".join(r.name for r in Room)",
        "sheds = Shed\nx = sum(1 for shed in sheds)",
        "any(r.temp > 20 for r in Room)",
    ] {
        assert_eq!(note_after(code), None, "{code}");
    }
}

use nucleoid::Runtime;

use super::note;
use crate::tokens;

const WORLD: &str = r#"
class City(this.name, this.size)
City("Oslo", 7)
rome = City("Rome", 28)
City("Rome", 28)
class Box
def f(name): return 1
"#;

fn calls(code: &str) -> Option<String> {
    let mut runtime = Runtime::new();
    runtime.run(WORLD).unwrap();
    runtime.run(code).expect(code);
    let note = note(&tokens::of(code), &runtime.state)?;
    let (_, calls) = note.split_once(": ")?;
    let (calls, _) = calls.split_once(". ")?;
    Some(calls.to_owned())
}

#[test]
fn a_call_that_is_meant_to_find_an_instance_is_reported() {
    for (code, expected) in [
        ("City(\"Oslo\").size", "`City(\"Oslo\")`"),
        ("City(\"Oslo\").open = true", "`City(\"Oslo\")`"),
        ("City(name=\"Oslo\").size", "`City(\"Oslo\")`"),
        ("City(\"Oslo\", 7).size", "`City(\"Oslo\", …)`"),
        (
            "[City(\"Oslo\").size, City(\"Rome\").size, City(\"Oslo\").name]",
            "`City(\"Oslo\")`, `City(\"Rome\")`",
        ),
        (
            "repeat 2 as i:\n    City(\"Oslo\").size",
            "`City(\"Oslo\")`",
        ),
    ] {
        assert_eq!(calls(code).as_deref(), Some(expected), "{code}");
    }
}

#[test]
fn a_new_instance_is_not_reported() {
    for code in [
        "City(\"Oslo\")",
        "City(\"Lima\").size",
        "City(\"Lima\", 10).size",
        "cities = [City(\"Oslo\"), City(\"Oslo\")]",
        "City.find(c => c.name == \"Oslo\").size",
        "f(\"Oslo\")",
        "Box().size",
        "x = \"City(1).size\"",
    ] {
        assert_eq!(calls(code), None, "{code}");
    }
}

#[test]
fn the_suggested_search_finds_the_instance() {
    let mut runtime = Runtime::new();
    runtime.run(WORLD).unwrap();
    let code = "City(\"Oslo\").size";
    runtime.run(code).unwrap();
    let note = note(&tokens::of(code), &runtime.state).unwrap();
    let search = note.rsplit('`').nth(1).unwrap();
    let size = runtime.run(&format!("{search}.size")).unwrap();
    assert_eq!(size, nucleoid::Value::number(7));
}

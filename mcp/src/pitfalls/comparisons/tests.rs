use nucleoid::Runtime;

use super::unequal_kinds;
use crate::pitfalls::operands::Operands;
use crate::tokens;

const WORLD: &str = r#"
class City(this.name, this.next = null, this.tags = null, this.twin = null)
rome = City("Rome", tags=["old"])
oslo = City("Oslo", [rome], ["cold", "north"], rome)
lima = City("Lima", [oslo, rome], [], oslo)
towns = [rome, oslo]
names = ["Rome", "Oslo"]
"#;

fn unequal(code: &str) -> Vec<String> {
    let mut runtime = Runtime::new();
    runtime.run(WORLD).unwrap();
    let before = runtime.state.clone();
    runtime.run(code).expect(code);
    let tokens = tokens::of(code);
    let operands = Operands::of(&tokens, &before, &runtime.state);
    unequal_kinds(&operands).into_iter().collect()
}

#[test]
fn a_text_compared_with_an_instance_is_reported() {
    for (code, expected) in [
        ("rome == \"Rome\"", "`rome == \"Rome\"`"),
        (
            "City.filter(c => c.twin == \"Rome\")",
            "`c.twin == \"Rome\"`",
        ),
        (
            "City.filter(c => c.twin != \"Rome\")",
            "`c.twin != \"Rome\"`",
        ),
        ("City.filter(c => c.name == rome)", "`c.name == rome`"),
        ("every City.a = .twin == \"Rome\"", "`.twin == \"Rome\"`"),
        ("every City.b = this == \"Rome\"", "`this == \"Rome\"`"),
        ("oslo.twin == lima.name", "`oslo.twin == lima.name`"),
    ] {
        assert_eq!(unequal(code), [expected], "{code}");
    }
}

#[test]
fn a_text_among_instances_is_reported() {
    for (code, expected) in [
        ("\"Rome\" in towns", "`\"Rome\" in towns`"),
        ("\"Rome\" in City", "`\"Rome\" in City`"),
        (
            "those c in City: rome.name in c.next+",
            "`rome.name in c.next+`",
        ),
        (
            "City.filter(c => rome.name not in c.next)",
            "`rome.name not in c.next`",
        ),
        ("rome in oslo.tags", "`rome in oslo.tags`"),
        ("(oslo in names)", "`oslo in names`"),
        (
            "oslo.next.includes(\"Rome\")",
            "`oslo.next.includes(\"Rome\")`",
        ),
        ("names.contains(rome)", "`names.contains(rome)`"),
    ] {
        assert_eq!(unequal(code), [expected], "{code}");
    }
}

#[test]
fn a_comparison_that_may_hold_is_not_reported() {
    for code in [
        "rome == oslo.twin",
        "rome in lima.next",
        "rome in lima.next+",
        "rome in City",
        "City.filter(c => c.twin.name == \"Rome\")",
        "City.filter(c => c.name == \"Rome\")",
        "City.filter(c => c.twin == null)",
        "\"Rome\" in names",
        "\"old\" in rome.tags",
        "\"om\" in rome.name",
        "\"Rome\" in towns.map(.name)",
        "towns.includes(rome)",
        "for rome in names: rome",
        "[rome for rome in towns]",
        "any rome in towns: rome.name == \"Rome\"",
        "names.filter(rome => rome == \"Rome\")",
        "every City.next_name = .twin.name",
        "rome.id == \"rome\"",
        "rome := rome.name == \"Rome\" ? \"yes\" : \"no\"",
        "a = rome.name\na == \"Rome\"\na = rome",
        "\"rome == 'Rome'\"",
    ] {
        assert_eq!(unequal(code), [""; 0], "{code}");
    }
}

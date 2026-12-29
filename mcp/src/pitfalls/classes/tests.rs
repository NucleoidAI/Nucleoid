use nucleoid::{Runtime, statement};

use super::{Pitfalls, Shared};
use crate::tokens;

fn pitfalls(code: &str) -> Pitfalls {
    let mut runtime = Runtime::new();
    runtime.run("known := 1").unwrap();
    let before = runtime.state.clone();
    runtime.run(code).expect(code);
    let program = statement::compile(code).unwrap();
    Pitfalls::of(
        &tokens::of(code),
        &program.statements,
        &before,
        &runtime.state,
    )
}

#[test]
fn values_without_a_property_are_found() {
    for (code, dropped) in [
        (
            "class Solar(hours, produced)\ntoday = Solar(3)",
            ["`hours` for `Solar`", "`produced` for `Solar`"].as_slice(),
        ),
        ("class Room(this.name, temp)", &["`temp` for `Room`"]),
        (
            "class Room(name, temp):\n    this.name = name",
            &["`temp` for `Room`"],
        ),
        (
            "class Room:\n    def __init__(self, name, temp):\n        self.name = name",
            &["`temp` for `Room`"],
        ),
        (
            "class Room(this.name)\nhall = Room(\"hall\", 18)",
            &["`18` for `Room`"],
        ),
        (
            "class Room\nrooms = [Room(\"hall\"), Room(\"lab\", temp=23)]",
            &["`\"hall\"` for `Room`", "`\"lab\"` for `Room`"],
        ),
        (
            "class Animal(this.name)\nclass Dog(this.breed) extends Animal\nDog(\"Rex\", \"Pug\")",
            &["`\"Pug\"` for `Dog`"],
        ),
    ] {
        assert_eq!(pitfalls(code).dropped, dropped, "{code}");
    }
}

#[test]
fn a_name_for_the_class_itself_is_found() {
    let code = "class Box\nclass City(this.name)\na = Box\nb := City\nc = Box()\nd = [Box]";
    let names: Vec<String> = pitfalls(code)
        .aliases
        .into_iter()
        .map(|alias| format!("{} is {}", alias.name, alias.class))
        .collect();
    assert_eq!(names, ["a is Box", "b is City"]);
}

#[test]
fn a_class_among_the_parameters_is_meant_as_the_parent() {
    let pitfalls = pitfalls("class Animal(this.name)\nclass Dog(Animal)");
    assert_eq!(pitfalls.parents, ["`class Dog extends Animal`"]);
    assert_eq!(pitfalls.dropped, [""; 0]);
}

#[test]
fn a_name_in_the_body_is_shared_by_all_instances() {
    let code = "class Box(this.w):\n    half = .w / 2\na = Box(4)\nb = Box(8)";
    let shared = Shared {
        class: "Box".to_owned(),
        name: "half".to_owned(),
    };
    assert_eq!(pitfalls(code).shared, [shared]);
}

#[test]
fn a_class_that_means_what_it_says_is_not_reported() {
    for code in [
        "class Room(this.name, this.temp = 21)\nhall = Room(\"hall\", temp=18)",
        "class Room(name):\n    this.label = name + \"!\"\nhall = Room(\"hall\")",
        "class Room(name, ...temps):\n    this.name = name\n    this.temps = temps\nRoom(1, 2, 3)",
        "class Animal(this.name)\nclass Dog extends Animal\nrex = Dog(\"Rex\")",
        "class Animal(this.name)\nclass Dog(name) extends Animal\nrex = Dog(\"Rex\")",
        "class Animal(this.name)\nclass Dog(name) extends Animal:\n    super(name)\nDog(\"Rex\")",
        "class Room\nhall = Room(name=\"hall\")",
        "class Room:\n    def __init__(self, name):\n        self.name = name\nRoom(\"hall\")",
        "class Room(this.name):\n    known := known + 1\nRoom(\"hall\")",
        "rooms := 0\nclass Room(this.name):\n    rooms := rooms + 1\nRoom(\"hall\")",
        "def f(x): return x\nf(1, 2)",
        "class Room\nkind = Room\nkind.filter(r => r.temp > 20)",
        "class Room\nkind = Room\nkind.length",
        "class Room\nkind = Room\nfor room in kind: room.open = true",
    ] {
        assert_eq!(pitfalls(code), Pitfalls::default(), "{code}");
    }
}

use serde_json::Value;

use crate::docs::Docs;
use crate::model::Model;

const WORLD: &str = r#"
class Room(this.name, this.temp)
hall = Room("hall", 18)
xs = [3, 1, 2]
ys = [4, 5]
i = 1
x = 5
"#;

struct World(Model);

impl World {
    fn new(code: &str) -> Self {
        let mut world = Self(Model::new());
        let result = world.run(code);
        assert!(result.get("error").is_none(), "{code}\n{result}");
        world
    }

    fn run(&mut self, code: &str) -> Value {
        self.0.tell(code)
    }
}

fn blocks(guide: &str) -> Vec<(&str, &str)> {
    let mut parts = guide.split("```");
    let _introduction = parts.next();
    let parts: Vec<&str> = parts.collect();
    parts
        .chunks(2)
        .map(|pair| (pair[0].strip_prefix("nuc\n").unwrap(), pair[1]))
        .collect()
}

#[test]
fn every_block_and_claim_holds() {
    let mut claims = 0;
    for (code, prose) in blocks(Docs::guide()) {
        let mut world = World::new(code);
        let parts: Vec<&str> = prose.split('`').collect();
        for index in (1..parts.len()).step_by(2) {
            let (before, code) = (parts[index - 1], parts[index]);
            let next = parts.get(index + 1).zip(parts.get(index + 2));
            if before.ends_with("After ") {
                let result = world.run(code);
                assert!(result.get("error").is_none(), "{code}\n{result}");
            }
            match next {
                Some((&" is ", expected)) => {
                    let expected: Value = serde_json::from_str(expected).unwrap();
                    assert_eq!(world.run(code)["value"], expected, "{code}");
                    claims += 1;
                }
                Some((&" now fails with ", expected)) => {
                    let result = world.run(code);
                    assert_eq!(result["error"]["message"], **expected, "{code}");
                    claims += 1;
                }
                _ => {}
            }
        }
    }
    assert_eq!(claims, 41);
}

fn code_spans(text: &str) -> impl Iterator<Item = &str> {
    text.split('`').skip(1).step_by(2)
}

#[test]
fn every_silent_trap_runs_and_so_does_its_replacement() {
    let rows: Vec<Vec<&str>> = Docs::guide()
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| line.trim_matches('|').split(" | ").collect())
        .collect();
    assert_eq!(rows.len(), 17);
    for row in rows {
        let [trap, _, replacement] = row[..] else {
            panic!("{row:?}");
        };
        for code in code_spans(trap).chain(code_spans(replacement)) {
            if code.ends_with(':') {
                continue;
            }
            let result = World::new(WORLD).run(code);
            assert!(result.get("error").is_none(), "{code}\n{result}");
        }
    }
}

#[test]
fn every_silent_trap_is_real() {
    for (code, expected) in [
        (
            "class Lamp(name, watts)\ndesk = Lamp(\"desk\", 40)\ndesk.watts",
            "null",
        ),
        (
            "class Hall(Room)\nmain = Hall(\"main\", 40)\nmain.temp",
            "null",
        ),
        (
            "class Hall extends Room\nmain = Hall(\"main\", 40)\nmain.temp",
            "40",
        ),
        ("for n in [3, 1, 2]: x := x + n\nx", "5"),
        ("[xs.max, Room.count]", "[null,null]"),
        ("[xs.max(), Room.length]", "[3,1]"),
        ("[hall == \"hall\", \"hall\" in Room]", "[false,false]"),
        ("[hall.name == \"hall\", hall in Room]", "[true,true]"),
        ("[10, 9, 1].sort()", "[1,10,9]"),
        ("[10, 9, 1].sortBy(n => n)", "[1,9,10]"),
        ("7 // 2", "7"),
        ("Math.round(2.345, 2)", "2"),
        ("Math.round(2.345 * 100) / 100", "2.35"),
        ("xs + ys", r#""NaN""#),
        ("xs.map((n, i) => i)", "[null,null,null]"),
        ("Room({name: \"a\"}).name", r#"{"name":"a"}"#),
        (
            "Room(\"attic\", 27)\nevery r in Room: r.hot = r.temp > 20\nRoom.map(.hot)",
            "[false,null]",
        ),
        ("every Room.temp >= 20\nhall.temp", "18"),
        (
            "class Box(this.w): area = .w * 2\nb = Box(2)\nb.area",
            "null",
        ),
        (
            "class Box(this.w): this.area = .w * 2\nb = Box(2)\nb.area",
            "4",
        ),
        ("x is 6\nx", "6"),
        ("none = null\ny = none == null\ny", "null"),
        ("none = null\ny = none or 5\ny", "null"),
        ("none = null\ny = none ?? 5\ny", "5"),
        ("none = null\nnone == null", "true"),
        ("hall := hall.temp + 1\n[hall, Room[0].temp]", "[19,18]"),
    ] {
        let expected: Value = serde_json::from_str(expected).unwrap();
        assert_eq!(World::new(WORLD).run(code)["value"], expected, "{code}");
    }
}

#[test]
fn an_enclosing_parameter_is_out_of_reach_of_an_arrow_only() {
    let guide = Docs::guide();
    for (code, works) in [
        ("def warm(t): return Room.filter(r => r.temp > t)", false),
        ("def warm(t): return those r in Room: r.temp > t", true),
    ] {
        assert!(guide.contains(code), "{code}");
        let result = World::new(WORLD).run(&format!("{code}\nwarm(10)"));
        assert_eq!(result.get("error").is_none(), works, "{result}");
    }
}

#[test]
fn six_calls_take_a_generator_and_every_other_place_a_list() {
    let guide = Docs::guide();
    let runs = |code: &str| World::new(WORLD).run(code).get("error").is_none();
    for call in ["any", "all", "sum", "min", "max", "\", \".join"] {
        assert!(guide.contains(&format!("`{call}`")), "{call}");
        assert!(runs(&format!("{call}(r.temp for r in Room)")), "{call}");
    }
    for (code, works) in [
        ("sum(r.temp for r in Room if r.floor == 1)", true),
        ("[r.temp for r in Room].length", true),
        ("len(r for r in Room)", false),
    ] {
        assert!(guide.contains(code), "{code}");
        assert_eq!(runs(code), works, "{code}");
    }
}

#[test]
fn an_event_rule_acts_once_while_an_if_keeps_applying() {
    let facts = "class Product(this.name, this.stock)\ndebt = 0";
    for (word, debts) in [("if", [30, 60, 90]), ("when", [30, 30, 30])] {
        let mut world = World::new(&format!(
            "{facts}\n{word} any Product.stock < 10: debt += 30"
        ));
        let changes = [
            "oil = Product(\"oil\", 4)",
            "oil.stock = 3",
            "oil.stock = 2",
        ];
        let seen = changes.map(|change| world.run(&format!("{change}\ndebt"))["value"].clone());
        assert_eq!(seen, debts.map(Value::from), "{word}");
    }
}

#[test]
fn a_constraint_without_any_never_fires() {
    let class = "class Account(this.owner, this.balance)\nada = Account(\"Ada\", 100)";
    for (condition, fires) in [("any Account.balance", true), ("Account.balance", false)] {
        let mut world = World::new(&format!("{class}\nif {condition} < 0: throw \"overdrawn\""));
        let result = world.run("ada.balance = -5");
        assert_eq!(
            result.get("error").is_some(),
            fires,
            "{condition}: {result}"
        );
    }
}

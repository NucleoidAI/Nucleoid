use nucleoid::Runtime;

use super::absent_members;
use crate::pitfalls::operands::Operands;
use crate::tokens;

const WORLD: &str = r#"
class Room(this.name, this.temp, this.log, this.next = null)
hall = Room("hall", 18, [1, 2])
lab = Room("lab", 23, [3], hall)
xs = [3, 1, 2]
word = "hall"
o = {max: 1, list: [1, 2]}
class Task(this.name, this.end)
limits = [{max: 1}]
"#;

fn absent(code: &str) -> Vec<String> {
    let mut runtime = Runtime::new();
    runtime.run(WORLD).unwrap();
    let before = runtime.state.clone();
    runtime.run(code).expect(code);
    let tokens = tokens::of(code);
    let operands = Operands::of(&tokens, &before, &runtime.state);
    absent_members(&operands).into_iter().collect()
}

#[test]
fn a_property_that_no_list_text_or_class_has_is_reported() {
    for (code, expected) in [
        ("xs.max", "`xs.max`"),
        ("word.size", "`word.size`"),
        ("Room.count", "`Room.count`"),
        ("hall.log.max", "`hall.log.max`"),
        ("hall.temp.size", "`hall.temp.size`"),
        ("every Room.top = .log.max", "`.log.max`"),
        ("Room.map(r => r.log.last)", "`r.log.last`"),
        (
            "Room.filter(r => r.temp > 20).temp",
            "`Room.filter(…).temp`",
        ),
        ("[Room.sort(.name).first]", "`Room.sort(…).first`"),
        ("xs.reverse().first", "`xs.reverse().first`"),
        (
            "Room.filter(r => r.temp > 1).sortBy(.temp).first",
            "`.sortBy(…).first`",
        ),
        ("[r for r in Room].temp", "`[…].temp`"),
        ("(those r in Room: r.temp > 20).temp", "`(those …).temp`"),
        ("(lab.next+).name", "`(lab.next+).name`"),
    ] {
        assert_eq!(absent(code), [expected], "{code}");
    }
}

#[test]
fn a_property_of_clusters_is_reported() {
    for (code, expected) in [
        ("Room.clusters(.temp).first", "`Room.clusters(…).first`"),
        (
            "xs.clusters((a, b) => a + 1 == b).size",
            "`xs.clusters(…).size`",
        ),
    ] {
        assert_eq!(absent(code), [expected], "{code}");
    }
    assert_eq!(absent("xs.clusters(x => x).length"), [""; 0]);
}

#[test]
fn a_property_that_may_exist_is_not_reported() {
    for code in [
        "xs.length",
        "xs.max()",
        "Room.length",
        "Room.temp",
        "word.length",
        "xs.value",
        "o.max",
        "o.list.length",
        "Room.filter(r => r.temp > 20).length",
        "Room.find(r => r.temp > 20).temp",
        "Room.filter(r => r.temp > 20)[0].temp",
        "Room[0].temp",
        "[hall, lab][0].temp",
        "lab.next.temp",
        "lab.next.next.temp",
        "limits.map(xs => xs.max)",
        "[xs.max for xs in limits]",
        "limits.map(limit => limit.max)",
        "Math.PI",
        "every Room.sum = .temp + .temp",
        "\"xs.max\"",
        "nowhere = 5\nhall.temp",
        "hall := hall.temp + 1",
        "attic = Room(\"attic\", 12)\nattic := attic.temp + 1",
        "Task.limit = 5",
        "every Task.end = 5",
        "if any Task.start < 0: throw \"negative\"",
    ] {
        assert_eq!(absent(code), [""; 0], "{code}");
    }
}

use std::thread;

use nucleoid::Runtime;
use regex::Regex;

use super::hint;
use super::mistakes::MISTAKES;
use crate::worker::STACK_BYTES;

const WORLD: &str = r#"
class Room(this.name, this.temp, this.floor = 1)
class Task(this.name, this.skill, this.needs)
class Worker(this.name, this.skill)
hall = Room("hall", 18)
lab = Room("lab", 23)
api = Task("API", "rust", [])
ada = Worker("Ada", "rust")
xs = [3, 1, 2]
ys = [4, 5, 6]
o = {a: 1}
x = 4
a = 1
b = a + 1
total = 60
"#;

const MISTAKEN: &[(&str, &str)] = &[
    ("let y = 1", "`x = 1`"),
    ("const y = 1", "`x = 1`"),
    ("func f(y) { return y }", "`def f(x): return x + 1`"),
    ("print(x)", "`[a, b]`"),
    ("console.log(x)", "`[a, b]`"),
    ("while (x < 9) { x += 1 }", "`while x < 3: x := x + 1`"),
    ("len(xs)", "`xs.length`"),
    ("for i in range(3): x := x + i", "`0..<3`"),
    ("sum(xs)", "`xs.sum()`"),
    ("max(a, x)", "`Math.max(a, b)`"),
    ("int(\"3\")", "`Number(x)`"),
    ("Set(xs)", "`xs.distinct()`"),
    ("y = {\"Oslo\"}", "no sets"),
    ("y = {\"Oslo\", \"Rome\"}", "no sets"),
    ("y = {r.temp for r in Room}", "no sets"),
    ("xs.add(4)", "`xs.push(4)`"),
    ("xs.extend([4])", "`xs := xs.concat([4, 5])`"),
    ("xs.remove(3)", "`xs := xs.filter(x => x != 4)`"),
    ("y := xs + ys\n3 in y", "does not join lists"),
    ("y := xs + ys\ny.map(n => n)", "does not join lists"),
    ("Room.count()", "`Room.length`"),
    ("xs.sorted()", "`sortBy`"),
    ("import math", "`Math.sqrt(16)`"),
    ("JSON.stringify(o)", "JSON already"),
    ("del x", "`delete x`"),
    ("raise \"no\"", "throw"),
    ("assert x == 4", "`assert: total, 60`"),
    ("isinstance(hall, Room)", "`hall in Room`"),
    ("y = x is 4", "`==`"),
    (
        "Room.filter(it.temp > 20)",
        "`Room.filter(r => r.temp > 20)`",
    ),
    ("always hall.temp > 10", "`all r in Room: r.temp > 10`"),
    ("y = any(x > 3)", "`all r in Room: r.temp > 10`"),
    ("if (x > 3) { y = 1 }", "`if x > 3:`"),
    ("if x > 3 then y = 1", "`if x > 3:`"),
    ("for (r of Room) { r.temp := 1 }", "`for room in Room:`"),
    ("for i in 0..<3: x := x + i", "`repeat 3 as i:`"),
    ("[1..5]", "`1..<6`"),
    ("Room\n  .filter(r => r.temp > 20)", "one line"),
    ("hall?.temp", "`a.b ?? 0`"),
    ("[...xs, 4]", "`xs.concat([4])`"),
    ("Room.filter(.temp > 20)", "`Room.filter(r => r.temp > 20)`"),
    ("x++", "`x += 1`"),
    ("x++\ny = 2", "`x += 1`"),
    ("y = x +\n  2", "one line"),
    ("y = {\n  a: 1,\n  b: 2\n}", "`x = {a: 1, b: 2}`"),
    ("y = {r.name: r.temp for r in Room}", "list of pairs"),
    ("{a: 1}", "`({a: 1})`"),
    (
        "{\n  \"name\": \"ada\"\n}",
        "start with a value and a colon",
    ),
    ("{\n  'name': 'ada'\n}", "start with a value and a colon"),
    ("when x:\n    4: y = 1", "start with a value and a colon"),
    (
        "switch (x) {\n  4: y = 1\n}",
        "start with a value and a colon",
    ),
    (
        "Room { name: \"attic\", temp: 18 }",
        "`Room(name=\"attic\", temp=18)`",
    ),
    (
        "y = Room(name: \"attic\", temp: 1)",
        "`Room(name=\"attic\", temp=18)`",
    ),
    ("def f(y: int) -> int:\n    return y", "`def f(x):`"),
    ("match x:\n    case 4: \"four\"", "`elif`"),
    ("when x: 4: y = 1", "An event rule has one condition"),
    (
        "when x > 3: y = 1 else: y = 2",
        "An event rule has one condition",
    ),
    (
        "when x > 3:\n    y = 1\nelse:\n    y = 2",
        "follows its `if` directly",
    ),
    (
        "when x > 3:\n    y = 1\nelif x > 2:\n    y = 2",
        "follows its `if` directly",
    ),
    (
        "while x < 9: x := x + 1\nelse: y = 2",
        "`if x > 3: a := 5 else: a := 6`",
    ),
    ("when x > 3 { y = 1 }", "a colon and an indented body"),
    (
        "for room in Room: when room.temp > 20: x := x + 1",
        "`when any Room.temp > 30: .hot := true`",
    ),
    (
        "while x < 9\n    x := x + 1",
        "a colon and an indented body",
    ),
    ("repeat 3\n    x := x + 1", "a colon and an indented body"),
    (
        "class City(this.name)\n    this.big = true",
        "needs a colon",
    ),
    ("def f(n)\n    return n", "ends with a colon"),
    ("constraint: x < 100", "`every Room.hot = .temp > 30`"),
    (
        "every Room.temp > 20:\n    Room.hot = true",
        "`every Room.fee = .temp * 2 if .temp > 30 else 0`",
    ),
    ("class City(this.roads = [])", "an empty one too"),
    (
        "class Sun(this.hours, this.power = this.hours * 5)",
        "`every Room.fee = .temp * 2`",
    ),
    ("[r.name for r in Room for t in Task]", "one `for`"),
    (
        "len(r for r in Room if r.temp > 20)",
        "`[r.temp for r in Room].length`",
    ),
    (
        "sorted(r.temp for r in Room)",
        "`[r.temp for r in Room].sortBy(",
    ),
    ("sum((r.temp for r in Room))", "`sum(r.temp for r in Room)`"),
    ("y = (r.temp for r in Room)", "write a list"),
    (
        "Room.sum(r.temp for r in Room)",
        "`sum(r.temp for r in Room)`",
    ),
    (
        "max(r.temp for r in Room, default=0)",
        "`max(r.temp for r in Room) if Room.length > 0 else 0`",
    ),
    ("sum(Number(r.temp) for r in Room, 0)", "the only argument"),
    ("[(r.name, r.temp) for r in Room]", "Several make a list"),
    (
        "for room in Room: xs.push((room.name, room.temp))",
        "Several make a list",
    ),
    (
        "any(r.temp > 20 for r in Room: r.floor == 1)",
        "A generator filters with `if`",
    ),
    (
        "sum(r.temp for r in Room where r.floor == 1)",
        "A generator filters with `if`",
    ),
    ("sum(p * q for p, q in xs.zip(ys))", "One name"),
    ("[p * q for (p, q) in xs.zip(ys)]", "One name"),
    ("xs[0] = 9", "An item cannot be assigned"),
    ("[y, z] = [1, 2]", "one name a line"),
    ("delete hall", "`Room.remove(hall)`"),
    ("a = b + 1", "`a := b + 1`"),
    (
        "every Task.late = any Task.late",
        "`every Task.before = (.needs+)`",
    ),
    ("Room(\"hall\", 18).temp := 19", "creates another instance"),
    (
        "every Room.hot := true",
        "`for room in Room: room.hot := true`",
    ),
    (
        "if any r in Room:\n    if r.temp > 40: throw \"hot\"",
        "between the instances and the action",
    ),
    (
        "if any r in Room with r.temp > 40: throw \"hot\"",
        "between the instances and the action",
    ),
    (
        "if any r in Room if r.temp > 40: throw \"hot\"",
        "between the instances and the action",
    ),
    (
        "every r in Room:\n    if r.temp > 20: r.hot = true",
        "takes no block",
    ),
    ("obj:4.temp = 5", "obj:4 is no name"),
    ("suppose hall.temp := 30: hall.temp", "takes `=`"),
    ("ys = [(\"Ada\", 1), (\"Bo\", 2)]", "`xs = [1, 2]`"),
    (
        "class Hut:\n    warm = .temp > 20\nhut = Hut()",
        "starts with `this.`",
    ),
    ("while true: x := x + 1", "several runs"),
    ("def f(n): return f(n + 1)\nf(1)", "`repeat 3 as i:`"),
    ("x, b", "`[x, total]`"),
    ("every Room in xs is unique", "after a colon"),
    ("while x < 9:\n    break", "no `break`"),
    ("repeat 3 as i:\n    continue", "no `break`"),
    ("y = .temp * 2", "`y = hall.temp * 2`"),
    (
        "class R(this.a):\n    .b = .a + 1",
        "`every Room.hot = .temp > 30`",
    ),
    ("solve a in 0..<9:\n    b > 5", "one condition"),
    ("y = solve a in 0..<9: b > 5", "on a line of its own"),
    ("[n for n in 0..<10: n * 5 >= 24]", "filters with `if`"),
    (
        "[r.name for r in Room where r.temp > 20]",
        "filters with `if`",
    ),
    ("y = if x > 3 then 1 else 2", "`y = 1 if x > 3 else 2`"),
    ("\"{} is {}\".format(x, b)", "f-string"),
    ("\"2.5\".toFixed(2)", "`Number(\"2.5\").toFixed(2)`"),
    ("f\"{x:.2f}\"", "takes no format"),
    ("\"abc\".foo()", "Look at the value first"),
];

const CAPTURED: [&str; 3] = [
    "[1, 2].map(p => [10, 20].map(q => p * q))",
    "def warm(limit): return Room.filter(r => r.temp > limit)\nwarm(20)",
    "[[w.name for w in Worker if w.skill == t.skill] for t in Task]",
];

const RUNNABLE_IN_PART: [&str; 15] = [
    "while",
    ".parents+",
    "at least 2",
    "exactly 1",
    "if x > 3:",
    "for room in Room:",
    "repeat 3 as i:",
    "def f(x):",
    "this.hot = .temp > 30",
    "this.",
    "=",
    "for",
    "`",
    "if",
    ":=",
];

fn hinted(code: &str) -> Option<(String, Option<&'static str>)> {
    let code = code.to_owned();
    let worker = thread::Builder::new().stack_size(STACK_BYTES);
    let run = worker.spawn(move || {
        let mut runtime = Runtime::new();
        runtime.run(WORLD).unwrap();
        let error = runtime.run(&code).err()?;
        Some((error.message(), hint(&error, &code)))
    });
    run.unwrap().join().unwrap()
}

#[test]
fn a_foreign_form_gets_its_hint() {
    let mut accepted = Vec::new();
    for (code, expected) in MISTAKEN {
        let Some((message, hint)) = hinted(code) else {
            accepted.push(code);
            continue;
        };
        assert!(
            hint.is_some_and(|hint| hint.contains(expected)),
            "{code:?} fails with {message:?} and gets {hint:?}"
        );
    }
    let few = MISTAKEN.len() / 10;
    assert!(accepted.len() <= few, "no mistakes any more: {accepted:?}");
}

#[test]
fn a_captured_parameter_is_explained() {
    for code in CAPTURED {
        let (message, hint) = hinted(code).unwrap();
        assert!(
            hint.is_some_and(|hint| hint.contains("cannot read a parameter")),
            "{code:?} fails with {message:?} and gets {hint:?}"
        );
    }
}

#[test]
fn an_unknown_name_gets_no_hint() {
    assert_eq!(hinted("quantity * 2").unwrap().1, None);
}

#[test]
fn every_pattern_can_match() {
    for mistake in MISTAKES {
        for pattern in [mistake.message, mistake.line] {
            assert!(Regex::new(pattern).is_ok(), "{pattern}");
        }
    }
}

#[test]
fn every_suggested_program_runs() {
    let hints = MISTAKES.iter().map(|mistake| mistake.hint);
    for hint in hints.chain([super::CAPTURE]) {
        for code in hint.split('`').skip(1).step_by(2) {
            if RUNNABLE_IN_PART.contains(&code) || !code.contains([' ', '.', '(']) {
                continue;
            }
            let mut runtime = Runtime::new();
            runtime.run(WORLD).unwrap();
            let suggested = format!("limit = 20\nt = api\n{code}");
            let outcome = runtime.run(&suggested);
            let fine = match &outcome {
                Ok(_) => true,
                Err(error) => error.message().contains("reason"),
            };
            assert!(fine, "`{code}` in {hint:?}: {outcome:?}");
        }
    }
}

#[test]
fn every_listed_method_exists() {
    let (_, hint) = hinted("xs.foo()").unwrap();
    let (shared, of_lists) = hint.unwrap().split_once("lists also").unwrap();
    let names = |text: &'static str| text.split('`').skip(1).step_by(2);
    let of_classes = names(shared).map(|name| format!("Room.{name}()"));
    let of_lists = names(shared)
        .chain(names(of_lists))
        .map(|name| format!("xs.{name}()"));
    for call in of_classes.chain(of_lists) {
        let message = hinted(&call).map(|(message, _)| message);
        assert!(
            message.is_none_or(|message| !message.contains("is not a function")),
            "{call}"
        );
    }
}

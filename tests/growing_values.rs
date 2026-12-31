use std::io::Write;
use std::process::{Command, Stdio};

use nucleoid::transaction::Transaction;
use nucleoid::{ErrorKind, ObjectId, Runtime, Value};

const CLASS: &str = "class Room(this.log)\nroom = Room";
const ENDLESS: &str = "Loop did not terminate";

const SESSION: &str = r#"class Room(this.log)
room = Room([1, 2])
log = ["ada"]
size = log.length
$Room.end = $Room.log[-1]
note = "a"

log.push("bo")
log.shift()

repeat 4 as i:
    try:
        room.log.push(i)
        if i == 2: throw "no"
    catch: note += "!"

note := "b" + note
log.push("cy", missing)
delete size
.undo
.undo
.state
[note, note@first, note@previous]
.undo
.undo
.undo
.state
[room.log, room.log@previous, log, log@first, size]
.redo
.redo
.redo
.redo
.redo
.redo
.state
[room.log, room.log@previous, room.log@2, room.end]
[note, note@1, note@previous, log, log@1]
room.log.push(9)
[room.log, room.log@previous, room.end]
"#;
const TRANSCRIPT: &str = r#"null
{"id":"room","log":[1.0,2.0]}
ada
1
null
a
2
ada
null
ba!
true
Undid 'delete size'.
Undid 'note := "b" + note'.
state (5 variables, 1 class)
  room = {"end":3.0,"id":"room","log":[1.0,2.0,0.0,1.0,3.0]}
  log = ["bo"]
  note = "a!"
  i = 3.0
  size = 1.0
  class Room (1 instance)
    room = {"end":3.0,"id":"room","log":[1.0,2.0,0.0,1.0,3.0]}
a!,a,a
Undid 'repeat 4 as i: ...'.
Undid 'log.shift()'.
Undid 'log.push("bo")'.
state (4 variables, 1 class)
  room = {"end":2.0,"id":"room","log":[1.0,2.0]}
  log = ["ada"]
  note = "a"
  size = 1.0
  class Room (1 instance)
    room = {"end":2.0,"id":"room","log":[1.0,2.0]}
1,2,undefined,ada,ada,1
Redid 'log.push("bo")'.
Redid 'log.shift()'.
Redid 'repeat 4 as i: ...'.
Redid 'note := "b" + note'.
Redid 'delete size'.
Nothing to redo.
state (4 variables, 1 class)
  room = {"end":3.0,"id":"room","log":[1.0,2.0,0.0,1.0,3.0]}
  log = ["bo"]
  note = "ba!"
  i = 3.0
  class Room (1 instance)
    room = {"end":3.0,"id":"room","log":[1.0,2.0,0.0,1.0,3.0]}
1,2,0,1,3,1,2,0,1,1,2,0,1,3
ba!,a!,a!,bo,ada,bo
6
1,2,0,1,3,9,1,2,0,1,3,9
"#;

struct Generator(u64);

impl Generator {
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound
    }
}

trait Item: Copy + PartialEq {
    fn one(self) -> String;
    fn all(items: &[Self]) -> String;
}

impl Item for usize {
    fn one(self) -> String {
        self.to_string()
    }

    fn all(items: &[Self]) -> String {
        format!("{items:?}").replace(' ', "")
    }
}

impl Item for char {
    fn one(self) -> String {
        format!("\"{self}\"")
    }

    fn all(items: &[Self]) -> String {
        format!("\"{}\"", String::from_iter(items))
    }
}

#[derive(Clone)]
struct Model<T>(Vec<Vec<T>>);

impl<T: Item> Model<T> {
    fn current(&self) -> &[T] {
        self.0.last().unwrap()
    }

    fn change(&mut self, next: Vec<T>) {
        if self.current() != next {
            self.0.push(next);
        }
    }

    fn reads(&self, slot: &str) -> String {
        let every: Vec<String> = (0..=self.0.len())
            .map(|version| format!("{slot}@{version}"))
            .collect();
        format!(
            "[{slot}, {slot}.length, {slot}[-1], {slot}[1:], {slot}@first, {slot}@last, {slot}@previous, {}]",
            every.join(", ")
        )
    }

    fn expected(&self) -> String {
        let current = self.current();
        let previous = self.0.iter().rev().nth(1);
        let mut shown = vec![
            T::all(current),
            current.len().to_string(),
            current.last().map_or("null".to_string(), |last| last.one()),
            T::all(current.get(1..).unwrap_or_default()),
            T::all(&self.0[0]),
            T::all(current),
            previous.map_or("null".to_string(), |items| T::all(items)),
        ];
        shown.extend(self.0.iter().map(|items| T::all(items)));
        shown.push("null".to_string());
        format!("[{}]", shown.join(","))
    }
}

type Change<T> = fn(&mut Generator, &str, &mut Model<T>) -> String;

fn change_list(generator: &mut Generator, slot: &str, model: &mut Model<usize>) -> String {
    let mut items = model.current().to_vec();
    let (item, other) = (generator.below(10), generator.below(10));
    let at = generator.below(items.len() + 1);
    let statement = match generator.below(12) {
        0..=2 => {
            items.push(item);
            format!("{slot}.push({item})")
        }
        3 => {
            items.extend([item, other]);
            format!("{slot}.append({item}, {other})")
        }
        4 => {
            items.pop();
            format!("{slot}.pop()")
        }
        5 => {
            items.drain(..items.len().min(1));
            format!("{slot}.shift()")
        }
        6 => {
            items.insert(0, item);
            format!("{slot} := [{item}].concat({slot})")
        }
        7 => {
            items.extend([item, other]);
            format!("{slot} := {slot}.concat([{item}, {other}])")
        }
        8 => {
            items.insert(at, item);
            format!("{slot} := {slot}[:{at}].concat([{item}], {slot}[{at}:])")
        }
        9 => {
            items.sort_unstable();
            format!("{slot}.sort()")
        }
        10 if !items.is_empty() => {
            let first = items[0];
            model.change(items[1..].to_vec());
            items.push(first);
            format!("{slot}.push({slot}.shift())")
        }
        _ => {
            items.drain(..at);
            format!("{slot} := {slot}[{at}:]")
        }
    };
    model.change(items);
    statement
}

fn change_text(generator: &mut Generator, slot: &str, model: &mut Model<char>) -> String {
    let mut text = model.current().to_vec();
    let part = ['a', 'é', '語', 'z'][generator.below(4)];
    let at = generator.below(text.len() + 1);
    let statement = match generator.below(9) {
        0..=3 => {
            text.push(part);
            format!("{slot} += \"{part}\"")
        }
        4 => {
            text.insert(0, part);
            format!("{slot} := \"{part}\" + {slot}")
        }
        5 => {
            text.drain(..at);
            format!("{slot} := {slot}[{at}:]")
        }
        6 => {
            text.truncate(at);
            format!("{slot} := {slot}[:{at}]")
        }
        7 => {
            text.insert(at, part);
            format!("{slot} := {slot}[:{at}] + \"{part}\" + {slot}[{at}:]")
        }
        _ => {
            text = vec![part; 90];
            format!("{slot} := {}", char::all(&text))
        }
    };
    model.change(text);
    statement
}

fn run(runtime: &mut Runtime, source: &str) -> Value {
    runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}\n{error}"))
}

fn answer(runtime: &mut Runtime, source: &str) -> String {
    let value = run(runtime, source);
    runtime.serialize_json(&value).unwrap().replace(".0", "")
}

fn follow<T: Item>(setup: &str, slot: &str, first: &[T], change: Change<T>) {
    for seed in 0..30 {
        let mut generator = Generator(seed);
        let mut runtime = Runtime::new();
        run(&mut runtime, setup);
        let mut model = Model(vec![first.to_vec()]);
        for _ in 0..25 {
            let mut changed = model.clone();
            let statement = change(&mut generator, slot, &mut changed);
            let failing = format!("try:\n    {statement}\n    throw \"no\"\ncatch: pass");
            match generator.below(8) {
                0 => {
                    run(&mut runtime, &format!("try: {statement}\ncatch: pass"));
                    model = changed;
                }
                1 => {
                    run(&mut runtime, &failing);
                }
                2 => {
                    let refused = runtime.run(&format!("{statement}\nthrow \"no\""));
                    assert_eq!(refused.unwrap_err().message(), "no", "{statement}");
                }
                3 => {
                    let (_, mut change) = runtime.run_undoable(&statement).unwrap();
                    change.rollback(&mut runtime.state, &mut runtime.graph);
                }
                4 => {
                    let supposed =
                        format!("suppose:\n    {statement}\n    {}", changed.reads(slot));
                    assert_eq!(answer(&mut runtime, &supposed), changed.expected());
                }
                5 => {
                    let failing = failing.replace('\n', "\n    ");
                    let supposed = format!("suppose:\n    {failing}\n    {}", model.reads(slot));
                    assert_eq!(answer(&mut runtime, &supposed), model.expected());
                }
                _ => {
                    run(&mut runtime, &statement);
                    model = changed;
                }
            }
            assert_eq!(
                answer(&mut runtime, &model.reads(slot)),
                model.expected(),
                "{seed}: {statement}"
            );
        }
    }
}

fn follow_parameter<T: Item>(first: &[T], change: Change<T>) {
    for seed in 0..60 {
        let mut generator = Generator(seed);
        let mut model = Model(vec![first.to_vec()]);
        let mut body = String::new();
        for _ in 0..generator.below(30) {
            let statement = change(&mut generator, "log", &mut model);
            let ending = ["", "\n        throw \"no\""][generator.below(2)];
            body += &match generator.below(3) {
                0 => format!("    try:\n        {statement}{ending}\n    catch: pass\n"),
                _ => format!("    {statement}\n"),
            };
        }
        let source = format!(
            "def change(log):\n{body}    return {}\nchange({})",
            model.reads("log"),
            T::all(first)
        );
        assert_eq!(
            answer(&mut Runtime::new(), &source),
            model.expected(),
            "{source}"
        );
    }
}

#[test]
fn every_version_of_a_changing_list_stays_readable() {
    follow("log = []", "log", &[], change_list);
    follow("log = [3, 1, 2, 0]", "log", &[3, 1, 2, 0], change_list);
    follow(
        &format!("{CLASS}([5, 4])"),
        "room.log",
        &[5, 4],
        change_list,
    );
    follow_parameter(&[], change_list);
    follow_parameter(&[1, 2, 3], change_list);
}

#[test]
fn every_version_of_a_changing_text_stays_readable() {
    follow("note = \"\"", "note", &[], change_text);
    follow(
        &format!("{CLASS}(\"aé\")"),
        "room.log",
        &['a', 'é'],
        change_text,
    );
    follow_parameter(&['語'], change_text);
}

#[test]
fn a_method_works_on_the_list_that_was_read_before_its_arguments() {
    for (first, call, expected) in [
        (
            "[1, 2, 3]",
            "LOG.push(LOG.shift())",
            "[4,[1,2,3,1],[1,2,3],[2,3],[2,3],[1,2,3,1],null]",
        ),
        (
            "[1, 2, 3]",
            "LOG.push(LOG.pop(), LOG.pop())",
            "[5,[1,2,3,3,2],[1,2,3],[1],[1,2],[1],[1,2,3,3,2]]",
        ),
        (
            "[1, 2]",
            "LOG.push(LOG.push(5))",
            "[3,[1,2,3],[1,2],[1,2,5],[1,2,5],[1,2,3],null]",
        ),
        (
            "[1, 2]",
            "LOG.push(LOG)",
            "[3,[1,2,[1,2]],[1,2],[1,2],[1,2,[1,2]],null,null]",
        ),
        (
            "[]",
            "LOG.push(LOG.pop())",
            "[1,[null],[],[],[null],null,null]",
        ),
        (
            "[1, 2, 3]",
            "LOG[LOG.pop() - 2]",
            "[2,[1,2],[1,2,3],[1,2,3],[1,2],null,null]",
        ),
        (
            "[1, 2, 3]",
            "LOG[LOG.push(9) - 5]",
            "[3,[1,2,3,9],[1,2,3],[1,2,3],[1,2,3,9],null,null]",
        ),
        (
            "[1, 2, 3]",
            "LOG.at(LOG.shift())",
            "[2,[2,3],[1,2,3],[1,2,3],[2,3],null,null]",
        ),
        (
            "[1, 2, 3]",
            "LOG[:LOG.pop()]",
            "[[1,2,3],[1,2],[1,2,3],[1,2,3],[1,2],null,null]",
        ),
        (
            "[1, 2, 3]",
            "LOG.slice(LOG.shift(), LOG.length)",
            "[[2],[2,3],[1,2,3],[1,2,3],[2,3],null,null]",
        ),
    ] {
        let reads = "[answer, LOG, LOG@first, LOG@previous, LOG@1, LOG@2, LOG@3]";
        for (source, slot) in [
            (format!("log = {first}\nanswer = {call}\n{reads}"), "log"),
            (
                format!("{CLASS}({first})\nanswer = {call}\n{reads}"),
                "room.log",
            ),
            (
                format!(
                    "def change(log):\n    answer = {call}\n    return {reads}\nchange({first})"
                ),
                "log",
            ),
        ] {
            let source = source.replace("LOG", slot);
            assert_eq!(answer(&mut Runtime::new(), &source), expected, "{source}");
        }
    }
}

#[test]
fn a_read_in_place_answers_like_a_read_of_a_copy() {
    for items in ["[]", "[null]", "[5, 7, 8]"] {
        let mut runtime = Runtime::new();
        run(&mut runtime, &format!("log = {items}"));
        for read in [
            "length",
            "length()",
            "size()",
            "len()",
            "len(1)",
            "isEmpty()",
            "is_empty()",
            "isNotEmpty()",
            "at()",
            "at(1)",
            "at(-1)",
            "at(9)",
            "slice()",
            "slice(1)",
            "slice(-2, 9)",
            "first()",
            "First()",
            "first(x => x == 7)",
            "last()",
            "Last()",
            "last(x => x == 7)",
            "Any()",
            "Any(x => x == 7)",
            "Count()",
            "Count(x => x == 7)",
        ] {
            let stored = run(&mut runtime, &format!("log.{read}"));
            let copied = run(&mut runtime, &format!("{items}.{read}"));
            assert_eq!(
                format!("{stored:?}"),
                format!("{copied:?}"),
                "{items}.{read}"
            );
        }
    }
}

#[test]
fn an_argument_may_replace_or_delete_the_list_or_fail() {
    for (body, change, expected) in [
        (
            "log := [7, 8, 9]\n    return 4",
            "log.push(act())",
            "[[1,2,4],[1,2],[7,8,9],[1,2,4]]",
        ),
        (
            "delete log\n    return 4",
            "log.push(act())",
            "[[1,2,4],[1,2,4],null,null]",
        ),
        (
            "log.push(8)\n    throw \"no\"",
            "try: log.push(5, act())\ncatch: log.push(6)",
            "[[1,2,6],[1,2],[1,2,6],null]",
        ),
        (
            "try:\n        log.push(8)\n        throw \"no\"\n    catch: pass\n    return 3",
            "log.push(act())",
            "[[1,2,3],[1,2],[1,2,3],null]",
        ),
    ] {
        let source = format!(
            "log = [1, 2]\ndef act():\n    {body}\n{change}\n[log, log@first, log@1, log@2]"
        );
        assert_eq!(answer(&mut Runtime::new(), &source), expected, "{source}");
    }
}

#[test]
fn an_owner_is_evaluated_again_before_the_changed_list_is_stored() {
    for (body, change, expected) in [
        (
            "room.log.push(7)\n    return room",
            "act().log.push(2)",
            "[5,[1,2,3,7,2],[1,2,3,7],[1,2,3,7,7],[4],2]",
        ),
        (
            "room.log.pop()\n    return room",
            "act().log.pop()",
            "[2,[1],[1,2],[1],[4],2]",
        ),
        (
            "room.log := [5, 6]\n    return room",
            "act().log.shift()",
            "[5,[6],[5,6],[6],[4],2]",
        ),
        (
            "if calls == 2: delete room.log\n    return room",
            "act().log.shift()",
            "[1,[2,3],null,null,[4],2]",
        ),
        (
            "return room if calls == 1 else other",
            "act().log.push(3)",
            "[4,[1,2,3],null,null,[1,2,3,3],2]",
        ),
        (
            "return room if calls == 1 else 5",
            "act().log.push(3)",
            "[4,[1,2,3],null,null,[4],2]",
        ),
        (
            "return room if calls == 1 else missing",
            "act().log.push(3)",
            "[\"failed\",[1,2,3],null,null,[4],0]",
        ),
    ] {
        let source = format!(
            "{CLASS}([1, 2, 3])\nother = Room([4])\ncalls = 0\ndef act():\n    calls := calls + 1\n    {body}\nanswer = 0\ntry: answer := {change}\ncatch: answer := \"failed\"\n[answer, room.log, room.log@1, room.log@2, other.log, calls]"
        );
        assert_eq!(answer(&mut Runtime::new(), &source), expected, "{source}");
    }
}

#[test]
fn a_hypothesis_lists_a_growing_value_only_while_it_differs_from_its_start() {
    let setup = format!(
        "{CLASS}([1, 2])\nlog = [1, 2]\nnote = \"tea\"\nroom.log.push(3)\nlog.push(3)\nnote += \"!\"\n"
    );
    for (changes, changed) in [
        ("log.push(4)\n    log.shift()", "[\"log\"]"),
        ("log.push(4)\n    log.pop()", "[]"),
        ("room.log.push(4)\n    room.log.shift()", "[\"room.log\"]"),
        ("room.log.push(4)\n    room.log.pop()", "[]"),
        ("note += \"?\"", "[\"note\"]"),
        ("note += \"?\"\n    note = \"tea!\"", "[]"),
    ] {
        let model = format!("found = suppose:\n    {changes}\n    model |> diff |> nodes\nfound");
        let together = format!("{setup}{model}");
        assert_eq!(answer(&mut Runtime::new(), &together), changed, "{changes}");

        let mut runtime = Runtime::new();
        run(&mut runtime, &setup);
        assert_eq!(answer(&mut runtime, &model), changed, "{changes}");
    }
}

#[test]
fn a_rule_changes_a_list_that_other_rules_follow() {
    for (source, expected) in [
        (
            "log = []\nsize = log.length\nheat = 20\nwhen heat > 25: log.push(heat)\nheat = 30\nheat = 10\nheat = 40\n[log, size]",
            "[[30,40],2]",
        ),
        (
            "log = []\nseen = []\nsize = seen.length\nwhen log.length > 1: seen.push(log[-1])\nlog.push(1)\nlog.push(2)\nlog.shift()\nlog.push(3)\n[log, seen, size]",
            "[[2,3],[2,3],2]",
        ),
        (
            "log = []\nsize = log.length\nif log.length > 2: log.shift()\nrepeat 6 as i: log.push(i)\n[log, size, log@previous, log@1]",
            "[[4,5],2,[3,4,5],[0]]",
        ),
        (
            "class Room(this.log)\nroom = Room([])\n$Room.size = $Room.log.length\nif $Room.log.length > 2: $Room.log.shift()\nrepeat 6 as i: room.log.push(i)\n[room.log, room.size, room.log@previous]",
            "[[4,5],2,[3,4,5]]",
        ),
        (
            "log = [1, 2]\nsize = log.length\nif log.length >= 0: log.pop()\nlog.push(3)\n[log, size]",
            "[[1],1]",
        ),
    ] {
        assert_eq!(answer(&mut Runtime::new(), source), expected, "{source}");
    }
}

#[test]
fn a_refused_change_puts_deleted_variables_back_in_turn() {
    const SHORTEN: &str = "log.push(3)\n        delete log";
    for (first, second, expected) in [
        ("delete z", SHORTEN, ["a", "log", "z"]),
        (SHORTEN, "delete z", ["a", "z", "log"]),
    ] {
        let source = format!(
            "a = 1\nlog = [1]\nz = 2\ntry:\n    log.push(2)\n    try:\n        {first}\n    catch: pass\n    try:\n        {second}\n    catch: pass\n    throw \"no\"\ncatch: pass"
        );
        let mut runtime = Runtime::new();
        run(&mut runtime, &source);
        let names: Vec<&str> = runtime.state.variables().map(|(name, _)| name).collect();
        assert_eq!(names, expected, "{source}");
    }
}

#[test]
fn a_step_counts_the_changes_that_it_makes_and_takes_back() {
    let counts = [
        "log.push(2)",
        "repeat 3 as i: log.push(i)",
        "repeat 3 as i:\n    try: log.push(i)\n    catch: pass",
        "repeat 3 as i:\n    try: note += \"!\"\n    catch: pass",
        "repeat 3 as i:\n    try: room.log.push(i)\n    catch: pass",
    ]
    .map(|source| {
        let mut runtime = Runtime::new();
        run(
            &mut runtime,
            "log = [1]\nnote = \"tea\"\nsize = log.length\nroom = {log: [1]}",
        );
        let (_, mut change) = runtime.run_undoable(source).unwrap();
        let made = change.len();
        let mut back = change.rollback_undoable(&mut runtime.state, &mut runtime.graph);
        let taken_back = back.len();
        let again = back.rollback_undoable(&mut runtime.state, &mut runtime.graph);
        [made, taken_back, again.len()]
    });
    assert_eq!(counts, [[5; 3], [13; 3], [21; 3], [12; 3], [12; 3]]);
}

fn indented(source: &str) -> String {
    source.replace('\n', "\n    ")
}

#[test]
fn an_input_that_is_taken_back_keeps_its_changes_and_not_a_copy_for_each() {
    for (first, change) in [
        ("log = [0]", "log.push(i)"),
        ("log = [0]", "log.shift()\nlog.append(i, i)"),
        ("note = \"tea\"", "note += \"reading \""),
        ("class Room(this.log)\nroom = Room([0])", "room.log.push(i)"),
    ] {
        let tried = format!("try:\n    {}\ncatch: pass", indented(change));
        for pass in [change, &tried] {
            let kept = [250, 500].map(|count| {
                let mut runtime = Runtime::new();
                run(&mut runtime, first);
                let source = format!("repeat {count} as i:\n    {}", indented(pass));
                let (_, mut change) = runtime.run_undoable(&source).unwrap();
                let made = change.len();
                let back = change.rollback_undoable(&mut runtime.state, &mut runtime.graph);
                assert_eq!(back.len(), made, "{source}");
                format!("{back:?}").len()
            });
            assert!(kept[1] < 3 * kept[0], "{pass}: {kept:?}");
        }
    }
}

#[test]
fn lists_that_an_input_makes_again_are_taken_back_in_the_same_order() {
    for source in [
        "log.push(2)
notes.push(3)
delete log
delete notes
log := [4]
notes := [5]
log.push(6)
notes.push(7)",
        "room.log.push(2)
room.notes.push(3)
delete room.log
delete room.notes
room.log := [4]
room.notes := [5]
room.log.push(6)
room.notes.push(7)",
    ] {
        let mut runtime = Runtime::new();
        run(
            &mut runtime,
            "class Room(this.log, this.notes)
room = Room([0], [1])
log := [0]
notes := [1]",
        );
        let (_, mut change) = runtime.run_undoable(source).unwrap();
        let after = format!("{:?}", runtime.state);
        let (mut state, mut graph) = (runtime.state.clone(), runtime.graph.clone());
        change.clone().rollback(&mut state, &mut graph);

        let mut back = change.rollback_undoable(&mut runtime.state, &mut runtime.graph);
        assert_eq!(format!("{:?}", runtime.state), format!("{state:?}"));
        back.rollback(&mut runtime.state, &mut runtime.graph);
        assert_eq!(format!("{:?}", runtime.state), after);
    }
}

#[test]
fn a_change_that_finds_an_empty_list_is_still_a_step() {
    for source in ["log.pop()", "log.shift()", "log.push()"] {
        let mut runtime = Runtime::new();
        run(&mut runtime, "log = []");
        let (_, change) = runtime.run_undoable(source).unwrap();
        assert_eq!(change.len(), 1, "{source}");
        assert_eq!(
            answer(&mut runtime, "[log, log@1]"),
            "[[],null]",
            "{source}"
        );
    }
}

#[test]
fn a_host_may_write_a_property_between_two_changes() {
    let mut runtime = Runtime::new();
    run(
        &mut runtime,
        &format!("{CLASS}([1, 2, 3, 4])\nroom.log.push(5)"),
    );
    let Value::Object(room) = run(&mut runtime, "room") else {
        panic!("room is an object");
    };
    let data = runtime.state.object_mut(&room).unwrap();
    let written = Value::List(vec![Value::Number(8.0), Value::Number(9.0)]);
    data.properties.insert("log".to_string(), written);

    let reads = "[room.log, room.log@first, room.log@previous, room.log@last]";
    let kept = "[[8,9],[1,2,3,4],[1,2,3,4],[1,2,3,4,5]]";
    assert_eq!(answer(&mut runtime, reads), kept);

    run(
        &mut runtime,
        "try:\n    room.log.push(6)\n    throw \"no\"\ncatch: pass",
    );
    assert_eq!(answer(&mut runtime, reads), kept);

    let (_, mut change) = runtime
        .run_undoable("room.log.push(6)\nroom.log.shift()")
        .unwrap();
    assert_eq!(
        answer(&mut runtime, reads),
        "[[9,6],[1,2,3,4],[8,9,6],[9,6]]"
    );
    change.rollback(&mut runtime.state, &mut runtime.graph);
    assert_eq!(answer(&mut runtime, reads), kept);

    let (_, mut change) = runtime.run_undoable("room.log := [7]").unwrap();
    assert_eq!(
        answer(&mut runtime, reads),
        "[[7],[1,2,3,4],[1,2,3,4,5],[7]]"
    );
    change.rollback(&mut runtime.state, &mut runtime.graph);
    assert_eq!(answer(&mut runtime, reads), kept);
}

struct Growth {
    slot: &'static str,
    first: String,
    changes: Vec<String>,
    step: String,
    grown: &'static str,
    written: Value,
}

impl Growth {
    fn list(slot: &'static str) -> Self {
        Growth {
            slot,
            first: "[1,2,3,4,5,6,7,8]".to_string(),
            changes: vec![
                format!("{slot}.push(9)"),
                format!("{slot}.append(7, 8, 9)"),
                format!("{slot}.shift()\n{slot}.push(4)"),
                format!("{slot} := {slot}"),
                format!("{slot} := [8, 8, 8, 8, 8, 8, 8, 8]"),
                format!("delete {slot}"),
                format!("{slot} = [5, 6]"),
            ],
            step: format!("{slot}.push(10)"),
            grown: ".concat([10])",
            written: Value::List(vec![Value::Number(8.0), Value::Number(9.0)]),
        }
    }

    fn text(slot: &'static str) -> Self {
        let other = "€".repeat(100);
        Growth {
            slot,
            first: format!("\"{}\"", "aé€😀".repeat(30)),
            changes: vec![
                format!("{slot} += \"😀\""),
                format!("{slot} := \"é\" + {slot}"),
                format!("{slot} += \"é\"\n{slot} += \"€\""),
                format!("{slot} := {slot}"),
                format!("{slot} := \"{other}\""),
                format!("delete {slot}"),
                format!("{slot} = \"é€\""),
            ],
            step: format!("{slot} += \"é\""),
            grown: " + \"é\"",
            written: Value::String("né".repeat(50)),
        }
    }
}

#[derive(Clone)]
struct Host<'g> {
    runtime: Runtime,
    growth: &'g Growth,
    logs: Vec<Transaction>,
    had: Vec<String>,
    steps: Vec<String>,
}

impl<'g> Host<'g> {
    fn new(growth: &'g Growth) -> Self {
        Host {
            runtime: Runtime::new(),
            growth,
            logs: Vec::new(),
            had: Vec::new(),
            steps: Vec::new(),
        }
    }

    fn started(growth: &'g Growth) -> Self {
        let mut host = Host::new(growth);
        host.start(&growth.first);
        host
    }

    fn start(&mut self, first: &str) {
        self.steps.push(format!("start with {first}"));
        self.runtime.clear();
        run(&mut self.runtime, &format!("{CLASS}([])"));
        self.change(&format!("{} = {first}", self.growth.slot));
    }

    fn change(&mut self, statement: &str) -> usize {
        self.change_if_possible(statement)
            .unwrap_or_else(|| panic!("{statement} {:?}", self.steps))
    }

    fn change_if_possible(&mut self, statement: &str) -> Option<usize> {
        self.steps.push(statement.to_string());
        let (_, log) = self.runtime.run_undoable(statement).ok()?;
        self.remember();
        Some(self.keep(log))
    }

    fn keep(&mut self, log: Transaction) -> usize {
        self.steps.push(format!("log {}", self.logs.len()));
        self.logs.push(log);
        self.logs.len() - 1
    }

    fn remember(&mut self) {
        let versions = self.versions();
        let current = self.current();
        self.had.extend(versions.into_iter().chain(current));
    }

    fn take_back(&mut self, log: usize) {
        self.steps.push(format!("take back log {log}"));
        let Runtime { state, graph, .. } = &mut self.runtime;
        self.logs[log].clone().rollback(state, graph);
    }

    fn take_back_undoable(&mut self, log: usize) -> usize {
        self.steps.push(format!("take back log {log} for another"));
        let Runtime { state, graph, .. } = &mut self.runtime;
        let undone = self.logs[log].clone().rollback_undoable(state, graph);
        self.keep(undone)
    }

    fn take_back_to(&mut self, mark: usize, log: usize) -> usize {
        self.steps.push(format!("take back log {log} to {mark}"));
        let Runtime { state, graph, .. } = &mut self.runtime;
        let mut rest = self.logs[log].clone();
        rest.rollback_to(mark, state, graph);
        self.keep(rest)
    }

    fn room(&mut self) -> ObjectId {
        match run(&mut self.runtime, "room") {
            Value::Object(room) => room,
            other => panic!("room is {other:?}"),
        }
    }

    fn write(&mut self) {
        let Some(property) = self.growth.slot.strip_prefix("room.") else {
            return;
        };
        self.steps.push("write".to_string());
        let room = self.room();
        let data = self.runtime.state.object_mut(&room).unwrap();
        let written = self.growth.written.clone();
        data.properties.insert(property.to_string(), written);
        self.remember();
    }

    fn read(&mut self, source: &str) -> Option<String> {
        let value = self.runtime.run(source).ok()?;
        let shown = self.runtime.serialize_json(&value).unwrap();
        (!value.is_undefined()).then(|| shown.replace(".0", ""))
    }

    fn current(&mut self) -> Option<String> {
        self.read(self.growth.slot).filter(|shown| shown != "null")
    }

    fn versions(&mut self) -> Vec<String> {
        let slot = self.growth.slot;
        (0..)
            .map_while(|at| self.read(&format!("{slot}@{at}")))
            .collect()
    }

    fn check_versions(&mut self, step: Option<&String>) {
        for version in self.versions() {
            let known = self.had.contains(&version) || Some(&version) == step;
            assert!(known, "{version} {:?}", self.steps);
        }
    }

    fn check(&mut self) {
        self.check_versions(None);
        let Some(current) = self.current() else {
            return;
        };
        assert!(self.had.contains(&current), "{current} {:?}", self.steps);

        let Growth { step, grown, .. } = self.growth;
        let failing = format!("try:\n    {step}\n    throw \"no\"\ncatch: pass");
        run(&mut self.runtime, &failing);
        self.check_current(&current);
        let supposed = format!("suppose:\n    {step}\n    model |> diff |> nodes");
        run(&mut self.runtime, &supposed);
        self.check_current(&current);
        let refused = self.runtime.run(&format!("{step}\nthrow \"no\""));
        assert_eq!(refused.unwrap_err().message(), "no");
        self.check_current(&current);

        let (_, mut log) = self.runtime.run_undoable(step).unwrap();
        let next = answer(&mut Runtime::new(), &format!("{current}{grown}"));
        self.check_current(&next);
        self.check_versions(Some(&next));
        assert_eq!(self.versions().last(), Some(&next), "{:?}", self.steps);
        log.rollback(&mut self.runtime.state, &mut self.runtime.graph);
        self.check_current(&current);
        self.check_versions(None);
    }

    fn check_current(&mut self, expected: &str) {
        let current = self.current();
        assert_eq!(current.as_deref(), Some(expected), "{:?}", self.steps);
    }
}

fn growths() -> [Growth; 4] {
    [
        Growth::list("items"),
        Growth::list("room.items"),
        Growth::text("note"),
        Growth::text("room.note"),
    ]
}

#[test]
fn a_host_that_takes_logs_back_in_any_order_gets_a_value_that_the_slot_had() {
    for growth in growths() {
        for seed in 0..40 {
            let mut generator = Generator(seed);
            let mut host = Host::started(&growth);
            for _ in 0..12 {
                let change = &growth.changes[generator.below(growth.changes.len())];
                let log = generator.below(host.logs.len());
                match generator.below(16) {
                    0..=5 => {
                        host.change_if_possible(change);
                    }
                    6 => host.start(&growth.first),
                    7 => host.write(),
                    8 | 9 => host.take_back(log),
                    10 | 11 => {
                        let mark = generator.below(host.logs[log].len() + 1);
                        host.take_back_to(mark, log);
                    }
                    _ => {
                        host.take_back_undoable(log);
                    }
                }
                host.check();
            }
        }
    }
}

fn take_back_in_parts(growth: &Growth, change: &str, deleted: bool, redo: bool) {
    let mut host = Host::started(growth);
    if deleted {
        host.change(&format!("delete {}", growth.slot));
    }
    let Some(mut log) = host.change_if_possible(change) else {
        return;
    };
    if redo {
        log = host.take_back_undoable(log);
    }
    for mark in 1..host.logs[log].len() {
        for between in 0..=growth.changes.len() {
            let mut host = host.clone();
            let rest = host.take_back_to(mark, log);
            if let Some(change) = growth.changes.get(between) {
                host.change_if_possible(change);
            } else {
                host.write();
            }
            host.check();
            host.take_back(rest);
            host.check();
        }
    }
}

#[test]
fn a_log_that_is_taken_back_in_parts_leaves_a_value_that_the_slot_had() {
    for growth in [Growth::list("items"), Growth::text("room.note")] {
        for change in &growth.changes {
            for deleted in [false, true] {
                for redo in [false, true] {
                    take_back_in_parts(&growth, change, deleted, redo);
                }
            }
        }
    }
}

#[test]
fn logs_of_one_slot_end_with_its_first_value_in_any_order() {
    let orders = [
        [2, 1, 0],
        [2, 0, 1],
        [1, 2, 0],
        [1, 0, 2],
        [0, 2, 1],
        [0, 1, 2],
    ];
    for growth in [Growth::list("items"), Growth::text("room.note")] {
        for order in orders {
            let mut host = Host::started(&growth);
            let logs: Vec<usize> = (0..3).map(|at| host.change(&growth.changes[at])).collect();
            for at in order {
                host.take_back(logs[at]);
                host.check();
            }
            host.check_current(&growth.first);
            assert_eq!(host.versions(), [growth.first.as_str()], "{order:?}");
        }
    }
}

#[test]
fn a_record_whose_version_is_gone_leaves_the_value() {
    let growth = Growth::list("items");
    let mut host = Host::started(&growth);
    let first = host.change("items.push(9)");
    let second = host.change("items.push(10)");
    host.take_back(first);
    let undone = host.take_back_undoable(second);
    host.check_current(&growth.first);

    host.change("items.push(20)");
    host.take_back(undone);
    host.check_current(&growth.first);
    host.check();

    host.change("items.push(30)");
    host.change("items.push(40)");
    host.take_back(second);
    host.check_current("[1,2,3,4,5,6,7,8,20]");
    host.check();

    host.start("[8,8]");
    host.change("items.push(9)");
    host.take_back(second);
    host.check_current("[8,8,9]");
    host.take_back(first);
    host.check_current("[8,8]");
    host.check();
}

#[test]
fn a_host_may_write_a_property_that_a_rollback_has_removed() {
    let growth = Growth::list("room.items");
    for redo in [false, true] {
        let mut host = Host::new(&growth);
        run(&mut host.runtime, "class Room(this.log)");
        let mut log = host.change("room = Room([])");
        if redo {
            log = host.change("$Room.clear()");
            log = host.take_back_undoable(log);
        }
        host.change("room.items = [1, 2, 3]");
        host.change("room.items.push(4)");
        host.take_back(log);
        host.change("room = Room([])");
        assert_eq!(host.current(), None);

        host.write();
        host.check_current("[8,9]");
        host.check();
    }
}

#[test]
fn a_host_may_take_back_a_log_of_its_own() {
    for slot in ["items", "room.items"] {
        let growth = Growth::list(slot);
        let mut host = Host::started(&growth);
        host.change(&growth.changes[0]);
        let changed = host.current().unwrap();
        let room = host.room();
        let before = Some(growth.written.clone());
        let mut log = Transaction::new();
        log.start();
        match slot {
            "items" => log.record_variable("items", before),
            _ => log.record_property(&room, "items", before),
        }
        host.had.push("[8,9]".to_string());

        let log = host.keep(log);
        let undone = host.take_back_undoable(log);
        host.check_current("[8,9]");
        host.check();
        host.take_back(undone);
        host.check_current(&changed);
        host.check();
        host.take_back(log);
        host.check_current("[8,9]");
        host.check();
    }
}

#[test]
fn a_host_may_put_an_object_back() {
    let growth = Growth::list("room.items");
    let mut host = Host::started(&growth);
    host.change(&growth.changes[0]);
    let room = host.room();
    let before = host.runtime.state.object(&room).cloned();
    host.change(&growth.changes[1]);

    let mut log = Transaction::new();
    log.start();
    log.record_object(&room, before);
    let log = host.keep(log);
    let undone = host.take_back_undoable(log);
    host.check_current("[1,2,3,4,5,6,7,8,9]");
    host.check();
    host.take_back(undone);
    host.check_current("[1,2,3,4,5,6,7,8,9,7,8,9]");
    host.check();
}

fn property_names<'r>(runtime: &'r Runtime, object: &ObjectId) -> Vec<&'r String> {
    let data = runtime.state.object(object).unwrap();
    data.properties.keys().collect()
}

#[test]
fn a_host_that_moves_a_property_gets_its_place_back() {
    let mut runtime = Runtime::new();
    run(
        &mut runtime,
        "class Room(this.first, this.second, this.third)\nroom = Room([1], [2], 3)",
    );
    let (_, mut change) = runtime
        .run_undoable(
            "repeat 2:\n    try: room.first.push(0); room.second.push(0)\n    catch: pass",
        )
        .unwrap();
    let mut undone = change.rollback_undoable(&mut runtime.state, &mut runtime.graph);
    let mut redone = undone.rollback_undoable(&mut runtime.state, &mut runtime.graph);

    let Value::Object(room) = run(&mut runtime, "room") else {
        panic!("room is an object");
    };
    let properties = &mut runtime.state.object_mut(&room).unwrap().properties;
    let first = properties.shift_remove("first").unwrap();
    properties.insert("first".to_string(), first);
    redone.rollback(&mut runtime.state, &mut runtime.graph);

    let names = property_names(&runtime, &room);
    assert_eq!(names, ["id", "first", "second", "third"]);
}

#[test]
fn a_property_whose_place_is_gone_moves_to_the_end_and_back() {
    let mut runtime = Runtime::new();
    run(
        &mut runtime,
        "class Room(this.first, this.second, this.log)\nroom = Room(1, 2, [3])",
    );
    let (_, mut change) = runtime
        .run_undoable("repeat 2:\n    try: room.log.push(0)\n    catch: pass")
        .unwrap();
    let mut undone = change.rollback_undoable(&mut runtime.state, &mut runtime.graph);
    let mut redone = undone.rollback_undoable(&mut runtime.state, &mut runtime.graph);

    let Value::Object(room) = run(&mut runtime, "room") else {
        panic!("room is an object");
    };
    let properties = &mut runtime.state.object_mut(&room).unwrap().properties;
    properties.shift_remove("first").unwrap();
    properties.shift_remove("second").unwrap();
    properties.insert("last".to_string(), Value::Number(4.0));

    let mut undone = redone.rollback_undoable(&mut runtime.state, &mut runtime.graph);
    assert_eq!(property_names(&runtime, &room), ["id", "last", "log"]);
    undone.rollback(&mut runtime.state, &mut runtime.graph);
    assert_eq!(property_names(&runtime, &room), ["id", "log", "last"]);
}

fn session(input: &str) -> [String; 2] {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .arg("--plain")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut typed = child.stdin.take().unwrap();
    typed.write_all(input.as_bytes()).unwrap();
    drop(typed);
    let output = child.wait_with_output().unwrap();
    [output.stdout, output.stderr].map(|bytes| String::from_utf8(bytes).unwrap())
}

#[test]
fn a_session_takes_changes_back_and_repeats_them() {
    let [written, errors] = session(SESSION);
    assert!(
        written.ends_with(&format!("commands.\n{TRANSCRIPT}")),
        "{written}"
    );
    assert_eq!(
        errors,
        "ReferenceError: missing is not defined (line 1, column 1)\n"
    );
}

fn taken_back_again(first: &str, passes: usize, change: &str, last: &str) -> [String; 2] {
    let [written, errors] = session(&format!(
        "{first}\nrepeat {passes}:\n    try: {change}\n    catch: pass\n\n.undo\n.redo\ndelete a\n.undo\n.undo\n{last}\n"
    ));
    let undone = format!("Undid 'delete a'.\nUndid 'repeat {passes}: ...'.\n");
    let Some((_, rest)) = written.split_once(&undone) else {
        panic!("{written}");
    };
    [rest.to_string(), errors]
}

#[test]
fn a_session_that_takes_an_input_back_again_finds_its_state_as_it_was() {
    let lists = "a = [1]\nb = [2]\nt = 0";
    let pushes = "a.push(1); b.push(1)";
    let listed = "state (3 variables, 0 classes)\n  a = [1.0]\n  b = [2.0]\n  t = 0.0\n";
    let repeated = format!("Redid 'repeat 2: ...'.\n1,1,1,2,1,1\nUndid 'repeat 2: ...'.\n{listed}");
    for (first, passes, change, last, written, failed) in [
        (lists, 2, pushes, ".state", listed, ""),
        (
            lists,
            2,
            pushes,
            ".redo\n[a, b]\n.undo\n.state",
            repeated.as_str(),
            "",
        ),
        (
            lists,
            2,
            pushes,
            "b = {x: 1}\nt = b\ntogether:\n    t.x = 2\n    b.x = 3\n",
            "{\"x\":1.0}\n{\"x\":1.0}\n",
            "TypeError: Cannot assign 'b.x' twice inside together (line 1, column 1)\n",
        ),
        (
            "a = [1]\nb = [2]\nc = [3]\nt = 0",
            3,
            "a.push(1); b.push(1); c.push(1)",
            ".state",
            "state (4 variables, 0 classes)\n  a = [1.0]\n  b = [2.0]\n  c = [3.0]\n  t = 0.0\n",
            "",
        ),
        (
            "p = {t: 0, xs: [1], ys: [2]}\na = [1]\nb = [2]\nt = 0",
            2,
            "a.push(1); p.ys.push(1); p.xs.push(1); b.push(1)",
            ".state",
            "state (4 variables, 0 classes)\n  p = {\"t\":0.0,\"xs\":[1.0],\"ys\":[2.0]}\n  a = [1.0]\n  b = [2.0]\n  t = 0.0\n",
            "",
        ),
    ] {
        assert_eq!(
            taken_back_again(first, passes, change, last),
            [written, failed],
            "{first}\n{change}\n{last}"
        );
    }
}

fn never_ends(source: &str) {
    let mut runtime = Runtime::new();
    let error = runtime.run(source).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type, "{source}");
    assert_eq!(error.message(), ENDLESS, "{source}");
    assert!(runtime.state.variable("log").is_none(), "{source}");
}

#[test]
fn a_loop_without_end_that_grows_a_list_stops_at_the_loop_limit() {
    never_ends("log = []\nwhile true: log.push(1)");
    never_ends(&format!("{CLASS}([])\nwhile true: room.log.push(1)"));
    never_ends("def fill(log):\n    while true: log.push(1)\nfill([])");
}

#[test]
fn a_loop_without_end_that_grows_a_text_stops_at_the_loop_limit() {
    never_ends("log = \"\"\nwhile true: log += \"a\"");
    never_ends("def fill(log):\n    while true: log += \"a\"\nfill(\"\")");
}

#[test]
fn a_loop_without_end_that_grows_a_text_property_stops_at_the_loop_limit() {
    never_ends(&format!("{CLASS}(\"\")\nwhile true: room.log += \"a\""));
}

#[test]
fn a_list_that_grows_beside_caught_failures_stops_at_the_loop_limit() {
    never_ends("log = []\nwhile true:\n    try: log.push(1)\n    catch: pass");
    never_ends("log = []\nwhile true:\n    log.push(1)\n    try: throw 1\n    catch: pass");
}

#[test]
fn a_text_that_grows_beside_caught_failures_stops_at_the_loop_limit() {
    never_ends("log = \"\"\nwhile true:\n    try: log += \"a\"\n    catch: pass");
}

#[test]
fn a_list_that_grows_in_a_hypothesis_stops_at_the_loop_limit() {
    never_ends(
        "log = []\nsuppose:\n    while true:\n        try: log.push(1)\n        catch: pass\n    log.length",
    );
}

#[test]
fn rules_without_end_that_grow_a_list_stop_at_the_propagation_limit() {
    let error = Runtime::new()
        .run("log = []\nflag = true\nwhen flag: log.push(1); flag = false\nwhen not flag: log.push(2); flag = true")
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "Propagation did not settle");
}

#[test]
fn a_long_log_keeps_its_rules_and_versions() {
    let mut runtime = Runtime::new();
    run(
        &mut runtime,
        "class Chat(this.log)
$Chat.count = $Chat.log.length
$Chat.latest = $Chat.log[-1]
$Chat.recent = $Chat.log[-3:]
chat = Chat([\"start\"])
repeat 20000 as i: chat.log.push(\"message \" + i)",
    );
    assert_eq!(
        answer(
            &mut runtime,
            "[chat.count, chat.latest, chat.recent, chat.log@first, chat.log@2, chat.log@10000[-1], chat.log@previous.length, chat.log@20001]"
        ),
        "[20001,\"message 19999\",[\"message 19997\",\"message 19998\",\"message 19999\"],[\"start\"],[\"start\",\"message 0\",\"message 1\"],\"message 9999\",20000,null]"
    );
}

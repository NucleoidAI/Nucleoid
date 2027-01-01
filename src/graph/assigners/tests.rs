use super::*;
use crate::Runtime;

const MODEL: &str = "class Light(this.on)
class Room(this.lamp, this.open)
every Room.lit = .lamp.on
every Room.quiet = not .open
one = Light(false)
two = Light(true)
hall = Room(one, false)
attic = Room(two, true)
a = false
b = a
c = 1
def reset(): c = 0
if a: c = 2
if $Room.open: $Room.lamp.on = true
{
    c = 3
}
";

fn follow(changes: &[&str]) {
    let mut runtime = Runtime::new();
    runtime.run(MODEL).unwrap();
    assert!(!runtime.graph.has_assigners());
    assert_eq!(
        runtime.graph.assigners().clone(),
        Assigners::of(runtime.graph.nodes())
    );
    for change in changes {
        runtime.run(change).unwrap();
        let rebuilt = Assigners::of(runtime.graph.nodes());
        assert_eq!(runtime.graph.assigners().clone(), rebuilt, "{change}");
    }
}

fn statements<'k>(keys: impl Iterator<Item = &'k NodeKey>) -> Vec<String> {
    keys.map(ToString::to_string).collect()
}

#[test]
fn a_statement_is_found_by_what_it_assigns() {
    let mut runtime = Runtime::new();
    runtime.run(MODEL).unwrap();
    runtime
        .run("if b: reset()\nif c > 1: [reset][0]()")
        .unwrap();
    let assigners = runtime.graph.assigners();
    assert_eq!(
        statements(assigners.assigning(&NodeKey::variable("c"))),
        ["block(c=3)", "if(a)"]
    );
    assert_eq!(
        statements(assigners.reaching("on")),
        ["if($Room.open)@attic", "if($Room.open)@hall"]
    );
    assert_eq!(
        statements(assigners.ruled("lit")),
        ["attic.lit", "hall.lit"]
    );
    let reset = Callee::Function("reset".to_owned());
    assert_eq!(statements(assigners.calling(&reset)), ["if(b)"]);
    assert_eq!(assigners.callees().collect::<Vec<_>>(), [&reset]);
    assert_eq!(assigners.handed().count(), 0);
    assert_eq!(statements(assigners.anywhere()), ["if(c>1)"]);
    assert_eq!(assigners.assigned_names().collect::<Vec<_>>(), ["c"]);
}

#[test]
fn an_event_rule_is_found_by_what_its_suite_assigns() {
    let mut runtime = Runtime::new();
    runtime.run(MODEL).unwrap();
    runtime
        .run("when b: d = c\nwhen $Room.open: .quiet = true\nwhen c > 4: reset()")
        .unwrap();
    let assigners = runtime.graph.assigners();
    for (place, statement) in [
        ("d", "when(b)"),
        ("attic.quiet", "when($Room.open)@attic"),
        ("hall.quiet", "when($Room.open)@hall"),
    ] {
        let place = NodeKey::from_name(place);
        assert_eq!(
            statements(assigners.assigning(&place)),
            [statement],
            "{place}"
        );
    }
    let reset = Callee::Function("reset".to_owned());
    assert_eq!(statements(assigners.calling(&reset)), ["when(c>4)"]);
}

#[test]
fn a_statement_is_found_by_what_it_mentions() {
    let mut runtime = Runtime::new();
    runtime.run(MODEL).unwrap();
    let assigners = runtime.graph.assigners();
    assert_eq!(statements(assigners.mentioning("a")), ["b", "if(a)"]);
    assert_eq!(
        statements(assigners.mentioning("on")),
        ["attic.lit", "hall.lit"]
    );
    assert_eq!(assigners.mentioning("c").count(), 0);
}

#[test]
fn a_function_is_found_where_it_is_passed_by_name() {
    let mut runtime = Runtime::new();
    runtime.run(MODEL).unwrap();
    runtime
        .run(
            "fill = v => { c = v }
same = fill
if b: [1].map(reset)
if a: [c].map(fill)
if a or b: [c].map(same)
if c > 1: [a].includes(c)",
        )
        .unwrap();
    let assigners = runtime.graph.assigners();
    let [reset, fill] = ["reset", "fill"].map(|name| Callee::Passed(name.to_owned()));
    assert_eq!(
        assigners.handed().collect::<Vec<_>>(),
        ["fill", "reset", "same"]
    );
    assert_eq!(statements(assigners.calling(&reset)), ["if(b)"]);
    assert_eq!(statements(assigners.calling(&fill)), ["if(a)"]);
    let methods = ["includes", "map"].map(|name| Callee::Method(name.to_owned()));
    assert_eq!(assigners.callees().collect::<Vec<_>>(), methods.each_ref());
}

#[test]
fn the_index_follows_declarations_and_removals() {
    follow(&[
        "b = 5",
        "b = a or c > 1",
        "d = b",
        "delete d",
        "fill = v => { c = v }",
        "if c > 90: [c].map(fill)",
        "same = fill",
        "if c > 91: [c].map(same)",
        "delete same",
        "fill = 3",
        "delete fill",
        "a = true",
        "if a: d = 4",
        "if b: reset()\nelse: hall.open = a",
        "if b: d = 1",
        "hall.lit = true",
        "hall.lit = .open",
        "delete hall.lit",
        "attic.lamp = one",
        "cellar = Room(two, false)",
        "every Room.lit = .open or .lamp.on",
        "every Room.loud = not .quiet",
        "delete $Room.loud",
        "if $Room.lit: $Room.open = false",
        "{\n    c = 3\n    a = false\n}",
        "def reset(): a = false",
        "b = 2\na = b\na = 0",
        "when c > 92: d = c",
        "when c > 92: [c].map(reset)",
        "when $Room.open: .lamp.on = true",
        "every Room.open = c > 93",
    ]);
}

#[test]
fn the_index_returns_with_what_is_rolled_back() {
    follow(&[
        "try:\n    b = 7\n    if c > 5: d = c\n    throw \"no\"\ncatch:\n    c = 9",
        "e = suppose a = true: b",
        "try:\n    delete b\n    b = c\n    every Room.lit = .open\n    throw \"no\"\ncatch: b",
        "try:\n    shed = Room(two, true)\n    throw \"no\"\ncatch: b",
        "suppose a = true: [b, c]",
    ]);
    let mut runtime = Runtime::new();
    runtime.run(MODEL).unwrap();
    let before = runtime.graph.assigners().clone();
    assert!(runtime.run("b = 3\nif b: c = 8\nmissing").is_err());
    assert_eq!(runtime.graph.assigners().clone(), before);
    let (_, mut undo) = runtime.run_undoable("b = 3\nif b: c = 8").unwrap();
    assert_ne!(runtime.graph.assigners().clone(), before);
    undo.rollback(&mut runtime.state, &mut runtime.graph);
    assert_eq!(runtime.graph.assigners().clone(), before);
}

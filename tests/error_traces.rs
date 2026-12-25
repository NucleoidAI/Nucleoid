use std::fmt::Write as _;
use std::io::{ErrorKind as IoErrorKind, Write as _};
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

use nucleoid::graph::NodeKey;
use nucleoid::{
    CompiledProgram, Error, ErrorKind, Position, Runtime, TraceStep, TraceStepKind, Value,
};
use serde_json::Value as Json;

const TRACE: &str = "--error-trace";
const JSON: &[&str] = &["--error-format", "json"];
const TRACED_JSON: &[&str] = &["--error-format", "json", "--error-trace"];
const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const TOO_HOT: &str = "  in if($Room.hot)@lab
  after lab.hot = true ($Room.hot = $Room.temp>30)
  after lab.temp = 35.0
";
const LARGE_STACK: usize = 64 * 1024 * 1024;
const ROOMS: &str =
    "class Room(this.temp)\nevery Room.hot = .temp > 30\nif any Room.hot: throw \"too hot\"";

fn tracing() -> Runtime {
    let mut runtime = Runtime::new();
    runtime.set_error_traces(true);
    runtime
}

fn renumbered(text: &str) -> String {
    let mut objects: Vec<&str> = Vec::new();
    let mut renumbered = String::new();
    let mut remaining = text;
    while let Some((before, after)) = remaining.split_once("obj:") {
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        let (id, rest) = after.split_at(digits);
        let known = objects.iter().position(|object| *object == id);
        let number = known.unwrap_or_else(|| {
            objects.push(id);
            objects.len() - 1
        });
        write!(renumbered, "{before}obj:{number}").unwrap();
        remaining = rest;
    }
    renumbered + remaining
}

fn steps(error: &Error) -> String {
    let lines: Vec<String> = error.trace().iter().map(ToString::to_string).collect();
    renumbered(&lines.join("\n"))
}

fn report(error: &Error) -> String {
    let mut lines = vec![error.to_string()];
    lines.extend(error.trace().iter().map(|step| format!("  {step}")));
    renumbered(&lines.join("\n"))
}

fn world(runtime: &Runtime) -> String {
    let mut world = format!("{} {:?}", runtime.assertions_run(), runtime.state);
    for node in runtime.graph.nodes() {
        let shapes: Vec<_> = runtime.graph.shape_dependencies(&node.key).collect();
        write!(world, "\n{node:?} {shapes:?}").unwrap();
    }
    renumbered(&world)
}

#[track_caller]
fn failure(runtime: &mut Runtime, source: &str) -> Error {
    match runtime.run(source) {
        Ok(value) => panic!("{source}\nreturned {value}"),
        Err(error) => error,
    }
}

fn split(source: &str) -> (&str, &str) {
    let continues = [" ", "catch", "else", "finally"];
    let last = source
        .rmatch_indices('\n')
        .map(|(index, _)| index + 1)
        .find(|start| {
            !continues
                .iter()
                .any(|word| source[*start..].starts_with(word))
        });
    source.split_at(last.unwrap_or(0))
}

#[track_caller]
fn assert_same_run(source: &str) {
    let (setup, statement) = split(source);
    let (mut traced, mut plain) = (tracing(), Runtime::new());
    traced.run(setup).unwrap();
    plain.run(setup).unwrap();
    assert_eq!(world(&traced), world(&plain), "{setup}");

    let with = failure(&mut traced, statement);
    let without = failure(&mut plain, statement);
    assert_eq!(without.trace(), [], "{source}");
    assert_eq!(
        renumbered(&with.to_string()),
        renumbered(&without.to_string())
    );
    assert_eq!(with.kind(), without.kind(), "{source}");
    assert_eq!(with.position(), without.position(), "{source}");
    assert_eq!(world(&traced), world(&plain), "{source}");
}

#[track_caller]
fn explains(source: &str, expected: &str) {
    let error = failure(&mut tracing(), source);
    assert_eq!(report(&error), expected, "{source}");
    assert_same_run(source);
}

#[test]
fn a_trace_leads_from_the_failing_rule_back_to_the_statement() {
    explains(
        &format!("{ROOMS}\nlab = Room(25)\nlab.temp = 35"),
        "too hot (line 5, column 1)
  in if($Room.hot)@lab
  after lab.hot = true ($Room.hot = $Room.temp>30)
  after lab.temp = 35.0",
    );
    explains(
        "stock = 9
ordered = 0
missing = ordered - stock
late = missing > 0
if late: throw \"cannot deliver\"
ordered = 12",
        "cannot deliver (line 6, column 1)
  in if(late)
  after late = true (late = missing>0)
  after missing = 3.0 (missing = ordered-stock)
  after ordered = 12.0",
    );
    explains(
        "level = 1
alarm = 0
if level > 8: alarm = level * 10
else: alarm = 0 - level
if alarm > 50: throw \"alarm\"
level = 9",
        "alarm (line 6, column 1)
  in if(alarm>50)
  after alarm = 90.0 (if(level>8))
  after level = 9.0",
    );
    explains(
        "level = 9
alarm = 0
if level > 8: alarm = level * 10
else: alarm = 0 - level
if alarm < 0: throw \"negative\"
level = 3",
        "negative (line 6, column 1)
  in if(alarm<0)
  after alarm = -3.0 (if(level>8))
  after level = 3.0",
    );
    explains(
        "level = 9
readings = 0
if level > 8: readings = readings + 1
if readings > 1: throw \"again\"
level = 9",
        "again (line 5, column 1)
  in if(readings>1)
  after readings = 2.0 (if(level>8))
  after level = 9.0",
    );
}

const CHANGES: [(&str, &str, &str); 25] = [
    (
        "x = 1\nif x > 5: throw \"stop\"",
        "x = 6",
        "in if(x>5)\nafter x = 6.0",
    ),
    (
        "x = 1\nif x > 5: throw \"stop\"",
        "x += 5",
        "in if(x>5)\nafter x = 6.0",
    ),
    (
        "class Hall(this.seats)\nmain = Hall(80)\nif main.seats < 50: throw \"stop\"",
        "main.seats = 40",
        "in if(main.seats<50)\nafter main.seats = 40.0",
    ),
    (
        "point = {x: 1, y: 2}\nif point.y > 5: throw \"stop\"",
        "point.y = 7",
        "in if(point.y>5)\nafter obj:0.y = 7.0",
    ),
    (
        "class Tank(this.level):\n    def drain(by):\n        this.level = this.level - by\nmain = Tank(5)\nif main.level < 0: throw \"stop\"",
        "main.drain(8)",
        "in if(main.level<0)\nafter main.level = -3.0",
    ),
    (
        "stops = [1]\nif stops.length > 1: throw \"stop\"",
        "stops.push(4)",
        "in if(stops.length>1)\nafter stops = [1.0,4.0]",
    ),
    (
        "class Route(this.stops)\nred = Route([1])\nif red.stops.length > 1: throw \"stop\"",
        "red.stops.push(4)",
        "in if(red.stops.length>1)\nafter red.stops = [1.0,4.0]",
    ),
    (
        "order = [1, 3, 2]\nif order.first() > 2: throw \"stop\"",
        "order.sort((a, b) => b - a)",
        "in if(order.first()>2)\nafter order = [3.0,2.0,1.0]",
    ),
    (
        "low = 1\nhigh = 2\nif low > high: throw \"stop\"",
        "together:\n    low = high\n    high = low",
        "in if(low>high)\nafter low = 2.0",
    ),
    (
        "class Hall(this.seats)\nmain = Hall(80)\nif main.seats < 50: throw \"stop\"",
        "together:\n    main.seats = 40",
        "in if(main.seats<50)\nafter main.seats = 40.0",
    ),
    (
        "class Hall(this.seats)\nif Hall.length > 0: throw \"stop\"",
        "Hall(80)",
        "in if(Hall.length>0)\nafter obj:0 = {\"id\":\"obj:0\",\"seats\":80.0}",
    ),
    (
        "class Hall(this.seats)\nif Hall.sum(.seats) > 70: throw \"stop\"",
        "Hall(80)",
        "in if(Hall.sum(.seats)>70)\nafter obj:0 = {\"id\":\"obj:0\",\"seats\":80.0}",
    ),
    (
        "class Hall(this.seats)\nif any Hall.seats > 70: throw \"stop\"",
        "Hall(80)",
        "in if($Hall.seats>70)@obj:0\nafter obj:0 = {\"id\":\"obj:0\",\"seats\":80.0}",
    ),
    (
        "class Hall(this.seats)\nif any Hall.seats > 70: throw \"stop\"",
        "Hall.findOrCreate({seats: 80})",
        "in if($Hall.seats>70)@obj:0\nafter obj:0 = {\"id\":\"obj:0\",\"seats\":80.0}",
    ),
    (
        "x = 1\nif x == null: throw \"stop\"",
        "delete x",
        "in if(x==null)\nafter x = null",
    ),
    (
        "class Hall(this.seats)\nmain = Hall(80)\nif main.seats == null: throw \"stop\"",
        "delete main.seats",
        "in if(main.seats==null)\nafter main.seats = null",
    ),
    (
        "class Hall\nmain = Hall()\nif Hall.length < 1: throw \"stop\"",
        "Hall.remove(main)",
        "in if(Hall.length<1)\nafter main = null",
    ),
    (
        "class Hall(this.seats)\nmain = Hall(80)\nif Hall.length < 1: throw \"stop\"",
        "Hall.clear()",
        "in if(Hall.length<1)\nafter main = null",
    ),
    (
        "class Hall(this.seats)\nmain = Hall(80)\nif Hall.length < 1: throw \"stop\"",
        "Hall.removeWhere(hall => hall.seats > 70)",
        "in if(Hall.length<1)\nafter main = null",
    ),
    (
        "base = {a: 1}\ncopy = {...base}\nif copy.b == 2: throw \"stop\"",
        "base.b = 2",
        "in if(copy.b==2)\nafter copy = {\"a\":1.0,\"b\":2.0} (copy = {...base})\nafter obj:0.b = 2.0",
    ),
    (
        "base = {a: 1, b: 2}\ncopy = {...base}\nif copy.b == null: throw \"stop\"",
        "delete base.b",
        "in if(copy.b==null)\nafter copy = {\"a\":1.0} (copy = {...base})\nafter obj:0.b = null",
    ),
    (
        "class Hall\nmain = Hall()\ncopy = {...main}\nif copy.id == null: throw \"stop\"",
        "Hall.remove(main)",
        "in if(copy.id==null)\nafter copy = {} (copy = {...main})\nafter main = null",
    ),
    (
        "def price(seats) => seats * 2\ntotal = price(10)\nif total > 25: throw \"stop\"",
        "def price(seats) => seats * 3",
        "in if(total>25)\nafter total = 30.0 (total = price(10))\nafter price",
    ),
    (
        "kinds = Class.length\nif kinds > 0: throw \"stop\"",
        "class Hall",
        "in if(kinds>0)\nafter kinds = 1.0 (kinds = Class.length)\nafter $Hall",
    ),
    (
        "x = 1\ny = x * 2\nif y > 5: throw \"stop\"",
        "suppose x = 6: y",
        "in if(y>5)\nafter y = 12.0 (y = x*2)\nafter x = 6.0",
    ),
];

#[test]
fn every_change_is_named_and_shows_the_rule_that_made_it() {
    for (setup, change, expected) in CHANGES {
        let source = format!("{setup}\n{change}");
        let stated = failure(&mut tracing(), &source);
        assert_eq!(stated.message(), "stop", "{source}");
        assert_eq!(steps(&stated), expected, "{source}");
        assert_same_run(&source);

        let body = change.replace('\n', "\n    ");
        let source = format!("go = 0\n{setup}\nif go > 0:\n    {body}\ngo = 1");
        let ruled = failure(&mut tracing(), &source);
        assert_eq!(ruled.message(), "stop", "{source}");
        assert_eq!(
            steps(&ruled),
            format!("{expected} (if(go>0))\nafter go = 1.0"),
            "{source}"
        );
        assert_same_run(&source);
    }
}

const GRAPH_CHANGES: [(&str, &str); 23] = [
    (
        "a = 1\nb = 2\ntotal = a * 2\nif (why total).length > 2: throw \"stop\"\ntotal = a + b",
        "in if(total|>why.length>2)\nafter total = 3.0",
    ),
    (
        "a = 1\nb = a * 2\nif (affects a).length > 1: throw \"stop\"\nc = a * 3",
        "in if(a|>affects.length>1)\nafter c = 3.0",
    ),
    (
        "a = 1\nif (model |> nodes).length > 1: throw \"stop\"\nb = 2",
        "in if(model|>nodes.length>1)\nafter b = 2.0",
    ),
    (
        "a = 1\nif (model |> nodes).length > 1: throw \"stop\"\nif a > 5: b = 2",
        "in if(model|>nodes.length>1)\nafter if(a>5)",
    ),
    (
        "a = 1\nif (model |> nodes).length > 1: throw \"stop\"\n{ b = a + 1 }",
        "in if(model|>nodes.length>1)\nafter block(b=a+1)",
    ),
    (
        "a = 1\nif (model |> nodes).length > 1: throw \"stop\"\nclass Hall",
        "in if(model|>nodes.length>1)\nafter $Hall",
    ),
    (
        "class Hall\nif (model |> nodes).length > 1: throw \"stop\"\nmain = Hall()",
        "in if(model|>nodes.length>1)\nafter main = {\"id\":\"main\"}",
    ),
    (
        "class Hall(this.seats)\nif (model |> nodes).length > 1: throw \"stop\"\nHall(80)",
        "in if(model|>nodes.length>1)\nafter obj:0 = {\"id\":\"obj:0\",\"seats\":80.0}",
    ),
    (
        "class Hall(this.seats)\nqueue = {items: []}\nif (model |> nodes).length > 3: throw \"stop\"\nif queue.items.length > 0: Hall(80)\nqueue.items.push(1)",
        "in if(model|>nodes.length>3)\nafter obj:0 = {\"id\":\"obj:0\",\"seats\":80.0} (if(queue.items.length>0))\nafter obj:1.items = [1.0]",
    ),
    (
        "a = 1\nif (model |> nodes).length > 1: throw \"stop\"\ndef twice(n) => n * 2",
        "in if(model|>nodes.length>1)\nafter twice",
    ),
    (
        "a = 1\nb = a * 2\nif (why b).length < 1: throw \"stop\"\ndelete b",
        "in if(b|>why.length<1)\nafter b = null",
    ),
    (
        "a = 1\nb = a * 2\nif (affects a).length < 1: throw \"stop\"\ndelete b",
        "in if(a|>affects.length<1)\nafter b = null",
    ),
    (
        "a = 1\nb = 2\nif (model |> nodes).length < 2: throw \"stop\"\ndelete b",
        "in if(model|>nodes.length<2)\nafter b = null",
    ),
    (
        "class Hall(this.seats)\nmain = Hall(80)\nevery Hall.full = .seats > 90\ngo = 0\nmost = 70\ndef watch(): every Hall.full = .seats > most\nif (why main.full).length > 2: throw \"stop\"\nif go > 0: watch()\ngo = 1",
        "in if(main.full|>why.length>2)\nafter main.full = true ($Hall.full = $Hall.seats>most)\nin if(go>0)\nafter go = 1.0",
    ),
    (
        "class Hall(this.seats)\nmain = Hall(80)\ngo = 0\nmost = 70\ndef watch(): every Hall.full = .seats > most\nif (affects most).length > 0: throw \"stop\"\nif go > 0: watch()\ngo = 1",
        "in if(most|>affects.length>0)\nafter main.full = true ($Hall.full = $Hall.seats>most)\nin if(go>0)\nafter go = 1.0",
    ),
    (
        "class Hall(this.seats)\nmain = Hall(80)\nqueue = {items: []}\ndef watch(): every Hall.free = .seats\nif (model |> nodes).length > 6: throw \"stop\"\nif queue.items.length > 0: watch()\nqueue.items.push(1)",
        "in if(model|>nodes.length>6)\nafter main.free = 80.0 ($Hall.free = $Hall.seats)\nin if(queue.items.length>0)\nafter obj:0.items = [1.0]",
    ),
    (
        "go = 0\na = 1\nb = a * 2\nif (why b).length < 1: throw \"stop\"\nif go > 0: delete b\ngo = 1",
        "in if(b|>why.length<1)\nafter b = null (if(go>0))\nafter go = 1.0",
    ),
    (
        "go = 0\na = 1\nb = a * 2\nif (affects a).length < 1: throw \"stop\"\nif go > 0: delete b\ngo = 1",
        "in if(a|>affects.length<1)\nafter b = null (if(go>0))\nafter go = 1.0",
    ),
    (
        "queue = {items: []}\na = 1\nif queue.items.length > 0: delete a\nif (model |> nodes).length < 3: throw \"stop\"\nqueue.items.push(1)",
        "in if(model|>nodes.length<3)\nafter a = null (if(queue.items.length>0))\nafter obj:0.items = [1.0]",
    ),
    (
        "x = 1\ny = x * 2\nlimit = 5\ndef most() => limit.value\nif (why x).length > most(): throw \"stop\"\nlimit = 0\ndelete y",
        "in if(x|>why.length>most())\nafter y = null",
    ),
    (
        "class Hall(this.seats)\nmain = Hall(80)\nx = 1\nlimit = 5\ndef most() => limit.value\nif (x |> why |> path(main.seats)).length > most(): throw \"stop\"\nlimit = -1\ndelete main.seats",
        "in if(x|>why|>path(main.seats).length>most())\nafter main.seats = null",
    ),
    (
        "class Hall(this.seats)\nmain = Hall(80)\nevery Hall.open = true\nqueue = {items: []}\nlimit = 5\ndef most() => limit.value\ndef renew(): every Hall.open = true\nif (why main.open).length > most(): throw \"stop\"\nif queue.items.length > 0: renew()\nlimit = 0\nqueue.items.push(1)",
        "in if(main.open|>why.length>most())\nafter main.open = true ($Hall.open = true)\nin if(queue.items.length>0)\nafter obj:0.items = [1.0]",
    ),
    (
        "class Hall(this.seats)\na = 1\nqueue = {items: []}\ndef visit():\n    Hall(80)\n    Hall.clear()\n    delete a\nif queue.items.length > 0: visit()\nif (model |> nodes).length < 5: throw \"stop\"\nqueue.items.push(1)",
        "in if(model|>nodes.length<5)\nafter obj:0 = null (if(queue.items.length>0))\nafter obj:1.items = [1.0]",
    ),
];

#[test]
fn a_rule_that_reads_the_graph_follows_the_node_that_came_or_went() {
    for (source, expected) in GRAPH_CHANGES {
        let error = failure(&mut tracing(), source);
        assert_eq!(error.message(), "stop", "{source}");
        assert_eq!(steps(&error), expected, "{source}");
        assert_same_run(source);
    }
}

#[test]
fn an_assignment_that_together_withholds_wakes_its_readers_too() {
    let law = "class Cell
limit = 9
def most() => limit.value
a = Cell(go=false)
if a.k == null && most() < 5: throw \"stop\"
limit = 1";
    let withheld = "if $Cell.go:
    together:
        $Cell.k = $Cell.k@first";
    explains(
        &format!("{law}\n{withheld}\na = Cell(go=true)"),
        "stop (line 10, column 1)
  in if(a.k==null&&most()<5)
  after a.k = null (if($Cell.go)@a)
  after a = {\"go\":true,\"id\":\"a\"}",
    );
}

#[test]
fn a_change_of_a_population_is_named_by_the_member_that_its_readers_read() {
    let halls = "class Hall(this.seats)\nmain = Hall(80)\nside = Hall(9)";
    for (setup, change, stated, ruled) in [
        (
            "every Hall.full = .seats > 10\nif main.full == null: throw \"stop\"",
            "delete $Hall.full",
            "in if(main.full==null)\nafter main.full = null",
            "in if(main.full==null)\nafter main.full = null (if(go>0)@main)\nafter go = 1.0",
        ),
        (
            "copy = {...main}\nif copy.seats < 50: throw \"stop\"",
            "main = Hall(40)",
            "in if(copy.seats<50)
after copy = {\"id\":\"main\",\"seats\":40.0} (copy = {...main})
after main = {\"id\":\"main\",\"seats\":40.0}",
            "in if(copy.seats<50)
after copy = {\"id\":\"obj:0\",\"seats\":40.0} (copy = {...main})
after main = {\"id\":\"obj:0\",\"seats\":40.0} (if(go>0))
after go = 1.0",
        ),
        (
            "if Hall.sum(.seats) < 50: throw \"stop\"",
            "Hall.remove(main)",
            "in if(Hall.sum(.seats)<50)\nafter main = null",
            "in if(Hall.sum(.seats)<50)\nafter main.seats = null (if(go>0))\nafter go = 1.0",
        ),
        (
            "total = Hall.sum(.seats)\nif total < 50: throw \"stop\"",
            "Hall.remove(main)",
            "in if(total<50)
after total = null (total = Hall.sum(.seats))
after main.seats = null",
            "in if(total<50)
after total = 9.0 (total = Hall.sum(.seats))
after main.seats = null (if(go>0))
after go = 1.0",
        ),
        (
            "total = Hall.sum(.seats)\nif total > 99: throw \"stop\"",
            "side.seats = 20",
            "in if(total>99)
after total = 100.0 (total = Hall.sum(.seats))
after side.seats = 20.0",
            "in if(total>99)
after total = 100.0 (total = Hall.sum(.seats))
after side.seats = 20.0 (if(go>0))
after go = 1.0",
        ),
    ] {
        let source = format!("{halls}\n{setup}\n{change}");
        assert_eq!(steps(&failure(&mut tracing(), &source)), stated, "{source}");
        assert_same_run(&source);
        let source = format!("go = 0\n{halls}\n{setup}\nif go > 0:\n    {change}\ngo = 1");
        assert_eq!(steps(&failure(&mut tracing(), &source)), ruled, "{source}");
        assert_same_run(&source);
    }
}

#[test]
fn a_rule_that_is_declared_again_replaces_the_one_before() {
    explains(
        "x = 1\ny = x\nif y > 5: throw \"far\"\ny = x * 6",
        "far (line 4, column 1)\n  in if(y>5)\n  after y = 6.0",
    );
    explains(
        "x = 7\ndef most() => 9\nif x > most(): throw \"far\"\ndef most() => 5",
        "far (line 4, column 1)\n  in if(x>most())\n  after most",
    );
    explains(
        "a = 1\nif a > 3: throw \"first\"\nif a > 2: throw \"second\"\na = 4",
        "first (line 4, column 1)\n  in if(a>3)\n  after a = 4.0",
    );
}

#[test]
fn derived_facts_and_blocks_fail_like_conditions() {
    explains(
        "class Order(this.items)
every Order.total = .items.sum()
order = Order([1, 2])
order.items = 5",
        "TypeError: number.sum is not a function (line 4, column 1)
  in order.total ($Order.total = $Order.items.sum())
  after order.items = 5.0",
    );
    explains(
        "x = 1
{ y = x + 1; if y > 3: throw \"block\" }
x = 5",
        "block (line 3, column 1)
  in block(y=x+1;if(y>3){throw \"block\"})
  after x = 5.0",
    );
    explains(
        "base = 1
def scaled(value): return value * base
total = scaled(4)
if total > 10: throw \"big\"
base = 3",
        "big (line 5, column 1)
  in if(total>10)
  after total = 12.0 (total = scaled(4))
  after base = 3.0",
    );
    explains(
        "box = {width: 1}
box.area = box.width * 2
if box.area > 5: throw \"wide\"
box.width = 3",
        "wide (line 4, column 1)
  in if(box.area>5)
  after obj:0.area = 6.0 (obj:0.area = box.width*2)
  after obj:0.width = 3.0",
    );
}

#[test]
fn a_rule_reads_as_why_writes_it() {
    for (rule, text) in [
        ("price * 2", "total = price*2"),
        ("price * (1 - discount)", "total = price*1-discount"),
        ("(price ?? 1) + discount", "total = (price??1)+discount"),
    ] {
        let mut runtime = tracing();
        let model = format!(
            "price = 10\ndiscount = 3\ntotal = {rule}\nfirst = total.value\nif total != first: throw \"stop\""
        );
        runtime.run(&model).unwrap();
        let reason = runtime.run("(why total)[0].rule").unwrap();
        assert_eq!(
            runtime.serialize_json(&reason).unwrap(),
            format!("\"{text}\"")
        );
        let error = failure(&mut runtime, "price = 1");
        let rules: Vec<_> = error.trace().iter().map(TraceStep::rule).collect();
        assert_eq!(rules, [Some("if(total!=first)"), Some(text), None]);
    }
}

#[test]
fn a_class_level_rule_is_reached_by_creation_declaration_and_change() {
    let room = "class Room(this.temp)";
    for (source, expected) in [
        (
            format!("{ROOMS}\nlab = Room(35)"),
            "too hot (line 4, column 1)
  in if($Room.hot)@lab
  after lab = {\"hot\":true,\"id\":\"lab\",\"temp\":35.0}",
        ),
        (
            format!("{ROOMS}\nrooms = []\nrooms.push(Room(50))"),
            "too hot (line 5, column 1)
  in if($Room.hot)@obj:0
  after obj:0 = {\"hot\":true,\"id\":\"obj:0\",\"temp\":50.0}",
        ),
        (
            format!("{room}\nlab = Room(35)\nattic = Room(20)\nif any Room.temp > 30: throw \"too hot\""),
            "too hot (line 4, column 1)
  in if($Room.temp>30)@lab",
        ),
        (
            format!("{room}\nlab = Room(25)\nevery Room.hot = .temp > 30\nif any Room.hot: throw \"too hot\"\nevery Room.hot = .temp > 20"),
            "too hot (line 5, column 1)
  in if($Room.hot)@lab
  after lab.hot = true ($Room.hot = $Room.temp>20)",
        ),
        (
            format!("{room}\n{{ $Room.twice = $Room.temp * 2; if $Room.twice > 90: throw \"twice\" }}\nlab = Room(5)\nlab.temp = 50"),
            "twice (line 4, column 1)
  in block($Room.twice=$Room.temp*2;if($Room.twice>90){throw \"twice\"})@lab
  after lab.temp = 50.0",
        ),
        (
            format!("{room}\ndef part(temp) => temp / parts\nevery Room.share = part($Room.temp)\nlab = Room(5)"),
            "ReferenceError: parts is not defined (line 4, column 1)
  in lab.share ($Room.share = part($Room.temp))
  after lab = {\"id\":\"lab\",\"temp\":5.0}",
        ),
        (
            "class Sensor(this.reading)\nif any Sensor.reading > 30: throw \"high\"\nclass Room(this.temp):\n    this.sensor = Sensor(temp)\nlab = Room(35)".to_owned(),
            "high (line 5, column 1)
  in if($Sensor.reading>30)@lab.sensor
  after lab.sensor = {\"id\":\"lab.sensor\",\"reading\":35.0}",
        ),
        (
            "class Sensor(this.reading)\nif any Sensor.reading > 30: throw \"high\"\nclass Room(this.temp)\ndef probe(temp) => Sensor(temp)\nevery Room.sensor = probe($Room.temp)\nlab = Room(35)".to_owned(),
            "high (line 6, column 1)
  in if($Sensor.reading>30)@obj:0
  after obj:0 = {\"id\":\"obj:0\",\"reading\":35.0} ($Room.sensor = probe($Room.temp))
  after lab = {\"id\":\"lab\",\"temp\":35.0}",
        ),
        (
            "class Sensor(this.reading)\nif any Sensor.reading > 30: throw \"high\"\nclass Room(this.temp)\nif any Room.temp > 0: spare = Sensor($Room.temp)\nlab = Room(35)".to_owned(),
            "high (line 5, column 1)
  in if($Sensor.reading>30)@obj:0
  after obj:0 = {\"id\":\"obj:0\",\"reading\":35.0} (if($Room.temp>0)@lab)
  after lab = {\"id\":\"lab\",\"temp\":35.0}",
        ),
        (
            "class Place(this.temp)\nevery Place.hot = .temp > 30\nclass Room extends Place\nif any Room.hot: throw \"too hot\"\nlab = Room(20)\nlab.temp = 35".to_owned(),
            "too hot (line 6, column 1)
  in if($Room.hot)@lab
  after lab.hot = true ($Room.hot = $Place.temp>30)
  after lab.temp = 35.0",
        ),
        (
            "class Tank(this.level)\nnorth = Tank(1)\nsouth = Tank(1)\nsouth.level = north.level * 2\nif any Tank.level > 9: throw \"flood\"\nnorth.level = 6".to_owned(),
            "flood (line 6, column 1)
  in if($Tank.level>9)@south
  after south.level = 12.0 ($Tank.level = north.level*2)
  after north.level = 6.0",
        ),
    ] {
        explains(&source, expected);
    }
}

#[test]
fn a_rule_that_another_rule_declares_or_creates_leads_to_that_rule() {
    let rooms = "class Room(this.temp)\nmost = 40\nlab = Room(50)\nmode = 0";
    for (source, expected) in [
        (
            format!("{rooms}\ndef guard(): if any Room.temp > most: throw \"too hot\"\nif mode > 0: guard()\nmode = 1"),
            "too hot (line 7, column 1)
  in if($Room.temp>most)@lab
  in if(mode>0)
  after mode = 1.0",
        ),
        (
            format!("{rooms}\ndef share(temp) => temp / parts\ndef derive(): every Room.part = share($Room.temp)\nif mode > 0: derive()\nmode = 1"),
            "ReferenceError: parts is not defined (line 8, column 1)
  in lab.part ($Room.part = share($Room.temp))
  in if(mode>0)
  after mode = 1.0",
        ),
        (
            format!("{rooms}\ndef watch():\n    {{ $Room.twice = $Room.temp * 2; if $Room.twice > 90: throw \"twice\" }}\nif mode > 0: watch()\nmode = 1"),
            "twice (line 8, column 1)
  in block($Room.twice=$Room.temp*2;if($Room.twice>90){throw \"twice\"})@lab
  in if(mode>0)
  after mode = 1.0",
        ),
        (
            format!("{rooms}\nif any Room.hot: throw \"too hot\"\ndef derive(): every Room.hot = .temp > most\nif mode > 0: derive()\nmode = 1"),
            "too hot (line 8, column 1)
  in if($Room.hot)@lab
  after lab.hot = true ($Room.hot = $Room.temp>most)
  in if(mode>0)
  after mode = 1.0",
        ),
        (
            "class Room(this.temp)\nif any Room.temp > 40: throw \"too hot\"\nmode = 0\nif mode > 0: spare = Room(mode * 50)\nmode = 1".to_owned(),
            "too hot (line 5, column 1)
  in if($Room.temp>40)@obj:0
  after obj:0 = {\"id\":\"obj:0\",\"temp\":50.0} (if(mode>0))
  after mode = 1.0",
        ),
        (
            "class Room(this.temp)\nif Room.length > 1: throw \"full\"\nmode = 0\nspare = Room(20)\nif mode > 0: other = Room(mode)\nmode = 1".to_owned(),
            "full (line 6, column 1)
  in if(Room.length>1)
  after obj:0 = {\"id\":\"obj:0\",\"temp\":1.0} (if(mode>0))
  after mode = 1.0",
        ),
    ] {
        explains(&source, expected);
    }
}

#[test]
fn a_rule_with_frozen_values_has_the_name_that_the_graph_gives_it() {
    let program = |armed: bool, rule: &str| {
        format!(
            "armed = {armed}
limit = 10
def check(armed): if armed: throw \"stop\"
def checked(value):
    check(armed)
    return value
class Room(this.temp)
{rule}
lab = Room(15)"
        )
    };
    for (rule, node, text) in [
        (
            "if any Room.temp > limit.value: check(armed)",
            "if($Room.temp>10)@lab",
            "if($Room.temp>10)@lab",
        ),
        (
            "{ $Room.over = $Room.temp - limit.value; check(armed) }",
            "block($Room.over=$Room.temp-limit.value;check(armed))@lab",
            "block($Room.over=$Room.temp-limit.value;check(armed))@lab",
        ),
        (
            "every Room.over = checked($Room.temp - limit.value)",
            "lab.over",
            "$Room.over = checked($Room.temp-10)",
        ),
    ] {
        let mut settled = tracing();
        settled.run(&program(false, rule)).unwrap();
        assert!(
            settled.graph.retrieve(&NodeKey::variable(node)).is_some(),
            "{rule}"
        );

        let source = program(true, rule);
        let error = failure(&mut tracing(), &source);
        let trace = error.trace();
        assert_eq!(trace.len(), 2, "{source}");
        assert_eq!(trace[0].node().as_str(), node, "{source}");
        assert_eq!(trace[0].rule(), Some(text), "{source}");
        assert_eq!(trace[1].node().as_str(), "lab", "{source}");
        assert_same_run(&source);
    }
    explains(
        "class Sensor(this.reading)
every Sensor.twice = .reading * 2
def probe(reading):
    spare = Sensor(reading)
    return spare.twice
class Room(this.temp)
if any Room.temp > probe(5).value: throw \"hot\"
lab = Room(15)",
        "hot (line 8, column 1)
  in if($Room.temp>10)@lab
  after lab = {\"id\":\"lab\",\"temp\":15.0}",
    );
}

#[test]
fn an_error_before_a_rule_is_prepared_names_the_rule_as_written() {
    explains(
        "class Room(this.temp)
if any Room.temp > nolimit.value: throw \"hot\"
lab = Room(15)",
        "ReferenceError: nolimit is not defined (line 3, column 1)
  in if($Room.temp>nolimit.value)@lab
  after lab = {\"id\":\"lab\",\"temp\":15.0}",
    );
}

#[test]
fn the_statements_of_a_body_do_not_rename_its_rule() {
    for (rule, node) in [
        (
            "if any Room.temp > limit.value:\n    peak = limit.value\n    if peak < 12: throw \"nested\"",
            "if($Room.temp>10)@lab",
        ),
        (
            "if any Room.temp > 5:\n    { spare = limit.value; if spare > 9: throw \"nested\" }",
            "if($Room.temp>5)@lab",
        ),
        (
            "if any Room.temp > 5:\n    $Room.over = $Room.temp - limit.value\n    if $Room.over > 4: throw \"nested\"",
            "if($Room.temp>5)@lab",
        ),
        (
            "{ $Room.less = $Room.temp - 1; if $Room.less > limit.value: throw \"nested\" }",
            "block($Room.less=$Room.temp-1;if($Room.less>limit.value){throw \"nested\"})@lab",
        ),
    ] {
        let source = format!("limit = 10\nclass Room(this.temp)\n{rule}\nlab = Room(15)");
        let error = failure(&mut tracing(), &source);
        assert_eq!(error.message(), "nested", "{source}");
        assert_eq!(error.trace()[0].node().as_str(), node, "{source}");
        assert_eq!(error.trace()[1].node().as_str(), "lab", "{source}");
        assert_eq!(error.trace().len(), 2, "{source}");
        assert_same_run(&source);
    }
}

#[test]
fn a_trace_ends_with_what_the_running_statement_did() {
    let setup = "x = 1
total = 0
twice = x * 2
if twice > 10: throw \"stop\"
def set(value): x = value + 1
class Counter(this.count):
    def add(value):
        x = this.count + value
class Reading(value):
    x = value
low = Counter(2)
high = Counter(5)";
    for (statement, reached) in [
        ("x = 6", "6.0"),
        ("x += 5", "6.0"),
        ("for counter in Counter: set(counter.count)", "6.0"),
        (
            "while total < 9:\n    total = total + 1\n    x = total",
            "6.0",
        ),
        ("repeat 9: x = x + 1", "6.0"),
        ("set(5)", "6.0"),
        ("high.add(1)", "6.0"),
        ("Reading(6)", "6.0"),
        ("suppose x = 6: twice", "6.0"),
        ("if total < 1: x = 6", "6.0"),
        ("{ x = 6 }", "6.0"),
        ("together:\n    total = 1\n    x = 6", "6.0"),
        ("try:\n    x = 6\ncatch e:\n    x = 7", "7.0"),
        ("[2, 5].map(value => set(value))", "6.0"),
    ] {
        let source = format!("{setup}\n{statement}");
        let error = failure(&mut tracing(), &source);
        let trace = error.trace();
        assert_eq!(trace.len(), 3, "{source}");
        assert_eq!(trace[0].to_string(), "in if(twice>10)", "{source}");
        assert_eq!(trace[1].rule(), Some("twice = x*2"), "{source}");
        assert_eq!(
            trace[2].to_string(),
            format!("after x = {reached}"),
            "{source}"
        );
        assert_same_run(&source);
    }
}

#[test]
fn a_trace_follows_one_fact_by_its_latest_change() {
    explains(
        "x = 1
left = x + 1
right = x + 2
if left + right > 10: throw \"sum\"
x = 5",
        "sum (line 5, column 1)
  in if(left+right>10)
  after left = 6.0 (left = x+1)
  after x = 5.0",
    );
    explains(
        "go = 0
x = 0
y = 0
if x + y > 6: throw \"sum\"
if go > 0:
    x = 1
    y = 5
    x = 2
go = 1",
        "sum (line 9, column 1)
  in if(x+y>6)
  after x = 2.0 (if(go>0))
  after go = 1.0",
    );
    explains(
        "go = 0
x = 0
if go > 0: x = 1
if go > 0.5: x = 2
late = go * 1
if x + late > 2: throw \"sum\"
go = 1",
        "sum (line 7, column 1)
  in if(x+late>2)
  after x = 2.0 (if(go>0.5))
  after go = 1.0",
    );
    explains(
        "x = 1
y = 1
if x + y > 5: throw \"sum\"
def both(value):
    x = value
    y = value
both(3)",
        "sum (line 7, column 1)
  in if(x+y>5)
  after y = 3.0",
    );
}

#[test]
fn a_rule_that_runs_again_is_explained_by_what_woke_it_again() {
    explains(
        "x = 0
y = 0
if x + y > 5: throw \"sum\"
if x > 0: y = 5
x = 1",
        "sum (line 5, column 1)
  in if(x+y>5)
  after y = 5.0 (if(x>0))
  after x = 1.0",
    );
    explains(
        "a = 1
b = 1
if a > 3:
    suppose b = 9: c = 1
if a + b > 12: throw \"sum\"
a = 4",
        "sum (line 6, column 1)
  in if(a+b>12)
  after b = 9.0 (if(a>3))
  after a = 4.0",
    );
}

#[test]
fn a_change_keeps_the_value_that_it_gave() {
    explains(
        "x = 0
if x > 0:
    delete x
    throw \"gone\"
x = 5",
        "gone (line 5, column 1)
  in if(x>0)
  after x = 5.0",
    );
    explains(
        "low = 0
step = 0
if low > 0:
    step = low
    low = 0
if step > 0: throw \"stepped\"
low = 4",
        "stepped (line 7, column 1)
  in if(step>0)
  after step = 4.0 (if(low>0))
  after low = 4.0",
    );
    explains(
        "class Room(this.temp)
seen = 0
if any Room.temp > 30:
    seen = $Room.temp
    $Room.temp = 0
if seen > 30: throw \"seen\"
lab = Room(20)
lab.temp = 35",
        "seen (line 8, column 1)
  in if(seen>30)
  after seen = 35.0 (if($Room.temp>30)@lab)
  after lab.temp = 35.0",
    );
}

#[test]
fn an_object_has_the_properties_of_the_moment_when_the_error_ends_the_rule() {
    explains(
        "box = {items: 0}
spare = {items: 1}
if box.items > 0:
    spare.items = 9
    throw \"filled\"
box = spare",
        "filled (line 6, column 1)
  in if(box.items>0)
  after box = {\"items\":9.0}",
    );
    for (body, items) in [
        ("spare.items = 9\n    throw \"filled\"", "9.0"),
        (
            "defer:\n        log = 1\n    spare.items = 9\n    throw \"filled\"",
            "5.0",
        ),
        ("suppose spare.items = 9: throw \"filled\"", "5.0"),
        (
            "try:\n        spare.items = 9\n        throw \"filled\"\n    catch e:\n        throw e",
            "5.0",
        ),
    ] {
        let source = format!(
            "box = {{items: 1}}
spare = {{items: 5}}
def fill():
    {body}
if box.items > 3: fill()
box = spare"
        );
        let error = failure(&mut tracing(), &source);
        assert_eq!(error.message(), "filled", "{source}");
        assert_eq!(
            steps(&error),
            format!("in if(box.items>3)\nafter box = {{\"items\":{items}}}"),
            "{source}"
        );
        assert_same_run(&source);
    }
}

#[test]
fn rules_that_feed_each_other_are_listed_once() {
    explains(
        "up = 0
down = 0
if up > 0 && up < 4: down = up
if down > 0: up = down + 1
if up > 3: throw \"far\"
up = 1",
        "far (line 6, column 1)
  in if(up>3)
  after up = 4.0 (if(down>0))
  after down = 3.0 (if(up>0&&up<4))
  after up = 1.0",
    );
    let loop_of_rules = "up = 0
down = 0
if up > 0: down = up + 1
if down > 0: up = down + 1
up = 1";
    assert_eq!(
        report(&failure(&mut tracing(), loop_of_rules)),
        "TypeError: Propagation did not settle (line 5, column 1)
  in if(up>0)
  after up = 100001.0 (if(down>0))
  after down = 100000.0 (if(up>0))
  after up = 1.0"
    );
    let mut runtime = tracing();
    runtime.set_step_limit(NonZeroU64::new(9));
    assert_eq!(
        report(&failure(&mut runtime, loop_of_rules)),
        "TypeError: Step limit exceeded (line 5, column 1)
  in if(up>0)
  after up = 3.0 (if(down>0))
  after down = 2.0 (if(up>0))
  after up = 1.0"
    );
}

#[test]
fn a_step_is_left_out_only_when_its_kind_node_and_rule_repeat() {
    explains(
        "go = 0
a = 0
b = 0
c = 0
def move():
    if b == 0: a = 1
    else: c = 1
if go + b > 0: move()
if a > 0: b = 2
if c > 0: throw \"third\"
go = 1",
        "third (line 11, column 1)
  in if(c>0)
  after c = 1.0 (if(go+b>0))
  after b = 2.0 (if(a>0))
  after a = 1.0 (if(go+b>0))
  after go = 1.0",
    );
    explains(
        "y = 1
x = y > 50 ? y.missing() : y + 1
if x > 3: y = 100
y = 5",
        "TypeError: number.missing is not a function (line 4, column 1)
  in x (x = (y>50?y.missing():y+1))
  after y = 100.0 (if(x>3))
  after x = 6.0 (x = (y>50?y.missing():y+1))
  after y = 5.0",
    );
    explains(
        "n = 0
x = 0
if x > 5: throw \"far\"
def move(count):
    if count == 1: x = 1
    else:
        suppose x = 9: return 1
if n > 0: move(n)
if x == 1: n = 2
n = 1",
        "far (line 10, column 1)
  in if(x>5)
  after x = 9.0 (if(n>0))
  after n = 2.0 (if(x==1))
  after n = 1.0",
    );
    explains(
        "class Room(this.temp)
lab = Room(1)
a = 0
b = a * 1
go = 0
def tighten():
    if any Room.temp > 0:
        if a > 2: throw \"far\"
        a = a + 1
if go + b > 0: tighten()
go = 1",
        "far (line 11, column 1)
  in if($Room.temp>0)@lab
  in if(go+b>0)
  after b = 3.0 (b = a*1)
  after a = 3.0 (if($Room.temp>0)@lab)
  after go = 1.0",
    );
}

#[test]
fn every_kind_of_error_that_ends_a_rule_has_a_trace() {
    let shift = "x = 0\ndef fail(value) => value.missing()\ndef half(value) => value / parts";
    for (rule, message) in [
        ("if x > 0: throw \"thrown\"", "thrown"),
        ("if x > 0: throw 7", "7"),
        ("if x > 0: throw [x, null]", "1,null"),
        ("if x > 0: throw {code: x}", "[object obj:0]"),
        ("if x > 0: half(x)", "ReferenceError: parts is not defined"),
        (
            "if x > 0: fail(x)",
            "TypeError: number.missing is not a function",
        ),
        ("if x > 0: delete 5", "SyntaxError: Cannot delete 5"),
        (
            "if x > 0: x.missing()",
            "TypeError: number.missing is not a function",
        ),
    ] {
        explains(
            &format!("{shift}\n{rule}\nx = 1"),
            &format!("{message} (line 5, column 1)\n  in if(x>0)\n  after x = 1.0"),
        );
    }
}

#[test]
fn circular_dependencies_have_a_trace_when_a_rule_finds_them() {
    explains(
        "flag = false
x = flag ? y : 1
y = x + 1
flag = true",
        "TypeError: Circular Dependency (line 4, column 1)
  in x (x = (flag?y:1))
  after flag = true",
    );
    explains(
        "x = 1
n = (model |> nodes).length
m = n * 1",
        "TypeError: Circular Dependency (line 3, column 1)
  in n (n = model|>nodes.length)
  after m = 1.0",
    );
    explains(
        "x = 1
k = (why x).length
o = why k
k = (why x).length + o.length
w = k * 1
y = w + x
x = 2",
        "TypeError: Circular Dependency (line 7, column 1)
  in k (k = x|>why.length+o.length)
  after x = 2.0",
    );
    explains(
        "x = 1\ny = x + 1\nx = y + 1",
        "TypeError: Circular Dependency (line 3, column 1)",
    );
}

#[test]
fn an_error_that_a_program_handles_takes_its_trace_along() {
    let laws = "x = 1
y = 1
log = 0
if x > 5: throw \"big\"
if y > 5: throw \"tall\"";
    for (statement, message, trace) in [
        (
            "try:\n    x = 7\ncatch e:\n    y = 8",
            "tall",
            "in if(y>5)\nafter y = 8.0",
        ),
        ("try:\n    x = 7\ncatch e:\n    throw e", "big", ""),
        (
            "try:\n    x = 7\ncatch e:\n    throw \"again \" + e",
            "again big",
            "",
        ),
        (
            "try:\n    x = 7\ncatch e:\n    log = 1\nfinally:\n    y = 9",
            "tall",
            "in if(y>5)\nafter y = 9.0",
        ),
        (
            "try:\n    throw 1\ncatch e:\n    x = 7\nfinally:\n    log = 1",
            "big",
            "in if(x>5)\nafter x = 7.0",
        ),
        (
            "solve x in [6, 7, 3]: x > 2\nx = 9",
            "big",
            "in if(x>5)\nafter x = 9.0",
        ),
        (
            "def run():\n    defer:\n        log = 1\n    x = 7\nrun()",
            "big",
            "in if(x>5)\nafter x = 7.0",
        ),
        (
            "def run():\n    defer:\n        x = 7\n    log = 1\nrun()",
            "big",
            "in if(x>5)\nafter x = 7.0",
        ),
    ] {
        let source = format!("{laws}\n{statement}");
        let error = failure(&mut tracing(), &source);
        assert_eq!(error.message(), message, "{source}");
        assert_eq!(steps(&error), trace, "{source}");
        assert_same_run(&source);
    }
}

#[test]
fn an_error_that_a_rule_handles_leads_on_from_that_rule() {
    explains(
        "w = 0
def careful(value):
    try:
        throw \"inner\"
    catch e:
        throw \"again \" + e
if w > 2: careful(w)
w = 4",
        "again inner (line 8, column 1)
  in if(w>2)
  after w = 4.0",
    );
    explains(
        "w = 0
x = 1
if x > 5: throw \"big\"
def careful(value):
    try:
        x = value
    catch e:
        throw \"again \" + e
if w > 2: careful(w * 3)
w = 4",
        "big (line 10, column 1)
  in if(x>5)
  after x = 12.0 (if(w>2))
  after w = 4.0",
    );
}

#[test]
fn a_change_that_a_rule_undid_leaves_the_waiting_rules_as_they_were() {
    for (read, reason) in [
        ("x", "after x = 1.0"),
        ("z", "after z = 1.0 (if(x>0))\n  after x = 1.0"),
    ] {
        explains(
            &format!(
                "x = 0
y = 0
z = 0
if x > 0:
    try:
        y = 9
        throw \"undone\"
    catch e: z = 1
if y + {read} > 0.5: throw \"law\"
x = 1"
            ),
            &format!("law (line 10, column 1)\n  in if(y+{read}>0.5)\n  {reason}"),
        );
    }
}

#[test]
fn an_error_of_a_hypothetical_world_leads_back_to_the_rule_that_supposed_it() {
    explains(
        "a = 1
b = 1
c = b * 2
if c > 5: throw \"c\"
if a > 3:
    suppose b = a:
        r = c
a = 7",
        "c (line 8, column 1)
  in if(c>5)
  after c = 14.0 (c = b*2)
  after b = 7.0 (if(a>3))
  after a = 7.0",
    );
    explains(
        "a = 1
b = 1
c = b * 2
if c > 5: throw \"c\"
def test(value):
    suppose b = value: return c
seen = test(a)
a = 7",
        "c (line 8, column 1)
  in if(c>5)
  after c = 14.0 (c = b*2)
  after b = 7.0 (seen = test(a))
  after a = 7.0",
    );
    explains(
        "a = 1
b = 1
c = 1
if c > 5: throw \"c\"
if b > 5:
    suppose c = b:
        r = c
if a > 3:
    suppose b = a:
        s = b
a = 7",
        "c (line 11, column 1)
  in if(c>5)
  after c = 7.0 (if(b>5))
  after b = 7.0 (if(a>3))
  after a = 7.0",
    );
    explains(
        "a = 1
b = 1
c = 1
d = b + c
if d > 9: throw \"d\"
if a > 3:
    suppose b = a:
        suppose c = b + 1:
            r = d
a = 7",
        "d (line 10, column 1)
  in if(d>9)
  after d = 15.0 (d = b+c)
  after c = 8.0 (if(a>3))
  after a = 7.0",
    );
    explains(
        "x = 1
if x > 5: x.missing()
solve x in [2, 7, 8]: x > 3",
        "TypeError: number.missing is not a function (line 3, column 1)
  in if(x>5)
  after x = 7.0",
    );
}

#[test]
fn the_steps_to_a_rule_that_supposed_show_the_model_without_the_hypothesis() {
    explains(
        "class Room(this.temp)
if any Room.temp > 50: throw \"too hot\"
def heated(room):
    suppose room.temp = room.temp + 40: return 1
every Room.risk = heated($Room)
lab = Room(20)",
        "too hot (line 6, column 1)
  in if($Room.temp>50)@lab
  after lab.temp = 60.0 ($Room.risk = heated($Room))
  after lab = {\"id\":\"lab\",\"temp\":20.0}",
    );
}

#[test]
fn a_rule_that_an_earlier_input_left_in_the_queue_has_no_reason() {
    let inputs = [
        "class Room(temp):\n    if temp > 30: throw \"too hot\"\n    this.temp = temp",
        "class Hall(this.seats)",
        "main = Hall(3)",
        "class Yard()",
        "every Yard.seats = 5",
        "limit = 10",
        "def low() => limit.value < 5",
        "lab = Room(20)",
        "def ask(steps):\n    if low(): throw \"asked\"\n    return steps.length",
        "known = ask(why lab)",
        "limit = 1",
    ];
    for next in [
        "y = 1",
        "if any Hall.seats > 2: z = 5",
        "every Hall.full = .seats > 2",
        "side = Hall(9)",
        "back = Yard()",
    ] {
        let (mut traced, mut plain) = (tracing(), Runtime::new());
        for runtime in [&mut traced, &mut plain] {
            for input in inputs {
                runtime.run(input).unwrap();
            }
            let refused = failure(runtime, "lab = Room(35)");
            assert_eq!(report(&refused), "too hot (line 1, column 1)");
        }
        let left_over = failure(&mut traced, next);
        assert_eq!(
            report(&left_over),
            "asked (line 1, column 1)\n  in known (known = ask(lab|>why))",
            "{next}"
        );
        assert_eq!(
            failure(&mut plain, next).to_string(),
            left_over.to_string(),
            "{next}"
        );
        assert_eq!(world(&traced), world(&plain), "{next}");
        assert_eq!(traced.run("limit").unwrap(), Value::Number(1.0));

        failure(&mut traced, "lab = Room(35)");
        let program = CompiledProgram::new(next).unwrap();
        let batch = traced.run_compiled_batch(&[program]).unwrap_err();
        assert_eq!(steps(&batch), steps(&left_over), "{next}");
    }
}

#[test]
fn a_trace_does_not_depend_on_what_ran_before() {
    let laws = "a = 1
b = 1
c = a * 2
if c > 9: throw \"c\"
if b > 3: a = b + 2
class Room(this.temp)
every Room.share = .temp / a
if any Room.share > 40: throw \"share\"
lab = Room(20)";
    let expected = "c (line 1, column 1)
  in if(c>9)
  after c = 12.0 (c = a*2)
  after a = 6.0 (if(b>3))
  after b = 4.0";
    for earlier in [
        "",
        "b = 2",
        "b = 9",
        "try:\n    b = 9\ncatch e:\n    a = 1",
        "try:\n    lab.temp = 99\ncatch e:\n    attic = Room(1)",
        "suppose b = 2: c",
        "suppose b = 9: c",
        "solve b in [9, 8, 2]: c > 1",
        "def run():\n    defer:\n        a = 2\n    a = 3\nrun()",
        "missing",
        "Room(99)",
        "def twice(value) => value * 2\nd = twice(a)",
        "repeat 5: b = 3",
    ] {
        let mut runtime = tracing();
        runtime.run(laws).unwrap();
        let completed = runtime.run(earlier).is_ok();
        assert_eq!(
            report(&failure(&mut runtime, "b = 4")),
            expected,
            "after {earlier}"
        );
        assert_eq!(
            report(&failure(&mut runtime, "b = 4")),
            expected,
            "again after {earlier}"
        );
        if completed {
            let one_run = format!("{laws}\n{earlier}\nb = 4");
            let failed = report(&failure(&mut tracing(), &one_run));
            let (_, chain) = failed.split_once('\n').unwrap();
            assert_eq!(
                Some(chain),
                expected.split_once('\n').map(|(_, steps)| steps)
            );
        }
    }
}

#[test]
fn the_step_limit_ends_the_same_evaluation_with_and_without_a_trace() {
    let program = "a = 1
b = a + 1
c = b * 2
if c > 20: d = c
class Room(this.temp)
every Room.share = .temp / a
lab = Room(20)
suppose a = 4: lab.share
a = 11";
    let mut finished = 0;
    for limit in 1..80 {
        let limited = |mut runtime: Runtime| {
            runtime.set_step_limit(NonZeroU64::new(limit));
            let outcome = runtime.run(program);
            (outcome, world(&runtime))
        };
        let (with, traced) = limited(tracing());
        let (without, plain) = limited(Runtime::new());
        assert_eq!(traced, plain, "{limit}");
        match (with, without) {
            (Ok(with), Ok(without)) => {
                assert_eq!(with, without, "{limit}");
                finished += 1;
            }
            (Err(with), Err(without)) => {
                assert_eq!(with.to_string(), without.to_string(), "{limit}");
                assert_eq!(with.message(), "Step limit exceeded", "{limit}");
            }
            (with, without) => panic!("{limit}: {with:?} {without:?}"),
        }
    }
    assert!((1..79).contains(&finished), "{finished}");
}

fn noted(setup: &str, value: &str) -> Option<String> {
    let source = format!("{setup}\nx = \"none\"\nif x != \"none\": throw \"stop\"\nx = {value}");
    let error = failure(&mut tracing(), &source);
    assert_eq!(error.message(), "stop", "{value}");
    let [evaluation, change] = error.trace() else {
        panic!("{:?}", error.trace());
    };
    assert_eq!(evaluation.node().as_str(), "if(x!=\"none\")");
    assert_eq!(change.node().as_str(), "x");
    change.value().map(renumbered)
}

#[test]
fn a_change_shows_the_json_of_its_value() {
    let setup =
        "class Room(this.temp)\nlab = Room(20)\nbox = {a: 1, b: null}\ndef twice(n) => n * 2";
    for (value, shown) in [
        ("2", "2.0"),
        ("-0.5", "-0.5"),
        ("1 / 3", "0.3333333333333333"),
        ("0 / 0", "null"),
        ("1 / 0", "null"),
        ("null", "null"),
        ("true", "true"),
        ("\"\"", "\"\""),
        ("\"a \\\"b\\\" \\\\ \\n\\t\"", r#""a \"b\" \\ \n\t""#),
        ("[1, [\"b\", null], []]", "[1.0,[\"b\",null],[]]"),
        ("{a: 1, b: {c: [2]}}", "{\"a\":1.0,\"b\":{\"c\":[2.0]}}"),
        ("lab", "{\"id\":\"lab\",\"temp\":20.0}"),
        (
            "[lab, box]",
            "[{\"id\":\"lab\",\"temp\":20.0},{\"a\":1.0,\"b\":null}]",
        ),
        ("Room", "\"Room\""),
        ("Date(5)", "\"5\""),
        ("twice", "\"[function]\""),
    ] {
        assert_eq!(noted(setup, value).as_deref(), Some(shown), "{value}");
        let mut runtime = Runtime::new();
        let returned = runtime.run(&format!("{setup}\nx = {value}\nx")).unwrap();
        assert_eq!(
            runtime.serialize_json(&returned).ok().as_deref(),
            Some(shown),
            "{value}"
        );
    }
}

#[test]
fn a_value_is_left_out_when_its_json_is_too_long_or_too_deep() {
    for (setup, longest, length, too_long) in [
        ("", "\"a\".repeat(9998)", 10_000, "\"a\".repeat(9999)"),
        (
            "",
            "\"\u{e9}\".repeat(9998)",
            10_000,
            "\"\u{e9}\".repeat(9999)",
        ),
        (
            "",
            "\"\u{1f600}\".repeat(9998)",
            10_000,
            "\"\u{1f600}\".repeat(9999)",
        ),
        ("", "\"\\n\".repeat(4999)", 10_000, "\"\\n\".repeat(5000)"),
        (
            "",
            "\"a\" + \"\\n\".repeat(4998)",
            9_999,
            "\"a\" + \"\\n\".repeat(4999)",
        ),
        ("", "[\"\"].repeat(3333)", 10_000, "[\"\"].repeat(3334)"),
        ("", "[1].repeat(2499)", 9_997, "[1].repeat(2500)"),
        (
            "",
            "[[[[[]]]]].repeat(1111)",
            10_000,
            "[[[[[]]]]].repeat(1112)",
        ),
        ("", "[[\"\"]].repeat(1999)", 9_996, "[[\"\"]].repeat(2000)"),
        (
            "",
            "[[\"\", [true]]].repeat(833)",
            9_997,
            "[[\"\", [true]]].repeat(834)",
        ),
        (
            "o = {\"\": {}, a: [\"\"]}",
            "[o].repeat(588)",
            9_997,
            "[o].repeat(589)",
        ),
        (
            "class Note(this.text)\nfits = Note(\"a\".repeat(9977))\nover = Note(\"a\".repeat(9978))",
            "fits",
            10_000,
            "over",
        ),
    ] {
        let shown = noted(setup, longest).map(|json| json.chars().count());
        assert_eq!(shown, Some(length), "{longest}");
        assert_eq!(noted(setup, too_long), None, "{too_long}");
    }
    for (levels, shown) in [(1, true), (124, true), (125, false), (300, false)] {
        let list = format!("deep = []\nrepeat {}: deep = [deep]", levels - 1);
        let value = noted(&list, "deep");
        assert_eq!(value.is_some(), shown, "{levels}");
        if let Some(value) = value {
            assert_eq!(value, "[".repeat(levels) + &"]".repeat(levels));
        }
        let object = format!("deep = {{}}\nrepeat {}: deep = {{a: deep}}", levels - 1);
        assert_eq!(noted(&object, "deep").is_some(), shown, "{levels}");
    }
}

#[test]
fn a_value_is_left_out_when_its_objects_have_too_many_properties() {
    let undefined: Vec<String> = (1..100)
        .map(|index| format!("p{index}: none({{}})"))
        .collect();
    let setup = format!(
        "def none(n) => n.missing\no = {{n: 1, {}}}\nfull = [o].repeat(100)\none = {{n: 1}}",
        undefined.join(", ")
    );
    let object = "{\"n\":1.0}";
    let full = format!("[{}]", [object; 100].join(","));
    assert_eq!(noted(&setup, "o").as_deref(), Some(object));
    assert_eq!(noted(&setup, "full").as_deref(), Some(full.as_str()));
    assert_eq!(
        noted(&setup, "[full, [{}]]"),
        Some(format!("[{full},[{{}}]]"))
    );
    assert_eq!(noted(&setup, "[full, one]"), None);
    assert_eq!(noted(&setup, "[one, full]"), None);
}

#[test]
fn a_change_without_a_faithful_value_names_the_fact_alone() {
    assert_eq!(noted("loop = {a: 1}\nloop.self = loop", "loop"), None);
    assert_eq!(noted("loop = {a: 1}\nloop.self = loop", "[1, loop]"), None);
    explains(
        "class Node(this.name)
first = Node(\"a\")
first.next = first
if first.name == \"b\": throw \"renamed\"
first.name = \"b\"",
        "renamed (line 5, column 1)
  in if(first.name==\"b\")
  after first.name = \"b\"",
    );
    explains(
        "class Node(this.name):
    this.next = this
if any Node.name == \"b\": throw \"named\"
first = Node(\"b\")",
        "named (line 4, column 1)
  in if($Node.name==\"b\")@first
  after first",
    );
    explains(
        "class Room(this.temp)
lab = Room(20)
go = 0
held = 0
if held != 0: throw \"held\"
if go > 0:
    held = lab
    Room.remove(lab)
go = 1",
        "held (line 9, column 1)
  in if(held!=0)
  after held (if(go>0))
  after go = 1.0",
    );
}

#[test]
fn traces_are_recorded_only_when_the_runtime_is_asked_for_them() {
    let program = "x = 1\nif x > 5: throw \"big\"";
    let mut runtime = Runtime::new();
    assert!(!runtime.error_traces());
    runtime.run(program).unwrap();
    assert_eq!(failure(&mut runtime, "x = 6").trace(), []);

    runtime.set_error_traces(true);
    assert!(runtime.error_traces());
    let expected = "in if(x>5)\nafter x = 6.0";
    assert_eq!(steps(&failure(&mut runtime, "x = 6")), expected);

    let mut copy = runtime.clone();
    assert!(copy.error_traces());
    assert_eq!(steps(&failure(&mut copy, "x = 6")), expected);

    runtime.clear();
    assert!(runtime.error_traces());
    runtime.run(program).unwrap();
    assert_eq!(steps(&failure(&mut runtime, "x = 6")), expected);

    runtime.set_error_traces(false);
    assert!(!runtime.error_traces());
    assert_eq!(failure(&mut runtime, "x = 6").trace(), []);
    assert!(copy.error_traces());
}

#[test]
fn every_way_to_run_a_program_gives_its_trace() {
    let mut runtime = tracing();
    runtime.run("x = 1\nif x > 5: throw \"big\"").unwrap();
    let source = "y = 2\nx = y * 3";
    let program = CompiledProgram::new(source).unwrap();
    let harmless = CompiledProgram::new("x = 2").unwrap();
    let facts = CompiledProgram::from_json("{\"y\": 2, \"x\": 6}").unwrap();
    let expected = "in if(x>5)\nafter x = 6.0";
    for error in [
        runtime.run(source).unwrap_err(),
        runtime.run_compiled(&program).unwrap_err(),
        runtime.run_undoable(source).unwrap_err(),
        runtime.run_compiled_undoable(&program).unwrap_err(),
        runtime.run_compiled(&facts).unwrap_err(),
        runtime
            .run_compiled_batch(&[harmless, program])
            .unwrap_err(),
    ] {
        assert_eq!(steps(&error), expected);
        assert_eq!(error.message(), "big");
    }
    assert_eq!(runtime.run("x").unwrap(), Value::Number(1.0));
}

#[test]
fn an_error_of_the_statement_itself_has_an_empty_trace() {
    for source in [
        "throw \"own\"",
        "missing",
        "x = 1\ny = x.missing()",
        "x = 1\nif x > 0: throw \"declared\"",
        "x = = 1",
        "def fail(): throw \"called\"\nfail()",
        "class Room(temp): throw temp\nRoom(1)",
        "x = 1\ny = x + 1\nx = y",
    ] {
        let error = failure(&mut tracing(), source);
        assert_eq!(error.trace(), [], "{source}");
        assert_eq!(error, failure(&mut Runtime::new(), source), "{source}");
    }
}

#[test]
fn an_error_with_a_trace_is_the_same_error_apart_from_its_trace() {
    let source = "x = 1\nif x > 5: throw [x, \"big\"]\nx = 6";
    let with = failure(&mut tracing(), source);
    let without = failure(&mut Runtime::new(), source);
    assert_ne!(with, without);
    assert_eq!(with, failure(&mut tracing(), source));
    assert_eq!(with, with.clone());
    assert_eq!(with.to_string(), "6,big (line 3, column 1)");
    assert_eq!(with.to_string(), without.to_string());
    assert_eq!(with.message(), without.message());
    assert_eq!(with.kind(), ErrorKind::Thrown);
    assert_eq!(with.position(), Some(Position::new(3, 1)));
    assert_eq!(with.position(), without.position());
    assert_eq!(with.thrown_value(), without.thrown_value());

    let moved = with.clone().at(Position::new(9, 9));
    assert_eq!(moved.trace(), with.trace());
}

#[test]
fn a_step_gives_its_parts() {
    let error = failure(
        &mut tracing(),
        "class Room(this.temp)
def fail(value) => value.missing()
every Room.risk = fail($Room.temp)
lab = Room(35)",
    );
    let expected = [
        (
            TraceStepKind::Evaluation,
            "lab.risk",
            None,
            Some("$Room.risk = fail($Room.temp)"),
        ),
        (
            TraceStepKind::Change,
            "lab",
            Some("{\"id\":\"lab\",\"temp\":35.0}"),
            None,
        ),
    ];
    let parts: Vec<_> = error
        .trace()
        .iter()
        .map(|step| (step.kind(), step.node().as_str(), step.value(), step.rule()))
        .collect();
    assert_eq!(parts, expected);
    let kinds: Vec<&str> = error
        .trace()
        .iter()
        .map(|step| step.kind().as_str())
        .collect();
    assert_eq!(kinds, ["evaluation", "change"]);
    assert_eq!(TraceStepKind::Change.to_string(), "change");
    let copied: Vec<TraceStep> = error.trace().to_vec();
    assert_eq!(copied, error.trace());
}

fn on_large_stack(run: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .stack_size(LARGE_STACK)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn nested_hypotheses_lead_from_rule_to_rule() {
    const LEVELS: usize = 40;
    on_large_stack(|| {
        let mut program = String::new();
        for level in 0..=LEVELS {
            writeln!(program, "x{level} = 0").unwrap();
        }
        for level in 0..LEVELS {
            let next = level + 1;
            writeln!(
                program,
                "if x{level} > 0:\n    suppose x{next} = x{level} + 1:\n        seen = x{next}"
            )
            .unwrap();
        }
        write!(program, "if x{LEVELS} > 0: throw \"deep\"\nx0 = 1").unwrap();

        let mut expected = vec![format!("in if(x{LEVELS}>0)")];
        for level in (1..=LEVELS).rev() {
            let earlier = level - 1;
            expected.push(format!(
                "after x{level} = {}.0 (if(x{earlier}>0))",
                level + 1
            ));
        }
        expected.push("after x0 = 1.0".to_owned());
        let error = failure(&mut tracing(), &program);
        assert_eq!(error.message(), "deep");
        assert_eq!(steps(&error), expected.join("\n"));
        assert_same_run(&program);
    });
}

#[test]
fn a_rule_that_recurses_too_deeply_has_a_trace() {
    on_large_stack(|| {
        explains(
            "x = 0
def down(n) => down(n + 1)
if x > 0: seen = down(x)
x = 1",
            "TypeError: Maximum expression depth exceeded (line 4, column 1)
  in if(x>0)
  after x = 1.0",
        );
    });
}

#[test]
fn a_long_chain_of_facts_is_shown_in_full() {
    const FACTS: usize = 2_000;
    let mut program = "x0 = 0\n".to_owned();
    for fact in 1..=FACTS {
        writeln!(program, "x{fact} = x{} + 1", fact - 1).unwrap();
    }
    write!(program, "if x{FACTS} > {FACTS}: throw \"end\"\nx0 = 1").unwrap();
    let error = failure(&mut tracing(), &program);
    let trace = error.trace();
    assert_eq!(trace.len(), FACTS + 2);
    assert_eq!(trace[0].to_string(), format!("in if(x{FACTS}>{FACTS})"));
    assert_eq!(
        trace[1].to_string(),
        format!(
            "after x{FACTS} = {}.0 (x{FACTS} = x{}+1)",
            FACTS + 1,
            FACTS - 1
        )
    );
    assert_eq!(trace[FACTS + 1].to_string(), "after x0 = 1.0");
}

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-error-traces-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let workspace = Self { root };
        workspace
            .file("model.nuc", ROOMS)
            .file("scene.nuc", "lab = Room(25)\nlab.temp = 35")
            .file(
                "rooms.nuc",
                &format!("{ROOMS}\nlab = Room(25)\nlab.temp = 35"),
            )
            .file(
                "law.nuc",
                "load = 1\nlimit = 5\nif load > limit: throw \"overload\"",
            )
            .file("facts.json", "{\"limit\": 6, \"load\": 9}")
            .file("syntax.nuc", "x = 1\nx = = 2");
        workspace
    }

    fn file(&self, name: &str, source: &str) -> &Self {
        std::fs::write(self.root.join(name), source).unwrap();
        self
    }

    fn run(&self, arguments: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .current_dir(&self.root)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = input.to_owned();
        let writer = thread::spawn(move || {
            if let Err(error) = stdin.write_all(input.as_bytes()) {
                assert_eq!(error.kind(), IoErrorKind::BrokenPipe, "{error}");
            }
        });
        let output = child.wait_with_output().unwrap();
        writer.join().unwrap();
        output
    }

    #[track_caller]
    fn explained(&self, arguments: &[&str], input: &str) -> (String, Vec<Json>) {
        let plain = self.run(arguments, input);
        let traced = self.run(&[&[TRACE], arguments].concat(), input);
        let lines = self.run(&[JSON, arguments].concat(), input);
        let traced_lines = self.run(&[TRACED_JSON, arguments].concat(), input);
        let context = format!("{arguments:?}\n{plain:?}\n{traced:?}\n{traced_lines:?}");
        for output in [&traced, &lines, &traced_lines] {
            assert_eq!(output.status.code(), plain.status.code(), "{context}");
            assert_eq!(output.stdout, plain.stdout, "{context}");
        }

        let report = text(&traced.stderr);
        let steps: Vec<&str> = report
            .lines()
            .filter_map(|line| line.strip_prefix("  "))
            .collect();
        let errors: String = report
            .split_inclusive('\n')
            .filter(|line| !line.starts_with("  "))
            .collect();
        assert_eq!(errors, text(&plain.stderr), "{context}");

        let records = records(&traced_lines);
        let mut untraced = records.clone();
        for record in &mut untraced {
            record.as_object_mut().unwrap().remove("trace");
        }
        assert_eq!(untraced, self::records(&lines), "{context}");
        let rendered: Vec<String> = records
            .iter()
            .filter_map(|record| record.get("trace"))
            .flat_map(|trace| trace.as_array().unwrap())
            .map(step_line)
            .collect();
        assert_eq!(rendered, steps, "{context}");
        (report.to_owned(), records)
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

fn records(output: &Output) -> Vec<Json> {
    text(&output.stderr)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|error| panic!("{error}: {line}")))
        .collect()
}

fn step_line(step: &Json) -> String {
    let member = |name: &str| step.get(name).and_then(Json::as_str);
    let node = member("node").unwrap();
    let relation = match member("step").unwrap() {
        "evaluation" => "in",
        "change" => "after",
        other => panic!("{other}"),
    };
    let mut line = format!("{relation} {node}");
    if let Some(value) = step.get("holds") {
        write!(line, " = {value}").unwrap();
    }
    if let Some(rule) = member("rule").filter(|rule| relation == "after" || *rule != node) {
        write!(line, " ({rule})").unwrap();
    }
    line
}

#[track_caller]
fn assert_output(output: &Output, code: i32, stdout: &str, stderr: &str) {
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    assert_eq!(text(&output.stdout), stdout, "{output:?}");
    assert_eq!(text(&output.stderr), stderr, "{output:?}");
}

#[test]
fn the_option_prints_the_steps_below_the_error() {
    let workspace = Workspace::new("option");
    let error = "too hot (line 5, column 1)\n";
    assert_output(&workspace.run(&["rooms.nuc"], ""), 1, "", error);
    for arguments in [&[TRACE, "rooms.nuc"], &["rooms.nuc", TRACE]] {
        assert_output(
            &workspace.run(arguments, ""),
            1,
            "",
            &format!("{error}{TOO_HOT}"),
        );
    }
    let line = r#"{"column":1,"kind":"Thrown","line":5,"message":"too hot","source":"rooms.nuc","trace":[{"node":"if($Room.hot)@lab","rule":"if($Room.hot)@lab","step":"evaluation"},{"holds":true,"node":"lab.hot","rule":"$Room.hot = $Room.temp>30","step":"change"},{"holds":35.0,"node":"lab.temp","step":"change"}],"value":"too hot"}"#;
    assert_output(
        &workspace.run(&[TRACED_JSON, &["rooms.nuc"]].concat(), ""),
        1,
        "",
        &format!("{line}\n"),
    );
}

#[test]
fn both_formats_show_the_same_steps() {
    let workspace = Workspace::new("formats");
    for (setup, change, _) in CHANGES {
        let (_, records) = workspace.explained(&["-e", setup, "-e", change], "");
        assert_eq!(records.len(), 1, "{setup}\n{change}");
        assert!(records[0]["trace"].as_array().unwrap().len() > 1);
    }
    for (setup, value, holds) in [
        ("", "\"line\\nbreak\"", true),
        ("", "\"a\".repeat(9998)", true),
        ("", "\"a\".repeat(9999)", false),
        ("deep = []; repeat 123: deep = [deep]", "deep", true),
        ("deep = []; repeat 124: deep = [deep]", "deep", false),
        ("ring = {a: 1}; ring.self = ring", "ring", false),
        ("", "null", true),
    ] {
        let law = "x = \"none\"; if x != \"none\": throw \"stop\"";
        let change = format!("x = {value}");
        let output = workspace.run(
            &[TRACED_JSON, &["-e", setup, "-e", law, "-e", &change]].concat(),
            "",
        );
        let records = records(&output);
        let step = &records[0]["trace"][1];
        assert_eq!(step["node"], "x", "{value}");
        assert_eq!(step.get("holds").is_some(), holds, "{value}");
        let shown = workspace.run(&["--json", "-e", setup, "-e", value], "");
        if holds {
            let returned: Json = serde_json::from_str(text(&shown.stdout)).unwrap();
            assert_eq!(step["holds"], returned, "{value}");
        }
    }
}

#[test]
fn a_step_is_one_line_whatever_its_texts_hold() {
    let workspace = Workspace::new("lines");
    let source =
        "x = 0\nif x != \"a\u{2028}b\" && x: throw \"stop\"\nx = \"c\u{85}d\u{2029}\\te\\nf\"";
    let traced = workspace.run(&[TRACE, "-e", source], "");
    assert_output(
        &traced,
        1,
        "",
        "stop (line 3, column 1)\n  in if(x!=\"a\\u2028b\"&&x)\n  after x = \"c\\u0085d\\u2029\\te\\nf\"\n",
    );
    let lines = workspace.run(&[TRACED_JSON, &["-e", source]].concat(), "");
    let records = records(&lines);
    assert_eq!(records.len(), 1, "{lines:?}");
    let trace = &records[0]["trace"];
    assert_eq!(trace[1]["holds"], "c\u{85}d\u{2029}\te\nf");
}

#[test]
fn every_source_and_option_shows_the_trace() {
    let workspace = Workspace::new("sources");
    let rooms = format!("{ROOMS}\nlab = Room(25)\nlab.temp = 35");
    for (arguments, input, report) in [
        (
            &["model.nuc", "scene.nuc"][..],
            "",
            format!("scene.nuc: too hot (line 2, column 1)\n{TOO_HOT}"),
        ),
        (
            &["--stdin"],
            &*rooms,
            format!("too hot (line 5, column 1)\n{TOO_HOT}"),
        ),
        (
            &["model.nuc", "-e", "lab = Room(25)", "-e", "lab.temp = 35"],
            "",
            format!("-e 2: too hot (line 1, column 1)\n{TOO_HOT}"),
        ),
        (
            &["law.nuc", "facts.json"],
            "",
            "facts.json: overload (line 1, column 14)
  in if(load>limit)
  after load = 9.0
"
            .to_owned(),
        ),
        (
            &[
                "--max-steps",
                "2",
                "-e",
                "x = 1",
                "-e",
                "y = x + 1; z = y + 1",
                "-e",
                "x = 5",
            ],
            "",
            "-e 3: TypeError: Step limit exceeded (line 1, column 1)
  in z (z = y+1)
  after y = 6.0 (y = x+1)
  after x = 5.0
"
            .to_owned(),
        ),
        (
            &[
                "--now",
                "7",
                "-e",
                "x = 0; if x > 5: throw x",
                "-e",
                "x = Date().getTime()",
            ],
            "",
            "-e 2: 7 (line 1, column 1)\n  in if(x>5)\n  after x = 7.0\n".to_owned(),
        ),
        (
            &["--state", "--graph", "--json", "rooms.nuc"],
            "",
            format!("too hot (line 5, column 1)\n{TOO_HOT}"),
        ),
        (
            &["--dot", "rooms.nuc"],
            "",
            format!("too hot (line 5, column 1)\n{TOO_HOT}"),
        ),
    ] {
        let (printed, records) = workspace.explained(arguments, input);
        assert_eq!(printed, report, "{arguments:?}");
        assert_eq!(records.len(), 1, "{arguments:?}");
    }
}

#[test]
fn only_an_error_that_a_run_raises_has_a_trace() {
    let workspace = Workspace::new("without");
    for (arguments, kind) in [
        (&["syntax.nuc"][..], "SyntaxError"),
        (&["--check", "syntax.nuc"], "SyntaxError"),
        (&["absent.nuc"], "ReadError"),
        (
            &["-e", "x = 1; if x > 2: assert(x, 4)", "-e", "x = 3"],
            "AssertionFailure",
        ),
        (
            &["--json", "-e", "item = {a: 1}; item.self = item; item"],
            "RenderError",
        ),
    ] {
        let (report, records) = workspace.explained(arguments, "");
        assert_eq!(records.len(), 1, "{arguments:?}");
        assert_eq!(records[0]["kind"], kind, "{arguments:?}");
        assert!(records[0].get("trace").is_none(), "{arguments:?}");
        assert_eq!(report.lines().count(), 1, "{arguments:?}");
    }
    let (report, records) = workspace.explained(&["-e", "x = 1; x.missing()"], "");
    assert_eq!(records[0]["trace"], Json::Array(Vec::new()));
    assert_eq!(report.lines().count(), 1);

    for arguments in [&["--check", "rooms.nuc"][..], &["-e", "6 * 7"]] {
        let plain = workspace.run(arguments, "");
        let traced = workspace.run(&[&[TRACE], arguments].concat(), "");
        assert!(plain.status.success(), "{plain:?}");
        assert_eq!(traced, plain, "{arguments:?}");
    }
}

#[test]
fn the_line_repl_and_the_run_before_it_show_the_trace() {
    let workspace = Workspace::new("sessions");
    let input = "lab = Room(25)
lab.temp = 35
lab.temp
missing
.load rooms.nuc
.json
lab.temp = 40
";
    let errors = |step: &str, last: &str| {
        format!(
            "too hot (line 1, column 1)
{step}ReferenceError: missing is not defined (line 1, column 1)
too hot (line 5, column 1)
{step}too hot (line 1, column 1)
{last}"
        )
    };
    let warmer = TOO_HOT.replace("35.0", "40.0");
    let plain = workspace.run(&["-i", "--plain", "model.nuc"], input);
    let traced = workspace.run(&["-i", "--plain", TRACE, "model.nuc"], input);
    assert_eq!(text(&plain.stderr), errors("", ""), "{plain:?}");
    assert_eq!(text(&traced.stderr), errors(TOO_HOT, &warmer), "{traced:?}");
    assert_eq!(traced.stdout, plain.stdout);
    assert_eq!(traced.status, plain.status);

    let arguments = [TRACED_JSON, &["-i", "--plain", "rooms.nuc"]].concat();
    let failing = workspace.run(&arguments, "x = 0; if x > 5: throw x\nx = 6\n");
    let (run, session) = text(&failing.stderr).split_once('\n').unwrap();
    let record: Json = serde_json::from_str(run).unwrap();
    assert_eq!(record["trace"].as_array().unwrap().len(), 3);
    assert_eq!(
        session,
        "6 (line 1, column 1)\n  in if(x>5)\n  after x = 6.0\n"
    );
    assert_eq!(text(&failing.stdout), format!("{BANNER}null\n"));
    assert_eq!(failing.status.code(), Some(1));
}

#[test]
fn undo_redo_and_clear_keep_the_option() {
    let workspace = Workspace::new("kept");
    let input = "lab = Room(25)
.undo
lab = Room(31)
.redo
lab.temp = 35
.clear
.load rooms.nuc
";
    let too_hot = |line: u32| format!("too hot (line {line}, column 1)\n");
    let created =
        "  in if($Room.hot)@lab\n  after lab = {\"hot\":true,\"id\":\"lab\",\"temp\":31.0}\n";
    let plain = workspace.run(&["-i", "--plain", "model.nuc"], input);
    let traced = workspace.run(&["-i", "--plain", TRACE, "model.nuc"], input);
    assert_eq!(
        text(&plain.stderr),
        [too_hot(1), too_hot(1), too_hot(5)].concat(),
        "{plain:?}"
    );
    assert_eq!(
        text(&traced.stderr),
        format!(
            "{}{created}{}{TOO_HOT}{}{TOO_HOT}",
            too_hot(1),
            too_hot(1),
            too_hot(5)
        ),
        "{traced:?}"
    );
    assert_eq!(traced.stdout, plain.stdout);
    assert_eq!(traced.status, plain.status);
    let messages = "Undid 'lab = Room(25)'.\nRedid 'lab = Room(25)'.\nState cleared.\n";
    assert!(text(&traced.stdout).ends_with(messages), "{traced:?}");
}

#[test]
fn help_lists_the_option_after_the_step_limit() {
    let workspace = Workspace::new("help");
    for argument in ["--help", "-h"] {
        let help = workspace.run(&[argument], "");
        let lines: Vec<&str> = text(&help.stdout).lines().map(str::trim_start).collect();
        let place = |option: &str| {
            lines
                .iter()
                .position(|line| line.starts_with(option))
                .unwrap()
        };
        let trace = place(TRACE);
        assert_eq!(
            lines[trace],
            "--error-trace    Print the rules and changes that led to an error"
        );
        assert!(place("--max-steps <N>") < trace);
        assert!(trace < place("--now <TIME>"));
    }
}

#[test]
fn the_option_takes_no_value_and_only_its_exact_name() {
    let workspace = Workspace::new("usage");
    let binary = PathBuf::from(env!("CARGO_BIN_EXE_nucleoid"));
    let name = binary.file_name().and_then(|name| name.to_str()).unwrap();
    for (arguments, message, usage) in [
        (
            &[TRACE, TRACE, "rooms.nuc"][..],
            "the argument '--error-trace' cannot be used multiple times",
            "[OPTIONS] [FILE]",
        ),
        (
            &["--error-trace=yes", "rooms.nuc"],
            "unexpected value 'yes' for '--error-trace' found; no more were expected",
            "--error-trace [FILE]",
        ),
        (
            &[TRACE, "--check"],
            "the following required arguments were not provided:\n  <FILE>",
            "--error-trace --check <FILE>",
        ),
    ] {
        assert_output(
            &workspace.run(arguments, ""),
            2,
            "",
            &format!(
                "error: {message}\n\nUsage: {name} {usage}\n\nFor more information, try '--help'.\n"
            ),
        );
    }
    for near in ["--error-traces", "--Error-Trace", "--error_trace"] {
        let output = workspace.run(&[near, "rooms.nuc"], "");
        assert_eq!(output.status.code(), Some(2), "{near}");
        let error = format!("error: unexpected argument '{near}' found\n");
        assert!(text(&output.stderr).starts_with(&error), "{output:?}");
    }
    let own_text = workspace.run(&["-e", TRACE], "");
    assert_eq!(own_text.status.code(), Some(1));
    assert_eq!(own_text, workspace.run(&["--eval=--error-trace"], ""));
    workspace.file(TRACE, "6 * 7");
    assert_output(&workspace.run(&["--", TRACE], ""), 0, "42\n", "");
}

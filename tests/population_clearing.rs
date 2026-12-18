mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::parse;
use nucleoid::{ErrorKind, Runtime};
use serde::Deserialize;

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid clears a population with every property its instances hold",
    "Nucleoid keeps subclass instances when it clears their parent class",
    "Nucleoid fills a cleared population again with later instances",
    "Nucleoid restores a cleared population when the update that clears it fails",
];
const REFERENCE_TITLE: &str =
    "Nucleoid clears every instance of a class with the properties they hold";
const README_TITLE: &str = "Clearing a closed day's orders keeps a till's takings live";
const EXAMPLES_TITLE: &str = "Clearing a finished sprint's tasks keeps its bugs on the board";

const ORDERS: &str = "class Order(total):\n    this.total = total\na = Order(1)\nb = Order(2)\n";

struct Counterpart {
    title: &'static str,
    rewrites: &'static [(&'static str, &'static str)],
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 7] = [
    Counterpart {
        title: SPEC_TITLES[0],
        rewrites: &[("Order.clear()", "for order in Order: Order.remove(order)")],
        before: 233,
        after: 227,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        rewrites: &[
            (
                "Vehicle.clear()",
                "for vehicle in Vehicle: Vehicle.remove(vehicle)",
            ),
            ("Truck.clear()", "for truck in Truck: Truck.remove(truck)"),
        ],
        before: 223,
        after: 211,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        rewrites: &[(
            "Reading.clear()",
            "for reading in Reading: Reading.remove(reading)",
        )],
        before: 227,
        after: 215,
    },
    Counterpart {
        title: SPEC_TITLES[3],
        rewrites: &[
            (
                "failure = \"\"\ntry:",
                "failure = \"\"\nwipe = _ -> [Task.remove(task) for task in Task]\ntry:",
            ),
            ("Task.clear()", "wipe()"),
        ],
        before: 269,
        after: 258,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        rewrites: &[("Alarm.clear()", "for alarm in Alarm: Alarm.remove(alarm)")],
        before: 126,
        after: 120,
    },
    Counterpart {
        title: README_TITLE,
        rewrites: &[("Order.clear()", "for order in Order: Order.remove(order)")],
        before: 125,
        after: 119,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        rewrites: &[("Task.clear()", "for task in Task: Task.remove(task)")],
        before: 176,
        after: 170,
    },
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn documents() -> [(&'static str, Vec<common::Case>); 4] {
    [
        ("spec", common::cases(include_str!("../nucleoid.spec.md"))),
        ("reference", common::cases(include_str!("reference.md"))),
        (
            "readme",
            common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        ),
        (
            "examples",
            common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
        ),
    ]
}

fn own_titles() -> impl Iterator<Item = &'static str> {
    SPEC_TITLES
        .into_iter()
        .chain([REFERENCE_TITLE, README_TITLE, EXAMPLES_TITLE])
}

fn interpolations(raw: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = raw;
    while let Some((_, after)) = rest.split_once("${") {
        let mut depth = 0_usize;
        let mut end = after.len();
        for (index, character) in after.char_indices() {
            match character {
                '{' => depth += 1,
                '}' if depth == 0 => {
                    end = index;
                    break;
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        found.push(&after[..end]);
        rest = after.get(end + 1..).unwrap_or_default();
    }
    found
}

fn tokens(source: &str) -> Vec<Token> {
    let mut found = Vec::new();
    for spanned in tokenize(source).unwrap_or_else(|error| panic!("{source}: {error}")) {
        if let Token::Template(raw) = &spanned.token {
            for interpolation in interpolations(raw) {
                found.extend(tokens(interpolation));
            }
        }
        found.push(spanned.token);
    }
    found
}

fn calls_member(source: &str, names: &[&str]) -> bool {
    tokens(source).windows(3).any(|window| {
        matches!(
            window,
            [Token::Dot, Token::Identifier(name), Token::LeftParen] if names.contains(&name.as_str())
        )
    })
}

fn calls_clear(source: &str) -> bool {
    calls_member(source, &["clear"])
}

fn writes_distances(source: &str) -> bool {
    tokens(source)
        .windows(2)
        .any(|pair| matches!(pair, [Token::Pipe, Token::Identifier(name)] if name == "distances"))
}

fn lexer_tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn spelled(case: &common::Case, counterpart: &Counterpart) -> String {
    let mut source = case.source.clone();
    for (written, spelling) in counterpart.rewrites {
        assert!(source.contains(written), "{}: {written}", counterpart.title);
        source = source.replace(written, spelling);
    }
    source
}

fn result(source: &str) -> String {
    let mut runtime = Runtime::new();
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    assert!(runtime.take_assertions().is_empty(), "{source}");
    runtime.serialize_json(&value).unwrap()
}

fn failure(source: &str) -> String {
    Runtime::new()
        .run(source)
        .expect_err("the program raises an error")
        .to_string()
}

fn looped(program: &str, class: &str) -> String {
    let call = format!("{class}.clear()");
    assert!(program.contains(&call), "{program}");
    let accepted = program.replace(&call, &format!("for item in {class}: {class}.remove(item)"));
    assert!(!calls_clear(&accepted), "{accepted}");
    accepted
}

#[test]
fn only_the_new_cases_call_clear_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut clearing = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(calls_clear(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        clearing += 1;
        let count = common::assertions::protected_assertions(&parse(&case.source).unwrap()).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        let mut runtime = Runtime::new();
        common::check_with_count(&mut runtime, case, count)
            .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
        assert_eq!(runtime.assertions_run(), count, "{}", case.title);
        assertions += count;
    }
    for title in own_titles() {
        let matching = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .filter(|case| case.title == title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    assert_eq!(clearing, 7);
    assert_eq!(assertions, 22);
    assert_eq!(cases, 1671);
}

#[test]
fn every_new_case_gives_what_its_counterpart_gives() {
    let documents = documents();
    for counterpart in &COUNTERPARTS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == counterpart.title)
            .unwrap_or_else(|| panic!("{} is in its document", counterpart.title));
        let accepted = spelled(case, counterpart);
        assert!(!calls_clear(&accepted), "{}", counterpart.title);
        assert_eq!(
            lexer_tokens(&case.source),
            counterpart.after,
            "{}",
            counterpart.title
        );
        assert_eq!(
            lexer_tokens(&accepted),
            counterpart.before,
            "{}",
            counterpart.title
        );
        let assertions = common::assertions::protected_assertions(&parse(&case.source).unwrap());
        let accepted_assertions =
            common::assertions::protected_assertions(&parse(&accepted).unwrap());
        assert_eq!(assertions, accepted_assertions, "{}", counterpart.title);
        let mut outputs = Vec::new();
        for source in [&case.source, &accepted] {
            let mut runtime = Runtime::new();
            let value = common::check_with_count(
                &mut runtime,
                &common::Case {
                    title: case.title.clone(),
                    source: source.clone(),
                    expected: case.expected.clone(),
                },
                assertions.len(),
            )
            .unwrap_or_else(|reason| panic!("{}: {reason}", counterpart.title));
            assert_eq!(
                runtime.assertions_run(),
                assertions.len(),
                "{}",
                counterpart.title
            );
            outputs.push(runtime.serialize_json(&value).unwrap());
        }
        assert_eq!(outputs[0], outputs[1], "{}", counterpart.title);
    }
}

#[test]
fn the_audit_finds_every_clear_call_and_nothing_else() {
    for source in [
        "Order.clear()",
        "R.clear()",
        "Order.clear (1)",
        "x = Order.clear(a, b)",
        "xs.clear()",
        "f(Order.clear())",
        "`${Order.clear()} gone`",
        "if a.x:\n    Order.clear()",
        "x.c.clear()",
    ] {
        assert!(calls_clear(source), "{source}");
    }
    for source in [
        "Order.clear",
        "f = Order.clear",
        "clear()",
        "clear = 4",
        "def clear(x) => x + 1",
        "o = {clear: 1}",
        "\"Order.clear()\"",
        "# Order.clear()\nx = 1",
        "Order.clearAll()",
        "Order.Clear()",
        "Order[\"clear\"]()",
        "Order.remove(a)",
    ] {
        assert!(!calls_clear(source), "{source}");
    }
}

#[test]
fn the_new_cases_stand_together_after_nuc_164_and_before_nuc_157() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own) in [
        (&spec, &SPEC_TITLES[..]),
        (&reference, &[REFERENCE_TITLE][..]),
        (&readme, &[README_TITLE][..]),
        (&examples, &[EXAMPLES_TITLE][..]),
    ] {
        let first = cases
            .iter()
            .position(|case| case.title == own[0])
            .unwrap_or_else(|| panic!("{} is in its document", own[0]));
        for (offset, title) in own.iter().enumerate() {
            assert_eq!(
                cases.get(first + offset).map(|case| case.title.as_str()),
                Some(*title),
                "{title} stands with the other new cases"
            );
        }
        let distances = cases
            .iter()
            .rposition(|case| writes_distances(&case.source))
            .expect("the cases of NUC 164 stand in every document");
        let padding = cases
            .iter()
            .position(|case| calls_member(&case.source, &["rjust", "ljust", "PadLeft", "PadRight"]))
            .expect("the cases of NUC 157 stand in every document");
        let removal = cases
            .iter()
            .rposition(|case| calls_member(&case.source, &["remove"]))
            .expect("the cases of NUC 162 stand in every document");
        assert!(removal < distances, "{}", own[0]);
        assert!(distances < first, "{}", own[0]);
        assert!(first + own.len() <= padding, "{}", own[0]);
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Population clearing\n\n```\n")
        .expect("the language reference documents Name.clear");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[\"yard\"]"));
    for line in [
        "[NUC 167](nuc-0167.md)",
        "Name.clear()                           remove every instance of the population, each as Name.remove does (NUC 167)",
        "[clearing contract](../nucleoid.spec.md#population-clearing)",
        "see [Population clearing](#population-clearing)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    assert!(include_str!("../FEATURES.md").contains("[NUC 167](docs/nuc-0167.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 167](nuc-0167.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Population clearing\n")
        .expect("the specification states Name.clear");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/population_clearing.rs`"));
    assert!(contract.contains("[NUC 167](docs/nuc-0167.md)"));
}

#[test]
fn clear_removes_the_own_population_in_population_order() {
    let two = format!(
        "{ORDERS}log = []\nif Order.length == 1:\n    log.push(Order[0].id)\nOrder.clear()\n[log, Order.length]"
    );
    assert_eq!(result(&two), "[[\"b\"],0.0]");
    assert_eq!(result(&two), result(&looped(&two, "Order")));
    assert_ne!(
        result(&two),
        result(&two.replace(
            "Order.clear()",
            "for item in Order.reversed(): Order.remove(item)"
        ))
    );
    let three = "class Order(total):\n    this.total = total\na = Order(1)\nb = Order(2)\nc = Order(3)\nlog = []\nif Order.length < 3:\n    log.push(Order.map(o -> o.id))\nOrder.clear()\n[log, Order.length]";
    assert_eq!(result(three), "[[[\"b\",\"c\"],[\"c\"],[]],0.0]");
    assert_eq!(result(three), result(&looped(three, "Order")));
}

#[test]
fn each_instance_leaves_as_remove_removes_it() {
    let tags = "class Tag(name):\n    this.name = name\n$Tag.label = $Tag.name + \"!\"\na = Tag(\"a\")\nb = Tag(\"b\")\nlog = []\nif a.label == null:\n    log.push(a.name)\nTag.clear()\n[log, Tag.length]";
    assert_eq!(result(tags), "[[\"a\",null,null],0.0]");
    assert_eq!(
        result(tags),
        result(&tags.replace("Tag.clear()", "Tag.remove(a)\nTag.remove(b)"))
    );
    assert_ne!(
        result(tags),
        result(&tags.replace(
            "Tag.clear()",
            "delete a.name\ndelete a.label\ndelete a\ndelete b.name\ndelete b.label\ndelete b"
        ))
    );
    for (program, expected) in [
        (
            "class Engine(power):\n    this.power = power\nclass Car(plate):\n    this.plate = plate\nc = Car(\"C1\")\nc.engine = Engine(90)\nCar.clear()\n[Car.length, Engine.length, Engine.map(e -> e.power)]",
            "[0.0,1.0,[90.0]]",
        ),
        (
            "class Point(x, y):\n    this.x = x\n    this.y = y\np = Point(1, 2)\nq = Point(3, 4)\np.z = 5\nPoint.clear()\nPoint(6, 7)\nPoint.map(t -> [t.x, t.y, t.z])",
            "[[6.0,7.0,null]]",
        ),
        (
            "class Empty\ne = Empty()\nf = Empty()\nEmpty.clear()\n[Empty.length, Empty[\"e\"]]",
            "[0.0,null]",
        ),
    ] {
        assert_eq!(result(program), expected, "{program}");
        let class = program
            .lines()
            .find_map(|line| line.strip_suffix(".clear()"))
            .unwrap();
        assert_eq!(
            result(program),
            result(&looped(program, class)),
            "{program}"
        );
    }
    assert_eq!(
        failure(&format!("{ORDERS}Order.clear()\na")),
        "ReferenceError: a is not defined (line 6, column 1)"
    );
    for (tail, expected) in [
        ("r = a\nOrder.clear()\n[Order.length, r]", "[0.0,null]"),
        ("xs = [a]\nOrder.clear()\nxs", "[null]"),
        (
            "held = []\nheld.push(a)\nOrder.clear()\n[held.length, held[0].total, held[0] in Order]",
            "[1.0,null,false]",
        ),
        (
            "Order.clear()\na = Order(5)\n[Order.length, a.total]",
            "[1.0,5.0]",
        ),
    ] {
        let program = format!("{ORDERS}{tail}");
        assert_eq!(result(&program), expected, "{tail}");
        assert_eq!(
            result(&program),
            result(&looped(&program, "Order")),
            "{tail}"
        );
    }
}

#[test]
fn instances_already_removed_are_skipped_and_new_ones_stay() {
    let skipped = format!(
        "{ORDERS}if a.total == null:\n    if Order.length == 2:\n        Order.remove(b)\nOrder.clear()\nOrder.length"
    );
    assert_eq!(result(&skipped), "0.0");
    assert_eq!(
        failure(&looped(&skipped, "Order")),
        "TypeError: remove expects an instance of Order (line 8, column 1)"
    );
    let rebound = format!(
        "{ORDERS}if a.total == null:\n    if Order.length == 2:\n        Order.remove(b)\n        b = \"kept\"\nOrder.clear()\n[Order.length, b]"
    );
    assert_eq!(result(&rebound), "[0.0,\"kept\"]");
    let recreated = format!(
        "{ORDERS}if a.total == null:\n    if Order.length == 2:\n        Order.remove(b)\n        b = Order(5)\nOrder.clear()\n[Order.length, Order.map(o -> o.total), b.total]"
    );
    assert_eq!(result(&recreated), "[1.0,[5.0],5.0]");
    let restocked = format!(
        "{ORDERS}if Order.length == 0:\n    Order(9)\nOrder.clear()\nOrder.map(o -> o.total)"
    );
    assert_eq!(result(&restocked), "[9.0]");
    assert_eq!(result(&restocked), result(&looped(&restocked, "Order")));
    assert_eq!(
        result(
            "class Order(total):\n    this.total = total\nopen = Order.length\nOrder.clear()\nOrder.clear()\n[open, Order.length]"
        ),
        "[0.0,0.0]"
    );
}

#[test]
fn arguments_are_evaluated_once_in_order_and_their_errors_come_first() {
    assert_eq!(
        result(&format!(
            "{ORDERS}log = []\ndef note(x) => log.push(x)\nOrder.clear(note(\"first\"), note(\"second\"))\n[log, Order.length]"
        )),
        "[[\"first\",\"second\"],0.0]"
    );
    assert_eq!(
        failure(&format!("{ORDERS}Order.clear(missing)")),
        "ReferenceError: missing is not defined (line 5, column 1)"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}failure = \"\"\ntry:\n    Order.clear(a, log.push(1))\ncatch error:\n    failure = error\n[failure, Order.length, a.total]"
        )),
        "[\"ReferenceError: log is not defined\",2.0,1.0]"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}log = []\nfailure = \"\"\ntry:\n    Missing.clear(log.push(1))\ncatch error:\n    failure = error\n[failure, log]"
        )),
        "[\"ReferenceError: Missing is not defined\",[]]"
    );
    for receiver in [
        "Missing", "Object", "List", "Boolean", "Class", "Function", "JSON", "RegExp",
    ] {
        assert_eq!(
            failure(&format!("{ORDERS}{receiver}.clear(missing)")),
            format!("ReferenceError: {receiver} is not defined (line 5, column 1)"),
            "{receiver}"
        );
    }
    assert_eq!(
        result(&format!("{ORDERS}Order.clear(Order(9))\nOrder.length")),
        "0.0"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}[Order.clear(), typeof Order.clear(), Order.length]"
        )),
        "[null,\"undefined\",0.0]"
    );
    assert_eq!(
        result(&format!("{ORDERS}x = Order.clear()\n[x, Order.length]")),
        "[null,0.0]"
    );
    assert_eq!(
        result(&format!("{ORDERS}Order.clear(1, 2)\nOrder.length")),
        "0.0"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}xs = [1, 2, 3]\ny = xs.pop(9)\n[[1, 2, 3].reverse(9), y, xs, \"ab\".toUpperCase(1), \"  a \".trim(5)]"
        )),
        "[[3.0,2.0,1.0],3.0,[1.0,2.0],\"AB\",\"a\"]"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}Order.remove(a, b)\nOrder.map(o -> o.total)"
        )),
        "[2.0]"
    );
}

#[test]
fn subclass_instances_stay_and_their_ancestors_rules_keep_governing_them() {
    let fleet = "class Vehicle(plate, axles):\n    this.plate = plate\n    this.axles = axles\n$Vehicle.toll = $Vehicle.axles * 2\nclass Truck extends Vehicle\nclass Van extends Truck\ncar = Vehicle(\"C\", 2)\nrig = Truck(\"R\", 5)\nvan = Van(\"V\", 3)\n";
    for (class, tail, expected) in [
        (
            "Vehicle",
            "[Vehicle.length, Truck.length, Van.length, rig.toll, van.toll]",
            "[0.0,1.0,1.0,10.0,6.0]",
        ),
        (
            "Truck",
            "[Vehicle.length, Truck.length, Van.length, car.toll, van.toll]",
            "[1.0,0.0,1.0,4.0,6.0]",
        ),
        (
            "Van",
            "[Vehicle.length, Truck.length, Van.length, car.toll, rig.toll]",
            "[1.0,1.0,0.0,4.0,10.0]",
        ),
    ] {
        let program = format!("{fleet}{class}.clear()\n{tail}");
        assert_eq!(result(&program), expected, "{class}");
        assert_eq!(
            result(&program),
            result(&looped(&program, class)),
            "{class}"
        );
    }
    assert_eq!(
        result(&format!(
            "{fleet}Vehicle.clear()\nrig.axles = 6\n[rig.toll, Vehicle.length]"
        )),
        "[12.0,0.0]"
    );
}

#[test]
fn receivers_are_those_of_every_population_query() {
    for (tail, expected) in [
        (
            "R = Order\nR.clear()\n[Order.length, R.length]",
            "[0.0,0.0]",
        ),
        ("x = {c: Order}\nx.c.clear()\nOrder.length", "0.0"),
        ("Order.clear = () -> 1\nOrder.clear()\nOrder.length", "0.0"),
    ] {
        assert_eq!(result(&format!("{ORDERS}{tail}")), expected, "{tail}");
    }
    for (tail, expected) in [
        (
            "Order = [1, 2]\nOrder.clear()",
            "TypeError: Order.clear is not a function (line 6, column 1)",
        ),
        (
            "def f(Order) => Order.clear()\nf([1])",
            "TypeError: Order.clear is not a function (line 6, column 1)",
        ),
        (
            "Order.list().clear()",
            "TypeError: Order.list().clear is not a function (line 5, column 1)",
        ),
        (
            "Order.clearAll()",
            "TypeError: Order.clearAll is not a function (line 5, column 1)",
        ),
        (
            "Order.Clear()",
            "TypeError: Order.Clear is not a function (line 5, column 1)",
        ),
        (
            "Math.clear()",
            "TypeError: Math.clear is not a function (line 5, column 1)",
        ),
        (
            "String.clear(\"a\")",
            "TypeError: String.clear is not a function (line 5, column 1)",
        ),
        (
            "Number.clear()",
            "TypeError: Number.clear is not a function (line 5, column 1)",
        ),
        (
            "Date.clear()",
            "TypeError: Date.clear is not a function (line 5, column 1)",
        ),
        (
            "Rover.clear()",
            "ReferenceError: Rover is not defined (line 5, column 1)",
        ),
    ] {
        assert_eq!(failure(&format!("{ORDERS}{tail}")), expected, "{tail}");
    }
    let error = Runtime::new()
        .run(&format!("{ORDERS}xs = [1]\nxs.clear()"))
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "xs.clear is not a function");
}

#[test]
fn dependents_follow_the_clearing() {
    let program = "class Order(item, qty, price):\n    this.item = item\n    this.qty = qty\n    this.price = price\n$Order.total = $Order.qty * $Order.price\ntea = Order(\"tea\", 2, 4)\njam = Order(\"jam\", 1, 6)\npending = Order.length\nitems = Order.map(o -> o.item)\nlarge = Order.filter(o -> o.total > 5).map(o -> o.item)\nfirst = tea.total\nfrozen = items.value\nOrder.clear()\nrye = Order(\"rye\", 3, 5)\nrye.qty = 4\n[pending, items, large, first, frozen, rye.total]";
    assert_eq!(
        result(program),
        "[1.0,[\"rye\"],[\"rye\"],null,[\"tea\",\"jam\"],20.0]"
    );
    assert_eq!(result(program), result(&looped(program, "Order")));
    let explained = format!("{ORDERS}count = Order.length\nOrder.clear()\nwhy count");
    assert_eq!(result(&explained), result(&looped(&explained, "Order")));
    assert_eq!(
        result(&format!(
            "{ORDERS}count = Order.length\nOrder.clear()\n(why count)[0].holds"
        )),
        "0.0"
    );
}

#[test]
fn failed_clearings_restore_everything() {
    for (tail, expected) in [
        (
            "ratio = Order.length > 1 ? 1 : missing\nfailure = \"\"\ntry:\n    Order.clear()\ncatch error:\n    failure = error\n[failure, Order.length, a.total, ratio]",
            "[\"ReferenceError: missing is not defined\",2.0,1.0,1.0]",
        ),
        (
            "totals = Order.map(o -> o.total)\ntry:\n    Order.clear()\n    throw \"UNDO\"\ncatch error:\n    pass\n[totals, Order.length, a.total]",
            "[[1.0,2.0],2.0,1.0]",
        ),
        (
            "failure = \"\"\ntry:\n    Order.clear()\n    reveiw.hours = 1\ncatch error:\n    failure = error\n[failure, Order.map(o -> o.total), a.total, b.total]",
            "[\"ReferenceError: reveiw is not defined\",[1.0,2.0],1.0,2.0]",
        ),
        (
            "seen = suppose:\n    Order.clear()\n    Order.length\n[seen, Order.length, a.total]",
            "[0.0,2.0,1.0]",
        ),
    ] {
        let program = format!("{ORDERS}{tail}");
        assert_eq!(result(&program), expected, "{tail}");
        assert_eq!(
            result(&program),
            result(&looped(&program, "Order")),
            "{tail}"
        );
    }
    let readded = "class Robot(name, x):\n    this.name = name\n    this.x = x\na = Robot(\"a\", 1)\nb = Robot(\"b\", 2)\nif a.x == null:\n    a.status = \"gone\"\nfailure = \"\"\ntry:\n    Robot.clear()\ncatch error:\n    failure = error\n[failure, Robot.length, a.name, a.x, a.status, b.name]";
    assert_eq!(
        result(readded),
        "[\"TypeError: Cannot delete object 'a'\",2.0,\"a\",1.0,null,\"b\"]"
    );
    assert_eq!(result(readded), result(&looped(readded, "Robot")));
}

#[test]
fn clearings_run_once_where_statements_run_and_stand_where_declarations_stand() {
    for (tail, expected) in [
        ("def close() => Order.clear()\nclose()\nOrder.length", "0.0"),
        (
            "class Shop:\n    def close() => Order.clear()\nShop().close()\nOrder.length",
            "0.0",
        ),
        ("close = () -> Order.clear()\nclose()\nOrder.length", "0.0"),
        ("[1, 2].map(x -> Order.clear())\nOrder.length", "0.0"),
        (
            "for o in Order:\n    if o.total == 2:\n        Order.clear()\nOrder.length",
            "0.0",
        ),
        (
            "Order(3)\nif Order.length > 3:\n    Order.clear()\nd = Order(4)\ne = Order(5)\nOrder.map(o -> o.total)",
            "[5.0]",
        ),
        ("`left ${Order.clear()}`", "\"left undefined\""),
        (
            "gone = Order.clear()\nc = Order(3)\nd = Order(4)\n[gone, Order.length, typeof c]",
            "[null,0.0,\"Object\"]",
        ),
        (
            "class Tag(name):\n    this.name = name\nt = Tag(\"t\")\n$Tag.gone = Order.clear()\nOrder(3)\n[Order.length, Tag.length, t.gone]",
            "[0.0,1.0,null]",
        ),
        (
            "class Tag(name):\n    this.name = name\nt = Tag(\"t\")\nmarks = Tag.map(tag -> Order.clear())\nOrder(3)\n[marks, Order.length]",
            "[[null],0.0]",
        ),
        (
            "gone = Order.clear()\ngone = 1\nOrder(3)\nOrder.length",
            "1.0",
        ),
    ] {
        assert_eq!(result(&format!("{ORDERS}{tail}")), expected, "{tail}");
    }
    let declared = format!("{ORDERS}gone = Order.clear()\nc = Order(3)\n[Order.length, typeof c]");
    assert_eq!(
        result(&declared),
        result(&declared.replace("Order.clear()", "Order.map(o -> Order.remove(o))"))
    );
}

#[test]
fn a_program_that_caught_the_former_error_now_receives_the_clearing() {
    assert_eq!(
        result(&format!(
            "{ORDERS}r = 1\ntry:\n    r = Order.clear()\ncatch e:\n    r = e\n[r, Order.length]"
        )),
        "[null,0.0]"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}failure = \"\"\ntry:\n    Order.clear()\ncatch error:\n    failure = error\n[failure, Order.length]"
        )),
        "[\"\",0.0]"
    );
}

#[test]
fn the_kept_readings_keep_their_accepted_results() {
    for (tail, expected) in [
        ("Order.clear", "null"),
        ("f = Order.clear\n[f, Order.length]", "[null,2.0]"),
        ("Order[\"clear\"]()", "null"),
        ("typeof Order.clear", "\"undefined\""),
        ("a.clear()\nOrder.length", "2.0"),
        ("a.clear = x -> x + 1\na.clear(1)", "2.0"),
        ("o = {clear: x -> x * 2}\no.clear(3)", "6.0"),
        ("o = {clear: 1}\no.clear", "1.0"),
        ("def clear(x) => x + 1\nclear(1)", "2.0"),
        ("clear = 4\nclear + 1", "5.0"),
        ("o = Object()\no.clear()", "null"),
        ("x = delete Order\n[x, Order.length]", "[false,2.0]"),
        ("Order.remove(a)\nOrder.map(o -> o.total)", "[2.0]"),
    ] {
        assert_eq!(result(&format!("{ORDERS}{tail}")), expected, "{tail}");
    }
    assert_eq!(
        result("class Box:\n    def clear() => 7\nk = Box()\nk.clear()"),
        "7.0"
    );
    for (tail, expected) in [
        (
            "xs = [1, 2]\nxs.clear()",
            "TypeError: xs.clear is not a function (line 6, column 1)",
        ),
        (
            "\"ab\".clear()",
            "TypeError: ab.clear is not a function (line 5, column 1)",
        ),
        (
            "n = 4\nn.clear()",
            "TypeError: number.clear is not a function (line 6, column 1)",
        ),
        (
            "d = Date(1)\nd.clear()",
            "TypeError: Date.clear is not a function (line 6, column 1)",
        ),
        (
            "clear Order",
            "ReferenceError: clear is not defined (line 5, column 1)",
        ),
        (
            "clear of Order",
            "SyntaxError: Unexpected keyword 'of' (line 5, column 10)",
        ),
    ] {
        assert_eq!(failure(&format!("{ORDERS}{tail}")), expected, "{tail}");
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.167.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-167-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(calls_clear(&record.code), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        let count = common::assertions::protected_assertions(&parse(&record.code).unwrap()).len();
        let mut runtime = Runtime::new();
        common::check_with_count(
            &mut runtime,
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        )
        .unwrap_or_else(|reason| panic!("{}: {reason}", record.id));
        assert_eq!(runtime.assertions_run(), count, "{}", record.id);
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "nucleoid-population-clearing-{label}-{}.nuc",
            std::process::id()
        ));
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        Self(path)
    }

    fn run(&self, source: &str, options: &[&str]) -> Output {
        std::fs::write(&self.0, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .args(options)
            .arg(&self.0)
            .output()
            .unwrap()
    }
}

impl Drop for SourceFile {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).unwrap();
    }
}

fn repl(source: &str, options: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .args(options)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn files_graphs_and_repl_sessions_run_clear() {
    let program = "class Robot(name, battery):\n    this.name = name\n    this.battery = battery\n$Robot.low = $Robot.battery < 20\na = Robot(\"a\", 80)\nb = Robot(\"b\", 10)\ncharging = Robot.filter(r -> r.low).map(r -> r.name)\ncount = Robot.length\nRobot.clear()\nRobot(\"c\", 5)\n[charging, count, Robot.map(r -> r.name)]";
    let spelled = looped(program, "Robot");
    let file = SourceFile::new("file");
    for options in [
        &[][..],
        &["--json"][..],
        &["--graph"][..],
        &["--json", "--graph"][..],
    ] {
        let written = file.run(program, options);
        let accepted = file.run(&spelled, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(written.stderr.is_empty(), "{options:?} {written:?}");
        assert_eq!(written.stdout, accepted.stdout, "{options:?}");
    }
    assert_eq!(
        String::from_utf8(file.run(program, &["--json"]).stdout).unwrap(),
        "[[\"c\"],1.0,[\"c\"]]\n"
    );
    let graph = String::from_utf8(file.run(program, &["--graph"]).stdout).unwrap();
    assert!(graph.contains("  b [pending]\n"), "{graph}");
    assert!(graph.contains("  b.low [pending]\n"), "{graph}");
    let failed = file.run(&format!("{ORDERS}Order.clear(missing)\n"), &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "ReferenceError: missing is not defined (line 5, column 1)\n"
    );
    let session = "class Order(total):\n    this.total = total\n\na = Order(1)\nb = Order(2)\ntotals = Order.map(o -> o.total)\nOrder.clear()\ntotals\nOrder.length\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "null\n[]\n0.0\n"
            } else {
                "undefined\n\n0\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
        }
    }
    let failing = repl(
        "class Order(total):\n    this.total = total\n\na = Order(1)\nMissing.clear()\nOrder.length\n.exit\n",
        &["--plain"],
    );
    assert!(failing.status.success(), "{failing:?}");
    assert_eq!(
        String::from_utf8(failing.stderr).unwrap(),
        "ReferenceError: Missing is not defined (line 1, column 1)\n"
    );
    let stdout = String::from_utf8(failing.stdout).unwrap();
    assert!(stdout.contains("1\n"), "{stdout}");
}

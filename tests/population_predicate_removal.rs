mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::parse;
use nucleoid::{ErrorKind, Runtime};
use serde::Deserialize;

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid removes the instances that meet a condition with every property they hold",
    "Nucleoid keeps subclass instances when it removes the instances of their parent class that meet a condition",
    "Nucleoid tests every instance before it removes those that meet a condition",
    "Nucleoid restores the instances that meet a condition when the update that removes them fails",
];
const REFERENCE_TITLE: &str =
    "Nucleoid removes the instances of a class that meet a condition with the properties they hold";
const README_TITLE: &str = "Removing cancelled bookings keeps a hotel's free rooms live";
const EXAMPLES_TITLE: &str = "Discarding expired batches keeps a pantry's stock live";

const ORDERS: &str =
    "class Order(total):\n    this.total = total\na = Order(1)\nb = Order(2)\nc = Order(3)\n";
const MEAN: &str = "class Order(total):\n    this.total = total\nOrder(5)\nOrder(1)\nOrder(6)\nOrder(10)\nmean = Order.average(o -> o.total)\n";

struct Counterpart {
    title: &'static str,
    rewrites: &'static [(&'static str, &'static str)],
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 7] = [
    Counterpart {
        title: SPEC_TITLES[0],
        rewrites: &[
            (
                "Order.removeWhere(order -> order.paid)",
                "drop = _ -> [Order.remove(order) for order in Order if order.paid]\ndrop()",
            ),
            ("Order.removeWhere(order -> order.paid)", "drop()"),
        ],
        before: 290,
        after: 283,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        rewrites: &[
            (
                "Vehicle.removeWhere(vehicle -> vehicle.axles > 2)",
                "for vehicle in Vehicle: vehicle.axles > 2 && Vehicle.remove(vehicle)",
            ),
            (
                "Truck.removeWhere(truck -> truck.axles > 4)",
                "for truck in Truck: truck.axles > 4 && Truck.remove(truck)",
            ),
        ],
        before: 264,
        after: 254,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        rewrites: &[
            (
                "Player.removeWhere(player -> player.score < mean)",
                "drop = _ -> [Player.remove(player) for player in Player if player.score < mean]\ndrop()",
            ),
            (
                "Player.removeWhere(player -> player.score < mean)",
                "drop()",
            ),
        ],
        before: 192,
        after: 187,
    },
    Counterpart {
        title: SPEC_TITLES[3],
        rewrites: &[
            (
                "failure = \"\"\ntry:\n    Task.removeWhere(task -> task.done)",
                "failure = \"\"\ndrop = _ -> [Task.remove(task) for task in Task if task.done]\ntry:\n    drop()",
            ),
            (
                "Task.removeWhere(task -> task.hours > 2)",
                "for task in Task: task.hours > 2 && Task.remove(task)",
            ),
            ("Task.removeWhere(task -> task.done)", "drop()"),
            ("Task.removeWhere(task -> task.done)", "drop()"),
        ],
        before: 340,
        after: 335,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        rewrites: &[(
            "Session.removeWhere(session -> session.stale)",
            "for session in Session: session.stale && Session.remove(session)",
        )],
        before: 137,
        after: 132,
    },
    Counterpart {
        title: README_TITLE,
        rewrites: &[(
            "Booking.removeWhere(booking -> booking.cancelled)",
            "for booking in Booking: booking.cancelled && Booking.remove(booking)",
        )],
        before: 158,
        after: 153,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        rewrites: &[(
            "Batch.removeWhere(batch -> batch.expired)",
            "for batch in Batch: batch.expired && Batch.remove(batch)",
        )],
        before: 182,
        after: 177,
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

fn calls_remove_where(source: &str) -> bool {
    calls_member(source, &["removeWhere"])
}

fn writes_entries(source: &str) -> bool {
    tokens(source)
        .windows(2)
        .any(|pair| matches!(pair, [Token::Pipe, Token::Identifier(name)] if name == "entries"))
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
        source = source.replacen(written, spelling, 1);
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

fn looped(program: &str) -> String {
    let mut lines = Vec::new();
    let mut rewritten = 0;
    for line in program.lines() {
        match line.split_once(".removeWhere(") {
            Some((head, rest)) => {
                let receiver = head.trim_start();
                let indent = &head[..head.len() - receiver.len()];
                let predicate = rest.strip_suffix(')').unwrap_or_else(|| panic!("{line}"));
                lines.push(format!(
                    "{indent}for item in {receiver}.filter({predicate}): {receiver}.remove(item)"
                ));
                rewritten += 1;
            }
            None => lines.push(line.to_string()),
        }
    }
    assert!(rewritten > 0, "{program}");
    let accepted = lines.join("\n");
    assert!(!calls_remove_where(&accepted), "{accepted}");
    accepted
}

#[test]
fn only_the_new_cases_call_remove_where_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut removing = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(calls_remove_where(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        removing += 1;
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
    assert_eq!(removing, 7);
    assert_eq!(assertions, 21);
    assert_eq!(cases, 1801);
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
        assert!(!calls_remove_where(&accepted), "{}", counterpart.title);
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
fn the_audit_finds_every_remove_where_call_and_nothing_else() {
    for source in [
        "Order.removeWhere(o -> true)",
        "R.removeWhere(f)",
        "Order.removeWhere (f)",
        "x = Order.removeWhere(f, g)",
        "xs.removeWhere(f)",
        "f(Order.removeWhere(g))",
        "`${Order.removeWhere(f)} gone`",
        "if a.x:\n    Order.removeWhere(f)",
        "x.c.removeWhere(f)",
    ] {
        assert!(calls_remove_where(source), "{source}");
    }
    for source in [
        "Order.removeWhere",
        "f = Order.removeWhere",
        "removeWhere(f)",
        "removeWhere = 4",
        "def removeWhere(x) => x + 1",
        "o = {removeWhere: 1}",
        "\"Order.removeWhere(f)\"",
        "# Order.removeWhere(f)\nx = 1",
        "Order.RemoveWhere(f)",
        "Order.removeAll(f)",
        "Order[\"removeWhere\"](f)",
        "Order.remove(a)",
        "Order.filter(f)",
    ] {
        assert!(!calls_remove_where(source), "{source}");
    }
}

#[test]
fn the_new_cases_stand_together_after_nuc_169_and_before_nuc_157() {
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
        let entries = cases
            .iter()
            .rposition(|case| writes_entries(&case.source))
            .expect("the cases of NUC 169 stand in every document");
        let padding = cases
            .iter()
            .position(|case| calls_member(&case.source, &["rjust", "ljust", "PadLeft", "PadRight"]))
            .expect("the cases of NUC 157 stand in every document");
        assert!(entries < first, "{}", own[0]);
        assert!(first + own.len() <= padding, "{}", own[0]);
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Predicate population removal\n\n```\n")
        .expect("the language reference documents Name.removeWhere");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[\"bo\",\"di\"]"));
    for line in [
        "[NUC 172](nuc-0172.md)",
        "Name.removeWhere(predicate)            remove every instance the predicate holds for, each as Name.remove does (NUC 172)",
        "[predicate removal contract](../nucleoid.spec.md#predicate-population-removal)",
        "see [Predicate population removal](#predicate-population-removal)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    assert!(include_str!("../FEATURES.md").contains("[NUC 172](docs/nuc-0172.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 172](nuc-0172.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Predicate population removal\n")
        .expect("the specification states Name.removeWhere");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/population_predicate_removal.rs`"));
    assert!(contract.contains("[NUC 172](docs/nuc-0172.md)"));
}

#[test]
fn every_instance_is_tested_before_any_is_removed() {
    let mean =
        format!("{MEAN}Order.removeWhere(o -> o.total < mean)\n[Order.map(o -> o.total), mean]");
    assert_eq!(result(&mean), "[[6.0,10.0],8.0]");
    assert_eq!(result(&mean), result(&looped(&mean)));
    assert_eq!(
        result(&mean.replace(
            "Order.removeWhere(o -> o.total < mean)",
            "for o in Order: if o.total < mean: Order.remove(o)"
        )),
        "[[10.0],10.0]"
    );
    let length = format!(
        "{ORDERS}Order.removeWhere(o -> Order.length == 3 ? o.total > 1 : missing)\nOrder.map(o -> o.total)"
    );
    assert_eq!(result(&length), "[1.0]");
    assert_eq!(
        failure(&format!(
            "{ORDERS}for o in Order: if Order.length == 3 ? o.total > 1 : missing: Order.remove(o)"
        )),
        "ReferenceError: missing is not defined (line 6, column 1)"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}log = []\nOrder.removeWhere(o -> log.push(o.total) > 1)\n[log, Order.map(o -> o.total)]"
        )),
        "[[1.0,2.0,3.0],[1.0]]"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}picked = Order.filter(o -> o.total != 2).map(o -> o.total).value\nOrder.removeWhere(o -> o.total != 2)\n[picked, Order.map(o -> o.total)]"
        )),
        "[[1.0,3.0],[2.0]]"
    );
}

#[test]
fn instances_leave_in_population_order_each_as_remove_removes_it() {
    let ordered = format!(
        "{ORDERS}log = []\nif Order.length == 2:\n    log.push(Order[0].id)\nOrder.removeWhere(o -> true)\n[log, Order.length]"
    );
    assert_eq!(result(&ordered), "[[\"b\"],0.0]");
    assert_eq!(result(&ordered), result(&looped(&ordered)));
    assert_eq!(
        result(&ordered.replace(
            "Order.removeWhere(o -> true)",
            "for o in Order.filter(o -> true).reversed(): Order.remove(o)"
        )),
        "[[\"a\"],0.0]"
    );
    let tags = "class Tag(name):\n    this.name = name\n$Tag.label = $Tag.name + \"!\"\na = Tag(\"a\")\nb = Tag(\"b\")\nlog = []\nif a.label == null:\n    log.push(a.name)\nTag.removeWhere(t -> true)\n[log, Tag.length]";
    assert_eq!(result(tags), "[[\"a\",null,null],0.0]");
    assert_eq!(
        result(tags),
        result(&tags.replace("Tag.removeWhere(t -> true)", "Tag.remove(a)\nTag.remove(b)"))
    );
    assert_ne!(
        result(tags),
        result(&tags.replace(
            "Tag.removeWhere(t -> true)",
            "delete a.name\ndelete a.label\ndelete a\ndelete b.name\ndelete b.label\ndelete b"
        ))
    );
    for (program, expected) in [
        (
            "class Engine(power):\n    this.power = power\nclass Car(plate):\n    this.plate = plate\nc = Car(\"C1\")\nc.engine = Engine(90)\nCar.removeWhere(car -> car.engine.power > 50)\n[Car.length, Engine.length, Engine.map(e -> e.power)]",
            "[0.0,1.0,[90.0]]",
        ),
        (
            "class Point(x, y):\n    this.x = x\n    this.y = y\np = Point(1, 2)\nq = Point(3, 4)\np.z = 5\nPoint.removeWhere(t -> t.x < 2)\nPoint(6, 7)\nPoint.map(t -> [t.x, t.y, t.z])",
            "[[3.0,4.0,null],[6.0,7.0,null]]",
        ),
        (
            "class Empty\ne = Empty()\nf = Empty()\nEmpty.removeWhere(x -> true)\n[Empty.length, Empty[\"e\"]]",
            "[0.0,null]",
        ),
    ] {
        assert_eq!(result(program), expected, "{program}");
        assert_eq!(result(program), result(&looped(program)), "{program}");
    }
    assert_eq!(
        failure(&format!("{ORDERS}Order.removeWhere(o -> o.total > 1)\nc")),
        "ReferenceError: c is not defined (line 7, column 1)"
    );
    for (tail, expected) in [
        (
            "r = c\nOrder.removeWhere(o -> o.total > 1)\n[Order.length, r]",
            "[1.0,null]",
        ),
        (
            "xs = [c]\nOrder.removeWhere(o -> o.total > 1)\nxs",
            "[null]",
        ),
        (
            "held = []\nheld.push(c)\nOrder.removeWhere(o -> o.total > 1)\n[held.length, held[0].total, held[0] in Order]",
            "[1.0,null,false]",
        ),
        (
            "Order.removeWhere(o -> o.total > 1)\nc = Order(5)\n[Order.length, c.total]",
            "[2.0,5.0]",
        ),
    ] {
        let program = format!("{ORDERS}{tail}");
        assert_eq!(result(&program), expected, "{tail}");
        assert_eq!(result(&program), result(&looped(&program)), "{tail}");
    }
}

#[test]
fn instances_already_removed_are_skipped_and_new_ones_stay() {
    let skipped = format!(
        "{ORDERS}if a.total == null:\n    if Order.length == 3:\n        Order.remove(c)\nOrder.removeWhere(o -> true)\nOrder.length"
    );
    assert_eq!(result(&skipped), "0.0");
    assert_eq!(
        failure(&looped(&skipped)),
        "TypeError: remove expects an instance of Order (line 9, column 1)"
    );
    let rebound = format!(
        "{ORDERS}if a.total == null:\n    if Order.length == 3:\n        Order.remove(c)\n        c = \"kept\"\nOrder.removeWhere(o -> true)\n[Order.length, c]"
    );
    assert_eq!(result(&rebound), "[0.0,\"kept\"]");
    let recreated = format!(
        "{ORDERS}if a.total == null:\n    if Order.length == 3:\n        Order.remove(c)\n        c = Order(5)\nOrder.removeWhere(o -> o.total < 4)\n[Order.length, Order.map(o -> o.total), c.total]"
    );
    assert_eq!(result(&recreated), "[1.0,[5.0],5.0]");
    let restocked = format!(
        "{ORDERS}if Order.length == 0:\n    Order(9)\nOrder.removeWhere(o -> true)\nOrder.map(o -> o.total)"
    );
    assert_eq!(result(&restocked), "[9.0]");
    assert_eq!(result(&restocked), result(&looped(&restocked)));
    let created =
        format!("{ORDERS}Order.removeWhere(o -> Order(9) && o.total > 1)\nOrder.map(o -> o.total)");
    assert_eq!(result(&created), "[1.0,9.0,9.0,9.0]");
    assert_eq!(result(&created), result(&looped(&created)));
    let argument = format!(
        "{ORDERS}Order.removeWhere(Order(9) && (o -> o.total > 1))\nOrder.map(o -> o.total)"
    );
    assert_eq!(result(&argument), "[1.0]");
    assert_eq!(result(&looped(&argument)), "[1.0,9.0]");
    assert_eq!(
        result(
            "class Order(total):\n    this.total = total\nopen = Order.length\nOrder.removeWhere(o -> true)\nOrder.removeWhere(o -> true)\n[open, Order.length]"
        ),
        "[0.0,0.0]"
    );
}

#[test]
fn the_predicate_is_called_as_filter_calls_its_callback() {
    for predicate in [
        "o -> o.total - 1",
        "o -> \"\"",
        "o -> \"x\"",
        "o -> null",
        "o -> []",
        "o -> [0]",
        "o -> 0",
        "o -> {}",
        "o -> o.total % 2",
        "o -> o.total > 1 && o.total < 3",
        "o -> false",
        "o -> true",
        "(o, i) -> i",
    ] {
        let program = format!(
            "{ORDERS}picked = Order.filter({predicate}).map(o -> o.total).value\nOrder.removeWhere({predicate})\n[picked, Order.map(o -> o.total)]"
        );
        let value: serde_json::Value = serde_json::from_str(&result(&program)).unwrap();
        let picked = value[0].as_array().unwrap();
        let kept: Vec<serde_json::Value> = [1.0, 2.0, 3.0]
            .into_iter()
            .map(serde_json::Value::from)
            .filter(|total| !picked.contains(total))
            .collect();
        assert_eq!(value[1].as_array().unwrap(), &kept, "{predicate}");
    }
    for (tail, expected) in [
        (
            "Order.removeWhere(o -> o.total - 1)\nOrder.map(o -> o.total)",
            "[1.0]",
        ),
        (
            "Order.removeWhere(o -> o.total % 2)\nOrder.map(o -> o.total)",
            "[2.0]",
        ),
        (
            "Order.removeWhere((o, i) -> i)\n[Order.length, Order.filter((o, i) -> i).length]",
            "[3.0,0.0]",
        ),
        (
            "def big(o) => o.total > 1\nOrder.removeWhere(big)\nOrder.map(o -> o.total)",
            "[1.0]",
        ),
        (
            "def big(o):\n    return o.total > 1\nOrder.removeWhere(big)\nOrder.map(o -> o.total)",
            "[1.0]",
        ),
        (
            "big = o -> o.total > 1\nOrder.removeWhere(big)\nOrder.map(o -> o.total)",
            "[1.0]",
        ),
        (
            "Order.removeWhere(o -> o.total > 1, 7, \"x\")\nOrder.length",
            "1.0",
        ),
    ] {
        assert_eq!(result(&format!("{ORDERS}{tail}")), expected, "{tail}");
    }
    for argument in ["5", "\"x\"", "[1]", "{}", "Order", "null", "", "a", "true"] {
        assert_eq!(
            failure(&format!("{ORDERS}Order.removeWhere({argument})")),
            "TypeError: removeWhere expects a function (line 6, column 1)",
            "{argument}"
        );
        assert_eq!(
            result(&format!(
                "{ORDERS}ratio = Order.length > 2 ? 1 : missing\nfailure = \"\"\ntry:\n    Order.removeWhere({argument})\ncatch error:\n    failure = error\n[failure, Order.length, ratio]"
            )),
            "[\"TypeError: removeWhere expects a function\",3.0,1.0]",
            "{argument}"
        );
    }
    let error = Runtime::new()
        .run(&format!("{ORDERS}Order.removeWhere(5)"))
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "removeWhere expects a function");
}

#[test]
fn the_class_check_and_every_argument_come_before_the_predicate() {
    for receiver in [
        "Missing", "Object", "List", "Boolean", "Class", "Function", "JSON", "RegExp",
    ] {
        assert_eq!(
            failure(&format!("{ORDERS}{receiver}.removeWhere(missing)")),
            format!("ReferenceError: {receiver} is not defined (line 6, column 1)"),
            "{receiver}"
        );
    }
    for (call, expected) in [
        (
            "Order.removeWhere(missing)",
            "ReferenceError: missing is not defined (line 6, column 1)",
        ),
        (
            "Order.removeWhere(5, missing)",
            "ReferenceError: missing is not defined (line 6, column 1)",
        ),
        (
            "Order.removeWhere(missing, 5)",
            "ReferenceError: missing is not defined (line 6, column 1)",
        ),
        (
            "Order.removeWhere(o -> nope)",
            "ReferenceError: nope is not defined (line 6, column 1)",
        ),
        (
            "Math.removeWhere(o -> true)",
            "TypeError: Math.removeWhere is not a function (line 6, column 1)",
        ),
        (
            "String.removeWhere(o -> true)",
            "TypeError: String.removeWhere is not a function (line 6, column 1)",
        ),
        (
            "Number.removeWhere(o -> true)",
            "TypeError: Number.removeWhere is not a function (line 6, column 1)",
        ),
        (
            "Date.removeWhere(o -> true)",
            "TypeError: Date.removeWhere is not a function (line 6, column 1)",
        ),
    ] {
        assert_eq!(failure(&format!("{ORDERS}{call}")), expected, "{call}");
    }
    assert_eq!(
        result(&format!(
            "{ORDERS}log = []\ndef note(x) => log.push(x)\nOrder.removeWhere(note(\"first\") && (o -> o.total > 1), note(\"second\"))\n[log, Order.length]"
        )),
        "[[\"first\",\"second\"],1.0]"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}log = []\ndef note(x) => log.push(x)\nOrder.removeWhere(o -> log.push(o.total) && o.total > 1, note(\"arg\"))\n[log, Order.length]"
        )),
        "[[\"arg\",1.0,2.0,3.0],1.0]"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}ratio = Order.length > 2 ? 1 : missing\nfailure = \"\"\ntry:\n    Order.removeWhere(o -> o.total < 3 ? true : nope)\ncatch error:\n    failure = error\n[failure, Order.length, a.total, ratio]"
        )),
        "[\"ReferenceError: nope is not defined\",3.0,1.0,1.0]"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}[Order.removeWhere(o -> o.total > 1), typeof Order.removeWhere(o -> true), Order.length]"
        )),
        "[null,\"undefined\",0.0]"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}x = Order.removeWhere(o -> o.total > 1)\n[x, Order.length]"
        )),
        "[null,1.0]"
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
        let program = format!("{fleet}{class}.removeWhere(v -> v.axles > 1)\n{tail}");
        assert_eq!(result(&program), expected, "{class}");
        assert_eq!(result(&program), result(&looped(&program)), "{class}");
    }
    assert_eq!(
        result(&format!(
            "{fleet}Vehicle.removeWhere(v -> true)\nrig.axles = 6\n[rig.toll, Vehicle.length]"
        )),
        "[12.0,0.0]"
    );
    for (class, tail, expected) in [
        (
            "Vehicle",
            "Vehicle.removeWhere(v -> v.plate == \"C\" ? true : missing)",
            "[0.0,1.0,1.0]",
        ),
        (
            "Truck",
            "Truck.removeWhere(v -> v.plate == \"R\" ? true : missing)",
            "[1.0,0.0,1.0]",
        ),
    ] {
        assert_eq!(
            result(&format!(
                "{fleet}{tail}\n[Vehicle.length, Truck.length, Van.length]"
            )),
            expected,
            "{class}"
        );
    }
    assert_eq!(
        result(&format!(
            "{fleet}log = []\nVehicle.removeWhere(v -> log.push(v.plate) > 1)\nTruck.removeWhere(v -> log.push(v.plate) > 9)\n[log, Vehicle.length, Truck.length, Van.length]"
        )),
        "[[\"C\",\"R\"],1.0,1.0,1.0]"
    );
}

#[test]
fn receivers_are_those_of_every_population_query() {
    for (tail, expected) in [
        (
            "R = Order\nR.removeWhere(o -> o.total > 1)\n[Order.length, R.length]",
            "[1.0,1.0]",
        ),
        (
            "x = {c: Order}\nx.c.removeWhere(o -> o.total > 1)\nOrder.length",
            "1.0",
        ),
        (
            "Order.removeWhere = () -> 1\nOrder.removeWhere(o -> o.total > 1)\nOrder.length",
            "1.0",
        ),
    ] {
        assert_eq!(result(&format!("{ORDERS}{tail}")), expected, "{tail}");
    }
    for (tail, expected) in [
        (
            "Order = [1, 2]\nOrder.removeWhere(x -> true)",
            "TypeError: Order.removeWhere is not a function (line 7, column 1)",
        ),
        (
            "def f(Order) => Order.removeWhere(x -> true)\nf([1])",
            "TypeError: Order.removeWhere is not a function (line 7, column 1)",
        ),
        (
            "Order.list().removeWhere(o -> true)",
            "TypeError: Order.list().removeWhere is not a function (line 6, column 1)",
        ),
        (
            "Order.removeAll(a)",
            "TypeError: Order.removeAll is not a function (line 6, column 1)",
        ),
        (
            "Order.RemoveWhere(o -> true)",
            "TypeError: Order.RemoveWhere is not a function (line 6, column 1)",
        ),
        (
            "Order.removewhere(o -> true)",
            "TypeError: Order.removewhere is not a function (line 6, column 1)",
        ),
        (
            "Rover.removeWhere(o -> true)",
            "ReferenceError: Rover is not defined (line 6, column 1)",
        ),
    ] {
        assert_eq!(failure(&format!("{ORDERS}{tail}")), expected, "{tail}");
    }
    let error = Runtime::new()
        .run(&format!("{ORDERS}xs = [1]\nxs.removeWhere(x -> true)"))
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "xs.removeWhere is not a function");
}

#[test]
fn dependents_follow_the_removal() {
    let program = "class Order(item, qty, price):\n    this.item = item\n    this.qty = qty\n    this.price = price\n$Order.total = $Order.qty * $Order.price\ntea = Order(\"tea\", 2, 4)\njam = Order(\"jam\", 1, 6)\nrye = Order(\"rye\", 3, 5)\npending = Order.length\nitems = Order.map(o -> o.item)\nlarge = Order.filter(o -> o.total > 7).map(o -> o.item)\nfirst = tea.total\nfrozen = items.value\nOrder.removeWhere(o -> o.qty > 1)\noat = Order(\"oat\", 4, 2)\noat.qty = 5\n[pending, items, large, first, frozen, oat.total]";
    assert_eq!(
        result(program),
        "[2.0,[\"jam\",\"oat\"],[\"oat\"],null,[\"tea\",\"jam\",\"rye\"],10.0]"
    );
    assert_eq!(result(program), result(&looped(program)));
    let explained =
        format!("{ORDERS}count = Order.length\nOrder.removeWhere(o -> o.total > 1)\nwhy count");
    assert_eq!(result(&explained), result(&looped(&explained)));
    assert_eq!(
        result(&format!(
            "{ORDERS}count = Order.length\nOrder.removeWhere(o -> o.total > 1)\n(why count)[0].holds"
        )),
        "1.0"
    );
}

#[test]
fn failed_removals_restore_everything() {
    for (tail, expected) in [
        (
            "ratio = Order.length > 2 ? 1 : missing\nfailure = \"\"\ntry:\n    Order.removeWhere(o -> o.total > 1)\ncatch error:\n    failure = error\n[failure, Order.length, c.total, ratio]",
            "[\"ReferenceError: missing is not defined\",3.0,3.0,1.0]",
        ),
        (
            "totals = Order.map(o -> o.total)\ntry:\n    Order.removeWhere(o -> o.total > 1)\n    throw \"UNDO\"\ncatch error:\n    pass\n[totals, Order.length, c.total]",
            "[[1.0,2.0,3.0],3.0,3.0]",
        ),
        (
            "failure = \"\"\ntry:\n    Order.removeWhere(o -> o.total > 1)\n    reveiw.hours = 1\ncatch error:\n    failure = error\n[failure, Order.map(o -> o.total), b.total, c.total]",
            "[\"ReferenceError: reveiw is not defined\",[1.0,2.0,3.0],2.0,3.0]",
        ),
        (
            "seen = suppose:\n    Order.removeWhere(o -> o.total > 1)\n    Order.length\n[seen, Order.length, c.total]",
            "[1.0,3.0,3.0]",
        ),
    ] {
        let program = format!("{ORDERS}{tail}");
        assert_eq!(result(&program), expected, "{tail}");
        assert_eq!(result(&program), result(&looped(&program)), "{tail}");
    }
    let readded = "class Robot(name, x):\n    this.name = name\n    this.x = x\na = Robot(\"a\", 1)\nb = Robot(\"b\", 2)\nif a.x == null:\n    a.status = \"gone\"\nfailure = \"\"\ntry:\n    Robot.removeWhere(r -> r.x < 2)\ncatch error:\n    failure = error\n[failure, Robot.length, a.name, a.x, a.status, b.name]";
    assert_eq!(
        result(readded),
        "[\"TypeError: Cannot delete object 'a'\",2.0,\"a\",1.0,null,\"b\"]"
    );
    assert_eq!(result(readded), result(&looped(readded)));
}

#[test]
fn removals_run_once_where_statements_run_and_stand_where_declarations_stand() {
    for (tail, expected) in [
        (
            "def prune() => Order.removeWhere(o -> o.total > 1)\nprune()\nOrder.length",
            "1.0",
        ),
        (
            "class Shop:\n    def prune() => Order.removeWhere(o -> o.total > 1)\nShop().prune()\nOrder.length",
            "1.0",
        ),
        (
            "prune = () -> Order.removeWhere(o -> o.total > 1)\nprune()\nOrder.length",
            "1.0",
        ),
        (
            "[1, 2].map(x -> Order.removeWhere(o -> o.total > 1))\nOrder.map(o -> o.total)",
            "[1.0]",
        ),
        (
            "for o in Order:\n    if o.total == 2:\n        Order.removeWhere(x -> x.total > 1)\nOrder.length",
            "1.0",
        ),
        (
            "Order(3)\nif Order.length > 3:\n    Order.removeWhere(o -> o.total > 2)\nd = Order(4)\ne = Order(5)\nOrder.map(o -> o.total)",
            "[1.0,2.0]",
        ),
        (
            "`left ${Order.removeWhere(o -> o.total > 1)}`",
            "\"left undefined\"",
        ),
        (
            "gone = Order.removeWhere(o -> o.total > 1)\nd = Order(4)\ne = Order(0)\n[gone, Order.map(o -> o.total), typeof d]",
            "[null,[1.0,0.0],\"Object\"]",
        ),
        (
            "gone = Order.removeWhere(o -> o.total > 1)\na.total = 5\nOrder.length",
            "0.0",
        ),
        (
            "class Tag(name):\n    this.name = name\nt = Tag(\"t\")\n$Tag.gone = Order.removeWhere(o -> o.total > 1)\nOrder(3)\nOrder(0)\n[Order.map(o -> o.total), Tag.length, t.gone]",
            "[[1.0,0.0],1.0,null]",
        ),
        (
            "$Order.gone = Order.removeWhere(o -> o.total > 1)\nOrder(3)\nOrder(0)\nOrder.map(o -> o.total)",
            "[1.0,0.0]",
        ),
        (
            "class Tag(name):\n    this.name = name\nt = Tag(\"t\")\nmarks = Tag.map(tag -> Order.removeWhere(o -> o.total > 1))\nOrder(3)\n[marks, Order.map(o -> o.total)]",
            "[[null],[1.0]]",
        ),
        (
            "gone = Order.removeWhere(o -> o.total > 1)\ngone = 1\nOrder(3)\nOrder.map(o -> o.total)",
            "[1.0,3.0]",
        ),
        (
            "gone = Order.removeWhere(o -> o.total > 1)\ndelete gone\nOrder(3)\nOrder.map(o -> o.total)",
            "[1.0,3.0]",
        ),
    ] {
        assert_eq!(result(&format!("{ORDERS}{tail}")), expected, "{tail}");
    }
    for tail in [
        "def prune():\n    Order.removeWhere(o -> o.total > 1)\nprune()\nOrder.length",
        "Order(3)\nif Order.length > 3:\n    Order.removeWhere(o -> o.total > 2)\nd = Order(4)\ne = Order(5)\nOrder.map(o -> o.total)",
    ] {
        let program = format!("{ORDERS}{tail}");
        assert_eq!(result(&program), result(&looped(&program)), "{tail}");
    }
    let declared = format!(
        "{ORDERS}gone = Order.removeWhere(o -> o.total > 1)\nd = Order(4)\ne = Order(0)\n[Order.map(o -> o.total), typeof d]"
    );
    assert_eq!(
        result(&declared),
        result(&declared.replace(
            "Order.removeWhere(o -> o.total > 1)",
            "Order.filter(o -> o.total > 1).map(o -> Order.remove(o))"
        ))
    );
}

#[test]
fn a_program_that_caught_the_former_error_now_receives_the_removal() {
    assert_eq!(
        result(&format!(
            "{ORDERS}r = 1\ntry:\n    r = Order.removeWhere(o -> o.total > 1)\ncatch e:\n    r = e\n[r, Order.length]"
        )),
        "[null,1.0]"
    );
    assert_eq!(
        result(&format!(
            "{ORDERS}failure = \"\"\ntry:\n    Order.removeWhere(o -> o.total > 1)\ncatch error:\n    failure = error\n[failure, Order.length]"
        )),
        "[\"\",1.0]"
    );
}

#[test]
fn the_kept_readings_keep_their_accepted_results() {
    for (tail, expected) in [
        ("Order.removeWhere", "null"),
        ("f = Order.removeWhere\n[f, Order.length]", "[null,3.0]"),
        ("Order[\"removeWhere\"](o -> true)", "null"),
        ("typeof Order.removeWhere", "\"undefined\""),
        ("a.removeWhere(x -> true)\nOrder.length", "3.0"),
        ("a.removeWhere = x -> x + 1\na.removeWhere(1)", "2.0"),
        ("o = {removeWhere: x -> x * 2}\no.removeWhere(3)", "6.0"),
        ("o = {removeWhere: 1}\no.removeWhere", "1.0"),
        ("def removeWhere(x) => x + 1\nremoveWhere(1)", "2.0"),
        ("removeWhere = 4\nremoveWhere + 1", "5.0"),
        ("o = Object()\no.removeWhere(x -> true)", "null"),
        ("Order.remove(a)\nOrder.map(o -> o.total)", "[2.0,3.0]"),
        ("Order.clear()\nOrder.length", "0.0"),
        (
            "Order.filter(o -> o.total > 1).map(o -> o.total)",
            "[2.0,3.0]",
        ),
    ] {
        assert_eq!(result(&format!("{ORDERS}{tail}")), expected, "{tail}");
    }
    assert_eq!(
        result("class Box:\n    def removeWhere(x) => 7\nk = Box()\nk.removeWhere(1)"),
        "7.0"
    );
    for (tail, expected) in [
        (
            "xs = [1, 2]\nxs.removeWhere(x -> x > 1)",
            "TypeError: xs.removeWhere is not a function (line 7, column 1)",
        ),
        (
            "\"ab\".removeWhere(x -> true)",
            "TypeError: ab.removeWhere is not a function (line 6, column 1)",
        ),
        (
            "n = 4\nn.removeWhere(x -> true)",
            "TypeError: number.removeWhere is not a function (line 7, column 1)",
        ),
        (
            "d = Date(1)\nd.removeWhere(x -> true)",
            "TypeError: Date.removeWhere is not a function (line 7, column 1)",
        ),
        (
            "Order.filter(5)",
            "TypeError: filter expects a function (line 6, column 1)",
        ),
        (
            "removeWhere Order",
            "ReferenceError: removeWhere is not defined (line 6, column 1)",
        ),
        (
            "removeWhere of Order",
            "SyntaxError: Unexpected keyword 'of' (line 6, column 16)",
        ),
    ] {
        assert_eq!(failure(&format!("{ORDERS}{tail}")), expected, "{tail}");
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.172.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-172-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(calls_remove_where(&record.code), "{}", record.id);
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
            "nucleoid-population-predicate-removal-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_run_remove_where() {
    let program = "class Robot(name, battery):\n    this.name = name\n    this.battery = battery\n$Robot.low = $Robot.battery < 20\na = Robot(\"a\", 80)\nb = Robot(\"b\", 10)\ncharging = Robot.filter(r -> r.low).map(r -> r.name)\ncount = Robot.length\nRobot.removeWhere(r -> r.low)\nRobot(\"c\", 5)\n[charging, count, Robot.map(r -> r.name)]";
    let spelled = looped(program);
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
        "[[\"c\"],2.0,[\"a\",\"c\"]]\n"
    );
    let graph = String::from_utf8(file.run(program, &["--graph"]).stdout).unwrap();
    assert!(graph.contains("  b [pending]\n"), "{graph}");
    assert!(graph.contains("  b.low [pending]\n"), "{graph}");
    let failed = file.run(&format!("{ORDERS}Order.removeWhere(5)\n"), &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: removeWhere expects a function (line 6, column 1)\n"
    );
    let session = "class Order(total):\n    this.total = total\n\na = Order(1)\nb = Order(2)\nc = Order(3)\ntotals = Order.map(o -> o.total)\nOrder.removeWhere(o -> o.total > 1)\ntotals\nOrder.length\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "null\n[1.0]\n1.0\n"
            } else {
                "undefined\n1\n1\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
        }
    }
    let failing = repl(
        "class Order(total):\n    this.total = total\n\na = Order(1)\nMissing.removeWhere(o -> true)\nOrder.removeWhere(5)\nOrder.length\n.exit\n",
        &["--plain"],
    );
    assert!(failing.status.success(), "{failing:?}");
    assert_eq!(
        String::from_utf8(failing.stderr).unwrap(),
        "ReferenceError: Missing is not defined (line 1, column 1)\nTypeError: removeWhere expects a function (line 1, column 1)\n"
    );
    let stdout = String::from_utf8(failing.stdout).unwrap();
    assert!(stdout.ends_with("1\n"), "{stdout}");
}

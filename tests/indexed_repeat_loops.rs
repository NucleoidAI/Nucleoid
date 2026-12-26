mod common;

use std::fmt::Write as _;
use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::{generate, generate_all};
use nucleoid::lang::ast::{BinaryOp, Expr, Stmt, parse};
use nucleoid::{Runtime, Value};

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid numbers instances with the index of a repeat loop and links each to the one before",
    "Nucleoid nests indexed repeat loops over the rows and columns of a grid in a function",
    "Nucleoid carries a row and an offset across the passes of an indexed repeat loop in a function",
];
const REFERENCE_TITLE: &str =
    "Nucleoid builds linked steps with an indexed repeat loop and keeps the last index";
const README_TITLE: &str = "An indexed repeat loop pairs every player with each one listed before";
const EXAMPLES_TITLE: &str =
    "An indexed repeat loop pairs each closing bracket with its opening one";
const INDEXED: &str = "RepeatAs { count: ";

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

fn is_new(title: &str) -> bool {
    SPEC_TITLES.contains(&title) || [REFERENCE_TITLE, README_TITLE, EXAMPLES_TITLE].contains(&title)
}

fn loops(statements: &[Stmt]) -> usize {
    format!("{statements:?}").matches(INDEXED).count()
}

fn run_outcome(source: &str) -> (Runtime, Result<Value, String>) {
    let mut runtime = Runtime::new();
    let outcome = runtime.run(source).map_err(|error| error.to_string());
    (runtime, outcome)
}

fn shown(runtime: &Runtime, outcome: &Result<Value, String>) -> String {
    match outcome {
        Ok(value) => runtime.serialize_json(value).unwrap(),
        Err(error) => error.clone(),
    }
}

fn evaluate(source: &str) -> String {
    let (runtime, outcome) = run_outcome(source);
    shown(&runtime, &outcome)
}

fn asserted(source: &str) -> (String, usize) {
    let (runtime, outcome) = run_outcome(source);
    (shown(&runtime, &outcome), runtime.assertions_run())
}

fn steps(source: &str) -> u64 {
    let limited = |limit| {
        let mut runtime = Runtime::new();
        runtime.set_step_limit(NonZeroU64::new(limit));
        runtime.run(source).map_err(|error| error.to_string())
    };
    let needed = (2..=200)
        .find(|&limit| limited(limit).is_ok())
        .unwrap_or_else(|| panic!("{source}"));
    let exceeded = limited(needed - 1).unwrap_err();
    assert!(
        exceeded.starts_with("TypeError: Step limit exceeded"),
        "{source}: {exceeded}"
    );
    needed
}

fn anonymous(text: &str) -> String {
    let mut known: Vec<&str> = Vec::new();
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("obj:") {
        let (before, after) = rest.split_at(start + 4);
        result.push_str(before);
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        let (id, tail) = after.split_at(digits);
        let index = known
            .iter()
            .position(|seen| *seen == id)
            .unwrap_or_else(|| {
                known.push(id);
                known.len() - 1
            });
        write!(result, "#{index}").unwrap();
        rest = tail;
    }
    result.push_str(rest);
    result
}

fn snapshot(runtime: &Runtime, outcome: &Result<Value, String>) -> String {
    let mut text = format!("{:?}\n", runtime.state);
    for node in runtime.graph.nodes() {
        let shapes: Vec<String> = runtime
            .graph
            .shape_dependencies(&node.key)
            .map(|key| key.to_string())
            .collect();
        writeln!(
            text,
            "{} {} {:?} {} {:?} {:?} {:?} {shapes:?}",
            node.key.as_str(),
            node.kind.as_str(),
            node.instance,
            node.sequence,
            node.node,
            node.dependencies,
            node.dependents,
        )
        .unwrap();
    }
    writeln!(
        text,
        "{outcome:?} {} {}",
        shown(runtime, outcome),
        runtime.assertions_run()
    )
    .unwrap();
    anonymous(&text)
}

fn normalized(snapshot: &str, counters: &[(&str, &str)]) -> String {
    let mut text = snapshot.to_string();
    for (counter, name) in counters {
        let step = format!(
            "Assign {{ target: Identifier({counter:?}), value: Binary {{ operator: Add, left: Identifier({counter:?}), right: Number(1.0) }} }}"
        );
        text = text
            .replace(
                &format!(
                    ", body: [{step}, Assign {{ target: Identifier({name:?}), value: Identifier({counter:?}) }}"
                ),
                &format!(", name: {name:?}, body: [{step}"),
            )
            .replace(
                &format!("){{{counter}={counter}+1;{name}={counter}"),
                &format!(" as {name}){{{counter}={counter}+1"),
            );
    }
    text.replace("Repeat { count: ", INDEXED)
}

fn as_assignment(indexed: &str, manual: &str, counters: &[(&str, &str)]) -> String {
    let (indexed_runtime, indexed_outcome) = run_outcome(indexed);
    let (manual_runtime, manual_outcome) = run_outcome(manual);
    assert!(
        loops(&parse(indexed).unwrap()) > 0,
        "{indexed} holds an indexed loop"
    );
    assert_eq!(
        loops(&parse(manual).unwrap()),
        0,
        "{manual} holds no indexed loop"
    );
    assert_eq!(
        normalized(&snapshot(&indexed_runtime, &indexed_outcome), &[]),
        normalized(&snapshot(&manual_runtime, &manual_outcome), counters),
        "{indexed}"
    );
    shown(&indexed_runtime, &indexed_outcome)
}

fn same_line(before: &str, header: &str, name: &str, after: &str) -> (String, String) {
    let (indent, rest) = header.split_once("repeat ").unwrap();
    let (count, body) = rest.split_once(&format!(" as {name}: ")).unwrap();
    (
        format!("{before}{indent}repeat {count} as {name}: j += 1; {body}\n{after}"),
        format!("{before}{indent}repeat {count}: j += 1; {name} = j; {body}\n{after}"),
    )
}

fn check_same_line(cases: &[(&str, &str, &str, &str, &str)]) {
    for (before, header, name, after, expected) in cases {
        let (indexed, manual) = same_line(before, header, name, after);
        assert_eq!(
            as_assignment(&indexed, &manual, &[("j", name)]),
            *expected,
            "{indexed}"
        );
    }
}

fn syntax_error(source: &str) -> String {
    Runtime::check(source).unwrap_err().to_string()
}

fn name(name: &str) -> Expr {
    Expr::Identifier(name.to_string())
}

#[test]
fn only_the_new_cases_hold_indexed_loops_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut indexed = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let statements =
            parse(&case.source).unwrap_or_else(|error| panic!("{}: {error}", case.title));
        let found = loops(&statements);
        assert_eq!(found > 0, is_new(&case.title), "{}", case.title);
        if found > 0 {
            indexed += found;
            let count = common::assertions::protected_assertions(&statements).len();
            assert!(count > 0 || case.expected.is_some(), "{}", case.title);
            let mut runtime = Runtime::new();
            common::check_with_count(&mut runtime, case, count)
                .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
            assert_eq!(runtime.assertions_run(), count, "{}", case.title);
            assertions += count;
        }
    }
    for title in SPEC_TITLES
        .into_iter()
        .chain([REFERENCE_TITLE, README_TITLE, EXAMPLES_TITLE])
    {
        let matching = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .filter(|case| case.title == title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    assert_eq!(indexed, 8);
    assert_eq!(assertions, 3);
    assert_eq!(cases, 1819);
}

#[test]
fn the_new_cases_stand_after_nuc_193_and_before_nuc_176() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, titles, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid copies lists in a class level rule and a function and rolls back points that are not a list",
            "Nucleoid counts related instances with exactly in a nested quantifier",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid keeps a live copy and a snapshot of readings with copy and toList",
            "Nucleoid states how many instances meet a condition with at least",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Copies keep a game's move log live while a snapshot keeps the opening",
            "Counting quantifiers keep every match to two players",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Copies of a class list share its instances and follow new ones",
            "Counting quantifiers keep every room within its beds",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title}"))
        };
        let placed: Vec<usize> = titles.iter().map(|title| position(title)).collect();
        assert!(
            placed.windows(2).all(|pair| pair[0] < pair[1]),
            "{titles:?}"
        );
        assert!(position(previous) < placed[0], "{previous}");
        assert!(
            placed[placed.len() - 1] < position(following),
            "{following}"
        );
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### repeat as\n\n```\n")
        .expect("the language reference documents indexed repeat loops");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert!(reference.contains("[NUC 195](nuc-0195.md)"));
    assert!(reference.contains("\nrepeat count as name:   "));
    assert_eq!(case.expected.as_deref(), Some("2"));
}

#[test]
fn indexed_loops_build_one_statement_with_canonical_renderings() {
    let statements = parse("repeat 3 as i:\n    n = n + i").unwrap();
    assert_eq!(
        statements,
        [Stmt::RepeatAs {
            count: Expr::Number(3.0),
            name: "i".to_string(),
            body: vec![Stmt::Assign {
                target: name("n"),
                value: Expr::Binary {
                    operator: BinaryOp::Add,
                    left: Box::new(name("n")),
                    right: Box::new(name("i")),
                },
            }],
        }]
    );
    assert_eq!(generate_all(&statements), "repeat(3 as i){n=n+i}");
    let debug = format!("{statements:?}");
    assert!(!debug.contains("Repeat { count: "), "{debug}");
    assert!(!debug.contains("RepeatUntil {"), "{debug}");
    for (source, expected) in [
        ("repeat 3 as i: n = n + i", "repeat 3 as i:\n    n = n + i"),
        (
            "repeat 3 as i: n = n + i; seen = i",
            "repeat 3 as i:\n    n = n + i\n    seen = i",
        ),
        (
            "repeat (3) as i: n = n + i",
            "repeat 3 as i:\n\n    # comment\n    n = n + i",
        ),
        ("repeat(3) as i: n = n + i", "repeat 3 as i: n = n + i"),
        (
            "repeat 3 as i:\r\n    n = n + i\r\n",
            "repeat 3 as i:\n    n = n + i\n",
        ),
    ] {
        assert_eq!(parse(source).unwrap(), parse(expected).unwrap(), "{source}");
    }
    for (source, rendered) in [
        (
            "repeat a as i:\n    repeat b as k: c(i, k)\n    d = 1",
            "repeat(a as i){repeat(b as k){c(i,k)};d=1}",
        ),
        (
            "repeat ready ? 2 : 3 as i: tick()",
            "repeat((ready?2:3) as i){tick()}",
        ),
        ("repeat n + 1 as i: tick()", "repeat(n+1 as i){tick()}"),
        (
            "repeat 2 as i: repeat 3: tick()",
            "repeat(2 as i){repeat(3){tick()}}",
        ),
    ] {
        assert_eq!(generate_all(&parse(source).unwrap()), rendered, "{source}");
    }
    assert_eq!(
        NodeKey::block(&parse("repeat 2 as i: n = n + i").unwrap(), None).as_str(),
        "block(repeat(2 as i){n=n+i})"
    );
    let function =
        parse("def fill(n = 2):\n    t = 0\n    repeat n as i:\n        t = t + i\n    return t")
            .unwrap();
    let rendered = generate(&function[0]);
    assert_eq!(
        rendered,
        "def fill(n=2):\n    t=0\n    repeat n as i:\n        t=t+i\n    return t"
    );
    assert_eq!(parse(&rendered).unwrap(), function);
    assert_eq!(
        evaluate(&format!("{rendered}\n[fill(), fill(4)]")),
        "[1.0,6.0]"
    );
}

#[test]
fn the_count_is_read_as_the_count_of_repeat() {
    for count in [
        "3",
        "n",
        "n + 1",
        "(3)",
        "f()",
        "\"3\"",
        "-1",
        "c ? 1 : 2",
        "1 if c else 2",
        "xs.length",
        "[1].length",
        "n ?? 2",
        "!done",
        "(() -> 2)()",
        "any y in ys: y > 1",
        "(any y in ys: y > 1)",
        "n = 2",
        "$Item.length",
        "(0..<3).length",
    ] {
        let indexed = parse(&format!("repeat {count} as i: x = i"))
            .unwrap_or_else(|error| panic!("{count}: {error}"));
        let plain = parse(&format!("repeat {count}: x = 1"))
            .unwrap_or_else(|error| panic!("{count}: {error}"));
        let [Stmt::RepeatAs { count: read, .. }] = &indexed[..] else {
            panic!("{count}: {indexed:?}");
        };
        let [
            Stmt::Repeat {
                count: accepted, ..
            },
        ] = &plain[..]
        else {
            panic!("{count}: {plain:?}");
        };
        assert_eq!(read, accepted, "{count}");
    }
}

#[test]
fn counts_convert_and_bound_as_for_repeat() {
    for count in [
        "0",
        "1",
        "2.9",
        "\"3\"",
        "\"x\"",
        "true",
        "false",
        "null",
        "-1",
        "-2.5",
        "Number.NaN",
    ] {
        let passes: usize = evaluate(&format!("\"a\".repeat({count}).length"))
            .trim_end_matches(".0")
            .parse()
            .unwrap();
        let numbers: Vec<String> = (0..passes).map(|pass| format!("{pass}.0")).collect();
        assert_eq!(
            evaluate(&format!(
                "seen = []\nrepeat {count} as i: seen.push(i)\nseen"
            )),
            format!("[{}]", numbers.join(",")),
            "{count}"
        );
    }
    assert_eq!(evaluate("repeat 100000 as i: pass\ni"), "99999.0");
    assert_eq!(
        asserted("i = 5\ntry: repeat 3 as i: assert(i, i); if i == 1: throw \"x\"\ncatch: pass\ni"),
        ("5.0".to_string(), 2)
    );
    for count in ["100001", "1 / 0", "Number.POSITIVE_INFINITY"] {
        assert_eq!(
            evaluate(&format!("i = 5\nx = 0\nrepeat {count} as i: x = i")),
            "TypeError: Repeat count is too large (line 3, column 1)",
            "{count}"
        );
        assert_eq!(
            evaluate(&format!(
                "i = 5\nx = 0\ntry: repeat {count} as i: x = i\ncatch: pass\n[i, x]"
            )),
            "[5.0,0.0]",
            "{count}"
        );
        assert_eq!(
            asserted(&format!("repeat {count} as i: assert(i, i)")),
            (
                "TypeError: Repeat count is too large (line 1, column 1)".to_string(),
                0
            ),
            "{count}"
        );
        assert_eq!(
            asserted(&format!(
                "i = 5\ntry: repeat {count} as i: assert(i, i)\ncatch: pass\ni"
            )),
            ("5.0".to_string(), 0),
            "{count}"
        );
    }
    assert_eq!(
        evaluate("n = 2\nruns = 0\nrepeat n as i: n = n + 1; runs += 1\n[runs, n, i]"),
        "[2.0,4.0,1.0]"
    );
}

#[test]
fn names_are_assigned_as_assignments_at_the_top_level() {
    check_same_line(&[
        ("j = -1\n", "repeat 3 as i: pass", "i", "i", "2.0"),
        ("i = 7\nj = -1\n", "repeat 2 as i: pass", "i", "i", "1.0"),
        ("i = 7\nj = -1\n", "repeat 0 as i: pass", "i", "i", "7.0"),
        (
            "j = -1\n",
            "repeat 0 as i: pass",
            "i",
            "i",
            "ReferenceError: i is not defined (line 3, column 1)",
        ),
        (
            "i = 0\nd = i * 10\nseen = []\nj = -1\n",
            "repeat 3 as i: seen.push(d)",
            "i",
            "[seen, d]",
            "[[0.0,10.0,20.0],20.0]",
        ),
        (
            "a = 10\ni = a + 1\nlog = []\nj = -1\n",
            "repeat 2 as i: log.push(i)",
            "i",
            "log.push(i)\na = 20\n[log, i]",
            "[[0.0,1.0,1.0],21.0]",
        ),
        (
            "hits = []\nj = -1\n",
            "repeat 3 as i: i = 10; hits.push(i)",
            "i",
            "[hits, i]",
            "[[10.0,10.0,10.0],10.0]",
        ),
        (
            "i = 2\nruns = 0\nj = -1\n",
            "repeat i + 1 as i: runs += 1",
            "i",
            "[runs, i]",
            "[3.0,2.0]",
        ),
        (
            "j = -1\n",
            "repeat 3 as value: x = value",
            "value",
            "x",
            "2.0",
        ),
        ("j = -1\n", "repeat 3 as as: x = as", "as", "x", "2.0"),
        (
            "def f() => 1\nj = -1\n",
            "repeat 2 as f: pass",
            "f",
            "f",
            "1.0",
        ),
        (
            "class Seat\nj = -1\n",
            "repeat 2 as Seat: pass",
            "Seat",
            "Seat",
            "1.0",
        ),
        (
            "i = 0\nj = -1\n",
            "repeat 2 as i: pass",
            "i",
            "why i",
            "[{\"from\":[],\"holds\":1.0,\"node\":\"i\",\"rule\":\"i = 0\",\"state\":\"stated\"}]",
        ),
        (
            "a = 1\ni = a + 1\nj = -1\n",
            "repeat 2 as i: pass",
            "i",
            "why i",
            "[{\"from\":[\"a\"],\"holds\":1.0,\"node\":\"i\",\"rule\":\"i = a+1\",\"state\":\"derived\"},{\"from\":[],\"holds\":1.0,\"node\":\"a\",\"rule\":\"a = 1\",\"state\":\"stated\"}]",
        ),
        (
            "j = -1\n",
            "repeat 2 as k: pass",
            "k",
            "why k",
            "ReferenceError: k is not defined (line 3, column 1)",
        ),
        ("j = -1\n", "repeat 2 as k: pass", "k", "k", "1.0"),
        (
            "n = 0\n{\n    j = -1\n",
            "    repeat 2 as i: n = n + i + 1",
            "i",
            "}\n[n, i]",
            "[3.0,1.0]",
        ),
        (
            "n = 1\nj = -1\n",
            "if n: repeat 2 as i: pass",
            "i",
            "i",
            "1.0",
        ),
    ]);
}

#[test]
fn names_are_assigned_as_assignments_in_every_body() {
    check_same_line(&[
        (
            "def f(n):\n    j = -1\n    t = 0\n",
            "    repeat n as i: t += i",
            "i",
            "    return [t, i]\nr = f(4)\n[r, t, i]",
            "[[6.0,3.0],6.0,3.0]",
        ),
        (
            "x = 1\ndef f():\n    j = -1\n",
            "    repeat 3 as x: pass",
            "x",
            "    return x\nr = f()\n[r, x]",
            "[2.0,2.0]",
        ),
        (
            "i = 7\ndef f(i):\n    j = -1\n",
            "    repeat 3 as i: pass",
            "i",
            "    return i\nr = [f(9), f(0)]\n[r, i]",
            "[[2.0,2.0],7.0]",
        ),
        (
            "def f(i):\n    j = -1\n",
            "    repeat 0 as i: pass",
            "i",
            "    return i\nf(9)",
            "9.0",
        ),
        (
            "class C:\n    def m(n):\n        j = -1\n",
            "        repeat n as q: self.last = q",
            "q",
            "        return q\nc = C()\nr = c.m(3)\n[r, c.last, q]",
            "[2.0,2.0,2.0]",
        ),
        (
            "class B(w):\n    this.marks = []\n    j = -1\n",
            "    repeat w as k: this.marks.push(k * k)",
            "k",
            "b = B(4)\n[b.marks, k]",
            "[[0.0,1.0,4.0,9.0],3.0]",
        ),
        (
            "class P(n):\n    j = -1\n",
            "    repeat 3 as n: this.n = n",
            "n",
            "P(9).n",
            "2.0",
        ),
        (
            "f = (n) -> {\n    j = -1\n",
            "    repeat n as k: pass",
            "k",
            "    return k\n}\nr = f(3)\n[r, k]",
            "[2.0,2.0]",
        ),
        (
            "r = [2, 3].map(n => {\n    j = -1\n    t = 0\n",
            "    repeat n as k: t += k",
            "k",
            "    return t\n})\nr",
            "[1.0,3.0]",
        ),
        (
            "n = 0\nj = -1\nif n: pass\nelse:\n",
            "    repeat 2 as i: pass",
            "i",
            "i",
            "1.0",
        ),
        (
            "w = 0\nwhile w < 2:\n    w += 1\n    j = -1\n",
            "    repeat 2 as i: pass",
            "i",
            "[w, i]",
            "[2.0,1.0]",
        ),
        (
            "seen = []\nfor d of \"ab\":\n    j = -1\n",
            "    repeat 2 as i: seen.push(d + i)",
            "i",
            "[seen, i]",
            "[[\"a0\",\"a1\",\"b0\",\"b1\"],1.0]",
        ),
        (
            "seen = []\nfor d of \"ab\":\n    j = -1\n",
            "    repeat 2 as d: seen.push(d)",
            "d",
            "seen",
            "[0.0,1.0,0.0,1.0]",
        ),
        (
            "j = -1\ntry: throw 1\ncatch:\n",
            "    repeat 2 as i: pass",
            "i",
            "i",
            "1.0",
        ),
        (
            "n = 0\nj = -1\nm = suppose:\n",
            "    repeat 3 as i: n = n + i",
            "i",
            "    [n, i]\n[m, n]",
            "[[3.0,2.0],0.0]",
        ),
        (
            "cells = []\nj = -1\n",
            "repeat 2 as r: repeat 2: cells.push(r)",
            "r",
            "cells",
            "[0.0,0.0,1.0,1.0]",
        ),
        (
            "def f():\n    j = -1\n",
            "    repeat 5 as i: if i == 2: return i * 10",
            "i",
            "    return -1\nr = f()\n[r, i]",
            "[20.0,2.0]",
        ),
        (
            "class Tank(level):\n    this.level = level\nif $Tank.level < 3:\n    j = -1\n",
            "    repeat 2 as k: $Tank.level = $Tank.level + k + 1",
            "k",
            "low = Tank(0)\nhigh = Tank(5)\n[low.level, high.level, k]",
            "[3.0,5.0,1.0]",
        ),
        (
            "class Gauge\ngauge = Gauge()\ngauge.target = 2\ngauge.level = 0\nif gauge.target > 0:\n    j = -1\n",
            "    repeat gauge.target as k: gauge.level = gauge.level + k",
            "k",
            "gauge.target = 3\n[gauge.level, k]",
            "[4.0,2.0]",
        ),
        (
            "out = []\ns = \"${((n) -> { j = -1; ",
            "repeat n as k: out.push(k) })(3)}\"",
            "k",
            "[out, k]",
            "[[0.0,1.0,2.0],2.0]",
        ),
        (
            "n = 0\nrepeat 2:\n    j = -1\n",
            "    repeat 2 as i: n = n + i + 1",
            "i",
            "[n, i]",
            "[6.0,1.0]",
        ),
        (
            "n = 0\nw = 0\nrepeat:\n    w += 1\n    j = -1\n",
            "    repeat 2 as i: n = n + i",
            "i",
            "until w > 1\n[n, i, w]",
            "[2.0,1.0,2.0]",
        ),
        (
            "j = -1\ntry: x = 1\ncatch: pass\nfinally:\n",
            "    repeat 2 as i: pass",
            "i",
            "i",
            "1.0",
        ),
        (
            "j = -1\ntry: throw 1\nexcept:\n",
            "    repeat 2 as i: pass",
            "i",
            "i",
            "1.0",
        ),
        (
            "seen = []\nfor d of \"abc\" if d != \"b\":\n    j = -1\n",
            "    repeat 2 as i: seen.push(d + i)",
            "i",
            "seen",
            "[\"a0\",\"a1\",\"c0\",\"c1\"]",
        ),
        (
            "log = []\ndef f():\n    j = -1\n    defer:\n",
            "        repeat 2 as i: log.push(i)",
            "i",
            "    return 5\nr = f()\n[r, log, i]",
            "[5.0,[0.0,1.0],1.0]",
        ),
    ]);
}

#[test]
fn every_earlier_reading_carries_into_the_indexed_run() {
    for feature in [
        "n = 1\nok = (n is 1)\n",
        "xs = [n for n in [1, 2]]\n",
        "o = {q: 1, ys: [1, 2]}\no.p = .q + 1\n",
        "class K:\n    def m(self): return 1\nm = K().m()\n",
        "ys = [1, 2].filter(> 1)\n",
        "xs = [1\n2]\n",
        "xs = 1..<4\n",
        "o = {w 3}\n",
        "n = 1\nt = `${n is 1}`\n",
        "a = 1\nb = a + 1\ns = b |> why |> isolated\n",
        "class P\nP(a=1 b=2)\n",
        "c = exactly 1 x in [1, 2]: x > 1\n",
        "class N\na = N()\nb = N(next=a)\nq = b.next+\n",
        "grid = [[1, 2], [3, 4]]\ng = grid[1, 0]\n",
        "f = ([a, b]) -> a + b\n",
        "r = none x in [1]: x > 5\n",
    ] {
        let (indexed, manual) = same_line(
            &format!("{feature}j = -1\n"),
            "repeat 2 as i: pass",
            "i",
            "i",
        );
        assert_eq!(
            as_assignment(&indexed, &manual, &[("j", "i")]),
            "1.0",
            "{indexed}"
        );
    }
}

#[test]
fn mustache_groups_keep_the_accepted_runs() {
    let group = "{{ ((n) -> { repeat n as k: pass; return k })(3) }}";
    let quoted = format!("s = \"{group}\"\n");
    assert_eq!(evaluate(&format!("{quoted}s")), format!("\"{group}\""));
    let read = format!("{quoted}repeat 2 as i: x = i\n[s, x]");
    assert_eq!(loops(&parse(&read).unwrap()), 1);
    assert_eq!(evaluate(&read), format!("[\"{group}\",1.0]"));
    assert_eq!(
        evaluate("xs = [1]\ns = \"a{{ xs.length }}b\"\nrepeat 2 as i: xs.push(i)\n[s, xs]"),
        "[\"a3b\",[1.0,0.0,1.0]]"
    );
    for source in [
        "s = \"${((n) -> { repeat n as k: pass; return k })(3)}\"\ns",
        "s = \"${((n) -> { j = -1; repeat n: j += 1; k = j; pass; return k })(3)}\"\ns",
    ] {
        assert_eq!(evaluate(source), "\"0\"", "{source}");
    }
}

#[test]
fn nested_loops_and_failures_match_their_assignment_spellings() {
    for (indexed, manual, counters, expected) in [
        (
            "cells = []\nj = -1\nrepeat 2 as r:\n    j += 1\n    m = -1\n    repeat 3 as c: m += 1; cells.push(r * 10 + c)\n[cells, r, c]",
            "cells = []\nj = -1\nrepeat 2:\n    j += 1\n    r = j\n    m = -1\n    repeat 3: m += 1; c = m; cells.push(r * 10 + c)\n[cells, r, c]",
            &[("j", "r"), ("m", "c")][..],
            "[[0.0,1.0,2.0,10.0,11.0,12.0],1.0,2.0]",
        ),
        (
            "seen = []\nj = -1\nrepeat 2 as i:\n    j += 1\n    m = -1\n    repeat 2 as i: m += 1; seen.push(i)\n    seen.push(i)\n[seen, i]",
            "seen = []\nj = -1\nrepeat 2:\n    j += 1\n    i = j\n    m = -1\n    repeat 2: m += 1; i = m; seen.push(i)\n    seen.push(i)\n[seen, i]",
            &[("j", "i"), ("m", "i")][..],
            "[[0.0,1.0,1.0,0.0,1.0,1.0],1.0]",
        ),
        (
            "i = 9\nlog = []\nj = -1\ntry:\n    repeat 3 as i:\n        j += 1\n        log.push(i)\n        if i == 2: throw \"stop\"\ncatch: pass\n[i, log]",
            "i = 9\nlog = []\nj = -1\ntry:\n    repeat 3:\n        j += 1\n        i = j\n        log.push(i)\n        if i == 2: throw \"stop\"\ncatch: pass\n[i, log]",
            &[("j", "i")][..],
            "[9.0,[]]",
        ),
        (
            "n = 0\ni = \"before\"\nj = -1\ntry: repeat 3 as i: j += 1; n += 1; if i == 1: throw \"x\"\ncatch: pass\n[n, i]",
            "n = 0\ni = \"before\"\nj = -1\ntry: repeat 3: j += 1; i = j; n += 1; if i == 1: throw \"x\"\ncatch: pass\n[n, i]",
            &[("j", "i")][..],
            "[0.0,\"before\"]",
        ),
        (
            "x = 0\nj = -1\ntry: repeat 100001 as i: j += 1; x = i\ncatch: pass\nx",
            "x = 0\nj = -1\ntry: repeat 100001: j += 1; i = j; x = i\ncatch: pass\nx",
            &[("j", "i")][..],
            "0.0",
        ),
        (
            "x = 0\nj = -1\nrepeat 100001 as i: j += 1; x = i",
            "x = 0\nj = -1\nrepeat 100001: j += 1; i = j; x = i",
            &[("j", "i")][..],
            "TypeError: Repeat count is too large (line 3, column 1)",
        ),
        (
            "j = -1\nrepeat missing as i: j += 1",
            "j = -1\nrepeat missing: j += 1; i = j",
            &[("j", "i")][..],
            "ReferenceError: missing is not defined (line 2, column 1)",
        ),
        (
            "n = 0\nj = -1\nrepeat 3 as i: j += 1; n += 1; if i == 1: throw \"x\"",
            "n = 0\nj = -1\nrepeat 3: j += 1; i = j; n += 1; if i == 1: throw \"x\"",
            &[("j", "i")][..],
            "x (line 3, column 1)",
        ),
        (
            "i = \"before\"\nj = -1\nrepeat 2 as i:\n    j += 1\n    defer:\n        return i\n    throw \"x\"",
            "i = \"before\"\nj = -1\nrepeat 2:\n    j += 1\n    i = j\n    defer:\n        return i\n    throw \"x\"",
            &[("j", "i")][..],
            "\"before\"",
        ),
    ] {
        assert_eq!(
            as_assignment(indexed, manual, counters),
            expected,
            "{indexed}"
        );
    }
}

#[test]
fn every_pass_spends_the_steps_of_its_counter_spelling() {
    for (before, header, after) in [
        ("n = 0\nj = -1\n", "repeat 3 as i: n = n + i", "[n, i]"),
        (
            "def f(m):\n    t = 0\n    j = -1\n",
            "    repeat m as i: t = t + i",
            "    return t\nf(3)",
        ),
        (
            "n = 0\nrepeat 2:\n    j = -1\n",
            "    repeat 2 as i: n = n + i",
            "n",
        ),
    ] {
        let (indexed, manual) = same_line(before, header, "i", after);
        assert_eq!(steps(&indexed), steps(&manual), "{indexed}");
    }
}

#[test]
fn top_level_returns_end_the_program_as_their_counter_spellings_do() {
    assert_eq!(
        evaluate("n = 0\nrepeat 5 as i: n += i; if i == 3: return [n, i]\nn = 99"),
        "[6.0,3.0]"
    );
    assert_eq!(
        evaluate("n = 0\ni = -1\nrepeat 5: i += 1; n += i; if i == 3: return [n, i]\nn = 99"),
        "[6.0,3.0]"
    );
    assert_eq!(evaluate("{\n    repeat 2 as i: return i + 7\n}"), "7.0");
}

#[test]
fn each_caller_program_returns_what_its_counter_spelling_returns() {
    for (indexed, counted, expected) in [
        (
            "class Seat(n):\n    this.n = n\nrepeat 3 as i: Seat(i)\nSeat.map(s -> s.n)",
            "class Seat(n):\n    this.n = n\ni = -1\nrepeat 3: i += 1; Seat(i)\nSeat.map(s -> s.n)",
            "[0.0,1.0,2.0]",
        ),
        (
            "evens = []\nodds = []\nrepeat 5 as k:\n    if k % 2 == 0: evens.push(k)\n    else: odds.push(k)\n[evens, odds]",
            "evens = []\nodds = []\nk = -1\nrepeat 5:\n    k += 1\n    if k % 2 == 0: evens.push(k)\n    else: odds.push(k)\n[evens, odds]",
            "[[0.0,2.0,4.0],[1.0,3.0]]",
        ),
        (
            "cells = []\nrepeat 2 as r:\n    repeat 3 as c: cells.push(r * 10 + c)\ncells",
            "cells = []\nr = -1\nrepeat 2:\n    r += 1\n    c = -1\n    repeat 3: c += 1; cells.push(r * 10 + c)\ncells",
            "[0.0,1.0,2.0,10.0,11.0,12.0]",
        ),
        (
            "def triangle(n):\n    t = 0\n    repeat n as i: t += i + 1\n    return t\ntriangle(4)",
            "def triangle(n):\n    t = 0\n    i = -1\n    repeat n: i += 1; t += i + 1\n    return t\ntriangle(4)",
            "10.0",
        ),
        (
            "k = 2\nruns = 0\nrepeat k + 1 as i:\n    k = 10\n    runs += 1\n[runs, i, k]",
            "k = 2\nruns = 0\ni = -1\nrepeat k + 1:\n    i += 1\n    k = 10\n    runs += 1\n[runs, i, k]",
            "[3.0,2.0,10.0]",
        ),
        ("i = 7\nrepeat 0 as i: pass\ni", "i = 7\ni", "7.0"),
        (
            "i = 0\ny = i * 10\nrepeat 3 as i: pass\n[i, y]",
            "i = 0\ny = i * 10\ni = -1\nrepeat 3: i += 1\n[i, y]",
            "[2.0,20.0]",
        ),
        (
            "class Box(w):\n    this.marks = []\n    repeat w as k: this.marks.push(k * k)\nBox(4).marks",
            "class Box(w):\n    this.marks = []\n    k = -1\n    repeat w: k += 1; this.marks.push(k * k)\nBox(4).marks",
            "[0.0,1.0,4.0,9.0]",
        ),
        (
            "seen = []\nrepeat 2.7 as a: seen.push(a)\nrepeat \"3\" as b: seen.push(b)\nrepeat -1 as c: seen.push(c)\nseen",
            "seen = []\na = -1\nrepeat 2.7: a += 1; seen.push(a)\nb = -1\nrepeat \"3\": b += 1; seen.push(b)\nseen",
            "[0.0,1.0,0.0,1.0,2.0]",
        ),
        (
            "i = 9\nlog = []\ntry:\n    repeat 3 as i:\n        log.push(i)\n        if i == 2: throw \"stop\"\ncatch: pass\n[i, log]",
            "i = 9\nlog = []\ntry:\n    i = -1\n    repeat 3:\n        i += 1\n        log.push(i)\n        if i == 2: throw \"stop\"\ncatch: pass\n[i, log]",
            "[9.0,[]]",
        ),
        (
            "rates = [0.1, 0.2, 0.1]\nbalance = 100\nrepeat 3 as m: balance = balance * (1 + rates[m]) - 5\nbalance",
            "rates = [0.1, 0.2, 0.1]\nbalance = 100\nm = -1\nrepeat 3: m += 1; balance = balance * (1 + rates[m]) - 5\nbalance",
            "128.10000000000002",
        ),
        (
            "class Node(n):\n    this.n = n\nprev = null\nrepeat 3 as i:\n    node = Node(i)\n    node.prev = prev\n    prev = node\n[prev.n, prev.prev.n, prev.prev.prev.n]",
            "class Node(n):\n    this.n = n\nprev = null\ni = -1\nrepeat 3:\n    i += 1\n    node = Node(i)\n    node.prev = prev\n    prev = node\n[prev.n, prev.prev.n, prev.prev.prev.n]",
            "[2.0,1.0,0.0]",
        ),
    ] {
        assert_eq!(evaluate(indexed), expected, "{indexed}");
        assert_eq!(evaluate(counted), expected, "{counted}");
    }
}

#[test]
fn ordinary_names_that_read_like_words_are_names() {
    for word in [
        "value", "as", "is", "all", "every", "any", "until", "it", "none", "exactly", "first",
        "defer", "while", "enum", "except", "why", "print", "log", "_",
    ] {
        assert_eq!(
            evaluate(&format!("repeat 3 as {word}: x = {word}\nx")),
            "2.0",
            "{word}"
        );
    }
}

#[test]
fn spellings_that_never_form_a_header_keep_their_accepted_errors() {
    for (source, error) in [
        ("repeat 3 as: x = 1", "Unexpected ':' (line 1, column 14)"),
        ("repeat 3 as 4: x = 1", "Unexpected ':' (line 1, column 16)"),
        (
            "repeat 3 as i j: x = 1",
            "Unexpected ':' (line 1, column 18)",
        ),
        (
            "repeat 3 as this: x = 1",
            "Unexpected ':' (line 1, column 19)",
        ),
        (
            "repeat 3 as self: x = 1",
            "Unexpected ':' (line 1, column 19)",
        ),
        (
            "repeat 3 as true: x = 1",
            "Unexpected ':' (line 1, column 19)",
        ),
        (
            "repeat 3 as false: x = 1",
            "Unexpected ':' (line 1, column 20)",
        ),
        (
            "repeat 3 as null: x = 1",
            "Unexpected ':' (line 1, column 19)",
        ),
        (
            "repeat 3 as None: x = 1",
            "Unexpected ':' (line 1, column 19)",
        ),
        (
            "repeat 3 as undefined: x = 1",
            "Unexpected ':' (line 1, column 24)",
        ),
        (
            "repeat 3 as pass: x = pass",
            "Unexpected ':' (line 1, column 19)",
        ),
        (
            "repeat 3 as new: x = 1",
            "Unexpected ':' (line 1, column 18)",
        ),
        (
            "repeat 3 as if: x = 1",
            "Unexpected ':' (line 1, column 17)",
        ),
        (
            "repeat 3 as class: x = 1",
            "Expected a name but found ':' (line 1, column 20)",
        ),
        (
            "repeat 3 as def: x = 1",
            "Expected a name but found ':' (line 1, column 18)",
        ),
        (
            "repeat 3 as for: x = 1",
            "Expected a name but found ':' (line 1, column 18)",
        ),
        (
            "repeat 3 as try: x = 1",
            "Expected 'catch' after 'try' (line 2, column 1)",
        ),
        (
            "repeat 3 as i.j: x = 1",
            "Unexpected ':' (line 1, column 18)",
        ),
        (
            "repeat 3 as $C: x = 1",
            "Unexpected ':' (line 1, column 17)",
        ),
        (
            "repeat 3 as $C.n: x = 1",
            "Unexpected ':' (line 1, column 19)",
        ),
        (
            "repeat 3 as (i): x = 1",
            "Unexpected ':' (line 1, column 18)",
        ),
        (
            "repeat 3 as f(): x = 1",
            "Unexpected ':' (line 1, column 18)",
        ),
        (
            "repeat 3 as \"i\": x = 1",
            "Unexpected ':' (line 1, column 18)",
        ),
        (
            "repeat 3 as 1x: x = 1",
            "Unexpected ':' (line 1, column 17)",
        ),
        (
            "repeat 3 as assert: x = 1",
            "Expected ',' but found end of line (line 1, column 25)",
        ),
        (
            "repeat 3 as repeat: x = 1",
            "Expected 'until' after 'repeat' (line 2, column 1)",
        ),
        (
            "repeat 3 as lambda:\n    x = 1",
            "Unexpected end of line (line 2, column 5)",
        ),
        (
            "repeat 3 as assert:\n    x = 1",
            "Unexpected end of line (line 2, column 5)",
        ),
        (
            "n = 0\nrepeat as i:\n    n += 1\nuntil n > 2\nn",
            "Unexpected ':' (line 2, column 12)",
        ),
        (
            "repeat 0..<3 as i: x = i",
            "Unexpected ':' (line 1, column 20)",
        ),
        (
            "loop 3 as i: pass\nrepeat 2 as k: pass",
            "Unexpected ':' (line 1, column 14)",
        ),
        (
            "x 3 as i: pass\nrepeat 2 as k: pass",
            "Unexpected ':' (line 1, column 11)",
        ),
        (
            "repeat 3 of i: pass\nrepeat 2 as k: pass",
            "Unexpected keyword 'of' (line 1, column 13)",
        ),
        (
            "repeat 3 at i: pass\nrepeat 2 as k: pass",
            "Unexpected ':' (line 1, column 16)",
        ),
    ] {
        assert_eq!(
            syntax_error(&format!("{source}\n")),
            format!("SyntaxError: {error}"),
            "{source}"
        );
    }
}

#[test]
fn every_spelling_that_parsed_keeps_its_reading() {
    for (source, expected) in [
        (
            "repeat 3 as i: x\n",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
        (
            "repeat 3 as i: int\n",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
        (
            "x = 1\nrepeat 3 as suppose:\n    x = 2\n",
            "ReferenceError: repeat is not defined (line 2, column 1)",
        ),
        (
            "n = 0\nrepeat 3 as repeat:\n    n += 1\nuntil n > 2\nn\n",
            "ReferenceError: repeat is not defined (line 2, column 1)",
        ),
        (
            "repeat 3 as try:\n    x = 1\ncatch:\n    x = 2\n",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
        (
            "repeat 3 as i: x; y = 2\n",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
        (
            "repeat 3 as i: x\n    y = 2\n",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
        (
            "x = 1\nrepeat 3 as every suppose:\n    x = 2\n",
            "ReferenceError: repeat is not defined (line 2, column 1)",
        ),
        (
            "def f():\n    repeat 3 as i: x\nf()\n",
            "ReferenceError: repeat is not defined (line 3, column 1)",
        ),
        (
            "repeat n + 1 as i: x\n",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
        (
            "repeat 3 as i: x",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
        (
            "repeat 3 as lambda: x = 1",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
        (
            "repeat 3 as suppose: x = 1",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
        (
            "repeat 3 as i\n    x = i\n",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
        (
            "repeat 3 as i x = i\n",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
        (
            "repeat 3 as i\n",
            "ReferenceError: repeat is not defined (line 1, column 1)",
        ),
        ("as = 5\nas + 1\n", "6.0"),
        ("repeat = 2\nrepeat * 3\n", "6.0"),
        (
            "try:\n    throw 4\nexcept Exception as e:\n    x = e\nx\n",
            "4.0",
        ),
        (
            "x = 3 as i\nx\n",
            "ReferenceError: as is not defined (line 1, column 7)",
        ),
        ("n = 0\nrepeat 3: n += 2\nn\n", "6.0"),
        ("n = 0\nrepeat: n += 1\nuntil n > 2\nn\n", "3.0"),
        ("\"ab\".repeat(2)\n", "\"abab\""),
        (
            "repeat: int\n",
            "ReferenceError: Missing definition (line 1, column 1)",
        ),
        ("def repeat(n) => n * 2\nrepeat(4)\n", "8.0"),
    ] {
        let statements = parse(source).unwrap_or_else(|error| panic!("{source}: {error}"));
        assert_eq!(loops(&statements), 0, "{source}");
        assert!(Runtime::check(source).is_ok(), "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    for (source, expected) in [
        (
            "y = 0\nrepeat 2 as k: y = y + k + 1\nrepeat 3 as i: x",
            "ReferenceError: repeat is not defined (line 3, column 1)",
        ),
        (
            "repeat 2 as k: y = k\nx = 1\nrepeat 3 as suppose:\n    x = 2\n",
            "ReferenceError: repeat is not defined (line 3, column 1)",
        ),
        (
            "repeat 2 as k: y = k\nn = 0\nrepeat 3 as repeat:\n    n += 1\nuntil n > 2\n",
            "ReferenceError: repeat is not defined (line 3, column 1)",
        ),
        (
            "repeat 2 as k: y = k\nrepeat 3 as try:\n    x = 1\ncatch:\n    x = 2\n",
            "ReferenceError: repeat is not defined (line 2, column 1)",
        ),
        (
            "repeat 2 as k: y = k\nrepeat 3 as i\n    x = i\n",
            "ReferenceError: repeat is not defined (line 2, column 1)",
        ),
    ] {
        let statements = parse(source).unwrap_or_else(|error| panic!("{source}: {error}"));
        assert_eq!(loops(&statements), 1, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    assert_eq!(
        evaluate("repeat 3 as i: $C"),
        "ReferenceError: C is not defined (line 1, column 1)"
    );
    assert_eq!(
        evaluate("repeat 3: $C"),
        "ReferenceError: C is not defined (line 1, column 1)"
    );
}

#[test]
fn malformed_loops_report_the_further_error_and_a_tie_keeps_the_accepted_one() {
    for (source, error) in [
        (
            "repeat 3 as i:\nx = 1",
            "Expected an indented block but found identifier 'x' (line 2, column 1)",
        ),
        (
            "repeat 3 as i:\n",
            "Expected an indented block but found end of input (line 2, column 1)",
        ),
        ("repeat 3 as i:", "Unexpected ':' (line 1, column 15)"),
        (
            "repeat 3 as i:\n    # nothing\n",
            "Expected an indented block but found end of input (line 3, column 1)",
        ),
        (
            "repeat 3 as i:\n    # nothing",
            "Expected an indented block but found end of input (line 2, column 14)",
        ),
        (
            "repeat 3 as i: x = i\n)",
            "Unexpected ')' (line 2, column 2)",
        ),
        ("repeat 3: x = 1\n)", "Unexpected ')' (line 2, column 2)"),
        (
            "repeat 3 as i: x = i\n)\n",
            "Unexpected ')' (line 2, column 1)",
        ),
        ("repeat 3 as i: x = )", "Unexpected ')' (line 1, column 21)"),
        (
            "repeat 3 as i: x = )\n",
            "Unexpected ')' (line 1, column 20)",
        ),
        (
            "repeat 3 as i:\n    x = )",
            "Unexpected ')' (line 2, column 10)",
        ),
        ("repeat 3 as i: x )\n", "Unexpected ')' (line 1, column 18)"),
        (
            "repeat 3 as i:: x = 1\n",
            "Unexpected ':' (line 1, column 17)",
        ),
        (
            "repeat 2 as i: x = i\nrepeat 2 as k: )\n",
            "Unexpected ')' (line 2, column 16)",
        ),
        ("repeat 3: )\n", "Unexpected ')' (line 1, column 11)"),
        ("repeat 3: )", "Unexpected ')' (line 1, column 12)"),
        ("repeat 3 as i: )\n", "Unexpected ':' (line 1, column 16)"),
        (
            "repeat 3 as i: )\nx = 1",
            "Unexpected ':' (line 1, column 16)",
        ),
        (
            "{\n    repeat 3 as i: )\n}\n",
            "Unexpected ':' (line 2, column 20)",
        ),
        ("repeat 3 as i: )", "Unexpected ')' (line 1, column 17)"),
        ("repeat 3:;\n", "Unexpected ';' (line 1, column 10)"),
        ("repeat 3 as i:;\n", "Unexpected ':' (line 1, column 15)"),
        ("repeat 3 as i:;", "Unexpected ';' (line 1, column 16)"),
        (
            "repeat 3: else\n",
            "Unexpected keyword 'else' (line 1, column 11)",
        ),
        (
            "repeat 3 as i: else\n",
            "Unexpected ':' (line 1, column 16)",
        ),
        (
            "repeat 3 as i: else",
            "Unexpected keyword 'else' (line 1, column 20)",
        ),
    ] {
        assert_eq!(
            syntax_error(source),
            format!("SyntaxError: {error}"),
            "{source}"
        );
    }
}

#[test]
fn assertion_coverage_visits_the_count_and_the_body() {
    let source = "n = 0\nrepeat [assert(n, 0)].length + 1 as i:\n    assert(i < 2, true)\n    repeat 1 as k: assert(k, 0)\nn";
    let statements = parse(source).unwrap();
    assert_eq!(
        common::assertions::protected_assertions(&statements).len(),
        3
    );
    let mut runtime = Runtime::new();
    runtime.run(source).unwrap();
    assert!(runtime.take_assertions().is_empty());
    assert_eq!(runtime.assertions_run(), 5);
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-indexed-repeat-loops-{label}-{}.nuc",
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

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap()
}

#[test]
fn files_checks_graphs_and_repl_sessions_run_indexed_loops() {
    let file = SourceFile::new("file");
    let program = "n = 0\nrepeat 3 as i: n = n + i\n[n, i]";
    let counted = file.run(program, &["--json"]);
    assert!(counted.status.success(), "{counted:?}");
    assert!(counted.stderr.is_empty(), "{counted:?}");
    assert_eq!(text(counted.stdout), "[3.0,2.0]\n");
    let plain = file.run(program, &[]);
    assert!(plain.status.success(), "{plain:?}");
    assert_eq!(text(plain.stdout), "3,2\n");
    let checked = file.run(program, &["--check"]);
    assert!(checked.status.success(), "{checked:?}");
    assert!(
        checked.stdout.is_empty() && checked.stderr.is_empty(),
        "{checked:?}"
    );
    let graph = text(file.run(program, &["--json", "--graph"]).stdout);
    assert!(graph.contains("  n [variable]"), "{graph}");
    assert!(!graph.contains("  i ["), "{graph}");
    assert!(!graph.contains("repeat"), "{graph}");
    let block = text(
        file.run(
            "n = 0\n{\n    repeat 2 as i: n = n + i + 1\n}\nn",
            &["--graph"],
        )
        .stdout,
    );
    assert!(
        block.contains("  block(repeat(2 as i){n=n+i+1}) [block]"),
        "{block}"
    );
    for (source, options, error) in [
        (
            "n = 0\nrepeat 100001 as i: n = i",
            &["--json"][..],
            "TypeError: Repeat count is too large (line 2, column 1)\n",
        ),
        (
            "repeat 3 as i:\nn = 1",
            &["--check"][..],
            "SyntaxError: Expected an indented block but found identifier 'n' (line 2, column 1)\n",
        ),
        (
            "repeat 3 as i: )\n",
            &["--check"][..],
            "SyntaxError: Unexpected ':' (line 1, column 16)\n",
        ),
    ] {
        let failed = file.run(source, options);
        assert!(!failed.status.success(), "{failed:?}");
        assert_eq!(text(failed.stderr), error, "{source}");
    }
    let session = "n = 0\nrepeat 3 as i:\n    n = n + i\n\nn\nrepeat 2 as k: n = n + k\nn\nk\nrepeat 3 as i: x\n.exit\n";
    for (options, expected) in [
        (&["--plain"][..], "0\nnull\n3\nnull\n4\n1\n"),
        (
            &["--plain", "--json"][..],
            "0.0\nnull\n3.0\nnull\n4.0\n1.0\n",
        ),
        (&["--json"][..], "0.0\nnull\n3.0\nnull\n4.0\n1.0\n"),
    ] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            assert!(output.status.success(), "{output:?}");
            let stdout = text(output.stdout);
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            assert_eq!(
                text(output.stderr),
                "ReferenceError: repeat is not defined (line 1, column 1)\n"
            );
        }
    }
}

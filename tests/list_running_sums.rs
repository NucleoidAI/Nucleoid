mod common;

use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid lists the running totals of a list with cumsum",
    "Nucleoid lists the running totals of a class population in population order with cumsum",
    "Nucleoid applies cumsum in a class level rule and rolls back a receiver that is not a list",
];
const REFERENCE_TITLE: &str =
    "Nucleoid lists the running totals of every row of a grid with cumsum";
const README_TITLE: &str = "Cumsum keeps the balance after every payment live";
const EXAMPLES_TITLE: &str = "Cumsum keeps the crates loaded after every delivery live";
const SELECTOR_ERROR: &str = "cumsum expects a function";
const CARRIED: &str = "reduce((a, x) -> a.concat(a.slice(-1).concat([x]).sum()), [])";

const COUNTERPARTS: [(&str, &str, &str, usize); 6] = [
    (
        SPEC_TITLES[0],
        "moves.cumsum()",
        "[moves[:n].sum() for n in 1..=moves.length]",
        1,
    ),
    (
        SPEC_TITLES[1],
        "Leg.cumsum(leg -> leg.km)",
        "[Leg[:n].sum(.km) for n in 1..=Leg.length]",
        1,
    ),
    (
        SPEC_TITLES[2],
        "$Account.moves.cumsum()",
        ".moves.reduce((a, x) -> a.concat(a.slice(-1).concat([x]).sum()), [])",
        1,
    ),
    (
        REFERENCE_TITLE,
        "grid.map(row -> row.cumsum())",
        "[row.reduce((a, x) -> a.concat(a.slice(-1).concat([x]).sum()), []) for row in grid]",
        1,
    ),
    (
        README_TITLE,
        "moves.cumsum()",
        "[moves[:n].sum() for n in 1..=moves.length]",
        1,
    ),
    (
        EXAMPLES_TITLE,
        "Delivery.cumsum(d -> d.crates)",
        "[Delivery[:n].sum(.crates) for n in 1..=Delivery.length]",
        1,
    ),
];

const TOKENS: [(&str, usize, usize); 6] = [
    (SPEC_TITLES[0], 63, 79),
    (SPEC_TITLES[1], 56, 69),
    (SPEC_TITLES[2], 109, 140),
    (REFERENCE_TITLE, 71, 102),
    (README_TITLE, 42, 58),
    (EXAMPLES_TITLE, 57, 70),
];

const ITEMS: [&str; 22] = [
    "0",
    "1",
    "-2.5",
    "0.1",
    "0.2",
    "1e308",
    "-0",
    "1 / 0",
    "-1 / 0",
    "null",
    "true",
    "false",
    "\"3\"",
    "\" 4 \"",
    "\"\"",
    "\"x\"",
    "[]",
    "[5]",
    "[1, 2]",
    "{a: 1}",
    "o.missing",
    "Date(7)",
];

const NEAR_MISSES: [&str; 10] = [
    "cumSum",
    "Cumsum",
    "cumulativeSum",
    "cumulative_sum",
    "runningSum",
    "runningReduce",
    "runningFold",
    "scan",
    "accumulate",
    "prefixSum",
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

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn cumsum_calls(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("property: \"cumsum\" }, arguments: ")
        .count()
}

fn declares_cumsum_member(source: &str) -> bool {
    let written = format!("{:?}", tree(source));
    written.contains("name: Some(\"cumsum\")")
        || written.contains("(\"cumsum\", ")
        || written.contains("property: \"cumsum\" }, value: ")
}

fn calls_cumsum(source: &str) -> bool {
    cumsum_calls(source) > 0 && !declares_cumsum_member(source)
}

fn counterpart(title: &str, source: &str) -> String {
    let mut spelled = source.to_string();
    for (owner, written, accepted, count) in COUNTERPARTS {
        if owner == title {
            assert_eq!(
                spelled.matches(written).count(),
                count,
                "{title}: {written}"
            );
            spelled = spelled.replace(written, accepted);
        }
    }
    spelled
}

fn tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap()
        .into_iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn program(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn integral(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => json!(float as i64),
            _ => serde_json::Value::Number(number),
        },
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().map(integral).collect())
        }
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, integral(value)))
                .collect(),
        ),
        other => other,
    }
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => {
            let json = runtime.serialize_json(&value).unwrap();
            Ok(integral(serde_json::from_str(&json).unwrap()))
        }
        Err(error) => Err(error.to_string()),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    let json = runtime.serialize_json(&value).unwrap();
    integral(serde_json::from_str(&json).unwrap())
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = Runtime::new()
        .run(source)
        .expect_err(&format!("{source} raises"));
    (error.kind(), error.message(), error.position())
}

#[test]
fn only_the_new_cases_call_cumsum_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut calls = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(calls_cumsum(&case.source), new, "{}", case.title);
        assert!(!declares_cumsum_member(&case.source), "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        calls += cumsum_calls(&case.source);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        run_checked(case, count);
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
    assert_eq!(written, 6);
    assert_eq!(calls, 6);
    assert_eq!(assertions, 8);
    assert_eq!(cases, 1841);
}

#[test]
fn the_audit_finds_every_cumsum_call_and_no_declared_member() {
    for source in [
        "xs.cumsum()",
        "Leg.cumsum(l -> l.km)",
        "f(x).cumsum()",
        "$C.xs.cumsum()",
        "[1, 2].cumsum()",
        "`${xs.cumsum()} totals`",
        "f\"{xs.cumsum()} totals\"",
        "t = c ? xs.cumsum() : 0",
        "ys.map(y -> y.xs.cumsum())",
        "xs.cumsum.length\nh.cumsum()",
        "xs.cumsum(f, 9)",
        "xs.reverse().cumsum()",
        "xs.cumsum().filter(x -> x > 1)",
    ] {
        assert!(calls_cumsum(source), "{source}");
    }
    for source in [
        "xs.sum()",
        "xs.cumsum",
        "cumsum(xs)",
        "cumsum = xs.length",
        "\"xs.cumsum()\"",
        "# xs.cumsum()\nx = 1",
        "xs.cumSum()",
        "xs.Cumsum()",
        "x is cumsum",
        "class B:\n    def cumsum() => 1\nB().cumsum()",
        "o = {cumsum: () => 1}\no.cumsum()",
        "o = {}\no.cumsum = x -> x\no.cumsum(2)",
        "def cumsum(g) => g\ncumsum([1])",
    ] {
        assert!(!calls_cumsum(source), "{source}");
    }
    assert_eq!(cumsum_calls("[xs.cumsum(), ys.cumsum(f), z.zip(xs)]"), 2);
    assert_eq!(cumsum_calls("xs.cumsum().cumsum()"), 2);
}

#[test]
fn every_new_case_gives_what_its_accepted_counterpart_gives() {
    let documents = documents();
    let mut rewrites = 0;
    for (title, case_tokens, accepted_tokens) in TOKENS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == title)
            .unwrap_or_else(|| panic!("{title} is in its document"));
        let spelled = counterpart(title, &case.source);
        assert_eq!(cumsum_calls(&spelled), 0, "{title}");
        rewrites += cumsum_calls(&case.source);
        assert_eq!(
            (tokens(&program(&case.source)), tokens(&program(&spelled))),
            (case_tokens, accepted_tokens),
            "{title}"
        );
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            assertions,
            common::assertions::protected_assertions(&tree(&spelled)),
            "{title}"
        );
        let original = common::Case {
            title: title.to_string(),
            source: spelled,
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions.len()),
            run_checked(&original, assertions.len()),
            "{title}"
        );
    }
    assert_eq!(rewrites, 6);
}

#[test]
fn the_new_cases_stand_after_nuc_207_and_before_nuc_200() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid applies binder groups in class level rules and rolls back a failed statement",
            "Nucleoid throws from the right of a nullish coalescing and keeps a lookup live",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid quantifies over several binder groups at once",
            "Nucleoid throws from the else branch of an expression bodied function",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Binder groups stop a moving sensor in an armed zone",
            "Throw expressions reject a parcel packing that has no fee",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Binder groups find the teams whose members can work every shift",
            "Throw expressions keep empty shifts out of the hours total",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} is in its document"))
        };
        let positions: Vec<usize> = own.iter().map(|title| position(title)).collect();
        assert!(positions.windows(2).all(|pair| pair[0] + 1 == pair[1]));
        assert_eq!(position(previous) + 1, positions[0], "{}", own[0]);
        assert_eq!(positions[positions.len() - 1] + 1, position(following));
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### List and population running sums\n\n```\n")
        .expect("the language reference documents cumsum");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[[1,3,6],[4,9,15],[0,1,1]]"));
    for line in [
        "items.cumsum()  Name.cumsum(selector)  live running totals; the last is the sum (NUC 208)",
        "`repeat(count)` ([NUC 197](nuc-0197.md)), `cumsum()` and `cumsum(selector)` ([NUC 208](nuc-0208.md)),",
        "[list and population running sums](../nucleoid.spec.md#list-and-population-running-sums)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let repetition = reference
        .find("\n### List and population repetition\n")
        .unwrap();
    let running = reference
        .find("\n### List and population running sums\n")
        .unwrap();
    let stepped = reference.find("\n### Stepped slices\n").unwrap();
    assert!(repetition < running && running < stepped);
    assert!(include_str!("../FEATURES.md").contains("[NUC 208](docs/nuc-0208.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 208](nuc-0208.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (before, contract) = specification
        .split_once("\n## List and population running sums\n")
        .expect("the specification states cumsum");
    assert!(before.contains("\n## List and population repetition\n"));
    let (contract, after) = contract.split_once("\n## ").unwrap();
    assert!(after.starts_with("Stepped slices\n"));
    for title in [SPEC_TITLES[0], SPEC_TITLES[2]] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 208](docs/nuc-0208.md)",
        "`TypeError(\"cumsum expects a function\")`",
        "`[xs[:n].sum() for n in 1..=xs.length]`",
        "`xs.runningSum(...)`",
        "`tests/list_running_sums.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

#[test]
fn every_total_is_the_sum_of_its_prefix() {
    let mut compared = 0;
    for length in 0..5_usize {
        for start in 0..ITEMS.len() {
            let items: Vec<&str> = (0..length)
                .map(|offset| ITEMS[(start + offset * 5) % ITEMS.len()])
                .collect();
            let list = format!("[{}]", items.join(", "));
            let source = format!(
                "o = {{}}\nxs = {list}\n[xs.cumsum(), [xs[:n].sum() for n in 1..=xs.length], xs.{CARRIED}, xs.cumsum(v -> v), xs.cumsum().length, xs.cumsum().at(-1) ?? 0, xs.sum() ?? 0]"
            );
            let value = outcome(&source).unwrap_or_else(|error| panic!("{source}: {error}"));
            let serde_json::Value::Array(parts) = value else {
                panic!("{source}");
            };
            assert_eq!(parts[0], parts[1], "{source}");
            assert_eq!(parts[0], parts[2], "{source}");
            assert_eq!(parts[0], parts[3], "{source}");
            assert_eq!(parts[4], json!(length), "{source}");
            assert_eq!(parts[5], parts[6], "{source}");
            compared += 1;
        }
    }
    assert_eq!(compared, 5 * ITEMS.len());
}

#[test]
fn totals_add_left_to_right_and_undefined_stays_to_the_end() {
    for (source, expected) in [
        ("[3, 1, 4].cumsum()", json!([3, 4, 8])),
        ("[].cumsum()", json!([])),
        (
            "[0.1, 0.2, 0.3].cumsum()",
            json!([0.1, 0.30000000000000004, 0.6000000000000001]),
        ),
        ("[1, null, 2].cumsum()", json!([1, 1, 3])),
        ("o = {}\n[1, o.missing, 2].cumsum()", json!([1, null, null])),
        ("o = {}\n[o.missing, 2].cumsum()", json!([null, null])),
        (
            "[1, \"2\", true, false, \"\", [3], []].cumsum()",
            json!([1, 3, 4, 4, 4, 7, 7]),
        ),
        ("[1, \"x\", 2].cumsum()[0]", json!(1)),
        (
            "t = [1, \"x\", 2].cumsum()\n[Number.isNaN(t[1]), Number.isNaN(t[2])]",
            json!([true, true]),
        ),
        ("[1e308, 1e308, -1e308].cumsum()[2] == 1 / 0", json!(true)),
        ("1 / [-0].cumsum()[0] > 0", json!(true)),
        ("o = {}\nt = [1, o.missing]\nt.cumsum().length", json!(2)),
        (
            "o = {}\nt = [1, o.missing].cumsum()\n[typeof t[0], typeof t[1]]",
            json!(["number", "undefined"]),
        ),
        ("[\"ab\", \"c\"].cumsum(w -> w.length)", json!([2, 3])),
        ("[[1, 2], [3]].cumsum(r -> r.sum())", json!([3, 6])),
        ("[1, 2, 3].cumsum().cumsum()", json!([1, 4, 10])),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn a_selector_runs_once_per_item_with_only_the_item() {
    assert_eq!(
        outcome(
            "seen = []\ndef f(item, pos):\n    seen.push([item, pos])\n    return item * 2\n[[4, 5, 6].cumsum(f), seen]"
        ),
        Ok(json!([[8, 18, 30], [[4, null], [5, null], [6, null]]]))
    );
    assert_eq!(
        outcome(
            "seen = []\no = {}\nt = [1, 2, 3].cumsum(v -> seen.push(v) && (v == 2 ? o.missing : v))\n[t, seen]"
        ),
        Ok(json!([[1, null, null], [1, 2, 3]]))
    );
    for source in [
        "[].cumsum(5)",
        "[1].cumsum(null)",
        "[1].cumsum(\"f\")",
        "[1].cumsum({})",
        "class C\nC.cumsum(1)",
    ] {
        let (kind, message, _) = failure(source);
        assert_eq!(
            (kind, message.as_str()),
            (ErrorKind::Type, SELECTOR_ERROR),
            "{source}"
        );
    }
}

#[test]
fn arguments_are_evaluated_once_left_to_right_after_the_receiver_and_ignored() {
    for (source, expected) in [
        (
            "marks = []\nxs = [1, 2]\n[xs.cumsum(v -> v, marks.push(1), marks.push(2)), marks]",
            json!([[1, 3], [1, 2]]),
        ),
        (
            "xs = [1, 2]\n[xs.cumsum(v -> v * xs.push(3)), xs]",
            json!([[3, 11], [1, 2, 3, 3]]),
        ),
        (
            "marks = []\nn = null\nn.cumsum(marks.push(1))\nmarks.length",
            json!(0),
        ),
        ("n = null\nn.cumsum()", json!(null)),
        ("n = null\ntypeof n.cumsum()", json!("undefined")),
        ("o = {}\no.xs.cumsum()", json!(null)),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    for source in [
        "xs = [1, 2]\nxs.cumsum(missing)",
        "xs = []\nxs.cumsum(v -> v, missing)",
        "class C\nC.cumsum(missing)",
    ] {
        assert_eq!(
            failure(source),
            (
                ErrorKind::Reference,
                "missing is not defined".to_string(),
                Some(Position::new(2, 1))
            ),
            "{source}"
        );
    }
}

#[test]
fn declarations_and_class_level_rules_stay_live_and_roll_back() {
    for (source, expected) in [
        (
            "xs = [1, 2]\nt = xs.cumsum()\nxs.push(3)\nxs.pop()\nxs.push(5)\nt",
            json!([1, 3, 8]),
        ),
        (
            "k = 2\nxs = [1, 2]\nt = xs.cumsum(v -> v * k)\nk = 10\nt",
            json!([10, 30]),
        ),
        (
            "class P\na = P(v=1)\nP(v=2)\nt = P.cumsum(p -> p.v)\na.v = 5\nP(v=1)\nt",
            json!([5, 7, 8]),
        ),
        (
            "class Row\n$Row.totals = $Row.cells.cumsum()\nr = Row(cells=[1, 2])\nr.cells.push(3)\nr.totals",
            json!([1, 3, 6]),
        ),
        (
            "class Row\nRow(cells=[1, 2])\n$Row.last = $Row.cells.cumsum().at(-1)\nRow(cells=[4])\nRow.map(r -> r.last)",
            json!([3, 4]),
        ),
        (
            "def checked(v):\n    if v > 9: throw \"BIG\"\n    return v\nxs = [1, 2]\nt = xs.cumsum(checked)\ntry: xs.push(50) catch e: e\n[xs, t]",
            json!([[1, 2], [1, 3]]),
        ),
        (
            "class A\nb = A(moves=[3])\n$A.balances = $A.moves.cumsum()\ntry: b.moves = 4 catch: 0\n[b.moves, b.balances]",
            json!([[3], [3]]),
        ),
        (
            "xs = [4, 8]\nsnap = xs.value.cumsum()\nlive = xs.cumsum()\nxs.push(16)\n[snap, live]",
            json!([[4, 12], [4, 12, 28]]),
        ),
        (
            "xs = [4, 8]\nlive = xs.cumsum()\nwhatif = suppose xs.push(1): xs.cumsum()\n[whatif, live, xs.length]",
            json!([[4, 12, 13], [4, 12], 2]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    let mut runtime = Runtime::new();
    runtime.run("xs = [1, 2]\nt = xs.cumsum()").unwrap();
    for (source, expected) in [
        ("(why t)[0].rule", json!("t = xs.cumsum()")),
        ("(why t)[0].from", json!(["xs"])),
        ("(affects xs)[0].rule", json!("t = xs.cumsum()")),
    ] {
        assert_eq!(outcome_in(&mut runtime, source), Ok(expected), "{source}");
    }
}

#[test]
fn a_class_population_is_a_receiver_and_its_instances_keep_their_members() {
    for (source, expected) in [
        ("class C\nC.cumsum()", json!([])),
        (
            "class C:\n    def cumsum() => 7\nC(v=1)\nC(v=2)\n[C.cumsum(c -> c.v), C().cumsum()]",
            json!([[1, 3], 7]),
        ),
        ("class C\nC(v=4)\nk = C\nk.cumsum(c -> c.v)", json!([4])),
        (
            "class C\nC(v=4)\nC(v=1)\nC[-1:].cumsum(c -> c.v)",
            json!([1]),
        ),
        ("class C\nc = C(cumsum=3)\nc.cumsum", json!(3)),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn only_calls_on_lists_and_populations_change() {
    let mut runtime = Runtime::new();
    runtime
        .run("xs = [1, 2]\no = {cumsum: x -> x + 1}\nclass B\nb = B()\nf = x -> x\nd = Date(0)\nobj = {a: 1}")
        .unwrap();
    for (source, expected) in [
        ("xs.cumsum", Ok(json!(null))),
        ("typeof xs.cumsum", Ok(json!("undefined"))),
        (
            "xs[\"cumsum\"]()",
            Err("TypeError: xs[\"cumsum\"] is not a function (line 1, column 1)"),
        ),
        ("o.cumsum(1)", Ok(json!(2))),
        ("typeof b.cumsum()", Ok(json!("undefined"))),
        ("typeof obj.cumsum()", Ok(json!("undefined"))),
        ("x = 1\nx is cumsum", Ok(json!("cumsum"))),
        (
            "\"ab\".cumsum()",
            Err("TypeError: ab.cumsum is not a function (line 1, column 1)"),
        ),
        (
            "(5).cumsum()",
            Err("TypeError: number.cumsum is not a function (line 1, column 1)"),
        ),
        (
            "true.cumsum()",
            Err("TypeError: boolean.cumsum is not a function (line 1, column 1)"),
        ),
        (
            "f.cumsum()",
            Err("TypeError: function.cumsum is not a function (line 1, column 1)"),
        ),
        (
            "d.cumsum()",
            Err("TypeError: Date.cumsum is not a function (line 1, column 1)"),
        ),
        (
            "Math.cumsum([1, 2])",
            Err("TypeError: Math.cumsum is not a function (line 1, column 1)"),
        ),
        (
            "cumsum([1, 2])",
            Err("ReferenceError: cumsum is not defined (line 1, column 1)"),
        ),
        ("xs.sum()", Ok(json!(3))),
    ] {
        assert_eq!(
            outcome_in(&mut runtime, source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    for (source, expected) in [
        ("cumsum = 3\ncumsum + 1", json!(4)),
        ("def cumsum(x) => x * 2\ncumsum(4)", json!(8)),
        ("p = {cumsum: 5}\np.cumsum", json!(5)),
        ("q = {}\nq.cumsum = 2\nq.cumsum", json!(2)),
        ("cumsum = [1, 2]\ncumsum.cumsum()", json!([1, 3])),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    assert_eq!(failure("ys = [1]\ncumsum of ys").0, ErrorKind::Syntax);
    for name in NEAR_MISSES {
        for (receiver, label) in [("xs", "xs"), ("B", "B"), ("[3]", "[3]")] {
            let error = runtime.run(&format!("{receiver}.{name}()")).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Type, "{receiver}.{name}");
            assert_eq!(
                error.message(),
                format!("{label}.{name} is not a function"),
                "{receiver}.{name}"
            );
        }
    }
}

#[test]
fn calls_render_as_written_and_read_back_as_the_same_tree() {
    for template in [
        "t = xs.cumsum()",
        "t = Leg.cumsum(.km)",
        "$C.totals = $C.xs.cumsum()",
        "f(xs.cumsum(), [ys.cumsum(g)])",
        "t = xs.reverse().cumsum()",
    ] {
        let written = tree(template);
        let rendered = generate_all(&written);
        assert!(rendered.contains(".cumsum("), "{rendered}");
        assert_eq!(
            cumsum_calls(&rendered),
            cumsum_calls(template),
            "{template}"
        );
        assert_eq!(tree(&rendered), written, "{rendered}");
    }
    assert_eq!(
        generate_all(&tree("t = Leg.cumsum(l -> l.km)")),
        "t=Leg.cumsum(function())"
    );
    let statements = tree("xs.cumsum()");
    let [Stmt::Expression(Expr::Call { callee, arguments })] = statements.as_slice() else {
        panic!("cumsum parses as one call");
    };
    let Expr::Member { object, property } = callee.as_ref() else {
        panic!("cumsum is a member call");
    };
    assert_eq!(**object, Expr::Identifier("xs".to_string()));
    assert_eq!(property, "cumsum");
    assert!(arguments.is_empty());
    assert_eq!(
        tokenize("xs.cumsum()")
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect::<Vec<_>>(),
        vec![
            Token::Identifier("xs".to_string()),
            Token::Dot,
            Token::Identifier("cumsum".to_string()),
            Token::LeftParen,
            Token::RightParen,
            Token::Eof,
        ]
    );
}

#[test]
fn large_lists_total_through_the_public_api() {
    let source = "xs = [0, 1, 2, 3, 4, 5, 6].repeat(2000)\nt = xs.cumsum()\n[t.length, t.at(-1), t.at(-1) == xs.sum(), t[6], t[13]]";
    assert_eq!(outcome(source), Ok(json!([14000, 42000, true, 21, 42])));
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.208.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut calls = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-208-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(calls_cumsum(&record.code), "{}", record.id);
        calls += cumsum_calls(&record.code);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        let value = run_checked(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        );
        let expected: serde_json::Value =
            serde_json::from_str(record.returns.as_deref().unwrap()).unwrap();
        assert_eq!(value, integral(expected), "{}", record.id);
    }
    assert_eq!(calls, 12);
}

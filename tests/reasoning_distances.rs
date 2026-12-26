mod common;
#[path = "reasoning_distances/extremes.rs"]
mod extremes;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::{NodeKey, ShapeKey};
use nucleoid::lang::ast::generator::generate;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, parse, parse_expression};
use nucleoid::reasoning::Stage;
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;
use serde_json::Value as Json;

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid ranks the steps of an explanation with distances",
    "Nucleoid measures how far a change travels with distances",
    "Nucleoid gives each instance the distances of its own explanation",
    "Nucleoid restores reasoning distances after failed updates",
];
const REFERENCE_TITLE: &str = "Nucleoid keeps reasoning distances live";
const README_TITLE: &str = "Distances tell an alarm's direct causes from the readings behind them";
const EXAMPLES_TITLE: &str = "Distances show how far a delay travels through a build schedule";

const CHAIN: &str = "a = 1\nb = a + 2\nc = b * 2\n";
const ORDER: &str =
    "price = 4\nqty = 3\nsubtotal = price * qty\ntax = subtotal / 10\ntotal = subtotal + tax\n";
const LATTICE: &str = "base = 1\nleft = base + 1\nright = base * 2\nmid = left + right\nlong = mid + 1\ntop = long + base\nside = 9\nfar = top + side\ntwin = left * right\n";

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
                "layers = total |> why |> distances",
                "def dist(n) => n == \"total\" ? 0 : n in (total |> why |> depth(1) |> nodes) ? 1 : n in (total |> why |> depth(2) |> nodes) ? 2 : 3\nlayers = (total |> why |> nodes).map(dist)",
            ),
            (
                "facts = why total |> stated |> distances",
                "facts = (why total |> stated |> nodes).map(dist)",
            ),
        ],
        before: 214,
        after: 152,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        rewrites: &[
            (
                "reach = demand |> affects |> distances",
                "reach = (demand |> affects).map(s -> s.node in (demand |> affects |> depth(1) |> nodes) ? 1 : s.node in (demand |> affects |> depth(2) |> nodes) ? 2 : s.node in (demand |> affects |> depth(3) |> nodes) ? 3 : 4)",
            ),
            (
                "spread = affects orders |> distances",
                "spread = (affects orders).map(s -> s.node in (orders |> affects |> depth(1) |> nodes) ? 1 : s.node in (orders |> affects |> depth(2) |> nodes) ? 2 : 3)",
            ),
        ],
        before: 252,
        after: 143,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        rewrites: &[
            (
                "$Pump.layers = $Pump.strained |> why |> distances",
                "$Pump.d1 = $Pump.strained |> why |> depth(1) |> nodes\n$Pump.layers = ($Pump.strained |> why).map(s -> (s.node != $Pump.id + \".strained\") + (s.node not in $Pump.d1))",
            ),
            (
                "trace = north.strained |> why |> distances",
                "trace = (north.strained |> why).map(s -> (s.node != \"north.strained\") + (s.node not in north.d1))",
            ),
        ],
        before: 268,
        after: 199,
    },
    Counterpart {
        title: SPEC_TITLES[3],
        rewrites: &[(
            "layers = total |> why |> distances",
            "layers = (total |> why).map(s -> s.node == \"total\" ? 0 : s.node in (total |> why |> depth(1) |> nodes) ? 1 : s.node in (total |> why |> depth(2) |> nodes) ? 2 : 3)",
        )],
        before: 290,
        after: 237,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        rewrites: &[(
            "levels = total |> why |> distances",
            "levels = (total |> why).map(s -> s.node == \"total\" ? 0 : s.node in (total |> why |> depth(1) |> nodes) ? 1 : s.node in (total |> why |> depth(2) |> nodes) ? 2 : s.node in (total |> why |> depth(3) |> nodes) ? 3 : 4)",
        )],
        before: 168,
        after: 96,
    },
    Counterpart {
        title: README_TITLE,
        rewrites: &[(
            "layers = alarm |> why |> distances",
            "layers = (alarm |> why).map(s -> (s.node != \"alarm\") + (s.node !in (alarm |> why |> depth(1) |> nodes)))",
        )],
        before: 99,
        after: 66,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        rewrites: &[(
            "reach = delay |> affects |> distances",
            "reach = (delay |> affects).map(s -> s.node in (delay |> affects |> depth(1) |> nodes) ? 1 : s.node in (delay |> affects |> depth(2) |> nodes) ? 2 : s.node in (delay |> affects |> depth(3) |> nodes) ? 3 : 4)",
        )],
        before: 124,
        after: 60,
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

fn checked(runtime: &mut Runtime, source: &str) {
    let count = common::assertions::protected_assertions(&parse(source).unwrap()).len();
    let before = runtime.assertions_run();
    common::check_with_count(
        runtime,
        &common::Case {
            title: "reasoning distances".to_string(),
            source: source.to_string(),
            expected: None,
        },
        count,
    )
    .unwrap_or_else(|reason| panic!("{source}\n{reason}"));
    assert_eq!(runtime.assertions_run() - before, count, "{source}");
}

fn outcome(runtime: &mut Runtime, source: &str) -> String {
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    assert!(runtime.take_assertions().is_empty(), "{source}");
    runtime.serialize_json(&value).unwrap()
}

fn json_of(runtime: &mut Runtime, source: &str) -> Json {
    serde_json::from_str(&outcome(runtime, source)).unwrap()
}

fn numbers(value: &Json) -> Vec<f64> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("{value} is not a list"))
        .iter()
        .map(|item| {
            item.as_f64()
                .unwrap_or_else(|| panic!("{item} is not a number"))
        })
        .collect()
}

fn distances(runtime: &mut Runtime, selection: &str) -> Vec<f64> {
    numbers(&json_of(runtime, &format!("{selection} |> distances")))
}

fn fresh(source: &str) -> Vec<f64> {
    numbers(&json_of(&mut Runtime::new(), source))
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = Runtime::new()
        .run(source)
        .expect_err("the program must fail");
    (error.kind(), error.message(), error.position())
}

fn smallest_depths(runtime: &mut Runtime, selection: &str) -> Vec<f64> {
    let names = json_of(runtime, &format!("{selection} |> nodes"));
    let names = names.as_array().unwrap();
    let mut found: Vec<Option<f64>> = vec![None; names.len()];
    for limit in 0..64_u8 {
        if found.iter().all(Option::is_some) {
            break;
        }
        let kept = json_of(runtime, &format!("{selection} |> depth({limit}) |> nodes"));
        let kept = kept.as_array().unwrap();
        for (slot, name) in found.iter_mut().zip(names) {
            if slot.is_none() && kept.contains(name) {
                *slot = Some(f64::from(limit));
            }
        }
    }
    found
        .into_iter()
        .map(|slot| slot.expect("every selected step lies within some depth"))
        .collect()
}

fn structure(runtime: &Runtime, name: &str) -> Vec<String> {
    let mut shapes: Vec<String> = runtime
        .graph
        .shape_dependencies(&NodeKey::variable(name))
        .filter(|shape| match shape {
            ShapeKey::Node(key) => !key.as_str().starts_with("obj:"),
            ShapeKey::Model => true,
            ShapeKey::Entries(_) => false,
        })
        .map(|shape| format!("{shape:?}"))
        .collect();
    shapes.sort();
    shapes
}

fn reads(runtime: &Runtime, name: &str) -> Vec<String> {
    let mut keys: Vec<String> = runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap()
        .dependencies
        .iter()
        .filter(|key| !key.as_str().starts_with("obj:"))
        .map(ToString::to_string)
        .collect();
    keys.sort();
    keys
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
        .chain(["Intermediate impact steps retain their original distances"])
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

fn writes_distances(source: &str) -> bool {
    tokens(source)
        .windows(2)
        .any(|pair| matches!(pair, [Token::Pipe, Token::Identifier(name)] if name == "distances"))
}

fn calls_member(source: &str, names: &[&str]) -> bool {
    tokens(source).windows(3).any(|window| {
        matches!(
            window,
            [Token::Dot, Token::Identifier(name), Token::LeftParen] if names.contains(&name.as_str())
        )
    })
}

fn lexer_tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap()
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn spelled(case: &common::Case, counterpart: &Counterpart) -> String {
    let mut source = case.source.clone();
    for (written, spelling) in counterpart.rewrites {
        assert_eq!(source.matches(written).count(), 1, "{written}");
        source = source.replacen(written, spelling, 1);
    }
    source
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "nucleoid-reasoning-distances-{label}-{}.nuc",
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
fn the_final_stage_is_an_ordinary_identifier_with_no_prefix_or_call_form() {
    let expected = Expr::Reason {
        stage: Stage::Distances,
        source: Box::new(Expr::Reason {
            stage: Stage::Why,
            source: Box::new(Expr::Identifier("c".to_string())),
        }),
    };
    for source in [
        "c |> why |> distances",
        "why c |> distances",
        "c|>why|>distances",
        "(c |>\nwhy |>\ndistances)",
    ] {
        assert_eq!(parse_expression(source).unwrap(), expected, "{source}");
    }
    assert_eq!(Stage::Distances.as_str(), "distances");
    assert_eq!(Stage::from_name("distances"), None);
    assert_eq!(
        tokenize("distances")
            .unwrap()
            .first()
            .map(|spanned| &spanned.token),
        Some(&Token::Identifier("distances".to_string()))
    );
    assert_eq!(
        parse_expression("distances").unwrap(),
        Expr::Identifier("distances".to_string())
    );
    assert_eq!(expected.to_string(), "c|>why|>distances");
    for source in ["distances", "distances c", "distances(c |> why)"] {
        assert_eq!(
            failure(&format!("{CHAIN}{source}")),
            (
                ErrorKind::Reference,
                "distances is not defined".to_string(),
                Some(Position::new(4, 1))
            ),
            "{source}"
        );
    }
}

#[test]
fn every_distance_is_the_smallest_depth_that_keeps_its_step() {
    let mut runtime = Runtime::new();
    checked(&mut runtime, LATTICE);
    for selection in [
        "far |> why",
        "why far",
        "top |> why",
        "base |> affects",
        "affects base",
        "left |> affects",
        "far",
        "base",
        "model",
        "far |> why |> stated",
        "far |> why |> derived",
        "derived far",
        "stated side",
        "far |> why |> depth(2)",
        "base |> affects |> depth(1)",
        "far |> why |> path(base)",
        "base |> affects |> path(far)",
        "far |> why |> intersect(long |> why)",
        "far |> why |> except(long |> why)",
        "left |> affects |> union(right |> affects)",
        "right |> affects |> union(left |> affects)",
        "left |> affects |> union(base |> affects)",
        "far |> why |> xor(base |> affects)",
        "twin |> why |> xor(far |> why)",
        "far |> why |> origins",
        "base |> affects |> outcomes",
        "far |> why |> stated |> affects",
        "base |> affects |> stated",
        "base |> affects |> why",
        "model |> stated",
        "model |> origins",
        "model |> outcomes",
        "base |> affects |> union(model)",
        "model |> union(base |> affects)",
        "far |> why |> depth(1) |> union(base |> affects) |> depth(2)",
        "far |> why |> union(side |> affects |> union(twin |> why))",
        "far |> affects",
        "side |> affects |> except(model)",
    ] {
        assert_eq!(
            distances(&mut runtime, selection),
            smallest_depths(&mut runtime, selection),
            "{selection}"
        );
    }
}

#[test]
fn walks_measure_shortest_paths_from_their_input() {
    let mut runtime = Runtime::new();
    checked(&mut runtime, ORDER);
    for (selection, expected) in [
        ("total |> why", &[0.0, 1.0, 1.0, 2.0, 2.0][..]),
        ("why total", &[0.0, 1.0, 1.0, 2.0, 2.0][..]),
        ("price |> affects", &[1.0, 2.0, 2.0][..]),
        ("affects price", &[1.0, 2.0, 2.0][..]),
        ("total |> why |> stated", &[2.0, 2.0][..]),
        ("total |> why |> derived", &[0.0, 1.0, 1.0][..]),
        ("total |> why |> depth(1)", &[0.0, 1.0, 1.0][..]),
        ("tax |> why |> derived", &[0.0, 1.0][..]),
        (
            "price |> affects |> union(qty |> affects)",
            &[1.0, 2.0, 2.0][..],
        ),
        ("total", &[0.0][..]),
        ("model", &[0.0, 0.0, 0.0, 0.0, 0.0][..]),
        ("total |> affects", &[][..]),
        ("total |> why |> stated |> affects", &[1.0, 2.0, 2.0][..]),
    ] {
        assert_eq!(distances(&mut runtime, selection), expected, "{selection}");
    }
    assert_eq!(
        fresh(
            "base = 2\nrate = base * 3\nfee = rate + 1\ncharge = fee * 2\ntotal = charge + base\ntotal |> why |> distances"
        ),
        [0.0, 1.0, 1.0, 2.0, 3.0]
    );
    checked(
        &mut Runtime::new(),
        "a = 1\nb = a + 1\nc = b + a\nordinary = [1, 2]\nsteps = c |> why\nassert(ordinary |> distances, [0])\nassert(steps |> distances, [])\nassert(c |> why |> distances, [0, 1, 1])",
    );
    assert_eq!(
        fresh(
            "a = 1\nb = a + 1\nc = b + 1\nd = c + a\na |> affects |> union(b |> affects) |> distances"
        ),
        [1.0, 1.0, 2.0]
    );
}

#[test]
fn distances_stay_aligned_with_the_names_of_the_same_selection() {
    let mut runtime = Runtime::new();
    checked(&mut runtime, LATTICE);
    for selection in [
        "far |> why",
        "base |> affects",
        "model |> depth(0)",
        "far |> why |> xor(base |> affects)",
        "far |> why |> union(side |> affects)",
    ] {
        let names = json_of(&mut runtime, &format!("{selection} |> nodes"));
        let records = json_of(
            &mut runtime,
            &format!("({selection}).map(step -> step.node)"),
        );
        assert_eq!(names, records, "{selection}");
        assert_eq!(
            distances(&mut runtime, selection).len(),
            names.as_array().unwrap().len(),
            "{selection}"
        );
    }
}

#[test]
fn hypothetical_differences_keep_their_distances() {
    checked(
        &mut Runtime::new(),
        &format!(
            "{ORDER}suppose qty = 5:\n    assert(total |> why |> diff |> distances, [0, 1, 1, 2])\n    assert(model |> diff |> distances, [0, 0, 0, 0])\nassert(total |> why |> distances, [0, 1, 1, 2, 2])"
        ),
    );
    assert_eq!(
        failure(&format!("{ORDER}total |> why |> diff |> distances")),
        (
            ErrorKind::Type,
            "Cannot use 'diff' outside suppose".to_string(),
            Some(Position::new(6, 1))
        )
    );
}

#[test]
fn empty_missing_null_and_undefined_sources_keep_projection_behavior() {
    checked(
        &mut Runtime::new(),
        &format!(
            "{CHAIN}n = null\no = {{}}\nassert(n |> distances, [0])\nassert(o.gone |> why |> distances, [])\nassert(c |> affects |> distances, [])\nassert(typeof (c |> why |> depth(null) |> distances), \"undefined\")\nlimit = 1\nlevels = c |> why |> depth(limit) |> distances\nassert(levels, [0, 1])\nlimit = null\nassert(typeof levels, \"null\")\nlimit = 0\nassert(levels, [0])\nempty = model |> except(model) |> distances\nassert(empty, [])\nd = 4\nassert(empty, [])"
        ),
    );
    for (source, kind, message) in [
        (
            "missing |> distances",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "missing |> why |> distances",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        ("1 |> distances", ErrorKind::Type, "Cannot explain 1"),
        (
            "\"c\" |> why |> distances",
            ErrorKind::Type,
            "Cannot explain \"c\"",
        ),
        (
            "c |> why |> depth(1.5) |> distances",
            ErrorKind::Type,
            "1.5 is not a non-negative integer",
        ),
        (
            "c |> why |> depth(-1) |> distances",
            ErrorKind::Type,
            "-1 is not a non-negative integer",
        ),
    ] {
        let (found, text, position) = failure(&format!("{CHAIN}{source}"));
        assert_eq!((found, text.as_str()), (kind, message), "{source}");
        assert_eq!(position, Some(Position::new(4, 1)), "{source}");
    }
}

#[test]
fn every_binding_named_distances_shadows_the_final_stage() {
    for binding in [
        "distances = 1\nc |> why |> distances",
        "def distances(x) => x\nc |> why |> distances",
        "class distances\nc |> why |> distances",
        "distances = 1\nmissing |> distances",
        "distances = 1\n1 |> distances",
        "def f(distances) => c |> why |> distances\nf(1)",
        "f = distances -> c |> why |> distances\nf(1)",
        "f = lambda distances: c |> why |> distances\nf(1)",
        "[1].map(distances -> c |> why |> distances)",
        "class R:\n    def m(distances) => c |> why |> distances\nR().m(1)",
        "try:\n    throw 1\ncatch distances:\n    c |> why |> distances",
        "{distances} = {distances: 1}\nc |> why |> distances",
    ] {
        let (kind, message, _) = failure(&format!("{CHAIN}{binding}"));
        assert_eq!(
            (kind, message.as_str()),
            (ErrorKind::Type, "distances is not an operation"),
            "{binding}"
        );
    }
    checked(
        &mut Runtime::new(),
        &format!(
            "{CHAIN}why = 1\naffects = 2\ndistance = 3\nindegrees_ = 4\no = {{distances: 5}}\nclass K:\n    def distances() => 6\nassert(c |> why |> distances, [0, 1, 2])\nassert(a |> affects |> distances, [1, 2])\nassert([o.distances, K().distances()], [5, 6])"
        ),
    );
}

#[test]
fn bindings_of_the_stages_inside_the_source_shadow_them_as_under_indegrees() {
    for (name, source) in [
        ("depth", "c |> why |> depth(1)"),
        ("stated", "c |> why |> stated"),
        ("path", "c |> why |> path(a)"),
        ("union", "c |> why |> union(a |> affects)"),
        ("xor", "c |> why |> xor(a |> affects)"),
        ("stated", "c |> why |> union(a |> affects |> stated)"),
        ("derived", "c |> why |> xor(b |> why |> derived)"),
        ("depth", "c |> why |> union(a |> affects |> depth(1))"),
    ] {
        let written = failure(&format!("{CHAIN}{name} = 1\n{source} |> distances"));
        let control = failure(&format!("{CHAIN}{name} = 1\n{source} |> indegrees"));
        assert_eq!(written, control, "{name} {source}");
        assert_eq!(
            written.1,
            format!("{name} is not an operation"),
            "{name} {source}"
        );
    }
}

#[test]
fn a_binding_declared_after_a_standing_declaration_fails_its_refresh() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        &format!("{CHAIN}levels = c |> why |> distances\ndistances = 5"),
    );
    assert_eq!(numbers(&json_of(&mut runtime, "levels")), [0.0, 1.0, 2.0]);
    let error = runtime.run("c = a * 2").expect_err("the refresh fails");
    assert_eq!(
        (error.kind(), error.message(), error.position()),
        (
            ErrorKind::Type,
            "distances is not an operation".to_string(),
            Some(Position::new(1, 1))
        )
    );
    assert_eq!(
        numbers(&json_of(&mut runtime, "[a, b, c]")),
        [1.0, 3.0, 6.0]
    );
    assert_eq!(numbers(&json_of(&mut runtime, "levels")), [0.0, 1.0, 2.0]);
    checked(&mut runtime, "delete distances\nc = a * 2");
    assert_eq!(numbers(&json_of(&mut runtime, "levels")), [0.0, 1.0]);
}

#[test]
fn final_boundaries_and_shadow_error_precedence_match_other_projections() {
    for stage in [
        "why",
        "affects",
        "stated",
        "derived",
        "nodes",
        "holds",
        "edges",
        "indegrees",
        "distances",
        "origins",
        "outcomes",
        "depth(1)",
        "path(a)",
    ] {
        let (kind, message, _) = failure(&format!("{CHAIN}c |> why |> distances |> {stage}"));
        assert_eq!(
            (kind, message.as_str()),
            (ErrorKind::Type, "Cannot explain c|>why|>distances"),
            "{stage}"
        );
    }
    for operation in ["intersect", "except", "union", "xor", "path"] {
        let (kind, message, _) = failure(&format!(
            "{CHAIN}c |> why |> {operation}(a |> why |> distances)"
        ));
        assert_eq!(
            (kind, message.as_str()),
            (ErrorKind::Type, "Cannot explain a|>why|>distances"),
            "{operation}"
        );
    }
    assert_eq!(
        failure(&format!(
            "{CHAIN}stated = 1\nc |> why |> distances |> stated"
        ))
        .1,
        "stated is not an operation"
    );
    assert_eq!(
        failure(&format!(
            "{CHAIN}distances = 1\nc |> why |> distances |> why"
        ))
        .1,
        "Cannot explain c|>why|>distances"
    );
    for stage in ["nodes", "holds", "edges", "indegrees"] {
        assert_eq!(
            failure(&format!("{CHAIN}c |> why |> {stage} |> distances")).1,
            format!("Cannot explain c|>why|>{stage}")
        );
    }
    let empty = failure(&format!("{CHAIN}c |> why |> distances()"));
    assert_eq!(empty, failure(&format!("{CHAIN}c |> why |> indegrees()")));
    assert_eq!(
        (empty.0, empty.1.as_str()),
        (ErrorKind::Syntax, "Unexpected ')'")
    );
    assert_eq!(
        outcome(
            &mut Runtime::new(),
            &format!("{CHAIN}c |> why |> distances(1)")
        ),
        outcome(
            &mut Runtime::new(),
            &format!("{CHAIN}c |> why |> indegrees(1)")
        )
    );
    assert_eq!(
        parse_expression("c |> why |> distances(1)").unwrap(),
        parse_expression("c |> why |> distances").unwrap()
    );
    for near in ["Distances", "distance"] {
        assert_eq!(
            failure(&format!("{CHAIN}c |> why |> {near}")),
            (ErrorKind::Type, format!("{near} is not an operation"), None),
            "{near}"
        );
    }
    let (kind, message, _) = failure(&format!("{CHAIN}c |>\ndistances"));
    assert_eq!(
        (kind, message.as_str()),
        (ErrorKind::Syntax, "Expected an operation")
    );
}

#[test]
fn standing_declarations_follow_rewiring_redefinition_and_deletion() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        &format!(
            "{CHAIN}levels = c |> why |> distances\nimpact = a |> affects |> distances\nassert(levels, [0, 1, 2])\nassert(impact, [1, 2])\na = 5\nassert(levels, [0, 1, 2])\nc = a + b\nassert(levels, [0, 1, 1])\nassert(impact, [1, 1])\nc = 6\nassert(levels, [0])\nassert(impact, [1])\nc = b * 2\nassert(levels, [0, 1, 2])\ndelete a\nassert(levels, [0, 1])\nassert(impact, [])\na = 9\nassert(levels, [0, 1, 2])\nassert(impact, [1, 2])\nb = 0\nassert(impact, [])\nb = a + 1\nassert(impact, [1, 2])\nd = c + a\nassert(impact, [1, 1, 2])"
        ),
    );
}

#[test]
fn a_declaration_observes_what_the_same_declaration_with_indegrees_observes() {
    let setup = format!("{CHAIN}d = a + 4\n");
    for selection in [
        "c |> why",
        "a |> affects",
        "why c |> stated",
        "c |> why |> depth(1)",
        "c |> why |> union(d |> affects)",
        "c |> why |> xor(a |> affects)",
        "c |> why |> path(a)",
        "a |> affects |> origins",
        "c |> why |> except(b |> why)",
        "model",
        "c",
    ] {
        let mut written = Runtime::new();
        let mut control = Runtime::new();
        checked(
            &mut written,
            &format!("{setup}x = {selection} |> distances"),
        );
        checked(
            &mut control,
            &format!("{setup}x = {selection} |> indegrees"),
        );
        for update in [
            "",
            "a = 4",
            "c = a + b",
            "e = 3\nb = a + e",
            "b = e",
            "c = 8",
            "delete d",
            "d = c + 1",
            "c = b * e",
        ] {
            checked(&mut written, update);
            checked(&mut control, update);
            assert_eq!(
                structure(&written, "x"),
                structure(&control, "x"),
                "{selection} after {update:?}"
            );
            assert_eq!(
                reads(&written, "x"),
                reads(&control, "x"),
                "{selection} after {update:?}"
            );
        }
    }
}

#[test]
fn functions_methods_lambdas_class_rules_and_conditions_evaluate_in_place() {
    checked(
        &mut Runtime::new(),
        &format!(
            "{ORDER}fee = 2\ndef layers() => total |> why |> distances\nclass Bill(amount):\n    this.amount = amount\n    def layers() => this.due |> why |> distances\n$Bill.due = $Bill.amount + fee\n$Bill.levels = $Bill.due |> why |> distances\nbill = Bill(10)\npick = [1].map(x -> total |> why |> distances)\nready = all d in (total |> why |> distances): d <= 2\nif (total |> why |> distances).length > 4:\n    big = true\nassert(layers(), [0, 1, 1, 2, 2])\nassert([bill.layers(), bill.levels], [[0, 1, 1], [0, 1, 1]])\nassert(pick, [[0, 1, 1, 2, 2]])\nassert([ready, big], [true, true])\nassert(`${{total |> why |> distances}}`, \"0,1,1,2,2\")\ntotal = subtotal * 2\nassert(layers(), [0, 1, 2, 2])\nassert(pick, [[0, 1, 2, 2]])\n$Bill.due = $Bill.amount * 2 + fee + tax\nassert(bill.levels, [0, 1, 1, 1, 2, 3, 3])\nother = Bill(4)\nassert(other.levels, bill.levels)"
        ),
    );
}

#[test]
fn snapshots_hypotheses_and_rollback_restore_the_distances() {
    checked(
        &mut Runtime::new(),
        &format!(
            "{CHAIN}levels = c |> why |> distances\nfrozen = levels.value\nc = a + b\nassert([levels, frozen], [[0, 1, 1], [0, 1, 2]])\nplan = suppose:\n    c = b * 2\n    levels.length\nassert([plan, levels], [3, [0, 1, 1]])\nsuppose b = 7:\n    assert(levels, [0, 1, 1])\n    assert(c |> why |> diff |> distances, [0, 1])\nfailure = \"\"\ntry:\n    c = b * 2\n    assert(levels, [0, 1, 2])\n    missing.x = 1\ncatch error:\n    failure = error\nassert(failure, ReferenceError(\"missing is not defined\"))\nassert(levels, [0, 1, 1])\ntry:\n    c = 6\n    throw \"UNDO\"\ncatch error:\n    assert(error, \"UNDO\")\nassert(levels, [0, 1, 1])"
        ),
    );
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        &format!("{CHAIN}levels = c |> why |> distances"),
    );
    let error = runtime
        .run("levels = 1 |> distances")
        .expect_err("the assignment fails");
    assert_eq!(error.message(), "Cannot explain 1");
    checked(
        &mut runtime,
        "assert(levels, [0, 1, 2])\nc = a + b\nassert(levels, [0, 1, 1])",
    );
}

#[test]
fn rendering_shows_the_stage_as_written() {
    for (source, rendered) in [
        ("c |> why |> distances", "c|>why|>distances"),
        ("why c |> stated |> distances", "c|>why|>stated|>distances"),
        ("model |> distances", "model|>distances"),
        (
            "c |> why |> union(d |> why) |> distances",
            "c|>why|>union(d|>why)|>distances",
        ),
        ("c |> why |> distances |> why", "c|>why|>distances|>why"),
        ("(c |> why |> distances).length", "c|>why|>distances.length"),
    ] {
        let parsed = parse_expression(source).unwrap();
        assert_eq!(parsed.to_string(), rendered, "{source}");
    }
    for source in [
        "c |> why |> distances",
        "c |> distances",
        "c |> why |> depth(1) |> distances",
        "c |> why |> distances |> why",
        "model |> distances",
    ] {
        let parsed = parse_expression(source).unwrap();
        assert_eq!(
            parse_expression(&parsed.to_string()).unwrap(),
            parsed,
            "{source}"
        );
    }
    assert_eq!(
        generate(&parse("def f(x = 1) => c |> why |> distances").unwrap()[0]),
        "def f(x=1):\n    return c|>why|>distances"
    );
    let file = SourceFile::new("keys");
    let output = file.run(
        &format!("{CHAIN}if (c |> why |> distances).length > 2:\n    flag = 1\nlevels = c |> why |> distances\n1"),
        &["--graph"],
    );
    let listing = String::from_utf8(output.stdout).unwrap();
    assert!(
        listing.contains("  if(c|>why|>distances.length>2) [if]\n"),
        "{listing}"
    );
    assert!(listing.contains("  levels [variable]\n"), "{listing}");
    let error = Runtime::new()
        .run(&format!("{CHAIN}levels = c |> why |> distances |> nodes"))
        .expect_err("the stage after it fails");
    assert_eq!(error.message(), "Cannot explain c|>why|>distances");
}

#[test]
fn the_records_number_later_anonymous_objects_as_the_other_projections_do() {
    let file = SourceFile::new("numbering");
    for (written, control) in [
        (
            "x = c |> why |> distances\np = {k: 1}\nq = p.value\n[String(p), (why q)[0].rule]",
            "x = c |> why |> indegrees\np = {k: 1}\nq = p.value\n[String(p), (why q)[0].rule]",
        ),
        (
            "x = model |> distances\np = {k: 1}\nString(p)",
            "x = model |> nodes\np = {k: 1}\nString(p)",
        ),
        (
            "x = a |> affects |> distances\ny = c |> why |> distances\np = {k: 1}\nString(p)",
            "x = a |> affects |> nodes\ny = c |> why |> holds\np = {k: 1}\nString(p)",
        ),
    ] {
        let stage = file.run(&format!("{CHAIN}{written}"), &["--json"]);
        let other = file.run(&format!("{CHAIN}{control}"), &["--json"]);
        assert!(stage.status.success(), "{written} {stage:?}");
        assert_eq!(stage.stdout, other.stdout, "{written}");
    }
    assert_eq!(
        String::from_utf8(
            file.run(
                &format!("{CHAIN}x = c |> why |> distances\np = {{k: 1}}\nString(p)"),
                &["--json"]
            )
            .stdout
        )
        .unwrap(),
        "\"[object obj:3]\"\n"
    );
}

#[test]
fn files_graphs_and_repl_sessions_run_the_stage() {
    let program = format!("{CHAIN}levels = c |> why |> distances\nb = 5\nlevels");
    let spelled = program.replace(
        "levels = c |> why |> distances",
        "levels = (c |> why).map(s -> s.node == \"c\" ? 0 : s.node in (c |> why |> depth(1) |> nodes) ? 1 : 2)",
    );
    let file = SourceFile::new("file");
    for options in [
        &[][..],
        &["--json"][..],
        &["--graph"][..],
        &["--json", "--graph"][..],
    ] {
        let written = file.run(&program, options);
        let accepted = file.run(&spelled, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(written.stderr.is_empty(), "{options:?} {written:?}");
        if options.contains(&"--graph") {
            let listing = String::from_utf8(written.stdout).unwrap();
            assert!(listing.contains("  levels [variable]\n"), "{listing}");
        } else {
            assert_eq!(written.stdout, accepted.stdout, "{options:?}");
        }
    }
    assert_eq!(
        String::from_utf8(file.run(&program, &["--json"]).stdout).unwrap(),
        "[0.0,1.0]\n"
    );
    let failed = file.run(
        &format!("{CHAIN}distances = 1\nc |> why |> distances\n"),
        &["--json"],
    );
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: distances is not an operation (line 5, column 1)\n"
    );
    let session = "a = 1\nb = a + 2\nc = b * 2\nlevels = c |> why |> distances\nlevels\nb = 5\nlevels\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[0.0,1.0,2.0]\n[0.0,1.0,2.0]\n5.0\n[0.0,1.0]\n"
            } else {
                "0,1,2\n0,1,2\n5\n0,1\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
        }
    }
    let failing = repl(
        "a = 1\nb = a + 2\ndistances = 1\nb |> why |> distances\nb |> why |> indegrees\n.exit\n",
        &["--plain"],
    );
    assert!(failing.status.success(), "{failing:?}");
    let stdout = String::from_utf8(failing.stdout).unwrap();
    assert_eq!(
        String::from_utf8(failing.stderr).unwrap(),
        "TypeError: distances is not an operation (line 1, column 1)\n"
    );
    assert!(stdout.contains("1,0\n"), "{stdout}");
}

#[test]
fn readings_without_the_stage_keep_their_results() {
    for (source, expected) in [
        (
            format!("{ORDER}total |> why |> depth(1) |> nodes"),
            "[\"total\",\"subtotal\",\"tax\"]",
        ),
        (
            format!("{ORDER}(total |> why).map(s -> s.node)"),
            "[\"total\",\"subtotal\",\"tax\",\"price\",\"qty\"]",
        ),
        ("distances = [1, 2]\ndistances.length".to_string(), "2.0"),
        (
            "[1, 2].map(distances -> distances * 2)".to_string(),
            "[2.0,4.0]",
        ),
        (
            "class Trip(distances):\n    this.distances = distances\nt = Trip([3, 4])\nt.distances"
                .to_string(),
            "[3.0,4.0]",
        ),
        ("o = {distances: 2}\no.distances".to_string(), "2.0"),
        ("def distances(x) => x * 2\ndistances(3)".to_string(), "6.0"),
        (
            format!("{ORDER}total |> why |> holds"),
            "[13.2,12.0,1.2,4.0,3.0]",
        ),
        (
            format!("{ORDER}total |> why |> edges"),
            "[[\"subtotal\",\"total\"],[\"tax\",\"total\"],[\"price\",\"subtotal\"],[\"qty\",\"subtotal\"],[\"subtotal\",\"tax\"]]",
        ),
        (
            format!("{ORDER}total |> why |> indegrees"),
            "[2.0,2.0,1.0,0.0,0.0]",
        ),
        (
            format!("{ORDER}price |> affects |> depth(1) |> nodes"),
            "[\"subtotal\"]",
        ),
        (
            format!("{ORDER}total |> why |> path(price) |> nodes"),
            "[\"total\",\"subtotal\",\"tax\",\"price\"]",
        ),
    ] {
        assert_eq!(outcome(&mut Runtime::new(), &source), expected, "{source}");
    }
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
        assert!(!writes_distances(&accepted), "{}", counterpart.title);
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
        assert_eq!(
            common::assertions::protected_assertions(&parse(&accepted).unwrap()),
            assertions,
            "{}",
            counterpart.title
        );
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
fn every_record_of_the_shard_runs_its_assertions_and_writes_the_stage() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.164.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-164-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(writes_distances(&record.code), "{}", record.id);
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

#[test]
fn only_the_new_cases_write_distances_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut writing = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_distances(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        writing += 1;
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
    for source in [
        "x |> distances",
        "x|>distances",
        "f(a |> why |> distances)",
        "`${a |> why |> distances}`",
        "(a |>\ndistances)",
    ] {
        assert!(writes_distances(source), "{source}");
    }
    for source in [
        "distances",
        "distances(a)",
        "o.distances",
        "x |> distance",
        "\"a |> distances\"",
        "# a |> distances\nx = 1",
    ] {
        assert!(!writes_distances(source), "{source}");
    }
    assert_eq!(writing, 8);
    assert_eq!(assertions, 31);
    assert_eq!(cases, 1822);
}

#[test]
fn the_new_cases_stand_together_after_nuc_162_and_before_nuc_157() {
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
        let removal = cases
            .iter()
            .rposition(|case| calls_member(&case.source, &["remove"]))
            .expect("the cases of NUC 162 stand in every document");
        let padding = cases
            .iter()
            .position(|case| calls_member(&case.source, &["rjust", "ljust", "PadLeft", "PadRight"]))
            .expect("the cases of NUC 157 stand in every document");
        assert!(removal < first, "{}", own[0]);
        assert!(first + own.len() <= padding, "{}", own[0]);
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Distances of reasoning selections\n\n```\n")
        .expect("the language reference documents distances");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("3"));
    for line in [
        "[NUC 164](nuc-0164.md)",
        "selection |> distances                the distances that depth(limit) filters by; ends the pipeline (NUC 164)",
        "[distances of reasoning selections](../nucleoid.spec.md#distances-of-reasoning-selections)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    assert!(include_str!("../FEATURES.md").contains("[NUC 164](docs/nuc-0164.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 164](nuc-0164.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Distances of reasoning selections\n")
        .expect("the specification states distances");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/reasoning_distances.rs`"));
    assert!(contract.contains("[NUC 164](docs/nuc-0164.md)"));
}

#[test]
fn long_explanations_rank_every_step_and_chains_stay_bounded() {
    let size = 400_u16;
    let mut source = String::from("v0 = 1\n");
    for index in 1..size {
        source.push_str(&format!("v{index} = v{} + 1\n", index - 1));
    }
    let mut runtime = Runtime::new();
    checked(&mut runtime, &source);
    let last = size - 1;
    let expected: Vec<f64> = (0..size).map(f64::from).collect();
    assert_eq!(
        distances(&mut runtime, &format!("v{last} |> why")),
        expected
    );
    assert_eq!(
        distances(&mut runtime, "v0 |> affects"),
        expected[1..].to_vec()
    );
    let error = parse(&format!("a{}", " |> distances".repeat(2_000))).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax);
    assert_eq!(error.message(), "Expression has too many operands");
}

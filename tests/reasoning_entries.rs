mod common;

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
    "Nucleoid reads an explanation as names and values with entries",
    "Nucleoid lists the values a change reaches with entries",
    "Nucleoid gives each instance the entries of its own explanation",
    "Nucleoid restores reasoning entries after failed updates",
];
const REFERENCE_TITLE: &str = "Nucleoid keeps reasoning entries live";
const README_TITLE: &str = "Entries explain a delivery fee with the value of each part";
const EXAMPLES_TITLE: &str = "Entries show the values a thermostat change reaches";

const CHAIN: &str = "a = 1\nb = a + 2\nc = b * 2\n";
const ORDER: &str =
    "price = 4\nqty = 3\nsubtotal = price * qty\ntax = subtotal / 10\ntotal = subtotal + tax\n";
const LATTICE: &str = "base = 1\nleft = base + 1\nright = base * 2\nmid = left + right\nlong = mid + 1\ntop = long + base\nside = 9\nfar = top + side\ntwin = left * right\n";
const PAIRS: &str =
    "[[\"total\",13.2],[\"subtotal\",12.0],[\"tax\",1.2],[\"price\",4.0],[\"qty\",3.0]]";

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
                "trace = total |> why |> entries",
                "trace = (why total |> nodes).zip(why total |> holds)",
            ),
            (
                "facts = why total |> stated |> entries",
                "facts = (why total |> stated |> nodes).zip(why total |> stated |> holds)",
            ),
        ],
        before: 284,
        after: 263,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        rewrites: &[
            (
                "reach = rate |> affects |> entries",
                "reach = (affects rate |> nodes).zip(affects rate |> holds)",
            ),
            (
                "spread = affects wage |> entries",
                "spread = (affects wage |> nodes).zip(affects wage |> holds)",
            ),
        ],
        before: 211,
        after: 192,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        rewrites: &[
            (
                "class Tank(volume, level):",
                "def p s => [[t.node, t.holds] for t in s]\nclass Tank(volume, level):",
            ),
            (
                "$Tank.trace = $Tank.low |> why |> entries",
                "$Tank.trace = p(why $Tank.low)",
            ),
            (
                "watch = north.free |> why |> entries",
                "watch = p(why north.free)",
            ),
        ],
        before: 301,
        after: 281,
    },
    Counterpart {
        title: SPEC_TITLES[3],
        rewrites: &[(
            "trace = why total |> entries",
            "trace = (why total |> nodes).zip(why total |> holds)",
        )],
        before: 246,
        after: 236,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        rewrites: &[(
            "trace = total |> why |> entries",
            "trace = (why total |> nodes).zip(why total |> holds)",
        )],
        before: 129,
        after: 120,
    },
    Counterpart {
        title: README_TITLE,
        rewrites: &[(
            "parts = why fee |> stated |> entries",
            "parts = (why fee |> stated |> nodes).zip(why fee |> stated |> holds)",
        )],
        before: 106,
        after: 94,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        rewrites: &[(
            "reach = setpoint |> affects |> entries",
            "reach = (affects setpoint |> nodes).zip(affects setpoint |> holds)",
        )],
        before: 102,
        after: 93,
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
            title: "reasoning entries".to_string(),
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

fn listed(value: Json) -> Vec<Json> {
    match value {
        Json::Array(items) => items,
        other => panic!("{other} is not a list"),
    }
}

fn entries(runtime: &mut Runtime, selection: &str) -> Json {
    json_of(runtime, &format!("{selection} |> entries"))
}

fn zipped(runtime: &mut Runtime, selection: &str) -> Json {
    let names = listed(json_of(runtime, &format!("{selection} |> nodes")));
    let values = listed(json_of(runtime, &format!("{selection} |> holds")));
    assert_eq!(names.len(), values.len(), "{selection}");
    Json::Array(
        names
            .into_iter()
            .zip(values)
            .map(|(name, value)| Json::Array(vec![name, value]))
            .collect(),
    )
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = Runtime::new()
        .run(source)
        .expect_err("the program must fail");
    (error.kind(), error.message(), error.position())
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

fn writes_entries(source: &str) -> bool {
    tokens(source)
        .windows(2)
        .any(|pair| matches!(pair, [Token::Pipe, Token::Identifier(name)] if name == "entries"))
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
        .unwrap_or_else(|error| panic!("{source}: {error}"))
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
            "nucleoid-reasoning-entries-{label}-{}.nuc",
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
        stage: Stage::Entries,
        source: Box::new(Expr::Reason {
            stage: Stage::Why,
            source: Box::new(Expr::Identifier("c".to_string())),
        }),
    };
    for source in [
        "c |> why |> entries",
        "why c |> entries",
        "c|>why|>entries",
        "(c |>\nwhy |>\nentries)",
    ] {
        assert_eq!(parse_expression(source).unwrap(), expected, "{source}");
    }
    assert_eq!(Stage::Entries.as_str(), "entries");
    assert_eq!(Stage::from_name("entries"), None);
    assert_eq!(
        tokenize("entries")
            .unwrap()
            .first()
            .map(|spanned| &spanned.token),
        Some(&Token::Identifier("entries".to_string()))
    );
    assert_eq!(
        parse_expression("entries").unwrap(),
        Expr::Identifier("entries".to_string())
    );
    assert_eq!(expected.to_string(), "c|>why|>entries");
    for source in ["entries", "entries c", "entries(c |> why)"] {
        assert_eq!(
            failure(&format!("{CHAIN}{source}")),
            (
                ErrorKind::Reference,
                "entries is not defined".to_string(),
                Some(Position::new(4, 1))
            ),
            "{source}"
        );
    }
}

#[test]
fn every_pair_holds_the_name_and_the_value_of_the_same_step() {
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
        "far |> why |> xor(base |> affects)",
        "far |> why |> origins",
        "base |> affects |> outcomes",
        "far |> why |> stated |> affects",
        "model |> stated",
        "model |> union(base |> affects)",
        "far |> why |> depth(1) |> union(base |> affects) |> depth(2)",
        "far |> affects",
        "side |> affects |> except(model)",
    ] {
        let pairs = entries(&mut runtime, selection);
        assert_eq!(pairs, zipped(&mut runtime, selection), "{selection}");
        let mapped = json_of(
            &mut runtime,
            &format!("({selection} |> depth(64)).map(step -> [step.node, step.holds])"),
        );
        assert_eq!(pairs, mapped, "{selection}");
    }
}

#[test]
fn explanations_and_impact_pair_names_with_values() {
    let mut runtime = Runtime::new();
    checked(&mut runtime, ORDER);
    for (selection, expected) in [
        ("total |> why", PAIRS),
        ("why total", PAIRS),
        (
            "price |> affects",
            "[[\"subtotal\",12.0],[\"tax\",1.2],[\"total\",13.2]]",
        ),
        (
            "affects price",
            "[[\"subtotal\",12.0],[\"tax\",1.2],[\"total\",13.2]]",
        ),
        ("total |> why |> stated", "[[\"price\",4.0],[\"qty\",3.0]]"),
        ("why total |> stated", "[[\"price\",4.0],[\"qty\",3.0]]"),
        (
            "total |> why |> derived",
            "[[\"total\",13.2],[\"subtotal\",12.0],[\"tax\",1.2]]",
        ),
        (
            "total |> why |> depth(1)",
            "[[\"total\",13.2],[\"subtotal\",12.0],[\"tax\",1.2]]",
        ),
        (
            "tax |> why |> derived",
            "[[\"tax\",1.2],[\"subtotal\",12.0]]",
        ),
        (
            "price |> affects |> union(qty |> affects)",
            "[[\"subtotal\",12.0],[\"tax\",1.2],[\"total\",13.2]]",
        ),
        ("total", "[[\"total\",13.2]]"),
        (
            "model",
            "[[\"price\",4.0],[\"qty\",3.0],[\"subtotal\",12.0],[\"tax\",1.2],[\"total\",13.2]]",
        ),
        ("total |> affects", "[]"),
        (
            "total |> why |> stated |> affects",
            "[[\"subtotal\",12.0],[\"tax\",1.2],[\"total\",13.2]]",
        ),
    ] {
        assert_eq!(
            outcome(&mut runtime, &format!("{selection} |> entries")),
            expected,
            "{selection}"
        );
    }
    checked(
        &mut Runtime::new(),
        "class Pump(pressure):\n    this.pressure = pressure\n$Pump.load = $Pump.pressure * 2\np = Pump(3)\nassert(p.load |> why |> entries, [[\"p.load\", 6], [\"p.pressure\", 3]])\nassert(p |> entries, [[\"p\", p]])\nassert((p |> entries)[0][1].pressure, 3)",
    );
}

#[test]
fn null_values_keep_the_null_rule_of_holds() {
    for (setup, selection, fill) in [
        ("class C\nprice = 4\n", "model", ""),
        ("def f(x) => x * 2\nprice = 4\n", "model", ""),
        (
            "class Box(w):\n    this.w = w\nb = Box(1)\nif b.w > 0:\n    b.ok = true\n",
            "model",
            "",
        ),
        ("o = {a: 1}\nx = o.b\n", "x |> why", "o.b = 3"),
        (
            "class P(a):\n    this.a = a\n$P.c = $P.b + 1\np = P(1)\n",
            "p.c |> why",
            "p.b = 4",
        ),
    ] {
        let mut runtime = Runtime::new();
        checked(
            &mut runtime,
            &format!(
                "{setup}w = {selection} |> entries\nh = {selection} |> holds\nm = ({selection} |> depth(64)).map(step -> [step.node, step.holds])"
            ),
        );
        let pairs = entries(&mut runtime, selection);
        assert_eq!(pairs, zipped(&mut runtime, selection), "{selection}");
        assert!(
            listed(pairs).iter().any(|pair| pair[1].is_null()),
            "{setup}"
        );
        assert_eq!(
            outcome(&mut runtime, "[w, h, m]"),
            "[null,null,null]",
            "{setup}"
        );
        if fill.is_empty() {
            continue;
        }
        checked(&mut runtime, fill);
        assert_eq!(
            json_of(&mut runtime, "w"),
            zipped(&mut runtime, selection),
            "{setup}"
        );
        assert_eq!(
            json_of(&mut runtime, "h"),
            json_of(&mut runtime, &format!("{selection} |> holds")),
            "{setup}"
        );
        assert_eq!(
            json_of(&mut runtime, "w"),
            json_of(&mut runtime, "m"),
            "{setup}"
        );
    }
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        "price = 4\nqty = 3\nsubtotal = price * qty\nw = subtotal |> why |> entries\nh = subtotal |> why |> holds\ndelete qty\nassert([w, h], [null, null])\nassert(subtotal |> why |> entries, [[\"subtotal\", null], [\"price\", 4]])\nqty = 5\nassert(w, [[\"subtotal\", 20], [\"price\", 4], [\"qty\", 5]])\nassert(h, [20, 4, 5])",
    );
    checked(
        &mut Runtime::new(),
        "class P(a):\n    this.a = a\n$P.c = $P.b + 1\n$P.e = $P.c |> why |> entries\n$P.h = $P.c |> why |> holds\np = P(1)\nq = {k: 0}\nq.e = p.c |> why |> entries\ndef pairs() => p.c |> why |> entries\ndef values() => p.c |> why |> holds\nstored = pairs()\nkept = values()\nassert([p.e, p.h, q.e, stored, kept], [null, null, null, null, null])\nassert(pairs(), [[\"p.c\", null]])\np.b = 4\nassert([p.e, p.h, q.e, stored, kept], [[[\"p.c\", 5], [\"p.b\", 4]], [5, 4], [[\"p.c\", 5], [\"p.b\", 4]], [[\"p.c\", 5], [\"p.b\", 4]], [5, 4]])",
    );
}

#[test]
fn empty_missing_null_and_undefined_sources_keep_projection_behavior() {
    checked(
        &mut Runtime::new(),
        &format!(
            "{CHAIN}n = null\no = {{}}\nassert(n |> entries, [[\"n\", null]])\nassert(o.gone |> why |> entries, [])\nassert(c |> affects |> entries, [])\nassert(typeof (c |> why |> depth(null) |> entries), \"undefined\")\nlimit = 1\npairs = c |> why |> depth(limit) |> entries\nassert(pairs, [[\"c\", 6], [\"b\", 3]])\nlimit = null\nassert(typeof pairs, \"null\")\nlimit = 0\nassert(pairs, [[\"c\", 6]])\nempty = model |> except(model) |> entries\nassert(empty, [])\nd = 4\nassert(empty, [])"
        ),
    );
    for (source, kind, message) in [
        (
            "missing |> entries",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "missing |> why |> entries",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        ("1 |> entries", ErrorKind::Type, "Cannot explain 1"),
        (
            "\"c\" |> why |> entries",
            ErrorKind::Type,
            "Cannot explain \"c\"",
        ),
        (
            "c |> why |> depth(1.5) |> entries",
            ErrorKind::Type,
            "1.5 is not a non-negative integer",
        ),
        (
            "c |> why |> depth(-1) |> entries",
            ErrorKind::Type,
            "-1 is not a non-negative integer",
        ),
        (
            "c |> why |> diff |> entries",
            ErrorKind::Type,
            "Cannot use 'diff' outside suppose",
        ),
    ] {
        let (found, text, position) = failure(&format!("{CHAIN}{source}"));
        assert_eq!((found, text.as_str()), (kind, message), "{source}");
        assert_eq!(position, Some(Position::new(4, 1)), "{source}");
    }
    assert_eq!(
        failure("a = b + 1\na |> why |> entries"),
        failure("a = b + 1\na |> why |> holds")
    );
    assert_eq!(
        failure("a = b + 1\na |> why |> entries"),
        (
            ErrorKind::Reference,
            "b is not defined".to_string(),
            Some(Position::new(1, 1))
        )
    );
}

#[test]
fn every_binding_named_entries_shadows_the_final_stage() {
    for (binding, line) in [
        ("entries = 1\nc |> why |> entries", 5),
        ("def entries(x) => x\nc |> why |> entries", 5),
        ("class entries\nc |> why |> entries", 5),
        ("entries = 1\nmissing |> entries", 5),
        ("entries = 1\n1 |> entries", 5),
        ("def f(entries) => c |> why |> entries\nf(1)", 5),
        ("f = entries -> c |> why |> entries\nf(1)", 5),
        ("f = lambda entries: c |> why |> entries\nf(1)", 5),
        ("[1].map(entries -> c |> why |> entries)", 4),
        (
            "class R:\n    def m(entries) => c |> why |> entries\nR().m(1)",
            6,
        ),
        (
            "try:\n    throw 1\ncatch entries:\n    c |> why |> entries",
            4,
        ),
        ("{entries} = {entries: 1}\nc |> why |> entries", 5),
    ] {
        assert_eq!(
            failure(&format!("{CHAIN}{binding}")),
            (
                ErrorKind::Type,
                "entries is not an operation".to_string(),
                Some(Position::new(line, 1))
            ),
            "{binding}"
        );
    }
    checked(
        &mut Runtime::new(),
        &format!(
            "{CHAIN}why = 1\naffects = 2\nentry = 3\nnodes = 4\nholds = 5\no = {{entries: 6}}\nclass K:\n    def entries() => 7\nassert(c |> why |> entries, [[\"c\", 6], [\"b\", 3], [\"a\", 1]])\nassert(a |> affects |> entries, [[\"b\", 3], [\"c\", 6]])\nassert([o.entries, K().entries()], [6, 7])"
        ),
    );
}

#[test]
fn bindings_of_the_stages_inside_the_source_shadow_them_as_under_holds() {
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
        let written = failure(&format!("{CHAIN}{name} = 1\n{source} |> entries"));
        let control = failure(&format!("{CHAIN}{name} = 1\n{source} |> holds"));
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
        &format!("{CHAIN}pairs = c |> why |> entries\nentries = 5"),
    );
    let before = "[[\"c\",6.0],[\"b\",3.0],[\"a\",1.0]]";
    assert_eq!(outcome(&mut runtime, "pairs"), before);
    let error = runtime.run("c = a * 2").expect_err("the refresh fails");
    assert_eq!(
        (error.kind(), error.message(), error.position()),
        (
            ErrorKind::Type,
            "entries is not an operation".to_string(),
            Some(Position::new(1, 1))
        )
    );
    assert_eq!(outcome(&mut runtime, "[a, b, c]"), "[1.0,3.0,6.0]");
    assert_eq!(outcome(&mut runtime, "pairs"), before);
    checked(&mut runtime, "delete entries\nc = a * 2");
    assert_eq!(outcome(&mut runtime, "pairs"), "[[\"c\",2.0],[\"a\",1.0]]");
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
        "entries",
        "origins",
        "outcomes",
        "depth(1)",
        "path(a)",
    ] {
        let (kind, message, _) = failure(&format!("{CHAIN}c |> why |> entries |> {stage}"));
        assert_eq!(
            (kind, message.as_str()),
            (ErrorKind::Type, "Cannot explain c|>why|>entries"),
            "{stage}"
        );
    }
    for operation in ["intersect", "except", "union", "xor", "path"] {
        let (kind, message, _) = failure(&format!(
            "{CHAIN}c |> why |> {operation}(a |> why |> entries)"
        ));
        assert_eq!(
            (kind, message.as_str()),
            (ErrorKind::Type, "Cannot explain a|>why|>entries"),
            "{operation}"
        );
    }
    assert_eq!(
        failure(&format!("{CHAIN}stated = 1\nc |> why |> entries |> stated")).1,
        "stated is not an operation"
    );
    assert_eq!(
        failure(&format!("{CHAIN}entries = 1\nc |> why |> entries |> why")).1,
        "Cannot explain c|>why|>entries"
    );
    for stage in ["nodes", "holds", "edges", "indegrees", "distances"] {
        assert_eq!(
            failure(&format!("{CHAIN}c |> why |> {stage} |> entries")).1,
            format!("Cannot explain c|>why|>{stage}")
        );
    }
    let empty = failure(&format!("{CHAIN}c |> why |> entries()"));
    assert_eq!(empty, failure(&format!("{CHAIN}c |> why |> origins()")));
    assert_eq!(
        (empty.0, empty.1.as_str()),
        (ErrorKind::Syntax, "Unexpected ')'")
    );
    let control = failure(&format!("{CHAIN}c |> why |> holds()"));
    assert_eq!((control.0, control.1), (empty.0, empty.1));
    assert_eq!(
        outcome(
            &mut Runtime::new(),
            &format!("{CHAIN}c |> why |> entries(1)")
        ),
        outcome(&mut Runtime::new(), &format!("{CHAIN}c |> why |> holds(1)"))
    );
    assert_eq!(
        parse_expression("c |> why |> entries(1)").unwrap(),
        parse_expression("c |> why |> entries").unwrap()
    );
    for near in ["Entries", "entry"] {
        assert_eq!(
            failure(&format!("{CHAIN}c |> why |> {near}")),
            (ErrorKind::Type, format!("{near} is not an operation"), None),
            "{near}"
        );
    }
    let (kind, message, _) = failure(&format!("{CHAIN}c |>\nentries"));
    assert_eq!(
        (kind, message.as_str()),
        (ErrorKind::Syntax, "Expected an operation")
    );
}

#[test]
fn standing_declarations_follow_values_rewiring_redefinition_and_deletion() {
    let mut runtime = Runtime::new();
    checked(
        &mut runtime,
        &format!(
            "{CHAIN}pairs = c |> why |> entries\nimpact = a |> affects |> entries\nassert(pairs, [[\"c\", 6], [\"b\", 3], [\"a\", 1]])\nassert(impact, [[\"b\", 3], [\"c\", 6]])\na = 5\nassert(pairs, [[\"c\", 14], [\"b\", 7], [\"a\", 5]])\nassert(impact, [[\"b\", 7], [\"c\", 14]])\nc = a + b\nassert(pairs, [[\"c\", 12], [\"a\", 5], [\"b\", 7]])\nassert(impact, [[\"b\", 7], [\"c\", 12]])\nc = 6\nassert(pairs, [[\"c\", 6]])\nassert(impact, [[\"b\", 7]])\nc = b * 2\nassert(pairs, [[\"c\", 14], [\"b\", 7], [\"a\", 5]])\ndelete a\nassert(pairs, null)\nassert(impact, [])\na = 9\nassert(pairs, [[\"c\", 22], [\"b\", 11], [\"a\", 9]])\nassert(impact, [[\"b\", 11], [\"c\", 22]])\nb = 0\nassert(pairs, [[\"c\", 0], [\"b\", 0]])\nassert(impact, [])\nb = a + 1\nassert(impact, [[\"b\", 10], [\"c\", 20]])\nd = c + a\nassert(impact, [[\"b\", 10], [\"d\", 29], [\"c\", 20]])"
        ),
    );
}

#[test]
fn a_declaration_observes_what_the_same_declaration_with_holds_observes() {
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
        checked(&mut written, &format!("{setup}x = {selection} |> entries"));
        checked(&mut control, &format!("{setup}x = {selection} |> holds"));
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
            let pairs = json_of(&mut written, "x");
            let values = json_of(&mut control, "x");
            if values.is_null() {
                assert!(pairs.is_null(), "{selection} after {update:?}");
            } else {
                let halves: Vec<Json> = listed(pairs)
                    .into_iter()
                    .map(|pair| pair[1].clone())
                    .collect();
                assert_eq!(halves, listed(values), "{selection} after {update:?}");
            }
        }
    }
}

#[test]
fn functions_methods_lambdas_class_rules_and_conditions_evaluate_in_place() {
    checked(
        &mut Runtime::new(),
        &format!(
            "{ORDER}fee = 2\ndef pairs() => total |> why |> entries\nclass Bill(amount):\n    this.amount = amount\n    def pairs() => this.due |> why |> entries\n$Bill.due = $Bill.amount + fee\n$Bill.basis = $Bill.due |> why |> entries\nbill = Bill(10)\npick = [1].map(x -> total |> why |> entries)\nready = all e in (total |> why |> entries): e[1] > 0\nif (total |> why |> entries).length > 4:\n    big = true\nassert(pairs(), [[\"total\", 13.2], [\"subtotal\", 12], [\"tax\", 1.2], [\"price\", 4], [\"qty\", 3]])\nassert([bill.pairs(), bill.basis], [[[\"bill.due\", 12], [\"bill.amount\", 10], [\"fee\", 2]], [[\"bill.due\", 12], [\"bill.amount\", 10], [\"fee\", 2]]])\nassert(pick, [[[\"total\", 13.2], [\"subtotal\", 12], [\"tax\", 1.2], [\"price\", 4], [\"qty\", 3]]])\nassert([ready, big], [true, true])\nassert(`${{total |> why |> entries}}`, \"total,13.2,subtotal,12,tax,1.2,price,4,qty,3\")\ntotal = subtotal * 2\nassert(pairs(), [[\"total\", 24], [\"subtotal\", 12], [\"price\", 4], [\"qty\", 3]])\nassert(pick, [[[\"total\", 24], [\"subtotal\", 12], [\"price\", 4], [\"qty\", 3]]])\n$Bill.due = $Bill.amount * 2 + fee\nassert(bill.basis, [[\"bill.due\", 22], [\"bill.amount\", 10], [\"fee\", 2]])\nother = Bill(4)\nassert(other.basis, [[\"other.due\", 10], [\"other.amount\", 4], [\"fee\", 2]])"
        ),
    );
}

#[test]
fn snapshots_hypotheses_and_rollback_restore_the_entries() {
    checked(
        &mut Runtime::new(),
        &format!(
            "{CHAIN}pairs = c |> why |> entries\nfrozen = pairs.value\nc = a + b\nassert([pairs, frozen], [[[\"c\", 4], [\"a\", 1], [\"b\", 3]], [[\"c\", 6], [\"b\", 3], [\"a\", 1]]])\nplan = suppose:\n    c = b * 2\n    pairs.length\nassert([plan, pairs], [3, [[\"c\", 4], [\"a\", 1], [\"b\", 3]]])\nsuppose b = 7:\n    assert(pairs, [[\"c\", 8], [\"a\", 1], [\"b\", 7]])\n    assert(c |> why |> diff |> entries, [[\"c\", 8], [\"b\", 7]])\nfailure = \"\"\ntry:\n    c = b * 2\n    assert(pairs, [[\"c\", 6], [\"b\", 3], [\"a\", 1]])\n    missing.x = 1\ncatch error:\n    failure = error\nassert(failure, ReferenceError(\"missing is not defined\"))\nassert(pairs, [[\"c\", 4], [\"a\", 1], [\"b\", 3]])\ntry:\n    a = 6\n    throw \"UNDO\"\ncatch error:\n    assert(error, \"UNDO\")\nassert(pairs, [[\"c\", 4], [\"a\", 1], [\"b\", 3]])"
        ),
    );
    let mut runtime = Runtime::new();
    checked(&mut runtime, &format!("{CHAIN}pairs = c |> why |> entries"));
    let error = runtime
        .run("pairs = 1 |> entries")
        .expect_err("the assignment fails");
    assert_eq!(error.message(), "Cannot explain 1");
    checked(
        &mut runtime,
        "assert(pairs, [[\"c\", 6], [\"b\", 3], [\"a\", 1]])\nc = a + b\nassert(pairs, [[\"c\", 4], [\"a\", 1], [\"b\", 3]])",
    );
}

#[test]
fn rendering_shows_the_stage_as_written() {
    for (source, rendered) in [
        ("c |> why |> entries", "c|>why|>entries"),
        ("why c |> stated |> entries", "c|>why|>stated|>entries"),
        ("model |> entries", "model|>entries"),
        (
            "c |> why |> union(d |> why) |> entries",
            "c|>why|>union(d|>why)|>entries",
        ),
        ("c |> why |> entries |> why", "c|>why|>entries|>why"),
        ("(c |> why |> entries).length", "c|>why|>entries.length"),
    ] {
        let parsed = parse_expression(source).unwrap();
        assert_eq!(parsed.to_string(), rendered, "{source}");
    }
    for source in [
        "c |> why |> entries",
        "c |> entries",
        "c |> why |> depth(1) |> entries",
        "c |> why |> entries |> why",
        "model |> entries",
    ] {
        let parsed = parse_expression(source).unwrap();
        assert_eq!(
            parse_expression(&parsed.to_string()).unwrap(),
            parsed,
            "{source}"
        );
    }
    assert_eq!(
        parse("total|>why|>entries.length").unwrap_err().message(),
        "Unexpected '.'"
    );
    assert_eq!(
        failure(&format!("{ORDER}(total |> why |> entries).length |> why")).1,
        "Cannot explain total|>why|>entries.length"
    );
    assert_eq!(
        generate(&parse("def f(x = 1) => c |> why |> entries").unwrap()[0]),
        "def f(x=1):\n    return c|>why|>entries"
    );
    let file = SourceFile::new("keys");
    let output = file.run(
        &format!(
            "{CHAIN}if (c |> why |> entries).length > 2:\n    flag = 1\npairs = c |> why |> entries\n1"
        ),
        &["--graph"],
    );
    let listing = String::from_utf8(output.stdout).unwrap();
    assert!(
        listing.contains("  if(c|>why|>entries.length>2) [if]\n"),
        "{listing}"
    );
    assert!(listing.contains("  pairs [variable]\n"), "{listing}");
    assert_eq!(
        generate(&parse("pairs = c |> why |> entries").unwrap()[0]),
        "pairs=c|>why|>entries"
    );
    let error = Runtime::new()
        .run(&format!("{CHAIN}pairs = c |> why |> entries |> nodes"))
        .expect_err("the stage after it fails");
    assert_eq!(error.message(), "Cannot explain c|>why|>entries");
}

#[test]
fn the_records_number_later_anonymous_objects_as_the_other_projections_do() {
    let file = SourceFile::new("numbering");
    for (written, control) in [
        (
            "x = c |> why |> entries\np = {k: 1}\nq = p.value\n[String(p), (why q)[0].rule]",
            "x = c |> why |> holds\np = {k: 1}\nq = p.value\n[String(p), (why q)[0].rule]",
        ),
        (
            "x = model |> entries\np = {k: 1}\nString(p)",
            "x = model |> nodes\np = {k: 1}\nString(p)",
        ),
        (
            "x = a |> affects |> entries\ny = c |> why |> entries\np = {k: 1}\nString(p)",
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
                &format!("{CHAIN}x = c |> why |> entries\np = {{k: 1}}\nString(p)"),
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
    let program = format!("{CHAIN}pairs = c |> why |> entries\nb = 5\npairs");
    let spelled = program.replace(
        "pairs = c |> why |> entries",
        "pairs = (c |> why).map(s -> [s.node, s.holds])",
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
            assert!(listing.contains("  pairs [variable]\n"), "{listing}");
        } else {
            assert_eq!(written.stdout, accepted.stdout, "{options:?}");
        }
    }
    assert_eq!(
        String::from_utf8(file.run(&program, &["--json"]).stdout).unwrap(),
        "[[\"c\",10.0],[\"b\",5.0]]\n"
    );
    let failed = file.run(
        &format!("{CHAIN}entries = 1\nc |> why |> entries\n"),
        &["--json"],
    );
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: entries is not an operation (line 5, column 1)\n"
    );
    let session =
        "a = 1\nb = a + 2\nc = b * 2\npairs = c |> why |> entries\npairs\nb = 5\npairs\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "[[\"c\",6.0],[\"b\",3.0],[\"a\",1.0]]\n[[\"c\",6.0],[\"b\",3.0],[\"a\",1.0]]\n5.0\n[[\"c\",10.0],[\"b\",5.0]]\n"
            } else {
                "c,6,b,3,a,1\nc,6,b,3,a,1\n5\nc,10,b,5\n"
            };
            assert!(stdout.contains(expected), "{options:?} {stdout}");
        }
    }
    let failing = repl(
        "a = 1\nb = a + 2\nentries = 1\nb |> why |> entries\nb |> why |> holds\n.exit\n",
        &["--plain"],
    );
    assert!(failing.status.success(), "{failing:?}");
    let stdout = String::from_utf8(failing.stdout).unwrap();
    assert_eq!(
        String::from_utf8(failing.stderr).unwrap(),
        "TypeError: entries is not an operation (line 1, column 1)\n"
    );
    assert!(stdout.contains("3,1\n"), "{stdout}");
}

#[test]
fn readings_without_the_stage_keep_their_results() {
    for (source, expected) in [
        (
            format!("{ORDER}(total |> why).map(s -> [s.node, s.holds])"),
            PAIRS,
        ),
        (
            format!("{ORDER}(why total |> nodes).zip(why total |> holds)"),
            PAIRS,
        ),
        (
            format!("{ORDER}total |> why |> nodes"),
            "[\"total\",\"subtotal\",\"tax\",\"price\",\"qty\"]",
        ),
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
            format!("{ORDER}total |> why |> distances"),
            "[0.0,1.0,1.0,2.0,2.0]",
        ),
        ("entries = [1, 2]\nentries.length".to_string(), "2.0"),
        (
            "[1, 2].map(entries -> entries * 2)".to_string(),
            "[2.0,4.0]",
        ),
        (
            "class Ledger(entries):\n    this.entries = entries\nl = Ledger([3, 4])\nl.entries"
                .to_string(),
            "[3.0,4.0]",
        ),
        ("o = {entries: 2}\no.entries".to_string(), "2.0"),
        ("def entries(x) => x * 2\nentries(3)".to_string(), "6.0"),
        ("o = {a: 1}\no.entries()".to_string(), "null"),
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
        assert!(!writes_entries(&accepted), "{}", counterpart.title);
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
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.169.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-169-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(writes_entries(&record.code), "{}", record.id);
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
fn only_the_new_cases_write_entries_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut writing = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_entries(&case.source), new, "{}", case.title);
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
        "x |> entries",
        "x|>entries",
        "f(a |> why |> entries)",
        "`${a |> why |> entries}`",
        "(a |>\nentries)",
        "a |> why |> entries(1)",
    ] {
        assert!(writes_entries(source), "{source}");
    }
    for source in [
        "entries",
        "entries(a)",
        "entries a",
        "o.entries",
        "o.entries()",
        "x |> entry",
        "x |> Entries",
        "\"a |> entries\"",
        "# a |> entries\nx = 1",
        "(a |> why).map(s -> [s.node, s.holds])",
    ] {
        assert!(!writes_entries(source), "{source}");
    }
    assert_eq!(writing, 7);
    assert_eq!(assertions, 34);
    assert_eq!(cases, 1653);
}

#[test]
fn the_new_cases_stand_together_after_nuc_167_and_before_nuc_157() {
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
        let clearing = cases
            .iter()
            .rposition(|case| calls_member(&case.source, &["clear"]))
            .expect("the cases of NUC 167 stand in every document");
        let padding = cases
            .iter()
            .position(|case| calls_member(&case.source, &["rjust", "ljust", "PadLeft", "PadRight"]))
            .expect("the cases of NUC 157 stand in every document");
        assert!(clearing < first, "{}", own[0]);
        assert!(first + own.len() <= padding, "{}", own[0]);
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Entries of reasoning selections\n\n```\n")
        .expect("the language reference documents entries");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected.as_deref(),
        Some("[[\"total\",8],[\"fee\",4]]")
    );
    for line in [
        "[NUC 169](nuc-0169.md)",
        "selection |> entries                  the pairs (selection).map(step => [step.node, step.holds]); ends the pipeline (NUC 169)",
        "[entries of reasoning selections](../nucleoid.spec.md#entries-of-reasoning-selections)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    assert!(include_str!("../FEATURES.md").contains("[NUC 169](docs/nuc-0169.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 169](nuc-0169.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Entries of reasoning selections\n")
        .expect("the specification states entries");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/reasoning_entries.rs`"));
    assert!(contract.contains("[NUC 169](docs/nuc-0169.md)"));
}

#[test]
fn long_explanations_pair_every_step_and_chains_stay_bounded() {
    let size = 400_u16;
    let mut source = String::from("v0 = 1\n");
    for index in 1..size {
        source.push_str(&format!("v{index} = v{} + 1\n", index - 1));
    }
    let mut runtime = Runtime::new();
    checked(&mut runtime, &source);
    let last = size - 1;
    let explanation: Vec<Json> = (0..size)
        .rev()
        .map(|index| {
            Json::from(vec![
                Json::from(format!("v{index}")),
                Json::from(f64::from(index + 1)),
            ])
        })
        .collect();
    assert_eq!(
        entries(&mut runtime, &format!("v{last} |> why")),
        Json::Array(explanation)
    );
    let impact: Vec<Json> = (1..size)
        .map(|index| {
            Json::from(vec![
                Json::from(format!("v{index}")),
                Json::from(f64::from(index + 1)),
            ])
        })
        .collect();
    assert_eq!(entries(&mut runtime, "v0 |> affects"), Json::Array(impact));
    let error = parse(&format!("a{}", " |> entries".repeat(2_000))).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax);
    assert_eq!(error.message(), "Expression has too many operands");
}

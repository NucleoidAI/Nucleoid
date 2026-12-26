mod common;

use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::lang::ast::generator::{generate, generate_all};
use nucleoid::lang::ast::{Stmt, parse};
use nucleoid::nuc::Nuc;
use nucleoid::scope::Scope;
use nucleoid::{Error, ErrorKind, Position, Runtime};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid re-raises the caught error with a bare throw in a catch clause",
    "Nucleoid re-raises from a rule filed in a catch clause only while a clause runs",
    "Nucleoid uses a bare throw in function clauses and nested try statements",
];
const REFERENCE_TITLE: &str = "Nucleoid re-raises a caught error unchanged with a bare throw";
const FEATURES_TITLE: &str =
    "A bare throw lets a checkout handle a missing tax and re-raise every other error";
const EXAMPLES_TITLE: &str =
    "A bare throw reports the first failure when a backup cannot serve a key";
const NO_CAUGHT_ERROR: &str = "No caught error to rethrow";

const PRELUDE: &str = "unit = \"kg\"\ntotal = 1\nif total > 5:\n    throw \"over budget\"\nlevel = 1\nif level > 5:\n    r = missing\nclass Gauge(v):\n    this.v = v\n";
const PRELUDE_LINES: usize = 9;

const FAILURES: [&str; 10] = [
    "y = missing",
    "y = unit.scale(2)",
    "f() = 1",
    "throw \"disk full\"",
    "throw 42",
    "throw {code: 7, unit: unit}",
    "throw [1, \"two\", Gauge(3)]",
    "total = 8",
    "level = 9",
    "Gauge(missing)",
];

const SPELLINGS: [&str; 18] = [
    "try:\n    {S}\ncatch e:\n    throw",
    "try:\n    {S}\ncatch:\n    throw",
    "try:\n    {S}\ncatch (e):\n    throw",
    "try\n    {S}\ncatch e\n    throw",
    "try:\n    {S}\nexcept:\n    throw",
    "try:\n    {S}\nexcept Exception:\n    throw",
    "try:\n    {S}\nexcept Exception as e:\n    throw",
    "try: {S} catch e: throw",
    "try: {S}\ncatch e: throw",
    "try: {S} catch e: { throw }",
    "try: {S} catch e: throw; z = 1",
    "try:\n    {S}\ncatch e:\n    pass\n    throw  # again\n    z = 1",
    "try:\n    {S}\ncatch e:\n    if e == \"\":\n        z = 1\n    else:\n        throw",
    "try:\n    {S}\ncatch e:\n    if false:\n        z = 1\n    elif true:\n        throw\n    else:\n        z = 2",
    "try:\n    {S}\ncatch e:\n    i = 0\n    while i < 3:\n        i = i + 1\n        if i == 2:\n            throw",
    "try:\n    {S}\ncatch e:\n    {\n        throw\n    }",
    "try:\n    {S}\ncatch e:\n    try:\n        throw\n    catch f:\n        throw",
    "try:\n    {S}\ncatch e:\n    defer:\n        throw\n    z = 1",
];

#[derive(Deserialize)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn documents() -> Vec<common::Case> {
    let mut cases = common::cases(include_str!("../nucleoid.spec.md"));
    cases.extend(common::cases(include_str!("reference.md")));
    cases.extend(common::snippets(
        include_str!("../FEATURES.md"),
        "FEATURES.md",
    ));
    cases.extend(common::snippets(
        include_str!("../docs/examples.md"),
        "docs/examples.md",
    ));
    cases
}

fn own_case(title: &str) -> common::Case {
    let mut matching = documents()
        .into_iter()
        .filter(|case| case.title == title)
        .collect::<Vec<_>>();
    assert_eq!(matching.len(), 1, "{title} is in its document once");
    matching.remove(0)
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn rethrows(source: &str) -> usize {
    format!("{:?}", tree(source)).matches("Rethrow").count()
}

fn assertion_count(source: &str) -> usize {
    common::assertions::protected_assertions(&tree(source)).len()
}

fn renumbered(text: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("obj:") {
        let digits = after
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(after.len());
        let (identifier, tail) = after.split_at(digits);
        let ordinal = match seen.iter().position(|known| *known == identifier) {
            Some(ordinal) => ordinal,
            None => {
                seen.push(identifier);
                seen.len() - 1
            }
        };
        result.push_str(before);
        result.push_str("obj:");
        result.push_str(&ordinal.to_string());
        rest = tail;
    }
    result.push_str(rest);
    result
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

fn tracing() -> Runtime {
    let mut runtime = Runtime::new();
    runtime.set_error_traces(true);
    runtime
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => {
            let json = renumbered(&runtime.serialize_json(&value).unwrap());
            Ok(integral(serde_json::from_str(&json).unwrap()))
        }
        Err(error) => Err(renumbered(&error.to_string())),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn failure_in(runtime: &mut Runtime, source: &str) -> Error {
    runtime
        .run(source)
        .expect_err(&format!("{source} raises an error"))
}

fn failure(source: &str) -> Error {
    failure_in(&mut tracing(), source)
}

fn fingerprint(runtime: &Runtime, error: &Error) -> String {
    let value = error
        .thrown_value()
        .map(|value| runtime.serialize_json(value).unwrap());
    renumbered(&format!(
        "{:?}|{}|{:?}|{:?}|{:?}",
        error.kind(),
        error.message(),
        value,
        error.position(),
        error.trace()
    ))
}

fn raised(source: &str) -> String {
    let mut runtime = tracing();
    let error = failure_in(&mut runtime, source);
    fingerprint(&runtime, &error)
}

fn spelled(spelling: &str, statement: &str) -> String {
    spelling.replace("{S}", statement)
}

fn indented(source: &str) -> String {
    source
        .lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn bound_by_outer_clause(program: &str) -> Result<serde_json::Value, String> {
    outcome(&format!(
        "{PRELUDE}try:\n{}\ncatch outer:\n    seen = outer\n[seen, total, level, Gauge.length]",
        indented(program)
    ))
}

#[test]
fn every_new_case_runs_its_assertions_and_holds_a_bare_throw() {
    let mut titles = SPEC_TITLES.to_vec();
    titles.extend([REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE]);
    for title in titles {
        let case = own_case(title);
        assert!(rethrows(&case.source) > 0, "{title}");
        let count = assertion_count(&case.source);
        assert!(count > 0, "{title} asserts its behavior");
        let mut runtime = Runtime::new();
        common::check_with_count(&mut runtime, &case, count)
            .unwrap_or_else(|reason| panic!("{title}: {reason}"));
        assert_eq!(runtime.assertions_run(), count, "{title}");
    }
}

#[test]
fn every_spelling_re_raises_the_caught_error_unchanged() {
    for statement in FAILURES {
        let original = raised(&format!("{PRELUDE}{statement}"));
        assert!(
            original.contains(&format!(
                "Some(Position {{ line: {}, column: 1 }})",
                PRELUDE_LINES + 1
            )),
            "{original}"
        );
        let binding = bound_by_outer_clause(statement);
        assert!(binding.is_ok(), "{statement}: {binding:?}");
        for spelling in SPELLINGS {
            let program = spelled(spelling, statement);
            assert_eq!(rethrows(&program), spelling.matches("throw").count());
            assert_eq!(
                raised(&format!("{PRELUDE}{program}")),
                original,
                "{program}"
            );
            assert_eq!(bound_by_outer_clause(&program), binding, "{program}");
        }
    }
}

#[test]
fn throw_e_throws_the_text_of_a_runtime_error_without_its_kind_or_trace() {
    for (statement, kind) in [
        ("y = missing", ErrorKind::Reference),
        ("y = unit.scale(2)", ErrorKind::Type),
        ("f() = 1", ErrorKind::Syntax),
        ("level = 9", ErrorKind::Reference),
    ] {
        let original = failure(&format!("{PRELUDE}{statement}"));
        let rethrown = failure(&format!(
            "{PRELUDE}try:\n    {statement}\ncatch e:\n    throw"
        ));
        let named = failure(&format!(
            "{PRELUDE}try:\n    {statement}\ncatch e:\n    throw e"
        ));
        assert_eq!(original.kind(), kind, "{statement}");
        assert_eq!(rethrown.kind(), kind, "{statement}");
        assert_eq!(rethrown.message(), original.message(), "{statement}");
        assert_eq!(rethrown.trace(), original.trace(), "{statement}");
        assert_eq!(named.kind(), ErrorKind::Thrown, "{statement}");
        assert_eq!(
            named.message(),
            format!("{}: {}", kind.as_str(), original.message()),
            "{statement}"
        );
        assert!(named.trace().is_empty(), "{statement}");
    }
    let traced = failure(&format!(
        "{PRELUDE}try:\n    level = 9\ncatch e:\n    throw"
    ));
    assert!(!traced.trace().is_empty());
    assert_eq!(traced.position(), Some(Position::new(PRELUDE_LINES + 1, 1)));
}

#[test]
fn a_bare_throw_raises_the_error_of_the_innermost_running_clause() {
    let source = "def probe():\n    try:\n        a = first\n    catch e:\n        try:\n            b = second\n        catch f:\n            try:\n                throw\n            catch g:\n                inner = g\n        try:\n            throw\n        catch h:\n            return [inner, h]\nprobe()";
    assert_eq!(
        outcome(source),
        Ok(json!([
            "ReferenceError: second is not defined",
            "ReferenceError: first is not defined"
        ]))
    );
    let source = "def handler():\n    try:\n        z = third\n    catch k:\n        throw\ntry:\n    a = first\ncatch e:\n    try:\n        handler()\n    catch m:\n        got = m\n    try:\n        throw\n    catch n:\n        again = n\n[got, again]";
    assert_eq!(
        outcome(source),
        Ok(json!([
            "ReferenceError: third is not defined",
            "ReferenceError: first is not defined"
        ]))
    );
    let source = "log = []\ntry:\n    try:\n        a = first\n    catch e:\n        log.push(1)\n        try:\n            b = second\n        catch f:\n            log.push(2)\n        throw\ncatch outer:\n    r = [outer, log]\nr";
    assert_eq!(
        outcome(source),
        Ok(json!(["ReferenceError: first is not defined", []]))
    );
    let source = "try:\n    y = missing\ncatch e:\n    try:\n        z = other\n    catch f:\n        pass\n    finally:\n        throw";
    assert_eq!(
        outcome(source),
        Err("ReferenceError: missing is not defined (line 1, column 1)".to_string())
    );
}

#[test]
fn rules_filed_in_a_clause_re_raise_the_clause_that_runs_when_they_run() {
    let mut runtime = tracing();
    let filed = "x = 1\ntry:\n    y = missing\ncatch e:\n    if x > 5:\n        throw";
    assert!(runtime.run(filed).is_ok());
    let error = failure_in(&mut runtime, "x = 10");
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), NO_CAUGHT_ERROR);
    assert_eq!(error.position(), Some(Position::new(1, 1)));
    assert!(!error.trace().is_empty());
    assert_eq!(outcome_in(&mut runtime, "x"), Ok(json!(1)));
    let error = failure_in(&mut runtime, "try:\n    z = other\ncatch f:\n    x = 7");
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "other is not defined");
    let caught = "try:\n    try:\n        z = other\n    catch f:\n        x = 7\ncatch g:\n    during = g\nduring";
    assert_eq!(
        outcome_in(&mut runtime, caught),
        Ok(json!("ReferenceError: other is not defined"))
    );
    assert_eq!(outcome_in(&mut runtime, "x"), Ok(json!(1)));
    assert_eq!(outcome_in(&mut runtime, "x = 3\nx"), Ok(json!(3)));

    let mut runtime = Runtime::new();
    let classes = "class Item(v):\n    this.v = v\nfirst = Item(9)\ntry:\n    y = missing\ncatch e:\n    if $Item.v > 5:\n        throw\ncatch_result = 1";
    let error = failure_in(&mut runtime, classes);
    assert_eq!(error.message(), "missing is not defined");
    let mut runtime = Runtime::new();
    let classes = "class Item(v):\n    this.v = v\ntry:\n    y = missing\ncatch e:\n    if $Item.v > 5:\n        throw\nsmall = Item(2)";
    assert!(runtime.run(classes).is_ok());
    let error = failure_in(&mut runtime, "large = Item(9)");
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), NO_CAUGHT_ERROR);
    assert_eq!(outcome_in(&mut runtime, "Item.length"), Ok(json!(1)));
}

#[test]
fn a_bare_throw_re_raises_from_every_suite_nested_in_the_clause() {
    for (source, expected) in [
        (
            "a = 1\nb = 2\ntry:\n    try:\n        c = absent\n    catch e:\n        together:\n            a = 10\n            b = 20\n            throw\ncatch outer:\n    r = [outer, a, b]\nr",
            json!(["ReferenceError: absent is not defined", 1, 2]),
        ),
        (
            "stock = 5\ntry:\n    try:\n        stock = stock - unknown\n    catch e:\n        suppose:\n            stock = 0\n            throw\ncatch outer:\n    r = [outer, stock]\nr",
            json!(["ReferenceError: unknown is not defined", 5]),
        ),
        (
            "class Job(state):\n    this.state = state\nJob(\"done\")\nJob(\"failed\")\nseen = []\ntry:\n    try:\n        y = missing\n    catch e:\n        for job of Job:\n            if job.state == \"failed\":\n                throw\n            seen.push(job.state)\ncatch outer:\n    r = [outer, seen]\nr",
            json!(["ReferenceError: missing is not defined", []]),
        ),
        (
            "n = 0\ntry:\n    try:\n        y = missing\n    catch e:\n        repeat 3:\n            n = n + 1\n            if n == 2:\n                throw\ncatch outer:\n    r = [outer, n]\nr",
            json!(["ReferenceError: missing is not defined", 0]),
        ),
        (
            "def run(job):\n    try:\n        return job.start()\n    catch e:\n        try:\n            throw\n        catch f:\n            return [\"retried\", f]\nrun(\"build\")",
            json!(["retried", "TypeError: build.start is not a function"]),
        ),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
}

#[test]
fn deferred_suites_of_a_clause_re_raise_when_their_list_ends() {
    for (source, expected) in [
        (
            "order = []\ntry:\n    try:\n        y = missing\n    catch e:\n        defer:\n            throw\n        order.push(\"cleanup\")\ncatch outer:\n    r = outer\nr",
            Ok(json!("ReferenceError: missing is not defined")),
        ),
        (
            "try:\n    try:\n        y = missing\n    catch e:\n        defer:\n            throw\n        z = other\ncatch outer:\n    r = outer\nr",
            Ok(json!("ReferenceError: missing is not defined")),
        ),
        (
            "try:\n    try:\n        y = missing\n    catch e:\n        defer:\n            throw \"first declared\"\n        defer:\n            throw\ncatch outer:\n    r = outer\nr",
            Ok(json!("first declared")),
        ),
        (
            "try:\n    try:\n        y = missing\n    catch e:\n        defer:\n            throw\n        defer:\n            throw \"last declared\"\ncatch outer:\n    r = outer\nr",
            Ok(json!("ReferenceError: missing is not defined")),
        ),
        (
            "try:\n    try:\n        y = missing\n    catch e:\n        if true:\n            defer:\n                throw\n        z = 1\ncatch outer:\n    r = [outer, z]\nr",
            Err("ReferenceError: z is not defined (line 1, column 1)".to_string()),
        ),
    ] {
        assert_eq!(outcome(source), expected, "{source}");
    }
    let mut runtime = Runtime::new();
    let filed = "x = 1\ntry:\n    y = missing\ncatch e:\n    if x > 5:\n        defer:\n            throw\n        z = 1";
    assert!(runtime.run(filed).is_ok());
    let error = failure_in(&mut runtime, "x = 10");
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), NO_CAUGHT_ERROR);
    assert_eq!(outcome_in(&mut runtime, "x"), Ok(json!(1)));
}

#[test]
fn a_clause_rolls_back_runs_finally_and_returns_as_with_throw_e() {
    let source = "log = []\ndef f():\n    try:\n        y = missing\n    catch:\n        log.push(\"handled\")\n        throw\n    finally:\n        log.push(\"cleanup\")\ntry:\n    f()\ncatch g:\n    r = [g, log]\nr";
    assert_eq!(
        outcome(source),
        Ok(json!(["ReferenceError: missing is not defined", []]))
    );
    let source = "def f():\n    try:\n        y = missing\n    catch:\n        throw\n    finally:\n        return \"finally wins\"\nf()";
    assert_eq!(outcome(source), Ok(json!("finally wins")));
    let source = "kept = 1\ntry:\n    kept = 2\n    y = missing\ncatch e:\n    kept = 3\n    throw";
    let mut runtime = Runtime::new();
    let error = failure_in(&mut runtime, source);
    assert_eq!(error.message(), "missing is not defined");
    assert_eq!(
        outcome_in(&mut runtime, "kept"),
        Err("ReferenceError: kept is not defined (line 1, column 1)".to_string())
    );
}

#[test]
fn a_bare_throw_spends_one_step_as_pass_does() {
    let handled = "try:\n    y = missing\ncatch e:\n    pass";
    let rethrown = "try:\n    y = missing\ncatch e:\n    throw";
    let limited = |steps: u64| {
        let mut runtime = Runtime::new();
        runtime.set_step_limit(NonZeroU64::new(steps));
        runtime
    };
    let exceeded =
        |error: &Error| error.kind() == ErrorKind::Type && error.message() == "Step limit exceeded";
    let mut needed = 1;
    while limited(needed).run(handled).is_err() {
        needed += 1;
        assert!(needed < 100, "the handled program fits in 100 steps");
    }
    let error = failure_in(&mut limited(needed), rethrown);
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert!(exceeded(&failure_in(&mut limited(needed - 1), rethrown)));
    assert!(exceeded(&failure_in(&mut limited(needed - 1), handled)));
    let file = SourceFile::new("steps");
    let enough = needed.to_string();
    let fewer = (needed - 1).to_string();
    assert!(
        file.run(handled, &["--max-steps", &enough])
            .status
            .success()
    );
    let first = |output: Output| lines(&output.stderr).first().cloned().unwrap_or_default();
    assert!(
        first(file.run(rethrown, &["--max-steps", &enough]))
            .starts_with("ReferenceError: missing is not defined")
    );
    for source in [handled, rethrown] {
        assert!(
            first(file.run(source, &["--max-steps", &fewer]))
                .starts_with("TypeError: Step limit exceeded"),
            "{source}"
        );
    }
}

#[test]
fn the_public_conversion_raises_the_error_of_the_running_clause() {
    let mut runtime = Runtime::new();
    let mut scope = Scope::new();
    let error = Nuc::convert(&mut runtime, &mut scope, &Stmt::Rethrow).expect_err("no clause runs");
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), NO_CAUGHT_ERROR);
    assert_eq!(generate(&Stmt::Rethrow), "throw");
    for (source, expected) in [
        (
            "try:\n    throw \"STOP\"\ncatch problem:\n    throw",
            "STOP",
        ),
        (
            "try:\n    y = missing\ncatch problem:\n    try:\n        z = other\n    catch inner:\n        throw\n",
            "other is not defined",
        ),
    ] {
        let mut runtime = Runtime::new();
        let mut scope = Scope::new();
        let mut node = Nuc::convert(&mut runtime, &mut scope, &tree(source)[0]).unwrap();
        let error = node
            .run(&mut runtime, &mut scope)
            .expect_err("the clause re-raises");
        assert_eq!(error.message(), expected, "{source}");
        let error = Nuc::convert(&mut runtime, &mut scope, &Stmt::Rethrow)
            .expect_err("the clause has finished");
        assert_eq!(error.message(), NO_CAUGHT_ERROR);
    }
}

#[test]
fn a_runtime_cloned_between_runs_carries_no_caught_error() {
    let mut runtime = Runtime::new();
    let filed = "x = 1\ntry:\n    y = missing\ncatch e:\n    if x > 5:\n        throw";
    assert!(runtime.run(filed).is_ok());
    let mut copy = runtime.clone();
    for runtime in [&mut runtime, &mut copy] {
        let error = failure_in(runtime, "x = 10");
        assert_eq!(error.message(), NO_CAUGHT_ERROR);
        assert_eq!(
            outcome_in(
                runtime,
                "try:\n    try:\n        z = other\n    catch f:\n        x = 9\ncatch g:\n    r = g\nr"
            ),
            Ok(json!("ReferenceError: other is not defined"))
        );
    }
}

#[test]
fn rendering_reads_back_the_same_statement() {
    let source = "def load(key, retries = 2):\n    try:\n        return fetch(key)\n    catch e:\n        if retries > 0:\n            return load(key, retries - 1)\n        throw\nclass Store(path = \"data\"):\n    def read(key, fallback = null):\n        try:\n            return this.path.read(key)\n        except:\n            throw";
    let statements = tree(source);
    assert_eq!(generate_all(&statements).matches("throw").count(), 2);
    for statement in &statements {
        let rendered = generate(statement);
        assert_eq!(rendered.matches("throw").count(), 1, "{rendered}");
        assert_eq!(
            tree(&rendered),
            std::slice::from_ref(statement),
            "{rendered}"
        );
    }
    assert_eq!(
        outcome(&format!("{source}\nload(\"a\", 1)")),
        Err("ReferenceError: fetch is not defined (line 14, column 1)".to_string())
    );
}

#[test]
fn the_synthesized_records_run_their_returns_and_hold_a_bare_throw() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.270.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-270-{:04}", index + 1));
        assert!(rethrows(&record.code) > 0, "{}", record.id);
        let count = assertion_count(&record.code);
        let mut runtime = Runtime::new();
        let case = common::Case {
            title: record.description.clone(),
            source: record.code.clone(),
            expected: record.returns.clone(),
        };
        common::check_with_count(&mut runtime, &case, count)
            .unwrap_or_else(|reason| panic!("{}: {reason}", record.id));
        assert_eq!(runtime.assertions_run(), count, "{}", record.id);
    }
}

#[test]
fn the_documents_show_the_cases_they_name() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Bare rethrow in catch clauses\n\n```\n")
        .expect("the language reference documents the bare rethrow");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected.as_deref(),
        Some("[\"TypeError: none.reduce is not a function\",2]")
    );
    for line in [
        "    throw                              in that suite, re-raises the caught error unchanged (NUC 270)",
        "| A bare `throw` that runs while no catch clause runs, such as an `if` that a clause filed and that runs again after the clause | `No caught error to rethrow` |",
        "[Bare rethrow in catch clauses](#bare-rethrow-in-catch-clauses)",
        "[root contract](../nucleoid.spec.md#bare-rethrow-in-catch-clauses)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    for (document, link, contract) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 270](docs/nuc-0270.md)",
            "(nucleoid.spec.md#bare-rethrow-in-catch-clauses)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 270](nuc-0270.md)",
            "(../nucleoid.spec.md#bare-rethrow-in-catch-clauses)",
        ),
    ] {
        assert!(document.contains(link), "{link}");
        assert!(document.contains(contract), "{contract}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Bare rethrow in catch clauses\n")
        .expect("the specification states the bare rethrow");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for text in [
        format!("`{first}`"),
        format!("`{last}`"),
        "[NUC 270](docs/nuc-0270.md)".to_string(),
        "`tests/bare_rethrow.rs`".to_string(),
    ] {
        assert!(contract.contains(&text), "{text}");
    }
    assert!(!contract.contains("```"));
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    for line in [
        "      | rethrowStmt                       /* in a clause body (NUC 270) */\n      | THROW expression ",
        "rethrowStmt\n    ::= THROW                             /* Stmt::Rethrow */",
    ] {
        assert!(grammar.contains(line), "{line}");
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-bare-rethrow-{label}-{}.nuc",
            std::process::id()
        ));
        std::fs::File::create(&path).unwrap();
        Self(path)
    }

    fn run(&self, source: &str, options: &[&str]) -> Output {
        std::fs::write(&self.0, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .args(options)
            .arg(&self.0)
            .env_remove("TERM")
            .output()
            .unwrap()
    }
}

impl Drop for SourceFile {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_file(&self.0) {
            eprintln!("{} stays: {error}", self.0.display());
        }
    }
}

fn lines(bytes: &[u8]) -> Vec<String> {
    std::str::from_utf8(bytes)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn files_report_the_original_error_in_every_format() {
    let file = SourceFile::new("formats");
    let original =
        "price = 4\ntotal = 0\nif total > 5:\n    throw \"over budget\"\ntotal = price * 2";
    let rethrown = "price = 4\ntotal = 0\nif total > 5:\n    throw \"over budget\"\ntry:\n    total = price * 2\ncatch e:\n    if e.startsWith(\"ReferenceError\"):\n        total = 0\n    else:\n        throw";
    for options in [
        &[][..],
        &["--error-format", "json"][..],
        &["--error-trace"][..],
        &["--error-trace", "--error-format", "json"][..],
    ] {
        let expected = file.run(original, options);
        let actual = file.run(rethrown, options);
        assert!(!expected.status.success(), "{options:?}");
        assert_eq!(actual.status.code(), expected.status.code(), "{options:?}");
        assert_eq!(
            lines(&actual.stdout),
            lines(&expected.stdout),
            "{options:?}"
        );
        assert_eq!(
            lines(&actual.stderr),
            lines(&expected.stderr),
            "{options:?}"
        );
    }
    let traced = file.run(rethrown, &["--error-trace"]);
    let traced = lines(&traced.stderr).join("\n");
    assert!(traced.contains("over budget"), "{traced}");
    assert!(traced.contains("if(total>5)"), "{traced}");
}

#[test]
fn files_graphs_states_and_checks_read_the_bare_throw() {
    let file = SourceFile::new("views");
    let program = "x = 1\ntry:\n    y = missing\ncatch e:\n    if x > 5:\n        throw\n    handled = e\nhandled";
    let passing = program.replace("        throw", "        pass");
    for newline in ["\n", "\r\n"] {
        let program = program.replace('\n', newline);
        let passing = passing.replace('\n', newline);
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--state"][..],
            &["--dot"][..],
            &["--check"][..],
        ] {
            let actual = file.run(&program, options);
            let expected = file.run(&passing, options);
            assert!(actual.status.success(), "{options:?}");
            assert_eq!(
                lines(&actual.stdout),
                lines(&expected.stdout),
                "{options:?}"
            );
            assert_eq!(
                lines(&actual.stderr),
                lines(&expected.stderr),
                "{options:?}"
            );
        }
    }
    let shown = file.run(program, &[]);
    assert_eq!(
        lines(&shown.stdout),
        ["ReferenceError: missing is not defined"]
    );
}

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-bare-rethrow-session-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn session(&self, input: &str) -> (Vec<String>, Vec<String>) {
        use std::io::Write as _;

        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .arg("--plain")
            .current_dir(&self.0)
            .env_remove("TERM")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{input}");
        (lines(&output.stdout), lines(&output.stderr))
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("{} stays: {error}", self.0.display());
        }
    }
}

#[test]
fn repl_sessions_undo_redo_save_and_load_the_filed_rule() {
    let workspace = Workspace::new();
    let refused = "TypeError: No caught error to rethrow (line 1, column 1)";
    let (stdout, stderr) = workspace.session(
        "x = 1\ntry:\n    y = missing\ncatch e:\n    if x > 5:\n        throw\n    handled = e\n\nx = 10\n.undo\n.redo\nx = 10\nx\n.save rethrow.nuc\n",
    );
    let banner = stdout.get(..3).unwrap();
    assert_eq!(
        stdout.get(3..).unwrap(),
        [
            "1",
            "ReferenceError: missing is not defined",
            "Undid 'try: ...'.",
            "Redid 'try: ...'.",
            "1",
            "Saved 2 inputs to rethrow.nuc.",
        ]
    );
    assert_eq!(stderr, [refused, refused]);
    let (loaded, errors) = workspace.session(".load rethrow.nuc\nx = 10\nx\n");
    assert_eq!(loaded.get(..3).unwrap(), banner);
    assert_eq!(
        loaded.get(3..).unwrap(),
        ["ReferenceError: missing is not defined", "1"]
    );
    assert_eq!(errors, [refused]);
}

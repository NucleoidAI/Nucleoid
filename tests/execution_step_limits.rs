use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::graph::NodeKey;
use nucleoid::{CompiledProgram, Error, ErrorKind, Position, Runtime, Value};

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const EXCEEDED: &str = "TypeError: Step limit exceeded";

fn limited(steps: u64) -> Runtime {
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(steps));
    runtime
}

fn exceeded(error: &Error) -> bool {
    error.kind() == ErrorKind::Type && error.message() == "Step limit exceeded"
}

fn fails(source: &str, steps: u64) -> bool {
    matches!(limited(steps).run(source), Err(error) if exceeded(&error))
}

fn spends(source: &str, steps: u64) {
    let unlimited = Runtime::new().run(source);
    assert_eq!(limited(steps).run(source), unlimited, "{source}");
    let error = limited(steps - 1).run(source).expect_err(source);
    assert!(exceeded(&error), "{source}: {error}");
}

fn count(source: &str) -> u64 {
    let mut high = 1;
    for _ in 0..40 {
        if !fails(source, high) {
            break;
        }
        high *= 2;
    }
    let mut low = high / 2 + 1;
    for _ in 0..40 {
        if low >= high {
            break;
        }
        let middle = low + (high - low) / 2;
        if fails(source, middle) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    high
}

fn numbers(values: &[i32]) -> Value {
    Value::List(values.iter().copied().map(Value::number).collect())
}

#[test]
fn the_limit_is_off_by_default_and_reads_back_what_was_set() {
    let mut runtime = Runtime::new();
    assert_eq!(runtime.step_limit(), None);
    assert_eq!(Runtime::default().step_limit(), None);
    runtime.set_step_limit(NonZeroU64::new(5));
    assert_eq!(runtime.step_limit(), NonZeroU64::new(5));
    runtime.set_step_limit(NonZeroU64::new(u64::MAX));
    assert_eq!(runtime.step_limit(), NonZeroU64::new(u64::MAX));
    runtime.set_step_limit(None);
    assert_eq!(runtime.step_limit(), None);
    assert_eq!(
        runtime.run("[1, 2, 3].map(v -> v)").unwrap(),
        numbers(&[1, 2, 3])
    );
}

#[test]
fn statements_blocks_and_branches_spend_one_step_each() {
    for (source, steps) in [
        ("a = 1\nb = 2\nc = 3\n[a, b, c]", 4),
        ("{\n    a = 1\n    b = 2\n}\na + b", 4),
        ("x = 5\nif x > 3:\n    y = 1\nelse:\n    y = 2\ny", 4),
        ("x = 5\nif x > 3:\n    y = 1\nelse:\n    y = 2\nx = 1\ny", 7),
        ("a = 1\nb = a + 1\na = 2\nb", 5),
        ("a = 1\nb = a + 1\nc = b + 1\na = 2\nc", 7),
    ] {
        spends(source, steps);
    }
}

#[test]
fn calls_of_functions_methods_lambdas_and_constructors_spend_one_step_each() {
    for (source, steps) in [
        ("def f(a) => a * 2\nf(3)", 4),
        ("def g(a):\n    b = a + 1\n    return b * 2\ng(3)", 5),
        ("function h(a) {\n    return a + 1\n}\nh(1)", 4),
        ("def f(n) => n <= 0 ? 0 : 1 + f(n - 1)\nf(5)", 14),
        ("twice = x -> x * 2\ntwice(4)", 3),
        ("twice = x -> x * 2\ntwice(twice(4))", 4),
        (
            "class Box(v):\n    this.v = v\n    def twice() => this.v * 2\nbox = Box(4)\nbox.twice()",
            7,
        ),
        ("class Item\nItem()\nItem()\nItem.length", 6),
        (
            "class Parent(amount):\n    this.amount = amount\nclass Child: Parent\n    def init amount:\n        super(amount + 1)\nc = Child(3)\nc.amount",
            8,
        ),
    ] {
        spends(source, steps);
    }
}

#[test]
fn callbacks_selectors_sections_and_comprehensions_spend_one_step_per_item() {
    for (source, steps) in [
        ("[1, 2, 3].map(v -> v * 2)", 4),
        ("[1, 2, 3, 4].filter(v -> v > 2)", 5),
        ("[1, 2, 3].reduce((total, v) -> total + v, 0)", 4),
        ("[1, 2, 3].sum(v -> v * 2)", 4),
        ("[{v: 1}, {v: 2}].map(.v)", 3),
        ("[1, 5, 9].filter(> 4)", 4),
        ("[v * 2 for v in [1, 2, 3]]", 4),
        ("[v * 2 for v in [1, 2, 3] if v > 1]", 6),
        (
            "class Order(paid):\n    this.paid = paid\nOrder(true)\nOrder(false)\nOrder.removeWhere(order -> order.paid)\nOrder.length",
            11,
        ),
    ] {
        spends(source, steps);
    }
    let plain = count("xs = [3, 1, 2]\nxs.sort()\nxs");
    let compared = count("xs = [3, 1, 2]\nxs.sort((a, b) -> a - b)\nxs");
    assert_eq!(plain, 3);
    assert!(compared > plain, "{compared}");
    spends("xs = [3, 1, 2]\nxs.sort((a, b) -> a - b)\nxs", compared);
}

#[test]
fn loops_spend_one_step_per_iteration_before_their_bodies() {
    for (source, steps) in [
        ("i = 0\nwhile i < 3:\n    i = i + 1\ni", 9),
        ("n = 0\nrepeat 3:\n    n = n + 1\nn", 9),
        ("n = 0\nrepeat:\n    n = n + 1\nuntil n >= 3\nn", 9),
        ("i = 0\nrepeat 5: {}\ni", 13),
        (
            "class Item\nItem()\nItem()\nn = 0\nfor it in Item:\n    n = n + 1\nn",
            12,
        ),
        (
            "o = {a: 1, b: 2}\nn = 0\nfor k, v in o:\n    n = n + v\nn",
            8,
        ),
        ("n = 0\nfor c in \"abc\":\n    n = n + 1\nn", 9),
    ] {
        spends(source, steps);
    }
}

#[test]
fn quantifiers_spend_one_step_per_member_they_test() {
    for (source, steps) in [
        ("all v in [1, 2, 3]: v > 0", 4),
        ("every v in [1, 2, 3]: v > 0", 4),
        ("any v in [1, 2, 3]: v > 1", 3),
        ("exactly 2 v in [1, 2, 3]: v > 1", 4),
        ("at least 2 v in [1, 2, 3]: v > 1", 4),
        ("at most 1 v in [1, 2, 3]: v > 1", 4),
        ("all v in [1, 2]: any w in [1, 2, 3]: w >= v", 6),
    ] {
        spends(source, steps);
    }
}

#[test]
fn class_rules_spend_one_step_per_instance_and_reevaluation() {
    for (source, steps) in [
        (
            "class P(v):\n    this.v = v\na = P(1)\nb = P(2)\n$P.w = $P.v * 2\n[a.w, b.w]",
            11,
        ),
        (
            "class P(v):\n    this.v = v\n$P.w = $P.v * 2\na = P(1)\nb = P(2)\na.v = 5\n[a.w, b.w]",
            13,
        ),
    ] {
        spends(source, steps);
    }
}

#[test]
fn deferred_suites_hypotheses_and_exception_bodies_spend_their_statements() {
    for (source, steps) in [
        ("def f():\n    defer:\n        x = 1\n    return 2\nf()", 5),
        ("x = 1\nsuppose:\n    x = 2\nx", 4),
        ("x = 1\ny = suppose:\n    x = 2\n    x * 3\ny", 6),
        (
            "try:\n    a = 1\ncatch:\n    b = 2\nfinally:\n    c = 3\n[a, c]",
            4,
        ),
        ("try:\n    throw 1\ncatch:\n    b = 2\nb", 4),
        ("x = 0\ntry:\n    throw 1\ncatch:\n    ;", 3),
    ] {
        spends(source, steps);
    }
}

#[test]
fn every_run_compiled_run_and_batch_starts_a_fresh_count() {
    let source = "a = 1\nb = 2\nc = 3\n[a, b, c]";
    let mut runtime = limited(4);
    for _ in 0..3 {
        assert_eq!(runtime.run(source).unwrap(), numbers(&[1, 2, 3]));
    }
    let program = CompiledProgram::new("[1, 2, 3].map(v -> v)").unwrap();
    for _ in 0..3 {
        assert_eq!(runtime.run_compiled(&program).unwrap(), numbers(&[1, 2, 3]));
        assert_eq!(
            runtime
                .run_compiled_batch(std::slice::from_ref(&program))
                .unwrap(),
            vec![numbers(&[1, 2, 3])]
        );
    }
    assert!(exceeded(&limited(3).run_compiled(&program).unwrap_err()));
    let mut runtime = limited(4);
    assert!(exceeded(
        &runtime.run("[1, 2, 3, 4].map(v -> v)").unwrap_err()
    ));
    assert_eq!(runtime.run_compiled(&program).unwrap(), numbers(&[1, 2, 3]));
    assert!(exceeded(
        &runtime.run("[1, 2, 3, 4].map(v -> v)").unwrap_err()
    ));
    assert_eq!(
        runtime
            .run_compiled_batch(std::slice::from_ref(&program))
            .unwrap(),
        vec![numbers(&[1, 2, 3])]
    );
    assert_eq!(
        runtime.run_compiled_batch(&[]).unwrap(),
        Vec::<Value>::new()
    );
}

#[test]
fn a_batch_spends_one_budget_and_rolls_back_whole() {
    let mapped = CompiledProgram::new("[1, 2, 3].map(v -> v)").unwrap();
    let pair = [
        CompiledProgram::new("[1, 2, 3].map(v -> v)").unwrap(),
        CompiledProgram::new("[1, 2, 3].map(v -> v)").unwrap(),
    ];
    assert_eq!(limited(8).run_compiled_batch(&pair).unwrap().len(), 2);
    let error = limited(7).run_compiled_batch(&pair).unwrap_err();
    assert!(exceeded(&error));
    assert_eq!(error.position(), Some(Position::new(1, 1)));
    let mut runtime = Runtime::new();
    runtime.run("base = 1").unwrap();
    runtime.set_step_limit(NonZeroU64::new(5));
    let batch = [
        CompiledProgram::new("base = 2\nx = 1").unwrap(),
        CompiledProgram::new("y = 2\n\n[1, 2, 3].map(v -> v)").unwrap(),
    ];
    let error = runtime.run_compiled_batch(&batch).unwrap_err();
    assert!(exceeded(&error));
    assert_eq!(error.position(), Some(Position::new(3, 1)));
    assert_eq!(runtime.run("base").unwrap(), Value::number(1));
    assert!(!runtime.state.has_variable("x"));
    assert!(!runtime.state.has_variable("y"));
    assert!(!runtime.graph.contains(&NodeKey::variable("x")));
    assert_eq!(runtime.run_compiled(&mapped).unwrap(), numbers(&[1, 2, 3]));
}

#[test]
fn exceeding_the_limit_rolls_the_whole_run_back() {
    let mut runtime = Runtime::new();
    runtime
        .run("base = 1\nclass Item(v):\n    this.v = v\nkept = Item(1)\ntotal = base + 1")
        .unwrap();
    runtime.set_step_limit(NonZeroU64::new(8));
    let error = runtime
        .run("base = 2\nextra = 3\nmade = Item(5)\nrepeat 100:\n    base = base + 1")
        .unwrap_err();
    assert!(exceeded(&error));
    assert_eq!(error.position(), Some(Position::new(4, 1)));
    assert_eq!(
        runtime.run("[base, total, Item.length, kept.v]").unwrap(),
        numbers(&[1, 2, 1, 1])
    );
    assert!(!runtime.state.has_variable("extra"));
    assert!(!runtime.state.has_variable("made"));
    assert!(!runtime.graph.contains(&NodeKey::variable("extra")));
}

#[test]
fn try_catch_finally_and_deferred_suites_cannot_resume_a_run() {
    for source in [
        "x = 0\ntry:\n    while true:\n        x = x + 1\ncatch:\n    x = -1\nx",
        "x = 0\ntry:\n    while true:\n        x = x + 1\ncatch:\n    ;",
        "x = 0\ntry:\n    while true:\n        x = x + 1\ncatch:\n    ;\nfinally:\n    ;",
        "x = 0\ntry:\n    while true:\n        x = x + 1\ncatch error:\n    x = error\nfinally:\n    x = -2\nx",
        "x = 0\ntry:\n    throw \"first\"\ncatch:\n    while true:\n        x = x + 1\nfinally:\n    ;",
        "def f():\n    defer:\n        return 1\n    while true:\n        pass\nf()",
        "def g():\n    try:\n        while true:\n            pass\n    catch:\n        ;\n    return 5\ng()",
        "x = 0\ndefer:\n    ;\nwhile true:\n    x = x + 1",
    ] {
        let mut runtime = limited(500);
        let error = runtime.run(source).expect_err(source);
        assert!(exceeded(&error), "{source}: {error}");
        assert!(!runtime.state.has_variable("x"), "{source}");
        assert!(runtime.graph.is_empty(), "{source}");
    }
    let swallowed = "x = 0\ntry:\n    while true:\n        x = x + 1\ncatch:\n    ;";
    assert_eq!(Runtime::new().run(swallowed).unwrap(), Value::Null);
    let replaced = "def f():\n    defer:\n        return 1\n    while true:\n        pass\nf()";
    assert_eq!(Runtime::new().run(replaced).unwrap(), Value::number(1));
}

#[test]
fn the_error_is_a_type_error_at_the_running_top_level_statement() {
    let error = limited(3)
        .run("a = 1\nb = 2\nwhile true:\n    pass")
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "Step limit exceeded");
    assert_eq!(error.position(), Some(Position::new(3, 1)));
    assert_eq!(
        error.to_string(),
        "TypeError: Step limit exceeded (line 3, column 1)"
    );
    assert!(error.thrown_value().is_none());
    let error = limited(5)
        .run("def f():\n    while true:\n        pass\n\n  f()")
        .unwrap_err();
    assert!(exceeded(&error));
    assert_eq!(error.position(), Some(Position::new(5, 3)));
    let error = limited(5)
        .run("a = 1\nb = a + 1\nc = b + 1\na = 2")
        .unwrap_err();
    assert!(exceeded(&error));
    assert_eq!(error.position(), Some(Position::new(4, 1)));
    let caught = limited(4)
        .run("x = 1\ntry:\n    y = [1, 2, 3].map(v -> v)\ncatch error:\n    y = error")
        .unwrap_err();
    assert!(exceeded(&caught));
    assert_eq!(caught.position(), Some(Position::new(2, 1)));
}

#[test]
fn clone_copies_the_limit_and_clear_keeps_it() {
    let mut runtime = limited(3);
    runtime.run("x = 1").unwrap();
    let mut copy = runtime.clone();
    assert_eq!(copy.step_limit(), NonZeroU64::new(3));
    assert!(exceeded(&copy.run("[1, 2, 3].map(v -> v)").unwrap_err()));
    let mut destination = Runtime::new();
    destination.clone_from(&runtime);
    assert_eq!(destination.step_limit(), NonZeroU64::new(3));
    runtime.clear();
    assert_eq!(runtime.step_limit(), NonZeroU64::new(3));
    assert!(exceeded(&runtime.run("[1, 2, 3].map(v -> v)").unwrap_err()));
    copy.set_step_limit(None);
    assert_eq!(
        copy.run("[x, [1, 2, 3].map(v -> v)]").unwrap(),
        Value::List(vec![Value::number(1), numbers(&[1, 2, 3])])
    );
    assert_eq!(runtime.step_limit(), NonZeroU64::new(3));
    assert_eq!(destination.run("x").unwrap(), Value::number(1));
}

#[test]
fn the_same_program_spends_the_same_steps_on_every_run() {
    let source = "class P(v):\n    this.v = v\n$P.w = $P.v * 2\ndef total() => P.sum(p -> p.w)\nrepeat 4:\n    P(2)\nn = 0\nfor p in P:\n    n = n + p.w\nflag = all p in P: p.w > 0\nseen = [p.v for p in P if p.v > 1]\nsum = total()\n[n, sum, flag, seen.length]";
    let steps = count(source);
    assert!(steps > 40, "{steps}");
    for _ in 0..3 {
        assert_eq!(count(source), steps);
        spends(source, steps);
    }
    let program = CompiledProgram::new(source).unwrap();
    let mut compiled = limited(steps);
    let expected = Runtime::new().run(source).unwrap();
    assert_eq!(compiled.run_compiled(&program).unwrap(), expected);
    let mut short = limited(steps - 1);
    assert!(exceeded(&short.run_compiled(&program).unwrap_err()));
    let template = limited(steps);
    for _ in 0..3 {
        let mut copy = template.clone();
        assert_eq!(copy.run(source).unwrap(), expected);
    }
}

#[test]
fn assertions_reached_before_the_limit_keep_their_count_and_diagnostics() {
    let mut runtime = limited(4);
    let error = runtime
        .run("assert(1, 1)\nassert(1, 2)\nwhile true:\n    pass")
        .unwrap_err();
    assert!(exceeded(&error));
    assert_eq!(runtime.assertions_run(), 2);
    let failures = runtime.take_assertions();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].actual, Value::number(1));
    assert_eq!(failures[0].expected, Value::number(2));
}

#[test]
fn runaway_runs_stop_at_the_limit_and_existing_limits_still_apply() {
    let endless = "n = 0\nwhile true:\n    n = n + 1";
    assert!(exceeded(&limited(200_000).run(endless).unwrap_err()));
    let unlimited = Runtime::new().run(endless).unwrap_err();
    assert_eq!(unlimited.message(), "Loop did not terminate");
    assert_eq!(limited(u64::MAX).run(endless).unwrap_err(), unlimited);
    let runaway = "n = 0\nrepeat 100000:\n    repeat 100000:\n        n = n + 1\nn";
    let error = limited(10_000).run(runaway).unwrap_err();
    assert!(exceeded(&error));
    assert_eq!(error.position(), Some(Position::new(2, 1)));
    let depth = "def f(n) => n <= 0 ? 0 : 1 + f(n - 1)\nf(200)";
    let deep = Runtime::new().run(depth).unwrap_err();
    assert_eq!(deep.message(), "Maximum expression depth exceeded");
    assert_eq!(limited(1_000).run(depth).unwrap_err(), deep);
    assert!(exceeded(&limited(50).run(depth).unwrap_err()));
    let oversized = "repeat 100001:\n    pass";
    assert_eq!(
        limited(5).run(oversized).unwrap_err().message(),
        "Repeat count is too large"
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "nucleoid-step-limits-{label}-{}.nuc",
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

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn file_runs_stop_at_the_limit_with_json_and_graph_output() {
    let file = SourceFile::new("file");
    let source = "x = 1\ny = x + 1\ny";
    let graph =
        "\nlogic graph (2 nodes)\n  x [variable]\n    updates  y\n  y [variable]\n    reads    x\n";
    for (options, stdout) in [
        (&["--max-steps", "3"][..], "2\n".to_string()),
        (&["--max-steps=3"][..], "2\n".to_string()),
        (&["--max-steps", "3", "--json"][..], "2.0\n".to_string()),
        (&["--graph", "--max-steps", "3"][..], format!("2\n{graph}")),
        (
            &["--max-steps", "4", "--json", "--graph"][..],
            format!("2.0\n{graph}"),
        ),
    ] {
        let output = file.run(source, options);
        assert!(output.status.success(), "{options:?} {output:?}");
        assert_eq!(text(&output.stdout), stdout, "{options:?}");
        assert!(output.stderr.is_empty(), "{options:?} {output:?}");
    }
    for options in [
        &["--max-steps", "2"][..],
        &["--max-steps", "2", "--json"][..],
        &["--max-steps", "2", "--graph"][..],
        &["--json", "--graph", "--max-steps=2"][..],
    ] {
        let output = file.run(source, options);
        assert_eq!(output.status.code(), Some(1), "{options:?} {output:?}");
        assert!(output.stdout.is_empty(), "{options:?} {output:?}");
        assert_eq!(
            text(&output.stderr),
            format!("{EXCEEDED} (line 3, column 1)\n"),
            "{options:?}"
        );
    }
    let runaway = "n = 0\nrepeat 100000:\n    repeat 100000:\n        n = n + 1\nn";
    let output = file.run(runaway, &["--max-steps", "1000"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        text(&output.stderr),
        format!("{EXCEEDED} (line 2, column 1)\n")
    );
}

#[test]
fn every_repl_submission_runs_under_the_limit_and_clear_keeps_it() {
    let session = "x = 1\ny = x + 1\n[1, 2, 3].map(v -> v)\ny\n.clear\n[1, 2, 3].map(v -> v)\n[1, 2].map(v -> v)\n.exit\n";
    for plain in [false, true] {
        for json in [false, true] {
            for newline in ["\n", "\r\n"] {
                let mut options = vec!["--max-steps", "3"];
                if plain {
                    options.push("--plain");
                }
                if json {
                    options.push("--json");
                }
                let output = repl(&session.replace('\n', newline), &options);
                assert!(output.status.success(), "{options:?} {output:?}");
                let results = if json {
                    "1.0\n2.0\n2.0\nState cleared.\n[1.0,2.0]\n"
                } else {
                    "1\n2\n2\nState cleared.\n1,2\n"
                };
                assert_eq!(
                    text(&output.stdout),
                    format!("{BANNER}{results}"),
                    "{options:?} {newline:?}"
                );
                assert_eq!(
                    text(&output.stderr),
                    format!("{EXCEEDED} (line 1, column 1)\n{EXCEEDED} (line 1, column 1)\n"),
                    "{options:?} {newline:?}"
                );
            }
        }
    }
}

#[test]
fn max_steps_accepts_only_positive_integers() {
    let file = SourceFile::new("values");
    for value in ["0", "-1", "abc", "1.5", "18446744073709551616", ""] {
        let option = format!("--max-steps={value}");
        let output = file.run("1", &[&option]);
        assert_eq!(output.status.code(), Some(2), "{value:?} {output:?}");
        assert!(output.stdout.is_empty(), "{value:?} {output:?}");
        assert!(
            text(&output.stderr)
                .contains(&format!("invalid value '{value}' for '--max-steps <N>'")),
            "{value:?} {output:?}"
        );
    }
    let output = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .arg("--max-steps")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        text(&output.stderr).contains("a value is required for '--max-steps <N>'"),
        "{output:?}"
    );
    let output = file.run("1", &["--max-steps", "-1"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        text(&output.stderr).contains("unexpected argument '-1' found"),
        "{output:?}"
    );
    let output = file.run("1", &["--max-steps", "18446744073709551615"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(text(&output.stdout), "1\n");
}

#[test]
fn help_describes_max_steps_without_a_trailing_period() {
    let help = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success(), "{help:?}");
    let help = text(&help.stdout);
    let line = help
        .lines()
        .find(|line| line.trim_start().starts_with("--max-steps <N>"))
        .unwrap_or_else(|| panic!("{help}"));
    assert!(
        line.contains("Fail any run that takes more than N execution steps"),
        "{help}"
    );
    assert!(help.lines().all(|line| !line.ends_with('.')), "{help}");
}

#[test]
fn runs_without_the_flag_keep_their_results_and_existing_limits() {
    let file = SourceFile::new("unlimited");
    for (source, code, stdout, stderr) in [
        ("x = 1\ny = x + 1\ny", 0, "2\n", ""),
        ("[1, 2, 3].map(v -> v * 2)", 0, "2,4,6\n", ""),
        (
            "n = 0\nwhile true:\n    n = n + 1",
            1,
            "",
            "TypeError: Loop did not terminate (line 2, column 1)\n",
        ),
        (
            "def f(n) => n <= 0 ? 0 : 1 + f(n - 1)\nf(200)",
            1,
            "",
            "TypeError: Maximum expression depth exceeded (line 2, column 1)\n",
        ),
        (
            "class C(n):\n    this.next = C(n - 1)\nC(200)",
            1,
            "",
            "TypeError: Maximum expression depth exceeded (line 3, column 1)\n",
        ),
    ] {
        for options in [&[][..], &["--max-steps", "18446744073709551615"][..]] {
            let output = file.run(source, options);
            assert_eq!(output.status.code(), Some(code), "{source} {options:?}");
            assert_eq!(text(&output.stdout), stdout, "{source} {options:?}");
            assert_eq!(text(&output.stderr), stderr, "{source} {options:?}");
        }
    }
    let output = repl("[1, 2, 3].map(v -> v)\n.exit\n", &["--plain"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(text(&output.stdout), format!("{BANNER}1,2,3\n"));
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[path = "execution_step_limits/usage.rs"]
mod usage;

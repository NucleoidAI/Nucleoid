use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use nucleoid::{CompiledProgram, Runtime, Value};

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const NOON: i64 = 1_796_299_200_000;
const NOON_ISO: &str = "2026-12-03T12:00:00.000Z";

fn checked_at_millis(millis: i64) -> Option<SystemTime> {
    let offset = Duration::from_millis(millis.unsigned_abs());
    if millis < 0 {
        UNIX_EPOCH.checked_sub(offset)
    } else {
        UNIX_EPOCH.checked_add(offset)
    }
}

fn at_millis(millis: i64) -> SystemTime {
    checked_at_millis(millis).unwrap_or_else(|| panic!("SystemTime cannot hold {millis} ms"))
}

fn fixed(time: SystemTime) -> Runtime {
    let mut runtime = Runtime::new();
    runtime.set_fixed_time(Some(time));
    runtime
}

fn run(runtime: &mut Runtime, source: &str) -> Value {
    runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn number(millis: i64) -> Value {
    Value::Number(millis as f64)
}

fn numbers(values: &[i64]) -> Value {
    Value::List(values.iter().copied().map(number).collect())
}

fn system_millis() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(elapsed.as_millis()).unwrap()
}

fn graph_text(runtime: &Runtime) -> String {
    let mut text = String::new();
    for node in runtime.graph.nodes() {
        let reads: Vec<String> = node.dependencies.iter().map(ToString::to_string).collect();
        let updates: Vec<String> = node.dependents.iter().map(ToString::to_string).collect();
        writeln!(text, "{} [{}] {reads:?} {updates:?}", node.key, node.kind).unwrap();
    }
    text
}

#[test]
fn the_clock_is_not_fixed_by_default_and_reads_back_exactly_what_was_set() {
    assert_eq!(Runtime::new().fixed_time(), None);
    assert_eq!(Runtime::default().fixed_time(), None);
    let mut runtime = Runtime::new();
    let precise = UNIX_EPOCH + Duration::new(1_796_299_200, 123_456_700);
    runtime.set_fixed_time(Some(precise));
    assert_eq!(runtime.fixed_time(), Some(precise));
    let earlier = UNIX_EPOCH - Duration::from_micros(500);
    runtime.set_fixed_time(Some(earlier));
    assert_eq!(runtime.fixed_time(), Some(earlier));
    runtime.set_fixed_time(None);
    assert_eq!(runtime.fixed_time(), None);
    let before = system_millis();
    let readings = run(
        &mut runtime,
        "[Date.now(), Date().getTime(), Date.UTC(2020, 0, 1), new Date().getTime()]",
    );
    let after = system_millis();
    let Value::List(readings) = readings else {
        panic!("{readings:?}");
    };
    assert_eq!(readings.len(), 4);
    for reading in readings {
        let Value::Number(millis) = reading else {
            panic!("{reading:?}");
        };
        assert!(
            before as f64 <= millis && millis <= after as f64,
            "{before} {millis} {after}"
        );
    }
}

#[test]
fn each_reading_returns_the_fixed_time_in_whole_milliseconds_rounded_down() {
    for (time, millis, iso) in [
        (UNIX_EPOCH, 0, "1970-01-01T00:00:00.000Z"),
        (
            UNIX_EPOCH + Duration::from_millis(1),
            1,
            "1970-01-01T00:00:00.001Z",
        ),
        (
            UNIX_EPOCH + Duration::from_micros(1_500),
            1,
            "1970-01-01T00:00:00.001Z",
        ),
        (
            UNIX_EPOCH + Duration::new(0, 999_900),
            0,
            "1970-01-01T00:00:00.000Z",
        ),
        (
            UNIX_EPOCH - Duration::from_micros(500),
            -1,
            "1969-12-31T23:59:59.999Z",
        ),
        (
            UNIX_EPOCH - Duration::from_millis(1),
            -1,
            "1969-12-31T23:59:59.999Z",
        ),
        (
            UNIX_EPOCH - Duration::new(0, 1_000_100),
            -2,
            "1969-12-31T23:59:59.998Z",
        ),
        (
            UNIX_EPOCH - Duration::from_millis(1_000),
            -1_000,
            "1969-12-31T23:59:59.000Z",
        ),
        (
            UNIX_EPOCH + Duration::new(1_796_299_200, 123_456_700),
            1_796_299_200_123,
            "2026-12-03T12:00:00.123Z",
        ),
        (
            UNIX_EPOCH - Duration::from_millis(11_644_473_600_000),
            -11_644_473_600_000,
            "1601-01-01T00:00:00.000Z",
        ),
        (
            UNIX_EPOCH + Duration::new(910_692_730_085, 477_580_700),
            910_692_730_085_477,
            "+30828-09-14T02:48:05.477Z",
        ),
    ] {
        let mut runtime = fixed(time);
        let built = run(&mut Runtime::new(), &format!("Date({millis})"));
        assert_eq!(built, Value::Date(millis), "{iso}");
        assert_eq!(run(&mut runtime, "Date()"), built, "{iso}");
        assert_eq!(run(&mut runtime, "new Date()"), built, "{iso}");
        assert_eq!(run(&mut runtime, "Date.now()"), number(millis), "{iso}");
        assert_eq!(run(&mut runtime, "Date.UTC()"), number(millis), "{iso}");
        assert_eq!(
            run(&mut runtime, "Date.UTC(2020, 0, 1)"),
            number(millis),
            "{iso}"
        );
        assert_eq!(
            run(&mut runtime, "Date().getTime()"),
            number(millis),
            "{iso}"
        );
        assert_eq!(
            run(&mut runtime, "Date().toISOString()"),
            Value::String(iso.to_string())
        );
        assert_eq!(
            run(
                &mut runtime,
                "calendar = Date\n[calendar.now(), calendar.UTC(1, 2)]"
            ),
            numbers(&[millis, millis]),
            "{iso}"
        );
    }
}

#[test]
fn readings_keep_evaluating_their_arguments_and_raising_their_errors() {
    let mut runtime = fixed(at_millis(NOON));
    assert_eq!(
        run(
            &mut runtime,
            "log = []\nstamp = Date.UTC(log.push(1), log.push(2))\nlog"
        ),
        numbers(&[1, 2])
    );
    assert_eq!(run(&mut runtime, "stamp"), number(NOON));
    for source in ["Date.UTC(missing)", "Date.now(missing)", "Date(missing)"] {
        let error = runtime.run(source).unwrap_err();
        assert_eq!(
            error.to_string(),
            "ReferenceError: missing is not defined (line 1, column 1)",
            "{source}"
        );
    }
}

#[test]
fn every_other_date_path_is_unchanged_by_a_fixed_time() {
    for source in [
        "Date(0)",
        "Date(-1000).toISOString()",
        "Date(1.7).getTime()",
        "Date(-1.7).getTime()",
        "Date(1e19).getTime()",
        "Date(-1e19).toISOString()",
        "Date(8210266876799999).toISOString()",
        "Date(\"2026-12-03T12:00:00Z\")",
        "Date(\"2026-12-03\").getTime()",
        "Date(\"03 Dec 2026 12:00:00 GMT\").getTime()",
        "Date(\"2026-12-03T07:00:00-05:00\").getTime()",
        "Date(Date(1234)).getTime()",
        "Date.parse(\"2026-12-03\")",
        "Date.parse(\"soon\")",
        "Date.parse()",
        "d = Date(1796299200123)\n[d.getTime(), d.valueOf(), d.getYear(), d.getFullYear(), d.getMonth(), d.getDate(), d.getDay(), d.getHours(), d.getMinutes(), d.getSeconds(), d.toDateString(), d.toISOString(), d.toJSON(), d.toString()]",
        "[Date(1000) < Date(2000), Date(5000) - Date(1000), Date(0) == Date(0)]",
        "[Date(0), Date(1000)]",
        "[{at: Date(1000)}.at.getTime()]",
        "Date(true)",
        "Date(\"soon\")",
        "Date.foo()",
        "Date(0).foo()",
        "Date.now",
    ] {
        let unfixed = format!("{:?}", Runtime::new().run(source));
        let fixed_reading = format!("{:?}", fixed(at_millis(NOON)).run(source));
        assert_eq!(fixed_reading, unfixed, "{source}");
    }
}

#[test]
fn declarations_read_the_setting_in_force_when_they_are_evaluated() {
    let mut runtime = fixed(at_millis(1_000));
    run(&mut runtime, "x = 1\nt = Date.now() + x\nd = Date()");
    assert_eq!(
        run(&mut runtime, "[t, d.getTime()]"),
        numbers(&[1_001, 1_000])
    );
    runtime.set_fixed_time(Some(at_millis(5_000)));
    assert_eq!(
        run(&mut runtime, "[t, d.getTime()]"),
        numbers(&[1_001, 1_000])
    );
    assert_eq!(run(&mut runtime, "x = 2\nt"), number(5_002));
    assert_eq!(run(&mut runtime, "d.getTime()"), number(1_000));
    assert_eq!(
        run(&mut runtime, "[t@0, t@1, t@last]"),
        numbers(&[1_001, 5_002, 5_002])
    );
    runtime.set_fixed_time(None);
    let before = system_millis();
    let Value::Number(reading) = run(&mut runtime, "x = 3\nt") else {
        panic!("t is a number");
    };
    let after = system_millis();
    assert!(before as f64 + 3.0 <= reading && reading <= after as f64 + 3.0);
}

#[test]
fn class_level_rules_read_the_setting_for_instances_created_before_and_after() {
    let mut runtime = fixed(at_millis(1_000));
    run(
        &mut runtime,
        "class Order(n):\n    this.n = n\nfirst = Order(1)\n$Order.stamp = Date.now() + $Order.n",
    );
    assert_eq!(run(&mut runtime, "first.stamp"), number(1_001));
    runtime.set_fixed_time(Some(at_millis(2_000)));
    assert_eq!(
        run(
            &mut runtime,
            "second = Order(2)\n[first.stamp, second.stamp]"
        ),
        numbers(&[1_001, 2_002])
    );
    runtime.set_fixed_time(Some(at_millis(3_000)));
    assert_eq!(
        run(&mut runtime, "first.n = 5\n[first.stamp, second.stamp]"),
        numbers(&[3_005, 2_002])
    );
}

#[test]
fn functions_methods_and_lambdas_read_the_setting_when_they_are_called() {
    let mut runtime = fixed(at_millis(1_000));
    run(
        &mut runtime,
        "def stamp(offset) => Date.now() + offset\nclass Clock:\n    def read() => Date()\nclock = Clock()\nlater = x -> Date.now() + x",
    );
    let calls = "[stamp(1), clock.read().getTime(), later(2), [3, 4].map(x -> Date.now() + x)[1]]";
    assert_eq!(
        run(&mut runtime, calls),
        numbers(&[1_001, 1_000, 1_002, 1_004])
    );
    runtime.set_fixed_time(Some(at_millis(7_000)));
    assert_eq!(
        run(&mut runtime, calls),
        numbers(&[7_001, 7_000, 7_002, 7_004])
    );
}

#[test]
fn snapshots_value_assignments_and_suppose_blocks_read_the_setting_once() {
    let mut runtime = fixed(at_millis(1_000));
    run(
        &mut runtime,
        "x = 1\nsnapshot = Date.now() + x.value\nstamp := Date()\nseen = suppose x = 10: Date.now() + x",
    );
    assert_eq!(
        run(&mut runtime, "[snapshot, stamp.getTime(), seen, x]"),
        numbers(&[1_001, 1_000, 1_010, 1])
    );
    runtime.set_fixed_time(Some(at_millis(2_000)));
    assert_eq!(
        run(&mut runtime, "x = 2\n[snapshot, stamp.getTime()]"),
        numbers(&[1_001, 1_000])
    );
    assert_eq!(
        run(&mut runtime, "(stamp |> why).map(s -> s.rule)"),
        Value::List(vec![Value::String("stamp = Date(1000)".to_string())])
    );
    assert_eq!(
        run(&mut runtime, "suppose x = 20: Date.now() + x"),
        number(2_020)
    );
    assert_eq!(runtime.fixed_time(), Some(at_millis(2_000)));
}

#[test]
fn loops_conditions_and_exceptions_read_the_setting() {
    let mut runtime = fixed(at_millis(1_000));
    assert_eq!(
        run(
            &mut runtime,
            "total = 0\nrepeat 3:\n    total = total + Date.now()\ntotal"
        ),
        number(3_000)
    );
    assert_eq!(
        run(
            &mut runtime,
            "n = 0\nwhile Date.now() > n:\n    n = n + 250\nn"
        ),
        number(1_000)
    );
    assert_eq!(
        run(
            &mut runtime,
            "try:\n    throw Date.now()\ncatch error:\n    error + 1"
        ),
        number(1_001)
    );
    run(
        &mut runtime,
        "limit = 1500\nflag = 0\nif Date.now() > limit: flag = 1",
    );
    assert_eq!(run(&mut runtime, "flag"), number(0));
    runtime.set_fixed_time(Some(at_millis(2_000)));
    assert_eq!(run(&mut runtime, "flag"), number(0));
    assert_eq!(run(&mut runtime, "limit = 1800\nflag"), number(1));
    assert_eq!(
        run(&mut runtime, "start = Date.now()\nDate.now() - start"),
        number(0)
    );
    assert_eq!(
        run(
            &mut runtime,
            "items = [Date(), Date(0)]\n[items[0].getTime(), {at: Date()}.at.getTime()]"
        ),
        numbers(&[2_000, 2_000])
    );
}

#[test]
fn rollback_clear_and_clones_keep_the_setting_as_configuration() {
    let noon = at_millis(NOON);
    let mut runtime = fixed(noon);
    assert!(runtime.run("stamp = Date.now()\nthrow \"stop\"").is_err());
    assert_eq!(runtime.fixed_time(), Some(noon));
    assert!(runtime.run("stamp").is_err());
    assert!(runtime.run("suppose x = 1: throw Date.now()").is_err());
    assert_eq!(runtime.fixed_time(), Some(noon));
    run(&mut runtime, "kept = Date.now()");
    runtime.clear();
    assert_eq!(runtime.fixed_time(), Some(noon));
    assert!(runtime.run("kept").is_err());
    assert_eq!(run(&mut runtime, "Date.now()"), number(NOON));
    let mut copy = runtime.clone();
    assert_eq!(copy.fixed_time(), Some(noon));
    assert_eq!(run(&mut copy, "Date.now()"), number(NOON));
    runtime.set_fixed_time(Some(UNIX_EPOCH));
    assert_eq!(run(&mut copy, "Date.now()"), number(NOON));
    assert_eq!(run(&mut runtime, "Date.now()"), number(0));
    copy.clone_from(&runtime);
    assert_eq!(copy.fixed_time(), Some(UNIX_EPOCH));
    assert_eq!(run(&mut copy, "Date.now()"), number(0));
    copy.clone_from(&Runtime::new());
    assert_eq!(copy.fixed_time(), None);
    assert_eq!(runtime.clone().fixed_time(), Some(UNIX_EPOCH));
}

#[test]
fn compiled_programs_and_batches_read_the_setting_when_they_run() {
    let program = CompiledProgram::new("[Date.now(), Date().getTime()]").unwrap();
    let mut first = fixed(at_millis(1_000));
    let mut second = fixed(at_millis(2_000));
    assert_eq!(
        first.run_compiled(&program).unwrap(),
        numbers(&[1_000, 1_000])
    );
    assert_eq!(
        second.run_compiled(&program).unwrap(),
        numbers(&[2_000, 2_000])
    );
    first.set_fixed_time(Some(at_millis(3_000)));
    assert_eq!(
        first.run_compiled(&program).unwrap(),
        numbers(&[3_000, 3_000])
    );
    let batch = [
        CompiledProgram::new("a = Date.now()").unwrap(),
        CompiledProgram::new("b = Date.now() + 1\n[a, b]").unwrap(),
    ];
    assert_eq!(
        first.run_compiled_batch(&batch).unwrap(),
        vec![number(3_000), numbers(&[3_000, 3_001])]
    );
    let failing = [
        CompiledProgram::new("c = Date.now()").unwrap(),
        CompiledProgram::new("throw Date.now()").unwrap(),
    ];
    assert!(second.run_compiled_batch(&failing).is_err());
    assert!(second.run("c").is_err());
    assert_eq!(second.fixed_time(), Some(at_millis(2_000)));
}

#[test]
fn graphs_why_and_affects_do_not_show_the_setting() {
    let source = "x = 1\nt = Date.now() + x\nd = Date()\nclass Order(n):\n    this.n = n\n$Order.stamp = Date.now() + $Order.n\nfirst = Order(1)";
    let mut unfixed = Runtime::new();
    let mut runtime = fixed(at_millis(NOON));
    run(&mut unfixed, source);
    run(&mut runtime, source);
    assert_eq!(graph_text(&runtime), graph_text(&unfixed));
    for query in [
        "(t |> why).map(s -> [s.node, s.rule, s.state, s.from])",
        "(x |> affects).map(s -> [s.node, s.rule])",
        "(model |> why).map(s -> [s.node, s.rule, s.state])",
    ] {
        assert_eq!(
            run(&mut runtime, query),
            run(&mut unfixed, query),
            "{query}"
        );
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-fixed-runtime-clock-{label}-{}.nuc",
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

fn first_error_line(output: &Output) -> &str {
    text(&output.stderr).lines().next().unwrap_or_default()
}

#[test]
fn file_runs_read_the_fixed_time_in_every_output_mode() {
    let file = SourceFile::new("modes");
    let source = "x = 1\nt = Date.now() + x\n[Date().toISOString(), t, Date.UTC(2020, 0, 1)]";
    let plain = format!("{NOON_ISO},1796299200001,1796299200000\n");
    let json = format!("[\"{NOON_ISO}\",1796299200001.0,1796299200000.0]\n");
    let graph =
        "\nlogic graph (2 nodes)\n  x [variable]\n    updates  t\n  t [variable]\n    reads    x\n";
    for (options, stdout) in [
        (&["--now", "1796299200000"][..], plain.clone()),
        (&["--now=1796299200000"][..], plain.clone()),
        (&["--now", "2026-12-03T12:00:00Z"][..], plain.clone()),
        (&["--now=2026-12-03T07:00:00-05:00"][..], plain.clone()),
        (
            &["--now", "Thu, 03 Dec 2026 12:00:00 GMT"][..],
            plain.clone(),
        ),
        (&["--now", "03 Dec 2026 12:00:00 GMT"][..], plain.clone()),
        (&["--now", "1796299200000", "--json"][..], json.clone()),
        (
            &["--graph", "--now", "1796299200000"][..],
            format!("{plain}{graph}"),
        ),
        (
            &["--now", "1796299200000", "--max-steps", "3"][..],
            plain.clone(),
        ),
        (
            &[
                "--json",
                "--graph",
                "--max-steps=3",
                "--now=2026-12-03T12:00:00Z",
            ][..],
            format!("{json}{graph}"),
        ),
    ] {
        for newline in ["\n", "\r\n"] {
            let output = file.run(&source.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(text(&output.stdout), stdout, "{options:?}");
            assert!(output.stderr.is_empty(), "{options:?} {output:?}");
        }
    }
    let output = file.run(source, &["--now", "1796299200000", "--max-steps", "2"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        text(&output.stderr),
        "TypeError: Step limit exceeded (line 3, column 1)\n"
    );
}

#[test]
fn negative_epoch_and_date_only_times_fix_their_exact_millisecond() {
    let file = SourceFile::new("forms");
    let source = "[Date().toISOString(), Date.now()]";
    for (options, stdout) in [
        (&["--now", "-1000"][..], "1969-12-31T23:59:59.000Z,-1000\n"),
        (&["--now=-1000"][..], "1969-12-31T23:59:59.000Z,-1000\n"),
        (&["--now", "0"][..], "1970-01-01T00:00:00.000Z,0\n"),
        (&["--now", "+5"][..], "1970-01-01T00:00:00.005Z,5\n"),
        (&["--now=-0"][..], "1970-01-01T00:00:00.000Z,0\n"),
        (&["--now", "2026"][..], "1970-01-01T00:00:02.026Z,2026\n"),
        (
            &["--now", "20261203"][..],
            "1970-01-01T05:37:41.203Z,20261203\n",
        ),
        (
            &["--now", "2026-12-03"][..],
            "2026-12-03T00:00:00.000Z,1796256000000\n",
        ),
        (
            &["--now", "2026-12-03T12:00:00.1239Z"][..],
            "2026-12-03T12:00:00.123Z,1796299200123\n",
        ),
        (
            &["--now", "-11644473600000"][..],
            "1601-01-01T00:00:00.000Z,-11644473600000\n",
        ),
        (
            &["--now", "910692730085477"][..],
            "+30828-09-14T02:48:05.477Z,910692730085477\n",
        ),
    ] {
        let output = file.run(source, options);
        assert!(output.status.success(), "{options:?} {output:?}");
        assert_eq!(text(&output.stdout), stdout, "{options:?}");
        assert!(output.stderr.is_empty(), "{options:?} {output:?}");
    }
}

fn assert_rejected(file: &SourceFile, options: &[&str], value: &str, reason: &str) {
    let output = file.run("Date.now()", options);
    assert_eq!(output.status.code(), Some(2), "{options:?} {output:?}");
    assert!(output.stdout.is_empty(), "{options:?} {output:?}");
    assert_eq!(
        first_error_line(&output),
        format!("error: invalid value '{value}' for '--now <TIME>': {reason}"),
        "{options:?}"
    );
}

#[test]
fn invalid_and_missing_times_fail_with_clap_usage_errors() {
    let file = SourceFile::new("invalid");
    let expected = "expected milliseconds since the Unix epoch or a date";
    let range = "time is out of range";
    for (value, reason) in [
        ("soon", expected),
        ("1.5", expected),
        ("-1.5", expected),
        ("1e3", expected),
        ("", expected),
        ("+", expected),
        ("-", expected),
        ("+-5", expected),
        (" 1000", expected),
        ("1000 ", expected),
        ("2026-13-01", expected),
        ("99999999999999999999.5", expected),
        ("-99999999999999999999.5", expected),
        ("99999999999999999999x", expected),
        ("9223372036854775808x", expected),
        ("99999999999999999999 ", expected),
        (" 99999999999999999999", expected),
        ("9223372036854775808", range),
        ("-9223372036854775809", range),
        ("+9223372036854775808", range),
        ("99999999999999999999", range),
    ] {
        assert_rejected(&file, &["--now", value], value, reason);
        assert_rejected(&file, &[&format!("--now={value}")], value, reason);
    }
    for value in ["--5", "-9223372036854775808x"] {
        assert_rejected(&file, &[&format!("--now={value}")], value, expected);
    }
    let missing = "error: a value is required for '--now <TIME>' but none was supplied";
    let output = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .arg("--now")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(first_error_line(&output), missing);
    let output = file.run("Date.now()", &["--now", "--json"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert_eq!(first_error_line(&output), missing);
}

#[test]
fn times_beyond_the_platform_clock_fail_and_times_within_it_run() {
    let file = SourceFile::new("range");
    let source = "[Date().toISOString(), Date.now()]";
    for (millis, stdout) in [
        (
            -11_644_473_600_000_i64,
            "1601-01-01T00:00:00.000Z,-11644473600000\n",
        ),
        (
            910_692_730_085_477,
            "+30828-09-14T02:48:05.477Z,910692730085477\n",
        ),
        (
            -11_644_473_600_001,
            "1600-12-31T23:59:59.999Z,-11644473600001\n",
        ),
        (
            910_692_730_085_478,
            "+30828-09-14T02:48:05.478Z,910692730085478\n",
        ),
        (i64::MAX, "1970-01-01T00:00:00.000Z,9223372036854776000\n"),
        (i64::MIN, "1970-01-01T00:00:00.000Z,-9223372036854776000\n"),
    ] {
        let value = millis.to_string();
        let output = file.run(source, &["--now", &value]);
        if checked_at_millis(millis).is_some() {
            assert!(output.status.success(), "{value} {output:?}");
            assert_eq!(text(&output.stdout), stdout, "{value}");
        } else {
            assert_eq!(output.status.code(), Some(2), "{value} {output:?}");
            assert_eq!(
                first_error_line(&output),
                format!("error: invalid value '{value}' for '--now <TIME>': time is out of range")
            );
        }
    }
}

#[test]
fn every_repl_submission_reads_the_fixed_time_and_clear_keeps_it() {
    let session = "x = 1\nt = Date.now() + x\nDate().toISOString()\n.clear\nDate.now()\nDate.UTC(1, 2)\n.exit\n";
    for plain in [false, true] {
        for json in [false, true] {
            for newline in ["\n", "\r\n"] {
                let mut options = vec!["--now", "2026-12-03T12:00:00Z"];
                if plain {
                    options.push("--plain");
                }
                if json {
                    options.push("--json");
                }
                let output = repl(&session.replace('\n', newline), &options);
                assert!(output.status.success(), "{options:?} {output:?}");
                let results = if json {
                    format!(
                        "1.0\n1796299200001.0\n\"{NOON_ISO}\"\nState cleared.\n1796299200000.0\n1796299200000.0\n"
                    )
                } else {
                    format!(
                        "1\n1796299200001\n{NOON_ISO}\nState cleared.\n1796299200000\n1796299200000\n"
                    )
                };
                assert_eq!(
                    text(&output.stdout),
                    format!("{BANNER}{results}"),
                    "{options:?} {newline:?}"
                );
                assert!(output.stderr.is_empty(), "{options:?} {output:?}");
            }
        }
    }
}

#[test]
fn help_lists_now_without_a_trailing_period() {
    let help = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success(), "{help:?}");
    let help = text(&help.stdout);
    let line = help
        .lines()
        .find(|line| line.trim_start().starts_with("--now <TIME>"))
        .unwrap_or_else(|| panic!("{help}"));
    assert!(
        line.ends_with("Fix the current time, in milliseconds since the Unix epoch or as a date"),
        "{help}"
    );
    assert!(help.lines().all(|line| !line.ends_with('.')), "{help}");
}

#[test]
fn runs_without_now_read_the_system_clock_and_clock_free_programs_never_change() {
    let file = SourceFile::new("unfixed");
    let before = system_millis();
    let output = file.run("Date.now()", &[]);
    let after = system_millis();
    assert!(output.status.success(), "{output:?}");
    let printed: i64 = text(&output.stdout).trim().parse().unwrap();
    assert!(
        before <= printed && printed <= after,
        "{before} {printed} {after}"
    );
    let source = "x = 1\ny = x + 1\n[y, Date(0).toISOString(), Date(\"2026-12-03\").getTime()]";
    for options in [&[][..], &["--json"][..], &["--graph"][..]] {
        let unfixed = file.run(source, options);
        assert!(unfixed.status.success(), "{options:?} {unfixed:?}");
        for now in ["--now=0", "--now=1796299200000", "--now=-1000"] {
            let mut fixed_options = options.to_vec();
            fixed_options.push(now);
            let output = file.run(source, &fixed_options);
            assert_eq!(output.status, unfixed.status, "{fixed_options:?}");
            assert_eq!(output.stdout, unfixed.stdout, "{fixed_options:?}");
            assert_eq!(output.stderr, unfixed.stderr, "{fixed_options:?}");
        }
    }
    let output = repl("[1, 2].map(v -> v)\nDate(0)\n.exit\n", &["--plain"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        text(&output.stdout),
        format!("{BANNER}1,2\nThu Jan 01 1970 00:00:00 GMT+0000\n")
    );
}

use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::{BinaryOp, Expr, FunctionBody, Stmt, parse, parse_expression};
use nucleoid::{ErrorKind, Runtime, Value};

fn equivalent(compact: &str, explicit: &str) {
    let compact_ast = parse(compact).unwrap();
    let explicit_ast = parse(explicit).unwrap();
    assert_eq!(compact_ast, explicit_ast, "{compact}");
    assert_eq!(
        generate_all(&compact_ast),
        generate_all(&explicit_ast),
        "{compact}"
    );
}

fn run(source: &str, assertions: usize) {
    let mut runtime = Runtime::new();
    assert_eq!(runtime.run(source).unwrap(), Value::Number(1.0), "{source}");
    assert_eq!(runtime.assertions_run(), assertions, "{source}");
    let failures = runtime.take_assertions();
    assert!(failures.is_empty(), "{source}\n{failures:?}");
}

#[test]
fn number_led_fields_lower_to_existing_ordered_entries_and_colon_rendering() {
    for (compact, explicit) in [
        (
            r#"record = {width 3 "height" 4 1 5 "1" 6}"#,
            r#"record = {width: 3 "height": 4 1: 5 "1": 6}"#,
        ),
        (
            r#"record = {1.25 2, 1e2 3, width 4, label: "fixed", nested: {x 1}, rows: [{x 2}], width: 5,}"#,
            r#"record = {1.25: 2, 1e2: 3, width: 4, label: "fixed", nested: {x: 1}, rows: [{x: 2}], width: 5,}"#,
        ),
        (
            "def pack(delta) => ({first 1 + delta, nested: {second 2 + delta}})",
            "def pack(delta) => ({first: 1 + delta, nested: {second: 2 + delta}})",
        ),
        (
            "record = {amount 1;, width 2;}",
            "record = {amount: 1;, width: 2;}",
        ),
        (
            "record = {amount 1; width 2}",
            "record = {amount: 1; width: 2}",
        ),
        (
            "record = {amount 1\nwidth 2}",
            "record = {amount: 1\nwidth: 2}",
        ),
    ] {
        equivalent(compact, explicit);
    }
    let expression = parse_expression(r#"{1 2 "1" 3}"#).unwrap();
    assert_eq!(
        expression,
        Expr::ObjectLiteral(vec![
            ("1".to_string(), Expr::Number(2.0)),
            ("1".to_string(), Expr::Number(3.0)),
        ])
    );
    assert_eq!(expression.to_string(), r#"{"1":2,"1":3}"#);
    run(
        r#"record = {width 3 "height" 4 1 5 "1" 6}
assert(record.width * record.height, 12)
assert(record["1"], 6)
1"#,
        2,
    );
}

#[test]
fn number_led_values_keep_complete_expressions_and_nonnumeric_results() {
    let compact = r#"seed = 2
record = {bias 1 + seed, text 2 + "x", flag 1 < 2, rows 1 && [2, 3], child 1 ? {x: 2} : {}}
assert(record.bias, 3)
assert(record.text, "2x")
assert(record.flag, true)
assert(record.rows, [2, 3])
assert(record.child.x, 2)
seed = 7
assert(record.bias, 8)
1"#;
    let explicit = compact
        .replace("bias 1", "bias: 1")
        .replace("text 2", "text: 2")
        .replace("flag 1", "flag: 1")
        .replace("rows 1", "rows: 1")
        .replace("child 1", "child: 1");
    equivalent(compact, &explicit);
    run(compact, 6);
    run(&explicit, 6);

    let compact = r#"record is {text 2 + "x", flag 1 < 2}
assert(record.text, "2x")
assert(record.flag, true)
1"#;
    let explicit = compact
        .replace("text 2", "text: 2")
        .replace("flag 1", "flag: 1");
    equivalent(compact, &explicit);
    run(compact, 2);
    run(&explicit, 2);
}

#[test]
fn number_led_fallback_survives_every_retry_and_template_mode() {
    for tail in [
        "assert((record.n is 1), true)",
        "xs = [x + record.n for x of [1, 2]]\nassert(xs, [2, 3])",
        "xs = [{n: 2}].map(.n)\nassert(xs, [2])",
        "class Gauge:\n    def init(self):\n        self.level = 1\n    def number(self):\n        return self.level\ngauge = Gauge()\nassert(gauge.number(), 1)",
        "xs = [1, 2].map(* 2)\nassert(xs, [2, 4])",
        "xs = 1..<4\nassert(xs, [1, 2, 3])",
        "xs = [1\n2]\nassert(xs, [1, 2])",
        "xs = [1\n2]\nys = 1..=3\nassert(xs.length + ys.length, 5)",
        "message = `${{result 2}.result}`\nassert(message, \"2\")",
        "message = `${[1\n2].length + {result 1}.result}`\nassert(message, \"3\")",
    ] {
        let compact = format!("record = {{n 1}}\n{tail}\n1");
        let explicit = compact
            .replace("{n 1}", "{n: 1}")
            .replace("{result 2}", "{result: 2}")
            .replace("{result 1}", "{result: 1}");
        equivalent(&compact, &explicit);
        run(&compact, 1);
        run(&explicit, 1);
    }
    run(
        "message = `${{result 2}.result}`\nassert(message, \"2\")\n1",
        1,
    );
    let compact = "rows = [1\n2]\nwhile (1 is 2):\n    pass\nrecord = {n 1}\nassert(record.n + rows.length, 3)\n1";
    let explicit = compact.replace("{n 1}", "{n: 1}");
    equivalent(compact, &explicit);
    run(compact, 1);
    run(&explicit, 1);
}

#[test]
fn all_original_complete_retries_win_before_number_led_field_boundaries() {
    for tail in [
        "assert((record.result is false), true)",
        "xs = [x for x of [1, 2]]\nassert(xs, [1, 2])",
        "xs = [{n: 2}].map(.n)\nassert(xs, [2])",
        "class Gauge:\n    def init(self):\n        self.level = 1\ngauge = Gauge()\nassert(gauge.level, 1)",
        "xs = [1, 2].map(* 2)\nassert(xs, [2, 4])",
        "xs = [1\n2]\nassert(xs, [1, 2])",
        "xs = 1..<3\nassert(xs, [1, 2])",
        "xs = [1\n2]\nys = 1..=3\nassert(xs.length + ys.length, 5)",
        "message = `${{result: 1 is 2}.result}`\nassert(message, \"false\")",
    ] {
        let source =
            format!("record = {{result: 1 is 2}}\nassert(record.result, false)\n{tail}\n1");
        assert_eq!(
            parse(&source).unwrap().first(),
            parse("record = {result: 1 == 2}").unwrap().first(),
            "{source}"
        );
        run(&source, 2);
    }
    assert_eq!(
        parse_expression("{result: 1 is 2}").unwrap(),
        Expr::ObjectLiteral(vec![(
            "result".to_string(),
            Expr::Binary {
                operator: BinaryOp::Equal,
                left: Box::new(Expr::Number(1.0)),
                right: Box::new(Expr::Number(2.0)),
            },
        )])
    );
    run("message = `${1 ignored 2}`\nassert(message, \"1\")\n1", 1);
}

#[test]
fn runtime_failing_accepted_parses_keep_their_original_object_ast() {
    let source = "record = {result: missing is 2}";
    assert_eq!(
        parse(source).unwrap(),
        vec![Stmt::Assign {
            target: Expr::Identifier("record".to_string()),
            value: Expr::ObjectLiteral(vec![(
                "result".to_string(),
                Expr::Binary {
                    operator: BinaryOp::Equal,
                    left: Box::new(Expr::Identifier("missing".to_string())),
                    right: Box::new(Expr::Number(2.0)),
                },
            )]),
        }]
    );
    Runtime::check(source).unwrap();
    let error = Runtime::new().run(source).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");

    let source = "record = {result: 1 is 2}\nxs = [1\n(2)]";
    Runtime::check(source).unwrap();
    let error = Runtime::new().run(source).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Type);
    assert_eq!(error.message(), "1 is not a function");
}

#[test]
fn nonnumber_starts_key_separators_and_block_disambiguation_stay_unchanged() {
    for value in [
        "other", "true", "false", "null", "\"text\"", "-1", "+1", "(1)", "[1]", "{x: 1}",
    ] {
        let source = format!("record = {{amount {value}}}");
        let error = Runtime::check(&source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Syntax, "{source}");
        assert!(
            error.message().starts_with("Expected ':' but found "),
            "{source}"
        );
    }
    for (source, message) in [
        ("record = {amount\n1}", "Expected ':' but found end of line"),
        ("record = {amount;1}", "Expected ':' but found ';'"),
        (
            "record = {amount\n: 1}",
            "Expected ':' but found end of line",
        ),
        ("record = {\"amount\"}", "Expected ':' but found '}'"),
        ("record = {1}", "Expected ':' but found '}'"),
    ] {
        let error = Runtime::check(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Syntax, "{source}");
        assert_eq!(error.message(), message, "{source}");
    }
    for key in ["true", "this", "self", "$Gauge", "[amount]", "`amount`"] {
        let source = format!("record = {{{key} 1}}");
        let error = Runtime::check(&source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Syntax, "{source}");
        assert!(
            error.message().starts_with("Expected a key but found "),
            "{source}"
        );
    }
    assert_eq!(
        parse("{amount 1}").unwrap(),
        vec![Stmt::Block(vec![
            Stmt::Expression(Expr::Identifier("amount".to_string())),
            Stmt::Expression(Expr::Number(1.0)),
        ])]
    );
    let Expr::Function(arrow) = parse_expression("amount => {amount 1}").unwrap() else {
        panic!("expected an arrow");
    };
    assert!(matches!(arrow.body, FunctionBody::Block(_)));
    equivalent("return {amount 1}", "return {amount: 1}");
    equivalent("accept({amount 1})", "accept({amount: 1})");
}

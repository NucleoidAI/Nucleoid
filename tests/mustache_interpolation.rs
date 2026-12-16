mod common;

use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, TemplatePart, parse, parse_expression};
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;

const SPEC_TITLES: [&str; 8] = [
    "Nucleoid interpolates mustache braces in quoted strings",
    "Nucleoid keeps double braces that hold no single expression as text",
    "Nucleoid reads single braces as text beside mustache interpolations",
    "Nucleoid reads escapes and dollar templates beside mustache interpolations",
    "Nucleoid renders mustache interpolations of quoted strings as f-strings in class-level rules",
    "Nucleoid rolls back a statement whose mustache interpolation fails",
    "Nucleoid keeps double-braced quoted text in literal-only positions",
    "Nucleoid keeps a mustache group as text where it cannot be read and reads the others",
];
const REFERENCE_TITLE: &str = "Nucleoid interpolates double braces in quoted strings";
const README_TITLE: &str = "Quoted strings interpolate mustache braces";
const EXAMPLES_TITLE: &str = "Mustache interpolations keep a parcel label live";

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

fn own_titles(document: &str) -> Vec<&'static str> {
    match document {
        "spec" => SPEC_TITLES.to_vec(),
        "reference" => vec![REFERENCE_TITLE],
        "readme" => vec![README_TITLE],
        _ => vec![EXAMPLES_TITLE],
    }
}

fn tokens(source: &str) -> Vec<Token> {
    tokenize(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .into_iter()
        .map(|spanned| spanned.token)
        .filter(|token| *token != Token::Eof)
        .collect()
}

fn reads_interpolations(source: &str) -> bool {
    let tree = parse(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    format!("{tree:?}").contains("Interpolated(")
}

fn outcome(source: &str) -> String {
    let mut runtime = Runtime::new();
    match runtime.run(source) {
        Ok(value) => {
            assert!(runtime.take_assertions().is_empty(), "{source}");
            runtime.serialize_json(&value).unwrap()
        }
        Err(error) => error.to_string(),
    }
}

fn text(source: &str) -> String {
    let mut runtime = Runtime::new();
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    assert!(runtime.take_assertions().is_empty(), "{source}");
    value.to_string()
}

fn rendered(source: &str) -> String {
    parse_expression(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .to_string()
}

fn f_spelling(mustache: &str) -> String {
    let mut spelled = String::new();
    let mut characters = mustache.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '{' | '}' if characters.next_if_eq(&character).is_some() => spelled.push(character),
            '{' | '}' => {
                spelled.push(character);
                spelled.push(character);
            }
            other => spelled.push(other),
        }
    }
    spelled
}

#[test]
fn the_new_cases_interpolate_and_run_every_assertion() {
    let mut own = 0;
    for (document, cases) in documents() {
        let titles = own_titles(document);
        for case in cases
            .iter()
            .filter(|case| titles.contains(&case.title.as_str()))
        {
            own += 1;
            assert!(reads_interpolations(&case.source), "{}", case.title);
            let assertions =
                common::assertions::protected_assertions(&parse(&case.source).unwrap()).len();
            assert!(assertions > 0, "{}", case.title);
            common::check_with_assertions(case, assertions)
                .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
        }
    }
    assert_eq!(own, SPEC_TITLES.len() + 3);
}

#[test]
fn the_new_cases_stand_after_nuc_178_and_before_nuc_157() {
    for (document, cases) in documents() {
        let (previous, following) = match document {
            "spec" => (
                "Nucleoid raises TypeError for circular structures in JSON interpolations",
                "Nucleoid pads strings with Python's and Ruby's rjust and ljust",
            ),
            "reference" => (
                "Nucleoid interpolates lists and objects as JSON",
                "Nucleoid pads strings with rjust, ljust, PadLeft and PadRight",
            ),
            "readme" => (
                "JSON interpolations show a board's grid in its summary",
                "Padding aliases keep a help desk's ticket board aligned",
            ),
            _ => (
                "JSON interpolations keep a stock report live",
                "Padding aliases keep every order's receipt line aligned",
            ),
        };
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{document}: {title}"))
        };
        let positions: Vec<usize> = own_titles(document)
            .iter()
            .map(|title| position(title))
            .collect();
        assert!(
            positions.windows(2).all(|pair| pair[1] == pair[0] + 1),
            "{document}"
        );
        assert_eq!(position(previous) + 1, positions[0], "{document}");
        assert_eq!(
            positions[positions.len() - 1] + 1,
            position(following),
            "{document}"
        );
    }
}

#[test]
fn the_reference_documents_state_mustache_interpolation() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Mustache string interpolation (NUC 187)\n")
        .expect("the language reference documents mustache interpolation");
    let (_, example) = section.split_once("```\n").unwrap();
    let (example, _) = example.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    for line in example.lines() {
        assert!(case.source.contains(line), "{line}");
    }
    for line in [
        "[Mustache string interpolation](#mustache-string-interpolation-nuc-187)",
        "\"text {{expression}}\"                  mustache interpolation; other braces stay text (NUC 187)",
        "f\"text {expression}\"                   f-string; {{ and }} are braces and $ is text (NUC 177)",
        "Full detail: [NUC 187](nuc-0187.md).",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Mustache string interpolation\n")
        .expect("the specification states mustache interpolation");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/mustache_interpolation.rs`"));
    assert!(contract.contains("[NUC 187](docs/nuc-0187.md)"));
    assert!(
        specification.contains("[Mustache string interpolation](#mustache-string-interpolation)")
    );
    assert!(include_str!("../FEATURES.md").contains("[NUC 187](docs/nuc-0187.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 187](nuc-0187.md)"));
}

#[test]
fn quoted_strings_keep_their_tokens_and_interpolate_where_they_stand() {
    for (source, string) in [
        ("'a{{b}}c'", "a{{b}}c"),
        ("\"{{b}}\"", "{{b}}"),
        ("'{{ {k: 1}.k }}'", "{{ {k: 1}.k }}"),
        ("'{\"x\":{{b}}}'", "{\"x\":{{b}}}"),
        ("'{a} {{b}}'", "{a} {{b}}"),
        ("'\\{a\\} {{b}}'", "{a} {{b}}"),
        ("'{{[v for v in xs]}}'", "{{[v for v in xs]}}"),
        ("'{{\n    b\n}}'", "{{\n    b\n}}"),
    ] {
        assert_eq!(tokens(source), vec![Token::Str(string.into())], "{source}");
        assert!(
            matches!(parse_expression(source).unwrap(), Expr::Interpolated(_)),
            "{source}"
        );
    }
    let spanned = tokenize("x = '{{y}}' + \"{{y}}\"").unwrap();
    assert_eq!(spanned[2].position, Position::new(1, 5));
    assert_eq!(spanned[4].position, Position::new(1, 15));
}

#[test]
fn double_braces_without_one_expression_keep_the_string_token_and_its_text() {
    let setup = "a = 1\nb = 2\nc = true\nx = 3\nxs = [1]\n";
    for (source, string) in [
        ("'{{\"x\":1}}'", "{{\"x\":1}}"),
        ("'{{\"a\":{\"b\":1}}}'", "{{\"a\":{\"b\":1}}}"),
        ("'{{}}'", "{{}}"),
        ("'{{ }}'", "{{ }}"),
        ("'a {{ b'", "a {{ b"),
        ("'a }} b'", "a }} b"),
        ("'{{a b}}'", "{{a b}}"),
        ("'{{a; b}}'", "{{a; b}}"),
        ("'{{x:.2f}}'", "{{x:.2f}}"),
        ("'{{x!r}}'", "{{x!r}}"),
        ("'{{x=}}'", "{{x=}}"),
        ("'{{x = 1}}'", "{{x = 1}}"),
        ("'{{a if c else b}}'", "{{a if c else b}}"),
        ("'{{a is 1}}'", "{{a is 1}}"),
        ("'{{lambda: 1}}'", "{{lambda: 1}}"),
        ("'{{all v in xs: v > 0}}'", "{{all v in xs: v > 0}}"),
        ("'{{sum of xs}}'", "{{sum of xs}}"),
        ("'{{a in xs}}'", "{{a in xs}}"),
        ("'{{a +}}'", "{{a +}}"),
        ("'{{a'", "{{a"),
        ("'{{a}'", "{{a}"),
        ("'{{a} }'", "{{a} }"),
        ("'{{a # b}}'", "{{a # b}}"),
        ("'{a}'", "{a}"),
        ("'{{{{a b}}}}'", "{{{{a b}}}}"),
        ("'\\{\\{a\\}\\}'", "{{a}}"),
        ("'\\{{a}}'", "{{a}}"),
        ("'{{a\\}}'", "{{a}}"),
        ("'x\\ty {{}}'", "x\ty {{}}"),
    ] {
        assert_eq!(tokens(source), vec![Token::Str(string.into())], "{source}");
        assert_eq!(
            parse_expression(source).unwrap(),
            Expr::String(string.into()),
            "{source}"
        );
        assert_eq!(text(&format!("{setup}{source}")), string, "{source}");
    }
}

#[test]
fn mustache_interpolations_build_the_f_string_tree_and_rendering() {
    let tree = parse_expression("f'a{b}c'").unwrap();
    assert_eq!(
        tree,
        Expr::Interpolated(vec![
            TemplatePart::Literal("a".into()),
            TemplatePart::Expression(Expr::Identifier("b".into())),
            TemplatePart::Literal("c".into()),
        ])
    );
    for source in ["'a{{b}}c'", "\"a{{b}}c\"", "'a{{ b }}c'", "'a${b}c'"] {
        assert_eq!(parse_expression(source).unwrap(), tree, "{source}");
    }
    for (source, expected) in [
        ("'Hi {{name}}'", "f\"Hi {name}\""),
        ("\"{{a + b}} in total\"", "f\"{a+b} in total\""),
        ("'{a} {{b}}'", "f\"{{a}} {b}\""),
        ("'{{b}}}'", "f\"{b}}}\""),
        ("'{{ {k: 1}.k }}'", "f\"{ {\"k\":1}.k}\""),
        ("'$a and {{b}}'", "f\"{a} and {b}\""),
    ] {
        assert_eq!(rendered(source), expected, "{source}");
    }
}

#[test]
fn text_between_interpolations_reads_as_quoted_text() {
    for (source, expected) in [
        ("'{a} {{a}}'", "{a} 1"),
        ("'${a} {a} {{a}}'", "1 {a} 1"),
        ("'$a }} {{ {{a}}'", "1 }} {{ 1"),
        ("'{{a}}}'", "1}"),
        ("'{{a}}}}'", "1}}"),
        ("'{{{a}}}'", "{\"a\":1}"),
        ("'{{a}} {{'", "1 {{"),
        ("'}}{{a}}'", "}}1"),
        ("'{{a}} {{b c}}'", "1 {{b c}}"),
        ("'{\"x\":{{a}}}'", "{\"x\":1}"),
        ("'\\{\\{a\\}\\} {{a}}'", "{{a}} 1"),
        ("'x\\t{{a}}\\n'", "x\t1\n"),
        ("'{{a}}\\$'", "1$"),
        ("\"{{'}}'}}{{a}}\"", "}}1"),
        ("'{{a # }}\n}}'", "1"),
    ] {
        assert_eq!(text(&format!("a = 1\n{source}")), expected, "{source}");
    }
}

#[test]
fn strings_without_mustache_interpolations_read_exactly_as_before() {
    let setup = "name = \"Ada\"\na = 1\n";
    for (source, expected) in [
        (
            "'{\"user\":{\"name\":\"${name}\"}}'",
            "{\"user\":{\"name\":\"Ada\"}}",
        ),
        ("\"${a} {b}\"", "1 {b}"),
        ("'${a} {a}'", "1 {a}"),
        ("'$a }} {'", "1 }} {"),
        ("\"${a} {{b c}}\"", "1 {{b c}}"),
        ("'{{${a}}}'", "{{1}}"),
        ("'{\"a\":{\"b\":1}}'", "{\"a\":{\"b\":1}}"),
        ("'{a}'", "{a}"),
    ] {
        assert_eq!(text(&format!("{setup}{source}")), expected, "{source}");
    }
    assert_eq!(
        tokens("\"${a} {b}\""),
        vec![Token::StringTemplate("${a} {b}".into())]
    );
    assert_eq!(
        parse_expression("\"${a} {b}\"").unwrap(),
        Expr::Interpolated(vec![
            TemplatePart::Expression(Expr::Identifier("a".into())),
            TemplatePart::Literal(" {b}".into()),
        ])
    );
    assert_eq!(rendered("\"${a} {b}\""), "f\"{a} {{b}}\"");
    assert_eq!(text(&[setup, "\"${a} {b} {{a}}\""].concat()), "1 {b} 1");
}

#[test]
fn dollar_templates_come_first_and_escaped_dollars_stay_text() {
    for (source, expected) in [
        ("'${a}'", "1"),
        ("'$a{{a}}'", "11"),
        ("'\\${{a}}'", "$1"),
        ("'\\$a {{a}}'", "$a 1"),
        ("'\\$\\{\\{a\\}\\} {{a}}'", "${{a}} 1"),
        ("'${ {k: a}.k } {{a}}'", "1 1"),
        ("'{{\"$a\"}}'", "1"),
        ("'$5 {{a}}'", "$5 1"),
        ("'${{a}}'", "{\"a\":1}"),
    ] {
        assert_eq!(text(&format!("a = 1\n{source}")), expected, "{source}");
    }
    assert_eq!(
        tokens("'\\$\\{\\{a\\}\\}'"),
        vec![Token::Str("${{a}}".into())]
    );
}

#[test]
fn whole_expressions_read_as_f_string_interpolations_read_them() {
    let setup = "a = 2\nb = 3\nxs = [1, 2, 3]\no = {n: 4}\nname = \"Ada\"\n";
    for expression in [
        "a + b * 2",
        "a > b ? \"big\" : \"small\"",
        "(a if a > b else b)",
        "xs.length",
        "xs.map(v -> v * a)",
        "[v * 2 for v in xs]",
        "o.n",
        "name.upper()",
        "a.value",
        "`t ${a}`",
        "\"q\" + name",
        "(all v in xs: v > 0)",
        "(sum of xs)",
        "-a",
        "!true",
    ] {
        let f_string = outcome(&format!("{setup}f'{{{expression}}}'"));
        assert!(!f_string.contains("Error"), "{expression}: {f_string}");
        assert_eq!(
            outcome(&format!("{setup}'{{{{{expression}}}}}'")),
            f_string,
            "{expression}"
        );
    }
}

#[test]
fn values_render_as_in_f_strings() {
    let setup = "class Box(w):\n    this.w = w\nbox = Box(4)\ndef twice(x) => x * 2\n";
    for value in [
        "[[2, 2], [2, 3]]",
        "{b: 1, a: [true, null]}",
        "box",
        "Box",
        "twice",
        "1.5",
        "true",
        "null",
        "\"text\"",
        "Box.list()",
    ] {
        assert_eq!(
            outcome(&format!("{setup}'{{{{ {value} }}}}'")),
            outcome(&format!("{setup}f'{{ {value} }}'")),
            "{value}"
        );
    }
    assert_eq!(
        text(&[setup, "'{{[[2, 2], [2, 3]]}}'"].concat()),
        "[[2,2],[2,3]]"
    );
    assert_eq!(
        text(&[setup, "'{{box}}'"].concat()),
        "{\"id\":\"box\",\"w\":4}"
    );
    assert_eq!(text(&format!("{setup}`${{[[2, 2], [2, 3]]}}`")), "2,2,2,3");
}

#[test]
fn mustache_interpolations_stay_live_as_f_strings_do() {
    let program = |prefix: &str, open: &str, close: &str| {
        format!(
            "class Order(id, qty):\n    this.id = id\n    this.qty = qty\nunit = \"pcs\"\n$Order.label = {prefix}'#{open}$Order.id{close}: {open}$Order.qty{close} {open}unit{close}'\norder = Order(7, 2)\nbase = 10\nfrozen = {prefix}'{open}base.value{close} then {open}base{close}'\n"
        )
    };
    let mut plain = Runtime::new();
    let mut prefixed = Runtime::new();
    plain.run(&program("", "{{", "}}")).unwrap();
    prefixed.run(&program("f", "{", "}")).unwrap();
    for source in [
        "order.label",
        "frozen",
        "order.qty = 5\nunit = \"boxes\"\nbase = 20\n[order.label, frozen]",
        "(why order.label)[0].rule",
        "(why frozen).map(step -> step.node)",
        "(affects unit).map(step -> step.node)",
        "(affects base).map(step -> step.node)",
    ] {
        let expected = prefixed.run(source).unwrap();
        let expected = prefixed.serialize_json(&expected).unwrap();
        let found = plain.run(source).unwrap();
        assert_eq!(plain.serialize_json(&found).unwrap(), expected, "{source}");
    }
    assert_eq!(plain.run("order.label").unwrap().to_string(), "#7: 5 boxes");
    assert_eq!(plain.run("frozen").unwrap().to_string(), "10 then 20");
    assert_eq!(
        plain.run("(why order.label)[0].rule").unwrap().to_string(),
        "$Order.label = f\"#{$Order.id}: {$Order.qty} {unit}\""
    );
}

#[test]
fn failing_mustache_interpolations_raise_at_run_time_and_roll_back() {
    let error = Runtime::new()
        .run("x = 1\ny = 'v {{missing}}'")
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    assert_eq!(error.position(), Some(Position::new(2, 1)));
    for literal in ["'{{a}}'", "f'{a}'"] {
        let error = Runtime::new()
            .run(&format!(
                "class Node(name):\n    this.name = name\na = Node(\"a\")\na.me = a\n{literal}"
            ))
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{literal}");
        assert_eq!(
            error.message(),
            "Converting circular structure to JSON",
            "{literal}"
        );
    }
    let program = |prefix: &str, open: &str, close: &str| {
        format!(
            "total = 1\nlabel = {prefix}'total {open}total{close}'\ntry:\n    total = 2\n    broken = {prefix}'v {open}missing{close}'\ncatch error:\n    assert(error, ReferenceError(\"missing is not defined\"))\n[total, label]"
        )
    };
    assert_eq!(outcome(&program("", "{{", "}}")), "[1.0,\"total 1\"]");
    assert_eq!(
        outcome(&program("", "{{", "}}")),
        outcome(&program("f", "{", "}"))
    );
}

#[test]
fn literal_only_positions_keep_double_braced_text() {
    for (source, expected) in [
        ("def g(x = \"{{a}}\") => x\ng()", "\"{{a}}\""),
        ("def g(x = '{a} {{b}}') => x\ng()", "\"{a} {{b}}\""),
        ("enum E:\n    A = \"{{b}}\"\nE.A", "\"{{b}}\""),
        (
            "o = {\"{{c}}\": 1, '{d} {{e}}': 2}\n[o[\"\\{\\{c\\}\\}\"], o['\\{d\\} \\{\\{e\\}\\}']]",
            "[1.0,2.0]",
        ),
        ("o = {a: 1 \"{{b}}\": 2}\no[\"\\{\\{b\\}\\}\"]", "2.0"),
    ] {
        assert_eq!(outcome(source), expected, "{source}");
    }
}

#[test]
fn f_strings_template_literals_and_their_errors_keep_their_behavior() {
    let syntax = |source: &str| {
        let error = parse(source).expect_err("the program does not parse");
        assert_eq!(error.kind(), ErrorKind::Syntax, "{source}");
        (error.message(), error.position())
    };
    assert_eq!(
        syntax("x = f\"{a b}\""),
        (
            "Unexpected identifier 'b' in f-string expression".to_string(),
            Some(Position::new(1, 10))
        )
    );
    assert_eq!(
        syntax("x = f\"a}b\""),
        (
            "Single '}' is not allowed in an f-string".to_string(),
            Some(Position::new(1, 8))
        )
    );
    assert_eq!(
        syntax("x = \"${a b}\""),
        (
            "Unexpected identifier 'b' in template expression".to_string(),
            Some(Position::new(1, 10))
        )
    );
    assert_eq!(
        syntax("x = \"${a\""),
        (
            "Unterminated template expression".to_string(),
            Some(Position::new(1, 6))
        )
    );
    assert_eq!(text("a = 1\n`{{a}} ${a}`"), "{{a}} 1");
    assert_eq!(text("a = 1\nf'{{a}} {a}'"), "{a} 1");
    for source in [
        "x = '{{a b}}'",
        "x = 'a}}b'",
        "x = '{{a'",
        "x = '{{}}'",
        "x = '{{a:.2f}}'",
        "x = \"{{ }}\"",
        "x = '{{\"k\": {\"j\": [1, {}]}}}'",
        "x = '{a b}'",
        "x = 'a}b'",
    ] {
        assert!(parse(source).is_ok(), "{source}");
    }
}

#[test]
fn a_reading_that_only_another_pass_supplies_stays_text() {
    let setup = "class Order(id):\n    this.id = id\n";
    for (label, expected) in [
        ("f'#{.id}'", "#7"),
        ("'#{{.id}}'", "#{{.id}}"),
        ("'#{{.id}} {{$Order.id}}'", "#{{.id}} 7"),
    ] {
        assert_eq!(
            text(&format!(
                "{setup}$Order.label = {label}\norder = Order(7)\norder.label"
            )),
            expected,
            "{label}"
        );
    }
}

#[test]
fn the_migrated_texts_read_as_they_did() {
    for (source, string) in [
        ("\"\\{literal\\} 2\"", "{literal} 2"),
        ("\"\\{literal\\} 5\"", "{literal} 5"),
        ("\"\\$\\{x\\}\"", "${x}"),
        ("\"\\$\\{eur\\}\"", "${eur}"),
        ("\"\\{name\\}/\\{name\\}\"", "{name}/{name}"),
        ("\"\\{name\\}\"", "{name}"),
        ("\"\\$\\{a\\} \\$a\"", "${a} $a"),
        ("\"\\$\\{d\\}\"", "${d}"),
    ] {
        assert_eq!(tokens(source), vec![Token::Str(string.into())], "{source}");
        assert_eq!(
            parse_expression(source).unwrap(),
            Expr::String(string.into()),
            "{source}"
        );
    }
}

fn same_json(actual: &serde_json::Value, expected: &serde_json::Value) -> bool {
    match (actual.as_f64(), expected.as_f64()) {
        (Some(actual), Some(expected)) => (actual - expected).abs() < f64::EPSILON,
        _ => actual == expected,
    }
}

#[test]
fn the_synthesized_records_run_their_assertions() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.181.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 13);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-181-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(reads_interpolations(&record.code), "{}", record.id);
        let mut runtime = Runtime::new();
        let value = runtime
            .run(&record.code)
            .unwrap_or_else(|error| panic!("{}: {error}", record.id));
        assert!(runtime.take_assertions().is_empty(), "{}", record.id);
        let assertions =
            common::assertions::protected_assertions(&parse(&record.code).unwrap()).len();
        assert_eq!(runtime.assertions_run(), assertions, "{}", record.id);
        let expected: serde_json::Value =
            serde_json::from_str(record.returns.as_deref().unwrap()).unwrap();
        let actual: serde_json::Value =
            serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap();
        assert!(same_json(&actual, &expected), "{}: {actual}", record.id);
    }
}

fn escaped(text: &str) -> String {
    text.replace('{', "\\{").replace('}', "\\}")
}

#[test]
fn a_group_that_cannot_be_read_where_it_stands_keeps_its_text() {
    let setup = "class Order(id):\n    this.id = id\no = Order(1)\na = 1\nx = 0\n";
    for (program, literal, expected) in [
        (
            "if true:\n    x = LITERAL\nx",
            "'{{(every Order)}}'",
            "\"{{(every Order)}}\"",
        ),
        (
            "if LITERAL == 'z':\n    x = 1\nelse:\n    x = 2\nx",
            "'{{(every Order)}}'",
            "2.0",
        ),
        (
            "if false:\n    x = 1\nelif LITERAL == 'z':\n    x = 2\nelse:\n    x = 3\nx",
            "'{{(every Order)}}'",
            "3.0",
        ),
        (
            "if true:\n    x = LITERAL\nx",
            "'{a} {{(every Order)}}'",
            "\"{a} {{(every Order)}}\"",
        ),
        (
            "def g():\n    if true:\n        return LITERAL\n    return 0\ng()",
            "\"[{{(every Order)}}]\"",
            "\"[{{(every Order)}}]\"",
        ),
    ] {
        let source = format!("{setup}{}", program.replace("LITERAL", literal));
        let plain = format!("{setup}{}", program.replace("LITERAL", &escaped(literal)));
        assert_eq!(tokens(&source), tokens(&plain), "{source}");
        assert!(!reads_interpolations(&source), "{source}");
        assert_eq!(parse(&source).unwrap(), parse(&plain).unwrap(), "{source}");
        assert_eq!(outcome(&source), expected, "{source}");
        let prefixed = source.replace(literal, &format!("f{}", f_spelling(literal)));
        assert_eq!(
            parse(&prefixed).unwrap_err().message(),
            "Use all instead of every inside if",
            "{prefixed}"
        );
    }
    assert_eq!(
        outcome(&[setup, "if true:\n    x = '{{a}} {{(every Order)}}'\nx"].concat()),
        "\"1 {{(every Order)}}\""
    );
    assert_eq!(
        outcome(&[setup, "if true:\n    x = f'{\"{{(every Order)}}\"}'\nx"].concat()),
        "\"{{(every Order)}}\""
    );
    assert_eq!(
        outcome(&[setup, "x = '{{(every Order)}}'\nx"].concat()),
        "\"class Order\""
    );
}

#[test]
fn a_group_that_keeps_its_text_changes_no_other_group() {
    let setup = "class Order(id):\n    this.id = id\no = Order(1)\nxs = [1, 2]\nlabel = 0\n";
    let fallback = "if true:\n    label = '{{(every Order)}}'\n";
    let groups = "doubled = '{{[v * 2 for v in xs]}}'\nshown = \"{{xs.length}} {{(sum of xs)}}\"\n";
    let read = "[label, doubled, shown]";
    assert_eq!(
        outcome(&[setup, fallback, groups, read].concat()),
        "[\"{{(every Order)}}\",\"[2,4]\",\"2 3\"]"
    );
    assert_eq!(
        outcome(&[setup, groups, read].concat()),
        "[0.0,\"[2,4]\",\"2 3\"]"
    );
    assert_eq!(
        outcome(
            &[
                setup,
                "if true:\n    label = '{{(every Order)}} {{[v * 2 for v in xs]}}'\nlabel"
            ]
            .concat()
        ),
        "\"{{(every Order)}} [2,4]\""
    );
    for program in [
        [setup, fallback, groups, read].concat(),
        [setup, groups, fallback, read].concat(),
    ] {
        let tree = format!("{:?}", parse(&program).unwrap());
        assert_eq!(tree.matches("Interpolated(").count(), 2, "{program}");
    }
}

#[test]
fn long_strings_read_each_mustache_in_a_bounded_window() {
    let open = "{{ ".repeat(3_000);
    assert_eq!(tokens(&format!("'{open}'")), vec![Token::Str(open.clone())]);
    assert_eq!(text(&format!("'{open}'")), open);
    let nested = format!("{}1{}", "{{\"a\":".repeat(1_500), "}}".repeat(1_500));
    assert_eq!(text(&format!("'{nested}'")), nested);
    let flat = format!(
        "{{{{{}\"end\":0}}}}",
        (0..300)
            .map(|index| format!("\"k{index}\":[{index},{{{{\"v\":\"x\"}}}}],"))
            .collect::<String>()
    );
    assert_eq!(text(&format!("'{flat}'")), flat);
    let deep = format!(
        "{}{{{{x}}}}{}",
        "{\"a\": ".repeat(1_500),
        " }".repeat(1_500)
    );
    assert_eq!(
        text(&format!("x = 7\n'{deep}'")),
        format!("{}7{}", "{\"a\": ".repeat(1_500), " }".repeat(1_500))
    );
    let wide = "{{x}} ".repeat(2_000);
    assert_eq!(text(&format!("x = 7\n'{wide}'")), "7 ".repeat(2_000));
    let blocks: String = (0..400)
        .map(|index| format!("if (x) {{{{\n  y = [{{{{a: {index}}}}}]\n}}}}\n"))
        .collect();
    assert_eq!(text(&format!("x = 7\n'{blocks}'")), blocks);
    let calls: String = (0..400)
        .map(|index| format!("call({{{{k: {index}}}}})\n"))
        .collect();
    assert_eq!(text(&format!("x = 7\n'{calls}'")), calls);
    let hidden: String = (0..400).map(|_| "\" # {{\n").collect();
    assert_eq!(text(&format!("'{hidden}'")), hidden);
    for (piece, read) in [
        ("{{\u{e9}", "{{\u{e9}"),
        ("{{\\\\", "{{\\"),
        ("{{/*", "{{/*"),
        ("{{pr\u{e9}nom}} {{x}} ", "{{pr\u{e9}nom}} 7 "),
    ] {
        assert_eq!(
            text(&format!("x = 7\n'{}'", piece.repeat(500))),
            read.repeat(500),
            "{piece}"
        );
    }
    let comments = format!("{{{{ {}*/\u{e9}", "/*{{ ".repeat(500));
    assert_eq!(text(&format!("'{comments}'")), comments);
    let far = "x".repeat(1_100);
    let ambiguous = "{{a b}} ({{true / 2}}) ";
    assert_eq!(
        text(&format!("'{}{far}'", ambiguous.repeat(500))),
        format!("{}{{{{a b}}}} (0.5) {far}", ambiguous.repeat(499))
    );
    for classes in [
        format!("{{{{{}", "(/[".repeat(3_000)),
        "{{(/[".repeat(2_500),
    ] {
        assert_eq!(text(&format!("'{classes}'")), classes);
    }
}

#[test]
fn a_mustache_group_is_read_only_within_its_limits() {
    let setup = "x = 1\n";
    for (group, expected) in [
        (format!("{{{{x{}}}}}", " ".repeat(998)), "1".to_string()),
        (
            format!("{{{{x{}}}}}", " ".repeat(999)),
            format!("{{{{x{}}}}}", " ".repeat(999)),
        ),
        (
            format!("{{{{- {}}}}}", vec!["x"; 16].join(" + ")),
            "14".to_string(),
        ),
        (
            format!("{{{{{}}}}}", vec!["x"; 17].join(" + ")),
            format!("{{{{{}}}}}", vec!["x"; 17].join(" + ")),
        ),
        (format!("{{{{{}x}}}}", "- ".repeat(21)), "-1".to_string()),
        (
            format!("{{{{{}x}}}}", "- ".repeat(22)),
            format!("{{{{{}x}}}}", "- ".repeat(22)),
        ),
    ] {
        assert_eq!(text(&format!("{setup}'{group}'")), expected, "{group}");
    }
    let listed = |levels: usize| {
        outcome(&format!(
            "x = 7\ny = {}'{{{{x}}}}'{}\ny",
            "[".repeat(levels),
            "]".repeat(levels)
        ))
    };
    assert_eq!(
        listed(20),
        format!("{}\"7\"{}", "[".repeat(20), "]".repeat(20))
    );
    assert_eq!(
        listed(21),
        format!("{}\"{{{{x}}}}\"{}", "[".repeat(21), "]".repeat(21))
    );
    let shared = |inner: usize| {
        let group = vec!["x"; inner].join(" + ");
        let body = format!("{{{{f\"{{{group}}}\" + \"\" + \"\" + \"\"}}}}");
        (text(&format!("x = 1\n'{body}'")), body)
    };
    assert_eq!(shared(13).0, "13");
    let (read, body) = shared(14);
    assert_eq!(read, body);
}

#[test]
fn deep_groups_stay_text_without_overflowing_a_one_megabyte_stack() {
    let programs: Vec<(String, String)> = [40, 63]
        .into_iter()
        .flat_map(|levels| {
            let parens = format!("{}x{}", "(".repeat(levels), ")".repeat(levels));
            let lists = format!("{}x{}", "[".repeat(levels), "]".repeat(levels));
            [
                (format!("'{{{{{parens}}}}}'"), format!("{{{{{parens}}}}}")),
                (
                    format!("'{{{{\"{{{{{parens}}}}}\"}}}}'"),
                    format!("{{{{{parens}}}}}"),
                ),
                (
                    format!("'{{{{\"{{{{{lists}}}}}\"}}}}'"),
                    format!("{{{{{lists}}}}}"),
                ),
            ]
        })
        .chain([
            (
                format!(
                    "{}'{{{{{}x{}}}}}'{}",
                    "[".repeat(30),
                    "(".repeat(15),
                    ")".repeat(15),
                    "]".repeat(30)
                ),
                format!(
                    "{}\"{{{{{}x{}}}}}\"{}",
                    "[".repeat(30),
                    "(".repeat(15),
                    ")".repeat(15),
                    "]".repeat(30)
                ),
            ),
            (
                format!("'{{{{{}x{}}}}}'", "(".repeat(15), ")".repeat(15)),
                "1".to_string(),
            ),
            (
                format!(
                    "'{{{{\"{{{{{}x{}}}}}\"}}}}'",
                    "(".repeat(14),
                    ")".repeat(14)
                ),
                "1".to_string(),
            ),
            (
                format!(
                    "'{{{{{}}}}}' + 1{}",
                    vec!["x"; 16].join(" + "),
                    " + 1".repeat(126)
                ),
                format!("16{}", "1".repeat(127)),
            ),
            (
                format!(
                    "{}'{{{{x}}}} \"{}\"'{}",
                    "(".repeat(20),
                    "a".repeat(6_000),
                    ")".repeat(20)
                ),
                format!("1 \"{}\"", "a".repeat(6_000)),
            ),
            (
                format!(
                    "{}\"${{x}} {{{{x}}}} '{}'\"{}",
                    "(".repeat(20),
                    "a".repeat(6_000),
                    ")".repeat(20)
                ),
                format!("1 1 '{}'", "a".repeat(6_000)),
            ),
            (
                format!(
                    "{}'{{{{\"{}\"}}}}'{}",
                    "(".repeat(20),
                    "a".repeat(6_000),
                    ")".repeat(20)
                ),
                format!("{{{{\"{}\"}}}}", "a".repeat(6_000)),
            ),
        ])
        .collect();
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            for (expression, expected) in programs {
                let found = outcome(&format!("x = 1\ny = {expression}\ny"));
                let found: String = serde_json::from_str::<serde_json::Value>(&found)
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .unwrap_or(found);
                assert_eq!(found, expected, "{expression}");
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn a_group_after_failed_groups_reads_as_its_f_string_does() {
    let lengths = [
        100, 116, 117, 118, 127, 128, 129, 988, 989, 990, 991, 999, 1_000, 1_001, 1_100,
    ];
    for length in lengths {
        let tail = "x".repeat(length);
        for prefix in ["", "{{a b}} ", "{{a b}} {{1 2}} {{(}} "] {
            assert_eq!(
                text(&format!("'{prefix}({{{{true / 2}}}}) {tail}'")),
                format!("{prefix}(0.5) {tail}"),
                "{prefix} {length}"
            );
            assert_eq!(
                text(&format!("'{prefix}({{{{true / 2}}}}) {tail} /'")),
                format!("{prefix}({{{{true / 2}}}}) {tail} /"),
                "{prefix} {length}"
            );
        }
        assert_eq!(
            text(&format!("f'({{true / 2}}) {tail}'")),
            format!("(0.5) {tail}")
        );
        assert!(
            outcome(&format!("f'({{true / 2}}) {tail} /'")).starts_with("SyntaxError"),
            "{length}"
        );
    }
    let tail = "x".repeat(1_100);
    assert_eq!(
        text(&format!(
            "'{{{{a b}}}} {{{{1 2}}}} {{{{(}}}} {{{{]}}}} [({{{{true / 2}}}})] {tail}'"
        )),
        format!("{{{{a b}}}} {{{{1 2}}}} {{{{(}}}} {{{{]}}}} [(0.5)] {tail}")
    );
    assert_eq!(
        text(&format!(
            "'{{{{a b}}}} [{{{{true / 2}}}}]\n({{{{true / 4}}}}) {{{{c d}}}}\n[({{{{true / 2}}}})] {tail}'"
        )),
        format!("{{{{a b}}}} [0.5]\n(0.25) {{{{c d}}}}\n[(0.5)] {tail}")
    );
    assert_eq!(
        text(&format!(
            "'[{{{{true / 2}}}}] ({{{{true / 4}}}}) [({{{{true / 2}}}})] {tail}'"
        )),
        format!("[{{{{true / 2}}}}] (0.25) [(0.5)] {tail}")
    );
}

#[test]
fn each_group_reads_the_same_alone_as_after_other_groups() {
    let failed = [
        "{{a b}} ",
        "{{1 2}} ",
        "{{}} ",
        "{{ }} ",
        "{{(}} ",
        "{{]}} ",
        "({{a b}}) ",
        "[{{1 2}}] ",
        "{{,}} ",
    ];
    let groups = [
        "({{true / 2}})",
        "[{{true / 4}}]",
        "{{true / 2}}",
        "({{x}})",
        "{{x + 1}}",
        "[({{true / 2}})]",
        "{{[1, 2]}}",
        "{{(x)}}",
    ];
    let far = "x".repeat(1_100);
    let tails: Vec<String> = [
        0, 1, 100, 116, 117, 118, 128, 129, 989, 990, 991, 1_000, 1_100,
    ]
    .into_iter()
    .map(|length| format!(" {}", "x".repeat(length)))
    .chain([" / ".to_owned(), format!(" {far} /"), format!("\n{far} /")])
    .collect();
    let mut seed: u64 = 0x5851_f42d_4c95_7f2d;
    let mut below = |bound: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % u64::try_from(bound).unwrap()).unwrap()
    };
    let (mut compared, mut interpolated) = (0, 0);
    for group in groups {
        for tail in &tails {
            let alone = text(&format!("x = 1\n'{group}{tail}'"));
            let count = 1 + below(4);
            let prefix: String = (0..count).map(|_| failed[below(failed.len())]).collect();
            assert_eq!(
                text(&format!("x = 1\n'{prefix}{group}{tail}'")),
                format!("{prefix}{alone}"),
                "{prefix}{group}{tail:?}"
            );
            let f_string = outcome(&format!("x = 1\nf'{}{tail}'", f_spelling(group)));
            if f_string.starts_with("SyntaxError") {
                assert_eq!(alone, format!("{group}{tail}"), "{group}{tail:?}");
            } else {
                assert_eq!(f_string, serde_json::to_string(&alone).unwrap(), "{group}");
                interpolated += 1;
            }
            compared += 1;
        }
    }
    assert_eq!(compared, groups.len() * tails.len());
    assert!(interpolated > compared / 2, "{interpolated}");
}

#[test]
fn a_group_reads_the_same_in_a_program_that_needs_the_words_pass() {
    let bodies = |prefix: &str, open: &str, close: &str| {
        [
            format!(
                "n = 0\nwhile n < 2:\n    n = n + 1\n    shown = {prefix}'{open}a{close}-{open}n{close}'\nshown"
            ),
            format!(
                "n = 0\nrepeat 2:\n    n = n + 1\nshown = {prefix}'{open}a{close}-{open}n{close}'\nshown"
            ),
            format!(
                "reading = 1\nlabel = {prefix}'{open}reading{close}'\nsuppose reading = 95:\n    assert(label, \"95\")\nshown = {prefix}'{open}a{close}-{open}reading{close}'\n[label, shown].join(\" \")"
            ),
        ]
    };
    let expected = ["3-2", "3-2", "1 3-1"];
    for setup in [
        "a = 3\nif a == 3:\n    b = 1\n",
        "a = 3\nif a is 3:\n    b = 1\n",
    ] {
        let prefixed = bodies("f", "{", "}");
        for ((body, f_body), expected) in bodies("", "{{", "}}").iter().zip(&prefixed).zip(expected)
        {
            let source = [setup, body].concat();
            assert_eq!(text(&source), expected, "{source}");
            assert_eq!(text(&[setup, f_body].concat()), expected, "{f_body}");
        }
    }
}

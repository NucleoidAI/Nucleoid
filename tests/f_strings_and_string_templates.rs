mod common;

use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, TemplatePart, parse, parse_expression};
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;

const SPEC_TITLES: [&str; 8] = [
    "Nucleoid interpolates f-strings and keeps them live",
    "Nucleoid reads f directly before a quote as an f-string",
    "Nucleoid interpolates string templates in quoted strings",
    "Nucleoid keeps f-strings and string templates live in class-level rules",
    "Nucleoid snapshots value reads inside f-strings and string templates",
    "Nucleoid raises TypeError for lists and objects in f-strings and string templates",
    "Nucleoid rolls back a statement whose interpolation fails",
    "Nucleoid keeps quoted text in literal-only positions",
];
const REFERENCE_TITLE: &str = "Nucleoid interpolates f-strings and string templates";
const README_TITLE: &str = "F-strings and string templates keep a shop's price tags live";
const EXAMPLES_TITLE: &str = "F-strings and string templates keep a weather report live";
const NUC_178_TITLES: [&str; 9] = [
    "Nucleoid renders interpolated lists and objects as JSON",
    "Nucleoid renders instances in interpolations as JSON objects of their properties",
    "Nucleoid renders values JSON cannot hold as JSON.stringify does",
    "Nucleoid keeps JSON interpolations live as lists, objects and populations change",
    "Nucleoid leaves the declared property out of an instance's own JSON",
    "Nucleoid raises TypeError for circular structures in JSON interpolations",
    "Nucleoid interpolates lists and objects as JSON",
    "JSON interpolations show a board's grid in its summary",
    "JSON interpolations keep a stock report live",
];
const NUC_181_TITLES: [&str; 5] = [
    "Nucleoid interpolates braces in quoted strings without the f prefix",
    "Nucleoid reads doubled braces as literal braces once a quoted string interpolates through braces",
    "Nucleoid reads escapes and dollar templates beside brace interpolations",
    "Nucleoid renders brace interpolations of quoted strings as f-strings in class-level rules",
    "Quoted strings interpolate braces without the f prefix",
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
            common::snippets(include_str!("../README.md"), "README.md"),
        ),
        (
            "examples",
            common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
        ),
    ]
}

fn interpolates(source: &str) -> bool {
    tokenize(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .iter()
        .any(|spanned| matches!(spanned.token, Token::FString(_) | Token::StringTemplate(_)))
}

fn evaluation(source: &str) -> Result<String, String> {
    let mut runtime = Runtime::new();
    let value = runtime.run(source).map_err(|error| error.to_string())?;
    assert!(runtime.take_assertions().is_empty(), "{source}");
    assert_eq!(
        runtime.assertions_run(),
        common::assertions::protected_assertions(&parse(source).unwrap()).len(),
        "{source}"
    );
    Ok(runtime.serialize_json(&value).unwrap())
}

fn outcome(source: &str) -> String {
    evaluation(source).unwrap_or_else(|error| error)
}

fn syntax_error(source: &str) -> (String, Option<Position>) {
    let error = parse(source).expect_err("the program does not parse");
    assert_eq!(error.kind(), ErrorKind::Syntax, "{source}");
    (error.message(), error.position())
}

fn rendered(source: &str) -> String {
    parse_expression(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .to_string()
}

#[test]
fn only_the_new_cases_write_f_strings_or_string_templates_and_they_run_every_assertion() {
    let mut own = 0;
    for (document, cases) in documents() {
        for case in &cases {
            let mine = match document {
                "spec" => SPEC_TITLES.contains(&case.title.as_str()),
                "reference" => case.title == REFERENCE_TITLE,
                "readme" => case.title == README_TITLE,
                _ => case.title == EXAMPLES_TITLE,
            };
            assert_eq!(
                interpolates(&case.source),
                mine || NUC_178_TITLES.contains(&case.title.as_str())
                    || NUC_181_TITLES.contains(&case.title.as_str()),
                "{document}: {}",
                case.title
            );
            if mine {
                own += 1;
                let assertions =
                    common::assertions::protected_assertions(&parse(&case.source).unwrap()).len();
                assert!(assertions > 0, "{}", case.title);
                common::check_with_assertions(case, assertions)
                    .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
            }
        }
    }
    assert_eq!(own, SPEC_TITLES.len() + 3);
}

#[test]
fn the_new_cases_stand_after_nuc_176_and_before_nuc_157() {
    for (document, cases) in documents() {
        let titles: Vec<&str> = cases.iter().map(|case| case.title.as_str()).collect();
        let own: Vec<&str> = match document {
            "spec" => SPEC_TITLES.to_vec(),
            "reference" => vec![REFERENCE_TITLE],
            "readme" => vec![README_TITLE],
            _ => vec![EXAMPLES_TITLE],
        };
        let (previous, following) = match document {
            "spec" => (
                "Nucleoid keeps an at most count live as members and the population change",
                "Nucleoid pads strings with Python's and Ruby's rjust and ljust",
            ),
            "reference" => (
                "Nucleoid states how many instances meet a condition with at least",
                "Nucleoid pads strings with rjust, ljust, PadLeft and PadRight",
            ),
            "readme" => (
                "Counting quantifiers keep every match to two players",
                "Padding aliases keep a help desk's ticket board aligned",
            ),
            _ => (
                "Counting quantifiers keep every room within its beds",
                "Padding aliases keep every order's receipt line aligned",
            ),
        };
        let start = titles
            .iter()
            .position(|title| *title == own[0])
            .unwrap_or_else(|| panic!("{document}: {}", own[0]));
        assert_eq!(titles[start..start + own.len()], own[..], "{document}");
        assert!(titles[..start].contains(&previous), "{document}");
        assert!(
            titles[start + own.len()..].contains(&following),
            "{document}"
        );
    }
}

#[test]
fn the_reference_documents_show_the_new_forms() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### F-strings and string templates (NUC 177)\n")
        .expect("the language reference documents the new forms");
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
        "f\"text {expression}\"                   f-string; {{ and }} are braces and $ is text (NUC 177)",
        "| A circular list or object in an f-string or a quoted string template, such as an instance that holds itself | `Converting circular structure to JSON` |",
        "| A single `}` in an f-string | `Single '}' is not allowed in an f-string` |",
        "| A token after the expression of an f-string interpolation, such as the `:` of `{x:.2f}` | `Unexpected <what> in f-string expression` |",
        "| A token after the expression of a quoted string's `${...}`, such as the `b` of `\"${a b}\"` | `Unexpected <what> in template expression` |",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## F-strings and string templates\n")
        .expect("the specification states the new forms");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/f_strings_and_string_templates.rs`"));
    assert!(contract.contains("[NUC 177](docs/nuc-0177.md)"));
    assert!(include_str!("../README.md").contains("[NUC 177](docs/nuc-0177.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 177](nuc-0177.md)"));
}

#[test]
fn f_strings_and_string_templates_are_single_tokens_that_end_where_strings_end() {
    let identifier = |name: &str| Token::Identifier(name.into());
    for (source, expected) in [
        ("f\"a{b}\"", vec![Token::FString("a{b}".into())]),
        ("F'a{b}'", vec![Token::FString("a{b}".into())]),
        ("f\"\"", vec![Token::FString(String::new())]),
        ("f \"a\"", vec![identifier("f"), Token::Str("a".into())]),
        ("elf\"a\"", vec![identifier("elf"), Token::Str("a".into())]),
        ("f1\"a\"", vec![identifier("f1"), Token::Str("a".into())]),
        (
            "$f\"a\"",
            vec![Token::ClassRef("f".into()), Token::Str("a".into())],
        ),
        ("\"a$b\"", vec![Token::StringTemplate("a$b".into())]),
        ("'${b}'", vec![Token::StringTemplate("${b}".into())]),
        ("\"$_b\"", vec![Token::StringTemplate("$_b".into())]),
        ("\"$$b\"", vec![Token::StringTemplate("$$b".into())]),
        (
            "\"\\$b \\${b} $5 $& $ $\"",
            vec![Token::Str("$b ${b} $5 $& $ $".into())],
        ),
        ("\"\\\\$b\"", vec![Token::StringTemplate("\\\\$b".into())]),
        ("\"{b}\"", vec![Token::Str("{b}".into())]),
        ("`$b`", vec![Token::Template("$b".into())]),
        (
            "\"$b\" / 2",
            vec![
                Token::StringTemplate("$b".into()),
                Token::Slash,
                Token::Number(2.0),
            ],
        ),
        (
            "f\"b\" / 2",
            vec![Token::FString("b".into()), Token::Slash, Token::Number(2.0)],
        ),
    ] {
        let mut expected = expected;
        expected.push(Token::Eof);
        let found: Vec<Token> = tokenize(source)
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect();
        assert_eq!(found, expected, "{source}");
    }
    assert_eq!(Token::FString(String::new()).describe(), "an f-string");
    assert_eq!(Token::StringTemplate(String::new()).describe(), "a string");
    let spanned = tokenize("x = f\"{y}\" + \"$y\"").unwrap();
    assert_eq!(spanned[2].position, Position::new(1, 5));
    assert_eq!(spanned[4].position, Position::new(1, 14));
}

#[test]
fn both_forms_build_one_tree_that_renders_as_an_f_string() {
    let tree = parse_expression("f\"a{b}c\"").unwrap();
    assert_eq!(
        tree,
        Expr::Interpolated(vec![
            TemplatePart::Literal("a".into()),
            TemplatePart::Expression(Expr::Identifier("b".into())),
            TemplatePart::Literal("c".into()),
        ])
    );
    for source in ["F'a{b}c'", "\"a${b}c\"", "'a${b}c'"] {
        assert_eq!(parse_expression(source).unwrap(), tree, "{source}");
    }
    assert_eq!(
        parse_expression("\"a$b\"").unwrap(),
        parse_expression("f\"a{b}\"").unwrap()
    );
    assert_eq!(
        parse_expression("f\"{{a}}\"").unwrap(),
        Expr::String("{a}".into())
    );
    assert_eq!(
        parse_expression("f\"\"").unwrap(),
        Expr::String(String::new())
    );
    for (source, expected) in [
        ("\"Hi ${name}\"", "f\"Hi {name}\""),
        ("\"Hi $name\"", "f\"Hi {name}\""),
        ("F'{a + b} in total'", "f\"{a+b} in total\""),
        ("f\"{{{a}}}\"", "f\"{{{a}}}\""),
        ("\"{${a}}\"", "f\"{{{a}}}\""),
        ("f\"{ {k: 1}.k }\"", "f\"{ {\"k\":1}.k}\""),
        ("`${a}`", "`${a}`"),
        ("\"\\$a\"", "\"$a\""),
    ] {
        assert_eq!(rendered(source), expected, "{source}");
    }
}

#[test]
fn text_and_escapes_read_as_quoted_strings_do() {
    for (source, expected) in [
        ("a = 1\nf\"x\\ty{a}\\n\"", "\"x\\ty1\\n\""),
        ("a = 1\n\"x\\ty${a}\\r\"", "\"x\\ty1\\r\""),
        ("a = 1\nf\"\\{a\\}\"", "\"{a}\""),
        ("a = 1\nf\"\\\\{a}\"", "\"\\\\1\""),
        ("a = 1\n\"\\$\\{a\\} \\$a\"", "\"${a} $a\""),
        ("a = 1\n\"\\\\$a\"", "\"\\\\1\""),
        ("a = 1\nf\"$a {a}\"", "\"$a 1\""),
        ("a = 1\nb = 2\n\"$a$b$\"", "\"12$\""),
        ("a = 1\n\"$a.5 $a- $1 $& $ \"", "\"1.5 1- $1 $& $ \""),
        ("ab = 3\n\"$ab$ab\"", "\"33\""),
        ("a = 1\nf'{\"}\"}{a}'", "\"}1\""),
        ("a = 1\n\"${'}'}${a}\"", "\"}1\""),
        ("a = 1\nf\"{a # }\n}\"", "\"1\""),
    ] {
        assert_eq!(outcome(source), expected, "{source}");
    }
    let (message, position) = syntax_error("a = 1\nf\"\\{a}\"");
    assert_eq!(message, "Single '}' is not allowed in an f-string");
    assert_eq!(position, Some(Position::new(2, 6)));
}

#[test]
fn dollar_names_read_exactly_as_braced_interpolations() {
    for (short, braced) in [
        ("x = 2\n\"$x\"", "x = 2\n\"${x}\""),
        ("x = 5\n\"$x.length\"", "x = 5\n\"${x}.length\""),
        ("t = true\n\"$t$null\"", "t = true\n\"${t}${null}\""),
        ("\"$true\"", "\"${true}\""),
        ("\"$undefined_name\"", "\"${undefined_name}\""),
        ("class A\na = A()\n\"$a\"", "class A\na = A()\n\"${a}\""),
    ] {
        assert_eq!(outcome(short), outcome(braced), "{short}");
    }
    let (message, position) = syntax_error("\"$if\"");
    let (braced, _) = syntax_error("\"${if}\"");
    assert_eq!(message, braced);
    assert_eq!(position.map(|position| position.line), Some(1));
}

#[test]
fn whole_expressions_read_as_template_interpolations_read_them() {
    let setup = "xs = [3, 1, 2]\na = 1\nc = false\nclass O(n):\n    this.n = n\no = O(5)\n";
    for expression in [
        "(a if c else 2)",
        "a ? 2 : 3",
        "[v * 2 for v in xs].length",
        "xs.map(v => v + a).join('-')",
        "xs.filter(> 1).length",
        "(a is 1)",
        "(lambda: 1)()",
        "xs.sum()",
        "(sum of xs)",
        "(all v in xs: v > 0)",
        "(2 in xs)",
        "(a = 7)",
        "o.n",
        "'q' + a",
    ] {
        let template = outcome(&format!("{setup}`${{{expression}}}`"));
        assert!(!template.contains("Error"), "{expression}: {template}");
        assert_eq!(
            outcome(&format!("{setup}f\"{{{expression}}}\"")),
            template,
            "{expression}"
        );
        assert_eq!(
            outcome(&format!("{setup}\"${{{expression}}}\"")),
            template,
            "{expression}"
        );
    }
}

#[test]
fn tokens_after_the_expression_are_reserved_while_templates_keep_ignoring_them() {
    let setup = "a = 1\nb = 2\nc = false\nxs = [1, 2]\n";
    for (body, found, offset, template) in [
        ("a:.2f", "':'", 1, "\"1\""),
        ("a!r", "'!'", 1, "\"1\""),
        (
            "a=",
            "'='",
            1,
            "SyntaxError: Unexpected end of input (line 5, column 10)",
        ),
        (
            "a=!r",
            "'='",
            1,
            "ReferenceError: r is not defined (line 5, column 1)",
        ),
        ("a = 1", "'='", 2, "\"1\""),
        ("a if c else 2", "keyword 'if'", 2, "\"1\""),
        ("a b", "identifier 'b'", 2, "\"1\""),
        ("a; b", "';'", 1, "\"1\""),
        ("a is 1", "identifier 'is'", 2, "\"1\""),
        (
            "lambda: 1",
            "':'",
            6,
            "ReferenceError: lambda is not defined (line 5, column 1)",
        ),
        (
            "all v in xs: v > 0",
            "identifier 'v'",
            4,
            "ReferenceError: all is not defined (line 5, column 1)",
        ),
        (
            "sum of xs",
            "keyword 'of'",
            4,
            "ReferenceError: sum is not defined (line 5, column 1)",
        ),
        ("a in xs", "keyword 'in'", 2, "\"1\""),
    ] {
        for (form, source) in [
            ("f-string", format!("x = f\"{{{body}}}\"")),
            ("template", format!("x = \"${{{body}}}\"")),
        ] {
            let (message, position) = syntax_error(&source);
            assert_eq!(
                message,
                format!("Unexpected {found} in {form} expression"),
                "{source}"
            );
            assert_eq!(position, Some(Position::new(1, 8 + offset)), "{source}");
        }
        assert_eq!(
            outcome(&format!("{setup}x = `${{{body}}}`\nx")),
            template,
            "{body}"
        );
    }
    for (source, line, column) in [
        ("x = f\"{}\"", 1, 8),
        ("x = f\"{ }\"", 1, 9),
        ("x = \"${}\"", 1, 8),
        ("x = \"${ }\"", 1, 9),
    ] {
        let (message, position) = syntax_error(source);
        assert_eq!(message, "Unexpected end of input", "{source}");
        assert_eq!(position, Some(Position::new(line, column)), "{source}");
    }
    let (message, position) = syntax_error("x = f\"{\n    a\n    b\n}\"");
    assert_eq!(message, "Unexpected identifier 'b' in f-string expression");
    assert_eq!(position, Some(Position::new(3, 5)));
    assert_eq!(
        outcome("a = 1\nb = 2\nx = f\"{\n    a  # the whole expression\n}\"\nx"),
        "\"1\""
    );
    assert_eq!(outcome("a = 1\n\"$a b $a.c\""), "\"1 b 1.c\"");
}

#[test]
fn every_parse_pass_reads_interpolations_as_it_reads_templates() {
    let setup = "xs = [3, 1, 2]\nclass Box(w):\n    this.w = w\nb = Box(4)\n";
    for (template, fstring, kotlin) in [
        (
            "b.label = `${.w}`\nb.label",
            "b.label = f\"{.w}\"\nb.label",
            "b.label = \"${.w}\"\nb.label",
        ),
        (
            "`${[v for v in xs if v > 1].length}`",
            "f\"{[v for v in xs if v > 1].length}\"",
            "\"${[v for v in xs if v > 1].length}\"",
        ),
        (
            "`${xs.map(* 2).join(',')}`",
            "f\"{xs.map(* 2).join(',')}\"",
            "\"${xs.map(* 2).join(',')}\"",
        ),
        (
            "`${(1..<4).length}`",
            "f\"{(1..<4).length}\"",
            "\"${(1..<4).length}\"",
        ),
        (
            "`${[1\n2].length}`",
            "f\"{[1\n2].length}\"",
            "\"${[1\n2].length}\"",
        ),
        (
            "`${{k: 1 l: 2}.l}`",
            "f\"{ {k: 1 l: 2}.l}\"",
            "\"${{k: 1 l: 2}.l}\"",
        ),
        ("`${{n 4}.n}`", "f\"{ {n 4}.n}\"", "\"${{n 4}.n}\""),
        (
            "`${(xs |> isolated).length}`",
            "f\"{(xs |> isolated).length}\"",
            "\"${(xs |> isolated).length}\"",
        ),
        ("`${(b.w is 4)}`", "f\"{(b.w is 4)}\"", "\"${(b.w is 4)}\""),
    ] {
        let expected = outcome(&format!("{setup}{template}"));
        assert!(!expected.contains("Error"), "{template}: {expected}");
        assert_eq!(outcome(&format!("{setup}{fstring}")), expected, "{fstring}");
        assert_eq!(outcome(&format!("{setup}{kotlin}")), expected, "{kotlin}");
    }
}

#[test]
fn lists_objects_and_instances_raise_type_error_while_templates_render_them() {
    let setup = "class Box\nbox = Box()\nxs = [1, 2]\npoint = {x: 1}\n";
    for (value, json) in [
        ("xs", "[1,2]"),
        ("[]", "[]"),
        ("point", "{\"x\":1}"),
        ("box", "{\"id\":\"box\"}"),
        ("{}", "{}"),
    ] {
        for source in [
            format!("{setup}f\"{{ {value} }}\""),
            format!("{setup}\"${{ {value} }}\""),
        ] {
            let text = Runtime::new().run(&source).unwrap();
            assert_eq!(text.to_string(), json, "{source}");
        }
    }
    assert_eq!(outcome(&format!("{setup}\"$xs\"")), "\"[1,2]\"");
    for (value, expected) in [
        ("xs", "\"1,2\""),
        ("box", "\"[object box]\""),
        ("xs.length", "\"2\""),
        ("null", "\"null\""),
        ("Box", "\"class Box\""),
        ("/a+/", "\"/a+/\""),
        ("1.5", "\"1.5\""),
    ] {
        assert_eq!(
            outcome(&format!("{setup}`${{{value}}}`")),
            expected,
            "{value}"
        );
        if value != "xs" && value != "box" {
            assert_eq!(
                outcome(&format!("{setup}f\"{{ {value} }}\"")),
                expected,
                "{value}"
            );
            assert_eq!(
                outcome(&format!("{setup}\"${{ {value} }}\"")),
                expected,
                "{value}"
            );
        }
    }
}

#[test]
fn malformed_interpolations_report_where_they_start() {
    for (source, message, line, column) in [
        ("x = f\"{a\"", "Unterminated f-string expression", 1, 7),
        ("x = \"${a\"", "Unterminated template expression", 1, 6),
        ("x = 'b ${a'", "Unterminated template expression", 1, 8),
        (
            "x = f\"a}b\"",
            "Single '}' is not allowed in an f-string",
            1,
            8,
        ),
        (
            "x = f\"{a}}\"",
            "Single '}' is not allowed in an f-string",
            1,
            10,
        ),
        ("x = f\"{}\"", "Unexpected end of input", 1, 8),
        ("x = \"${}\"", "Unexpected end of input", 1, 8),
        ("x = f\"{a +}\"", "Unexpected end of input", 1, 11),
        ("x = \"${a +}\"", "Unexpected end of input", 1, 11),
        ("x = f\"\n{a +}\"", "Unexpected end of input", 2, 5),
        ("x = \"\n${a +}\"", "Unexpected end of input", 2, 6),
    ] {
        let (found, position) = syntax_error(source);
        assert_eq!(found, message, "{source}");
        assert_eq!(position, Some(Position::new(line, column)), "{source}");
    }
}

#[test]
fn f_before_a_quote_is_an_f_string_only_as_a_whole_word() {
    for (source, expected) in [
        ("f = 7\ny = f\"a{f}\"\ny", "\"a7\""),
        ("f = 7\ny = f \"a\"\ny", "7.0"),
        ("F = 7\nF'b{F}'", "\"b7\""),
        ("elf = 7\nelf\"c\"", "\"c\""),
        ("f = 7\n`${f\"d\"}`", "\"d\""),
        ("f = 7\n[f\"e\", f]", "[\"e\",7.0]"),
    ] {
        assert_eq!(outcome(source), expected, "{source}");
    }
    let (message, _) = syntax_error("o = {f: 1}\no.f\"a\"");
    assert_eq!(message, "Expected a property but found an f-string");
}

#[test]
fn positions_that_take_only_a_literal_keep_quoted_text() {
    for (source, expected) in [
        ("def g(x = \"$a\") => x\ng()", "\"$a\""),
        ("def g(x = '${a}') => x\ng()", "\"${a}\""),
        ("enum E:\n    A = \"$b\"\nE.A", "\"$b\""),
        (
            "o = {\"$c\": 1, '${d}': 2}\n[o[\"\\$c\"], o[\"\\$\\{d\\}\"]]",
            "[1.0,2.0]",
        ),
        ("o = {a: 1 \"$b\": 2}\no[\"\\$b\"]", "2.0"),
    ] {
        assert_eq!(outcome(source), expected, "{source}");
    }
    let (message, _) = syntax_error("def g(x = f\"a\") => x");
    assert_eq!(message, "Expected a scalar literal parameter default");
    let (message, _) = syntax_error("o = {f\"a\": 1}");
    assert_eq!(message, "Expected a key but found an f-string");
}

#[test]
fn interpolations_follow_their_reads_through_rules_conditions_and_rollback() {
    let mut runtime = Runtime::new();
    let source = "class Tank(level):\n    this.level = level\nunit = \"l\"\n$Tank.label = f\"{$Tank.level} {unit}\"\nif \"$unit\" == \"ml\":\n    $Tank.small = true\nt = Tank(3)\n[t.label, t.small]";
    let value = runtime.run(source).unwrap();
    assert_eq!(runtime.serialize_json(&value).unwrap(), "[\"3 l\",null]");
    runtime.run("t.level = 4\nunit = \"ml\"").unwrap();
    assert_eq!(runtime.run("t.label").unwrap().to_string(), "4 ml");
    assert_eq!(runtime.run("t.small").unwrap().to_string(), "true");
    let error = runtime.run("unit = \"cl\"\nthrow \"UNDO\"").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Thrown);
    assert_eq!(runtime.run("t.label").unwrap().to_string(), "4 ml");
    let rule = runtime.run("(why t.label)[0].rule").unwrap();
    assert_eq!(rule.to_string(), "$Tank.label = f\"{$Tank.level} {unit}\"");
    let affected = runtime
        .run("(unit |> affects).map(step -> step.node)")
        .unwrap();
    assert!(
        runtime
            .serialize_json(&affected)
            .unwrap()
            .contains("t.label")
    );
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let source = include_str!("../dataset/nucleoid.synth.177.jsonl").replace("\r\n", "\n");
    let records: Vec<Record> = source
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(!records.is_empty());
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-177-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(interpolates(&record.code), "{}", record.id);
        let count = common::assertions::protected_assertions(&parse(&record.code).unwrap()).len();
        assert!(count > 0, "{}", record.id);
        common::check_with_assertions(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        )
        .unwrap_or_else(|reason| panic!("{}: {reason}", record.id));
    }
}

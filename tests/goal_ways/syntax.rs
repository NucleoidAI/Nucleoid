use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, parse, parse_expression};
use nucleoid::reasoning::Stage;
use nucleoid::{ErrorKind, Position, Runtime};
use serde_json::json;

use super::run;

#[test]
fn ways_remains_a_name_outside_the_argument_free_stage() {
    assert_eq!(
        tokenize("ways").unwrap()[0].token,
        Token::Identifier("ways".into())
    );
    assert_eq!(Stage::from_name("ways"), None);
    let query = parse_expression("a |> ways").unwrap();
    assert_eq!(
        query,
        Expr::Reason {
            stage: Stage::Ways,
            source: Box::new(Expr::Identifier("a".into())),
        }
    );
    assert_eq!(query.to_string(), "a|>ways");
    assert_eq!(Stage::Ways.as_str(), "ways");
    for (source, grouped) in [
        ("a || b |> ways ?? c", "((a || b) |> ways) ?? c"),
        ("a > 5 and b |> ways", "((a > 5) and b) |> ways"),
        ("not a |> ways", "(not a) |> ways"),
        ("a ?? b |> ways", "a ?? (b |> ways)"),
        ("a ? b : c |> ways", "a ? b : (c |> ways)"),
        ("x => x |> ways", "x => (x |> ways)"),
    ] {
        assert_eq!(
            parse_expression(source).unwrap(),
            parse_expression(grouped).unwrap(),
            "{source}"
        );
    }
    assert_eq!(parse("model |> ways(1)").unwrap().len(), 2);
    assert_eq!(parse("ways a").unwrap().len(), 2);
    for (source, expected) in [
        (
            "def ways(ways) => ways + 1\nitem = {ways: 4}\nways(item.ways)",
            json!(5.0),
        ),
        (
            "class Ways(this.ways)\nways = Ways(3)\nways.ways",
            json!(3.0),
        ),
        ("ways = [1, 2]\n[w for w in ways]", json!([1.0, 2.0])),
        ("a = 1\na |> ways(1)", json!(1.0)),
    ] {
        assert_eq!(run(&mut Runtime::new(), source), expected, "{source}");
    }
}

#[test]
fn bindings_are_checked_before_the_goal() {
    for source in [
        "ways = 1\nmissing |> ways",
        "def ways() => 1\nmissing |> ways",
        "class ways\nmissing |> ways",
        "def f(ways) => missing |> ways\nf(0)",
        "def f():\n    ways = 1\n    return missing |> ways\nf()",
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), "ways is not an operation", "{source}");
        assert_eq!(
            error.position(),
            Some(Position::new(source.lines().count(), 1)),
            "{source}"
        );
    }
    let later = "a = false\nneeds = a |> ways\nways = 1\n[needs, ways]";
    assert_eq!(run(&mut Runtime::new(), later), json!([[["a"]], 1.0]));
    for (source, message) in [
        ("why missing |> ways", "Cannot explain missing|>why"),
        ("model |> ways", "Cannot explain model"),
        ("a = 1\na |> ways |> siblings", "Cannot explain a|>ways"),
        ("a = 1\na |> ways |> union(a)", "Cannot explain a|>ways"),
        ("a = 1\na |> siblings |> ways", "Cannot explain a|>siblings"),
    ] {
        let error = Runtime::new().run(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), message, "{source}");
    }
    let error = Runtime::new().run("missing |> ways").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    assert_eq!(error.position(), Some(Position::new(1, 1)));
}

#[test]
fn earlier_successes_keep_ignored_suffixes_and_runtime_failures() {
    for stage in [
        "isolated",
        "intermediates",
        "junctions",
        "frontier",
        "nearest",
        "farthest",
        "siblings",
    ] {
        let head = format!("model |> {stage}");
        let source = format!("{head} if model |> ways else []");
        assert_eq!(
            parse_expression(&source).unwrap(),
            parse_expression(&head).unwrap()
        );
        assert_eq!(
            parse(&source).unwrap(),
            parse(&format!("model |> ways ? ({head}) : []")).unwrap()
        );
    }
    assert_eq!(
        parse_expression("x in xs or in ys |> ways").unwrap(),
        Expr::Identifier("x".into())
    );
    for (source, expected) in [
        ("`v ${[1\n2] trailing |> ways}`", "v 1,2"),
        ("`v ${{price 1}.price trailing |> ways}`", "v 1"),
        (
            "x = 1\ny = model |> siblings\n`v ${x why x |> ways}`",
            "v 1",
        ),
    ] {
        assert_eq!(
            parse(source).unwrap(),
            parse(&source.replace(" |> ways", "")).unwrap()
        );
        assert_eq!(run(&mut Runtime::new(), source), json!(expected));
    }
    let source = "x = 1\ny = model |> siblings\n`v ${missing why x |> ways}`";
    let error = Runtime::new().run(source).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Reference);
    assert_eq!(error.message(), "missing is not defined");
    assert_eq!(error.position(), Some(Position::new(3, 1)));
}

#[test]
fn a_failed_retry_reports_the_original_error_and_keeps_the_chain_bound() {
    for (source, name) in [
        ("model |> ways()", "ways"),
        ("a |> Ways", "Ways"),
        ("a |> ways |> unknown", "ways"),
        ("a |> siblings |> ways |> unknown", "siblings"),
        ("a |> nearest |> ways |> depth()", "nearest"),
        ("a |> frontier |> siblings |> ways |> unknown", "frontier"),
        ("a |> isolated |> ways()", "isolated"),
        ("ways |> unknown", "unknown"),
    ] {
        let error = parse(source).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Type, "{source}");
        assert_eq!(error.message(), format!("{name} is not an operation"));
        assert_eq!(error.position(), None);
    }
    let error = parse("ok = x in [1] or in [2]\nx |> ways |> unknown").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax);
    assert_eq!(error.message(), "Unexpected keyword 'in'");
    assert_eq!(error.position(), Some(Position::new(1, 21)));
    let chain = format!("a{}", " |> ways".repeat(128));
    parse(&chain).unwrap();
    let error = parse(&format!("{chain} |> ways")).unwrap_err();
    assert_eq!(error.message(), "ways is not an operation");
}

#[test]
fn a_query_stands_wherever_an_expression_stands() {
    let model = "a = 3\nb = null\nxs = [1]\ndef pick(goals, index) => goals[index]\n";
    for (source, expected) in [
        ("(a > 5 |> ways)[0][0]", json!("a>5")),
        ("(a > 5 |> ways).length", json!(1.0)),
        ("a > 5 |> ways if a > 2 else []", json!([["a>5"]])),
        ("a > 5 ? 1 : a > 5 |> ways", json!([["a>5"]])),
        ("b ?? a > 5 |> ways", json!([["a>5"]])),
        ("a > 5 |> ways ?? b", json!([["a>5"]])),
        (
            "[a > 5 |> ways, a > 6 |> ways]",
            json!([[["a>5"]], [["a>6"]]]),
        ),
        (
            "[a > 5 |> ways\na > 6 |> ways]",
            json!([[["a>5"]], [["a>6"]]]),
        ),
        ("held = {k: a > 5 |> ways}\nheld.k", json!([["a>5"]])),
        ("x, y = [a > 5 |> ways, a > 6 |> ways]\ny", json!([["a>6"]])),
        (
            "def wrap(v) => v\nwrap(a > 5 |> ways; 0)",
            json!([[["a>5"]], 0.0]),
        ),
        ("pick(a > 5 or a < 1 |> ways, 1)", json!(["a<1"])),
        (
            "flag = 0\nwhile (a > 5 |> ways).length is 1 and flag is 0: flag = 1\nflag",
            json!(1.0),
        ),
        (
            "if (a > 5 |> ways).length == 1: found = \"one\"\nfound",
            json!("one"),
        ),
        ("{\n    a > 5 |> ways\n}", json!([["a>5"]])),
        ("`v ${a > 5 |> ways}`", json!("v a>5")),
        ("f\"{a > 5 |> ways}\"", json!("[[\"a>5\"]]")),
        ("\"${a > 5 |> ways}\"", json!("[[\"a>5\"]]")),
        ("\"{{a > 5 |> ways}}\"", json!("{{a > 5 |> ways}}")),
        (
            "ok = a in [1] or in [2]\nok |> ways",
            json!([["(a in [1])"], ["(a in [2])"]]),
        ),
        (
            "try:\n    throw a > 5 |> ways\ncatch err: caught = err\ncaught",
            json!([["a>5"]]),
        ),
        (
            "together:\n    p = a > 5 |> ways\n    q = a > 6 |> ways\n[p, q]",
            json!([[["a>5"]], [["a>6"]]]),
        ),
    ] {
        assert_eq!(
            run(&mut Runtime::new(), &format!("{model}{source}")),
            expected,
            "{source}"
        );
    }
}

#[test]
fn a_query_is_text_that_reads_back() {
    for source in [
        "a|>ways",
        "a&&b|>ways",
        "(a>5|>ways??b)",
        "(any x in xs:x>5)|>ways",
        "[a|>ways,b]",
    ] {
        let parsed = parse_expression(source).unwrap();
        assert_eq!(parsed.to_string(), source);
        assert_eq!(parse_expression(&parsed.to_string()).unwrap(), parsed);
    }
}

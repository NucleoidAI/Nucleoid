use super::{ArgumentList, ArgumentRows, names_chain};
use crate::lang::ast::lexer::{Token, tokenize};
use crate::lang::ast::parser::run::Run;
use crate::lang::ast::parser::{MAX_CHAIN, Parser, parse_expression};

const EARLIER_RUNS: [Run; 20] = [
    Run::ACCEPTED,
    Run::COUNTED,
    Run::PATHED,
    Run::SUBSCRIPTED,
    Run::DESTRUCTURED,
    Run::NEGATED,
    Run::INDEXED,
    Run::STARRED,
    Run::DESCRIBED,
    Run::ROWED,
    Run::PICKED,
    Run::MAJORITY,
    Run::THROWN,
    Run::GUARDED,
    Run::GROUPED,
    Run::RETURNED,
    Run::DISTINCT,
    Run::PERCENTAGE,
    Run::CONDITIONED,
    Run::PATH_GROUPED,
];

const SECTION_OPERATORS: [&str; 14] = [
    "==", "!=", "===", "!==", "<", "<=", ">", ">=", "*", "%", "**", "&&", "||", "??",
];

fn parser(source: &str, run: Run) -> Parser {
    Parser {
        run,
        ..Parser::new(tokenize(source).unwrap())
    }
}

fn mentions(source: &str) -> bool {
    Parser::new(tokenize(source).unwrap()).mentions_argument_rows()
}

fn accepted_section_gate(source: &str) -> bool {
    let tokens = tokenize(source).unwrap();
    tokens
        .iter()
        .any(|spanned| spanned.token.template_text().is_some())
        || tokens.windows(2).any(|pair| {
            matches!(pair[0].token, Token::LeftParen | Token::Comma)
                && SECTION_OPERATORS
                    .iter()
                    .any(|operator| tokenize(operator).unwrap()[0].token == pair[1].token)
        })
}

#[test]
fn the_gate_finds_a_semicolon_inside_parentheses_or_template_text() {
    for source in [
        "f(1; 2)",
        "f(1, 2;)",
        "Edge(\"a\", \"b\";\n    \"b\", \"c\")",
        "f(;)",
        "super(;)",
        "super(1;",
        "xs = [(1; 2)]",
        "f(g(x => { a; b }); 1)",
        "def f(a; b) => a",
        "[f(1; 2)]",
        "{k: f(1; 2)}",
        "`a${g(1; 2)}b`",
        "f\"{g(1; 2)}\"",
        "\"a${g(1; 2)}b\"",
        "`a;b`",
        "f\"a;{b}\"",
        "f(1)) ; (2;",
    ] {
        assert!(mentions(source), "{source}");
    }
    for source in [
        "f(1, 2)",
        "f(1); g(2)",
        "f(1)\n;g(2)",
        "[1; 2]",
        "xs = [1, 2; 3]",
        "f([1; 2])",
        "f({a: 1; b: 2})",
        "f(x => { a; b })",
        "f(function() { a = 1; return a })",
        "\"a;b\"",
        "'(;)'",
        "f(1) # (;)",
        "f(1) /* (;) */",
        "x = 1; y = 2",
        "if c: a = 1; b = 2",
        "\"{{f(1; 2)}}\"",
        "f(1] ; 2)",
        "",
    ] {
        assert!(!mentions(source), "{source}");
    }
}

#[test]
fn the_list_row_gate_differs_only_in_the_bracket_around_the_semicolon() {
    for (source, list, argument) in [
        ("[1; 2]", true, false),
        ("xs = [1, 2; 3]", true, false),
        ("f([1; 2])", true, false),
        ("[1]] ; [2;", true, false),
        ("f(1; 2)", false, true),
        ("[f(1; 2)]", false, true),
        ("f(1)) ; (2;", false, true),
        ("`a;b`", true, true),
        ("f\"a;{b}\"", true, true),
        ("\"a${g(1; 2)}b\"", true, true),
        ("{a: 1; b: 2}", false, false),
        ("[{a: 1; b: 2}]", false, false),
        ("f({a: 1; b: 2})", false, false),
        ("x = 1; y = 2", false, false),
        ("\"a;b\"", false, false),
        ("f(1] ; 2)", false, false),
        ("[1) ; 2]", false, false),
        ("", false, false),
    ] {
        let parser = Parser::new(tokenize(source).unwrap());
        assert_eq!(parser.mentions_rows(), list, "{source}");
        assert_eq!(parser.mentions_argument_rows(), argument, "{source}");
    }
}

#[test]
fn only_a_name_chain_reads_rows() {
    for source in [
        "f",
        "Edge",
        "this",
        "self",
        "$Order",
        "Math.max",
        "this.add",
        "self.add",
        "$Order.items.push",
        "a.b.c.d",
        "a.new",
        "(a.b)",
    ] {
        let callee = parse_expression(source).unwrap();
        assert!(names_chain(&callee), "{source}");
    }
    for source in [
        "f(1)",
        "make().add",
        "xs[0]",
        "xs[0].m",
        "xs[1:]",
        "f@1",
        "f@previous.m",
        "[f]",
        "{a: f}",
        "x -> x",
        "1",
        "\"f\"",
        "`f`",
        "super(1)",
        "f(1).g",
        "(f(1))",
        "a ?? b",
        "-a",
        "!a.b",
        "a.b(1).c.d",
    ] {
        let callee = parse_expression(source).unwrap();
        assert!(!names_chain(&callee), "{source}");
    }
}

#[test]
fn a_row_ends_an_argument_at_a_semicolon_and_a_call_does_not() {
    for list in [ArgumentList::Call, ArgumentList::Row] {
        assert!(list.ends_argument(&Token::Comma));
        assert!(list.ends_argument(&Token::RightParen));
        for source in ["]", "}", "x", "1", ".", ":", "=", "+", ">", "(", "[", "{"] {
            let token = &tokenize(source).unwrap()[0].token;
            assert!(!list.ends_argument(token), "{list:?} {source}");
        }
        for token in [Token::Newline, Token::Indent, Token::Dedent, Token::Eof] {
            assert!(!list.ends_argument(&token), "{list:?} {token:?}");
        }
    }
    assert!(ArgumentList::Row.ends_argument(&Token::Semicolon));
    assert!(!ArgumentList::Call.ends_argument(&Token::Semicolon));
}

#[test]
fn a_selector_ends_at_a_semicolon_only_in_a_row() {
    for (source, length, call, row) in [
        (".a, 1", 1, true, true),
        (".a)", 1, true, true),
        (".a.b)", 2, true, true),
        (".a; .b)", 1, false, true),
        (".a.b; .c)", 2, false, true),
        (".a + 1)", 1, false, false),
        (".a ]", 1, false, false),
        ("1, 2", 0, false, false),
        ("; .a)", 0, false, false),
    ] {
        for run in EARLIER_RUNS.into_iter().chain([Run::ARGUMENT_ROWED]) {
            let parser = parser(source, run);
            assert_eq!(
                parser.starts_selector(length, ArgumentList::Call),
                call,
                "{source}"
            );
            assert_eq!(
                parser.starts_selector(length, ArgumentList::Row),
                row,
                "{source}"
            );
        }
    }
    let long = format!("{})", ".a".repeat(MAX_CHAIN));
    for list in [ArgumentList::Call, ArgumentList::Row] {
        assert!(parser(&long, Run::ACCEPTED).starts_selector(MAX_CHAIN, list));
    }
}

#[test]
fn the_section_gate_counts_a_semicolon_only_in_the_argument_row_run() {
    for operator in SECTION_OPERATORS {
        let source = format!("f(1; {operator} 2)");
        for run in EARLIER_RUNS {
            assert!(!parser(&source, run).mentions_sections(), "{source}");
        }
        assert!(
            parser(&source, Run::ARGUMENT_ROWED).mentions_sections(),
            "{source}"
        );
    }
    for source in [
        "f(> 1)",
        "f(1, > 1)",
        "f(1; > 1)",
        "f(1;\n    > 1)",
        "x = 1; > 2",
        "f(1; - 2)",
        "f(1; ! 2)",
        "f(1;; < 2)",
        "f(.a; == 2)",
        "`${f(1; > 2)}`",
        "\"a;b\" > 1",
        "f(1 > 2; 3)",
        "[1; > 2]",
        "{a: 1; b: > 2}",
        "",
    ] {
        let accepted = accepted_section_gate(source);
        for run in EARLIER_RUNS {
            assert_eq!(
                parser(source, run).mentions_sections(),
                accepted,
                "{source}"
            );
        }
        let semicolon = tokenize(source).unwrap().windows(2).any(|pair| {
            pair[0].token == Token::Semicolon
                && SECTION_OPERATORS
                    .iter()
                    .any(|operator| tokenize(operator).unwrap()[0].token == pair[1].token)
        });
        assert_eq!(
            parser(source, Run::ARGUMENT_ROWED).mentions_sections(),
            accepted || semicolon,
            "{source}"
        );
    }
}

#[test]
fn the_argument_row_run_reads_what_the_path_group_run_reads_and_rows() {
    for run in EARLIER_RUNS {
        assert_eq!(run.argument_rows, ArgumentRows::Accepted);
        for token in [Token::LeftParen, Token::Comma] {
            assert!(parser("", run).opens_argument(&token));
        }
        assert!(!parser("", run).opens_argument(&Token::Semicolon));
    }
    assert_eq!(
        Run::ARGUMENT_ROWED,
        Run {
            argument_rows: ArgumentRows::Read,
            ..Run::PATH_GROUPED
        }
    );
    let rowed = parser("", Run::ARGUMENT_ROWED);
    for token in [Token::LeftParen, Token::Comma, Token::Semicolon] {
        assert!(rowed.opens_argument(&token), "{token:?}");
    }
    for token in [
        Token::RightParen,
        Token::LeftBracket,
        Token::Colon,
        Token::Newline,
        Token::Eof,
    ] {
        assert!(!rowed.opens_argument(&token), "{token:?}");
    }
}

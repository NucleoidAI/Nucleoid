mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::Runtime;
use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token, tokenize};
use nucleoid::lang::ast::{Stmt, parse, parse_expression, parse_program};
use serde::Deserialize;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid reads several named arguments without commas between them",
    "Nucleoid reads named arguments after a positional one without commas",
    "Nucleoid rolls back an instance built with named arguments when a label repeats",
];
const REFERENCE_TITLE: &str = "Nucleoid separates named arguments by spaces or line breaks";
const README_TITLE: &str = "Named arguments describe each room without commas";
const EXAMPLES_TITLE: &str = "Named arguments keep a reading list without commas";

const NOTE: &str = "log = []\ndef note(x):\n    log.push(x)\n    return x\n";
const STOP: &str = "def stop(x):\n    throw x\n";

struct Counterpart {
    title: &'static str,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        before: 92,
        after: 88,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        before: 72,
        after: 70,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        before: 72,
        after: 69,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        before: 57,
        after: 55,
    },
    Counterpart {
        title: README_TITLE,
        before: 63,
        after: 61,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        before: 57,
        after: 55,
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

fn interpolations(raw: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut start = 0;
    while let Some(open) = raw[start..].find("${") {
        let begin = start + open + 2;
        let mut depth = 0_usize;
        let mut end = raw.len();
        for (index, character) in raw[begin..].char_indices() {
            match character {
                '{' => depth += 1,
                '}' if depth == 0 => {
                    end = begin + index;
                    break;
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        found.push((begin, &raw[begin..end]));
        start = (end + 1).min(raw.len());
    }
    found
}

fn spanned(source: &str) -> Vec<Spanned> {
    tokenize(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn tokens(source: &str) -> Vec<Token> {
    let mut found = Vec::new();
    for spanned in spanned(source) {
        if let Token::Template(raw) = &spanned.token {
            for (_, interpolation) in interpolations(raw) {
                found.push(Token::Newline);
                found.extend(tokens(interpolation));
                found.push(Token::Newline);
            }
        }
        found.push(spanned.token);
    }
    found
}

fn ends_operand(token: &Token) -> bool {
    match token {
        Token::Identifier(name) => name != "is",
        Token::ClassRef(_)
        | Token::Number(_)
        | Token::VersionIndex(_)
        | Token::Str(_)
        | Token::Template(_)
        | Token::Regex(_)
        | Token::RightParen
        | Token::RightBracket
        | Token::RightBrace
        | Token::Keyword(Keyword::True | Keyword::False | Keyword::Null | Keyword::This) => true,
        _ => false,
    }
}

fn opens_label_call(tokens: &[Spanned], index: usize) -> bool {
    let before = |back: usize| {
        index
            .checked_sub(back)
            .and_then(|at| tokens.get(at))
            .map(|spanned| &spanned.token)
    };
    let operand_before = |back: usize| before(back).is_some_and(ends_operand);
    match before(1) {
        Some(Token::Keyword(Keyword::Super)) => true,
        Some(Token::Identifier(_)) => match before(2) {
            Some(
                Token::Dot | Token::Keyword(Keyword::Def | Keyword::Class | Keyword::Function),
            ) => false,
            Some(Token::At) => !operand_before(3),
            _ => true,
        },
        Some(Token::RightParen) => {
            matches!(before(2), Some(Token::Identifier(_)))
                && before(3) == Some(&Token::LeftParen)
                && !operand_before(4)
        }
        _ => false,
    }
}

struct Frame {
    label_call: bool,
    previous: Option<Token>,
    named: bool,
}

fn comma_free_boundaries(tokens: &[Spanned]) -> Vec<usize> {
    let mut frames: Vec<Frame> = Vec::new();
    let mut found = Vec::new();
    for (index, spanned) in tokens.iter().enumerate() {
        let token = &spanned.token;
        let starts_named = matches!(token, Token::Identifier(_))
            && tokens.get(index + 1).map(|next| &next.token) == Some(&Token::Assign);
        if let Some(frame) = frames.last_mut().filter(|frame| frame.label_call) {
            let opens_argument = matches!(frame.previous, None | Some(Token::Comma));
            if opens_argument {
                frame.named = starts_named;
            } else if starts_named
                && frame.named
                && frame.previous.as_ref().is_some_and(ends_operand)
            {
                found.push(index);
            }
        }
        match token {
            Token::LeftParen | Token::LeftBracket | Token::LeftBrace => {
                let label_call = *token == Token::LeftParen && opens_label_call(tokens, index);
                if let Some(frame) = frames.last_mut() {
                    frame.previous = Some(token.clone());
                }
                frames.push(Frame {
                    label_call,
                    previous: None,
                    named: false,
                });
            }
            Token::RightParen | Token::RightBracket | Token::RightBrace => {
                frames.pop();
                if let Some(frame) = frames.last_mut() {
                    frame.previous = Some(token.clone());
                }
            }
            _ => {
                if let Some(frame) = frames.last_mut() {
                    frame.previous = Some(token.clone());
                }
            }
        }
    }
    found
}

fn byte_offset(source: &str, line: usize, column: usize) -> usize {
    let mut start = 0;
    for (number, text) in source.split('\n').enumerate() {
        if number + 1 == line {
            return start
                + text
                    .char_indices()
                    .nth(column - 1)
                    .map_or(text.len(), |(at, _)| at);
        }
        start += text.len() + 1;
    }
    source.len()
}

fn comma_offsets(source: &str) -> Vec<usize> {
    let tokens = spanned(source);
    let mut offsets = Vec::new();
    for index in comma_free_boundaries(&tokens) {
        let position = tokens[index].position;
        let at = byte_offset(source, position.line, position.column);
        offsets.push(source[..at].trim_end().len());
    }
    for spanned in &tokens {
        if let Token::Template(raw) = &spanned.token {
            let opening = byte_offset(source, spanned.position.line, spanned.position.column) + 1;
            for (start, interpolation) in interpolations(raw) {
                for inner in comma_offsets(interpolation) {
                    offsets.push(opening + start + inner);
                }
            }
        }
    }
    offsets.sort_unstable();
    offsets
}

fn writes_comma_free(source: &str) -> bool {
    !comma_offsets(source).is_empty()
}

fn comma_spelling(source: &str) -> String {
    let mut spelled = source.to_string();
    for at in comma_offsets(source).into_iter().rev() {
        spelled.insert(at, ',');
    }
    spelled
}

fn calls_member(source: &str, names: &[&str]) -> bool {
    tokens(source).windows(3).any(|window| {
        matches!(
            window,
            [Token::Dot, Token::Identifier(name), Token::LeftParen] if names.contains(&name.as_str())
        )
    })
}

fn starts_statement(previous: Option<&Token>) -> bool {
    matches!(
        previous,
        None | Some(
            Token::Newline
                | Token::Semicolon
                | Token::Indent
                | Token::Dedent
                | Token::Colon
                | Token::LeftBrace
        )
    )
}

fn header_length(tokens: &[Token]) -> Option<usize> {
    match tokens {
        [
            Token::Identifier(_),
            Token::Comma,
            Token::Identifier(_),
            Token::Keyword(Keyword::In | Keyword::Of),
            ..,
        ] => Some(4),
        [
            Token::Identifier(_),
            Token::Keyword(Keyword::In | Keyword::Of),
            ..,
        ] => Some(2),
        _ => None,
    }
}

fn guarded_header(tokens: &[Token]) -> bool {
    let Some(names) = header_length(tokens) else {
        return false;
    };
    let mut depth = 0_usize;
    let mut conditionals = 0_usize;
    let mut ifs = 0_usize;
    let mut elses = 0_usize;
    for token in &tokens[names..] {
        match token {
            Token::LeftParen | Token::LeftBracket | Token::LeftBrace => depth += 1,
            Token::RightParen | Token::RightBracket | Token::RightBrace if depth == 0 => break,
            Token::RightParen | Token::RightBracket | Token::RightBrace => depth -= 1,
            Token::Question if depth == 0 => conditionals += 1,
            Token::Colon if depth == 0 && conditionals > 0 => conditionals -= 1,
            Token::Colon
            | Token::Newline
            | Token::Semicolon
            | Token::Indent
            | Token::Dedent
            | Token::Eof
                if depth == 0 =>
            {
                break;
            }
            Token::Keyword(Keyword::If) if depth == 0 => ifs += 1,
            Token::Keyword(Keyword::Else) if depth == 0 => elses += 1,
            _ => {}
        }
    }
    ifs > elses
}

fn writes_guard(source: &str) -> bool {
    let tokens = tokens(source);
    tokens.iter().enumerate().any(|(index, token)| {
        *token == Token::Keyword(Keyword::For)
            && starts_statement(
                index
                    .checked_sub(1)
                    .and_then(|previous| tokens.get(previous)),
            )
            && guarded_header(&tokens[index + 1..])
    })
}

fn lexer_tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn same_tree(free: &str) -> String {
    let spelled = comma_spelling(free);
    assert!(writes_comma_free(free), "{free}");
    assert!(!writes_comma_free(&spelled), "{spelled}");
    assert_eq!(tree(free), tree(&spelled), "{free}");
    spelled
}

fn evaluation(source: &str) -> Result<String, String> {
    let mut runtime = Runtime::new();
    let value = runtime.run(source).map_err(|error| error.to_string())?;
    assert!(runtime.take_assertions().is_empty(), "{source}");
    assert_eq!(
        runtime.assertions_run(),
        common::assertions::protected_assertions(&tree(source)).len(),
        "{source}"
    );
    Ok(runtime.serialize_json(&value).unwrap())
}

fn failure(source: &str) -> String {
    Runtime::new()
        .run(source)
        .expect_err("the program raises an error")
        .to_string()
}

fn outcome(source: &str) -> String {
    evaluation(source).unwrap_or_else(|error| error)
}

fn same_run(free: &str) -> String {
    let spelled = same_tree(free);
    let written = outcome(free);
    assert_eq!(written, outcome(&spelled), "{free}");
    written
}

fn syntax_error(source: &str) -> String {
    parse(source)
        .expect_err("the program does not parse")
        .to_string()
}

fn run_checked(case: &common::Case, assertions: usize) -> String {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    runtime.serialize_json(&value).unwrap()
}

#[test]
fn only_the_new_cases_write_comma_free_named_arguments_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_comma_free(&case.source), new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        run_checked(case, count);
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
    assert_eq!(written, 6);
    assert_eq!(assertions, 10);
    assert_eq!(cases, 1659);
}

#[test]
fn every_new_case_parses_and_runs_as_its_comma_spelling() {
    let documents = documents();
    for counterpart in &COUNTERPARTS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == counterpart.title)
            .unwrap_or_else(|| panic!("{} is in its document", counterpart.title));
        let spelled = same_tree(&case.source);
        assert_eq!(
            lexer_tokens(&case.source),
            counterpart.after,
            "{}",
            counterpart.title
        );
        assert_eq!(
            lexer_tokens(&spelled),
            counterpart.before,
            "{}",
            counterpart.title
        );
        let assertions = common::assertions::protected_assertions(&tree(&case.source)).len();
        let comma = common::Case {
            title: case.title.clone(),
            source: spelled,
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions),
            run_checked(&comma, assertions),
            "{}",
            counterpart.title
        );
    }
}

#[test]
fn the_audit_finds_every_comma_free_boundary_and_nothing_else() {
    for (source, spelled) in [
        ("P(a=1 b=2)", "P(a=1, b=2)"),
        ("P(a=1 b=2 c=3)", "P(a=1, b=2, c=3)"),
        ("P(a=1, b=2 c=3,)", "P(a=1, b=2, c=3,)"),
        ("P(\n    a=1\n    b=2\n)", "P(\n    a=1,\n    b=2\n)"),
        ("new P(a=x b=y)", "new P(a=x, b=y)"),
        ("super(a=1 b=f(2))", "super(a=1, b=f(2))"),
        ("(P)(a=1 b=[1])", "(P)(a=1, b=[1])"),
        ("x is @P(a=1 b=2)", "x is @P(a=1, b=2)"),
        ("x is P(a=RED b=GREEN)", "x is P(a=RED, b=GREEN)"),
        ("P(1, a=2 b=3)", "P(1, a=2, b=3)"),
        ("N(p=P(a=1 b=2) c=3)", "N(p=P(a=1, b=2), c=3)"),
        ("P(f=x -> x b={k: 1})", "P(f=x -> x, b={k: 1})"),
        ("o.m(P(a=1 b=2))", "o.m(P(a=1, b=2))"),
        ("[P(a=\"s\" b=true)]", "[P(a=\"s\", b=true)]"),
        ("t = `${P(a=1 b=2).a}`", "t = `${P(a=1, b=2).a}`"),
    ] {
        assert!(writes_comma_free(source), "{source}");
        assert_eq!(comma_spelling(source), spelled, "{source}");
        assert!(!writes_comma_free(spelled), "{spelled}");
    }
    for source in [
        "P(a=1, b=2)",
        "P(a = b = 2)",
        "P(a=1 2)",
        "P(1 b=2)",
        "P((b=2) a=1)",
        "P(a=1 b==2)",
        "P(a=1 b+=2)",
        "P(a=1 b.c=2)",
        "o.m(a=1 b=2)",
        "f()(a=1 b=2)",
        "fs[0](a=1 b=2)",
        "$P(a=1 b=2)",
        "x@previous(a=1 b=2)",
        "def f(a=1 b=2): return a",
        "class P(a=1 b=2)",
        "function f(a=1 b=2) { return a }",
        "x = (a = 1 b = 2)",
        "{a: 1 b: 2}",
        "[a=1 b=2]",
        "\"P(a=1 b=2)\"",
        "# P(a=1 b=2)\nx = 1",
        "`P(a=1 b=2)`",
    ] {
        assert!(!writes_comma_free(source), "{source}");
    }
}

#[test]
fn the_new_cases_stand_after_nuc_174_and_before_nuc_157() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own) in [
        (&spec, &SPEC_TITLES[..]),
        (&reference, &[REFERENCE_TITLE][..]),
        (&readme, &[README_TITLE][..]),
        (&examples, &[EXAMPLES_TITLE][..]),
    ] {
        let positions: Vec<usize> = own
            .iter()
            .map(|title| {
                cases
                    .iter()
                    .position(|case| case.title == *title)
                    .unwrap_or_else(|| panic!("{title} is in its document"))
            })
            .collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "{}",
            own[0]
        );
        let guards = cases
            .iter()
            .rposition(|case| writes_guard(&case.source))
            .expect("the cases of NUC 174 stand in every document");
        let padding = cases
            .iter()
            .position(|case| calls_member(&case.source, &["rjust", "ljust", "PadLeft", "PadRight"]))
            .expect("the cases of NUC 157 stand in every document");
        assert!(guards < positions[0], "{}", own[0]);
        assert!(positions[positions.len() - 1] < padding, "{}", own[0]);
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Comma-free named arguments\n\n```\n")
        .expect("the language reference documents comma-free named arguments");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("17"));
    for line in [
        "[NUC 175](nuc-0175.md)",
        "instance = Name(param=a extra=b)       a named argument needs no comma after a named argument (NUC 175)",
        "[comma-free named argument contract](../nucleoid.spec.md#comma-free-named-arguments)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    assert!(include_str!("../FEATURES.md").contains("[NUC 175](docs/nuc-0175.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 175](nuc-0175.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Comma-free named arguments\n")
        .expect("the specification states comma-free named arguments");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/comma_free_named_arguments.rs`"));
    assert!(contract.contains("[NUC 175](docs/nuc-0175.md)"));
}

#[test]
fn every_label_call_builds_the_tree_of_its_comma_spelling() {
    for free in [
        "class P\nP(a=1 b=2)",
        "class P\nP(a=1 b=\"x\" c=true d=null)",
        "class P\nP(a=1, b=2 c=3)",
        "class P\nP(a=1 b=2,)",
        "class P\nP(\n    a=1\n    b=2\n    c=3\n)",
        "class P\nP(a=1\n  b=2, c=3\n  d=4)",
        "class P\np = new P(a=1 b=2)",
        "class P\np = (P)(a=1 b=2)",
        "class P\np = new (P)(a=1 b=2)",
        "class P\nx is @P(a=1 b=2)",
        "class P\nlight is P(color=RED parts=[GREEN] level=2)",
        "class B\nclass K extends B:\n    super(a=1 b=2)",
        "class P\nN = P\nP(a=N(b=1 c=2) d=[P(e=1 f=2)])",
        "class P\nx = 2\nP(a=x b=x + 1 c=-x d=x > 1 e=x ? 1 : 2 f=x if x else 0)",
        "class P\nP(a=(1 + 2) b=[1, 2] c={k: 1 v: 2} d=f(1, 2) e=o.k)",
        "class P\nP(f=x -> x * 2 g=(a, b) => a + b h=lambda y: y i=`t ${1}`)",
        "class P\nP(a=b=1 c=2)",
        "class P\nP(a=(b=1) c=2)",
        "class P\nP(a=every P b=2)",
        "class P\ndef make(n): return P(a=n b=n + 1)",
        "class P\nf = n => P(a=n b=n)",
        "class P\ng = function() { return P(a=1 b=2) }",
        "class P\nif true: P(a=1 b=2)",
        "class P\ntry: P(a=1 b=2) catch: 0",
        "class P\nr = suppose: P(a=1 b=2)",
        "class P\nclass Q\n$Q.p = P(a=$Q.x b=2)",
        "class P\nclass K:\n    def make(): return P(a=1 b=2)",
        "class P\nt = `${P(a=1 b=2).a}`",
        "def f(a, b): return a\nf(a=1 b=2)",
        "assert(a=1 b=1)",
    ] {
        same_tree(free);
    }
    let call = parse_expression("Pair(b=2 a=1)").unwrap();
    assert_eq!(call, parse_expression("Pair(b=2, a=1)").unwrap());
    assert_eq!(call.to_string(), "Pair(b=2,a=1)");
    assert_eq!(
        parse_expression("super(b=2 a=1)").unwrap(),
        parse_expression("super(b=2, a=1)").unwrap()
    );
    let many: Vec<String> = (0..200).map(|index| format!("a{index}={index}")).collect();
    let long = format!("class P\nP({})", many.join(" "));
    assert_eq!(
        tree(&long),
        tree(&format!("class P\nP({})", many.join(", ")))
    );
}

#[test]
fn named_arguments_bind_as_their_comma_spelling_binds() {
    for (free, expected) in [
        (
            "class P\np = P(a=1 b=2 c=\"x\")\n[p.a, p.b, p.c]",
            "[1.0,2.0,\"x\"]",
        ),
        ("class Q(a, b):\n    this.s = a - b\nQ(b=1 a=5).s", "4.0"),
        (
            "class R(this.a, this.b)\nr = R(b=1 a=5)\n[r.a, r.b]",
            "[5.0,1.0]",
        ),
        (
            "class T(a, b = 2, c = 3):\n    this.s = [a, b, c]\nT(c=9 a=1).s",
            "[1.0,2.0,9.0]",
        ),
        (
            "class T(a, b, c):\n    this.s = [a, b, c]\nT(1, c=3 b=2).s",
            "[1.0,2.0,3.0]",
        ),
        (
            "class Shape(kind):\n    this.kind = kind\ns = Shape(\"box\", color=\"red\" size=3)\n[s.kind, s.color, s.size]",
            "[\"box\",\"red\",3.0]",
        ),
        (
            "class P\np = new P(a=1 b=2)\n[p.a, p.b, P.length]",
            "[1.0,2.0,1.0]",
        ),
        (
            "class Base(a, b):\n    this.s = a - b\nclass Kid(x) extends Base:\n    super(b=1 a=x)\nKid(5).s",
            "4.0",
        ),
        (
            "class Shape\nclass Square(side) extends Shape:\n    super(w=side h=side)\nt = Square(3)\n[t.w, t.h]",
            "[3.0,3.0]",
        ),
        (
            "def f(a, b): return a - b\nr = f(a=5 b=1)\n[r, a, b]",
            "[4.0,5.0,1.0]",
        ),
        (
            "def f(a, b): return a - b\nr = f(b=5 a=1)\n[r, a, b]",
            "[4.0,1.0,5.0]",
        ),
        (
            "class Light\nlamp is Light(color=RED parts=[GREEN] level=2)\n[lamp.color, lamp.parts, lamp.level]",
            "[\"RED\",[\"GREEN\"],2.0]",
        ),
        ("class P\np = P(id=\"q\" a=1)\n[p.id, p.a]", "[\"q\",1.0]"),
    ] {
        assert_eq!(same_run(free), expected, "{free}");
    }
}

#[test]
fn other_boundaries_keep_their_commas_and_their_errors() {
    for (source, error) in [
        (
            "def take(a, b): return a + b\ntake(1 2)",
            "Expected ')' but found number 2",
        ),
        (
            "def f(a, b): return a\nf(a b)",
            "Expected ')' but found identifier 'b'",
        ),
        (
            "def f(left right) => left",
            "Expected ')' but found identifier 'right'",
        ),
        ("[1 2]", "Expected ']' but found number 2"),
        ("x = (a = 1 b = 2)", "Expected ')' but found identifier 'b'"),
        (
            "class P\nP(a=big red)",
            "Expected ')' but found identifier 'red'",
        ),
        (
            "class P\nP((b=2) a=1)",
            "Expected ')' but found identifier 'a'",
        ),
        (
            "class S:\n    def m(a, b): return a - b\nS().m(b=1 a=5)",
            "Expected ')' but found identifier 'a'",
        ),
        (
            "o = {m: x -> x}\no.m(a=1 b=2)",
            "Expected ')' but found identifier 'b'",
        ),
        (
            "def f(): return 1\nf()(a=1 b=2)",
            "Expected ')' but found identifier 'b'",
        ),
        (
            "class P\nfs = [P]\nfs[0](a=1 b=2)",
            "Expected ')' but found identifier 'b'",
        ),
        (
            "class P\n$P(a=1 b=2)",
            "Expected ')' but found identifier 'b'",
        ),
        (
            "ns = {P: 1}\nnew ns.P(a=1 b=2)",
            "Expected ')' but found identifier 'b'",
        ),
        (
            "def f(g, b): return g(5)\nf(> 4 b=2)",
            "Expected ')' but found identifier 'b'",
        ),
        (
            "f = x => x\nf(enum Status: A, B)",
            "Expected ')' but found identifier 'Status'",
        ),
        (
            "x = (suppose a = 2: a)",
            "Expected ')' but found identifier 'a'",
        ),
    ] {
        let found = syntax_error(source);
        assert!(
            found.starts_with(&format!("SyntaxError: {error}")),
            "{source}: {found}"
        );
    }
    for (source, expected) in [
        ("o = {a: 1 b: 2}\no.b", "2.0"),
        ("class P\nb = 5\np = P(a=1 -b)\np.a", "-4.0"),
        (
            "def legacy(a, b): return [a, b]\nlegacy((b=2), (a=1))",
            "[2.0,1.0]",
        ),
        ("class P\np = P(a=1 > 2)\n[p.a]", "[false]"),
        ("class P\np = P(a=1 .b)\n[p.a]", "[null]"),
        (
            "class S:\n    def m(a, b): return a - b\nS().m(b=1, a=5)",
            "-4.0",
        ),
        ("class P\n`${P(a=1, b=2).a}`", "\"1\""),
    ] {
        assert!(!writes_comma_free(source), "{source}");
        assert_eq!(outcome(source), expected, "{source}");
    }
}

#[test]
fn malformed_comma_free_calls_report_where_the_parser_stops() {
    for (source, error) in [
        (
            "class P\nP(a=1 2)\n",
            "SyntaxError: Expected ')' but found number 2 (line 2, column 7)",
        ),
        (
            "class P\nP(a=1 b)\n",
            "SyntaxError: Expected ')' but found identifier 'b' (line 2, column 7)",
        ),
        (
            "class P\nP(1 b=2)\n",
            "SyntaxError: Expected ')' but found identifier 'b' (line 2, column 5)",
        ),
        (
            "class P\nb = 2\nP(a=1 b==2)\n",
            "SyntaxError: Expected ')' but found identifier 'b' (line 3, column 7)",
        ),
        (
            "class P\nb = {c: 1}\nP(a=1 b.c=2)\n",
            "SyntaxError: Expected ')' but found identifier 'b' (line 3, column 7)",
        ),
        (
            "class P\nb = 1\nP(a=1 b+=2)\n",
            "SyntaxError: Expected ')' but found identifier 'b' (line 3, column 7)",
        ),
        (
            "class S:\n    def m(a, b): return a - b\nS().m(b=1 a=5)\n",
            "SyntaxError: Expected ')' but found identifier 'a' (line 3, column 11)",
        ),
        (
            "class P\nP(a=1 b=)\n",
            "SyntaxError: Unexpected ')' (line 2, column 9)",
        ),
        (
            "class P\nP(a=1 b=,)\n",
            "SyntaxError: Unexpected ',' (line 2, column 10)",
        ),
        (
            "class P\nP(a=1 b=2 3)\n",
            "SyntaxError: Expected ')' but found number 3 (line 2, column 11)",
        ),
        (
            "class P\nP(a=1 b=2 c)\n",
            "SyntaxError: Expected ')' but found identifier 'c' (line 2, column 11)",
        ),
        (
            "class P\nP(a=1 b=2 c+=3)\n",
            "SyntaxError: Expected ')' but found identifier 'c' (line 2, column 11)",
        ),
        (
            "class P\nP(a=1 b=2\n",
            "SyntaxError: Expected ')' but found end of input (line 3, column 1)",
        ),
        (
            "class P\nP(a=1 b=\n",
            "SyntaxError: Unexpected end of input (line 3, column 1)",
        ),
        (
            "class P\nP(\n    a=1\n    b=\n)\n",
            "SyntaxError: Unexpected ')' (line 5, column 1)",
        ),
        (
            "class B\nclass K extends B:\n    super(a=1 b=)\n",
            "SyntaxError: Unexpected ')' (line 3, column 17)",
        ),
        (
            "class P\nnew P(a=1 b=)\n",
            "SyntaxError: Unexpected ')' (line 2, column 13)",
        ),
    ] {
        assert_eq!(failure(source), error, "{source}");
        assert_eq!(syntax_error(source), error, "{source}");
    }
    for (source, error) in [
        (
            "class P\nP(a=1 a=2)",
            "TypeError: Duplicate constructor argument 'a' for P",
        ),
        (
            "class P\nP(a=1 b=2, 3)",
            "TypeError: Positional constructor argument after named arguments for P",
        ),
        (
            "class P\nP(a=1 value=2)",
            "TypeError: Cannot use 'value' as a property",
        ),
    ] {
        let spelled = same_tree(source);
        let found = failure(source);
        assert!(found.starts_with(error), "{source}: {found}");
        assert_eq!(found, failure(&spelled), "{source}");
    }
}

#[test]
fn every_parse_pass_reads_comma_free_named_arguments() {
    for free in [
        "class P\nn = 1\nok = (n is 1)\nP(a=ok b=2)",
        "class P\nlamp is P(color=RED level=2)",
        "class P\nxs = [n for n in [1]]\nP(a=xs b=2)",
        "class P\no = {q: 1}\no.p = .q + P(a=1 b=2).a",
        "class P\nclass K:\n    def m(self): return P(a=1 b=2)",
        "class P\nys = [1, 2].filter(> 1)\nP(a=ys b=2)",
        "class P\nxs = [1\n2]\nP(a=xs b=2)",
        "class P\nxs = 1..<3\nP(a=xs b=2)",
        "class P\no = {w 3}\nP(a=o b=2)",
        "class P\nok = `${n is 1}`\nP(a=ok b=2)",
    ] {
        same_tree(free);
    }
    for (free, expected) in [
        (
            "class P\nn = 1\nok = (n is 1)\np = P(a=ok b=2)\n[p.a, p.b]",
            "[true,2.0]",
        ),
        (
            "class P\nxs = [1\n2]\np = P(a=xs b=3)\n[p.a, p.b]",
            "[[1.0,2.0],3.0]",
        ),
        (
            "class P\nys = [1, 2, 3].filter(> 1)\np = P(a=ys b=1)\n[p.a, p.b]",
            "[[2.0,3.0],1.0]",
        ),
        (
            "class P\nxs = 1..<3\np = P(a=xs b=[n for n in xs])\n[p.a, p.b]",
            "[[1.0,2.0],[1.0,2.0]]",
        ),
        ("class P\no = {q: 1}\no.p = .q + P(a=1 b=2).a\no.p", "2.0"),
        ("class P\np = P(a=1 is=2)\n[p.a, p.is]", "[1.0,2.0]"),
    ] {
        assert_eq!(same_run(free), expected, "{free}");
    }
}

#[test]
fn values_run_once_in_source_order_after_the_binding_is_validated() {
    for (free, expected) in [
        (
            format!("{NOTE}class Q(a, b):\n    this.s = a - b\n[Q(b=note(1) a=note(5)).s, log]"),
            "[4.0,[1.0,5.0]]",
        ),
        (
            format!(
                "{NOTE}{STOP}class P\ntry: P(a=stop(1) a=note(2)) catch: assert: error, TypeError(\"Duplicate constructor argument 'a' for P\")\n[log, P.length]"
            ),
            "[[],0.0]",
        ),
        (
            format!("{NOTE}class P\n[P(a=note(1) b=note(2) c=note(3)).c, log]"),
            "[3.0,[1.0,2.0,3.0]]",
        ),
        (
            format!(
                "{NOTE}class P\ntry: P(a=note(1) value=note(2)) catch: assert: error, TypeError(\"Cannot use 'value' as a property\")\n[log, P.length]"
            ),
            "[[],0.0]",
        ),
        (
            format!(
                "{NOTE}{STOP}class P\ntry: P(value=note(1) a=stop(2)) catch: assert: error, 2\n[log, P.length]"
            ),
            "[[],0.0]",
        ),
        (
            format!(
                "{NOTE}{STOP}class P\ntry: P(a=stop(1) b=note(2), note(3)) catch: assert: error, TypeError(\"Positional constructor argument after named arguments for P\")\n[log, P.length]"
            ),
            "[[],0.0]",
        ),
    ] {
        assert_eq!(same_run(&free), expected, "{free}");
    }
}

#[test]
fn failed_statements_and_suppositions_roll_back_comma_free_constructions() {
    for (free, expected) in [
        (
            "class Stay\nStay(nights=2 rate=40)\nbill = Stay.sum(stay -> stay.nights * stay.rate)\ntry: Stay(nights=3 rate=50); assert: bill, 230; throw \"stop\" catch: 0\n[bill, Stay.length]",
            "[80.0,1.0]",
        ),
        (
            "class Room\n$Room.cold = $Room.temp < $Room.target\nden = Room(temp=18 target=20)\nRoom(temp=25 target=20)\ncold = Room.count(room -> room.cold)\nassert: cold, 1\nden.temp = 22\n[cold, den.cold]",
            "[0.0,false]",
        ),
        (
            "class Part\nPart(qty=2 cost=3)\nstock = Part.sum(part -> part.qty * part.cost)\nmore = suppose: Part(qty=1 cost=9); stock\n[more, stock, Part.length]",
            "[15.0,6.0,1.0]",
        ),
        (
            "class Part\nn = 2\np = Part(qty=n cost=3)\nn = 5\n[p.qty, Part.length]",
            "[2.0,1.0]",
        ),
    ] {
        assert_eq!(same_run(free), expected, "{free}");
    }
    let why = same_run(
        "class Part\nn = 2\np = Part(qty=n cost=3)\ntotal = Part.sum(part -> part.qty * part.cost)\ntotal |> why",
    );
    assert!(why.contains("\"rule\":\"$Part.cost = cost\""), "{why}");
}

#[test]
fn parse_functions_templates_and_rendering_read_comma_free_named_arguments() {
    assert_eq!(
        parse_expression("P(a=1 b=2)").unwrap(),
        parse_expression("P(a=1, b=2)").unwrap()
    );
    assert_eq!(
        parse_expression("1 if P(a=1 b=2) else 2").unwrap(),
        parse_expression("1 if P(a=1, b=2) else 2").unwrap()
    );
    for (free, spelled) in [
        ("1 if P(a=1 b=2) else )", "1 if P(a=1, b=2) else )"),
        ("1 if P(a=1 b=2) else", "1 if P(a=1, b=2) else"),
    ] {
        let free = parse_expression(free).unwrap_err().to_string();
        let spelled = parse_expression(spelled).unwrap_err().to_string();
        let (message, _) = free.split_once(" (line").unwrap();
        assert!(spelled.starts_with(message), "{free} {spelled}");
    }
    assert_eq!(
        parse_expression("x P(a=1 b=2)").unwrap(),
        parse_expression("x").unwrap()
    );
    assert_eq!(
        parse_program("class P\nP(a=1 b=2)").unwrap().statements,
        parse_program("class P\nP(a=1, b=2)").unwrap().statements
    );
    assert_eq!(
        parse_expression("Pair(b=2 a=1)").unwrap().to_string(),
        "Pair(b=2,a=1)"
    );
    assert_eq!(
        parse_expression("super(a=1 b=2)").unwrap().to_string(),
        parse_expression("super(a=1, b=2)").unwrap().to_string()
    );
    assert_eq!(same_run("class P\nt = `${P(a=1 b=2).b}`\nt"), "\"2\"");
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.175.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-175-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        let spelled = same_tree(&record.code);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        assert!(count > 0, "{}", record.id);
        for source in [&record.code, &spelled] {
            run_checked(
                &common::Case {
                    title: record.id.clone(),
                    source: source.clone(),
                    expected: record.returns.clone(),
                },
                count,
            );
        }
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "nucleoid-comma-free-named-arguments-{label}-{}.nuc",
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
fn files_graphs_and_repl_sessions_read_comma_free_named_arguments() {
    let program = "class Part\nbolt = Part(qty=2 cost=3)\nstock = Part.sum(part -> part.qty * part.cost)\nPart(\n    qty=1\n    cost=5\n)\nbolt.qty = 4\n[stock, bolt.qty]";
    let spelled = same_tree(program);
    let file = SourceFile::new("file");
    for options in [
        &[][..],
        &["--json"][..],
        &["--graph"][..],
        &["--json", "--graph"][..],
    ] {
        let written = file.run(program, options);
        let accepted = file.run(&spelled, options);
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(written.stderr.is_empty(), "{options:?} {written:?}");
        assert_eq!(written.stdout, accepted.stdout, "{options:?}");
    }
    assert_eq!(
        String::from_utf8(file.run(program, &["--json"]).stdout).unwrap(),
        "[17.0,4.0]\n"
    );
    let failed = file.run("class P\nP(a=1 b=)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "SyntaxError: Unexpected ')' (line 2, column 9)\n"
    );
    let session =
        "class P\np = P(a=1 b=2)\np.b\nq = P(a=p.a c=p.b + 1)\nq.c\nP(a=1 b=)\nP.length\n.exit\n";
    let accepted_session =
        "class P\np = P(a=1, b=2)\np.b\nq = P(a=p.a, c=p.b + 1)\nq.c\nP(a=1 b=)\nP.length\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            assert_eq!(output.stderr, accepted.stderr, "{options:?}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Unexpected ')' (line 1, column 9)\n",
                "{options:?}"
            );
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "3.0\n2.0\n"
            } else {
                "3\n2\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
        }
    }
}

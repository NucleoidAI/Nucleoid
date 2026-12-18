mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token, tokenize};
use nucleoid::lang::ast::{Ast, Expr, LogicalOp, Stmt, parse, parse_expression, parse_program};
use nucleoid::{ErrorKind, ObjectId, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid throws from the right of a nullish coalescing and keeps a lookup live",
    "Nucleoid throws for a falsy value in a class level rule and rolls back a failed statement",
    "Nucleoid throws from a conditional in a lambda body that reads its parameter",
];
const REFERENCE_TITLE: &str =
    "Nucleoid throws from the else branch of an expression bodied function";
const README_TITLE: &str = "Throw expressions reject a parcel packing that has no fee";
const EXAMPLES_TITLE: &str = "Throw expressions keep empty shifts out of the hours total";
const LARGE_STACK: usize = 64 * 1024 * 1024;
const BANNER_END: &str = "Type .help for available commands.\n";
const OPEN: char = '«';
const CLOSE: char = '»';
const HELPER: &str = "def oops(m): throw m\n";
const SPACER: &str = "pass\n";
const THROW_CONTEXTS: [&str; 4] = [
    "right: Throw(",
    "consequent: Throw(",
    "alternate: Throw(",
    "Expression(Throw(",
];

struct Counterpart {
    title: &'static str,
    line: &'static str,
    spelling: &'static str,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        line: "stock = {apple: 3, pear: 0}[item] ?? throw \"no \" + item",
        spelling: "stock = {apple: 3, pear: 0}[item]\nif stock == null: throw \"no \" + item",
        before: 59,
        after: 54,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        line: "$Room.area = $Room.width * $Room.depth || throw \"no area for \" + $Room.name",
        spelling: "$Room.area = $Room.width * $Room.depth\nif !$Room.area: throw \"no area for \" + $Room.name",
        before: 99,
        after: 93,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        line: "doubled = xs.map(x -> x > 0 ? x * 2 : throw \"bad \" + x)",
        spelling: "doubled = xs.map(x => { if x <= 0: throw \"bad \" + x\nreturn x * 2 })",
        before: 51,
        after: 48,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        line: "def inverse n => 1 / n if n else throw \"no inverse of \" + n",
        spelling: "inverse = n => { if n: return 1 / n\nthrow \"no inverse of \" + n }",
        before: 35,
        after: 31,
    },
    Counterpart {
        title: README_TITLE,
        line: "$Parcel.fee = {box: 2, bag: 0}[$Parcel.pack] ?? throw \"no fee for \" + $Parcel.pack",
        spelling: "$Parcel.fee = {box: 2, bag: 0}[$Parcel.pack]\nif $Parcel.fee == null: throw \"no fee for \" + $Parcel.pack",
        before: 79,
        after: 72,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        line: "total = Shift.sum(s -> s.hours or throw \"empty shift\")",
        spelling: "total = Shift.sum(.hours)\nif !$Shift.hours: throw \"empty shift\"",
        before: 62,
        after: 59,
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

fn spanned(source: &str) -> Vec<Spanned> {
    tokenize(source).unwrap_or_else(|error| panic!("{source}: {error}"))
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

fn throw_nodes(source: &str) -> usize {
    parse(source).map_or(0, |statements| {
        let debug = format!("{statements:?}");
        THROW_CONTEXTS
            .iter()
            .map(|context| debug.matches(context).count())
            .sum()
    })
}

fn name(name: &str) -> Expr {
    Expr::Identifier(name.to_string())
}

fn text(value: &str) -> Expr {
    Expr::String(value.to_string())
}

fn thrown(operand: Expr) -> Expr {
    Expr::Throw(Box::new(operand))
}

fn logical(operator: LogicalOp, left: Expr, right: Expr) -> Expr {
    Expr::Logical {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn expression(source: &str) -> Expr {
    parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn expand(template: &str, opener: &str, closer: &str) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find(OPEN) {
        out.push_str(&rest[..start]);
        let inner = start + OPEN.len_utf8();
        let mut depth = 1_usize;
        let mut end = rest.len();
        for (index, character) in rest[inner..].char_indices() {
            match character {
                OPEN => depth += 1,
                CLOSE if depth == 1 => {
                    end = inner + index;
                    break;
                }
                CLOSE => depth -= 1,
                _ => {}
            }
        }
        out.push_str(opener);
        out.push_str(&expand(&rest[inner..end], opener, closer));
        out.push_str(closer);
        rest = &rest[end + CLOSE.len_utf8()..];
    }
    out.push_str(rest);
    out
}

fn spellings(template: &str) -> (String, String) {
    (
        format!("{SPACER}{}", expand(template, "throw ", "")),
        format!("{HELPER}{}", expand(template, "oops(", ")")),
    )
}

fn integral(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => json!(float as i64),
            _ => serde_json::Value::Number(number),
        },
        serde_json::Value::String(text) if text.starts_with("obj:") => json!("obj:#"),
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

fn json_of(runtime: &Runtime, value: &Value) -> serde_json::Value {
    integral(serde_json::from_str(&runtime.serialize_json(value).unwrap()).unwrap())
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => Ok(json_of(runtime, &value)),
        Err(error) => Err(error.to_string()),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn evaluate(source: &str) -> serde_json::Value {
    outcome(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn failure(source: &str) -> String {
    Runtime::new()
        .run(source)
        .expect_err("the program raises an error")
        .to_string()
}

fn syntax_error(source: &str) -> String {
    parse(source)
        .expect_err("the program does not parse")
        .to_string()
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    json_of(&runtime, &value)
}

fn same_as_twin(template: &str) -> Result<serde_json::Value, String> {
    let (written, twin) = spellings(template);
    assert!(parse(&written).is_ok(), "{written}");
    assert_eq!(throw_nodes(&twin), 0, "{twin}");
    let result = outcome(&written);
    assert_eq!(result, outcome(&twin), "{written}\n{twin}");
    assert_eq!(
        outcome(written.trim_end()),
        result,
        "{written} without a final newline"
    );
    result
}

fn twins(cases: &[(&str, Result<serde_json::Value, &str>)]) {
    for (template, expected) in cases {
        let (written, _) = spellings(template);
        assert_eq!(
            throw_nodes(&written),
            template.matches(OPEN).count(),
            "{written}"
        );
        assert_eq!(
            same_as_twin(template),
            expected.clone().map_err(str::to_string),
            "{template}"
        );
    }
}

fn dependency_set(runtime: &Runtime, key: &NodeKey) -> Vec<String> {
    let mut names: Vec<String> = runtime
        .graph
        .retrieve(key)
        .unwrap_or_else(|| panic!("{key:?} is filed"))
        .dependencies
        .iter()
        .map(|name| anonymous_ids(&name.to_string()))
        .collect();
    names.sort();
    names
}

fn unwrap_oops(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some(found) = rest.find("oops(") {
        result.push_str(&rest[..found]);
        let inner = found + "oops(".len();
        let mut depth = 1_usize;
        let mut end = rest.len();
        for (index, character) in rest[inner..].char_indices() {
            match character {
                '(' => depth += 1,
                ')' if depth == 1 => {
                    end = inner + index;
                    break;
                }
                ')' => depth -= 1,
                _ => {}
            }
        }
        result.push_str("throw ");
        result.push_str(&unwrap_oops(&rest[inner..end]));
        rest = &rest[(end + 1).min(rest.len())..];
    }
    result.push_str(rest);
    result
}

fn anonymous_ids(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some(found) = rest.find("obj:") {
        result.push_str(&rest[..found]);
        result.push_str("obj:#");
        rest = rest[found + "obj:".len()..]
            .trim_start_matches(|character: char| character.is_ascii_digit());
    }
    result.push_str(rest);
    result
}

fn without_helper(output: &str) -> String {
    let helper = usize::from(output.lines().any(|line| line.trim() == "oops [function]"));
    let mut lines: Vec<String> = Vec::new();
    for line in output.lines() {
        if line.trim() == "oops [function]" {
            continue;
        }
        match line.strip_prefix("logic graph (") {
            Some(tail) => {
                let count: usize = tail.split(' ').next().unwrap().parse().unwrap();
                lines.push(format!("logic graph ({} nodes)", count - helper));
            }
            None => lines.push(unwrap_oops(line)),
        }
    }
    lines.join("\n")
}

#[test]
fn only_the_new_cases_write_throw_expressions_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(throw_nodes(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        assert_eq!(throw_nodes(&case.source), 1, "{}", case.title);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(
            count > 0 || case.expected.is_some(),
            "{} checks its behavior",
            case.title
        );
        returns += usize::from(case.expected.is_some());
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
    assert_eq!(assertions, 4);
    assert_eq!(returns, 6);
    assert_eq!(cases, 1671);
}

#[test]
fn every_new_case_runs_as_its_accepted_counterpart() {
    let documents = documents();
    let mut before = 0;
    let mut after = 0;
    for counterpart in &COUNTERPARTS {
        let case = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .find(|case| case.title == counterpart.title)
            .unwrap_or_else(|| panic!("{} is in its document", counterpart.title));
        assert_eq!(
            case.source.matches(counterpart.line).count(),
            1,
            "{}",
            counterpart.line
        );
        let spelled = case.source.replace(counterpart.line, counterpart.spelling);
        assert_eq!(throw_nodes(&spelled), 0, "{}", counterpart.title);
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
        assert!(
            counterpart.after < counterpart.before,
            "{}",
            counterpart.title
        );
        before += counterpart.before;
        after += counterpart.after;
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            common::assertions::protected_assertions(&tree(&spelled)),
            assertions,
            "{}",
            counterpart.title
        );
        let accepted = common::Case {
            title: case.title.clone(),
            source: spelled,
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(case, assertions.len()),
            run_checked(&accepted, assertions.len()),
            "{}",
            counterpart.title
        );
    }
    assert_eq!((before, after), (385, 357));
}

#[test]
fn the_new_cases_stand_after_nuc_202_and_before_nuc_177() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid applies most quantifiers in class level rules and rolls back a failed statement",
            "Nucleoid interpolates f-strings and keeps them live",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid states that most instances meet a condition with most",
            "Nucleoid interpolates f-strings and string templates",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Most quantifiers stop most sensors from running over their limits",
            "F-strings and string templates keep a shop's price tags live",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Most quantifiers find the party that holds most seats",
            "F-strings and string templates keep a weather report live",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} is in its document"))
        };
        let positions: Vec<usize> = own.iter().map(|title| position(title)).collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "{}",
            own[0]
        );
        assert!(position(previous) < positions[0], "{}", own[0]);
        assert!(
            positions[positions.len() - 1] < position(following),
            "{}",
            own[0]
        );
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Throw expressions\n\n```\n")
        .expect("the language reference documents throw expressions");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[\"no inverse of 0\",0.25]"));
    for line in [
        "[NUC 200](nuc-0200.md)",
        "a ?? throw value                       raise as an operand after ??, || and or, in conditional branches and expression bodies (NUC 200)",
        "[root contract](../nucleoid.spec.md#throw-expressions)",
        "[Throw expressions](#throw-expressions)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let except = reference
        .find("\n### Python-style except clauses\n")
        .unwrap();
    let throws = reference.find("\n### Throw expressions\n").unwrap();
    let builtins = reference.find("\n## 11. Built-in Objects\n").unwrap();
    assert!(except < throws && throws < builtins);
    let statement = reference
        .find("\nthrow value                            raise a value\n")
        .unwrap();
    let operand = reference.find("\na ?? throw value ").unwrap();
    let handler = reference
        .find("\ntry:                                   run the body")
        .unwrap();
    assert!(statement < operand && operand < handler);
    assert!(include_str!("../FEATURES.md").contains("[NUC 200](docs/nuc-0200.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 200](nuc-0200.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let except = specification
        .find("\n## Python-style except clauses\n")
        .unwrap();
    let constructors = specification
        .find("\n## Default named constructors\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Throw expressions\n")
        .expect("the specification states throw expressions");
    assert!(except < before.len() && before.len() < constructors);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/throw_expressions.rs`"));
    assert!(contract.contains("[NUC 200](docs/nuc-0200.md)"));
    assert!(!contract.contains("```"));
}

#[test]
fn a_throw_expression_is_one_node_that_renders_in_place() {
    assert_eq!(
        expression("x ?? throw \"a\""),
        logical(LogicalOp::Coalesce, name("x"), thrown(text("a")))
    );
    assert_eq!(
        expression("x || throw \"a\""),
        logical(LogicalOp::Or, name("x"), thrown(text("a")))
    );
    assert_eq!(
        expression("x or throw \"a\""),
        expression("x || throw \"a\"")
    );
    assert_eq!(
        expression("c ? throw \"a\" : throw \"b\""),
        Expr::Conditional {
            condition: Box::new(name("c")),
            consequent: Box::new(thrown(text("a"))),
            alternate: Box::new(thrown(text("b"))),
        }
    );
    assert_eq!(
        expression("1 if c else throw \"b\""),
        Expr::Conditional {
            condition: Box::new(name("c")),
            consequent: Box::new(Expr::Number(1.0)),
            alternate: Box::new(thrown(text("b"))),
        }
    );
    assert_eq!(
        expression("x ?? throw y ?? throw \"z\""),
        logical(
            LogicalOp::Coalesce,
            name("x"),
            thrown(logical(LogicalOp::Coalesce, name("y"), thrown(text("z"))))
        )
    );
    assert_eq!(
        thrown(name("m")).to_string(),
        "throw m",
        "a throw expression renders without parentheses of its own"
    );
    assert_eq!(
        tree("def f(m) => throw m"),
        tree("def f(m):\n    throw m"),
        "a def whose arrow body is a whole throw reads as its throw statement"
    );
    for (source, canonical) in [
        ("y = x ?? throw \"none\"", "y=(x??throw \"none\")"),
        ("y = x || throw \"none\"", "y=(x||throw \"none\")"),
        ("y = x or throw \"none\"", "y=(x||throw \"none\")"),
        ("y = (x || throw \"a\") * 3", "y=(x||throw \"a\")*3"),
        ("y = x || b || throw \"a\"", "y=(x||b||throw \"a\")"),
        ("y = x || throw \"a\" || 2", "y=(x||throw \"a\"||2)"),
        ("y = x ?? throw \"no \" + n", "y=(x??throw \"no \"+n)"),
        (
            "y = x ?? throw y ?? throw \"z\"",
            "y=(x??throw (y??throw \"z\"))",
        ),
        ("y = c ? throw \"a\" : 1", "y=(c?throw \"a\":1)"),
        ("y = c ? 1 : throw \"a\"", "y=(c?1:throw \"a\")"),
        ("y = (c ? 1 : throw \"a\") + 1", "y=(c?1:throw \"a\")+1"),
        ("y = 1 if c else throw \"a\"", "y=(c?1:throw \"a\")"),
        ("y = `${x ?? throw 'a'}`", "y=`${(x??throw \"a\")}`"),
        (
            "$C.p = $C.v || throw \"no \" + $C.name",
            "$C.p=($C.v||throw \"no \"+$C.name)",
        ),
        ("throw x ?? throw \"y\"", "throw (x??throw \"y\")"),
    ] {
        let statements = tree(source);
        let rendered = generate_all(&statements);
        assert_eq!(rendered, canonical, "{source}");
        assert_eq!(
            tree(&rendered),
            statements,
            "{source} renders as {rendered}"
        );
    }
    for (source, neighbour) in [
        ("f = m -> throw m", "f = m -> m"),
        ("f = (a, b) => throw a + b", "f = (a, b) => a + b"),
        ("f = lambda m: m or throw \"none\"", "f = lambda m: m or 1"),
        ("def g(n) => n > 0 ? n : throw \"neg\"", "def g(n) => n"),
        ("xs.map(x -> x ?? throw \"none\")", "xs.map(x -> x ?? 1)"),
        (
            "y = [x ?? throw \"a\" for x in xs]",
            "y = [x ?? 1 for x in xs]",
        ),
    ] {
        assert_eq!(
            generate_all(&tree(source)),
            generate_all(&tree(neighbour)),
            "{source}"
        );
    }
    let [Stmt::If { condition, .. }] = &tree("if x ?? throw \"a\": y = 1")[..] else {
        panic!("one if statement");
    };
    assert_eq!(condition.to_string(), "(x??throw \"a\")");
    assert_eq!(expression(&condition.to_string()), *condition);
}

#[test]
fn throw_expressions_stand_after_coalescing_falsy_guards_and_in_conditional_branches() {
    twins(&[
        (
            "x = null\ny = x ?? «\"none\"»\ny",
            Err("none (line 3, column 1)"),
        ),
        (
            "x = 1\ny = x ?? «\"none\"»\ntry: x = null catch e: [e, x, y]",
            Ok(json!(["none", 1, 1])),
        ),
        (
            "x = 0\ntry: y = x || «\"zero\"» catch e: [e, x]",
            Ok(json!(["zero", 0])),
        ),
        (
            "x = \"\"\nr = 0\ntry: r = x or «\"empty\"» catch e: r = e\nr",
            Ok(json!("empty")),
        ),
        (
            "c = true\ntry: r = c ? «\"yes\"» : 1 catch e: [e]",
            Ok(json!(["yes"])),
        ),
        (
            "c = false\ntry: r = c ? 1 : «\"no\"» catch e: [e]",
            Ok(json!(["no"])),
        ),
        (
            "c = false\ntry: r = 1 if c else «\"no\"» catch e: [e]",
            Ok(json!(["no"])),
        ),
        (
            "a = null\nb = null\ntry: r = a ?? b ?? «\"none\"» catch e: [e]",
            Ok(json!(["none"])),
        ),
        ("a = null\nb = 2\nr = a ?? b ?? «\"none\"»\nr", Ok(json!(2))),
        (
            "a = 0\nb = false\ntry: r = a || b || «\"none\"» catch e: [e]",
            Ok(json!(["none"])),
        ),
        (
            "a = 0\nb = \"\"\ntry: r = a or b or «\"none\"» catch e: [e]",
            Ok(json!(["none"])),
        ),
        (
            "c = false\nd = false\ntry: r = c ? 1 : d ? 2 : «\"neither\"» catch e: [e]",
            Ok(json!(["neither"])),
        ),
        (
            "c = false\nd = true\nr = c ? 1 : d ? 2 : «\"neither\"»\nr",
            Ok(json!(2)),
        ),
        (
            "c = true\nd = false\ntry: r = c ? d ? 1 : «\"inner\"» : 2 catch e: [e]",
            Ok(json!(["inner"])),
        ),
        (
            "c = false\ntry: r = c ? «\"a\"» : «\"b\"» catch e: [e]",
            Ok(json!(["b"])),
        ),
        (
            "c = false\ntry: r = 1 if c else 2 if c else «\"last\"» catch e: [e]",
            Ok(json!(["last"])),
        ),
        (
            "x = null\ntry: r = (x ?? «\"a\"») ?? 2 catch e: [e]",
            Ok(json!(["a"])),
        ),
        ("x = 3\nr = (x || «\"a\"») * 3\nr", Ok(json!(9))),
    ]);
}

#[test]
fn every_expression_body_spelling_reads_a_throw_expression() {
    for (template, expected) in [
        ("f = m -> «m»\ntry: f(\"x\") catch e: [e]", json!(["x"])),
        (
            "f = m => «m + \"!\"»\ntry: f(\"x\") catch e: [e]",
            json!(["x!"]),
        ),
        (
            "f = (a, b) -> «a + b»\ntry: f(1, 2) catch e: [e]",
            json!([3]),
        ),
        (
            "f = () -> «\"none\"»\ntry: f() catch e: [e]",
            json!(["none"]),
        ),
        ("f = (a: number) -> «a»\ntry: f(3) catch e: [e]", json!([3])),
        ("f = (a = 2) -> «a»\ntry: f() catch e: [e]", json!([2])),
        (
            "f = (a, b = 2) => «a * b»\ntry: f(4) catch e: [e]",
            json!([8]),
        ),
        (
            "f = (...xs) -> «xs.length»\ntry: f(1, 2) catch e: [e]",
            json!([2]),
        ),
        (
            "f = (a, ...rest) => «rest»\ntry: f(4, 5) catch e: [e]",
            json!([[5]]),
        ),
        (
            "f = ([a, b]) -> «a + b»\ntry: f([1, 2]) catch e: [e]",
            json!([3]),
        ),
        (
            "f = lambda: «\"none\"»\ntry: f() catch e: [e]",
            json!(["none"]),
        ),
        ("f = lambda m: «m»\ntry: f(4) catch e: [e]", json!([4])),
        (
            "f = lambda a, b: «a * b»\ntry: f(2, 3) catch e: [e]",
            json!([6]),
        ),
        ("def f(m) => «m»\ntry: f(5) catch e: [e]", json!([5])),
        ("def f(m) -> «m»\ntry: f(5) catch e: [e]", json!([5])),
        ("def f() => «\"z\"»\ntry: f() catch e: [e]", json!(["z"])),
        (
            "def f(a, b) => «a + b»\ntry: f(1, 2) catch e: [e]",
            json!([3]),
        ),
        ("def f m => «m»\ntry: f(6) catch e: [e]", json!([6])),
        ("def f m: number => «m»\ntry: f(6) catch e: [e]", json!([6])),
        (
            "def f a, b => «a + b»\ntry: f(1, 6) catch e: [e]",
            json!([7]),
        ),
        (
            "def f a: number, b => «a + b»\ntry: f(2, 6) catch e: [e]",
            json!([8]),
        ),
        (
            "def f a b => «a - b»\ntry: f(9, 6) catch e: [e]",
            json!([3]),
        ),
        ("def f m -> «m»\ntry: f(6) catch e: [e]", json!([6])),
        ("def f m: number -> «m»\ntry: f(6) catch e: [e]", json!([6])),
        (
            "def f a, b -> «a + b»\ntry: f(1, 6) catch e: [e]",
            json!([7]),
        ),
        (
            "def f a: number, b -> «a + b»\ntry: f(2, 6) catch e: [e]",
            json!([8]),
        ),
        (
            "def f a b -> «a - b»\ntry: f(9, 6) catch e: [e]",
            json!([3]),
        ),
        ("def f(m) =>\n    «m»\ntry: f(7) catch e: [e]", json!([7])),
        ("def f(m) =>\n    ;«m»\ntry: f(7) catch e: [e]", json!([7])),
        (
            "def f(m) =>\n;\n    «m»\ntry: f(7) catch e: [e]",
            json!([7]),
        ),
        ("def f m =>\n    «m»\ntry: f(7) catch e: [e]", json!([7])),
        (
            "def f a, b =>\n    «a * b»\ntry: f(3, 2) catch e: [e]",
            json!([6]),
        ),
        (
            "class A:\n    def m(self, v) => «v»\nr = 0\ntry: A().m(4) catch e: r = e\nr",
            json!(4),
        ),
        (
            "class A:\n    def m(this, v) => «v»\nr = 0\ntry: A().m(4) catch e: r = e\nr",
            json!(4),
        ),
        (
            "class A:\n    def m(v) => «v»\nr = 0\ntry: A().m(4) catch e: r = e\nr",
            json!(4),
        ),
        (
            "class A:\n    def m v => «v»\nr = 0\ntry: A().m(8) catch e: r = e\nr",
            json!(8),
        ),
        (
            "class A:\n    def m(self, v) =>\n        «v»\nr = 0\ntry: A().m(4) catch e: r = e\nr",
            json!(4),
        ),
        (
            "class B:\n    def init(x) => «x»\nr = 0\ntry: B(3) catch e: r = e\n[r, B.length]",
            json!([3, 0]),
        ),
        (
            "f = x -> x > 0 ? x : «\"neg\"»\n[f(2), f(3)]",
            json!([2, 3]),
        ),
        (
            "def g n => n > 0 ? n : «\"neg\"»\nr = 0\ntry: g(-1) catch e: r = e\n[g(4), r]",
            json!([4, "neg"]),
        ),
        (
            "g = lambda s: s or «\"empty\"»\nr = 0\ntry: g(\"\") catch e: r = e\n[g(\"a\"), r]",
            json!(["a", "empty"]),
        ),
        ("f = {a: m -> «stated» b: 2}\nf.b", json!(2)),
        ("g = {a: lambda: «stated» b: 2}\ng.b", json!(2)),
        (
            "def f() => «lambda: 1»\ntry: f() catch e: [e()]",
            json!([1]),
        ),
    ] {
        assert_eq!(same_as_twin(template), Ok(expected), "{template}");
    }
    assert_eq!(
        same_as_twin("f = x -> x > 0 ? x : «\"neg\"»\n[f(2), f(-1)]"),
        Err("neg (line 3, column 1)".to_string())
    );
    for (source, statement) in [
        ("def f(m) => throw m", "def f(m):\n    throw m"),
        ("def f m -> throw m", "def f(m):\n    throw m"),
        ("def f(m) =>\n    throw m", "def f(m):\n    throw m"),
        ("def f(m) =>\n    ;throw m", "def f(m):\n    throw m"),
        ("def f(m) =>\n;\n    throw m", "def f(m):\n    throw m"),
        (
            "class A:\n    def m(self, v) => throw v",
            "class A:\n    def m(self, v):\n        throw v",
        ),
    ] {
        assert_eq!(tree(source), tree(statement), "{source}");
    }
    assert_eq!(throw_nodes("f = m -> throw m"), 1);
    assert_eq!(throw_nodes("def g(n) => n > 0 ? n : throw \"neg\""), 1);
    assert_eq!(
        evaluate("pass\nf = m -> throw m\nr = 0\ntry: f(\"x\") catch e: r = e\nr"),
        json!("x")
    );
    assert_eq!(
        failure("f m => throw m\nf(1)"),
        "ReferenceError: f is not defined (line 1, column 1)"
    );
}

#[test]
fn the_positions_hold_wherever_their_construct_stands() {
    twins(&[
        (
            "def f(x):\n    return x ?? «\"none\"»\ntry: f(null) catch e: [e, f(2)]",
            Ok(json!(["none", 2])),
        ),
        (
            "f = v -> v\ntry: f(null ?? «\"arg\"») catch e: [e]",
            Ok(json!(["arg"])),
        ),
        (
            "x = null\ntry: r = [1, x ?? «\"item\"»] catch e: [e]",
            Ok(json!(["item"])),
        ),
        (
            "x = null\ntry: r = {a: x ?? «\"val\"»} catch e: [e]",
            Ok(json!(["val"])),
        ),
        (
            "x = null\nr = 0\ntry: if x ?? «\"hdr\"»: r = 1 catch e: r = e\nr",
            Ok(json!("hdr")),
        ),
        ("x = 1\nr = 0\nif x ?? «\"a\"»:\n    r = 1\nr", Ok(json!(1))),
        (
            "x = null\nr = 0\nif x ?? «\"a\"»:\n    r = 1\nr",
            Err("a (line 4, column 1)"),
        ),
        (
            "n = 0\nr = 0\ntry: while n < 2 || «\"stop\"»: n += 1 catch e: r = e\n[n, r]",
            Ok(json!([0, "stop"])),
        ),
        (
            "xs = [1, null]\nr = 0\ntry:\n    r = all x in xs: x ?? «\"q\"»\ncatch e: r = e\nr",
            Ok(json!("q")),
        ),
        (
            "xs = [1, 2]\nr = any x in xs: x > 1 || «\"q\"»\nr",
            Err("q (line 3, column 1)"),
        ),
        ("x = 1\nassert: x ?? «\"a\"», 1\nx", Ok(json!(1))),
        (
            "c = false\ntry: a is c ? A : «\"x\"» catch e: [e]",
            Ok(json!(["x"])),
        ),
        ("c = true\na is c ? \"A\" : «\"x\"»\na", Ok(json!("A"))),
        (
            "class Item\n$Item.unit = {kg: \"kilogram\"}[$Item.code] ?? «\"unknown unit\"»\na = Item(code=\"kg\")\ntry: Item(code=\"lb\") catch e: [e, Item.length, a.unit]",
            Ok(json!(["unknown unit", 1, "kilogram"])),
        ),
        (
            "units = {kg: \"kilogram\"}\nclass Item\n$Item.unit = units[.code] ?? «\"unknown unit\"»\na = Item(code=\"kg\")\ntry: Item(code=\"lb\") catch e: [e, Item.length, a.unit]",
            Ok(json!(["unknown unit", 1, "kilogram"])),
        ),
        (
            "x = null\ntry: x ?? «\"stmt\"» catch e: [e]",
            Ok(json!(["stmt"])),
        ),
        (
            "class A:\n    def f(self, v):\n        return v ?? «\"nv\"»\ntry: A().f(null) catch e: [e]",
            Ok(json!(["nv"])),
        ),
        (
            "class P\n$P.ok = $P.v > 0 ? true : «\"bad \" + $P.v»\np = P(v=1)\ntry: p.v = -2 catch e: [e, p.v, p.ok]",
            Ok(json!(["bad -2", 1, true])),
        ),
        (
            "xs = [1, 2]\nr = all x in xs: [x].map(y -> y ?? «\"q\"»).length > 0\nr",
            Ok(json!(true)),
        ),
    ]);
}

#[test]
fn comprehension_parts_and_operator_sections_hold_the_operator_positions() {
    twins(&[
        (
            "xs = [1, null]\ntry: r = [x ?? «\"a\"» for x in xs] catch e: [e]",
            Ok(json!(["a"])),
        ),
        (
            "xs = [1, 2]\nr = [x ?? «\"a\"» for x in xs]\nr",
            Ok(json!([1, 2])),
        ),
        (
            "xs = [1, null]\ntry: r = [x for x in xs if x ?? «\"g\"»] catch e: [e]",
            Ok(json!(["g"])),
        ),
        (
            "xs = [1, 0]\ntry: r = [x for x in xs if x || «\"zero\"»] catch e: [e]",
            Ok(json!(["zero"])),
        ),
        (
            "ys = null\ntry: r = [x for x in ys ?? «\"src\"»] catch e: [e]",
            Ok(json!(["src"])),
        ),
        (
            "xs = [1, -1]\ntry: r = [x > 0 ? x : «\"neg\"» for x in xs] catch e: [e]",
            Ok(json!(["neg"])),
        ),
        (
            "names = [\"a\", null]\ntry: r = names.map(?? «\"unnamed\"») catch e: [e]",
            Ok(json!(["unnamed"])),
        ),
        (
            "names = [\"a\", \"b\"]\nr = names.map(?? «\"unnamed\"»)\nr",
            Ok(json!(["a", "b"])),
        ),
        (
            "xs = [1, 0]\ntry: r = xs.map(|| «\"zero\"») catch e: [e]",
            Ok(json!(["zero"])),
        ),
        (
            "xs = [3, 4]\nr = xs.map(|| «\"zero\"»)\nr",
            Ok(json!([3, 4])),
        ),
    ]);
    for (source, error) in [
        (
            "xs = [1]\nr = [throw x for x in xs]",
            "SyntaxError: Unexpected keyword 'throw' (line 2, column 12)",
        ),
        (
            "xs = [{}]\nr = xs.map(.a ?? throw \"x\")",
            "SyntaxError: Unexpected '.' (line 2, column 13)",
        ),
        (
            "xs = [{}]\nr = xs.map(.a ?? 1)",
            "SyntaxError: Unexpected '.' (line 2, column 13)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
}

#[test]
fn the_operand_is_read_as_the_throw_statement_reads_its_own() {
    for (operand, expected) in [
        ("\"no \" + name", json!("no n")),
        ("\"x\" ?? b", json!("x")),
        ("null ?? b", json!(2)),
        ("true ? \"a\" : \"b\"", json!("a")),
        ("\"a\" if false else \"b\"", json!("b")),
        ("b > 1 && \"big\"", json!("big")),
        ("[name, b]", json!(["n", 2])),
    ] {
        let template = format!("x = null\nname = \"n\"\nb = 2\ntry: x ?? «{operand}» catch e: e");
        assert_eq!(same_as_twin(&template), Ok(expected.clone()), "{operand}");
        assert_eq!(
            evaluate(&format!(
                "x = null\nname = \"n\"\nb = 2\ntry: throw {operand} catch e: e"
            )),
            expected,
            "{operand}"
        );
    }
    twins(&[
        (
            "x = null\ny = null\ntry: x ?? «y ?? «\"inner\"»» catch e: e",
            Ok(json!("inner")),
        ),
        (
            "x = null\ny = 3\ntry: x ?? «y ?? «\"inner\"»» catch e: e",
            Ok(json!(3)),
        ),
        (
            "f = n -> «\"x\" if n <= 0 else n»\nr = 0\ntry: f(5) catch e: r = e\nr",
            Ok(json!(5)),
        ),
        (
            "x = null\ntry: r = x ?? «\"a\" ?? 2» catch e: [e]",
            Ok(json!(["a"])),
        ),
        ("x = 1\nr = [x ?? «\"a\"», 2]\nr", Ok(json!([1, 2]))),
        (
            "x = null\ntry: r = [x ?? «\"a\"», 2] catch e: e",
            Ok(json!("a")),
        ),
        ("x = 1\nr = {a: x ?? «\"a\"», b: 2}\nr.b", Ok(json!(2))),
        (
            "f = (a, b) -> [a, b]\nx = 1\nr = f(x ?? «\"a\"», 2)\nr",
            Ok(json!([1, 2])),
        ),
        (
            "c = true\ntry: r = c ? «\"a\"» : 1 catch e: e",
            Ok(json!("a")),
        ),
        ("x = 1\nr = (x ?? «\"a\"») ?? 2\nr", Ok(json!(1))),
    ]);
    let assigned = "x = 1\ny = null\ntry: y ?? «x = 5» catch: [error, x]";
    assert_eq!(same_as_twin(assigned), Ok(json!([5, 5])));
    assert_eq!(
        evaluate("x = 1\ntry: throw x = 5 catch: [error, x]"),
        json!([5, 5])
    );
    assert_eq!(
        evaluate("x = 1\ny = null\ntry: y ?? throw x = 5 catch: [error, x]"),
        json!([5, 5])
    );
    assert_eq!(
        evaluate("x = 1\ny = 2\ntry: y ?? throw x = 5 catch: [error, x]\nx"),
        json!(1)
    );
    assert_eq!(
        tree("y = x ?? throw \"a\" if c else throw \"b\""),
        tree("y = x ?? throw (\"a\" if c else throw \"b\")")
    );
    assert_eq!(
        tree("y = x ?? throw \"a\" ? 1 : 2"),
        tree("y = x ?? throw (\"a\" ? 1 : 2)")
    );
}

#[test]
fn evaluation_reaches_a_throw_only_on_the_branch_that_selects_it() {
    twins(&[
        ("x = 0\nr = x ?? «\"a\"»\nr", Ok(json!(0))),
        ("x = false\nr = x ?? «\"a\"»\nr", Ok(json!(false))),
        ("x = \"\"\nr = x ?? «\"a\"»\nr", Ok(json!(""))),
        ("x = 5\nr = x || «\"a\"»\nr", Ok(json!(5))),
        ("x = \"s\"\nr = x or «\"a\"»\nr", Ok(json!("s"))),
        ("c = true\nr = c ? 1 : «\"a\"»\nr", Ok(json!(1))),
        ("c = false\nr = c ? «\"a\"» : 2\nr", Ok(json!(2))),
        ("r = 1 if true else «\"a\"»\nr", Ok(json!(1))),
        ("f = m -> «m»\n1", Ok(json!(1))),
        (
            "log = []\nx = 1\nr = x ?? «log.push(1)»\n[r, log]",
            Ok(json!([1, []])),
        ),
        (
            "log = []\nx = null\nr = 0\ntry: r = x ?? «log.push(1)» catch e: r = e\n[r, log]",
            Ok(json!([1, []])),
        ),
        (
            "log = []\nx = 0\nr = x ?? «log.push(1)»\n[r, log.length]",
            Ok(json!([0, 0])),
        ),
    ]);
    let (written, twin) = spellings("x = 1\nz = 2\ny = x ?? «z»\n");
    let mut actual = Runtime::new();
    let mut helper = Runtime::new();
    actual.run(&written).unwrap();
    helper.run(&twin).unwrap();
    let key = NodeKey::variable("y");
    assert_eq!(dependency_set(&actual, &key), ["x"]);
    assert_eq!(dependency_set(&helper, &key), ["x"]);
    assert_eq!(
        actual.run("x = null").unwrap_err().to_string(),
        "2 (line 1, column 1)"
    );
    assert_eq!(
        helper.run("x = null").unwrap_err().to_string(),
        "2 (line 1, column 1)"
    );
    assert_eq!(dependency_set(&actual, &key), dependency_set(&helper, &key));
    assert_eq!(
        outcome_in(&mut actual, "[x, y]"),
        outcome_in(&mut helper, "[x, y]")
    );
    assert_eq!(outcome_in(&mut actual, "[x, y]"), Ok(json!([1, 1])));
}

#[test]
fn a_throw_expression_raises_what_the_throw_statement_raises() {
    for operand in [
        "\"s\"",
        "7",
        "{code: 7}",
        "E(m=1)",
        "null",
        "[1, 2]",
        "true",
        "x ?? \"inner\"",
    ] {
        let caught = format!("class E\nx = null\ntry: x ?? throw {operand} catch e: [e, typeof e]");
        assert_eq!(
            evaluate(&caught),
            evaluate(&format!(
                "class E\nx = null\ntry: throw {operand} catch e: [e, typeof e]"
            )),
            "{operand}"
        );
        let bound = format!("class E\nx = null\ntry: x ?? throw {operand} catch: error");
        assert_eq!(
            evaluate(&bound),
            evaluate(&format!(
                "class E\nx = null\ntry: throw {operand} catch: error"
            )),
            "{operand}"
        );
        let uncaught = format!("class E\nx = null\nx ?? throw {operand}");
        let error = Runtime::new().run(&uncaught).unwrap_err();
        let statement = Runtime::new()
            .run(&format!("class E\nx = null\nthrow {operand}"))
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Thrown, "{operand}");
        assert_eq!(error.kind(), statement.kind(), "{operand}");
        assert_eq!(
            anonymous_ids(&error.to_string()),
            anonymous_ids(&statement.to_string()),
            "{operand}"
        );
        assert_eq!(error.position(), Some(Position::new(3, 1)), "{operand}");
    }
    twins(&[
        ("x = 1 y = null ?? «\"j\"»", Err("j (line 2, column 7)")),
        (
            "f = v -> v ?? «\"none\"»\ny = 1\nf(null)",
            Err("none (line 4, column 1)"),
        ),
        (
            "class Item\n$Item.unit = {kg: \"kilogram\"}[$Item.code] ?? «\"unknown unit\"»\nItem(code=\"lb\")",
            Err("unknown unit (line 4, column 1)"),
        ),
        (
            "xs = [1]\nr = xs.map(v -> «v»)",
            Err("1 (line 3, column 1)"),
        ),
    ]);
    assert_eq!(failure("x = 1 throw \"j\""), "j (line 1, column 7)");
}

#[test]
fn an_operand_that_fails_raises_its_own_error_from_both_spellings() {
    let missing = "ReferenceError: missing is not defined (line 2, column 1)";
    for operand in ["missing", "\"no \" + missing", "[1].map(v -> missing)"] {
        assert_eq!(
            failure(&format!("x = null\nthrow {operand}")),
            missing,
            "{operand}"
        );
        for program in [
            format!("x = null\nx ?? throw {operand}"),
            format!("x = 0\ny = x || throw {operand}"),
            format!("c = false\ny = c ? 1 : throw {operand}"),
            format!("f = () -> throw {operand}\nf()"),
            format!("def f() => throw {operand}\nf()"),
        ] {
            assert_eq!(failure(&program), missing, "{program}");
        }
        assert_eq!(
            evaluate(&format!(
                "x = null\ntry: x ?? throw {operand} catch e: [e, typeof e]"
            )),
            evaluate(&format!(
                "x = null\ntry: throw {operand} catch e: [e, typeof e]"
            )),
            "{operand}"
        );
    }
    twins(&[
        (
            "x = null\ntry: y = x ?? «missing» catch e: [e]",
            Ok(json!(["ReferenceError: missing is not defined"])),
        ),
        (
            "x = 0\ny = x || «missing»",
            Err("ReferenceError: missing is not defined (line 3, column 1)"),
        ),
    ]);
}

#[test]
fn declarations_and_class_level_rules_stay_live_and_roll_back_failed_statements() {
    twins(&[
        (
            "xs = [3, 1]\ndoubled = xs.map(x -> x > 0 ? x * 2 : «\"bad \" + x»)\ntry: xs.push(-1) catch: [error, xs, doubled]",
            Ok(json!(["bad -1", [3, 1], [6, 2]])),
        ),
        (
            "x = 1\ny = x ?? «\"none\"»\nr = 0\ntry:\n    x = 2\n    x = null\ncatch e: r = e\n[r, x, y]",
            Ok(json!(["none", 1, 1])),
        ),
        (
            "x = null\nr = 0\ntry: y = x ?? «\"a\"» catch e: r = e\nx = 1\n[r, x]",
            Ok(json!(["a", 1])),
        ),
        (
            "x = null\ntry: y = x ?? «\"a\"» catch e: e\nx = 1\ny",
            Err("ReferenceError: y is not defined (line 5, column 1)"),
        ),
        (
            "class Room\n$Room.area = $Room.width * $Room.depth || «\"no area for \" + $Room.name»\nhall = Room(name=\"hall\", width=4, depth=3)\ntry: Room(name=\"attic\", width=5, depth=0) catch: [error, Room.length]",
            Ok(json!(["no area for attic", 1])),
        ),
        (
            "class Room\n$Room.area = $Room.width * $Room.depth || «\"no area for \" + $Room.name»\nhall = Room(name=\"hall\", width=4, depth=3)\ntry: hall.depth = 0 catch: [error, hall.depth, hall.area]",
            Ok(json!(["no area for hall", 3, 12])),
        ),
        (
            "class Item\ntry: $Item.label = $Item.code ?? «\"none \" + q» catch e: [e]",
            Ok(json!(["ReferenceError: q is not defined"])),
        ),
        (
            "class Item\nq = 1\n$Item.label = $Item.code ?? «\"none \" + q»\na = Item(code=\"k\")\na.label",
            Ok(json!("k")),
        ),
    ]);
    let (written, twin) = spellings(
        "class Item\n$Item.unit = {kg: \"kilogram\", lb: \"pound\"}[$Item.code] ?? «\"unknown \" + $Item.code»\na = Item(code=\"kg\")\nx = 1\ny = x ?? «\"none\"»\nz = a.unit\n",
    );
    let mut actual = Runtime::new();
    let mut helper = Runtime::new();
    actual.run(&written).unwrap();
    helper.run(&twin).unwrap();
    let unit = NodeKey::property(&ObjectId::named("a"), "unit");
    for key in [NodeKey::variable("y"), NodeKey::variable("z"), unit.clone()] {
        assert_eq!(
            dependency_set(&actual, &key),
            dependency_set(&helper, &key),
            "{key:?}"
        );
    }
    assert_eq!(dependency_set(&actual, &NodeKey::variable("y")), ["x"]);
    assert_eq!(dependency_set(&actual, &unit), ["a.code", "obj:#.kg"]);
    for step in [
        "a.code = \"lb\"",
        "a.code = \"oz\"",
        "x = null",
        "x = 2",
        "Item(code=\"st\")",
        "[a.unit, z, y, Item.length]",
    ] {
        assert_eq!(
            outcome_in(&mut actual, step),
            outcome_in(&mut helper, step),
            "{step}"
        );
    }
    assert_eq!(
        outcome_in(&mut actual, "[a.unit, z, y, Item.length]"),
        Ok(json!(["pound", "pound", 2, 1]))
    );
    for (template, rule) in [
        (
            "x = 1\ny = x ?? «\"none\"»\ny |> why",
            "y = (x??throw \"none\")",
        ),
        (
            "x = 1\ny = x ?? «\"none\"»\nx |> affects",
            "y = (x??throw \"none\")",
        ),
        (
            "c = true\ny = c ? 1 : «\"no\"»\ny |> why",
            "y = (c?1:throw \"no\")",
        ),
        ("c = true\na is c ? A : «B»\na |> why", "a is c?A:throw B"),
    ] {
        let (written, twin) = spellings(template);
        let mine = evaluate(&written);
        let theirs = evaluate(&twin);
        let rules = |value: &serde_json::Value| -> Vec<String> {
            value
                .as_array()
                .unwrap()
                .iter()
                .map(|step| step["rule"].as_str().unwrap().to_string())
                .collect()
        };
        assert!(rules(&mine).contains(&rule.to_string()), "{template}");
        assert_eq!(
            rules(&mine),
            rules(&theirs)
                .iter()
                .map(|text| unwrap_oops(text))
                .collect::<Vec<_>>(),
            "{template}"
        );
        let strip = |mut value: serde_json::Value| {
            for step in value.as_array_mut().unwrap() {
                step.as_object_mut().unwrap().remove("rule");
            }
            value
        };
        assert_eq!(strip(mine), strip(theirs), "{template}");
    }
    let (reading, calling) = spellings("x = 1\nw = \"a\"\ny = x ?? «\"none \" + w»\n");
    let mut reader = Runtime::new();
    let mut caller = Runtime::new();
    reader.run(&reading).unwrap();
    caller.run(&calling).unwrap();
    let guarded = NodeKey::variable("y");
    assert_eq!(
        dependency_set(&reader, &guarded),
        dependency_set(&caller, &guarded)
    );
    assert_eq!(dependency_set(&reader, &guarded), ["x"]);
}

#[test]
fn frozen_values_bare_words_and_reasoning_reads_follow_the_helper_twin() {
    twins(&[
        (
            "a = \"first\"\nx = 1\ny = x ?? «a.value»\na = \"second\"\ntry: x = null catch e: [e, y]",
            Ok(json!(["first", 1])),
        ),
        (
            "a = \"first\"\nc = true\ny = c ? 1 : «a.value»\na = \"second\"\ntry: c = false catch e: [e, y]",
            Ok(json!(["first", 1])),
        ),
        (
            "c = false\ntry: a is c ? A : «B» catch e: [e]",
            Ok(json!(["ReferenceError: B is not defined"])),
        ),
        ("c = true\na is c ? A : «B»\na", Ok(json!("A"))),
        (
            "a = 1\nb = a + 1\nx = 1\ny = x ?? «(b |> why).length»\ntry: x = null catch e: [e]",
            Ok(json!([2])),
        ),
        (
            "a = 1\nb = a + 1\nx = 1\ny = x ?? «(b |> why).length»\nx |> affects",
            Ok(json!([])),
        ),
        (
            "xs = [null]\ntry: a is [x ?? «[B]» for x in xs] catch e: [e]",
            Ok(json!(["ReferenceError: B is not defined"])),
        ),
        (
            "c = false\ntry: a is c ? A : «[B, C]» catch e: [e]",
            Ok(json!([["B", "C"]])),
        ),
    ]);
}

#[test]
fn every_other_position_keeps_its_accepted_error() {
    for (source, error) in [
        (
            "x = throw 1",
            "Unexpected keyword 'throw' (line 1, column 11)",
        ),
        (
            "x := throw 1",
            "Unexpected keyword 'throw' (line 1, column 12)",
        ),
        (
            "x ??:= throw 1",
            "Unexpected keyword 'throw' (line 1, column 14)",
        ),
        ("x ??= throw 1", "Unexpected '=' (line 1, column 7)"),
        (
            "x ||= throw 1",
            "Unexpected keyword 'throw' (line 1, column 13)",
        ),
        (
            "def f(): return throw 1",
            "Unexpected keyword 'throw' (line 1, column 23)",
        ),
        (
            "r = f(throw 1)",
            "Unexpected keyword 'throw' (line 1, column 13)",
        ),
        (
            "r = [throw 1]",
            "Unexpected keyword 'throw' (line 1, column 12)",
        ),
        (
            "r = {a: throw 1}",
            "Unexpected keyword 'throw' (line 1, column 15)",
        ),
        (
            "r = (throw 1)",
            "Unexpected keyword 'throw' (line 1, column 12)",
        ),
        (
            "r = null ?? (throw \"x\")",
            "Unexpected keyword 'throw' (line 1, column 20)",
        ),
        (
            "r = xs.map(.a ?? throw \"x\")",
            "Unexpected '.' (line 1, column 13)",
        ),
        (
            "r = 1 && throw \"a\"",
            "Unexpected keyword 'throw' (line 1, column 16)",
        ),
        (
            "r = 1 and throw \"a\"",
            "Unexpected keyword 'throw' (line 1, column 17)",
        ),
        (
            "r = 1 + throw 1",
            "Unexpected keyword 'throw' (line 1, column 15)",
        ),
        (
            "r = -throw 1",
            "Unexpected keyword 'throw' (line 1, column 12)",
        ),
        (
            "r = !throw 1",
            "Unexpected keyword 'throw' (line 1, column 12)",
        ),
        (
            "r = not throw 1",
            "Unexpected keyword 'throw' (line 1, column 15)",
        ),
        (
            "r = typeof throw 1",
            "Unexpected keyword 'throw' (line 1, column 18)",
        ),
        (
            "r = throw 1 ?? 2",
            "Unexpected keyword 'throw' (line 1, column 11)",
        ),
        (
            "r = throw\n",
            "Unexpected keyword 'throw' (line 1, column 5)",
        ),
        (
            "r = throw",
            "Unexpected keyword 'throw' (line 1, column 10)",
        ),
        ("throw ?? 1", "Unexpected '??' (line 1, column 10)"),
        (
            "if throw 1: x = 2",
            "Unexpected keyword 'throw' (line 1, column 10)",
        ),
        ("while throw 1: x = 2", "Unexpected ':' (line 1, column 16)"),
        (
            "r = `${throw 1}`",
            "Unexpected keyword 'throw' (line 1, column 14)",
        ),
        (
            "r = f\"{throw 1}\"",
            "Unexpected keyword 'throw' (line 1, column 14)",
        ),
        ("fail(m) => throw m", "Unexpected '=>' (line 1, column 12)"),
        ("fail(m) => m", "Unexpected '=>' (line 1, column 12)"),
        (
            "fun fail(m) = throw m",
            "Unexpected keyword 'throw' (line 1, column 21)",
        ),
        (
            "fail(m) = throw m",
            "Unexpected keyword 'throw' (line 1, column 17)",
        ),
        (
            "n = 1\nsize = throw \"x\" if n <= 0 else n",
            "Unexpected keyword 'throw' (line 2, column 14)",
        ),
        (
            "xs = [1]\nr = [throw x for x in xs]",
            "Unexpected keyword 'throw' (line 2, column 12)",
        ),
        (
            "x = null\nr = x?.a ?? throw \"m\"",
            "Unexpected '.' (line 2, column 8)",
        ),
        (
            "fail(m) =>\n    throw m",
            "Unexpected '=>' (line 1, column 9)",
        ),
        (
            "x = 1\nr = x ?\n    throw 1 : 2\n",
            "Unexpected end of line (line 3, column 5)",
        ),
        (
            "x = 1\nr = x or\nthrow \"a\"\n",
            "Unexpected end of line (line 3, column 1)",
        ),
        (
            "c = true\nr = c ? throw \"a\"\n",
            "Unexpected keyword 'throw' (line 2, column 15)",
        ),
        (
            "x = null\nr = x ?? throw",
            "Unexpected keyword 'throw' (line 2, column 15)",
        ),
        (
            "f = m -> throw",
            "Unexpected keyword 'throw' (line 1, column 15)",
        ),
    ] {
        let error = format!("SyntaxError: {error}");
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
        assert_eq!(throw_nodes(source), 0, "{source}");
        assert_eq!(
            failure(&format!("{source}\nok = 1 ?? throw \"p\"")),
            failure(&format!("{source}\nok = 1 ?? 2")),
            "{source}"
        );
    }
}

#[test]
fn accepted_programs_that_hold_the_keyword_keep_their_readings() {
    for (source, expected) in [
        ("x = 1\ny = x throw 2", Err("2 (line 2, column 7)")),
        (
            "a = null\nb = 1\nr = a ?? b throw \"c\"",
            Err("c (line 3, column 12)"),
        ),
        ("r = true ? 1 : 2 throw \"d\"", Err("d (line 1, column 18)")),
        ("f = m -> m throw \"x\"", Err("x (line 1, column 12)")),
        ("f = x => x throw \"j\"", Err("j (line 1, column 12)")),
        (
            "r = 1 if true else 2 throw \"e\"",
            Err("e (line 1, column 22)"),
        ),
        ("x = 0\nr = x or 2 throw 3", Err("3 (line 2, column 12)")),
        (
            "r = [1, 2].map(x -> x) throw \"m\"",
            Err("m (line 1, column 24)"),
        ),
        (
            "x = 1\nx is throw 1",
            Err("ReferenceError: is is not defined (line 2, column 3)"),
        ),
        (
            "r = 0\nif false: r = 1 else: throw \"x\"",
            Err("x (line 2, column 1)"),
        ),
        ("r = 0\ntry: throw \"a\" catch e: r = e\nr", Ok(json!("a"))),
        (
            "x = 0\nwhile x < 1: throw \"w\"",
            Err("w (line 2, column 1)"),
        ),
        (
            "x = 1\nsuppose x = 5: throw \"STOP\"",
            Err("STOP (line 2, column 1)"),
        ),
        (
            "class W(n): if n < 0: throw \"neg\"\nr = 0\ntry: W(-1) catch e: r = e\n[r, W.length]",
            Ok(json!(["neg", 0])),
        ),
        ("try: throw null ?? 2 catch e: e", Ok(json!(2))),
        ("try: throw true ? \"a\" : \"b\" catch e: e", Ok(json!("a"))),
        (
            "try: throw \"a\" if false else \"b\" catch e: e",
            Ok(json!("b")),
        ),
        ("f = m -> { throw m }\ntry: f(3) catch e: e", Ok(json!(3))),
        ("try: (() => { throw \"x\" })() catch e: e", Ok(json!("x"))),
        (
            "function fail(m) { throw m }\ntry: fail(4) catch e: e",
            Ok(json!(4)),
        ),
        (
            "def fail(m): throw m\ntry: fail(5) catch e: e",
            Ok(json!(5)),
        ),
        ("x = {}\nr = x.throw ?? 2\nr", Ok(json!(2))),
        ("x = {}\nx.throw = 3\nr = x.throw ?? 2\nr", Ok(json!(3))),
        (
            "r = \"a ?? throw b\"\n# x ?? throw y\nr",
            Ok(json!("a ?? throw b")),
        ),
        ("c = false\nr = `${5 if c else throw 9}`\nr", Ok(json!("5"))),
        (
            "x = 1\nr = x ?? 2 throw \"c\"",
            Err("c (line 2, column 12)"),
        ),
        (
            "c = false\nr = 0\nif c: r = 1\nelse: throw \"z\"",
            Err("z (line 3, column 1)"),
        ),
        (
            "x = 1\nr = 0\nif x: throw \"t\"",
            Err("t (line 3, column 1)"),
        ),
    ] {
        assert_eq!(throw_nodes(source), 0, "{source}");
        assert_eq!(
            outcome(source),
            expected.map_err(str::to_string),
            "{source}"
        );
    }
    for (juxtaposed, separate) in [
        ("r = a ?? b throw \"c\"", "r = a ?? b\nthrow \"c\""),
        ("y = x throw 2", "y = x\nthrow 2"),
        ("f = m -> m throw \"x\"", "f = m -> m\nthrow \"x\""),
        (
            "r = 1 if true else 2 throw \"e\"",
            "r = 1 if true else 2\nthrow \"e\"",
        ),
    ] {
        assert_eq!(tree(juxtaposed), tree(separate), "{juxtaposed}");
    }
}

#[test]
fn the_further_error_wins_and_a_tie_keeps_the_accepted_one() {
    for (source, error) in [
        (
            "x = null\nr = x ?? throw\n",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
        ),
        (
            "f = m -> throw\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "def f() => throw\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "r = 1 if true else throw\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "x = null\nr = x ?? throw throw \"a\"\n",
            "SyntaxError: Unexpected keyword 'throw' (line 2, column 22)",
        ),
        (
            "x = 1\nr = x ?? throw \"a\", 2\n",
            "SyntaxError: Unexpected ',' (line 2, column 21)",
        ),
        (
            "c = true\nr = c ? throw \"a\"",
            "SyntaxError: Expected ':' but found end of input (line 2, column 18)",
        ),
        (
            "c = true\nr = c ? throw \"a\"\n",
            "SyntaxError: Unexpected keyword 'throw' (line 2, column 15)",
        ),
        (
            "x = null\nr = x ?? throw",
            "SyntaxError: Unexpected keyword 'throw' (line 2, column 15)",
        ),
        (
            "xs = [1]\nys = xs.map(?? throw)\n",
            "SyntaxError: Unexpected keyword 'throw' (line 2, column 21)",
        ),
        (
            "xs = [1]\nys = xs.map(?? throw)",
            "SyntaxError: Unexpected ')' (line 2, column 22)",
        ),
        (
            "xs = [1]\nok = most x in xs: x > 0\nys = xs.map(?? throw)\n",
            "SyntaxError: Unexpected keyword 'throw' (line 3, column 21)",
        ),
        (
            "xs = [1]\nok = most x in xs: x > 0\nys = xs.map(?? throw)",
            "SyntaxError: Unexpected ')' (line 3, column 22)",
        ),
        (
            "r = x ?? throw \"a\" ?? throw\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "r = c ? throw \"a\" : throw\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "r = x ?? throw \"a\" ?? throw",
            "SyntaxError: Unexpected end of input (line 1, column 28)",
        ),
        (
            "r = c ? throw \"a\" : throw",
            "SyntaxError: Unexpected end of input (line 1, column 26)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
    }
    assert_eq!(
        syntax_error("x = 1\nr = x ?? oops(\"a\"), 2\n"),
        "SyntaxError: Unexpected ',' (line 2, column 21)"
    );
    assert_eq!(
        syntax_error("c = true\nr = c ? 1\n"),
        "SyntaxError: Expected ':' but found end of line (line 2, column 9)"
    );
}

#[test]
fn failing_programs_report_the_errors_of_their_helper_twins() {
    for (template, error) in [
        (
            "y = x ?? «\"a\"» +\n",
            "Unexpected end of line (line 3, column 1)",
        ),
        (
            "y = x ?? «\"a\"» +",
            "Unexpected end of input (line 2, column 21)",
        ),
        (
            "y = (x ?? «\"a\"»\n",
            "Expected ')' but found end of input (line 3, column 1)",
        ),
        (
            "y = (x ?? «\"a\"»",
            "Expected ')' but found end of input (line 2, column 20)",
        ),
        (
            "r = (x ?? «\"a\"»)(\n",
            "Unexpected end of input (line 3, column 1)",
        ),
        (
            "r = (x ?? «\"a\"»)(",
            "Unexpected end of input (line 2, column 22)",
        ),
        (
            "r = x ?? «\"a\"» if\n",
            "Unexpected end of line (line 3, column 1)",
        ),
        (
            "r = x ?? «\"a\"» if",
            "Unexpected end of input (line 2, column 22)",
        ),
        (
            "r = [x ?? «\"a\"» for x in]\n",
            "Unexpected ']' (line 2, column 29)",
        ),
        (
            "r = [x ?? «\"a\"» for x in]",
            "Unexpected ']' (line 2, column 30)",
        ),
        ("f = m -> «m»,\n", "Unexpected ',' (line 2, column 17)"),
        ("f = m -> «m»,", "Unexpected ',' (line 2, column 18)"),
        (
            "r = 1 if x else «\"a\"» else 2\n",
            "Unexpected keyword 'else' (line 2, column 32)",
        ),
        (
            "r = 1 if x else «\"a\"» else 2",
            "Unexpected keyword 'else' (line 2, column 32)",
        ),
        (
            "def f(m) =>\n    «m»; 1\n",
            "Expected the end of a block but found number 1 (line 3, column 14)",
        ),
        (
            "def f(m) =>\n    «m»\n        2\n",
            "Expected the end of a block but found an indented block (line 4, column 9)",
        ),
        (
            "xs = [1, 2]\nr = [v for v in xs ?? «\"none\"» if v > 1 else 2]\n",
            "Expected ']' but found keyword 'else' (line 3, column 45)",
        ),
        (
            "xs = [1, 2]\nr = [v for v in xs || «\"none\"» if v > 1 else 2]\n",
            "Expected ']' but found keyword 'else' (line 3, column 45)",
        ),
        (
            "c = true\nxs = [1, 2]\nr = [v for v in c ? xs : «\"none\"» if v > 1 else 2]\n",
            "Expected ']' but found keyword 'else' (line 4, column 48)",
        ),
    ] {
        let (written, twin) = spellings(template);
        let error = format!("SyntaxError: {error}");
        assert_eq!(syntax_error(&written), error, "{written}");
        assert_eq!(failure(&written), error, "{written}");
        assert_eq!(syntax_error(&twin), error, "{twin}");
    }
}

#[test]
fn the_operand_reads_in_the_context_of_its_position() {
    twins(&[
        (
            "x = 1\no = {a: x ?? «stated» b: 2}\no",
            Ok(json!({"a": 1, "b": 2})),
        ),
        (
            "x = 1\no = {a: x || «derived» b: 2}\no",
            Ok(json!({"a": 1, "b": 2})),
        ),
        (
            "c = true\no = {a: c ? 1 : «stated» b: 2}\no",
            Ok(json!({"a": 1, "b": 2})),
        ),
        (
            "x = null\ny = \"m\"\nz = [\"m\"]\ntry: s = `${x ?? «y» in z}` catch e: [e]",
            Ok(json!(["m"])),
        ),
        (
            "x = 0\ny = \"m\"\nz = [\"m\"]\ntry: s = `${x || «y» in z}` catch e: [e]",
            Ok(json!(["m"])),
        ),
        (
            "c = false\ny = \"m\"\nz = [\"m\"]\ntry: s = `${c ? 1 : «y» in z}` catch e: [e]",
            Ok(json!(["m"])),
        ),
        (
            "xs = [1]\nc = true\ntry: r = c ? «1 in xs» : 2 catch e: [e]",
            Ok(json!([true])),
        ),
        (
            "xs = [1]\nc = false\nr = c ? «1 in xs» : 2\nr",
            Ok(json!(2)),
        ),
    ]);
}

#[test]
fn the_typed_node_of_a_throw_expression_walks_into_its_operand() {
    let alone = thrown(name("y"));
    let Ast::Operator(operator) = Ast::convert(&alone) else {
        panic!("a throw expression is an operator node");
    };
    assert_eq!(operator.walk(), [&name("y")]);
    for (source, roots) in [
        ("x ?? throw y", vec![name("x"), name("y")]),
        ("x || throw y + z", vec![name("x"), name("y"), name("z")]),
        ("c ? x : throw y", vec![name("c"), name("x"), name("y")]),
    ] {
        let parsed = expression(source);
        let Ast::Operator(operator) = Ast::convert(&parsed) else {
            panic!("{source} is an operator node");
        };
        assert_eq!(
            operator.walk(),
            roots.iter().collect::<Vec<_>>(),
            "{source}"
        );
    }
}

#[test]
fn a_program_that_needs_the_throw_run_reads_every_construct_of_the_earlier_runs() {
    twins(&[
        (
            "xs = [1, 2, 3]\nok = most v in xs: v > 0 || «\"never\"»\nok",
            Ok(json!(true)),
        ),
        (
            "o = {a: 1}\np = o.{a}\nr = p.a ?? «\"none\"»\nr",
            Ok(json!(1)),
        ),
        (
            "m = [1, 2; 3, 4]\nr = m[0] ?? «\"none\"»\nr",
            Ok(json!([1, 2])),
        ),
        (
            "o = {a: 1}\np = {**o, b: 2}\ntry: r = p.c ?? «\"none\"» catch e: [e]",
            Ok(json!(["none"])),
        ),
        (
            "xs = [1, 2]\nr = exactly 1 x in xs: x > 1 || «\"no\"»",
            Err("no (line 3, column 1)"),
        ),
        (
            "xs = [1, 2]\nd = the v in xs: v > 1\nr = d ?? «\"none\"»\nr",
            Ok(json!(2)),
        ),
        (
            "xs = [1]\nr = none x in xs: x > 1 || «\"z\"»",
            Err("z (line 3, column 1)"),
        ),
        (
            "n = 0\nrepeat 3 as i: n = n + (i ?? «\"no index\"»)\nn",
            Ok(json!(3)),
        ),
    ]);
    for (setup, line) in [
        ("m = [1, 2; 3, 4]", 3),
        ("o = {a: 1}\np = {**o, b: 2}", 4),
        ("xs = [1, 2]\nd = the v in xs: v > 1", 4),
        ("o = {a: 1}\np = o.{a}", 4),
        ("xs = [1, 2]\nok = most v in xs: v > 0", 4),
    ] {
        let program = format!("x = 1\n{setup}\nr = x ?? 2 throw \"c\"");
        assert_eq!(throw_nodes(&program), 0, "{program}");
        assert_eq!(
            failure(&program),
            format!("c (line {line}, column 12)"),
            "{program}"
        );
        let needing = format!("x = 1\n{setup}\nq = x ?? throw \"q\"\nr = x ?? 2 throw \"c\"");
        assert_eq!(throw_nodes(&needing), 1, "{needing}");
        assert_eq!(
            failure(&needing),
            format!("c (line {}, column 12)", line + 1),
            "{needing}"
        );
    }
}

#[test]
fn mustache_groups_never_read_throw_expressions() {
    for (source, expected) in [
        (
            "x = null\nr = \"{{x ?? throw 'a'}}\"\nr",
            json!("{{x ?? throw 'a'}}"),
        ),
        (
            "x = 0\nr = \"{{x || throw 'n'}}\"\nr",
            json!("{{x || throw 'n'}}"),
        ),
        (
            "x = true\nr = \"{{x ? 1 : throw 'n'}}\"\nr",
            json!("{{x ? 1 : throw 'n'}}"),
        ),
        (
            "x = 1\nq = x ?? throw \"q\"\nr = '{{x ?? throw \"a\"}} and {{x}}'\n[q, r]",
            json!([1, "{{x ?? throw \"a\"}} and 1"]),
        ),
        (
            "x = 2\nq = x ?? throw \"q\"\nr = \"{{`${x ?? throw 'a'}`}}\"\n[q, r]",
            json!([2, "{{`2`}}"]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn template_and_f_string_interpolations_read_throw_expressions() {
    twins(&[
        (
            "x = null\ntry: r = `${x ?? «'a'»}` catch e: [e]",
            Ok(json!(["a"])),
        ),
        (
            "x = null\ntry: r = f\"{x ?? «'a'»}\" catch e: [e]",
            Ok(json!(["a"])),
        ),
        ("x = 2\nr = `${x ?? «'a'»}!`\nr", Ok(json!("2!"))),
        ("x = 2\nr = f\"{x ?? «'a'»}!\"\nr", Ok(json!("2!"))),
        (
            "x = 2\nr = `${x ?? «'a'»}`\ntry: x = null catch e: [e, r]",
            Ok(json!(["a", "2"])),
        ),
        (
            "c = false\ntry: r = `${(5 if c else «9»)}` catch e: [e]",
            Ok(json!([9])),
        ),
    ]);
    for source in ["r = `${throw 1}`", "r = f\"{throw 1}\""] {
        assert_eq!(
            syntax_error(source),
            "SyntaxError: Unexpected keyword 'throw' (line 1, column 14)",
            "{source}"
        );
    }
}

fn coalescing_nest(depth: usize, throw: bool) -> String {
    let mut source = "\"last\"".to_string();
    for level in (0..depth).rev() {
        source = if throw {
            format!("x{level} ?? throw {source}")
        } else {
            format!("x{level} ?? oops({source})")
        };
    }
    source
}

fn body_nest(depth: usize, throw: bool) -> String {
    let mut source = "\"last\"".to_string();
    for level in (0..depth).rev() {
        source = if throw {
            format!("a{level} -> throw {source}")
        } else {
            format!("a{level} -> oops({source})")
        };
    }
    source
}

fn alternate_nest(depth: usize, throw: bool) -> String {
    let mut source = "\"last\"".to_string();
    for _ in 0..depth {
        source = if throw {
            format!("c ? 1 : throw {source}")
        } else {
            format!("c ? 1 : oops({source})")
        };
    }
    source
}

type Nest = fn(usize, bool) -> String;

#[test]
fn deep_throw_nests_stop_at_the_expression_depth_guard() {
    thread::Builder::new()
        .stack_size(LARGE_STACK)
        .spawn(|| {
            let nests: [(Nest, usize, usize); 3] = [
                (coalescing_nest, 61, 61),
                (body_nest, 61, 30),
                (alternate_nest, 61, 30),
            ];
            for (nest, written_deepest, twin_deepest) in nests {
                let parsed = |throw: bool| -> Vec<usize> {
                    (1..=70)
                        .filter(|&depth| {
                            let source = nest(depth, throw);
                            if throw {
                                parse(&format!("r = {source}")).is_ok()
                            } else {
                                parse(&format!("{HELPER}r = {source}")).is_ok()
                            }
                        })
                        .collect()
                };
                assert_eq!(parsed(true), (1..=written_deepest).collect::<Vec<_>>());
                assert_eq!(parsed(false), (1..=twin_deepest).collect::<Vec<_>>());
                let started = Instant::now();
                for depth in [written_deepest + 1, 200, 1_000, 10_000] {
                    assert!(
                        syntax_error(&format!("r = {}", nest(depth, true)))
                            .starts_with("SyntaxError: Expressions are nested too deeply"),
                        "{depth}"
                    );
                }
                assert!(
                    started.elapsed() < Duration::from_secs(60),
                    "{:?}",
                    started.elapsed()
                );
            }
            let names: String = (0..40).map(|level| format!("x{level} = null\n")).collect();
            let (written, twin) = (
                format!("{SPACER}{names}r = {}\n", coalescing_nest(40, true)),
                format!("{HELPER}{names}r = {}\n", coalescing_nest(40, false)),
            );
            assert_eq!(failure(&written), failure(&twin));
            assert_eq!(failure(&written), "last (line 42, column 1)");
            let alternates = |throw| format!("c = false\nr = {}\n", alternate_nest(30, throw));
            assert_eq!(
                failure(&format!("{SPACER}{}", alternates(true))),
                failure(&format!("{HELPER}{}", alternates(false)))
            );
            assert_eq!(
                failure(&format!("{SPACER}{}", alternates(true))),
                "last (line 3, column 1)"
            );
            assert_eq!(
                failure(&format!(
                    "{SPACER}c = false\nr = {}\n",
                    alternate_nest(61, true)
                )),
                "last (line 3, column 1)"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-throw-expressions-{label}-{}.nuc",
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
fn files_graphs_and_checks_read_throw_expressions() {
    let file = SourceFile::new("file");
    for (template, expected) in [
        (
            "x = 1\ny = x ?? «\"none\"»\ntry: x = null catch e: [e, x, y]\n",
            "[\"none\",1.0,1.0]\n",
        ),
        (
            "class Item\n$Item.unit = {kg: \"kilogram\"}[$Item.code] ?? «\"unknown unit\"»\na = Item(code=\"kg\")\ntry: Item(code=\"lb\") catch e: [e, Item.length, a.unit]\n",
            "[\"unknown unit\",1.0,\"kilogram\"]\n",
        ),
        (
            "xs = [3, 1]\ndoubled = xs.map(x -> x > 0 ? x * 2 : «\"bad \" + x»)\ntry: xs.push(-1) catch: [error, xs, doubled]\n",
            "[\"bad -1\",[3.0,1.0],[6.0,2.0]]\n",
        ),
        (
            "x = null\nr = 0\nif x ?? «\"a\" ? 1 : 2»:\n    r = 1\nr\n",
            "",
        ),
    ] {
        let (written, twin) = spellings(template);
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--json", "--graph"][..],
            &["--check"][..],
        ] {
            let mine = file.run(&written, options);
            let theirs = file.run(&twin, options);
            assert_eq!(mine.status.code(), theirs.status.code(), "{options:?}");
            assert_eq!(
                without_helper(&String::from_utf8(mine.stdout).unwrap()),
                without_helper(&String::from_utf8(theirs.stdout).unwrap()),
                "{options:?} {written}"
            );
            assert_eq!(mine.stderr, theirs.stderr, "{options:?} {written}");
        }
        if !expected.is_empty() {
            assert_eq!(
                String::from_utf8(file.run(&written, &["--json"]).stdout).unwrap(),
                expected
            );
        }
        assert!(file.run(&written, &["--check"]).stdout.is_empty());
    }
    let graph = String::from_utf8(
        file.run(
            "x = 1\nif x ?? throw \"a\": y = 2\nx = 3\ny\n",
            &["--graph"],
        )
        .stdout,
    )
    .unwrap();
    assert!(
        graph.contains("  if((x??throw \"a\")) [if]\n    reads    x\n"),
        "{graph}"
    );
    let failed = file.run("x = null\nr = x ?? throw \"none\"\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "none (line 2, column 1)\n"
    );
    let checked = file.run("x = null\nr = x ?? throw\n", &["--check"]);
    assert!(!checked.status.success(), "{checked:?}");
    assert_eq!(
        String::from_utf8(checked.stderr).unwrap(),
        "SyntaxError: Unexpected end of line (line 3, column 1)\n"
    );
    assert!(
        file.run("x = null\nr = x ?? throw \"none\"\n", &["--check"])
            .status
            .success()
    );
}

#[test]
fn repl_sessions_and_headers_buffer_as_their_helper_twins_do() {
    for (template, plain, json, errors) in [
        (
            "x = null\ny = x ?? «\"a\"»\nx = 1\ny = x ?? «\"a\"»\ny\nx = null\ny\n",
            "null\nnull\n1\n1\n1\n1\n",
            "null\nnull\n1.0\n1.0\n1.0\n1.0\n",
            "a (line 1, column 1)\na (line 1, column 1)\n",
        ),
        (
            "def f(m) =>\n    «m»\n\ntry: f(1) catch e: e\n",
            "null\nnull\n1\n",
            "null\nnull\n1.0\n",
            "",
        ),
        (
            "x = null\nr = 0\nif x ?? «\"a\"»\n    r = 1\n\nr\nx = 2\nif x ?? «\"a\"»\n    r = 3\n\nr\n",
            "null\nnull\n0\n0\n2\n3\n3\n",
            "null\nnull\n0.0\n0.0\n2.0\n3.0\n3.0\n",
            "a (line 1, column 1)\n",
        ),
        (
            "c = false\nr = 0\nif c ? 1 : «\"z\"»\n    r = 2\n\nr\nc = true\nif c ? 1 : «\"z\"»\n    r = 4\n\nr\n",
            "null\nfalse\n0\n0\ntrue\n4\n4\n",
            "null\nfalse\n0.0\n0.0\ntrue\n4.0\n4.0\n",
            "z (line 1, column 1)\n",
        ),
        (
            "n = 3\nwhile (n > 0 || «\"x\"») && n > 1\n    n -= 1\n\nn\nn = 0\nwhile (n > 0 || «\"x\"») && n > 1\n    n -= 1\n\nn\n",
            "null\n3\n2\n2\n0\n-1\n-1\n",
            "null\n3.0\n2.0\n2.0\n0.0\n-1.0\n-1.0\n",
            "ReferenceError: while is not defined (line 1, column 1)\nReferenceError: while is not defined (line 1, column 1)\n",
        ),
        (
            "x = null\nr = 0\nif false\n    r = 1\nelse if x ?? «\"e\"»\n    r = 2\n\nr\nx = 5\nif false\n    r = 1\nelse if x ?? «\"e\"»\n    r = 2\n\nr\n",
            "null\nnull\n0\n0\n5\n2\n2\n",
            "null\nnull\n0.0\n0.0\n5.0\n2.0\n2.0\n",
            "e (line 1, column 1)\n",
        ),
        (
            "x = null\nr = 0\nif false\n    r = 1\nelif x ?? «\"e\"»\n    r = 2\n\nr\nx = 5\nif false\n    r = 1\nelif x ?? «\"e\"»\n    r = 2\n\nr\n",
            "null\nnull\n0\n0\n5\n2\n2\n",
            "null\nnull\n0.0\n0.0\n5.0\n2.0\n2.0\n",
            "e (line 1, column 1)\n",
        ),
        (
            "c = true\nr = 0\nif c ? «\"a\"» : 1\n    r = 2\n\nr\nc = false\nif c ? «\"a\"» : 1\n    r = 3\n\nr\n",
            "null\ntrue\n0\n0\nfalse\n3\n3\n",
            "null\ntrue\n0.0\n0.0\nfalse\n3.0\n3.0\n",
            "a (line 1, column 1)\n",
        ),
        (
            "f = m -> «m»\ntry: f(2) catch e: e\ng = lambda m: m or «\"none\"»\ng(3)\ntry: g(0) catch e: e\n",
            "null\n[function]\n2\n[function]\n3\nnone\n",
            "null\n\"[function]\"\n2.0\n\"[function]\"\n3.0\n\"none\"\n",
            "",
        ),
        (
            "xs = [1, null]\nr = [x ?? «\"c\"» for x in xs]\nxs = [1, 2]\nr = [x ?? «\"c\"» for x in xs]\nr\n",
            "null\n1,null\n1,2\n1,2\n1,2\n",
            "null\n[1.0,null]\n[1.0,2.0]\n[1.0,2.0]\n[1.0,2.0]\n",
            "c (line 1, column 1)\n",
        ),
        (
            "x = null\nr = 0\nif x ?? «\"a\"»:\n    r = 1\n\nr\nn = 0\nwhile n < 2 || «\"stop\"»:\n    n += 1\n\nn\n",
            "null\nnull\n0\n0\n0\n0\n",
            "null\nnull\n0.0\n0.0\n0.0\n0.0\n",
            "a (line 1, column 1)\nstop (line 1, column 1)\n",
        ),
        (
            "class Item\n$Item.unit = {kg: \"kilogram\"}[$Item.code] ?? «\"unknown unit\"»\na = Item(code=\"kg\")\nItem(code=\"lb\")\nItem.length\na.unit\n",
            "null\nnull\nnull\n{\"code\":\"kg\",\"id\":\"a\",\"unit\":\"kilogram\"}\n1\nkilogram\n",
            "null\nnull\nnull\n{\"code\":\"kg\",\"id\":\"a\",\"unit\":\"kilogram\"}\n1.0\n\"kilogram\"\n",
            "unknown unit (line 1, column 1)\n",
        ),
        (
            "def g m =>\n    m > 0 ? m : «\"neg\"»\n\ng(4)\ng(-1)\n",
            "null\nnull\n4\n",
            "null\nnull\n4.0\n",
            "neg (line 1, column 1)\n",
        ),
        (
            "xs = [1, 2]\nif all x in xs: x > 0 || «\"bad\"»\n    r = 5\n\nr\n",
            "null\n1,2\n5\n5\n",
            "null\n[1.0,2.0]\n5.0\n5.0\n",
            "",
        ),
        (
            "x = null\nif x ?? «\"a\" ? 1 : 2»\n    r = 6\n\nr\nx = 4\nif (x ?? «\"a\"») ? 1 : 2\n    r = 7\n\nr\n",
            "null\nnull\n4\n7\n7\n",
            "null\nnull\n4.0\n7.0\n7.0\n",
            "1 (line 1, column 1)\nReferenceError: r is not defined (line 1, column 1)\n",
        ),
        (
            "x = 1\nif x ?? «\"a\" if x else «\"b\"»»\n    r = 8\n\nr\n",
            "null\n1\n8\n8\n",
            "null\n1.0\n8.0\n8.0\n",
            "",
        ),
    ] {
        let (written, twin) = spellings(template);
        for (options, expected) in [
            (&["--plain"][..], plain),
            (&["--plain", "--json"][..], json),
        ] {
            for newline in ["\n", "\r\n"] {
                let mine = repl(&format!("{written}.exit\n").replace('\n', newline), options);
                let theirs = repl(&format!("{twin}.exit\n").replace('\n', newline), options);
                assert!(mine.status.success(), "{options:?} {mine:?}");
                assert_eq!(mine.stdout, theirs.stdout, "{options:?} {written}");
                assert_eq!(mine.stderr, theirs.stderr, "{options:?} {written}");
                let stdout = String::from_utf8(mine.stdout).unwrap();
                let (_, values) = stdout.split_once(BANNER_END).unwrap();
                assert_eq!(values, expected, "{options:?} {written}");
                assert_eq!(
                    String::from_utf8(mine.stderr).unwrap(),
                    errors,
                    "{options:?} {written}"
                );
            }
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.200.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-200-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        assert!(throw_nodes(&record.code) > 0, "{}", record.id);
        assert!(count > 0, "{}", record.id);
        run_checked(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        );
    }
}

#[test]
fn parse_program_and_parse_expression_read_the_same_nodes() {
    let program = parse_program("r = x ?? throw \"a\"").unwrap();
    assert_eq!(program.positions, [Position::new(1, 1)]);
    assert_eq!(
        program.statements,
        vec![Stmt::Assign {
            target: name("r"),
            value: expression("x ?? throw \"a\""),
        }]
    );
    assert_eq!(
        expression("(x || throw \"a\") && true"),
        logical(
            LogicalOp::And,
            logical(LogicalOp::Or, name("x"), thrown(text("a"))),
            Expr::Bool(true)
        )
    );
    assert_eq!(
        expression("[x ?? throw \"a\", y || throw \"b\"]"),
        Expr::List(vec![
            logical(LogicalOp::Coalesce, name("x"), thrown(text("a"))),
            logical(LogicalOp::Or, name("y"), thrown(text("b"))),
        ])
    );
    for source in ["throw 1", "(throw 1)", "x ?? throw", "f(throw 1)"] {
        assert!(parse_expression(source).is_err(), "{source}");
    }
    let keyword: Vec<Token> = spanned("x ?? throw y")
        .into_iter()
        .map(|spanned| spanned.token)
        .collect();
    assert_eq!(keyword[2], Token::Keyword(Keyword::Throw));
}

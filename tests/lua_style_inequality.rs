mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{parse, parse_expression};
use nucleoid::{CompiledProgram, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid compares with the Lua inequality ~= exactly as with !=",
    "Nucleoid keeps ~= live in class level rules and renders it as !=",
    "Nucleoid uses ~= in conditions loops functions and lambdas and rolls back failed statements",
];
const REFERENCE_TITLE: &str = "Nucleoid compares values with the Lua inequality ~=";
const FEATURES_TITLE: &str =
    "Lua inequality keeps a thermostat's heating flag and its idle rooms live";
const EXAMPLES_TITLE: &str = "Lua inequality keeps a help desk's open tickets live";

const LUA: &str = "~=";
const BANG: &str = "!=";
const MARK: char = '\u{2260}';

const POSITIONS: [(&str, &str, &str); 34] = [
    ("declaration", "a = 1\nb = a \u{2260} 2\na = 2\nb", "false"),
    (
        "class-level rule",
        "class Order\n$Order.open = $Order.status \u{2260} \"done\"\no = Order(status=\"new\")\np = Order(status=\"done\")\no.status = \"done\"\n[o.open, p.open]",
        "[false,false]",
    ),
    (
        "if and else",
        "x = 1\nif x \u{2260} 3:\n    y = 1\nelse:\n    y = 2\ny",
        "1",
    ),
    (
        "elif",
        "x = 3\nif x \u{2260} 3:\n    y = 1\nelif x \u{2260} 4:\n    y = 2\ny",
        "2",
    ),
    ("then", "x = 1\nif x \u{2260} 3 then y = 1\ny", "1"),
    ("while", "n = 0\nwhile n \u{2260} 3:\n    n = n + 1\nn", "3"),
    (
        "try",
        "try: flag = 1 \u{2260} 2 catch: flag = 0\nflag",
        "true",
    ),
    ("all quantifier", "all n in [1, 2]: n \u{2260} 3", "true"),
    ("any quantifier", "any n in [1, 2]: n \u{2260} 1", "true"),
    (
        "comprehension condition",
        "[x for x in [1, 2, 3] if x \u{2260} 2]",
        "[1,3]",
    ),
    (
        "comprehension item",
        "[x \u{2260} 2 for x in [1, 2, 3]]",
        "[true,false,true]",
    ),
    (
        "fat arrow lambda",
        "xs = [1, 2, 3]\nys = xs.filter(x => x \u{2260} 2)\nxs.push(4)\nys",
        "[1,3,4]",
    ),
    (
        "thin arrow lambda",
        "[1, 2].filter(x -> x \u{2260} 1)",
        "[2]",
    ),
    (
        "python lambda",
        "[1, 2].filter(lambda x: x \u{2260} 1)",
        "[2]",
    ),
    (
        "def body",
        "def f(a, b):\n    return a \u{2260} b\n[f(1, \"1\"), f(1, 2)]",
        "[false,true]",
    ),
    (
        "braced function body",
        "function f(a) { return a \u{2260} 1 }\n[f(1), f(2)]",
        "[false,true]",
    ),
    (
        "function expression",
        "f = function(a) { return a \u{2260} 1 }\nf(2)",
        "true",
    ),
    (
        "method body",
        "class Q:\n    def differs(self, o):\n        return self.v \u{2260} o\nq = Q()\nq.v = 1\nq.differs(2)",
        "true",
    ),
    (
        "nested block in def",
        "def g(a):\n    if a \u{2260} 0:\n        return \"nz\"\n    return \"z\"\n[g(0), g(3)]",
        "[\"z\",\"nz\"]",
    ),
    ("assert statement", "assert: 1 \u{2260} 2, true\n1", "1"),
    ("assert call", "assert(1 \u{2260} 2, true)\n1", "1"),
    ("call argument", "String(1 \u{2260} 2)", "\"true\""),
    ("object value", "o = { a: 1 \u{2260} 2 }\no.a", "true"),
    (
        "conditional expression",
        "x = 1\nx \u{2260} 1 ? \"a\" : \"b\"",
        "\"b\"",
    ),
    ("operator section", "[1, 2, 3].filter(\u{2260} 2)", "[1,3]"),
    ("operator function", "(\u{2260})(1, 2)", "true"),
    (
        "abbreviated comparison",
        "x = 2\n[x > 1 and \u{2260} 3, x > 1 && \u{2260} 2]",
        "[true,false]",
    ),
    (
        "subscript selector call",
        "rows = [[1, 2], [3, 4]]\nrows.map(.[0]).filter(\u{2260} 1)",
        "[3]",
    ),
    (
        "comparison chains",
        "[1 \u{2260} 2 \u{2260} 3, 1 \u{2260} 2 == true, 1 < 2 \u{2260} 2 > 1]",
        "[true,true,false]",
    ),
    (
        "unary and arithmetic operands",
        "[!(1 \u{2260} 2), -1 \u{2260} 1, \"a\" + \"b\" \u{2260} \"ab\"]",
        "[false,true,false]",
    ),
    (
        "logical operands",
        "x = 1\n[x \u{2260} 1 || x \u{2260} 2, x \u{2260} 1 or x \u{2260} 2, x \u{2260} 2 and x \u{2260} 3]",
        "[true,true,true]",
    ),
    ("semicolons", "a = 1; b = a \u{2260} 1; b", "false"),
    ("no spaces", "a=1\nb=a\u{2260}2\nb", "true"),
    (
        "brackets across lines",
        "x = [\n    1 \u{2260} 2,\n    2 \u{2260} 2\n]\nx",
        "[true,false]",
    ),
];

const INTERPOLATED: [(&str, &str, &str); 7] = [
    ("template", "a = 1\nb = 2\n`${a \u{2260} b}`", "\"true\""),
    ("f-string", "a = 1\nb = 2\nf\"{a \u{2260} b}\"", "\"true\""),
    (
        "string template",
        "a = 1\nb = 2\n\"${a \u{2260} b}\"",
        "\"true\"",
    ),
    (
        "template in a string template",
        "a = 1\n\"${`${a \u{2260} 2}`}\"",
        "\"true\"",
    ),
    (
        "string template in a template",
        "a = 1\n`${\"${a \u{2260} 2}\"}`",
        "\"true\"",
    ),
    (
        "declared template",
        "a = 1\nt = `${a \u{2260} 2}`\na = 2\nt",
        "\"false\"",
    ),
    (
        "mustache groups beside an interpolation",
        "x = 1\n\"{{x}} ${x \u{2260} 2} {{x}}\"",
        "\"1 true 1\"",
    ),
];

const TEXT: [(&str, &str); 13] = [
    ("s = \"a ~= b\"\ns", "\"a ~= b\""),
    ("s = 'a ~= b'\ns", "\"a ~= b\""),
    ("x = 1 # ~= 2\nx", "1"),
    ("/* ~= */ 1", "1"),
    ("/a~=b/.test(\"a~=b\")", "true"),
    ("x = 1\n\"{{x ~= 2}}\"", "\"{{x ~= 2}}\""),
    ("\"{{1 ~= 2}}\"", "\"{{1 ~= 2}}\""),
    ("x = 1\n\"$x ~= 2\"", "\"1 ~= 2\""),
    ("`a ~= b`", "\"a ~= b\""),
    ("f\"a ~= {1}\"", "\"a ~= 1\""),
    ("x = 1\n`${x} ~= ${x}`", "\"1 ~= 1\""),
    ("x = 1\n\"{{x}} ~= {{x}}\"", "\"1 ~= 1\""),
    ("x = 1\n\"{{ x ~= ${x} }}\"", "\"{{ x ~= 1 }}\""),
];

const VALUES: [&str; 14] = [
    "1",
    "2",
    "\"1\"",
    "\"a\"",
    "\"A\"",
    "\"\"",
    "0",
    "true",
    "null",
    "undefined",
    "[1, [2]]",
    "[1, [\"2\"]]",
    "{a: 1}",
    "box",
];

#[derive(Deserialize)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn spelled(template: &str, operator: &str) -> String {
    template.replace(MARK, operator)
}

fn offset(source: &str, position: Position) -> usize {
    let start: usize = source
        .split('\n')
        .take(position.line - 1)
        .map(|line| line.len() + 1)
        .sum();
    let line = &source[start..];
    start
        + line
            .char_indices()
            .nth(position.column - 1)
            .map_or(line.len(), |(index, _)| index)
}

fn code_aliases(source: &str) -> Vec<usize> {
    tokenize(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .iter()
        .filter(|spanned| spanned.token == Token::NotEqual)
        .map(|spanned| offset(source, spanned.position))
        .filter(|&at| source[at..].starts_with(LUA))
        .collect()
}

fn bang_twin(source: &str) -> String {
    let mut twin = source.to_string();
    for at in code_aliases(source) {
        twin.replace_range(at..at + 1, "!");
    }
    twin
}

fn alias_twin(source: &str) -> String {
    let tree = parse(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    let mut twin = source.to_string();
    for (at, _) in source.match_indices(LUA) {
        let mut respelled = twin.clone();
        respelled.replace_range(at..at + 1, "!");
        if parse(&respelled).is_ok_and(|read| read == tree) {
            twin = respelled;
        }
    }
    twin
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

fn normalized(runtime: &Runtime, value: &Value) -> serde_json::Value {
    let json = renumbered(&runtime.serialize_json(value).unwrap());
    integral(serde_json::from_str(&json).unwrap())
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => Ok(normalized(runtime, &value)),
        Err(error) => Err(renumbered(&error.to_string())),
    }
}

fn graph_shape(runtime: &Runtime) -> String {
    let nodes: Vec<String> = runtime
        .graph
        .nodes()
        .map(|node| {
            let reads: Vec<String> = node.dependencies.iter().map(ToString::to_string).collect();
            let updates: Vec<String> = node.dependents.iter().map(ToString::to_string).collect();
            format!("{} [{}] {reads:?} {updates:?}", node.key, node.kind)
        })
        .collect();
    renumbered(&nodes.join("\n"))
}

fn expected(text: &str) -> serde_json::Value {
    integral(serde_json::from_str(text).unwrap_or_else(|error| panic!("{text}: {error}")))
}

fn same_as_twin(lua: &str, bang: &str) -> serde_json::Value {
    assert_ne!(lua, bang);
    let tree = parse(lua).unwrap_or_else(|error| panic!("{lua}: {error}"));
    assert_eq!(tree, parse(bang).unwrap(), "{lua}");
    Runtime::check(lua).unwrap_or_else(|error| panic!("{lua}: {error}"));
    let compiled = CompiledProgram::new(lua).unwrap();
    assert_eq!(
        compiled.to_source(),
        CompiledProgram::new(bang).unwrap().to_source(),
        "{lua}"
    );
    let mut written = Runtime::new();
    let mut twin = Runtime::new();
    let result = outcome_in(&mut written, lua);
    assert_eq!(result, outcome_in(&mut twin, bang), "{lua}");
    assert_eq!(graph_shape(&written), graph_shape(&twin), "{lua}");
    let mut replayed = Runtime::new();
    let value = replayed.run_compiled(&compiled).unwrap();
    assert_eq!(Ok(normalized(&replayed, &value)), result, "{lua}");
    result.unwrap_or_else(|error| panic!("{lua}: {error}"))
}

fn steps_as_twin(steps: &[&str]) -> Vec<Result<serde_json::Value, String>> {
    let mut written = Runtime::new();
    let mut twin = Runtime::new();
    let mut outcomes = Vec::new();
    for step in steps {
        let lua = spelled(step, LUA);
        let outcome = outcome_in(&mut written, &lua);
        assert_eq!(
            outcome,
            outcome_in(&mut twin, &spelled(step, BANG)),
            "{lua}"
        );
        assert_eq!(graph_shape(&written), graph_shape(&twin), "{lua}");
        outcomes.push(outcome);
    }
    outcomes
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

fn assertion_count(source: &str) -> usize {
    let statements = parse(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    common::assertions::protected_assertions(&statements).len()
}

fn run_checked(case: &common::Case, assertions: usize) -> (serde_json::Value, String) {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    (normalized(&runtime, &value), graph_shape(&runtime))
}

#[test]
fn every_position_reads_the_alias_exactly_as_its_bang_twin() {
    for (place, template, result) in POSITIONS {
        let lua = spelled(template, LUA);
        let bang = spelled(template, BANG);
        assert_eq!(bang_twin(&lua), bang, "{place}");
        assert_eq!(
            code_aliases(&lua).len(),
            template.matches(MARK).count(),
            "{place}"
        );
        assert_eq!(tokenize(&lua).unwrap(), tokenize(&bang).unwrap(), "{place}");
        assert_eq!(same_as_twin(&lua, &bang), expected(result), "{place}");
    }
}

#[test]
fn interpolations_of_every_template_form_read_the_alias() {
    for (place, template, result) in INTERPOLATED {
        let lua = spelled(template, LUA);
        let bang = spelled(template, BANG);
        assert!(code_aliases(&lua).is_empty(), "{place}");
        let respelled: Vec<Token> = tokenize(&lua)
            .unwrap()
            .into_iter()
            .map(|spanned| match spanned.token {
                Token::Template(text) => Token::Template(text.replace(LUA, BANG)),
                Token::FString(text) => Token::FString(text.replace(LUA, BANG)),
                Token::StringTemplate(text) => Token::StringTemplate(text.replace(LUA, BANG)),
                token => token,
            })
            .collect();
        let twin: Vec<Token> = tokenize(&bang)
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect();
        assert_eq!(respelled, twin, "{place}");
        assert_eq!(same_as_twin(&lua, &bang), expected(result), "{place}");
    }
}

#[test]
fn values_of_every_kind_compare_as_with_bang() {
    for left in VALUES {
        let comparisons: Vec<String> = VALUES
            .iter()
            .map(|right| format!("{left} {MARK} {right}"))
            .collect();
        let template = format!(
            "box = {{a: 1}}\nfound = [{}]\nfound",
            comparisons.join(", ")
        );
        let result = same_as_twin(&spelled(&template, LUA), &spelled(&template, BANG));
        let found = result.as_array().unwrap();
        assert_eq!(found.len(), VALUES.len(), "{left}");
        let itself = VALUES.iter().position(|value| *value == left).unwrap();
        assert_eq!(found[itself], json!(left == "{a: 1}"), "{left}");
    }
    assert_eq!(
        same_as_twin(
            "[1 ~= \"1\", null ~= undefined, 0 ~= \"\"]",
            "[1 != \"1\", null != undefined, 0 != \"\"]"
        ),
        json!([false, false, false])
    );
}

#[test]
fn liveness_dependencies_why_and_rollback_follow_the_twin() {
    let outcomes = steps_as_twin(&[
        "status = \"new\"",
        "open = status \u{2260} \"done\"",
        "limit = 2",
        "items = [1, 2, 3, 2]",
        "kept = items.filter(x => x \u{2260} limit)",
        "class Order\n$Order.late = $Order.days \u{2260} 0",
        "o = Order(days=0)",
        "[open, kept, o.late]",
        "status = \"done\"",
        "limit = 3",
        "o.days = 2",
        "[open, kept, o.late]",
        "items = 5",
        "[open, kept, items]",
        "(why open).map(e => e.rule)",
        "(affects status).map(e => e.rule)",
        "(why o.late).map(e => e.rule)",
        "if status \u{2260} \"done\":\n    reopened = true\nelse:\n    reopened = false",
        "status = \"new\"",
        "[open, reopened]",
    ]);
    let values: Vec<serde_json::Value> = outcomes
        .iter()
        .filter_map(|outcome| outcome.clone().ok())
        .collect();
    assert!(values.contains(&json!([true, [1, 3], false])));
    assert!(values.contains(&json!([false, [1, 2, 2], true])));
    assert!(values.contains(&json!([false, [1, 2, 2], [1, 2, 3, 2]])));
    assert!(values.contains(&json!(["open = status!=\"done\"", "status = \"done\""])));
    assert!(values.contains(&json!(["open = status!=\"done\""])));
    assert!(values.iter().any(|value| {
        value
            .get(0)
            .is_some_and(|rule| rule == "$Order.late = $Order.days!=0")
    }));
    assert_eq!(outcomes.last(), Some(&Ok(json!([true, true]))));
}

#[test]
fn text_keeps_its_accepted_reading() {
    for (source, result) in TEXT {
        assert!(source.contains(LUA), "{source}");
        assert!(code_aliases(source).is_empty(), "{source}");
        parse(source).unwrap_or_else(|error| panic!("{source}: {error}"));
        Runtime::check(source).unwrap_or_else(|error| panic!("{source}: {error}"));
        assert_eq!(
            outcome_in(&mut Runtime::new(), source),
            Ok(expected(result)),
            "{source}"
        );
    }
}

#[test]
fn a_mustache_group_stays_text_around_the_strings_own_interpolation() {
    let source = "x = 1\n\"{{ `${x ~= 2}` }}\"";
    assert!(code_aliases(source).is_empty());
    Runtime::check(source).unwrap();
    assert_eq!(
        outcome_in(&mut Runtime::new(), source),
        Ok(json!("{{ `true` }}"))
    );
    assert_eq!(
        outcome_in(&mut Runtime::new(), &source.replace(LUA, BANG)),
        Ok(json!("true"))
    );
}

#[test]
fn the_alias_only_compares_and_never_assigns() {
    for template in ["x \u{2260} 1", "x \u{2260} 1\nx", "let x \u{2260} 1"] {
        let lua = spelled(template, LUA);
        assert_eq!(
            parse(&lua).unwrap_or_else(|error| panic!("{lua}: {error}")),
            parse(&spelled(template, BANG)).unwrap(),
            "{lua}"
        );
    }
    for (template, result) in [
        ("x = 0\nx \u{2260} 1", "true"),
        ("x = 0\nx \u{2260} 1\nx", "0"),
        ("x = 0\ny = x \u{2260} 1\n[x, y]", "[0,true]"),
        ("box = {a: 1}\nbox.a \u{2260} 2", "true"),
        ("box = {a: 1}\nbox.a \u{2260} 2\nbox.a", "1"),
    ] {
        let lua = spelled(template, LUA);
        assert_eq!(
            same_as_twin(&lua, &spelled(template, BANG)),
            expected(result),
            "{lua}"
        );
    }
}

#[test]
fn expressions_read_the_alias_as_their_twins() {
    for template in [
        "a \u{2260} b",
        "f(a \u{2260} b, c)",
        "xs.filter(x => x \u{2260} 2)",
        "(\u{2260})",
        "x > 1 and \u{2260} 3",
        "`${a \u{2260} b}`",
    ] {
        let lua = spelled(template, LUA);
        assert_eq!(
            parse_expression(&lua).unwrap_or_else(|error| panic!("{lua}: {error}")),
            parse_expression(&spelled(template, BANG)).unwrap(),
            "{lua}"
        );
    }
}

#[test]
fn every_new_case_runs_its_assertions_and_gives_what_its_bang_twin_gives() {
    let mut aliases = 0;
    let mut assertions = 0;
    let titles = SPEC_TITLES
        .into_iter()
        .chain([REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE]);
    for title in titles {
        let case = own_case(title);
        let count = assertion_count(&case.source);
        assert!(count > 0, "{title} asserts its behavior");
        assert!(case.expected.is_some(), "{title} declares its return");
        let found = code_aliases(&case.source).len();
        assert!(found > 0, "{title} reads the alias");
        let twin = common::Case {
            title: format!("{title}, spelled with !="),
            source: bang_twin(&case.source),
            expected: case.expected.clone(),
        };
        assert!(code_aliases(&twin.source).is_empty(), "{title}");
        assert_eq!(
            twin.source.matches(LUA).count(),
            case.source.matches(LUA).count() - found,
            "{title} keeps the alias text of its strings and comments"
        );
        assert_eq!(
            parse(&case.source).unwrap(),
            parse(&twin.source).unwrap(),
            "{title}"
        );
        assert_eq!(
            run_checked(&case, count),
            run_checked(&twin, count),
            "{title}"
        );
        aliases += found;
        assertions += count;
    }
    assert_eq!((aliases, assertions), (23, 7));
}

#[test]
fn the_documents_show_the_cases_they_name() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Lua-style inequality\n\n```\n")
        .expect("the language reference documents the Lua inequality");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[true,false,true]"));
    for line in [
        "left ~= right                          Lua spelling: exactly left != right, wherever != stands; text keeps its ~= (NUC 278)",
        "[root contract](../nucleoid.spec.md#lua-style-inequality)",
        "- Lua inequality: `~=`, adjacent characters, a second spelling of `!=`; see",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    for (document, link, contract) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 278](docs/nuc-0278.md)",
            "(nucleoid.spec.md#lua-style-inequality)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 278](nuc-0278.md)",
            "(../nucleoid.spec.md#lua-style-inequality)",
        ),
    ] {
        assert!(document.contains(link), "{link}");
        assert!(document.contains(contract), "{contract}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Lua-style inequality\n")
        .expect("the specification states the Lua inequality");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for text in [
        format!("`{first}`"),
        format!("`{last}`"),
        "[NUC 278](docs/nuc-0278.md)".to_string(),
        "`tests/lua_style_inequality.rs`".to_string(),
    ] {
        assert!(contract.contains(&text), "{text}");
    }
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    assert!(grammar.contains("\nNOT_EQUAL        ::= '!=' | '~='\n"));
}

#[test]
fn the_synthesized_records_run_their_returns_and_read_a_code_alias() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.278.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-278-{:04}", index + 1));
        let respelled = alias_twin(&record.code);
        assert_ne!(respelled, record.code, "{}", record.id);
        let count = assertion_count(&record.code);
        let case = common::Case {
            title: record.description.clone(),
            source: record.code.clone(),
            expected: record.returns.clone(),
        };
        let twin = common::Case {
            title: record.description.clone(),
            source: respelled,
            expected: record.returns.clone(),
        };
        assert_eq!(
            run_checked(&case, count),
            run_checked(&twin, count),
            "{}",
            record.id
        );
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-lua-style-inequality-{label}-{}.nuc",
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
        std::fs::remove_file(&self.0).unwrap();
    }
}

fn piped(source: &str, options: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .args(options)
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
        .write_all(source.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn lines(bytes: &[u8]) -> Vec<String> {
    std::str::from_utf8(bytes)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn files_and_standard_input_read_the_alias_in_every_output_mode() {
    let file = SourceFile::new("file");
    let program = "status = \"new\"\nnote = \"a ~= b\"  # ~= stays text\nopen = status ~= \"done\"\nlate = [1, 2].filter(x => x ~= 2)\nassert: open, status != \"done\"\nstatus = \"done\"\n[open, late, note, (why open)[0].rule]";
    let twin = bang_twin(program);
    assert_eq!(twin.matches(LUA).count(), 2);
    for newline in ["\n", "\r\n"] {
        let written = program.replace('\n', newline);
        let spelled = twin.replace('\n', newline);
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--state"][..],
            &["--dot"][..],
            &["--error-format", "json"][..],
        ] {
            let read = file.run(&written, options);
            let twin_read = file.run(&spelled, options);
            assert!(read.status.success(), "{options:?} {read:?}");
            assert!(read.stderr.is_empty(), "{options:?} {read:?}");
            assert!(!read.stdout.is_empty(), "{options:?}");
            assert_eq!(lines(&read.stdout), lines(&twin_read.stdout), "{options:?}");
        }
        let json = file.run(&written, &["--json"]);
        assert_eq!(
            lines(&json.stdout).first().map(String::as_str),
            Some("[false,[1.0],\"a ~= b\",\"open = status!=\\\"done\\\"\"]")
        );
        let checked = file.run(&written, &["--check"]);
        assert!(checked.status.success(), "{checked:?}");
        assert!(checked.stdout.is_empty() && checked.stderr.is_empty());
        let standard = piped(&written, &["--stdin", "--json"]);
        assert!(standard.status.success(), "{standard:?}");
        assert_eq!(lines(&standard.stdout), lines(&json.stdout));
    }
}

struct Workspace(PathBuf);

impl Workspace {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-lua-style-inequality-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn session(&self, input: &str) -> (Vec<String>, Vec<String>) {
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

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("{} stays: {error}", self.0.display());
        }
    }
}

const TWIN_SESSIONS: [&str; 3] = [
    "status = \"new\"\nopen = status \u{2260} \"done\"\n.json on\n[open, 1 \u{2260} \"1\", \"a ~= b\"]\nxs = [1, 2, 3]\nxs.filter(\u{2260} 2)\n(why open)[0].rule\nstatus = \"done\"\nopen\nif open \u{2260} true: flag = 1\nflag\n.exit\n",
    "a = 1\ndef f(x):\n    return x \u{2260} 2\n\nf(a)\n.exit\n",
    "a = 1\nif a > 0:\n    b = a \u{2260} 2\n\nb\n.exit\n",
];

#[test]
fn piped_sessions_read_the_alias_as_their_twins() {
    let workspace = Workspace::new("sessions");
    for template in TWIN_SESSIONS {
        let (shown, errors) = workspace.session(&spelled(template, LUA));
        assert!(errors.is_empty(), "{template}: {errors:?}");
        assert_eq!(
            (shown, errors),
            workspace.session(&spelled(template, BANG)),
            "{template}"
        );
    }
    let (shown, _) = workspace.session(&spelled(TWIN_SESSIONS[0], LUA));
    for line in [
        "[true,false,\"a ~= b\"]",
        "[1.0,3.0]",
        "\"open = status!=\\\"done\\\"\"",
        "false",
        "1.0",
    ] {
        assert!(shown.iter().any(|shown| shown == line), "{line}: {shown:?}");
    }
}

#[test]
fn saved_sessions_keep_the_alias_and_load_it_back() {
    let workspace = Workspace::new("saved");
    let session = "status = \"new\"\nopen = status ~= \"done\"\nnote = \"a ~= b\"\nif open:\n    seen = status ~= \"old\"\n\n.save inequality.nuc\n.exit\n";
    let (_, errors) = workspace.session(session);
    assert!(errors.is_empty(), "{errors:?}");
    let path = workspace.file("inequality.nuc");
    let written = std::fs::read_to_string(&path).unwrap();
    assert_eq!(written.matches(LUA).count(), 3);
    let (_, errors) = workspace.session(&bang_twin(session));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(bang_twin(&written), std::fs::read_to_string(&path).unwrap());
    std::fs::write(&path, &written).unwrap();
    let (loaded, errors) =
        workspace.session(".load inequality.nuc\n.json on\n[open, seen, note]\n.exit\n");
    assert!(errors.is_empty(), "{errors:?}");
    assert!(
        loaded.iter().any(|line| line == "[true,true,\"a ~= b\"]"),
        "{loaded:?}"
    );
}

#[test]
fn undo_and_redo_quote_the_alias_as_typed() {
    let workspace = Workspace::new("undo");
    let session = "a = 1\nb = a ~= 2\n.undo\n.redo\nb\n.exit\n";
    let (shown, errors) = workspace.session(session);
    assert!(errors.is_empty(), "{errors:?}");
    let (twin, errors) = workspace.session(&bang_twin(session));
    assert!(errors.is_empty(), "{errors:?}");
    let quoted: Vec<String> = twin.iter().map(|line| line.replace(BANG, LUA)).collect();
    assert_eq!(shown, quoted);
    for line in ["Undid 'b = a ~= 2'.", "Redid 'b = a ~= 2'.", "true"] {
        assert!(shown.iter().any(|shown| shown == line), "{line}: {shown:?}");
    }
}

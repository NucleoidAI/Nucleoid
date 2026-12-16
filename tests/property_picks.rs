mod common;

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use nucleoid::expression::Expression;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Expr, Stmt, parse, parse_expression};
use nucleoid::{ErrorKind, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid picks the properties of a found instance into a live record",
    "Nucleoid picks properties in a lambda over a class and follows its instances",
    "Nucleoid picks properties in a class level rule and rolls back a failed statement",
];
const REFERENCE_TITLE: &str = "Nucleoid picks properties of an instance into a live record";
const README_TITLE: &str = "Property picks keep a public view of every user";
const EXAMPLES_TITLE: &str = "Property picks give every robot a live position";

struct Counterpart {
    title: &'static str,
    written: &'static str,
    spelled: &'static str,
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        written: "due = Order.find(o -> o.urgent).{code, total}",
        spelled: "due = {code: Order.find(.urgent).code total: Order.find(.urgent).total}",
        before: 53,
        after: 45,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        written: "shelf = Book.map(b -> b.{title, year})",
        spelled: "shelf = [{title: b.title year: b.year} for b in Book]",
        before: 79,
        after: 75,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        written: "$Panel.size = $Panel.{w, h}",
        spelled: "$Panel.size = {w: .w h: .h}",
        before: 93,
        after: 90,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        written: "card = ann.{name, age}",
        spelled: "card = {name: ann.name age: ann.age}",
        before: 56,
        after: 51,
    },
    Counterpart {
        title: README_TITLE,
        written: "team = User.map(u -> u.{name, role})",
        spelled: "team = [{name: u.name role: u.role} for u in User]",
        before: 71,
        after: 67,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        written: "$Robot.pos = $Robot.{x, y}",
        spelled: "$Robot.pos = {x: .x y: .y}",
        before: 60,
        after: 57,
    },
];

const RECEIVERS: [(&str, &str, &str, &[&str], &str); 14] = [
    (
        "name",
        "o = {a: 1, b: 2, c: 3}",
        "o",
        &["o.a = 9", "o.z = 8", "o = {a: 4, b: 5}"],
        "o.a",
    ),
    (
        "member",
        "w = {o: {a: 1, b: 2, c: 3}}",
        "w.o",
        &["w.o.a = 9", "w.o = {a: 4, b: 5}", "w = {o: {z: 8}}"],
        "w.o.a",
    ),
    (
        "subscript",
        "q = {a: 1, b: 2, c: 3}\nxs = [q]",
        "xs[0]",
        &["q.a = 9", "xs = [{a: 4, b: 5}]"],
        "q.a",
    ),
    (
        "instance",
        "class P\np = P(a=1, b=2, c=3)",
        "p",
        &["p.a = 9", "p.z = 8", "p = P(a=4)"],
        "p.a",
    ),
    (
        "call",
        "o = {a: 1, b: 2, c: 3}\ndef f() => o",
        "f()",
        &["o.a = 9", "o = {a: 4, b: 5}"],
        "o.a",
    ),
    (
        "version",
        "o = {a: 1, b: 2, c: 3}\no = {a: 4, b: 5, c: 6}",
        "o@first",
        &["o.a = 9", "o = {a: 7}"],
        "o.a",
    ),
    (
        "pick",
        "o = {a: 1, b: 2, c: 3}",
        "o.{a, b, c}",
        &["o.a = 9", "o = {a: 4, b: 5}"],
        "o.a",
    ),
    ("class", "class P\nP(a=1, b=2)", "P", &["P(a=3)"], "P"),
    ("string", "", "\"abc\"", &[], ""),
    ("list", "", "[1, 2]", &[], ""),
    ("number", "", "(5)", &[], ""),
    ("null", "", "null", &[], ""),
    ("held null", "n = null", "n", &["n = {a: 1, b: 2}"], "n"),
    ("undefined", "", "u", &["u = {a: 1}"], "u"),
];

const POSITIONS: [(&str, &str, &str); 19] = [
    ("declaration", "r = PICK", "r"),
    ("statement", "", "(PICK)"),
    ("function", "def g() => PICK", "g()"),
    ("return", "def g():\n    return PICK", "g()"),
    ("lambda", "h = [0].map(k -> PICK)", "h"),
    ("argument", "def same(x) => x\nr = same(PICK)", "r"),
    ("list", "r = [PICK, 1]", "r"),
    ("object", "r = {k: PICK}", "r"),
    ("comprehension", "r = [PICK for k in [1, 2]]", "r"),
    ("conditional", "r = PICK if true else 0", "r"),
    ("condition", "s = 0\nif (PICK) != null: s = 1", "s"),
    ("template", "r = `${ PICK }`", "r"),
    ("f-string", "r = f\"{ PICK }\"", "r"),
    ("string template", "r = \"${ PICK }\"", "r"),
    ("assertion", "assert: [PICK].length, 1", "[PICK]"),
    ("snapshot", "r := PICK", "r"),
    ("quantifier", "r = all k in [PICK]: k != null", "r"),
    ("loop", "out = []\nfor k in [PICK]: out.push(k)", "out"),
    ("is", "r is PICK", "r"),
];

const NAMES: [&str; 12] = [
    "a",
    "a, b",
    "b, a",
    "a, b, c",
    "a, a",
    "a, z",
    "value",
    "a, value",
    "a, b,",
    "\na,\nb\n",
    "a, length",
    "is, the",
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

fn interpolations(raw: &str) -> Vec<&str> {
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
        found.push(&raw[begin..end]);
        start = (end + 1).min(raw.len());
    }
    found
}

fn f_string_interpolations(raw: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = raw;
    while let Some(open) = rest.find('{') {
        if rest[open + 1..].starts_with('{') {
            rest = &rest[open + 2..];
            continue;
        }
        let body = &rest[open + 1..];
        let mut depth = 0_usize;
        let mut end = body.len();
        for (index, character) in body.char_indices() {
            match character {
                '{' => depth += 1,
                '}' if depth == 0 => {
                    end = index;
                    break;
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        found.push(&body[..end]);
        rest = &body[(end + 1).min(body.len())..];
    }
    found
}

fn dotted_braces(source: &str) -> usize {
    let Ok(tokens) = tokenize(source) else {
        return 0;
    };
    let mut found = tokens
        .windows(2)
        .filter(|pair| pair[0].token == Token::Dot && pair[1].token == Token::LeftBrace)
        .count();
    for spanned in &tokens {
        match &spanned.token {
            Token::Template(raw) | Token::StringTemplate(raw) => {
                found += interpolations(raw)
                    .into_iter()
                    .map(dotted_braces)
                    .sum::<usize>();
            }
            Token::FString(raw) => {
                found += f_string_interpolations(raw)
                    .into_iter()
                    .map(dotted_braces)
                    .sum::<usize>();
            }
            _ => {}
        }
    }
    found
}

fn picks(source: &str) -> usize {
    parse(source).map_or(0, |statements| {
        format!("{statements:?}").matches("Pick { object: ").count()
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

fn json_of(runtime: &Runtime, value: &Value) -> serde_json::Value {
    integral(serde_json::from_str(&runtime.serialize_json(value).unwrap()).unwrap())
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    let mut runtime = Runtime::new();
    match runtime.run(source) {
        Ok(value) => Ok(json_of(&runtime, &value)),
        Err(error) => Err(error.to_string()),
    }
}

fn evaluate(source: &str) -> serde_json::Value {
    outcome(source).unwrap_or_else(|error| panic!("{source}: {error}"))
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

fn spell(receiver: &str, names: &str) -> String {
    let mut spelled = String::from("({");
    let mut name = String::new();
    for character in names.chars().chain([' ']) {
        if character.is_ascii_alphanumeric() || character == '_' {
            name.push(character);
            continue;
        }
        if !name.is_empty() {
            write!(spelled, "{name}: {receiver}.{name}").unwrap();
            name.clear();
        }
        spelled.push(character);
    }
    spelled.pop();
    spelled.push_str("})");
    spelled
}

fn renumbered(text: &str) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find("obj:") {
        result.push_str(&rest[..found + 4]);
        let tail = &rest[found + 4..];
        let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
        let id = &tail[..digits];
        if digits > 0 {
            let index = match seen.iter().position(|known| known == id) {
                Some(index) => index,
                None => {
                    seen.push(id.to_string());
                    seen.len() - 1
                }
            };
            write!(result, "#{index}").unwrap();
        }
        rest = &tail[digits..];
    }
    result.push_str(rest);
    result
}

fn swapped(text: &str, from: &str, to: &str) -> String {
    if to.starts_with('{') {
        text.replace(&format!("${{{from}"), &format!("${{{to}"))
            .replace(&format!("{{{from}"), &format!("{{ {to}"))
            .replace(from, to)
    } else {
        text.replace(from, to)
    }
}

fn replaced(value: serde_json::Value, from: &str, to: &str) -> serde_json::Value {
    match value {
        serde_json::Value::String(text) => serde_json::Value::String(swapped(&text, from, to)),
        serde_json::Value::Array(items) => serde_json::Value::Array(
            items
                .into_iter()
                .map(|item| replaced(item, from, to))
                .collect(),
        ),
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (swapped(&key, from, to), replaced(value, from, to)))
                .collect(),
        ),
        other => other,
    }
}

fn collapsed(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find("obj:#") {
        result.push_str(&rest[..found + 5]);
        let tail = &rest[found + 5..];
        let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
        rest = &tail[digits..];
    }
    result.push_str(rest);
    result
}

fn distinct(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Array(items) => {
            let mut kept = Vec::new();
            for item in items.into_iter().map(distinct) {
                if !kept.contains(&item) {
                    kept.push(item);
                }
            }
            serde_json::Value::Array(kept)
        }
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, distinct(value)))
                .collect(),
        ),
        other => other,
    }
}

fn merged_line(line: &str) -> String {
    let line = collapsed(line);
    if !line.contains("obj:#") {
        return line;
    }
    if let Some(Ok(value)) = line
        .strip_prefix("=> ")
        .map(serde_json::from_str::<serde_json::Value>)
    {
        return format!("=> {}", distinct(value));
    }
    let mut tokens: Vec<&str> = Vec::new();
    for token in line.split(' ') {
        if !tokens.contains(&token) {
            tokens.push(token);
        }
    }
    tokens.join(" ")
}

fn merged(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for block in text.split_inclusive("---\n") {
        let mut lines: Vec<String> = Vec::new();
        for line in block.lines().map(merged_line) {
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
        for line in lines {
            result.push_str(&line);
            result.push('\n');
        }
    }
    result
}

fn graph_text(runtime: &Runtime) -> String {
    let mut text = String::new();
    for node in runtime.graph.nodes() {
        write!(text, "{} [{}]", node.key, node.kind).unwrap();
        for key in &node.dependencies {
            write!(text, " <{key}").unwrap();
        }
        for key in runtime.graph.shape_dependencies(&node.key) {
            write!(text, " ~{key}").unwrap();
        }
        for key in &node.dependents {
            write!(text, " >{key}").unwrap();
        }
        text.push('\n');
    }
    text
}

fn session(steps: &[String], renderings: Option<(&str, &str)>) -> String {
    let mut runtime = Runtime::new();
    let mut text = String::new();
    for (index, step) in steps.iter().enumerate() {
        let shown = match runtime.run(step) {
            Ok(value) => match runtime.serialize_json(&value) {
                Ok(serialized) => {
                    let value = integral(serde_json::from_str(&serialized).unwrap());
                    match renderings {
                        Some((pick, twin)) => replaced(value, pick, twin).to_string(),
                        None => value.to_string(),
                    }
                }
                Err(error) => format!("unserialized {error}"),
            },
            Err(error) => match renderings {
                Some((pick, twin)) => swapped(&error.to_string(), pick, twin),
                None => error.to_string(),
            },
        };
        let graph = match renderings {
            Some((pick, twin)) => swapped(&graph_text(&runtime), pick, twin),
            None => graph_text(&runtime),
        };
        write!(text, "#{index}\n=> {shown}\n{graph}---\n").unwrap();
    }
    renumbered(&text)
}

fn rendering(source: &str) -> Option<String> {
    parse_expression(source)
        .ok()
        .map(|expression| expression.to_string())
}

fn compare(pick: &str, twin: &str, steps: &[&str]) -> Result<bool, String> {
    let picked: Vec<String> = steps
        .iter()
        .map(|step| step.replace("PICK", pick))
        .collect();
    let spelled: Vec<String> = steps
        .iter()
        .map(|step| step.replace("PICK", twin))
        .collect();
    match (parse(&picked[0]), parse(&spelled[0])) {
        (Ok(_), Ok(_)) => {}
        (Err(_), Err(_)) => return Ok(false),
        (written, accepted) => {
            return Err(format!("{}\n{written:?}\n{accepted:?}", picked[0]));
        }
    }
    let renderings = rendering(pick).zip(rendering(twin));
    let written = session(
        &picked,
        renderings
            .as_ref()
            .map(|(pick, twin)| (pick.as_str(), twin.as_str())),
    );
    let accepted = session(&spelled, None);
    let fresh = pick.matches(".{").count() > 1;
    let (written, accepted) = if fresh {
        (merged(&written), merged(&accepted))
    } else {
        (written, accepted)
    };
    if written == accepted {
        Ok(true)
    } else {
        Err(format!(
            "{}\n{written}\n=========\n{}\n{accepted}",
            picked.join("\n;;\n"),
            spelled.join("\n;;\n")
        ))
    }
}

fn grid() -> Vec<(String, String, Vec<String>)> {
    let mut programs = Vec::new();
    for (_, setup, receiver, updates, affected) in RECEIVERS {
        for (position, declare, read) in POSITIONS {
            for names in NAMES {
                if names.contains('\n')
                    && matches!(
                        position,
                        "return" | "template" | "f-string" | "string template"
                    )
                {
                    continue;
                }
                let pick = format!("{receiver}.{{{names}}}");
                let twin = spell(receiver, names);
                let mut steps = vec![format!("{setup}\n{declare}").trim().to_string()];
                steps.push(read.to_string());
                for update in updates {
                    steps.push((*update).to_string());
                    steps.push(read.to_string());
                }
                if let Some(first) = updates.first() {
                    steps.push(format!("{first}\nthrow \"ROLLBACK\""));
                    steps.push(read.to_string());
                }
                steps.push("why r".to_string());
                if !affected.is_empty() {
                    steps.push(format!("affects {affected}"));
                }
                programs.push((pick, twin, steps));
            }
        }
    }
    programs
}

struct Comparison {
    failures: Vec<String>,
    unparsed: Vec<String>,
}

fn compare_all(programs: &[(String, String, Vec<String>)]) -> Comparison {
    let workers = 6;
    let chunk = programs.len().div_ceil(workers);
    let results: Vec<(String, Result<bool, String>)> = thread::scope(|scope| {
        let handles: Vec<_> = programs
            .chunks(chunk)
            .map(|programs| {
                thread::Builder::new()
                    .stack_size(64 * 1024 * 1024)
                    .spawn_scoped(scope, move || {
                        programs
                            .iter()
                            .map(|(pick, twin, steps)| {
                                let steps: Vec<&str> = steps.iter().map(String::as_str).collect();
                                (steps[0].replace("PICK", pick), compare(pick, twin, &steps))
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap()
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap())
            .collect()
    });
    let mut comparison = Comparison {
        failures: Vec::new(),
        unparsed: Vec::new(),
    };
    for (source, result) in results {
        match result {
            Ok(true) => {}
            Ok(false) => comparison.unparsed.push(source),
            Err(failure) => comparison.failures.push(failure),
        }
    }
    comparison
}

#[test]
fn only_the_new_cases_write_picks_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(dotted_braces(&case.source) > 0, new, "{}", case.title);
        assert_eq!(picks(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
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
    assert_eq!(assertions, 6);
    assert_eq!(returns, 6);
    assert_eq!(cases, 1611);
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
            case.source.matches(counterpart.written).count(),
            1,
            "{}",
            counterpart.title
        );
        let spelled = case
            .source
            .replace(counterpart.written, counterpart.spelled);
        assert_eq!(picks(&case.source), 1, "{}", counterpart.title);
        assert_eq!(picks(&spelled), 0, "{}", counterpart.title);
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
    assert_eq!((before, after), (412, 385));
}

#[test]
fn the_new_cases_stand_after_nuc_199_and_before_nuc_177() {
    let [(_, spec), (_, reference), (_, readme), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid applies semicolon rows in a class level rule and rolls back a failed statement",
            "Nucleoid interpolates f-strings and keeps them live",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid writes a grid row by row with semicolons and keeps it live",
            "Nucleoid interpolates f-strings and string templates",
        ),
        (
            &readme,
            &[README_TITLE][..],
            "Semicolon rows lay out a grid that follows its fill color",
            "F-strings and string templates keep a shop's price tags live",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Semicolon rows draw a live image of every shape",
            "F-strings and string templates keep a weather report live",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} is in its document"))
        };
        let mut order = vec![position(previous)];
        order.extend(own.iter().map(|title| position(title)));
        order.push(position(following));
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{own:?}");
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Property picks\n\n```\n")
        .expect("the language reference documents property picks");
    let (example, _) = section.split_once("```").unwrap();
    let case = common::cases(include_str!("reference.md"))
        .into_iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .expect("the reference case is in the executable reference");
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected.as_deref(),
        Some("{\"name\":\"Ann\",\"age\":37}")
    );
    for line in [
        "[NUC 201](nuc-0201.md)",
        "record = person.{name, age}            pick properties: {name: person.name, age: person.age} (NUC 201)",
        "[property picks](../nucleoid.spec.md#property-picks)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let spreads = reference.find("\n### Object spread entries\n").unwrap();
    let picked = reference.find("\n### Property picks\n").unwrap();
    let operators = reference.find("\n### Operators\n").unwrap();
    assert!(spreads < picked && picked < operators);
    let starred = reference
        .find("\nrecord = {**base, \"qty\": 1}            ")
        .unwrap();
    let summary = reference.find("\nrecord = person.{name, age} ").unwrap();
    assert!(starred < summary);
    assert!(include_str!("../FEATURES.md").contains("[NUC 201](docs/nuc-0201.md)"));
    assert!(include_str!("../docs/examples.md").contains("[NUC 201](nuc-0201.md)"));
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let starred = specification
        .find("\n## Double-star spread entries\n")
        .unwrap();
    let loops = specification.find("\n## While loops\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## Property picks\n")
        .expect("the specification states property picks");
    assert!(starred < before.len() && before.len() < loops);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    assert!(contract.contains("`tests/property_picks.rs`"));
    assert!(contract.contains("[NUC 201](docs/nuc-0201.md)"));
    assert!(!contract.contains("```"));
}

#[test]
fn a_pick_is_one_node_that_renders_and_parses_back() {
    for (source, receiver, properties, shown) in [
        ("o.{a, b}", "o", &["a", "b"][..], "o.{a,b}"),
        ("o.{a}", "o", &["a"][..], "o.{a}"),
        ("o.{b, a, b}", "o", &["b", "a", "b"][..], "o.{b,a,b}"),
        ("o.{a, b,}", "o", &["a", "b"][..], "o.{a,b}"),
        ("o.{\na,\nb\n}", "o", &["a", "b"][..], "o.{a,b}"),
        ("o.{ a ,b }", "o", &["a", "b"][..], "o.{a,b}"),
        ("o . {a}", "o", &["a"][..], "o.{a}"),
        ("w.o.{a}", "w.o", &["a"][..], "w.o.{a}"),
        ("f(1).{a}", "f(1)", &["a"][..], "f(1).{a}"),
        ("xs[0].{a}", "xs[0]", &["a"][..], "xs[0].{a}"),
        ("o@first.{a}", "o@first", &["a"][..], "o@first.{a}"),
        ("$P.{a, b}", "$P", &["a", "b"][..], "$P.{a,b}"),
        ("this.{a}", "this", &["a"][..], "this.{a}"),
        ("P.{length}", "P", &["length"][..], "P.{length}"),
        ("(a + b).{c}", "a + b", &["c"][..], "(a+b).{c}"),
        ("o.{a}.{a}", "o.{a}", &["a"][..], "o.{a}.{a}"),
        (
            "o.{value, is, the}",
            "o",
            &["value", "is", "the"][..],
            "o.{value,is,the}",
        ),
        (
            "\"ab\".{length}",
            "\"ab\"",
            &["length"][..],
            "(\"ab\").{length}",
        ),
        ("5.{a}", "5", &["a"][..], "(5).{a}"),
        ("null.{a}", "null", &["a"][..], "(null).{a}"),
        ("o@1.{a}", "o@1", &["a"][..], "(o@1).{a}"),
        ("(-o).{a}", "-o", &["a"][..], "(-o).{a}"),
        ("(c ? a : b).{d}", "c ? a : b", &["d"][..], "((c?a:b)).{d}"),
        ("(b |> why).{a}", "b |> why", &["a"][..], "(b|>why).{a}"),
        (
            "[1, 2].{length}",
            "[1, 2]",
            &["length"][..],
            "[1,2].{length}",
        ),
        (
            "o.{a}[0, 1].{b}",
            "o.{a}[0, 1]",
            &["b"][..],
            "o.{a}[0][1].{b}",
        ),
    ] {
        let expression =
            parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"));
        let Expr::Pick {
            object,
            properties: names,
        } = &expression
        else {
            panic!("{source}: {expression:?}");
        };
        assert_eq!(**object, parse_expression(receiver).unwrap(), "{source}");
        assert_eq!(names, properties, "{source}");
        assert_eq!(expression.to_string(), shown, "{source}");
        assert_eq!(parse_expression(shown).unwrap(), expression, "{source}");
        let statement = format!("r = {source}");
        let parsed = tree(&statement);
        assert_eq!(parsed, tree(&format!("r = {shown}")), "{source}");
    }
    for (source, expected) in [
        ("o.{a}.b", "o.{a}.b"),
        ("o.{a}[0]", "o.{a}[0]"),
        ("o.{a}(1)", "o.{a}(1)"),
        ("o.{a}@first", "o.{a}@first"),
        ("[o.{a}, o.{b}]", "[o.{a},o.{b}]"),
        ("o.{a} == o.{b}", "o.{a}==o.{b}"),
        ("-o.{a}", "-o.{a}"),
        (
            "(exactly (exactly) .{k} x in xs: x)",
            "(exactly (exactly.{k}) x in xs:x)",
        ),
        (
            "(exactly (is).{a} x in xs: x)",
            "(exactly (is.{a}) x in xs:x)",
        ),
        (
            "(exactly o.{a}.a x in xs: x)",
            "(exactly o.{a}.a x in xs:x)",
        ),
        (
            "(at most -o.{a}.a x in xs: x)",
            "(at most -o.{a}.a x in xs:x)",
        ),
    ] {
        let expression =
            parse_expression(source).unwrap_or_else(|error| panic!("{source}: {error}"));
        assert_eq!(expression.to_string(), expected, "{source}");
        assert_eq!(parse_expression(expected).unwrap(), expression, "{source}");
    }
    for (picked, member) in [
        ("w.o.{a}", "w.o.a"),
        ("f(1).{a, b}", "f(1).a"),
        ("$P.{a}", "$P.a"),
        ("this.{a}", "this.a"),
        ("xs[0].{a}", "xs[0].a"),
        ("o@first.{a}", "o@first.a"),
        ("(b |> why).{a}", "(b |> why).a"),
    ] {
        let written = parse_expression(picked).unwrap();
        let read = parse_expression(member).unwrap();
        assert_eq!(written.first(), read.first(), "{picked}");
        assert_eq!(written.object(), read.object(), "{picked}");
        assert_eq!(
            written.contains_reasoning(),
            read.contains_reasoning(),
            "{picked}"
        );
    }
    let nested = parse_expression("w.o.{a}").unwrap();
    assert_eq!(nested.first(), Some(&Expr::Identifier("w".to_string())));
    assert_eq!(nested.object(), Some(&parse_expression("w.o").unwrap()));
    assert!(
        parse_expression("(b |> why).{a}")
            .unwrap()
            .contains_reasoning()
    );
    assert!(!parse_expression("o.{a}").unwrap().contains_reasoning());
    assert_eq!(tree("o.{a}"), tree("(o.{a})"));
    assert_eq!(
        evaluate("o = {a: 1, b: 2}\nr = o.{a, b}\nwhy r")[0]["rule"],
        json!("r = o.{a,b}")
    );
    assert_eq!(
        parse_expression("o.{}").unwrap_err().to_string(),
        "SyntaxError: Expected a property but found '{' (line 1, column 4)"
    );
    assert_eq!(
        parse_expression("o.{a b}").unwrap_err().to_string(),
        "SyntaxError: Expected a property but found '{' (line 1, column 4)"
    );
    assert_eq!(
        parse_expression("o.{a}.{}").unwrap_err().to_string(),
        "SyntaxError: Expected a property but found '{' (line 1, column 8)"
    );
}

#[test]
fn picks_give_what_their_spelled_literals_give() {
    let programs = grid();
    assert!(programs.len() > 3000, "{}", programs.len());
    let started = Instant::now();
    let comparison = compare_all(&programs);
    assert!(
        comparison.failures.is_empty(),
        "{} of {} differ:\n{}",
        comparison.failures.len(),
        programs.len(),
        comparison
            .failures
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n#########\n")
    );
    assert_eq!(comparison.unparsed.len(), 22, "{:#?}", comparison.unparsed);
    assert!(
        comparison
            .unparsed
            .iter()
            .all(|source| source.starts_with("r = f\"{ \"abc\".{")
                || source.starts_with("r = \"${ \"abc\".{")),
        "{:#?}",
        comparison.unparsed
    );
    assert!(
        started.elapsed() < Duration::from_secs(600),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn class_level_rules_methods_and_bodies_pick_as_their_spelled_literals_do() {
    let mut programs = Vec::new();
    for names in NAMES {
        programs.push((
            format!("$P.{{{names}}}"),
            spell("$P", names),
            vec![
                "class P\n$P.r = PICK\np = P(a=1, b=2, c=3)".to_string(),
                "p.r".to_string(),
                "p.a = 9".to_string(),
                "p.r".to_string(),
                "q = P(a=4, b=5)".to_string(),
                "q.r".to_string(),
                "p.z = 8".to_string(),
                "p.r".to_string(),
                "p.b = 7\nthrow \"ROLLBACK\"".to_string(),
                "p.r".to_string(),
                "why p.r".to_string(),
                "affects p.a".to_string(),
            ],
        ));
        if names.contains('\n') {
            continue;
        }
        for receiver in ["this", "self"] {
            programs.push((
                format!("{receiver}.{{{names}}}"),
                spell(receiver, names),
                vec![
                    "class P:\n    def m(self): return PICK\np = P(a=1, b=2, c=3)\nr = p.m()"
                        .to_string(),
                    "r".to_string(),
                    "p.a = 9".to_string(),
                    "r".to_string(),
                    "p.m()".to_string(),
                    "why r".to_string(),
                ],
            ));
            programs.push((
                format!("{receiver}.{{{names}}}"),
                spell(receiver, names),
                vec![
                    "class P:\n    r = PICK\np = P(a=1, b=2)".to_string(),
                    "p".to_string(),
                ],
            ));
        }
        programs.push((
            format!("$P.{{{names}}}"),
            spell("$P", names),
            vec![
                "class P\nP(a=1, b=2, c=3)\nif PICK != null: throw \"seen\"".to_string(),
                "P(a=4)".to_string(),
            ],
        ));
    }
    let comparison = compare_all(&programs);
    assert!(
        comparison.failures.is_empty(),
        "{} differ:\n{}",
        comparison.failures.len(),
        comparison
            .failures
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n#########\n")
    );
    assert_eq!(comparison.unparsed.len(), 0, "{:#?}", comparison.unparsed);
    for (picked, spelled, error) in [
        (
            "class Item\n$Item.a = $Item.{a}\n1",
            "class Item\n$Item.a = {a: $Item.a}\n1",
            "TypeError: Circular Dependency (line 2, column 1)",
        ),
        (
            "class Item\n$Item.a = $Item.{b}\n$Item.b = $Item.{a}\n1",
            "class Item\n$Item.a = {b: $Item.b}\n$Item.b = {a: $Item.a}\n1",
            "TypeError: Circular Dependency (line 3, column 1)",
        ),
    ] {
        assert_eq!(outcome(picked), Err(error.to_string()), "{picked}");
        assert_eq!(outcome(spelled), Err(error.to_string()), "{spelled}");
    }
    for (picked, spelled, reads) in [
        (
            "$P.{a, value, b}",
            "{a: $P.a, value: $P.value, b: $P.b}",
            &["a", "b"][..],
        ),
        ("$P.{value}", "{value: $P.value}", &[][..]),
        ("$P.q.{a}", "{a: $P.q.a}", &["q"][..]),
        ("$Q.{a}", "{a: $Q.a}", &[][..]),
    ] {
        let written = parse_expression(picked).unwrap();
        let literal = parse_expression(spelled).unwrap();
        assert_eq!(
            Expression::new(&written).class_properties("P"),
            reads,
            "{picked}"
        );
        assert_eq!(
            Expression::new(&literal).class_properties("P"),
            reads,
            "{spelled}"
        );
    }
}

#[test]
fn a_receiver_runs_once_however_many_names_the_pick_holds() {
    let define = "log = []\no = {a: 1, b: 2, c: 3}\ndef f():\n    log.push(1)\n    return o\n";
    for (picked, spelled, once, per_name) in [
        (
            "def g() => f().{a, b}\n[g(), log.length]",
            "def g() => {a: f().a, b: f().b}\n[g(), log.length]",
            json!([{"a": 1, "b": 2}, 1]),
            json!([{"a": 1, "b": 2}, 2]),
        ),
        (
            "def g() => f().{a, b, c}\n[g(), log.length]",
            "def g() => {a: f().a, b: f().b, c: f().c}\n[g(), log.length]",
            json!([{"a": 1, "b": 2, "c": 3}, 1]),
            json!([{"a": 1, "b": 2, "c": 3}, 3]),
        ),
        (
            "f().{a, b}\nlog.length",
            "({a: f().a, b: f().b})\nlog.length",
            json!(1),
            json!(2),
        ),
        (
            "def g() => f().{a, value}\n[g().a, log.length]",
            "def g() => {a: f().a, value: f().value}\n[g().a, log.length]",
            json!([1, 1]),
            json!([1, 2]),
        ),
        (
            "def g() => f().{a, a}\n[g(), log.length]",
            "def g() => {a: f().a, a: f().a}\n[g(), log.length]",
            json!([{"a": 1}, 1]),
            json!([{"a": 1}, 2]),
        ),
    ] {
        assert_eq!(evaluate(&format!("{define}{picked}")), once, "{picked}");
        assert_eq!(
            evaluate(&format!("{define}{spelled}")),
            per_name,
            "{spelled}"
        );
    }
    let search = "class Order\nseen = []\nOrder(code=1, urgent=false)\nOrder(code=2, urgent=true)\ndef hit(o):\n    seen.push(o.code)\n    return o.urgent\n";
    assert_eq!(
        evaluate(&format!(
            "{search}r = Order.find(o -> hit(o)).{{code, urgent}}\n[r, seen]"
        )),
        json!([{"code": 2, "urgent": true}, [1, 2]])
    );
    assert_eq!(
        evaluate(&format!(
            "{search}r = {{code: Order.find(o -> hit(o)).code, urgent: Order.find(o -> hit(o)).urgent}}\n[r, seen]"
        )),
        json!([{"code": 2, "urgent": true}, [1, 2, 1, 2]])
    );
    for (source, reads) in [
        (
            "o = {a: 1, b: 2, c: 3}\nr = o.{a, b, c}.{a, b}",
            "r [variable] <o <obj:#0.a <obj:#0.b <obj:#0.c <obj:#1.a <obj:#1.b\n",
        ),
        (
            "o = {a: 1, b: 2, c: 3}\nr = {a: o.{a, b, c}.a, b: o.{a, b, c}.b}",
            "r [variable] <o <obj:#0.a <obj:#0.b <obj:#0.c <obj:#1.a <obj:#2.b\n",
        ),
        (
            "o = {a: 1, b: 2, c: 3}\nr = o.{a, b, c}.{a, a}",
            "r [variable] <o <obj:#0.a <obj:#0.b <obj:#0.c <obj:#1.a\n",
        ),
        (
            "o = {a: 1, b: 2, c: 3}\nr = {a: o.{a, b, c}.a, a: o.{a, b, c}.a}",
            "r [variable] <o <obj:#0.a <obj:#0.b <obj:#0.c <obj:#1.a <obj:#2.a\n",
        ),
    ] {
        let mut runtime = Runtime::new();
        runtime.run(source).unwrap();
        let graph = renumbered(&graph_text(&runtime));
        assert!(graph.contains(reads), "{source}\n{graph}");
    }
}

#[test]
fn snapshots_undefined_receivers_and_observers_follow_their_spelled_literals() {
    for (picked, spelled, expected) in [
        (
            "o = {a: 1}\nx = 0\nif o.z.{a, value}: x = 1\nx",
            "o = {a: 1}\nx = 0\nif {a: o.z.a, value: o.z.value}: x = 1\nx",
            Err("ReferenceError: o.z is not defined (line 3, column 1)"),
        ),
        (
            "o = {a: 1}\nx = 0\nif o.z.{a}: x = 1\nx",
            "o = {a: 1}\nx = 0\nif {a: o.z.a}: x = 1\nx",
            Ok(json!(1)),
        ),
        (
            "o = {a: 1}\nr = o.z.{a, value} ?? 5\nr",
            "o = {a: 1}\nr = {a: o.z.a, value: o.z.value} ?? 5\nr",
            Err("ReferenceError: o.z is not defined (line 2, column 1)"),
        ),
        (
            "o = {a: 1}\nr = o.z.{a} ?? 5\nr",
            "o = {a: 1}\nr = {a: o.z.a} ?? 5\nr",
            Ok(json!({})),
        ),
        (
            "xs = [{a: 1}]\nr = xs.map(x -> x.z.{a, value})\nr",
            "xs = [{a: 1}]\nr = xs.map(x -> ({a: x.z.a, value: x.z.value}))\nr",
            Err("ReferenceError: x.z is not defined (line 2, column 1)"),
        ),
        (
            "xs = [{a: 1}]\nr = xs.map(x -> x.z.{a})\nr",
            "xs = [{a: 1}]\nr = xs.map(x -> ({a: x.z.a}))\nr",
            Ok(json!([{}])),
        ),
        (
            "o = {a: 1}\nt = 1\nr = [o.value.{a}, t]\no = {a: 2}\nt = 2\nr",
            "o = {a: 1}\nt = 1\nr = [{a: o.value.a}, t]\no = {a: 2}\nt = 2\nr",
            Ok(json!([{"a": 1}, 2])),
        ),
        (
            "o = {a: 1}\nt = 1\nr = [o.value.{a}, t]\no.a = 3\nt = 2\nr",
            "o = {a: 1}\nt = 1\nr = [{a: o.value.a}, t]\no.a = 3\nt = 2\nr",
            Ok(json!([{"a": 3}, 2])),
        ),
        (
            "x = 1\nr = (x |> why).{length}\n(model |> stated).length + (model |> derived).length",
            "x = 1\nr = {length: (x |> why).length}\n(model |> stated).length + (model |> derived).length",
            Ok(json!(1)),
        ),
        (
            "r is [[a].{length} for k in [1]]\nr",
            "r is [({length: [a].length}) for k in [1]]\nr",
            Err("ReferenceError: a is not defined (line 1, column 1)"),
        ),
        (
            "r is [[a].{length}, b]\nr",
            "r is [({length: [a].length}), b]\nr",
            Ok(json!([{"length": 1}, "b"])),
        ),
    ] {
        let expected = expected.map_err(str::to_string);
        assert_eq!(outcome(picked), expected, "{picked}");
        assert_eq!(outcome(spelled), expected, "{spelled}");
    }
    assert_eq!(
        evaluate("x = 1\nr = 5\n(model |> stated).length + (model |> derived).length"),
        json!(2)
    );
}

#[test]
fn a_pick_is_no_target_and_fails_as_a_call_result_does() {
    let prefix = "o = {a: 1}\ndef abc() => o\n";
    for (form, error, checks) in [
        (
            "TARGET = 1",
            "SyntaxError: Cannot assign to TARGET (line 3, column 1)",
            true,
        ),
        (
            "TARGET = 1 = 2",
            "SyntaxError: Cannot assign to TARGET (line 3, column 1)",
            true,
        ),
        (
            "delete TARGET",
            "SyntaxError: Cannot delete TARGET (line 3, column 1)",
            true,
        ),
        (
            "[TARGET] = [1]",
            "SyntaxError: Cannot assign to [TARGET] (line 3, column 1)",
            true,
        ),
        (
            "TARGET[0] = 1",
            "SyntaxError: Cannot assign to TARGET[0] (line 3, column 1)",
            true,
        ),
        (
            "TARGET += 1",
            "SyntaxError: Invalid compound assignment target (line 3, column 7)",
            false,
        ),
        (
            "TARGET -= 1",
            "SyntaxError: Invalid compound assignment target (line 3, column 7)",
            false,
        ),
        (
            "TARGET *= 2",
            "SyntaxError: Invalid compound assignment target (line 3, column 7)",
            false,
        ),
        (
            "TARGET ||= 1",
            "SyntaxError: Invalid compound assignment target (line 3, column 7)",
            false,
        ),
        (
            "TARGET ??= 1",
            "SyntaxError: Unexpected '=' (line 3, column 11)",
            false,
        ),
        (
            "TARGET := 1",
            "SyntaxError: Invalid value assignment target (line 3, column 7)",
            false,
        ),
        (
            "TARGET++",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
            false,
        ),
        (
            "TARGET--",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
            false,
        ),
        (
            "r = TARGET++",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
            false,
        ),
        (
            "TARGET =",
            "SyntaxError: Unexpected end of line (line 4, column 1)",
            false,
        ),
        (
            "{x: TARGET} = {x: 1}",
            "SyntaxError: Unexpected ':' (line 3, column 5)",
            false,
        ),
        (
            "TARGET is 2",
            "ReferenceError: is is not defined (line 3, column 7)",
            true,
        ),
    ] {
        let call = format!("{prefix}{}\n", form.replace("TARGET", "abc()"));
        let pick = format!("{prefix}{}\n", form.replace("TARGET", "o.{a}"));
        assert_eq!(
            outcome(&call),
            Err(error.replace("TARGET", "abc()")),
            "{form}"
        );
        assert_eq!(
            outcome(&pick),
            Err(error.replace("TARGET", "o.{a}")),
            "{form}"
        );
        assert_eq!(Runtime::check(&call).is_ok(), checks, "{form}");
        assert_eq!(Runtime::check(&pick).is_ok(), checks, "{form}");
    }
    for form in [
        "++TARGET",
        "--TARGET",
        "r = ++TARGET",
        "TARGET++ + 1",
        "TARGET.b = 2",
        "delete TARGET.a",
    ] {
        let call = format!("{prefix}{}", form.replace("TARGET", "abc()"));
        let pick = format!("{prefix}{}", form.replace("TARGET", "o.{a}"));
        assert_eq!(outcome(&pick), outcome(&call), "{form}");
        assert!(outcome(&pick).is_ok(), "{form}");
    }
    assert_eq!(
        evaluate("o = {a: 1, b: 2}\no.{a}.b = 2\ndelete o.{a}.a\no"),
        json!({"a": 1, "b": 2})
    );
    assert_eq!(
        syntax_error("o = {a: 1}\nfor o.{a} in [1]: r = 1"),
        "SyntaxError: Expected 'of' in for statement (line 2, column 6)"
    );
    assert_eq!(
        syntax_error("o = {a: 1}\nfor o.{a} in [1]: r = 1"),
        syntax_error("o = {a: 1}\nfor o.a in [1]: r = 1")
    );
    assert_eq!(
        syntax_error("o = {a: 1}\ndef f(o.{a}) => 1"),
        "SyntaxError: Expected ')' but found '.' (line 2, column 8)"
    );
    let error = Runtime::new().run("o = {a: 1}\no.{a} = 2").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax);
    assert_eq!(error.message(), "Cannot assign to o.{a}");
    assert_eq!(
        outcome("o = {a: 1}\nx = o.{a} |> why"),
        Err("TypeError: Cannot explain o.{a} (line 2, column 1)".to_string())
    );
}

#[test]
fn the_accepted_readings_stay() {
    for (source, expected) in [
        ("b = 5\nt = \"x {{ b }}.{b} y\"\nt", json!("x 5.{b} y")),
        ("b = 5\nt = \"x ${b}.{b} y\"\nt", json!("x 5.{b} y")),
        ("b = 5\nt = \"x $b.{b} y\"\nt", json!("x 5.{b} y")),
        (
            "o = {a: 1}\nt = \"x {{ o.{a} }} y\"\nt",
            json!("x {{ o.{a} }} y"),
        ),
        (
            "o = {a: 1}\nt = 'x {{ o.{a} }} y'\nt",
            json!("x {{ o.{a} }} y"),
        ),
        (
            "o = {a: 1}\nt = \"x {{o.a}} and {{ o.{a} }}\"\nt",
            json!("x 1 and {{ o.{a} }}"),
        ),
        ("s = \"a.{b}\"\ns", json!("a.{b}")),
        ("x = 1 # o.{a}\nx", json!(1)),
        ("r = /.{2}/\nr", json!(".{2}")),
        ("y = 5\nt = `${y}.{a}`\nt", json!("5.{a}")),
        ("y = 5\nt = f\"{y}.{{a}}\"\nt", json!("5.{a}")),
        ("o = {a: 1, b: 2}\n{a, b} = o\n[a, b]", json!([1, 2])),
        ("a = 1\nb = 2\nr = {a, b}\nr", json!({"a": 1, "b": 2})),
        ("o = {a: 1}\nr = {...o, b: 2}\nr", json!({"a": 1, "b": 2})),
        ("o = {a: 1}\nr = {**o, b: 2}\nr", json!({"a": 1, "b": 2})),
        ("o = {a: 1}\nr = {a: o.a b: 2}\nr", json!({"a": 1, "b": 2})),
        ("r = {p: 1}\nr.q = .p + 1\nr.q", json!(2)),
        ("f = x => { y = x; y + 1 }\nf(2)", json!(null)),
        ("o = {a: 1}\nx = (o\n.a)\nx", json!(1)),
        ("o = {a: 1}\nr = (o.\na)\nr", json!(1)),
        (
            "xs = [1, 2]\nr = xs.map(x -> ({v: x}))\nr",
            json!([{"v": 1}, {"v": 2}]),
        ),
        ("if true: {x = 1}\nx", json!(1)),
        ("o = {a: 1}\nr = o.a\n{r}", json!(1)),
        ("o = {a: {b: 1}}\nr = o.a.b\nr", json!(1)),
        ("o = {a: 1}\nr = [o.a, {b: 2}]\nr", json!([1, {"b": 2}])),
        (
            "class Q\nQ(a=1, flag=true)\nr = Q.find(.flag).a\nr",
            json!(1),
        ),
    ] {
        assert_eq!(dotted_braces(source), 0, "{source}");
        assert_eq!(picks(source), 0, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    let why = evaluate("y = 5\nt = `${y |> why .{a}}`\nt");
    assert!(
        why.as_str()
            .is_some_and(|text| text.starts_with("[object obj:")),
        "{why}"
    );
    for (source, error) in [
        (
            "o = {a: 1}\nr = o.a{b: 2}\nr",
            "SyntaxError: Unexpected ':' (line 2, column 12)",
        ),
        (
            "o = {a: 1}\nr = o\n{a: 2}\nr",
            "SyntaxError: Unexpected ':' (line 3, column 5)",
        ),
        (
            "o = {a: 1}\nr = o.\na\nr",
            "SyntaxError: Expected a property but found end of line (line 3, column 1)",
        ),
        (
            "o = {a: 1}\nr = o?.a\nr",
            "SyntaxError: Unexpected '.' (line 2, column 8)",
        ),
        (
            "xs = [1, 2]\nr = xs.map(x => {v: x})\nr",
            "SyntaxError: Unexpected ':' (line 2, column 21)",
        ),
        (
            "o = {a: 1}\nr = o.a\n.a",
            "SyntaxError: Unexpected '.' (line 3, column 2)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
}

#[test]
fn malformed_picks_keep_their_accepted_errors() {
    let property = "SyntaxError: Expected a property but found '{'";
    for (line, column) in [
        ("r = o.{}", 8),
        ("r = o.{b: a}", 8),
        ("r = o.{a.b}", 8),
        ("r = o.{\"a\"}", 8),
        ("r = o.{'a'}", 8),
        ("r = o.{[k]}", 8),
        ("r = o.{a b}", 8),
        ("r = o.{class}", 8),
        ("r = o.{this}", 8),
        ("r = o.{self}", 8),
        ("r = o.{$P}", 8),
        ("r = o.{1}", 8),
        ("r = o.{a,,b}", 8),
        ("r = o.{,a}", 8),
        ("r = o.{a", 8),
        ("r = o.{a,", 8),
        ("r = o.{...a}", 8),
        ("r = o.{**a}", 8),
        ("r = o.{a: 1}", 8),
        ("r = o.{{a}}", 8),
        ("r = o.{a; b}", 8),
        ("r = o.{a, b c}", 8),
        ("r = o.{if}", 8),
        ("r = o.{true}", 8),
        ("r = o.{null}", 8),
        ("r = o.{in}", 8),
        ("r = o.{not}", 8),
        ("r = o.{and}", 8),
        ("r = o.{new}", 8),
        ("r = o.{def}", 8),
        ("r = o.{return}", 8),
        ("r = o.{of}", 8),
        ("r = o.{-a}", 8),
        ("r = o.{a-b}", 8),
        ("r = o.{a.}", 8),
        ("r = o.{@a}", 8),
        ("r = o.{a@first}", 8),
        ("r = o.{\n    a\n}", 7),
        ("r = o.{\n    a,\n    b\n}", 7),
        ("r = o.{#a\n}", 7),
        ("r = [o.{a]", 9),
        ("r = (o.{a)", 9),
    ] {
        let source = format!("o = {{a: 1, b: 2}}\n{line}\nr");
        assert_eq!(
            syntax_error(&source),
            format!("{property} (line 2, column {column})"),
            "{line}"
        );
        assert_eq!(picks(&source), 0, "{line}");
    }
    for (source, error) in [
        (
            "o = {a: 1}\nr = o?.{a}",
            "SyntaxError: Unexpected '.' (line 2, column 8)",
        ),
        (
            "o = {a: 1}\nr = .{a}",
            "SyntaxError: Unexpected '.' (line 2, column 6)",
        ),
        (
            "o = {a: 1}\n.{a}",
            "SyntaxError: Unexpected '.' (line 2, column 2)",
        ),
        (
            "class P\n$P.c = .{a}",
            "SyntaxError: Unexpected '.' (line 2, column 9)",
        ),
        (
            "class Q\nQ(a=1)\nr = Q.find(.{a})",
            "SyntaxError: Unexpected '.' (line 3, column 13)",
        ),
        (
            "o = {a: 1}\nr = o.\n{a}\nr",
            "SyntaxError: Expected a property but found end of line (line 3, column 1)",
        ),
        (
            "o = {a: 1}\nr = o. # note\n{a}\nr",
            "SyntaxError: Expected a property but found end of line (line 3, column 1)",
        ),
        (
            "y = 1\nt = f\"x {y |> why .{a}} y\"",
            "SyntaxError: Unexpected '.' in f-string expression (line 2, column 19)",
        ),
        (
            "y = 1\nt = \"x ${y |> why .{a}} y\"",
            "SyntaxError: Unexpected '.' in template expression (line 2, column 19)",
        ),
    ] {
        assert_eq!(syntax_error(source), error, "{source}");
    }
    for group in [
        "{}", "{a b}", "{a,,b}", "{,a}", "{1}", "{class}", "{\"a\"}", "{a: 1}", "{{a}}", "{a; b}",
        "{a.b}", "{...a}", "{-a}",
    ] {
        for (form, error) in [
            (
                "r = exactly o.GROUP.a x in xs: x > 1\nr",
                "Expected a property but found '{' (line 3, column 16)",
            ),
            (
                "r = 0\nif at least o.GROUP.a k in xs: k > 0: r = 1\nr",
                "Expected ':' but found identifier 'least' (line 4, column 7)",
            ),
            (
                "r = 0\nif at least o.GROUP.a k in xs: k > 0\n    r = 1\n\nr",
                "Expected ':' but found identifier 'least' (line 4, column 7)",
            ),
            (
                "r = [at most o.GROUP.a x in xs: x > 0]\nr",
                "Expected ']' but found identifier 'most' (line 3, column 9)",
            ),
        ] {
            let source = format!(
                "o = {{a: 1, b: 2}}\nxs = [1, 2]\n{}",
                form.replace("GROUP", group)
            );
            assert_eq!(
                syntax_error(&source),
                format!("SyntaxError: {error}"),
                "{source}"
            );
            assert_eq!(picks(&source), 0, "{source}");
        }
    }
}

#[test]
fn inputs_that_failed_to_parse_now_read_picks_or_report_a_further_error() {
    let object = "o = {a: 1, b: 2}\n";
    for (line, expected) in [
        ("r = o.{a, b}\nr", json!({"a": 1, "b": 2})),
        ("r = o.{a, b,}\nr", json!({"a": 1, "b": 2})),
        ("r = o.{a,b,}\nr", json!({"a": 1, "b": 2})),
        ("r = o.{\na,\nb\n}\nr", json!({"a": 1, "b": 2})),
        ("r = o.{a, b\n}\nr", json!({"a": 1, "b": 2})),
        ("r = o.{a # c\n}\nr", json!({"a": 1})),
        ("r = o.{a,\n\n}\nr", json!({"a": 1})),
        ("r = o.{\n\na\n\n}\nr", json!({"a": 1})),
        ("r = o.{a}.{b}\nr", json!({})),
        ("r = o . {a}\nr", json!({"a": 1})),
        ("r = o .{a}\nr", json!({"a": 1})),
        ("r = o. {a}\nr", json!({"a": 1})),
        ("r = o.{ a }\nr", json!({"a": 1})),
        ("x = (o.\n{a})\nx", json!({"a": 1})),
        ("x = (o\n.{a})\nx", json!({"a": 1})),
        ("x = (o.{\n  a,\n  b\n})\nx", json!({"a": 1, "b": 2})),
        ("x = [o.{\n    a\n  }]\nx", json!([{"a": 1}])),
        ("r := o.{a}\no.a = 5\nr", json!({"a": 1})),
        ("r = o.{value}\nr", json!({"value": {"a": 1, "b": 2}})),
        (
            "r = o.{a, value}\nr",
            json!({"a": 1, "value": {"a": 1, "b": 2}}),
        ),
        (
            "r = o.{is, the, all, why, affects, type, length}\nr",
            json!({}),
        ),
        ("r = 5.{a}\nr", json!({})),
        ("r = (5).{a}\nr", json!({})),
        ("r = \"ab\".{length}\nr", json!({"length": 2})),
        ("r = [1, 2].{length}\nr", json!({"length": 2})),
        ("r = null.{a}\nr", json!({})),
        ("n = null\nr = n.{a}\nr", json!(null)),
        ("{a} = o.{a}\na", json!(1)),
        ("t = `x ${o.{a}.a} y`\no.a = 5\nt", json!("x 5 y")),
        ("t = f\"x {o.{a}.a} y\"\no.a = 5\nt", json!("x 5 y")),
        ("t = \"x ${o.{a}.a} y\"\no.a = 5\nt", json!("x 5 y")),
        ("o.{a}.b = 2\ndelete o.{a}.a\no", json!({"a": 1, "b": 2})),
        ("r = o.{a}{x = 2}\n[r, x]", json!([{"a": 1}, 2])),
        ("r = o.{type, constructor}\nr", json!({})),
        ("r = exactly o.{a}.a x in [1, 2]: x > 1\nr", json!(true)),
        (
            "r = [exactly o.{a}.a x in [1, 2]: x > 1, at most o.{b}.b x in [1, 2]: x > 0]\nr",
            json!([true, true]),
        ),
        (
            "s = 0\nif at least o.{a}.a k in [1, 2]: k > 0: s = 1\ns",
            json!(1),
        ),
    ] {
        let source = format!("{object}{line}");
        assert!(picks(&source) > 0, "{line}");
        assert_eq!(evaluate(&source), expected, "{line}");
    }
    for (line, error, checks) in [
        (
            "o.{a} = 2",
            "SyntaxError: Cannot assign to o.{a} (line 2, column 1)",
            true,
        ),
        (
            "delete o.{a}",
            "SyntaxError: Cannot delete o.{a} (line 2, column 1)",
            true,
        ),
        (
            "r = o.{a}()",
            "TypeError: o.{a} is not a function (line 2, column 1)",
            true,
        ),
        (
            "for k in o.{a}: r = k",
            "TypeError: o.{a} is not iterable (line 2, column 1)",
            true,
        ),
        (
            "r = o.{a}{b}",
            "ReferenceError: b is not defined (line 2, column 10)",
            true,
        ),
        (
            "r = u.{a}",
            "ReferenceError: u is not defined (line 2, column 1)",
            true,
        ),
        (
            "r = o.{a}}",
            "SyntaxError: Unexpected '}' (line 2, column 10)",
            false,
        ),
        (
            "r = o.{a}.{}",
            "SyntaxError: Expected a property but found '{' (line 2, column 12)",
            false,
        ),
        (
            "r = o.{a,}.{}",
            "SyntaxError: Expected a property but found '{' (line 2, column 13)",
            false,
        ),
        (
            "r = o.{a} +",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
            false,
        ),
        (
            "r = o.{a} := 1",
            "SyntaxError: Invalid value assignment target (line 2, column 11)",
            false,
        ),
        (
            "o.{a} += 1",
            "SyntaxError: Invalid compound assignment target (line 2, column 7)",
            false,
        ),
        (
            "o.{a} := 1",
            "SyntaxError: Invalid value assignment target (line 2, column 7)",
            false,
        ),
        (
            "r = o.{a}++",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
            false,
        ),
        (
            "r = o.{a}(",
            "SyntaxError: Expected ')' but found end of input (line 3, column 2)",
            false,
        ),
        (
            "r = o.{a}[",
            "SyntaxError: Expected ']' but found end of input (line 3, column 2)",
            false,
        ),
        (
            "o.{a}, b = 1",
            "SyntaxError: Unexpected ',' (line 2, column 8)",
            false,
        ),
        (
            "r = o.{a}\n.a",
            "SyntaxError: Unexpected '.' (line 3, column 2)",
            false,
        ),
        (
            "r = [o.{a}, {k: o.a b}]",
            "SyntaxError: Expected '}' but found identifier 'b' (line 2, column 21)",
            false,
        ),
        (
            "r = exactly o.{a}.a x in [1, 2]: x >",
            "SyntaxError: Unexpected end of line (line 3, column 1)",
            false,
        ),
        (
            "r = exactly o.{a}.a in [1, 2]: x > 1",
            "SyntaxError: Unexpected keyword 'in' (line 2, column 24)",
            false,
        ),
    ] {
        let source = format!("{object}{line}\nr");
        assert_eq!(outcome(&source), Err(error.to_string()), "{line}");
        assert_eq!(Runtime::check(&source).is_ok(), checks, "{line}");
        assert_eq!(parse(&source).is_ok(), checks, "{line}");
    }
    assert_eq!(
        outcome("o = {a: 1}\nr = o.{a}{b}"),
        outcome("o = {a: 1}\nr = o.a{b}").map_err(|error| error.replace("column 8", "column 10"))
    );
    assert_eq!(
        outcome("o = {a: 1}\nr = o.a{b}"),
        Err("ReferenceError: b is not defined (line 2, column 8)".to_string())
    );
}

#[test]
fn the_picked_run_carries_every_earlier_reading() {
    for feature in [
        "n1 = 1\nok = (n1 is 1)\n",
        "ys = [k for k in [1, 2]]\n",
        "r = {q: 1, ys: [1, 2]}\nr.p = .q + 1\n",
        "class K:\n    def m(self): return 1\nm = K().m()\n",
        "ys = [1, 2].filter(> 1)\n",
        "ys = [1\n2]\n",
        "ys = 1..<4\n",
        "w1 = {w 3}\n",
        "n1 = 1\ntx = `${n1 is 1}`\n",
        "a1 = 1\nb1 = a1 + 1\nsel = b1 |> why |> isolated\n",
        "class Q\nQ(a=1 b=2)\n",
        "c1 = exactly 1 k in [1, 2]: k > 1\n",
        "class N\nna = N()\nnb = N(next=na)\nreach = nb.next+\n",
        "grid = [[1, 2], [3, 4]]\ng = grid[1, 0]\n",
        "fp = ([a1, b1]) -> a1 + b1\n",
        "r1 = none k in [1]: k > 5\n",
        "seen = []\nrepeat 2 as i: seen.push(i)\n",
        "base = {a: 1}\nst = {**base, b: 2}\n",
        "s1 = (the y in [1]: y > 0)\n",
        "rows = [1, 2; 3, 4]\n",
    ] {
        let picked = format!("o = {{a: 1, b: 2}}\n{feature}v = o.{{a, b}}\nv");
        let spelled = format!("o = {{a: 1, b: 2}}\n{feature}v = {{a: o.a, b: o.b}}\nv");
        let written = tree(&picked);
        let accepted = tree(&spelled);
        assert_eq!(written.len(), accepted.len(), "{feature}");
        assert_eq!(
            written[..written.len() - 2],
            accepted[..accepted.len() - 2],
            "{feature}"
        );
        assert_eq!(evaluate(&picked), json!({"a": 1, "b": 2}), "{feature}");
        assert_eq!(evaluate(&spelled), json!({"a": 1, "b": 2}), "{feature}");
    }
    for (source, expected) in [
        (
            "o = {a: 1, b: 2}\nrows = [o.{a}; o.{b}]\nrows",
            json!([[{"a": 1}], [{"b": 2}]]),
        ),
        (
            "o = {a: 1, b: 2}\nr = {**o.{a}, c: 3}\nr",
            json!({"a": 1, "c": 3}),
        ),
        (
            "o = {a: 1, b: 2}\nr = none k in [o.{a}]: k.a > 5\nr",
            json!(true),
        ),
        (
            "o = {a: 1, b: 2}\nseen = []\nrepeat 2 as i: seen.push(o.{a})\nseen",
            json!([{"a": 1}, {"a": 1}]),
        ),
        (
            "class P\nP(a=1, b=2)\nr = (the p in P: p.a > 0).{b}\nr",
            json!({"b": 2}),
        ),
        (
            "o = {a: 1, b: 2}\nr = exactly 1 k in [o.{a}, o.{b}]: k.a == 1\nr",
            json!(true),
        ),
        (
            "o = {a: 1, b: 2}\nxs = [o.{a}, o.{b}]\nys = xs.filter(.a)\nys",
            json!([{"a": 1}]),
        ),
    ] {
        assert!(picks(source) > 0, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
    for (picked, member, expected) in [
        (
            "r = exactly o.{a}.a x in xs: x > 1",
            "r = exactly o.a x in xs: x > 1",
            json!(true),
        ),
        (
            "r = at least -o.{a, b}.b x in xs: x > 5",
            "r = at least -o.b x in xs: x > 5",
            json!(true),
        ),
        (
            "r = at most sum of o.{ns}.ns x in xs: x > 0",
            "r = at most sum of o.ns x in xs: x > 0",
            json!(false),
        ),
        (
            "r = (exactly (o).{a, b}.b x in xs: x > 0)",
            "r = (exactly (o).b x in xs: x > 0)",
            json!(true),
        ),
        (
            "r = [exactly o.{a}.a x in xs: x > k for k in [0, 1]]",
            "r = [exactly o.a x in xs: x > k for k in [0, 1]]",
            json!([false, true]),
        ),
        (
            "r = 0\nif at least o.{a}.a k in xs: k > 0: r = 1",
            "r = 0\nif at least o.a k in xs: k > 0: r = 1",
            json!(1),
        ),
        (
            "r = 0\nif at least o.{a, b}.b k in xs: k > 0\n    r = 1\n",
            "r = 0\nif at least o.b k in xs: k > 0\n    r = 1\n",
            json!(1),
        ),
        (
            "r = 0\nif exactly o.{a}.a k in xs: k > 5: r = 1\nelse if at most o.{b}.b k in xs: k > 0: r = 2",
            "r = 0\nif exactly o.a k in xs: k > 5: r = 1\nelse if at most o.b k in xs: k > 0: r = 2",
            json!(2),
        ),
    ] {
        let prefix = "o = {a: 1, b: 2, ns: [1]}\nxs = [1, 2]\n";
        let written = format!("{prefix}{picked}\nr");
        assert!(picks(&written) > 0, "{picked}");
        assert_eq!(evaluate(&written), expected, "{picked}");
        assert_eq!(
            evaluate(&format!("{prefix}{member}\nr")),
            expected,
            "{member}"
        );
    }
    assert_eq!(
        syntax_error("x = {**}\no = {a: 1}\nr = o.{a}\n"),
        "SyntaxError: Expected a key but found '**' (line 1, column 8)"
    );
    assert_eq!(
        syntax_error("x = {**}\no = {a: 1}\nr = o.{a}\n"),
        syntax_error("x = {**}\no = {a: 1}\nr = o.a\n")
    );
    assert_eq!(
        syntax_error("o = {a: 1}\nr = o.{}"),
        "SyntaxError: Expected a property but found '{' (line 2, column 8)"
    );
    assert_eq!(
        syntax_error("o = {a: 1}\nr = o.{a,}.{}"),
        "SyntaxError: Expected a property but found '{' (line 2, column 13)"
    );
    assert_eq!(
        syntax_error("o = {a: 1}\nr = o.{a}\nx = )\n"),
        "SyntaxError: Unexpected ')' (line 3, column 5)"
    );
    assert_eq!(
        syntax_error("o = {a: 1}\nr = o.{a}\nx = )\n"),
        syntax_error("o = {a: 1}\nr = o.a\nx = )\n")
    );
    assert_eq!(
        syntax_error("x = )\no = {a: 1}\nr = o.{a}\n"),
        "SyntaxError: Unexpected ')' (line 1, column 5)"
    );
}

#[test]
fn interpolations_read_picks_and_mustache_groups_stay_text() {
    for (source, expected) in [
        ("o = {a: 1, b: 2}\ns = `x ${o.{a}.a} y`\ns", json!("x 1 y")),
        (
            "o = {a: 1, b: 2}\ns = f\"x {o.{a}.a} y\"\ns",
            json!("x 1 y"),
        ),
        (
            "o = {a: 1, b: 2}\ns = \"x ${o.{a}.a} y\"\ns",
            json!("x 1 y"),
        ),
        (
            "o = {a: 1, b: 2}\ns = f\"{o.{b, a}}\"\ns",
            json!("{\"b\":2,\"a\":1}"),
        ),
        (
            "o = {a: 1, b: 2}\ns = f\"{o.{a, b, a}}\"\ns",
            json!("{\"a\":1,\"b\":2}"),
        ),
        (
            "o = {a: 1, b: 2}\ns = f\"{o.{b, a, b}}\"\ns",
            json!("{\"b\":2,\"a\":1}"),
        ),
        (
            "o = {a: 1, b: 2}\ns = `v1.0 ${o.{a}.a}`\ns",
            json!("v1.0 1"),
        ),
        (
            "o = {a: 1, b: 2}\ns = f\"v1.0 {o.{a}.a}\"\ns",
            json!("v1.0 1"),
        ),
        (
            "o = {a: 1, b: 2}\ns = \"v1.0 ${o.{a}.a}\"\ns",
            json!("v1.0 1"),
        ),
        (
            "o = {a: 1, b: 2}\ns = `${o.{a}.a} and ${o.{b}.b}`\no.b = 5\ns",
            json!("1 and 5"),
        ),
        (
            "o = {a: 1, b: 2}\ns = \"x {{ o.{a} }} y\"\ns",
            json!("x {{ o.{a} }} y"),
        ),
        (
            "o = {a: 1, b: 2}\ns = \"{{o.a}} and {{ o.{a}.a }}\"\ns",
            json!("1 and {{ o.{a}.a }}"),
        ),
        (
            "o = {a: 1, b: 2}\np = o.{a}\ns = \"x {{p.a}} y\"\no.a = 4\ns",
            json!("x 4 y"),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
    for (picked, spelled) in [
        ("{o.{a, b, a}}", "{a: o.a, b: o.b, a: o.a}"),
        ("{o.{b, a, b}}", "{b: o.b, a: o.a, b: o.b}"),
    ] {
        assert_eq!(
            evaluate(&format!("o = {{a: 1, b: 2}}\ns = f\"{picked}\"\ns")),
            evaluate(&format!(
                "o = {{a: 1, b: 2}}\nr = {spelled}\ns = f\"{{r}}\"\ns"
            )),
            "{picked}"
        );
    }
}

#[test]
fn chains_of_picks_stay_within_the_parser_and_runtime_limits() {
    thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(|| {
            let mut values = 0;
            let mut deep = 0;
            for length in 1..=130 {
                let source = format!("o = {{a: 1}}\nr = o{}\nr", ".{a}".repeat(length));
                match outcome(&source) {
                    Ok(value) => {
                        assert_eq!(value, json!({"a": 1}), "{length}");
                        values += 1;
                    }
                    Err(error) => {
                        assert!(
                            error.contains("Maximum expression depth exceeded")
                                || error.contains("Expression has too many parts"),
                            "{length}: {error}"
                        );
                        deep += 1;
                    }
                }
            }
            assert!(values > 30, "{values}");
            assert!(deep > 0, "{deep}");
            for depth in 0..40 {
                let receiver = format!("{}o{}", "(".repeat(depth), ")".repeat(depth));
                let picked = outcome(&format!("o = {{a: 1}}\nr = {receiver}.{{a}}\nr"));
                let spelled = outcome(&format!("o = {{a: 1}}\nr = {{a: {receiver}.a}}\nr"));
                match (&picked, &spelled) {
                    (Ok(written), Ok(accepted)) => assert_eq!(written, accepted, "{depth}"),
                    (Ok(_), Err(error)) => {
                        assert!(error.contains("nested too deeply"), "{depth}: {error}");
                    }
                    (Err(written), Err(accepted)) => {
                        assert!(written.contains("nested too deeply"), "{depth}: {written}");
                        assert!(
                            accepted.contains("nested too deeply"),
                            "{depth}: {accepted}"
                        );
                    }
                    (Err(written), Ok(_)) => panic!("{depth}: {written}"),
                }
            }
            let mut recursions = Vec::new();
            for calls in 30..=45 {
                let picked = outcome(&format!(
                    "def f(n) => n == 0 ? {{a: 0}} : f(n - 1).{{a}}\nf({calls})"
                ));
                let spelled = outcome(&format!(
                    "def f(n) => n == 0 ? {{a: 0}} : {{a: f(n - 1).a}}\nf({calls})"
                ));
                assert_eq!(picked, spelled, "{calls}");
                recursions.push(picked.is_ok());
            }
            assert!(
                recursions.contains(&true) && recursions.contains(&false),
                "{recursions:?}"
            );
            let started = Instant::now();
            for length in [16, 32, 64] {
                let chain = format!("x = o{}", ".{a, b}".repeat(length));
                assert!(parse(&chain).is_ok(), "{length}");
                let broken = format!("x = o{}.{{}}", ".{a, b}".repeat(length));
                assert!(parse(&broken).is_err(), "{length}");
            }
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "{:?}",
                started.elapsed()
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
            "nucleoid-property-picks-{label}-{}.nuc",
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
fn files_checks_graphs_and_repl_sessions_read_picks() {
    let file = SourceFile::new("file");
    for (program, spelled, expected) in [
        (
            "o = {a: 1, b: 2, c: 3}\nr = o.{a, b}\no.a = 5\nr",
            "o = {a: 1, b: 2, c: 3}\nr = {a: o.a, b: o.b}\no.a = 5\nr",
            "{\"a\":5.0,\"b\":2.0}\n",
        ),
        (
            "class P\n$P.card = $P.{\nname,\nage\n}\np = P(name=\"Ann\", age=36, city=\"Oslo\")\np.age = 37\np.card",
            "class P\n$P.card = {\nname: $P.name,\nage: $P.age\n}\np = P(name=\"Ann\", age=36, city=\"Oslo\")\np.age = 37\np.card",
            "{\"age\":37.0,\"name\":\"Ann\"}\n",
        ),
        (
            "o = {a: 1, b: 2}\nr = o.{\na,\nb\n}\nr",
            "o = {a: 1, b: 2}\nr = {\na: o.a,\nb: o.b\n}\nr",
            "{\"a\":1.0,\"b\":2.0}\n",
        ),
    ] {
        for options in [
            &[][..],
            &["--json"][..],
            &["--graph"][..],
            &["--json", "--graph"][..],
            &["--check"][..],
        ] {
            let written = file.run(program, options);
            let accepted = file.run(spelled, options);
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(
                renumbered(&String::from_utf8(written.stdout).unwrap()),
                renumbered(&String::from_utf8(accepted.stdout).unwrap()),
                "{options:?}"
            );
        }
        assert_eq!(
            String::from_utf8(file.run(program, &["--json"]).stdout).unwrap(),
            expected
        );
    }
    let graph = String::from_utf8(
        file.run("o = {a: 1, b: 2, c: 3}\nr = o.{a, b}\nr", &["--graph"])
            .stdout,
    )
    .unwrap();
    assert!(
        graph.contains("  r [variable]\n    reads    o, obj:0.a, obj:0.b\n"),
        "{graph}"
    );
    for (program, stderr, checks) in [
        (
            "o = {a: 1}\nr = o.{}\n",
            "SyntaxError: Expected a property but found '{' (line 2, column 8)\n",
            false,
        ),
        (
            "o = {a: 1}\nr = o.{a,}.{}\n",
            "SyntaxError: Expected a property but found '{' (line 2, column 13)\n",
            false,
        ),
        (
            "o = {a: 1}\no.{a} = 2\n",
            "SyntaxError: Cannot assign to o.{a} (line 2, column 1)\n",
            true,
        ),
        (
            "o = {a: 1}\nr = o.{a}{b}\n",
            "ReferenceError: b is not defined (line 2, column 10)\n",
            true,
        ),
    ] {
        let checked = file.run(program, &["--check"]);
        assert_eq!(checked.status.success(), checks, "{program} {checked:?}");
        let failed = file.run(program, &["--json"]);
        assert!(!failed.status.success(), "{program} {failed:?}");
        assert_eq!(
            String::from_utf8(failed.stderr).unwrap(),
            stderr,
            "{program}"
        );
    }
    let session = "o = {a: 1, b: 2}\nr = o.{a, b}\nr\no.a = 5\nr\nw = o.{b}\nw\no.{}\nr\n.exit\n";
    let accepted_session =
        "o = {a: 1, b: 2}\nr = {a: o.a, b: o.b}\nr\no.a = 5\nr\nw = {b: o.b}\nw\no.{}\nr\n.exit\n";
    let typed = "o = {a: 1, b: 2}\nr = o.{\na,\nb\n}\nr\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let accepted = repl(&accepted_session.replace('\n', newline), options);
            assert!(output.status.success(), "{options:?} {output:?}");
            assert_eq!(output.stdout, accepted.stdout, "{options:?}");
            assert_eq!(output.stderr, accepted.stderr, "{options:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let expected = if options.contains(&"--json") {
                "{\"a\":1.0,\"b\":2.0}\n{\"a\":1.0,\"b\":2.0}\n{\"a\":1.0,\"b\":2.0}\n5.0\n{\"a\":5.0,\"b\":2.0}\n{\"b\":2.0}\n{\"b\":2.0}\n{\"a\":5.0,\"b\":2.0}\n"
            } else {
                "{\"a\":1.0,\"b\":2.0}\n{\"a\":1.0,\"b\":2.0}\n{\"a\":1.0,\"b\":2.0}\n5\n{\"a\":5.0,\"b\":2.0}\n{\"b\":2.0}\n{\"b\":2.0}\n{\"a\":5.0,\"b\":2.0}\n"
            };
            assert!(stdout.ends_with(expected), "{options:?} {stdout}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                "SyntaxError: Expected a property but found '{' (line 1, column 4)\n",
                "{options:?}"
            );
            let lines = repl(&typed.replace('\n', newline), options);
            assert!(lines.status.success(), "{options:?} {lines:?}");
            assert_eq!(
                String::from_utf8(lines.stderr).unwrap(),
                "SyntaxError: Expected a property but found '{' (line 1, column 7)\nSyntaxError: Unexpected ',' (line 1, column 2)\nReferenceError: b is not defined (line 1, column 1)\nSyntaxError: Unexpected '}' (line 1, column 1)\nReferenceError: r is not defined (line 1, column 1)\n",
                "{options:?}"
            );
            for (counted_session, member_session, value) in [
                (
                    "o = {a: 1}\nxs = [1, 2]\nr = exactly o.{a}.a x in xs: x > 1\nr\n.exit\n",
                    "o = {a: 1}\nxs = [1, 2]\nr = exactly o.a x in xs: x > 1\nr\n.exit\n",
                    "true",
                ),
                (
                    "o = {a: 1}\ns = 0\nif at least o.{a}.a k in [1, 2]: k > 0\n    s = 1\n\ns\n.exit\n",
                    "o = {a: 1}\ns = 0\nif at least o.a k in [1, 2]: k > 0\n    s = 1\n\ns\n.exit\n",
                    "1",
                ),
            ] {
                let counted = repl(&counted_session.replace('\n', newline), options);
                let member = repl(&member_session.replace('\n', newline), options);
                assert!(counted.status.success(), "{options:?} {counted:?}");
                assert!(counted.stderr.is_empty(), "{options:?} {counted:?}");
                assert_eq!(counted.stdout, member.stdout, "{options:?}");
                let shown = if options.contains(&"--json") && value == "1" {
                    "1.0"
                } else {
                    value
                };
                assert!(
                    String::from_utf8(counted.stdout)
                        .unwrap()
                        .ends_with(&format!("\n{shown}\n")),
                    "{options:?}"
                );
            }
            let malformed = repl(
                &"o = {a: 1}\ns = 0\nif at least o.{}.a k in [1, 2]: k > 0\ns = 5\ns\n.exit\n"
                    .replace('\n', newline),
                options,
            );
            assert_eq!(
                String::from_utf8(malformed.stderr).unwrap(),
                "SyntaxError: Expected ':' but found identifier 'least' (line 1, column 7)\n",
                "{options:?}"
            );
            let shown = if options.contains(&"--json") {
                "\n0.0\n5.0\n5.0\n"
            } else {
                "\n0\n5\n5\n"
            };
            assert!(
                String::from_utf8(malformed.stdout)
                    .unwrap()
                    .ends_with(shown),
                "{options:?}"
            );
        }
    }
}

#[test]
fn the_synthesized_records_run_their_assertions_and_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.201.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-201-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(picks(&record.code) > 0, "{}", record.id);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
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

mod common;

use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

use nucleoid::Runtime;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Keyword, Token, tokenize};
use nucleoid::lang::ast::{Ast, Expr, Stmt, parse, parse_expression};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid keeps list items only while their conditions hold",
    "Nucleoid keeps object entries only while their conditions hold and rolls back a failed statement",
    "Nucleoid builds conditional list items for each instance in a class level rule",
];
const REFERENCE_TITLE: &str =
    "Nucleoid includes list items and object entries only while their conditions hold";
const FEATURES_TITLE: &str = "Conditional items and entries come and go with their conditions";
const EXAMPLES_TITLE: &str = "Conditional items keep a ticket's escalation steps live";

const COUNTERPARTS: [&str; 6] = [
    "rain = true\ncold = false\npack = [\n    cold and \"coat\"\n    rain and \"umbrella\"\n].filter(!== false)\nassert: pack, [\"umbrella\"]\ncold = true\nassert: pack, [\"coat\", \"umbrella\"]\nrain = false\npack",
    "member = false\ntotal = 80\norder = {total, **member ? {discount: rate} : null, **total < 100 ? {shipping: 5} : null}\nassert: order, {total: 80, shipping: 5}\ntry: member = true catch: assert: [error, member], [ReferenceError(\"rate is not defined\"), false]\nrate = 10\nmember = true\ntotal = 120\norder",
    "class Item\n$Item.tags = [\n    10 > .price and \"sale\"\n    3 > .stock and \"low\"\n].filter(!== false)\ntea = Item(price=8)\nassert: tea.tags, [\"sale\"]\ntea.stock = 2\ntea.price = 12\ntea.tags",
    "stock = 0\nlabels = [stock < 5 and \"low\", stock == 0 and \"sold out\"].filter(!== false)\nitem = stock > 10 ? {stock, sale: 20} : {stock}\nassert: labels, [\"low\", \"sold out\"]\nassert: item, {stock: 0}\nstock = 3\nassert: labels, [\"low\"]\nstock = 12\n[labels, item]",
    "door = \"open\"\ntemp = 18\nalerts = [door == \"open\" and \"door open\", temp < 15 and \"cold\"].filter(!== false)\nheating = {target: 21, **temp < 15 ? {boost: 3} : null}\nassert: alerts, [\"door open\"]\nassert: heating, {target: 21}\ntemp = 12\ndoor = \"closed\"\n[alerts, heating]",
    "class Ticket\nt = Ticket(priority=1)\nsteps = [\n    \"triage\"\n    t.priority == 1 and \"page on-call\"\n    t.age > 5 and \"notify manager\"\n].filter(!== false)\nassert: steps, [\"triage\", \"page on-call\"]\nt.priority = 3\nt.age = 7\nsteps",
];

const PRELUDE: &str = "log = []\ndef t(x):\n  log.push(x)\n  return x\na = 1\nn = 5\nc = false\nd = true\nc2 = true\no = {k: 3}";

const VALUES: [&str; 10] = [
    "1",
    "\"s\"",
    "null",
    "a",
    "o.k",
    "t(a)",
    "[a, 1]",
    "{k: a}",
    "c2 ? a : 0",
    "(a if c2 else 0)",
];

const CONDITIONS: [&str; 8] = [
    "c", "not c", "c and d", "c or d", "a > 2", "o.flag", "t(c)", "a == n",
];

const KEYS: [&str; 4] = ["a", "\"b c\"", "7", "kk"];

const MUTATIONS: [&str; 7] = [
    "c = true",
    "d = false",
    "a = 5",
    "o.flag = true",
    "c2 = false",
    "o.k = 4",
    "c = false",
];

const CONTEXTS: [(&str, &str); 8] = [
    ("xs = LIT", "[xs, log]"),
    ("class Item\n$Item.v = LIT\nit = Item()", "[it.v, log]"),
    ("def g() => (LIT)", "[g(), log]"),
    ("h = k -> (LIT)", "[h(0), log]"),
    ("ys = [LIT, 0]", "[ys, log]"),
    ("zs = {w: LIT}", "[zs, log]"),
    ("try: tt = LIT catch: tt = error", "[tt, log]"),
    ("qs is LIT", "[qs, log]"),
];

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";

const KEPT: [(&str, &str); 42] = [
    (
        "c = true\nx = 5\n{x if c}",
        "SyntaxError: Expected ':' but found '}' (line 3, column 8)",
    ),
    (
        "c = true\np = {a: 1}\no = {...p if c}",
        "SyntaxError: Expected '}' but found keyword 'if' (line 3, column 11)",
    ),
    (
        "c = true\np = {a: 1}\no = {a: 1, **p if c}",
        "SyntaxError: Expected '}' but found keyword 'if' (line 3, column 16)",
    ),
    (
        "c = true\ndef f(a, b) => a\nf(1, 2 if c)",
        "SyntaxError: Expected ')' but found keyword 'if' (line 3, column 8)",
    ),
    (
        "c = true\nclass Item\nItem(a=1 if c)",
        "SyntaxError: Expected ')' but found keyword 'if' (line 3, column 10)",
    ),
    (
        "c = true\n(2 if c)",
        "SyntaxError: Expected ')' but found keyword 'if' (line 2, column 4)",
    ),
    (
        "c = true\nxs = [1, 2]\nxs[1 if c]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 6)",
    ),
    (
        "c = true\nm = [[1, 2], [3, 4]]\nm[0 if c, 1]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 5)",
    ),
    (
        "c = true\ndef f(x = 1 if c) => x\nf()",
        "SyntaxError: Expected ',' or ')' after parameter default (line 2, column 13)",
    ),
    (
        "c = true\nf = (a, b = 1 if c) -> a\nf(1)",
        "SyntaxError: Expected ',' or ')' after parameter default (line 2, column 15)",
    ),
    (
        "c = true\nfor [a, b if c] in [[1, 2]]: a",
        "SyntaxError: Expected a name but found '[' (line 2, column 6)",
    ),
    (
        "c = true\nxs = [1, 2]\n[x if c for x in xs]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 4)",
    ),
    (
        "c = true\nxs = [1, 2, 3]\n[x for x in xs if x > 1]",
        "[2,3]",
    ),
    (
        "c = true\nx = 1 if c",
        "SyntaxError: Expected ':' but found end of input (line 2, column 11)",
    ),
    (
        "c = true\n2 if c",
        "SyntaxError: Expected ':' but found end of input (line 2, column 7)",
    ),
    ("c = true\n\"{{[1, 2 if c]}}\"", "\"{{[1, 2 if c]}}\""),
    (
        "c = true\n\"${[1, 2 if c]}\"",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 10)",
    ),
    (
        "c = true\nf\"{[1, 2 if c]}\"",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 10)",
    ),
    (
        "c = true\n`${[1, 2 if c]}`",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 10)",
    ),
    ("c = false\n[1, 2 if c else 0, 3]", "[1,0,3]"),
    ("c = false\n[\n  2 if c\n  else 0\n]", "[0]"),
    (
        "c = true\nd = false\n[1 if c else 2 if d]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 16)",
    ),
    (
        "c = true\nd = false\n[0, 1 if c else 2 if d]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 19)",
    ),
    (
        "c = true\nd = false\no = {a: 1 if c else 0 b: 2}\no",
        "{\"a\":1,\"b\":2}",
    ),
    ("c = false\no = {a 1 if c else 2}\no", "{\"a\":2}"),
    (
        "c = true\nxs = [1, 2, 3]\n[x for x in xs if x > 1 if c]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 25)",
    ),
    (
        "c = true\nd = false\no = {z: 0, a: 1 if c else 2 if d}",
        "SyntaxError: Expected '}' but found keyword 'if' (line 3, column 29)",
    ),
    (
        "c = true\nxs = [[1, 2]]\n[a for [a, b] in xs if c]",
        "SyntaxError: Expected a name but found '[' (line 3, column 8)",
    ),
    ("c = true\nx = 3\nf = k -> k if c else 0\nf(x)", "3"),
    ("c = true\n\"{{[1, 2 if c else 0]}}\"", "\"[1,2]\""),
    (
        "c = true\no = {k: [1, 2]}\n\"{{o.k}} and {{[0, 1 if c]}}\"",
        "\"[1,2] and {{[0, 1 if c]}}\"",
    ),
    ("c = true\nxs = [1, 2]\nxs.map(x -> x if c else 0)", "[1,2]"),
    (
        "c = true\nreturn [1, 2] if c",
        "SyntaxError: Expected ':' but found end of input (line 2, column 19)",
    ),
    ("c = true\nif c: xs = [1, 2]\nxs", "[1,2]"),
    (
        "c = false\nxs = [1, 2]\nxs.filter(x -> x > 1 if c else true)",
        "[1,2]",
    ),
    (
        "c = true\no = {k: 1}\no.k if c",
        "SyntaxError: Expected ':' but found end of input (line 3, column 9)",
    ),
    (
        "c = true\n[1, 2][0] if c",
        "SyntaxError: Expected ':' but found end of input (line 2, column 15)",
    ),
    ("c = true\ny = [1, 2] if c else []\ny", "[1,2]"),
    (
        "c = true\nxs = [1, 2]\nxs.length if c",
        "SyntaxError: Expected ':' but found end of input (line 3, column 15)",
    ),
    (
        "c = true\nd = false\nxs = [1, a if (c) else 2 if d]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 26)",
    ),
    (
        "c = true\nd = false\nxs = [1, f(1) if c else 2 if d]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 27)",
    ),
    (
        "c = true\no = {a: 1, b: 2\nif c}",
        "SyntaxError: Expected '}' but found keyword 'if' (line 3, column 1)",
    ),
];

const ALONE: [(&str, &str, &str, &str); 20] = [
    (
        "c = true\n[2 if c]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 4)",
        "c = true\n[2 if c, 3]",
        "[2,3]",
    ),
    (
        "c = true\nxs = [2 if c]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 9)",
        "c = true\nxs = [2 if c, 3]\nxs",
        "[2,3]",
    ),
    (
        "c = true\nxs is [A if c]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 10)",
        "c = true\nxs is [A if c, B]\nxs",
        "[\"A\",\"B\"]",
    ),
    (
        "c = true\nxs = [2 if c,]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 9)",
        "c = true\nxs = [1, 2 if c,]\nxs",
        "[1,2]",
    ),
    (
        "c = true\no = {a: 1 if c}",
        "SyntaxError: Expected '}' but found keyword 'if' (line 2, column 11)",
        "c = true\no = {a: 1 if c, b: 2}\no",
        "{\"a\":1,\"b\":2}",
    ),
    (
        "c = true\no = {\"k\": 1 if c}",
        "SyntaxError: Expected '}' but found keyword 'if' (line 2, column 13)",
        "c = true\no = {\"k\": 1 if c, z: 0}\no",
        "{\"k\":1,\"z\":0}",
    ),
    (
        "c = true\no = {1: 2 if c}",
        "SyntaxError: Expected '}' but found keyword 'if' (line 2, column 11)",
        "c = true\no = {1: 2 if c, 3: 4}\no",
        "{\"1\":2,\"3\":4}",
    ),
    (
        "c = true\no = {a 1 if c}",
        "SyntaxError: Expected '}' but found keyword 'if' (line 2, column 10)",
        "c = true\no = {a 1 if c b 2}\no",
        "{\"a\":1,\"b\":2}",
    ),
    (
        "c = true\no = {a: 1 if c,}",
        "SyntaxError: Expected '}' but found keyword 'if' (line 2, column 11)",
        "c = true\no = {z: 0, a: 1 if c,}\no",
        "{\"a\":1,\"z\":0}",
    ),
    (
        "c = true\nxs = [\n  2 if c\n]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 5)",
        "c = true\nxs = [\n  2 if c\n  3\n]\nxs",
        "[2,3]",
    ),
    (
        "c = true\nxs = [[1 if c], 2]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 10)",
        "c = true\nxs = [[1 if c, 0], 2]\nxs",
        "[[1,0],2]",
    ),
    (
        "c = true\nxs = [1, 2; 3 if c]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 15)",
        "c = true\nxs = [1, 2; 3 if c, 4]\nxs",
        "[[1,2],[3,4]]",
    ),
    (
        "c = true\nxs = [3 if c; 1, 2]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 9)",
        "c = true\nxs = [3 if c, 0; 1, 2]\nxs",
        "[[3,0],[1,2]]",
    ),
    (
        "c = true\nxs = [x -> x if c]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 14)",
        "c = true\nxs = [x -> x if c, 2]\nxs.length",
        "2",
    ),
    (
        "class Order\nOrder(ok=true)\nxs = [2 if every Order.ok]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 9)",
        "class Order\nOrder(ok=true)\nxs = [1, 2 if every Order.ok]\nxs",
        "[1]",
    ),
    (
        "c = true\nos = [{a: 1 if c}]",
        "SyntaxError: Expected '}' but found keyword 'if' (line 2, column 13)",
        "c = true\nos = [{a: 1 if c, b: 2}]\nos",
        "[{\"a\":1,\"b\":2}]",
    ),
    (
        "c = true\nxs = [3 if c,; 1, 2]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 9)",
        "c = true\nxs = [3 if c, 0,; 1, 2]\nxs",
        "[[3,0],[1,2]]",
    ),
    (
        "c = true\no = {a: 1 if c\n,}",
        "SyntaxError: Expected '}' but found keyword 'if' (line 2, column 11)",
        "c = true\no = {z: 0, a: 1 if c\n,}\no",
        "{\"a\":1,\"z\":0}",
    ),
    (
        "c = true\no = {a: 1 if c,\n}",
        "SyntaxError: Expected '}' but found keyword 'if' (line 2, column 11)",
        "c = true\no = {z: 0, a: 1 if c,\n}\no",
        "{\"a\":1,\"z\":0}",
    ),
    (
        "c = true\nxs = [2\n  if c]",
        "SyntaxError: Unexpected keyword 'if' (line 3, column 6)",
        "c = true\nxs = [1, 2\n  if c]\nxs",
        "[1,2]",
    ),
];

const TARGETS: [(&str, &str); 14] = [
    (
        "c = true\n[a, b if c] = [1, 2]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 7)",
    ),
    (
        "c = true\nxs = [1]\n[a, b if c] += [1]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 7)",
    ),
    (
        "c = true\n[[a, b if c], d] = [[1, 2], 3]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 8)",
    ),
    (
        "c = true\ne = true\n[a if c else b, d if e] = [1, 2]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 19)",
    ),
    (
        "c = true\nx = [a, b if c] = [1, 2]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 11)",
    ),
    (
        "c = true\n[a, b if c] := [1, 2]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 7)",
    ),
    (
        "c = true\n[a, b if c] ??:= [1, 2]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 7)",
    ),
    (
        "c = true\n[a, b if c] &&:= [1, 2]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 7)",
    ),
    (
        "c = true\n[a, b if c] ||= [1, 2]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 7)",
    ),
    (
        "c = true\no = {}\no[[1, 2 if c]] = 3",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 9)",
    ),
    (
        "c = true\n[1, 2 if c].x = 1",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 7)",
    ),
    (
        "c = true\n[a, b if c; d] = [[1, 2], [3]]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 7)",
    ),
    (
        "c = true\n[\n  a\n  b if c\n] = [1, 2]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 4, column 5)",
    ),
    (
        "class Item\nc = true\n$Item.list = [1, 2]\n$Item.list[[0, 1 if c].length] = 5",
        "SyntaxError: Expected ']' but found keyword 'if' (line 4, column 18)",
    ),
];

const CHANGED: [(&str, &str); 13] = [
    (
        "c = true\nxs = [1, 2 if c]\ny = = 3",
        "SyntaxError: Unexpected '=' (line 3, column 7)",
    ),
    (
        "c = true\nxs = [1, 2 if c][0 if c]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 20)",
    ),
    (
        "c = true\nxs = [1, 2 if c, ...[3]]",
        "SyntaxError: Unexpected '.' (line 2, column 19)",
    ),
    (
        "c = true\nxs = [1, 2 if c\n  if c]",
        "SyntaxError: Unexpected keyword 'if' (line 3, column 6)",
    ),
    (
        "o = true\nif o:\n  xs = [1, 2 if every Order.ok]",
        "SyntaxError: Use all instead of every inside if (line 3, column 17)",
    ),
    (
        "c = true\nxs = [1, 2 if c]\n[a, b if c] = [1, 2]",
        "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 7)",
    ),
    (
        "c = true\n[1, 2 if c] is [1, 2]",
        "SyntaxError: Expected ']' but found ',' (line 2, column 18)",
    ),
    (
        "c = true\n[a, b if c] ??= [1, 2]",
        "SyntaxError: Unexpected '=' (line 2, column 17)",
    ),
    (
        "c = true\nx is [1, 2 if c] &&:= 3",
        "SyntaxError: Unexpected ':=' (line 2, column 23)",
    ),
    (
        "c = true\n[a, b if c]++",
        "SyntaxError: Unexpected end of input (line 2, column 14)",
    ),
    (
        "c = true\ndelete [a, b if c]",
        "SyntaxError: Cannot delete [a,b if c] (line 2, column 1)",
    ),
    (
        "c = true\n++[a, b if c]",
        "ReferenceError: a is not defined (line 2, column 1)",
    ),
    (
        "xs = [1, 2 if undefined_name, 3]",
        "ReferenceError: undefined_name is not defined (line 1, column 1)",
    ),
];

const MEMBER_FREE: [(&str, &str); 6] = [
    (
        "c = true\n[1, 2] is [1, 2]",
        "SyntaxError: Expected ']' but found ',' (line 2, column 13)",
    ),
    (
        "c = true\n[a, b] ??= [1, 2]",
        "SyntaxError: Unexpected '=' (line 2, column 12)",
    ),
    (
        "c = true\nx is [1, 2] &&:= 3",
        "SyntaxError: Unexpected ':=' (line 2, column 18)",
    ),
    (
        "c = true\n[a, b]++",
        "SyntaxError: Unexpected end of input (line 2, column 9)",
    ),
    (
        "c = true\ndelete [a, b]",
        "SyntaxError: Cannot delete [a,b] (line 2, column 1)",
    ),
    (
        "c = true\n++[a, b]",
        "ReferenceError: a is not defined (line 2, column 1)",
    ),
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
            "features",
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
        .chain([REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE])
}

fn own_case(title: &str) -> common::Case {
    let [(_, spec), (_, reference), (_, features), (_, examples)] = documents();
    spec.into_iter()
        .chain(reference)
        .chain(features)
        .chain(examples)
        .find(|case| case.title == title)
        .unwrap_or_else(|| panic!("{title} is in its document"))
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn members(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("ConditionalMember {")
        .count()
}

fn rendered(source: &str) -> String {
    generate_all(&tree(source)).trim().to_string()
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

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => {
            let json = renumbered(&runtime.serialize_json(&value).unwrap());
            Ok(integral(serde_json::from_str(&json).unwrap()))
        }
        Err(error) => Err(renumbered(&error.to_string())),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn shown(source: &str) -> String {
    match outcome(source) {
        Ok(value) => value.to_string(),
        Err(error) => error,
    }
}

fn respelled_value(value: serde_json::Value, twin: &str, written: &str) -> serde_json::Value {
    match value {
        serde_json::Value::String(text) => serde_json::Value::String(text.replace(twin, written)),
        serde_json::Value::Array(items) => serde_json::Value::Array(
            items
                .into_iter()
                .map(|item| respelled_value(item, twin, written))
                .collect(),
        ),
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, respelled_value(value, twin, written)))
                .collect(),
        ),
        other => other,
    }
}

fn respelled(
    result: Result<serde_json::Value, String>,
    twin: &str,
    written: &str,
) -> Result<serde_json::Value, String> {
    match result {
        Ok(value) => Ok(respelled_value(value, twin, written)),
        Err(error) => Err(error.replace(twin, written)),
    }
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    let json = renumbered(&runtime.serialize_json(&value).unwrap());
    integral(serde_json::from_str(&json).unwrap())
}

fn shape_of(runtime: &Runtime) -> String {
    let keys: Vec<String> = runtime
        .graph
        .nodes()
        .map(|node| node.key.to_string())
        .collect();
    let temporary = |key: &str| {
        key.strip_prefix("obj:")
            .and_then(|rest| rest.split_once('.'))
            .is_some_and(|(owner, _)| !keys.contains(&format!("obj:{owner}")))
            || key
                .strip_prefix("{...obj:")
                .and_then(|rest| rest.strip_suffix('}'))
                .is_some_and(|owner| !keys.contains(&format!("obj:{owner}")))
    };
    let listed = |keys: Vec<String>| -> Vec<String> {
        keys.into_iter().filter(|key| !temporary(key)).collect()
    };
    let nodes: Vec<String> = runtime
        .graph
        .nodes()
        .filter(|node| !temporary(&node.key.to_string()))
        .map(|node| {
            let reads = listed(node.dependencies.iter().map(ToString::to_string).collect());
            let observes = listed(
                runtime
                    .graph
                    .shape_dependencies(&node.key)
                    .map(ToString::to_string)
                    .collect(),
            );
            let updates = listed(node.dependents.iter().map(ToString::to_string).collect());
            format!(
                "{} [{}] {reads:?} {observes:?} {updates:?}",
                node.key, node.kind
            )
        })
        .collect();
    renumbered(&nodes.join("\n"))
}

fn literal_shown(literal: &str) -> String {
    let statement = rendered(&format!("x = {literal}"));
    statement
        .strip_prefix("x=")
        .unwrap_or_else(|| panic!("{statement} assigns x"))
        .to_string()
}

fn runs_as_counterpart(steps: &[String], written: &str, twin: &str) -> usize {
    let (shown_written, shown_twin) = (literal_shown(written), literal_shown(twin));
    let mut member = Runtime::new();
    let mut spelled = Runtime::new();
    let mut succeeded = 0;
    for step in steps {
        let source = step.replace("LIT", written);
        let expected = respelled(
            outcome_in(&mut spelled, &step.replace("LIT", twin)),
            &shown_twin,
            &shown_written,
        );
        let result = outcome_in(&mut member, &source);
        succeeded += usize::from(result.is_ok());
        assert_eq!(result, expected, "{source}");
        assert_eq!(
            shape_of(&member),
            shape_of(&spelled).replace(&shown_twin, &shown_written),
            "{source}"
        );
    }
    for query in ["why xs", "affects c", "affects a"] {
        assert_eq!(
            query_in(&mut member, query),
            query_in(&mut spelled, query),
            "{written} {query}"
        );
    }
    succeeded
}

fn query_in(runtime: &mut Runtime, query: &str) -> Result<serde_json::Value, String> {
    let result = runtime.run(query);
    let keys: Vec<String> = runtime
        .graph
        .nodes()
        .map(|node| node.key.to_string())
        .collect();
    match result {
        Ok(value) => {
            let json = serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap();
            let kept = without_temporaries(json, &keys).to_string();
            Ok(integral(serde_json::from_str(&renumbered(&kept)).unwrap()))
        }
        Err(error) => Err(renumbered(&error.to_string())),
    }
}

fn temporary(keys: &[String], key: &str) -> bool {
    key.strip_prefix("obj:")
        .and_then(|rest| rest.split('.').next())
        .is_some_and(|owner| !keys.contains(&format!("obj:{owner}")))
}

fn without_temporaries(value: serde_json::Value, keys: &[String]) -> serde_json::Value {
    match value {
        serde_json::Value::Array(items) => serde_json::Value::Array(
            items
                .into_iter()
                .filter(|item| match item {
                    serde_json::Value::String(text) => !temporary(keys, text),
                    serde_json::Value::Object(fields) => !fields
                        .get("node")
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|node| temporary(keys, node)),
                    _ => true,
                })
                .map(|item| without_temporaries(item, keys))
                .collect(),
        ),
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .filter(|(key, _)| key != "rule")
                .map(|(key, value)| (key, without_temporaries(value, keys)))
                .collect(),
        ),
        other => other,
    }
}

fn list_members(length: usize, mask: usize, seed: usize) -> Vec<(String, Option<String>)> {
    (0..length)
        .map(|index| {
            let value = VALUES[(seed + index * 3) % VALUES.len()].to_string();
            let condition = (mask >> index & 1 == 1)
                .then(|| CONDITIONS[(seed + index * 5) % CONDITIONS.len()].to_string());
            (value, condition)
        })
        .collect()
}

fn written_list(members: &[(String, Option<String>)], separator: &str) -> String {
    let items: Vec<String> = members
        .iter()
        .map(|(value, condition)| match condition {
            Some(condition) => format!("{value} if {condition}"),
            None => value.clone(),
        })
        .collect();
    if separator == "\n" {
        format!("[\n  {}\n]", items.join("\n  "))
    } else {
        format!("[{}]", items.join(separator))
    }
}

fn twin_list(members: &[(String, Option<String>)]) -> String {
    let pieces: Vec<String> = members
        .iter()
        .map(|(value, condition)| match condition {
            Some(condition) => format!("(({condition}) ? [{value}] : [])"),
            None => format!("[{value}]"),
        })
        .collect();
    format!("[].concat({})", pieces.join(", "))
}

fn entry_members(length: usize, mask: usize, seed: usize) -> Vec<(String, String, Option<String>)> {
    (0..length)
        .map(|index| {
            let key = KEYS[(seed + index) % KEYS.len()].to_string();
            let value = VALUES[(seed + index * 3) % VALUES.len()].to_string();
            let condition = (mask >> index & 1 == 1)
                .then(|| CONDITIONS[(seed + index * 5) % CONDITIONS.len()].to_string());
            (key, value, condition)
        })
        .collect()
}

fn written_object(members: &[(String, String, Option<String>)]) -> String {
    let entries: Vec<String> = members
        .iter()
        .map(|(key, value, condition)| match condition {
            Some(condition) => format!("{key}: {value} if {condition}"),
            None => format!("{key}: {value}"),
        })
        .collect();
    format!("{{{}}}", entries.join(", "))
}

fn twin_object(members: &[(String, String, Option<String>)]) -> String {
    let entries: Vec<String> = members
        .iter()
        .map(|(key, value, condition)| match condition {
            Some(condition) => format!("...(({condition}) ? {{{key}: {value}}} : {{}})"),
            None => format!("{key}: {value}"),
        })
        .collect();
    format!("{{{}}}", entries.join(", "))
}

fn grid_steps(context: &str, probe: &str) -> Vec<String> {
    let mut steps = vec![PRELUDE.to_string(), context.to_string(), probe.to_string()];
    for mutation in MUTATIONS {
        steps.push(mutation.to_string());
        steps.push(probe.to_string());
    }
    steps
}

fn steps_needed(source: &str) -> u64 {
    (1..=2000)
        .find(|steps| {
            let mut runtime = Runtime::new();
            runtime.set_step_limit(NonZeroU64::new(*steps));
            !matches!(runtime.run(source), Err(error) if error.message() == "Step limit exceeded")
        })
        .unwrap_or_else(|| panic!("{source} finishes within 2000 steps"))
}

fn bracketed_ifs(source: &str) -> (usize, usize, usize) {
    let Ok(tokens) = tokenize(source) else {
        return (0, 0, 0);
    };
    let mut open: Vec<(bool, bool)> = Vec::new();
    let mut bracketed = 0;
    let mut guards = 0;
    let mut statements = 0;
    let mut previous = &Token::Newline;
    for spanned in &tokens {
        match &spanned.token {
            Token::LeftBracket | Token::LeftBrace => open.push((true, false)),
            Token::LeftParen => open.push((false, false)),
            Token::RightParen | Token::RightBracket | Token::RightBrace => {
                open.pop();
            }
            Token::Keyword(Keyword::For) => {
                if let Some(frame) = open.last_mut() {
                    frame.1 = true;
                }
            }
            Token::Keyword(Keyword::If) => {
                if let Some((true, after_for)) = open.last() {
                    bracketed += 1;
                    if matches!(
                        previous,
                        Token::LeftBrace
                            | Token::Semicolon
                            | Token::Colon
                            | Token::Newline
                            | Token::Indent
                            | Token::Dedent
                            | Token::Keyword(Keyword::Else)
                    ) {
                        statements += 1;
                    } else {
                        guards += usize::from(*after_for);
                    }
                }
            }
            _ => {}
        }
        previous = &spanned.token;
    }
    (bracketed, guards, statements)
}

fn string_literals(source: &str) -> Vec<String> {
    let mut literals = Vec::new();
    let mut characters = source.chars();
    let mut current: Option<String> = None;
    while let Some(character) = characters.next() {
        match (&mut current, character) {
            (None, '"') => current = Some(String::new()),
            (None, _) => {}
            (Some(text), '\\') => match characters.next() {
                Some('n') => text.push('\n'),
                Some('t') => text.push('\t'),
                Some('r') => text.push('\r'),
                Some(other) => text.push(other),
                None => {}
            },
            (Some(_), '"') => literals.extend(current.take()),
            (Some(text), other) => text.push(other),
        }
    }
    literals
}

fn on_large_stack(test: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn only_the_new_cases_hold_conditional_members_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut found = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(members(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        found += members(&case.source);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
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
    assert_eq!(found, 14);
    assert_eq!(assertions, 11);
    assert_eq!(cases, 1753);
}

#[test]
fn the_audit_finds_every_conditional_member_and_nothing_else() {
    for (source, expected) in [
        ("[1, 2 if c]", 1),
        ("[2 if c, 1]", 1),
        ("[1 if c, 2 if d]", 2),
        ("xs = [\n  1\n  2 if c\n]", 1),
        ("[1, 2 if c; 3, 4 if d]", 2),
        ("o = {a: 1, b: 2 if c}", 1),
        ("o = {a: 1 if c b: 2}", 1),
        ("o = {\"k k\": 1 if c, 3: 4 if d}", 2),
        ("o = {x, a: 1 if c}", 1),
        ("o = {...p, a: 1 if c}", 1),
        ("xs = [[1, 2 if c], 3]", 1),
        ("xs = [{a: 1, b: 2 if c} if d, 3]", 2),
        ("xs is [A, B if c]", 1),
        ("$Item.tags = [\"x\", \"y\" if $Item.k > 1]", 1),
        ("f([1, 2 if c])", 1),
        ("def g() => [1, 2 if c]", 1),
        ("h = k -> [1, 2 if c]", 1),
        ("try: xs = [1, 2 if c] catch: xs = error", 1),
        ("xs = [(1 if c else 2) if d, 3]", 1),
        ("xs = [c ? 1 : 2 if d, 3]", 1),
        ("xs = [x -> x if c, 2]", 1),
        ("[1, 2 if c else 3]", 0),
        ("[x for x in xs if x > 1]", 0),
        ("o = {a: 1 if c else 2}", 0),
        ("\"[1, 2 if c]\"", 0),
        ("# [1, 2 if c]\nx = 1", 0),
        ("[c ? 1 : 2, 3]", 0),
        ("if c: xs = [1, 2]", 0),
        ("xs = [1, 2] if c else []", 0),
        ("\"{{[1, 2 if c]}}\"", 0),
        ("xs.map(x -> x if c else 0)", 0),
    ] {
        assert_eq!(members(source), expected, "{source}");
    }
}

#[test]
fn every_new_case_gives_what_its_counterpart_gives() {
    for (title, twin) in own_titles().zip(COUNTERPARTS) {
        let case = own_case(title);
        assert_eq!(members(twin), 0, "{title}");
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            assertions,
            common::assertions::protected_assertions(&tree(twin)),
            "{title}"
        );
        let spelled = common::Case {
            title: title.to_string(),
            source: twin.to_string(),
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(&case, assertions.len()),
            run_checked(&spelled, assertions.len()),
            "{title}"
        );
    }
}

#[test]
fn the_new_cases_stand_after_conditional_expressions_and_before_nullish_coalescing() {
    let [(_, spec), (_, reference), (_, features), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid rolls back failed conditional expression updates",
            "Nucleoid defaults unknown values with nullish coalescing",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid chooses values with conditional expressions",
            "Nucleoid supplies defaults with nullish coalescing",
        ),
        (
            &features,
            &[FEATURES_TITLE][..],
            "Conditional expressions pick live values in either spelling",
            "Nullish coalescing defaults unknown values and keeps zero",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Conditional expressions grade live class records",
            "Nullish coalescing fills missing fields of live class records",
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
        .split_once("### Conditional list items and object entries\n")
        .expect("the language reference documents conditional members");
    let (_, block) = section.split_once("```\n").unwrap();
    let (example, _) = block.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(
        case.expected.as_deref(),
        Some("[[],{\"sale\":20,\"stock\":12}]")
    );
    for line in [
        "[a, b if condition, c]                 b is an item only while condition holds (NUC 222)",
        "{a: x, b: y if condition}              b is an entry only while condition holds (NUC 222)",
        "Full detail: [NUC 222](nuc-0222.md).",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let conditional = reference.find("\n### Conditional expressions\n").unwrap();
    let members = reference
        .find("\n### Conditional list items and object entries\n")
        .unwrap();
    let nullish = reference.find("\n### Nullish coalescing\n").unwrap();
    assert!(conditional < members && members < nullish);
    for (document, link) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 222](docs/nuc-0222.md)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 222](nuc-0222.md)",
        ),
    ] {
        let document = document.replace("\r\n", "\n");
        assert!(document.contains(link), "{link}");
        let conditional = document.find("\n## Conditional expressions\n").unwrap();
        let members = document
            .find("\n## Conditional list items and object entries\n")
            .unwrap();
        let nullish = document.find("\n## Nullish coalescing\n").unwrap();
        assert!(conditional < members && members < nullish, "{link}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let conditional = specification
        .find("\n## Conditional expressions\n")
        .unwrap();
    let nullish = specification.find("\n## Nullish coalescing\n").unwrap();
    let (before, contract) = specification
        .split_once("\n## Conditional list items and object entries\n")
        .expect("the specification states conditional members");
    assert!(conditional < before.len() && before.len() < nullish);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 222](docs/nuc-0222.md)",
        "`SyntaxError(\"Expected ']' but found keyword 'if'\")`",
        "`SyntaxError(\"Expected '}' but found keyword 'if'\")`",
        "`SyntaxError(\"Use all instead of every inside if\")`",
        "`[0, (1 if c else 2) if d]`",
        "`[A if c]`",
        "`c ? [A] : []`",
        "`[a, b if c] = [1, 2]`",
        "`tests/conditional_members.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

#[test]
fn list_members_run_as_their_counterparts_over_the_grid() {
    let mut succeeded = 0;
    let mut programs = 0;
    for length in [2, 3] {
        for mask in 1..(1 << length) {
            for seed in 0..4 {
                let members = list_members(length, mask, seed);
                let twin = twin_list(&members);
                let continued = members
                    .iter()
                    .skip(1)
                    .any(|(value, _)| value.starts_with(['[', '(', '{']));
                for separator in [", ", "\n"] {
                    if separator == "\n" && (seed % 2 == 1 || continued) {
                        continue;
                    }
                    let written = written_list(&members, separator);
                    for (context, probe) in CONTEXTS {
                        let steps = grid_steps(context, probe);
                        succeeded += runs_as_counterpart(&steps, &written, &twin);
                        programs += 1;
                    }
                }
            }
        }
    }
    assert_eq!(programs, 53 * CONTEXTS.len());
    assert_eq!(succeeded, programs * (3 + 2 * MUTATIONS.len()));
}

#[test]
fn entry_members_run_as_their_counterparts_over_the_grid() {
    let mut succeeded = 0;
    let mut programs = 0;
    for length in [2, 3] {
        for mask in 1..(1 << length) {
            for seed in 0..4 {
                let members = entry_members(length, mask, seed);
                let written = written_object(&members);
                let twin = twin_object(&members);
                for (context, probe) in CONTEXTS {
                    let steps = grid_steps(context, probe);
                    succeeded += runs_as_counterpart(&steps, &written, &twin);
                    programs += 1;
                }
            }
        }
    }
    assert_eq!(programs, 10 * 4 * CONTEXTS.len());
    assert_eq!(succeeded, programs * (3 + 2 * MUTATIONS.len()));
}

#[test]
fn every_form_runs_as_its_counterpart() {
    let forms = [
        (
            "[1, 2 if c; 3, 4 if d]",
            "[[].concat([1], c ? [2] : []), [].concat([3], d ? [4] : [])]",
        ),
        (
            "[[a, 1 if c], 2 if d]",
            "[].concat([[].concat([a], c ? [1] : [])], d ? [2] : [])",
        ),
        (
            "[{k: a, w: 1 if c} if d, 2]",
            "[].concat(d ? [{k: a, ...(c ? {w: 1} : {})}] : [], [2])",
        ),
        ("{a: 1 if c b: 2}", "{...(c ? {a: 1} : {}), b: 2}"),
        ("{a 1 if c b 2}", "{...(c ? {a: 1} : {}), b: 2}"),
        ("{x: 0, x: a if c}", "{x: 0, ...(c ? {x: a} : {})}"),
        ("{x: a if c, x: 0}", "{...(c ? {x: a} : {}), x: 0}"),
        (
            "{x: 1 if c, y: 0, x: 2 if d}",
            "{...(c ? {x: 1} : {}), y: 0, ...(d ? {x: 2} : {})}",
        ),
        ("{...o, k: a if c}", "{...o, ...(c ? {k: a} : {})}"),
        ("{k: a if c, ...o}", "{...(c ? {k: a} : {}), ...o}"),
        ("{**o, z: a if d}", "{**o, ...(d ? {z: a} : {})}"),
        (
            "{a, b: o.missing if c}",
            "{a, ...(c ? {b: o.missing} : {})}",
        ),
        ("{a, b: null if c}", "{a, ...(c ? {b: null} : {})}"),
        (
            "[a, o.missing if c, null if d]",
            "[].concat([a], c ? [o.missing] : [], d ? [null] : [])",
        ),
        (
            "[(1 if c else 2) if d, 3]",
            "[].concat(d ? [(1 if c else 2)] : [], [3])",
        ),
        (
            "[c ? 1 : 2 if d, 3]",
            "[].concat(d ? [c ? 1 : 2] : [], [3])",
        ),
        (
            "[1, 2 if c else 3, 4 if d]",
            "[].concat([1], [2 if c else 3], d ? [4] : [])",
        ),
        ("[x -> x if c, 2]", "[].concat(c ? [x -> x] : [], [2])"),
        (
            "[t(1), t(2) if t(c), t(3)]",
            "[].concat([t(1)], t(c) ? [t(2)] : [], [t(3)])",
        ),
        ("[a, 2 if c\n  , 3]", "[].concat([a], c ? [2] : [], [3])"),
        ("[a, 2\n  if c, 3]", "[].concat([a], c ? [2] : [], [3])"),
        (
            "[\n  a\n  2\n  if c\n  3\n]",
            "[].concat([a], c ? [2] : [], [3])",
        ),
        (
            "[\n  a\n  2 if c and\n    d\n  3\n]",
            "[].concat([a], c and d ? [2] : [], [3])",
        ),
        (
            "[1, 2 if c\n3; 4, 5 if d]",
            "[[].concat([1], c ? [2] : [], [3]), [].concat([4], d ? [5] : [])]",
        ),
        ("{a: 1 if c\nb: 2}", "{...(c ? {a: 1} : {})\nb: 2}"),
        ("{z: 0, a: 1 if c\n}", "{z: 0, ...(c ? {a: 1} : {})\n}"),
        ("{a: 1 if c\n, b: 2}", "{...(c ? {a: 1} : {})\n, b: 2}"),
    ];
    let mut succeeded = 0;
    for (written, twin) in forms {
        for (context, probe) in [CONTEXTS[0], CONTEXTS[1], CONTEXTS[4], CONTEXTS[6]] {
            let steps = grid_steps(context, probe);
            succeeded += runs_as_counterpart(&steps, written, twin);
        }
    }
    assert_eq!(succeeded, forms.len() * 4 * (3 + 2 * MUTATIONS.len()));
    let mut member = Runtime::new();
    let mut spelled = Runtime::new();
    for (step, expected) in [
        (
            "c = true\nd = false\na = 1\nys = [LIT, 0]\nys",
            json!([{"a": 1}, 0]),
        ),
        ("d = true\nys", json!([{"a": 1, "b": 1}, 0])),
        ("c = false\nys", json!([{"b": 1}, 0])),
    ] {
        let written = step.replace("LIT", "{\n  a: 1 if c\n  b: a if d\n}");
        let twin = step.replace("LIT", "{...(c ? {a: 1} : {}), ...(d ? {b: a} : {})}");
        assert_eq!(outcome_in(&mut member, &written), Ok(expected), "{step}");
        assert_eq!(
            outcome_in(&mut member, "ys"),
            outcome_in(&mut spelled, &format!("{twin}\nys")),
            "{step}"
        );
    }
}

#[test]
fn conditions_are_evaluated_first_and_left_out_values_never() {
    let prelude = "log = []\ndef t(x):\n  log.push(x)\n  return x\n";
    for (written, twin, expected) in [
        (
            "r = [t(1), t(2) if t(false), t(3) if t(true), t(4)]",
            "r = [].concat([t(1)], t(false) ? [t(2)] : [], t(true) ? [t(3)] : [], [t(4)])",
            json!([[1, 3, 4], [1, false, true, 3, 4]]),
        ),
        (
            "r = {a: t(1), b: t(2) if t(0), c: t(3) if t(\"y\"), d: t(4)}",
            "r = {a: t(1), ...(t(0) ? {b: t(2)} : {}), ...(t(\"y\") ? {c: t(3)} : {}), d: t(4)}",
            json!([{"a": 1, "c": 3, "d": 4}, [1, 0, "y", 3, 4]]),
        ),
        (
            "r = [t(1) if t(0), t(2) if t(\"\")]",
            "r = [].concat(t(0) ? [t(1)] : [], t(\"\") ? [t(2)] : [])",
            json!([[], [0, ""]]),
        ),
        (
            "r = [t(1); t(2) if t(false), t(3)]",
            "r = [[t(1)], [].concat(t(false) ? [t(2)] : [], [t(3)])]",
            json!([[[1], [3]], [1, false, 3]]),
        ),
        (
            "r = [undefined_name if t(false), t(5)]",
            "r = [].concat(t(false) ? [undefined_name] : [], [t(5)])",
            json!([[5], [false, 5]]),
        ),
        (
            "r = {k: undefined_name.deeper if t(0), z: t(9)}",
            "r = {...(t(0) ? {k: undefined_name.deeper} : {}), z: t(9)}",
            json!([{"z": 9}, [0, 9]]),
        ),
        (
            "try: r = [t(1), t(2) if missing, t(3)] catch: r = \"caught\"",
            "try: r = [].concat([t(1)], missing ? [t(2)] : [], [t(3)]) catch: r = \"caught\"",
            json!(["caught", []]),
        ),
    ] {
        let member = outcome(&format!("{prelude}{written}\n[r, log]"));
        assert_eq!(
            member,
            outcome(&format!("{prelude}{twin}\n[r, log]")),
            "{written}"
        );
        assert_eq!(member, Ok(expected), "{written}");
    }
    assert_eq!(
        outcome(&format!(
            "{prelude}r = [t(1), t(2) if undefined_name, t(3)]"
        )),
        Err("ReferenceError: undefined_name is not defined (line 5, column 1)".to_string())
    );
}

#[test]
fn conditions_have_the_truthiness_of_if() {
    let prelude = "class Item\no = {k: 1}\ndef t() => 1";
    let mut held = 0;
    for value in [
        "true",
        "false",
        "0",
        "1",
        "-1",
        "\"\"",
        "\"x\"",
        "null",
        "o.missing",
        "[]",
        "[0]",
        "{}",
        "0 / 0",
        "1 / 0",
        "t",
        "Item",
        "Item()",
    ] {
        let taken = outcome(&format!("{prelude}\nr = 0\nif {value}: r = 1\nr")) == Ok(json!(1));
        held += usize::from(taken);
        let list = if taken { json!([1, 2]) } else { json!([1]) };
        assert_eq!(
            outcome(&format!("{prelude}\n[1, 2 if {value}]")),
            Ok(list.clone()),
            "{value}"
        );
        assert_eq!(
            outcome(&format!("{prelude}\n[].concat([1], ({value}) ? [2] : [])")),
            Ok(list),
            "{value}"
        );
        let entries = if taken {
            json!({"a": 1, "b": 2})
        } else {
            json!({"a": 1})
        };
        assert_eq!(
            outcome(&format!("{prelude}\nr2 = {{a: 1, b: 2 if {value}}}\nr2")),
            Ok(entries),
            "{value}"
        );
    }
    assert_eq!(held, 11);
}

#[test]
fn included_entries_store_what_a_spread_stores() {
    let keys = "\nks = []\nfor k, v of o: ks.push(k)\n[o, ks]";
    for (written, twin, expected) in [
        (
            "c = true\no2 = {}\no = {a: 1, b: o2.missing if c, d: 2}",
            "c = true\no2 = {}\no = {a: 1, ...(c ? {b: o2.missing} : {}), d: 2}",
            json!([{"a": 1, "d": 2}, ["a", "d"]]),
        ),
        (
            "c = true\no = {a: null if c, z: 0}",
            "c = true\no = {...(c ? {a: null} : {}), z: 0}",
            json!([{"a": null, "z": 0}, ["a", "z"]]),
        ),
        (
            "c = true\no = {a: 1, a: 2 if c}",
            "c = true\no = {a: 1, ...(c ? {a: 2} : {})}",
            json!([{"a": 2}, ["a"]]),
        ),
        (
            "c = false\no = {a: 1, a: 2 if c}",
            "c = false\no = {a: 1, ...(c ? {a: 2} : {})}",
            json!([{"a": 1}, ["a"]]),
        ),
        (
            "c = true\no = {a: 1 if c, b: 2, a: 3}",
            "c = true\no = {...(c ? {a: 1} : {}), b: 2, a: 3}",
            json!([{"a": 3, "b": 2}, ["a", "b"]]),
        ),
        (
            "c = false\no = {a: 1 if c, b: 2, a: 3}",
            "c = false\no = {...(c ? {a: 1} : {}), b: 2, a: 3}",
            json!([{"a": 3, "b": 2}, ["b", "a"]]),
        ),
        (
            "c = false\no = {a: 1 if c, b: 2}\no.a = 3",
            "c = false\no = {...(c ? {a: 1} : {}), b: 2}\no.a = 3",
            json!([{"a": 3, "b": 2}, ["b", "a"]]),
        ),
        (
            "c = true\np = {a: 0, z: 9}\no = {...p, a: 1 if c}",
            "c = true\np = {a: 0, z: 9}\no = {...p, ...(c ? {a: 1} : {})}",
            json!([{"a": 1, "z": 9}, ["a", "z"]]),
        ),
        (
            "c = false\np = {a: 0, z: 9}\no = {...p, a: 1 if c}",
            "c = false\np = {a: 0, z: 9}\no = {...p, ...(c ? {a: 1} : {})}",
            json!([{"a": 0, "z": 9}, ["a", "z"]]),
        ),
    ] {
        let member = outcome(&format!("{written}{keys}"));
        assert_eq!(member, outcome(&format!("{twin}{keys}")), "{written}");
        assert_eq!(member, Ok(expected), "{written}");
    }
    assert_eq!(
        outcome("o2 = {}\no = {a: 1, b: o2.missing, d: 2}\nks = []\nfor k, v of o: ks.push(k)\nks"),
        Ok(json!(["a", "d"]))
    );
    assert_eq!(
        outcome("c = true\no2 = {}\nxs = [1, o2.missing if c, 3]\nxs.length"),
        Ok(json!(3))
    );
    for (source, deleted) in [
        ("o2 = {}\no = {a: 1, b: o2.missing}\ndelete o.b", true),
        (
            "c = true\no2 = {}\nxs = [1, 2 if c]\no = {a: 1, b: o2.missing}\ndelete o.b",
            true,
        ),
        (
            "c = true\no2 = {}\no = {a: 1, b: o2.missing if c}\ndelete o.b",
            false,
        ),
        (
            "c = true\no2 = {}\no = {a: 1, ...(c ? {b: o2.missing} : {})}\ndelete o.b",
            false,
        ),
    ] {
        assert_eq!(outcome(source), Ok(json!(deleted)), "{source}");
    }
    for (written, twin) in [
        (
            "c = false\np = {a: 0, z: 9}\no = {...p, a: 1 if c}\np.a = 5\no.a",
            "c = false\np = {a: 0, z: 9}\no = {...p, ...(c ? {a: 1} : {})}\np.a = 5\no.a",
        ),
        (
            "c = true\np = {a: 0, z: 9}\no = {...p, a: 1 if c}\nc = false\np.a = 5\no.a",
            "c = true\np = {a: 0, z: 9}\no = {...p, ...(c ? {a: 1} : {})}\nc = false\np.a = 5\no.a",
        ),
    ] {
        assert_eq!(outcome(written), Ok(json!(5)), "{written}");
        assert_eq!(outcome(twin), Ok(json!(5)), "{twin}");
    }
}

#[test]
fn standing_declarations_and_class_rules_follow_their_conditions() {
    let scenarios = [
        (
            "[0, 1 if c, 2 if d]",
            "[].concat([0], c ? [1] : [], d ? [2] : [])",
            vec![
                ("c = false\nd = false\nxs = LIT\nxs", json!([0])),
                ("d = true\nxs", json!([0, 2])),
                ("c = true\nxs", json!([0, 1, 2])),
                ("d = false\nxs", json!([0, 1])),
            ],
        ),
        (
            "[\"t\", \"wall\" if $Tile.kind == \"wall\", \"big\" if $Tile.size > 2]",
            "[].concat([\"t\"], $Tile.kind == \"wall\" ? [\"wall\"] : [], $Tile.size > 2 ? [\"big\"] : [])",
            vec![
                (
                    "class Tile\n$Tile.marks = LIT\na = Tile(kind=\"wall\", size=1)\nb = Tile(kind=\"floor\", size=5)\n[a.marks, b.marks]",
                    json!([["t", "wall"], ["t", "big"]]),
                ),
                (
                    "a.size = 4\nb.kind = \"wall\"\n[a.marks, b.marks]",
                    json!([["t", "wall", "big"], ["t", "wall", "big"]]),
                ),
                ("b.size = 0\nb.marks", json!(["t", "wall"])),
            ],
        ),
        (
            "{kind: $Tile.kind, heavy: true if $Tile.size > 2}",
            "{kind: $Tile.kind, ...($Tile.size > 2 ? {heavy: true} : {})}",
            vec![
                (
                    "class Tile\n$Tile.info = LIT\na = Tile(kind=\"w\", size=1)\na.info",
                    json!({"kind": "w"}),
                ),
                ("a.size = 3\na.info", json!({"heavy": true, "kind": "w"})),
            ],
        ),
        (
            "[\"t\", \"big\" if this.size > 2]",
            "[].concat([\"t\"], this.size > 2 ? [\"big\"] : [])",
            vec![
                (
                    "class Tile:\n  def marks():\n    return LIT\na = Tile(size=3)\na.marks()",
                    json!(["t", "big"]),
                ),
                ("a.size = 1\na.marks()", json!(["t"])),
            ],
        ),
        (
            "[1, 2 if o.flag]",
            "[].concat([1], o.flag ? [2] : [])",
            vec![
                ("o = {}\nxs = LIT\nxs", json!([1])),
                ("o.flag = true\nxs", json!([1, 2])),
                ("o.flag = false\nxs", json!([1])),
            ],
        ),
    ];
    let mut succeeded = 0;
    for (written, twin, steps) in scenarios {
        let sources: Vec<String> = steps.iter().map(|(step, _)| step.to_string()).collect();
        succeeded += runs_as_counterpart(&sources, written, twin);
        let mut runtime = Runtime::new();
        for (step, expected) in steps {
            assert_eq!(
                outcome_in(&mut runtime, &step.replace("LIT", written)),
                Ok(expected),
                "{written}: {step}"
            );
        }
    }
    assert_eq!(succeeded, 14);
    let mut member = Runtime::new();
    let mut spelled = Runtime::new();
    for (step, expected) in [
        (
            "class Tile\n$Tile.marks = LIT\na = Tile(kind=\"w\", size=3)\nb = Tile(kind=\"v\", size=1)\n[a.marks, b.marks]",
            json!([["w", "big"], ["v"]]),
        ),
        ("b.size = 5\nb.marks", json!(["v", "big"])),
        ("a.kind = \"u\"\na.size = 0\na.marks", json!(["u"])),
    ] {
        let written = outcome_in(
            &mut member,
            &step.replace("LIT", "[.kind, \"big\" if .size > 2]"),
        );
        let twin = outcome_in(
            &mut spelled,
            &step.replace(
                "LIT",
                "[].concat([$Tile.kind], $Tile.size > 2 ? [\"big\"] : [])",
            ),
        );
        assert_eq!(written, twin, "{step}");
        assert_eq!(written, Ok(expected), "{step}");
    }
}

#[test]
fn is_values_read_words_in_values_and_variables_in_conditions() {
    for (written, member_free, expected) in [
        (
            "rainy = true\ngear is [boots, umbrella if rainy]\ngear",
            "rainy = true\ngear is [boots, umbrella]\ngear",
            json!(["boots", "umbrella"]),
        ),
        (
            "rainy = false\ngear is [boots, umbrella if rainy]\ngear",
            "rainy = false\ngear is [boots]\ngear",
            json!(["boots"]),
        ),
        (
            "rainy = true\nboots = 7\ngear is [boots, umbrella if rainy]\ngear",
            "rainy = true\nboots = 7\ngear is [boots, umbrella]\ngear",
            json!([7, "umbrella"]),
        ),
        (
            "rainy = true\ngear is {main: boots, extra: umbrella if rainy}\ngear",
            "rainy = true\ngear is {main: boots, extra: umbrella}\ngear",
            json!({"extra": "umbrella", "main": "boots"}),
        ),
        (
            "rainy = true\ngear is [boots, umbrella if rainy]\numbrella = 3\ngear",
            "rainy = true\ngear is [boots, umbrella]\numbrella = 3\ngear",
            json!(["boots", 3]),
        ),
    ] {
        assert_eq!(outcome(written), Ok(expected.clone()), "{written}");
        assert_eq!(outcome(member_free), Ok(expected), "{member_free}");
    }
    assert_eq!(
        outcome("gear is [boots, rainy]\ngear"),
        Ok(json!(["boots", "rainy"]))
    );
    assert_eq!(
        shown("gear is [boots, umbrella if rainy]\ngear"),
        "ReferenceError: rainy is not defined (line 1, column 1)"
    );
    for source in [
        "gear is [boots, umbrella if raining == true]\ngear",
        "gear is [boots, raining == true]\ngear",
    ] {
        assert_eq!(
            shown(source),
            "ReferenceError: raining is not defined (line 1, column 1)",
            "{source}"
        );
    }
    for (written, accepted, expected) in [
        (
            "xs is [1, 2 if [Zed][0] == \"Zed\"]\nxs",
            "xs is [1, (2 if [Zed][0] == \"Zed\" else 3)]\nxs",
            "[1,2]",
        ),
        (
            "c = true\nxs is [[1, B if c], 2]\nxs",
            "c = true\nxs is [[1, B], 2]\nxs",
            "[[1,\"B\"],2]",
        ),
        (
            "c = true\nxs is [[1, B if c] for y in [1]]\nxs",
            "c = true\nxs is [[1, B] for y in [1]]\nxs",
            "ReferenceError: B is not defined (line 2, column 1)",
        ),
        (
            "xs is [[1, 2 if [Zed][0] == \"Zed\"] for y in [1]]\nxs",
            "xs is [[1, (2 if [Zed][0] == \"Zed\" else 3)] for y in [1]]\nxs",
            "ReferenceError: Zed is not defined (line 1, column 1)",
        ),
    ] {
        assert_eq!(shown(written), expected, "{written}");
        assert_eq!(shown(accepted), expected, "{accepted}");
    }
}

#[test]
fn reasoning_in_a_member_makes_its_declaration_an_observer() {
    for source in [
        "c = true\nplain = [0, 1 if c]\nseen = [0, (model |> nodes).length if c]\nasked = [0, 1 if (model |> nodes).length > 0]\nmodel |> nodes",
        "c = true\nplain = [0].concat(c ? [1] : [])\nseen = [0].concat(c ? [(model |> nodes).length] : [])\nasked = [0].concat((model |> nodes).length > 0 ? [1] : [])\nmodel |> nodes",
        "c = true\nplain = [0, 1 if c]\nasked = c ? 0 : [0, 1 if (model |> nodes).length > 0]\nseen = c ? 0 : {k: 0, n: (model |> nodes).length if c}\nmodel |> nodes",
        "c = true\nplain = [0].concat(c ? [1] : [])\nasked = c ? 0 : [0].concat((model |> nodes).length > 0 ? [1] : [])\nseen = c ? 0 : {k: 0, ...(c ? {n: (model |> nodes).length} : {})}\nmodel |> nodes",
    ] {
        assert_eq!(outcome(source), Ok(json!(["c", "plain"])), "{source}");
    }
}

#[test]
fn class_rules_check_the_names_their_members_read() {
    for (written, twin, error) in [
        (
            "class Item\nc = false\n$Item.xs = [0, missing if c]",
            "class Item\nc = false\n$Item.xs = [0].concat(c ? [missing] : [])",
            "ReferenceError: missing is not defined (line 3, column 1)",
        ),
        (
            "class Item\n$Item.xs = [0, second if first]",
            "class Item\n$Item.xs = [0].concat(first ? [second] : [])",
            "ReferenceError: first is not defined (line 2, column 1)",
        ),
        (
            "class Item\nc = false\n$Item.o = {a: 0, b: missing if c}",
            "class Item\nc = false\n$Item.o = {a: 0, ...(c ? {b: missing} : {})}",
            "ReferenceError: missing is not defined (line 3, column 1)",
        ),
        (
            "class Item\n$Item.o = {a: 0, b: second if first}",
            "class Item\n$Item.o = {a: 0, ...(first ? {b: second} : {})}",
            "ReferenceError: first is not defined (line 2, column 1)",
        ),
    ] {
        assert_eq!(shown(written), error, "{written}");
        assert_eq!(shown(twin), error, "{twin}");
    }
}

#[test]
fn value_snapshots_freeze_inside_members() {
    for (written, twin, expected) in [
        (
            "box = {}\nn = 1\nc = true\nm = 0\nbox.items = [m, n.value if c]\nbox.flags = [m, 1 if n.value > 1]\nbox.info = {a: m, b: n.value if c, d: 1 if n.value > 1}\nn = 2\nm = 5\n[box.items, box.flags, box.info]",
            "box = {}\nn = 1\nc = true\nm = 0\nbox.items = [m].concat(c ? [n.value] : [])\nbox.flags = [m].concat(n.value > 1 ? [1] : [])\nbox.info = {a: m, ...(c ? {b: n.value} : {}), ...(n.value > 1 ? {d: 1} : {})}\nn = 2\nm = 5\n[box.items, box.flags, box.info]",
            json!([[5, 1], [5], {"a": 5, "b": 1}]),
        ),
        (
            "n = 1\nc = true\nm = 0\nr = 0\nif [m, n.value if c][1] == 1 and m >= 0:\n    r = m\nn = 2\nm = 5\nr",
            "n = 1\nc = true\nm = 0\nr = 0\nif [m].concat(c ? [n.value] : [])[1] == 1 and m >= 0:\n    r = m\nn = 2\nm = 5\nr",
            json!(5),
        ),
        (
            "n = 1\nm = 0\nr = 0\nif [m, 7 if n.value < 2].length == 2 and m >= 0:\n    r = m\nn = 2\nm = 5\nr",
            "n = 1\nm = 0\nr = 0\nif [m].concat(n.value < 2 ? [7] : []).length == 2 and m >= 0:\n    r = m\nn = 2\nm = 5\nr",
            json!(5),
        ),
    ] {
        assert_eq!(outcome(written), Ok(expected.clone()), "{written}");
        assert_eq!(outcome(twin), Ok(expected), "{twin}");
    }
}

#[test]
fn failures_roll_back_as_their_counterparts_do() {
    let steps: Vec<String> = [
        "c = false\nn = 0",
        "xs = LIT",
        "[xs, c, n]",
        "c = true",
        "[xs, c, n]",
        "n = 1\nc = true",
        "[xs, c, n]",
        "boom = 5\nc = true",
        "[xs, c, n]",
        "boom = undefined_name",
        "[xs, c, n, boom]",
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    let mut succeeded = 0;
    for (written, twin) in [
        ("[1, boom if c]", "[].concat([1], c ? [boom] : [])"),
        ("{a: 1, b: boom if c}", "{a: 1, ...(c ? {b: boom} : {})}"),
        (
            "[1, 2 if c and boom > 1]",
            "[].concat([1], c and boom > 1 ? [2] : [])",
        ),
    ] {
        succeeded += runs_as_counterpart(&steps, written, twin);
    }
    assert_eq!(succeeded, 3 * (steps.len() - 3));
    for (written, twin) in [
        (
            "[1, nothing_here if c]",
            "[].concat([1], c ? [nothing_here] : [])",
        ),
        (
            "{a: 1, b: nothing_here if c}",
            "{a: 1, ...(c ? {b: nothing_here} : {})}",
        ),
    ] {
        let program = "c = false\nxs = LIT\ntry: c = true catch: e = error\n[xs, c, e]";
        let member = outcome(&program.replace("LIT", written));
        assert_eq!(member, outcome(&program.replace("LIT", twin)), "{written}");
        let Ok(serde_json::Value::Array(parts)) = member else {
            panic!("{written} returns a list");
        };
        assert_eq!(parts.get(1), Some(&json!(false)), "{written}");
    }
    assert_eq!(
        outcome(
            "c = false\nxs = [1, nothing_here if c]\ntry: c = true catch: e = \"caught\"\n[xs, c, e]"
        ),
        Ok(json!([[1], false, "caught"]))
    );
}

#[test]
fn every_kept_reading_stays_as_it_was() {
    for (source, expected) in KEPT {
        assert_eq!(members_or_zero(source), 0, "{source}");
        match outcome(source) {
            Ok(value) => assert_eq!(
                value,
                integral(serde_json::from_str::<serde_json::Value>(expected).unwrap()),
                "{source}"
            ),
            Err(error) => assert_eq!(error, expected, "{source}"),
        }
    }
    assert_eq!(
        outcome("c = true\nd = true\n[1, (2 if c else 3) if d]"),
        Ok(json!([1, 2]))
    );
}

fn members_or_zero(source: &str) -> usize {
    parse(source).map_or(0, |statements| {
        format!("{statements:?}")
            .matches("ConditionalMember {")
            .count()
    })
}

#[test]
fn a_literal_whose_only_member_is_conditional_keeps_its_error() {
    for (alone, error, sibling, value) in ALONE {
        assert_eq!(shown(alone), error, "{alone}");
        assert_eq!(
            Runtime::check(alone).unwrap_err().to_string(),
            error,
            "{alone}"
        );
        assert_eq!(members(sibling), 1, "{sibling}");
        assert_eq!(shown(sibling), value, "{sibling}");
    }
}

#[test]
fn assignment_targets_keep_their_errors() {
    for (source, error) in TARGETS {
        assert_eq!(shown(source), error, "{source}");
        assert_eq!(
            Runtime::check(source).unwrap_err().to_string(),
            error,
            "{source}"
        );
    }
    for (source, expected) in [
        ("c = true\nx = [1, 2 if c]\nx", json!([1, 2])),
        ("c = true\nxs = [1]\nxs += [2, 3 if c]\nxs", json!(null)),
        (
            "c = true\nclass Item\n$Item.tags = [1, 2 if c]\nItem().tags",
            json!([1, 2]),
        ),
        ("c = true\no = {}\ndelete o[[1, 2 if c]]", json!(false)),
        ("c = true\nfor x in [1, 2 if c]: c = c\nc", json!(true)),
    ] {
        assert_eq!(outcome(source), Ok(expected), "{source}");
    }
    for (written, twin, error) in [
        (
            "c = true\nxs = [1, 2 if c]\nxs[0 if c else 1] = 5",
            "c = true\nxs = [1].concat(c ? [2] : [])\nxs[0 if c else 1] = 5",
            "SyntaxError: Cannot assign to xs[(c?0:1)] (line 3, column 1)",
        ),
        (
            "c = true\ne = true\nxs = [1, 2 if c]\n[(a if c else b), d if e] = [1, 2]",
            "c = true\ne = true\nxs = [1].concat(c ? [2] : [])\n[(a if c else b), d if e] = [1, 2]",
            "SyntaxError: Expected ']' but found keyword 'if' (line 4, column 21)",
        ),
        (
            "c = true\nxs = [1, 2 if c]\ns = f\"{[1, 2 if c]}\"",
            "c = true\nxs = [1].concat(c ? [2] : [])\ns = f\"{[1, 2 if c]}\"",
            "SyntaxError: Expected ']' but found keyword 'if' (line 3, column 14)",
        ),
        (
            "c = true\nxs = [1, 2 if c]\ns = f\"v{ {a: 1, b: 2 if c} }\"",
            "c = true\nxs = [1].concat(c ? [2] : [])\ns = f\"v{ {a: 1, b: 2 if c} }\"",
            "SyntaxError: Expected '}' but found keyword 'if' (line 3, column 22)",
        ),
    ] {
        assert_eq!(shown(written), error, "{written}");
        assert_eq!(shown(twin), error, "{twin}");
    }
}

#[test]
fn former_errors_change_only_as_documented() {
    for (source, error) in CHANGED {
        assert_eq!(shown(source), error, "{source}");
    }
    for (source, error) in MEMBER_FREE {
        assert_eq!(members_or_zero(source), 0, "{source}");
        assert_eq!(shown(source), error, "{source}");
    }
}

#[test]
fn no_input_that_every_inside_if_pins_holds_a_conditional_member() {
    let suite = include_str!("every_inside_if.rs");
    let mut inputs = 0;
    let mut guarded = 0;
    let mut stated = 0;
    for literal in string_literals(suite) {
        let spellings = ["every Order", "all Order", "any Order", "$Order"]
            .map(|word| literal.replace("{c}", word));
        for source in spellings {
            let (bracketed, guards, statements) = bracketed_ifs(&source);
            assert_eq!(bracketed, guards + statements, "{source}");
            assert_eq!(members_or_zero(&source), 0, "{source}");
            guarded += usize::from(guards > 0);
            stated += usize::from(statements > 0);
            inputs += 1;
        }
    }
    assert!(inputs > 300, "{inputs}");
    assert!(guarded > 0 && stated > 0, "{guarded} {stated}");
    assert_eq!(bracketed_ifs("[1, 2 if c, 3]"), (1, 0, 0));
    assert_eq!(bracketed_ifs("[x for x in xs if x > 1]"), (1, 1, 0));
    assert_eq!(bracketed_ifs("f = function() { if c: r = 1 }"), (1, 0, 1));
    assert_eq!(
        shown("class Order\nOrder(ok=true)\nif true:\n  xs = [1, 2 if every Order.ok]"),
        "SyntaxError: Use all instead of every inside if (line 4, column 17)"
    );
    for (member, conditional) in [
        (
            "class Order\nOrder(ok=true)\nif true:\n  xs = [1, 2 if all Order.ok]\nxs",
            "class Order\nOrder(ok=true)\nif true:\n  xs = [1, 2 if all Order.ok else 0]\nxs",
        ),
        (
            "class Order\nOrder(ok=true)\nxs = [1, 2 if every Order.ok]\nxs",
            "class Order\nOrder(ok=true)\nxs = [1, (2 if every Order.ok else 0)]\nxs",
        ),
    ] {
        let included = shown(conditional) == "[1,2]";
        assert_eq!(
            shown(member),
            if included { "[1,2]" } else { "[1]" },
            "{member}"
        );
    }
    assert_eq!(
        shown("class Order\nOrder(ok=true)\nif true:\n  xs = [1, 2 if all Order.ok]\nxs"),
        "[1,2]"
    );
}

#[test]
fn members_render_as_written() {
    let sources = [
        "xs = [1, 2 if c, 3]",
        "o = {a: 1, b: 2 if c}",
        "xs = [(1 if c else 2) if d, 3]",
        "xs = [c ? 1 : 2 if d, 3]",
        "xs = [1, 2 if c and not d]",
        "xs = [\n  1\n  2 if c\n]",
        "xs = [1, 2 if c; 3 if d, 4]",
        "o = {a 1 if c b 2}",
        "xs is [A, B if c]",
        "xs is [A, (x) if c]",
        "xs is [A, 2 if [(c2)][0]]",
    ];
    let shown: Vec<String> = sources.iter().map(|source| rendered(source)).collect();
    assert_eq!(
        shown,
        [
            "xs=[1,2 if c,3]",
            "o={\"a\":1,\"b\":2 if c}",
            "xs=[(c?1:2) if d,3]",
            "xs=[(c?1:2) if d,3]",
            "xs=[1,2 if c&&!d]",
            "xs=[1,2 if c]",
            "xs=[[1,2 if c],[3 if d,4]]",
            "o={\"a\":1 if c,\"b\":2}",
            "xs is [A,B if c]",
            "xs is [A,(x) if c]",
            "xs is [A,2 if [(c2)][0]]",
        ]
    );
    for (source, shown) in sources.iter().zip(&shown) {
        assert_eq!(tree(shown), tree(source), "{source}");
    }
    let mut runtime = Runtime::new();
    runtime.run("c = true\nxs = [1, 2 if c]").unwrap();
    assert_eq!(
        outcome_in(&mut runtime, "(why xs)[0].rule"),
        Ok(json!("xs = [1,2 if c]"))
    );
    assert_eq!(
        outcome_in(&mut runtime, "(affects c)[0].rule"),
        Ok(json!("xs = [1,2 if c]"))
    );
    let mut standing = Runtime::new();
    standing
        .run("c = true\nr = 0\nif [1, 2 if c].length > 1: r = 1")
        .unwrap();
    let keys: Vec<String> = standing
        .graph
        .nodes()
        .map(|node| node.key.to_string())
        .collect();
    assert!(
        keys.iter().any(|key| key.contains("[1,2 if c]")),
        "{keys:?}"
    );
}

#[test]
fn parse_expression_reads_members_and_check_accepts_them() {
    let expression = parse_expression("[1, 2 if c]").unwrap();
    let Expr::List(items) = &expression else {
        panic!("{expression:?} is a list");
    };
    let [
        Expr::Number(first),
        Expr::ConditionalMember { value, condition },
    ] = items.as_slice()
    else {
        panic!("{items:?} holds a plain and a conditional item");
    };
    assert_eq!(*first, 1.0);
    assert!(matches!(value.as_ref(), Expr::Number(number) if *number == 2.0));
    assert!(matches!(condition.as_ref(), Expr::Identifier(name) if name == "c"));
    assert_eq!(
        parse_expression("[2 if c]").unwrap_err().to_string(),
        "SyntaxError: Expected ']' but found keyword 'if' (line 1, column 4)"
    );
    for source in [
        "[1, 2 if c]",
        "{a: 1, b: 2 if c}",
        "[1, 2 if c; 3]",
        "{a: 1 if c b: 2}",
    ] {
        assert!(parse_expression(source).is_ok(), "{source}");
        assert!(Runtime::check(&format!("x = {source}")).is_ok(), "{source}");
        assert!(
            Runtime::check(&format!("x = {source}\r\ny = 1\r\n")).is_ok(),
            "{source}"
        );
    }
}

fn member_in(expression: &Expr) -> &Expr {
    let found = match expression {
        Expr::List(items) => items
            .iter()
            .find(|item| matches!(item, Expr::ConditionalMember { .. })),
        Expr::ObjectLiteral(entries) => entries
            .iter()
            .map(|(_, value)| value)
            .find(|value| matches!(value, Expr::ConditionalMember { .. })),
        _ => None,
    };
    found.unwrap_or_else(|| panic!("{expression:?} holds a conditional member"))
}

#[test]
fn a_member_is_an_operator_node_that_walks_its_condition_then_its_value() {
    for (source, roots) in [
        ("[0, x if c]", vec!["c", "x"]),
        ("[0, a + b if c and d]", vec!["c", "d", "a", "b"]),
        ("{k: 0, m: x * y if not c}", vec!["c", "x", "y"]),
    ] {
        let parsed = parse_expression(source).unwrap();
        let Ast::Operator(operator) = Ast::convert(member_in(&parsed)) else {
            panic!("the member of {source} is an operator node");
        };
        let names: Vec<Expr> = roots
            .iter()
            .map(|root| Expr::Identifier((*root).to_string()))
            .collect();
        assert_eq!(
            operator.walk(),
            names.iter().collect::<Vec<_>>(),
            "{source}"
        );
    }
}

#[test]
fn members_spend_no_more_steps_than_their_counterparts() {
    for (written, twin) in [
        ("[1, 2 if c, 3]", "[].concat([1], c ? [2] : [], [3])"),
        (
            "{a: 1, b: 2 if c, d: 3}",
            "{a: 1, ...(c ? {b: 2} : {}), d: 3}",
        ),
    ] {
        for state in ["c = true", "c = false"] {
            let program = |literal: &str| format!("{state}\nxs = {literal}\nxs");
            assert!(
                steps_needed(&program(written)) <= steps_needed(&program(twin)),
                "{written} {state}"
            );
        }
    }
}

#[test]
fn deep_nesting_reads_as_its_counterpart_and_stops_cleanly() {
    on_large_stack(|| {
        for depth in [1, 5, 10, 15] {
            let mut written = "1".to_string();
            let mut spelled = "1".to_string();
            for _ in 0..depth {
                written = format!("[0, {written} if c]");
                spelled = format!("[].concat([0], c ? [{spelled}] : [])");
            }
            assert_eq!(
                outcome(&format!("c = true\n{written}")),
                outcome(&format!("c = true\n{spelled}")),
                "{depth}"
            );
        }
        for depth in [40, 80, 160, 400] {
            let mut written = "1".to_string();
            for _ in 0..depth {
                written = format!("[0, {written} if c]");
            }
            match outcome(&format!("c = true\nx = {written}\n1")) {
                Ok(value) => assert_eq!(value, json!(1), "{depth}"),
                Err(error) => assert!(
                    error.starts_with("SyntaxError: Expressions are nested too deeply")
                        || error.contains("Maximum"),
                    "{depth}: {error}"
                ),
            }
        }
    });
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-conditional-members-{label}-{}.nuc",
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

#[test]
fn files_graphs_checks_and_repl_sessions_read_members() {
    let file = SourceFile::new("file");
    let program = "c = false\nd = true\nxs = LIST\no = OBJECT\nc = true\n[xs, o]";
    let written = program
        .replace("LIST", "[1, 2 if c, 3 if d]")
        .replace("OBJECT", "{a: 1, b: 2 if c}");
    let spelled = program
        .replace("LIST", "[].concat([1], c ? [2] : [], d ? [3] : [])")
        .replace("OBJECT", "{a: 1, ...(c ? {b: 2} : {})}");
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "1,2,3,[object obj:1]\n"),
            (&["--json"][..], "[[1.0,2.0,3.0],{\"a\":1.0,\"b\":2.0}]\n"),
        ] {
            let member = file.run(&written.replace('\n', newline), options);
            let twin = file.run(&spelled.replace('\n', newline), options);
            assert!(member.status.success(), "{options:?} {member:?}");
            assert!(member.stderr.is_empty(), "{options:?} {member:?}");
            assert!(twin.status.success() && twin.stderr.is_empty(), "{twin:?}");
            let stdout = String::from_utf8(member.stdout).unwrap();
            assert_eq!(
                renumbered(&stdout),
                renumbered(&String::from_utf8(twin.stdout).unwrap()),
                "{options:?}"
            );
            assert_eq!(stdout, expected, "{options:?}");
        }
        let checked = file.run(&written.replace('\n', newline), &["--check"]);
        assert!(checked.status.success(), "{checked:?}");
        assert!(checked.stdout.is_empty() && checked.stderr.is_empty());
        let alone = file.run(
            &"c = true\nxs = [2 if c]\n".replace('\n', newline),
            &["--check"],
        );
        assert!(!alone.status.success(), "{alone:?}");
        assert_eq!(
            String::from_utf8(alone.stderr).unwrap(),
            "SyntaxError: Expected ']' but found keyword 'if' (line 2, column 9)\n"
        );
    }
    let graphed = file.run("c = true\nxs = [1, 2 if c]\nxs", &["--graph"]);
    assert!(graphed.status.success(), "{graphed:?}");
    assert_eq!(
        String::from_utf8(graphed.stdout).unwrap(),
        "1,2\n\nlogic graph (2 nodes)\n  c [variable]\n    updates  xs\n  xs [variable]\n    reads    c\n"
    );
    let session =
        "c = false\nxs = [1, 2 if c]\no = {a: 1, b: 2 if c}\nxs\no\nc = true\nxs\no\n.exit\n";
    let twin_session = "c = false\nxs = [].concat([1], c ? [2] : [])\no = {a: 1, ...(c ? {b: 2} : {})}\nxs\no\nc = true\nxs\no\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let member = repl(&session.replace('\n', newline), options);
            let twin = repl(&twin_session.replace('\n', newline), options);
            assert!(member.status.success(), "{options:?} {member:?}");
            assert_eq!(member.stdout, twin.stdout, "{options:?}");
            assert_eq!(member.stderr, twin.stderr, "{options:?}");
            assert!(
                String::from_utf8(member.stdout)
                    .unwrap()
                    .starts_with(BANNER),
                "{options:?}"
            );
        }
    }
    let errors = repl("c = true\n[2 if c]\n[1, 2 if c]\n.exit\n", &["--plain"]);
    assert_eq!(
        String::from_utf8(errors.stderr).unwrap(),
        "SyntaxError: Expected ']' but found keyword 'if' (line 1, column 4)\n"
    );
    assert_eq!(
        String::from_utf8(errors.stdout).unwrap(),
        format!("{BANNER}true\n1,2\n")
    );
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.222.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut found = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-222-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(members(&record.code) > 0, "{}", record.id);
        found += members(&record.code);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        run_checked(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        );
    }
    assert_eq!(found, 21);
}

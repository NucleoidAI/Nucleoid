mod common;

use std::collections::BTreeSet;
use std::io::Write;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::lexer::{Keyword, Token, tokenize};
use nucleoid::lang::ast::{Expr, parse, parse_expression};
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;
use serde_json::{Value, json};

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid reads a function's parameter and a method's self in generator arguments",
    "Nucleoid adds up the prices inside paid orders with two for clauses in a generator argument",
    "Nucleoid adds up the days of each worker's tasks with a generator argument in a class level rule",
    "Nucleoid calls a program's own all with the list of a generator argument",
];
const REFERENCE_TITLE: &str =
    "Nucleoid checks and adds up the tasks of a class with generator arguments";
const FEATURES_TITLE: &str = "Totals, tests and texts about a list read like Python and stay live";
const EXAMPLES_TITLE: &str = "A plan lists its open tasks and adds up the long ones";

const NAMES: [&str; 5] = ["any", "all", "sum", "min", "max"];
const WORDS: [&str; 6] = ["any", "all", "sum", "min", "max", "join"];
const KEYWORDS: [&str; 4] = ["for", "in", "of", "if"];
const PLACES: usize = 9;
const BESIDE: &str = "\"-\".join(beside for beside in [4, 2])";
const BANNER_END: &str = "Type .help for available commands.\n";

const ROLES: [(&str, &str); 15] = [
    ("W = 2\nx = W * 3\nW = 4\n[x, (W), -W]", "[12,4,-4]"),
    ("W = {a: [1]}\nW.a[0]", "1"),
    ("W := 5\nW += 1\nW", "6"),
    ("class C\nC(n=1)\nfor W in C: W.n = 5\nC[0].n", "5"),
    ("[W for W in [1, 2] if W > 1]", "[2]"),
    ("any W in [1, 2]: W > 1", "true"),
    ("def W(a): return a.length\nW([1, 2])", "2"),
    ("W = (a, b) -> a + b\nW(1, 2)", "3"),
    ("def f(W): return W + 1\nf(2)", "3"),
    ("def f(W=2): return W\n[f(), f(W=3)]", "[2,3]"),
    ("[1, 2].map(W => W * 2)", "[2,4]"),
    (
        "class W\nW(a=1)\n[W.length, any q in W: q.a == 1]",
        "[1,true]",
    ),
    ("class C:\n    def W(a): return a\nc = C()\nc.W(3)", "3"),
    ("o = {a: 1, W: {W: 2}}\no.W.W", "2"),
    ("class C\nc = C(W=3 b=1)\nc.W", "3"),
];
const MEMBERS: [(&str, &str); 8] = [
    ("o = {}\no.W = 3\no.W += 1\n[o.W]", "[4]"),
    ("o = {}\no.W = a => a + 1\no.W(2)", "3"),
    (
        "o = {}\no.W = 2\nf = a => a\n[f(o.W), f(o.W, o.W), f(-o.W + o.W)]",
        "[2,2,0]",
    ),
    ("o = {}\no.W = {}\no.W.W = 2\no.W.W", "2"),
    ("o = {}\no.W = 2\n[o].map(.W)", "[2]"),
    ("o = {}\no.W = 1\nany x in [o]: x.W", "true"),
    ("o = {}\no.W = 1\n[x.W for x in [o] if x.W]", "[1]"),
    ("class C\n$C.W = 2\nc = C()\nc.W", "2"),
];
const TEXTS: [(&str, &str); 16] = [
    ("\"@\"", "\"@\""),
    ("'@'", "\"@\""),
    ("`@`", "\"@\""),
    ("`${1} @ ${2}`", "\"1 @ 2\""),
    ("f\"@ {1}\"", "\"@ 1\""),
    ("\"{@}\"", "\"{@}\""),
    ("\"{{@}}\"", "\"{{@}}\""),
    ("\"{{1}} {{@}}\"", "\"1 {{@}}\""),
    ("a = 1\n\"{{a if @ else 2}}\"", "\"{{a if @ else 2}}\""),
    ("a = 1\n`${a if @ else b}`", "\"1\""),
    ("a = 1\n`${a if @}`", "\"1\""),
    ("a = 1\n`${a @}`", "\"1\""),
    ("a = 1\n`${a, @}`", "\"1\""),
    ("a = 1 /* @ */ # @\na // @", "1"),
    ("o = {\"@\": 1}\no", "{\"@\":1}"),
    ("/a@/.test(\"a@\")", "false"),
];
const TOGETHER: [(&str, &str); 42] = [
    ("r = {}\nr.for = 7\nmax = a => a\nmax(r.for)", "7"),
    (
        "r = {}\nr.for = 7\nr.in = 8\ndef sum(a, b): return [a, b]\nsum(r.for, r.in)",
        "[7,8]",
    ),
    (
        "r = {}\nr.for = {x: {}}\nr.for.x.in = {xs: {}}\nr.for.x.in.xs.if = {c: 7}\nmax = a => a\nmax(r.for.x.in.xs.if.c)",
        "7",
    ),
    (
        "r = {}\nr.for = 1\nxs = [1, 2]\nc = 1\nmax = a => a\nmax(r.for in xs if c else 3)",
        "true",
    ),
    (
        "r = {}\nr.for = 1\nr.in = 2\nr.if = 3\nmax = a => a\nmax(r.for if r.in > 5 else r.if)",
        "3",
    ),
    ("r = {}\nr.for = 4\ndef max(f): return f(r)\nmax(.for)", "4"),
    (
        "def max(f): return f({a: 4})\n[max(.a) for x in [1, 2]]",
        "[4,4]",
    ),
    ("r = {}\nr.for = [4, 5]\n\"-\".join(r.for)", "\"4-5\""),
    ("r = {}\nr.for = [4, 5]\nr.for.join(\"-\")", "\"4-5\""),
    ("r = {}\nr.for = 2\nmax = a => a\nmax(\n    r.for\n)", "2"),
    (
        "r = {}\nr.for = a => a + 1\nmax = a => a\nmax(r.for(r.for(3)))",
        "5",
    ),
    (
        "r = {}\nr.for = 1\nr.for = 2\nmax = a => a\nmax(r.for@0)",
        "1",
    ),
    (
        "xs = [1, 2]\ndef sum(a): return a + 1\ndef any(a): return a > 1\n[sum(x) for x in xs if any(x)]",
        "[3]",
    ),
    (
        "xs = [1, 2]\ndef sum(a): return a + 1\n[sum(x) for x of xs]",
        "[2,3]",
    ),
    (
        "xs = [1, 2]\ndef sum(a): return a + 1\ndef all(a): return a > 1\nany x in xs if all(x): sum(x) > 2",
        "true",
    ),
    (
        "xs = [1, 2]\nx = 1\ndef sum(a): return a\nsum(x) if any x in xs: x > 1 else 0",
        "1",
    ),
    (
        "xs = [1, 2]\nmax = a => a\nmax([x for x in xs if x > 1])",
        "[2]",
    ),
    (
        "xs = [1, 2]\ndef sum(a, b): return [a, b]\nsum([x for x in xs], 5)",
        "[[1,2],5]",
    ),
    ("xs = [1, 2]\n\"-\".join([x for x in xs if x > 1])", "\"2\""),
    ("xs = [1, 2]\n[x for x in xs].join(\"-\")", "\"1-2\""),
    ("join = \"-\"\njoin.join([1, 2])", "\"1-2\""),
    ("xs = [1, 2]\nmax = a => a\nmax(any x in xs: x > 1)", "true"),
    (
        "xs = [1, 2]\nmax = a => a\nmax(all x in xs if x > 1: x > 0)",
        "true",
    ),
    (
        "xs = [1, 2]\nmax = a => a\nmax(those x in xs: x > 1)",
        "[2]",
    ),
    ("xs = [1, 2]\nmax = a => a\nmax(sum of xs)", "3"),
    ("xs = [1, 2]\nsum = 4\n[sum of xs, max of xs]", "[3,2]"),
    ("xs = [1, 2]\nsum = sum of xs\nxs.push(3)\nsum", "6"),
    ("max = a => a\nmax(1) # for x in xs", "1"),
    ("max = a => a\nmax(1 /* for x in xs if x */)", "1"),
    ("max = a => a\nmax(\"x for x in xs\")", "\"x for x in xs\""),
    (
        "x = 3\nmax = a => a\nmax(`x for ${x} in xs`)",
        "\"x for 3 in xs\"",
    ),
    ("xs = [1, 2]\nf = a => a\nf(sum = 1)", "1"),
    (
        "x = 1\nxs = [1, 2]\nmax = a => a\nmax(x not in xs)",
        "false",
    ),
    ("x = 1\nmax = a => a\nmax(x if x > 1 else 5)", "5"),
    (
        "xs = [1, 2]\nmax = a => a\nmax(() => { b = 1 for x in xs: b = x })()\nxs",
        "[1,2]",
    ),
    (
        "xs = [1, 2]\nmax = a => a\nmax((k) => { for x in xs: k = x\n return k })(3)",
        "3",
    ),
    (
        "xs = [1, 2]\nmax = a => a\nx = 7\n[max(x) + 1\n    for x in xs\n    if max(x) > 1]",
        "[3]",
    ),
    (
        "x = 3\nmax = a => a\nmax(\"for x in xs\" if x else \"of xs\")",
        "\"for x in xs\"",
    ),
    (
        "xs = [1, 2]\nmin = xs.min()\nmax = xs.max()\nxs.push(0)\n[min, max]",
        "[0,2]",
    ),
    (
        "class Room\nr = Room(temp=3)\nif any Room.temp > 2: y = 1\ny",
        "1",
    ),
    (
        "class Room\nr = Room(temp=3)\nmax = a => a\nmax(any q in Room if q.temp: q.temp > 2)",
        "true",
    ),
    ("xs = [1, 2]\nz = 1 if xs.length > 1: z = 2", "2"),
];

const PARTS: [&str; 66] = [
    "a",
    "a.b.c",
    "x[0]",
    "x[1:3]",
    "x[:2]",
    "x.y(1, a)",
    "f(a)(b)",
    "f(b=1)",
    "Room(1)",
    "a if b else c",
    "a ? b : c",
    "a[b]",
    "any p in ps: p > 1",
    "any p in ps if p.q: p > 1",
    "all p in ps: p.a",
    "none p in ps: p.a",
    "at least 2 p in ps: p.a",
    "those p in ps: p.a",
    "those p in ps, q in p: q.a",
    "the p in ps: p.a",
    "count p in ps: p.a",
    "any Room.hot",
    "sum of xs",
    "sum(p for p in ps)",
    "any(p.a for p in ps if p.b)",
    "\"-\".join(p for p in ps)",
    "max(p for q in ps if q for p in q if p > 1 if p < 9)",
    "`t${a}`",
    "f\"t{a}\"",
    "\"text for x in xs\"",
    "{a: 1, b: x}",
    "[1, x]",
    "[]",
    "not a",
    "!a",
    "-a",
    "-1",
    "a and b",
    "a or b",
    "a ?? b",
    "a and b or c",
    "a in xs",
    "a not in xs",
    "a + b * c",
    "a - b - c",
    "a ** b",
    "a % b == 0",
    "a > 1 and < 5",
    "typeof a",
    "$Room.temp",
    "$Room",
    "this.a",
    "self.a",
    "null",
    "undefined",
    "true",
    "/a+/g",
    "1..=5",
    "1..<5",
    "x.for",
    "x.if",
    "xs.max(.a)",
    "limit.value",
    "limit@previous",
    "a is b",
    "2.5",
];

type Outcome = Result<Value, (ErrorKind, String)>;

#[derive(Deserialize)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn integral(value: Value) -> Value {
    match value {
        Value::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => json!(float as i64),
            _ => Value::Number(number),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(integral).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, integral(value)))
                .collect(),
        ),
        other => other,
    }
}

fn read(text: &str) -> Value {
    integral(serde_json::from_str(text).unwrap_or_else(|error| panic!("{text}: {error}")))
}

fn shown(line: &str) -> Option<Value> {
    serde_json::from_str(line).ok().map(integral)
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Outcome {
    match runtime.run(source) {
        Ok(value) => Ok(read(&runtime.serialize_json(&value).unwrap())),
        Err(error) => Err((error.kind(), error.message())),
    }
}

fn evaluate(source: &str) -> Value {
    outcome_in(&mut Runtime::new(), source).unwrap_or_else(|error| panic!("{source}\n{error:?}"))
}

fn assert_values(rows: &[(&str, Value)]) {
    for (source, expected) in rows {
        assert_eq!(evaluate(source), *expected, "{source}");
    }
}

fn assert_error(source: &str, kind: ErrorKind, message: &str, position: Position) {
    let error = Runtime::new().run(source).expect_err(source);
    assert_eq!(error.kind(), kind, "{source}");
    assert_eq!(error.message(), message, "{source}");
    assert_eq!(error.position(), Some(position), "{source}");
}

fn follow(start: &str, result: &str, writes: &[(&str, Value)]) {
    let mut runtime = Runtime::new();
    runtime.run(start).expect(start);
    for (write, expected) in writes {
        runtime.run(write).expect(write);
        let followed = outcome_in(&mut runtime, result);
        assert_eq!(followed.as_ref(), Ok(expected), "{start}\n{write}");
    }
}

fn steps(source: &str) -> u64 {
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(u64::MAX));
    runtime.run(source).expect(source);
    runtime.step_usage().unwrap().spent()
}

fn documents() -> [Vec<common::Case>; 4] {
    [
        common::cases(include_str!("../nucleoid.spec.md")),
        common::cases(include_str!("reference.md")),
        common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
    ]
}

fn section(document: &str, heading: &str) -> String {
    let document = document.replace("\r\n", "\n");
    let (_, section) = document
        .split_once(&format!("\n{heading}\n"))
        .unwrap_or_else(|| panic!("{heading}"));
    let level = heading.split(' ').next().unwrap();
    let end = section
        .find(&format!("\n{level} "))
        .unwrap_or(section.len());
    section[..end].to_string()
}

fn contract() -> String {
    let section = section(
        include_str!("../nucleoid.spec.md"),
        "## Generator arguments",
    );
    section.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct Draws(u64);

impl Draws {
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.draw() % u64::try_from(limit).unwrap()).unwrap()
    }

    fn pick<T: Copy>(&mut self, choices: &[T]) -> T {
        choices[self.below(choices.len())]
    }

    fn number(&mut self) -> String {
        self.pick(&["-3", "-1", "0", "1", "2", "3", "5", "8"])
            .to_string()
    }

    fn scalar(&mut self) -> String {
        let odd = ["null", "\"a\"", "\"5\"", "\"\"", "true", "false", "0.5"];
        if self.below(3) == 0 {
            self.pick(&odd).to_string()
        } else {
            self.number()
        }
    }

    fn list(&mut self, item: fn(&mut Self) -> String) -> String {
        let items: Vec<String> = (0..self.below(5)).map(|_| item(self)).collect();
        format!("[{}]", items.join(", "))
    }

    fn rows(&mut self) -> String {
        self.list(|draws| {
            if draws.below(6) == 0 {
                "null".to_string()
            } else {
                draws.list(Self::number)
            }
        })
    }

    fn item(&mut self) -> String {
        let tags = if self.below(6) == 0 {
            "null".to_string()
        } else {
            self.list(Self::number)
        };
        let (a, b) = (self.scalar(), self.scalar());
        format!(
            "Item(a={a}, b={b}, tags={tags}, team={})",
            self.pick(&["red", "blue"])
        )
    }

    fn world(&mut self) -> String {
        let mut lines = vec![
            "class Item".to_string(),
            "class Team(this.name, this.k)".to_string(),
            format!("red = Team(\"red\", {})", self.number()),
            format!("blue = Team(\"blue\", {})", self.number()),
        ];
        lines.extend((0..3).map(|index| format!("i{index} = {}", self.item())));
        lines.extend([
            format!("xs = {}", self.list(Self::number)),
            format!("ys = {}", self.list(Self::scalar)),
            format!("grid = {}", self.rows()),
            format!("lim = {}", self.number()),
            "nothing = null\nmark = \"-\"\nr = 0\nred.v = 0\nblue.v = 0".to_string(),
        ]);
        lines.join("\n")
    }

    fn write(&mut self) -> String {
        let item = format!("i{}", self.below(3));
        match self.below(14) {
            0 => format!("xs.push({})", self.number()),
            1 => "xs.pop()".to_string(),
            2 => format!("ys = {}", self.list(Self::scalar)),
            3 => format!("grid.push({})", self.list(Self::number)),
            4 => format!("grid = {}", self.rows()),
            5 | 6 => format!("{item}.a = {}", self.scalar()),
            7 => format!("{item}.b = {}", self.scalar()),
            8 => format!("{item}.tags.push({})", self.number()),
            9 => format!("{item}.team = {}", self.pick(&["red", "blue"])),
            10 => self.item(),
            11 => format!("lim = {}", self.number()),
            12 => format!("red.k = {}", self.number()),
            _ => format!("nothing = {}", self.list(Self::number)),
        }
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Item,
    Number,
    List,
}

struct Query {
    call: &'static str,
    element: String,
    clauses: Vec<(String, Vec<String>)>,
}

impl Query {
    fn new(draws: &mut Draws) -> Self {
        let call = draws.pick(&WORDS);
        let (source, kind) = match draws.below(9) {
            0..=2 => ("Item", Kind::Item),
            3 => ("Item.filter(q => q.a > 1)", Kind::Item),
            4 => ("xs", Kind::Number),
            5 => ("1..=4", Kind::Number),
            6 => ("ys", Kind::Number),
            7 => ("grid", Kind::List),
            _ if call == "join" => ("xs.slice(1)", Kind::Number),
            _ => ("nothing", Kind::Number),
        };
        let mut names = vec![("<x>", kind)];
        let mut clauses = vec![(source.to_string(), conditions(draws, &names))];
        if draws.below(5) < 2 {
            let (source, kind) = match (kind, draws.below(4)) {
                (Kind::Item, 0..=2) => ("<x>.tags", Kind::Number),
                (Kind::List, 0..=2) => ("<x>", Kind::Number),
                (Kind::Number, 0) => ("[<x>, 2]", Kind::Number),
                (_, 1) => ("Item", Kind::Item),
                _ => ("xs", Kind::Number),
            };
            names.push(("<y>", kind));
            clauses.push((source.to_string(), conditions(draws, &names)));
        }
        Query {
            call,
            element: expression(draws, &names, 2),
            clauses,
        }
    }

    fn generator(&self, k: &str) -> String {
        let mut text = self.element.clone();
        for ((source, conditions), name) in self.clauses.iter().zip(["<x>", "<y>"]) {
            text.push_str(&format!(" for {name} in {source}"));
            for condition in conditions {
                text.push_str(&format!(" if {condition}"));
            }
        }
        let callee = if self.call == "join" {
            "mark.join"
        } else {
            self.call
        };
        filled(&format!("{callee}({text})"), "x", "y", k)
    }

    fn accepted(&self, k: &str) -> String {
        let element = &self.element;
        let text = match (self.call, self.clauses.as_slice()) {
            ("any" | "all", [(source, conditions)]) => {
                format!(
                    "({} <x> in {source}{}: ({element}))",
                    self.call,
                    guard(conditions)
                )
            }
            ("any", [(first, before), (second, after)]) => format!(
                "(any <x> in {first}{}: (any <y> in {second}{}: ({element})))",
                guard(before),
                guard(after)
            ),
            ("all", [(first, before), (second, after)]) => format!(
                "(nothing if ({first}) == null else not (any <x> in {first}{}: (any <y> in {second}{}: not ({element}))))",
                guard(before),
                guard(after)
            ),
            (_, [(source, conditions)]) => self.reduced(&format!(
                "[{element} for <x> in {source}{}]",
                guard(conditions)
            )),
            (_, [(first, before), (second, after)]) => {
                let pairs = format!(
                    "(those <x> in ({first}).filter(<x> => {}), <y> in {second}: ({}))",
                    all_of(before),
                    all_of(after)
                );
                let element = filled(element, "p.x", "p.y", "<k>");
                self.reduced(&format!("[{element} for p in {pairs}]"))
            }
            _ => unreachable!("a query has one or two clauses"),
        };
        filled(&text, "x", "y", k)
    }

    fn reduced(&self, list: &str) -> String {
        if self.call == "join" {
            format!("mark.join({list})")
        } else {
            format!("{list}.{}()", self.call)
        }
    }

    fn placed(&self, place: usize) -> [String; 2] {
        let top = [
            "r = @",
            "r = [@, 1]",
            "red.v = @",
            "r = @ if lim > 0 else 7",
        ];
        match place {
            0..=3 => {
                let rule = top[place];
                [self.generator("lim"), self.accepted("lim")].map(|call| rule.replace('@', &call))
            }
            4 => [
                format!("def f(k): return {}\nr = f(lim)", self.generator("k")),
                format!("def f(): return {}\nr = f()", self.accepted("lim")),
            ],
            5 => [
                format!(
                    "class Owner(this.k):\n    def v(): return {}\nowner = Owner(3)\nr = owner.v()",
                    self.generator("this.k")
                ),
                format!(
                    "class Owner(this.k)\nowner = Owner(3)\ndef v(): return {}\nr = v()",
                    self.accepted("owner.k")
                ),
            ],
            6..=8 => {
                let (target, k) =
                    [("$Team.v", "$Team.k"), ("$Team.v", ".k"), ("red.v", ".k")][place - 6];
                [self.generator(k), self.accepted(k)].map(|call| format!("{target} = {call}"))
            }
            _ => unreachable!("there are nine places"),
        }
    }
}

fn takes_a_generator(source: &str) -> bool {
    let tokens: Vec<Token> = tokenize(source)
        .unwrap()
        .into_iter()
        .map(|spanned| spanned.token)
        .collect();
    let mut brackets = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        match token {
            Token::LeftParen => brackets.push(
                matches!(tokens[..index].last(), Some(Token::Identifier(name)) if WORDS.contains(&name.as_str())),
            ),
            Token::LeftBracket | Token::LeftBrace => brackets.push(false),
            Token::RightParen | Token::RightBracket | Token::RightBrace => {
                brackets.pop();
            }
            Token::Keyword(Keyword::For) if brackets.last() == Some(&true) => return true,
            _ => {}
        }
    }
    false
}

fn filled(text: &str, x: &str, y: &str, k: &str) -> String {
    text.replace("<x>", x).replace("<y>", y).replace("<k>", k)
}

fn guard(conditions: &[String]) -> String {
    if conditions.is_empty() {
        String::new()
    } else {
        format!(" if {}", all_of(conditions))
    }
}

fn all_of(conditions: &[String]) -> String {
    match conditions {
        [] => "true".to_string(),
        conditions => conditions
            .iter()
            .map(|condition| format!("({condition})"))
            .collect::<Vec<_>>()
            .join(" and "),
    }
}

fn atom(draws: &mut Draws, names: &[(&str, Kind)]) -> String {
    if draws.below(5) == 0 {
        return draws.pick(&["<k>", "lim", "2", "-1"]).to_string();
    }
    let (name, kind) = draws.pick(names);
    let property = match kind {
        Kind::Item => draws.pick(&[".a", ".a", ".b", ".none", ".team.k", ".tags.length"]),
        Kind::List => draws.pick(&[".length", "[0]", ".sum()"]),
        Kind::Number => "",
    };
    format!("{name}{property}")
}

fn expression(draws: &mut Draws, names: &[(&str, Kind)], depth: usize) -> String {
    if depth == 0 || draws.below(3) == 0 {
        return atom(draws, names);
    }
    let left = expression(draws, names, depth - 1);
    let right = expression(draws, names, depth - 1);
    match draws.below(6) {
        0 => format!("({left} if {right} else 3)"),
        1 => format!("(not {left})"),
        2 => format!("({left} ?? {right})"),
        3 => format!("({left} {} {right})", draws.pick(&["and", "or"])),
        4 => format!("({left} {} {right})", draws.pick(&[">", "<=", "==", "!="])),
        _ => format!("({left} {} {right})", draws.pick(&["+", "-", "*"])),
    }
}

fn conditions(draws: &mut Draws, names: &[(&str, Kind)]) -> Vec<String> {
    (0..draws.pick(&[0, 0, 1, 1, 2]))
        .map(|_| match draws.below(3) {
            0 => atom(draws, names),
            1 => expression(draws, names, 1),
            _ => format!(
                "{} > {}",
                atom(draws, names),
                draws.pick(&["lim", "<k>", "0"])
            ),
        })
        .collect()
}

struct Level {
    rows: Vec<Option<Vec<usize>>>,
    refused: Vec<usize>,
}

impl Level {
    fn new(draws: &mut Draws, first: bool) -> Self {
        let rows = (0..3)
            .map(|_| {
                let filled = first || draws.below(5) > 0;
                let items = (0..draws.below(4)).map(|_| draws.below(3)).collect();
                filled.then_some(items)
            })
            .collect();
        let refused = (0..draws.below(3)).map(|_| draws.below(3)).collect();
        Level { rows, refused }
    }

    fn table(&self) -> String {
        let rows: Vec<String> = self
            .rows
            .iter()
            .map(|row| match row {
                Some(items) => format!("{items:?}"),
                None => "null".to_string(),
            })
            .collect();
        format!("[{}]", rows.join(", "))
    }
}

struct Walk<'a> {
    levels: &'a [Level],
    decisive: Option<bool>,
    log: Vec<Value>,
    elements: Vec<usize>,
    decided: bool,
}

impl Walk<'_> {
    fn visit(&mut self, names: &mut Vec<usize>) {
        let depth = names.len();
        let Some(level) = self.levels.get(depth) else {
            self.log.push(json!(["element", names]));
            let element = names.iter().sum::<usize>();
            self.elements.push(element);
            self.decided = self.decisive == Some(element % 2 == 1);
            return;
        };
        self.log.push(json!([format!("source {depth}"), names]));
        let row = level.rows[names.last().copied().unwrap_or(0)].clone();
        for item in row.into_iter().flatten() {
            names.push(item);
            let total = names.iter().sum::<usize>();
            let kept = (0..).zip(&level.refused).all(|(index, refused)| {
                self.log
                    .push(json!([format!("condition {depth} {index}"), names]));
                total % 3 != *refused
            });
            if kept {
                self.visit(names);
            }
            names.pop();
            if self.decided {
                return;
            }
        }
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-generator-arguments-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn run(&self, options: &[&str], input: &str) -> (String, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .current_dir(&self.0)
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
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{options:?} {output:?}");
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (text(output.stdout), text(output.stderr))
    }

    fn session(&self, input: &str) -> (Vec<Value>, String) {
        let (values, errors) = self.run(&["--plain", "--json"], input);
        let (_, values) = values.split_once(BANNER_END).unwrap();
        (values.lines().filter_map(shown).collect(), errors)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("{} stays: {error}", self.0.display());
        }
    }
}

#[test]
fn random_calls_follow_the_accepted_spellings_through_every_write() {
    let mut draws = Draws(294);
    let mut results = BTreeSet::new();
    for _ in 0..500 {
        let world = draws.world();
        let query = Query::new(&mut draws);
        let rules = query.placed(draws.below(PLACES));
        let mut worlds = [Runtime::new(), Runtime::new()];
        let mut history = format!("{world}\n{}\n{}", rules[0], rules[1]);
        for runtime in &mut worlds {
            runtime.run(&world).expect(&world);
        }
        let stated: Vec<bool> = worlds
            .iter_mut()
            .zip(&rules)
            .map(|(runtime, rule)| runtime.run(rule).is_ok())
            .collect();
        assert_eq!(stated[0], stated[1], "{history}");
        for _ in 0..6 {
            let write = draws.write();
            history = format!("{history}\n{write}");
            let [generator, accepted] = worlds.each_mut().map(|runtime| {
                let written = runtime.run(&write).is_ok();
                (written, outcome_in(runtime, "[r, red.v, blue.v]").unwrap())
            });
            assert_eq!(generator, accepted, "{history}");
            results.insert(generator.1.to_string());
        }
    }
    assert!(results.len() > 100, "{} different results", results.len());
}

#[test]
fn clauses_are_nested_loops_that_ask_every_source_condition_and_element_in_order() {
    let mut draws = Draws(92);
    let mut stopped = 0;
    for _ in 0..300 {
        let levels: Vec<Level> = (0..=draws.below(3))
            .map(|depth| Level::new(&mut draws, depth == 0))
            .collect();
        let binders = ["a", "b", "c"];
        let mut clauses = String::new();
        for (depth, level) in levels.iter().enumerate() {
            let earlier = binders[..depth].join(", ");
            let last = depth.checked_sub(1).map_or("0", |index| binders[index]);
            clauses.push_str(&format!(
                " for {} in seen(\"source {depth}\", [{earlier}], table{depth}[{last}])",
                binders[depth]
            ));
            let bound = &binders[..=depth];
            for (index, refused) in level.refused.iter().enumerate() {
                clauses.push_str(&format!(
                    " if seen(\"condition {depth} {index}\", [{}], ({}) % 3 != {refused})",
                    bound.join(", "),
                    bound.join(" + ")
                ));
            }
        }
        let tables: Vec<String> = levels
            .iter()
            .enumerate()
            .map(|(depth, level)| format!("table{depth} = {}\n", level.table()))
            .collect();
        let bound = &binders[..levels.len()];
        let (names, element) = (bound.join(", "), bound.join(" + "));
        for call in ["any", "all", "sum", "\"-\".join"] {
            let decisive = match call {
                "any" => Some(true),
                "all" => Some(false),
                _ => None,
            };
            let value = if decisive.is_some() {
                format!("({element}) % 2 == 1")
            } else {
                element.clone()
            };
            let mut walk = Walk {
                levels: &levels,
                decisive,
                log: Vec::new(),
                elements: Vec::new(),
                decided: false,
            };
            walk.visit(&mut Vec::new());
            stopped += usize::from(walk.decided);
            let expected = match call {
                "any" => json!(walk.decided),
                "all" => json!(!walk.decided),
                "sum" => json!(walk.elements.iter().sum::<usize>()),
                _ => {
                    let texts: Vec<String> = walk.elements.iter().map(usize::to_string).collect();
                    json!(texts.join("-"))
                }
            };
            let source = format!(
                "log = []\ndef seen(mark, names, value):\n    log.push([mark, names])\n    return value\n{}[{call}(seen(\"element\", [{names}], {value}){clauses}), log]",
                tables.concat()
            );
            assert_eq!(evaluate(&source), json!([expected, walk.log]), "{source}");
        }
    }
    assert!(stopped > 100, "{stopped} calls stopped");
}

#[test]
fn a_source_is_a_list_or_a_class_and_a_null_one_gives_nothing() {
    let rooms = "class Room(this.temp)\nRoom(3)\nRoom(1)\nRoom(2)\n";
    let population = format!(
        "{rooms}[\", \".join(r.temp for r in Room), sum(1 for r in Room), max(r.temp for r in Room if r.temp < 3)]"
    );
    assert_values(&[
        (&population, json!(["3, 1, 2", 3, 2])),
        (
            "[any(x for x in []), all(x for x in []), sum(x for x in []), \", \".join(x for x in [])]",
            json!([false, true, 0, ""]),
        ),
        (
            "[min(x for x in []).toString(), max(x for x in [1] if x > 1).toString()]",
            json!(["Infinity", "-Infinity"]),
        ),
        (
            "o = {}\n[typeof any(x for x in null), typeof all(x for x in o.none), typeof sum(x for x in null), typeof \", \".join(x for x in null)]",
            json!(["undefined", "undefined", "undefined", "undefined"]),
        ),
        (
            "o = {}\n[sum(y for x in [1, 2] for y in null), all(y for x in [1] for y in o.none), \"-\".join(y for x in [[4], null, [5, 6]] for y in x)]",
            json!([0, true, "4-5-6"]),
        ),
        (
            "xs = [1, null, 2]\ntotal = sum(x for x in xs)\ncount = sum(1 for x in xs)\n[total, count, sum(x for x in xs), any(x == null for x in xs)]",
            json!([null, 3, 3, true]),
        ),
        (
            "[sum(x for x in [\"5\", true, 2]), sum(x for x in [\"a\"]).toString(), max(x for x in [\"7\", 5])]",
            json!([8, "NaN", 7]),
        ),
        (
            "x = \"kept\"\ntotal = sum(x for x in [3, 1])\n[total, x, sum(x for x in [1, 2] for x in [x, x * 10]), x]",
            json!([4, "kept", 33, "kept"]),
        ),
    ]);
    for (call, source) in [
        ("sum(x for x in 5)", "5"),
        ("any(x for x in \"abc\")", "\"abc\""),
        ("\"-\".join(x for x in o)", "o"),
        ("max(y for x in [1, 2] for y in x)", "x"),
        ("all(x for x in f)", "f"),
    ] {
        assert_error(
            &format!("o = {{a: 1}}\nf = a => a\n{call}"),
            ErrorKind::Type,
            &format!("{source} is not a collection"),
            Position::new(3, 1),
        );
    }
}

#[test]
fn a_function_or_a_class_of_the_program_gets_the_list_of_the_elements() {
    for name in NAMES {
        for program in [
            "def W(values): return [\"own\", values]\nW(x for x in [3, 1])",
            "W = values => [\"own\", values]\nW(x for x in [3, 1])",
            "class W(this.values)\n[\"own\", W(x for x in [3, 1]).values]",
            "def f(W): return W(x for x in [3, 1])\nf(values => [\"own\", values])",
            "def f():\n    W = values => [\"own\", values]\n    return W(x for x in [3, 1])\nf()",
            "def f():\n    def W(values): return [\"own\", values]\n    return W(x for x in [3, 1])\nf()",
            "xs = [3, 1]\nr = W(x for x in xs)\ndef W(values): return [\"own\", values]\nr",
        ] {
            let source = program.replace('W', name);
            assert_eq!(evaluate(&source), json!(["own", [3, 1]]), "{source}");
        }
        let whole = format!(
            "seen = []\ndef see(x):\n    seen.push(x)\n    return x > 1\ndef {name}(values): return typeof values\n[{name}(see(x) for x in [1, 2, 3]), seen, {name}(x for x in null)]"
        );
        assert_eq!(
            evaluate(&whole),
            json!(["List", [1, 2, 3], "undefined"]),
            "{whole}"
        );
    }
    assert_values(&[
        (
            "class Text(this.mark):\n    def join(items): return [this.mark, items]\nt = Text(\"#\")\n[t.join(x for x in [3, 1]), t.join(x for x in null)]",
            json!([["#", [3, 1]], ["#", null]]),
        ),
        (
            "t = {join: items => items.length}\nmark = \"-\"\ndef end(): return \"+\"\n[t.join(x for x in [3, 1]), mark.join(x for x in [3, 1]), end().join(x for x in [3, 1])]",
            json!([2, "3-1", "3+1"]),
        ),
    ]);
}

#[test]
fn a_value_that_cannot_be_called_leaves_the_call_its_meaning() {
    let meanings = [json!(true), json!(true), json!(4), json!(1), json!(3)];
    for (name, meaning) in NAMES.into_iter().zip(meanings) {
        let call = format!("{name}(x for x in [3, 1])");
        for value in ["5", "null", "\"text\"", "[1]", "{a: 1}"] {
            for program in [
                format!("{name} = {value}\n{call}"),
                format!("def f({name}): return {call}\nf({value})"),
                format!("def f():\n    {name} = {value}\n    return {call}\nf()"),
            ] {
                assert_eq!(evaluate(&program), meaning, "{program}");
            }
        }
        let listed = format!("enum {name}: A, B\n[{call}, {name}.A]");
        assert_eq!(evaluate(&listed), json!([meaning, "A"]), "{listed}");
    }
}

#[test]
fn a_declaration_hears_of_the_functions_that_take_or_leave_its_name() {
    let own = |marked: &str, values: Value| json!([marked, values]);
    let state = "xs = [3, 1]\ns = sum(x for x in xs)";
    follow(
        state,
        "s",
        &[
            ("other = 1", json!(4)),
            (
                "def sum(values): return [\"one\", values]",
                own("one", json!([3, 1])),
            ),
            (
                "def sum(values): return [\"two\", values]",
                own("two", json!([3, 1])),
            ),
            ("xs.push(5)", own("two", json!([3, 1, 5]))),
        ],
    );
    follow(
        &format!("sum = values => [\"one\", values]\n{state}"),
        "s",
        &[
            ("other = 1", own("one", json!([3, 1]))),
            (
                "sum = values => [\"two\", values]",
                own("two", json!([3, 1])),
            ),
            ("sum = 5", json!(4)),
            ("sum = values => values.length\nxs.push(5)", json!(3)),
            ("delete sum", json!(9)),
        ],
    );
    follow(
        state,
        "s",
        &[
            ("sum = values => values.length", json!(4)),
            ("xs.push(5)", json!(3)),
        ],
    );
    follow(
        "xs = [3, 1]\ns = max(x for x in xs)",
        "[s, s.values]",
        &[
            ("class max(this.values)", json!([3, null])),
            (
                "xs.push(5)\ns = s.values\nmax = 1",
                json!([[3, 1, 5], null]),
            ),
        ],
    );
}

#[test]
fn a_declaration_may_use_the_name_that_it_calls() {
    follow(
        "xs = [3, 1]\nany = any(x > 4 for x in xs)\nall = all(x > 0 for x in xs)\nsum = sum(x for x in xs)\nmin = min(x for x in xs)\nmax = max(x for x in xs)\nlow = min(x for x in xs)\nmark = \"-\"\njoin = mark.join(x for x in xs)",
        "[any, all, sum, min, max, low, join]",
        &[
            ("other = 1", json!([false, true, 4, 1, 3, 1, "3-1"])),
            ("xs.push(5)", json!([true, true, 9, 1, 5, 1, "3-1-5"])),
            (
                "xs.push(-2)",
                json!([true, false, 7, -2, 5, -2, "3-1-5--2"]),
            ),
        ],
    );
    follow(
        "xs = [4, 7]\nlow = min(x for x in xs)\nmin = low - 1",
        "[low, min]",
        &[("xs.push(2)", json!([2, 1])), ("xs = [9]", json!([9, 8]))],
    );
}

#[test]
fn every_part_is_read_where_the_call_stands() {
    let xs = "xs = [3, 1]\n";
    for (program, expected) in [
        (
            "rate = 100\ndef cost(rate):\n    base = 10\n    return [sum(x * rate + base for x in xs), max(x for x in xs if x < rate), sum(y for x in xs for y in [rate])]\ncost(2)",
            json!([28, 1, 4]),
        ),
        (
            "def pairs(rows): return \"-\".join(y for row in rows for y in row)\npairs([[1, 2], [3]])",
            json!("1-2-3"),
        ),
        (
            "class Shop(this.rate, this.open):\n    def fee(items): return sum(item * this.rate + self.rate * .rate for item in items if .open)\n[Shop(2, true).fee(xs), Shop(2, false).fee(xs)]",
            json!([16, 0]),
        ),
        (
            "f = k => any(x * k > 5 for x in xs)\n[f(1), f(2)]",
            json!([false, true]),
        ),
        ("sum(sum(x * y for y in xs) for x in xs)", json!(16)),
        ("any x in xs: sum(x * y for y in xs) == 12", json!(true)),
        ("sum(any y in xs: y > x for x in xs)", json!(1)),
        ("[sum(x * y for x in xs) for y in xs]", json!([12, 4])),
        ("xs.map(y => sum(x * y for x in xs))", json!([12, 4])),
        ("sum(xs.map(y => y * 2).sum() * x for x in xs)", json!(32)),
        (
            "k = 2\nx = 100\n[sum(xs.map(y => y * k).sum() for x in xs), sum(xs.map(y => x * y).sum() for x in xs), sum((lambda y: x * y)(2) for x in xs), sum([x * y for y in xs if x > 3].sum() for x in xs)]",
            json!([16, 800, 400, 800]),
        ),
        (
            "sum([y * 2 for y in row].sum() for row in [[1, 2], [3]])",
            json!(12),
        ),
        ("sum(xs for xs in xs)", json!(4)),
        (
            "k = 10\n[sum(x for x in xs if k > 5 for k in [1]), \"-\".join(k for x in xs for k in [k, 1]), k]",
            json!([4, "10-1-10-1", 10]),
        ),
        (
            "class Room(this.state)\nenum State: OPEN, SHUT\nRoom(State.OPEN)\nRoom(State.SHUT)\n[any(room.state is SHUT for room in Room), sum(1 for room in Room if room.state is OPEN)]",
            json!([true, 1]),
        ),
    ] {
        let source = format!("{xs}{program}");
        assert_eq!(evaluate(&source), expected, "{source}");
    }
    for call in [
        "sum(xs.map(y => x * y).sum() for x in xs)",
        "sum([x * y for y in xs].sum() for x in xs)",
        "sum((lambda y: x * y)(2) for x in xs)",
        "sum(x for x in xs) + x",
    ] {
        assert_error(
            &format!("{xs}{call}"),
            ErrorKind::Reference,
            "x is not defined",
            Position::new(2, 1),
        );
    }
    for (program, name, line) in [
        (
            "def cost(k): return sum(xs.map(y => y * k).sum() for x in xs)\ncost(2)",
            "k",
            3,
        ),
        (
            "class Shop(this.k):\n    def cost(): return sum([y * this.k for y in xs].sum() for x in xs)\nShop(2).cost()",
            "this",
            4,
        ),
    ] {
        assert_error(
            &format!("{xs}{program}"),
            ErrorKind::Reference,
            &format!("{name} is not defined"),
            Position::new(line, 1),
        );
    }
}

#[test]
fn a_class_level_rule_gives_every_instance_a_result_of_its_own() {
    follow(
        "class Team(this.k)\nclass Item(this.team, this.n)\n$Team.total = sum(item.n * $Team.k for item in Item if item.team == $Team)\n$Team.most = max(.k * item.n for item in Item if item.team == this)\n$Team.busy = any(item.n > .k for item in Item if item.team == $Team)\nred = Team(2)\nblue = Team(3)\nItem(red, 5)",
        "[[red.total, red.most, red.busy], [blue.total, blue.busy]]",
        &[
            ("other = 1", json!([[10, 10, true], [0, false]])),
            (
                "Item(blue, 1)\nItem(red, 7)",
                json!([[24, 14, true], [3, false]]),
            ),
            ("red.k = 10", json!([[120, 70, false], [3, false]])),
            ("Item[2].team = blue", json!([[50, 50, false], [24, true]])),
        ],
    );
    assert_values(&[
        (
            "class Order(this.rate, this.lines)\n$Order.fee = sum(line * .rate for line in .lines if line > .rate)\no = Order(2, [1, 3, 4])\nfirst := o.fee\no.rate = 3\n[first, o.fee]",
            json!([14, 12]),
        ),
        (
            "class Room(this.hot)\nhall = Room(true)\nhall.any = any(.hot for x in [1])\nhall.any",
            json!(true),
        ),
        (
            "class Team(this.k)\nxs = [3, 1]\n$Team.total = sum(xs.map(y => y * this.k).sum() for x in [1])\n$Team.most = max([y * $Team.k for y in xs].max() for x in [1])\nred = Team(2)\nblue = Team(3)\n[red.total, blue.total, red.most, blue.most]",
            json!([8, 12, 6, 9]),
        ),
    ]);
    for (rule, name) in [
        ("sum(rate * x for x in [])", "rate"),
        ("sum(x for x in Lines)", "Lines"),
        ("any(x for x in [1] if y > x)", "y"),
        ("max(x for x in [1] for y in z)", "z"),
        ("sum(x for x in x)", "x"),
        ("sum(y for x in [1] for y in y)", "y"),
        ("x if sum(x for x in [1]) else 0", "x"),
        ("sum([x for x in [1]])", "sum"),
    ] {
        assert_error(
            &format!("class Order(this.rate)\n$Order.fee = {rule}"),
            ErrorKind::Reference,
            &format!("{name} is not defined"),
            Position::new(2, 1),
        );
    }
}

#[test]
fn results_follow_the_facts_that_the_call_read() {
    follow(
        "class Task(this.days, this.done)\nleft = sum(task.days for task in Task if not task.done)\nplan = \", \".join(task.days for task in Task)",
        "[left, plan]",
        &[
            ("other = 1", json!([0, ""])),
            ("Task(4, false)", json!([4, "4"])),
            ("Task(5, false)", json!([9, "4, 5"])),
            ("Task[0].done = true", json!([5, "4, 5"])),
            ("Task[1].days = 7", json!([7, "4, 7"])),
            ("Task[0].done = false", json!([11, "4, 7"])),
            ("Task.remove(Task[1])", json!([4, "4"])),
        ],
    );
    follow(
        "class Order(this.paid, this.prices)\ntotal = sum(price for order in Order if order.paid for price in order.prices)",
        "total",
        &[
            ("Order(true, [3, 1])\nOrder(false, [9])", json!(4)),
            ("Order[1].paid = true", json!(13)),
            ("Order[1].prices.push(5)", json!(18)),
            ("Order[0].prices = [7]", json!(21)),
            ("Order[1].prices = null", json!(null)),
        ],
    );
    follow(
        "one = [1]\nten = [10]\nbig = false\nk = 1\ns = sum(x * k for x in big ? ten : one if x >= k)",
        "s",
        &[
            ("one.push(2)", json!(3)),
            ("k = 2", json!(4)),
            ("big = true", json!(20)),
            ("ten.push(1)", json!(20)),
            ("one = 5", json!(20)),
        ],
    );
}

#[test]
fn a_declaration_depends_on_what_it_read_and_on_no_name_of_a_call() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Task\ndig = Task(days=4, done=true)\nroof = Task(days=7, done=false)\nrate = 2\nmark = \"-\"\ndef all(values): return values.length\nleft = sum(task.days * rate for task in Task if not task.done)\nlong = any(task.days > 3 for task in Task)\nplan = mark.join(task.days for task in Task)\ncount = all(task.done for task in Task)")
        .unwrap();
    for (name, expected) in [
        (
            "left",
            &["$Task", "dig.done", "rate", "roof.days", "roof.done"][..],
        ),
        ("long", &["$Task", "dig.days"]),
        ("plan", &["$Task", "dig.days", "mark", "roof.days"]),
        ("count", &["$Task", "all", "dig.done", "roof.done"]),
    ] {
        let node = runtime
            .graph
            .nodes()
            .find(|node| node.key.as_str() == name)
            .unwrap_or_else(|| panic!("{name}"));
        let mut read: Vec<&str> = node.dependencies.iter().map(NodeKey::as_str).collect();
        read.sort_unstable();
        assert_eq!(read, expected, "{name}");
    }
    for (program, expected) in [
        ("s = sum(x for x in xs)", &["def sum"][..]),
        ("sum = 5\ns = sum(x for x in xs)", &["def sum"]),
        (
            "def sum(values): return values\ns = sum(x for x in xs)",
            &[],
        ),
        ("def f(sum): return sum(x for x in xs)\ns = f(5)", &[]),
        (
            "def f(sum): return sum(x for x in xs)\ns = f(values => values)",
            &[],
        ),
    ] {
        let mut runtime = Runtime::new();
        runtime.run(&format!("xs = [3, 1]\n{program}")).unwrap();
        let observed: Vec<String> = runtime
            .graph
            .shape_dependencies(&NodeKey::variable("s"))
            .map(ToString::to_string)
            .collect();
        assert_eq!(observed, expected, "{program}");
    }
}

#[test]
fn statements_blocks_and_texts_take_the_call_where_they_take_an_expression() {
    assert_values(&[
        (
            "xs = [3, 1]\nk = 10\ns = sum(x * k.value for x in xs)\nt = sum(x for x in xs.value)\nk = 20\nfirst := s\nxs.push(1)\n[first, s, t]",
            json!([40, 100, 4]),
        ),
        (
            "n = 3\nk = 1\ns = sum(x * k for x in 1..=n.value)\nn = 5\nfirst := s\nk = 2\n[first, s]",
            json!([6, 12]),
        ),
        (
            "xs = [3, 1]\ns = sum(x for x in xs)\nxs.push(5)\nxs.push(1)\n[s@first, s@previous, s]",
            json!([4, 9, 10]),
        ),
        (
            "xs = [3, 1]\ns = sum(x for x in xs)\nsuppose xs = [9]: [s, max(x for x in xs)]",
            json!([9, 9]),
        ),
        (
            "xs = [3, 1]\ns = sum(x for x in xs)\nsuppose xs = [9]: s\n[s, xs]",
            json!([4, [3, 1]]),
        ),
        (
            "xs = [3, 1]\nhits = 0\nwhen sum(x for x in xs) > 5: hits += 1\nxs.push(4)\nxs.push(4)\nxs = [1]\nxs.push(9)\nhits",
            json!(2),
        ),
        (
            "xs = [1]\nrepeat:\n    xs.push(xs.length + 1)\nuntil any(x > 3 for x in xs)\nxs",
            json!([1, 2, 3, 4]),
        ),
        (
            "xs = [1]\nwhile sum(x for x in xs) < 10: xs.push(3)\nxs",
            json!([1, 3, 3, 3]),
        ),
        (
            "xs = [1]\nrepeat 3 as i: xs.push(sum(x + i for x in xs))\nxs",
            json!([1, 1, 4, 12]),
        ),
        (
            "xs = [3, 1]\nif sum(x for x in xs) > 5: size = \"big\"\nelse: size = \"small\"\nfirst := size\nxs.push(4)\n[first, size]",
            json!(["small", "big"]),
        ),
        (
            "xs = [3, 1]\nword = \"yes\" if all(x > 0 for x in xs) else \"no\"\nfirst := word\nxs.push(-1)\n[first, word]",
            json!(["yes", "no"]),
        ),
        (
            "xs = [3, 1]\n[`${sum(x for x in xs)}!`, f\"{'-'.join(x for x in xs)}!\", f\"{max(x for x in xs) + 1}!\"]",
            json!(["4!", "3-1!", "4!"]),
        ),
        (
            "xs = [3, 1]\n[-sum(x for x in xs), sum(x for x in xs) ** 2, not any(x > 5 for x in xs), sum(x for x in xs).toFixed(1), sum(x for x in xs) in [4], [max(x for x in xs)][0]]",
            json!([-4, 16, true, "4.0", true, 3]),
        ),
        (
            "class Pair(this.a, this.b)\np = Pair(a=sum(x for x in [3, 1]), b=max(x for x in [3, 1]))\no = {total: sum(x for x in [p.a, p.b])}\n[p.a, p.b, o.total]",
            json!([4, 3, 7]),
        ),
        ("x = {total: 1}\nx is sum(t for t in [3, 1])\nx", json!(4)),
        (
            "solve n in [1, 2, 3]: sum(x for x in [n, 2]) == 5\nmaximize m in 1..=9: 5 * m - sum(x * x for x in [m])\nminimize k in 1..=9: sum(Math.abs(x - k) for x in [2, 3, 9])\n[n, m, k]",
            json!([3, 2, 3]),
        ),
    ]);
}

#[test]
fn a_write_that_makes_the_call_fail_is_rolled_back() {
    for (write, message) in [
        ("xs = 5", "TypeError: xs is not a collection"),
        ("xs.push(9)", "nine"),
        ("k = 9", "nine"),
        ("together:\n    k = 2\n    xs = [1, 9]", "nine"),
        ("def sum(values): throw \"own\"", "own"),
    ] {
        let mut runtime = Runtime::new();
        let mut step = |source: &str| outcome_in(&mut runtime, source);
        let state = "[xs, k, s, t]";
        step("def check(x):\n    if x == 9: throw \"nine\"\n    return x\nxs = [3, 1]\nk = 1\ns = sum(check(x) for x in xs if check(k))\nt = all(check(x) for x in xs)").unwrap();
        let before = step(state).unwrap();
        assert_eq!(before, json!([[3, 1], 1, 4, true]));
        step(write).unwrap_err();
        assert_eq!(step(state).unwrap(), before, "{write}");
        let caught = format!(
            "try:\n    {}\ncatch reason: seen = reason\nseen",
            write.replace('\n', "\n    ")
        );
        assert_eq!(step(&caught).unwrap(), json!(message), "{write}");
        assert_eq!(step(state).unwrap(), before, "{write}");
        assert_eq!(
            step("xs.push(2)\n[s, t]").unwrap(),
            json!([6, true]),
            "{write}"
        );
    }
}

#[test]
fn every_other_generator_is_refused_at_the_first_token_that_cannot_be_read() {
    let keyword = "Expected ')' but found keyword 'for'";
    for (call, message, column) in [
        ("(x for x in xs)", keyword, 4),
        ("y = (x for x in xs)", keyword, 8),
        ("f(x for x in xs)", keyword, 5),
        ("sum((x for x in xs))", keyword, 8),
        ("(sum)(x for x in xs)", keyword, 9),
        ("sum(5, x for x in xs)", keyword, 10),
        ("sum(n = x for x in xs)", keyword, 11),
        ("sum((n) = x for x in xs)", keyword, 13),
        ("sum(n = (x) for x in xs)", keyword, 13),
        ("sum(x for x in xs, 5)", "Expected ')' but found ','", 18),
        ("sum(x for x in xs,)", "Expected ')' but found ','", 18),
        (
            "xs.join(x for x in xs, 5)",
            "Expected ')' but found ','",
            22,
        ),
        (
            "sum(x for a, b in xs)",
            "Expected 'in' or 'of' but found ','",
            12,
        ),
        (
            "sum(x for (a, b) in xs)",
            "Expected a name but found '('",
            11,
        ),
        (
            "sum(x async for x in xs)",
            "Expected ')' but found identifier 'async'",
            7,
        ),
        (
            "sum(x for x in xs if x > 1 else 5)",
            "Expected ')' but found keyword 'else'",
            28,
        ),
        ("sum(x for x in xs: x)", "Expected ')' but found ':'", 18),
        (
            "sum(x for x in xs for)",
            "Expected a name but found ')'",
            22,
        ),
        ("sum(x for x)", "Expected 'in' or 'of' but found ')'", 12),
    ] {
        assert_error(
            &format!("xs = [1]\n{call}"),
            ErrorKind::Syntax,
            message,
            Position::new(2, column),
        );
    }
    for (call, message) in [
        ("sum(for x in xs)", "Unexpected keyword 'for'"),
        ("sum(x for x in)", "Unexpected ')'"),
        ("sum(x for x in xs if)", "Unexpected ')'"),
        ("any(.hot for x in xs)", "Unexpected '.'"),
        (
            "sum(x for x in xs) = 3",
            "Cannot assign to sum(x for x in xs)",
        ),
        ("sum(x for x in xs", "Expected ')' but found end of input"),
    ] {
        let error = Runtime::new()
            .run(&format!("xs = [1]\n{call}"))
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Syntax, "{call}");
        assert_eq!(error.message(), message, "{call}");
    }
    for (call, kind, message) in [
        ("sum(xs)", ErrorKind::Reference, "sum is not defined"),
        (
            "sum(k for x in xs)",
            ErrorKind::Reference,
            "k is not defined",
        ),
        (
            "xs.length.join(x for x in xs)",
            ErrorKind::Type,
            "number.join is not a function",
        ),
    ] {
        assert_error(
            &format!("xs = [1]\n{call}"),
            kind,
            message,
            Position::new(2, 1),
        );
    }
}

#[test]
fn a_line_may_break_at_every_place_inside_the_parentheses() {
    let tokens = [
        "sum(", "task", ".", "days", "*", "2", "for", "task", "in", "Task", "if", "not", "task",
        ".", "done", "if", "task", ".", "days", ">", "2", "for", "x", "of", "[", "1", ",", "2",
        "]", "if", "x", ">", "1", ")",
    ];
    let world = "class Task(this.days, this.done)\nTask(4, true)\nTask(2, false)\nTask(7, false)\n";
    let line = parse_expression(&tokens.join(" ")).unwrap();
    assert_eq!(evaluate(&format!("{world}{}", tokens.join(" "))), json!(14));
    let mut draws = Draws(10);
    for _ in 0..200 {
        let mut call = String::new();
        for token in tokens {
            call.push_str(token);
            call.push_str(draws.pick(&[
                " ",
                " ",
                "\n",
                "\n    ",
                "\n\n  ",
                "  # it\n",
                " /* it */ ",
            ]));
        }
        assert_eq!(parse_expression(&call).as_ref(), Ok(&line), "{call}");
    }
}

#[test]
fn the_call_is_shown_as_it_is_written_and_reads_back() {
    for (written, shown) in [
        ("any(x for x of xs)", "any(x for x in xs)"),
        (
            "sum(r.temp for r in Room if r.floor == 1 if not r.on)",
            "sum(r.temp for r in Room if r.floor==1 if !r.on)",
        ),
        (
            "\"-\".join(x ?? 0 for x in xs)",
            "\"-\".join((x??0) for x in xs)",
        ),
        (
            "sum(x if x > 1 else 0 for x in xs)",
            "sum((x>1?x:0) for x in xs)",
        ),
        (
            "max(x for x in (xs if big else ys))",
            "max(x for x in (big?xs:ys))",
        ),
        (
            "max(x for x in big ? xs : ys)",
            "max(x for x in (big?xs:ys))",
        ),
        (
            "all(any y in ys: y >= x for x in xs)",
            "all((any y in ys:y>=x) for x in xs)",
        ),
        (
            "min(x + y for x in xs if x > 1 if y if x else z for y in [x])",
            "min(x+y for x in xs if x>1 if (x?y:z) for y in [x])",
        ),
        ("sum((n = x) for x in xs)", "sum((n=x) for x in xs)"),
        (
            "sum(sum(y for y in x) for x in xs)",
            "sum(sum(y for y in x) for x in xs)",
        ),
    ] {
        let tree = parse_expression(written).unwrap();
        assert_eq!(tree.to_string(), shown, "{written}");
        assert_eq!(parse_expression(shown), Ok(tree), "{shown}");
    }
    let reads_back = |text: &str| {
        let tree = parse_expression(text).unwrap_or_else(|error| panic!("{text}: {error}"));
        parse_expression(&tree.to_string()) == Ok(tree)
    };
    let parts: Vec<&str> = PARTS.into_iter().filter(|part| reads_back(part)).collect();
    assert!(parts.len() > 60, "{parts:?}");
    let mut draws = Draws(206);
    for _ in 0..1_500 {
        let callee = draws.pick(&["any", "all", "sum", "min", "max", "mark.join", "f(1).join"]);
        let [element, source, condition, later, last]: [String; 5] =
            std::array::from_fn(|_| format!("({})", draws.pick(&parts)));
        let call = format!(
            "{callee}({element} for x in {source} if {condition} for y in {later} if {last} if y)"
        );
        assert!(
            reads_back(&call),
            "{call}\n{}",
            parse_expression(&call).unwrap()
        );
    }
}

#[test]
fn the_tree_holds_the_element_and_its_clauses() {
    let part = |text: &str| parse_expression(text).unwrap();
    let tree = part("sum(x * y for x in xs if x > 1 if x < 9 for y in x.ys)");
    let Expr::Call { callee, arguments } = tree else {
        panic!("{tree:?}");
    };
    assert_eq!(*callee, part("sum"));
    let [Expr::Elements { element, clauses }] = arguments.as_slice() else {
        panic!("{arguments:?}");
    };
    assert_eq!(**element, part("x * y"));
    let [first, second] = clauses.as_slice() else {
        panic!("{clauses:?}");
    };
    assert_eq!(
        (first.binder.as_str(), &first.collection),
        ("x", &part("xs"))
    );
    assert_eq!(first.conditions, [part("x > 1"), part("x < 9")]);
    assert_eq!(
        (second.binder.as_str(), &second.collection),
        ("y", &part("x.ys"))
    );
    assert!(second.conditions.is_empty());
}

#[test]
fn a_single_expression_ends_where_the_accepted_reading_ends() {
    let accepted = parse_expression("x").unwrap();
    for call in ["any(y for y in ys)", "xs.join(y for y in ys)"] {
        for rest in ["if CALL else z", "if CALL", "CALL", ", CALL"] {
            let text = format!("x {}", rest.replace("CALL", call));
            assert_eq!(parse_expression(&text).as_ref(), Ok(&accepted), "{text}");
        }
    }
}

#[test]
fn accepted_programs_keep_their_values_and_their_trees_beside_the_form() {
    let mut rows: Vec<(String, Value)> = Vec::new();
    for (template, expected) in ROLES {
        rows.extend(WORDS.map(|word| (template.replace('W', word), read(expected))));
    }
    for (template, expected) in MEMBERS {
        let words = WORDS.into_iter().chain(KEYWORDS);
        rows.extend(words.map(|word| (template.replace('W', word), read(expected))));
    }
    for (template, expected) in TEXTS {
        for text in [
            "sum(x for x in xs if x)",
            "xs.join(x of xs)",
            "all(x for x of xs)",
        ] {
            rows.push((
                template.replace('@', text),
                read(&expected.replace('@', text)),
            ));
        }
    }
    rows.extend(TOGETHER.map(|(program, expected)| (program.to_string(), read(expected))));
    for (program, expected) in &rows {
        assert_eq!(evaluate(program), *expected, "{program}");
        let alone = parse(program).unwrap();
        let before = parse(&format!("{BESIDE}\n{program}")).unwrap();
        assert_eq!(before[1..], alone, "{program}");
        let after = parse(&format!("{program}\n{BESIDE}")).unwrap();
        assert_eq!(after[..alone.len()], alone, "{program}");
    }

    let typed: Vec<&(String, Value)> = rows
        .iter()
        .filter(|(program, _)| !program.contains("\n "))
        .collect();
    let input: Vec<String> = typed
        .iter()
        .map(|(program, _)| format!("{program}\n{BESIDE}\n.clear\n"))
        .collect();
    let (values, errors) = Folder::new("accepted").session(&(input.concat() + ".exit\n"));
    assert_eq!(errors, "");
    let sentinel = json!("4-2");
    let answers: Vec<&Value> = values
        .windows(2)
        .filter(|pair| pair[1] == sentinel)
        .map(|pair| &pair[0])
        .collect();
    let expected: Vec<&Value> = typed.iter().map(|(_, expected)| expected).collect();
    assert_eq!(answers, expected);
}

#[test]
fn a_member_costs_a_step_and_a_limit_ends_a_long_call() {
    for (call, quantifier) in [
        ("any(x > 9 for x in xs)", "any x in xs: x > 9"),
        ("all(x > 0 for x in xs)", "all x in xs: x > 0"),
        ("any(x > 1 for x in xs)", "any x in xs: x > 1"),
        (
            "all(x > 0 for x in xs if x > 1)",
            "all x in xs if x > 1: x > 0",
        ),
    ] {
        for list in ["[1]", "[1, 2, 3]", "[1, 2, 3, 4, 5, 6]"] {
            assert_eq!(
                steps(&format!("xs = {list}\n{call}")),
                steps(&format!("xs = {list}\n{quantifier}")),
                "{call} {list}"
            );
        }
    }
    let cost = |rows: usize| {
        steps(&format!("sum(1 for x in 1..={rows} for y in 1..=10)"))
            - steps("sum(1 for x in [] for y in 1..=10)")
    };
    assert_eq!(cost(8) - cost(4), 4 * (cost(2) - cost(1)));
    assert!(cost(2) - cost(1) > 10);

    let mut runtime = Runtime::new();
    runtime.run("xs = 1..=2000\nx = \"old\"").unwrap();
    runtime.set_step_limit(NonZeroU64::new(1_000));
    for call in [
        "x = sum(x for x in xs)",
        "x = all(x > 0 for x in xs)",
        "x = \"-\".join(1 for a in 1..=40 for b in 1..=40)",
    ] {
        assert_eq!(
            outcome_in(&mut runtime, call),
            Err((ErrorKind::Type, "Step limit exceeded".to_string()))
        );
        assert_eq!(outcome_in(&mut runtime, "x"), Ok(json!("old")));
    }
    assert_eq!(
        outcome_in(&mut runtime, "x = any(x > 5 for x in xs)\nx"),
        Ok(json!(true))
    );
}

#[test]
fn a_call_holds_many_clauses_and_nests_until_a_clear_error() {
    let clauses = |count: usize| format!("sum(1{})", " for x in [1]".repeat(count));
    assert_eq!(evaluate(&clauses(128)), json!(1));
    let error = Runtime::new().run(&clauses(129)).unwrap_err();
    assert_eq!(error.message(), "Expression has too many parts");
    let nested = |depth: usize| {
        let opened = "sum(".repeat(depth);
        format!("{opened}1{}", " for x in [1])".repeat(depth))
    };
    assert_eq!(evaluate(&nested(20)), json!(1));
    let error = Runtime::new().run(&nested(2_000)).unwrap_err();
    assert_eq!(error.message(), "Expressions are nested too deeply");
    let conditions = format!("sum(1 for x in [1]{})", " if x".repeat(500));
    assert_eq!(evaluate(&conditions), json!(1));
}

#[test]
fn why_and_affects_show_the_call_and_the_facts_it_read() {
    let program = "class Task(this.days, this.done)\ndig = Task(4, true)\nroof = Task(7, false)\nrate = 2\nleft = sum(task.days * rate for task in Task if not task.done)\n";
    let left = json!({
        "from": ["$Task", "dig.done", "roof.done", "roof.days", "rate"],
        "holds": 14,
        "node": "left",
        "rule": "left = sum(task.days*rate for task in Task if !task.done)",
        "state": "derived"
    });
    assert_eq!(evaluate(&format!("{program}(why left)[0]")), left);
    for fact in ["rate", "roof.days"] {
        assert_eq!(
            evaluate(&format!("{program}affects {fact}")),
            json!([left]),
            "{fact}"
        );
    }
    for rule in [
        "r is any(n>2 for n in xs)?HIGH:LOW",
        "r is [RED,sum([(n),LOW,n][0] for n in xs if [(n),HIGH].length>1)]",
        "r is [RED,any((n in [(k),LOW]) for n in xs for k in [n,THIRD])]",
    ] {
        assert_eq!(
            evaluate(&format!("xs = [3, 1]\n{rule}\n(why r)[0].rule")),
            json!(rule)
        );
    }
}

#[test]
fn a_theorem_names_the_counterexample_that_the_quantifier_names() {
    let world = "class Room(this.name, this.temp)\nhall = Room(\"hall\", 23)\nlab = Room(\"lab\", 18)\nxs = [1, 5]\nys = [7, 3]\n";
    let refusal = |claim: &str| match outcome_in(
        &mut Runtime::new(),
        &format!("{world}theorem claim: {claim}\n\"holds\""),
    ) {
        Ok(value) => value.to_string(),
        Err((kind, message)) => format!("{kind:?}: {message}"),
    };
    for (call, quantifier) in [
        (
            "all(r.temp > 20 for r in Room)",
            "all r in Room: r.temp > 20",
        ),
        (
            "all(r.temp > 20 for r in Room if r.name != \"lab\")",
            "all r in Room if r.name != \"lab\": r.temp > 20",
        ),
        (
            "all(x < y for x in xs for y in ys)",
            "all x in xs: all y in ys: x < y",
        ),
        (
            "all(x < y for x in xs if x > 1 for y in ys if y < 7)",
            "all x in xs if x > 1: all y in ys if y < 7: x < y",
        ),
        ("any(x > 5 for x in xs)", "any x in xs: x > 5"),
        ("not any(x > 4 for x in xs)", "not (any x in xs: x > 4)"),
    ] {
        assert_eq!(refusal(call), refusal(quantifier), "{call}");
    }
    for (claim, bindings) in [
        ("all(x < y for x in xs for y in ys)", "x = 5.0, y = 3.0"),
        ("all(x > 10 for x in [1, 20] for x in [3])", "x = 3.0"),
        ("all x in [1, 20]: all x in [3]: x > 10", "x = 1.0, x = 3.0"),
        ("all((x = 9) > 10 for x in [1, 20])", "x = 9.0"),
        ("all x in [1, 20]: (x = 9) > 10", "x = 1.0"),
    ] {
        assert_eq!(
            refusal(claim),
            format!("Type: theorem claim is false for {bindings}"),
            "{claim}"
        );
    }
    let own = "def all(values): return false\ntheorem claim: all(x < 9 for x in [1])";
    assert_eq!(
        outcome_in(&mut Runtime::new(), own),
        Err((ErrorKind::Type, "theorem claim is false".to_string()))
    );
}

#[test]
fn a_goal_asks_for_the_call_as_for_any_other_condition() {
    const DOORS: &str = "class Door(this.open)\nfront = Door(false)\nalarm = false\nn = 3\nlit = any(d.open for d in Door)";
    const ROOMS: &str =
        "class Door(this.open)\nclass Room(this.doors, this.cap)\nd = Room([Door(false)], 1)";
    const NAMED: &str = "class Door(this.open)\nfront = Door(false)\nnamed = true\nlit = any(d.open for d in Door) if named else false";
    const LABEL: &str = "o = { xs: [\"b\"] }\nnamed = true\nlabel = \"-\".join(x for x in o.xs) if named else \"b\"";
    const VISITS: &str = "count = 0\ndef visit(x):\n    count = count + x\n    return x > 3\nxs = [1, 5]\nflag = false";
    for (model, goal, ways) in [
        (
            DOORS,
            "any(d.open for d in Door) or alarm",
            json!([["any(d.open for d in Door)"], ["alarm"]]),
        ),
        (
            DOORS,
            "all(not d.open for d in Door) and n > 5",
            json!([["n>5"]]),
        ),
        (
            DOORS,
            "n > 5 or any(i > 3 for i in [1, 2])",
            json!([["n>5"]]),
        ),
        (DOORS, "lit or alarm", json!([["lit"], ["alarm"]])),
        (
            DOORS,
            "sum(1 for d in Door if d.open) > 1 and n > 5",
            json!([["sum(1 for d in Door if d.open)>1", "n>5"]]),
        ),
        (
            ROOMS,
            "any r in Room: any(d.open for d in r.doors if r.cap > 0)",
            json!([["any(d2.open for d2 in d.doors if d.cap>0)"]]),
        ),
        (
            ROOMS,
            "any r in Room: any(e.open for d in r.doors for e in d.open ? r.doors : [])",
            json!([["any(e.open for d2 in d.doors for e in (d2.open?d.doors:[]))"]]),
        ),
        (
            ROOMS,
            "any r in Room: not (any(d > r.cap for d in [1, 2] for d in [d, r.cap + d]))",
            json!([["!any(d3>d.cap for d2 in [1,2] for d3 in [d2,d.cap+d2])"]]),
        ),
        (
            NAMED,
            "lit != false",
            json!([["any(d.open for d in Door)!=false"]]),
        ),
        (
            LABEL,
            "label != \"b\"",
            json!([[
                "\"-\".join(x for x in o.xs)!=null",
                "\"-\".join(x for x in o.xs)!=\"b\""
            ]]),
        ),
        (
            VISITS,
            "any(visit(x) for x in xs) and flag",
            json!([["any(visit(x) for x in xs)&&flag"]]),
        ),
        (
            "a = 1\nt = a + 1",
            "any(step.rule == \"b\" for step in (why t))",
            json!([["any(step.rule==\"b\" for step in (t|>why))"]]),
        ),
    ] {
        let source = format!("{model}\n({goal}) |> ways");
        assert_eq!(evaluate(&source), ways, "{source}");
    }
}

#[test]
fn a_goal_with_many_clauses_stays_within_the_guards() {
    const STACK: usize = 4 * 1024 * 1024;
    let call = |element: String, level: usize| {
        let clauses = (0..128).map(|clause| format!(" for n{level}_{clause} in xs"));
        format!("any({element}{})", clauses.collect::<String>())
    };
    let one = call("xs.length > 5".to_owned(), 0);
    let nested = (0..56).fold("xs.length > 5".to_owned(), call);
    let asked = move || {
        let mut runtime = Runtime::new();
        runtime.run("xs = [1]").unwrap();
        assert_eq!(runtime.run(&nested).unwrap().to_string(), "false");
        assert!(runtime.run(&format!("({one}) |> ways")).is_ok());
        let error = runtime.run(&format!("({nested}) |> ways")).unwrap_err();
        assert_eq!(error.message(), "Maximum expression depth exceeded");
    };
    let asked = thread::Builder::new().stack_size(STACK).spawn(asked);
    asked.unwrap().join().unwrap();
}

#[test]
fn a_stored_goal_follows_the_facts_and_the_name_of_the_call() {
    let missing = json!([["any(d.open for d in Door)"], ["alarm"]]);
    follow(
        "class Door(this.open)\nfront = Door(false)\nalarm = false\nmissing = (any(d.open for d in Door) or alarm) |> ways",
        "missing",
        &[
            ("other = 1", missing.clone()),
            ("front.open = true", json!([[]])),
            ("front.open = false", missing.clone()),
            ("Door(true)", json!([[]])),
            ("Door[1].open = false", missing.clone()),
            ("any = doors => doors.length > 1", json!([[]])),
            ("delete any", missing),
        ],
    );
}

#[test]
fn two_rules_that_differ_inside_a_callback_of_the_call_both_stand() {
    assert_values(&[(
        "xs = [0]\na = false\nb = false\nif any(xs.map(y => y * 2)[0] > x for x in xs): a = true\nif any(xs.map(y => y * 3)[0] > x for x in xs): b = true\nxs = [1]\n[a, b]",
        json!([true, true]),
    )]);
}

#[test]
fn a_file_prints_the_result_the_graph_and_the_state() {
    let folder = Folder::new("file");
    let program = "xs = [3, 1]\nk = 2\ns = sum(x * k\n    for x in xs\n    if x)\nif any(x > 4 for x in xs): long = true\nxs.push(5)\ns";
    for newline in ["\n", "\r\n"] {
        std::fs::write(folder.0.join("sums.nuc"), program.replace('\n', newline)).unwrap();
        for (options, following) in [
            (&[][..], &[][..]),
            (
                &["--graph"],
                &[
                    "  s [variable]",
                    "    reads    xs, k",
                    "    observes def sum",
                    "  if(any(x>4 for x in xs)) [if]",
                    "    observes def any",
                ],
            ),
            (&["--dot"], &["  x0 [label=\"def sum\", style=dashed]"]),
            (&["--state"], &["  s = 18.0", "  long = true"]),
        ] {
            let (output, errors) = folder.run(&[options, &["sums.nuc"]].concat(), "");
            let lines: Vec<&str> = output.lines().collect();
            if options != ["--dot"] {
                assert_eq!(lines.first(), Some(&"18"), "{options:?}");
            }
            for line in following {
                assert!(lines.contains(line), "{line}\n{output}");
            }
            assert_eq!(errors, "", "{options:?}");
        }
        let checked = folder.run(&["--check", "sums.nuc"], "");
        assert_eq!(checked, (String::new(), String::new()));
    }
}

#[test]
fn a_typed_session_keeps_the_call_live_when_it_is_saved_and_loaded() {
    let folder = Folder::new("session");
    let (values, errors) = folder.session(
        "xs = [3, 1]\ns = sum(x for x in xs)\ns\nsum(x for x in 5)\nxs.push(5)\ns\nif any(x > 6 for x in xs):\n    big = sum(\n        x\n        for x in xs\n    )\n\nxs.push(7)\nbig\ndef cost(rate): return sum(x * rate for x in xs)\ncost(2)\n.save sums.nuc\n.exit\n",
    );
    assert_eq!(
        json!(values),
        json!([[3, 1], 4, 4, 3, 9, null, 4, 16, null, 32])
    );
    assert_eq!(
        errors,
        "TypeError: 5 is not a collection (line 1, column 1)\n"
    );
    let (values, errors) =
        folder.session(".load sums.nuc\n[s, big]\nxs.push(10)\n[s, big, cost(1)]\n.exit\n");
    assert_eq!(errors, "");
    assert_eq!(json!(values), json!([null, [16, 16], 5, [26, 26, 26]]));
}

#[test]
fn the_new_cases_use_the_form_and_run_every_assertion() {
    let own: Vec<&str> = SPEC_TITLES
        .into_iter()
        .chain([REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE])
        .collect();
    let documents = documents();
    let mut found = Vec::new();
    for case in documents.iter().flatten() {
        if own.contains(&case.title.as_str()) {
            assert!(takes_a_generator(&case.source), "{}", case.title);
            common::check(case).unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
            found.push(case.title.as_str());
        }
    }
    assert_eq!(found, own);
    let cases: usize = documents.iter().map(Vec::len).sum();
    assert_eq!(cases, 1920);
}

#[test]
fn the_new_cases_stand_between_the_cluster_and_the_constructor_cases() {
    let [spec, reference, features, examples] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid groups the pack sizes of each shop that fill each other with clusters in a class level rule",
            "Nucleoid computes floating point absolute values with fabs",
        ),
        (
            &reference,
            &[REFERENCE_TITLE],
            "Nucleoid links people through parents and friends into circles with clusters",
            "Nucleoid initializes properties from constructor parameters",
        ),
        (
            &features,
            &[FEATURES_TITLE],
            "Clusters join the flights that connect",
            "Constructor parameters can assign the properties they name",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE],
            "Clusters gather the words that compounds join",
            "Initializing parameters keep a fleet's service schedule live",
        ),
    ] {
        let positions: Vec<usize> = [previous]
            .iter()
            .chain(own)
            .chain(&[following])
            .map(|title| {
                cases
                    .iter()
                    .position(|case| case.title == *title)
                    .unwrap_or_else(|| panic!("{title}"))
            })
            .collect();
        assert!(positions.is_sorted(), "{previous}: {positions:?}");
    }
}

#[test]
fn the_documents_show_the_reference_case_and_lead_to_the_contract() {
    let [_, reference, ..] = documents();
    let case = reference
        .iter()
        .find(|case| case.title == REFERENCE_TITLE)
        .unwrap();
    let (_, source) = case.source.trim().split_once('\n').unwrap();
    let guide = include_str!("../docs/README.md");
    let explained = section(guide, "### Generator arguments");
    assert_eq!(explained.split("```").nth(1).unwrap().trim(), source.trim());
    assert!(explained.contains(&format!("`{REFERENCE_TITLE}`")));
    for (document, heading, nuc, contract) in [
        (
            guide,
            "### Generator arguments",
            "(nuc-0294.md)",
            "(../nucleoid.spec.md#generator-arguments)",
        ),
        (
            include_str!("../FEATURES.md"),
            "## Generator arguments",
            "(docs/nuc-0294.md)",
            "(nucleoid.spec.md#generator-arguments)",
        ),
        (
            include_str!("../docs/examples.md"),
            "## Generator arguments",
            "(nuc-0294.md)",
            "(../nucleoid.spec.md#generator-arguments)",
        ),
    ] {
        let explained = section(document, heading);
        assert!(explained.contains(nuc), "{nuc}");
        assert!(explained.contains(contract), "{contract}");
    }
    let contract = contract();
    for text in [
        SPEC_TITLES[0],
        SPEC_TITLES[3],
        "tests/generator_arguments.rs",
    ] {
        assert!(contract.contains(&format!("`{text}`")), "{text}");
    }
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    for rule in ["generatorArgument", "generatorClause"] {
        assert!(grammar.contains(&format!("\n{rule}\n    ::= ")), "{rule}");
    }
}

#[test]
fn every_synthesized_record_uses_the_form_and_gives_its_return() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.294.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.into_iter().enumerate() {
        assert_eq!(record.id, format!("synth-294-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(takes_a_generator(&record.code), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        common::check(&common::Case {
            title: record.id.clone(),
            source: record.code,
            expected: record.returns,
        })
        .unwrap_or_else(|reason| panic!("{}: {reason}", record.id));
    }
}

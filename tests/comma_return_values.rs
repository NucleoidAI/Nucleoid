mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::Runtime;
use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token, tokenize};
use nucleoid::lang::ast::{Stmt, parse, parse_expression};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid returns comma separated values from try and catch and keeps declarations live through them",
    "Nucleoid returns comma separated values from a method and rolls back the failed change",
    "Nucleoid returns comma separated values from a hypothetical in a braced lambda and at the top level",
];
const REFERENCE_TITLE: &str = "Nucleoid returns comma separated values as one list";
const README_TITLE: &str = "Comma-separated return values report whether a payment went through";
const EXAMPLES_TITLE: &str =
    "Comma-separated return values report a transfer that would empty a bin";
const NEW_CASES: usize = 6;
const NEW_ASSERTIONS: usize = 11;
const WRITTEN_RETURNS: usize = 14;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

struct Counterpart {
    title: &'static str,
    lines: &'static [(&'static str, &'static str)],
    before: usize,
    after: usize,
}

const COUNTERPARTS: [Counterpart; 6] = [
    Counterpart {
        title: SPEC_TITLES[0],
        lines: &[(
            "def attempt(change): try: return true, change() catch: return false, error",
            "def attempt(change): try: return [true, change()] catch: return [false, error]",
        )],
        before: 103,
        after: 99,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        lines: &[(
            "def attempt(change): try: return true, change(this) catch: return false, error",
            "def attempt(change): try: return [true, change(this)] catch: return [false, error]",
        )],
        before: 99,
        after: 95,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        lines: &[
            (
                "check = n -> { try: suppose guests += n: return true, crowded catch: return false, error }",
                "check = n -> { try: suppose guests += n: return [true, crowded] catch: return [false, error] }",
            ),
            ("return check(4), crowded", "[check(4), crowded]"),
        ],
        before: 67,
        after: 62,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        lines: &[
            (
                "def attempt(change): try: return change(), null catch: return null, error",
                "attempt = f -> f()",
            ),
            (
                "sell = lambda: stock.pens -= 3",
                "def sell(): try: return [stock.pens -= 3, null] catch: return [null, error]",
            ),
        ],
        before: 81,
        after: 78,
    },
    Counterpart {
        title: README_TITLE,
        lines: &[
            (
                "def attempt(change): try: return true, change() catch: return false, error",
                "attempt = f -> f()",
            ),
            (
                "pay = lambda: wallet.cash -= 3",
                "def pay(): try: return [true, wallet.cash -= 3] catch: return [false, error]",
            ),
        ],
        before: 69,
        after: 66,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        lines: &[
            (
                "def move(): try: return true, [a.stock -= 3, b.stock += 3] catch: return false, error",
                "def move(): try: return [true, [a.stock -= 3, b.stock += 3]] catch: return [false, error]",
            ),
            ("return a.stock, b.stock", "[a.stock, b.stock]"),
        ],
        before: 102,
        after: 97,
    },
];

const PRELUDE: &str = "a = 1\nb = \"s\"\nxs = [1, 2, 3]\no = {k: 2, j: 3}\nclass P\np = P(v=3)\ng = [[1, 2], [3, 4]]\n";

const CONTEXTS: [&str; 28] = [
    "def f(): RETURN\nf()",
    "def f():\n    RETURN\nf()",
    "def f(c):\n    if c: RETURN\n    return 0\nf(true)",
    "def f(c):\n    if c: return 0\n    else: RETURN\nf(false)",
    "def f(c):\n    if c:\n        RETURN\n    else:\n        return 0\nf(true)",
    "def f(c): if c: RETURN else: return 0\nf(true)",
    "class C:\n    def m(): RETURN\nC().m()",
    "class C:\n    def m():\n        RETURN\nC().m()",
    "h = function() { RETURN }\nh()",
    "h = () -> { RETURN }\nh()",
    "h = () => { RETURN }\nh()",
    "h = function() {\n    RETURN\n}\nh()",
    "def f():\n    while true: RETURN\nf()",
    "def f():\n    for x in [1]: RETURN\nf()",
    "def f():\n    repeat 2 as i: RETURN\nf()",
    "def f():\n    try: RETURN\n    catch: return 0\nf()",
    "def f():\n    try: throw \"e\"\n    catch: RETURN\nf()",
    "def f(): try: RETURN catch: return 0\nf()",
    "def f():\n    suppose a = 5: RETURN\nf()",
    "def f():\n    def h(): RETURN\n    return h()\nf()",
    "{ RETURN }",
    "RETURN",
    "if true: RETURN",
    "r = (function() { RETURN })()\nr",
    "`${(function() { RETURN })()}`",
    "f\"{(function() { RETURN })()}\"",
    "s = `${(() -> { RETURN })()}`\ns",
    "def f():\n    RETURN\n    0\nf()",
];

const VALUES: [&str; 29] = [
    "a, b",
    "1, \"t\", true, null",
    "xs.indexOf(2), Math.max(1, 2)",
    "o.k, p.v, xs[0]",
    "xs[1:], [1, 2], {u: 1, w: 2}",
    "x -> x, (x, y) => x + y, lambda: 1",
    "lambda x, y: x, function(z) { return z }",
    "a if true else b, true ? 1 : 2",
    "o.{k, j}, [1; 2]",
    "all x in xs: x > 0, any x in xs, y in xs: x < y",
    "`t${a}`, f\"{a}\"",
    "missing, 1",
    "1, missing",
    "P(v=1), p",
    "0..<3, 1",
    "most x in xs: x > 1, the x in xs: x > 2",
    "a ?? throw \"t\", 2",
    "all x in xs if x > 1: x > 0, 3",
    "g[1, 0], g[0][1]",
    "xs.filter(> 1), 2",
    "{**o}, 1",
    "exactly 1 x in xs: x > 2, none x in xs: x > 5",
    "([u, w]) => u + w, 1",
    "1, 2, 3, 4, 5",
    "[1, 2].map(x -> x * 2), {k: [1, {m: 2}]}",
    "new P(v=2).v, typeof a",
    "-a, !true, not false",
    "xs.length > 2 and a < 2, a == 1 or b",
    "a, (a is 1)",
];

const KEPT: [(&str, &str); 49] = [
    (
        "lambda = 7\ndef f():\n    return lambda assert: 1, 1\nf()\n",
        "7.0",
    ),
    ("def f(): return 1 2\nf()\n", "1.0"),
    (
        "s = \"{{(function() { return 1, 2 })()}}\"\ns\n",
        "\"{{(function() { return 1, 2 })()}}\"",
    ),
    (
        "s = \"x {{ return 1, 2 }} y\"\ns\n",
        "\"x {{ return 1, 2 }} y\"",
    ),
    ("def f():\n    return [1, 2]\nf()\n", "[1.0,2.0]"),
    ("a, b = [1, 2]\n[b, a]\n", "[2.0,1.0]"),
    ("def f(a, b): return a\nf(1, 2)\n", "1.0"),
    ("return x = 1\n", "1.0"),
    ("returned = [1, 2]\nreturned\n", "[1.0,2.0]"),
    ("# return 1, 2\n5\n", "5.0"),
    ("s = \"return 1, 2\"\ns\n", "\"return 1, 2\""),
    ("t = `return 1, 2`\nt\n", "\"return 1, 2\""),
    ("t = f\"return {1}, 2\"\nt\n", "\"return 1, 2\""),
    ("def f(): return Math.max(1, 2)\nf()\n", "2.0"),
    (
        "def f(): return {a: 1, b: 2}\nf()\n",
        "{\"a\":1.0,\"b\":2.0}",
    ),
    ("def f(): return x -> [x, 1]\nf()(2)\n", "[2.0,1.0]"),
    (
        "def f(c): if c: return 1 else: return 2\n[f(true), f(false)]\n",
        "[1.0,2.0]",
    ),
    ("def f() => [1, 2]\nf()\n", "[1.0,2.0]"),
    ("def f(): return 1 if true else 2\nf()\n", "1.0"),
    ("def f(): return [x for x in [1, 2]]\nf()\n", "[1.0,2.0]"),
    (
        "lambda = 4\nx = lambda assert: lambda, 4\nassert(x, 4)\nx\n",
        "4.0",
    ),
    ("def f(xs): return xs[1:]\nf([1, 2, 3])\n", "[2.0,3.0]"),
    ("s = \"x ${1}, 2 y\"\ns\n", "\"x 1, 2 y\""),
    ("y = 1\ns = \"{{ y }}, {{ y }}\"\ns\n", "\"1, 1\""),
    ("def f(): return f\"{1}, {2}\"\nf()\n", "\"1, 2\""),
    ("def f():\n    return [1,\n    2]\nf()\n", "[1.0,2.0]"),
    ("def f(): return (1)\nf()\n", "1.0"),
    ("def f(): return\nf()\n", "null"),
    ("def f(): return;\nf()\n", "null"),
    (
        "def f(): return lambda x, y: [x, y]\nf()(1, 2)\n",
        "[1.0,2.0]",
    ),
    ("def f(): return (x, y) -> [x, y]\nf()(1, 2)\n", "[1.0,2.0]"),
    (
        "def f(): return function(a, b) { return a }\nf()(1, 2)\n",
        "1.0",
    ),
    (
        "o = {a: 1, b: 2, c: 3}\ndef f(): return o.{a, b}\nf()\n",
        "{\"a\":1.0,\"b\":2.0}",
    ),
    (
        "a = 1\nb = 2\ndef f(): return {a, b}\nf()\n",
        "{\"a\":1.0,\"b\":2.0}",
    ),
    ("def f(): return [a, b] -> a + b\nf()([1, 2])\n", "3.0"),
    (
        "def f(): return all x in [1], y in [2]: x < y\nf()\n",
        "true",
    ),
    ("def f(): return none x in [1, 2]: x > 5\nf()\n", "true"),
    ("def f(): return 1 # , 2\nf()\n", "1.0"),
    ("def f(): return \"1, 2\"\nf()\n", "\"1, 2\""),
    ("def f(): return [1].map((x, i) -> i)\nf()\n", "[null]"),
    (
        "class P(this.a, this.b)\ndef f(): return P(1, 2)\nf().b\n",
        "2.0",
    ),
    (
        "class P(this.a, this.b)\ndef f(): return P(a=1, b=2)\nf().b\n",
        "2.0",
    ),
    (
        "def f(): return [1, 2; 3, 4]\nf()\n",
        "[[1.0,2.0],[3.0,4.0]]",
    ),
    (
        "g = [[1, 2], [3, 4]]\ndef f(): return g[1, 0]\nf()\n",
        "3.0",
    ),
    ("def f(): return 0..<3\nf()\n", "[0.0,1.0,2.0]"),
    ("def f(): return lambda: 1\nf()()\n", "1.0"),
    ("def f(): return `${1}, ${2}`\nf()\n", "\"1, 2\""),
    (
        "y = 2\ns = \"{{ (function() { return y })() }}, {{ y }}\"\ns\n",
        "\"2, 2\"",
    ),
    ("def f(): return [1, 2][0]\nf()\n", "1.0"),
];

const MALFORMED: [(&str, &str); 70] = [
    (
        "return 1,\n",
        "SyntaxError: Unexpected ',' (line 1, column 9)",
    ),
    (
        "return 1,",
        "SyntaxError: Unexpected ',' (line 1, column 10)",
    ),
    (
        "return 1, 2,\n",
        "SyntaxError: Unexpected ',' (line 1, column 12)",
    ),
    (
        "return (1, 2)\n",
        "SyntaxError: Expected ')' but found ',' (line 1, column 10)",
    ),
    (
        "def f():\n    return x = 1, 2\nf()\n",
        "SyntaxError: Unexpected ',' (line 2, column 19)",
    ),
    (
        "def f():\n    pair = [1, 2]\n    return a, b = pair\nf()\n",
        "SyntaxError: Unexpected ',' (line 3, column 15)",
    ),
    (
        "x = 1\ndef f():\n    return 1, x += 1\nf()\n",
        "SyntaxError: Unexpected ',' (line 3, column 15)",
    ),
    (
        "def f():\n    return 1, y := 2\nf()\n",
        "SyntaxError: Unexpected ':=' (line 2, column 20)",
    ),
    (
        "xs = [1]\ndef f(): return *xs, 1\nf()\n",
        "SyntaxError: Unexpected '*' (line 2, column 18)",
    ),
    (
        "xs = [1]\ndef f(): return ...xs, 1\nf()\n",
        "SyntaxError: Unexpected '.' (line 2, column 18)",
    ),
    (
        "xs = [1]\ndef f(): return 1, *xs\nf()\n",
        "SyntaxError: Unexpected '*' (line 2, column 21)",
    ),
    (
        "xs = [1]\ndef f(): return 1, ...xs\nf()\n",
        "SyntaxError: Unexpected '.' (line 2, column 21)",
    ),
    (
        "return , 1\n",
        "SyntaxError: Unexpected ',' (line 1, column 10)",
    ),
    (
        "return 1,, 2\n",
        "SyntaxError: Unexpected ',' (line 1, column 12)",
    ),
    (
        "def f():\n    return 1,\n    2\nf()\n",
        "SyntaxError: Unexpected ',' (line 2, column 13)",
    ),
    (
        "def f():\n    return 1\n    , 2\nf()\n",
        "SyntaxError: Unexpected ',' (line 3, column 7)",
    ),
    (
        "def f(x) => x, 1\n",
        "SyntaxError: Unexpected ',' (line 1, column 16)",
    ),
    (
        "f = x => x, 1\n",
        "SyntaxError: Unexpected ',' (line 1, column 13)",
    ),
    (
        "f = lambda x: x, 1\n",
        "SyntaxError: Unexpected ',' (line 1, column 18)",
    ),
    (
        "a, b = 1, 2\n",
        "SyntaxError: Unexpected ',' (line 1, column 4)",
    ),
    (
        "def f(c): return 1, 2 if c\nf(true)\n",
        "SyntaxError: Expected ':' but found end of line (line 1, column 26)",
    ),
    (
        "def f(xs): return 1, x for x in xs\nf([1])\n",
        "SyntaxError: Expected ':' but found end of line (line 1, column 33)",
    ),
    (
        "def f(): return (1, 2), 3\nf()\n",
        "SyntaxError: Expected ')' but found ',' (line 1, column 19)",
    ),
    (
        "def f(): return 1, (2, 3)\nf()\n",
        "SyntaxError: Expected ')' but found ',' (line 1, column 22)",
    ),
    (
        "return assert: 1, 1\n",
        "SyntaxError: Unexpected ':' (line 1, column 16)",
    ),
    (
        "def f(c):\n    if c: return 1, else: return 2\nf(true)\n",
        "SyntaxError: Unexpected keyword 'else' (line 2, column 25)",
    ),
    (
        "def f():\n    return 1,\n        2\nf()\n",
        "SyntaxError: Unexpected ',' (line 2, column 13)",
    ),
    (
        "def f(): return 1, def\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 20)",
    ),
    (
        "def f(): return 1, return 2\nf()\n",
        "SyntaxError: Unexpected keyword 'return' (line 1, column 27)",
    ),
    (
        "def f(): return a = 1, b = 2\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 24)",
    ),
    (
        "def f(): return 1, 2 = 3\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 20)",
    ),
    (
        "def f(): return 1, 2 else 3\nf()\n",
        "SyntaxError: Unexpected keyword 'else' (line 1, column 27)",
    ),
    (
        "x = 1\nreturn x, x = 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 11)",
    ),
    (
        "def f(): return 1, -\nf()\n",
        "SyntaxError: Unexpected end of line (line 2, column 1)",
    ),
    (
        "def f(): return 1 2, 3\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 22)",
    ),
    (
        "def f(): return 1, 2 3, 4\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 25)",
    ),
    (
        "def f(): return 1, (2\nf()\n",
        "SyntaxError: Expected ')' but found identifier 'f' (line 2, column 1)",
    ),
    (
        "def f(): return 1, [2\nf()\n",
        "SyntaxError: Expected ']' but found end of input (line 3, column 1)",
    ),
    (
        "def f():\n    return 1, 2\\\n    , 3\nf()\n",
        "SyntaxError: Unexpected character '\\' (line 2, column 16)",
    ),
    (
        "def f(): return 1, ghost.x = 2\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 20)",
    ),
    (
        "def f(): return 1, x++\nf()\n",
        "SyntaxError: Unexpected end of line (line 2, column 1)",
    ),
    (
        "def f(): return 1, throw \"t\"\nf()\n",
        "SyntaxError: Unexpected keyword 'throw' (line 1, column 26)",
    ),
    (
        "def f(): return throw \"t\", 1\nf()\n",
        "SyntaxError: Unexpected keyword 'throw' (line 1, column 23)",
    ),
    (
        "y = 0\nreturn 1, y := 2\n",
        "SyntaxError: Unexpected ':=' (line 2, column 16)",
    ),
    (
        "return 1, (2, 3)\n",
        "SyntaxError: Expected ')' but found ',' (line 1, column 13)",
    ),
    (
        "return 1, else\n",
        "SyntaxError: Unexpected ',' (line 1, column 11)",
    ),
    (
        "return 1 2, 3\n",
        "SyntaxError: Unexpected ',' (line 1, column 13)",
    ),
    (
        "def f(): return 1,;\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 19)",
    ),
    (
        "f = () -> { return 1, }\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 23)",
    ),
    (
        "def f():\n    return 1,",
        "SyntaxError: Unexpected ',' (line 2, column 14)",
    ),
    (
        "def f():\n    return 1, 2,",
        "SyntaxError: Unexpected ',' (line 2, column 17)",
    ),
    (
        "def f(): return 1,; 2\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 19)",
    ),
    (
        "def f(): return 1, 2,; 3\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 22)",
    ),
    (
        "h = () -> { return 1, 2, }\nh()\n",
        "SyntaxError: Unexpected ',' (line 1, column 26)",
    ),
    (
        "return 1, 2,",
        "SyntaxError: Unexpected ',' (line 1, column 13)",
    ),
    (
        "def f(): return 1, (x = 2)\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 20)",
    ),
    (
        "x = 0\ndef f(): return 1, (x += 2)\nf()\n",
        "SyntaxError: Unexpected ',' (line 2, column 20)",
    ),
    (
        "def f(): return (x = 2), 1\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 26)",
    ),
    (
        "def f(): return x = 2, 1\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 24)",
    ),
    (
        "x = 0\ndef f(): return 1, x ??= 2\nf()\n",
        "SyntaxError: Unexpected '=' (line 2, column 26)",
    ),
    (
        "x = 0\ndef f(): return 1, x &&= 2\nf()\n",
        "SyntaxError: Unexpected ',' (line 2, column 20)",
    ),
    (
        "def f(): return 1, f\"{1, 2}\"\nf()\n",
        "SyntaxError: Unexpected ',' in f-string expression (line 1, column 24)",
    ),
    (
        "x = 0\ndef f(): return 1, x ??:= 2\nf()\n",
        "SyntaxError: Unexpected ':=' (line 2, column 27)",
    ),
    (
        "x = 0\ndef f(): return 1, x &&:= 2\nf()\n",
        "SyntaxError: Unexpected ':=' (line 2, column 27)",
    ),
    (
        "def f(): return 1, x = 2 if true else 3\nf()\n",
        "SyntaxError: Unexpected ',' (line 1, column 20)",
    ),
    (
        "o = {}\ndef f(): return 1, o.a = 2\nf()\n",
        "SyntaxError: Unexpected ',' (line 2, column 20)",
    ),
    (
        "o = {}\ndef f(): return 1, (o.a) = 2\nf()\n",
        "SyntaxError: Unexpected ',' (line 2, column 20)",
    ),
    (
        "def f(): return 1, x is 2\nf()\n",
        "ReferenceError: is is not defined (line 1, column 22)",
    ),
    (
        "def f(): return 1, 2 |> why\nf()\n",
        "TypeError: Cannot explain 2 (line 2, column 1)",
    ),
    (
        "def f(): return 1, ++x\nf()\n",
        "ReferenceError: x is not defined (line 2, column 1)",
    ),
];

fn documents() -> [Vec<common::Case>; 4] {
    [
        common::cases(include_str!("../nucleoid.spec.md")),
        common::cases(include_str!("reference.md")),
        common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
    ]
}

fn own_titles() -> impl Iterator<Item = &'static str> {
    SPEC_TITLES
        .into_iter()
        .chain([REFERENCE_TITLE, README_TITLE, EXAMPLES_TITLE])
}

fn spanned(source: &str) -> Vec<Spanned> {
    tokenize(source).unwrap_or_default()
}

fn opens_group(tokens: &[Spanned]) -> bool {
    matches!(tokens, [comma, binder, keyword, ..]
        if comma.token == Token::Comma
            && matches!(binder.token, Token::Identifier(_))
            && keyword.token == Token::Keyword(Keyword::In))
}

fn ends_statement(tokens: &[Spanned]) -> bool {
    match tokens {
        [first, second, ..] if first.token == Token::Keyword(Keyword::Else) => {
            matches!(second.token, Token::Colon | Token::Keyword(Keyword::If))
        }
        [first, ..] => match &first.token {
            Token::Newline
            | Token::Semicolon
            | Token::Indent
            | Token::Dedent
            | Token::Eof
            | Token::Keyword(Keyword::Catch) => true,
            Token::Identifier(word) => {
                ["assert", "finally", "except", "elif"].contains(&word.as_str())
            }
            _ => false,
        },
        [] => true,
    }
}

fn separates_values(tokens: &[Spanned]) -> bool {
    let mut depth = 0usize;
    let mut parameters = false;
    for (index, spanned) in tokens.iter().enumerate() {
        match &spanned.token {
            Token::LeftParen | Token::LeftBracket | Token::LeftBrace => depth += 1,
            Token::RightParen | Token::RightBracket | Token::RightBrace if depth == 0 => {
                return false;
            }
            Token::RightParen | Token::RightBracket | Token::RightBrace => depth -= 1,
            Token::Identifier(word) if depth == 0 && word == "lambda" => parameters = true,
            Token::Colon if depth == 0 => parameters = false,
            Token::Comma if depth == 0 && !parameters => return !opens_group(&tokens[index..]),
            _ if depth == 0 && ends_statement(&tokens[index..]) => return false,
            _ => {}
        }
    }
    false
}

fn comma_returns(source: &str) -> usize {
    let tokens = spanned(source);
    tokens
        .iter()
        .enumerate()
        .filter(|(index, spanned)| {
            spanned.token == Token::Keyword(Keyword::Return)
                && separates_values(&tokens[index + 1..])
        })
        .count()
}

fn lexer_tokens(source: &str) -> usize {
    spanned(source.trim())
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    let value = runtime.run(source).map_err(|error| error.to_string())?;
    let json = runtime
        .serialize_json(&value)
        .map_err(|error| error.to_string())?;
    serde_json::from_str(&json).map_err(|error| error.to_string())
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn evaluate(source: &str) -> serde_json::Value {
    outcome(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn failure(source: &str) -> String {
    outcome(source).expect_err(source)
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap()
}

fn find(title: &str) -> common::Case {
    documents()
        .into_iter()
        .flatten()
        .find(|case| case.title == title)
        .unwrap_or_else(|| panic!("{title} is in its document"))
}

fn located(error: &str) -> (String, Option<usize>) {
    match error.rsplit_once(", column ") {
        Some((head, column)) => (head.to_string(), column.trim_end_matches(')').parse().ok()),
        None => (error.to_string(), None),
    }
}

fn without_ids(text: &str) -> String {
    let mut kept = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("obj:") {
        kept.push_str(&rest[..at + 4]);
        rest = rest[at + 4..].trim_start_matches(|character: char| character.is_ascii_digit());
        kept.push('#');
    }
    kept.push_str(rest);
    kept
}

fn anonymized(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::String(text) => serde_json::Value::String(without_ids(&text)),
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().map(anonymized).collect())
        }
        serde_json::Value::Object(entries) => serde_json::Value::Object(
            entries
                .into_iter()
                .map(|(key, entry)| (key, anonymized(entry)))
                .collect(),
        ),
        other => other,
    }
}

fn assert_same_failure(mine: &str, theirs: &str, context: &str) {
    let (mine_head, mine_column) = located(&without_ids(mine));
    let (theirs_head, theirs_column) = located(&without_ids(theirs));
    assert_eq!(mine_head, theirs_head, "{context}");
    if let (Some(mine_column), Some(theirs_column)) = (mine_column, theirs_column) {
        assert!(
            mine_column <= theirs_column && theirs_column <= mine_column + 2,
            "{context}: {mine} against {theirs}"
        );
    }
}

fn assert_same_outcome(comma: &str, bracketed: &str) {
    match (outcome(comma), outcome(bracketed)) {
        (Ok(mine), Ok(theirs)) => assert_eq!(anonymized(mine), anonymized(theirs), "{comma}"),
        (Err(mine), Err(theirs)) => assert_same_failure(&mine, &theirs, comma),
        (mine, theirs) => panic!("{comma}: {mine:?} against {theirs:?}"),
    }
}

fn written(context: &str, values: &str, bracketed: bool) -> String {
    let statement = if bracketed {
        format!("return [{values}]")
    } else {
        format!("return {values}")
    };
    format!("{PRELUDE}{}\n", context.replace("RETURN", &statement))
}

fn fits(context: &str, values: &str) -> bool {
    !(context.contains('`') && values.contains('`')
        || context.contains("f\"") && values.contains('"'))
}

#[test]
fn only_the_new_cases_return_comma_separated_values_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flatten() {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(comma_returns(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += comma_returns(&case.source);
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(count > 0, "{} asserts its behavior", case.title);
        returns += usize::from(case.expected.is_some());
        run_checked(case, count);
        assertions += count;
    }
    for title in own_titles() {
        let matching = documents
            .iter()
            .flatten()
            .filter(|case| case.title == title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    assert_eq!(written, WRITTEN_RETURNS);
    assert_eq!(assertions, NEW_ASSERTIONS);
    assert_eq!(returns, NEW_CASES);
    assert_eq!(cases, 1804);
}

#[test]
fn every_new_case_runs_as_its_accepted_counterpart() {
    let mut before = 0;
    let mut after = 0;
    for counterpart in &COUNTERPARTS {
        let case = find(counterpart.title);
        let mut spelled = case.source.clone();
        for (line, spelling) in counterpart.lines {
            assert_eq!(case.source.matches(line).count(), 1, "{line}");
            spelled = spelled.replace(line, spelling);
        }
        assert_eq!(comma_returns(&spelled), 0, "{}", case.title);
        let accepted = common::Case {
            title: case.title.clone(),
            source: spelled.clone(),
            expected: case.expected.clone(),
        };
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert_eq!(
            run_checked(&case, count),
            run_checked(&accepted, count),
            "{}",
            case.title
        );
        assert_eq!(lexer_tokens(&spelled), counterpart.before, "{}", case.title);
        assert_eq!(
            lexer_tokens(&case.source),
            counterpart.after,
            "{}",
            case.title
        );
        before += counterpart.before;
        after += counterpart.after;
    }
    assert_eq!((before, after), (521, 497));
}

#[test]
fn the_cases_stand_after_the_throw_expressions_and_before_the_f_strings() {
    let documents = documents();
    let placements: [(&[common::Case], &str, &str, &[&str]); 4] = [
        (
            &documents[0],
            "Nucleoid throws from a conditional in a lambda body that reads its parameter",
            "Nucleoid interpolates f-strings and keeps them live",
            &SPEC_TITLES,
        ),
        (
            &documents[1],
            "Nucleoid throws from the else branch of an expression bodied function",
            "Nucleoid interpolates f-strings and string templates",
            &[REFERENCE_TITLE],
        ),
        (
            &documents[2],
            "Throw expressions reject a parcel packing that has no fee",
            "F-strings and string templates keep a shop's price tags live",
            &[README_TITLE],
        ),
        (
            &documents[3],
            "Throw expressions keep empty shifts out of the hours total",
            "F-strings and string templates keep a weather report live",
            &[EXAMPLES_TITLE],
        ),
    ];
    for (cases, after, before, titles) in placements {
        let at = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title}"))
        };
        let mut previous = at(after);
        for title in titles {
            assert!(previous < at(title), "{title}");
            previous = at(title);
        }
        assert!(previous < at(before), "{before}");
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Comma-separated return values\n\n```\n")
        .expect("the language reference documents comma-separated return values");
    let (example, _) = section.split_once("```").unwrap();
    let case = find(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert!(reference.contains("[NUC 210](nuc-0210.md)"));
    assert!(reference.contains(
        "return expression, expression, ...     yield one new list of the values (NUC 210)"
    ));
    assert_eq!(case.expected.as_deref(), Some("2"));
}

#[test]
fn every_context_and_value_builds_and_runs_as_its_bracketed_twin() {
    let mut parsed = 0;
    let mut compared = 0;
    for context in CONTEXTS {
        for values in VALUES {
            if !fits(context, values) {
                continue;
            }
            let comma = written(context, values, false);
            let bracketed = written(context, values, true);
            let interpolated = context.contains("${") || context.contains("f\"");
            assert_eq!(comma_returns(&comma), usize::from(!interpolated), "{comma}");
            match (parse(&comma), parse(&bracketed)) {
                (Ok(mine), Ok(theirs)) => {
                    assert_eq!(format!("{mine:?}"), format!("{theirs:?}"), "{comma}");
                    assert_eq!(mine, theirs, "{comma}");
                    parsed += 1;
                }
                (Err(mine), Err(theirs)) => {
                    assert_same_failure(&mine.to_string(), &theirs.to_string(), &comma);
                }
                (mine, theirs) => panic!("{comma}: {mine:?} against {theirs:?}"),
            }
            assert_same_outcome(&comma, &bracketed);
            compared += 1;
        }
    }
    assert_eq!(compared, 807);
    assert_eq!(parsed, compared);
}

#[test]
fn the_values_are_evaluated_once_from_left_to_right_into_a_new_list() {
    assert_eq!(
        evaluate(
            "log = []\ndef f(): return log.push(\"a\"), log.push(\"b\"), log.length\n[f(), log]"
        ),
        json!([[1.0, 2.0, 2.0], ["a", "b"]])
    );
    assert_eq!(
        evaluate("def f(): return 1, 2\na = f()\nb = f()\na.push(3)\n[a.length, b.length, a == b]"),
        json!([3.0, 2.0, false])
    );
    assert_eq!(
        failure("def f(): return first, second\nf()"),
        "ReferenceError: first is not defined (line 2, column 1)"
    );
    assert_eq!(
        failure("first = 1\ndef f(): return first, second\nf()"),
        "ReferenceError: second is not defined (line 3, column 1)"
    );
    let mut mine = Runtime::new();
    let mut theirs = Runtime::new();
    for (source, spelling) in [
        (
            "log = []\ndef f(): return log.push(1), missing, log.push(2)",
            "log = []\ndef f(): return [log.push(1), missing, log.push(2)]",
        ),
        ("f()", "f()"),
        ("log", "log"),
    ] {
        assert_eq!(
            outcome_in(&mut mine, source),
            outcome_in(&mut theirs, spelling),
            "{source}"
        );
    }
}

#[test]
fn declarations_explanations_and_rollback_follow_the_bracketed_spelling() {
    let mut mine = Runtime::new();
    let mut theirs = Runtime::new();
    let steps = [
        (
            "o = {n: 3}\nif o.n > 10: throw \"over\"\ndef pair(k): return k, k * 2",
            Some("o = {n: 3}\nif o.n > 10: throw \"over\"\ndef pair(k): return [k, k * 2]"),
        ),
        ("r = pair(o.n)\nr", None),
        ("o.n = 4\nr", None),
        ("(why r)[0].rule", None),
        ("(affects o.n).map(x => x.node)", None),
        (
            "def bump(v): try: o.n = v; return true, o.n catch: return false, error",
            Some("def bump(v): try: o.n = v; return [true, o.n] catch: return [false, error]"),
        ),
        ("[bump(20), o.n, r]", None),
        ("[bump(6), o.n, r]", None),
        ("low, high = pair(o.n)\n[low, high]", None),
        ("o.n = 7\n[low, high, r]", None),
        ("(why low)[0].rule", None),
        ("(affects o.n).map(x => x.node)", None),
    ];
    for (source, spelling) in steps {
        assert_eq!(
            outcome_in(&mut mine, source),
            outcome_in(&mut theirs, spelling.unwrap_or(source)),
            "{source}"
        );
    }
    assert_eq!(
        outcome_in(&mut mine, "[low, high, r]").unwrap(),
        json!([7.0, 14.0, [7.0, 14.0]])
    );
    assert_eq!(
        outcome_in(&mut mine, "[bump(30), o.n]").unwrap(),
        json!([[false, "over"], 7.0])
    );
}

#[test]
fn destructuring_declarations_receive_the_values_and_stay_live() {
    let mut runtime = Runtime::new();
    let program = "def bounds(xs): return xs.reduce((a, b) => a < b ? a : b), xs.reduce((a, b) => a > b ? a : b)\nreadings = [4, 1, 7]\nlow, high = bounds(readings)\n[low, high]";
    assert_eq!(
        outcome_in(&mut runtime, program).unwrap(),
        json!([1.0, 7.0])
    );
    assert_eq!(
        outcome_in(
            &mut runtime,
            "readings.push(9)\nreadings.push(0)\n[low, high]"
        )
        .unwrap(),
        json!([0.0, 9.0])
    );
    assert_eq!(
        evaluate("def divide(a, b): return Math.floor(a / b), a % b\nq, r = divide(17, 5)\n[q, r]"),
        json!([3.0, 2.0])
    );
}

#[test]
fn every_kept_reading_keeps_its_accepted_result() {
    for (source, expected) in KEPT {
        let expected: serde_json::Value = serde_json::from_str(expected).unwrap();
        assert_eq!(evaluate(source), expected, "{source}");
    }
    assert_eq!(
        failure("x = 1\ndef f(): return x is 1\nf()\n"),
        "ReferenceError: is is not defined (line 2, column 19)"
    );
}

#[test]
fn malformed_forms_report_their_errors() {
    for (source, error) in MALFORMED {
        assert_eq!(failure(source), error, "{source}");
    }
}

#[test]
fn a_tie_keeps_the_accepted_error_and_a_further_error_replaces_it() {
    for (source, error) in [
        (
            "return 1,\n",
            "SyntaxError: Unexpected ',' (line 1, column 9)",
        ),
        (
            "x = 0\nreturn 1, x = 2\n",
            "SyntaxError: Unexpected ',' (line 2, column 11)",
        ),
        (
            "return 1, else\n",
            "SyntaxError: Unexpected ',' (line 1, column 11)",
        ),
        (
            "r = all x in [1], y in [2]: x < y\nreturn 1, else\n",
            "SyntaxError: Unexpected ',' (line 2, column 11)",
        ),
    ] {
        assert_eq!(failure(source), error, "{source}");
    }
    for (source, error) in [
        (
            "return 1, 2,\n",
            "SyntaxError: Unexpected ',' (line 1, column 12)",
        ),
        (
            "xs = []\nreturn 1, *xs\n",
            "SyntaxError: Unexpected '*' (line 2, column 12)",
        ),
        (
            "return 1, return 2\n",
            "SyntaxError: Unexpected keyword 'return' (line 1, column 18)",
        ),
    ] {
        assert_eq!(failure(source), error, "{source}");
    }
}

#[test]
fn the_return_run_reads_the_forms_of_every_earlier_run() {
    for (comma, bracketed, expected) in [
        (
            "o = {a: 1, b: 2}\ndef f(): return 1, o.{a, b}\nf()",
            "o = {a: 1, b: 2}\ndef f(): return [1, o.{a, b}]\nf()",
            json!([1.0, {"a": 1.0, "b": 2.0}]),
        ),
        (
            "def f(): return 1, all x in [1], y in [2]: x < y\nf()",
            "def f(): return [1, all x in [1], y in [2]: x < y]\nf()",
            json!([1.0, true]),
        ),
        (
            "def f(): return [1; 2], 3\nf()",
            "def f(): return [[1; 2], 3]\nf()",
            json!([[[1.0], [2.0]], 3.0]),
        ),
        (
            "xs = [1, 2, 3]\ndef f(): return most x in xs: x > 1, 0\nf()",
            "xs = [1, 2, 3]\ndef f(): return [most x in xs: x > 1, 0]\nf()",
            json!([true, 0.0]),
        ),
        (
            "x = null\ndef f(): try: return 1, x ?? throw \"none\" catch: return 0, error\nf()",
            "x = null\ndef f(): try: return [1, x ?? throw \"none\"] catch: return [0, error]\nf()",
            json!([0.0, "none"]),
        ),
        (
            "xs = [1, 2, 3]\ndef f(): return all x in xs if x > 1: x > 1, 0\nf()",
            "xs = [1, 2, 3]\ndef f(): return [all x in xs if x > 1: x > 1, 0]\nf()",
            json!([true, 0.0]),
        ),
        (
            "def f():\n    repeat 3 as i: if i == 1: return i, 1\nf()",
            "def f():\n    repeat 3 as i: if i == 1: return [i, 1]\nf()",
            json!([1.0, 1.0]),
        ),
        (
            "o = {k: 1}\ndef f(): return {**o, j: 2}, 0\nf()",
            "o = {k: 1}\ndef f(): return [{**o, j: 2}, 0]\nf()",
            json!([{"k": 1.0, "j": 2.0}, 0.0]),
        ),
        (
            "xs = [1, 2, 3]\ndef f(): return the x in xs: x > 2, 0\nf()",
            "xs = [1, 2, 3]\ndef f(): return [the x in xs: x > 2, 0]\nf()",
            json!([3.0, 0.0]),
        ),
        (
            "g = [[1, 2], [3, 4]]\ndef f(): return g[1, 0], g[:, 1]\nf()",
            "g = [[1, 2], [3, 4]]\ndef f(): return [g[1, 0], g[:, 1]]\nf()",
            json!([3.0, [2.0, 4.0]]),
        ),
        (
            "def f(): return ([u, w]) => u + w, 1\nf()[0]([2, 3])",
            "def f(): return [([u, w]) => u + w, 1]\nf()[0]([2, 3])",
            json!(5.0),
        ),
        (
            "xs = [1, 2, 3]\ndef f(): return exactly 1 x in xs: x > 2, none x in xs: x > 5\nf()",
            "xs = [1, 2, 3]\ndef f(): return [exactly 1 x in xs: x > 2, none x in xs: x > 5]\nf()",
            json!([true, true]),
        ),
        (
            "xs = [1, 2, 3]\ndef f(): return xs.filter(> 1), 0..<2\nf()",
            "xs = [1, 2, 3]\ndef f(): return [xs.filter(> 1), 0..<2]\nf()",
            json!([[2.0, 3.0], [0.0, 1.0]]),
        ),
    ] {
        assert_eq!(tree(comma), tree(bracketed), "{comma}");
        assert_eq!(evaluate(comma), expected, "{comma}");
        assert_eq!(evaluate(bracketed), expected, "{bracketed}");
    }
}

#[test]
fn no_line_break_stands_before_or_after_a_comma_between_values() {
    for (source, error) in [
        (
            "f = (g) -> g()\nf(function() {\n    return 1,\n    2\n})\n",
            "SyntaxError: Unexpected ',' (line 4, column 5)",
        ),
        (
            "f = (g) -> g()\nf(function() {\n    return 1\n    , 2\n})\n",
            "SyntaxError: Unexpected ',' (line 4, column 7)",
        ),
        (
            "f = (g) -> g()\nf(function() { return 1,\n2 })\n",
            "SyntaxError: Unexpected ',' (line 3, column 1)",
        ),
        (
            "def f():\n    return 1, /* c\n */ 2\nf()\n",
            "SyntaxError: Unexpected ',' (line 2, column 13)",
        ),
        (
            "def f():\n    return 1 /* c\n */, 2\nf()\n",
            "SyntaxError: Unexpected ',' (line 3, column 6)",
        ),
        (
            "x is 1\nwhile x < 2: x += 1\nf = (g) -> g()\nf(function() {\n    return 1\n    , 2\n})\n",
            "SyntaxError: Unexpected ',' (line 6, column 7)",
        ),
        (
            "x is 1\nwhile x < 2: x += 1\nf = (g) -> g()\nf(function() { return 1,\n2 })\n",
            "SyntaxError: Unexpected ',' (line 5, column 1)",
        ),
    ] {
        assert_eq!(failure(source), error, "{source}");
    }
    for (source, expected) in [
        (
            "def f():\n    return [1,\n    2], 3\nf()",
            json!([[1.0, 2.0], 3.0]),
        ),
        (
            "def f():\n    return 1, [2,\n    3]\nf()",
            json!([1.0, [2.0, 3.0]]),
        ),
        ("def f():\n    return (1\n    ), 2\nf()", json!([1.0, 2.0])),
        ("def f(): return \"a\nb\", 2\nf()", json!(["a\nb", 2.0])),
        (
            "f = (g) -> g()\nf(function() { return `a\nb`, 2 })",
            json!(["a\nb", 2.0]),
        ),
        (
            "x is 1\nwhile x < 2: x += 1\nf = (g) -> g()\nf(function() { return x, 2 })",
            json!([2.0, 2.0]),
        ),
        ("def f(): return 1, 2;\nf()", json!([1.0, 2.0])),
        ("def f(): return 1, 2 3\nf()", json!([1.0, 2.0])),
        ("return 1, 2 3", json!([1.0, 2.0])),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn assignments_are_never_values_but_stay_inside_a_values_own_brackets() {
    for (source, expected) in [
        ("def f(): return 1, [x = 2]\nf()", json!([1.0, [2.0]])),
        ("def f(): return 1, () -> x = 2\nf().length", json!(2.0)),
        ("def f(): return 1, {k: 2}\nf()", json!([1.0, {"k": 2.0}])),
        (
            "o = {n: 1}\ndef f(): return true, [o.n += 1]\n[f(), o.n]",
            json!([[true, [2.0]], 2.0]),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
    assert_eq!(
        failure("x = 0\ndef f(): return 1, x = 2\nf()"),
        "SyntaxError: Unexpected ',' (line 2, column 20)"
    );
    assert_eq!(
        evaluate("x = 0\ndef f(): return [1, x = 2]\n[f(), x]"),
        json!([[1.0, 2.0], 0.0])
    );
}

#[test]
fn a_bare_is_ends_a_value_and_a_parenthesized_is_compares() {
    assert_eq!(
        failure("x = 2\ndef f(): return 1, x is 2\n5"),
        "ReferenceError: is is not defined (line 2, column 22)"
    );
    assert_eq!(
        failure("x = 2\ndef f(): return [1, x] is 2\n5"),
        "ReferenceError: is is not defined (line 2, column 24)"
    );
    assert_eq!(
        evaluate("x = 2\ndef f():\n    return 1, x is 2\nf()"),
        json!([1.0, 2.0])
    );
    assert_eq!(
        evaluate("x = 2\ndef f():\n    return [1, x] is 2\nf()"),
        json!([1.0, 2.0])
    );
    assert_eq!(
        evaluate("x = 2\ndef f():\n    return 1, (x is 2)\nf()"),
        json!([1.0, true])
    );
    assert_eq!(
        evaluate("x = 2\ndef f():\n    return [1, x is 2]\nf()"),
        json!([1.0, true])
    );
}

#[test]
fn mustache_groups_never_read_comma_separated_values() {
    for (source, expected) in [
        (
            "\"{{(function() { return 1, 2 })()}}\"",
            "{{(function() { return 1, 2 })()}}",
        ),
        ("\"{{(function() { return [1, 2] })()}}\"", "[1,2]"),
        (
            "y = 3\n\"$y {{ (() -> { return y, y })() }}\"",
            "3 {{ (() -> { return y, y })() }}",
        ),
        ("y = 3\n\"$y {{ (() -> { return [y, y] })() }}\"", "3 [3,3]"),
    ] {
        assert_eq!(evaluate(source), json!(expected), "{source}");
    }
}

#[test]
fn parse_expression_reads_comma_returns_only_inside_function_bodies() {
    for (comma, bracketed) in [
        ("function() { return 1, 2 }", "function() { return [1, 2] }"),
        ("() -> { return a, b }", "() -> { return [a, b] }"),
        (
            "[(function() { return 1, 2 })(), 3]",
            "[(function() { return [1, 2] })(), 3]",
        ),
    ] {
        let mine = parse_expression(comma).unwrap();
        let theirs = parse_expression(bracketed).unwrap();
        assert_eq!(format!("{mine:?}"), format!("{theirs:?}"), "{comma}");
        assert_eq!(mine.to_string(), theirs.to_string(), "{comma}");
    }
    assert_eq!(
        parse_expression("return 1, 2").unwrap_err().to_string(),
        parse_expression("return [1, 2]").unwrap_err().to_string()
    );
    assert!(
        parse_expression("return 1, 2")
            .unwrap_err()
            .to_string()
            .starts_with("SyntaxError: Unexpected keyword 'return'")
    );
}

#[test]
fn each_value_nests_as_the_single_value_of_return_does() {
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| {
            let nest = |depth: usize| format!("{}2{}", "(".repeat(depth), ")".repeat(depth));
            for (shape, deepest) in [
                ("def f(): return 1, VALUE\nf()", 61),
                ("def f(): return [1, VALUE]\nf()", 60),
                ("def f(): return VALUE\nf()", 61),
                ("def f(): return VALUE, 1\nf()", 61),
                ("return 1, VALUE", 62),
                ("return [1, VALUE]", 61),
            ] {
                let fits = shape.replace("VALUE", &nest(deepest));
                assert!(parse(&fits).is_ok(), "{shape} {deepest}");
                let error = parse(&shape.replace("VALUE", &nest(deepest + 1)))
                    .unwrap_err()
                    .to_string();
                assert!(
                    error.starts_with("SyntaxError: Expressions are nested too deeply"),
                    "{shape}: {error}"
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn a_long_run_of_values_takes_no_nesting_level() {
    let values = ["1"; 3000].join(", ");
    assert_eq!(
        evaluate(&format!("def f(): return {values}\nf().length")),
        json!(3000.0)
    );
    assert_eq!(
        tree(&format!("return {values}")),
        tree(&format!("return [{values}]"))
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-comma-return-values-{label}-{}.nuc",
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

#[test]
fn files_graphs_and_checks_run_comma_returns_as_their_bracketed_twins() {
    let file = SourceFile::new("file");
    for (comma, bracketed) in [
        ("{ return 1, 2 }\n", "{ return [1, 2] }\n"),
        (
            "def f(): return 1, 2\nf()\n",
            "def f(): return [1, 2]\nf()\n",
        ),
        (
            "x = 1\nif x > 0: return x, 2\n",
            "x = 1\nif x > 0: return [x, 2]\n",
        ),
        (
            "def bounds(xs): return xs.min(), xs.max()\nreadings = [4, 1, 7]\nlow, high = bounds(readings)\nreadings.push(9)\n[low, high]\n",
            "def bounds(xs): return [xs.min(), xs.max()]\nreadings = [4, 1, 7]\nlow, high = bounds(readings)\nreadings.push(9)\n[low, high]\n",
        ),
        (
            "def f(): return 1, missing\nf()\n",
            "def f(): return [1, missing]\nf()\n",
        ),
        (
            "class C:\n    def m(): return this.a, 2\nC(a=1).m()\n",
            "class C:\n    def m(): return [this.a, 2]\nC(a=1).m()\n",
        ),
    ] {
        for options in [&[][..], &["--json"][..], &["--graph"][..], &["--check"][..]] {
            let mine = file.run(comma, options);
            let theirs = file.run(bracketed, options);
            assert_eq!(
                mine.status.code(),
                theirs.status.code(),
                "{comma} {options:?}"
            );
            assert_eq!(mine.stdout, theirs.stdout, "{comma} {options:?}");
            assert_eq!(mine.stderr, theirs.stderr, "{comma} {options:?}");
        }
    }
    let graph = String::from_utf8(file.run("{ return 1, 2 }\n", &["--graph"]).stdout).unwrap();
    assert!(graph.contains("  block(return [1,2]) [block]"), "{graph}");
    let checked = file.run("return 1, 2,\n", &["--check"]);
    assert!(!checked.status.success(), "{checked:?}");
    assert_eq!(
        String::from_utf8(checked.stderr).unwrap(),
        "SyntaxError: Unexpected ',' (line 1, column 12)\n"
    );
    assert!(file.run("return 1, 2\n", &["--check"]).status.success());
    assert_eq!(
        String::from_utf8(file.run("return 1, 2\n", &["--json"]).stdout).unwrap(),
        "[1.0,2.0]\n"
    );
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

fn session(source: &str, options: &[&str]) -> (String, String) {
    let output = repl(source, options);
    let stdout = String::from_utf8(output.stdout)
        .unwrap()
        .replace("\r\n", "\n");
    let shown: Vec<&str> = stdout.lines().skip(3).collect();
    let stderr = String::from_utf8(output.stderr)
        .unwrap()
        .replace("\r\n", "\n");
    (shown.join("\n"), stderr)
}

#[test]
fn repl_sessions_buffer_and_print_as_their_bracketed_twins_do() {
    for (comma, bracketed) in [
        (
            "def f():\n    return 1, 2\n\nf()\n",
            "def f():\n    return [1, 2]\n\nf()\n",
        ),
        ("return 1, 2\n", "return [1, 2]\n"),
        (
            "def f(a, b): return b, a\nf(1, 2)\n",
            "def f(a, b): return [b, a]\nf(1, 2)\n",
        ),
        (
            "x = 1\nif x > 0: return x, 2\nx\n",
            "x = 1\nif x > 0: return [x, 2]\nx\n",
        ),
        (
            "def f(c):\n    if c: return 1, 2\n    return 3, 4\n\n[f(true), f(false)]\n",
            "def f(c):\n    if c: return [1, 2]\n    return [3, 4]\n\n[f(true), f(false)]\n",
        ),
        (
            "low, high = (function() { return 1, 9 })()\n[low, high]\n",
            "low, high = (function() { return [1, 9] })()\n[low, high]\n",
        ),
    ] {
        for ending in ["\n", "\r\n"] {
            for options in [&["--plain"][..], &["--plain", "--json"][..]] {
                let mine = session(&format!("{comma}.exit\n").replace('\n', ending), options);
                let theirs = session(
                    &format!("{bracketed}.exit\n").replace('\n', ending),
                    options,
                );
                assert_eq!(mine, theirs, "{comma:?} {options:?} {ending:?}");
                assert!(mine.1.is_empty(), "{comma:?}: {}", mine.1);
            }
        }
    }
    assert_eq!(
        session("def f():\n    return 1, 2\n\nf()\n.exit\n", &["--plain"]),
        ("null\n1,2".to_string(), String::new())
    );
    for ending in ["\n", "\r\n"] {
        assert_eq!(
            session(&"return 1,\n2\n.exit\n".replace('\n', ending), &["--plain"]),
            (
                "2".to_string(),
                "SyntaxError: Unexpected ',' (line 1, column 9)\n".to_string()
            )
        );
        assert_eq!(
            session(
                &"def f():\n    return 1,\n    2\n\nf()\n.exit\n".replace('\n', ending),
                &["--plain"]
            ),
            (
                String::new(),
                "SyntaxError: Unexpected ',' (line 2, column 13)\nReferenceError: f is not defined (line 1, column 1)\n"
                    .to_string()
            )
        );
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.210.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-210-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(comma_returns(&record.code) > 0, "{}", record.id);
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
}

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
    "Nucleoid assigns comma separated values as one list and keeps the declaration live",
    "Nucleoid assigns comma separated values to a class level property and to one instance",
    "Nucleoid assigns comma separated values in a one line try suite and rolls back the failed assignment",
];
const REFERENCE_TITLE: &str = "Nucleoid assigns comma separated values as one list";
const FEATURES_TITLE: &str = "Comma-separated assignment values keep a rounded map position live";
const EXAMPLES_TITLE: &str = "Comma-separated assignment values keep a delivery route's stops live";
const NEW_CASES: usize = 6;
const NEW_ASSERTIONS: usize = 6;
const WRITTEN_ASSIGNMENTS: usize = 12;
const LATER_VALUE: &str = "SyntaxError: Unexpected ',' (line 1, column 8)";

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
        lines: &[
            ("start = 9, 0", "start = [9, 0]"),
            ("stop = 17, 30", "stop = [17, 30]"),
            ("shift = start, stop", "shift = [start, stop]"),
            ("stop = 18, 0", "stop = [18, 0]"),
        ],
        before: 51,
        after: 43,
    },
    Counterpart {
        title: SPEC_TITLES[1],
        lines: &[
            (
                "$Cup.sizes = small, small * 1.5, 20",
                "$Cup.sizes = [small, small * 1.5, 20]",
            ),
            ("latte.sizes = 6, small", "latte.sizes = [6, small]"),
        ],
        before: 64,
        after: 60,
    },
    Counterpart {
        title: SPEC_TITLES[2],
        lines: &[
            ("slot = 9, 11", "slot = [9, 11]"),
            ("slot = 14, 13", "slot = [14, 13]"),
            ("slot = 14, 16", "slot = [14, 16]"),
        ],
        before: 60,
        after: 54,
    },
    Counterpart {
        title: REFERENCE_TITLE,
        lines: &[("size = width, width * 2", "size = [width, width * 2]")],
        before: 29,
        after: 27,
    },
    Counterpart {
        title: FEATURES_TITLE,
        lines: &[(
            "fix = Math.round(lat), Math.round(lon)",
            "fix = [Math.round(lat), Math.round(lon)]",
        )],
        before: 41,
        after: 39,
    },
    Counterpart {
        title: EXAMPLES_TITLE,
        lines: &[("route = depot, shop, depot", "route = [depot, shop, depot]")],
        before: 46,
        after: 44,
    },
];

const PRELUDE: &str = "a = 1\nb = \"s\"\nxs = [1, 2, 3]\no = {k: 2, j: 3}\nclass P\np = P(v=3)\ng = [[1, 2], [3, 4]]\n";

const CONTEXTS: [&str; 37] = [
    "ASSIGN\nt",
    "z = 0; ASSIGN\nt",
    "ASSIGN; z = 1\nt",
    "if true: ASSIGN\nt",
    "if true:\n    ASSIGN\nt",
    "if false: z = 0\nelse: ASSIGN\nt",
    "if true: ASSIGN else: z = 0\nt",
    "if false: z = 0 else: ASSIGN\nt",
    "if false: z = 0 else if true: ASSIGN else: z = 1\nt",
    "for i in [1]: ASSIGN\nt",
    "for i in [1]:\n    ASSIGN\nt",
    "repeat 1 as i: ASSIGN\nt",
    "k = 0\nwhile k < 1:\n    k += 1\n    ASSIGN\nt",
    "try: ASSIGN catch: z = 0\nt",
    "try:\n    ASSIGN\ncatch:\n    z = 0\nt",
    "try: throw \"e\" catch: ASSIGN\nt",
    "try: throw \"e\" except: ASSIGN\nt",
    "try: throw \"e\" except Exception as e: ASSIGN\nt",
    "try: z = 0 catch: z = 1\nfinally: ASSIGN\nt",
    "try:\n    z = 0\ncatch:\n    z = 1\nfinally:\n    ASSIGN\nt",
    "suppose a = 5: ASSIGN",
    "def f():\n    ASSIGN\n    return t\nf()",
    "def f(): ASSIGN\nf()",
    "def f(c):\n    if c: ASSIGN\n    return t\nf(true)",
    "class C:\n    def m():\n        ASSIGN\n        return t\nC().m()",
    "class C:\n    def m(): ASSIGN\nC().m()",
    "class C:\n    ASSIGN\nC().t",
    "h = function() { ASSIGN; return t }\nh()",
    "h = () -> { ASSIGN; return t }\nh()",
    "h = () => { ASSIGN; return t }\nh()",
    "h = function() {\n    ASSIGN\n    return t\n}\nh()",
    "{ ASSIGN }\nt",
    "{ ASSIGN; z = 1 }\nt",
    "s = `${(() -> { ASSIGN; return t })()}`\ns",
    "f\"{(() -> { ASSIGN; return t })()}\"",
    "s = \"x ${(() -> { ASSIGN; return t })()} y\"\ns",
    "def f():\n    def h():\n        ASSIGN\n        return t\n    return h()\nf()",
];

const VALUES: [&str; 26] = [
    "a, b",
    "1, \"t\", true, null",
    "xs.indexOf(2), Math.max(1, 2)",
    "o.k, p.v, xs[0]",
    "xs[1:], [1, 2], {u: 1, w: 2}",
    "o.{k, j}, [1; 2]",
    "`t${a}`, f\"{a}\"",
    "missing, 1",
    "1, missing",
    "P(v=1), p",
    "0..<3, 1",
    "g[1, 0], g[0][1]",
    "xs.filter(> 1), 2",
    "{**o}, 1",
    "1, 2, 3, 4, 5",
    "[1, 2].map(x -> x * 2), {k: [1, {m: 2}]}",
    "new P(v=2).v, typeof a",
    "-a, !true, not false",
    "xs.length > 2 and a < 2, a == 1",
    "a, (a is 1)",
    "a + 1, a * 2 - 1, a ** 2",
    "[x * 2 for x in xs], 1",
    "(a ?? 0) + 1, (x -> x)(2)",
    "{u: a ?? 1}, [true || false]",
    "a, a, a",
    "xs.map(v -> v + 1), xs.reduce((s, v) => s + v, 0)",
];

const TARGETS: [&str; 10] = [
    "t = VALUES\nt",
    "o.t = VALUES\no.t",
    "q = {r: {}}\nq.r.t = VALUES\nq.r.t",
    "p.t = VALUES\np.t",
    "$P.t = VALUES\np.t",
    "$P.t = VALUES\nP(v=9).t",
    "class C:\n    def m():\n        this.t = VALUES\n        return this.t\nC().m()",
    "class C:\n    def m():\n        self.t = VALUES\n        return self.t\nC().m()",
    "class C:\n    def m(): this.t = VALUES\nc = C()\nc.m()\nc.t",
    "if $P.v > 0:\n    .t = VALUES\np.t",
];

const TARGET_VALUES: [&str; 9] = [
    "a, b",
    "1, \"t\", true, null",
    "o.k, xs[0]",
    "missing, 1",
    "1, 2, 3, 4, 5",
    "a + 1, a * 2 - 1",
    "[x * 2 for x in xs], 1",
    "xs.length > 2 and a < 2, a == 1",
    "a, (a is 1)",
];

const RUN_ON_PRELUDE: &str =
    "def oops(m): throw m\nxs = [1, 2, 3]\nn = null\nb = 2\nc = true\nd = false\ny = 0\n";

const RUN_ON: [(&str, &str); 29] = [
    ("y = 2", "SyntaxError: Unexpected ',' (line 1, column 12)"),
    ("v -> v", "SyntaxError: Unexpected ',' (line 1, column 13)"),
    ("v => v", "SyntaxError: Unexpected ',' (line 1, column 13)"),
    (
        "lambda v: v",
        "SyntaxError: Unexpected ',' (line 1, column 18)",
    ),
    (
        "function(v) { return v }",
        "SyntaxError: Unexpected ',' (line 1, column 31)",
    ),
    (
        "throw \"t\"",
        "SyntaxError: Unexpected keyword 'throw' (line 1, column 11)",
    ),
    (
        "all v in xs: v > 0",
        "SyntaxError: Unexpected ',' (line 1, column 25)",
    ),
    (
        "every v in xs: v > 0",
        "SyntaxError: Unexpected ',' (line 1, column 27)",
    ),
    (
        "any v in xs: v > 2",
        "SyntaxError: Unexpected ',' (line 1, column 25)",
    ),
    (
        "exactly 1 v in xs: v > 2",
        "SyntaxError: Unexpected ',' (line 1, column 31)",
    ),
    (
        "at least 2 v in xs: v > 1",
        "SyntaxError: Unexpected ',' (line 1, column 32)",
    ),
    (
        "at most 1 v in xs: v > 2",
        "SyntaxError: Unexpected ',' (line 1, column 31)",
    ),
    (
        "at least 50% v in xs: v > 1",
        "SyntaxError: Unexpected ',' (line 1, column 34)",
    ),
    (
        "none v in xs: v > 5",
        "SyntaxError: Unexpected ',' (line 1, column 26)",
    ),
    (
        "the v in xs: v > 2",
        "SyntaxError: Unexpected ',' (line 1, column 25)",
    ),
    (
        "most v in xs: v > 1",
        "SyntaxError: Unexpected ',' (line 1, column 26)",
    ),
    (
        "all distinct v in xs: v",
        "SyntaxError: Unexpected ',' (line 1, column 30)",
    ),
    (
        "all v in xs if v > 1: v > 0",
        "SyntaxError: Unexpected ',' (line 1, column 34)",
    ),
    (
        "all v in xs, w in xs: v <= w + 2",
        "SyntaxError: Unexpected ',' (line 1, column 39)",
    ),
    (
        "those v in xs: v > 1",
        "SyntaxError: Unexpected ',' (line 1, column 27)",
    ),
    (
        "c ? 1 : 2",
        "SyntaxError: Unexpected ',' (line 1, column 16)",
    ),
    (
        "1 if c else 2",
        "SyntaxError: Unexpected ',' (line 1, column 20)",
    ),
    ("n ?? b", "SyntaxError: Unexpected ',' (line 1, column 13)"),
    ("d || c", "SyntaxError: Unexpected ',' (line 1, column 13)"),
    ("d or c", "SyntaxError: Unexpected ',' (line 1, column 13)"),
    (
        "(n ?? b)",
        "SyntaxError: Unexpected ',' (line 1, column 15)",
    ),
    (
        "1 + (n ?? b)",
        "SyntaxError: Unexpected ',' (line 1, column 19)",
    ),
    (
        "c and (d or c)",
        "SyntaxError: Unexpected ',' (line 1, column 21)",
    ),
    (
        "-(c ? 1 : 2)",
        "SyntaxError: Unexpected ',' (line 1, column 19)",
    ),
];

const THROW_POSITIONS: [&str; 11] = [
    "n ?? THROW",
    "d || THROW",
    "d or THROW",
    "c ? THROW : 1",
    "c ? 1 : THROW",
    "1 if c else THROW",
    "v -> THROW",
    "v => THROW",
    "lambda: THROW",
    "() -> THROW",
    "(v, w) => THROW",
];

const KEPT: [(&str, &str); 35] = [
    (
        "lambda = 4\nx = lambda assert: lambda, 4\nassert(x, 4)\nx\n",
        "4.0",
    ),
    ("f = lambda a, b: a + b\nf(1, 2)\n", "3.0"),
    (
        "xs = [1, 2]\nok = all a in xs, b in xs: a <= b + 1\nok\n",
        "true",
    ),
    ("a, b = [1, 2]\n[b, a]\n", "[2.0,1.0]"),
    ("x = Math.max(1, 2)\nx\n", "2.0"),
    ("x = {a: 1, b: 2}\nx\n", "{\"a\":1.0,\"b\":2.0}"),
    (
        "o = {a: 1, b: 2}\nx = o.{a, b}\nx\n",
        "{\"a\":1.0,\"b\":2.0}",
    ),
    ("x = 1 # , 2\nx\n", "1.0"),
    ("x = \"1, 2\"\nx\n", "\"1, 2\""),
    ("x = [1, 2; 3, 4]\nx\n", "[[1.0,2.0],[3.0,4.0]]"),
    ("g = [[1, 2], [3, 4]]\nx = g[1, 0]\nx\n", "3.0"),
    ("class P(this.a, this.b)\nx = P(1, 2)\nx.b\n", "2.0"),
    ("x = (a, b) -> a + b\nx(1, 2)\n", "3.0"),
    ("x = [y for y in [1, 2]]\nx\n", "[1.0,2.0]"),
    ("x = `${1}, ${2}`\nx\n", "\"1, 2\""),
    ("y = 1\nx = \"{{ y }}, {{ y }}\"\nx\n", "\"1, 1\""),
    ("x = f\"{1}, {2}\"\nx\n", "\"1, 2\""),
    ("x = [1,\n2]\nx\n", "[1.0,2.0]"),
    ("x = function(a, b) { return a }\nx(1, 2)\n", "1.0"),
    ("def f(a, b = 2): return a + b\nf(1)\n", "3.0"),
    (
        "xs = [3, 1]\nx = xs.sort((a, b) => a - b)\nx\n",
        "[1.0,3.0]",
    ),
    ("x = 1; y = 2\n[x, y]\n", "[1.0,2.0]"),
    ("s = \"x {{ y = 1, 2 }} y\"\ns\n", "\"x {{ y = 1, 2 }} y\""),
    ("def f(): return 1, 2\nx = f()\nx\n", "[1.0,2.0]"),
    ("x = 1 if true else 2\nx\n", "1.0"),
    ("{x, y} = {x: 1, y: 2}\n[x, y]\n", "[1.0,2.0]"),
    ("x = 2\ny = 1 3\n[x, y]\n", "[2.0,1.0]"),
    ("a = 1 b = 2\n[a, b]\n", "[1.0,2.0]"),
    ("x = [1, 2 if true]\nx\n", "[1.0,2.0]"),
    ("x = [y = 2, 3]\n[x, y]\n", "[[2.0,3.0],2.0]"),
    ("x = 1\nx is 1\nx\n", "1.0"),
    ("t = 1\n\"{{ t = 1, 2 }}\"\n", "\"{{ t = 1, 2 }}\""),
    ("x = 1\nreturn x, 2\n", "[1.0,2.0]"),
    (
        "class C\n$C.w = 1\nif $C.w > 0:\n    .k = 2\nC().k\n",
        "2.0",
    ),
    ("x = {k: 1, j: 2}.k\nx\n", "1.0"),
];

const MALFORMED: [(&str, &str); 59] = [
    ("x = 1,\n", "SyntaxError: Unexpected ',' (line 1, column 6)"),
    ("x = 1,", "SyntaxError: Unexpected ',' (line 1, column 7)"),
    (
        "x = 1, 2,\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "x = (1, 2)\n",
        "SyntaxError: Expected ')' but found ',' (line 1, column 7)",
    ),
    (
        "x = 1,\n2\n",
        "SyntaxError: Unexpected ',' (line 1, column 6)",
    ),
    (
        "x = 1\n, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 3)",
    ),
    (
        "x = 1, /* c\n */ 2\n",
        "SyntaxError: Unexpected ',' (line 1, column 6)",
    ),
    (
        "x = 1 /* c\n */, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 6)",
    ),
    (
        "xs = [1]\nx = *xs, 1\n",
        "SyntaxError: Unexpected '*' (line 2, column 6)",
    ),
    (
        "xs = [1]\nx = ...xs, 1\n",
        "SyntaxError: Unexpected '.' (line 2, column 6)",
    ),
    (
        "xs = [1]\nx = 1, *xs\n",
        "SyntaxError: Unexpected ',' (line 2, column 8)",
    ),
    (
        "xs = [1]\nx = 1, ...xs\n",
        "SyntaxError: Unexpected ',' (line 2, column 8)",
    ),
    (
        "x = 1, (2, 3)\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "x = 1, ...[2]\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "x = Math.min(...[3, 1]), 2\nx\n",
        "SyntaxError: Unexpected '.' (line 1, column 15)",
    ),
    (
        "xs = [0]\nxs[0] = 1, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 12)",
    ),
    (
        "o = {}\no[\"k\"] = 1, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 13)",
    ),
    (
        "class C\nC().k = 1, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 12)",
    ),
    (
        "x = 0\nx += 1, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 9)",
    ),
    (
        "x = 0\nx -= 1, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 9)",
    ),
    (
        "x = 0\nx *= 1, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 9)",
    ),
    (
        "x = 0\nx **= 1, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 10)",
    ),
    (
        "x = 0\nx /= 1, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 9)",
    ),
    (
        "x = 0\nx %= 1, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 9)",
    ),
    (
        "x = true\nx &&= 1, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 10)",
    ),
    (
        "x = false\nx ||= 1, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 10)",
    ),
    (
        "x := 1, 2\n",
        "SyntaxError: Unexpected ',' (line 1, column 9)",
    ),
    (
        "x ??:= 1, 2\n",
        "SyntaxError: Unexpected ',' (line 1, column 11)",
    ),
    (
        "x &&:= 1, 2\n",
        "SyntaxError: Unexpected ',' (line 1, column 11)",
    ),
    (
        "size is 1, 2\n",
        "SyntaxError: Unexpected ',' (line 1, column 12)",
    ),
    (
        "a, b = 1, 2\n",
        "SyntaxError: Unexpected ',' (line 1, column 4)",
    ),
    (
        "x = 1\ny = 2\nx, y = y, x\n",
        "SyntaxError: Unexpected ',' (line 3, column 4)",
    ),
    (
        "x = 1, 2 y = 3\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "x = 1, 2 3\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "x = 1, 2 except\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "except = 5\nx = 1, 2 except\n",
        "SyntaxError: Unexpected ',' (line 2, column 8)",
    ),
    (
        "x = 1, 2 finally\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "x = 1, 2 catch\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "x = 1, 2 else\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "c = true\nx = 2, 3 if c: 4\n",
        "SyntaxError: Unexpected ',' (line 2, column 8)",
    ),
    (
        "x = 1, 2 if true\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "x = 1, 2 if true else 3\nx\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "x = 1, 2 assert: x, [1, 2]\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "a = 1\nb = 1\nx = 1, a is b\n",
        "SyntaxError: Unexpected ',' (line 3, column 8)",
    ),
    (
        "x = 1, return 2\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "x = 1, def\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "x = 1,, 2\n",
        "SyntaxError: Unexpected ',' (line 1, column 7)",
    ),
    (
        "x = , 1\n",
        "SyntaxError: Unexpected ',' (line 1, column 7)",
    ),
    (
        "x = 1, 2 = 3\n",
        "SyntaxError: Unexpected ',' (line 1, column 8)",
    ),
    (
        "def f():\n    return x = 1, 2\nf()\n",
        "SyntaxError: Unexpected ',' (line 2, column 19)",
    ),
    (
        "y = 0\nx = y = 1, 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 12)",
    ),
    (
        "y = 0\nx = 1, y = 2\n",
        "SyntaxError: Unexpected ',' (line 2, column 8)",
    ),
    (
        "try: x = 1, 2 finally: x = 0\n",
        "SyntaxError: Expected 'catch' after 'try' (line 1, column 11)",
    ),
    (
        "try:\n    x = 1, 2\nfinally:\n    y = 3, 4\n",
        "SyntaxError: Unexpected ',' (line 2, column 12)",
    ),
    (
        "if true: x = 1, 2\nelif false: x = 3\n",
        "SyntaxError: Unexpected ',' (line 1, column 17)",
    ),
    (
        "f = (g) -> g()\nf(function() {\n    t = 1,\n    2\n    return t\n})\n",
        "SyntaxError: Unexpected ',' (line 4, column 5)",
    ),
    (
        "f = (g) -> g()\nf(function() {\n    t = 1\n    , 2\n    return t\n})\n",
        "SyntaxError: Unexpected ',' (line 4, column 7)",
    ),
    (
        "x = enum Status: A, B\n",
        "SyntaxError: Unexpected ':' (line 1, column 18)",
    ),
    (
        "{x = 1, y} = p\n",
        "SyntaxError: Unexpected ',' (line 1, column 9)",
    ),
];

const LAYOUT: [(&str, &str, &str); 24] = [
    (
        "x = 1, 2; y = 3\n[x, y]",
        "x = [1, 2]; y = 3\n[x, y]",
        "[[1.0,2.0],3.0]",
    ),
    (
        "a = 1 b = 2, 3\n[a, b]",
        "a = 1 b = [2, 3]\n[a, b]",
        "[1.0,[2.0,3.0]]",
    ),
    (
        "x = [1,\n2], 3\nx",
        "x = [[1,\n2], 3]\nx",
        "[[1.0,2.0],3.0]",
    ),
    (
        "x = 1, [2,\n3]\nx",
        "x = [1, [2,\n3]]\nx",
        "[1.0,[2.0,3.0]]",
    ),
    ("x = (1\n), 2\nx", "x = [(1\n), 2]\nx", "[1.0,2.0]"),
    (
        "x = \"a\nb\", 2\nx",
        "x = [\"a\nb\", 2]\nx",
        "[\"a\\nb\",2.0]",
    ),
    ("x = 1, 2;\nx", "x = [1, 2];\nx", "[1.0,2.0]"),
    (
        "try: x = 1, 2 catch: x = 0\nx",
        "try: x = [1, 2] catch: x = 0\nx",
        "[1.0,2.0]",
    ),
    (
        "try: throw \"e\" catch: x = 1, 2\nx",
        "try: throw \"e\" catch: x = [1, 2]\nx",
        "[1.0,2.0]",
    ),
    (
        "if false: x = 1, 2 else: x = 3, 4\nx",
        "if false: x = [1, 2] else: x = [3, 4]\nx",
        "[3.0,4.0]",
    ),
    (
        "c = false\nif c: x = 1, 2 else if true: x = 3, 4 else: x = 0\nx",
        "c = false\nif c: x = [1, 2] else if true: x = [3, 4] else: x = 0\nx",
        "[3.0,4.0]",
    ),
    (
        "try: x = 1, 2 except: x = 0\nx",
        "try: x = [1, 2] except: x = 0\nx",
        "[1.0,2.0]",
    ),
    (
        "try: x = 1, 2 except Exception: x = 0\nx",
        "try: x = [1, 2] except Exception: x = 0\nx",
        "[1.0,2.0]",
    ),
    (
        "try: throw \"e\" except Exception as e: x = e, 2\nx",
        "try: throw \"e\" except Exception as e: x = [e, 2]\nx",
        "[\"e\",2.0]",
    ),
    (
        "x = 1, (true is true)\nx",
        "x = [1, (true is true)]\nx",
        "[1.0,true]",
    ),
    ("{ x = 1, 2 }\nx", "{ x = [1, 2] }\nx", "[1.0,2.0]"),
    (
        "x = 1, 2 # note, 3\nx",
        "x = [1, 2] # note, 3\nx",
        "[1.0,2.0]",
    ),
    (
        "if true: x = 1, 2\nelse: x = 3, 4\nx",
        "if true: x = [1, 2]\nelse: x = [3, 4]\nx",
        "[1.0,2.0]",
    ),
    (
        "x = 1, 2; y = x, 3\ny",
        "x = [1, 2]; y = [x, 3]\ny",
        "[[1.0,2.0],3.0]",
    ),
    (
        "h = () -> { t = 1, 2; return t }\nh()",
        "h = () -> { t = [1, 2]; return t }\nh()",
        "[1.0,2.0]",
    ),
    (
        "class C\nC(k=1)\nif $C.k > 0:\n    .pair = .k, 2\nC(k=3).pair",
        "class C\nC(k=1)\nif $C.k > 0:\n    .pair = [.k, 2]\nC(k=3).pair",
        "[3.0,2.0]",
    ),
    (
        "class Cup\n$Cup.pair = .a, .b\nCup(a=1, b=2).pair",
        "class Cup\n$Cup.pair = [.a, .b]\nCup(a=1, b=2).pair",
        "[1.0,2.0]",
    ),
    (
        "class P:\n    def init(a):\n        this.pair = a, 2\nP(5).pair",
        "class P:\n    def init(a):\n        this.pair = [a, 2]\nP(5).pair",
        "[5.0,2.0]",
    ),
    (
        "t = 1, 2\n(why t)[0].rule",
        "t = [1, 2]\n(why t)[0].rule",
        "\"t = [1,2]\"",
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
        .chain([REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE])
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
        [first, ..] => match &first.token {
            Token::Newline
            | Token::Semicolon
            | Token::Indent
            | Token::Dedent
            | Token::Eof
            | Token::Keyword(Keyword::Catch | Keyword::Else) => true,
            Token::Identifier(word) => {
                ["assert", "enum", "except", "finally"].contains(&word.as_str())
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
            Token::Assign if depth == 0 => return false,
            _ if depth == 0 && ends_statement(&tokens[index..]) => return false,
            _ => {}
        }
    }
    false
}

fn names(token: &Token) -> bool {
    matches!(
        token,
        Token::Identifier(_) | Token::ClassRef(_) | Token::Keyword(Keyword::This)
    )
}

fn starts_statement(token: Option<&Token>) -> bool {
    matches!(
        token,
        None | Some(
            Token::Newline
                | Token::Semicolon
                | Token::Indent
                | Token::Dedent
                | Token::LeftBrace
                | Token::Colon
        )
    )
}

fn stands_as_statement(before: &[Spanned]) -> bool {
    let mut target = 0;
    for spanned in before.iter().rev() {
        let continues = if target % 2 == 0 {
            names(&spanned.token)
        } else {
            spanned.token == Token::Dot
        };
        if !continues {
            break;
        }
        target += 1;
    }
    let (head, _) = before.split_at(before.len() - target);
    target > 0 && starts_statement(head.last().map(|spanned| &spanned.token)) && !opens_enum(head)
}

fn opens_enum(head: &[Spanned]) -> bool {
    matches!(head, [.., keyword, name, colon]
        if keyword.token == Token::Identifier("enum".to_string())
            && matches!(name.token, Token::Identifier(_))
            && colon.token == Token::Colon)
}

fn comma_assignments(source: &str) -> usize {
    let tokens = spanned(source);
    let mut open = Vec::new();
    let mut count = 0;
    for (index, spanned) in tokens.iter().enumerate() {
        match &spanned.token {
            Token::LeftParen | Token::LeftBracket | Token::LeftBrace => {
                open.push(spanned.token.clone());
            }
            Token::RightParen | Token::RightBracket | Token::RightBrace => {
                open.pop();
            }
            Token::Assign => {
                let in_block = matches!(open.last(), None | Some(Token::LeftBrace));
                count += usize::from(
                    in_block
                        && stands_as_statement(&tokens[..index])
                        && separates_values(&tokens[index + 1..]),
                );
            }
            _ => {}
        }
    }
    count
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

fn syntax_error(source: &str) -> String {
    parse(source).expect_err(source).to_string()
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

fn assert_twins(comma: &str, bracketed: &str) -> bool {
    let parsed = match (parse(comma), parse(bracketed)) {
        (Ok(mine), Ok(theirs)) => {
            assert_eq!(format!("{mine:?}"), format!("{theirs:?}"), "{comma}");
            assert_eq!(mine, theirs, "{comma}");
            true
        }
        (Err(mine), Err(theirs)) => {
            assert_same_failure(&mine.to_string(), &theirs.to_string(), comma);
            false
        }
        (mine, theirs) => panic!("{comma}: {mine:?} against {theirs:?}"),
    };
    assert_same_outcome(comma, bracketed);
    parsed
}

fn interpolated(context: &str) -> bool {
    context.contains("${") || context.contains("f\"")
}

fn fits(context: &str, values: &str) -> bool {
    !(interpolated(context) && (values.contains('`') || values.contains('"')))
}

#[test]
fn only_the_new_cases_assign_comma_separated_values_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut assertions = 0;
    let mut returns = 0;
    for case in documents.iter().flatten() {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(comma_assignments(&case.source) > 0, new, "{}", case.title);
        if !new {
            continue;
        }
        written += comma_assignments(&case.source);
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
    assert_eq!(written, WRITTEN_ASSIGNMENTS);
    assert_eq!(assertions, NEW_ASSERTIONS);
    assert_eq!(returns, NEW_CASES);
    assert_eq!(cases, 1677);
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
        assert_eq!(comma_assignments(&spelled), 0, "{}", case.title);
        let accepted = common::Case {
            title: case.title.clone(),
            source: spelled.clone(),
            expected: case.expected.clone(),
        };
        assert_eq!(tree(&case.source), tree(&spelled), "{}", case.title);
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
    assert_eq!((before, after), (291, 267));
}

#[test]
fn the_cases_stand_between_the_throw_expressions_and_the_comma_separated_return_values() {
    let documents = documents();
    let placements: [(&[common::Case], &str, &str, &[&str]); 4] = [
        (
            &documents[0],
            "Nucleoid throws from a conditional in a lambda body that reads its parameter",
            "Nucleoid returns comma separated values from try and catch and keeps declarations live through them",
            &SPEC_TITLES,
        ),
        (
            &documents[1],
            "Nucleoid throws from the else branch of an expression bodied function",
            "Nucleoid returns comma separated values as one list",
            &[REFERENCE_TITLE],
        ),
        (
            &documents[2],
            "Throw expressions reject a parcel packing that has no fee",
            "Comma-separated return values report whether a payment went through",
            &[FEATURES_TITLE],
        ),
        (
            &documents[3],
            "Throw expressions keep empty shifts out of the hours total",
            "Comma-separated return values report a transfer that would empty a bin",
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
            assert_eq!(at(title), previous + 1, "{title}");
            previous = at(title);
        }
        assert_eq!(at(before), previous + 1, "{before}");
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Comma-separated assignment values\n\n```\n")
        .expect("the language reference documents comma-separated assignment values");
    let (example, _) = section.split_once("```").unwrap();
    let case = find(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert!(reference.contains("[NUC 230](nuc-0230.md)"));
    assert!(reference.contains(
        "name = expression, expression, ...     one new list: name = [expression, ...] (NUC 230)"
    ));
    assert_eq!(case.expected.as_deref(), Some("[5,10]"));
}

#[test]
fn the_root_contract_names_its_entries_and_follows_the_return_values() {
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let returns = specification
        .find("\n## Comma-separated return values\n")
        .unwrap();
    let contract = specification
        .find("\n## Comma-separated assignment values\n")
        .unwrap();
    let constructors = specification
        .find("\n## Default named constructors\n")
        .unwrap();
    assert!(returns < contract && contract < constructors);
    let section = &specification[contract..constructors];
    assert!(section.contains("[NUC 230](docs/nuc-0230.md)"));
    assert!(section.contains(&format!(
        "The three entries beginning\n  `{}`\n  through\n  `{}`\n  specify the executable behavior.",
        SPEC_TITLES[0], SPEC_TITLES[2]
    )));
    assert!(section.contains("`tests/comma_assignment_values.rs`"));
    assert!(!section.contains("```"));
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    assert!(grammar.contains("      | assignmentStmt "));
    assert!(grammar.contains("assignmentStmt\n    ::= path ASSIGN expression assignmentValues "));
    assert!(grammar.contains("assignmentValues\n    ::= ( COMMA expression )+ "));
    let titles: Vec<String> = common::cases(&specification)
        .into_iter()
        .map(|case| case.title)
        .collect();
    let first = titles.iter().position(|title| title == SPEC_TITLES[0]);
    let last = titles.iter().position(|title| title == SPEC_TITLES[2]);
    assert_eq!(last.zip(first).map(|(last, first)| last - first), Some(2));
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
            let comma = format!(
                "{PRELUDE}{}\n",
                context.replace("ASSIGN", &format!("t = {values}"))
            );
            let bracketed = format!(
                "{PRELUDE}{}\n",
                context.replace("ASSIGN", &format!("t = [{values}]"))
            );
            assert_eq!(
                comma_assignments(&comma),
                usize::from(!interpolated(context)),
                "{comma}"
            );
            parsed += usize::from(assert_twins(&comma, &bracketed));
            compared += 1;
        }
    }
    assert_eq!(compared, 956);
    assert_eq!(parsed, compared);
}

#[test]
fn every_target_takes_the_values_as_its_bracketed_twin() {
    let mut compared = 0;
    for target in TARGETS {
        for values in TARGET_VALUES {
            let comma = format!("{PRELUDE}{}\n", target.replace("VALUES", values));
            let bracketed = format!(
                "{PRELUDE}{}\n",
                target.replace("VALUES", &format!("[{values}]"))
            );
            assert_eq!(comma_assignments(&comma), 1, "{comma}");
            assert!(assert_twins(&comma, &bracketed), "{comma}");
            compared += 1;
        }
    }
    assert_eq!(compared, TARGETS.len() * TARGET_VALUES.len());
    for (comma, expected) in [
        (
            "$P.t = .v, .v * 2\n[p.t, P(v=5).t]",
            json!([[3.0, 6.0], [5.0, 10.0]]),
        ),
        ("if $P.v > 0:\n    .t = .v, 1\np.t", json!([3.0, 1.0])),
        (
            "o.t = 1, 2\no.t.push(3)\no",
            json!({"k": 2.0, "j": 3.0, "t": [1.0, 2.0, 3.0]}),
        ),
    ] {
        assert_eq!(evaluate(&format!("{PRELUDE}{comma}")), expected, "{comma}");
    }
}

#[test]
fn the_values_are_evaluated_once_from_left_to_right_into_a_new_list() {
    assert_eq!(
        evaluate(
            "log = []\ndef f():\n    t = log.push(\"a\"), log.push(\"b\"), log.length\n    return t\n[f(), log]"
        ),
        json!([[1.0, 2.0, 2.0], ["a", "b"]])
    );
    assert_eq!(
        evaluate(
            "def f():\n    t = 1, 2\n    return t\na = f()\nb = f()\na.push(3)\n[a.length, b.length, a == b]"
        ),
        json!([3.0, 2.0, false])
    );
    assert_eq!(
        failure("t = first, second"),
        "ReferenceError: first is not defined (line 1, column 1)"
    );
    assert_eq!(
        failure("first = 1\nt = first, second"),
        "ReferenceError: second is not defined (line 2, column 1)"
    );
    let mut mine = Runtime::new();
    let mut theirs = Runtime::new();
    for (source, spelling) in [
        (
            "log = []\ndef f():\n    t = log.push(1), missing, log.push(2)\n    return t",
            "log = []\ndef f():\n    t = [log.push(1), missing, log.push(2)]\n    return t",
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
fn declarations_stay_live_explain_snapshot_suppose_and_roll_back_as_the_bracketed_spelling() {
    let mut mine = Runtime::new();
    let mut theirs = Runtime::new();
    let steps = [
        (
            "o = {n: 3}\nif o.n > 10: throw \"over\"\npair = o.n, o.n * 2",
            Some("o = {n: 3}\nif o.n > 10: throw \"over\"\npair = [o.n, o.n * 2]"),
        ),
        ("pair", None),
        ("o.n = 4\npair", None),
        ("(why pair)[0].rule", None),
        ("(affects o.n).map(x => x.node)", None),
        ("frozen = pair.value\nfrozen", None),
        ("o.n = 5\n[pair, frozen]", None),
        ("try: o.n = 20 catch: error", None),
        ("[o.n, pair]", None),
        ("r = suppose o.n = 6: pair\n[r, pair]", None),
        (
            "try: o.n = 30; tail = o.n, 1 catch: tail = error, 0",
            Some("try: o.n = 30; tail = [o.n, 1] catch: tail = [error, 0]"),
        ),
        ("[tail, o.n, pair]", None),
        (
            "try: o.n = 7; tail = o.n, 1 catch: tail = error, 0",
            Some("try: o.n = 7; tail = [o.n, 1] catch: tail = [error, 0]"),
        ),
        ("[tail, o.n, pair]", None),
        ("low, high = pair\n[low, high]", None),
        ("o.n = 8\n[low, high, pair, tail]", None),
        ("(why low)[0].rule", None),
    ];
    for (source, spelling) in steps {
        assert_eq!(
            outcome_in(&mut mine, source),
            outcome_in(&mut theirs, spelling.unwrap_or(source)),
            "{source}"
        );
    }
    assert_eq!(
        outcome_in(&mut mine, "[low, high, pair, frozen, tail, r]").unwrap(),
        json!([8.0, 16.0, [8.0, 16.0], [4.0, 8.0], [8.0, 1.0], [6.0, 12.0]])
    );
    assert_eq!(
        outcome_in(&mut mine, "(why pair)[0].rule").unwrap(),
        json!("pair = [o.n,o.n*2]")
    );
    assert_eq!(
        outcome_in(
            &mut mine,
            "try: o.n = 40; tail = o.n, 1 catch: tail = error, 0\n[tail, o.n, pair]"
        )
        .unwrap(),
        json!([["over", 0.0], 8.0, [8.0, 16.0]])
    );
}

#[test]
fn destructuring_declarations_take_the_values_apart_again() {
    assert_eq!(
        evaluate("a = 1\npair = a, a + 1\nlow, high = pair\na = 5\n[low, high]"),
        json!([5.0, 6.0])
    );
    assert_eq!(evaluate("p = 3, 4\nx, y = p\nx * x + y * y"), json!(25.0));
}

#[test]
fn every_kept_reading_keeps_its_accepted_result() {
    for (source, expected) in KEPT {
        let expected: serde_json::Value = serde_json::from_str(expected).unwrap();
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn malformed_forms_keep_their_accepted_errors() {
    for (source, error) in MALFORMED {
        assert_eq!(failure(source), error, "{source}");
        assert_eq!(syntax_error(source), error, "{source}");
    }
}

#[test]
fn a_value_that_runs_on_keeps_the_accepted_error_wherever_it_stands() {
    for (value, first) in RUN_ON {
        for (shape, error) in [
            ("x = V, 2, 3", first),
            ("x = 1, V, 3", LATER_VALUE),
            ("x = 1, 2, V", LATER_VALUE),
        ] {
            let source = shape.replace('V', value);
            assert_eq!(syntax_error(&source), error, "{source}");
            assert_eq!(failure(&source), error, "{source}");
        }
    }
}

#[test]
fn every_value_that_runs_on_stands_in_brackets() {
    let mut bracketed = 0;
    for (value, _) in RUN_ON {
        if value.starts_with("throw") {
            continue;
        }
        let single = outcome(&format!("{RUN_ON_PRELUDE}held = [{value}]\nheld[0]")).map(anonymized);
        for (shape, read, rest) in [
            ("x = [V, 2, 3]", "x[0]", json!([3.0, 2.0, 3.0])),
            ("x = [1, V, 3]", "x[1]", json!([3.0, 1.0, 3.0])),
            ("x = [1, 2, V]", "x[2]", json!([3.0, 1.0, 2.0])),
        ] {
            let list = shape.replace('V', value);
            let others = match read {
                "x[0]" => "[x.length, x[1], x[2]]",
                "x[1]" => "[x.length, x[0], x[2]]",
                _ => "[x.length, x[0], x[1]]",
            };
            assert_eq!(
                evaluate(&format!("{RUN_ON_PRELUDE}{list}\n{others}")),
                rest,
                "{list}"
            );
            assert_eq!(
                outcome(&format!("{RUN_ON_PRELUDE}{list}\n{read}")).map(anonymized),
                single,
                "{list}"
            );
            bracketed += 1;
        }
    }
    assert_eq!(bracketed, (RUN_ON.len() - 1) * 3);
}

#[test]
fn throw_expressions_report_what_their_helper_twins_report() {
    let mut compared = 0;
    for position in THROW_POSITIONS {
        let thrown = position.replace("THROW", "throw \"t\"");
        let helper = position.replace("THROW", "oops(\"t\")");
        assert_eq!(thrown.len(), helper.len());
        assert!(
            parse(&format!("{RUN_ON_PRELUDE}x = {thrown}")).is_ok(),
            "{thrown}"
        );
        assert!(
            parse(&format!("{RUN_ON_PRELUDE}x = {helper}")).is_ok(),
            "{helper}"
        );
        for shape in ["x = P, 2", "x = 1, P", "x = 1, P, 3", "x = 1, 2, P"] {
            let mine = shape.replace('P', &thrown);
            let theirs = shape.replace('P', &helper);
            assert_eq!(syntax_error(&mine), syntax_error(&theirs), "{mine}");
            assert_eq!(
                failure(&format!("{RUN_ON_PRELUDE}{mine}")),
                failure(&format!("{RUN_ON_PRELUDE}{theirs}")),
                "{mine}"
            );
            assert!(
                syntax_error(&mine).starts_with("SyntaxError: Unexpected ','"),
                "{mine}"
            );
            compared += 1;
        }
    }
    assert_eq!(compared, THROW_POSITIONS.len() * 4);
}

#[test]
fn the_accepted_pins_that_read_like_comma_values_keep_their_diagnostics() {
    for (suite, written, source, error) in [
        (
            include_str!("all_distinct_quantifiers.rs"),
            r#""xs = [1]\nr = all distinct x in xs: x, 3","#,
            "xs = [1]\nr = all distinct x in xs: x, 3",
            "SyntaxError: Unexpected ',' (line 2, column 30)",
        ),
        (
            include_str!("destructuring.rs"),
            r#"("{x = 1, y} = p", "Unexpected ','", 1, 9),"#,
            "{x = 1, y} = p",
            "SyntaxError: Unexpected ',' (line 1, column 9)",
        ),
        (
            include_str!("throw_expressions.rs"),
            r#""x = 1\nr = x ?? throw \"a\", 2\n","#,
            "x = 1\nr = x ?? throw \"a\", 2\n",
            "SyntaxError: Unexpected ',' (line 2, column 21)",
        ),
        (
            include_str!("throw_expressions.rs"),
            r#"syntax_error("x = 1\nr = x ?? oops(\"a\"), 2\n"),"#,
            "x = 1\nr = x ?? oops(\"a\"), 2\n",
            "SyntaxError: Unexpected ',' (line 2, column 21)",
        ),
    ] {
        assert_eq!(suite.matches(written).count(), 1, "{written}");
        assert_eq!(syntax_error(source), error, "{source}");
        assert_eq!(failure(source), error, "{source}");
    }
}

#[test]
fn what_follows_the_last_value_and_the_layout_read_as_the_bracketed_spelling() {
    for (comma, bracketed, expected) in LAYOUT {
        assert_eq!(tree(comma), tree(bracketed), "{comma}");
        let expected: serde_json::Value = serde_json::from_str(expected).unwrap();
        assert_eq!(evaluate(comma), expected, "{comma}");
        assert_eq!(evaluate(bracketed), expected, "{bracketed}");
    }
}

#[test]
fn a_bare_is_never_compares_inside_a_value_and_a_parenthesized_is_does() {
    assert_eq!(
        failure("a = 1\nb = 1\nx = 1, a is b\nx"),
        "SyntaxError: Unexpected ',' (line 3, column 8)"
    );
    assert_eq!(
        evaluate("a = 1\nb = 1\nx = 1, (a is b)\nx"),
        json!([1.0, true])
    );
    assert_eq!(
        evaluate("a = 1\nb = 1\nx = [1, a is b]\nx"),
        json!([1.0, true])
    );
}

#[test]
fn mustache_groups_never_read_comma_separated_assignment_values() {
    for (source, expected) in [
        (
            "\"{{(() -> { t = 1, 2; return t })()}}\"",
            json!("{{(() -> { t = 1, 2; return t })()}}"),
        ),
        ("\"{{(() -> { t = [1, 2]; return t })()}}\"", json!("[1,2]")),
        (
            "y = 3\n\"$y {{ (() -> { t = y, y; return t })() }}\"",
            json!("3 {{ (() -> { t = y, y; return t })() }}"),
        ),
        (
            "y = 3\n\"$y {{ (() -> { t = [y, y]; return t })() }}\"",
            json!("3 [3,3]"),
        ),
        ("s = `${(() -> { t = 1, 2; return t })()}`\ns", json!("1,2")),
        ("f\"{(() -> { t = 1, 2; return t })()}\"", json!("[1,2]")),
        (
            "s = \"x ${(() -> { t = 1, 2; return t })()} y\"\ns",
            json!("x [1,2] y"),
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn parse_expression_reads_comma_values_only_in_statement_bodies() {
    for (comma, bracketed) in [
        (
            "function() { t = 1, 2; return t }",
            "function() { t = [1, 2]; return t }",
        ),
        (
            "() -> { t = a, b; return t }",
            "() -> { t = [a, b]; return t }",
        ),
        (
            "[(function() { t = 1, 2; return t })(), 3]",
            "[(function() { t = [1, 2]; return t })(), 3]",
        ),
    ] {
        let mine = parse_expression(comma).unwrap();
        let theirs = parse_expression(bracketed).unwrap();
        assert_eq!(format!("{mine:?}"), format!("{theirs:?}"), "{comma}");
        assert_eq!(mine.to_string(), theirs.to_string(), "{comma}");
    }
    assert_eq!(
        parse_expression("t = 1, 2").unwrap(),
        parse_expression("t = 1").unwrap()
    );
    assert_eq!(
        parse_expression("t = [1, 2], 3").unwrap(),
        parse_expression("t = [1, 2]").unwrap()
    );
}

#[test]
fn each_value_nests_as_the_single_value_of_the_assignment_does() {
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| {
            let nest = |depth: usize| format!("{}2{}", "(".repeat(depth), ")".repeat(depth));
            for (shape, deepest, deeper) in [
                (
                    "x = VALUE",
                    61,
                    "SyntaxError: Expressions are nested too deeply",
                ),
                ("x = 1, VALUE", 61, "SyntaxError: Unexpected ','"),
                (
                    "x = VALUE, 1",
                    61,
                    "SyntaxError: Expressions are nested too deeply",
                ),
                (
                    "x = [1, VALUE]",
                    60,
                    "SyntaxError: Expressions are nested too deeply",
                ),
                (
                    "def f():\n    x = 1, VALUE\n    return x\nf()",
                    60,
                    "SyntaxError: Unexpected ','",
                ),
                (
                    "def f():\n    x = [1, VALUE]\n    return x\nf()",
                    59,
                    "SyntaxError: Expressions are nested too deeply",
                ),
            ] {
                let fits = shape.replace("VALUE", &nest(deepest));
                assert!(parse(&fits).is_ok(), "{shape} {deepest}");
                let error = syntax_error(&shape.replace("VALUE", &nest(deepest + 1)));
                assert!(error.starts_with(deeper), "{shape}: {error}");
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn a_long_run_of_values_takes_no_nesting_level() {
    let values = ["1"; 3000].join(", ");
    assert_eq!(evaluate(&format!("t = {values}\nt.length")), json!(3000.0));
    assert_eq!(
        tree(&format!("t = {values}")),
        tree(&format!("t = [{values}]"))
    );
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-comma-assignment-values-{label}-{}.nuc",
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
fn files_graphs_and_checks_run_comma_assignments_as_their_bracketed_twins() {
    let file = SourceFile::new("file");
    for (comma, bracketed) in [
        ("size = 4, 8\nsize\n", "size = [4, 8]\nsize\n"),
        (
            "w = 4\nsize = w, w * 2\nw = 5\nsize\n",
            "w = 4\nsize = [w, w * 2]\nw = 5\nsize\n",
        ),
        ("t = 1, missing\nt\n", "t = [1, missing]\nt\n"),
        (
            "class C:\n    def m(): this.t = this.a, 2\nc = C(a=1)\nc.m()\nc.t\n",
            "class C:\n    def m(): this.t = [this.a, 2]\nc = C(a=1)\nc.m()\nc.t\n",
        ),
        (
            "x = 1\nif x > 0: y = x, 2\ny\n",
            "x = 1\nif x > 0: y = [x, 2]\ny\n",
        ),
        ("{ t = 1, 2 }\nt\n", "{ t = [1, 2] }\nt\n"),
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
    let graph = String::from_utf8(
        file.run("w = 4\nsize = w, w * 2\nsize\n", &["--graph"])
            .stdout,
    )
    .unwrap()
    .replace("\r\n", "\n");
    assert!(
        graph.contains("  size [variable]\n    reads    w"),
        "{graph}"
    );
    let checked = file.run("x = 1, 2,\n", &["--check"]);
    assert!(!checked.status.success(), "{checked:?}");
    assert_eq!(
        String::from_utf8(checked.stderr).unwrap(),
        "SyntaxError: Unexpected ',' (line 1, column 8)\n"
    );
    assert!(file.run("x = 1, 2\n", &["--check"]).status.success());
    assert_eq!(
        String::from_utf8(file.run("x = 1, 2\nx\n", &["--json"]).stdout).unwrap(),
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
fn repl_sessions_read_and_print_as_their_bracketed_twins_do() {
    for (comma, bracketed) in [
        ("x = 1, 2\nx\n", "x = [1, 2]\nx\n"),
        (
            "def f():\n    t = 1, 2\n    return t\n\nf()\n",
            "def f():\n    t = [1, 2]\n    return t\n\nf()\n",
        ),
        (
            "x = 1\nif x > 0: y = x, 2\ny\n",
            "x = 1\nif x > 0: y = [x, 2]\ny\n",
        ),
        (
            "class C:\n    def m():\n        this.t = 1, 2\n        return this.t\n\nC().m()\n",
            "class C:\n    def m():\n        this.t = [1, 2]\n        return this.t\n\nC().m()\n",
        ),
        (
            "t = 1, 2\n(why t)[0].rule\n",
            "t = [1, 2]\n(why t)[0].rule\n",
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
        session("x = 1, 2\nx\n.exit\n", &["--plain"]),
        ("1,2\n1,2".to_string(), String::new())
    );
    for ending in ["\n", "\r\n"] {
        assert_eq!(
            session(&"x = 1,\n2\n.exit\n".replace('\n', ending), &["--plain"]),
            (
                "2".to_string(),
                "SyntaxError: Unexpected ',' (line 1, column 6)\n".to_string()
            )
        );
        assert_eq!(
            session(
                &"def f():\n    t = 1,\n    2\n\nf()\n.exit\n".replace('\n', ending),
                &["--plain"]
            ),
            (
                String::new(),
                "SyntaxError: Unexpected ',' (line 2, column 10)\nReferenceError: f is not defined (line 1, column 1)\n"
                    .to_string()
            )
        );
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.230.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-230-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(comma_assignments(&record.code) > 0, "{}", record.id);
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

mod common;
#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token, tokenize};
use nucleoid::lang::ast::parser::clause_tokens;
use nucleoid::lang::ast::{Program, Stmt, parse, parse_expression, parse_program};
use nucleoid::{Position, Runtime, Value};
use runtime_equivalence::assert_equivalent;
use serde::Deserialize;
use serde_json::json;

type Row = (&'static str, Result<&'static str, &'static str>);

type Mistake = (&'static str, &'static str);

type Session = (&'static str, &'static str, &'static str, &'static str);

const SPEC_TITLES: [&str; 4] = [
    "Nucleoid switches a fan and gives advice with one line if then else rules",
    "Nucleoid picks every parcel's carrier and fee with a class level if then else chain",
    "Nucleoid refuses a withdrawal that would overdraw an account with an if then law",
    "Nucleoid describes and prices a stock with if then else expressions",
];
const REFERENCE_TITLE: &str =
    "Nucleoid compares the visitors then and now with an if then else rule";
const FEATURES_TITLE: &str = "If-then-else rules mark every overdue loan and compute its fine";
const EXAMPLES_TITLE: &str = "If-then-else rules diagnose why an engine does not start";
const LARGE_STACK: usize = 64 * 1024 * 1024;
const BANNER_END: &str = "Type .help for available commands.\n";

const MARKS: [(&str, &str, &str); 11] = [
    ("«then»", "then", "   :"),
    ("«else» ", "else ", "else:"),
    ("«else»", "else", "else:"),
    ("«if(»", "if", " ("),
    ("«)?»", "then", ")  ?"),
    ("«:if»", "elif", "   :"),
    ("«if»", "if", "  "),
    ("«?»", "then", "   ?"),
    ("«:»", "else", "   :"),
    ("«elif»", "elif", "else if"),
    ("«else if»", "else", "else if"),
];

const BODIES: &[Row] = &[
    (
        "heat = 35\nif heat > 30 «then» fan = \"on\"\nfan",
        Ok("\"on\""),
    ),
    (
        "heat = 20\nif heat > 30 «then» fan = \"on\" «else» fan = \"off\"\nfan",
        Ok("\"off\""),
    ),
    (
        "heat = 35\nif heat > 30 «then» { fan = \"on\"; speed = 2 } «else» { fan = \"off\"; speed = 0 }\n[fan, speed]",
        Ok("[\"on\",2]"),
    ),
    (
        "heat = 20\nif heat > 30 «then» {\n    fan = \"on\"\n    speed = 2\n} «else» {\n    fan = \"off\"\n    speed = 0\n}\n[fan, speed]",
        Ok("[\"off\",0]"),
    ),
    (
        "heat = 35\nif heat > 30 «then»\n    fan = \"on\"\n    speed = 2\n«else»\n    fan = \"off\"\n    speed = 0\n[fan, speed]",
        Ok("[\"on\",2]"),
    ),
    (
        "heat = 20\nif heat > 30 «then»\n    fan = \"on\"\n«else» fan = \"off\"\nfan",
        Ok("\"off\""),
    ),
    (
        "heat = 20\nif heat > 30 «then» fan = \"on\"\n«else»\n    fan = \"off\"\nfan",
        Ok("\"off\""),
    ),
    (
        "heat = 35\nif heat > 30 «then» fan = \"on\" speed = 2\n[fan, speed]",
        Ok("[\"on\",2]"),
    ),
    (
        "heat = 20\nif heat > 30 «then» fan = \"on\"; speed = 2 «else» fan = \"off\"; speed = 0\n[fan, speed]",
        Ok("[\"off\",0]"),
    ),
    (
        "heat = 20\nif heat > 30 «then» fan = \"on\";\n\n«else» fan = \"off\";\nfan",
        Ok("\"off\""),
    ),
    (
        "heat = 35\nif heat > 30 «then» pass «else» fan = \"off\"\nheat",
        Ok("35"),
    ),
    (
        "heat = 35\nif heat > 30 «then» {} «else» {}\nheat",
        Ok("35"),
    ),
    (
        "heat = 35\nif (\n    heat > 30\n    and heat < 40\n) «then» fan = \"on\" «else» fan = \"off\"\nfan",
        Ok("\"on\""),
    ),
    (
        "heat = 35\nif heat > 30 «then»{ fan = \"on\" }«else»{ fan = \"off\" }\nif(heat > 40)«then»(fan)«else»[fan]",
        Ok("[\"on\"]"),
    ),
    (
        "x = 5\nif x > 3 «then» \"high\" «else» \"low\"",
        Ok("\"high\""),
    ),
    (
        "day = true\nif day «then» ({light: 1}) «else» ({light: 2})",
        Ok("{\"light\":1}"),
    ),
    (
        "x = 5\nif x > 3 «then» span = 1, 2 «else» span = 3, 4\nspan",
        Ok("[1,2]"),
    ),
    ("x = 5\nif x > 3 «then» x = 7 y = x\n[x, y]", Ok("[7,7]")),
    (
        "n = 5\nm := 1\nif n > 3 «then» m += 2 «else» m -= 2\nif n > 3 «then» m *= 4\nm",
        Ok("14"),
    ),
    (
        "note = \" hot \"\nif note.length > 3 «then» note .= trim()\nnote",
        Ok("\"hot\""),
    ),
    ("n = 1\nif n == 1 «then» n += 1 «else» n -= 1\nn", Ok("2")),
    (
        "stock = {nuts: 3, bolts: 4}\nempty = false\nif empty «then» delete stock.nuts «else» delete stock.bolts\nstock",
        Ok("{\"nuts\":3}"),
    ),
    (
        "seen = []\nday = 2\nif day > 1 «then» seen.push(\"late\") «else» seen.push(\"early\")\nseen",
        Ok("[\"late\"]"),
    ),
    (
        "level = 5\nnote = \"\"\ntry:\n    if level > 3 «then» throw \"too high\" «else» throw \"too low\"\ncatch:\n    note = error\nnote",
        Ok("\"too high\""),
    ),
    (
        "def size(n): if n > 9 «then» return \"big\" «else» return \"small\"\n[size(3), size(12)]",
        Ok("[\"small\",\"big\"]"),
    ),
    (
        "def grade(n):\n    if n > 5 «then» return \"good\"\n    if n > 2 «then» return \"fair\"\n    return \"poor\"\n[grade(1), grade(3), grade(8)]",
        Ok("[\"poor\",\"fair\",\"good\"]"),
    ),
    (
        "function size(n) { if n > 9 «then» { return \"big\" } «else» { return \"small\" } }\n[size(3), size(12)]",
        Ok("[\"small\",\"big\"]"),
    ),
    (
        "n = 5\nif n > 3 «then» assert: n, 5 «else» assert: n, 1\nn",
        Ok("5"),
    ),
    (
        "up = false\nout := []\nif up «then» for c of \"ab\": out.push(c) «else» for c of \"cd\": out.push(c)\nout",
        Ok("[\"c\",\"d\"]"),
    ),
    (
        "up = true\nout := []\nif up «then» for c of \"ab\": out.push(c) «else» for c of \"cd\": out.push(c)\nout",
        Ok("[\"a\",\"b\"]"),
    ),
    (
        "keen = false\nxs = [1, 2, 3]\nout := []\nif keen «then» for x of xs if x > 1: out.push(x) «else» out.push(9)\nout",
        Ok("[9]"),
    ),
    (
        "out := []\nfor c of \"ab\": if c == \"b\" «then» out.push(1) «else» out.push(2)\nout",
        Ok("[2,1]"),
    ),
    ("c = true; if c «then» x = 1; y = 2\n[x, y]", Ok("[1,2]")),
    (
        "c = true\nx = 1 if c «then» y = 2 «else» y = 3\n[x, y]",
        Ok("[1,2]"),
    ),
    ("c = true\nx = 1 if c «then» 2 «else» 3\nx", Ok("1")),
    (
        "on = true\nn := 0\nif on «then» while n < 3: n += 1 «else» n := 9\nn",
        Ok("3"),
    ),
    (
        "on = true\nn := 0\nif on «then» repeat 3: n += 1 «else» n := 9\nn",
        Ok("3"),
    ),
    (
        "on = true\nn := 0\nif on «then» repeat 3 as i: n += i «else» n := 9\nn",
        Ok("3"),
    ),
    (
        "on = false\nif on «then» try: throw \"x\" catch: r = 1 «else» r = 2\nr",
        Ok("2"),
    ),
    (
        "on = true\nif on «then»\n    try:\n        throw \"loose wire\"\n    catch:\n        fault = error\n«else» fault = null\nfault",
        Ok("\"loose wire\""),
    ),
    (
        "swap = true\na = 1\nb = 2\nif swap «then» together:\n    a = b\n    b = a\n[a, b]",
        Ok("[2,1]"),
    ),
    (
        "late = true\nlog = []\nif late «then»\n    defer:\n        log.push(\"closed\")\n    log.push(\"open\")\nlog",
        Ok("[\"open\",\"closed\"]"),
    ),
    (
        "price = 4\ncost = price * 2\ncheap = true\nif cheap «then» suppose price = 1: cost «else» cost",
        Ok("2"),
    ),
    (
        "need = 2\nif need > 1 «then» solve n in [1, 2, 3]: n > need «else» n = 0\nn",
        Ok("3"),
    ),
    (
        "need = 2\nif need > 1 «then» minimize n in [4, 3, 5]: n «else» n = 0\nn",
        Ok("3"),
    ),
    (
        "big = true\nif big «then» def size(n): return n * 2\n«else» def size(n): return n\nsize(4)",
        Ok("8"),
    ),
    (
        "big = true\nif big «then» class Box(this.width)\nb = Box(3)\nb.width",
        Ok("3"),
    ),
    (
        "pair = [1, 2]\nif pair[0] == 1 «then» {length} = pair «else» length = 0\nlength",
        Ok("2"),
    ),
    (
        "place = {row: 1, seat: 2}\nif place.row == 1 «then» {row, seat} = place «else» {row, seat} = {row: 0, seat: 0}\n[row, seat]",
        Ok("[1,2]"),
    ),
    (
        "lamp is ON\nif lamp is ON «then» room is BRIGHT «else» room is DARK\nroom",
        Ok("\"BRIGHT\""),
    ),
    (
        "s = \"abc\"\nif s == \"x\" «then» r = 1 «else» r = /b/.test(s)\nif s == \"abc\" «then» (/b/.test(s))",
        Ok("true"),
    ),
    (
        "heat = 20\nif heat > 30 «then»\n    fan = \"on\"\n«else» fan = \"off\" speed = 3\n[fan, speed]",
        Ok("[\"off\",3]"),
    ),
    (
        "swap = false\no = {a: 1, b: 2}\nif swap «then» {a, b} = {a: 2, b: 1} «else» {a, b} = o\n[a, b]",
        Ok("[1,2]"),
    ),
    (
        "def same(a, b): return a == b\nif same(\n    1,\n    1\n) «then» state = \"same\"\n«else» state = \"other\"\nstate",
        Ok("\"same\""),
    ),
    (
        "xs = [1, 2, 3]\no = {any: 2}\nif exactly o.any v in xs: v > 1 «then» y = 1 «else» y = 2\ny",
        Ok("1"),
    ),
];

const CHAINS: &[Row] = &[
    (
        "def size(n): if n > 9 «then» return \"huge\" else if n > 5 «then» return \"big\" «elif» n > 2 «then» return \"fair\" «else if» n > 1 «then» return \"small\" «else» return \"tiny\"\n[size(10), size(6), size(3), size(2), size(0)]",
        Ok("[\"huge\",\"big\",\"fair\",\"small\",\"tiny\"]"),
    ),
    (
        "def size(n):\n    if n > 9 «then» return \"huge\"\n    else if n > 5 «then» return \"big\"\n    «elif» n > 2 «then» return \"fair\"\n    «else if» n > 1 «then» return \"small\"\n    «else» return \"tiny\"\n[size(10), size(6), size(3), size(2), size(0)]",
        Ok("[\"huge\",\"big\",\"fair\",\"small\",\"tiny\"]"),
    ),
    (
        "def size(n):\n    if n > 9 «then»\n        return \"huge\"\n    else if n > 5 «then»\n        return \"big\"\n    elif n > 2 «then»\n        return \"fair\"\n    else n > 1 «then»\n        return \"small\"\n    «else»\n        return \"tiny\"\n[size(10), size(6), size(3), size(2), size(0)]",
        Ok("[\"huge\",\"big\",\"fair\",\"small\",\"tiny\"]"),
    ),
    (
        "def size(n):\n    if n > 9 «then» { return \"huge\" } else if n > 5 «then» { return \"big\" } «elif» n > 2 «then» { return \"fair\" } «else» { return \"tiny\" }\n[size(10), size(6), size(3), size(0)]",
        Ok("[\"huge\",\"big\",\"fair\",\"tiny\"]"),
    ),
    (
        "n = 1\nif n > 2 «then» {\n    size = \"big\"\n}\nelse if n > 0 «then» {\n    size = \"small\"\n}\n«else» {\n    size = \"none\"\n}\nsize",
        Ok("\"small\""),
    ),
    (
        "n = 0\nsize = \"unknown\"\nif n > 5 «then» size = \"big\" «elif» n > 2 «then» size = \"fair\"\nsize",
        Ok("\"unknown\""),
    ),
    (
        "n = 3\nif n > 5 «then» size = \"big\"\n«elif» n > 2 «then» size = \"fair\"\nn = 7\nsize",
        Ok("\"big\""),
    ),
    (
        "n = 3\nif n > 5 «then» size = \"big\"\n\n«elif» n > 2 «then» size = \"fair\"\n\n«else» size = \"small\"\nsize",
        Ok("\"fair\""),
    ),
    (
        "a = false\nb = true\nif a «then» y = 1 «else if» b «then»(y = 5)\ny",
        Ok("5"),
    ),
];

const ALTERNATIVES: &[Row] = &[
    (
        "a = false\nb = true\nif a «then» y = 1\nelse b\n    y = 2\ny",
        Ok("2"),
    ),
    (
        "def size(n):\n    if n > 9 «then»\n        return \"huge\"\n    else n > 5\n        return \"big\"\n    else n > 2 and n < 9:\n        return \"fair\"\n    «else»\n        return \"tiny\"\n[size(10), size(6), size(3), size(0)]",
        Ok("[\"huge\",\"big\",\"fair\",\"tiny\"]"),
    ),
    (
        "def odd(n): return n % 2 == 1\ndef size(n):\n    if n > 9 «then» { return \"huge\" }\n    else odd(n)\n        return \"odd\"\n    else: return \"even\"\n[size(10), size(3), size(4)]",
        Ok("[\"huge\",\"odd\",\"even\"]"),
    ),
    (
        "class Lamp\nif $Lamp.on «then» .size = 1\nelse $Lamp.dim\n    .size = 2\n«else»\n    .size = 3\na = Lamp(on=false, dim=true)\nb = Lamp(on=false, dim=false)\n[a.size, b.size]",
        Ok("[2,3]"),
    ),
    (
        "def pick(c):\n    if c «then» return 1\n    «else» pick(true)\n    return 3\n[pick(true), pick(false)]",
        Ok("[1,3]"),
    ),
    (
        "c = false\nn := 0\nif c «then» n := 9\n«else» while n < 3:\n    n += 1\nn",
        Ok("3"),
    ),
    (
        "def safe(c):\n    if c «then» return 1\n    «else» try:\n        throw \"x\"\n    catch:\n        return 2\n[safe(true), safe(false)]",
        Ok("[1,2]"),
    ),
    (
        "a = false\nb = 5\nx = 4\nr = 0\nif a «then» r = 1\nelse x is b\n    r = 2\nr",
        Ok("0"),
    ),
    (
        "a = false\nb = 5\nx = 5\nr = 0\nif a «then» r = 1\nelse x is b:\n    r = 2\nr",
        Ok("2"),
    ),
    (
        "a = false\nstatus is IDLE\nr = 0\nif a «then»\n    r = 1\nelse status is READY\n    r = 2\nr",
        Ok("0"),
    ),
    (
        "a = false\nxs = [\"s\"]\nr = 0\nif a «then» { r = 1 }\nelse xs[0] is \"s\"\n    r = 2\nr",
        Ok("2"),
    ),
    (
        "a = false\nr = 0\nif a «then» r = 1\n«else» { r = 2 }\nr",
        Ok("2"),
    ),
    (
        "a = false\nr = 0\nif a «then» r = 1\n«else» { r = 2 }\n    r = 3\nr",
        Ok("3"),
    ),
    (
        "a = false\nx = 5\nr = 0\nif a «then» r = 1\nelse x = 7\n    r = x\n[r, x]",
        Ok("[7,7]"),
    ),
];

const LOOPS: &[Row] = &[
    (
        "n := 3\nout := 0\nwhile «if» out < 5 «?» n > 0 «:» false:\n    n -= 1\n    out += 1\n[n, out]",
        Ok("[0,3]"),
    ),
    (
        "x = 1\nn := 3\nwhile «if» n > 0 «?» x is not null «:» false:\n    n -= 1\nn",
        Ok("0"),
    ),
    (
        "x = 1\nn := 3\nwhile «if(» x is 3 «)?» true «:» n > 1: n -= 1\nn",
        Ok("1"),
    ),
    (
        "x = 1\nn := 0\nrepeat «if» x is 1 «?» 2 «:» 3: n += 1\nn",
        Ok("2"),
    ),
    (
        "x = 1\nn := 0\nrepeat «if» n > 9 «?» x is 1 «:» 3 as i: n += i\nn",
        Ok("3"),
    ),
    (
        "x = 1\nn := 0\nrepeat:\n    n += 1\nuntil «if» n > 2 «?» x is not null «:» false\nn",
        Ok("3"),
    ),
    (
        "class Gauge\ngauge = Gauge(lambda=0)\nn := 0\nwhile «if» n > 1 «?» false «:» gauge.lambda == 0:\n    n += 1\nn",
        Ok("2"),
    ),
    (
        "while = 5\nc = true\nn := 0\nif c «then» n := while «else» n := repeat\nn",
        Ok("5"),
    ),
    (
        "status is READY\nn := 2\nwhile «if» n > 0 «?» status is READY «:» false: n -= 1\na = «if» n == 0 «?» 1 «:» 2\n[n, a]",
        Ok("[0,1]"),
    ),
];

const NESTED: &[Row] = &[
    (
        "a = true\nb = false\nif a «then» if b «then» x = 1 «else» x = 2\nx",
        Ok("2"),
    ),
    (
        "def pick(a, b): if a «then» if b «then» return 1 «else» return 2 «else» return 3\n[pick(true, true), pick(true, false), pick(false, true)]",
        Ok("[1,2,3]"),
    ),
    (
        "def pick(a, b, c): if a «then» if b «then» if c «then» return 1 «else» return 2 «else» return 3 «else» return 4\n[pick(true, true, true), pick(true, true, false), pick(true, false, true), pick(false, true, true)]",
        Ok("[1,2,3,4]"),
    ),
    (
        "n = 3\nif n > 2 «then»\n    if n > 5 «then» a = 1 «else» a = 2\n    if n > 1 «then» b = 1\n    «else» b = 2\n«else»\n    a = 0\n[a, b]",
        Ok("[2,1]"),
    ),
    (
        "a = true\nb = false\nif a «then» if b: x = 1 else: x = 2\nx",
        Ok("2"),
    ),
    (
        "a = false\nc = true\nif a «then» b = «if» c «?» 1 «:» 2 «else» b = 3\nb",
        Ok("3"),
    ),
    (
        "a = false\nd = true\nif a «then» b = 1 if d else 2 «else» b = 3\nb",
        Ok("3"),
    ),
    (
        "a = false\nd = true\nif a «then» b = d ? 1 : 2 «else» b = 3\nb",
        Ok("3"),
    ),
    (
        "a = false\nd = true\nif a «then» b = {k: d ? 1 : 2} «else» b = {k: 3}\nb",
        Ok("{\"k\":3}"),
    ),
    (
        "a = true\nb = false\nif a «then» x = 1 if b else 2\nif b «then» y = 1 if a else 2 «else» y = 3\n[x, y]",
        Ok("[2,3]"),
    ),
    (
        "a = true\nxs = [1, 2, 3]\nif a «then» y = xs.map(x => «if» x > 1 «?» \"big\" «:» \"small\") «else» y = []\ny",
        Ok("[\"small\",\"big\",\"big\"]"),
    ),
    (
        "class Player\nclass Keeper: if true «then» x = 1 «else» x = 2\nk = Keeper()\n[x, k.x]",
        Ok("[1,null]"),
    ),
    (
        "class Parent\nclass Child: if true «then» if false «then» Parent «else» Parent «else» Parent\nk = Child()\nChild.length",
        Ok("1"),
    ),
    (
        "class Middle\nclass Leaf: if typeof 1 == \"number\" «then» Middle else if false «then» Middle «else» Middle\nLeaf()\nLeaf.length",
        Ok("1"),
    ),
    (
        "n = 5\nif n > 3 «then» if n > 4 «then» \"high\" «else» \"middle\" «else» \"low\"",
        Ok("\"high\""),
    ),
    (
        "class Parent\nclass Child: if (0 ? 1 : 0) «then» Child «else» Parent\nChild.length",
        Ok("0"),
    ),
];

const REACTIONS: &[Row] = &[
    (
        "heat = 25\nif heat > 30 «then» fan = \"on\" «else» fan = \"off\"\nbefore := fan\nheat = 35\n[before, fan]",
        Ok("[\"off\",\"on\"]"),
    ),
    (
        "heat = null\nif heat > 30 «then» fan = \"on\" «else» fan = \"off\"\nheat = 35\nfan",
        Ok("\"on\""),
    ),
    (
        "if heat > 30 «then» fan = \"on\" «else» fan = \"off\"\nheat = 35\nfan",
        Err("ReferenceError: heat is not defined (line 1, column 1)"),
    ),
    (
        "heat = null\nfan = «if» heat > 30 «?» \"on\" «:» \"off\"\nheat = 35\nfan",
        Ok("\"on\""),
    ),
    (
        "n = 1\nif n > 3 «then» a = 1 «else» a = 2\nb = «if» a > 1 «?» \"two\" «:» \"one\"\nif b == \"one\" «then» c = b «else» c = null\nn = 5\n[a, b, c]",
        Ok("[1,\"one\",\"one\"]"),
    ),
    (
        "n = 5\nif n > 3 «then» a = 1\nif n > 3: a = 2\nn = 6\na",
        Ok("2"),
    ),
    (
        "n = 5\nif n > 3: a = 1\nif n > 3 «then» a = 2\nn = 6\na",
        Ok("2"),
    ),
    (
        "n = 1\nif n > 0 «then» a = 1\nif n > 0 «then» b = 2\nn = 2\n[a, b]",
        Ok("[1,2]"),
    ),
    (
        "class Account\nif any Account.balance < 0 «then» throw \"overdrawn\"\na = Account(balance=5)\nnote = \"\"\ntry: a.balance = -1 catch: note = error\n[note, a.balance]",
        Ok("[\"overdrawn\",5]"),
    ),
    (
        "class Account\nif any Account.balance < 0 «then» {\n    throw \"overdrawn\"\n}\na = Account(balance=5)\na.balance = -1",
        Err("overdrawn (line 6, column 1)"),
    ),
    (
        "class Account\nif any Account.balance < 0 «then»\n    throw \"overdrawn\"\na = Account(balance=5)\na.balance = -1",
        Err("overdrawn (line 5, column 1)"),
    ),
    (
        "n = 1\nif n > 3 «then» throw \"too many\"\ntry: n = 5 catch: note = error\n[n, note]",
        Ok("[1,\"too many\"]"),
    ),
    ("x = 1\nif x > 0 «then» x = x + 1\nx", Ok("2")),
    (
        "n = 1\nif n > 3 «then» a = \"big\" «else» a = \"small\"\nn = 5\n[a, a@previous]",
        Ok("[\"big\",\"small\"]"),
    ),
    (
        "heat = 20\nfan = «if» heat > 30 «?» \"on\" «:» \"off\"\n(why fan).map(step => [step.node, step.holds])",
        Ok("[[\"fan\",\"off\"],[\"heat\",20]]"),
    ),
    (
        "heat = 20\nfan = «if» heat > 30 «?» \"on\" «:» \"off\"\nsuppose heat = 35: fan",
        Ok("\"on\""),
    ),
    (
        "swap = true\na = 1\nb = 2\ntogether:\n    if swap «then» a = b «else» a = 0\n    if swap «then» b = a «else» b = 0\n[a, b]",
        Ok("[2,1]"),
    ),
    (
        "n = 1\nif n > 0 and n < 10 and not (n == 5) or n == 100 «then» a = \"in\" «else» a = \"out\"\nn = 5\na",
        Ok("\"out\""),
    ),
    (
        "if missing > 3 «then» a = 1\nb = 2\na",
        Err("ReferenceError: missing is not defined (line 1, column 1)"),
    ),
    (
        "n = 5\nif n > 3 «then» a = 1 / missing",
        Err("ReferenceError: missing is not defined (line 2, column 1)"),
    ),
    (
        "n = 5; if n > 3 «then» a = missing.name «else» a = 2",
        Err("ReferenceError: missing is not defined (line 1, column 8)"),
    ),
];

const CLASSES: &[Row] = &[
    (
        "class Order\na = Order(total=10)\nb = Order(total=200)\nif $Order.total > 100 «then» $Order.fee = 0 «else» $Order.fee = 5\nbefore := [a.fee, b.fee]\na.total = 300\n[before, a.fee, b.fee]",
        Ok("[[5,0],0,0]"),
    ),
    (
        "class Order\n$Order.size = «if» $Order.total > 100 «?» \"large\" «:if» $Order.total > 50 «?» \"medium\" «:» \"small\"\na = Order(total=10)\nb = Order(total=70)\nc = Order(total=700)\nb.total = 100\n[a.size, b.size, c.size]",
        Ok("[\"small\",\"medium\",\"large\"]"),
    ),
    (
        "class Tank\na = Tank(level=10)\nif $Tank.level > 100 «then» throw \"overflow\"\nnote = \"\"\ntry: a.level = 200 catch: note = error\n[note, a.level]",
        Ok("[\"overflow\",10]"),
    ),
    (
        "class A\nclass B\nif $A.x > 1 «then» $A.y = \"big\" «else» $A.y = \"small\"\n$B.z = «if» $B.x > 1 «?» \"big\" «:» \"small\"\na = A(x=2)\nb = B(x=0)\na.x = 0\nb.x = 5\n[a.y, b.z]",
        Ok("[\"small\",\"big\"]"),
    ),
    (
        "class Lamp\na = Lamp(watts=5)\nb = Lamp(watts=50)\nif $Lamp.watts > 40 «then» .warm = true «else» .warm = false\n[a.warm, b.warm]",
        Ok("[false,true]"),
    ),
    (
        "class Lamp\na = Lamp(watts=5)\nb = Lamp(watts=50)\nif $Lamp.watts > 40 «then» { .warm = true; .glow = 2 } «elif» $Lamp.watts > 4 «then» .warm = 1 «else»\n    .warm = false\n[a.warm, b.warm, b.glow]",
        Ok("[1,true,2]"),
    ),
    (
        "class Lamp\na = Lamp(watts=5, size=1)\nb = Lamp(watts=50, size=2)\nif $Lamp.watts > 40 «then» $Lamp.load = .watts «else» $Lamp.load = .size\n[a.load, b.load]",
        Ok("[1,50]"),
    ),
    (
        "class Lamp\na = Lamp(watts=5, size=1)\nb = Lamp(watts=50, size=2)\n$Lamp.load = «if» .watts > 40 «?» .watts «:» .size\n[a.load, b.load]",
        Ok("[1,50]"),
    ),
    (
        "class Lamp\na = Lamp(watts=5, size=1)\nif $Lamp.watts > 4 «then» .load = «if» .size > 1 «?» .size «:» -.watts\na.load",
        Ok("-5"),
    ),
    (
        "class Lamp\na = Lamp(watts=5, uses=1)\nif $Lamp.watts > 4 «then» .uses += 1 «else» .uses -= 1\na.uses",
        Ok("2"),
    ),
    (
        "class Lamp\na = Lamp(watts=5, dim=false, size=7)\nif $Lamp.watts > 4 «then» $Lamp.load = 1 if $Lamp.dim else .size\na.load",
        Ok("7"),
    ),
    (
        "class Lamp\na = Lamp(watts=5, dim=false, size=7)\nif $Lamp.watts > 4 «then» $Lamp.load = 1 if $Lamp.dim else .size «else» .load = 0\na.watts = 3\na.load",
        Ok("0"),
    ),
    (
        "class Tank(level):\n    this.level = level\n    if level > 10 «then» this.state = \"full\" «else» this.state = \"low\"\n    this.alarm = «if» level > 20 «?» true «:» false\na = Tank(15)\nb = Tank(5)\n[a.state, a.alarm, b.state]",
        Ok("[\"full\",false,\"low\"]"),
    ),
    (
        "class Tank(this.level):\n    if level > 10 «then» this.state = \"full\"\n    «elif» level > 5 «then» this.state = \"half\"\n    «else» this.state = \"low\"\na = Tank(15)\nb = Tank(7)\n[a.state, b.state, Tank(1).state]",
        Ok("[\"full\",\"half\",\"low\"]"),
    ),
    (
        "class Tank:\n    def state(self): return «if» self.level > 10 «?» \"full\" «:» \"low\"\na = Tank(level=15)\na.state()",
        Ok("\"full\""),
    ),
    (
        "class Loan\nLoan(days=3, open=true)\nLoan(days=20, open=false)\nif all l in Loan if l.open: l.days < 5 «then» state = \"fine\" «else» state = \"late\"\nstate",
        Ok("\"fine\""),
    ),
    (
        "class Lamp\nif $Lamp.on: $Lamp.load = 1 if $Lamp.dim else .size\na = Lamp(on=true, dim=false, size=7)\na.load",
        Ok("7"),
    ),
    (
        "class Lamp\nif $Lamp.on: $Lamp.load = 1 if $Lamp.dim else .size = 5\na = Lamp(on=true, dim=false, size=7)\n[a.load, a.size]",
        Err("SyntaxError: Cannot assign to ($Lamp.dim?1:$Lamp.size) (line 3, column 1)"),
    ),
    (
        "class Lamp\nif $Lamp.on:\n    $Lamp.load = 1 if $Lamp.dim else .size\n    .glow = 2\na = Lamp(on=true, dim=false, size=7)\n[a.load, a.glow]",
        Ok("[7,2]"),
    ),
];

const EXPRESSIONS: &[Row] = &[
    (
        "stock = 5\nlevel = «if» stock < 10 «?» \"low\" «:» \"ok\"\nbefore := level\nstock = 20\n[before, level]",
        Ok("[\"low\",\"ok\"]"),
    ),
    (
        "n = 4\nsize = «if» n > 9 «?» \"huge\" «:» «if» n > 5 «?» \"big\" «:if» n > 2 «?» \"fair\" «:» \"small\"\nsize",
        Ok("\"fair\""),
    ),
    (
        "a = true\nb = false\ny = «if» a «?» «if» b «?» 1 «:» 2 «:» 3\ny",
        Ok("2"),
    ),
    (
        "a = true\nb = false\n[«if» a «?» b ? 1 : 2 «:» 3, a ? «if» b «?» 1 «:» 2 : 3, «if» a «?» 1 if b else 2 «:» 3, 1 if b else «if» a «?» 2 «:» 3]",
        Ok("[2,2,2,2]"),
    ),
    (
        "c = false\nfrozen := «if» c «?» 1 «:» 2\nc = true\nfrozen",
        Ok("2"),
    ),
    ("c = true\nn = 1\nn += «if» c «?» 2 «:» 5\nn", Ok("3")),
    ("c = false\nn = null\nn ??:= «if» c «?» 2 «:» 5\nn", Ok("5")),
    (
        "c = true\nlamp is «if» c «?» ON «:» OFF\nc = false\nlamp",
        Ok("\"OFF\""),
    ),
    (
        "c = true\nmode is «if» c «?» {speed: FAST, lights: [ON, ON]} «:» SLOW\nmode",
        Ok("{\"lights\":[\"ON\",\"ON\"],\"speed\":\"FAST\"}"),
    ),
    (
        "c = false\nd = true\nxs = [«if» c «?» 1 «:» 2 if d, 5, «if» d «?» 3 «:» 4 if c]\nxs",
        Ok("[2,5]"),
    ),
    (
        "c = false\no = {a: «if» c «?» 1 «:» 2, b: 3, \"k\": «if» c «?» 4 «:» 5 if c}\no",
        Ok("{\"a\":2,\"b\":3}"),
    ),
    (
        "c = true\ndef add(a, b) => a + b\n[add(«if» c «?» 1 «:» 2, «if» c «?» 10 «:» 20), add(b = «if» c «?» 3 «:» 4, a = 5)]",
        Ok("[11,8]"),
    ),
    (
        "c = true\nxs = [1, 2, 3, 4]\nm = [[1, 2], [3, 4]]\n[xs[«if» c «?» 0 «:» 1], xs[«if» c «?» 1 «:» 0:3], xs[1:«if» c «?» 3 «:» 4], m[1, «if» c «?» 0 «:» 1], m[«if» c «?» 0 «:» 1, 1]]",
        Ok("[1,[2,3],[2,3],3,2]"),
    ),
    (
        "c = false\nout := []\nfor n of «if» c «?» \"a\" «:» \"bc\": out.push(n)\nout",
        Ok("[\"b\",\"c\"]"),
    ),
    (
        "c = false\nout := []\nfor n of «if» c «?» \"a\" «:» \"bcd\" if n != \"c\": out.push(n)\nout",
        Ok("[\"b\",\"d\"]"),
    ),
    (
        "[«if» n > 1 «?» n «:» 0 for n in [1, 2, 3] if n != 2]",
        Ok("[0,3]"),
    ),
    (
        "n := 0\nrepeat:\n    n += 1\nuntil «if» n > 1 «?» n > 3 «:» false\nn",
        Ok("4"),
    ),
    (
        "sign = n => «if» n > 0 «?» 1 «:» -1\n[sign(5), sign(-5)]",
        Ok("[1,-1]"),
    ),
    (
        "def sign(n) => «if» n > 0 «?» 1 «:» -1\n[sign(5), sign(-5)]",
        Ok("[1,-1]"),
    ),
    (
        "sign = lambda n: «if» n > 0 «?» 1 «:» -1\n[sign(5), sign(-5)]",
        Ok("[1,-1]"),
    ),
    (
        "c = true\nstep = «if» c «?» n => n + 1 «:» n => n - 1\nstep(5)",
        Ok("6"),
    ),
    (
        "c = false\nstep = «if» c «?» 1 «:» lambda n: n - 1\nstep(5)",
        Ok("4"),
    ),
    (
        "def sign(n):\n    return «if» n > 0 «?» 1 «:» -1\nfunction signs(n) { return «if» n > 0 «?» \"plus\" «:» \"minus\", n }\n[sign(5), signs(-5)]",
        Ok("[1,[\"minus\",-5]]"),
    ),
    (
        "c = false\ntry: throw «if» c «?» \"a\" «:» \"b\" catch: error",
        Ok("\"b\""),
    ),
    (
        "def check(n): return «if» n > 3 «?» n «:» throw \"small\"\ndef limit(n): return «if» n > 3 «?» throw \"large\" «:» n\nnotes = [check(5), limit(1)]\ntry: check(1) catch: notes.push(error)\ntry: limit(5) catch: notes.push(error)\nnotes",
        Ok("[5,1,\"small\",\"large\"]"),
    ),
    ("c = true\ny = 1 + («if» c «?» 1 «:» 2) * 2\ny", Ok("3")),
    (
        "c = true\n(«if» c «?» [1, 2] «:» [3])[0] + («if» c «?» {k: 5} «:» {k: 6}).k",
        Ok("6"),
    ),
    (
        "stock = 5\nlevel = («if» stock < 10 «?» \"low\"\n    «:» \"ok\")\nlevels = [\n    «if» stock > 9 «?» \"ok\" «:» \"low\",\n    «if» stock > 9\n        «?» \"many\"\n        «:» \"few\"\n]\n[level, levels]",
        Ok("[\"low\",[\"low\",\"few\"]]"),
    ),
    (
        "c = true\n[\n    «if» c «?» 1 «:» 2\n    «if» c «?» 3 «:» 4\n]",
        Ok("[1,3]"),
    ),
    (
        "class P(this.a, this.b)\nc = true\nP(«if» c «?» 1 «:» 2, 3; 4, «if» c «?» 5 «:» 6)\nP.map(p -> [p.a, p.b])",
        Ok("[[1,3],[4,5]]"),
    ),
    (
        "c = true\na = 1\ny = «if» c «?» a = 3 «:» 2\n[y, a]",
        Ok("[3,3]"),
    ),
    (
        "x = 1\nc = true\nsuppose x = («if» c «?» 5 «:» 6): x",
        Ok("5"),
    ),
    (
        "xs = [1, 5]\nsize = «if(» any n in xs: n > 4 «)?» \"big\" «:» \"small\"\nseen = «if» xs.length > 1 «?» any n in xs: n > 4 «:» false\n[size, seen]",
        Ok("[\"big\",true]"),
    ),
    (
        "xs = [1, 5]\nc = true\n[«if» c «?» count n in xs: n > 1 «:» 0, «if» c «?» the n in xs: n > 1 «:» null]",
        Ok("[1,5]"),
    ),
    (
        "xs = [1, 2, 3]\nlow = «if(» all n in xs: n > 0 «)?» any n in xs: n > 5 «:» all n in xs: n > 5\neven = «if(» every n in xs: n > 0 «)?» \"all\" «:» \"some\"\n[low, even]",
        Ok("[false,\"all\"]"),
    ),
    (
        "xs = [1, 2]\nkeen = true\n[«if» keen «?» sum of xs «:» 0, «if(» sum of xs > 5 «)?» 1 «:» 0]",
        Ok("[3,0]"),
    ),
    (
        "c = true\n[«if» c «?» {} «:» [], «if» c «?» [] «:» {}]",
        Ok("[{},[]]"),
    ),
    (
        "c=true\ny=«if»(c)«?»(1)«:»(2)\nz=«if»(c)«?»[1]«:»[2]\n[y, z]",
        Ok("[1,[1]]"),
    ),
    ("c = true\n[«if» c\n«?»(1)\n«:» 2, 3]", Ok("[1,3]")),
    (
        "xs = [1, 2, 3]\nxs.filter(n => «if» n > 1 «?» true «:» false).map(n => «if» n == 2 «?» \"b\" «:» \"c\")",
        Ok("[\"b\",\"c\"]"),
    ),
    (
        "n = 5\nr = «if» n > 3 «?» (null || throw \"none\") «:» 0",
        Err("none (line 2, column 1)"),
    ),
    (
        "a = 5\nc = true\nkind is «if» c «?» @a «:» other\nkind",
        Ok("5"),
    ),
    ("a = false\nb = «if» a «?» throw \"no\" «:» 2\nb", Ok("2")),
    (
        "xs = [1, 2, 3]\nys = [1, 2]\ny = «if(» exactly («if(» one w in ys: w > 1 «)?» 2 «:» 3) v in xs: v > 1 «)?» \"two\" «:» \"other\"\ny",
        Ok("\"two\""),
    ),
];

const INTERPOLATIONS: &[Row] = &[
    ("c = true\n`a ${«if» c «?» 1 «:» 2} b`", Ok("\"a 1 b\"")),
    (
        "c = false\nd = true\n\"a ${«if» c «?» 'x' «:if» d «?» 'y' «:» 'z'} b\"",
        Ok("\"a y b\""),
    ),
    ("c = false\nf\"a {«if» c «?» 1 «:» 2} b\"", Ok("\"a 2 b\"")),
    (
        "c = false\nd = true\n`a ${«if» c «?» \"x${«if» d «?» 1 «:» 2}\" «:» \"y${«if» d «?» 3 «:» 4}\"} b`",
        Ok("\"a y3 b\""),
    ),
    (
        "n = 4\n`a ${«if» n > 1 «?» f\"b {«if» n > 9 «?» 'c' «:» 'd'}\" «:» \"e\"} f`",
        Ok("\"a b d f\""),
    ),
    (
        "xs = [1, 2]\n[`${«if(» all x in xs: x > 0 «)?» \"yes\" «:» \"no\"}`, `${«if» xs.length > 1 «?» any x in xs: x > 5 «:» true}`]",
        Ok("[\"yes\",\"false\"]"),
    ),
    (
        "n = 4\n`${[1, 2].map(x => «if» x > 1 «?» n «:» 0)}`",
        Ok("\"0,4\""),
    ),
    (
        "x = 3\nlow = [1, 2]\nhigh = [3, 4]\n`${«if(» x in low or in high «)?» \"known\" «:» \"new\"}`",
        Ok("\"known\""),
    ),
    (
        "c = true\nif c «then» s = `is ${«if» c «?» 1 «:» 2}` «else» s = \"no\"\ns",
        Ok("\"is 1\""),
    ),
    (
        "c = true\nif c: s = `${«if» c «?» \"a\" «:» \"b\"}`\ns",
        Ok("\"a\""),
    ),
    (
        "n = 5\nlabel = `${«if» n > 3 «?» \"high\" «:» \"low\"}`\nn = 1\nlabel",
        Ok("\"low\""),
    ),
    (
        "class Item\n$Item.label = `${«if» $Item.price > 10 «?» \"dear\" «:» \"cheap\"} ${$Item.name}`\na = Item(price=20, name=\"pen\")\nb = Item(price=2, name=\"cap\")\n[a.label, b.label]",
        Ok("[\"dear pen\",\"cheap cap\"]"),
    ),
    (
        "class Item\n$Item.label = f\"{«if» .price > 10 «?» .name «:» 'cheap'}\"\na = Item(price=20, name=\"pen\")\nb = Item(price=2, name=\"cap\")\n[a.label, b.label]",
        Ok("[\"pen\",\"cheap\"]"),
    ),
    (
        "then = 4\nc = true\n[`${then}`, `${«if» c «?» then «:» 0}`, `if so then ${«if» then > 3 «?» then «:» 0} else none`]",
        Ok("[\"4\",\"4\",\"if so then 4 else none\"]"),
    ),
    (
        "n = 5\n`${n > 3 ? \"${«if» n > 4 «?» 'a' «:» 'b'}\" : \"c\"}`",
        Ok("\"a\""),
    ),
    (
        "n = 5\nif n > 3 «then» s = \"{{ if n then 1 else 2 }} {{n}}\" «else» s = \"\"\ns",
        Ok("\"{{ if n then 1 else 2 }} 5\""),
    ),
];

const NAMES: &[Row] = &[
    (
        "then = 5\nif then > 3 «then» a = then «else» a = 0\na",
        Ok("5"),
    ),
    ("then = true\nif then «then» a = 1 «else» a = 2\na", Ok("1")),
    ("then = 5\na = «if» then > 3 «?» then «:» 0\na", Ok("5")),
    (
        "then = 3\nx = 3\nif x == then «then» a = 1 «else» a = then\na",
        Ok("1"),
    ),
    (
        "then = 3\nif 4 > then «then» a = 1 «else» a = then\na",
        Ok("1"),
    ),
    (
        "then = 3\nif then + 1 > 3 «then» a = then «else» a = 0\na",
        Ok("3"),
    ),
    (
        "a = false\nthen = 7\n[«if» a «?» then «:» 2, «if» not a «?» then «:» 2]",
        Ok("[2,7]"),
    ),
    (
        "a = true\nthen = 7\nb = «if» a «?» then - 1 «:» 2\nb",
        Ok("6"),
    ),
    (
        "a = true\nthen = 7\nb = «if» a «?» -then «:» 2\nb",
        Ok("-7"),
    ),
    (
        "a = true\ndef then(n): return n + 1\n[«if» a «?» then(4) «:» 2, «if» a «?» then (4) «:» 2]",
        Ok("[5,5]"),
    ),
    (
        "a = true\nthen = [5, 6]\nb = «if» a «?» then[1] «:» 2\nb",
        Ok("6"),
    ),
    (
        "a = true\nthen = 3\nxs = [1, 2]\n[«if» a «?» then not in xs «:» 2, «if» a «?» then !in xs «:» 2]",
        Ok("[true,true]"),
    ),
    ("a = true\nthen = 1\nif a «then» then = 5\nthen", Ok("5")),
    ("a = true\nthen = 1\nif a «then» then += 5\nthen", Ok("6")),
    (
        "a = true\nclass Box\nthen = Box(size=1)\nif a «then» then.size = 5\nthen.size",
        Ok("5"),
    ),
    ("then = true\na = «if» then «?» then «:» 2\na", Ok("true")),
    (
        "status is then\nif status is then «then» a = 1 «else» a = 2\na",
        Ok("1"),
    ),
    (
        "status is then\nif status is then «then»\n    a = 1\n«else» then = 2\na",
        Ok("1"),
    ),
    (
        "a = true\nif a «then» kind is then «else» kind is other\nkind",
        Ok("\"then\""),
    ),
    (
        "a = \"x\"\nkind = \"x\"\nif kind is a «then» b = 1 «else» b = 2\nb",
        Ok("1"),
    ),
    (
        "an = \"x\"\nkind = \"y\"\nif kind is not an «then» b = 1 «else» b = 2\nb",
        Ok("1"),
    ),
    (
        "class then\na = then(open=true)\nif any then «then» b = 1\nb",
        Ok("1"),
    ),
    (
        "class then\na = then(size=3)\nb = then(size=4)\nif any then «then» .size = 9\n[a.size, b.size]",
        Ok("[9,9]"),
    ),
    (
        "r = []\ndef f(n): r.push(n); return n\nclass then\na = then(open=true)\nif any then «then»-f(2)\nr",
        Ok("[2]"),
    ),
    (
        "class then\nt = then(balance=-5)\nb = 0\nif any then.balance < 0 «then» b = 1\nb",
        Ok("1"),
    ),
    (
        "any = true\nthen = 5\na = «if» any «?» then «:» 2\na",
        Ok("5"),
    ),
    (
        "any = true\nif any «then» { a = 1 }\nall = true\nif all «then» b = 1 «else» b = 2\n[a, b]",
        Ok("[1,1]"),
    ),
    (
        "then = [1, 2]\nif then.length > 1 «then» a = then[1] «else» a = then\na",
        Ok("2"),
    ),
    (
        "class Step\ns = Step(then=4)\nif s.then > 3 «then» s.then = 1 «else» s.then = 2\ns.then",
        Ok("1"),
    ),
    (
        "class Step\ns = Step(then=true)\nif s.then «then» a = 1 «else» a = 2\na",
        Ok("1"),
    ),
    (
        "o = {then: 5}\na = «if» o.then > 3 «?» o.then «:» 0\na",
        Ok("5"),
    ),
    (
        "o = {\"if\": 1, \"else\": 2, then: 3}\nif o.if «then» a = o.else «else» a = o.then\n[a, «if» o.if «?» o.then «:» o.else]",
        Ok("[2,3]"),
    ),
    (
        "class A:\n    def then(n): return n\na = A()\nif a.then(1) «then» r = a.then(2) «else» r = a.then(3)\nr",
        Ok("2"),
    ),
    (
        "def f(then) => «if» then «?» then «:» 0\n[f(3), f(0)]",
        Ok("[3,0]"),
    ),
    (
        "xs = [1, 2, 3]\nif any then in xs: then > 2 «then» a = 1\na",
        Ok("1"),
    ),
    (
        "a = «if» true «?» {then: 1} «:» {then: 2}\na",
        Ok("{\"then\":1}"),
    ),
    (
        "def f(then): return then\n[«if» f(then = 2) > 1 «?» f(then = 3) «:» f(then = 4)]",
        Ok("[3]"),
    ),
    (
        "then = 5\nif false «then» a = 1 «else» a = then\na",
        Ok("5"),
    ),
    (
        "f = n => n\nthen = 3\nif f(then) «then» a = 1 «else» a = 2\na",
        Ok("1"),
    ),
    (
        "a = 1\nthen = 5\nb = «if» a > 3 «?» -1 «:» (a) + then\nc = «if» a > 3 «?» -1 «:» («if» a > 2 «?» a «:» 1) + then\n[b, c]",
        Ok("[6,6]"),
    ),
    (
        "o = {size: 2}\nthen = 5\na = «if» o.size > 3 «?» -1 «:» o.size + then\nif o.size > 3 «then» b = -1 «else» b = o.size * then\n[a, b]",
        Ok("[7,10]"),
    ),
    (
        "class Step\nc = Step(name=\"c\")\nb = Step(name=\"b\", next=c)\na = Step(name=\"a\", next=b)\nif c in a.next+ «then» x = 1 «else» x = 2\ny = «if» a in b.next* «?» 1 «:» 2\nif c in a.(next)+ «then» z = 1 «else» z = 2\n[x, y, z]",
        Ok("[1,2,1]"),
    ),
    (
        "a = 1\nthen = {size: 1}\nif a > 3 «then» b = 1 «else» b = 2 then.size = 5\n[b, then.size]",
        Ok("[2,5]"),
    ),
    (
        "a = true\nb = true\nthen = 9\nif a «then» if b «then» then = 1 «else» then = 2 «else» then = 3\nthen",
        Ok("1"),
    ),
    (
        "say = \"if a then b\"\nif say.includes(\"then\") «then» a = \"then\" «else» a = \"else\"\na",
        Ok("\"then\""),
    ),
    (
        "c = true\nthen = 2\n[c ? then : 0, then if c else 0, «if» c «?» then «:» 0]",
        Ok("[2,2,2]"),
    ),
    (
        "then = [1, 2]\nif any then.length > 1 «then» a = 1",
        Err("ReferenceError: then is not defined (line 2, column 1)"),
    ),
    (
        "def then(n): return n\nif then(0) «then» a = 1 «else» a = then(2)\na",
        Ok("2"),
    ),
    (
        "a = true\no = {a: 1 if a, b: 2 then 3}\nif a «then» c = o.then «else» c = 0\nc",
        Ok("3"),
    ),
    (
        "def then(n): return n\nf = x => {\n    if x «then» return 1 «else» x\n    then(5)\n}\n[f(true), f(false)]",
        Ok("[1,null]"),
    ),
    (
        "a = 1\nthen = 5\nc = true\nb = «if» c «?» (a)+then - 2 «:» 0\nb",
        Ok("4"),
    ),
    (
        "a = false\nthen = 1\nif a «then» b = 1 «else» b := 2 then\nb",
        Ok("2"),
    ),
    (
        "a = false\nb = \" x \"\nthen = 1\nif a «then» b = 1 «else» b .= trim() then\nb",
        Ok("\"x\""),
    ),
    (
        "r = []\ndef then(n): r.push(n)\nc = false\nx = 1\nif c «then» x then(5)\nr",
        Ok("[5]"),
    ),
    (
        "o = {any: true, is: true, why: false}\nif o.any «then»\n    a = 1\n«else»\n    a = 2\nif o.is «then» b = 1 «else» b = 2\nif o.why «then»\n    d = 1\n«else»\n    d = 2\n[a, b, d]",
        Ok("[1,1,2]"),
    ),
    (
        "class A:\n    def f(): return «if» super «?» 1 «:» 2\n7",
        Ok("7"),
    ),
    (
        "class Step\na = Step(size=1)\nthen = 2\nn = 5\nif n > 4 «then» x = 1\nif n > a.size+ then\n    y = 1\n[x, y]",
        Ok("[1,1]"),
    ),
    (
        "then = {count: 5}\na = false\nc = 1\nif a «then» b = 1 «else» c then.count",
        Ok("5"),
    ),
    (
        "class then\na = then(open=true)\nif any then «then»\n    b = 1\nb",
        Ok("1"),
    ),
    (
        "a = true\nb = 1\nthen = 7\nif a «then» b then\n[b, then]",
        Ok("[1,7]"),
    ),
    (
        "o = {a: 1}\no.if = 5\nb = 2\nthen = 1\nc = true\nif c «then» y = 2\no .= if b then\n[o, y]",
        Ok("[5,2]"),
    ),
    (
        "o = {a: {any: true}}\nif o.a.any «then»\n    b = 1\nb",
        Ok("1"),
    ),
    (
        "then = [5]\nc = false\nx = 1\nif c «then» x then[0]",
        Ok("5"),
    ),
    (
        "class then\na = then(open=true)\nb = 7\nif any then «then» (b)\nb",
        Ok("7"),
    ),
    (
        "a = true\ndef then(n): return n\n[«if» a «?» 1 «:» 2\n    then(5)]",
        Ok("[1,5]"),
    ),
    (
        "a = true\ndef then(n): return n\nxs = [1 if a, 2\n    then(5)]\nif a «then» c = xs «else» c = 0\nc",
        Ok("[1,2,5]"),
    ),
];

const ASSIGNED: &[Mistake] = &[
    (
        "n = 5\nif n = 3 then m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 6)",
    ),
    (
        "n = 5\nif n = 3 then\n    m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 6)",
    ),
    (
        "n = 5\nif n = 3 then { m = 1 }\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 6)",
    ),
    (
        "n = 5\nif n > 7 then m = 1 else if n = 3 then m = 2\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 31)",
    ),
    (
        "n = 5\nif n > 7 then m = 1 elif n = 3 then m = 2\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 28)",
    ),
    (
        "n = 5\nif n > 7 then\n    m = 1\nelif n = 3 then\n    m = 2\nelse\n    m = 3\n",
        "SyntaxError: Expected '==' but found '=' (line 4, column 8)",
    ),
    (
        "n = 5\nif n > 7:\n    m = 1\nelif n = 3 then m = 2\n",
        "SyntaxError: Expected '==' but found '=' (line 4, column 8)",
    ),
    (
        "n = 5\nif n > 3 then if n = 4 then m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 20)",
    ),
    (
        "n = 5\nm = if n = 3 then 1 else 2\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 10)",
    ),
    (
        "n = 5\nm = if n > 7 then 1 elif n = 3 then 2 else 3\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 28)",
    ),
    (
        "n = 5\nm = if n > 7 then 1 else if n = 3 then 2 else 3\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 31)",
    ),
    (
        "n = 5\nm = [1, if n = 3 then 2 else 3]\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 14)",
    ),
    (
        "def f(n): return if n = 3 then 1 else 2\n",
        "SyntaxError: Expected '==' but found '=' (line 1, column 23)",
    ),
    (
        "n = 5\n`about ${if n = 3 then 1 else 2}`\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 15)",
    ),
    (
        "n = 5\nf\"{if n = 3 then 1 else 2}\"\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 9)",
    ),
    (
        "cart = {total: 0}\nif cart.total = 0 then cart.empty = true\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 15)",
    ),
    (
        "xs = [0]\nif xs[0] = 0 then m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 10)",
    ),
    (
        "class Order\nif $Order.total = 0 then $Order.empty = true\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 17)",
    ),
    (
        "class Order\nif any Order.total = 0 then m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 20)",
    ),
    (
        "class Order\nif any o in Order: o.total = 0 then m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 28)",
    ),
    (
        "n = 5\nk = 1\nif n == 5 and k = 1 then m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 3, column 17)",
    ),
    (
        "n = 5\nk = 1\nif n = 5 and k == 1 then m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 3, column 6)",
    ),
    (
        "n = 5\nk = 1\nif n = k = 1 then m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 3, column 6)",
    ),
    (
        "n = 5\nif n in 1..=9 and n = 3 then m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 21)",
    ),
    (
        "is = 5\nif is = 3 then m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 7)",
    ),
    (
        "any = 5\nif any = 3 then m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 8)",
    ),
    (
        "n = null\nif null = n then m = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 9)",
    ),
];

const MISTAKES: &[Mistake] = &[
    (
        "x = 5\ny = if x > > 4 then 1 else 2\n",
        "SyntaxError: Unexpected '>' (line 2, column 14)",
    ),
    (
        "x = 5\ny = if x > 4 5 then 1 else 2\n",
        "SyntaxError: Expected 'then' but found number 5 (line 2, column 14)",
    ),
    (
        "x = 5\ny = [0, if x > 4 5 then 1 else 2]\n",
        "SyntaxError: Expected 'then' but found number 5 (line 2, column 18)",
    ),
    (
        "x = 5\ny = if x > 7 then 1 elif x > > 4 then 2 else 3\n",
        "SyntaxError: Unexpected '>' (line 2, column 32)",
    ),
    (
        "x = 5\ny = if x > 7 then 1 else if x > 4 5 then 2 else 3\n",
        "SyntaxError: Expected 'then' but found number 5 (line 2, column 35)",
    ),
    (
        "x = 5\n`${if x > 4 5 then 1 else 2}`\n",
        "SyntaxError: Expected 'then' but found number 5 (line 2, column 13)",
    ),
    (
        "x = 5\nf\"{if x > > 4 then 1 else 2}\"\n",
        "SyntaxError: Unexpected '>' (line 2, column 13)",
    ),
    (
        "x = 5\nif x > 3 then y = = 1\n",
        "SyntaxError: Unexpected '=' (line 2, column 21)",
    ),
    (
        "x = 5\nif x > 3 then y = 1 else y = = 2\n",
        "SyntaxError: Unexpected '=' (line 2, column 32)",
    ),
    (
        "x = 5\nif x > 3 then\n    y = = 1\n",
        "SyntaxError: Unexpected '=' (line 3, column 11)",
    ),
    (
        "x = 5\ny = if x > 3 then 1 + else 2\n",
        "SyntaxError: Unexpected keyword 'else' (line 2, column 28)",
    ),
    (
        "x = 5\ny = if x > 3 then else 2\n",
        "SyntaxError: Unexpected keyword 'else' (line 2, column 24)",
    ),
    (
        "b = true\ny = (else b then 1 else 2)\n",
        "SyntaxError: Unexpected keyword 'else' (line 2, column 11)",
    ),
    (
        "x = 5\nif x > 3 then else y = 2\n",
        "SyntaxError: Unexpected keyword 'else' (line 2, column 20)",
    ),
    (
        "x = 5\nif x > 3 then; y = 1\n",
        "SyntaxError: Unexpected ';' (line 2, column 16)",
    ),
    (
        "x = 5\nif x > 7 then y = 1; else y = 2\n",
        "SyntaxError: Unexpected keyword 'else' (line 2, column 27)",
    ),
    (
        "x = 5\ny = if x > 7 then 1 else: 2\n",
        "SyntaxError: Unexpected ':' (line 2, column 27)",
    ),
    (
        "x = 5\nif x > 3 then y = 1\nz = = 2\n",
        "SyntaxError: Unexpected '=' (line 3, column 7)",
    ),
    (
        "x = 5\nif x > 3 then y = 1\nif x > > 4: y = 2\n",
        "SyntaxError: Unexpected '>' (line 3, column 10)",
    ),
    (
        "x = 5\nif x > 3 then y = 1\nz = if x > 4 5 then 1 else 2\n",
        "SyntaxError: Expected 'then' but found number 5 (line 3, column 14)",
    ),
    (
        "class Order\nif every Order.paid then y = 1\n",
        "SyntaxError: Use all instead of every inside if (line 2, column 4)",
    ),
    (
        "class Order\na = false\nif a then y = 1\nelse every Order.paid\n    y = 2\n",
        "SyntaxError: Use all instead of every inside if (line 4, column 6)",
    ),
    (
        "a = true\nb = false\ny = if a then then 1 else 2\n",
        "SyntaxError: Unexpected identifier 'then' (line 3, column 10)",
    ),
    (
        "a = true\nb = false\ny = if b then 1 elif a then then 2 else 3\n",
        "SyntaxError: Unexpected identifier 'then' (line 3, column 24)",
    ),
    (
        "a = true\nb = false\ny = if a then b then 1 else 2\n",
        "SyntaxError: Unexpected identifier 'then' (line 3, column 10)",
    ),
    (
        "c = true\nf = if c then lambda v: v else 2\n",
        "SyntaxError: Expected 'else' but found identifier 'v' (line 2, column 22)",
    ),
    (
        "s = \"abc\"\ny = if s != \"\" then /b/.test(s) else false\n",
        "SyntaxError: Unexpected '/' (line 2, column 22)",
    ),
    (
        "a = true\nb = false\nc = true\nif if a then b else c then y = 1\n",
        "SyntaxError: Expected 'else' but found end of line (line 4, column 32)",
    ),
    (
        "xs = [1, 2]\nif all x in xs: if x > 1 then true else false then y = 1\n",
        "SyntaxError: Expected 'else' but found end of line (line 2, column 56)",
    ),
    (
        "a = false\nif a then y = 1\nelse x := 2\n    y = 3\n",
        "SyntaxError: Unexpected an indented block (line 4, column 5)",
    ),
    (
        "a = false\nif a then y = 1\nelse x = 2; z = 3\n    y = 3\n",
        "SyntaxError: Unexpected an indented block (line 4, column 5)",
    ),
    (
        "a = false\nif a then y = 1\nelse a;\n    y = 3\n",
        "SyntaxError: Unexpected an indented block (line 4, column 5)",
    ),
    (
        "def f(a):\n    if a then return 1\n    else return 2\n        return 3\n",
        "SyntaxError: Unexpected an indented block (line 4, column 9)",
    ),
    (
        "a = false\nb = true\nif a then y = 1\nelse b: y = 2\n",
        "SyntaxError: Unexpected ':' (line 4, column 9)",
    ),
    (
        "c = true\nwhile if c then 1: x = 1\n",
        "SyntaxError: Expected 'else' but found ':' (line 2, column 18)",
    ),
    (
        "c = true\nwhile if c then false else true\nx = 1\n",
        "SyntaxError: Expected ':' but found end of line (line 2, column 28)",
    ),
    (
        "c = true\nrepeat if c then 1 else 2 x = 1\n",
        "SyntaxError: Expected ':' but found identifier 'x' (line 2, column 27)",
    ),
    (
        "c = true\nrepeat if c then 1 elif c: x = 1\n",
        "SyntaxError: Expected 'then' but found ':' (line 2, column 26)",
    ),
    (
        "c = true\nrepeat if c = true then 1 else 2: x = 1\n",
        "SyntaxError: Expected '==' but found '=' (line 2, column 13)",
    ),
    (
        "while = 5\nc = true\nwhile if c then y = 1\n",
        "SyntaxError: Expected 'else' but found end of line (line 3, column 21)",
    ),
    (
        "class Gauge\ngauge = Gauge(lambda=3)\nc = false\nwhile if c then 1 else gauge.lambda: tick()\n",
        "SyntaxError: Unexpected ':' (line 4, column 38)",
    ),
    (
        "x = 5\nif x > 3 then y = `${x}`\nz = = 2\n",
        "SyntaxError: Unexpected '=' (line 3, column 7)",
    ),
    (
        "a = true\nc = true\ny = if a then c ? 1 else 2 : 3\n",
        "SyntaxError: Expected ':' but found keyword 'else' (line 3, column 21)",
    ),
    (
        "x = 5\ny = if x > = 3 then 1 else 2\n",
        "SyntaxError: Unexpected '=' (line 2, column 14)",
    ),
    (
        "x = 5\ny = if = 3 then 1 else 2\n",
        "SyntaxError: Unexpected '=' (line 2, column 10)",
    ),
];

const UNFINISHED: &[Mistake] = &[
    (
        "x = 5\nif x > 3 then",
        "SyntaxError: Unexpected end of input (line 2, column 14)",
    ),
    (
        "x = 5\nif x > 3 then\n",
        "SyntaxError: Expected an indented block but found end of input (line 3, column 1)",
    ),
    (
        "x = 5\nif x > 3 then\ny = 1\n",
        "SyntaxError: Expected an indented block but found identifier 'y' (line 3, column 1)",
    ),
    (
        "x = 5\nif x > 3 then\n    y = 1\nelse\n",
        "SyntaxError: Expected an indented block but found end of input (line 5, column 1)",
    ),
    (
        "x = 5\ny = if x > 3 then 1",
        "SyntaxError: Expected 'else' but found end of input (line 2, column 20)",
    ),
    (
        "x = 5\ny = if x > 3 then 1\n",
        "SyntaxError: Expected 'else' but found end of line (line 2, column 19)",
    ),
    (
        "x = 5\ny = [if x > 3 then 1]\n",
        "SyntaxError: Expected 'else' but found ']' (line 2, column 21)",
    ),
    (
        "x = 5\ny = if x > 3 then 1 else",
        "SyntaxError: Unexpected end of input (line 2, column 25)",
    ),
    (
        "x = 5\n`${if x > 3 then 1}`\n",
        "SyntaxError: Expected 'else' but found end of input (line 2, column 19)",
    ),
    (
        "x = 5\nb = false\nif x > 7 then y = 1 elif b y = 2\n",
        "SyntaxError: Expected ':' but found identifier 'y' (line 3, column 28)",
    ),
    (
        "x = 5\nb = false\nif x > 7 then y = 1\nelif b y = 2\n",
        "SyntaxError: Expected ':' but found identifier 'y' (line 4, column 8)",
    ),
    (
        "x = 5\nb = false\nif x > 7 then\n    y = 1\nelif b y = 2\n",
        "SyntaxError: Expected ':' but found identifier 'y' (line 5, column 8)",
    ),
    (
        "x = 5\nb = false\nif x > 7 then y = 1\nelif b\ny = 2\n",
        "SyntaxError: Expected ':' but found end of line (line 4, column 6)",
    ),
    (
        "x = 5\nb = false\nif x > 7 then { y = 1 } elif b { y = 2 }\n",
        "SyntaxError: Expected ':' but found '{' (line 3, column 32)",
    ),
    (
        "x = 5\nb = false\nif x > 7 then y = 1 elif b then y = 2 elif x y = 3\n",
        "SyntaxError: Expected ':' but found identifier 'y' (line 3, column 46)",
    ),
    (
        "x = 5\nb = false\ny = if x > 7 then 1 elif b 2\n",
        "SyntaxError: Expected 'then' but found number 2 (line 3, column 28)",
    ),
    (
        "x = 5\nb = false\ny = if x > 7 then 1 elif b 2 else 3\n",
        "SyntaxError: Expected 'then' but found number 2 (line 3, column 28)",
    ),
    (
        "x = 5\nb = false\ny = if x > 7 then 1 elif b\n",
        "SyntaxError: Expected 'then' but found end of line (line 3, column 26)",
    ),
    (
        "x = 5\nb = false\ny = (if x > 7 then 1 elif b)\n",
        "SyntaxError: Expected 'then' but found ')' (line 3, column 28)",
    ),
    (
        "x = 5\nb = false\ny = if x > 7 then 1 elif b: 2 else 3\n",
        "SyntaxError: Expected 'then' but found ':' (line 3, column 27)",
    ),
    (
        "x = 5\nb = false\ny = if x > 7 then 1 elif: 2\n",
        "SyntaxError: Unexpected ':' (line 3, column 27)",
    ),
    (
        "x = 5\nb = false\n`${if x > 7 then 1 elif b 2}`\n",
        "SyntaxError: Expected 'then' but found number 2 (line 3, column 27)",
    ),
    (
        "x = 5\nb = false\nf\"{if x > 7 then 1 elif b 2 else 3}\"\n",
        "SyntaxError: Expected 'then' but found number 2 (line 3, column 27)",
    ),
    (
        "x = 5\nb = false\nif x > 7 then y = 1 elif b: y = 2 elif b y = 3\n",
        "SyntaxError: Expected ':' but found identifier 'b' (line 3, column 40)",
    ),
    (
        "x = 5\nb = false\ny = if x > 7 then 1 elif b\n    z = 2\n",
        "SyntaxError: Expected 'then' but found end of line (line 3, column 26)",
    ),
    (
        "x = 5\ny = (if x > 3 then)\n",
        "SyntaxError: Unexpected ')' (line 2, column 19)",
    ),
    (
        "x = 5\ny = [if x > 3 then]\n",
        "SyntaxError: Unexpected ']' (line 2, column 19)",
    ),
    (
        "f = x => { if x > 3 then }\n",
        "SyntaxError: Unexpected '}' (line 1, column 26)",
    ),
];

const KEPT: &[Mistake] = &[
    (
        "value is EXACT\nif value is EXACT then: y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 2, column 19)",
    ),
    (
        "value is EXACT\nif value is EXACT then:\n    y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 2, column 19)",
    ),
    (
        "x = 5\nif then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'y' (line 2, column 9)",
    ),
    (
        "x = 5\nif x > then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'y' (line 2, column 13)",
    ),
    (
        "x = 5\ny = if then 1 else 2\n",
        "SyntaxError: Unexpected keyword 'if' (line 2, column 8)",
    ),
    (
        "c = true\ny = 1 + if c then 1 else 2\n",
        "SyntaxError: Unexpected keyword 'if' (line 2, column 12)",
    ),
    (
        "x = 5\ny = if x > 3 1 else 2\n",
        "SyntaxError: Unexpected keyword 'if' (line 2, column 8)",
    ),
    (
        "x = 5\ny = if (x > 3 then 1 else 2\n",
        "SyntaxError: Unexpected keyword 'if' (line 2, column 8)",
    ),
    (
        "xs = [1, 2]\ny = `${[v for v in xs if v then 1]}`\n",
        "SyntaxError: Expected ']' but found identifier 'then' (line 2, column 28)",
    ),
    (
        "x = 5\nif x > 3 y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'y' (line 2, column 10)",
    ),
    (
        "z = = 2\nx = 5\nif x > 3 then y = 1\n",
        "SyntaxError: Unexpected '=' (line 1, column 7)",
    ),
    (
        "x = 5\nif x > > 4 then y = 1\n",
        "SyntaxError: Unexpected '>' (line 2, column 10)",
    ),
    (
        "x = 5\nif x += 1 then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 2, column 11)",
    ),
    (
        "x = 5\nif x := 1 then y = 1\n",
        "SyntaxError: Expected ':' but found ':=' (line 2, column 6)",
    ),
    (
        "x = 5\nif x > 3: y = 1 else y = 2\n",
        "SyntaxError: Expected ':' but found identifier 'y' (line 2, column 22)",
    ),
    (
        "a = true\nif a then then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 2, column 6)",
    ),
    (
        "a = true\nb = false\nif a then b then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 3, column 6)",
    ),
    (
        "stated = true\nif stated then(5)\n",
        "SyntaxError: Expected ':' but found end of line (line 2, column 17)",
    ),
    (
        "class Lamp\nif $Lamp.on: 1 if $Lamp.dim else .size = 5\n",
        "SyntaxError: Unexpected '.' (line 2, column 35)",
    ),
    (
        "x = 5\nif x -= 1 then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 2, column 11)",
    ),
    (
        "x = 5\nif x *= 1 then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 2, column 11)",
    ),
    (
        "x = 5\nif x /= 1 then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 2, column 11)",
    ),
    (
        "x = 5\nif x %= 1 then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 2, column 11)",
    ),
    (
        "x = 5\nif x **= 1 then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 2, column 12)",
    ),
    (
        "x = 5\nif x &&= 1 then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 2, column 12)",
    ),
    (
        "x = 5\nif x ||= 1 then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 2, column 12)",
    ),
    (
        "s = \" a \"\nif s .= trim() then y = 1\n",
        "SyntaxError: Expected ':' but found identifier 'then' (line 2, column 16)",
    ),
    (
        "x = 5\nif x > = 3 then y = 1\n",
        "SyntaxError: Unexpected '=' (line 2, column 10)",
    ),
];

const SESSIONS: &[Session] = &[
    (
        "heat = 35\nif heat > 30 «then» fan = \"on\"\nfan\n",
        "35\non\non\n",
        "35.0\n\"on\"\n\"on\"\n",
        "",
    ),
    (
        "heat = 35\nif heat > 30 «then» fan = \"on\" «else» fan = \"off\"\nheat = 20\nfan\n",
        "35\non\n20\noff\n",
        "35.0\n\"on\"\n20.0\n\"off\"\n",
        "",
    ),
    (
        "heat = 35\nif heat > 30 «then» { fan = \"on\" } «else» { fan = \"off\" }\nfan\n",
        "35\non\non\n",
        "35.0\n\"on\"\n\"on\"\n",
        "",
    ),
    (
        "heat = 35\nif heat > 30 «then»\n    fan = \"on\"\n\nfan\n",
        "35\non\non\n",
        "35.0\n\"on\"\n\"on\"\n",
        "",
    ),
    (
        "heat = 20\nif heat > 30 «then»\n    fan = \"on\"\n«else»\n    fan = \"off\"\n\nfan\n",
        "20\noff\noff\n",
        "20.0\n\"off\"\n\"off\"\n",
        "",
    ),
    (
        "heat = 20\nif heat > 30 «then»\n    fan = \"on\"\n«else» fan = \"off\"\n\nfan\n",
        "20\noff\noff\n",
        "20.0\n\"off\"\n\"off\"\n",
        "",
    ),
    (
        "heat = 25\nif heat > 30 «then»\n    fan = \"high\"\nelse if heat > 20 «then»\n    fan = \"low\"\nelif heat > 10 «then»\n    fan = \"idle\"\n«else»\n    fan = \"off\"\n\nfan\nheat = 15\nfan\nheat = 5\nfan\n",
        "25\nlow\nlow\n15\nidle\n5\noff\n",
        "25.0\n\"low\"\n\"low\"\n15.0\n\"idle\"\n5.0\n\"off\"\n",
        "",
    ),
    (
        "heat = 25\nif heat > 30 «then» fan = \"high\" «elif» heat > 20 «then» fan = \"low\" «else» fan = \"off\"\nfan\n",
        "25\nlow\nlow\n",
        "25.0\n\"low\"\n\"low\"\n",
        "",
    ),
    (
        "heat = 25\nif heat > 30 «then» fan = \"on\" «else»\n    fan = \"off\"\n\nfan\n",
        "25\noff\noff\n",
        "25.0\n\"off\"\n\"off\"\n",
        "",
    ),
    (
        "heat = 25\nif heat > 30 «then» # too warm\n    fan = \"on\"\n«else» /* fine */\n    fan = \"off\"\n\nfan\n",
        "25\noff\noff\n",
        "25.0\n\"off\"\n\"off\"\n",
        "",
    ),
    (
        "heat = 25\nfan = «if» heat > 30 «?» \"on\" «:» \"off\"\nheat = 35\nfan\n",
        "25\noff\n35\non\n",
        "25.0\n\"off\"\n35.0\n\"on\"\n",
        "",
    ),
    (
        "heat = 25\n`fan ${«if» heat > 30 «?» \"on\" «:» \"off\"}`\n",
        "25\nfan off\n",
        "25.0\n\"fan off\"\n",
        "",
    ),
    (
        "then = 40\nif then > 30 «then» fan = then\nfan\n",
        "40\n40\n40\n",
        "40.0\n40.0\n40.0\n",
        "",
    ),
    (
        "class then\nif any then\n    y = 1\n\ny\nthen(open=true)\ny\n",
        "null\nnull\n{\"id\":\"obj:0\",\"open\":true}\n1\n",
        "null\nnull\n{\"id\":\"obj:0\",\"open\":true}\n1.0\n",
        "ReferenceError: y is not defined (line 1, column 1)\n",
    ),
    (
        "any = true\nif any «then» (x = 1)\n\nx\n",
        "true\n1\n1\n",
        "true\n1.0\n1.0\n",
        "",
    ),
    (
        "class then\nif any then .total > 100\n    all then .vip = true\n\nlarge = then(total=200)\nlarge.vip\n",
        "null\nnull\n{\"id\":\"large\",\"total\":200.0,\"vip\":true}\ntrue\n",
        "null\nnull\n{\"id\":\"large\",\"total\":200.0,\"vip\":true}\ntrue\n",
        "",
    ),
    (
        "function f(a, xs) {\nreturn (1 if a\nelse exactly 2 then\nin xs: then > 1)\n}\nf(true, [])\nf(false, [2, 3])\n",
        "null\n1\ntrue\n",
        "null\n1.0\ntrue\n",
        "",
    ),
    (
        "function g(v) { return v }\nfunction f(xs) {\nreturn [\ng(1)\n{a: 1 if exactly 2 then\nin xs: then > 1 else 2}]\n}\nf([2, 3])\nf([2, 1])\n",
        "null\nnull\n[1.0,{\"a\":1.0}]\n[1.0,{\"a\":2.0}]\n",
        "null\nnull\n[1.0,{\"a\":1.0}]\n[1.0,{\"a\":2.0}]\n",
        "",
    ),
    (
        "function f(rows) {\nreturn rows.map(row => {if exactly 2 then\nin row: then > 1: return \"two\"\nreturn \"other\"})\n}\nf([[2, 3], [2, 1]])\nf([[4, 5]])\n",
        "null\ntwo,other\ntwo\n",
        "null\n[\"two\",\"other\"]\n[\"two\"]\n",
        "",
    ),
    (
        "function f(then, b, xs) {\nif at most then (1 if b else\n2) x in xs: x > 1: return 1\nreturn 0\n}\nf(n => n, true, [2, 3])\nf(n => n, true, [2, 1])\n",
        "null\n0\n1\n",
        "null\n0.0\n1.0\n",
        "",
    ),
    (
        "class Loan\nif $Loan.days > 14 «then» $Loan.late = true «else» $Loan.late = false\na = Loan(days=20)\na.late\na.days = 3\na.late\n",
        "null\nnull\n{\"days\":20.0,\"id\":\"a\",\"late\":true}\ntrue\n3\nfalse\n",
        "null\nnull\n{\"days\":20.0,\"id\":\"a\",\"late\":true}\ntrue\n3.0\nfalse\n",
        "",
    ),
    (
        "def size(n):\n    if n > 9 «then» return \"big\"\n    «else» return \"small\"\n\nsize(12)\nsize(3)\n",
        "null\nbig\nsmall\n",
        "null\n\"big\"\n\"small\"\n",
        "",
    ),
    (
        "x = 1; if x «then»\n    y = 2\n\ny\n",
        "2\n2\n",
        "2.0\n2.0\n",
        "",
    ),
    (
        "xs = [1, 5]\nif any x in xs: x > 3 «then»\n    big = true\n\nbig\n",
        "1,5\ntrue\ntrue\n",
        "[1.0,5.0]\ntrue\ntrue\n",
        "",
    ),
    (
        "heat = 35\nif heat > 30:\n    if heat > 40 «then»\n        fan = \"high\"\n    «else»\n        fan = \"low\"\n\nfan\n",
        "35\nlow\nlow\n",
        "35.0\n\"low\"\n\"low\"\n",
        "",
    ),
    (
        "heat = 35\nif heat > 30 «then» throw \"too hot\"\nheat\n",
        "35\n35\n",
        "35.0\n35.0\n",
        "too hot (line 1, column 1)\n",
    ),
    (
        "a = true\nb = false\nif «if» a «?» b «:» true\n    y = 1\n«else»\n    y = 2\n\ny\n",
        "true\nfalse\n2\n2\n",
        "true\nfalse\n2.0\n2.0\n",
        "",
    ),
    (
        "a = false\nb = true\nc = true\nif a «then»\n    y = 1\nelse c ? «if» b «?» true «:» false : false\n    y = 2\nelse x = «if» b «?» 1 «:» 2\n    y = 3\n\ny\n",
        "false\ntrue\ntrue\n2\n2\n",
        "false\ntrue\ntrue\n2.0\n2.0\n",
        "",
    ),
    (
        "a = false\nb = true\nif («if» a «?» a «:» b) «then»\n    y = 1\n«else»\n    y = 2\n\ny\n",
        "false\ntrue\n1\n1\n",
        "false\ntrue\n1.0\n1.0\n",
        "",
    ),
    (
        "a = false\nb = true\nif a if b else b «then» y = «if» a «?» 1 «:» 2\na = true\ny\n",
        "false\ntrue\nnull\ntrue\n1\n",
        "false\ntrue\nnull\ntrue\n1.0\n",
        "",
    ),
];

const ALONE: &[Session] = &[
    (
        "x = 5\nif x = 3 then y = 1\nx\n",
        "5\n5\n",
        "5.0\n5.0\n",
        "SyntaxError: Expected '==' but found '=' (line 1, column 6)\n",
    ),
    (
        "x = 5\ny = if x = 3 then 1 else 2\nx\n",
        "5\n5\n",
        "5.0\n5.0\n",
        "SyntaxError: Expected '==' but found '=' (line 1, column 10)\n",
    ),
    (
        "x = 5\nif x = 3 then\n    y = 1\n\nx\n",
        "5\n5\n",
        "5.0\n5.0\n",
        "SyntaxError: Expected '==' but found '=' (line 1, column 6)\n",
    ),
    (
        "x = 5\nif x == 1 then y = 1 elif x = 3 then y = 2\nx\n",
        "5\n5\n",
        "5.0\n5.0\n",
        "SyntaxError: Expected '==' but found '=' (line 1, column 29)\n",
    ),
    (
        "x = 5\nb = true\nif x == 1 then y = 1 elif b y = 2\ny = if x == 1 then 1 elif b 2\nx\n",
        "5\ntrue\n5\n",
        "5.0\ntrue\n5.0\n",
        "SyntaxError: Expected ':' but found identifier 'y' (line 1, column 29)\nSyntaxError: Expected 'then' but found number 2 (line 1, column 29)\n",
    ),
    (
        "x = 5\nb = true\nif x == 1 then\n    y = 1\nelif b\n    y = 2\n\ny\n",
        "5\ntrue\n2\n2\n",
        "5.0\ntrue\n2.0\n2.0\n",
        "",
    ),
    (
        "x = 5\nb = true\nif x == 1 then\n    y = 1\nelif b then y = 2\n\ny\n",
        "5\ntrue\n2\n2\n",
        "5.0\ntrue\n2.0\n2.0\n",
        "",
    ),
    (
        "x = 5\ny = if x > 3 then 1\ny = if x > 3 then 1 else 2\ny\n",
        "5\n1\n1\n",
        "5.0\n1.0\n1.0\n",
        "SyntaxError: Expected 'else' but found end of line (line 1, column 19)\n",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spelling {
    Then,
    Accepted,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn spell(template: &str, spelling: Spelling) -> String {
    MARKS
        .iter()
        .fold(template.to_string(), |text, (mark, then, accepted)| {
            text.replace(
                mark,
                match spelling {
                    Spelling::Then => then,
                    Spelling::Accepted => accepted,
                },
            )
        })
}

fn spellings(template: &str) -> (String, String) {
    (
        spell(template, Spelling::Then),
        spell(template, Spelling::Accepted),
    )
}

fn marked_words(source: &str) -> Vec<(usize, usize)> {
    clause_tokens(source)
        .unwrap()
        .iter()
        .filter(|spanned| spanned.token == Token::Then)
        .map(|spanned| (spanned.position.line, spanned.position.column))
        .collect()
}

fn assert_only_statement_words_are_marked(template: &str) {
    let words: Vec<(usize, usize)> = template
        .match_indices("«then»")
        .map(|(start, _)| {
            let before = spell(&template[..start], Spelling::Then);
            let line = before.rsplit('\n').next().unwrap_or_default();
            (before.matches('\n').count() + 1, line.chars().count() + 1)
        })
        .collect();
    let written = spell(template, Spelling::Then);
    assert_eq!(marked_words(&written), words, "{written}");
}

fn program(source: &str) -> Program {
    parse_program(source).unwrap_or_else(|error| panic!("{source}\n{error}"))
}

fn tree(source: &str) -> Vec<Stmt> {
    program(source).statements
}

fn failure(source: &str) -> String {
    Runtime::new()
        .run(source)
        .map(|value| value.to_string())
        .expect_err(source)
        .to_string()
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

fn evaluate(source: &str) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = runtime
        .run(source)
        .unwrap_or_else(|error| panic!("{source}\n{error}"));
    json_of(&runtime, &value)
}

fn assert_one_program(written: &str, accepted: &str) {
    let (new, old) = (program(written), program(accepted));
    assert_eq!(new.statements, old.statements, "{written}\n{accepted}");
    assert_eq!(new.positions, old.positions, "{written}\n{accepted}");
}

fn run_in_both_spellings(rows: &[Row]) {
    for &(template, expected) in rows {
        let (written, accepted) = spellings(template);
        assert_one_program(&written, &accepted);
        assert_only_statement_words_are_marked(template);
        let (mut new, mut old) = (Runtime::new(), Runtime::new());
        let result = new.run(&written).map_err(|error| error.to_string());
        let accepted = old.run(&accepted).map_err(|error| error.to_string());
        assert_equivalent(&new, result.as_ref().ok(), &old, accepted.as_ref().ok());
        assert_eq!(result.as_ref().err(), accepted.as_ref().err(), "{written}");
        assert_eq!(
            result.map(|value| json_of(&new, &value)),
            expected
                .map(|text| serde_json::from_str(text).unwrap())
                .map_err(str::to_string),
            "{written}"
        );
    }
}

fn assert_mistakes(mistakes: &[Mistake]) {
    for &(source, error) in mistakes {
        assert_eq!(failure(source), error, "{source}");
    }
}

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

fn case_titled(title: &str) -> common::Case {
    let mut cases = documents()
        .into_iter()
        .flatten()
        .filter(|case| case.title == title);
    let case = cases.next().unwrap_or_else(|| panic!("{title}"));
    assert!(cases.next().is_none(), "{title}");
    case
}

fn renamed(source: &str) -> String {
    let separates = |character: char| !character.is_alphanumeric() && character != '_';
    source
        .split_inclusive(separates)
        .map(|piece| match piece.strip_prefix("then") {
            Some(rest) if rest.chars().all(separates) => format!("thus{rest}"),
            _ => piece.to_string(),
        })
        .collect()
}

fn writes_the_word(source: &str) -> bool {
    parse(source).is_ok() && parse(&renamed(source)).is_err()
}

fn run_checked(case: &common::Case) {
    let assertions = common::assertions::protected_assertions(&tree(&case.source)).len();
    assert!(assertions > 0, "{}", case.title);
    assert!(case.expected.is_some(), "{}", case.title);
    let mut runtime = Runtime::new();
    common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
}

#[test]
fn only_the_new_cases_write_the_word_and_they_run_every_assertion() {
    let mut cases = 0;
    let mut written = 0;
    for case in documents().iter().flatten() {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(writes_the_word(&case.source), new, "{}", case.title);
        if new {
            written += 1;
            run_checked(case);
        }
    }
    assert_eq!(written, own_titles().count());
    assert_eq!(cases, 1875);
}

#[test]
fn every_new_case_has_the_tree_of_its_accepted_spelling() {
    for (title, spellings) in [
        (
            SPEC_TITLES[0],
            &[
                (
                    "if temperature > 30 then fan = \"on\" else fan = \"off\"",
                    "if temperature > 30: fan = \"on\" else: fan = \"off\"",
                ),
                (
                    "if temperature < 18 then advice = \"heat\" elif temperature > 26 then advice = \"cool\" else advice = \"rest\"",
                    "if temperature < 18: advice = \"heat\" else if temperature > 26: advice = \"cool\" else: advice = \"rest\"",
                ),
            ][..],
        ),
        (
            SPEC_TITLES[1],
            &[
                ("if $Parcel.weight > 20 then", "if $Parcel.weight > 20:"),
                ("if $Parcel.weight > 2 then", "if $Parcel.weight > 2:"),
                ("else\n", "else:\n"),
            ],
        ),
        (
            SPEC_TITLES[2],
            &[(
                "if any Account.balance < 0 then throw \"overdrawn\"",
                "if any Account.balance < 0: throw \"overdrawn\"",
            )],
        ),
        (
            SPEC_TITLES[3],
            &[
                (
                    "if stock == 0 then \"empty\" else if stock < 10 then \"low\" else \"plenty\"",
                    "stock == 0 ? \"empty\" : stock < 10 ? \"low\" : \"plenty\"",
                ),
                (
                    "if stock > 0 then stock else \"none\"",
                    "stock > 0 ? stock : \"none\"",
                ),
                (
                    "if count > 10 then 9 * count else 10 * count",
                    "count > 10 ? 9 * count : 10 * count",
                ),
            ],
        ),
        (
            REFERENCE_TITLE,
            &[(
                "if visitors.now > visitors.then then trend = \"up\" else trend = \"down\"",
                "if visitors.now > visitors.then: trend = \"up\" else: trend = \"down\"",
            )],
        ),
        (
            FEATURES_TITLE,
            &[
                (
                    "if $Loan.days > 14 then $Loan.status = \"overdue\" else $Loan.status = \"on loan\"",
                    "if $Loan.days > 14: $Loan.status = \"overdue\" else: $Loan.status = \"on loan\"",
                ),
                (
                    "if $Loan.days > 14 then ($Loan.days - 14) * 0.5 else 0",
                    "$Loan.days > 14 ? ($Loan.days - 14) * 0.5 : 0",
                ),
            ],
        ),
        (
            EXAMPLES_TITLE,
            &[
                ("if turns then", "if turns:"),
                (
                    "if fuel == 0 then \"empty tank\" else \"ignition\"",
                    "fuel == 0 ? \"empty tank\" : \"ignition\"",
                ),
                ("elif lights == \"dim\" then", "elif lights == \"dim\":"),
                ("else\n", "else:\n"),
                (
                    "if fault == \"flat battery\" then \"charger\" else \"toolbox\"",
                    "fault == \"flat battery\" ? \"charger\" : \"toolbox\"",
                ),
            ],
        ),
    ] {
        let case = case_titled(title);
        let mut accepted = case.source.clone();
        for (line, spelling) in spellings {
            assert_eq!(accepted.matches(line).count(), 1, "{line}");
            accepted = accepted.replace(line, spelling);
        }
        assert!(!writes_the_word(&accepted), "{title}");
        assert_eq!(tree(&case.source), tree(&accepted), "{title}");
    }
}

#[test]
fn the_new_cases_stand_between_the_object_entries_and_the_constructor_cases() {
    let [spec, reference, features, examples] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid refuses to list a value that is not an object and restores the object",
            "Nucleoid computes floating point absolute values with fabs",
        ),
        (
            &reference,
            &[REFERENCE_TITLE],
            "Nucleoid lists ingredient swaps with Object keys, values, and entries",
            "Nucleoid initializes properties from constructor parameters",
        ),
        (
            &features,
            &[FEATURES_TITLE],
            "Object.entries keeps the rows of a settings page live",
            "Constructor parameters can assign the properties they name",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE],
            "Object.values keeps each person's circle of friends live",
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
fn the_language_reference_shows_the_reference_case() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("\n### If-then-else statements and expressions\n")
        .unwrap();
    let example = section.split("```").nth(1).unwrap();
    let case = case_titled(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
}

#[test]
fn a_statement_takes_every_body_after_the_word() {
    run_in_both_spellings(BODIES);
}

#[test]
fn a_chain_goes_on_with_else_if_elif_and_a_condition_after_else() {
    run_in_both_spellings(CHAINS);
}

#[test]
fn an_expression_after_else_is_a_condition_only_over_a_suite() {
    run_in_both_spellings(ALTERNATIVES);
    assert_one_tree(&[(
        "if a then y = 1\nelse for x of xs:\n    y = x\n",
        "if a: y = 1\nelse: for x of xs:\n    y = x\n",
    )]);
}

#[test]
fn a_loop_header_takes_the_expression() {
    run_in_both_spellings(LOOPS);
}

#[test]
fn an_else_belongs_to_the_nearest_if_that_has_none() {
    run_in_both_spellings(NESTED);
}

#[test]
fn rules_react_throw_and_fail_as_in_their_accepted_spelling() {
    run_in_both_spellings(REACTIONS);
}

#[test]
fn class_level_rules_keep_their_targets_receivers_and_reads() {
    run_in_both_spellings(CLASSES);
}

#[test]
fn an_expression_is_the_conditional_of_a_question_mark() {
    run_in_both_spellings(EXPRESSIONS);
}

#[test]
fn an_interpolation_finds_the_word_in_its_own_text() {
    run_in_both_spellings(INTERPOLATIONS);
}

#[test]
fn then_remains_a_name_beside_the_word() {
    run_in_both_spellings(NAMES);
}

#[test]
fn then_and_colon_clauses_mix_in_every_order_and_over_every_body() {
    const CLAUSES: [(&str, &str); 7] = [
        (" then", " size = #"),
        (" then", " { size = # }"),
        (" then", "\n    size = #"),
        (":", " size = #"),
        (":", " { size = # }"),
        (":", "\n    size = #"),
        ("", "\n    size = #"),
    ];
    const ENDS: [(&str, &str); 7] = [
        ("", " size = #"),
        ("", " { size = # }"),
        ("", "\n    size = #"),
        (":", " size = #"),
        (":", " { size = # }"),
        (":", "\n    size = #"),
        ("", ""),
    ];
    let suite = |body: &str| body.starts_with('\n');
    let mut chains = 0;
    for (first, first_body) in CLAUSES {
        for link in ["else if", "elif", "else"] {
            for (second, second_body) in CLAUSES {
                let bare_elif = link == "elif" && second == ":" && !suite(second_body);
                if first != " then" && (second != " then" || bare_elif)
                    || link == "else" && second != " then"
                {
                    continue;
                }
                for (last, last_body) in ENDS {
                    if second != " then"
                        && last.is_empty()
                        && !suite(last_body)
                        && !last_body.is_empty()
                    {
                        continue;
                    }
                    let chain = |[one, chained, two, three]: [&str; 4], separator: &str| {
                        let [first_body, second_body, last_body] =
                            [(first_body, "1"), (second_body, "2"), (last_body, "3")]
                                .map(|(body, size)| body.replace('#', size));
                        let end = if last_body.is_empty() {
                            String::new()
                        } else {
                            format!("{separator}else{three}{last_body}")
                        };
                        format!(
                            "if a{one}{first_body}{separator}{chained} b{two}{second_body}{end}\n"
                        )
                    };
                    let accepted = tree(&chain([":", "else if", ":", ":"], "\n"));
                    let on_one_line = !suite(first_body) && !suite(second_body);
                    for separator in [" ", "\n", "\n\n"] {
                        if separator == " " && !on_one_line {
                            continue;
                        }
                        let written = chain([first, link, second, last], separator);
                        assert_eq!(tree(&written), accepted, "{written}");
                        chains += 1;
                    }
                }
            }
        }
    }
    assert!(chains > 1_000, "{chains}");
}

#[test]
fn an_expression_stands_wherever_a_question_mark_conditional_does() {
    const PLACES: &[&str] = &[
        "r = @",
        "r := @",
        "r += @",
        "r ??:= @",
        "r is @",
        "$Step.rank = @",
        "$Step.rank is @",
        "p.rank = @",
        "def f(): return @",
        "def f() => @",
        "function f() { return @ }",
        "f = () => @",
        "f = x -> @",
        "f = lambda x: @",
        "f = (x, y) => @",
        "throw @",
        "try: throw @ catch: r = error",
        "f(@)",
        "f(1, @)",
        "f(@, 1)",
        "f(rank = @)",
        "Step(rank=@, size=1)",
        "new Step(@)",
        "Step(@, 1; 2, @)",
        "[@]",
        "[0, @, 9]",
        "r = [@ if d, 0]",
        "[@, 1; 2, @]",
        "[@ for x in xs]",
        "[x for x in @]",
        "[x for x in xs if @]",
        "r = {k: @}",
        "r = {k: @ if d, l: 0}",
        "r = {k: 1, \"l\": @}",
        "xs[@]",
        "xs[@:]",
        "xs[:@]",
        "xs[1:@]",
        "xs[::@]",
        "m[0, @]",
        "m[@, 0]",
        "m[@, :]",
        "for x of @: r = x",
        "for x of (@): r = x",
        "for k, v of @: r = v",
        "for x of xs if @: r = x",
        "repeat @: r = 1",
        "repeat @ as i: r = i",
        "repeat:\n    r = 1\nuntil @",
        "while @: r = 1",
        "r = d ? @ : 0",
        "r = d ? 0 : @",
        "r = @ if d else 0",
        "r = 0 if d else @",
        "r = (@)",
        "r = 1 + (@)",
        "r = (@) ? 1 : 2",
        "r = d ?? (@)",
        "r = `a ${@} b`",
        "r = f\"a {@} b\"",
        "r = \"a ${@} b\"",
        "r = any x in xs: @",
        "r = xs.map(x => @)",
        "r = xs.filter(x -> @)",
        "assert: (@), 1",
        "assert: @, 1",
        "suppose x = (@): y",
        "suppose x = @: y",
        "solve x in @: x > 1",
        "solve x in xs: @",
        "minimize x in xs: @",
        "if @: r = 1",
        "if (@): r = 1",
        "if d: r = @",
        "if d: r = 0 else: r = @",
        "if @\n    r = 1",
        "if r = @\n    s = 1",
        "if d ? 0 : @\n    r = 1",
        "if d: r = 0\nelse r = @\n    s = 1",
        "if d: r = 0\nelse d ? @ : 0:\n    r = 1",
        "if d «then» r = 0\nelse r = @\n    s = 1",
        "if d «then» r = 0\nelse d ? @ : 0:\n    r = 1",
        "if d «then» r = 0\nelse d ? 0 : @\n    r = 1",
        "together:\n    r = @\n    s = @",
        "class Box(this.size):\n    this.rank = @",
        "delete xs[@]",
        "why (@)",
    ];
    const FORMS: [&str; 11] = [
        "«if» c «?» 1 «:» 2",
        "«if» c «?» 1 «:if» d «?» 2 «:» 3",
        "«if» c «?» 1 «:» «if» d «?» 2 «:» 3",
        "«if» c «?» «if» d «?» 1 «:» 2 «:» 3",
        "«if» c «?» d ? 1 : 2 «:» 3",
        "«if» c «?» 1 «:» 2 if d else 3",
        "«if» then > 1 «?» then «:» -then",
        "«if» c and (d or not e) «?» f(1, [2]) «:» {k: 3}",
        "«if» c «?» x is not null «:» x is d",
        "«if(» x is 3 or 4 «)?» n |> why «:» 0",
        "«if(» all distinct v in xs: v «)?» 1 «:» none w in ys: w > 2",
    ];
    for place in PLACES {
        let mut accepted = 0;
        for form in FORMS {
            let template = place.replace('@', form);
            let (written, twin) = spellings(&template);
            let read = parse(&twin).ok();
            if read.is_some() {
                accepted += 1;
                assert_only_statement_words_are_marked(&template);
            }
            assert_eq!(parse(&written).ok(), read, "{written}\n{twin}");
        }
        assert!(accepted >= FORMS.len() - 3, "{accepted} {place}");
    }
}

const ROLES: [&str; 9] = [
    "if @ «then» r = 1 «else» r = 2",
    "if @ «then»\n    r = 1\n«else»\n    r = 2",
    "r = «if(» @ «)?» 1 «:» 2",
    "r = «if» c «?» @ «:» 0",
    "r = «if» c «?» 0 «:» @",
    "if c «then» r = @ «else» r = 0",
    "if c «then» r = 0 «else» r = @",
    "if d «then» r = 0\nelse @\n    r = 1",
    "if d «then»\n    r = 0\nelse @:\n    r = 1\n«else»\n    r = 2",
];

#[test]
fn every_construct_stands_in_every_part_of_a_conditional() {
    const CONSTRUCTS: &[&str] = &[
        "exactly 2 v in xs: v > 1",
        "at least 50% v in xs: v > 1",
        "none v in xs: v > 5",
        "one v in xs: v > 2",
        "most v in xs: v > 1",
        "count v in xs: v > 1",
        "the v in xs: v > 2",
        "first v in xs: v > 1",
        "last v in xs: v > 1",
        "those v in xs: v > 1",
        "all v in xs if v > 1: v > 1",
        "any v in xs, w in ys: v == w",
        "all distinct v in xs: v",
        "all equal v in xs: v > 0",
        "all consecutive v, w in xs: w > v",
        "any Step.next",
        "m[0, 1]",
        "m[:, 0]",
        "xs[0:2]",
        "xs[::2]",
        "[1, 2; 3, 4]",
        "Step(1, 2; 3, 4)",
        "o.{a, b}",
        "{...o, k: 2}",
        "{**o, k: 2}",
        "x ** 2 > 4",
        "x ?? throw \"none\"",
        "n ?? 4",
        "[1 if c, 2 if x > 5]",
        "{k: 1 if c, l: 2}",
        "[v * 2 for v in xs if v > 1]",
        "x > 1 and < 5",
        "x in xs",
        "x not in xs",
        "x in 1..=5",
        "1 < x < 5",
        "xs.reduce((+))",
        "xs.map(v -> v * 2)",
        "xs.filter(v => v > 1).length",
        "m.map(([v, w]) -> v + w)",
        "v => v > 1",
        "Step.filter(.kind).length",
        "why total",
        "affects x |> nodes",
        "total |> why |> farthest |> holds",
        "n |> why",
        "model |> isolated",
        "x@previous",
        "x@first",
        "x@1 == 2",
        "`${x}!`",
        "f\"{x}\"",
        "\"${x}\"",
        "typeof x == \"number\"",
        "x > 1 ? 1 : 2",
        "1 if c else 2",
        "twice(x) > 4",
        "new Step()",
        "{1: \"one\"}[1]",
        "{a: 1}",
        "[]",
        "-x",
        "!c",
        "not c",
        "(x)",
        "null",
        "\"then\"",
        "a.next.kind",
        "$Step.kind",
        "5",
        "at least 2 v in xs: v > 1",
        "any v in xs: any w in ys: w > v",
        "all v in xs: (v > 0 if v < 2 else true)",
        "sum of xs",
        "x@previous < x",
        "exactly o.any v in xs: v > 1",
        "at least o.all v in xs: v > 1",
        "exactly o.exactly(1) v in xs: v > 1",
        "exactly f(exactly 1 w in ys: w > 1).count v in xs: v > 1",
        "exactly («if(» one w in ys: w > 1 «)?» 1 «:» 2) v in xs: v > 1",
        "exactly xs[0]@first v in ys: v > 1",
        "at least [1, 2].length v in xs: v > 1",
    ];
    for construct in CONSTRUCTS {
        for role in ROLES {
            let template = role.replace('@', construct);
            let (written, accepted) = spellings(&template);
            assert_one_program(&written, &accepted);
            assert_only_statement_words_are_marked(&template);
        }
    }
    const NAMED: &[&str] = &[
        "then",
        "then + 1",
        "1 + then",
        "then - 1",
        "-then",
        "!then",
        "not then",
        "then > 1",
        "x == then",
        "then == then",
        "x < then < 9",
        "then and c",
        "c or then",
        "then in xs",
        "x in then",
        "x not in then",
        "then not in xs",
        "then ?? 1",
        "n ?? then",
        "(then)",
        "[then]",
        "[then, then]",
        "{then: then}",
        "{...then, b: 2}",
        "then.size",
        "then[0]",
        "then(4)",
        "then()",
        "then.then",
        "o.then",
        "o.then.size",
        "o.then(1)",
        "xs[then]",
        "xs[then:]",
        "xs[:then]",
        "f(then)",
        "f(then = 2)",
        "f(1, then)",
        "`${then}`",
        "f\"{then}\"",
        "then ? then : then",
        "x if then else then",
        "then => then",
        "then -> then",
        "(then, v) => then",
        "any then in xs: then > 1",
        "any then.size > 1",
        "all then in xs, v in ys: then != v",
        "count then in xs: then",
        "xs.map(then -> then)",
        "[then for then in xs if then > 1]",
        "then@previous",
        "typeof then == \"number\"",
        "x > 1 and then",
        "then is not null",
    ];
    for construct in NAMED {
        let mut accepted = 0;
        for role in ROLES {
            let (written, twin) = spellings(&role.replace('@', construct));
            let read = parse(&twin).ok();
            accepted += usize::from(read.is_some());
            assert_eq!(parse(&written).ok(), read, "{written}\n{twin}");
        }
        assert!(accepted >= ROLES.len() - 1, "{accepted} {construct}");
    }
    for (construct, parts) in [
        ("x is 3 or 4", &[0, 1, 2, 3, 4, 6, 7, 8][..]),
        ("status is READY", &[0, 1, 2, 3, 4, 6, 7, 8]),
        ("status is not READY", &[0, 1, 2, 3, 4, 6, 7, 8]),
        ("lambda v: v > 1", &[4, 5, 6]),
        ("/b+/.test(s)", &[0, 1, 2, 4, 5, 6, 7, 8]),
        ("a.next+", &[0, 2, 3, 4, 5, 6, 7, 8]),
        ("a.next*", &[0, 2, 3, 4, 5, 6, 7, 8]),
        ("b in a.next+", &[0, 2, 3, 4, 5, 6, 7, 8]),
        ("a.(next, back)+", &[0, 2, 3, 4, 5, 6, 7, 8]),
        ("xs[0] is \"s\"", &[0, 1, 2, 3, 4, 6, 7, 8]),
    ] {
        for &part in parts {
            let (written, accepted) = spellings(&ROLES[part].replace('@', construct));
            assert_one_program(&written, &accepted);
        }
    }
}

#[test]
fn a_variable_named_like_a_word_of_the_language_is_a_condition() {
    for name in [
        "all", "any", "every", "none", "most", "one", "the", "first", "last", "those", "latest",
        "exactly", "count", "sum", "why", "affects", "stated", "derived", "suppose", "solve",
        "minimize", "previous", "repeat", "while", "assert", "elseif",
    ] {
        for template in [
            "@ = true\nif @ «then» r = 1 «else» r = 2\nr",
            "@ = true\nif @ «then» { r = 1 }\nr",
            "@ = true\nif not @ «then» r = 1 «elif» @ «then» r = 2\nr",
            "@ = true\nr = «if» @ «?» 1 «:» 2\nr",
            "@ = true\nr = «if» true «?» @ «:» 2\nr",
        ] {
            let (written, accepted) = spellings(&template.replace('@', name));
            assert_one_program(&written, &accepted);
            assert_eq!(evaluate(&written), evaluate(&accepted), "{written}");
        }
    }
}

fn assert_one_tree(pairs: &[(&str, &str)]) {
    for (written, accepted) in pairs {
        assert_eq!(tree(written), tree(accepted), "{written}\n{accepted}");
    }
}

#[test]
fn an_accepted_program_keeps_its_reading_of_then() {
    assert_one_tree(&[
        ("if then\n    y = 1\n", "if then:\n    y = 1\n"),
        ("if x == then\n    y = 1\n", "if x == then:\n    y = 1\n"),
        ("if any then\n    y = 1\n", "if any then:\n    y = 1\n"),
        (
            "if not then\n    y = 1\nelse\n    y = 2\n",
            "if not then:\n    y = 1\nelse:\n    y = 2\n",
        ),
        (
            "if o.next+ then\n    y = 1\n",
            "if o.next + then:\n    y = 1\n",
        ),
        (
            "if goal in o.next* then\n    y = 1\n",
            "if goal in o.next * then:\n    y = 1\n",
        ),
        (
            "if a: y = 1 else: y = 2 then",
            "if a: y = 1 else: y = 2\nthen",
        ),
        ("if a: then y = 1", "if a: then\ny = 1"),
        ("if a: b then b = 2", "if a: b\nthen\nb = 2"),
        ("x = 1 if a: then = 2", "x = 1\nif a: then = 2"),
        ("if a: then => 2 else: 3", "if a: (then => 2) else: 3"),
        ("y = a ? then : then", "y = (a) ? (then) : (then)"),
        ("y = then if then else then", "y = (then) ? (then) : (then)"),
        ("a then b", "a\nthen\nb"),
    ]);
    for (named, renamed) in [
        ("def f(then) => then + 1\nf(2)", "def f(n) => n + 1\nf(2)"),
        (
            "ys = [then for then in [1, 2] if then > 1]\nys",
            "ys = [n for n in [1, 2] if n > 1]\nys",
        ),
        (
            "class Step\na = Step(then=3)\nif a.then > 2: a.then = 5\na.then",
            "class Step\na = Step(n=3)\nif a.n > 2: a.n = 5\na.n",
        ),
    ] {
        assert_eq!(evaluate(named), evaluate(renamed), "{named}");
    }
}

#[test]
fn elif_begins_a_condition_after_a_branch_that_then_opens() {
    assert_one_tree(&[
        ("if a then y = 1 elif: y = 2", "if a: y = 1 else: y = 2"),
        (
            "if a then\n    y = 1\nelif:\n    y = 2\n",
            "if a:\n    y = 1\nelse:\n    y = 2\n",
        ),
        (
            "if a then y = 1\nelif\n    y = 2\n",
            "if a: y = 1\nelse:\n    y = 2\n",
        ),
        (
            "if a then y = 1 elif b: y = 2 else: y = 3",
            "if a: y = 1 else if b: y = 2 else: y = 3",
        ),
        (
            "if a then y = 1\nelif b\n    y = 2\nelse\n    y = 3\n",
            "if a: y = 1\nelse if b:\n    y = 2\nelse:\n    y = 3\n",
        ),
        (
            "if a then y = 1 elif b: y = 2 elif c then y = 3 elif d: y = 4",
            "if a: y = 1 else if b: y = 2 else if c: y = 3 else if d: y = 4",
        ),
        ("if a then y = 1 else b y = 2", "if a: y = 1 else: b\ny = 2"),
        ("y = if a then 1 else b", "y = a ? 1 : b"),
        ("if a: y = 1 elif: y = 2", "if a: y = 1 else: y = 2"),
        (
            "if a:\n    y = 1\nelif b\n    y = 2\n",
            "if a:\n    y = 1\nelse if b:\n    y = 2\n",
        ),
        (
            "if o.elif then y = o.elif elif o.elif then y = 2",
            "if o.elif: y = o.elif else if o.elif: y = 2",
        ),
        (
            "y = if o.elif then o.elif elif o.elif then 2 else 3",
            "y = o.elif ? o.elif : o.elif ? 2 : 3",
        ),
    ]);
}

#[test]
fn a_statement_that_a_conditional_follows_or_holds_keeps_its_reading() {
    assert_one_tree(&[
        ("x = 1 if c then 2 else 3", "x = 1\nif c: 2 else: 3"),
        ("if c then a = 1 b = 2", "if c: a = 1\nb = 2"),
        (
            "y = suppose x = 9: if x > 6 then 1 else 2",
            "y = suppose x = 9: if x > 6: 1 else: 2",
        ),
        (
            "y = {...if c then o else {}, k: 1}",
            "y = {...c ? o : {}, k: 1}",
        ),
        (
            "y = {**if c then o else {}, k: 1}",
            "y = {**c ? o : {}, k: 1}",
        ),
        (
            "for x of xs if x > 1: if x > 2 then y = x else y = 0",
            "for x of xs if x > 1: if x > 2: y = x else: y = 0",
        ),
    ]);
}

#[test]
fn an_equals_sign_in_a_condition_is_named() {
    for &(source, error) in ASSIGNED {
        assert!(
            error.starts_with("SyntaxError: Expected '==' but found '=' (line "),
            "{error}"
        );
        assert_eq!(failure(source), error, "{source}");
    }
}

#[test]
fn an_equals_sign_that_assigns_runs() {
    for (source, expected) in [
        ("x = 5\nif (x = 3) then y = x\ny", json!(3)),
        ("x = 5\nif x = 3: y = x\ny", json!(3)),
        ("x = 5\nif x = 3\n    y = x\ny", json!(3)),
        ("x = 5\nif x > 3 then x = 1\nx", json!(1)),
        ("x = 5\nif x > 7 then y = 1 else y = 2\ny", json!(2)),
        (
            "x = 5\nthen = 7\nif x > 7 then y = 1 else y = 2 then\n[then, y]",
            json!([7, 2]),
        ),
        (
            "x = 5\nif x == 1 then y = 1\nelif x = 3\n    y = x\ny",
            json!(3),
        ),
        (
            "def f(n = 1) => n\nif f(n = 0) then y = 1 else y = f(n = 2)\ny",
            json!(2),
        ),
        (
            "class Step\nif Step(size=2).size == 2 then y = 1\ny",
            json!(1),
        ),
        ("x = 3\nif x in 1..=5 then y = 1\ny", json!(1)),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn a_mistake_is_reported_where_it_is() {
    assert_mistakes(MISTAKES);
}

#[test]
fn an_unfinished_conditional_names_what_is_missing() {
    assert_mistakes(UNFINISHED);
}

#[test]
fn every_other_program_keeps_its_accepted_error() {
    assert_mistakes(KEPT);
}

#[test]
fn a_mistake_of_another_feature_is_that_of_the_accepted_spelling() {
    for template in [
        "xs = [1]\ny = «if» xs |> widest «?» 1 «:» 2\n",
        "xs = [1]\ny = «if» xs «?» xs |> widest «:» 2\n",
        "xs = [1]\nif xs «then» y = xs |> widest\n",
        "xs = [1]\nif xs |> widest «then» y = 1\n",
        "c = true\nxs = «if» c «?» 1 «:» 2, 3\n",
        "if a «then» b = 1\nif x > 3: y = 1 elif x > 1: y = 2\n",
        "if a «then» b = 1\nif x > 3: y = 1 elif x > 1 y = 2\n",
        "if a «then» b = 1\nif x > 3: { y = 1 } elif x > 1 { y = 2 }\n",
    ] {
        let (written, accepted) = spellings(template);
        let [new, old] = [&written, &accepted].map(|source| {
            parse_program(source)
                .map(|program| (program.statements, program.positions))
                .map_err(|error| error.to_string())
        });
        assert_eq!(new, old, "{written}");
    }
}

#[test]
fn double_braces_keep_the_word_as_text() {
    for (source, expected) in [
        (
            "x = 5\n\"{{(if x > 3 then 1 else 2)}}\"",
            "{{(if x > 3 then 1 else 2)}}",
        ),
        (
            "x = 5\n\"{{if x > 3 then 1 else 2}} {{x}}\"",
            "{{if x > 3 then 1 else 2}} 5",
        ),
        ("x = 5\n\"{{(x > 3 ? 1 : 2)}}\"", "1"),
        (
            "x = 5\nif x > 3 then y = \"{{(if x then 1 else 2)}}{{x}}\"\ny",
            "{{(if x then 1 else 2)}}5",
        ),
    ] {
        assert_eq!(evaluate(source), json!(expected), "{source}");
    }
}

fn offset(source: &str, position: Position) -> usize {
    let line_start: usize = source
        .split_inclusive('\n')
        .take(position.line - 1)
        .map(str::len)
        .sum();
    let column: usize = source[line_start..]
        .chars()
        .take(position.column - 1)
        .map(char::len_utf8)
        .sum();
    line_start + column
}

fn line_end(source: &str, line: usize) -> usize {
    let through: usize = source.split_inclusive('\n').take(line).map(str::len).sum();
    source[..through].trim_end().len()
}

fn with_then(source: &str) -> (String, usize) {
    let original = tree(source);
    let keeps_tree = |text: &str| parse(text).is_ok_and(|statements| statements == original);
    let mut text = source.to_string();
    let mut headers = 0;
    let tokens = tokenize(source).unwrap();
    for (index, spanned) in tokens.iter().enumerate().rev() {
        if !matches!(spanned.token, Token::Keyword(Keyword::If | Keyword::Else)) {
            continue;
        }
        let written = tokens[index + 2..].iter().find_map(|spanned| {
            let mut candidate = text.clone();
            match spanned.token {
                Token::Colon => {
                    let colon = offset(source, spanned.position);
                    candidate.replace_range(colon..=colon, " then");
                }
                Token::Newline => {
                    candidate.insert_str(line_end(source, spanned.position.line), " then");
                }
                _ => return None,
            }
            keeps_tree(&candidate).then_some(candidate)
        });
        if let Some(written) = written {
            text = written;
            headers += 1;
        }
    }
    let tokens = tokenize(&text).unwrap();
    for pair in tokens.windows(2).rev() {
        if pair[0].token == Token::Keyword(Keyword::Else) && pair[1].token == Token::Colon {
            text.remove(offset(&text, pair[1].position));
        }
    }
    assert!(keeps_tree(&text), "{source}\n{text}");
    (text, headers)
}

#[test]
fn every_if_statement_of_an_earlier_record_can_be_written_with_then() {
    let mut programs = 0;
    for entry in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("dataset")).unwrap() {
        let path = entry.unwrap().path();
        let number: Option<usize> = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix("nucleoid.synth."))
            .and_then(|name| name.strip_suffix(".jsonl"))
            .and_then(|number| number.parse().ok());
        if number.is_none_or(|number| number >= 274) {
            continue;
        }
        for line in fs::read_to_string(&path).unwrap().lines() {
            let record: Record = serde_json::from_str(line).unwrap();
            let statements = format!("{:?}", tree(&record.code)).matches("If {").count();
            let guarded = record
                .code
                .lines()
                .any(|line| line.contains("for ") && line.contains(" if "));
            if statements == 0 || guarded {
                continue;
            }
            let (written, headers) = with_then(&record.code);
            assert_eq!(headers, statements, "{}\n{written}", record.id);
            programs += 1;
        }
    }
    assert!(programs > 300, "{programs}");
}

fn before_each_token(source: &str, inserted: &str) -> String {
    let mut text = source.to_string();
    for spanned in tokenize(source).unwrap().iter().rev() {
        let start = offset(source, spanned.position);
        let line = source[..start].rsplit('\n').next().unwrap_or_default();
        let layout = matches!(
            spanned.token,
            Token::Newline | Token::Indent | Token::Dedent | Token::Eof
        );
        if !layout && line.ends_with(' ') && !line.trim().is_empty() {
            text.insert_str(start, inserted);
        }
    }
    text
}

fn each_line(source: &str, change: impl Fn(&str) -> String) -> String {
    source
        .lines()
        .map(|line| {
            if line.trim().is_empty() {
                line.to_string()
            } else {
                change(line)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn layouts(source: &str) -> [String; 8] {
    [
        source.replace('\n', "\r\n"),
        each_line(source, |line| {
            let code = line.trim_start_matches(' ');
            format!("{}{code}", "\t".repeat((line.len() - code.len()) / 4))
        }),
        each_line(source, |line| format!("{line} # if so then else")),
        each_line(source, |line| format!("{line} // if so then else")),
        each_line(source, |line| {
            let code = line.trim_start_matches(' ');
            let indentation = &line[..line.len() - code.len()];
            format!("\n{indentation}# if so then else\n{line}")
        }),
        before_each_token(source, "   "),
        before_each_token(source, "/* then */ "),
        format!("{source}\n\n    \n"),
    ]
}

#[test]
fn every_layout_reads_both_spellings_alike() {
    for (template, _) in [
        BODIES,
        CHAINS,
        LOOPS,
        NESTED,
        REACTIONS,
        CLASSES,
        EXPRESSIONS,
        INTERPOLATIONS,
        NAMES,
    ]
    .into_iter()
    .flatten()
    {
        let (written, accepted) = spellings(template);
        let expected = tree(&written);
        for (written, accepted) in layouts(&written).iter().zip(layouts(&accepted)) {
            assert_eq!(tree(written), expected, "{written}");
            assert_eq!(tree(&accepted), expected, "{accepted}");
        }
    }
}

fn nest([head, opening, core, closing]: [&str; 4], depth: usize) -> String {
    format!(
        "{head}{}{core}{}",
        opening.repeat(depth),
        closing.repeat(depth)
    )
}

fn nested_suites(header: &str, depth: usize) -> String {
    let mut lines: Vec<String> = (0..depth)
        .map(|level| format!("{}{header}", "    ".repeat(level)))
        .collect();
    lines.push(format!("{}y = 1", "    ".repeat(depth)));
    lines.join("\n")
}

fn on_a_large_stack(check: fn()) {
    thread::Builder::new()
        .stack_size(LARGE_STACK)
        .spawn(check)
        .unwrap()
        .join()
        .unwrap();
}

const DEPTHS: [usize; 22] = [
    1, 10, 20, 30, 40, 50, 60, 62, 63, 64, 65, 80, 100, 127, 128, 129, 200, 256, 300, 500, 1_000,
    3_000,
];

#[test]
fn a_deep_program_stops_where_its_accepted_spelling_stops() {
    on_a_large_stack(|| {
        let read = |source: &str| {
            parse(source)
                .map_err(|error| error.to_string().split(" (line").next().map(str::to_string))
        };
        for shape in [
            ["", "if a «then» ", "y = 1", ""],
            ["", "if a «then» ", "y = 1", " «else» y = 2"],
            ["", "if a «then» { ", "y = 1", " }"],
            ["y = ", "«if» a «?» ", "1", " «:» 2"],
            ["y = ", "«if» b «?» 1 «:» ", "2", ""],
            ["y = «if» b «?» 1", " «:if» b «?» 1", " «:» 2", ""],
            [
                "if b «then» y = 1",
                "\nelse if b «then» y = 1",
                "\n«else» y = 2",
                "",
            ],
            [
                "if b «then» y = 1",
                " «elif» b «then» y = 1",
                " «else» y = 2",
                "",
            ],
            [
                "if b «then»\n    y = 1",
                "\nelif b «then»\n    y = 1",
                "\n«else»\n    y = 2",
                "",
            ],
            [
                "if b «then» y = 1",
                "\nelse b and (b)\n    y = 1",
                "\nelse: y = 2",
                "",
            ],
            ["", "if a «then» x = 1 «else» x = 2; ", "x", ""],
            ["", "if ", "a «then» y = 1", ""],
            ["if a «then» y = 1", " «else»", " y = 2", ""],
            ["if a «then» y = 1", " then", "", ""],
            ["y = ", "(«if» a «?» ", "", ""],
            ["y = ", "(«if» a «?» ", "1", " «:» 2)"],
            ["y = ", "[«if» a «?» ", "1", " «:» 2]"],
            ["y = ", "f(«if» a «?» ", "1", " «:» 2)"],
            ["y = ", "[1].map(x => «if» a «?» ", "1", " «:» 2)"],
            ["y = ", "`${«if» a «?» ", "1", " «:» 2}`"],
            ["if a", " and a", " «then» y = 1 «else» y = 2", ""],
            [
                "if then == 1",
                " and then == 1",
                " «then» y = then «else» y = 2",
                "",
            ],
        ] {
            for depth in DEPTHS {
                let (written, accepted) = spellings(&nest(shape, depth));
                assert_eq!(read(&written), read(&accepted), "{shape:?} {depth}");
            }
        }
        for depth in DEPTHS {
            let (written, accepted) = spellings(&nested_suites("if a «then»", depth));
            assert_eq!(read(&written), read(&accepted), "{depth}");
        }
        let conditions = ["y = ", "(«if» ", "a", " «?» 1 «:» 2)"];
        for depth in DEPTHS {
            let (written, accepted) = spellings(&nest(conditions, depth));
            if depth <= 30 {
                assert_eq!(read(&written), read(&accepted), "{depth}");
            } else {
                assert_eq!(
                    read(&written).unwrap_err().as_deref(),
                    Some("SyntaxError: Expressions are nested too deeply"),
                    "{depth}"
                );
            }
        }
    });
}

#[test]
fn a_long_program_is_read_in_linear_time() {
    on_a_large_stack(|| {
        for (parts, length, accepted) in [
            (["", "if a then x = 1 else x = 2\n", "", ""], 20_000, true),
            (["", "x = 1 if a then x = 2 ", "", ""], 20_000, true),
            (["", "y = if a then 1 else 2\n", "", ""], 20_000, true),
            (["y = [", "if a then 1 else 2, ", "3]", ""], 20_000, true),
            (
                ["y = [", "then, ", "if then then then else then]", ""],
                20_000,
                true,
            ),
            (["if a then x = 1", " then", "", ""], 20_000, true),
            (["if a then x = 1\n", ";\n", "x = 2", ""], 100_000, true),
            (["y = `", "${if a then 1 else 2} ", "`", ""], 1_000, true),
            (["y = ", "if a ", "then 1 else 2", ""], 20_000, false),
            (["y = ", "(if a then ", "", ""], 20_000, false),
            (["if a then y = 1\n", "x = = 1\n", "", ""], 20_000, false),
            (["y = ", "exactly (", "", ""], 100_000, false),
            (
                ["y = ", "exactly (", "\nif a then x = 1", ""],
                100_000,
                false,
            ),
            (
                ["y = a", ".exactly(1)", "\nif a then x = 1", ""],
                40_000,
                false,
            ),
        ] {
            let source = nest(parts, length);
            let started = Instant::now();
            let read = parse(&source);
            assert!(started.elapsed() < Duration::from_secs(30), "{parts:?}");
            assert_eq!(read.is_ok(), accepted, "{parts:?}");
        }
    });
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-if-then-else-{label}-{}.nuc",
            std::process::id()
        ));
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        Self(path)
    }

    fn run(&self, source: &str, options: &[&str]) -> Output {
        fs::write(&self.0, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .args(options)
            .arg(&self.0)
            .output()
            .unwrap()
    }
}

impl Drop for SourceFile {
    fn drop(&mut self) {
        fs::remove_file(&self.0).unwrap();
    }
}

#[test]
fn a_file_prints_what_its_accepted_spelling_prints() {
    let file = SourceFile::new("spellings");
    for template in [
        "heat = 20\nif heat > 30 «then» fan = \"on\" «else» fan = \"off\"\nheat = 35\nfan\n",
        "class Loan\nif $Loan.days > 14 «then»\n    $Loan.late = true\nelse if $Loan.days > 7 «then»\n    $Loan.soon = true\n«else» $Loan.late = false\nLoan(days=20)\nLoan(days=9)\nLoan.map(l -> l.late)\n",
        "stock = 4\nlevel = «if» stock < 5 «?» \"low\" «:» \"fine\"\nlabel = `${«if» stock > 0 «?» stock «:» \"none\"} left`\n[level, label]\n",
        "n = 5\nif n > 3 «then» throw \"too many\"\n",
        "n = 5\nif n > 3 «then» m = missing\n",
    ] {
        let (written, accepted) = spellings(template);
        for options in [
            &[][..],
            &["--json"],
            &["--graph"],
            &["--json", "--graph"],
            &["--check"],
        ] {
            let (new, old) = (file.run(&written, options), file.run(&accepted, options));
            assert_eq!(new.status, old.status, "{options:?} {written}");
            assert_eq!(new.stdout, old.stdout, "{options:?} {written}");
            assert_eq!(new.stderr, old.stderr, "{options:?} {written}");
        }
    }
}

#[test]
fn a_file_with_a_mistake_reports_its_place() {
    let file = SourceFile::new("mistakes");
    for (source, error) in [
        (
            "x = 5\ny = if x > 3 then 1\n",
            "SyntaxError: Expected 'else' but found end of line (line 2, column 19)\n",
        ),
        (
            "x = 5\nif x = 3 then y = 1\n",
            "SyntaxError: Expected '==' but found '=' (line 2, column 6)\n",
        ),
    ] {
        for options in [&[][..], &["--json"], &["--check"]] {
            let output = file.run(source, options);
            assert!(!output.status.success(), "{options:?} {source}");
            assert!(output.stdout.is_empty(), "{options:?} {source}");
            assert_eq!(String::from_utf8(output.stderr).unwrap(), error);
        }
    }
}

fn typed(source: &str, options: &[&str]) -> (String, String) {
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
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{source}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let (_, values) = stdout.split_once(BANNER_END).unwrap();
    (
        values.to_string(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn assert_typed(source: &str, plain: &str, json: &str, errors: &str) {
    for (options, values) in [(&["--plain"][..], plain), (&["--plain", "--json"], json)] {
        for newline in ["\n", "\r\n"] {
            let entered = format!("{source}.exit\n").replace('\n', newline);
            assert_eq!(
                typed(&entered, options),
                (values.to_string(), errors.to_string()),
                "{options:?}\n{source}"
            );
        }
    }
}

#[test]
fn a_typed_session_runs_as_in_its_accepted_spelling() {
    for (template, plain, json, errors) in SESSIONS {
        let (written, accepted) = spellings(template);
        assert_typed(&written, plain, json, errors);
        if written != accepted {
            assert_typed(&accepted, plain, json, errors);
        }
    }
}

#[test]
fn a_typed_mistake_is_reported_at_once_and_the_session_goes_on() {
    for (source, plain, json, errors) in ALONE {
        assert_typed(source, plain, json, errors);
    }
}

#[test]
fn clause_tokens_marks_the_words_that_open_a_branch_of_a_statement() {
    for (source, words) in [
        ("if a then b = then", &[(1, 6)][..]),
        ("if a then b else c then d\nthen", &[(1, 6), (1, 20)]),
        ("if a then\n    b\nelif c then d", &[(1, 6), (3, 8)]),
        ("if a: b\nelse c then d", &[(2, 8)]),
        ("if a:\n    b\nif c then d", &[(3, 6)]),
        ("if a: if b then c", &[(1, 12)]),
        ("if a then if b then c else d", &[(1, 6), (1, 16)]),
        ("{ if a then b }", &[(1, 8)]),
        ("x = 1 if a then b", &[(1, 12)]),
        ("x = y if a then b", &[(1, 12)]),
        ("x = 1; if a then b", &[(1, 13)]),
        ("pass if a then b", &[(1, 11)]),
        ("f(1) if a then b", &[(1, 11)]),
        ("if a then b; if c then d", &[(1, 6), (1, 19)]),
        ("if a then x = if b then c else d", &[(1, 6)]),
        ("if a then x = b if c else if d then e else f", &[(1, 6)]),
        (
            "if a then x = if b then c else d else if e then f",
            &[(1, 6), (1, 44)],
        ),
        (
            "if a then x = if b then 1 else lambda: 2 else if c then d",
            &[(1, 6), (1, 52)],
        ),
        ("if x ? if a then b else c : d then e", &[(1, 31)]),
        ("if all v in if a then b else c: v then d", &[(1, 35)]),
        ("if exactly xs[1] v in xs: v then b", &[(1, 29)]),
        ("if exactly xs[1) v in xs: v then b", &[]),
        ("if a then b then (c)", &[(1, 13)]),
        ("if a then return o.{b} + then (c)", &[(1, 6)]),
        ("if o.(a) - then (b): c", &[]),
        ("if (o.(a)) then\n    b", &[(1, 12)]),
        ("if (if a then b else c) then d", &[(1, 25)]),
        ("for v of if a then b else c: if v then d", &[(1, 35)]),
        ("y = [1, if a then b else c]; if y then z", &[(1, 35)]),
        ("then = 1\nif then: then", &[]),
        ("x = (if then > 1 then then else 0)", &[]),
        ("x = if a then b else if c then d else e", &[]),
        ("x = if a then b elif c then d else e", &[]),
        ("if if a then b else c", &[]),
        ("return if a then b else c", &[]),
        ("`${if a then b else c}`", &[]),
        ("if any then b", &[(1, 8)]),
        ("if any then if b then c", &[(1, 18)]),
        ("if any then { b }", &[(1, 8)]),
        ("if any then (b)", &[]),
        ("if all then [b]", &[]),
        ("if every then .b > 1", &[]),
        ("if why then - 1", &[]),
        ("if o.next+ then + 1", &[]),
        ("if o.(next)* then / 2", &[]),
        ("if any then !in b", &[]),
        ("if any then not in b", &[]),
        ("if any then @first", &[]),
        ("if any then if b else c", &[]),
        ("else any then (b)", &[]),
        ("if (any) then (b)", &[(1, 10)]),
        ("if a then", &[(1, 6)]),
        ("if if a then b else c then", &[]),
        ("else a then", &[(1, 8)]),
        ("while if a then", &[]),
        ("repeat if a then", &[]),
        ("until if a then", &[]),
        ("o.while if a then b", &[(1, 14)]),
        ("while a: if b then c", &[(1, 15)]),
        ("while maximize > 3: if a then b", &[(1, 26)]),
        ("the v in xs: if v then b else c", &[]),
        ("f = x => { if x then y }", &[(1, 17)]),
        ("f = x -> { if x then y }", &[(1, 17)]),
        ("f(function(x) { if x then y })", &[]),
        ("y = [1].map(x => {if exactly 2 then", &[]),
        ("y = [\ng(1)\n{a: 1 if c then 2}]", &[]),
        ("if f(a) then y = [1]", &[(1, 9)]),
        ("if a then f(1)", &[(1, 6)]),
        ("if a then f(", &[]),
        ("if a then b = 1\nelse f(", &[(1, 6)]),
        ("if a then {\n    if b then f(1)", &[(1, 6), (2, 10)]),
        ("if a then {\n    if b then f(", &[(1, 6)]),
        ("if at least then (", &[]),
        ("b = 1\nif at least then (", &[]),
        ("if at most then .{", &[]),
        ("if at most then .{\na,", &[]),
        ("r = {k: x => { if x then y }}", &[]),
        ("if a then r = {", &[]),
        ("r = {k: if a then b", &[]),
        ("else {k: if a then b else c}", &[(1, 15)]),
        ("f = lambda: if a then b", &[]),
        ("f = lambda x, y: if a then b", &[]),
        ("if a: f = lambda: if b then c else d", &[]),
        ("if lambda: if a then b", &[(1, 17)]),
        ("else lambda x: if a then b", &[]),
        ("for v of o.lambda: if v then b", &[(1, 25)]),
        ("lambda x; for v of xs: if v then b", &[(1, 29)]),
        ("lambda x\nfor v of xs: if v then b", &[(2, 19)]),
        ("assert: if a then b", &[]),
        ("if a then assert: if b then c else d, 1", &[(1, 6)]),
        ("for v of assert: if v then b", &[(1, 23)]),
        ("solve x in xs: if a then b", &[]),
        ("maximize $Step.at in xs, y in ys: if a then b", &[]),
        ("minimize x in a ? xs : ys: if a then b", &[]),
        ("for v of solve: if v then b", &[(1, 22)]),
        ("solve x if a: if b then c", &[(1, 20)]),
    ] {
        let (plain, marked) = (tokenize(source).unwrap(), clause_tokens(source).unwrap());
        assert_eq!(marked_words(source), words, "{source}");
        let names: Vec<Spanned> = marked
            .into_iter()
            .map(|spanned| match spanned.token {
                Token::Then => Spanned {
                    token: Token::Identifier("then".to_string()),
                    ..spanned
                },
                _ => spanned,
            })
            .collect();
        assert_eq!(names, plain, "{source}");
    }
    assert_eq!(Token::Then.describe(), "'then'");
    assert_eq!(
        clause_tokens("if a then \"open"),
        tokenize("if a then \"open")
    );
}

#[test]
fn an_expression_alone_reads_the_word_too() {
    assert_eq!(
        parse_expression("if a then 1 elif b then 2 else 3").unwrap(),
        parse_expression("a ? 1 : b ? 2 : 3").unwrap()
    );
    assert_eq!(
        parse_expression("if a then 1").unwrap_err().to_string(),
        "SyntaxError: Expected 'else' but found end of input (line 1, column 12)"
    );
}

#[test]
fn every_synthesized_record_writes_the_word_and_gives_its_return() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.274.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.into_iter().enumerate() {
        assert_eq!(record.id, format!("synth-274-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(writes_the_word(&record.code), "{}", record.id);
        let assertions = common::assertions::protected_assertions(&tree(&record.code)).len();
        let case = common::Case {
            title: record.id,
            source: record.code,
            expected: record.returns,
        };
        common::check_with_assertions(&case, assertions)
            .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    }
}

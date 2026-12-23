mod common;

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::lang::ast::generator::generate;
use nucleoid::lang::ast::{Expr, ObjectEntry, Stmt, parse, parse_expression};
use nucleoid::{Error, ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const MARK: char = '§';

const PRELUDE: &str = "o = {a: 1, b: 2}\nq = {b: 3, c: 4}\nn = null\nnum = 5\ns = \"ab\"\nxs = [1, 2]\nt = true\ndef f(v) => v\ndef make() => {a: 7, d: 8}\nclass P(a):\n    this.a = a\np = P(1)\n";

const SOURCES: [&str; 15] = [
    "o",
    "p",
    "null",
    "n",
    "zz",
    "o.missing",
    "num",
    "s",
    "\"ab\"",
    "xs",
    "f",
    "{a: 9}",
    "make()",
    "(o if t else q)",
    "o.value",
];

const POSITIONS: [&str; 11] = [
    "{§SOURCE}",
    "{k: 0, §SOURCE}",
    "{k: 0,\n§SOURCE}",
    "{\n§SOURCE\n}",
    "{§SOURCE, §q}",
    "{§SOURCE, ...q}",
    "{§SOURCE k: 0}",
    "{§SOURCE,}",
    "{;§SOURCE}",
    "{§ SOURCE}",
    "{k: 0, §SOURCE, z: 1}",
];

const EXPRESSIONS: [&str; 7] = [
    "x = LITERAL\nx",
    "x is LITERAL\nx",
    "def ident(v) => v\nident(LITERAL)",
    "x = {outer: LITERAL, items: [LITERAL]}\nx",
    "x = (LITERAL)\nx",
    "x = [LITERAL, 1] if t else []\nx",
    "x = LITERAL\no.a = 9\no.e = 5\ndelete o.b\nx",
];

const BODIES: [&str; 5] = [
    "def g():\n    return LITERAL\ng()",
    "def g() => LITERAL\ng()",
    "h = lambda v: LITERAL\nh(1)",
    "class W(v):\n    this.v = v\n$W.view = LITERAL\nW(1).view",
    "class W(v):\n    this.v = v\nw = W(LITERAL)\nw.v",
];

const INTERPOLATIONS: [&str; 3] = [
    "x = `${ LITERAL }`\nx",
    "x = f\"{ LITERAL }\"\nx",
    "x = \"${ LITERAL }\"\nx",
];

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn spelled(template: &str, marker: &str) -> String {
    template.replace(MARK, marker)
}

fn outcome(source: &str) -> (Runtime, Result<Value, String>) {
    let mut runtime = Runtime::new();
    let result = runtime.run(source).map_err(|error| error.to_string());
    (runtime, result)
}

fn shown(runtime: &Runtime, outcome: &Result<Value, String>) -> String {
    match outcome {
        Ok(value) => runtime.serialize_json(value).unwrap(),
        Err(error) => error.clone(),
    }
}

fn evaluate(source: &str) -> String {
    let (runtime, result) = outcome(source);
    shown(&runtime, &result)
}

fn evaluate_in(runtime: &mut Runtime, source: &str) -> String {
    let result = runtime.run(source).map_err(|error| error.to_string());
    shown(runtime, &result)
}

fn snapshot(runtime: &Runtime, outcome: &Result<Value, String>) -> String {
    let mut text = format!("{:?}\n", runtime.state);
    for node in runtime.graph.nodes() {
        let shapes: Vec<String> = runtime
            .graph
            .shape_dependencies(&node.key)
            .map(|key| key.to_string())
            .collect();
        writeln!(
            text,
            "{} {} {:?} {} {:?} {:?} {:?} {shapes:?}",
            node.key.as_str(),
            node.kind.as_str(),
            node.instance,
            node.sequence,
            node.node,
            node.dependencies,
            node.dependents,
        )
        .unwrap();
    }
    writeln!(
        text,
        "{outcome:?} {} {}",
        shown(runtime, outcome),
        runtime.assertions_run()
    )
    .unwrap();
    renumbered(&text)
}

fn renumbered(text: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut pieces = text.split("obj:");
    let mut result = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        let digits = piece.len() - piece.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let (number, rest) = piece.split_at(digits);
        let index = seen
            .iter()
            .position(|known| *known == number)
            .unwrap_or_else(|| {
                seen.push(number);
                seen.len() - 1
            });
        write!(result, "obj#{index}{rest}").unwrap();
    }
    result
}

fn described(error: &Error) -> (ErrorKind, String, Option<Position>) {
    (error.kind(), error.message(), error.position())
}

fn marker_columns(template: &str, line: usize) -> Vec<usize> {
    let mut columns = Vec::new();
    let mut column = 1;
    for character in template
        .split('\n')
        .nth(line - 1)
        .unwrap_or_default()
        .chars()
    {
        if character == MARK {
            columns.push(column);
            column += 3;
        } else {
            column += 1;
        }
    }
    columns
}

fn accounted(template: &str, error: &Error) -> (ErrorKind, String, Option<Position>) {
    let position = error.position().map(|position| {
        let shift = marker_columns(template, position.line)
            .into_iter()
            .filter(|start| *start < position.column)
            .count();
        Position::new(position.line, position.column - shift)
    });
    (error.kind(), error.message(), position)
}

fn twin(template: &str) -> Option<String> {
    let starred = spelled(template, "**");
    let dotted = spelled(template, "...");
    match (parse(&starred), parse(&dotted)) {
        (Ok(stars), Ok(dots)) => assert_eq!(stars, dots, "{starred}"),
        (Err(stars), Err(dots)) => {
            assert_eq!(described(&stars), accounted(template, &dots), "{starred}");
            assert_eq!(
                described(&Runtime::new().run(&starred).unwrap_err()),
                described(&stars),
                "{starred}"
            );
            return None;
        }
        (stars, dots) => panic!("{starred}\n{stars:?}\n{dots:?}"),
    }
    let (star_runtime, star_outcome) = outcome(&starred);
    let (dot_runtime, dot_outcome) = outcome(&dotted);
    assert_eq!(
        snapshot(&star_runtime, &star_outcome),
        snapshot(&dot_runtime, &dot_outcome),
        "{starred}"
    );
    Some(shown(&star_runtime, &star_outcome))
}

fn grid(contexts: &[&str], parses: impl Fn(&str, &str, &str) -> bool) -> (usize, usize) {
    let mut programs = 0;
    let mut parsed = 0;
    for context in contexts {
        for position in POSITIONS {
            for source in SOURCES {
                let literal = position.replace("SOURCE", source);
                let template = format!("{PRELUDE}{}", context.replace("LITERAL", &literal));
                let read = twin(&template).is_some();
                assert_eq!(read, parses(context, position, source), "{template}");
                parsed += usize::from(read);
                programs += 1;
            }
        }
    }
    (programs, parsed)
}

fn spreads(statements: &[Stmt]) -> usize {
    format!("{statements:?}").matches("Spread(").count()
}

fn value_of(source: &str) -> Expr {
    match parse(source).unwrap().pop() {
        Some(Stmt::Assign { value, .. }) => value,
        other => panic!("{source} ends with {other:?}"),
    }
}

fn single(source: &str) -> Stmt {
    let [statement]: [Stmt; 1] = parse(source)
        .unwrap()
        .try_into()
        .unwrap_or_else(|statements| panic!("{source} parses to {statements:?}"));
    statement
}

fn syntax_error(source: &str) -> String {
    Runtime::check(source).unwrap_err().to_string()
}

fn documents() -> [Vec<common::Case>; 4] {
    [
        common::cases(include_str!("../nucleoid.spec.md")),
        common::cases(include_str!("reference.md")),
        common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
    ]
}

#[test]
fn every_expression_context_matches_its_three_dot_twin() {
    assert_eq!(grid(&EXPRESSIONS, |_, _, _| true), (1155, 1155));
}

#[test]
fn every_body_context_matches_its_three_dot_twin() {
    let parses = |context: &str, position: &str, _: &str| {
        !(context.contains(":\n    return") && position.contains('\n'))
    };
    assert_eq!(grid(&BODIES, parses), (825, 795));
}

#[test]
fn every_interpolation_context_matches_its_three_dot_twin() {
    let parses = |context: &str, position: &str, source: &str| {
        !position.contains('\n') && !(source.starts_with('"') && context.contains('"'))
    };
    assert_eq!(grid(&INTERPOLATIONS, parses), (495, 387));
}

#[test]
fn double_star_entries_build_the_three_dot_spread() {
    let spread = |name: &str| ObjectEntry::Spread(Expr::Identifier(name.to_string()));
    let property = |key: &str, value: Expr| ObjectEntry::Property(key.to_string(), value);
    let name = |name: &str| Expr::Identifier(name.to_string());

    assert_eq!(
        value_of("b = {**base, price: 3, tag}"),
        Expr::SpreadObject(vec![
            spread("base"),
            property("price", Expr::Number(3.0)),
            property("tag", name("tag")),
        ])
    );
    let expected = Expr::SpreadObject(vec![spread("base"), property("qty", Expr::Number(1.0))]);
    for source in [
        "b = {**base, qty: 1}",
        "b = {**base qty: 1}",
        "b = {**base, qty: 1,}",
        "b = {** base, qty: 1}",
        "b = {\n**base\nqty: 1\n}",
        "b = {**base,\nqty: 1}",
        "b = {;**base, qty: 1}",
        "b = {**base, \"qty\": 1}",
    ] {
        assert_eq!(value_of(source), expected, "{source:?}");
    }
    assert_eq!(
        value_of("b = {tag, **base stock: 0,}"),
        Expr::SpreadObject(vec![
            property("tag", name("tag")),
            spread("base"),
            property("stock", Expr::Number(0.0)),
        ])
    );
    for source in [
        "b = {**a, **b}",
        "b = {**a, ...b}",
        "b = {...a, **b}",
        "b = {\n**a,\n**b,\n}",
    ] {
        assert_eq!(
            value_of(source),
            Expr::SpreadObject(vec![spread("a"), spread("b")]),
            "{source:?}"
        );
    }
    let Expr::SpreadObject(entries) =
        value_of("b = {**shop.items(), **a.b ?? c, **{**d}, **a **b, k: 1}")
    else {
        panic!("a literal with double-star spreads is a spread object");
    };
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.value().to_string())
            .collect::<Vec<_>>(),
        ["shop.items()", "(a.b??c)", "{...d}", "a**b", "1"]
    );
    assert_eq!(
        value_of("b = {\"**\": 1}"),
        Expr::ObjectLiteral(vec![("**".to_string(), Expr::Number(1.0))])
    );
}

#[test]
fn double_star_entries_render_with_three_dots() {
    let mut runtime = Runtime::new();
    runtime
        .run("lab = {temp: 21}\nview = {**lab, \"unit\": \"C\"}\n{\n    d = {**lab, y: lab.temp}\n}\nif ({**lab, w: 2}).w > 1:\n    m = {**lab, big: true}\nh = (o, n = 1) => ({**o, n: n})")
        .unwrap();
    assert_eq!(
        evaluate_in(&mut runtime, "(why view)[0].rule"),
        json!("view = {...lab,\"unit\":\"C\"}").to_string()
    );
    assert_eq!(
        evaluate_in(&mut runtime, "(why h)[0].rule"),
        json!("h = (o,n=1)=>{...o,\"n\":n}").to_string()
    );
    let keys: Vec<&str> = runtime
        .graph
        .nodes()
        .map(|node| node.key.as_str())
        .collect();
    for key in [
        "block(d={...lab,\"y\":lab.temp})",
        "if({...lab,\"w\":2}.w>1)",
    ] {
        assert!(keys.contains(&key), "{key} in {keys:?}");
    }
    assert_eq!(
        generate(&single("def f(o, n = 1) => {**o, n: n}")),
        "def f(o,n=1):\n    return {...o,\"n\":n}"
    );
    for source in [
        "{**{**{**a, k: 1}, j: 2}, i: 3}",
        "{**a, \"y\": a.x}",
        "{tag, **base stock: 0,}",
        "{**shop.items(), ...a.b ?? c, k: [1, {**d}]}",
    ] {
        let literal = value_of(&format!("b = {source}"));
        let rendered = literal.to_string();
        assert!(!rendered.contains("**"), "{rendered}");
        assert_eq!(value_of(&format!("b = {rendered}")), literal, "{rendered}");
    }
}

#[test]
fn each_kind_of_source_gives_its_spread_result() {
    for (template, expected) in [
        ("o = {a: 1}\nx = {§o, b: 2}\nx", "{\"a\":1.0,\"b\":2.0}"),
        (
            "class Lab(temp):\n    this.temp = temp\nlab = Lab(21)\nx = {§lab, unit: \"C\"}\nx",
            "{\"id\":\"lab\",\"temp\":21.0,\"unit\":\"C\"}",
        ),
        ("x = {§null, a: 1}\nx", "{\"a\":1.0}"),
        ("owner = null\ncard = {§owner, seen: true}\ncard", "null"),
        ("o = {a: 1}\nx = {§o.missing, b: 2}\nx", "{\"b\":2.0}"),
        (
            "x = {§nobody, b: 2}\nx",
            "ReferenceError: nobody is not defined (line 1, column 1)",
        ),
        (
            "num = 5\nx = {§num}",
            "TypeError: num is not an object (line 2, column 1)",
        ),
        (
            "s = \"ab\"\nx = {§s}",
            "TypeError: s is not an object (line 2, column 1)",
        ),
        (
            "x = {§\"ab\"}",
            "TypeError: \"ab\" is not an object (line 1, column 1)",
        ),
        (
            "sizes = [1, 2]\nx = {§sizes}",
            "TypeError: sizes is not an object (line 2, column 1)",
        ),
        (
            "def f(v) => v\nx = {§f}",
            "TypeError: f is not an object (line 2, column 1)",
        ),
        (
            "x = {§true}",
            "TypeError: true is not an object (line 1, column 1)",
        ),
        (
            "class Lab\nx = {§Lab}",
            "TypeError: Lab is not an object (line 2, column 1)",
        ),
    ] {
        assert_eq!(twin(template).as_deref(), Some(expected), "{template}");
    }
}

#[test]
fn double_star_spreads_stay_live_as_their_sources_change() {
    let steps = [
        "stock = {tea: 4, cake: 2}\nlisting = {§stock, open: true}\nheld := {§stock}\nfrozen = {§stock.value}",
        "stock.tea = 9",
        "stock.pie = 1",
        "delete stock.cake",
        "stock = {coffee: 1}",
        "[listing, held, frozen]",
    ];
    let mut starred = Runtime::new();
    let mut dotted = Runtime::new();
    let mut listings = Vec::new();
    for step in steps {
        let star = evaluate_in(&mut starred, &spelled(step, "**"));
        let dot = evaluate_in(&mut dotted, &spelled(step, "..."));
        assert_eq!(star, dot, "{step}");
        assert_eq!(
            snapshot(&starred, &Ok(Value::Null)),
            snapshot(&dotted, &Ok(Value::Null)),
            "{step}"
        );
        let listing = evaluate_in(&mut starred, "listing");
        assert_eq!(listing, evaluate_in(&mut dotted, "listing"), "{step}");
        listings.push(listing);
    }
    assert_eq!(
        listings,
        [
            "{\"cake\":2.0,\"open\":true,\"tea\":4.0}",
            "{\"cake\":2.0,\"open\":true,\"tea\":9.0}",
            "{\"cake\":2.0,\"open\":true,\"pie\":1.0,\"tea\":9.0}",
            "{\"open\":true,\"pie\":1.0,\"tea\":9.0}",
            "{\"coffee\":1.0,\"open\":true}",
            "{\"coffee\":1.0,\"open\":true}",
        ]
    );
    assert_eq!(
        evaluate_in(&mut starred, "[held, frozen]"),
        "[{\"cake\":2.0,\"tea\":4.0},{\"pie\":1.0,\"tea\":9.0}]"
    );
    let from = evaluate_in(&mut starred, "(why listing)[0].from");
    assert_eq!(
        renumbered(&from),
        renumbered(&evaluate_in(&mut dotted, "(why listing)[0].from"))
    );
    assert_eq!(renumbered(&from), "[\"stock\",\"obj#0.coffee\"]");
    for (template, expected) in [
        (
            "owner = null\ncard = {§owner, seen: true}\nbefore := card\nowner = {name: \"Ada\"}\n[before, card]",
            "[null,{\"name\":\"Ada\",\"seen\":true}]",
        ),
        (
            "class Order(qty):\n    this.qty = qty\n$Order.view = {§$Order, priced: true}\norder = Order(2)\norder.qty = 5\n[order.view.qty, order.view.priced]",
            "[5.0,true]",
        ),
        (
            "cart = {a: 1}\ncart.copy = {§cart}\ncart.b = 2\ncart.copy",
            "{\"a\":1.0,\"b\":2.0}",
        ),
        (
            "o2 = {a: 1}\nv = {§o2, b: 2}\ntry:\n    o2.a = 5\n    throw \"no\"\ncatch e:\n    pass\nv",
            "{\"a\":1.0,\"b\":2.0}",
        ),
        (
            "o2 = {a: 1}\nv = {§o2}\nw = suppose:\n    o2.a = 5\n    v.a\n[w, v.a]",
            "[5.0,1.0]",
        ),
        (
            "base = {name: \"tea\", price: 4}\nitem = {§base, qty: 2}\nline = {§item}\n(affects base).map(step -> step.node)",
            "[\"item\",\"line\"]",
        ),
        (
            "class Order(qty):\n    this.qty = qty\n$Order.v1 = {§$Order}\n$Order.v2 = {§$Order}\nOrder(1)",
            "TypeError: Circular Dependency (line 5, column 1)",
        ),
    ] {
        assert_eq!(twin(template).as_deref(), Some(expected), "{template}");
    }
}

#[test]
fn the_starred_run_carries_every_earlier_reading() {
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
    ] {
        let template = format!("o = {{a: 1}}\n{feature}v = {{§o, b: 2}}\nv");
        assert_eq!(
            twin(&template).as_deref(),
            Some("{\"a\":1.0,\"b\":2.0}"),
            "{template}"
        );
    }
    for (template, expected) in [
        ("o = {a: 1}\nv = {w 3, §o}\nv", "{\"a\":1.0,\"w\":3.0}"),
        (
            "o = {a: 1}\nr = 0..<3\nv = {§o, n: r.length}\nv",
            "{\"a\":1.0,\"n\":3.0}",
        ),
        (
            "o = {a: 1}\nrows = [{§o, i: i} for i in [1, 2]]\nrows",
            "[{\"a\":1.0,\"i\":1.0},{\"a\":1.0,\"i\":2.0}]",
        ),
        (
            "o = {a: 1}\nseen = []\nrepeat 2 as i: seen.push({§o, i: i})\nseen",
            "[{\"a\":1.0,\"i\":0.0},{\"a\":1.0,\"i\":1.0}]",
        ),
        ("o = {a: 1}\nr = none k in [{§o}]: k.a > 5\nr", "true"),
        (
            "class R(v):\n    this.v = v\n$R.text = `${ {§$R, b: 2}.v }`\nr = R(4)\nr.v = 6\nr.text",
            "\"6\"",
        ),
    ] {
        assert_eq!(twin(template).as_deref(), Some(expected), "{template}");
    }
}

#[test]
fn interpolations_read_double_star_entries() {
    for (template, expected) in [
        ("o = {a: 1, b: 2}\ns = `x ${ {§o}.a } y`\ns", "\"x 1 y\""),
        ("o = {a: 1, b: 2}\ns = f\"x { {§o}.a } y\"\ns", "\"x 1 y\""),
        ("o = {a: 1, b: 2}\ns = \"x ${ {§o}.a } y\"\ns", "\"x 1 y\""),
        (
            "o = {a: 1}\ns = `${ {§o, b: 2}.b } and ${ {§o}.a }`\ns",
            "\"2 and 1\"",
        ),
        ("o = {a: 1}\ns = `${ {§o b: 5}.b }`\ns", "\"5\""),
    ] {
        assert_eq!(twin(template).as_deref(), Some(expected), "{template}");
    }
}

#[test]
fn mustache_groups_keep_their_text() {
    for (source, expected) in [
        (
            "o = {a: 1, b: 2}\ns = \"x {{ {**o}.a }} y\"\ns",
            "\"x {{ {**o}.a }} y\"",
        ),
        (
            "o = {a: 1, b: 2}\ns = 'x {{ {**o}.a }} y'\ns",
            "\"x {{ {**o}.a }} y\"",
        ),
        (
            "o = {a: 1, b: 2}\ns = \"x {{o.a {**o}}} y\"\ns",
            "\"x {{o.a {**o}}} y\"",
        ),
        (
            "o = {a: 1, b: 2}\ns = \"{{o.a}} and {{ {**o} }}\"\ns",
            "\"1 and {{ {**o} }}\"",
        ),
        (
            "o = {a: 1, b: 2}\ns = \"x {{ {...o}.a }} y\"\ns",
            "\"x 1 y\"",
        ),
        (
            "o = {a: 1, b: 2}\nv = {**o}\ns = \"n={{ {**o}.a }}\"\n[v, s]",
            "[{\"a\":1.0,\"b\":2.0},\"n={{ {**o}.a }}\"]",
        ),
        (
            "o = {a: 1, b: 2}\nv = {**o}\ns = `${ \"{{ {**o}.a }}\" }`\n[v, s]",
            "[{\"a\":1.0,\"b\":2.0},\"{{ {**o}.a }}\"]",
        ),
        (
            "o = {a: 1, b: 2}\nv = {...o}\ns = `${ \"{{ {...o}.a }}\" }`\n[v, s]",
            "[{\"a\":1.0,\"b\":2.0},\"1\"]",
        ),
        (
            "o = {a: 1, b: 2}\ns = \"x {{ {...o, b: 2 ** 3}.b }} y\"\ns",
            "\"x 8 y\"",
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn every_other_reading_of_double_stars_is_kept() {
    for (source, expected) in [
        ("o = 2\nx = {b: 3 **o}\nx", "{\"b\":9.0}"),
        (
            "o = {a: 2}\nx = {a: 1, c: 3 **o.a}\nx",
            "{\"a\":1.0,\"c\":9.0}",
        ),
        ("def f(g) => g(2)\nf(**3)", "8.0"),
        ("xs = [1, 2, 3]\nxs.map(**2)", "[1.0,4.0,9.0]"),
        ("o = {a: 1, b: 2}\ns = `x ${o.a {**o}} y`\ns", "\"x 1 y\""),
        ("o = {a: 1, b: 2}\ns = `x ${o.a {b: 1}} y`\ns", "\"x 1 y\""),
        ("z = 2\nz **= 3\nz", "8.0"),
        ("o = {a: 2}\no.a **= 3\no.a", "8.0"),
        ("n = 3\ns = `${n ** 2}`\ns", "\"9\""),
        ("def r(...args) => args\nr(1, 2)", "[1.0,2.0]"),
        ("s = \"{**o}\"\ns", "\"{**o}\""),
    ] {
        assert_eq!(evaluate(source), expected, "{source}");
    }
    let Expr::ObjectLiteral(entries) = value_of("o = 2\nx = {b: 3 **o}") else {
        panic!("a value that `**` continues is a power");
    };
    assert_eq!(entries[0].1.to_string(), "3**o");
    for (source, expected) in [
        ("x = **2", "SyntaxError: Unexpected '**' (line 1, column 7)"),
        (
            "xs = [1]\nxs.map(** )",
            "SyntaxError: Unexpected ')' (line 2, column 12)",
        ),
        ("(**2)", "SyntaxError: Unexpected '**' (line 1, column 4)"),
        ("[**2]", "SyntaxError: Unexpected '**' (line 1, column 4)"),
        (
            "o = {a: 1}\n{**o}",
            "SyntaxError: Unexpected '**' (line 2, column 4)",
        ),
        (
            "f = x -> {**x}",
            "SyntaxError: Unexpected '**' (line 1, column 13)",
        ),
        (
            "o = {a: 1}\n{**o} = o",
            "SyntaxError: Unexpected '**' (line 2, column 4)",
        ),
        (
            "o = {a: 1, b: 2}\n{a, **rest} = o",
            "SyntaxError: Unexpected ',' (line 2, column 5)",
        ),
        (
            "o = {a: 1, b: 2}\nlet {a, **r} = o",
            "SyntaxError: Unexpected ',' (line 2, column 9)",
        ),
        (
            "xs = [1]\n[**xs, 3]",
            "SyntaxError: Unexpected '**' (line 2, column 4)",
        ),
        (
            "def f(**args) => args",
            "SyntaxError: Expected a parameter but found '**' (line 1, column 9)",
        ),
        (
            "o = {a: 1}\nx = {c: **o}",
            "SyntaxError: Unexpected '**' (line 2, column 11)",
        ),
        (
            "o = {a: 1}\nx = {c **o}",
            "SyntaxError: Expected ':' but found '**' (line 2, column 8)",
        ),
        (
            "o = {a: 1}\nx = {c: 3\n**o}",
            "SyntaxError: Expected '}' but found '**' (line 3, column 1)",
        ),
        (
            "o = {a: 1}\nx = {**=o}",
            "SyntaxError: Expected a key but found '**=' (line 2, column 9)",
        ),
    ] {
        assert_eq!(syntax_error(source), expected, "{source}");
        assert_eq!(evaluate(source), expected, "{source}");
    }
}

#[test]
fn failing_inputs_report_the_further_error_and_a_tie_keeps_the_earlier_one() {
    for (source, expected) in [
        (
            "x = {**,}",
            "SyntaxError: Unexpected ',' (line 1, column 9)",
        ),
        (
            "o = {a: 1}\nx = {** **o}",
            "SyntaxError: Unexpected '**' (line 2, column 11)",
        ),
        (
            "o = {a: 1}\nx = {***o}",
            "SyntaxError: Unexpected '*' (line 2, column 9)",
        ),
        ("x = {**}", "SyntaxError: Unexpected '}' (line 1, column 9)"),
        (
            "x = {**}\n",
            "SyntaxError: Expected a key but found '**' (line 1, column 8)",
        ),
        (
            "o = {a: 1}\nx = {**o",
            "SyntaxError: Expected '}' but found end of input (line 2, column 9)",
        ),
        (
            "o = {a: 1}\nx = {**o}\ny = )",
            "SyntaxError: Unexpected ')' (line 3, column 6)",
        ),
        (
            "y = )\no = {a: 1}\nx = {**o}",
            "SyntaxError: Unexpected ')' (line 1, column 5)",
        ),
        (
            "p = 2 ** 3\ny = )",
            "SyntaxError: Unexpected ')' (line 2, column 6)",
        ),
        (
            "x = {**",
            "SyntaxError: Expected a key but found '**' (line 1, column 8)",
        ),
        (
            "x = {**\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "repeat 2 as i: x = {**",
            "SyntaxError: Expected a key but found '**' (line 1, column 23)",
        ),
        (
            "repeat 2 as i: x = {**\n",
            "SyntaxError: Unexpected end of line (line 2, column 1)",
        ),
        (
            "xs = [1]\nn = none v in xs: v > {**",
            "SyntaxError: Expected a key but found '**' (line 2, column 26)",
        ),
        (
            "xs = [1]\nn = exactly 1 v in xs: v > 0\nx = {**",
            "SyntaxError: Expected a key but found '**' (line 3, column 8)",
        ),
        (
            "p = a.parent+\nx = {**",
            "SyntaxError: Expected a key but found '**' (line 2, column 8)",
        ),
        (
            "g = grid[1, 0]\nx = {**",
            "SyntaxError: Expected a key but found '**' (line 2, column 8)",
        ),
        (
            "f = ([a, b]) => a\nx = {**",
            "SyntaxError: Expected a key but found '**' (line 2, column 8)",
        ),
        (
            "s = `${ {**} }`",
            "SyntaxError: Unexpected '}' (line 1, column 14)",
        ),
        (
            "s = `${ {**,} }`",
            "SyntaxError: Unexpected ',' (line 1, column 13)",
        ),
        (
            "s = f\"{ {**,} }\"",
            "SyntaxError: Unexpected ',' (line 1, column 13)",
        ),
        (
            "o = {a: 1}\nq = {b: 2}\nx = {**o **q}",
            "TypeError: o**q is not an object (line 3, column 1)",
        ),
    ] {
        assert_eq!(evaluate(source), expected, "{source:?}");
    }
    for template in [
        "x = {§}",
        "x = {§,}",
        "o = {a: 1}\nx = {§o",
        "x = {k: 1, §}",
    ] {
        assert_eq!(twin(template), None, "{template}");
    }
}

#[test]
fn parse_expression_reads_double_star_entries() {
    assert_eq!(
        parse_expression("{**o, a: 1}").unwrap(),
        parse_expression("{...o, a: 1}").unwrap()
    );
    assert_eq!(
        parse_expression("{**o, **q} )").unwrap().to_string(),
        "{...o,...q}"
    );
    for (source, rendered) in [
        ("{b: 3 **o}", "{\"b\":3**o}"),
        ("o ** 2", "o**2"),
        ("o.a {**o}", "o.a"),
    ] {
        assert_eq!(
            parse_expression(source).unwrap().to_string(),
            rendered,
            "{source}"
        );
    }
    assert_eq!(
        parse_expression("{**}").unwrap_err().to_string(),
        "SyntaxError: Unexpected '}' (line 1, column 5)"
    );
}

#[test]
fn assertion_coverage_visits_double_star_sources() {
    let source = "o = {a: 1}\nx = {**{k: assert(o.a, 1)}, **o, j: 2}\nassert(x.j, 2)\nx.a";
    let statements = parse(source).unwrap();
    assert_eq!(
        common::assertions::protected_assertions(&statements).len(),
        2
    );
    let mut runtime = Runtime::new();
    assert_eq!(evaluate_in(&mut runtime, source), "1.0");
    assert!(runtime.take_assertions().is_empty());
    assert_eq!(runtime.assertions_run(), 2);
}

#[test]
fn no_document_case_writes_a_double_star_entry() {
    let mut cases = 0;
    let mut powers = 0;
    for case in documents().iter().flatten() {
        let statements = parse(&case.source).unwrap();
        let starless = case.source.replace("**", "*");
        let replaced = parse(&starless).unwrap_or_else(|error| panic!("{}: {error}", case.title));
        assert_eq!(spreads(&statements), spreads(&replaced), "{}", case.title);
        cases += 1;
        powers += usize::from(case.source.contains("**"));
    }
    assert_eq!(cases, 1777);
    assert_eq!(powers, 19);
}

#[test]
fn the_synthesized_records_spread_with_double_stars_as_their_twins_do() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.196.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-196-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        let template = record.code.replace("**", &MARK.to_string());
        let tree = parse(&record.code).unwrap();
        assert!(
            parse(&spelled(&template, "*"))
                .map_or(true, |starless| spreads(&starless) < spreads(&tree)),
            "{} writes a double-star entry",
            record.id
        );
        assert!(twin(&template).is_some(), "{}", record.id);
        let mut runtime = Runtime::new();
        common::check_with_count(
            &mut runtime,
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            0,
        )
        .unwrap_or_else(|reason| panic!("{}: {reason}", record.id));
    }
}

#[test]
fn the_documents_describe_double_star_entries_without_a_case() {
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    assert!(specification.contains(
        "\n## Double-star spread entries\n\n- [NUC 196](docs/nuc-0196.md) adds `**SOURCE`"
    ));
    let (_, section) = specification
        .split_once("\n## Double-star spread entries\n")
        .unwrap();
    let (section, _) = section.split_once("\n## ").unwrap();
    assert!(!section.contains("```"));
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    assert!(reference.contains("- [NUC 196](nuc-0196.md) adds `**SOURCE`"));
    assert!(reference.contains(
        "\nrecord = {**base, \"qty\": 1}            the same spread, as Python and Ruby write it (NUC 196)\n"
    ));
    let readme = include_str!("../FEATURES.md").replace("\r\n", "\n");
    let (_, object_spreads) = readme.split_once("\n## Object spread entries\n").unwrap();
    let (object_spreads, _) = object_spreads.split_once("\n## ").unwrap();
    assert_eq!(object_spreads.matches("```nuc\n").count(), 1);
    let (_, bullets) = object_spreads.rsplit_once("\n```\n").unwrap();
    assert!(bullets.contains("\n- [NUC 196](docs/nuc-0196.md) adds `**SOURCE`"));
    assert!(bullets.contains("[root contract](nucleoid.spec.md#double-star-spread-entries)"));
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-double-star-spread-entries-{label}-{}.nuc",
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

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap()
}

#[test]
fn files_checks_graphs_and_repl_sessions_run_double_star_entries() {
    let file = SourceFile::new("file");
    let program = "lab = {temp: 21}\nview = {**lab, \"unit\": \"C\"}\nlab.temp = 22\nview";
    let ran = file.run(program, &["--json"]);
    assert!(ran.status.success(), "{ran:?}");
    assert!(ran.stderr.is_empty(), "{ran:?}");
    assert_eq!(text(ran.stdout), "{\"temp\":22.0,\"unit\":\"C\"}\n");
    let checked = file.run(program, &["--check"]);
    assert!(checked.status.success(), "{checked:?}");
    assert!(
        checked.stdout.is_empty() && checked.stderr.is_empty(),
        "{checked:?}"
    );
    let graph = text(file.run(program, &["--graph"]).stdout);
    assert_eq!(
        graph,
        text(file.run(&program.replace("**", "..."), &["--graph"]).stdout)
    );
    assert!(
        graph
            .contains("  view [variable]\n    reads    lab, obj:0.temp\n    observes {...obj:0}\n"),
        "{graph}"
    );
    for (source, options, error) in [
        (
            "x = {**[1]}",
            &["--json"][..],
            "TypeError: [1] is not an object (line 1, column 1)\n",
        ),
        (
            "x = {**,}\n",
            &["--check"][..],
            "SyntaxError: Unexpected ',' (line 1, column 9)\n",
        ),
        (
            "o = {a: 1}\n{**o}\n",
            &["--check"][..],
            "SyntaxError: Unexpected '**' (line 2, column 4)\n",
        ),
    ] {
        let failed = file.run(source, options);
        assert!(!failed.status.success(), "{failed:?}");
        assert_eq!(text(failed.stderr), error, "{source}");
    }
    let session = "lab = {temp: 21}\nview = {**lab, unit: \"C\"}\nlab.temp = 22\nview\nmerged = {**view, **lab, extra: 1}\nmerged\n.exit\n";
    let merged = "{\"extra\":1.0,\"temp\":22.0,\"unit\":\"C\"}\n";
    for (options, temperature) in [
        (&["--plain"][..], "22"),
        (&["--plain", "--json"][..], "22.0"),
        (&["--json"][..], "22.0"),
    ] {
        for newline in ["\n", "\r\n"] {
            let output = repl(&session.replace('\n', newline), options);
            let twin = repl(
                &session.replace("**", "...").replace('\n', newline),
                options,
            );
            assert!(output.status.success(), "{output:?}");
            assert_eq!(output.stdout, twin.stdout, "{options:?}");
            assert_eq!(output.stderr, twin.stderr, "{options:?}");
            assert!(output.stderr.is_empty(), "{output:?}");
            assert_eq!(
                text(output.stdout),
                format!(
                    "{BANNER}{{\"temp\":21.0}}\n{{\"temp\":21.0,\"unit\":\"C\"}}\n{temperature}\n{{\"temp\":22.0,\"unit\":\"C\"}}\n{merged}{merged}"
                ),
                "{options:?}"
            );
        }
    }
    let output = repl(
        "x = {**,}\ny = {**nobody}\nz = {**[1]}\nw = {**{a: 1} b: 2}\nw\n",
        &["--json"],
    );
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        text(output.stdout),
        format!("{BANNER}{{\"a\":1.0,\"b\":2.0}}\n{{\"a\":1.0,\"b\":2.0}}\n")
    );
    assert_eq!(
        text(output.stderr),
        "SyntaxError: Unexpected ',' (line 1, column 9)\nReferenceError: nobody is not defined (line 1, column 1)\nTypeError: [1] is not an object (line 1, column 1)\n"
    );
}

#[test]
fn grid_programs_print_the_graph_and_repl_output_of_their_twins() {
    let star_file = SourceFile::new("star");
    let dot_file = SourceFile::new("dots");
    let mut compared = 0;
    for context in EXPRESSIONS.iter().chain(&BODIES).chain(&INTERPOLATIONS) {
        for position in [POSITIONS[0], POSITIONS[5], POSITIONS[6]] {
            let literal = position.replace("SOURCE", "o");
            let template = format!("{PRELUDE}{}", context.replace("LITERAL", &literal));
            let starred = spelled(&template, "**");
            let dotted = spelled(&template, "...");
            let star_graph = star_file.run(&starred, &["--json", "--graph"]);
            let dot_graph = dot_file.run(&dotted, &["--json", "--graph"]);
            assert!(star_graph.status.success(), "{starred}\n{star_graph:?}");
            assert_eq!(star_graph.stdout, dot_graph.stdout, "{starred}");
            assert_eq!(star_graph.stderr, dot_graph.stderr, "{starred}");
            for newline in ["\n", "\r\n"] {
                let options = ["--plain", "--json"];
                let star_session = repl(&format!("{starred}\n").replace('\n', newline), &options);
                let dot_session = repl(&format!("{dotted}\n").replace('\n', newline), &options);
                assert_eq!(star_session.stdout, dot_session.stdout, "{starred}");
                assert_eq!(star_session.stderr, dot_session.stderr, "{starred}");
            }
            compared += 1;
        }
    }
    assert_eq!(compared, 45);
}

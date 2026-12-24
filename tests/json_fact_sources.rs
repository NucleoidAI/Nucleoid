use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

#[path = "support/runtime_equivalence.rs"]
mod runtime_equivalence;

use nucleoid::{CompiledProgram, ErrorKind, Position, Runtime, Value};
use runtime_equivalence::assert_equivalent;
use serde::de::IgnoredAny;

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const FACTS: &str = "{\"price\": 9, \"items\": [{\"qty\": 2}, {\"qty\": 3}]}";
const TOTAL: &str = "total = items.sum(i -> i.qty) * price\ntotal\n";
const GUARD: &str = "price = 1\nif price > 20: throw \"too high\"\n";
const LARGE_STACK: usize = 64 << 20;

fn specification() -> String {
    include_str!("../nucleoid.spec.md").replace("\r\n", "\n")
}

fn section<'text>(document: &'text str, heading: &str) -> &'text str {
    let (_, section) = document
        .split_once(&format!("\n## {heading}\n"))
        .unwrap_or_else(|| panic!("no section on {heading}"));
    section.split("\n## ").next().unwrap_or_default()
}

#[track_caller]
fn compiled(json: &str) -> CompiledProgram {
    CompiledProgram::from_json(json).unwrap_or_else(|error| panic!("{json}: {error}"))
}

#[track_caller]
fn refused(json: &str) -> (String, Position) {
    let error = CompiledProgram::from_json(json).expect_err(json);
    assert_eq!(error.kind(), ErrorKind::Syntax, "{json}");
    let position = error
        .position()
        .unwrap_or_else(|| panic!("{json}: {error}"));
    (error.message(), position)
}

fn place(passed: &str) -> Position {
    passed
        .chars()
        .fold(Position::new(1, 1), |place, character| {
            if character == '\n' {
                Position::new(place.line + 1, 1)
            } else {
                Position::new(place.line, place.column + 1)
            }
        })
}

fn parts(program: &CompiledProgram) -> (String, String) {
    let shown = format!("{program:?}");
    let (statements, places) = shown.rsplit_once(", positions: ").unwrap();
    let places = places.trim_end_matches(" }");
    (statements.to_owned(), places.to_owned())
}

fn statements(program: &CompiledProgram) -> String {
    parts(program).0
}

#[track_caller]
fn rendered(runtime: &mut Runtime, query: &str) -> String {
    let value = runtime.run(query).unwrap();
    runtime.serialize_json(&value).unwrap()
}

struct Generator(u64);

impl Generator {
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    fn space(&mut self) -> &'static str {
        self.pick(&["", "", " ", "\n", "\t", "\r\n  "])
    }
}

const SCALARS: [&str; 30] = [
    "null",
    "true",
    "false",
    "0",
    "-0",
    "1",
    "-1",
    "2",
    "5",
    "25",
    "0.5",
    "-2.5",
    "1e3",
    "1E+3",
    "15e-4",
    "9.168149466117507",
    "0.30000000000000004",
    "9007199254740993",
    "9007199254740993.0",
    "123456789012345678901234567890",
    "999999999999999900000",
    "1e21",
    "0.000001",
    "9e-7",
    "1.7976931348623158e308",
    "-1.7976931348623157e308",
    "5e-324",
    "1e-400",
    "-1e-400",
    "0e999999999",
];

const PIECES: [&str; 38] = [
    "a",
    "price",
    " ",
    "é",
    "日本",
    "😀",
    "\u{2028}",
    "\u{feff}",
    "\u{7f}",
    "\"",
    "\\",
    "/",
    "$",
    "${",
    "${price}",
    "$price",
    "$$",
    "$_",
    "$5",
    "{",
    "{{",
    "{{{",
    "{{price}}",
    "}",
    "\n",
    "\r",
    "\r\n",
    "\t",
    "\0",
    "\u{1}",
    "\u{8}",
    "\u{1b}",
    "'",
    "`",
    "#",
    "//",
    "n",
    "0",
];

const MEMBERS: [&str; 10] = [
    "qty", "a", "b", "", "a b", "if", "is", "é", "{{a}}", "$price",
];

#[derive(Debug, Clone)]
enum Json {
    Scalar(&'static str),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    fn text(generator: &mut Generator) -> String {
        (0..generator.below(6))
            .map(|_| generator.pick(&PIECES))
            .collect()
    }

    fn any(generator: &mut Generator, depth: usize) -> Self {
        match generator.below(if depth == 0 { 3 } else { 6 }) {
            0 | 1 => Self::Scalar(generator.pick(&SCALARS)),
            2 => Self::Text(Self::text(generator)),
            3 | 4 => Self::List(
                (0..generator.below(4))
                    .map(|_| Self::any(generator, depth - 1))
                    .collect(),
            ),
            _ => Self::Object(
                (0..generator.below(4))
                    .map(|_| {
                        let name = generator.pick(&MEMBERS).to_owned();
                        (name, Self::any(generator, depth - 1))
                    })
                    .collect(),
            ),
        }
    }

    fn items(generator: &mut Generator) -> Self {
        Self::List(
            (0..generator.below(4))
                .map(|_| {
                    let quantity = Self::Scalar(generator.pick(&["0", "1", "2", "5", "0.5"]));
                    let mut members = vec![("qty".to_owned(), quantity)];
                    if generator.below(3) == 0 {
                        members.push(("note".to_owned(), Self::any(generator, 1)));
                    }
                    Self::Object(members)
                })
                .collect(),
        )
    }

    fn spell(&self, generator: &mut Generator, output: &mut String) {
        match self {
            Self::Scalar(scalar) => output.push_str(scalar),
            Self::Text(text) => spell_text(text, generator, output),
            Self::List(items) => {
                output.push('[');
                output.push_str(generator.space());
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        output.push(',');
                        output.push_str(generator.space());
                    }
                    item.spell(generator, output);
                    output.push_str(generator.space());
                }
                output.push(']');
            }
            Self::Object(members) => {
                spell_members(members, generator, output);
            }
        }
    }

    fn write(&self, output: &mut String) {
        match self {
            Self::Scalar(scalar) => output.push_str(scalar),
            Self::Text(text) => write_text(text, output),
            Self::List(items) => {
                output.push('[');
                for item in items {
                    item.write(output);
                    output.push(',');
                }
                output.push(']');
            }
            Self::Object(members) => {
                output.push('{');
                for (name, member) in members {
                    write_text(name, output);
                    output.push(':');
                    member.write(output);
                    output.push(',');
                }
                output.push('}');
            }
        }
    }
}

fn spell_text(text: &str, generator: &mut Generator, output: &mut String) {
    output.push('"');
    for character in text.chars() {
        if character < ' ' || matches!(character, '"' | '\\') || generator.below(5) == 0 {
            let mut units = [0; 2];
            for unit in character.encode_utf16(&mut units) {
                output.push_str(&format!("\\u{unit:04x}"));
            }
        } else {
            output.push(character);
        }
    }
    output.push('"');
}

fn spell_members(
    members: &[(String, Json)],
    generator: &mut Generator,
    output: &mut String,
) -> Vec<usize> {
    let mut offsets = Vec::new();
    output.push('{');
    output.push_str(generator.space());
    for (index, (name, member)) in members.iter().enumerate() {
        if index > 0 {
            output.push(',');
            output.push_str(generator.space());
        }
        offsets.push(output.len());
        spell_text(name, generator, output);
        output.push_str(generator.space());
        output.push(':');
        output.push_str(generator.space());
        member.spell(generator, output);
        output.push_str(generator.space());
    }
    output.push('}');
    offsets
}

fn write_text(text: &str, output: &mut String) {
    output.push('"');
    for character in text.chars() {
        if character.is_ascii_punctuation() {
            output.push('\\');
        }
        output.push(character);
    }
    output.push('"');
}

fn entries(generator: &mut Generator) -> Vec<(String, Json)> {
    const NAMES: [&str; 9] = [
        "price", "items", "low", "high", "note", "total", "config", "is", "every",
    ];
    (0..=generator.below(5))
        .map(|_| {
            let name = generator.pick(&NAMES);
            let value = match name {
                "price" | "low" | "high" => {
                    Json::Scalar(generator.pick(&["1", "2", "5", "25", "-1", "0.5", "null"]))
                }
                "items" => Json::items(generator),
                "note" => Json::Text(Json::text(generator)),
                _ => Json::any(generator, 3),
            };
            (name.to_owned(), value)
        })
        .collect()
}

fn source(entries: &[(String, Json)], generator: &mut Generator) -> (String, Vec<Position>) {
    let mut json = generator.space().to_owned();
    let offsets = spell_members(entries, generator, &mut json);
    json.push_str(generator.space());
    let places = offsets.iter().map(|&offset| place(&json[..offset]));
    let places = places.collect();
    (json, places)
}

fn twin(entries: &[(String, Json)]) -> (String, Vec<Position>) {
    let mut program = String::new();
    let mut places = Vec::new();
    for (name, value) in entries {
        places.push(place(&program));
        program.push_str(name);
        program.push_str(" = ");
        value.write(&mut program);
        program.push('\n');
    }
    (program, places)
}

#[test]
fn an_object_assigns_its_entries_in_order_and_gives_its_last_value() {
    let program =
        compiled("{\"z\": 1, \"a\": [true, null], \"m\": {\"k\": \"v\"}, \"last\": -4.5}");
    for _ in 0..2 {
        let mut runtime = Runtime::new();
        assert_eq!(runtime.run_compiled(&program).unwrap(), Value::number(-4.5));
        let names: Vec<&str> = runtime.state.variables().map(|(name, _)| name).collect();
        assert_eq!(names, ["z", "a", "m", "last"]);
        assert_eq!(
            rendered(&mut runtime, "[z, a, m, last]"),
            "[1.0,[true,null],{\"k\":\"v\"},-4.5]"
        );
    }
    let mut runtime = Runtime::new();
    let empty = compiled(" {\n} ");
    assert_eq!(runtime.run_compiled(&empty).unwrap(), Value::Null);
    assert_eq!(runtime.graph.len(), 0);
    assert_eq!(empty.to_source().as_deref(), Some(""));
}

#[test]
fn values_are_data_and_never_code() {
    let mut runtime = Runtime::new();
    runtime.run("price = 9\nclass Item").unwrap();
    for (json, value) in [
        ("\"Z\\u00fcrich \\u00FC\"", "\"Zürich ü\""),
        ("\"\\ud83d\\ude00\"", "\"😀\""),
        (
            "\"\\\"\\\\\\/\\b\\f\\n\\r\\t\"",
            "\"\\\"\\\\/\\b\\f\\n\\r\\t\"",
        ),
        (
            "\"${delete price} ${Item()} $price {{price}} {{{{price}}}}\"",
            "\"${delete price} ${Item()} $price {{price}} {{{{price}}}}\"",
        ),
        ("\"${\"", "\"${\""),
        ("\"\"", "\"\""),
        ("9007199254740993", "9007199254740992.0"),
        ("9.168149466117507", "9.168149466117507"),
        ("1.7976931348623158e308", "1.7976931348623157e+308"),
        ("[-0, -0.0, 0, 1e-400]", "[-0.0,-0.0,0.0,0.0]"),
        ("[[], {}, [null]]", "[[],{},[null]]"),
    ] {
        let program = compiled(&format!("{{\"value\": {json}}}"));
        runtime.run_compiled(&program).unwrap();
        assert_eq!(rendered(&mut runtime, "value"), value, "{json}");
        runtime.run("price = price + 1").unwrap();
        assert_eq!(rendered(&mut runtime, "value"), value, "{json}");
    }
    assert_eq!(rendered(&mut runtime, "[price, Item.length]"), "[20.0,0.0]");
}

#[test]
fn members_keep_the_order_of_the_text_and_the_last_of_a_repeated_name() {
    let mut runtime = Runtime::new();
    let program =
        compiled("{\"m\": {\"b\": 1, \"\": 2, \"a b\": 3, \"b\": 4}, \"x\": 1, \"x\": 2}");
    runtime.run_compiled(&program).unwrap();
    runtime
        .run("names = []\nfor name, value of m: names.push([name, value])")
        .unwrap();
    assert_eq!(
        rendered(&mut runtime, "names"),
        "[[\"b\",4.0],[\"\",2.0],[\"a b\",3.0]]"
    );
    assert_eq!(rendered(&mut runtime, "[x, x@previous]"), "[2.0,1.0]");
}

#[test]
fn a_source_and_its_twin_leave_the_same_world() {
    const MODELS: [(&str, &str); 11] = [
        ("", "total = items.sum(i -> i.qty) * price\ntotal"),
        ("price = 1\ntotal = price * 2", "total"),
        (GUARD, "price@previous"),
        (
            "low = 1\nhigh = 3\nif low > high: throw \"crossed\"",
            "[low, high]",
        ),
        (
            "class Item\nprice = 2\n$Item.cost = $Item.qty * price",
            "items.map(item -> Item.from(item))\nItem.sum(i -> i.cost)",
        ),
        ("note = \"\"\nlabel = \"{{note}}!\"", "label"),
        (
            "items = []\nlarge = items.filter(i -> i.qty > 3)",
            "any i in items: i.qty > 3",
        ),
        ("config = {a: 1}\nsize = config.a", "[size, config]"),
        (
            "class Config\nconfig = Config(size=1)\ndef total(x): return x",
            "[config, total]",
        ),
        ("", "why price"),
        ("price = 3", "solve count in 1..9: count > price"),
    ];
    let mut generator = Generator(254);
    let mut succeeded = 0;
    let mut failed = 0;
    for round in 0..600 {
        let entries = entries(&mut generator);
        let (json, places) = source(&entries, &mut generator);
        let (twin, statements) = twin(&entries);
        let (before, after) = MODELS[round % MODELS.len()];
        let mut facts = Runtime::new();
        let mut program = Runtime::new();
        for model in [Some(before), None, Some(after)] {
            let read = match model {
                Some(model) => facts.run(model),
                None => facts.run_compiled(&compiled(&json)),
            };
            let written = program.run(model.unwrap_or(&twin));
            match (read, written) {
                (Ok(read), Ok(written)) => {
                    succeeded += 1;
                    assert_equivalent(&facts, Some(&read), &program, Some(&written));
                }
                (Err(read), Err(written)) => {
                    failed += 1;
                    assert_eq!(read.kind(), written.kind(), "{json}");
                    assert_eq!(
                        without_ids(&read.message()),
                        without_ids(&written.message()),
                        "{json}"
                    );
                    let mut position = written.position().unwrap();
                    if model.is_none() {
                        let entry = statements.iter().position(|place| *place == position);
                        position = places[entry.unwrap()];
                    }
                    assert_eq!(read.position(), Some(position), "{json}");
                    assert_equivalent(&facts, None, &program, None);
                }
                (read, written) => panic!("{json}\n{twin}\n{read:?}\n{written:?}"),
            }
        }
    }
    assert!(succeeded > 600 && failed > 100, "{succeeded} {failed}");
}

fn without_ids(message: &str) -> String {
    let mut parts = message.split("obj:");
    let mut kept = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        kept.push_str("obj");
        kept.push_str(part.trim_start_matches(|digit: char| digit.is_ascii_digit()));
    }
    kept
}

#[test]
fn the_text_of_a_source_compiles_to_the_statements_of_its_twin() {
    let mut generator = Generator(2540);
    for _ in 0..2_000 {
        let entries = entries(&mut generator);
        let (json, places) = source(&entries, &mut generator);
        let read = compiled(&json);
        let twin = CompiledProgram::new(&twin(&entries).0).unwrap();
        let expected = (statements(&twin), format!("{places:?}"));
        assert_eq!(parts(&read), expected, "{json}");
        let text = read.to_source().unwrap();
        assert_eq!(text.lines().count(), entries.len(), "{text}");
        let again = CompiledProgram::new(&text).unwrap();
        assert_eq!(statements(&again), statements(&read), "{text}");
        assert_eq!(again.to_source(), Some(text));
    }
}

#[test]
fn the_text_of_a_source_is_written_as_the_specification_says() {
    for (json, text) in [
        (
            "{\"note\": \"${a} and {{b}}\", \"n\": [1, -0.5]}",
            "note = \"\\${a} and {\\{b}}\"\nn = [1, -0.5]\n",
        ),
        (
            "{\"s\": \"\\\" \\\\ \\n \\r \\t \\u0000 \\u0001 \\u001b é \\u2028\"}",
            "s = \"\\\" \\\\ \\n \\r \\t \\0 \u{1} \u{1b} é \u{2028}\"\n",
        ),
        (
            "{\"s\": \"$ $5 $$ $a $_ ${ {a} {{{ {$b}\"}",
            "s = \"$ $5 $$ \\$a \\$_ \\${ {a} {\\{\\{ {\\$b}\"\n",
        ),
        (
            "{\"n\": [1e20, 1e21, 0.000001, 9e-7, 1.50, -0, 0.0, 1.7976931348623157e308, 5e-324]}",
            "n = [100000000000000000000, 1e21, 0.000001, 9e-7, 1.5, -0, 0, 1.7976931348623157e308, 5e-324]\n",
        ),
        (
            "{\"o\": {\"\": {}, \"a b\": [], \"$a\": null}, \"t\": true, \"f\": false}",
            "o = {\"\": {}, \"a b\": [], \"\\$a\": null}\nt = true\nf = false\n",
        ),
    ] {
        assert_eq!(compiled(json).to_source().as_deref(), Some(text), "{json}");
    }
}

#[test]
fn to_source_answers_for_programs_that_only_assign_literals() {
    for (program, text) in [
        ("", ""),
        ("# only a comment", ""),
        ("a = 'x'; b = [1; 2]", "a = \"x\"\nb = [[1], [2]]\n"),
        ("a = (1)\nb is 2", "a = 1\nb = 2\n"),
        ("a = 1, -2", "a = [1, -2]\n"),
        (
            "a = {b: None, 1: [true]}",
            "a = {\"b\": null, \"1\": [true]}\n",
        ),
        ("a = f\"{{x}}\"", "a = \"{x}\"\n"),
        ("a = \"\\u00e9\"", "a = \"u00e9\"\n"),
    ] {
        let written = CompiledProgram::new(program).unwrap().to_source();
        assert_eq!(written.as_deref(), Some(text), "{program}");
    }
    for program in [
        "1",
        "pass",
        "a := 1",
        "a += 1",
        "class Item",
        "$Item.size = 1",
        "a.b = 1",
        "a = b",
        "a = nil",
        "a = True",
        "a is b",
        "a = 1 + 1",
        "a = +1",
        "a = - -1",
        "a = -b",
        "a = 1e400",
        "a = -1e400",
        "a = [1, b]",
        "a = {b}",
        "a = {b: c}",
        "a = {...b}",
        "a = 1 if true else 2",
        "a = \"$b\"",
        "a = \"{{b}}\"",
        "a = `b`",
        "a = /b/",
        "a = x -> x",
        "enum Color: RED, BLUE",
        "a = 1\nif true: b = 2",
        "return 1",
    ] {
        let written = CompiledProgram::new(program).unwrap().to_source();
        assert_eq!(written, None, "{program}");
    }
}

fn words(text: &str) -> BTreeSet<&str> {
    text.split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .filter(|word| !word.is_empty() && !word.starts_with(|first: char| first.is_ascii_digit()))
        .collect()
}

#[test]
fn a_name_is_refused_exactly_when_the_specification_lists_it_as_a_keyword() {
    let specification = specification();
    let section = section(&specification, "JSON fact sources");
    let (_, list) = section.split_once("The keywords are ").unwrap();
    let (list, _) = list.split_once("An object inside a value").unwrap();
    let keywords: BTreeSet<&str> = list.split('`').skip(1).step_by(2).collect();
    let lexer = include_str!("../src/lang/ast/lexer/token.rs");
    let grammar = include_str!("../docs/nucleoid.ebnf");
    assert!(keywords.is_subset(&words(lexer)) && keywords.is_subset(&words(grammar)));
    let known = &(&words(&specification) | &words(grammar)) | &words(lexer);
    for word in known {
        let json = format!("{{\"{word}\": 1}}");
        let assigned = Runtime::new().run(&format!("{word} = 1")).is_ok();
        assert_eq!(assigned, !keywords.contains(word), "{word}");
        if assigned {
            compiled(&json);
        } else {
            let message = format!("Cannot assign to '{word}'");
            assert_eq!(refused(&json), (message, Position::new(1, 2)));
        }
    }
}

#[test]
fn a_name_that_no_program_can_assign_is_quoted_as_written() {
    for name in [
        "",
        " ",
        "unit price",
        " a",
        "a ",
        "a\\n",
        "a\\u0020",
        "é",
        "\\u00e9",
        "1",
        "1a",
        "a.b",
        "a-b",
        "$a",
        "@a",
        "a#",
        "a//b",
        "a/**/",
        "'a'",
        "\\\"a\\\"",
        "a = 1; b",
        "\\u0069f",
    ] {
        let json = format!("{{\"a\": 1,\n  \"{name}\": 2}}");
        let message = format!("Cannot assign to '{name}'");
        assert_eq!(refused(&json), (message, Position::new(2, 3)), "{json}");
        compiled(&format!("{{\"a\": {{\"{name}\": 2}}}}"));
    }
    let mut runtime = Runtime::new();
    let program = compiled("{\"\\u0070rice\": 9}");
    runtime.run_compiled(&program).unwrap();
    assert_eq!(runtime.run("price").unwrap(), Value::number(9));
}

const MISTAKES: [(&str, &str); 70] = [
    ("{\"a\": 1 ^\"b\": 2}", "expected ',' or '}'"),
    ("{\"a\": 1^; \"b\": 2}", "expected ',' or '}'"),
    ("{\"a\": 1^]", "expected ',' or '}'"),
    ("{\"a\": {\"b\": 1 ^\"c\": 2}}", "expected ',' or '}'"),
    ("{\"a\": \"x\" ^\"y\"}", "expected ',' or '}'"),
    ("{\"a\": true^:}", "expected ',' or '}'"),
    ("{\"a\": 1^é}", "expected ',' or '}'"),
    ("{\"a\": 1^\u{c}}", "expected ',' or '}'"),
    ("{\"a\": [1 ^2]}", "expected ',' or ']'"),
    ("{\"a\": [1, 2^}", "expected ',' or ']'"),
    ("{\"a\": [{} ^{}]}", "expected ',' or ']'"),
    ("{\"a\": 1^,}", "trailing comma"),
    ("{\"a\": 1^,\n}", "trailing comma"),
    ("{\"a\": [1^, ]}", "trailing comma"),
    ("{\"a\": {\"b\": 1 ^, }}", "trailing comma"),
    ("{\"a\": 1, ^b: 2}", "expected a name in double quotes"),
    ("{\"a\": 1, ^'b': 2}", "expected a name in double quotes"),
    ("{\"a\": 1, ^2: 2}", "expected a name in double quotes"),
    ("{\"a\": 1,^, \"b\": 2}", "expected a name in double quotes"),
    ("{\"a\": 1, ^]", "expected a name in double quotes"),
    ("{\"a\": [1, ^}", "expected a value"),
    ("{\"a\": {^b}}", "expected a name in double quotes"),
    ("{\"a\": 1, \"b\" ^2}", "expected ':'"),
    ("{\"a\": 1, \"b\"^}", "expected ':'"),
    ("{\"a\": {\"b\"^, \"c\": 1}}", "expected ':'"),
    ("{\"a\": ^}", "expected a value"),
    ("{\"a\": ^, \"b\": 1}", "expected a value"),
    ("{\"a\":^: 1}", "expected a value"),
    ("{\"a\": [^, 1]}", "expected a value"),
    ("{\"a\": [1, ^, 2]}", "expected a value"),
    ("{\"a\": [^}", "expected a value"),
    ("{\"a\": ^True}", "expected a value"),
    ("{\"a\": ^nul}", "expected a value"),
    ("{\"a\": ^NaN}", "expected a value"),
    ("{\"a\": ^'x'}", "expected a value"),
    ("{\"a\": ^+1}", "expected a value"),
    ("{\"a\": ^.5}", "expected a value"),
    ("{\"a\": ^/* c */ 1}", "expected a value"),
    ("{\"a\": ^\u{a0}1}", "expected a value"),
    ("{\"a\": ^\"x\n\"}", "unterminated string"),
    ("{\"a\": ^\"x\r\", \"b\": 1}", "unterminated string"),
    ("{\"a\": ^\"x}", "unterminated string"),
    ("{\"a\": 1, ^\"b: 2}", "unterminated string"),
    ("{\"a\": ^\"x\\\"}", "unterminated string"),
    ("{\"a\": ^\"x\\", "unterminated string"),
    ("{\"a\": ^\"\\u12", "unterminated string"),
    ("{\"a\": ^\"\\ud83d", "unterminated string"),
    ("{\"a\": ^\"\\ud83d\\ude0", "unterminated string"),
    ("{\"a\": 1, ^\"b\\", "unterminated string"),
    ("{\"a\": \"x^\\x\"}", "invalid escape"),
    ("{\"a\": \"\\n^\\é\"}", "invalid escape"),
    ("{\"a\": \"\\u00e9^\\u00g9\"}", "invalid escape"),
    ("{\"a\": \"^\\u12\"}", "invalid escape"),
    ("{\"a\": \"é日本 ^\\x\"}", "invalid escape"),
    ("{\"a\": \"^\\x", "invalid escape"),
    ("{\"a\": \"^\\ud83dx", "invalid escape"),
    ("{\"a\": \"^\\\n\"}", "invalid escape"),
    ("{\"a\": \"^\\u12\n", "invalid escape"),
    ("{\"a\": \"x^\ty\"}", "unescaped control character"),
    ("{\"a\": \"😀^\t\"}", "unescaped control character"),
    ("{\"a\": \"x\\ty^\u{1}\"}", "unescaped control character"),
    ("{\"a\": ^01}", "invalid number"),
    ("{\"a\": ^1.}", "invalid number"),
    ("{\"a\": [^-]}", "invalid number"),
    ("{\"a\": ^1e+}", "invalid number"),
    ("{\"a\": ^0x10}", "invalid number"),
    ("{\"a\": ^1x}", "invalid number"),
    ("{\"a\": ^-Infinity}", "invalid number"),
    ("{\"a\": 1} ^x", "unexpected text after the object"),
    (
        "{\"a\": 1}\n^{\"b\": 2}",
        "unexpected text after the object",
    ),
];

const REFUSED_VALUES: [(&str, &str); 8] = [
    ("{\"a\": \"x ^\\ud83d\"}", "invalid escape"),
    ("{\"a\": \"\\ud83d\\ude00^\\ude00\"}", "invalid escape"),
    ("{\"a\": \"^\\ud83d\\u0041\"}", "invalid escape"),
    ("{\"a\": {\"^\\udead\": 1}}", "invalid escape"),
    ("{\"a\": ^1e400}", "number out of range"),
    ("{\"a\": [0, ^-1e400]}", "number out of range"),
    ("{\"a\": ^1.7976931348623159e308}", "number out of range"),
    ("{\"^\\ud83d\": 1}", "invalid escape"),
];

const UNFINISHED: [&str; 12] = [
    "{",
    "{\"a\"",
    "{\"a\":",
    "{\"a\": 1",
    "{\"a\": 1,",
    "{\"a\": 1,\n",
    "{\"a\": [",
    "{\"a\": [1",
    "{\"a\": [1,",
    "{\"a\": {",
    "{\"a\": {}",
    "{\"a\": \"\\\\\"",
];

#[test]
fn every_reason_stands_at_its_mistake() {
    let marked = MISTAKES
        .iter()
        .chain(&REFUSED_VALUES)
        .map(|&(text, reason)| (text.to_owned(), reason));
    let unfinished = UNFINISHED
        .iter()
        .map(|text| (format!("{text}^"), "unexpected end of input"));
    for (text, reason) in marked.chain(unfinished) {
        let rest = text.strip_prefix('{').unwrap();
        for opening in [
            "{",
            " \t{ ",
            "{\"first\": \"é日本😀\", ",
            "{\"first\": 1,\n",
            "\r\n{\r\n\t\"first\": [\"é\", {}],\r\n  ",
        ] {
            let marked = format!("{opening}{rest}");
            let (before, _) = marked.split_once('^').unwrap();
            let json = marked.replacen('^', "", 1);
            assert_eq!(
                refused(&json),
                (format!("Invalid JSON: {reason}"), place(before)),
                "{json}"
            );
        }
    }
}

#[test]
fn the_first_mistake_of_a_text_that_is_no_json_comes_before_its_names() {
    assert_eq!(
        refused("{\"unit price\": 1e400, \"a\": 1,}"),
        (
            "Invalid JSON: trailing comma".to_owned(),
            place("{\"unit price\": 1e400, \"a\": 1")
        )
    );
    assert_eq!(
        refused("{\"a\": [1 2], \"b\": \"\\x\"}").0,
        "Invalid JSON: expected ',' or ']'"
    );
    assert_eq!(
        refused("{\"a\": 1e400, \"unit price\": 1}").0,
        "Invalid JSON: number out of range"
    );
    for json in [
        "{\"unit price\": 1e400}",
        "{\"unit price\": 1, \"a\": 1e400}",
    ] {
        assert_eq!(refused(json).0, "Cannot assign to 'unit price'");
    }
}

#[test]
fn only_an_object_is_read() {
    for text in [
        "[1, 2]",
        " 5",
        "\"x\"",
        "true",
        "null",
        "x",
        "}",
        "a = 1",
        "\u{feff}\u{feff}{}",
    ] {
        let text = format!("\n{text}");
        let column = text.len() - text.trim_start().len();
        assert_eq!(
            refused(&text),
            (
                "Invalid JSON: expected an object".to_owned(),
                Position::new(2, column)
            ),
            "{text}"
        );
    }
    for text in ["", "\n  "] {
        let message = "Invalid JSON: unexpected end of input".to_owned();
        assert_eq!(refused(text), (message, place(text)));
    }
}

fn damaged(generator: &mut Generator, json: &str) -> String {
    const PATCHES: [&str; 32] = [
        ",", ":", "{", "}", "[", "]", "\"", "'", "\\", "\\u12", "\\ud800", " ", "\n", "\t",
        "\u{1}", "0", "1", "-", "+", ".", "e", "true", "nul", "é", "//", ";", "\u{feff}", "01",
        "1.", "1e400", "\r", "\"b\": 1",
    ];
    let mut characters: Vec<char> = json.chars().collect();
    for _ in 0..=generator.below(2) {
        let start = generator.below(characters.len() + 1);
        let end = characters.len().min(start + generator.below(3));
        let patch = if generator.below(3) == 0 {
            ""
        } else {
            generator.pick(&PATCHES)
        };
        characters.splice(start..end, patch.chars());
        if generator.below(6) == 0 {
            characters.truncate(start);
        }
    }
    characters.into_iter().collect()
}

fn could_become_json(text: &str) -> bool {
    match serde_json::from_str::<IgnoredAny>(text) {
        Ok(_) => true,
        Err(error) => error.is_eof(),
    }
}

#[test]
fn a_text_is_read_only_when_serde_json_takes_it() {
    let mut generator = Generator(25_400);
    let mut read = 0;
    let mut mistaken = 0;
    for _ in 0..6_000 {
        let entries = entries(&mut generator);
        let (json, _) = source(&entries, &mut generator);
        let damaged = damaged(&mut generator, &json);
        let text = damaged.strip_prefix('\u{feff}').unwrap_or(&damaged);
        let judged = serde_json::from_str::<IgnoredAny>(text).is_ok();
        let error = match CompiledProgram::from_json(&damaged) {
            Ok(_) => {
                assert!(judged, "{text}");
                read += 1;
                continue;
            }
            Err(error) => error,
        };
        let message = error.message();
        let refusal = message.strip_prefix("Invalid JSON: ");
        if judged {
            let known = message.starts_with("Cannot assign to '")
                || matches!(
                    refusal,
                    Some("invalid escape" | "number out of range" | "expected an object")
                );
            assert!(known, "{text}: {error}");
            continue;
        }
        mistaken += 1;
        let reason = refusal.unwrap_or_else(|| panic!("{text}: {error}"));
        let position = error.position().unwrap();
        let line_start: usize = text
            .split_inclusive('\n')
            .take(position.line - 1)
            .map(str::len)
            .sum();
        let offset = text[line_start..]
            .char_indices()
            .map(|(index, _)| line_start + index)
            .chain([text.len()])
            .nth(position.column - 1)
            .unwrap_or_else(|| panic!("{text}: {error}"));
        assert_eq!(place(&text[..offset]), position, "{text}: {error}");
        if reason != "expected an object" {
            assert!(could_become_json(&text[..offset]), "{text}: {error}");
        }
        if reason == "unexpected end of input" {
            assert_eq!(offset, text.len(), "{text}: {error}");
            assert!(could_become_json(text), "{text}: {error}");
        }
    }
    assert!(read > 500 && mistaken > 2_000, "{read} {mistaken}");
}

#[test]
fn a_value_nests_as_deep_as_in_a_program() {
    fn nested(levels: usize, open: &str, close: &str, value: &str) -> String {
        format!("{}{value}{}", open.repeat(levels), close.repeat(levels))
    }

    thread::Builder::new()
        .stack_size(LARGE_STACK)
        .spawn(|| {
            for (value, limit) in [
                ("1", 61),
                ("\"s\"", 61),
                ("null", 61),
                ("[]", 61),
                ("{}", 61),
                ("-1", 60),
                ("[1]", 60),
                ("{\"b\": -1}", 59),
            ] {
                for (open, close) in [("[", "]"), ("{\"a\": ", "}"), ("[0, ", ", null]")] {
                    for levels in limit - 2..=limit + 2 {
                        let value = nested(levels, open, close, value);
                        let read = CompiledProgram::from_json(&format!("{{\"x\": {value}}}"));
                        let program = CompiledProgram::new(&format!("x = {value}"));
                        assert_eq!(program.is_ok(), levels <= limit, "{value}");
                        match read {
                            Ok(read) => {
                                assert!(levels <= limit, "{value}");
                                let text = read.to_source().unwrap();
                                let again = CompiledProgram::new(&text).unwrap();
                                assert_eq!(statements(&again), statements(&read));
                            }
                            Err(error) => {
                                assert!(levels > limit, "{value}: {error}");
                                assert_eq!(error.message(), program.unwrap_err().message());
                            }
                        }
                    }
                }
            }
            let deep = nested(62, "[", "]", "[7]");
            let place = Position::new(1, "{\"x\": ".len() + 62 + 1);
            assert_eq!(
                refused(&format!("{{\"x\": {deep}}}")),
                ("Expressions are nested too deeply".to_owned(), place)
            );
            for levels in [1_000, 200_000] {
                let deep = format!("{{\"x\": {}", nested(levels, "[", "]", "1"));
                assert_eq!(
                    refused(&format!("{deep}}}")).0,
                    "Expressions are nested too deeply"
                );
                assert_eq!(refused(&deep).0, "Invalid JSON: unexpected end of input");
                let open = format!("{{\"x\": {}", "[{\"a\":".repeat(levels));
                assert_eq!(refused(&open).0, "Invalid JSON: unexpected end of input");
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn compiled_json_runs_in_batches_and_undoably_like_its_twin() {
    let facts = compiled(FACTS);
    let model = CompiledProgram::new(TOTAL).unwrap();
    let update = compiled("{\"price\": 12}");
    let mut runtime = Runtime::new();
    let query = CompiledProgram::new("total").unwrap();
    let results = runtime
        .run_compiled_batch(&[facts, model, update, query])
        .unwrap();
    assert_eq!(results.last(), Some(&Value::number(60)));

    let before = format!("{:?}", runtime.state);
    let mut twin = runtime.clone();
    let program = compiled("{\"price\": 2, \"extra\": {\"a\": [1]}, \"total\": 7}");
    let (value, mut transaction) = runtime.run_compiled_undoable(&program).unwrap();
    assert_eq!(value, Value::number(7));
    let (_, recorded) = twin.run_undoable(&program.to_source().unwrap()).unwrap();
    assert_eq!(transaction.len(), recorded.len());
    assert_equivalent(&runtime, None, &twin, None);
    transaction.rollback(&mut runtime.state, &mut runtime.graph);
    assert_eq!(format!("{:?}", runtime.state), before);

    runtime.run("if price > 20: throw \"too high\"").unwrap();
    let kept = format!("{:?}", runtime.state);
    let high = compiled("{\"other\": 1,\n \"price\": 25}");
    for undoable in [true, false] {
        let error = if undoable {
            runtime.run_compiled_undoable(&high).unwrap_err()
        } else {
            runtime.run_compiled(&high).unwrap_err()
        };
        assert_eq!(error.kind(), ErrorKind::Thrown);
        assert_eq!(error.message(), "too high");
        assert_eq!(error.position(), Some(Position::new(2, 2)));
        assert_eq!(format!("{:?}", runtime.state), kept);
    }
}

#[test]
fn programs_are_never_read_as_json_by_the_library() {
    for source in [FACTS, "{\"a\": 1}"] {
        let message = "Unexpected ':'";
        assert_eq!(CompiledProgram::new(source).unwrap_err().message(), message);
        assert_eq!(Runtime::check(source).unwrap_err().message(), message);
        assert_eq!(Runtime::new().run(source).unwrap_err().message(), message);
        let error = Runtime::new().run_undoable(source).unwrap_err();
        assert_eq!(error.message(), message);
    }
}

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-json-fact-sources-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let workspace = Self { root };
        workspace.file("facts.json", FACTS);
        workspace.file("model.nuc", TOTAL);
        workspace.file("guard.nuc", GUARD);
        workspace
    }

    fn file(&self, name: &str, contents: impl AsRef<[u8]>) {
        std::fs::write(self.root.join(name), contents).unwrap();
    }

    fn text(&self, name: &str) -> String {
        std::fs::read_to_string(self.root.join(name)).unwrap()
    }

    fn run(&self, arguments: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .current_dir(&self.root)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = input.as_bytes().to_vec();
        let writer = thread::spawn(move || {
            if let Err(error) = stdin.write_all(&input) {
                assert_eq!(error.kind(), io::ErrorKind::BrokenPipe, "{error}");
            }
        });
        let output = child.wait_with_output().unwrap();
        writer.join().unwrap();
        output
    }

    #[track_caller]
    fn prints(&self, arguments: &[&str], input: &str, stdout: &str) {
        let output = self.run(arguments, input);
        assert_eq!(texts(&output), (Some(0), stdout, ""), "{arguments:?}");
    }

    #[track_caller]
    fn fails(&self, arguments: &[&str], input: &str, stderr: &str) {
        let output = self.run(arguments, input);
        assert_eq!(texts(&output), (Some(1), "", stderr), "{arguments:?}");
    }

    #[track_caller]
    fn session(&self, arguments: &[&str], input: &str) -> (String, String) {
        let output = self.run(arguments, input);
        assert!(output.status.success(), "{output:?}");
        let (_, stdout, stderr) = texts(&output);
        let (before, after) = stdout
            .split_once(BANNER)
            .unwrap_or_else(|| panic!("{stdout}"));
        (format!("{before}{after}"), stderr.to_owned())
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

fn texts(output: &Output) -> (Option<i32>, &str, &str) {
    let text = |bytes| std::str::from_utf8(bytes).unwrap();
    (
        output.status.code(),
        text(&output.stdout),
        text(&output.stderr),
    )
}

#[test]
fn every_source_of_the_command_line_may_be_json_in_any_order() {
    let workspace = Workspace::new("sources");
    workspace.file("update.json", "{\"price\": 12}");
    workspace.file("facts.txt", FACTS);
    workspace.prints(&["facts.json", "model.nuc"], "", "45\n");
    workspace.prints(&["facts.txt", "model.nuc"], "", "45\n");
    workspace.prints(&["update.json"], "", "12\n");
    workspace.prints(
        &["facts.json", "model.nuc", "update.json", "-e", "total"],
        "",
        "60\n",
    );
    workspace.prints(
        &["facts.json", "model.nuc", "--stdin", "-e", "total"],
        "{\"price\": 2}",
        "10\n",
    );
    workspace.prints(
        &["-e", "{\"a\": 41}", "-e", "{\"b\": 1}", "-e", "a + b"],
        "",
        "42\n",
    );
    workspace.prints(&["--stdin", "-e", "price * 2"], FACTS, "18\n");
    workspace.fails(
        &["facts.json", "update.json", "-e", "missing"],
        "",
        "-e 1: ReferenceError: missing is not defined (line 1, column 1)\n",
    );
}

#[test]
fn a_refused_source_runs_nothing_and_is_named_among_several() {
    let workspace = Workspace::new("refusals");
    workspace.file("failing.nuc", "missing");
    workspace.file("broken.json", "{\n  \"price\": 9\n  \"items\": []\n}\n");
    workspace.file("unit.json", "{\"unit price\": 9}");
    let comma = "SyntaxError: Invalid JSON: expected ',' or '}' (line 3, column 3)\n";
    let name = "SyntaxError: Cannot assign to 'unit price' (line 1, column 2)\n";
    for (file, message) in [("broken.json", comma), ("unit.json", name)] {
        let named = format!("{file}: {message}");
        workspace.fails(&[file], "", message);
        workspace.fails(&["--check", file], "", message);
        workspace.fails(&["-e", "1", "--check", file], "", &named);
        workspace.fails(&["failing.nuc", file, "guard.nuc"], "", &named);
    }
    workspace.fails(
        &["--stdin"],
        "{\"a\": 1,}",
        "SyntaxError: Invalid JSON: trailing comma (line 1, column 8)\n",
    );
    workspace.fails(
        &["-e", "1", "-e", "{\"a\": 01}"],
        "",
        "-e 2: SyntaxError: Invalid JSON: invalid number (line 1, column 7)\n",
    );
    workspace.fails(
        &["--error-format", "json", "broken.json"],
        "",
        "{\"column\":3,\"kind\":\"SyntaxError\",\"line\":3,\"message\":\"Invalid JSON: expected ',' or '}'\",\"source\":\"broken.json\"}\n",
    );
    workspace.prints(&["--check", "facts.json", "model.nuc"], "", "");
}

#[test]
fn rules_follow_an_entry_and_a_rule_that_throws_refuses_the_source() {
    let workspace = Workspace::new("rules");
    workspace.file("high.json", "{\n  \"other\": 1,\n  \"price\": 25\n}");
    workspace.file(
        "range.nuc",
        "low = 1\nhigh = 3\nif low > high: throw \"crossed\"\n",
    );
    workspace.prints(
        &[
            "guard.nuc",
            "-e",
            "double = price * 2",
            "-e",
            "{\"price\": 5}",
            "-e",
            "double",
        ],
        "",
        "10\n",
    );
    workspace.fails(
        &["guard.nuc", "high.json", "-e", "other"],
        "",
        "high.json: too high (line 3, column 3)\n",
    );
    workspace.fails(
        &["--error-format", "json", "guard.nuc", "high.json"],
        "",
        "{\"column\":3,\"kind\":\"Thrown\",\"line\":3,\"message\":\"too high\",\"source\":\"high.json\",\"value\":\"too high\"}\n",
    );
    workspace.fails(
        &["range.nuc", "-e", "{\"low\": 5, \"high\": 10}"],
        "",
        "-e 1: crossed (line 1, column 2)\n",
    );
    workspace.prints(
        &[
            "range.nuc",
            "-e",
            "{\"high\": 10, \"low\": 5}",
            "-e",
            "[low, high]",
        ],
        "",
        "5,10\n",
    );
    workspace.prints(
        &[
            "guard.nuc",
            "-e",
            "double = price * 2",
            "-e",
            "{\"double\": 5}",
            "-e",
            "price = 9",
            "-e",
            "double",
        ],
        "",
        "5\n",
    );
}

#[test]
fn every_option_shows_a_json_source_as_it_shows_the_twin() {
    let workspace = Workspace::new("options");
    let json = "{\"price\": 9, \"items\": [{\"qty\": 2, \"note\": \"${price} {{price}}\"}, {\"qty\": -3.5}]}";
    let twin = "price = 9\nitems = [{\"qty\": 2, \"note\": \"\\${price} \\{\\{price}}\"}, {\"qty\": -3.5}]\n";
    for options in [
        &[][..],
        &["--json"],
        &["--state"],
        &["--graph"],
        &["--dot"],
        &["--json", "--state", "--graph"],
        &["--error-format", "json"],
        &["--now", "0"],
        &["--max-steps", "8"],
    ] {
        for query in ["total", "assert(total, 1)", "why total"] {
            let run = |source| {
                let arguments = [options, &["--stdin", "-e", TOTAL, "-e", query]].concat();
                workspace.run(&arguments, source)
            };
            let (read, written) = (run(json), run(twin));
            assert_eq!(texts(&read), texts(&written), "{options:?} {query}");
            assert!(!read.stdout.is_empty(), "{options:?} {query}: {read:?}");
        }
    }
    workspace.prints(
        &["--max-steps", "2", "--json", "facts.json"],
        "",
        "[{\"qty\":2.0},{\"qty\":3.0}]\n",
    );
    workspace.fails(
        &["--max-steps", "1", "facts.json"],
        "",
        "TypeError: Step limit exceeded (line 1, column 14)\n",
    );
}

#[test]
fn the_beginning_alone_decides_that_a_text_is_json() {
    let workspace = Workspace::new("beginnings");
    workspace.prints(
        &["--stdin"],
        " \t\r\n{ \t\r\n\"a\" \t\r\n: \t\r\n7 \t\r\n} \t\r\n",
        "7\n",
    );
    for (source, message) in [
        (
            "{\"a\":",
            "Invalid JSON: unexpected end of input (line 1, column 6)",
        ),
        (
            "{\"a\": x}",
            "Invalid JSON: expected a value (line 1, column 7)",
        ),
        (
            "{\"a\":= 1}",
            "Invalid JSON: expected a value (line 1, column 6)",
        ),
        (
            "{\"a\\\"\": 1}",
            "Cannot assign to 'a\\\"' (line 1, column 2)",
        ),
        (
            "{\"\\\\\": 1}",
            "Cannot assign to '\\\\' (line 1, column 2)",
        ),
        (
            "{\"a\nb\": 1}",
            "Invalid JSON: unterminated string (line 1, column 2)",
        ),
        (
            "{\"${a}\": 1}",
            "Cannot assign to '${a}' (line 1, column 2)",
        ),
        (
            "{\"a\": 1}\nprice = 9",
            "Invalid JSON: unexpected text after the object (line 2, column 1)",
        ),
    ] {
        workspace.fails(&["--stdin"], source, &format!("SyntaxError: {message}\n"));
    }
}

#[test]
fn a_text_that_begins_otherwise_stays_a_program() {
    let workspace = Workspace::new("programs");
    for (source, stdout) in [
        ("{}", "null\n"),
        ("{ }", "null\n"),
        ("{\"a\"}", "a\n"),
        ("{\"a\" \"b\"}", "b\n"),
        ("{\"a\"; \"b\"}", "b\n"),
        ("{\"price\" 9}", "9\n"),
        ("{\"a\".length}", "1\n"),
        ("[1, 2]", "1,2\n"),
        ("\"{{1 + 1}}\"", "2\n"),
        ("5", "5\n"),
        ("null", "null\n"),
        ("({\"a\": 1}).a", "1\n"),
        ("{a} = {\"a\": 1}", "1\n"),
    ] {
        workspace.prints(&["--stdin"], source, stdout);
    }
    for (source, message) in [
        ("{a: 1}", "Unexpected ':' (line 1, column 5)"),
        ("{'a': 1}", "Unexpected ':' (line 1, column 7)"),
        ("{f\"a\": 1}", "Unexpected ':' (line 1, column 8)"),
        ("{{\"a\": 1}}", "Unexpected ':' (line 1, column 8)"),
        ("\u{c}{\"a\": 1}", "Unexpected ':' (line 1, column 8)"),
        ("# facts\n{\"a\": 1}", "Unexpected ':' (line 2, column 7)"),
        (
            "\u{feff}{}",
            "Unexpected character '\u{feff}' (line 1, column 1)",
        ),
        (
            "\u{feff}a = 1",
            "Unexpected character '\u{feff}' (line 1, column 1)",
        ),
    ] {
        workspace.fails(&["--stdin"], source, &format!("SyntaxError: {message}\n"));
    }
}

#[test]
fn one_byte_order_mark_before_an_object_is_skipped_and_counts_no_column() {
    let workspace = Workspace::new("mark");
    workspace.file("marked.json", format!("\u{feff}{FACTS}"));
    workspace.prints(&["marked.json", "model.nuc"], "", "45\n");
    workspace.prints(&["--stdin"], "\u{feff} \r\n{\"a\": 7}", "7\n");
    workspace.fails(
        &["--stdin"],
        "\u{feff}{\"a b\": 7}",
        "SyntaxError: Cannot assign to 'a b' (line 1, column 2)\n",
    );
    workspace.fails(
        &["--stdin"],
        "\u{feff}\u{feff}{\"a\": 7}",
        "SyntaxError: Unexpected character '\u{feff}' (line 1, column 1)\n",
    );
    assert_eq!(compiled("\u{feff}{}").to_source().as_deref(), Some(""));
    assert_eq!(
        refused("\u{feff}\u{feff}{}"),
        (
            "Invalid JSON: expected an object".to_owned(),
            Position::new(1, 1)
        )
    );
    let (stdout, stderr) = workspace.session(&[], ".load marked.json\nprice\n.save kept.nuc\n");
    assert_eq!(
        stdout,
        "[{\"qty\":2.0},{\"qty\":3.0}]\n9\nSaved 1 input to kept.nuc.\n"
    );
    assert_eq!(stderr, "");
    assert_eq!(
        workspace.text("kept.nuc"),
        "price = 9\nitems = [{\"qty\": 2}, {\"qty\": 3}]\n"
    );
}

#[test]
fn crlf_line_breaks_count_lines_as_in_a_program() {
    let workspace = Workspace::new("crlf");
    workspace.file(
        "facts.json",
        "{\r\n  \"price\": 9,\r\n  \"note\": \"a\\r\\nb\"\r\n}\r\n",
    );
    workspace.prints(&["facts.json", "-e", "[price, note.length]"], "", "9,4\n");
    let (stdout, _) = workspace.session(&[], ".load facts.json\n.save kept.nuc\n");
    assert_eq!(stdout, "a\r\nb\nSaved 1 input to kept.nuc.\n");
    let kept = "price = 9\nnote = \"a\\r\\nb\"\n";
    assert_eq!(workspace.text("kept.nuc"), kept);
    workspace.file("facts.json", "{\r\n  \"price\": 9,\r\n  \"é\": 1\r\n}\r\n");
    workspace.fails(
        &["facts.json"],
        "",
        "SyntaxError: Cannot assign to 'é' (line 3, column 3)\n",
    );
    workspace.file("facts.json", "{\r\n  \"price\": 9,\r\n}\r\n");
    workspace.fails(
        &["facts.json"],
        "",
        "SyntaxError: Invalid JSON: trailing comma (line 2, column 13)\n",
    );
}

#[test]
fn an_object_typed_into_a_session_stays_a_program() {
    let workspace = Workspace::new("typed");
    let (stdout, stderr) = workspace.session(
        &[],
        "{\"a\": 1}\n({\"a\": 1})\n.load facts.json\n{\"price\": 1}\nprice\n",
    );
    assert_eq!(stdout, "{\"a\":1.0}\n[{\"qty\":2.0},{\"qty\":3.0}]\n9\n");
    assert_eq!(
        stderr,
        "SyntaxError: Unexpected ':' (line 1, column 7)\nSyntaxError: Unexpected ':' (line 1, column 11)\n"
    );
}

#[test]
fn a_loaded_source_is_one_step_and_saves_the_text_of_its_twin() {
    let workspace = Workspace::new("session");
    workspace.file(
        "note.json",
        "{\"note\": \"${a} and {{b}}\", \"n\": [1, -0.5]}",
    );
    workspace.file("high.json", "{\"note\": 1, \"price\": 25}");
    workspace.file("broken.json", "{\"a\": 1,}");
    let (stdout, stderr) = workspace.session(
        &[],
        ".load guard.nuc\n.load note.json\nnote\n.load high.json\n.load broken.json\n.load facts.json\n.undo\nprice\nx = 2\n.save one.nuc\n.clear\n.load note.json\n.save two.nuc\n.undo\n.undo\n.undo\n.undo\n.undo\n.undo\n",
    );
    assert_eq!(
        stdout,
        "null\n1,-0.5\n${a} and {{b}}\n[{\"qty\":2.0},{\"qty\":3.0}]\nUndid '.load facts.json'.\n1\n2\nSaved 3 inputs to one.nuc.\nState cleared.\n1,-0.5\nSaved 1 input to two.nuc.\nUndid '.load note.json'.\nUndid '.clear'.\nUndid 'x = 2'.\nUndid '.load note.json'.\nUndid '.load guard.nuc'.\nNothing to undo.\n"
    );
    assert_eq!(
        stderr,
        "too high (line 1, column 13)\nSyntaxError: Invalid JSON: trailing comma (line 1, column 8)\n"
    );
    let note = "note = \"\\${a} and {\\{b}}\"\nn = [1, -0.5]\n";
    assert_eq!(workspace.text("one.nuc"), format!("{GUARD}{note}x = 2\n"));
    assert_eq!(workspace.text("two.nuc"), note);
}

#[test]
fn a_saved_session_replays_its_facts() {
    let workspace = Workspace::new("replay");
    workspace.file(
        "facts.json",
        "{\"price\": 9, \"items\": [{\"qty\": 2}], \"note\": \"\\\"\\\\\\n\\r\\t\\u0000\\u0001 ${price} $price {{price}} é😀\", \"n\": [-0, 1e300, 5e-324]}",
    );
    let query = "[total, note, n, items]";
    let (stdout, stderr) = workspace.session(
        &["--json", "-i", "facts.json", "model.nuc"],
        &format!("class Room:\n\n.load facts.json\n{query}\n.save saved.nuc\n"),
    );
    assert_eq!(stderr, "");
    let state = stdout.lines().rev().nth(1).unwrap();
    assert!(state.starts_with("[18.0,\"\\\"\\\\\\n\\r\\t"), "{state}");
    let saved = workspace.text("saved.nuc");
    assert_eq!(saved.matches("price = 9\n").count(), 2, "{saved}");
    assert!(saved.contains("class Room:\npass\nprice = 9\n"), "{saved}");
    let run = workspace.run(&["--json", "saved.nuc", "-e", query], "");
    assert_eq!(texts(&run), (Some(0), &*format!("{state}\n"), ""));
    let input = format!("{query}\n.save again.nuc\n");
    let (opened, _) = workspace.session(&["--json", "-i", "saved.nuc"], &input);
    assert_eq!(opened.lines().nth(1), Some(state), "{opened}");
    assert_eq!(workspace.text("again.nuc"), saved);
    let input = format!(".load saved.nuc\n{query}\n.save again.nuc\n");
    let (loaded, _) = workspace.session(&["--json"], &input);
    assert_eq!(loaded.lines().nth(1), Some(state), "{loaded}");
    assert_eq!(workspace.text("again.nuc"), saved);
}

#[test]
fn a_session_opened_on_json_keeps_every_source_that_ran() {
    let workspace = Workspace::new("opened");
    let (stdout, stderr) = workspace.session(
        &["-i", "guard.nuc", "facts.json", "-e", "{\"extra\": \"$\"}"],
        ".undo\nprice\n.save kept.nuc\n",
    );
    assert_eq!(
        stdout,
        "$\nNothing to undo.\n9\nSaved 3 inputs to kept.nuc.\n"
    );
    assert_eq!(stderr, "");
    assert_eq!(
        workspace.text("kept.nuc"),
        format!("{GUARD}price = 9\nitems = [{{\"qty\": 2}}, {{\"qty\": 3}}]\nextra = \"$\"\n")
    );
    let output = workspace.run(
        &["-i", "guard.nuc", "-e", "{\"price\": 25}", "facts.json"],
        "price\n.save kept.nuc\n",
    );
    let (status, stdout, stderr) = texts(&output);
    assert_eq!(status, Some(1));
    assert_eq!(stderr, "-e 1: too high (line 1, column 2)\n");
    assert_eq!(stdout, format!("{BANNER}9\nSaved 2 inputs to kept.nuc.\n"));
}

#[test]
fn a_session_shows_a_json_source_as_it_shows_the_twin() {
    let workspace = Workspace::new("shown");
    workspace.file("facts.nuc", compiled(FACTS).to_source().unwrap());
    let transcript = |file: &str| {
        let input = format!(
            ".graph on\n.load model.nuc\n.load {file}\n.load model.nuc\n.json on\n.load {file}\nassert(total, 1)\n.state\n.dot\n.undo\n.state\n.clear\n.load {file}\n.state\n"
        );
        let (stdout, stderr) = workspace.session(&[], &input);
        (stdout.replace(file, "FILE"), stderr)
    };
    let (read, written) = (transcript("facts.json"), transcript("facts.nuc"));
    assert_eq!(read, written);
    assert!(read.0.contains("Undid '.load FILE'.\n"), "{}", read.0);
}

#[test]
fn the_documents_describe_the_feature() {
    let specification = specification();
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let readme = include_str!("../README.md").replace("\r\n", "\n");
    let contract = section(&specification, "JSON fact sources");
    assert!(contract.contains("[NUC 254](docs/nuc-0254.md)"));
    let digest = section(&reference, "JSON fact sources");
    assert!(digest.contains("[NUC 254](nuc-0254.md)"));
    assert!(digest.contains("(../nucleoid.spec.md#json-fact-sources)"));
    assert!(readme.contains("| `nucleoid facts.json model.nuc` |"));
    assert!(readme.contains("(docs/README.md#json-fact-sources)"));
    for (document, headings) in [
        (
            &specification,
            &[
                "Reusable compiled programs",
                "Atomic compiled program batches",
                "Command-line syntax check",
                "Multi-file runs",
                "Inline program arguments",
                "Standard input programs",
                "Interactive file loading",
                "Interactive session saving",
            ][..],
        ),
        (
            &reference,
            &[
                "Reusable compiled programs (Rust library)",
                "Command-line syntax check",
                "Interactive file loading",
                "Interactive session saving",
            ],
        ),
    ] {
        for heading in headings {
            let section = section(document, heading);
            assert!(section.contains("(#json-fact-sources)"), "{heading}");
        }
    }
    let flat = contract.split_whitespace().collect::<Vec<_>>().join(" ");
    let reasons = MISTAKES
        .iter()
        .chain(&REFUSED_VALUES)
        .map(|(_, reason)| *reason)
        .chain(["unexpected end of input"]);
    for reason in reasons {
        assert!(flat.contains(&format!("`{reason}`")), "{reason}");
    }
}

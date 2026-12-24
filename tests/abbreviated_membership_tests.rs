mod common;

use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Keyword, Spanned, Token, tokenize};
use nucleoid::lang::ast::{Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime};

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid abbreviates membership tests that share a left operand",
    "Nucleoid keeps abbreviated membership tests live in class level rules",
    "Nucleoid continues symbolic comparisons with membership tests",
];
const REFERENCE_TITLE: &str = "Nucleoid abbreviates membership tests";
const FEATURES_TITLE: &str = "Abbreviated membership tests admit members and their guests";
const EXAMPLES_TITLE: &str = "Abbreviated membership tests search each sequencing read apart";

const JOINERS: [&str; 4] = ["and", "or", "&&", "||"];
const MEMBERSHIPS: [&str; 3] = ["in", "not in", "!in"];
const OPERATORS: [&str; 8] = ["<", "<=", ">", ">=", "==", "!=", "===", "!=="];

const SUBJECTS: [(&str, &[&str]); 6] = [
    (SPEC_TITLES[0], &["user", "user", "user"]),
    (SPEC_TITLES[1], &["$Book.title", "$Book.title"]),
    (SPEC_TITLES[2], &["port", "port"]),
    (REFERENCE_TITLE, &["color", "color"]),
    (FEATURES_TITLE, &["name"]),
    (EXAMPLES_TITLE, &["\"GATTACA\""]),
];

const COUNTERPARTS: [(&str, &str); 6] = [
    (
        SPEC_TITLES[0],
        "admins = [\"ada\"]\neditors = [\"bo\", \"cy\"]\nowners = []\nbanned = [\"cy\"]\nuser = \"ada\"\nstaff = user in admins or user in editors or user in owners\nposts = user in editors and user not in banned\nassert: [staff, posts], [true, false]\nuser = \"cy\"\nassert: [staff, posts], [true, false]\nuser = \"dee\"\nowners.push(\"dee\")\nassert: [staff, posts], [true, false]\neditors.push(\"dee\")\nassert: (why staff)[0].rule, \"staff = (user in admins)||(user in editors)||(user in owners)\"\n[staff, posts]",
    ),
    (
        SPEC_TITLES[1],
        "class Book\nlent = [\"Dune\"]\nlost = []\n$Book.available = .title not in lent and .title not in lost\nif $Book.title in lent and $Book.title in lost: throw \"LOST_ON_LOAN\"\ndune = Book(title=\"Dune\")\nemma = Book(title=\"Emma\")\nassert: [dune.available, emma.available], [false, true]\nlost.push(\"Emma\")\nassert: emma.available, false\ntry: lost.push(\"Dune\")\ncatch error: assert: error, \"LOST_ON_LOAN\"\nassert: [lost, dune.available], [[\"Emma\"], false]\nassert: (why emma.available)[0].rule, \"\\$Book.available = (\\$Book.title not in lent)&&(\\$Book.title not in lost)\"\nlent = []\n[dune.available, emma.available]",
    ),
    (
        SPEC_TITLES[2],
        "free = [80, 3000, 8080]\nblocked = [8080]\nwanted = [3000, 8080]\nusable = all port in wanted: port >= 1024 and port in free and port not in blocked\nassert: usable, false\nblocked = []\nassert: usable, true\nfree.pop()\nassert: usable, false\nwanted = [80]\nusable",
    ),
    (
        REFERENCE_TITLE,
        "palette = [\"red\", \"green\"]\ncustom = [\"teal\"]\nretired = [\"green\"]\ncolor = \"teal\"\nknown = color in palette or color in custom\nusable = color in palette and color not in retired\nassert: [known, usable], [true, false]\ncolor = \"green\"\nassert: [known, usable], [true, false]\nretired = []\nusable",
    ),
    (
        FEATURES_TITLE,
        "members = [\"ann\"]\nguests = [\"bob\"]\nname = \"bob\"\nadmitted = name in members or name in guests\nfee = name in members ? 2 : 5\nassert: [admitted, fee], [true, 5]\nname = \"cid\"\nassert: admitted, false\nmembers.push(\"cid\")\n[admitted, fee]",
    ),
    (
        EXAMPLES_TITLE,
        "left = \"CCGAT\"\nright = \"TACAGG\"\nfound = \"GATTACA\" in left or \"GATTACA\" in right\nassert: found, false\nright = \"TGATTACA\"\nassert: found, true\nleft = \"GATTACAC\"\nright = \"TACAGG\"\nfound",
    ),
];

fn documents() -> [Vec<common::Case>; 5] {
    [
        common::cases(include_str!("../nucleoid.spec.md")),
        common::cases(include_str!("reference.md")),
        common::snippets(include_str!("../README.md"), "README.md"),
        common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
    ]
}

fn find(title: &str) -> common::Case {
    let found: Vec<common::Case> = documents()
        .into_iter()
        .flatten()
        .filter(|case| case.title == title)
        .collect();
    assert_eq!(found.len(), 1, "{title} stands once");
    found.into_iter().next().unwrap()
}

fn joins(token: &Token) -> bool {
    matches!(
        token,
        Token::AndAnd | Token::OrOr | Token::Keyword(Keyword::And | Keyword::Or)
    )
}

fn compares(token: &Token) -> bool {
    matches!(
        token,
        Token::Less
            | Token::LessEqual
            | Token::Greater
            | Token::GreaterEqual
            | Token::Equal
            | Token::NotEqual
            | Token::StrictEqual
            | Token::StrictNotEqual
    )
}

fn adjacent(first: &Spanned, second: &Spanned) -> bool {
    second.position.line == first.position.line
        && second.position.column == first.position.column + 1
}

fn starts_membership(first: &Spanned, second: Option<&Spanned>) -> bool {
    let followed_by_in = |second: &Spanned| second.token == Token::Keyword(Keyword::In);
    match first.token {
        Token::Keyword(Keyword::In) => true,
        Token::Keyword(Keyword::Not) => second.is_some_and(followed_by_in),
        Token::Bang => {
            second.is_some_and(|second| followed_by_in(second) && adjacent(first, second))
        }
        _ => false,
    }
}

fn abbreviations(source: &str) -> Vec<Position> {
    let tokens = tokenize(source).unwrap();
    let mut found = Vec::new();
    for (index, joiner) in tokens.iter().enumerate() {
        let Some(first) = tokens.get(index + 1) else {
            continue;
        };
        if !joins(&joiner.token) || first.position.line != joiner.position.line {
            continue;
        }
        let piped = joiner.token == Token::OrOr
            && first.token == Token::Greater
            && first.position.column == joiner.position.column + 2;
        if (compares(&first.token) && !piped) || starts_membership(first, tokens.get(index + 2)) {
            found.push(first.position);
        }
    }
    found
}

fn interpolated(source: &str) -> usize {
    tokenize(source)
        .unwrap()
        .iter()
        .filter(|spanned| match &spanned.token {
            Token::Template(text) | Token::StringTemplate(text) | Token::FString(text) => {
                JOINERS.iter().any(|joiner| {
                    MEMBERSHIPS
                        .iter()
                        .chain(&OPERATORS)
                        .any(|operator| text.contains(&format!("{joiner} {operator} ")))
                })
            }
            _ => false,
        })
        .count()
}

fn written_out(source: &str, subjects: &[&str]) -> String {
    let found = abbreviations(source);
    assert_eq!(found.len(), subjects.len(), "{source}");
    let mut lines: Vec<String> = source.split('\n').map(str::to_string).collect();
    for (at, subject) in found.iter().zip(subjects).rev() {
        let line = &mut lines[at.line - 1];
        assert!(line.is_ascii(), "{line}");
        line.insert_str(at.column - 1, &format!("{subject} "));
    }
    let written = lines.join("\n");
    assert!(abbreviations(&written).is_empty(), "{written}");
    written
}

fn lexer_tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap()
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn statements(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn tree(source: &str) -> String {
    format!("{:?}", statements(source))
}

fn checked(case: &common::Case) -> (String, usize) {
    let count = common::assertions::protected_assertions(&statements(&case.source)).len();
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, count)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), count, "{}", case.title);
    (runtime.serialize_json(&value).unwrap(), count)
}

fn normalized(text: &str) -> String {
    let mut ids: Vec<&str> = Vec::new();
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("obj:") {
        let (before, found) = rest.split_at(start + 4);
        out.push_str(before);
        let digits = found.chars().take_while(char::is_ascii_digit).count();
        let (id, after) = found.split_at(digits);
        let index = match ids.iter().position(|known| *known == id) {
            Some(index) => index,
            None => {
                ids.push(id);
                ids.len() - 1
            }
        };
        out.push_str(&index.to_string());
        rest = after;
    }
    out.push_str(rest);
    out
}

fn run(source: &str) -> (String, String) {
    let mut runtime = Runtime::new();
    let outcome = match runtime.run(source) {
        Ok(value) => runtime.serialize_json(&value).unwrap(),
        Err(error) => format!(
            "{:?}: {} {:?}",
            error.kind(),
            error.message(),
            error.position()
        ),
    };
    (
        normalized(&outcome),
        normalized(&format!("{:?}", runtime.graph)),
    )
}

fn side_by_side(abbreviated: &str, written: &str) -> String {
    assert!(
        abbreviations(abbreviated).len() + interpolated(abbreviated) > 0,
        "{abbreviated}"
    );
    assert_eq!(
        abbreviations(written).len() + interpolated(written),
        0,
        "{written}"
    );
    assert_eq!(tree(abbreviated), tree(written), "{abbreviated}");
    assert_eq!(
        generate_all(&statements(abbreviated)),
        generate_all(&statements(written)),
        "{abbreviated}"
    );
    let outcome = run(abbreviated);
    assert_eq!(outcome, run(written), "{abbreviated}");
    assert!(
        !outcome.0.starts_with("Syntax"),
        "{abbreviated}: {outcome:?}"
    );
    outcome.0
}

#[test]
fn every_case_builds_the_tree_and_results_of_its_written_out_form() {
    for (title, subjects) in SUBJECTS {
        let case = find(title);
        assert!(case.expected.is_some(), "{title} declares a return");
        let spelling = common::Case {
            title: case.title.clone(),
            source: written_out(&case.source, subjects),
            expected: case.expected.clone(),
        };
        assert_eq!(tree(&case.source), tree(&spelling.source), "{title}");
        assert_eq!(
            generate_all(&statements(&case.source)),
            generate_all(&statements(&spelling.source)),
            "{title}"
        );
        let (value, count) = checked(&case);
        assert!(count > 0, "{title} asserts its behavior");
        assert_eq!((value, count), checked(&spelling), "{title}");
        let saved: usize = subjects.iter().map(|subject| lexer_tokens(subject)).sum();
        assert_eq!(
            lexer_tokens(&spelling.source) - lexer_tokens(&case.source),
            saved,
            "{title}"
        );
    }
}

#[test]
fn every_case_gives_what_its_recorded_counterpart_gives_in_fewer_tokens() {
    for (title, counterpart) in COUNTERPARTS {
        let case = find(title);
        assert!(abbreviations(counterpart).is_empty(), "{title}");
        let accepted = common::Case {
            title: case.title.clone(),
            source: counterpart.to_string(),
            expected: case.expected.clone(),
        };
        assert_eq!(checked(&case), checked(&accepted), "{title}");
        assert!(
            lexer_tokens(&case.source) < lexer_tokens(counterpart),
            "{title}"
        );
    }
}

const SETUP: &str = "class P\np = P(v=5)\nx = 5\nxs = [5, 9]\no = {a: {b: 5}}\ndef f(k) => k";

const LEFT_OPERANDS: [&str; 11] = [
    "x",
    "o.a.b",
    "p.v",
    "xs[0]",
    "f(x)",
    "x@first",
    "x + 1",
    "(x * 2)",
    "-x",
    "sum of xs",
    "xs.length",
];

const FIRST_TESTS: [&str; 5] = [
    "in [5, 10]",
    "not in [5, 10]",
    "!in [5, 10]",
    ">= 5",
    "== 2",
];

#[test]
fn abbreviations_run_as_their_written_out_forms_over_operands_operators_and_joiners() {
    let mut programs = 0;
    for left in LEFT_OPERANDS {
        for joiner in JOINERS {
            for first in FIRST_TESTS {
                for membership in MEMBERSHIPS {
                    let tail = "\n[r, (why r).map(e => e.rule)]";
                    let abbreviated = format!(
                        "{SETUP}\nr = {left} {first} {joiner} {membership} [2, 6, 14]{tail}"
                    );
                    let written = format!(
                        "{SETUP}\nr = {left} {first} {joiner} {left} {membership} [2, 6, 14]{tail}"
                    );
                    side_by_side(&abbreviated, &written);
                    programs += 1;
                }
            }
        }
    }
    assert_eq!(
        programs,
        LEFT_OPERANDS.len() * JOINERS.len() * FIRST_TESTS.len() * MEMBERSHIPS.len()
    );
    for joiner in JOINERS {
        for first in MEMBERSHIPS {
            for operator in OPERATORS {
                let abbreviated = format!("x = 5\nr = x {first} [5] {joiner} {operator} 6\nr");
                let written = format!("x = 5\nr = x {first} [5] {joiner} x {operator} 6\nr");
                side_by_side(&abbreviated, &written);
            }
        }
    }
    for (abbreviated, written) in [
        (
            "class Q\nq = Q(v=5)\n$Q.r = $Q.v in [5] and not in [6]\nq.v = 6\nq.r",
            "class Q\nq = Q(v=5)\n$Q.r = $Q.v in [5] and $Q.v not in [6]\nq.v = 6\nq.r",
        ),
        (
            "class Q\nq = Q(v=5)\n$Q.r = .v in [5] or in [6]\nq.v = 6\nq.r",
            "class Q\nq = Q(v=5)\n$Q.r = .v in [5] or .v in [6]\nq.v = 6\nq.r",
        ),
        (
            "class Q:\n    def r() => this.v in [5] or in [6]\nq = Q(v=6)\nq.r()",
            "class Q:\n    def r() => this.v in [5] or this.v in [6]\nq = Q(v=6)\nq.r()",
        ),
        (
            "class Q:\n    def r(self):\n        return self.v in [5] && !in [6]\nq = Q(v=5)\nq.r()",
            "class Q:\n    def r(self):\n        return self.v in [5] && self.v !in [6]\nq = Q(v=5)\nq.r()",
        ),
        (
            "x = 5\nr = typeof x in [\"number\"] and !in [\"string\"]\nr",
            "x = 5\nr = typeof x in [\"number\"] and typeof x !in [\"string\"]\nr",
        ),
        (
            "r = missing in [1] or in [2]",
            "r = missing in [1] or missing in [2]",
        ),
        (
            "o = {}\nr = o.a.b in [1] or in [2]\nr",
            "o = {}\nr = o.a.b in [1] or o.a.b in [2]\nr",
        ),
    ] {
        side_by_side(abbreviated, written);
    }
}

#[test]
fn abbreviations_test_every_collection_as_their_written_out_forms() {
    for (abbreviated, written) in [
        (
            "s = \"cat\"\nr = s in \"dog\" or in \"concat\"\nr",
            "s = \"cat\"\nr = s in \"dog\" or s in \"concat\"\nr",
        ),
        (
            "h = 13\nr = h in 9..<12 or in 13..<17\nr",
            "h = 13\nr = h in 9..<12 or h in 13..<17\nr",
        ),
        (
            "h = 12\nr = h in 9..=12 and not in 12..=14\nr",
            "h = 12\nr = h in 9..=12 and h not in 12..=14\nr",
        ),
        (
            "class P\np = P(v=1)\nq = P(v=2)\nr = p in P and in [q]\nr",
            "class P\np = P(v=1)\nq = P(v=2)\nr = p in P and p in [q]\nr",
        ),
        (
            "x = 1\nblank = null\nr = x in blank or in [1]\nr",
            "x = 1\nblank = null\nr = x in blank or x in [1]\nr",
        ),
        (
            "x = 1\nblank = null\nr = x in [1] and in blank\nr",
            "x = 1\nblank = null\nr = x in [1] and x in blank\nr",
        ),
        (
            "x = 1\no = {}\nr = x in o.items or in [1]\nr",
            "x = 1\no = {}\nr = x in o.items or x in [1]\nr",
        ),
        (
            "x = 1\nr = x in [1] and in 5\nr",
            "x = 1\nr = x in [1] and x in 5\nr",
        ),
        (
            "x = 1\nr = x in [2] or not in {a: 1}\nr",
            "x = 1\nr = x in [2] or x not in {a: 1}\nr",
        ),
        (
            "x = 1\nr = x in [2] || !in true\nr",
            "x = 1\nr = x in [2] || x !in true\nr",
        ),
    ] {
        side_by_side(abbreviated, written);
    }
}

#[test]
fn abbreviations_chain_and_continue_the_comparison_written_last() {
    for (abbreviated, written) in [
        ("x in a or in b or in c", "x in a or x in b or x in c"),
        (
            "x in a and not in b and !in c",
            "x in a and x not in b and x !in c",
        ),
        ("x in a or in b and in c", "x in a or (x in b and x in c)"),
        ("x in a and in b > 5", "x in a and (x in b) > 5"),
        ("x in a and in b == false", "x in a and (x in b) == false"),
        ("x in a or y in b or in c", "x in a or y in b or y in c"),
        (
            "x > 0 and in a and not in b",
            "x > 0 and x in a and x not in b",
        ),
        ("x in a or > 5 and < 9", "x in a or x > 5 and x < 9"),
        ("x >= 1 and <= 9 and in a", "x >= 1 and x <= 9 and x in a"),
        ("x in a || == 5", "x in a || x == 5"),
        ("x in a && !in b || in c", "x in a && x !in b || x in c"),
        ("f(y) in a or in b", "f(y) in a or f(y) in b"),
        ("x in f(y) or in b", "x in f(y) or x in b"),
        ("x in a[0] and in b.c", "x in a[0] and x in b.c"),
        ("x + 1 in a or in b", "x + 1 in a or x + 1 in b"),
        ("(x in a or in b)", "(x in a or x in b)"),
        ("not (x in a or in b)", "not (x in a or x in b)"),
        ("x in a or in b ?? false", "x in a or x in b ?? false"),
        ("x in a or in b ? 1 : 2", "x in a or x in b ? 1 : 2"),
        (
            "[x in a or in b, y in c and !in d]",
            "[x in a or x in b, y in c and y !in d]",
        ),
    ] {
        assert_eq!(
            tree(&format!("r = {abbreviated}")),
            tree(&format!("r = {written}")),
            "{abbreviated}"
        );
    }
    assert_eq!(
        tree("r = (x in a or not\n    in b)"),
        tree("r = (x in a or x not in b)")
    );
    let (text, _) = run("x = 5\nr = (x in [5] or not\n    in [6])\n(why r)[0].rule");
    assert_eq!(text, "\"r = (x in [5])||(x not in [6])\"");
    for joiner in JOINERS {
        for membership in MEMBERSHIPS {
            let mut chain = format!("r = x in a {joiner} {membership} b");
            let mut written = format!("r = x in a {joiner} x {membership} b");
            for _ in 0..40 {
                chain.push_str(&format!(" {joiner} {membership} c"));
                written.push_str(&format!(" {joiner} x {membership} c"));
            }
            assert_eq!(tree(&chain), tree(&written), "{joiner} {membership}");
        }
    }
}

#[test]
fn the_left_operand_is_evaluated_again_by_each_test_as_written_out() {
    for joiner in JOINERS {
        for value in [5, 6] {
            let program = |second: &str| {
                format!(
                    "calls = []\ndef f():\n    calls.push(1)\n    return {value}\nok = f() in [5] {joiner} {second} [6]\n[ok, calls.length]"
                )
            };
            let outcome = side_by_side(&program("not in"), &program("f() not in"));
            let first = value == 5;
            let conjunction = matches!(joiner, "and" | "&&");
            let calls: u8 = if first == conjunction { 2 } else { 1 };
            let outcome: serde_json::Value = serde_json::from_str(&outcome).unwrap();
            assert_eq!(
                outcome[1].as_f64(),
                Some(f64::from(calls)),
                "{joiner} {value}"
            );
        }
    }
}

const POSITIONS: [&str; 26] = [
    "y = COND",
    "y = (COND)",
    "y = [COND, 1]",
    "y = {k: COND}",
    "y = f(COND)",
    "y = f(1, COND)",
    "y = COND ? \"in\" : \"out\"",
    "y = \"in\" if COND else \"out\"",
    "if COND:\n    y = \"in\"\nelse:\n    y = \"out\"",
    "if x == -1:\n    y = 0\nelif COND:\n    y = \"in\"\nelse:\n    y = \"out\"",
    "if COND: y = \"in\"",
    "y = any v in [x, 3]: VCOND",
    "y = all v in [x, 3]: VCOND",
    "y = none v in [x, 3]: VCOND",
    "y = count v in [x, 3]: VCOND",
    "y = those v in [x, 3]: VCOND",
    "y = first v in [x, 3]: VCOND",
    "y = [v for v in [x, 3] if VCOND]",
    "y = [x, 3].filter(v => VCOND)",
    "y = [x, 3].map(lambda v: VCOND)",
    "def g(v) => VCOND\ny = g(x)",
    "def g(v):\n    return VCOND\ny = g(x)",
    "function g(v) { return VCOND }\ny = g(x)",
    "y = `<${(COND)}>`",
    "y = f\"<{(COND)}>\"",
    "y = \"<${(COND)}>\"",
];

#[test]
fn abbreviations_stand_wherever_their_written_out_forms_stand_and_stay_live() {
    for context in POSITIONS {
        for (abbreviated, written) in [
            ("x in [5, 3] or in [7]", "x in [5, 3] or x in [7]"),
            ("x in [5, 3] and !in [3]", "x in [5, 3] and x !in [3]"),
            ("x > 0 and not in [50]", "x > 0 and x not in [50]"),
        ] {
            let program = |condition: &str| {
                let local = condition.replace('x', "v");
                format!(
                    "y = null\nx = 5\ndef f(a, b = 0) => [a, b]\n{}\nbefore := y\nx = 50\n[before, y]",
                    context.replace("VCOND", &local).replace("COND", condition)
                )
            };
            side_by_side(&program(abbreviated), &program(written));
        }
    }
    for (abbreviated, written) in [
        (
            "i = 0\nwhile i in [0, 1, 2] or in [3]:\n    i = i + 1\ni",
            "i = 0\nwhile i in [0, 1, 2] or i in [3]:\n    i = i + 1\ni",
        ),
        (
            "x = 5\nassert: x in [5] and !in [6], true\nx",
            "x = 5\nassert: x in [5] and x !in [6], true\nx",
        ),
        (
            "ages = [8, 70]\nkids = [8]\nd = count a in ages: a in kids || >= 65\nd",
            "ages = [8, 70]\nkids = [8]\nd = count a in ages: a in kids || a >= 65\nd",
        ),
        (
            "xs = [3, 8, 1]\nys = [2, 9]\nall a in xs, b in ys: a in [3, 8, 1] and not in [b]",
            "xs = [3, 8, 1]\nys = [2, 9]\nall a in xs, b in ys: a in [3, 8, 1] and a not in [b]",
        ),
        (
            "xs = [3, 8, 1]\nxs.filter(> 2 && y in [2] and in [2, 3])",
            "xs = [3, 8, 1]\nxs.filter(> 2 && y in [2] and y in [2, 3])",
        ),
        (
            "xs = [3, 8, 1]\nfound = [v * 2 for v in xs if v in [3] or in [1]]\nfound",
            "xs = [3, 8, 1]\nfound = [v * 2 for v in xs if v in [3] or v in [1]]\nfound",
        ),
    ] {
        let abbreviated = format!("y = 2\n{abbreviated}");
        let written = format!("y = 2\n{written}");
        side_by_side(&abbreviated, &written);
    }
}

#[test]
fn abbreviated_tests_explain_affect_and_roll_back_as_written_out() {
    for (abbreviated, written) in [
        (
            "allowed = [\"a\"]\nextra = []\nk = \"b\"\nok = k in allowed or in extra\nbefore := ok\nextra.push(\"b\")\n[before, ok, (why ok).map(e => e.rule), (extra |> affects).map(e => e.node)]",
            "allowed = [\"a\"]\nextra = []\nk = \"b\"\nok = k in allowed or k in extra\nbefore := ok\nextra.push(\"b\")\n[before, ok, (why ok).map(e => e.rule), (extra |> affects).map(e => e.node)]",
        ),
        (
            "class Item\nbanned = [\"x\"]\nheld = []\nif $Item.code in banned or in held: throw \"BLOCKED\"\ni = Item(code=\"a\")\ntry: held.push(\"a\")\ncatch e: err = e\n[held, err, i.code]",
            "class Item\nbanned = [\"x\"]\nheld = []\nif $Item.code in banned or $Item.code in held: throw \"BLOCKED\"\ni = Item(code=\"a\")\ntry: held.push(\"a\")\ncatch e: err = e\n[held, err, i.code]",
        ),
        (
            "class Seat\ntaken = []\n$Seat.free = $Seat.id !in taken && !in [13]\na = Seat(id=1)\nb = Seat(id=13)\ntaken.push(1)\n[a.free, b.free, (why a.free)[0].rule]",
            "class Seat\ntaken = []\n$Seat.free = $Seat.id !in taken && $Seat.id !in [13]\na = Seat(id=1)\nb = Seat(id=13)\ntaken.push(1)\n[a.free, b.free, (why a.free)[0].rule]",
        ),
    ] {
        side_by_side(abbreviated, written);
    }
    let (text, _) = run("xs = [1]\nr = 1 in xs or in [2]\n(why r)[0].rule");
    assert_eq!(text, "\"r = (1 in xs)||(1 in [2])\"");
    let (text, _) = run("xs = [1]\nr = 2 in [2] and !in xs\n(why r)[0].rule");
    assert_eq!(text, "\"r = (2 in [2])&&(2 not in xs)\"");
}

#[test]
fn accepted_readings_keep_their_trees_in_a_program_that_reads_membership_abbreviations() {
    let abbreviation = "q = x in xs or in ys";
    for kept in [
        "x in xs or is 5",
        "x is 1 or is 5",
        "z = (x is 1 or x is 5)",
        "m = '{{x in xs or in ys}}'",
        "t = \"$x in xs or in ys\"",
        "b = `${x in xs or in ys}`",
        "w = xs.filter(> 2 && 5 > 1)",
        "c = 0 < x < 10",
        "d = x in xs or x in ys",
        "e = x in xs or throw \"E\"",
        "g = x ?? 0 in xs",
        "h = x > 0 and < 10",
        "a = any v in xs: v in ys",
    ] {
        let setup = "x = 5\nxs = [3, 8, 5]\nys = [6]\n";
        let alone = statements(&format!("{setup}{kept}"));
        let together = statements(&format!("{setup}{kept}\n{abbreviation}"));
        assert_eq!(
            format!("{:?}", &together[..alone.len()]),
            format!("{alone:?}"),
            "{kept}"
        );
        assert_eq!(
            format!("{:?}", &together[alone.len()..]),
            tree("q = x in xs or x in ys"),
            "{kept}"
        );
    }
    let setup = "x = 5\nxs = [5]\nys = [6]\nq = x in xs or in ys\n";
    for (kept, text) in [
        ("'{{x in xs or in ys}}'", "\"{{x in xs or in ys}}\""),
        ("\"$x in xs or in ys\"", "\"5 in xs or in ys\""),
        ("`${x in xs or in ys}`", "\"5\""),
    ] {
        assert_eq!(run(&format!("{setup}{kept}")).0, text, "{kept}");
    }
}

const NEST_SETUP: &str = "x = 5\nxs = [5]\nys = [6]\nzs = [true]\nws = [false]\n";

#[derive(Clone, Copy)]
enum Wrap {
    Member,
    Symbolic,
}

impl Wrap {
    fn around(self, inner: &str) -> String {
        match self {
            Wrap::Member => format!("({inner}) in zs or in ws"),
            Wrap::Symbolic => format!("({inner}) > 0 and < 1"),
        }
    }

    fn written(self, inner: &str) -> String {
        match self {
            Wrap::Member => format!("({inner}) in zs or ({inner}) in ws"),
            Wrap::Symbolic => format!("({inner}) > 0 and ({inner}) < 1"),
        }
    }
}

const NESTS: [(&str, &str, &[Wrap]); 4] = [
    ("x in xs or in ys", "x in xs or x in ys", &[Wrap::Member]),
    ("x in xs or in ys", "x in xs or x in ys", &[Wrap::Symbolic]),
    ("x > 0 and < 1", "x > 0 and x < 1", &[Wrap::Member]),
    (
        "x in xs or in ys",
        "x in xs or x in ys",
        &[Wrap::Symbolic, Wrap::Member],
    ),
];

fn nest(levels: usize, base: &str, wraps: &[Wrap], written: bool) -> String {
    let mut inner = base.to_string();
    for level in 1..levels {
        let wrap = wraps[(level - 1) % wraps.len()];
        inner = if written {
            wrap.written(&inner)
        } else {
            wrap.around(&inner)
        };
    }
    format!("{NEST_SETUP}r = {inner}\nr")
}

#[test]
fn shallow_nests_of_abbreviations_read_as_their_written_out_forms() {
    for (base, written_base, wraps) in NESTS {
        for levels in [2, 3] {
            side_by_side(
                &nest(levels, base, wraps, false),
                &nest(levels, written_base, wraps, true),
            );
        }
    }
}

#[test]
fn deep_nests_of_abbreviations_report_the_accepted_error() {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            for (base, _, wraps) in NESTS {
                let accepted = if base.contains('<') {
                    "Unexpected '<'"
                } else {
                    "Unexpected keyword 'in'"
                };
                let mut failing = false;
                for levels in 1..=24 {
                    let source = nest(levels, base, wraps, false);
                    match Runtime::check(&source) {
                        Ok(()) => assert!(
                            !failing,
                            "{levels} levels read after a shallower nest failed"
                        ),
                        Err(error) => {
                            assert_eq!(error.kind(), ErrorKind::Syntax, "{levels}");
                            assert_eq!(error.message(), accepted, "{levels}");
                            failing = true;
                        }
                    }
                    assert!(levels > 1 || !failing, "{base}");
                }
                assert!(failing, "{base}: the copies of 24 levels stay bounded");
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

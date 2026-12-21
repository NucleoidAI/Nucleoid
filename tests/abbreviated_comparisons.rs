mod common;

use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Keyword, Token, tokenize};
use nucleoid::lang::ast::{Stmt, parse, parse_expression};
use nucleoid::{Position, Runtime};

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid abbreviates comparisons that share a left operand",
    "Nucleoid keeps abbreviated comparisons live in class level rules",
    "Nucleoid continues the comparison written last before each logical operator",
];
const REFERENCE_TITLE: &str = "Nucleoid abbreviates combined comparisons";
const FEATURES_TITLE: &str = "Abbreviated comparisons let a vending machine accept genuine coins";
const EXAMPLES_TITLE: &str = "Abbreviated comparisons sort garden beds by soil moisture";
const REWRITTEN_TITLES: [&str; 2] = [
    "Nucleoid counts the list items that meet a condition and counts equal items apart",
    "Nucleoid lists the list items that meet a condition with a plural description and keeps equal items",
];

const JOINERS: [&str; 4] = ["and", "or", "&&", "||"];
const OPERATORS: [&str; 8] = ["<", "<=", ">", ">=", "==", "!=", "===", "!=="];

const SUBJECTS: [(&str, &[&str]); 8] = [
    (
        SPEC_TITLES[0],
        &["sensor.current", "sensor.current", "sensor.current"],
    ),
    (
        SPEC_TITLES[1],
        &["$Tank.ph", "$Tank.ph", "reef.ph", "reef.temp"],
    ),
    (SPEC_TITLES[2], &["lamp.level", "lamp.level", "lamp.level"]),
    (REFERENCE_TITLE, &["room.temp", "room.temp"]),
    (FEATURES_TITLE, &["coin.grams", "coin.grams", "coin.grams"]),
    (EXAMPLES_TITLE, &["bed.moisture", "bed.moisture"]),
    (REWRITTEN_TITLES[0], &["a"]),
    (REWRITTEN_TITLES[1], &["t"]),
];

const COUNTERPARTS: [(&str, &str); 6] = [
    (
        SPEC_TITLES[0],
        "class Sensor\ninlet = Sensor(current=3.5)\noutlet = Sensor(current=21.5)\nnominal = sensor => sensor.current >= 4 && sensor.current <= 20\nfailed = any sensor in Sensor: sensor.current < 3.6 || sensor.current > 21\nreadings = [sensor.current >= 3.8 and sensor.current <= 20.5 ? sensor.current : null for sensor in Sensor]\nassert: [nominal(inlet), nominal(outlet), failed, readings], [false, false, true, [null, null]]\ninlet.current = 12.5\n[nominal(inlet), failed, readings]",
    ),
    (
        SPEC_TITLES[1],
        "class Tank\nif $Tank.ph < 0 or $Tank.ph > 14: throw \"PH_RANGE\"\n$Tank.safe = .ph >= 7.8 and .ph <= 8.5\nreef = Tank(ph=9.2 temp=26.5)\nalarm = reef.ph < 7.5 || reef.ph > 9 || reef.temp < 24 || reef.temp > 28\nassert: [reef.safe, alarm], [false, true]\nreef.ph = 8.2\ntry: reef.ph = 14.5\ncatch error: assert: error, \"PH_RANGE\"\n[reef.ph, reef.safe, alarm]",
    ),
    (
        SPEC_TITLES[2],
        "class Lamp\ndesk = Lamp(level=100 watts=60)\nporch = Lamp(level=95.5 watts=40)\nvalid = all lamp in Lamp: lamp.level >= 20 and lamp.level <= 80 or lamp.level == 100\nsoft = lamp => lamp.watts <= 40 and lamp.level > 5 and lamp.level < 50\nassert: [valid, soft(desk), soft(porch)], [false, false, false]\nporch.level = 35.5\n[valid, soft(porch)]",
    ),
    (
        REFERENCE_TITLE,
        "class Room\nden = Room(temp=21.5)\nhall = Room(temp=18.5)\ncomfy = all room in Room: room.temp >= 18 and room.temp <= 24\nalert = any room in Room: room.temp < 12 || room.temp > 30\nassert: [comfy, alert], [true, false]\nden.temp = 31.5\n[comfy, alert]",
    ),
    (
        FEATURES_TITLE,
        "class Coin\ndime = Coin(grams=2.27)\nslug = Coin(grams=3.1)\ngenuine = coin => coin.grams >= 2.2 and coin.grams <= 2.35 or coin.grams >= 5.6 and coin.grams <= 5.75\naccepted = Coin.filter(genuine)\nassert: [genuine(dime), genuine(slug), accepted], [true, false, [dime]]\nslug.grams = 5.67\n[genuine(slug), accepted.length]",
    ),
    (
        EXAMPLES_TITLE,
        "class Bed\nroses = Bed(moisture=42.5)\nherbs = Bed(moisture=12)\nstatus = bed => bed.moisture < 20 or bed.moisture > 80 ? \"check\" : bed.moisture >= 35 and bed.moisture <= 60 ? \"ideal\" : \"ok\"\nassert: [status(roses), status(herbs)], [\"ideal\", \"check\"]\nherbs.moisture = 27.5\n[status(roses), status(herbs)]",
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

fn own(title: &str) -> bool {
    SUBJECTS.iter().any(|(owned, _)| *owned == title)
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

fn position(cases: &[common::Case], title: &str) -> usize {
    let found: Vec<usize> = cases
        .iter()
        .enumerate()
        .filter(|(_, case)| case.title == title)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(found.len(), 1, "{title} stands once in its document");
    found[0]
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

fn abbreviations(source: &str) -> Vec<Position> {
    tokenize(source)
        .unwrap()
        .windows(2)
        .filter(|pair| {
            let (joiner, operator) = (&pair[0], &pair[1]);
            let piped = joiner.token == Token::OrOr
                && operator.token == Token::Greater
                && operator.position.column == joiner.position.column + 2;
            joins(&joiner.token)
                && compares(&operator.token)
                && operator.position.line == joiner.position.line
                && !piped
        })
        .map(|pair| pair[1].position)
        .collect()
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

fn protected(source: &str) -> usize {
    common::assertions::protected_assertions(&statements(source)).len()
}

fn checked(case: &common::Case) -> (String, usize) {
    let count = protected(&case.source);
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

fn interpolated(source: &str) -> usize {
    tokenize(source)
        .unwrap()
        .iter()
        .filter(|spanned| match &spanned.token {
            Token::Template(text) | Token::StringTemplate(text) | Token::FString(text) => {
                JOINERS.iter().any(|joiner| {
                    OPERATORS
                        .iter()
                        .any(|operator| text.contains(&format!("{joiner} {operator}")))
                })
            }
            _ => false,
        })
        .count()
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
    let rendered = generate_all(&statements(abbreviated));
    assert_eq!(
        rendered,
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
fn the_appended_cases_run_every_assertion_and_stand_in_their_slots() {
    let [spec, reference, _, features, examples] = documents();
    let mut assertions = 0;
    for (cases, owned, before, after) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid rolls back failed nullish coalescing updates",
            "Nucleoid slices class instance lists with ranges",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid reads nil as null until a binding takes the name",
            "Nucleoid reads instance lists with ranges and list queries",
        ),
        (
            &features,
            &[FEATURES_TITLE][..],
            "A nil token keeps a Go-style sign-in check and its default live",
            "Instance lists slice like lists and answer live queries",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "A nil default keeps every user's contact live",
            "Live leaderboards read instance lists by range and position",
        ),
    ] {
        let first = position(cases, owned[0]);
        assert_eq!(
            position(cases, before) + 1,
            first,
            "{} follows {before}",
            owned[0]
        );
        assert_eq!(position(cases, after), first + owned.len(), "{after}");
        for (offset, title) in owned.iter().enumerate() {
            assert_eq!(position(cases, title), first + offset, "{title}");
            let case = &cases[first + offset];
            assert!(case.expected.is_some(), "{title} declares a return");
            assert!(
                !abbreviations(&case.source).is_empty(),
                "{title} abbreviates"
            );
            let (_, count) = checked(case);
            assert!(count > 0, "{title} asserts its behavior");
            assertions += count;
        }
    }
    assert_eq!(assertions, 7);
}

#[test]
fn only_the_appended_and_rewritten_cases_abbreviate_comparisons() {
    let mut cases = 0;
    let mut written = 0;
    for case in documents().iter().flatten() {
        cases += 1;
        let found = abbreviations(&case.source).len();
        assert_eq!(found > 0, own(&case.title), "{}", case.title);
        written += found;
    }
    assert_eq!(
        written,
        SUBJECTS
            .iter()
            .map(|(_, subjects)| subjects.len())
            .sum::<usize>()
    );
    assert_eq!(written, 19);
    assert_eq!(cases, 1757);
}

#[test]
fn every_case_builds_the_tree_and_results_of_its_written_out_form() {
    for (title, subjects) in SUBJECTS {
        let case = find(title);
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
        assert_eq!(checked(&case), checked(&spelling), "{title}");
        let saved: usize = subjects.iter().map(|subject| lexer_tokens(subject)).sum();
        assert_eq!(
            lexer_tokens(&spelling.source) - lexer_tokens(&case.source),
            saved,
            "{title}"
        );
    }
    let count = written_out(&find(REWRITTEN_TITLES[0]).source, &["a"]);
    assert!(count.contains("discounted = count a in ages: a < 12 || a >= senior\n"));
    let plural = written_out(&find(REWRITTEN_TITLES[1]).source, &["t"]);
    assert!(plural.contains("alerts = those t in temps: t < 20 || t > high\n"));
    for (abbreviated, written, saved) in [
        ("x > 0 and < 10", "x > 0 and x < 10", 1),
        (
            "$Object.x >= 0 and < 10",
            "$Object.x >= 0 and $Object.x < 10",
            3,
        ),
        ("t < 30 || > 90", "t < 30 || t > 90", 1),
        ("kind == 1 or == 2", "kind == 1 or kind == 2", 1),
    ] {
        assert_eq!(lexer_tokens(written) - lexer_tokens(abbreviated), saved);
        assert_eq!(
            parse_expression(abbreviated).unwrap(),
            parse_expression(written).unwrap()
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

#[test]
fn abbreviations_run_as_their_written_out_forms_over_operands_operators_and_joiners() {
    let mut programs = 0;
    for left in LEFT_OPERANDS {
        for joiner in JOINERS {
            for operator in OPERATORS {
                for first in [">= 5", "< 5"] {
                    let tail = "\n[r, (why r).map(e => e.rule)]";
                    let abbreviated =
                        format!("{SETUP}\nr = {left} {first} {joiner} {operator} 6{tail}");
                    let written =
                        format!("{SETUP}\nr = {left} {first} {joiner} {left} {operator} 6{tail}");
                    side_by_side(&abbreviated, &written);
                    programs += 1;
                }
            }
        }
    }
    assert_eq!(programs, LEFT_OPERANDS.len() * 64);
    for (abbreviated, written) in [
        (
            "class Q\nq = Q(v=5)\n$Q.r = $Q.v > 0 and < 10\nq.v = 50\nq.r",
            "class Q\nq = Q(v=5)\n$Q.r = $Q.v > 0 and $Q.v < 10\nq.v = 50\nq.r",
        ),
        (
            "class Q:\n    def r() => this.v > 0 and < 10\nq = Q(v=5)\nq.r()",
            "class Q:\n    def r() => this.v > 0 and this.v < 10\nq = Q(v=5)\nq.r()",
        ),
        (
            "class Q:\n    def r(self):\n        return self.v < 0 || > 10\nq = Q(v=50)\nq.r()",
            "class Q:\n    def r(self):\n        return self.v < 0 || self.v > 10\nq = Q(v=50)\nq.r()",
        ),
        (
            "s = \"m\"\nr = s >= \"a\" and <= \"z\"\nr",
            "s = \"m\"\nr = s >= \"a\" and s <= \"z\"\nr",
        ),
        (
            "r = missing > 0 and < 10",
            "r = missing > 0 and missing < 10",
        ),
        (
            "o = {}\nr = o.a.b > 0 or < 10",
            "o = {}\nr = o.a.b > 0 or o.a.b < 10",
        ),
    ] {
        side_by_side(abbreviated, written);
    }
}

#[test]
fn abbreviations_chain_and_continue_the_comparison_written_last() {
    for (abbreviated, written) in [
        ("x > 0 and < 10 and != 5", "x > 0 and x < 10 and x != 5"),
        ("x >= 0 and < 10 or == 99", "x >= 0 and x < 10 or x == 99"),
        ("x > 0 and y > 1 or < 5", "x > 0 and y > 1 or y < 5"),
        ("x < 0 or > 10 and < 20", "x < 0 or x > 10 and x < 20"),
        ("x < 0 or > 10 and < 20", "x < 0 or (x > 10 and x < 20)"),
        ("x > 0 and < 10 + 1", "x > 0 and x < 10 + 1"),
        ("x > 0 and < 10 > 5", "x > 0 and (x < 10) > 5"),
        ("x > 0 && < 10 || > 20", "x > 0 && x < 10 || x > 20"),
        ("x > f(y) and < 10", "x > f(y) and x < 10"),
        ("x > (y) and < 10", "x > (y) and x < 10"),
        ("x > ys[0] and < 10", "x > ys[0] and x < 10"),
        ("-x > -10 and < 0", "-x > -10 and -x < 0"),
        (
            "typeof v == \"number\" or == \"string\"",
            "typeof v == \"number\" or typeof v == \"string\"",
        ),
        ("x > 0 ||>= 5", "x > 0 || x >= 5"),
        (
            "a > 1 and < 5 and != 3 and != 4",
            "a > 1 and a < 5 and a != 3 and a != 4",
        ),
        ("(x > 0 and < 10)", "(x > 0 and x < 10)"),
        ("not (x > 0 and < 10)", "not (x > 0 and x < 10)"),
        ("x > 0 and < 10 ?? false", "x > 0 and x < 10 ?? false"),
        ("x > 0 and < 10 ? 1 : 2", "x > 0 and x < 10 ? 1 : 2"),
    ] {
        assert_eq!(
            parse_expression(abbreviated).unwrap(),
            parse_expression(written).unwrap(),
            "{abbreviated}"
        );
    }
    assert_eq!(
        parse_expression("x > 0 and < 10").unwrap().to_string(),
        "x>0&&x<10"
    );
    for joiner in JOINERS {
        let mut chain = format!("x > 0 {joiner} < 10");
        let mut written = format!("x > 0 {joiner} x < 10");
        for _ in 0..40 {
            chain.push_str(&format!(" {joiner} != 5"));
            written.push_str(&format!(" {joiner} x != 5"));
        }
        assert_eq!(
            parse_expression(&chain).unwrap(),
            parse_expression(&written).unwrap(),
            "{joiner}"
        );
    }
}

#[test]
fn the_left_operand_is_evaluated_again_by_each_comparison_as_written_out() {
    for joiner in JOINERS {
        for value in [-1, 5, 50] {
            let program = |second: &str| {
                format!(
                    "calls = []\ndef f():\n    calls.push(1)\n    return {value}\nok = f() > 0 {joiner} {second} 10\n[ok, calls.length]"
                )
            };
            let outcome = side_by_side(&program("<"), &program("f() <"));
            let first = value > 0;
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
    "y = `<${COND}>`",
    "y = f\"<{COND}>\"",
    "y = \"<${COND}>\"",
];

#[test]
fn abbreviations_stand_wherever_their_written_out_forms_stand_and_stay_live() {
    for context in POSITIONS {
        for (abbreviated, written) in [
            ("x > 0 and < 10", "x > 0 and x < 10"),
            ("x < 0 || > 10", "x < 0 || x > 10"),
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
            "i = 0\nwhile i >= 0 and < 5:\n    i = i + 1\ni",
            "i = 0\nwhile i >= 0 and i < 5:\n    i = i + 1\ni",
        ),
        (
            "x = 5\nassert: x > 0 and < 10, true\nx",
            "x = 5\nassert: x > 0 and x < 10, true\nx",
        ),
        (
            "class Tank\nif $Tank.ph < 0 or > 14: throw \"PH\"\nt = Tank(ph=7)\ntry: t.ph = 15\ncatch e: err = e\n[t.ph, err]",
            "class Tank\nif $Tank.ph < 0 or $Tank.ph > 14: throw \"PH\"\nt = Tank(ph=7)\ntry: t.ph = 15\ncatch e: err = e\n[t.ph, err]",
        ),
        (
            "class Tank\n$Tank.safe = .ph >= 7.8 and <= 8.5\nt = Tank(ph=8)\nbefore := t.safe\nt.ph = 9\n[before, t.safe]",
            "class Tank\n$Tank.safe = .ph >= 7.8 and .ph <= 8.5\nt = Tank(ph=8)\nbefore := t.safe\nt.ph = 9\n[before, t.safe]",
        ),
        (
            "ages = [8, 70]\nsenior = 65\nd = count a in ages: a < 12 || >= senior\nsenior = 75\nd",
            "ages = [8, 70]\nsenior = 65\nd = count a in ages: a < 12 || a >= senior\nsenior = 75\nd",
        ),
        (
            "xs = [3, 8, 1]\nys = [2, 9]\nall a in xs, b in ys: a < b or > 0",
            "xs = [3, 8, 1]\nys = [2, 9]\nall a in xs, b in ys: a < b or a > 0",
        ),
        (
            "xs = [3, 8, 1]\nxs.filter(> 4 && y > 1 and < 5)",
            "xs = [3, 8, 1]\nxs.filter(> 4 && y > 1 and y < 5)",
        ),
        (
            "xs = [3, 8, 1]\nxs.map(* 2 > 4 && < 9)",
            "xs = [3, 8, 1]\nxs.map(v -> v * 2 > 4 && v * 2 < 9)",
        ),
    ] {
        let abbreviated = format!("y = 2\n{abbreviated}");
        let written = format!("y = 2\n{written}");
        if abbreviated.contains("xs.map(* 2") {
            assert_eq!(run(&abbreviated), run(&written), "{abbreviated}");
            continue;
        }
        side_by_side(&abbreviated, &written);
    }
}

#[test]
fn accepted_readings_keep_their_trees_in_a_program_that_reads_abbreviations() {
    let abbreviation = "q = x > 0 and < 10";
    for kept in [
        "x is 1 or is 5",
        "z = (x is 1 or x is 5)",
        "m = '{{x > 0 and < 10}}'",
        "t = \"$x > 0 and < 10\"",
        "w = xs.filter(> 2 && 5 > 1)",
        "c = 0 < x < 10",
        "d = x > 0 and x < 10",
        "e = x > 0 or throw \"E\"",
        "g = x ?? 0 > 1",
    ] {
        let setup = "x = 5\nxs = [3, 8, 1]\n";
        let alone = statements(&format!("{setup}{kept}"));
        let together = statements(&format!("{setup}{kept}\n{abbreviation}"));
        assert_eq!(
            format!("{:?}", &together[..alone.len()]),
            format!("{alone:?}"),
            "{kept}"
        );
        assert_eq!(
            format!("{:?}", &together[alone.len()..]),
            tree("q = x > 0 and x < 10"),
            "{kept}"
        );
    }
    let (text, _) = run("x = 5\nq = x > 0 and < 10\n'{{x > 0 and < 10}}'");
    assert_eq!(text, "\"{{x > 0 and < 10}}\"");
    let (text, _) = run("x = 15\nq = x > 0 and < 10\n\"$x > 0 and < 10\"");
    assert_eq!(text, "\"15 > 0 and < 10\"");
}

#[test]
fn the_language_reference_and_the_specification_document_the_feature() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("\n### Abbreviated combined comparisons\n")
        .expect("the language reference documents abbreviated comparisons");
    let (section, _) = section.split_once("\n### ").unwrap();
    let (_, example) = section.split_once("```\n").unwrap();
    let (example, _) = example.split_once("```").unwrap();
    let case = find(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[false,true]"));
    assert!(section.contains("it returns `[false,true]`.\n"));
    assert!(section.contains("[NUC 241](nuc-0241.md)"));
    assert!(section.contains("(../nucleoid.spec.md#abbreviated-combined-comparisons)"));
    assert!(reference.contains("- Abbreviated comparisons: after `and`, `or`, `&&` or `||`"));
    assert!(reference.contains(
        "x > 0 and < 10                         x > 0 and x < 10: the left operand of the comparison written last (NUC 241)\n"
    ));
    let position = |text: &str, needle: &str| {
        text.find(needle)
            .unwrap_or_else(|| panic!("{needle:?} is in its document"))
    };
    assert!(
        position(&reference, "\n### Nullish coalescing\n")
            < position(&reference, "\n### Abbreviated combined comparisons\n")
    );
    assert!(
        position(&reference, "\n### Abbreviated combined comparisons\n")
            < position(&reference, "\n### Is and is not comparisons\n")
    );
    let spec = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (before, contract) = spec
        .split_once("\n## Abbreviated combined comparisons\n")
        .expect("the specification documents abbreviated comparisons");
    assert!(before.ends_with("specify the\n  executable behavior.\n"));
    let (contract, after) = contract.split_once("\n## ").unwrap();
    assert!(after.starts_with("Is and is not comparisons\n"));
    assert!(contract.contains("[NUC 241](docs/nuc-0241.md)"));
    assert!(contract.contains("`tests/abbreviated_comparisons.rs`"));
    assert!(!contract.contains("```"));
    for title in SPEC_TITLES.iter().chain(&REWRITTEN_TITLES) {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for document in [
        include_str!("../FEATURES.md").replace("\r\n", "\n"),
        include_str!("../docs/examples.md").replace("\r\n", "\n"),
    ] {
        let (_, section) = document
            .split_once("\n## Abbreviated combined comparisons\n")
            .unwrap();
        let (section, _) = section.split_once("\n## ").unwrap();
        assert!(section.contains("nuc-0241.md)"));
        assert!(section.contains("nucleoid.spec.md#abbreviated-combined-comparisons)"));
    }
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    for line in [
        "    ::= logicalAnd ((OR_OR | OR) (throwExpression | abbreviatedAnd | logicalAnd))*",
        "    ::= equality ((AND_AND | AND) (abbreviatedEquality | equality))*",
        "abbreviatedAnd\n    ::= abbreviatedEquality ((AND_AND | AND) (abbreviatedEquality | equality))*",
        "'{{x > 0 and < 10}}' (NUC 241)",
        " * x > 0 and < 10           -> x > 0 and x < 10, ",
    ] {
        assert!(grammar.contains(line), "{line}");
    }
}

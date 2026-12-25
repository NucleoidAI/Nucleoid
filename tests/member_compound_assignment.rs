mod common;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime};
use serde::Deserialize;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid keeps member compound assignments equivalent",
    "Nucleoid keeps member compound assignments reactive",
    "Nucleoid rolls back failed member compound assignments",
];
const REFERENCE_TITLE: &str = "Nucleoid preserves member compound assignment relationships";
const FEATURES_TITLE: &str = "Member compound assignment updates a value through its own members";
const EXAMPLES_TITLE: &str = "Member compound assignment cleans imported rows in a loop";
const REWRITTEN_TITLE: &str = "Nucleoid keeps a list sorted with a standing sort";

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";

const COUNTERPARTS: [(&str, &str); 6] = [
    (
        SPEC_TITLES[0],
        "name = \"  ada lovelace  \"\nsize = name.length\nbook = {title: \" dune \"}\nassert: [size, book.title], [16, \" dune \"]\nname = name.trim()\nbook.title = .title.trim().toUpperCase()\nassert: [name, size, book.title], [\"ada lovelace\", 12, \"DUNE\"]\nname = name.split(\" \")[1].toUpperCase()\nassert: [name, size], [\"LOVELACE\", 8]\nclass Tag:\n    def tidy() => this.text = .text.trim().toLowerCase()\ntag = Tag(text=\"  Rust \")\n[tag.text, tag.tidy(), tag.text]",
    ),
    (
        SPEC_TITLES[1],
        "cart = {items: [\"tea\"]}\nextra = [\"jam\"]\ncart.items = .items.concat(extra)\ncount = cart.items.length\nassert: [cart.items, count], [[\"tea\", \"jam\"], 2]\nextra = [\"bun\"]\nassert: [cart.items, count], [[\"tea\", \"jam\", \"bun\"], 3]\ncart.items = .items.slice(1)\nextra = [\"cake\"]\n[cart.items, count]",
    ),
    (
        SPEC_TITLES[2],
        "post = {title: \" draft \"}\nif post.title.length > 7: throw \"LONG\"\ntry: post.title = .title.replace(\"draft\", \"final draft\")\ncatch error: assert: error, \"LONG\"\nassert: post.title, \" draft \"\npost.title = .title.trim()\nclass Badge\nbadge1 = Badge(label=\" new \")\ntry: $Badge.label = .label.trim()\ncatch error: assert: error, TypeError(\"Circular Dependency\")\ntry: missing = missing.trim()\ncatch error: assert: error, ReferenceError(\"missing is not defined\")\n[post.title, badge1.label]",
    ),
    (
        REFERENCE_TITLE,
        "train = {at: {name: \"ford\" next: {name: \"mill\" next: {name: \"depot\"}}}}\nhere = train.at.name\nassert: here, \"ford\"\ntrain.at = .at.next\nassert: here, \"mill\"\ntrain.at = .at.next\nhere",
    ),
    (
        FEATURES_TITLE,
        "user = {name: \" ada \" email: \"  Ada@Example.COM \"}\ndomain = user.email.split(\"@\")[1]\nassert: [user.name, domain], [\" ada \", \"Example.COM \"]\nuser.name = .name.trim()\nuser.email = .email.trim().toLowerCase()\n[user.name, user.email, domain]",
    ),
    (
        EXAMPLES_TITLE,
        "class Product\nlamp = Product(sku=\" ab-12 \" name=\" Desk Lamp  \")\ndesk = Product(sku=\"cd-34 \" name=\"Desk \")\nassert: [lamp.sku, desk.name], [\" ab-12 \", \"Desk \"]\nfor Product\n    it.sku = .sku.trim().toUpperCase()\n    it.name = .name.trim()\n[lamp.sku, lamp.name, desk.sku, desk.name]",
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

fn appended(title: &str) -> bool {
    SPEC_TITLES.contains(&title)
        || [REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE].contains(&title)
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

fn member_assignments(source: &str) -> usize {
    tokenize(source)
        .unwrap()
        .iter()
        .filter(|spanned| spanned.token == Token::DotAssign)
        .count()
}

fn spelled_in_text(source: &str) -> usize {
    source
        .match_indices(".=")
        .filter(|(index, _)| !source[..*index].ends_with('.'))
        .count()
}

fn lexer_tokens(source: &str) -> usize {
    tokenize(source.trim())
        .unwrap()
        .iter()
        .filter(|spanned| spanned.token != Token::Eof)
        .count()
}

fn written_out(source: &str) -> (String, Vec<String>) {
    let mut targets = Vec::new();
    let mut lines = Vec::new();
    for line in source.split('\n') {
        match line.split_once(" .= ") {
            Some((before, chain)) => {
                assert!(!chain.contains(".="), "{line}");
                let start = before
                    .char_indices()
                    .rev()
                    .find(|(_, character)| {
                        !(character.is_alphanumeric() || "_$.".contains(*character))
                    })
                    .map_or(0, |(index, character)| index + character.len_utf8());
                let target = &before[start..];
                lines.push(format!("{before} = {target}.{chain}"));
                targets.push(target.to_string());
            }
            None => lines.push(line.to_string()),
        }
    }
    (lines.join("\n"), targets)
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

fn syntax_error(source: &str) -> (String, Position) {
    let error = Runtime::check(source).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax, "{source}");
    (error.message(), error.position().unwrap())
}

fn side_by_side(member: &str, written: &str) -> String {
    assert!(spelled_in_text(member) > 0, "{member}");
    assert_eq!(spelled_in_text(written), 0, "{written}");
    assert_eq!(tree(member), tree(written), "{member}");
    let rendered = generate_all(&statements(member));
    assert_eq!(rendered, generate_all(&statements(written)), "{member}");
    assert_eq!(spelled_in_text(&rendered), 0, "{rendered}");
    let member_run = run(member);
    assert_eq!(member_run, run(written), "{member}");
    member_run.0
}

#[test]
fn the_appended_cases_run_every_assertion_and_stand_in_their_slots() {
    let [spec, reference, _, features, examples] = documents();
    let mut assertions = 0;
    for (cases, own, before, after) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid rolls back failed exponentiation updates",
            "Nucleoid runs a suppose block in a hypothetical world",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid raises values to live powers with exponentiation",
            "Nucleoid keeps common multiples of gears live with Math.lcm",
        ),
        (
            &features,
            &[FEATURES_TITLE][..],
            "Exponentiation keeps compound growth live",
            "Math.lcm and Math.gcd keep a sum of fractions in lowest terms",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "Powers keep a kinetic energy model live",
            "Math.gcd keeps the largest square tile of every room live",
        ),
    ] {
        let first = position(cases, own[0]);
        assert_eq!(
            position(cases, before) + 1,
            first,
            "{} follows {before}",
            own[0]
        );
        assert_eq!(position(cases, after), first + own.len(), "{after}");
        for (offset, title) in own.iter().enumerate() {
            assert_eq!(position(cases, title), first + offset, "{title}");
            let case = &cases[first + offset];
            assert!(case.expected.is_some(), "{title} declares a return");
            assert!(member_assignments(&case.source) > 0, "{title} writes .=");
            let (_, count) = checked(case);
            assert!(count > 0, "{title} asserts its behavior");
            assertions += count;
        }
    }
    assert_eq!(assertions, 13);
}

#[test]
fn only_the_appended_cases_and_the_rewritten_sort_write_member_compound_assignments() {
    let mut cases = 0;
    let mut written = 0;
    for case in documents().iter().flatten() {
        cases += 1;
        let own = appended(&case.title) || case.title == REWRITTEN_TITLE;
        let spelled = spelled_in_text(&case.source);
        assert_eq!(spelled > 0, own, "{}", case.title);
        assert_eq!(member_assignments(&case.source), spelled, "{}", case.title);
        written += spelled;
    }
    assert_eq!(written, 17);
    assert_eq!(cases, 1820);
}

#[test]
fn every_case_builds_the_tree_and_results_of_its_written_out_form() {
    let mut rewrites = 0;
    let mut cases: Vec<common::Case> = documents()
        .into_iter()
        .flatten()
        .filter(|case| appended(&case.title))
        .collect();
    cases.push(find(REWRITTEN_TITLE));
    assert_eq!(cases.len(), 7);
    for case in &cases {
        let (source, targets) = written_out(&case.source);
        assert_eq!(
            targets.len(),
            member_assignments(&case.source),
            "{}",
            case.title
        );
        assert_eq!(member_assignments(&source), 0, "{}", case.title);
        rewrites += targets.len();
        let spelling = common::Case {
            title: case.title.clone(),
            source,
            expected: case.expected.clone(),
        };
        assert_eq!(tree(&case.source), tree(&spelling.source), "{}", case.title);
        assert_eq!(checked(case), checked(&spelling), "{}", case.title);
        let saved: usize = targets.iter().map(|target| lexer_tokens(target) + 1).sum();
        assert_eq!(
            lexer_tokens(&spelling.source) - lexer_tokens(&case.source),
            saved,
            "{}",
            case.title
        );
    }
    assert_eq!(rewrites, 17);
    let sort = find(REWRITTEN_TITLE);
    assert_eq!(sort.source.matches("values .= sort()").count(), 1);
    assert_eq!(written_out(&sort.source).1, ["values"]);
}

#[test]
fn every_case_gives_what_its_recorded_counterpart_gives() {
    for (title, counterpart) in COUNTERPARTS {
        let case = find(title);
        assert_eq!(spelled_in_text(counterpart), 0, "{title}");
        let accepted = common::Case {
            title: case.title.clone(),
            source: counterpart.to_string(),
            expected: case.expected.clone(),
        };
        let (value, count) = checked(&case);
        assert_eq!(checked(&accepted), (value, count), "{title}");
        assert!(
            lexer_tokens(&case.source) < lexer_tokens(counterpart),
            "{title}"
        );
    }
}

#[test]
fn the_language_reference_and_the_specification_document_the_feature() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Member compound assignment\n\n```\n")
        .expect("the language reference documents member compound assignment");
    let (example, rest) = section.split_once("```").unwrap();
    let case = find(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("\"depot\""));
    let (section, _) = rest.split_once("\n### ").unwrap();
    assert!(section.contains("[NUC 240](nuc-0240.md)"));
    assert!(reference.contains("- Member compound assignment: `.=`, one token,"));
    assert!(reference.contains(
        "name .= method(...).property           member compound assignment: name = name.method(...).property (NUC 240)\n"
    ));
    let spec = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = spec
        .split_once("\n## Member compound assignment\n")
        .expect("the specification documents member compound assignment");
    let (contract, _) = contract.split_once("\n## ").unwrap();
    assert!(contract.contains("[NUC 240](docs/nuc-0240.md)"));
    assert!(contract.contains("`tests/member_compound_assignment.rs`"));
    for title in SPEC_TITLES.iter().chain([&REWRITTEN_TITLE]) {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for document in [
        include_str!("../FEATURES.md").replace("\r\n", "\n"),
        include_str!("../docs/examples.md").replace("\r\n", "\n"),
    ] {
        let (_, section) = document
            .split_once("\n## Member compound assignment\n")
            .unwrap();
        let (section, _) = section.split_once("\n## ").unwrap();
        assert!(section.contains("nuc-0240.md)"));
        assert!(section.contains("nucleoid.spec.md#member-compound-assignment)"));
    }
}

const SETUP: &str = "s = \" ab-cd \"\nn = 2\no = {s: \" ef \", t: {s: \" gh \", next: {s: \"ij\"}}, next: {s: \"kl\", next: {s: \"mn\"}}, xs: [3, 1, 2]}\nxs = [3, 1, 2]";

const PAIRS: [(&str, &str); 26] = [
    ("s", "trim()"),
    ("s", "trim().toUpperCase()"),
    ("s", "length"),
    ("s", "split(\"-\")[1]"),
    ("s", "repeat(n)"),
    ("s", "slice(1).trim().length"),
    ("s", "trim"),
    ("s", "trim()[0]"),
    ("o.s", "trim()"),
    ("o.t.s", "padEnd(n * 5, \"!\")"),
    ("o.t", "next"),
    ("o.t", "next.s"),
    ("o", "t.{s, next}"),
    ("o", "next*"),
    ("o", "next+"),
    ("o", "s@0"),
    ("(s)", "trim()"),
    ("(o.s)", "trim()"),
    ("(o).s", "trim()"),
    ("(o.t).s", "toUpperCase()"),
    ("xs", "sort()"),
    ("xs", "concat([4])[3]"),
    ("xs", "map(x => x * n)"),
    ("xs", "filter(x -> x > 1).length"),
    ("o.xs", "sort().reverse()"),
    ("o.t.next", "s.padStart(n * 2, \"-\")"),
];

#[test]
fn member_compound_assignment_runs_as_its_written_out_form_over_targets_and_chains() {
    for (target, chain) in PAIRS {
        let root = target.replace(['(', ')'], "");
        let tail = format!("[s, o, xs, (why {root}).map(r => r.rule)]");
        let member = format!("{SETUP}\n{target} .= {chain}\n{tail}");
        let written = format!("{SETUP}\n{target} = {target}.{chain}\n{tail}");
        let outcome = side_by_side(&member, &written);
        assert!(!outcome.starts_with("Syntax"), "{member}: {outcome}");
        let assignment = generate_all(&statements(&format!("{target} .= {chain}")));
        assert_eq!(
            assignment,
            generate_all(&statements(&format!("{target} = {target}.{chain}")))
        );
    }
}

const CONTEXTS: [&str; 23] = [
    "UPDATE",
    "y = UPDATE",
    "y = z = UPDATE",
    "y = (UPDATE)",
    "y = [UPDATE, 1]",
    "y = {a: UPDATE, b: 1}",
    "y = n > 1 ? UPDATE : 0",
    "y = (UPDATE) if n > 1 else 0",
    "g = () => UPDATE\ny = g()",
    "def h() => UPDATE\ny = h()",
    "def k():\n    return UPDATE\ny = k()",
    "if n > 1: UPDATE",
    "if n > 1:\n    UPDATE",
    "try: UPDATE\ncatch e: y = e",
    "for i in [1, 2]: UPDATE",
    "for i in [1, 2]:\n    UPDATE",
    "while s.length < 9: UPDATE",
    "y = `<${UPDATE}>`",
    "y = [1].map(v => UPDATE)",
    "UPDATE; y = 1",
    "UPDATE y = 1",
    "UPDATE # a note",
    "UPDATE // a note",
];

#[test]
fn member_compound_assignment_stands_wherever_plus_assignment_stands() {
    for context in CONTEXTS {
        let program = |update: &str| {
            format!(
                "s = \" ab \"\nn = 2\ny = null\nf = v => v\n{}\n[s, y]",
                context.replace("UPDATE", update)
            )
        };
        let member = program("s .= repeat(2)");
        let written = program("s = s.repeat(2)");
        let plus = program("s += s");
        assert!(Runtime::check(&plus).is_ok(), "{plus}");
        let outcome = side_by_side(&member, &written);
        assert_eq!(outcome, run(&plus).0, "{member}");
    }
    for (member, written, plus) in [
        (
            "y = f(s .= repeat(2))",
            "y = f((s = s.repeat(2)))",
            "y = f(s += s)",
        ),
        (
            "y = f(1, s .= repeat(2))",
            "y = f(1, (s = s.repeat(2)))",
            "y = f(1, s += s)",
        ),
        (
            "assert(s .= repeat(2), s)\ny = s",
            "assert((s = s.repeat(2)), s)\ny = s",
            "assert(s += s, s)\ny = s",
        ),
        (
            "y = f(v=s .= repeat(2))",
            "y = f(v=(s = s.repeat(2)))",
            "y = f(v=s += s)",
        ),
    ] {
        let program =
            |update: &str| format!("s = \" ab \"\ny = null\nf = v => v\n{update}\n[s, y]");
        let outcome = side_by_side(&program(member), &program(written));
        assert_eq!(outcome, run(&program(plus)).0, "{member}");
        assert!(outcome.starts_with("[\" ab  ab \","), "{member}: {outcome}");
    }
    assert_eq!(
        tree("x = s .= trim()"),
        tree("x = (s = s.trim())"),
        "member compound assignment is right-associative"
    );
    assert_eq!(tree("x += s .= trim()"), tree("x += (s = s.trim())"));
}

#[test]
fn nothing_continues_the_chain() {
    let setup = "s = \" a \"\nxs = [1]\nc = true\n";
    for tail in [
        "+ \"x\"",
        "- 1",
        "* 2",
        "/ 2",
        "% 2",
        "** 2",
        "== 1",
        "!= 1",
        "=== 1",
        "!== 1",
        "< 1",
        "<= 1",
        "> 1",
        ">= 1",
        "&& c",
        "|| c",
        "and c",
        "or c",
        "?? c",
        "|> f",
        "? 1 : 2",
        "if c else 1",
        "= 1",
        ".= trim()",
        "+= \"x\"",
        "-= 1",
        "&&= c",
        "||= c",
        "in xs",
        "not in xs",
        "!in xs",
    ] {
        let source = format!("{setup}r = s .= trim() {tail}");
        let first = tokenize(tail).unwrap().remove(0).token;
        assert_eq!(
            syntax_error(&source),
            (
                format!("Unexpected {}", first.describe()),
                Position::new(4, 17)
            ),
            "{source}"
        );
    }
    for source in [
        format!("{setup}r = s .= trim() ..= 3"),
        format!("{setup}r = s .= trim() ..< 3"),
        format!("{setup}r = [s .= trim() is c]"),
    ] {
        assert!(Runtime::check(&source).is_err(), "{source}");
    }
    for (member, written) in [
        ("r = s .= trim() is c", "r = s = s.trim() is c"),
        ("r = (s .= trim()) is c", "r = (s = s.trim()) is c"),
        ("r = (s .= trim()) ..= 3", "r = (s = s.trim()) ..= 3"),
        (
            "r = (s .= trim()) + \"x\"\nr",
            "r = (s = s.trim()) + \"x\"\nr",
        ),
        ("s .= trim() !c", "s = s.trim() !c"),
        ("s .= trim() typeof 1", "s = s.trim() typeof 1"),
    ] {
        let member = format!("{setup}{member}");
        let written = format!("{setup}{written}");
        assert_eq!(tree(&member), tree(&written), "{member}");
        let (member_outcome, member_graph) = run(&member);
        let (written_outcome, written_graph) = run(&written);
        assert_eq!(member_graph, written_graph, "{member}");
        let column = |outcome: &str| outcome.split(" Some(").next().unwrap().to_string();
        assert_eq!(
            column(&member_outcome),
            column(&written_outcome),
            "{member}"
        );
    }
    assert_eq!(
        syntax_error("s = \"a\"\ns .="),
        (
            "Expected a property but found end of input".to_string(),
            Position::new(2, 5)
        )
    );
}

#[test]
fn methods_constructors_loops_and_rules_update_as_their_written_out_forms() {
    for program in [
        "class K:\n    def m() => this.s .= trim()\n    def n():\n        self.s .= toUpperCase()\n        return self.s\nk = K(s=\" ab \")\n[k.m(), k.n(), k.s]",
        "class P(v):\n    this.v = v\n    this.v .= trim()\np = P(\" q \")\np.v",
        "class City\na = City(name=\" x \")\nb = City(name=\"y \")\nfor City\n    it.name .= trim()\n[a.name, b.name]",
        "xs = [\" a\", \"b \"]\nys = []\nfor x in xs:\n    x .= trim()\n    ys.push(x)\nys",
        "s = \"abcdef\"\nwhile s.length > 2: s .= slice(1)\ns",
        "class Q\nq = Q(sku=\" a \")\nif $Q.sku: .sku .= trim()\nq.sku",
        "s = \" ab \"\nif s.length > 4: throw \"LONG\"\ntry: s .= repeat(2)\ncatch e: err = e\n[s, err]",
        "class B\nb = B(l=\" n \")\ntry: $B.l .= trim()\ncatch e: err = e\n[b.l, err]",
        "rows = [[0]]\nrows .= concat([1]; [2])\nrows",
        "items = [\"tea\"]\nextra = [\"jam\"]\nitems .= concat(extra)\ncount = items.length\nextra = [\"bun\"]\nitems .= slice(1)\nextra = [\"cake\"]\n[items, count, (why items).map(r => r.rule), (affects extra).map(r => r.node)]",
        "s = \" ab \"\nx = s .= trim()\ny = (s .= toUpperCase()) + \"!\"\n[x, y, s]",
        "book = {title: \"dune\", width: 6}\nbook.title .= padEnd(1 * .width, \"!\")\nbook.title",
    ] {
        let (written, targets) = written_out(program);
        assert!(!targets.is_empty(), "{program}");
        side_by_side(program, &written);
    }
    let mut runtime = Runtime::new();
    runtime
        .run("items = [\"tea\"]\nextra = [\"jam\"]\nitems .= concat(extra)")
        .unwrap();
    let mut written = Runtime::new();
    written
        .run("items = [\"tea\"]\nextra = [\"jam\"]\nitems = items.concat(extra)")
        .unwrap();
    let keys = |runtime: &Runtime| -> Vec<String> {
        runtime
            .graph
            .keys()
            .map(|key| key.as_str().to_string())
            .collect()
    };
    assert_eq!(keys(&runtime), keys(&written));
    assert!(keys(&runtime).contains(&"items".to_string()));
}

#[test]
fn the_chain_counts_toward_the_parts_of_its_written_out_chain() {
    for (links, chain) in [(1, 126), (1, 127), (60, 67), (60, 68), (126, 1), (127, 1)] {
        let target = format!("o{}", ".a".repeat(links));
        let tail = vec!["a"; chain].join(".");
        let member = Runtime::check(&format!("{target} .= {tail}"));
        let written = Runtime::check(&format!("{target} = {target}.{tail}"));
        assert_eq!(member.is_ok(), links + chain < 128, "{links} {chain}");
        assert_eq!(member.is_ok(), written.is_ok(), "{links} {chain}");
        if let (Err(member), Err(written)) = (member, written) {
            assert_eq!(member.message(), "Expression has too many parts");
            assert_eq!(member.message(), written.message());
        }
    }
    for (links, chain) in [(2, 125), (2, 126), (60, 67), (60, 68), (127, 1)] {
        let tail = vec!["a"; chain].join(".");
        let path = format!("o{}", ".a".repeat(links));
        let plain = Runtime::check(&format!("{path} .= {tail}"));
        for target in [
            format!("(o{}).a", ".a".repeat(links - 1)),
            format!("({path})"),
        ] {
            let member = Runtime::check(&format!("{target} .= {tail}"));
            let written = Runtime::check(&format!("{target} = {target}.{tail}"));
            assert_eq!(member.is_ok(), plain.is_ok(), "{target} {chain}");
            assert!(member.is_err() || written.is_ok(), "{target} {chain}");
            if let Err(member) = member {
                assert_eq!(member.message(), "Expression has too many parts");
            }
        }
    }
    let tail = vec!["a"; 126].join(".");
    let member = Runtime::check(&format!("(o.a).b .= {tail}")).unwrap_err();
    assert_eq!(member.message(), "Expression has too many parts");
    assert!(Runtime::check(&format!("(o.a).b = (o.a).b.{tail}")).is_ok());
}

#[test]
fn mustache_groups_and_ignored_template_tokens_keep_their_text() {
    let setup = "a = {b: 1}\nb = 2\nf = x => x\n";
    for (source, text) in [
        ("\"{{ a.=b }}\"", "\"{{ a.=b }}\""),
        ("\"{{ (a.=b) }}\"", "\"{{ (a.=b) }}\""),
        ("\"{{ f(a.=b) }}\"", "\"{{ f(a.=b) }}\""),
        ("\"{{ [a.=b] }}\"", "\"{{ [a.=b] }}\""),
        ("\"{{ f'{(a.=b)}' }}\"", "\"{{ f'{(a.=b)}' }}\""),
        ("\"{{ a.b }} {{ `${a, .= b}` }}\"", "\"1 [object obj:0]\""),
        ("\"{{ a.b }} {{ a.=b }}\"", "\"1 {{ a.=b }}\""),
        ("\"{{ a.b }}.={{ b }}\"", "\"1.=2\""),
    ] {
        assert_eq!(run(&format!("{setup}{source}")).0, text, "{source}");
    }
    side_by_side(
        "s = \" a \"\nt = f\"<{(s .= trim())}>\"\n[s, t]",
        "s = \" a \"\nt = f\"<{(s = s.trim())}>\"\n[s, t]",
    );
}

#[test]
fn dot_assign_is_one_token_and_dot_runs_keep_their_tokens() {
    let names = |source: &str| -> Vec<String> {
        tokenize(source)
            .unwrap()
            .into_iter()
            .map(|spanned| format!("{:?}", spanned.token))
            .collect()
    };
    let spanned = tokenize("name .= trim()").unwrap();
    assert_eq!(spanned[1].token, Token::DotAssign);
    assert_eq!(spanned[1].position, Position::new(1, 6));
    assert_eq!(Token::DotAssign.describe(), "'.='");
    let table: [(&str, &[&str]); 22] = [
        (
            "a.=b",
            &["Identifier(\"a\")", "DotAssign", "Identifier(\"b\")"],
        ),
        (
            "a . = b",
            &["Identifier(\"a\")", "Dot", "Assign", "Identifier(\"b\")"],
        ),
        (
            "a.==b",
            &[
                "Identifier(\"a\")",
                "DotAssign",
                "Assign",
                "Identifier(\"b\")",
            ],
        ),
        ("1.=2", &["Number(1.0)", "DotAssign", "Number(2.0)"]),
        (
            "0..=3",
            &["Number(0.0)", "Dot", "Dot", "Assign", "Number(3.0)"],
        ),
        (
            "0...=3",
            &["Number(0.0)", "Dot", "Dot", "Dot", "Assign", "Number(3.0)"],
        ),
        (
            "f(...xs)",
            &[
                "Identifier(\"f\")",
                "LeftParen",
                "Dot",
                "Dot",
                "Dot",
                "Identifier(\"xs\")",
                "RightParen",
            ],
        ),
        ("x = .5", &["Identifier(\"x\")", "Assign", "Number(0.5)"]),
        (
            "x = .w",
            &["Identifier(\"x\")", "Assign", "Dot", "Identifier(\"w\")"],
        ),
        (
            "f(.a.b)",
            &[
                "Identifier(\"f\")",
                "LeftParen",
                "Dot",
                "Identifier(\"a\")",
                "Dot",
                "Identifier(\"b\")",
                "RightParen",
            ],
        ),
        (
            "a.{b, c}",
            &[
                "Identifier(\"a\")",
                "Dot",
                "LeftBrace",
                "Identifier(\"b\")",
                "Comma",
                "Identifier(\"c\")",
                "RightBrace",
            ],
        ),
        (
            "x .= /=/",
            &["Identifier(\"x\")", "DotAssign", "Regex(\"=\")"],
        ),
        ("/a.=b/", &["Regex(\"a.=b\")"]),
        ("\"a.=b\"", &["Str(\"a.=b\")"]),
        ("'a.=b'", &["Str(\"a.=b\")"]),
        ("x # a.=b", &["Identifier(\"x\")"]),
        ("x // a.=b", &["Identifier(\"x\")"]),
        ("x /* a.=b */", &["Identifier(\"x\")"]),
        ("f\"{a}.=b\"", &["FString(\"{a}.=b\")"]),
        ("`a.=b`", &["Template(\"a.=b\")"]),
        ("`${a}.=b`", &["Template(\"${a}.=b\")"]),
        ("\"{{ a.=b }}\"", &["Str(\"{{ a.=b }}\")"]),
    ];
    for (source, expected) in table {
        let mut expected: Vec<String> = expected.iter().map(|name| (*name).to_string()).collect();
        expected.push("Eof".to_string());
        assert_eq!(names(source), expected, "{source}");
    }
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-member-compound-assignment-{label}-{}.nuc",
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

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn files_graphs_and_repl_sessions_run_member_compound_assignment() {
    let program = "class Item\nitem = Item(sku=\" ab \")\nfor Item\n    it.sku .= trim().toUpperCase()\nnames = [\" x \"]\nnames .= concat([\"y\"])\ncount = names.length\nnames .= slice(1)\n[item.sku, names, count]";
    let (written, targets) = written_out(program);
    assert_eq!(targets.len(), 3);
    let file = SourceFile::new("file");
    for options in [&[][..], &["--json"][..], &["--graph"][..]] {
        let member = file.run(program, options);
        let spelling = file.run(&written, options);
        assert!(member.status.success(), "{options:?} {member:?}");
        assert!(member.stderr.is_empty(), "{options:?} {member:?}");
        assert_eq!(member.stdout, spelling.stdout, "{options:?}");
    }
    assert_eq!(
        text(&file.run(program, &["--json"]).stdout),
        "[\"AB\",[\"y\"],1.0]\n"
    );
    let graph = file.run(program, &["--graph"]);
    assert!(!text(&graph.stdout).contains(".="), "{graph:?}");
    let failure = file.run("s = \"a\"\ns .= trim() + \"b\"", &["--json"]);
    assert!(!failure.status.success());
    assert!(failure.stdout.is_empty());
    assert_eq!(
        text(&failure.stderr),
        "SyntaxError: Unexpected '+' (line 2, column 13)\n"
    );
    let session = "s = \" ab \"\ns .= trim()\ns\no = {f: 1}\no .= function x {\ns .= toUpperCase()\ns\n.exit\n";
    let (written_session, session_targets) = written_out(session);
    assert_eq!(session_targets.len(), 3);
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let member = repl(&session.replace('\n', newline), options);
            let spelling = repl(&written_session.replace('\n', newline), options);
            assert!(member.status.success(), "{options:?} {member:?}");
            assert_eq!(member.stdout, spelling.stdout, "{options:?}");
            assert_eq!(member.stderr, spelling.stderr, "{options:?}");
            assert!(text(&member.stdout).starts_with(BANNER), "{options:?}");
        }
    }
}

#[derive(Deserialize)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

#[test]
fn the_synthesized_records_run_their_returns_as_their_written_out_forms() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.240.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-240-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(member_assignments(&record.code) > 0, "{}", record.id);
        let case = common::Case {
            title: record.id.clone(),
            source: record.code.clone(),
            expected: record.returns.clone(),
        };
        let (written, _) = written_out(&record.code);
        let spelling = common::Case {
            title: record.id.clone(),
            source: written,
            expected: record.returns.clone(),
        };
        assert_eq!(tree(&case.source), tree(&spelling.source), "{}", record.id);
        assert_eq!(checked(&case), checked(&spelling), "{}", record.id);
    }
}

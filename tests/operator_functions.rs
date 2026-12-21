mod common;

use std::process::{Command, Output, Stdio};

use nucleoid::Runtime;
use nucleoid::graph::NodeKey;
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::lexer::{Token, tokenize};
use nucleoid::lang::ast::{parse, parse_expression};
use serde::Deserialize;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid writes a binary operator in parentheses as a two-parameter function",
    "Nucleoid folds an instance with the operator function it stores",
    "Nucleoid rolls back operator functions assigned in a failed block",
];
const REFERENCE_TITLE: &str =
    "Nucleoid passes binary operators in parentheses as two-parameter functions";
const FEATURES_TITLE: &str = "Operator functions sort numbers and fold live lists";
const EXAMPLES_TITLE: &str = "Operator functions keep lap times in numeric order";
const REWRITTEN_TITLES: [&str; 3] = [
    "Nucleoid returns sorted copies from receivers without a list place",
    "Nucleoid rolls back failed in place sorts",
    "Nucleoid sorts lists in place",
];
const SORTING_TITLE: &str = "Nucleoid sorts lists in place";

const OPERATORS: [&str; 16] = [
    "+", "-", "*", "%", "**", "==", "!=", "===", "!==", "<", "<=", ">", ">=", "&&", "||", "??",
];

const VALUES: [&str; 13] = [
    "1",
    "0",
    "-2.5",
    "\"7\"",
    "\"a\"",
    "\"\"",
    "true",
    "false",
    "null",
    "undefined",
    "[1, 2]",
    "[]",
    "{k: 1}",
];

const SEALED: &str = r###"
[
  {
    "document": "spec",
    "title": "Nucleoid writes a binary operator in parentheses as a two-parameter function",
    "source": "def add a b -> a + b\nops = [add, lambda a, b: a - b]\ncosts = [12, 9, 100]\nassert(add(2, 3), 5)\nassert(add(\"tea\", \"pot\"), \"teapot\")\nassert((lambda a, b: a - b)(10, 4), 6)\nassert([ops[0](1, 2), ops[1](10, 4)], [3, 6])\nassert([add(4), add(1, 2, 3)], [4, 3])\nassert(costs.sort(lambda a, b: a - b), [9, 12, 100])\nassert(costs.reduce(lambda a, b: a - b), -103)\nassert([(lambda a, b: a - b)(1, 2), (- 1)], [-1, -1])",
    "expected": null
  },
  {
    "document": "spec",
    "title": "Nucleoid folds an instance with the operator function it stores",
    "source": "class Ledger\n$Ledger.balance = .amounts.reduce($Ledger.settle)\ncash = Ledger(amounts=[40, 5, 12] settle=lambda a, b: a - b)\nassert(cash.balance, 23)\ncash.amounts.push(3)\ncash.settle = lambda a, b: a + b\nassert([cash.balance, cash.settle(10, 4)], [60, 14])",
    "expected": null
  },
  {
    "document": "spec",
    "title": "Nucleoid rolls back operator functions assigned in a failed block",
    "source": "rules = {settle: lambda a, b: a - b}\nstock = [40, 5]\nleft = stock.reduce(rules.settle)\ntry:\n    stock.push(12)\n    rules.settle = lambda a, b: a + b\n    assert([stock.sort(lambda a, b: a - b), left], [[5, 12, 40], 57])\n    throw \"UNDO\"\ncatch error:\n    assert(error, \"UNDO\")\nassert([stock, left, rules.settle(40, 5)], [[40, 5], 35, 35])",
    "expected": null
  },
  {
    "document": "reference",
    "title": "Nucleoid passes binary operators in parentheses as two-parameter functions",
    "source": "def add a b -> a + b\nbudget = [500, -120, -80]\nleft = budget.sum()\nprices = [12, 9, 100]\nassert(prices.sort(lambda a, b: a - b), [9, 12, 100])\nassert([add(2, 3), (lambda a, b: a - b)(10, 4), left], [5, 6, 300])\nbudget.push(-50)\nleft",
    "expected": "250"
  },
  {
    "document": "features",
    "title": "Operator functions sort numbers and fold live lists",
    "source": "scores = [12, 9, 100]\nassert(scores.sort(), [100, 12, 9])\nassert(scores.sort(lambda a, b: a - b), [9, 12, 100])\nstock = [40, 5, 12]\nleft = 2 * stock[0] - stock.sum()\nstock.push(3)\nassert([stock, left], [[40, 5, 12, 3], 20])",
    "expected": null
  },
  {
    "document": "examples",
    "title": "Operator functions keep lap times in numeric order",
    "source": "laps = [12.5, 9.8, 10.2]\nbest = laps[0]\nassert(laps.sort(lambda a, b: a - b), [9.8, 10.2, 12.5])\nlaps.push(9.5)\nassert(laps.sort(lambda a, b: a - b), [9.5, 9.8, 10.2, 12.5])\nbest",
    "expected": "9.5"
  }
]"###;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SealedCase {
    document: String,
    title: String,
    source: String,
    expected: Option<String>,
}

fn documents() -> [(&'static str, Vec<common::Case>); 5] {
    [
        ("spec", common::cases(include_str!("../nucleoid.spec.md"))),
        ("reference", common::cases(include_str!("reference.md"))),
        (
            "readme",
            common::snippets(include_str!("../README.md"), "README.md"),
        ),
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

fn own(title: &str) -> bool {
    SPEC_TITLES.contains(&title)
        || [REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE].contains(&title)
        || REWRITTEN_TITLES.contains(&title)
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

fn applies(token: &Token) -> bool {
    matches!(
        token,
        Token::Plus
            | Token::Minus
            | Token::Star
            | Token::Percent
            | Token::StarStar
            | Token::Equal
            | Token::NotEqual
            | Token::StrictEqual
            | Token::StrictNotEqual
            | Token::Less
            | Token::LessEqual
            | Token::Greater
            | Token::GreaterEqual
            | Token::AndAnd
            | Token::OrOr
            | Token::QuestionQuestion
    )
}

fn tokens(source: &str) -> Vec<Token> {
    tokenize(source)
        .unwrap()
        .into_iter()
        .map(|spanned| spanned.token)
        .collect()
}

fn lexer_tokens(source: &str) -> usize {
    tokens(source.trim())
        .into_iter()
        .filter(|token| *token != Token::Eof)
        .count()
}

fn operator_functions(source: &str) -> usize {
    tokens(source)
        .windows(3)
        .filter(|window| {
            matches!(window, [Token::LeftParen, operator, Token::RightParen] if applies(operator))
        })
        .count()
}

fn lambda(operator: &str) -> String {
    format!("((a, b) -> a {operator} b)")
}

fn written(program: &str) -> String {
    OPERATORS
        .iter()
        .fold(program.to_string(), |text, operator| {
            text.replace(&format!("{{{operator}}}"), &format!("({operator})"))
        })
}

fn spelled(program: &str) -> String {
    OPERATORS
        .iter()
        .fold(program.to_string(), |text, operator| {
            text.replace(&format!("{{{operator}}}"), &lambda(operator))
        })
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

fn outcome(runtime: &mut Runtime, source: &str) -> String {
    let shown = match runtime.run(source) {
        Ok(value) => runtime.serialize_json(&value).unwrap(),
        Err(error) => format!(
            "{}: {} at {:?}",
            error.kind(),
            error.message(),
            error.position()
        ),
    };
    renumbered(&shown)
}

fn fresh(source: &str) -> String {
    outcome(&mut Runtime::new(), source)
}

fn tree(source: &str) -> String {
    format!("{:?}", parse(source).unwrap())
}

fn named(tree: &str) -> String {
    tree.replace("Identifier(\"\")", "Identifier(\"a\")")
        .replace("Identifier(\" \")", "Identifier(\"b\")")
        .replace("name: \"\"", "name: \"a\"")
        .replace("name: \" \"", "name: \"b\"")
}

fn dependencies(runtime: &Runtime, name: &str) -> Option<Vec<String>> {
    runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .map(|node| {
            node.dependencies
                .iter()
                .map(|key| renumbered(key.as_str()))
                .collect()
        })
}

fn graph_keys(runtime: &Runtime) -> Vec<String> {
    let mut keys: Vec<String> = runtime
        .graph
        .keys()
        .map(|key| renumbered(key.as_str()))
        .collect();
    keys.sort();
    keys
}

fn behaves_as_spelled(steps: &[&str], names: &[&str]) {
    let mut operated = Runtime::new();
    let mut accepted = Runtime::new();
    for step in steps {
        let source = written(step);
        let shown = outcome(&mut operated, &source);
        assert!(parse(&source).is_ok(), "{source}");
        assert_eq!(shown, outcome(&mut accepted, &spelled(step)), "{source}");
        for name in names {
            assert_eq!(
                dependencies(&operated, name),
                dependencies(&accepted, name),
                "{source}: {name}"
            );
        }
    }
    assert_eq!(graph_keys(&operated), graph_keys(&accepted), "{steps:?}");
    assert_eq!(operated.assertions_run(), accepted.assertions_run());
    assert!(operated.take_assertions().is_empty(), "{steps:?}");
    assert!(accepted.take_assertions().is_empty(), "{steps:?}");
}

fn run_binary(arguments: &[&str], input: &str) -> Output {
    use std::io::Write as _;

    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .args(arguments)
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
    child.wait_with_output().unwrap()
}

fn same_output(written: &Output, spelled: &Output, label: &str) {
    assert_eq!(written.status.code(), spelled.status.code(), "{label}");
    assert_eq!(
        String::from_utf8_lossy(&written.stdout),
        String::from_utf8_lossy(&spelled.stdout),
        "{label}"
    );
    assert_eq!(
        String::from_utf8_lossy(&written.stderr),
        String::from_utf8_lossy(&spelled.stderr),
        "{label}"
    );
}

#[test]
fn only_the_appended_and_rewritten_cases_hold_operator_functions() {
    let mut holding: Vec<String> = Vec::new();
    for (_, document) in documents() {
        for case in document {
            if operator_functions(&case.source) > 0 {
                holding.push(case.title);
            }
        }
    }
    holding.sort();
    let mut owned: Vec<String> = SPEC_TITLES
        .iter()
        .chain(&[REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE])
        .chain(&REWRITTEN_TITLES)
        .map(|title| (*title).to_string())
        .collect();
    owned.sort();
    assert_eq!(holding, owned);
    assert!(owned.iter().all(|title| own(title)));
}

#[test]
fn the_appended_cases_stand_after_the_lambda_cases() {
    let [(_, spec), (_, reference), _, (_, features), (_, examples)] = documents();
    let first = position(&spec, SPEC_TITLES[0]);
    assert_eq!(
        spec[first - 1].title,
        "Nucleoid rolls back failed lambda and thin arrow updates"
    );
    for (offset, title) in SPEC_TITLES.iter().enumerate() {
        assert_eq!(spec[first + offset].title, *title);
    }
    assert_eq!(
        spec[first + SPEC_TITLES.len()].title,
        "Nucleoid sorts a list in place like JavaScript"
    );
    for (cases, title, before, after) in [
        (
            &reference,
            REFERENCE_TITLE,
            "Nucleoid accepts thin arrows and lambdas as arrow spellings",
            SORTING_TITLE,
        ),
        (
            &features,
            FEATURES_TITLE,
            "Thin arrows and lambdas spell the same callbacks",
            "Conditional expressions pick live values in either spelling",
        ),
        (
            &examples,
            EXAMPLES_TITLE,
            "Thin arrows and lambdas chain live callbacks",
            "Conditional expressions grade live class records",
        ),
    ] {
        let placed = position(cases, title);
        assert_eq!(cases[placed - 1].title, before);
        assert_eq!(cases[placed + 1].title, after);
    }
}

#[test]
fn the_language_reference_shows_the_reference_programs_verbatim() {
    let reference = common::cases(include_str!("reference.md"));
    let shown = include_str!("../docs/README.md").replace("\r\n", "\n");
    for title in [REFERENCE_TITLE, SORTING_TITLE] {
        let case = &reference[position(&reference, title)];
        let program: Vec<&str> = case.source.lines().skip(2).collect();
        let block = format!("```\n{}\n```", program.join("\n"));
        assert_eq!(shown.matches(&block).count(), 1, "{title}");
    }
}

#[test]
fn every_case_gives_what_its_accepted_counterpart_gives_in_fewer_tokens() {
    let sealed: Vec<SealedCase> = serde_json::from_str(SEALED).unwrap();
    assert_eq!(sealed.len(), SPEC_TITLES.len() + 3);
    let documents = documents();
    for counterpart in &sealed {
        let (_, cases) = documents
            .iter()
            .find(|(name, _)| *name == counterpart.document)
            .unwrap();
        let case = &cases[position(cases, &counterpart.title)];
        assert_eq!(case.expected, counterpart.expected, "{}", case.title);
        assert_eq!(operator_functions(&counterpart.source), 0);
        assert!(
            lexer_tokens(&case.source) < lexer_tokens(&counterpart.source),
            "{}",
            case.title
        );
        let assertions = common::assertions::protected_assertions(&parse(&case.source).unwrap());
        assert!(!assertions.is_empty(), "{}", case.title);
        assert_eq!(
            common::assertions::protected_assertions(&parse(&counterpart.source).unwrap()),
            assertions,
            "{}",
            case.title
        );
        let control = common::Case {
            title: counterpart.title.clone(),
            source: counterpart.source.clone(),
            expected: counterpart.expected.clone(),
        };
        let mut operated = Runtime::new();
        let mut accepted = Runtime::new();
        let value = common::check_with_count(&mut operated, case, assertions.len())
            .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
        let other = common::check_with_count(&mut accepted, &control, assertions.len())
            .unwrap_or_else(|reason| panic!("{}: {reason}", control.title));
        assert_eq!(operated.assertions_run(), accepted.assertions_run());
        assert_eq!(
            renumbered(&operated.serialize_json(&value).unwrap()),
            renumbered(&accepted.serialize_json(&other).unwrap()),
            "{}",
            case.title
        );
    }
}

#[test]
fn every_rewritten_case_gives_what_its_lambda_comparator_gives() {
    let documents = documents();
    for title in REWRITTEN_TITLES {
        let (_, cases) = documents
            .iter()
            .find(|(_, cases)| cases.iter().any(|case| case.title == title))
            .unwrap();
        let case = &cases[position(cases, title)];
        assert_eq!(operator_functions(&case.source), 1, "{title}");
        assert_eq!(case.source.matches(".sort((-))").count(), 1, "{title}");
        let accepted = common::Case {
            title: case.title.clone(),
            source: case.source.replace(".sort((-))", ".sort((a, b) => a - b)"),
            expected: case.expected.clone(),
        };
        let assertions = common::assertions::protected_assertions(&parse(&case.source).unwrap());
        assert_eq!(
            common::assertions::protected_assertions(&parse(&accepted.source).unwrap()),
            assertions,
            "{title}"
        );
        let mut operated = Runtime::new();
        let mut spelled_out = Runtime::new();
        let value = common::check_with_count(&mut operated, case, assertions.len())
            .unwrap_or_else(|reason| panic!("{title}: {reason}"));
        let other = common::check_with_count(&mut spelled_out, &accepted, assertions.len())
            .unwrap_or_else(|reason| panic!("{title}: {reason}"));
        assert_eq!(operated.assertions_run(), spelled_out.assertions_run());
        assert_eq!(
            renumbered(&operated.serialize_json(&value).unwrap()),
            renumbered(&spelled_out.serialize_json(&other).unwrap()),
            "{title}"
        );
        assert!(lexer_tokens(&case.source) < lexer_tokens(&accepted.source));
    }
}

#[test]
fn every_operator_function_is_the_tree_of_its_lambda_in_every_spacing() {
    for operator in OPERATORS {
        let expected = [
            Token::LeftParen,
            tokens(operator)[0].clone(),
            Token::RightParen,
            Token::Eof,
        ];
        let canonical = tree(&format!("f = ({operator})"));
        for spelling in [
            format!("({operator})"),
            format!("( {operator} )"),
            format!("(\n    {operator}\n)"),
            format!("(/* note */ {operator} # aside\n)"),
            format!("(\n// note\n{operator})"),
        ] {
            assert_eq!(tokens(&spelling), expected, "{spelling}");
            assert_eq!(tree(&format!("f = {spelling}")), canonical, "{spelling}");
        }
        assert_eq!(
            named(&canonical),
            tree(&format!("f = (a, b) -> a {operator} b")),
            "{operator}"
        );
        assert_eq!(tree(&format!("f = (({operator}))")), canonical);
        assert_eq!(
            generate_all(&parse(&format!("f = ({operator})")).unwrap()),
            generate_all(&parse(&format!("f = {}", lambda(operator))).unwrap())
        );
        assert_eq!(
            named(&format!(
                "{:?}",
                parse_expression(&format!("({operator})")).unwrap()
            )),
            format!(
                "{:?}",
                parse_expression(&format!("(a, b) -> a {operator} b")).unwrap()
            )
        );
    }
}

#[test]
fn every_operator_function_gives_its_lambdas_results_for_every_pair_of_values() {
    for operator in OPERATORS {
        for left in VALUES {
            for right in VALUES {
                let program = |function: &str| {
                    format!(
                        "f = {function}\n[f({left}, {right}), f({left}), f({left}, {right}, {left}), {function}({left}, {right})]"
                    )
                };
                assert_eq!(
                    fresh(&program(&format!("({operator})"))),
                    fresh(&program(&lambda(operator))),
                    "{left} {operator} {right}"
                );
            }
        }
        let failing = |function: &str| format!("f = {function}\nf(1, missing)");
        assert_eq!(
            fresh(&failing(&format!("({operator})"))),
            fresh(&failing(&lambda(operator)))
        );
        let called = |function: &str| format!("f = {function}\nf(1, 2)(3)");
        assert_eq!(
            fresh(&called(&format!("({operator})"))),
            fresh(&called(&lambda(operator)))
        );
    }
}

#[test]
fn explanations_graph_keys_and_dependencies_are_those_of_the_lambda() {
    for operator in OPERATORS {
        let program = format!(
            "xs = [3, 1, 2]\nseed = 1\npick = {{{operator}}}\ntotal = xs.reduce(pick, seed)\nfolded = xs.reduce({{{operator}}}, seed)\nif xs.some(x -> {{{operator}}}(x, seed)):\n    flagged = true"
        );
        assert_eq!(
            generate_all(&parse(&written(&program)).unwrap()),
            generate_all(&parse(&spelled(&program)).unwrap())
        );
        behaves_as_spelled(
            &[
                &program,
                "(why total).map(step -> step.rule)",
                "(why folded).map(step -> step.rule)",
                "(affects xs).map(step -> step.node)",
                "(affects seed).map(step -> step.rule)",
                "[pick, typeof pick, `${pick}`, \"$pick\"]",
                "xs.push(4)",
                "[total, folded]",
                "seed = 0",
                "[total, folded, flagged]",
            ],
            &["total", "folded", "pick", "flagged"],
        );
    }
}

#[test]
fn operator_functions_stand_wherever_an_operand_does() {
    let programs: [&[&str]; 9] = [
        &[
            "xs = [3, 1, 2]",
            "[xs.reduce({+}, 0), xs.slice().sort({-}), xs.map({*}), xs.reduce({**})]",
            "def apply(f, a, b) => f(a, b)",
            "[apply({-}, 9, 4), apply({%}, 9, 4), apply({===}, 9, 4)]",
            "class Op\nplus = Op(apply={+})\nplus.apply(2, 3)",
            "[xs.some(x -> {>}(x, 2)), xs.filter(x -> {!=}(x, 1)), xs.find(x -> {<=}(x, 1))]",
        ],
        &[
            "f = {+}",
            "f(1, 2)",
            "add, sub = [{+}, {-}]",
            "[add(5, 3), sub(5, 3)]",
            "ops = [{&&}, {||}, {??}]",
            "[ops[0](1, 0), ops[1](0, 2), ops[2](null, 3)]",
            "table = {plus: {+}, minus: {-}}",
            "[table.plus(1, 1), table[\"minus\"](1, 1)]",
        ],
        &[
            "{+}(1, 2)",
            "[{+}][0](2, 2)",
            "{+}(\"a\", \"bc\").length",
            "{-}(10, 4) + {*}(2, 3)",
            "({+})(1, 1)",
            "assert: {+}(1, 2), 3",
        ],
        &[
            "flag = true",
            "pick = flag ? {+} : {-}",
            "other = {*} if flag else {%}",
            "[pick(5, 3), other(5, 3)]",
            "flag = false",
            "[pick(5, 3), other(5, 3)]",
        ],
        &[
            "make = () -> {+}",
            "make()(2, 3)",
            "def chooser(k):\n    if k == 1:\n        return {+}\n    return {-}",
            "[chooser(1)(5, 3), chooser(2)(5, 3)]",
            "short = lambda: {**}",
            "short()(2, 5)",
            "function wrap() { return {>=} }",
            "[wrap()(1, 2), wrap()(2, 2)]",
            "shift = x -> {-}(x, 1)",
            "[shift(9), [4, 6].map(x -> {*}(x, x))]",
        ],
        &[
            "class Box",
            "$Box.total = $Box.items.reduce({+}, 0)",
            "$Box.order = $Box.items.slice().sort({-})",
            "b = Box(items=[3, 1, 2])",
            "[b.total, b.order]",
            "b.items.push(4)",
            "[b.total, b.order]",
            "if $Box.total > {*}(2, 4): $Box.big = true",
            "b.big",
        ],
        &[
            "xs = [1, 2]",
            "live = xs.reduce({+}, 0)",
            "held = xs.value.reduce({+}, 0)",
            "xs.push(3)",
            "[live, held]",
        ],
        &[
            "n = 2",
            "`sum ${[n, 3].reduce({+})}`",
            "f\"diff {{-}(n, 1)}\"",
            "\"product ${{*}(n, 4)}\"",
            "n = 5",
            "`${{+}(n, 1)} and ${[n].map(x -> {%}(x, 2))}`",
        ],
        &[
            "rules = {settle: {-}}",
            "stock = [40, 5]",
            "left = stock.reduce(rules.settle)",
            "try:\n    stock.push(12)\n    rules.settle = {*}\n    throw \"UNDO\"\ncatch error:\n    note = error",
            "[stock, left, note, rules.settle(40, 5)]",
            "rules.settle = {+}",
            "left",
        ],
    ];
    for steps in programs {
        behaves_as_spelled(steps, &["f", "pick", "other", "live", "held", "left"]);
    }
}

#[test]
fn operator_functions_mix_with_the_readings_of_every_other_run() {
    for program in [
        "xs = [1, 2, 3]\ntotals = xs.reduce({+}, 0; {*}, 1)\nxs.push(4)\ntotals",
        "xs = [1, 2]\nfolds = xs.reduce({+}, 0; {-}, 10)\nxs.push(5)\n[folds, `${xs.reduce({+}, 0; {*}, 1)}`]",
        "x = 5\nok = x > 0 and < 10\n[ok, {+}(x, 1), x >= 1 and <= {-}(9, 2)]",
        "xs = [3, 8]\n[xs.filter(> 4), xs.reduce({+}), xs.map(* 2), xs.slice().sort({-})]",
        "pair = 1, 2\n{+}(pair[0], pair[1])",
        "scores = [3, 9, 4]\ntop = first s in scores: s > 3\n{+}(top, 1)",
        "class Item\nItem(qty=1)\nItem(qty=5)\nbig = count i in Item: i.qty > 2\n{-}(big, 10)",
        "x = 2\n[`${{+}(1, x)} ${x > 0 and < 5}`, f\"{[x].reduce({-}, 10)}\"]",
    ] {
        behaves_as_spelled(&[program], &["totals", "folds", "ok", "top", "big"]);
    }
}

#[test]
fn signs_mustache_text_and_ignored_tails_keep_their_accepted_readings() {
    for (kept, accepted) in [
        ("[(+ 1), (- 1), (-\n1), ( - 2 )]", "[+1, -1, -1, -2]"),
        ("x = 2\n\"$x (+)\"", "x = 2\nx + \" (+)\""),
        (
            "xs = [1]\n`v ${xs.length, (+)}`",
            "xs = [1]\n`v ${xs.length, 2}`",
        ),
    ] {
        assert_eq!(fresh(kept), fresh(accepted), "{kept}");
    }
    for text in ["{{(+)(1, x)}}", "{{(-)}}", "{{ (*) }}"] {
        for quote in ["'", "\""] {
            assert_eq!(
                fresh(&format!("x = 2\n{quote}{text}{quote}")),
                serde_json::to_string(text).unwrap(),
                "{text}"
            );
        }
    }
    assert_eq!(
        format!("{:?}", parse_expression("1 if f((+)) else 2").unwrap()),
        format!("{:?}", parse_expression("1").unwrap())
    );
}

#[test]
fn grouping_around_an_operator_function_nests_as_around_a_name() {
    let deepest = |inner: &str| {
        for depth in 1..200 {
            let source = format!("f = {}{inner}{}", "(".repeat(depth), ")".repeat(depth));
            if let Err(error) = Runtime::check(&source) {
                return (depth, error.kind(), error.message(), error.position());
            }
        }
        panic!("no depth limit was reached around {inner}");
    };
    assert_eq!(deepest("(+)"), deepest("g"));
    assert_eq!(deepest("(??)"), deepest("g"));
}

#[test]
fn outputs_name_no_parameter_of_an_operator_function() {
    let program = "add = {+}\ncosts = [12, 9]\ntotal = costs.reduce(add, 0)\nsorted = costs.slice().sort({-})\nwhy_total = (why total).map(step -> step.rule)\nreached = (affects costs).map(step -> step.node)\n[add, sorted, why_total, reached, typeof add, {*}]";
    let now = ["--now", "1700000000000", "--stdin"];
    for options in [
        &[][..],
        &["--json"][..],
        &["--state"][..],
        &["--graph"][..],
        &["--json", "--graph"][..],
        &["--json", "--state"][..],
        &["--check"][..],
    ] {
        let arguments: Vec<&str> = options.iter().chain(now.iter()).copied().collect();
        let operated = run_binary(&arguments, &written(program));
        assert!(operated.status.success(), "{options:?} {operated:?}");
        same_output(
            &operated,
            &run_binary(&arguments, &spelled(program)),
            &format!("{options:?}"),
        );
    }
    for failing in ["{+}(1, x)", "y = {-}\ny(2, x)", "{+}(1, 2)(3)"] {
        for options in [&[][..], &["--json"][..], &["--error-format", "json"][..]] {
            let arguments: Vec<&str> = options.iter().chain(now.iter()).copied().collect();
            let operated = run_binary(&arguments, &written(failing));
            assert!(!operated.status.success(), "{failing} {options:?}");
            same_output(
                &operated,
                &run_binary(&arguments, &spelled(failing)),
                &format!("{failing} {options:?}"),
            );
        }
    }
    let session = "add = {+}\nxs = [3, 1, 2]\ntotal = xs.reduce(add, 0)\ntotal\nxs.push(4)\ntotal\nxs.sort({-})\n{+}(1, missing)\n.exit\n";
    for options in [&["--plain"][..], &["--plain", "--json"][..]] {
        for newline in ["\n", "\r\n"] {
            let operated = run_binary(options, &written(session).replace('\n', newline));
            assert!(operated.status.success(), "{options:?} {operated:?}");
            same_output(
                &operated,
                &run_binary(options, &spelled(session).replace('\n', newline)),
                &format!("{options:?} {newline:?}"),
            );
        }
    }
}

#[test]
fn the_documents_link_the_proposal_and_the_grammar_names_the_form() {
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let (_, contract) = specification
        .split_once("\n## Parenthesized operator functions\n")
        .unwrap();
    let (contract, _) = contract.split_once("\n## ").unwrap();
    assert!(contract.contains("[NUC 243](docs/nuc-0243.md)"));
    assert!(contract.contains("`tests/operator_functions.rs`"));
    assert!(!contract.contains("```"));
    for title in [
        SPEC_TITLES[0],
        SPEC_TITLES[2],
        REWRITTEN_TITLES[0],
        REWRITTEN_TITLES[1],
    ] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for document in [
        include_str!("../FEATURES.md").replace("\r\n", "\n"),
        include_str!("../docs/examples.md").replace("\r\n", "\n"),
    ] {
        let (_, section) = document.split_once("\n## Operator functions\n").unwrap();
        let (section, _) = section.split_once("\n## ").unwrap();
        assert!(section.contains("nuc-0243.md)"));
        assert!(section.contains("nucleoid.spec.md#parenthesized-operator-functions)"));
    }
    let grammar = include_str!("../docs/nucleoid.ebnf").replace("\r\n", "\n");
    for line in [
        "operatorFunction\n    ::= LPAREN functionOperator RPAREN ",
        "functionOperator\n    ::= sectionOperator\n      | PLUS\n      | MINUS\n",
        "      | operatorFunction ",
        "'{{(+)(1, x)}}' (NUC 243)",
    ] {
        assert!(grammar.contains(line), "{line}");
    }
}

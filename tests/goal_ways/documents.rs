use nucleoid::Runtime;
use nucleoid::lang::ast::{Stmt, parse};

use crate::common::{self, Case};

const SPECIFICATION: &str = include_str!("../../nucleoid.spec.md");
const REFERENCE: &str = include_str!("../reference.md");
const FEATURES: &str = include_str!("../../FEATURES.md");
const EXAMPLES: &str = include_str!("../../docs/examples.md");
const SECTION: &str = "Backward chaining goal queries";

const SPECIFICATION_TITLES: [&str; 6] = [
    "Nucleoid lists the ways to a conclusion and reaches it by meeting one of them",
    "Nucleoid asks every member of a population or any one of them",
    "Nucleoid works back through standing conditions and their alternatives",
    "Nucleoid asks for an unknown fact that is read before its alternative",
    "Nucleoid keeps a stored goal query current as facts, instances and rules arrive",
    "Nucleoid tells a goal that holds from one without a way and lists a held condition that is moved",
];
const REFERENCE_TITLE: &str =
    "Nucleoid asks its rules backwards and confirms a way in another world";
const FEATURES_TITLE: &str = "Backward chaining goal queries name what a student still needs";
const EXAMPLES_TITLE: &str =
    "Backward chaining goal queries keep a departure checklist that empties itself";

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn asks(source: &str) -> bool {
    format!("{:?}", tree(source)).contains("stage: Ways")
}

fn section(document: &str) -> &str {
    let (before, rest) = document
        .split_once(&format!("# {SECTION}\n"))
        .unwrap_or_else(|| panic!("the document has the section {SECTION}"));
    let marks = before.rsplit('\n').next().unwrap_or_default();
    let next = format!("\n{marks}# ");
    rest.split_once(&next).map_or(rest, |(section, _)| section)
}

fn queries_shown(prose: &str) -> Vec<String> {
    let outside_blocks = prose.split("```").step_by(2);
    outside_blocks
        .flat_map(|text| text.split('`').skip(1).step_by(2))
        .filter(|code| code.contains("|> ways"))
        .map(|code| code.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

#[test]
fn every_case_of_the_feature_stands_once_and_asks_for_the_ways_to_a_goal() {
    let documents = [
        (common::cases(SPECIFICATION), SPECIFICATION_TITLES.to_vec()),
        (common::cases(REFERENCE), vec![REFERENCE_TITLE]),
        (
            common::snippets(FEATURES, "FEATURES.md"),
            vec![FEATURES_TITLE],
        ),
        (
            common::snippets(EXAMPLES, "docs/examples.md"),
            vec![EXAMPLES_TITLE],
        ),
    ];
    for (cases, titles) in &documents {
        for title in titles {
            let found: Vec<&Case> = cases.iter().filter(|case| case.title == *title).collect();
            let [case] = found.as_slice() else {
                panic!("{title} stands {} times", found.len());
            };
            assert!(asks(&case.source), "{title}");
            assert!(case.expected.is_some(), "{title}");
            let assertions = common::assertions::protected_assertions(&tree(&case.source)).len();
            assert!(assertions > 0, "{title}");
            let mut runtime = Runtime::new();
            common::check_with_count(&mut runtime, case, assertions)
                .unwrap_or_else(|reason| panic!("{title}: {reason}"));
            assert_eq!(runtime.assertions_run(), assertions, "{title}");
        }
    }
}

#[test]
fn every_query_that_the_prose_shows_is_read() {
    let reference = include_str!("../../docs/README.md");
    let proposal = include_str!("../../docs/nuc-0282.md");
    let introduction = include_str!("../../README.md");
    for (name, prose, least) in [
        ("nucleoid.spec.md", section(SPECIFICATION), 5),
        ("docs/README.md", section(reference), 2),
        ("FEATURES.md", section(FEATURES), 2),
        ("docs/examples.md", section(EXAMPLES), 1),
        ("docs/nuc-0282.md", proposal, 20),
        ("README.md", introduction, 1),
    ] {
        let shown = queries_shown(prose);
        assert!(shown.len() >= least, "{name}: {shown:?}");
        for query in shown {
            tree(&query.replace("\\|", "|"));
        }
    }
}

#[test]
fn the_grammar_names_the_stage() {
    let grammar = include_str!("../../docs/nucleoid.ebnf");
    assert!(grammar.contains("::= 'ways'"));
    assert!(grammar.contains("      | WAYS "));
}

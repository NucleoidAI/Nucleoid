use super::{Dollars, holds_mustache};
use crate::lang::ast::lexer::tokenize;
use crate::lang::ast::parser::Parser;
use crate::lang::ast::parser::braces::Memos;

fn groups_read(raw: &str) -> usize {
    let parser = Parser {
        position: 1,
        ..Parser::new(tokenize("x").unwrap())
    };
    parser
        .read_mustache_groups(raw, Dollars::Interpolated, &mut Memos::default())
        .len()
}

#[test]
fn only_double_braces_outside_escapes_and_dollar_openers_hold_a_mustache() {
    for (raw, mustache) in [
        ("${a} $b", false),
        ("{a} {b}", false),
        ("\\{\\{a\\}\\} ${a}", false),
        ("\\{{a}}", false),
        ("$${{a}}", false),
        ("${ {k: {j: 1}}.k }", false),
        ("\\${{a}}", true),
        ("${a} {{b}}", true),
        ("{{a}}", true),
        ("{{{a}}}", true),
        ("${ {{k: 1}}.k }", true),
    ] {
        assert_eq!(holds_mustache(raw), mustache, "{raw}");
    }
    assert_eq!(groups_read("\\${{a}} {{b}}"), 2);
    assert_eq!(groups_read("${ {{k: 1}}.k }"), 0);
}

#[test]
fn a_template_without_a_mustache_reads_no_mustache_group() {
    let pieces = [
        "$",
        "{",
        "}",
        "\\",
        "a",
        "1",
        " ",
        "{a}",
        "{{a}}",
        "${a}",
        "$a",
        "{{",
        "}}",
        "${",
        "\\$",
        "\\{",
        "${ {k: 1}.k }",
    ];
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut below = |bound: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % u64::try_from(bound).unwrap()).unwrap()
    };
    let (mut mustache, mut checked) = (0, 0);
    for _ in 0..4_000 {
        let mut raw = String::new();
        for _ in 0..=below(10) {
            raw.push_str(pieces[below(pieces.len())]);
        }
        if holds_mustache(&raw) {
            mustache += 1;
        } else {
            assert_eq!(groups_read(&raw), 0, "{raw:?}");
            checked += 1;
        }
    }
    assert!(mustache > 500, "{mustache}");
    assert!(checked > 500, "{checked}");
}

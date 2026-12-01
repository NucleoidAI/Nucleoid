use super::{Dollars, holds_bare_brace};
use crate::lang::ast::lexer::tokenize;
use crate::lang::ast::parser::Parser;
use crate::lang::ast::parser::braces::Memos;

fn groups_read(raw: &str) -> usize {
    let parser = Parser {
        position: 1,
        ..Parser::new(tokenize("x").unwrap())
    };
    parser
        .read_brace_groups(raw, Dollars::Interpolated, &mut Memos::default())
        .len()
}

#[test]
fn only_a_brace_outside_escapes_and_dollar_openers_is_bare() {
    for (raw, bare) in [
        ("${a} $b", false),
        ("\\{a\\} ${a}", false),
        ("$${a}", false),
        ("\\${a}", true),
        ("${a} {b}", true),
        ("{{a}}", true),
        ("${ {k: 1}.k }", true),
    ] {
        assert_eq!(holds_bare_brace(raw), bare, "{raw}");
    }
    assert_eq!(groups_read("\\${a} {b}"), 2);
}

#[test]
fn a_template_without_a_bare_brace_reads_no_brace_group() {
    let pieces = [
        "$",
        "{",
        "}",
        "\\",
        "a",
        "1",
        " ",
        "{a}",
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
    let (mut bare, mut checked) = (0, 0);
    for _ in 0..4_000 {
        let mut raw = String::new();
        for _ in 0..=below(10) {
            raw.push_str(pieces[below(pieces.len())]);
        }
        if holds_bare_brace(&raw) {
            bare += 1;
        } else {
            assert_eq!(groups_read(&raw), 0, "{raw:?}");
            checked += 1;
        }
    }
    assert!(bare > 500, "{bare}");
    assert!(checked > 500, "{checked}");
}

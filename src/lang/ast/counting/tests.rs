use super::{Counting, Suffixes, prefix};
use crate::lang::ast::lexer::{Token, tokenize};

fn binder(source: &str, suffixes: Suffixes) -> Option<usize> {
    prefix(&tokenize(source).unwrap(), suffixes).map(|prefix| prefix.binder)
}

fn binder_index(source: &str) -> usize {
    tokenize(source)
        .unwrap()
        .iter()
        .position(|spanned| spanned.token == Token::Identifier("x".to_string()))
        .unwrap()
}

#[test]
fn only_the_picked_scan_takes_a_pick_into_the_count() {
    for source in [
        "exactly o.{a}.a x in xs: x > 1",
        "at least o.{a, b,}.b x in xs: x > 1",
        "at most o.{\na,\nb\n}.a x in xs: x > 1",
        "exactly o.{a}.{a}.a x in xs: x > 1",
        "exactly -f(1).{a}.a x in xs: x > 1",
        "exactly sum of o.{ns}.ns x in xs: x > 1",
        "exactly o@first.{a}.a x in xs: x > 1",
    ] {
        assert_eq!(binder(source, Suffixes::Accepted), None, "{source}");
        assert_eq!(
            binder(source, Suffixes::WithPicks),
            Some(binder_index(source)),
            "{source}"
        );
        assert!(
            Counting::starting(&tokenize(source).unwrap()).is_some(),
            "{source}"
        );
    }
}

#[test]
fn a_malformed_pick_ends_the_count_in_every_scan() {
    for source in [
        "exactly o.{}.a x in xs: x > 1",
        "exactly o.{a b}.a x in xs: x > 1",
        "exactly o.{a,,b}.a x in xs: x > 1",
        "exactly o.{,a}.a x in xs: x > 1",
        "exactly o.{1}.a x in xs: x > 1",
        "exactly o.{class}.a x in xs: x > 1",
        "exactly o.{\"a\"}.a x in xs: x > 1",
        "exactly o.{a: 1}.a x in xs: x > 1",
        "exactly o.{{a}}.a x in xs: x > 1",
        "exactly o.{a; b}.a x in xs: x > 1",
        "exactly o.{a x in xs: x > 1",
    ] {
        assert_eq!(binder(source, Suffixes::Accepted), None, "{source}");
        assert_eq!(binder(source, Suffixes::WithPicks), None, "{source}");
        assert_eq!(
            Counting::starting(&tokenize(source).unwrap()),
            None,
            "{source}"
        );
    }
}

#[test]
fn counts_without_a_pick_scan_alike() {
    for source in [
        "exactly o.a x in xs: x > 1",
        "exactly f(o.{a}) x in xs: x > 1",
        "exactly xs[0].a x in xs: x > 1",
        "at least (o).b x in xs: x > 1",
    ] {
        assert_eq!(
            binder(source, Suffixes::Accepted),
            Some(binder_index(source)),
            "{source}"
        );
        assert_eq!(
            binder(source, Suffixes::WithPicks),
            Some(binder_index(source)),
            "{source}"
        );
    }
}

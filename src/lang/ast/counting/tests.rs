use super::{Chains, Counting, Suffixes, percentage_prefix, prefix};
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

#[test]
fn a_percentage_count_ends_at_its_sign_before_the_binder() {
    for (source, counting) in [
        ("exactly 50% x in xs: x > 1", Counting::ExactlyPercent),
        ("at least 50 % x in xs: x > 1", Counting::AtLeastPercent),
        ("at most -f(1)% x in xs: x > 1", Counting::AtMostPercent),
        ("exactly why p% x in xs: x > 1", Counting::ExactlyPercent),
    ] {
        let tokens = tokenize(source).unwrap();
        for suffixes in [Suffixes::Accepted, Suffixes::WithPicks] {
            let percentage = percentage_prefix(&tokens, suffixes).unwrap();
            assert_eq!(percentage.counting, counting, "{source}");
            assert_eq!(percentage.binder, binder_index(source), "{source}");
            assert_eq!(percentage.count_end + 1, percentage.binder, "{source}");
            assert_eq!(
                tokens[percentage.count_end].token,
                Token::Percent,
                "{source}"
            );
            assert_eq!(prefix(&tokens, suffixes), None, "{source}");
        }
    }
    let picked = "exactly o.{a}.a% x in xs: x > 1";
    let tokens = tokenize(picked).unwrap();
    assert_eq!(percentage_prefix(&tokens, Suffixes::Accepted), None);
    assert_eq!(
        percentage_prefix(&tokens, Suffixes::WithPicks).map(|prefix| prefix.binder),
        Some(binder_index(picked))
    );
    for source in ["exactly 2 x in xs: x > 1", "at most n.k x in xs: x"] {
        let tokens = tokenize(source).unwrap();
        let count = prefix(&tokens, Suffixes::Accepted).unwrap();
        assert_eq!(count.count_end, count.binder, "{source}");
        assert_eq!(count.binder, binder_index(source), "{source}");
        assert_eq!(
            percentage_prefix(&tokens, Suffixes::WithPicks),
            None,
            "{source}"
        );
    }
}

#[test]
fn the_table_finds_every_count_that_a_scan_finds() {
    const PIECES: [&str; 8] = ["(", ")", "[", "]", "{", "}", ".a", ".{a}"];
    for length in 0..=4 {
        for number in 0..PIECES.len().pow(length) {
            let chain: String = (0..length)
                .map(|place| PIECES[number / PIECES.len().pow(place) % PIECES.len()])
                .collect();
            let source = format!("exactly a{chain} x in xs: at least {chain}% x in xs: x");
            let tokens = tokenize(&source).unwrap();
            for suffixes in [Suffixes::Accepted, Suffixes::WithPicks] {
                let chains = Chains::new(&tokens, suffixes);
                for index in 0..tokens.len() {
                    let scanned = prefix(&tokens[index..], suffixes)
                        .or_else(|| percentage_prefix(&tokens[index..], suffixes));
                    assert_eq!(chains.prefix_at(index), scanned, "{source} {index}");
                }
            }
        }
    }
}

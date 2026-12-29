use std::collections::BTreeSet;

use nucleoid::lang::ast::lexer::Token;

use super::{closing, of, opening, parameters, splits};

#[test]
fn a_program_that_cannot_be_read_has_no_tokens() {
    assert_eq!(of("x = \"open"), []);
}

#[test]
fn every_split_holds_the_whole_program() {
    let tokens = of("x = [1, 2]");
    let splits: Vec<_> = splits(&tokens).collect();
    assert_eq!(splits.len(), tokens.len());
    for (preceding, following) in splits {
        assert_ne!(following, []);
        assert_eq!([preceding, following].concat(), tokens);
    }
}

#[test]
fn a_bracket_finds_its_partner() {
    for (code, first_ends, last_begins) in [
        ("(a, [b, {c: (d)}])", Some(14), Some(0)),
        ("(a) + [b]", Some(2), Some(4)),
        ("(a, [b]", None, Some(3)),
        ("[a], b)", Some(2), None),
    ] {
        let mut tokens = of(code);
        assert_eq!(tokens.pop(), Some(Token::Eof));
        assert_eq!(closing(&tokens), first_ends, "{code}");
        assert_eq!(opening(&tokens), last_begins, "{code}");
    }
}

#[test]
fn the_names_that_a_function_or_a_loop_gives_are_known() {
    for (code, expected) in [
        ("xs.map(x => x + y)", ["x"].as_slice()),
        ("xs.reduce((a, b) -> a + b, y)", &["a", "b"]),
        ("def area(w, h): return w * h * y", &["h", "w"]),
        ("for room in Room: room.hot := y", &["room"]),
        ("[r.temp for r in Room if r.hot]", &["r"]),
        ("x = f(y)", &[]),
    ] {
        let tokens = of(code);
        let names: BTreeSet<&str> = parameters(&tokens).into_iter().collect();
        assert!(names.iter().eq(expected), "{code}: {names:?}");
    }
}

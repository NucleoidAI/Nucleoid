use super::{ASSIGNED_CONDITION, Parser, Reading, Thens};
use crate::error::{Error, Position};
use crate::lang::ast::parser::EVERY_INSIDE_IF;

#[test]
fn the_accepted_error_stays_unless_a_condition_began_and_was_read_further() {
    let unplaced = || Error::type_error("unplaced");
    let marked =
        |message: &str, line, column| Error::syntax(message).at(Position::new(line, column));
    for (begun, error, chosen) in [
        (false, marked("marked", 4, 1), "accepted"),
        (false, marked(ASSIGNED_CONDITION, 4, 1), "accepted"),
        (false, unplaced(), "accepted"),
        (true, marked("marked", 4, 1), "marked"),
        (true, marked("marked", 3, 9), "marked"),
        (true, marked("marked", 3, 8), "accepted"),
        (true, marked("marked", 2, 14), "accepted"),
        (true, unplaced(), "unplaced"),
        (true, marked(ASSIGNED_CONDITION, 2, 14), ASSIGNED_CONDITION),
        (true, marked(EVERY_INSIDE_IF, 2, 14), EVERY_INSIDE_IF),
    ] {
        let thens = Thens {
            begun,
            ..Thens::default()
        };
        let accepted = Error::syntax("accepted").at(Position::new(3, 8));
        let place = error.position();
        assert_eq!(
            thens.choose(accepted, error).message(),
            chosen,
            "{begun} {place:?}"
        );
    }
}

#[test]
fn a_source_is_marked_only_when_it_mentions_the_word() {
    for (source, reading, read_again) in [
        ("if a: b = 1", Reading::Accepted, false),
        ("b = exactly (1", Reading::Accepted, false),
        ("b = `${a} is thin`", Reading::Accepted, false),
        ("b = then", Reading::Marked, false),
        ("b = c.then", Reading::Marked, false),
        ("if a then b = 1", Reading::Marked, true),
        ("b = `${if a then 1 else 2}`", Reading::Marked, true),
    ] {
        let mut parser = Parser::from_source(source).unwrap();
        assert_eq!(parser.marks_thens(), read_again, "{source}");
        assert_eq!(parser.thens.reading, reading, "{source}");
    }
}

#[test]
fn a_direct_condition_ends_at_the_colon_outside_its_brackets() {
    for (header, qualifies) in [
        ("(any v in xs: v):\n    y = 2", true),
        ("f(any v in xs: v)\n    y = 2", true),
        ("(any v in xs: v): x = 1\n    y = 2", false),
        ("xs[any v in xs: v]: x = 1\n    y = 2", false),
    ] {
        let parser = Parser::from_source(header).unwrap();
        assert_eq!(parser.has_direct_condition_suite(), qualifies, "{header}");
    }
}

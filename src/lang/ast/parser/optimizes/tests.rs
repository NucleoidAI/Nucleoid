use super::Optimizes;
use crate::lang::ast::lexer::tokenize;
use crate::lang::ast::parser::Parser;
use crate::lang::ast::parser::run::Run;
use crate::lang::ast::parser::searches::Header;
use crate::lang::ast::parser::solves::Solves;
use crate::lang::ast::{Direction, Stmt};

fn parser(source: &str, run: Run) -> Parser {
    Parser {
        run,
        ..Parser::new(tokenize(source).unwrap())
    }
}

#[test]
fn only_the_maximize_runs_read_maximize_and_minimize_statements() {
    for run in [
        Run::ACCEPTED,
        Run::EQUAL,
        Run::ROWED_EQUAL,
        Run::SOLVED,
        Run::ROWED_SOLVED,
        Run::CONSECUTIVE,
        Run::ROWED_CONSECUTIVE,
    ] {
        assert_eq!(run.optimizes, Optimizes::Accepted);
    }
    for (run, base) in [
        (Run::OPTIMIZED, Run::CONSECUTIVE),
        (Run::ROWED_OPTIMIZED, Run::ROWED_CONSECUTIVE),
    ] {
        assert_eq!(run.solves, Solves::Read);
        assert_eq!(
            Run {
                optimizes: Optimizes::Accepted,
                ..run
            },
            base
        );
        assert_eq!(run.without_members().optimizes, Optimizes::Read);
    }
}

#[test]
fn the_other_runs_leave_both_words_to_expressions() {
    for source in ["maximize x in xs: x", "minimize x in xs: x"] {
        for run in [
            Run::ACCEPTED,
            Run::SOLVED,
            Run::ROWED_SOLVED,
            Run::CONSECUTIVE,
            Run::ROWED_CONSECUTIVE,
        ] {
            let mut accepted = parser(source, run);
            assert_eq!(accepted.search_statement().unwrap(), None);
            assert_eq!(accepted.position, 0);
            assert_eq!(accepted.solve_header, Header::Absent);
        }
    }
    for run in [Run::OPTIMIZED, Run::ROWED_OPTIMIZED] {
        for (word, expected) in [
            ("maximize", Direction::Maximize),
            ("minimize", Direction::Minimize),
        ] {
            let mut choosing = parser(&format!("{word} x in xs, $C.y in ys: x"), run);
            let Some(Stmt::Optimize {
                direction,
                unknowns,
                ..
            }) = choosing.search_statement().unwrap()
            else {
                panic!("the maximize runs read the statement");
            };
            assert_eq!(direction, expected);
            assert_eq!(unknowns.len(), 2);
            assert_eq!(choosing.position + 1, choosing.tokens.len());
            assert_eq!(choosing.solve_header, Header::Complete);
        }
    }
    for (run, header) in [
        (Run::SOLVED, Header::Complete),
        (Run::ROWED_SOLVED, Header::Complete),
        (Run::CONSECUTIVE, Header::Absent),
        (Run::ROWED_CONSECUTIVE, Header::Absent),
        (Run::OPTIMIZED, Header::Absent),
        (Run::ROWED_OPTIMIZED, Header::Absent),
    ] {
        let mut solving = parser("solve x in xs: x", run);
        assert!(matches!(
            solving.search_statement().unwrap(),
            Some(Stmt::Solve { .. })
        ));
        assert_eq!(solving.solve_header, header);
    }
}

#[test]
fn a_header_is_complete_through_its_colon() {
    for source in [
        "maximize x in xs:",
        "minimize x in xs: )",
        "maximize o.x in xs, this.y in ys: )",
        "minimize $C.x in (lambda):",
    ] {
        let mut choosing = parser(source, Run::OPTIMIZED);
        assert!(choosing.search_statement().is_err(), "{source}");
        assert_eq!(choosing.solve_header, Header::Complete, "{source}");
    }
    for source in [
        "maximize",
        "maximize x",
        "minimize x in xs",
        "maximize x in xs, y in ys",
        "minimize x: x",
        "maximize x xs: x",
        "maximize x in: x",
        "minimize x, y in xs: x",
        "maximize x in xs,: x",
        "maximize x in lambda: x",
        "minimize x[0] in xs: x",
        "maximize f() in xs: x",
        "maximize (x) in xs: x",
        "minimize this in xs: x",
        "maximize $C in xs: x",
        "maximize\nx in xs: x",
        "x in xs: x",
        "Maximize x in xs: x",
        "maximum x in xs: x",
    ] {
        let mut choosing = parser(source, Run::OPTIMIZED);
        assert_eq!(choosing.search_statement().unwrap(), None, "{source}");
        assert_eq!(choosing.position, 0, "{source}");
        assert_eq!(choosing.solve_header, Header::Absent, "{source}");
    }
}

#[test]
fn the_runs_start_for_a_word_before_a_target_or_in_a_template() {
    let mentions = |source: &str| parser(source, Run::ACCEPTED).mentions_optimizes();
    for word in ["maximize", "minimize"] {
        for source in [
            "WORD x",
            "WORD $C.x in xs: x",
            "WORD this.x",
            "WORD self.x",
            "a = 1 WORD x",
            "f(WORD x)",
            "WORD WORD",
            "x = `${WORD}`",
            "x = f\"{WORD}\"",
            "x = \"${WORD}\"",
        ] {
            let source = source.replace("WORD", word);
            assert!(mentions(&source), "{source}");
        }
        for source in [
            "WORD",
            "WORD = 1",
            "WORD(x)",
            "WORD.x",
            "WORD: int",
            "WORD [x]",
            "WORD 1",
            "WORD in xs",
            "WORD\nx",
            "reWORD x",
            "WORDs x",
            "x = 'WORD x'",
            "x = '{{WORD x in xs: x}}'",
        ] {
            let source = source.replace("WORD", word);
            assert!(!mentions(&source), "{source}");
        }
    }
    assert!(!mentions("solve x in xs: x"));
    assert!(!mentions("x = `${a}`"));
}

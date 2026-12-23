use super::Solves;
use crate::lang::ast::Stmt;
use crate::lang::ast::lexer::tokenize;
use crate::lang::ast::parser::Parser;
use crate::lang::ast::parser::run::Run;
use crate::lang::ast::parser::searches::Header;

fn parser(source: &str, run: Run) -> Parser {
    Parser {
        run,
        ..Parser::new(tokenize(source).unwrap())
    }
}

#[test]
fn only_the_solve_runs_read_solve_statements() {
    for run in [Run::ACCEPTED, Run::EQUAL, Run::ROWED_EQUAL] {
        assert_eq!(run.solves, Solves::Accepted);
    }
    assert_eq!(
        Run {
            solves: Solves::Accepted,
            ..Run::SOLVED
        },
        Run::EQUAL
    );
    assert_eq!(
        Run {
            solves: Solves::Accepted,
            ..Run::ROWED_SOLVED
        },
        Run::ROWED_EQUAL
    );
    assert_eq!(Run::SOLVED.without_members().solves, Solves::Read);
}

#[test]
fn the_accepted_runs_leave_the_word_to_expressions() {
    for run in [Run::ACCEPTED, Run::EQUAL, Run::ROWED_EQUAL] {
        let mut accepted = parser("solve x in xs: x", run);
        assert_eq!(accepted.solve_statement().unwrap(), None);
        assert_eq!(accepted.position, 0);
        assert_eq!(accepted.solve_header, Header::Absent);
    }
    for run in [Run::SOLVED, Run::ROWED_SOLVED] {
        let mut solving = parser("solve x in xs, $C.y in ys: x", run);
        let Some(Stmt::Solve { unknowns, .. }) = solving.solve_statement().unwrap() else {
            panic!("the solve runs read the statement");
        };
        assert_eq!(unknowns.len(), 2);
        assert_eq!(solving.position + 1, solving.tokens.len());
        assert_eq!(solving.solve_header, Header::Complete);
    }
}

#[test]
fn a_header_is_complete_through_its_colon() {
    for source in [
        "solve x in xs:",
        "solve x in xs: )",
        "solve o.x in xs, this.y in ys: )",
        "solve $C.x in (lambda):",
    ] {
        let mut solving = parser(source, Run::SOLVED);
        assert!(solving.solve_statement().is_err(), "{source}");
        assert_eq!(solving.solve_header, Header::Complete, "{source}");
    }
    for source in [
        "solve",
        "solve x",
        "solve x in xs",
        "solve x in xs, y in ys",
        "solve x: x",
        "solve x xs: x",
        "solve x of xs: x",
        "solve x in: x",
        "solve x, y in xs: x",
        "solve x in xs,: x",
        "solve x in xs y: x",
        "solve x in lambda: x",
        "solve x[0] in xs: x",
        "solve x?.y in xs: x",
        "solve f() in xs: x",
        "solve (x) in xs: x",
        "solve this in xs: x",
        "solve $C in xs: x",
        "solve x in xs, (y) in ys: x",
        "solve\nx in xs: x",
        "x in xs: x",
        "Solve x in xs: x",
    ] {
        let mut solving = parser(source, Run::SOLVED);
        assert_eq!(solving.solve_statement().unwrap(), None, "{source}");
        assert_eq!(solving.position, 0, "{source}");
        assert_eq!(solving.solve_header, Header::Absent, "{source}");
    }
}

#[test]
fn the_runs_start_for_the_word_before_a_target_or_in_a_template() {
    let mentions = |source: &str| parser(source, Run::ACCEPTED).mentions_solves();
    for source in [
        "solve x",
        "solve $C.x in xs: x",
        "solve this.x",
        "solve self.x",
        "a = 1 solve x",
        "f(solve x)",
        "solve solve",
        "x = `${solve}`",
        "x = `solve`",
        "x = f\"{solve}\"",
        "x = \"${solve}\"",
    ] {
        assert!(mentions(source), "{source}");
    }
    for source in [
        "",
        "solve",
        "solve = 1",
        "solve(x)",
        "solve.x",
        "solve: int",
        "solve [x]",
        "solve 1",
        "solve 'x'",
        "solve in xs",
        "solve\nx",
        "resolve x",
        "Solve x",
        "x = 'solve x'",
        "x = \"solve x\"",
        "x = '{{solve x in xs: x}}'",
        "x = `${a}`",
    ] {
        assert!(!mentions(source), "{source}");
    }
}

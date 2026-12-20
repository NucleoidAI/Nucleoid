use super::{Abbreviations, template_abbreviates};
use crate::lang::ast::lexer::tokenize;
use crate::lang::ast::parser::Parser;
use crate::lang::ast::parser::run::Run;

const JOINERS: [&str; 4] = ["and", "or", "&&", "||"];
const OPERATORS: [&str; 8] = ["<", "<=", ">", ">=", "==", "!=", "===", "!=="];

fn mentions(source: &str) -> bool {
    Parser::new(tokenize(source).unwrap()).mentions_abbreviations()
}

#[test]
fn the_run_starts_for_an_operator_on_the_line_of_a_joiner() {
    for joiner in JOINERS {
        for operator in OPERATORS {
            assert!(
                mentions(&format!("x > 0 {joiner} {operator} 1")),
                "{joiner} {operator}"
            );
            let touching = format!("[x {joiner}{operator} 1]");
            let assigns = joiner.starts_with(['&', '|']) && operator.starts_with('=');
            assert_eq!(
                mentions(&touching),
                (joiner, operator) != ("||", ">") && !assigns,
                "{touching}"
            );
            assert!(
                !mentions(&format!("[x > 0 {joiner}\n{operator} 1]")),
                "{joiner}\\n{operator}"
            );
        }
    }
    for source in [
        "x ||>= 1",
        "x || > 1",
        "x or> 1",
        "x &&> 1",
        "y = x > 0 && < 1",
    ] {
        assert!(mentions(source), "{source}");
    }
    for source in [
        "x ||> f",
        "x > 0 ||> 5",
        "x > 0 and\n< 10",
        "x > 0 ?? < 10",
        "x > 0 and + 1",
        "'{{x > 0 and < 10}}'",
        "\"x > 0 and < 10\"",
        "",
    ] {
        assert!(!mentions(source), "{source}");
    }
}

#[test]
fn a_template_starts_the_run_for_a_joiner_before_an_operator_after_blanks() {
    for joiner in JOINERS {
        for operator in OPERATORS {
            for blanks in ["", " ", "\t", " \t  "] {
                let text = format!("${{x {joiner}{blanks}{operator} 1}}");
                assert!(template_abbreviates(&text), "{text}");
            }
            assert!(!template_abbreviates(&format!("x {joiner}\n{operator} 1")));
            assert!(!template_abbreviates(&format!("x {joiner} y {operator} 1")));
        }
    }
    for source in [
        "x = `${a > 0 and < 1}`",
        "x = f\"{a or == 1}\"",
        "x = \"${a && != 1}\"",
    ] {
        assert!(mentions(source), "{source}");
    }
    for text in ["and", "or 1", "&& !x", "|| =", "and =< 1", "plain text", ""] {
        assert!(!template_abbreviates(text), "{text}");
    }
}

#[test]
fn only_the_abbreviation_run_reads_abbreviations() {
    assert_eq!(Run::ACCEPTED.abbreviations, Abbreviations::Accepted);
    assert_eq!(Run::TALLIED.abbreviations, Abbreviations::Accepted);
    assert_eq!(Run::ARGUMENT_ROWED.abbreviations, Abbreviations::Accepted);
    assert_eq!(Run::ABBREVIATED.abbreviations, Abbreviations::Read);
    assert_eq!(
        Run {
            abbreviations: Abbreviations::Accepted,
            ..Run::ABBREVIATED
        },
        Run::TALLIED
    );
    assert_eq!(
        Run::ABBREVIATED.without_members().abbreviations,
        Abbreviations::Read
    );
}

#[test]
fn a_template_starts_the_run_when_a_later_joiner_precedes_an_operator() {
    for text in [
        "${a and b and < 1}",
        "${a || b} ${c || >= 2}",
        "${a && b} ${x or == 3}",
    ] {
        assert!(template_abbreviates(text), "{text}");
    }
    for text in ["${a and b and c}", "${a || b} || ${c > 1}"] {
        assert!(!template_abbreviates(text), "{text}");
    }
}

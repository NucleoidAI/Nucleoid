use crate::lang::ast::lexer::tokenize;
use crate::lang::ast::parser::Parser;

fn mentions(source: &str) -> bool {
    Parser::new(tokenize(source).unwrap()).mentions_return_values()
}

#[test]
fn the_gate_holds_a_return_and_a_comma_or_templates_that_may_hold_them() {
    for source in [
        "return 1, 2",
        "def f(): return a, b",
        "return [1, 2]",
        "f(1, 2)\nreturn 3",
        "x = `${(function() { return 1, 2 })()}`",
        "x = f\"{(() -> { return 1, 2 })()}\"",
        "a = `return`\nb = `,`",
    ] {
        assert!(mentions(source), "{source}");
    }
    for source in [
        "return 1",
        "return",
        "a, b = 1, 2",
        "f(1, 2)",
        "returns = [1, 2]",
        "x = `return 1`",
        "x = `${1}, ${2}`",
        "x = f\"{a}, {b}\"",
        "x = `return` + 1",
    ] {
        assert!(!mentions(source), "{source}");
    }
}

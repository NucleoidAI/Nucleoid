use nucleoid::lang::ast::lexer::{Token, tokenize};

use super::{shown, split_first_operand, split_last_operand};

fn tokens(code: &str) -> Vec<Token> {
    let tokens = tokenize(code).unwrap().into_iter();
    let tokens = tokens.map(|spanned| spanned.token);
    tokens.filter(|token| *token != Token::Eof).collect()
}

#[test]
fn the_operand_before_an_operator_is_found() {
    for (code, expected) in [
        ("x", "x"),
        ("1 + hall.temp", "hall.temp"),
        ("those p in Room: a.b.c", "a.b.c"),
        ("every Room.top = .log", ".log"),
        ("f(x).log", ".log"),
        ("this.owner", "this.owner"),
        ("where r.owner", "r.owner"),
        ("x == \"hall\"", "\"hall\""),
        ("f(x)", ""),
        ("x +", ""),
    ] {
        let tokens = tokens(code);
        let (operand, before) = split_last_operand(&tokens);
        assert_eq!(shown(operand), expected, "{code}");
        assert_eq!([before, operand].concat(), tokens, "{code}");
    }
}

#[test]
fn the_operand_after_an_operator_is_found() {
    for (code, expected) in [
        ("x", "x"),
        ("hall.temp + 1", "hall.temp"),
        (".owner and x", ".owner"),
        ("this", "this"),
        ("7 + 1", "7"),
        ("r.log.max() > 1", "r.log.max"),
        ("(x)", ""),
        ("p.{a, b}", ""),
    ] {
        let tokens = tokens(code);
        let (operand, after) = split_first_operand(&tokens);
        assert_eq!(shown(operand), expected, "{code}");
        assert_eq!([operand, after].concat(), tokens, "{code}");
    }
}

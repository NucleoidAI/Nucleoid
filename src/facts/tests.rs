use super::*;
use crate::statement;

fn texts(alphabet: &str, longest: usize) -> Vec<String> {
    let mut texts = vec![String::new()];
    let mut start = 0;
    for _ in 0..longest {
        let end = texts.len();
        for index in start..end {
            for character in alphabet.chars() {
                texts.push(format!("{}{character}", texts[index]));
            }
        }
        start = end;
    }
    texts
}

#[track_caller]
fn reads_back(value: Expr) -> String {
    let statements = [Stmt::Assign {
        target: Expr::Identifier("x".to_owned()),
        value,
    }];
    let text = program_text(&statements).unwrap();
    let program = statement::compile(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
    assert_eq!(program.statements, statements, "{text}");
    text
}

fn could_become_json(text: &str) -> bool {
    match serde_json::from_str::<IgnoredAny>(text) {
        Ok(_) => true,
        Err(error) => error.is_eof(),
    }
}

#[test]
fn tokens_hold_every_character_but_whitespace_in_order() {
    for text in texts("\"\\{:1a \né", 5) {
        let mut end = 0;
        for token in Tokens::new(&text) {
            let space = &text[end..token.offset];
            end = token.offset + token.text.len();
            assert!(space.trim_matches([' ', '\n']).is_empty(), "{text:?}");
            assert!(!token.text.is_empty(), "{text:?}");
            assert_eq!(&text[token.offset..end], token.text, "{text:?}");
        }
        assert!(text[end..].trim_matches([' ', '\n']).is_empty(), "{text:?}");
    }
}

#[test]
fn a_text_is_refused_exactly_when_serde_json_refuses_it_and_at_its_first_mistake() {
    for opening in [
        "{",
        "{\"a\":[",
        "{\"a\":{",
        "{\"a\":1",
        "{\"a\":[1",
        "{\"a\":{\"a\":1",
        "{\"a\":[]",
        "{\"a\":1}",
    ] {
        for rest in texts("{}[],:1a", 4) {
            let text = format!("{opening}{}", rest.replace('a', "\"a\""));
            let accepted = serde_json::from_str::<IgnoredAny>(&text).is_ok();
            assert_eq!(compile(&text).is_ok(), accepted, "{text}");
            if accepted {
                continue;
            }
            let Mistake { offset, reason } = first_mistake(&text);
            assert!(could_become_json(&text[..offset]), "{text}: {reason}");
            let mut rest = Tokens::new(&text[offset..]);
            let Some(token) = rest.next() else {
                assert_eq!(reason, Reason::UnexpectedEnd, "{text}");
                continue;
            };
            let end = offset + token.text.len();
            if reason == Reason::TrailingComma {
                assert_eq!(token.text, ",", "{text}");
                let closer = rest.next().map(|token| token.text);
                assert!(matches!(closer, Some("}" | "]")), "{text}");
            } else {
                assert!(!could_become_json(&text[..end]), "{text}: {reason}");
            }
        }
    }
}

#[test]
fn every_short_string_reads_back_as_a_value_and_as_a_name() {
    for string in texts("${}a_5\"\\n\n\0", 4) {
        let member = (string.clone(), Expr::String(string));
        let text = reads_back(Expr::ObjectLiteral(vec![member]));
        assert_eq!(text.lines().count(), 1, "{text}");
    }
}

#[test]
fn numbers_of_every_magnitude_read_back_and_read_alike_in_json() {
    for exponent in 0..0x7ff_u64 {
        for fraction in [0, 1, (1 << 52) - 1] {
            let number = Expr::Number(f64::from_bits(exponent << 52 | fraction));
            let negative = Expr::Unary {
                operator: UnaryOp::Negate,
                operand: Box::new(number.clone()),
            };
            for value in [number, negative] {
                let text = reads_back(value);
                let digits = text.strip_prefix("x = ").unwrap();
                let read = compile(&format!("{{\"x\": {digits}}}")).unwrap();
                assert_eq!(program_text(&read.statements).as_ref(), Some(&text));
            }
        }
    }
}

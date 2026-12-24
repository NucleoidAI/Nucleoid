use super::*;

#[test]
fn a_brace_a_quoted_string_and_a_colon_begin_facts_whatever_follows() {
    const SPACES: [&str; 6] = ["", " ", "\t", "\n", "\r", " \t\r\n "];
    const NAMES: [&str; 8] = ["", "a", "a b", "\\\"", "\\\\", "\\\\\\\"", "é", "\n:{"];
    for space in SPACES {
        for name in NAMES {
            let beginning = format!("{space}{{{space}\"{name}\"{space}:");
            for rest in ["", "1}", " x", ":"] {
                for mark in ["", "\u{feff}"] {
                    let text = format!("{mark}{beginning}{rest}");
                    assert_eq!(Form::of(&text), Form::Facts, "{text:?}");
                }
            }
            for (end, _) in beginning.char_indices() {
                let text = &beginning[..end];
                assert_eq!(Form::of(text), Form::Program, "{text:?}");
            }
        }
    }
}

#[test]
fn every_other_text_is_a_program() {
    for text in [
        "{}",
        "{a: 1}",
        "{'a': 1}",
        "{\"a\", \"b\": 1}",
        "{\"a\"\"b\": 1}",
        "{\"a\\\": 1}",
        "{{\"a\": 1}}",
        "[{\"a\": 1}]",
        "({\"a\": 1})",
        "\"a\": 1",
        "x = {\"a\": 1}",
        "# facts\n{\"a\": 1}",
        "{/**/\"a\": 1}",
        "{\"a\"/**/: 1}",
        "\u{c}{\"a\": 1}",
        "{\u{a0}\"a\": 1}",
        "{\"a\"\u{b}: 1}",
        "\u{feff}{}",
        "\u{feff}\u{feff}{\"a\": 1}",
        " \u{feff}{\"a\": 1}",
        "{\u{feff}\"a\": 1}",
    ] {
        assert_eq!(Form::of(text), Form::Program, "{text:?}");
    }
}

#[test]
fn a_session_keeps_a_program_as_it_is_and_facts_as_their_program() {
    let program = "a  =  1 # note\r\n";
    let source = CompiledSource::new(program).unwrap();
    assert!(matches!(source.session_text(), Cow::Borrowed(text) if text == program));
    let facts = "{\"a\": \"{{b}}\",\n \"c\": 1}";
    let source = CompiledSource::new(facts).unwrap();
    assert_eq!(source.session_text(), "a = \"{\\{b}}\"\nc = 1\n");
}

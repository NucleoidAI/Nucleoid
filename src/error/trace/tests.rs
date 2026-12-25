use super::*;
use crate::error::{Error, Position};
use crate::value::Value;

fn evaluation(node: &str, rule: &str) -> String {
    TraceStep::evaluation(NodeKey::variable(node), rule.to_owned()).to_string()
}

fn change(node: &str, value: Option<&str>, rule: Option<&str>) -> String {
    let step = TraceStep::change(
        NodeKey::variable(node),
        value.map(str::to_owned),
        rule.map(str::to_owned),
    );
    step.to_string()
}

fn is_control(character: char) -> bool {
    character.is_control() || matches!(character, LINE_SEPARATOR | PARAGRAPH_SEPARATOR)
}

#[test]
fn an_evaluation_shows_its_rule_only_when_it_says_more_than_the_name() {
    assert_eq!(evaluation("if(x>1)", "if(x>1)"), "in if(x>1)");
    assert_eq!(evaluation("y", "y = x+1"), "in y (y = x+1)");
}

#[test]
fn a_change_shows_its_value_and_its_rule_when_it_has_them() {
    for (value, rule, line) in [
        (None, None, "after total"),
        (Some("3.0"), None, "after total = 3.0"),
        (None, Some("if(go>0)"), "after total (if(go>0))"),
        (None, Some("total"), "after total (total)"),
        (
            Some("3.0"),
            Some("total = x"),
            "after total = 3.0 (total = x)",
        ),
    ] {
        assert_eq!(change("total", value, rule), line);
    }
}

#[test]
fn control_characters_are_written_as_their_json_escapes() {
    for character in ('\0'..='\u{2100}').filter(|character| is_control(*character)) {
        let text = format!("a{character}b");
        let line = change(&text, Some(&text), Some(&text));
        assert!(!line.contains(is_control), "{line:?}");
        let read: String = serde_json::from_str(&format!("\"{line}\"")).unwrap();
        assert_eq!(read, format!("after {text} = {text} ({text})"));
    }
    let named = "\u{8}\t\n\u{c}\r";
    let escaped = serde_json::to_string(named).unwrap();
    assert_eq!(
        evaluation(named, named),
        format!("in {}", escaped.trim_matches('"'))
    );
    assert_eq!(evaluation("\u{1b}", "\u{85}"), "in \\u001b (\\u0085)");
}

#[test]
fn all_other_characters_stay_as_they_are() {
    let text = "\"a\" \\ / ü ✓ 🌿 \u{a0}\u{200b}\u{2027}\u{202a}";
    assert_eq!(evaluation(text, text), format!("in {text}"));
}

#[test]
fn an_error_keeps_its_place_and_its_trace_when_its_value_is_replaced() {
    let place = Position::new(2, 7);
    let steps = vec![TraceStep::evaluation(
        NodeKey::variable("total"),
        "total = x".to_owned(),
    )];
    let trace = Trace {
        steps: steps.clone(),
        end: TraceEnd::Statement,
    };
    let error = Error::thrown(Value::Null)
        .at(place)
        .with_trace(trace)
        .with_thrown(Value::Bool(true));
    assert_eq!(error.to_string(), "true (line 2, column 7)");
    assert_eq!(error.trace(), steps);
}

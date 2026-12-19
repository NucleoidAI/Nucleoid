use super::*;
use nucleoid::ObjectId;

fn ran(source: &str) -> Runtime {
    let mut runtime = Runtime::new();
    runtime.run(source).unwrap();
    runtime
}

#[test]
fn an_empty_state_lists_nothing_in_either_format() {
    let runtime = Runtime::new();
    assert_eq!(Text(&runtime).to_string(), "state (0 variables, 0 classes)");
    assert_eq!(
        Json(&runtime).to_string(),
        r#"{"classes":[],"variables":[]}"#
    );
}

#[test]
fn a_single_entry_is_counted_in_the_singular() {
    let runtime = ran("class Person(this.name)\nann = Person(\"Ann\")");
    let ann = r#"{"id":"ann","name":"Ann"}"#;
    assert_eq!(
        Text(&runtime).to_string(),
        format!(
            "state (1 variable, 1 class)\n  ann = {ann}\n  class Person (1 instance)\n    ann = {ann}"
        )
    );
    assert_eq!(
        Json(&runtime).to_string(),
        format!(
            r#"{{"classes":[{{"instances":[{{"id":"ann","value":{ann}}}],"name":"Person"}}],"variables":[{{"name":"ann","value":{ann}}}]}}"#
        )
    );
}

#[test]
fn several_entries_are_counted_in_the_plural_in_their_order() {
    let runtime =
        ran("class Shape\nclass Person(this.name)\nb = 2\na = 1\nPerson(\"Bob\")\nPerson(\"Cy\")");
    let ids: Vec<&str> = runtime
        .state
        .class("Person")
        .map(|class| class.instances.iter().map(ObjectId::as_str).collect())
        .unwrap_or_default();
    let [bob, cy] = ids.as_slice() else {
        panic!("{ids:?}");
    };
    assert!(
        bob.starts_with("obj:") && cy.starts_with("obj:") && bob != cy,
        "{ids:?}"
    );
    assert_eq!(
        Text(&runtime).to_string(),
        format!(
            "state (2 variables, 2 classes)\n  b = 2.0\n  a = 1.0\n  class Shape (0 instances)\n  class Person (2 instances)\n    {bob} = {{\"id\":\"{bob}\",\"name\":\"Bob\"}}\n    {cy} = {{\"id\":\"{cy}\",\"name\":\"Cy\"}}"
        )
    );
}

#[test]
fn every_value_is_the_runtime_json_verbatim() {
    let runtime = ran(
        "tenth = 0.1 + 0.2\ntiny = 5e-324\nhuge = 1.7976931348623157e308\nzero = -0\nlist = [1, \"x\", null, true]\ntwice = x -> x * 2",
    );
    let text = Text(&runtime).to_string();
    let lines: Vec<&str> = text.lines().skip(1).collect();
    assert_eq!(
        lines,
        [
            "  tenth = 0.30000000000000004",
            "  tiny = 5e-324",
            "  huge = 1.7976931348623157e+308",
            "  zero = -0.0",
            r#"  list = [1.0,"x",null,true]"#,
            r#"  twice = "[function]""#,
        ]
    );
    let json = Json(&runtime).to_string();
    for ((name, value), line) in runtime.state.variables().zip(lines) {
        let rendered = runtime.serialize_json(value).unwrap();
        assert_eq!(line, format!("  {name} = {rendered}"));
        let entry = format!(
            "{{\"name\":{},\"value\":{rendered}}}",
            diagnostics::json_string(name)
        );
        assert!(json.contains(&entry), "{json}");
    }
}

#[test]
fn a_value_that_json_cannot_render_shows_its_error() {
    let runtime = ran(
        "class Person(this.name)\nann = Person(\"Ann\")\nbob = Person(\"Bob\")\nann.friend = bob\nbob.friend = ann",
    );
    let error = runtime
        .serialize_json(&Value::Object(ObjectId::from("ann")))
        .unwrap_err();
    let text = Text(&runtime).to_string();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines,
        [
            "state (2 variables, 1 class)".to_owned(),
            format!("  ann ({error})"),
            format!("  bob ({error})"),
            "  class Person (2 instances)".to_owned(),
            format!("    ann ({error})"),
            format!("    bob ({error})"),
        ]
    );
    let failed = format!(
        "{{\"error\":{{\"kind\":{},\"message\":{}}},",
        diagnostics::json_string(error.kind().as_str()),
        diagnostics::json_string(&error.message())
    );
    assert_eq!(
        Json(&runtime).to_string(),
        format!(
            "{{\"classes\":[{{\"instances\":[{failed}\"id\":\"ann\"}},{failed}\"id\":\"bob\"}}],\"name\":\"Person\"}}],\"variables\":[{failed}\"name\":\"ann\"}},{failed}\"name\":\"bob\"}}]}}"
        )
    );
}

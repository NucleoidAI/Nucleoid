use super::*;

#[test]
fn only_absence_uses_the_default() {
    let parameter = Parameter {
        name: "value".to_string(),
        type_name: None,
        default: Some(ParameterDefault::Number(12.0)),
        rest: false,
    };
    assert_eq!(parameter.effective_value(None), Value::Number(12.0));
    for supplied in [
        Value::Null,
        Value::Undefined,
        Value::Bool(false),
        Value::Number(0.0),
        Value::String(String::new()),
        Value::List(Vec::new()),
    ] {
        assert_eq!(parameter.effective_value(Some(supplied.clone())), supplied);
    }
    let plain = Parameter {
        default: None,
        ..parameter
    };
    assert_eq!(plain.effective_value(None), Value::Null);
}

#[test]
fn absent_default_metadata_preserves_the_accepted_ast_debug_representation() {
    let mut parameter = Parameter {
        name: "value".to_string(),
        type_name: None,
        default: None,
        rest: false,
    };
    assert_eq!(
        format!("{parameter:?}"),
        r#"Parameter { name: "value", type_name: None }"#
    );
    parameter.default = Some(ParameterDefault::Number(12.0));
    assert!(format!("{parameter:?}").contains("default: Some(Number(12.0))"));
}

#[test]
fn named_literals_are_exactly_true_false_and_nil() {
    for (name, literal) in [
        ("True", ParameterDefault::Bool(true)),
        ("False", ParameterDefault::Bool(false)),
        ("nil", ParameterDefault::Null),
    ] {
        assert_eq!(ParameterDefault::from_name(name), Some(literal), "{name}");
    }
    for name in [
        "true",
        "false",
        "null",
        "None",
        "undefined",
        "Nil",
        "NIL",
        "NULL",
        "Null",
        "nIl",
        "nul",
        "nill",
        "nils",
        "ni",
        "n",
        "none",
        "nullptr",
        "TRUE",
        "FALSE",
        "Tru",
        "Truex",
        "",
        " nil",
        "nil ",
        "$nil",
        "nil_",
        "_nil",
        "nil1",
    ] {
        assert_eq!(ParameterDefault::from_name(name), None, "{name:?}");
    }
}

#[test]
fn named_literals_give_the_values_of_their_keywords() {
    for (name, value) in [
        ("True", Value::Bool(true)),
        ("False", Value::Bool(false)),
        ("nil", Value::Null),
    ] {
        assert_eq!(
            ParameterDefault::from_name(name).map(|literal| literal.value()),
            Some(value),
            "{name}"
        );
    }
}

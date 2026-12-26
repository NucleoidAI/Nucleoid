use nucleoid::lang::ast::array;
use nucleoid::{Error, Result, Value, builtins};

#[test]
fn slices_borrow_the_bytes_at_the_resolved_start_even_when_empty() {
    let slice: fn(&str, f64, Option<f64>) -> &str = builtins::string_slice;
    let text = String::from("Aé🪁Z");
    for (start, end, expected, byte) in [
        (1.0, Some(3.0), "é🪁", 1),
        (-3.0, Some(-1.0), "é🪁", 1),
        (-1.5, None, "🪁Z", 3),
        (1.9, Some(-0.5), "é🪁", 1),
        (-0.0, Some(2.9), "Aé", 0),
        (f64::NAN, Some(1.0), "A", 0),
        (f64::NEG_INFINITY, Some(f64::INFINITY), "Aé🪁Z", 0),
        (2.0, Some(2.0), "", 3),
        (3.0, Some(1.0), "", 7),
        (-1.5, Some(f64::NAN), "", 3),
        (-100.0, Some(f64::NEG_INFINITY), "", 0),
        (100.0, Some(-1.0), "", 8),
        (f64::INFINITY, None, "", 8),
    ] {
        let view = slice(&text, start, end);
        assert_eq!(view, expected, "{start}..{end:?}");
        assert_eq!(view.as_ptr(), text[byte..].as_ptr(), "{start}..{end:?}");
    }
}

#[test]
fn a_combining_mark_and_an_empty_input_keep_their_own_boundaries() {
    let text = String::from("e\u{301}🪁");
    let mark = builtins::string_slice(&text, 1.0, Some(2.0));
    assert_eq!(mark, "\u{301}");
    assert_eq!(mark.as_ptr(), text[1..].as_ptr());

    let empty = &text[3..3];
    let view = builtins::string_slice(empty, -1.0, None);
    assert_eq!(view, "");
    assert_eq!(view.as_ptr(), empty.as_ptr());
}

#[test]
fn brackets_and_methods_keep_their_distinct_end_conversions() -> Result<()> {
    let text = "Aé🪁Z";
    let base = Value::string(text);
    for (end, bracket_result, method_result) in [
        (Value::string("-0.5"), "é🪁", "é🪁"),
        (Value::Null, "", "é🪁Z"),
        (Value::Undefined, "", "é🪁Z"),
        (Value::Number(f64::NAN), "", ""),
    ] {
        let bounds = [Value::string("1.9"), end];
        assert_eq!(
            array::slice(&base, bounds.first(), bounds.get(1)),
            Value::string(bracket_result)
        );
        for name in ["slice", "substring", "substr"] {
            assert_eq!(
                builtins::string_method(text, name, &bounds)?,
                Value::string(method_result),
                "{name} {bounds:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn the_rust_helper_registers_no_string_method() {
    assert_eq!(
        builtins::string_method("abc", "string_slice", &[]),
        Err(Error::type_error("abc.string_slice is not a function"))
    );
    assert_eq!(
        builtins::string("string_slice", &[]),
        Err(Error::type_error("String.string_slice is not a function"))
    );
}

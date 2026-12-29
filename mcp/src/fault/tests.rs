use nucleoid::Runtime;

use super::{Fault, culprit};

const CITY: &str = "class City:\n    def __init__(self, name):\n        self.name = name\n";

fn shown(code: &str) -> (String, usize, String) {
    let error = Runtime::new().run(code).expect_err(code);
    let culprit = culprit(&error, code);
    let error = culprit.as_ref().unwrap_or(&error);
    let fault = Fault::of(error, code).unwrap();
    (error.message(), fault.line, fault.source.to_owned())
}

#[test]
fn a_line_that_ends_too_early_is_the_one_shown() {
    let code = "x = 1\n\nx++\n\ny = 2";
    let error = Runtime::new().run(code).unwrap_err();
    let fault = Fault::of(&error, code).unwrap();
    assert_eq!((fault.line, fault.column, fault.source), (3, 3, "x++"));
}

#[test]
fn an_unknown_name_is_shown_where_it_stands() {
    for (code, line, source) in [
        (
            "class Task(this.days):\n    this.end = start + this.days\nTask(3)",
            2,
            "this.end = start + this.days",
        ),
        (
            "def area(w):\n    return w * height\n\narea(3)",
            2,
            "return w * height",
        ),
        (
            "x = 0\nwhile x < 9:\n    x := x + 1\n    if x > 3: break",
            4,
            "if x > 3: break",
        ),
        (
            "xs = [1, 2].map(n => n + 1)\ny = xs.length + n",
            2,
            "y = xs.length + n",
        ),
    ] {
        let (message, found, shown) = shown(code);
        assert!(message.ends_with("is not defined"), "{message}");
        assert_eq!((found, shown.as_str()), (line, source), "{code}");
    }
}

#[test]
fn a_correct_statement_is_not_blamed_for_a_later_one() {
    for (rest, message, line, source) in [
        ("x = 1\nx, x", "Unexpected ','", 5, "x, x"),
        (
            "x = 1\nif x > 3 {\n    x = 2\n}",
            "Expected ':' but found '{'",
            5,
            "if x > 3 {",
        ),
        (
            "x = 1\ny = x +\nz = 3",
            "Unexpected end of line",
            5,
            "y = x +",
        ),
    ] {
        let found = shown(&format!("{CITY}{rest}"));
        assert_eq!(found, (message.to_owned(), line, source.to_owned()));
    }
}

#[test]
fn a_faulty_statement_keeps_its_own_error() {
    let code = "x = 1\nclass City:\n    def __init__(self, 5):\n        self.name = 5\ny = 2";
    let error = Runtime::new().run(code).unwrap_err();
    assert_eq!(culprit(&error, code), None);
}

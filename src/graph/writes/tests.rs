use super::*;
use crate::lang::ast::parser::parse;

fn written(source: &str) -> (Vec<String>, Vec<String>) {
    let writes = Writes::of_statements(&parse(source).unwrap());
    let places = writes.places.iter().map(|write| match write {
        Write::Name(name) => name.clone(),
        Write::Own { class, property } => format!("${class}.{property}"),
        Write::Through { receiver, property } => format!("({receiver}).{property}"),
        Write::Anything => "*".to_owned(),
    });
    let calls = writes.calls.iter().map(|callee| match callee {
        Callee::Function(name) => name.clone(),
        Callee::Passed(name) => format!("&{name}"),
        Callee::Method(name) => format!(".{name}"),
        Callee::Static { receiver, method } => format!("{receiver}.{method}"),
    });
    (places.collect(), calls.collect())
}

fn check(rows: &[(&str, &[&str], &[&str])]) {
    for (source, places, calls) in rows {
        let (written, called) = written(source);
        assert_eq!(written, *places, "{source}");
        assert_eq!(called, *calls, "{source}");
    }
}

#[test]
fn every_statement_names_the_places_that_it_assigns() {
    check(&[
        ("a = b", &["a"], &[]),
        ("a := b", &["a"], &[]),
        ("a ??:= b", &["a"], &[]),
        ("a &&:= b", &["a"], &[]),
        ("p.v = b", &["(p).v"], &[]),
        ("p.r.v = b", &["(p.r).v"], &[]),
        ("rows[0] = b", &["rows"], &[]),
        ("p.rows[k] = b", &["(p).rows"], &[]),
        ("delete p.v", &["(p).v"], &[]),
        ("delete p", &["*"], &[]),
        ("delete rows[0]", &["*"], &[]),
        ("together:\n    a = b\n    b = a", &["a", "b"], &[]),
        (
            "if c: a = 1\nelse if d: b = 1\nelse: p.v = 1",
            &["a", "b", "(p).v"],
            &[],
        ),
        ("for v in rows: a = v", &["a"], &[]),
        ("while a < 3: a := a + 1", &["a"], &[]),
        ("try: a = 1\ncatch: b = 1", &["a", "b"], &[]),
        ("solve a in rows: a > b", &["a"], &[]),
        (
            "solve a in rows, p.v in rows: a > p.v",
            &["a", "(p).v"],
            &[],
        ),
        ("solve a in scale(b): reset(a)", &["a"], &["scale", "&b"]),
        ("maximize this.v in rows: reset(b)", &["(this).v"], &[]),
        ("minimize a in [1, 5]: a", &["a"], &[]),
        ("a = suppose:\n    b = 1\n    reset(b)", &["a"], &[]),
        ("suppose:\n    b = 1\n    reset(b)", &[], &[]),
        ("theorem known: reset(b) > 1", &[], &[]),
        (
            "when scale(c): p.v = reset(b)",
            &["(p).v"],
            &["scale", "&c", "reset", "&b"],
        ),
        ("def scale(v): return v", &["scale"], &[]),
        ("def scale(v): a = v", &["scale", "a"], &[]),
        ("class Cup(v):\n    this.v = v", &["Cup"], &[]),
        ("a = b = 1", &["a"], &[]),
        ("a = p.v = 1", &["a", "(p).v"], &[]),
        ("b\npass", &[], &[]),
    ]);
}

#[test]
fn a_call_that_one_run_may_repeat_is_marked() {
    for (source, repeats) in [
        ("a = scale(b)", false),
        ("scale(a) > 1 and reset(b)", false),
        ("(v => scale(v))(2)", false),
        ("rows.map(v => v + 1)", false),
        ("if scale(a): b = 1", false),
        ("rows.map(v => scale(v))", true),
        ("[scale(v) for v in rows]", true),
        ("any v in rows: scale(v)", true),
        ("at least 2 v in rows: scale(v)", true),
        ("any(scale(v) for v in rows)", true),
        ("any(v > 2 for v in rows)", false),
        ("for v in rows: a = scale(v)", true),
        ("while a < 3: reset(a)", true),
    ] {
        let writes = Writes::of_statements(&parse(source).unwrap());
        assert_eq!(writes.repeats, repeats, "{source}");
    }
}

#[test]
fn an_expression_names_what_its_calls_may_assign() {
    check(&[
        ("reset(a, 1)", &[], &["reset", "&a"]),
        ("a = scale(b)", &["a"], &["scale", "&b"]),
        ("p.close(b)", &[], &[".close", "&b"]),
        ("rows.push(b)", &["rows"], &[".push", "&b"]),
        ("p.rows.push(b)", &["(p).rows"], &[".push", "&b"]),
        ("Cup.clear()", &[], &["Cup.clear"]),
        ("Cup.findOrCreate({ v: 1 })", &[], &["Cup.findOrCreate"]),
        ("p.cup.clear()", &[], &[".clear"]),
        ("rows.map(v => scale(v))", &[], &[".map", "scale", "&v"]),
        ("rows.map(scale)", &[], &[".map", "&scale"]),
        ("[scale, reset][0](b)", &["*"], &["&b"]),
        (
            "a = [scale(v) for v in rows]",
            &["a"],
            &[".map", "scale", "&v"],
        ),
        ("(v => { v = 1; a = v })(2)", &["a"], &[]),
        ("x > (c ? scale(1) : 2)", &[], &["scale"]),
        ("a = scale(b) > 3 |> ways", &["a"], &[]),
        ("reset((scale(b) |> ways).length)", &[], &["reset"]),
    ]);
}

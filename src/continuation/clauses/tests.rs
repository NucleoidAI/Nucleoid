use super::super::Pending;

type Step = (bool, String);

fn steps(lines: &[&str]) -> Vec<Step> {
    let mut pending = Pending::default();
    lines
        .iter()
        .map(|line| {
            let runs = pending.accept(line).is_some();
            (runs, pending.indentation.clone())
        })
        .collect()
}

fn assert_entered_alike(entries: &[(&str, &str)]) {
    let (words, colons): (Vec<&str>, Vec<&str>) = entries.iter().copied().unzip();
    assert_eq!(steps(&words), steps(&colons), "{words:#?}\n{colons:#?}");
}

#[test]
fn then_statements_wait_exactly_where_their_colon_spelling_waits() {
    for entries in [
        &[("if x > 3 then y = 1", "if x > 3: y = 1")][..],
        &[(
            "if x > 3 then y = 1 else y = 2",
            "if x > 3: y = 1 else: y = 2",
        )],
        &[("if x > 3 then { y = 1 }", "if x > 3: { y = 1 }")],
        &[("if x > 3 then # warm", "if x > 3: # warm")],
        &[("if x > 3 then /* warm */", "if x > 3: /* warm */")],
        &[("if a then if b then", "if a: if b:")],
        &[("if a then x = 1; if b then", "if a: x = 1; if b:")],
        &[("def f(x): if x then", "def f(x): if x:")],
        &[("n = 1; if n then", "n = 1; if n:")],
        &[("{ if n then", "{ if n:")],
        &[("n = 1 if a then if b then", "n = 1 if a: if b:")],
        &[("if (if a then b else c) then", "if (a ? b : c):")],
        &[("if f([if a then b else c]) then", "if f([a ? b : c]):")],
        &[(
            "if f({k: if a then b else c}) then",
            "if f({k: a ? b : c}):",
        )],
        &[(
            "if a then { b } else if f(if a then b else c) then",
            "if a: { b } else if f(a ? b : c):",
        )],
        &[("if if a then b else c", "if a ? b : c")],
        &[("if if a then b else c:", "if a ? b : c:")],
        &[("if x = if a then b else c", "if x = a ? b : c")],
        &[("if x ? if a then b else c : d", "if x ? a ? b : c : d")],
        &[(
            "if x ? if a then b else c : d then y = 1",
            "if x ? a ? b : c : d: y = 1",
        )],
        &[("if a if b else c then y = 1", "if a if b else c: y = 1")],
        &[(
            "if a if b else c then y = if c then 1 else 2",
            "if a if b else c: y = c ? 1 : 2",
        )],
        &[
            ("if a", "if a"),
            ("    y = if b then 1 else 2", "    y = b ? 1 : 2"),
            ("else x = if b then 1 else 2", "else x = b ? 1 : 2"),
            ("    y = 2", "    y = 2"),
            ("else b", "else b"),
            ("    y = 3", "    y = 3"),
            ("", ""),
        ],
        &[
            ("def f(a, b):", "def f(a, b):"),
            (
                "    if a: y = if b then 1 else 2",
                "    if a: y = b ? 1 : 2",
            ),
            ("    else b", "    else b"),
            ("        y = 3", "        y = 3"),
            ("", ""),
        ],
        &[("n = f(1) if n then", "n = f(1) if n:")],
        &[
            ("if x > 3 then", "if x > 3:"),
            ("    y = 1", "    y = 1"),
            ("else", "else:"),
            ("    y = 2", "    y = 2"),
            ("", ""),
        ],
        &[
            ("if x > 3 then", "if x > 3:"),
            ("    y = 1", "    y = 1"),
            ("else y = 2", "else: y = 2"),
            ("", ""),
        ],
        &[
            ("if x > 3 then", "if x > 3:"),
            ("\ty = 1", "\ty = 1"),
            ("else if x > 1 then", "else if x > 1:"),
            ("\ty = 2", "\ty = 2"),
            ("elif x > 0 then", "elif x > 0:"),
            ("\ty = 3", "\ty = 3"),
            ("else", "else:"),
            ("\ty = 4", "\ty = 4"),
            ("", ""),
        ],
        &[
            ("if x > 3 then", "if x > 3:"),
            ("    if y > 3 then", "    if y > 3:"),
            ("        z = 1", "        z = 1"),
            ("    else", "    else:"),
            ("        z = 2", "        z = 2"),
            ("else", "else:"),
            ("    z = 3", "    z = 3"),
            ("", ""),
        ],
        &[
            ("if a then f(/* warm", "if a: f(/* warm"),
            ("*/ b)", "*/ b)"),
        ],
        &[("if a then b\n", "if a: b\n")],
        &[("x = 1\nif a then b\n\n", "x = 1\nif a: b\n\n")],
        &[("if a then\n    b\nelse c\n", "if a:\n    b\nelse: c\n")],
        &[
            ("function f(a, xs) {", "function f(a, xs) {"),
            ("if a then b = (1 if a", "if a: b = (1 if a"),
            ("else exactly 2 then ", "else exactly 2 then "),
            ("in xs: then > 1)", "in xs: then > 1)"),
            ("}", "}"),
        ],
        &[
            ("function f(a, xs) {", "function f(a, xs) {"),
            ("if a then g(1)", "if a: g(1)"),
            ("return (1 if a", "return (1 if a"),
            ("else exactly 2 then", "else exactly 2 then"),
            ("in xs: then > 1)", "in xs: then > 1)"),
            ("}", "}"),
        ],
        &[
            ("function f(a, b) {", "function f(a, b) {"),
            ("if a then g(1)", "if a: g(1)"),
            ("elsewhere = (1 if a", "elsewhere = (1 if a"),
            ("else b", "else b"),
            (")", ")"),
            ("}", "}"),
        ],
        &[
            ("function f(a) {", "function f(a) {"),
            ("return (", "return (1"),
            ("if a then 1", "if a"),
            ("else 2)", "else 2)"),
            ("}", "}"),
            ("", ""),
        ],
        &[
            ("function f(a, b, c) {", "function f(a, b, c) {"),
            ("if a then y = b ? (1", "if a: y = b ? (1"),
            (") : if c then", ") : c ?"),
            ("1 else 2", "1 : 2"),
            ("}", "}"),
        ],
        &[
            ("if x > 3:", "if x > 3:"),
            ("    if y > 3 then z = 1 else", "    if y > 3: z = 1 else:"),
            ("        z = 2", "        z = 2"),
            ("", ""),
        ],
    ] {
        assert_entered_alike(entries);
    }
}

#[test]
fn an_expression_beside_a_header_changes_nothing_at_the_prompt() {
    for entry in [
        ("pass if a then", "pass if a:"),
        ("if a then f(1) if c then", "if a: f(1) if c:"),
        (
            "if a then x = 1 if p else 2 else if c then",
            "if a: x = 1 if p else 2 else if c:",
        ),
        (
            "if a then x = p ? 1 : 2 else if c then",
            "if a: x = p ? 1 : 2 else if c:",
        ),
        (
            "if a then x = if p then 1 else 2 else if c then",
            "if a: x = p ? 1 : 2 else if c:",
        ),
        (
            "if a then x = if p then 1 else 2 elif c then",
            "if a: x = p ? 1 : 2 else if c:",
        ),
        (
            "if a then x = if p then 1 else 2 else",
            "if a: x = p ? 1 : 2 else:",
        ),
        (
            "if a then x = if p then 1 elif q then 2 else 3 elif c then",
            "if a: x = p ? 1 : q ? 2 : 3 else if c:",
        ),
        (
            "if a: x = if p then 1 else 2 else if c then",
            "if a: x = p ? 1 : 2 else if c:",
        ),
        (
            "if a: x = if p then 1 else 2 else if c:",
            "if a: x = p ? 1 : 2 else if c:",
        ),
        (
            "if a: x = if p then 1 else 2 else:",
            "if a: x = p ? 1 : 2 else:",
        ),
        (
            "if a then if p then x = 1 else if q then x = 2 else if c then",
            "if a: if p: x = 1 else if q: x = 2 else if c:",
        ),
        (
            "if a then x = if p then 1 else 2; if c then",
            "if a: x = p ? 1 : 2; if c:",
        ),
        ("x = if p then 1 else 2 if c then", "x = p ? 1 : 2 if c:"),
        (
            "if x ? if a then b else c : d then",
            "if x ? a ? b : c : d:",
        ),
        ("if x ? if a then b else c : d:", "if x ? a ? b : c : d:"),
        (
            "if all v in if a then xs else ys: v > 0 then",
            "if all v in a ? xs : ys: v > 0:",
        ),
        (
            "if all v in if a then xs else ys: v > 0 then x = 1",
            "if all v in a ? xs : ys: v > 0: x = 1",
        ),
        (
            "for v of if a then xs else ys: if v then",
            "for v of a ? xs : ys: if v:",
        ),
        (
            "while if a then b else c: if v then",
            "while a ? b : c: if v:",
        ),
        (
            "repeat if a then 1 else 2 as i: if v then",
            "repeat a ? 1 : 2 as i: if v:",
        ),
        ("if y |> why then", "if y |> why:"),
        (
            "if if a then b else if c then d else e",
            "if a ? b : c ? d : e",
        ),
        ("if if a then b else c {", "if a ? b : c {"),
    ] {
        let (words, colons) = entry;
        assert_eq!(steps(&[words]), steps(&[colons]), "{words}\n{colons}");
        let (words, colons) = (format!("    {words}"), format!("    {colons}"));
        assert_eq!(
            steps(&["def f(a):", &words]),
            steps(&["def f(a):", &colons]),
            "{words}\n{colons}"
        );
    }
}

#[test]
fn then_as_a_name_and_in_an_expression_opens_no_body() {
    for line in [
        "y = if x > 3 then",
        "y = (if x > 3 then",
        "f(if x > 3 then",
        "return if x > 3 then",
        "if a then y = if b then",
        "y = if a then if b then",
        "y = if a then 1 else if b then",
        "y = f(1, if a then 1 else if (b) then",
        "if a: y = 1 else",
        "if a: y = if b then 1 else 2 else",
        "y = xs.map(x => { if x > 1 then",
        "then = 4",
        "then",
        "x.then",
        "y = x.then",
    ] {
        assert_eq!(steps(&[line]), [(true, String::new())], "{line}");
    }
    for line in ["if then", "if x.then", "if all then", "if x > then"] {
        assert_eq!(steps(&[line]), [(false, "    ".to_string())], "{line}");
    }
}

#[test]
fn then_as_a_name_is_entered_like_any_other_name() {
    for lines in [
        &["if any then (b)", "    y = 1", ""][..],
        &["if all then [0]", "    y = 1", ""],
        &["if every then .total > 100", "    all then .vip = true", ""],
        &["if why then - 1", "    y = 1", ""],
        &["if o.next+ then / 2", "    y = 1", ""],
        &["if any then !in b", "    y = 1", ""],
        &["if any then not in b", "    y = 1", ""],
        &["if any then @first", "    y = 1", ""],
        &["if any then if b else c", "    y = 1", ""],
        &["x = 1\nif any then (b)\n", "    y = 1", ""],
        &["if a", "    y = 1", "else any then (b)", "    y = 2", ""],
        &["if a", "    y = `one", "if b then two, then three", "`", ""],
        &[
            "function f(a, xs) {",
            "return (1 if a",
            "else exactly 2 then",
            "in xs: then > 1)",
            "}",
        ],
        &[
            "function f(a) {",
            "return [1 if a",
            "else lambda then",
            ": 1]",
            "}",
        ],
        &[
            "function f(a, xs) {",
            "return (a.",
            "else if the then in xs: exactly 2 then",
            "in xs: then > 0 else 2)",
            "}",
        ],
        &[
            "function f(xs) {",
            "return [v for v in xs",
            "if any then in xs: then > the then",
            "in xs: then > 0]",
            "}",
            "",
        ],
        &[
            "function f(rows) {",
            "return rows.map(row => {if exactly 2 then",
            "in row: then > 1: return \"two\"",
            "return \"other\"})",
            "}",
        ],
        &[
            "function f(then, b, xs) {",
            "if at most then (1 if b else",
            "2) x in xs: x > 1: return 1",
            "return 0",
            "}",
        ],
        &[
            "function f(xs) {",
            "return xs.map(x => {",
            "if x > 1 then return 2",
            "return 3",
            "})",
            "}",
            "",
        ],
    ] {
        let renamed: Vec<String> = lines
            .iter()
            .map(|line| line.replace("then", "word"))
            .collect();
        let renamed: Vec<&str> = renamed.iter().map(String::as_str).collect();
        let entered = steps(lines);
        assert_eq!(entered, steps(&renamed), "{lines:#?}");
        assert_eq!(
            entered.iter().position(|(runs, _)| *runs),
            Some(lines.len() - 1),
            "{lines:#?}"
        );
    }
}

#[test]
fn a_whole_else_clause_after_a_then_branch_offers_no_deeper_line() {
    let after = |header: &str, alternative: &str| {
        steps(&[header, "    y = 1", alternative])
            .pop()
            .map(|(_, indentation)| indentation)
    };
    for (header, alternative, expected) in [
        ("if x > 3 then", "else f(x)", ""),
        ("if x > 3 then", "else x = if y then 1 else 2", ""),
        ("if x > 3", "else x = if y then 1 else 2", "    "),
        ("if (if x then y else z) then", "else f(x)", ""),
        ("if (if x then y else z)", "else f(x)", "    "),
        ("if x > 3 then", "else { y = 2 }", ""),
        ("if x > 3 then", "elif f(x)", "    "),
        ("if x > 3 then", "else if f(x)", "    "),
        ("if x > 3 then", "else", "    "),
        ("if x > 3:", "else f(x)", "    "),
        ("if x > 3", "else f(x)", "    "),
        ("if f(a, {then: 1})", "else f(x)", "    "),
    ] {
        assert_eq!(
            after(header, alternative).as_deref(),
            Some(expected),
            "{header} … {alternative}"
        );
    }
    for (lines, expected) in [
        (
            &[
                "if a then",
                "    if b then",
                "        y = 1",
                "    else f(x)",
                "else f(x)",
            ][..],
            &["    ", "        ", "        ", "    ", ""][..],
        ),
        (
            &["def g(a):", "    if a then y = 1", "    else f(x)"],
            &["    ", "    ", "    "],
        ),
        (
            &["if a then", "    s = \"abc", "else f(x)"],
            &["    ", "    ", "    "],
        ),
        (
            &["if a then", "    y = [1, 2]", "else f(x)"],
            &["    ", "    ", ""],
        ),
        (
            &["if a then", "    y = {b: 1}", "else f(x)"],
            &["    ", "    ", ""],
        ),
        (
            &[
                "def g(a, b):",
                "    if a then y = if b then 1 else 2",
                "    else f(x)",
            ],
            &["    ", "    ", "    "],
        ),
        (
            &[
                "def g(a, b):",
                "    b = 1",
                "    x = 1 if a then y = 1",
                "    else f(x)",
            ],
            &["    ", "    ", "    ", "    "],
        ),
        (
            &[
                "def g(a, b):",
                "    if a then y = 1",
                "    if b:",
                "        y = 2",
                "    else f(x)",
            ],
            &["    ", "    ", "        ", "        ", "        "],
        ),
    ] {
        let hints: Vec<String> = steps(lines)
            .into_iter()
            .map(|(_, indentation)| indentation)
            .collect();
        assert_eq!(hints, expected, "{lines:#?}");
    }
}

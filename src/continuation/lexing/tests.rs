use nucleoid::lang::ast::lexer::{Token, tokenize};

use super::super::Pending;
use super::accepted_tokens;

const MARK: char = '\u{2260}';

const CODE: &[&str] = &[
    "a = 1\nb = a \u{2260} 2",
    "if a \u{2260} 2:\n    b = 1",
    "if a > 2:\n    b = 1\nelif a \u{2260} 2:\n    b = 2",
    "while n \u{2260} 3:\n    n = n + 1",
    "function f(x) {\n  return x \u{2260} 2\n}",
    "def f(x):\n    return x \u{2260} 2",
    "xs.filter(x => x \u{2260} 2)",
    "$Order.open = $Order.status \u{2260} \"done\"",
    "x = (a\n  \u{2260} b)",
    "x = a \u{2260} /2/",
    "x = a \u{2260} 2 # done",
    "s = `Hello ${name}` \u{2260} t",
    "greeting = `Hello ${name}, \u{e4}\n${ \"${inner}\" }`\nflag = greeting \u{2260} \"x\"",
    "flag = f\"{a}\u{e9}\" \u{2260} b",
    "flag = \"${a} \u{fc}\" \u{2260} b",
    "flag = `${ \"${a}\" }` \u{2260} b",
    "flag = \"${ `${a}` }\" \u{2260} b",
    "flag = f\"{ `${a}` }\" \u{2260} b",
    "/* multi\nline \u{e4} */ x = a \u{2260} 2",
    "ok = /[=]/.test(s) \u{2260} b",
    "a = 1\r\nb = 2\r\nc = a \u{2260} b\r\n",
    "a = 1\rb = a \u{2260} 2",
    "if a:\n\tb = a\t\u{2260}\t2",
    "flag = \"\u{17c}\u{f3}\u{142}w \u{1f422}\" \u{2260} name",
    "# \u{1f422}\nflag = \"\u{1f422}\" \u{2260} name",
];

const TEXT: &[&str] = &[
    "s = \"a ~= b\"",
    "s = 'a ~= b'",
    "# a ~= b\nx = 1",
    "// a ~= b\nx = 1",
    "/* a ~= b */ x = 1",
    "ok = /a~=b/.test(\"a~=b\")",
    "s = \"{{x ~= 2}}\"",
    "s = \"$x ~= 2\"",
    "s = `a ~= b`",
    "s = f\"a ~= {b}\"",
    "s = \"${a} ~= ${b}\"",
];

const BESIDE: &[&str] = &[
    "\"~\" != x",
    "x = \"~=\" != y",
    "'~'!=x",
    "x != \"~\"",
    "# ~\nx != y",
    "/~/.test(s) != b",
    "`~${a}` != b",
    "x != y # ~= z",
    "\"\u{e4}~\" != x",
    "\t\"~\" != x",
    "a = \"~\"\r\nb = a != \"~=\"",
    "f\"~{a}\" != \"~=\"",
];

const INTERPOLATED: &[(&str, usize)] = &[
    ("flag = `${a \u{2260} b}`", 0),
    ("flag = f\"{a \u{2260} b}\"", 0),
    ("flag = \"${a \u{2260} b}\"", 0),
    ("flag = \"${ `${a \u{2260} b}` }\"", 0),
    ("flag = `${ \"${a \u{2260} b}\" }`", 0),
    ("flag = \"{{x}} ${a \u{2260} b}\"", 0),
    ("flag = `\u{e4}\n${a \u{2260} b}`\nnext = a \u{2260} b", 1),
];

fn spelled(template: &str, operator: &str) -> String {
    template.replace(MARK, operator)
}

fn not_equals(source: &str) -> usize {
    tokenize(source)
        .unwrap()
        .iter()
        .filter(|spanned| spanned.token == Token::NotEqual)
        .count()
}

#[test]
fn a_code_lua_inequality_is_read_by_tokenize_and_refused_where_it_stands() {
    for template in CODE {
        let lua = spelled(template, "~=");
        let bang = spelled(template, "!=");
        assert_eq!(lua.matches('~').count(), 1, "{lua:?}");
        assert_eq!(not_equals(&lua), 1, "{lua:?}");
        let read = tokenize(&lua).unwrap();
        assert_eq!(read, tokenize(&bang).unwrap(), "{lua:?}");
        assert_eq!(accepted_tokens(&lua), None, "{lua:?}");
        assert_eq!(accepted_tokens(&bang), Some(read), "{bang:?}");
    }
}

#[test]
fn a_lua_inequality_inside_an_interpolation_stays_in_its_template_token() {
    for &(template, outside) in INTERPOLATED {
        let lua = spelled(template, "~=");
        let bang = spelled(template, "!=");
        let read = tokenize(&lua).unwrap();
        let twin = tokenize(&bang).unwrap();
        assert_eq!(not_equals(&lua), outside, "{lua:?}");
        assert_eq!(not_equals(&bang), outside, "{bang:?}");
        assert_eq!(read.len(), twin.len(), "{lua:?}");
        let expected = (outside == 0).then_some(read);
        assert_eq!(accepted_tokens(&lua), expected, "{lua:?}");
        assert_eq!(accepted_tokens(&bang), Some(twin), "{bang:?}");
    }
}

#[test]
fn a_lua_inequality_in_text_keeps_every_token() {
    for source in TEXT {
        let tokens = tokenize(source).unwrap();
        assert_eq!(not_equals(source), 0, "{source:?}");
        assert_eq!(accepted_tokens(source), Some(tokens), "{source:?}");
    }
}

#[test]
fn an_inequality_beside_a_tilde_in_text_is_never_refused() {
    for source in BESIDE {
        let tokens = tokenize(source).unwrap();
        assert!(not_equals(source) > 0, "{source:?}");
        assert_eq!(accepted_tokens(source), Some(tokens), "{source:?}");
    }
}

#[test]
fn a_source_without_a_code_alias_has_exactly_the_tokens_of_tokenize() {
    for source in [
        "x = 1",
        "s = \"a ~= b\"",
        "x = \"open",
        "x = 1 /* open",
        "t = `open",
        "s = \"a ~= b\"\nx = \"open",
        "# a ~= b\nx = 'open",
    ] {
        assert_eq!(accepted_tokens(source), tokenize(source).ok(), "{source:?}");
    }
}

fn steps(lines: &[String], spelling: &str) -> Vec<(Option<String>, String)> {
    let mut pending = Pending::default();
    lines
        .iter()
        .map(|line| {
            let submitted = pending
                .accept(line)
                .map(|text| text.replace(spelling, "~="));
            (submitted, pending.indentation.clone())
        })
        .collect()
}

#[test]
fn typed_lines_holding_the_alias_in_lines_bodies_and_text_step_as_their_twins() {
    for session in [
        &["b = a \u{2260} 2"][..],
        &["if open \u{2260} true: flag = 1"],
        &["if a > 0:", "    b = a \u{2260} 1", ""],
        &["def f(x):", "    return x \u{2260} 2", ""],
        &[
            "function f(x) {",
            "  s = \"a \u{2260} b\"",
            "  return x",
            "}",
        ],
        &["s = \"\"\"", "a \u{2260} b", "\"\"\"", ""],
        &["t = `", "${a \u{2260} b}", "`"],
        &["/*", "a \u{2260} b", "*/", "x = 1"],
    ] {
        let lua: Vec<String> = session.iter().map(|line| spelled(line, "~=")).collect();
        let bang: Vec<String> = session.iter().map(|line| spelled(line, "!=")).collect();
        assert_eq!(steps(&lua, "~="), steps(&bang, "!="), "{lua:#?}");
    }
}

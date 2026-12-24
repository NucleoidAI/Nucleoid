use super::*;

fn tokens(source: &str) -> Vec<Token> {
    tokenize(source)
        .unwrap()
        .into_iter()
        .map(|spanned| spanned.token)
        .collect()
}

#[test]
fn a_name_is_one_word_with_nothing_around_it() {
    for name in ["a", "_", "Ab_9", "__", "is", "every", "nil"] {
        assert!(spells_name(name), "{name}");
    }
    for text in [
        "", " ", "a ", " a", "a\n", "\na", "a;", "a b", "a.b", "9", "9a", "é", "aé", "$a", "@a",
        "a#", "a//", "a/**/", "'a'", "\"", "(a", "if", "None",
    ] {
        assert!(!spells_name(text), "{text:?}");
    }
}

#[test]
fn compound_operators_are_single_tokens_with_exact_descriptions() {
    for (symbol, operator) in [
        ("+=", Token::PlusAssign),
        ("-=", Token::MinusAssign),
        ("*=", Token::StarAssign),
        ("**=", Token::StarStarAssign),
        ("/=", Token::SlashAssign),
        ("%=", Token::PercentAssign),
        ("&&=", Token::AndAndAssign),
        ("||=", Token::OrOrAssign),
    ] {
        let source = format!("value{symbol}-2");
        let spanned = tokenize(&source).unwrap();
        assert_eq!(operator.describe(), format!("'{symbol}'"));
        assert_eq!(spanned[1].position, Position::new(1, 6));
        assert_eq!(
            tokens(&source),
            [
                Token::Identifier("value".into()),
                operator,
                Token::Minus,
                Token::Number(2.0),
                Token::Eof,
            ],
            "{source}"
        );
        assert_eq!(
            spanned
                .iter()
                .filter(|spanned| spanned.token != Token::Eof)
                .count(),
            4
        );
    }
}

#[test]
fn compound_longest_match_keeps_adjacent_signs_and_old_operators() {
    assert_eq!(
        tokens("a+=+1; b-=-2; c*=-3"),
        [
            Token::Identifier("a".into()),
            Token::PlusAssign,
            Token::Plus,
            Token::Number(1.0),
            Token::Semicolon,
            Token::Identifier("b".into()),
            Token::MinusAssign,
            Token::Minus,
            Token::Number(2.0),
            Token::Semicolon,
            Token::Identifier("c".into()),
            Token::StarAssign,
            Token::Minus,
            Token::Number(3.0),
            Token::Eof,
        ]
    );
    assert_eq!(
        tokens("a + = b"),
        [
            Token::Identifier("a".into()),
            Token::Plus,
            Token::Assign,
            Token::Identifier("b".into()),
            Token::Eof,
        ]
    );
    assert_eq!(
        tokens("a==b; a===b; a!=b; a!==b; x=>x"),
        [
            Token::Identifier("a".into()),
            Token::Equal,
            Token::Identifier("b".into()),
            Token::Semicolon,
            Token::Identifier("a".into()),
            Token::StrictEqual,
            Token::Identifier("b".into()),
            Token::Semicolon,
            Token::Identifier("a".into()),
            Token::NotEqual,
            Token::Identifier("b".into()),
            Token::Semicolon,
            Token::Identifier("a".into()),
            Token::StrictNotEqual,
            Token::Identifier("b".into()),
            Token::Semicolon,
            Token::Identifier("x".into()),
            Token::Arrow,
            Token::Identifier("x".into()),
            Token::Eof,
        ]
    );
}

#[test]
fn logical_compounds_keep_symbol_word_and_separated_operators_distinct() {
    assert_eq!(
        tokens("a&&=!b; c||=+2; d&&=-3"),
        [
            Token::Identifier("a".into()),
            Token::AndAndAssign,
            Token::Bang,
            Token::Identifier("b".into()),
            Token::Semicolon,
            Token::Identifier("c".into()),
            Token::OrOrAssign,
            Token::Plus,
            Token::Number(2.0),
            Token::Semicolon,
            Token::Identifier("d".into()),
            Token::AndAndAssign,
            Token::Minus,
            Token::Number(3.0),
            Token::Eof,
        ]
    );
    for (symbol, token) in [
        ("&&", Token::AndAnd),
        ("||", Token::OrOr),
        ("and", Token::Keyword(Keyword::And)),
        ("or", Token::Keyword(Keyword::Or)),
    ] {
        assert_eq!(
            tokens(&format!("a {symbol} b")),
            [
                Token::Identifier("a".into()),
                token.clone(),
                Token::Identifier("b".into()),
                Token::Eof,
            ]
        );
        assert_eq!(
            tokens(&format!("a {symbol} = b")),
            [
                Token::Identifier("a".into()),
                token,
                Token::Assign,
                Token::Identifier("b".into()),
                Token::Eof,
            ]
        );
    }
    let spanned = tokenize("first &&= 1\nsecond ||= 2").unwrap();
    assert_eq!(spanned[1].token, Token::AndAndAssign);
    assert_eq!(spanned[1].position, Position::new(1, 7));
    assert_eq!(spanned[5].token, Token::OrOrAssign);
    assert_eq!(spanned[5].position, Position::new(2, 8));
}

#[test]
fn slash_assign_preserves_division_and_regex_contexts() {
    assert_eq!(
        tokens("amount/=2/3"),
        [
            Token::Identifier("amount".into()),
            Token::SlashAssign,
            Token::Number(2.0),
            Token::Slash,
            Token::Number(3.0),
            Token::Eof,
        ]
    );
    assert_eq!(
        tokens("(amount)/=2"),
        [
            Token::LeftParen,
            Token::Identifier("amount".into()),
            Token::RightParen,
            Token::SlashAssign,
            Token::Number(2.0),
            Token::Eof,
        ]
    );
    for (literal, pattern) in [
        ("/=/", "="),
        ("/==/i", "=="),
        (r"/=\/x/", r"=\/x"),
        ("/[=/]+/", "[=/]+"),
        ("/abc/", "abc"),
        ("/&&=/", "&&="),
        ("/[|&=]+/", "[|&=]+"),
    ] {
        for prefix in ["", "\n", "# preceding comment\n"] {
            let source = format!("{prefix}{literal}");
            assert_eq!(
                tokens(&source),
                [Token::Regex(pattern.into()), Token::Eof],
                "{source}"
            );
        }
        let source = format!("{literal}/2");
        assert_eq!(
            tokens(&source),
            [
                Token::Regex(pattern.into()),
                Token::Slash,
                Token::Number(2.0),
                Token::Eof,
            ],
            "{source}"
        );
        for assignment in ["=", "+=", "-=", "*=", "**=", "/=", "%=", "&&=", "||="] {
            let source = format!("pattern {assignment} {literal}");
            let tokenized = tokens(&source);
            assert_eq!(tokenized[2], Token::Regex(pattern.into()), "{source}");
            assert_eq!(tokenized.len(), 4, "{source}");
        }
    }

    let spanned = tokenize("pattern = /=/i\namount /= 2").unwrap();
    assert_eq!(spanned[2].token, Token::Regex("=".into()));
    assert_eq!(spanned[2].position, Position::new(1, 11));
    assert_eq!(spanned[5].token, Token::SlashAssign);
    assert_eq!(spanned[5].position, Position::new(2, 8));
}

#[test]
fn thin_arrows_are_single_adjacent_tokens_named_as_written() {
    let identifier = |name: &str| Token::Identifier(name.into());
    assert_eq!(Token::ThinArrow.describe(), "'->'");
    assert_eq!(Token::Arrow.describe(), "'=>'");
    assert!(Token::ThinArrow.is_arrow() && Token::Arrow.is_arrow());
    assert!(!Token::Minus.is_arrow() && !Token::Greater.is_arrow());
    for (source, mut expected) in [
        (
            "x->x",
            vec![identifier("x"), Token::ThinArrow, identifier("x")],
        ),
        (
            "x - > y",
            vec![
                identifier("x"),
                Token::Minus,
                Token::Greater,
                identifier("y"),
            ],
        ),
        (
            "x-->y",
            vec![
                identifier("x"),
                Token::Minus,
                Token::ThinArrow,
                identifier("y"),
            ],
        ),
        (
            "a-=>b",
            vec![
                identifier("a"),
                Token::MinusAssign,
                Token::Greater,
                identifier("b"),
            ],
        ),
        (
            "a->=b",
            vec![
                identifier("a"),
                Token::ThinArrow,
                Token::Assign,
                identifier("b"),
            ],
        ),
        (
            "a>-1",
            vec![
                identifier("a"),
                Token::Greater,
                Token::Minus,
                Token::Number(1.0),
            ],
        ),
        (
            "x => y",
            vec![identifier("x"), Token::Arrow, identifier("y")],
        ),
        (
            "x -> /a->b/",
            vec![
                identifier("x"),
                Token::ThinArrow,
                Token::Regex("a->b".into()),
            ],
        ),
        ("\"a->b\"", vec![Token::Str("a->b".into())]),
        ("'a->b'", vec![Token::Str("a->b".into())]),
        ("`a->${b}`", vec![Token::Template("a->${b}".into())]),
        ("x # a->b", vec![identifier("x")]),
    ] {
        expected.push(Token::Eof);
        assert_eq!(tokens(source), expected, "{source}");
    }
    let spanned = tokenize("f = value ->\n    value").unwrap();
    assert_eq!(spanned[3].token, Token::ThinArrow);
    assert_eq!(spanned[3].position, Position::new(1, 11));
}

#[test]
fn question_marks_are_single_tokens_and_keep_literal_text() {
    let identifier = |name: &str| Token::Identifier(name.into());
    assert_eq!(Token::Question.describe(), "'?'");
    for (source, mut expected) in [
        (
            "a?b:c",
            vec![
                identifier("a"),
                Token::Question,
                identifier("b"),
                Token::Colon,
                identifier("c"),
            ],
        ),
        (
            "a ?? b",
            vec![identifier("a"), Token::QuestionQuestion, identifier("b")],
        ),
        (
            "a ? ? b",
            vec![
                identifier("a"),
                Token::Question,
                Token::Question,
                identifier("b"),
            ],
        ),
        (
            "a?.b",
            vec![
                identifier("a"),
                Token::Question,
                Token::Dot,
                identifier("b"),
            ],
        ),
        (
            "a?.5:1",
            vec![
                identifier("a"),
                Token::Question,
                Token::Number(0.5),
                Token::Colon,
                Token::Number(1.0),
            ],
        ),
        (
            "a ?: b",
            vec![
                identifier("a"),
                Token::Question,
                Token::Colon,
                identifier("b"),
            ],
        ),
        (
            "c ? /a?/ : /b/",
            vec![
                identifier("c"),
                Token::Question,
                Token::Regex("a?".into()),
                Token::Colon,
                Token::Regex("b".into()),
            ],
        ),
        ("\"why?\"", vec![Token::Str("why?".into())]),
        ("'why?'", vec![Token::Str("why?".into())]),
        ("`why? ${a}`", vec![Token::Template("why? ${a}".into())]),
        ("/colou?r/", vec![Token::Regex("colou?r".into())]),
        ("x # why?", vec![identifier("x")]),
    ] {
        expected.push(Token::Eof);
        assert_eq!(tokens(source), expected, "{source}");
    }
    let spanned = tokenize("x = c ? 1 : 2").unwrap();
    assert_eq!(spanned[3].token, Token::Question);
    assert_eq!(spanned[3].position, Position::new(1, 7));
    assert_eq!(
        tokens("a ? b / 2 : c"),
        [
            identifier("a"),
            Token::Question,
            identifier("b"),
            Token::Slash,
            Token::Number(2.0),
            Token::Colon,
            identifier("c"),
            Token::Eof,
        ]
    );
}

#[test]
fn double_question_marks_are_one_token_outside_literal_text() {
    let identifier = |name: &str| Token::Identifier(name.into());
    assert_eq!(Token::QuestionQuestion.describe(), "'??'");
    for (source, mut expected) in [
        (
            "a??b",
            vec![identifier("a"), Token::QuestionQuestion, identifier("b")],
        ),
        (
            "a ??? b",
            vec![
                identifier("a"),
                Token::QuestionQuestion,
                Token::Question,
                identifier("b"),
            ],
        ),
        (
            "a ?? ? b",
            vec![
                identifier("a"),
                Token::QuestionQuestion,
                Token::Question,
                identifier("b"),
            ],
        ),
        (
            "a????b",
            vec![
                identifier("a"),
                Token::QuestionQuestion,
                Token::QuestionQuestion,
                identifier("b"),
            ],
        ),
        (
            "a??.5",
            vec![identifier("a"), Token::QuestionQuestion, Token::Number(0.5)],
        ),
        (
            "a ?? /b?/",
            vec![
                identifier("a"),
                Token::QuestionQuestion,
                Token::Regex("b?".into()),
            ],
        ),
        (
            "a ??= b",
            vec![
                identifier("a"),
                Token::QuestionQuestion,
                Token::Assign,
                identifier("b"),
            ],
        ),
        (
            "c ? a ?? b : d",
            vec![
                identifier("c"),
                Token::Question,
                identifier("a"),
                Token::QuestionQuestion,
                identifier("b"),
                Token::Colon,
                identifier("d"),
            ],
        ),
        ("\"why??\"", vec![Token::Str("why??".into())]),
        ("'why??'", vec![Token::Str("why??".into())]),
        (
            "`why?? ${a ?? b}`",
            vec![Token::Template("why?? ${a ?? b}".into())],
        ),
        ("/colou??r/", vec![Token::Regex("colou??r".into())]),
        ("x # a ?? b", vec![identifier("x")]),
    ] {
        expected.push(Token::Eof);
        assert_eq!(tokens(source), expected, "{source}");
    }
    let spanned = tokenize("x = a ?? b").unwrap();
    assert_eq!(spanned[3].token, Token::QuestionQuestion);
    assert_eq!(spanned[3].position, Position::new(1, 7));
    assert_eq!(spanned[4].position, Position::new(1, 10));
}

#[test]
fn double_stars_are_single_tokens_outside_literal_text() {
    let identifier = |name: &str| Token::Identifier(name.into());
    assert_eq!(Token::StarStar.describe(), "'**'");
    assert_eq!(Token::StarStarAssign.describe(), "'**='");
    for (source, mut expected) in [
        (
            "a**b",
            vec![identifier("a"), Token::StarStar, identifier("b")],
        ),
        (
            "a * * b",
            vec![identifier("a"), Token::Star, Token::Star, identifier("b")],
        ),
        (
            "a***b",
            vec![
                identifier("a"),
                Token::StarStar,
                Token::Star,
                identifier("b"),
            ],
        ),
        (
            "a****b",
            vec![
                identifier("a"),
                Token::StarStar,
                Token::StarStar,
                identifier("b"),
            ],
        ),
        (
            "a**=b",
            vec![identifier("a"), Token::StarStarAssign, identifier("b")],
        ),
        (
            "a* *=b",
            vec![
                identifier("a"),
                Token::Star,
                Token::StarAssign,
                identifier("b"),
            ],
        ),
        (
            "a ** = b",
            vec![
                identifier("a"),
                Token::StarStar,
                Token::Assign,
                identifier("b"),
            ],
        ),
        (
            "a**==b",
            vec![
                identifier("a"),
                Token::StarStarAssign,
                Token::Assign,
                identifier("b"),
            ],
        ),
        (
            "a***=b",
            vec![
                identifier("a"),
                Token::StarStar,
                Token::StarAssign,
                identifier("b"),
            ],
        ),
        (
            "a*=*b",
            vec![
                identifier("a"),
                Token::StarAssign,
                Token::Star,
                identifier("b"),
            ],
        ),
        (
            "2**-1",
            vec![
                Token::Number(2.0),
                Token::StarStar,
                Token::Minus,
                Token::Number(1.0),
            ],
        ),
        (
            "a**.5",
            vec![identifier("a"), Token::StarStar, Token::Number(0.5)],
        ),
        (
            "a ** /x**y/",
            vec![
                identifier("a"),
                Token::StarStar,
                Token::Regex("x**y".into()),
            ],
        ),
        (
            "a **= /=/",
            vec![
                identifier("a"),
                Token::StarStarAssign,
                Token::Regex("=".into()),
            ],
        ),
        (
            "a ** b / 2",
            vec![
                identifier("a"),
                Token::StarStar,
                identifier("b"),
                Token::Slash,
                Token::Number(2.0),
            ],
        ),
        ("/x**y/", vec![Token::Regex("x**y".into())]),
        ("/a**/i", vec![Token::Regex("a**".into())]),
        ("\"2**8\"", vec![Token::Str("2**8".into())]),
        ("'**='", vec![Token::Str("**=".into())]),
        (
            "`2**${a ** b}`",
            vec![Token::Template("2**${a ** b}".into())],
        ),
        ("x # a ** b", vec![identifier("x")]),
    ] {
        expected.push(Token::Eof);
        assert_eq!(tokens(source), expected, "{source}");
    }
    let spanned = tokenize("x = a ** b\nx **= 2").unwrap();
    assert_eq!(spanned[3].token, Token::StarStar);
    assert_eq!(spanned[3].position, Position::new(1, 7));
    assert_eq!(spanned[7].token, Token::StarStarAssign);
    assert_eq!(spanned[7].position, Position::new(2, 3));
}

#[test]
fn colon_assign_is_one_adjacent_token_outside_literal_text() {
    let identifier = |name: &str| Token::Identifier(name.into());
    assert_eq!(Token::ColonAssign.describe(), "':='");
    for (source, mut expected) in [
        (
            "x:=1",
            vec![identifier("x"), Token::ColonAssign, Token::Number(1.0)],
        ),
        (
            "x := 1",
            vec![identifier("x"), Token::ColonAssign, Token::Number(1.0)],
        ),
        (
            "x : = 1",
            vec![
                identifier("x"),
                Token::Colon,
                Token::Assign,
                Token::Number(1.0),
            ],
        ),
        (
            "x: =1",
            vec![
                identifier("x"),
                Token::Colon,
                Token::Assign,
                Token::Number(1.0),
            ],
        ),
        (
            "x :== 1",
            vec![
                identifier("x"),
                Token::ColonAssign,
                Token::Assign,
                Token::Number(1.0),
            ],
        ),
        (
            "x :=> 1",
            vec![
                identifier("x"),
                Token::ColonAssign,
                Token::Greater,
                Token::Number(1.0),
            ],
        ),
        (
            "x ::= 1",
            vec![
                identifier("x"),
                Token::Colon,
                Token::ColonAssign,
                Token::Number(1.0),
            ],
        ),
        (
            "x ?:= 1",
            vec![
                identifier("x"),
                Token::Question,
                Token::ColonAssign,
                Token::Number(1.0),
            ],
        ),
        (
            "x := -1",
            vec![
                identifier("x"),
                Token::ColonAssign,
                Token::Minus,
                Token::Number(1.0),
            ],
        ),
        (
            "x := /=/",
            vec![
                identifier("x"),
                Token::ColonAssign,
                Token::Regex("=".into()),
            ],
        ),
        (
            "a ? b : c",
            vec![
                identifier("a"),
                Token::Question,
                identifier("b"),
                Token::Colon,
                identifier("c"),
            ],
        ),
        (
            "xs[1:2]",
            vec![
                identifier("xs"),
                Token::LeftBracket,
                Token::Number(1.0),
                Token::Colon,
                Token::Number(2.0),
                Token::RightBracket,
            ],
        ),
        ("\"a:=b\"", vec![Token::Str("a:=b".into())]),
        ("'a:=b'", vec![Token::Str("a:=b".into())]),
        ("`${x:=2}`", vec![Token::Template("${x:=2}".into())]),
        ("/a:=b/", vec![Token::Regex("a:=b".into())]),
        ("x # a := b", vec![identifier("x")]),
    ] {
        expected.push(Token::Eof);
        assert_eq!(tokens(source), expected, "{source}");
    }
    let spanned = tokenize("stock := 5\nstock = 6").unwrap();
    assert_eq!(spanned[1].token, Token::ColonAssign);
    assert_eq!(spanned[1].position, Position::new(1, 7));
    assert_eq!(spanned[5].token, Token::Assign);
    assert_eq!(spanned[5].position, Position::new(2, 7));
    assert_eq!(
        spanned
            .iter()
            .filter(|spanned| spanned.token != Token::Eof)
            .count(),
        7
    );
}

#[test]
fn dot_assign_is_one_adjacent_token_outside_dot_runs_and_literal_text() {
    let identifier = |name: &str| Token::Identifier(name.into());
    assert_eq!(Token::DotAssign.describe(), "'.='");
    for (source, mut expected) in [
        (
            "x.=y",
            vec![identifier("x"), Token::DotAssign, identifier("y")],
        ),
        (
            "x .= y",
            vec![identifier("x"), Token::DotAssign, identifier("y")],
        ),
        (
            "x . = y",
            vec![identifier("x"), Token::Dot, Token::Assign, identifier("y")],
        ),
        (
            "x.==y",
            vec![
                identifier("x"),
                Token::DotAssign,
                Token::Assign,
                identifier("y"),
            ],
        ),
        (
            "x.===y",
            vec![
                identifier("x"),
                Token::DotAssign,
                Token::Equal,
                identifier("y"),
            ],
        ),
        (
            "x.=>y",
            vec![
                identifier("x"),
                Token::DotAssign,
                Token::Greater,
                identifier("y"),
            ],
        ),
        (
            "1.=2",
            vec![Token::Number(1.0), Token::DotAssign, Token::Number(2.0)],
        ),
        (
            "x.=.5",
            vec![identifier("x"), Token::DotAssign, Token::Number(0.5)],
        ),
        (
            "0..=3",
            vec![
                Token::Number(0.0),
                Token::Dot,
                Token::Dot,
                Token::Assign,
                Token::Number(3.0),
            ],
        ),
        (
            "0..==3",
            vec![
                Token::Number(0.0),
                Token::Dot,
                Token::Dot,
                Token::Equal,
                Token::Number(3.0),
            ],
        ),
        (
            "0..=>3",
            vec![
                Token::Number(0.0),
                Token::Dot,
                Token::Dot,
                Token::Arrow,
                Token::Number(3.0),
            ],
        ),
        (
            "0...=3",
            vec![
                Token::Number(0.0),
                Token::Dot,
                Token::Dot,
                Token::Dot,
                Token::Assign,
                Token::Number(3.0),
            ],
        ),
        (
            "...xs",
            vec![Token::Dot, Token::Dot, Token::Dot, identifier("xs")],
        ),
        (
            "x .= /=/",
            vec![identifier("x"), Token::DotAssign, Token::Regex("=".into())],
        ),
        ("\"a.=b\"", vec![Token::Str("a.=b".into())]),
        ("'a.=b'", vec![Token::Str("a.=b".into())]),
        ("/a.=b/", vec![Token::Regex("a.=b".into())]),
        ("`${x.=2}`", vec![Token::Template("${x.=2}".into())]),
        ("x # a.=b", vec![identifier("x")]),
        ("x /* a.=b */", vec![identifier("x")]),
    ] {
        expected.push(Token::Eof);
        assert_eq!(tokens(source), expected, "{source}");
    }
    let spanned = tokenize("name .= trim()\nname = 1").unwrap();
    assert_eq!(spanned[1].token, Token::DotAssign);
    assert_eq!(spanned[1].position, Position::new(1, 6));
    assert_eq!(spanned[2].position, Position::new(1, 9));
    assert_eq!(spanned[7].token, Token::Assign);
    assert_eq!(spanned[7].position, Position::new(2, 6));
    assert_eq!(
        spanned
            .iter()
            .filter(|spanned| spanned.token != Token::Eof)
            .count(),
        9
    );
}

#[test]
fn f_strings_and_string_templates_keep_raw_text_and_string_boundaries() {
    let identifier = |name: &str| Token::Identifier(name.into());
    for (source, mut expected) in [
        ("f\"a{b}\"", vec![Token::FString("a{b}".into())]),
        ("F'a\\'{b}'", vec![Token::FString("a\\'{b}".into())]),
        ("f \"a\"", vec![identifier("f"), Token::Str("a".into())]),
        (
            "of\"a\"",
            vec![Token::Keyword(Keyword::Of), Token::Str("a".into())],
        ),
        ("\"a$b\"", vec![Token::StringTemplate("a$b".into())]),
        ("'${b}'", vec![Token::StringTemplate("${b}".into())]),
        ("\"\\$b $5 $\"", vec![Token::Str("$b $5 $".into())]),
        ("`$b`", vec![Token::Template("$b".into())]),
    ] {
        expected.push(Token::Eof);
        assert_eq!(tokens(source), expected, "{source}");
    }
    assert_eq!(
        tokens("\"$b\" / 2"),
        [
            Token::StringTemplate("$b".into()),
            Token::Slash,
            Token::Number(2.0),
            Token::Eof,
        ]
    );
    let spanned = tokenize("x = f\"{y}\"").unwrap();
    assert_eq!(spanned[2].position, Position::new(1, 5));
}

fn brace_texts() -> Vec<String> {
    let pieces = [
        "{",
        "}",
        "{ ",
        " }",
        "(",
        ")",
        "[",
        "]",
        "\n",
        "\"",
        "'",
        "`",
        "/",
        "/x/",
        "#",
        "//",
        "/*",
        "*/",
        "@",
        "1",
        "1.5",
        "a",
        " ",
        "\\",
        "$",
        ",",
        ":",
        "x.y",
        "{a}",
        "{\"k\": 1}",
        "\n/",
        "a\n/",
        "@\n1",
        "é",
        "f\"",
        "==",
    ];
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut texts = Vec::new();
    for length in [8, 24, 60, 160] {
        for _ in 0..150 {
            let mut text = String::new();
            for _ in 0..length {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let index = usize::try_from(seed % 36).unwrap();
                text.push_str(pieces[index]);
            }
            texts.push(text);
        }
    }
    texts
}

fn whole_scan(rest: &str) -> Option<Extent> {
    let end = interpolation_end(rest).ok()??;
    let group = rest.get(..end).unwrap();
    let scan = scan_until(group, &Lines::new(group), Input::Whole, |_, _| false).unwrap();
    let tokens = scan
        .scanned
        .iter()
        .filter(|scanned| scanned.token != Token::Newline)
        .count();
    Some(Extent { end, tokens })
}

fn within(whole: Option<Extent>, bytes: usize, tokens: usize) -> Option<Extent> {
    whole.filter(|extent| extent.end < bytes && extent.tokens <= tokens)
}

fn texts_with_tails() -> Vec<String> {
    let far = "x".repeat(1_100);
    let tails = [
        String::new(),
        " x".to_owned(),
        far.clone(),
        format!("{far} /"),
        format!("{far}\n}}"),
        " / ".to_owned(),
        "\\/".to_owned(),
        format!("]{far}/"),
        format!("[{far}]/"),
    ];
    brace_texts()
        .into_iter()
        .enumerate()
        .map(|(index, text)| format!("{text}{text}{}", tails[index % tails.len()]))
        .collect()
}

#[test]
fn brace_extents_read_as_an_f_string_finds_its_closing_brace() {
    let (mut compared, mut read) = (0, 0);
    for raw in texts_with_tails() {
        let mut slashes = Slashes::default();
        for (left, _) in raw.match_indices('{') {
            let whole = whole_scan(raw.get(left + 1..).unwrap());
            for tokens in [2, 8, 32] {
                let extent = brace_extent(&raw, left + 1, 1_000, tokens, &mut slashes);
                assert_eq!(extent, within(whole, 1_000, tokens), "{raw:?} at {left}");
                compared += 1;
                read += usize::from(extent.is_some());
            }
        }
    }
    assert!(compared > 20_000, "{compared}");
    assert!(read > 5_000, "{read}");
}

#[test]
fn window_scans_tokenize_as_whole_scans_do() {
    let tokens_of = |scan: Result<Scan>| {
        scan.map(|scan| {
            scan.scanned
                .into_iter()
                .map(|scanned| scanned.token)
                .collect::<Vec<_>>()
        })
        .ok()
    };
    let mut compared = 0;
    for raw in texts_with_tails().into_iter().skip(150).take(300) {
        let mut slashes = Slashes::default();
        for (slash, _) in raw.match_indices('/').step_by(3) {
            let base = (0..=slash.saturating_sub(3))
                .rev()
                .find(|&base| raw.is_char_boundary(base))
                .unwrap();
            let rest = raw.get(base..).unwrap();
            let lines = Lines::new(rest);
            let whole = tokens_of(scan_until(rest, &lines, Input::Whole, |_, _| false));
            let window = Input::Window(Window {
                raw: &raw,
                base,
                slashes: &mut slashes,
            });
            let windowed = tokens_of(scan_until(rest, &lines, window, |_, _| false));
            assert_eq!(windowed, whole, "{raw:?} from {base}");
            compared += 1;
        }
    }
    assert!(compared > 1_000, "{compared}");
}

#[test]
fn the_first_window_decides_as_the_whole_window_does() {
    for text in brace_texts() {
        let long = text.repeat(8);
        let mut slashes = Slashes::default();
        for (left, _) in long.match_indices('{') {
            let rest = long.get(left + 1..).unwrap();
            for tokens in [2, 8, 32] {
                let whole = match extent_within(
                    &long,
                    left + 1,
                    rough_window(rest, 1_000),
                    tokens,
                    &mut slashes,
                ) {
                    Found::Closed(extent) => Some(extent),
                    Found::Open | Found::Unread => None,
                };
                assert_eq!(
                    brace_extent(&long, left + 1, 1_000, tokens, &mut slashes),
                    whole,
                    "{rest:?}"
                );
            }
        }
    }
}

#[test]
fn text_past_the_window_changes_a_brace_s_extent_only_through_a_slash() {
    let mut compared = 0;
    for text in brace_texts() {
        let long = text.repeat(12);
        for (left, _) in long.match_indices('{') {
            let rest = long.get(left + 1..).unwrap();
            let (window, cut) = rough_window(rest, 1_000);
            if cut == Cut::Whole || window.len() != 1_000 {
                continue;
            }
            let read = |tail: &str| {
                let changed = format!("{{{window}{tail}{tail}");
                brace_extent(&changed, 1, 1_000, 32, &mut Slashes::default())
            };
            let found = read("}");
            for tail in ["\"", "\n}", "*/", " a }", "\u{e9}", "[", "\\"] {
                assert_eq!(read(tail), found, "{rest:?}");
                compared += 1;
            }
        }
    }
    assert!(compared > 2_000, "{compared}");
}

#[test]
fn shared_frames_read_as_an_f_string_finds_its_closing_brace() {
    let (mut compared, mut closed, mut beyond) = (0, 0, 0);
    for raw in texts_with_tails() {
        let mut slashes = Slashes::default();
        for (root, _) in raw.match_indices('{').take(4) {
            for bytes in [usize::MAX, 1_000, 40] {
                let frames = brace_frames(&raw, root, bytes, &mut slashes);
                assert!(frames.end <= raw.len(), "{raw:?} from {root}");
                for (left, frame) in frames.found {
                    let whole = whole_scan(raw.get(left + 1..).unwrap());
                    match frame {
                        Frame::Closed(extent) => {
                            assert_eq!(Some(extent), whole, "{raw:?} at {left} from {root}");
                            closed += 1;
                        }
                        Frame::Open => {
                            assert_eq!(frames.end, raw.len(), "{raw:?} from {root}");
                            assert_eq!(whole, None, "{raw:?} at {left} from {root}");
                        }
                        Frame::Beyond => {
                            assert!(
                                whole.is_none_or(|extent| extent.end >= bytes),
                                "{raw:?} at {left} from {root}"
                            );
                            beyond += 1;
                        }
                    }
                    compared += 1;
                }
            }
        }
    }
    assert!(compared > 2_000, "{compared}");
    assert!(closed > 1_000, "{closed}");
    assert!(beyond > 100, "{beyond}");
}

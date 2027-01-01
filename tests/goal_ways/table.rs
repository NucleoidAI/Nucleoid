use serde_json::{Value as Json, json};

use super::{check, check_each, ways};

type Row = (&'static str, &'static str, &'static str, &'static str);

const ROWS: &[Row] = &[
    ("a or b", "false false false", "a | b", "a | b"),
    ("a or b", "null null null", "a | a!=null, b", "a | b"),
    ("a or b", "null true false", "a!=null", "*"),
    ("a or b", "false true false", "*", "*"),
    ("a and b", "false null true", "a, b", "a, b"),
    ("a and b", "true false true", "b", "b"),
    ("not a", "true false false", "!a", "!a"),
    ("not a", "null false false", "!a", "*"),
    ("c ? a : b", "false false false", "c, a | b", "c, a | b"),
    ("c ? a : b", "null null null", "c, a | !c, b", "c, a | b"),
    ("c ? a : b", "false true true", "a | !c", "a | !c"),
    (
        "a ?? b",
        "false false false",
        "a | a==null, b",
        "a | a==null, b",
    ),
    ("a ?? b", "false true false", "a | a==null", "a | a==null"),
    ("a ?? b", "null null null", "a | b", "a | b"),
    ("not (a or b)", "true true true", "!a, !b", "!a, !b"),
    ("not (a or b)", "true null true", "!a, !b", "!a"),
    ("not (a or b)", "null null null", "!a, !b", "*"),
    ("not (a and b)", "true true true", "!a | !b", "!a | !b"),
    ("not (a and b)", "null null null", "!a | a!=null, !b", "*"),
    ("not (a and b)", "null false false", "a!=null", "*"),
    (
        "not (c ? a : b)",
        "true true true",
        "!a | !c, !b",
        "!a | !c, !b",
    ),
    ("not (c ? a : b)", "null null null", "c, !a | !c, !b", "*"),
    (
        "not (a ?? b)",
        "true true true",
        "!a | a==null, !b",
        "!a | a==null, !b",
    ),
    ("not (a ?? b)", "null null null", "!a | !b", "*"),
    (
        "a or b or c",
        "null null null",
        "a | a!=null, b | a!=null, b!=null, c",
        "a | b | c",
    ),
    ("a and b or c", "false false false", "a, b | c", "a, b | c"),
    (
        "a and b or c",
        "null null null",
        "a, b | !a, c | a!=null, b!=null, c",
        "a, b | c",
    ),
    ("a == 5", "1 1 1", "a==5", "a==5"),
    ("a == 5", "null 1 1", "a==5", "a==5"),
    ("a != 5", "5 1 1", "a!=5", "a!=5"),
    ("a != 5", "null 1 1", "a!=5", "*"),
    ("a > 5", "3 1 1", "a>5", "a>5"),
    ("not (a > 5)", "9 1 1", "a<=5", "a<=5"),
    ("not (a > 5)", "null 1 1", "a<=5", "*"),
    ("5 < a", "3 1 1", "a>5", "a>5"),
    ("5 >= a", "9 1 1", "a<=5", "a<=5"),
    ("-5 == a", "9 1 1", "a==-5", "a==-5"),
    ("a in [1, 2]", "9 1 1", "(a in [1,2])", "(a in [1,2])"),
    (
        "not (a in [1, 2])",
        "1 1 1",
        "(a not in [1,2])",
        "(a not in [1,2])",
    ),
    ("a not in [1, 2]", "null 1 1", "(a not in [1,2])", "*"),
    ("a == null", "5 1 1", "-", "a==null"),
    ("a == null", "null 1 1", "-", "*"),
    ("a != null", "null 1 1", "a!=null", "a!=null"),
    ("not (a == null)", "null 1 1", "a!=null", "a!=null"),
    ("not (a != null)", "5 1 1", "-", "a==null"),
    ("a > b", "1 2 1", "a>b", "a>b"),
    ("not (a > b)", "3 1 1", "a<=b", "a<=b"),
    ("not (a > b)", "null 1 1", "a<=b", "*"),
    ("a + b > 5", "1 1 1", "a+b>5", "a+b>5"),
    ("(a or b) > 5", "0 0 0", "a>5 | b>5", "a>5 | b>5"),
    ("(a or b) > 5", "3 9 0", "a>5 | !a", "a>5 | !a"),
    ("(a and b) > 5", "0 9 0", "a", "a"),
    ("(c ? a : b) > 5", "9 3 false", "c | b>5", "c | b>5"),
    ("(a ?? b) > 5", "3 9 0", "a>5 | a==null", "a>5 | a==null"),
    ("(a ?? b) > 5", "null 3 0", "a>5 | b>5", "a>5 | b>5"),
    ("a is 5", "1 1 1", "a==5", "a==5"),
    ("a is not 5", "5 1 1", "a!=5", "a!=5"),
    ("(a > 5) == true", "3 1 1", "a>5", "a>5"),
    ("(a > 5) == false", "9 1 1", "a<=5", "a<=5"),
    ("(a > 5) != true", "9 1 1", "a<=5", "a<=5"),
    ("(not a) == true", "true 1 1", "!a", "!a"),
    (
        "(a > 5 and b) == true",
        "3 false 1",
        "a>5, b==true",
        "a>5, b==true",
    ),
];

fn listed(text: &str) -> Json {
    match text {
        "-" => json!([]),
        "*" => json!([[]]),
        ways => ways
            .split(" | ")
            .map(|way| way.split(", ").collect::<Vec<_>>())
            .collect(),
    }
}

fn with_receivers(expression: &str) -> String {
    let characters: Vec<char> = expression.chars().collect();
    let is_word = |place: Option<usize>| {
        place
            .and_then(|place| characters.get(place))
            .is_some_and(|character| character.is_alphanumeric())
    };
    let mut owned = String::new();
    for (place, character) in characters.iter().enumerate() {
        let is_alone = !is_word(place.checked_sub(1)) && !is_word(Some(place + 1));
        if is_alone && "abc".contains(*character) {
            owned.push_str("$O.");
        }
        owned.push(*character);
    }
    owned
}

#[test]
fn every_row_answers_in_all_three_judgements() {
    for (expression, facts, strict, standing) in ROWS {
        let values: Vec<&str> = facts.split(' ').collect();
        let [a, b, c] = values[..] else {
            panic!("{facts}")
        };
        let model = format!("a = {a}\nb = {b}\nc = {c}");
        assert_eq!(
            ways(&model, expression),
            listed(strict),
            "{expression} with {facts}"
        );
        let derived = format!("{model}\nt = ({expression})");
        assert_eq!(ways(&derived, "t"), listed(strict), "{derived}");
        let top = format!("{model}\nt = false\nif {expression}: t = true");
        assert_eq!(ways(&top, "t"), listed(standing), "{top}");
        let class = format!(
            "class O(this.a, this.b, this.c):\n    this.t = false\nif {}: $O.t = true\no = O({a}, {b}, {c})",
            with_receivers(expression)
        );
        let owned = ways(&class, "o.t").to_string().replace("o.", "");
        assert_eq!(owned, listed(standing).to_string(), "{class}");
    }
}

#[test]
fn quantifiers_answer_like_nested_operators() {
    for (goal, values, strict, standing) in [
        (
            "any m in M: m.v",
            "false false false",
            "m1.v | m2.v | m3.v",
            "m1.v | m2.v | m3.v",
        ),
        (
            "any m in M: m.v",
            "null null null",
            "m1.v | m1.v!=null, m2.v | m1.v!=null, m2.v!=null, m3.v",
            "m1.v | m2.v | m3.v",
        ),
        ("any m in M: m.v", "null true false", "m1.v!=null", "*"),
        (
            "all m in M: m.v",
            "false null true",
            "m1.v, m2.v",
            "m1.v, m2.v",
        ),
        (
            "none m in M: m.v",
            "true null false",
            "!m1.v, !m2.v",
            "!m1.v",
        ),
        (
            "not (any m in M: m.v)",
            "true null false",
            "!m1.v, !m2.v",
            "!m1.v",
        ),
        ("not (none m in M: m.v)", "false false true", "*", "*"),
        (
            "not (none m in M: m.v)",
            "false false false",
            "m1.v | m2.v | m3.v",
            "m1.v | m2.v | m3.v",
        ),
        (
            "not (all m in M: m.v)",
            "true true true",
            "!m1.v | !m2.v | !m3.v",
            "!m1.v | !m2.v | !m3.v",
        ),
        (
            "not (all m in M: m.v)",
            "null true true",
            "!m1.v | m1.v!=null, !m2.v | m1.v!=null, !m3.v",
            "*",
        ),
        (
            "all m in M if m.v != 7: m.v > 5",
            "3 7 9",
            "m1.v>5",
            "m1.v>5",
        ),
    ] {
        let values: Vec<&str> = values.split(' ').collect();
        let [one, two, three] = values[..] else {
            panic!("{goal}")
        };
        let model = format!("class M(this.v)\nm1 = M({one})\nm2 = M({two})\nm3 = M({three})");
        assert_eq!(ways(&model, goal), listed(strict), "{goal}\n{model}");
        let top = format!("{model}\nt = false\nif ({goal}): t = true");
        assert_eq!(ways(&top, "t"), listed(standing), "{top}");
        let class = format!(
            "{model}\nclass O(this.ms):\n    this.t = false\nif ({}): $O.t = true\no = O([m1, m2, m3])",
            goal.replace(" in M", " in $O.ms")
        );
        assert_eq!(ways(&class, "o.t"), listed(standing), "{class}");
    }
    check(
        "class M(this.v)",
        &[
            ("any m in M: m.v", json!([])),
            ("all m in M: m.v", json!([[]])),
            ("none m in M: m.v", json!([[]])),
        ],
    );
}

#[test]
fn an_undefined_property_spoils_nothing_by_itself() {
    let cow = |milk: &str| format!("class Cow(this.milk)\no = Cow({milk})");
    for (milk, goal, expected) in [
        ("true", "o.fur or o.milk", "*"),
        ("false", "o.fur or o.milk", "o.fur | o.milk"),
        ("true", "not o.fur", "*"),
        ("true", "o.fur", "o.fur"),
        ("true", "not o.milk or o.fur", "!o.milk | o.fur"),
        ("false", "o.fur > 5", "o.fur>5"),
        ("false", "not (o.fur > 5)", "*"),
        ("false", "o.fur == null", "*"),
        ("false", "o.fur != null", "o.fur!=null"),
        ("false", "o.fur ?? o.milk", "o.fur | o.milk"),
        ("false", "o.fur.tail > 5", "o.fur.tail>5"),
    ] {
        assert_eq!(
            ways(&cow(milk), goal),
            listed(expected),
            "{goal} with {milk}"
        );
    }
    let standing =
        |milk: &str, condition: &str| format!("{}\nif {condition}: $Cow.warm = true", cow(milk));
    for (milk, condition, expected) in [
        ("true", "$Cow.fur or $Cow.milk", "o.fur!=null"),
        (
            "false",
            "$Cow.fur or $Cow.milk",
            "o.fur | o.fur!=null, o.milk",
        ),
        ("true", "$Cow.milk or $Cow.fur", "*"),
        ("true", "not $Cow.fur", "o.fur!=null, !o.fur"),
        ("true", "$Cow.milk and not $Cow.fur", "o.fur!=null, !o.fur"),
        ("true", "$Cow.fur > 5", "o.fur>5"),
    ] {
        let model = standing(milk, condition);
        assert_eq!(ways(&model, "o.warm"), listed(expected), "{model}");
    }
}

#[test]
fn a_value_that_a_branch_assigns_is_judged_strictly() {
    let class = |facts: &str| {
        format!(
            "class O(this.a, this.b, this.c, this.n)
if $O.a: $O.t = .n or .b
if $O.b: $O.u = not .n
if $O.c: $O.v = .fur or .a
o = O({facts})"
        )
    };
    for (facts, goal, expected) in [
        ("true, true, true, null", "o.t", json!([["o.n!=null"]])),
        (
            "false, false, true, null",
            "o.t",
            json!([["o.a", "o.n"], ["o.a", "o.n!=null", "o.b"]]),
        ),
        ("true, true, true, null", "o.u", json!([["!o.n"]])),
        ("true, true, true, null", "o.v", json!([[]])),
        ("true, true, false, null", "o.v", json!([["o.c"]])),
    ] {
        check(&class(facts), &[(goal, expected)]);
    }
    let top = "a = false\nb = null\nc = true\nif a: t = b or c";
    check(top, &[("t", json!([["a", "b!=null"]]))]);
}

#[test]
fn a_comparison_goes_back_through_what_gives_the_value() {
    check_each(&[
        (
            "score = 600\nbonus = 0\ngrade = (\"A\" if score >= 700 else \"B\") if bonus < 5 else \"C\"",
            "grade == \"A\"",
            json!([["score>=700"]]),
        ),
        (
            "score = 600\nbonus = 0\ngrade = (\"A\" if score >= 700 else \"B\") if bonus < 5 else \"C\"",
            "grade != \"B\"",
            json!([["score>=700"], ["bonus>=5"]]),
        ),
        (
            "x = 3\nlow = x\nmid = low\nhigh = mid",
            "high > 5 and 9 > high",
            json!([["x>5", "x<9"]]),
        ),
        (
            "class Cup(this.size)\nbig = false\ncup = Cup(3) if big else null",
            "cup",
            json!([["big"]]),
        ),
        ("x = 5", "10 < x < 20", json!([[]])),
        ("x = 5\ny = 1 < x < 2", "y", json!([[]])),
        ("x = 5", "(x > 7) < 1", json!([[]])),
        ("x = 9", "(x > 7) < 1", json!([["x<=7"]])),
        (
            "income = 3000\nminimum = 4000",
            "income > minimum",
            json!([["income>minimum"]]),
        ),
    ]);
}

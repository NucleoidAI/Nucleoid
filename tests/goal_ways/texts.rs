use nucleoid::Runtime;
use nucleoid::lang::ast::parse_expression;
use serde_json::json;

use super::{built, check, run, shown, ways};

const CUPS: &str = "class Cup(this.v)
class Holder(this.c)
every Holder.on = .c.v > 3
c = Cup(1)
d = Cup(2)
h = Holder(c)
xs = [c, d]
people = [Cup(0), Cup(0)]
config = {limit: {max: 3}, name: \"x\"}
def f(cup, least): return cup.v > least |> ways
word = \"one\"";

#[test]
fn a_condition_names_a_place_by_a_path_that_can_be_read_again() {
    check(
        CUPS,
        &[
            ("h.on", json!([["c.v>3"]])),
            ("h.c.v > 5", json!([["c.v>5"]])),
            ("h.c == d", json!([["h.c==d"]])),
            ("c == d", json!([])),
            ("xs[0].v > 5", json!([["c.v>5"]])),
            ("Cup[0].v > 5", json!([["c.v>5"]])),
            ("config.limit.max > 5", json!([["config.limit.max>5"]])),
            (
                "any p in people: p.v > 5",
                json!([["Cup[2].v>5"], ["Cup[3].v>5"]]),
            ),
            ("people[1].v > 5", json!([["Cup[3].v>5"]])),
            ("any c in [d]: c.v > 9", json!([["d.v>9"]])),
            ("h.missing", json!([["h.missing"]])),
            ("h.missing.deep > 5", json!([["h.missing.deep>5"]])),
            ("h.missing == null", json!([[]])),
            ("not h.missing", json!([[]])),
        ],
    );
}

#[test]
fn a_local_name_becomes_what_it_stands_for() {
    let mut runtime = built(CUPS);
    for (source, expected) in [
        ("[f(c, 7), f(d, 2)]", json!([[["c.v>7"]], [["d.v>2"]]])),
        (
            "[c, d].map(m => m.v > 5 |> ways)",
            json!([[["c.v>5"]], [["d.v>5"]]]),
        ),
        (
            "xs.map(m => m.v > word.length |> ways)",
            json!([[["c.v>word.length"]], [["d.v>word.length"]]]),
        ),
        ("(c => c.v > 9 |> ways)(d)", json!([["d.v>9"]])),
        (
            "def g(cup, least = 4): return cup.v > least |> ways\ng(d)",
            json!([["d.v>4"]]),
        ),
        (
            "found = []\nfor cup in xs: found.push(cup.v > 5 |> ways)\nfound",
            json!([[["c.v>5"]], [["d.v>5"]]]),
        ),
    ] {
        assert_eq!(run(&mut runtime, source), expected, "{source}");
    }
}

#[test]
fn strings_are_written_so_that_they_read_back() {
    for (text, expected) in [
        ("\"it's\"", "\"it's\""),
        ("'say \"hi\"'", "\"say \\\"hi\\\"\""),
        ("\"tab\\tnew\\nline\\r\\0\"", "\"tab\\tnew\\nline\\r\\0\""),
        ("\"\\$b \\${c}\"", "\"\\$b \\${c}\""),
        ("\"a\\\\b\"", "\"a\\\\b\""),
        ("\"{\\{x}}\"", "\"{\\{x}}\""),
        ("\"\"", "\"\""),
    ] {
        let goal = format!("word == {text}");
        let listed = ways("word = \"one\"\nb = 1", &goal);
        assert_eq!(listed, json!([[format!("word=={expected}")]]), "{goal}");
        let condition = listed[0][0].as_str().unwrap();
        assert_eq!(
            parse_expression(condition).unwrap(),
            parse_expression(&goal).unwrap(),
            "{condition}"
        );
    }
}

#[test]
fn a_condition_keeps_the_parentheses_that_it_needs() {
    let model = "a = 1\nb = 2\nx = false\nr = true";
    for (goal, text) in [
        ("(a + b) * 2 > 9", "(a+b)*2>9"),
        ("a - (b - 1) > 9", "a-(b-1)>9"),
        ("a - b - 1 > 9", "a-b-1>9"),
        ("(a > 5) > b", "a>5>b"),
        ("(a or b) * 2 > 9", "(a||b)*2>9"),
        ("(x ? a : b) * 2 > 9", "(x?a:b)*2>9"),
        ("a ** 2 > 9", "a**2>9"),
        ("(-a) ** 2 > 9", "(-a)**2>9"),
        ("-(a ** 2) > 9", "-a**2>9"),
        ("a * (b + 1) > 9", "a*(b+1)>9"),
        ("a / (b / 2) > 9", "a/(b/2)>9"),
        ("Math.max((a or x) and x, 2) > 5", "Math.max((a||x)&&x,2)>5"),
        ("(a ?? b) + 1 > 9", "(a??b)+1>9"),
        ("[a, b].includes(5)", "[a,b].includes(5)"),
        ("[a + 1, b][0] > 5", "[a+1,b][0]>5"),
        ("{k: a}.k > 5", "{\"k\":a}.k>5"),
        ("`v${a}` == \"v5\"", "`v${a}`==\"v5\""),
        ("f\"v{a}\" == \"v5\"", "f\"v{a}\"==\"v5\""),
        ("typeof a == \"string\"", "typeof a==\"string\""),
        ("a in [b, 5]", "(a in [b,5])"),
        ("not (a in [1])", "(a not in [1])"),
    ] {
        assert_eq!(ways(model, goal), json!([[text]]), "{goal}");
    }
    check(
        model,
        &[("not (x > 3) and (a and (x or b)) == 5", json!([["b==5"]]))],
    );
    check(
        CUPS,
        &[
            (
                "xs.filter(x => x.v > 1).length > 4",
                json!([["xs.filter((x)=>x.v>1).length>4"]]),
            ),
            (
                "xs.some((x, i) => x.v > (i + 5) * 2)",
                json!([["xs.some((x,i)=>x.v>(i+5)*2)"]]),
            ),
        ],
    );
    let mut accepted = built("x = 5\nr = not (x > 3)");
    assert_eq!(
        run(&mut accepted, "[(why r)[0].rule, (r |> ways)[0][0]]"),
        json!(["r = !x>3", "x<=3"])
    );
}

#[test]
fn a_short_function_is_written_so_that_it_reads_back() {
    let model = "levels = [50, 150]\nlimit = 9\nmaybe = [null, 2]\nxss = [[1], [2]]";
    for (goal, text) in [
        ("levels.some(> 300)", "levels.some(>300)"),
        ("levels.some(< limit)", "levels.some(<limit)"),
        ("levels.some(== 7)", "levels.some(==7)"),
        ("levels.some(% 2 == 1)", "levels.some(%2==1)"),
        ("levels.map(* 2)[0] > 200", "levels.map(*2)[0]>200"),
        ("levels.map(** 2 - 1)[0] == 9", "levels.map(**2-1)[0]==9"),
        ("levels.some(> 300 && true)", "levels.some(>300&&true)"),
        ("maybe.map(?? 5)[0] == 9", "maybe.map(??5)[0]==9"),
        (
            "levels.map(> 60 ? \"big\" : \"small\")[0] == \"big\"",
            "levels.map(>60?\"big\":\"small\")[0]==\"big\"",
        ),
        (
            "levels.some(> 300 in [true])",
            "levels.some(>300 in [true])",
        ),
        ("xss.some(== levels.map(* 2))", "xss.some(==levels.map(*2))"),
        ("levels.reduce((+), 0) > 900", "levels.reduce((+),0)>900"),
        (
            "levels.reduce((??), null) == 7",
            "levels.reduce((??),null)==7",
        ),
        (
            "maybe.map(?? 5 ? 1 : 2)[0] == 9",
            "maybe.map((x)=>((x??5)?1:2))[0]==9",
        ),
        (
            "maybe.map(?? xss ? 1 : 2)[0] == 9",
            "maybe.map((xx)=>((xx??xss)?1:2))[0]==9",
        ),
    ] {
        assert_eq!(ways(model, goal), json!([[text]]), "{goal}");
        assert_eq!(ways(model, text), json!([[text]]), "{goal}");
    }
}

#[test]
fn a_short_function_inside_a_short_function_is_written_once() {
    let mut goal = "xs".to_owned();
    let mut text = goal.clone();
    for level in 1..=28 {
        let name = "x".repeat(level + 1);
        goal = format!("xs.map(?? {goal}[0] ? 1 : 2)");
        text = format!("xs.map(({name})=>(({name}??{text}[0])?1:2))");
    }
    assert_eq!(
        ways("xs = [1, 2]\nlimit = 4", &format!("{goal}.length > limit")),
        json!([[format!("{text}.length>limit")]])
    );
}

#[test]
fn names_that_the_accepted_texts_shorten_stay_whole() {
    check(
        "enum Color: red, green, blue\nclass Car(this.color)\ncar = Car(Color.red)\nc = Color.red",
        &[
            ("c == Color.green", json!([["c==Color.green"]])),
            (
                "car.color == Color.green",
                json!([["car.color==Color.green"]]),
            ),
            (
                "c in [Color.green, Color.blue]",
                json!([["(c in [Color.green,Color.blue])"]]),
            ),
            ("car.color != Color.red", json!([["car.color!=Color.red"]])),
        ],
    );
    check(
        "class Box(this.size)\none = Box(1)\ntwo = Box(2)",
        &[
            (
                "exactly 2 b in Box: b.size > 5",
                json!([["(exactly 2 b in Box:b.size>5)"]]),
            ),
            (
                "most b in Box: b.size > 5",
                json!([["(most b in Box:b.size>5)"]]),
            ),
            (
                "at least 2 b in Box: b.size > 5",
                json!([["(at least 2 b in Box:b.size>5)"]]),
            ),
            (
                "one b in Box: b.size > 5",
                json!([["(one b in Box:b.size>5)"]]),
            ),
            (
                "all consecutive p, q in Box: p.size > q.size",
                json!([["(all consecutive p,q in Box:p.size>q.size)"]]),
            ),
            (
                "(count b in Box: b.size > 5) > 1",
                json!([["(count b in Box:b.size>5)>1"]]),
            ),
            (
                "(first b in Box: b.size > 5) == two",
                json!([["(first b in Box:b.size>5)==two"]]),
            ),
            ("Box.length > 4", json!([])),
        ],
    );
    check(
        "xs = [1, 2]\nnone = []\nlost = null",
        &[
            ("any b in xs: b > 5", json!([["(any b in xs:b>5)"]])),
            ("any b in none: b > 5", json!([["(any b in none:b>5)"]])),
            ("any b in lost: b > 5", json!([["(any b in lost:b>5)"]])),
        ],
    );
}

struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[usize::try_from(self.below(items.len() as u64)).unwrap()]
    }

    fn expression(&mut self, depth: u64) -> String {
        if depth == 0 || self.below(6) == 0 {
            return self
                .pick(&[
                    "a", "b", "x", "n", "1", "2.5", "true", "null", "\"one\"", "word", "box.v",
                ])
                .to_owned();
        }
        let mut part = || format!("({})", self.expression(depth - 1));
        let (first, second, third) = (part(), part(), part());
        match self.below(18) {
            0..=3 => {
                let operator = self.pick(&["+", "-", "*", "/", "%", "**"]);
                format!("{first} {operator} {second}")
            }
            4..=6 => {
                let operator = self.pick(&["<", "<=", ">", ">=", "==", "!=", "is", "is not"]);
                format!("{first} {operator} {second}")
            }
            7..=9 => {
                let operator = self.pick(&["and", "or", "??"]);
                format!("{first} {operator} {second}")
            }
            10 => format!("not {first}"),
            11 => format!("-{first}"),
            12 => format!("{first} ? {second} : {third}"),
            13 => {
                let operator = self.pick(&["in", "not in"]);
                format!("{first} {operator} [{second}, {third}]")
            }
            14 => format!("[{first}, {second}].length"),
            15 => {
                let operator = self.pick(&["==", "!=", "<", ">=", "*", "%", "**", "&&", "??"]);
                format!("[{first}, {second}].map({operator} {third})[0]")
            }
            16 => {
                let operator = self.pick(&["+", "-", "<", "||", "??"]);
                format!("[{first}, {second}].reduce(({operator}))")
            }
            _ => format!("(m => {first})({second})"),
        }
    }
}

#[test]
fn every_condition_reads_back_as_the_expression_that_it_states() {
    let model =
        "a = 1\nb = 2\nx = false\nn = null\nword = \"one\"\nclass Box(this.v)\nbox = Box(3)";
    let mut runtime = built(model);
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    let mut compared = 0;
    for _ in 0..2_000 {
        let expression = random.expression(4);
        let goal = format!("[a, {expression}].length > 9");
        let Ok(value) = runtime.run(&format!("{goal} |> ways")) else {
            continue;
        };
        let listed = shown(&runtime, &value);
        let text = listed[0][0]
            .as_str()
            .unwrap_or_else(|| panic!("{goal}: {listed}"));
        let read = parse_expression(text).unwrap_or_else(|error| panic!("{text}: {error}\n{goal}"));
        assert_eq!(read, parse_expression(&goal).unwrap(), "{text}\n{goal}");
        compared += 1;
    }
    assert!(compared > 1_500, "{compared}");
}

#[test]
fn a_condition_can_be_declared_and_met() {
    let mut runtime = Runtime::new();
    let model = "revenue = 100\ncost = 40\ndone = (revenue - cost) * 2 > 900 and not (cost > 50)";
    runtime.run(model).unwrap();
    assert_eq!(
        run(&mut runtime, "done |> ways"),
        json!([["(revenue-cost)*2>900", "cost<=50"]])
    );
    let declared = "met = (revenue-cost)*2>900\nleft = cost<=50\nrevenue = 600\n[met, left, done]";
    assert_eq!(run(&mut runtime, declared), json!([true, true, true]));
}

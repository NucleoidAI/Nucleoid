use serde_json::{Value as Json, json};

use super::{check, check_each, ways};

const CARRIERS: &str = "class Person(this.friends, this.exposed, this.isolated, this.sick)
if $Person.exposed: $Person.sick = true
if any f in $Person.friends: f.sick and not f.isolated: $Person.sick = true";

const NODES: &str = "class Node(this.suppliers, this.broken, this.down)
if $Node.broken: $Node.down = true
if any s in $Node.suppliers: s.down: $Node.down = true";

fn carriers(friends: &[(&str, &str)]) -> String {
    let persons = friends
        .iter()
        .map(|(name, _)| format!("{name} = Person([], false, false, false)"));
    let links = friends
        .iter()
        .map(|(name, others)| format!("{name}.friends = [{others}]"));
    let lines: Vec<String> = persons.chain(links).collect();
    format!("{CARRIERS}\n{}", lines.join("\n"))
}

fn exposed(names: impl IntoIterator<Item = usize>) -> Json {
    let ways = names
        .into_iter()
        .map(|index| json!([format!("p{index}.exposed")]));
    Json::Array(ways.collect())
}

#[test]
fn a_network_names_everyone_whose_illness_reaches_the_goal() {
    let ring: Vec<String> = (0..20).map(|index| format!("p{index}")).collect();
    let before = |index: usize| ring[(index + 19) % 20].as_str();
    let after = |index: usize| ring[(index + 1) % 20].as_str();
    let one_way: Vec<(&str, &str)> = (0..20)
        .map(|index| (ring[index].as_str(), before(index)))
        .collect();
    assert_eq!(
        ways(&carriers(&one_way), "p0.sick"),
        exposed(std::iter::once(0).chain((1..20).rev()))
    );
    let sides: Vec<String> = (0..20)
        .map(|index| format!("{}, {}", before(index), after(index)))
        .collect();
    let both_ways: Vec<(&str, &str)> = (0..20)
        .map(|index| (ring[index].as_str(), sides[index].as_str()))
        .collect();
    let found = ways(&carriers(&both_ways), "p0.sick");
    let mut names: Vec<&str> = found
        .as_array()
        .unwrap()
        .iter()
        .map(|way| way[0].as_str().unwrap())
        .collect();
    names.sort_unstable();
    let mut expected: Vec<String> = ring.iter().map(|name| format!("{name}.exposed")).collect();
    expected.sort_unstable();
    assert_eq!(names, expected);
}

#[test]
fn a_blocked_route_leaves_the_longer_ones() {
    check(
        &carriers(&[
            ("a", "b, c"),
            ("b", "a, x"),
            ("c", "a, d"),
            ("d", "c, x"),
            ("x", "b, d"),
        ]),
        &[
            (
                "a.sick",
                json!([
                    ["a.exposed"],
                    ["b.exposed"],
                    ["x.exposed"],
                    ["d.exposed"],
                    ["c.exposed"]
                ]),
            ),
            (
                "a.sick and b.isolated",
                json!([
                    ["a.exposed", "b.isolated"],
                    ["x.exposed", "b.isolated"],
                    ["d.exposed", "b.isolated"],
                    ["c.exposed", "b.isolated"]
                ]),
            ),
        ],
    );
    check(
        &carriers(&[("a", "b, c"), ("b", "x"), ("c", "d"), ("d", "x"), ("x", "")]),
        &[(
            "a.sick and b.isolated",
            json!([
                ["a.exposed", "b.isolated"],
                ["x.exposed", "b.isolated"],
                ["c.exposed", "b.isolated"],
                ["d.exposed", "b.isolated"]
            ]),
        )],
    );
}

#[test]
fn a_conclusion_that_has_to_stay_false_beside_a_cycle_is_named_itself() {
    check(
        &carriers(&[("a", "b"), ("b", "a")]),
        &[("a.sick and not b.sick", json!([["a.sick", "!b.sick"]]))],
    );
    check(
        "class Person(this.friends, this.exposed)
if $Person.exposed:
    $Person.sick = true
if any f in $Person.friends: f.sick:
    $Person.sick = true
a = Person([], false)
b = Person([], false)
a.friends = [b]",
        &[(
            "a.sick and not b.sick",
            json!([["a.exposed"], ["a.sick", "!b.sick"]]),
        )],
    );
    let spreading = "a = false
b = false
x = false
quiet = false
if x: a = true
if a and not quiet: b = true";
    check_each(&[
        (spreading, "a and not b", json!([["a", "!b"]])),
        (
            &format!("{spreading}\nif b: a = true"),
            "a and not b",
            json!([["a", "!b"]]),
        ),
    ]);
}

#[test]
fn a_rule_that_reads_its_own_value_is_asked_by_itself() {
    let facts = "a = false\nb = false\nx = false";
    for rule in ["x ||= a", "x = x or a", "x = a and not x"] {
        check(
            &format!("{facts}\n{rule}\ny = x"),
            &[
                ("x", json!([["x"]])),
                ("y", json!([["x"]])),
                ("x or b", json!([["b"]])),
                ("x and b", json!([["x", "b"]])),
                ("x and not a", json!([["x", "!a"]])),
            ],
        );
    }
    check_each(&[
        (&format!("{facts}\nx = a or x"), "x", json!([["a"]])),
        (
            &format!("{facts}\nx = a or x"),
            "x and b",
            json!([["a", "b"]]),
        ),
        ("a = true\nx = true\nx &&= a", "not x", json!([["!x"]])),
        (
            "n = 1\nx = 0\nx = n > 3 ? 7 : x",
            "x == 7",
            json!([["n>3"]]),
        ),
        (
            "n = 1\nx = 0\nx = n > 3 ? 7 : x",
            "x == 9",
            json!([["x==9"]]),
        ),
        ("n = 1\nx = 0\nx = x + n", "x == 7", json!([["x==7"]])),
        (
            "class O(this.a)\no = O(false)\no.x = false\no.x ||= o.a\ny = o.x",
            "y",
            json!([["o.x"]]),
        ),
        (
            "def both(l, r): return l and r
a = true
t = true
x = true
x = both(t, t) and not x",
            "not (a or x)",
            json!([["!a"]]),
        ),
    ]);
}

#[test]
fn shared_suppliers_are_followed_once() {
    check_each(&[
        (
            &format!(
                "{NODES}
a = Node([], false, false)
b = Node([], false, false)
c = Node([a, b], false, false)
d = Node([a, b], false, false)
e = Node([c, d], false, false)"
            ),
            "e.down",
            json!([
                ["e.broken"],
                ["c.broken"],
                ["a.broken"],
                ["b.broken"],
                ["d.broken"]
            ]),
        ),
        (
            &format!("{NODES}\na = Node([], false, false)"),
            "a.down",
            json!([["a.broken"]]),
        ),
    ]);
    let mut lines = vec![NODES.to_owned()];
    for layer in 0..5 {
        for place in 0..4 {
            let below: Vec<String> = (0..4)
                .filter(|_| layer > 0)
                .map(|other| format!("n{}x{other}", layer - 1))
                .collect();
            lines.push(format!(
                "n{layer}x{place} = Node([{}], false, false)",
                below.join(", ")
            ));
        }
    }
    let found = ways(&lines.join("\n"), "n4x0.down");
    assert_eq!(found.as_array().unwrap().len(), 17);
}

#[test]
fn rules_that_share_their_grounds_stay_quick() {
    let deep = |links: fn(usize, usize) -> String| -> String {
        let links: Vec<String> = (1..=60).map(|index| links(index, index - 1)).collect();
        format!("a0 = false\nb0 = false\n{}", links.join("\n"))
    };
    check_each(&[
        (
            &deep(|this, below| {
                format!("a{this} = a{below} and b{below}\nb{this} = b{below} and a{below}")
            }),
            "a60",
            json!([["b0", "a0"]]),
        ),
        (
            &deep(|this, below| {
                format!("a{this} = a{below} or b{below}\nb{this} = b{below} or a{below}")
            }),
            "a60",
            json!([["a0"], ["b0"]]),
        ),
        (
            &deep(|this, below| {
                format!(
                    "a{this} = false
b{this} = false
if a{below} and b{below}: a{this} = true
if b{below} and a{below}: b{this} = true"
                )
            }),
            "a60",
            json!([["a0", "b0"]]),
        ),
    ]);
}

#[test]
fn a_conclusion_whose_source_a_way_overrides_is_asked_again() {
    let model = "a = null
s = null
t = null
if a: s = false else: s = not a
if a == true: t = true else: t = s or a
if t: a = t";
    check(
        model,
        &[
            ("(not t) and (s and t)", json!([])),
            ("t and (not t)", json!([])),
        ],
    );
}

#[test]
fn a_statement_that_has_not_run_again_after_its_own_change_is_a_fact() {
    let model = "a = true\ny = 0\nd = a\nif d: a = false else: a = y";
    check(model, &[("a", json!([["a"]])), ("d", json!([["a"]]))]);
    check(
        "a = 0\ny = 0\nd = false\nif d: a = false else: a = y",
        &[("a", json!([["y"]]))],
    );
}

#[test]
fn a_statement_that_guards_itself_is_followed_beside_other_conditions() {
    let bolt = |rules: &str| {
        format!("class Item(this.stock, this.ordered)\n{rules}\nbolt = Item(9, false)")
    };
    for rules in [
        "if any Item.stock < 5 and not $Item.ordered: $Item.ordered = true",
        "every Item.low = .stock < 5 and not .ordered\nif any Item.low: $Item.ordered = true",
        "every Item.low = .stock < 5
if any Item.low and not $Item.ordered: $Item.ordered = true",
        "every Item.low = .stock < 5
every Item.open = not .ordered
if any Item.low and $Item.open: $Item.ordered = true",
    ] {
        check(
            &bolt(rules),
            &[
                ("bolt.ordered", json!([["bolt.stock<5"]])),
                (
                    "bolt.ordered and bolt.stock > 2",
                    json!([["bolt.stock<5", "bolt.stock>2"]]),
                ),
            ],
        );
    }
    let order = |rules: &str| format!("stock = 9\nordered = false\n{rules}");
    check_each(&[
        (
            &order("d = not ordered\nif stock < 5 and d: ordered = true"),
            "ordered and stock > 2",
            json!([["stock<5", "stock>2"]]),
        ),
        (
            &order(
                "d = not ordered
if stock < 5 and d: ordered = true
if stock < 3 and d: ordered = true",
            ),
            "ordered and stock > 2",
            json!([["stock<5", "stock>2"]]),
        ),
        (
            "a = false\nb = false\ns = false\nif b: s = 5\nif a and s == false: s = true",
            "s == true and b",
            json!([["s==true", "b"]]),
        ),
    ]);
}

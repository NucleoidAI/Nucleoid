use serde_json::json;

use super::ways;

const VALUES: &str = "a = 2
r = { p: 2 }
rows = [1, 2, 3]
empty = null";

const ORDERS: &str = "class Order(this.sum, this.paid)
def sum(o): return o.sum
def more(o): return o.sum + 1
limit = 3
open = true
ready = null";

fn check_listed(rows: &[(&str, &str, &[&str])]) {
    for (model, goal, expected) in rows {
        let expected = expected.iter().map(|way| way.split(" | ").collect());
        let expected: Vec<Vec<&str>> = expected.collect();
        assert_eq!(ways(model, goal), json!(expected), "{goal}\n{model}");
    }
}

#[test]
fn a_condition_that_reads_a_value_tells_that_it_is_known() {
    check_listed(&[
        (
            VALUES,
            "a > 9 or [a].includes(9)",
            &["a>9", "[a].includes(9)"],
        ),
        (VALUES, "a > 9 or rows[a] > 5", &["a>9", "rows[a]>5"]),
        (VALUES, "r.p > 9 or -r.p > 5", &["r.p>9", "-r.p>5"]),
        (
            VALUES,
            "r.p > 9 or r.p * null > 3",
            &["r.p>9", "r.p!=null | r.p*null>3"],
        ),
        (
            VALUES,
            "empty < 9 or empty == empty",
            &["empty!=null | empty==empty"],
        ),
    ]);
}

#[test]
fn a_condition_that_failed_before_is_refuted() {
    check_listed(&[
        (
            "order = { total: 9 }\nlimit = 2\ndef total(): return order.items",
            "total() > limit or order.items",
            &["total()>limit", "!(total()>limit) | order.items"],
        ),
        (
            "class Page(this.next)
last = Page(null)
middle = Page(null)
first = Page(middle)",
            "last in first.next+ or middle.next != null",
            &[
                "(last in (first.next+))",
                "(last not in (first.next+)) | middle.next!=null",
            ],
        ),
        (
            "class Order(this.sum)
def next(o): return o.sum + 1
a = Order(9)
limit = Order(9)",
            "any o in Order: next(o) > limit and o.sum < 5",
            &[
                "next(a)>limit | a.sum<5",
                "!(next(a)>limit) | next(limit)>limit | limit.sum<5",
            ],
        ),
        (
            "points = [0, 4]
i = 7
limit = 1
class Order(this.sum)
a = Order(null)
b = Order(null)
late = limit > points[i] or a.sum < 5 or b.sum == 5",
            "late < 3 or late < limit",
            &[
                "limit>points[i]",
                "a.sum<5",
                "a.sum>=5 | b.sum!=null",
                "!(limit>points[i]) | a.sum!=null | b.sum!=null | late<limit",
            ],
        ),
        (
            "need = 1
stock = [1]
ones = [1]
ready := null
spare = stock.spare",
            "(all z in ones: need >= stock[0]) and ready or spare",
            &[
                "ready",
                "need<stock[0] | stock.spare",
                "need>=stock[0] | ready!=null | stock.spare",
            ],
        ),
        (
            "n = 9
m = 4
spare = 0
def lost(v):
    if v > 3: return 1
rank = (n > 30 ? lost(n) : lost(m)) > spare + 1",
            "((rank and spare) or n > 30) and not spare",
            &[
                "(n>30?lost(n):lost(m))<=spare+1 | n>30 | !spare",
                "(n>30?lost(n):lost(m))>spare+1 | n>30 | !spare",
            ],
        ),
    ]);
}

#[test]
fn a_condition_that_another_one_tells_is_left_out() {
    check_listed(&[
        (
            "class City(this.size)
a = City(5)
b = City(1)
def far(): return City.find(c => c.size)
if $City.size and far() and a.size == 9: $City.big = true",
            "far() <= 0 or b.big",
            &["far()<=0", "b.size | far() | a.size==9"],
        ),
        (
            "class Order(this.items)
def total(o): return o.items
o = Order(null)
limit = 1
$Order.big = total($Order) > limit",
            "total(o) or o.big",
            &["total(o)", "total(o)>limit"],
        ),
        (
            "stock = [4]
i = 0
class Item(this.kind)
pen = Item(\"pen\")
if stock[i] or $Item.kind: $Item.left = stock[i]",
            "not pen.left",
            &["!stock[i] | stock[i]!=null"],
        ),
        (
            "stock = [9]\nlimit = { top: null }\nspare = null",
            "stock.length > 1 and (stock[0] > 1 and stock[0] <= limit.top or spare)",
            &[
                "stock.length>1 | stock[0]>1 | stock[0]<=limit.top",
                "stock.length>1 | stock[0]<=limit.top | spare",
                "stock.length>1 | stock[0]<=1 | spare",
                "stock.length>1 | stock[0]>limit.top | spare",
            ],
        ),
    ]);
}

#[test]
fn a_member_that_was_passed_over_is_told_by_its_own_conditions() {
    let few =
        format!("{ORDERS}\na = Order(null, null)\nb = Order(1, false)\nc = Order(null, null)");
    let high =
        format!("{ORDERS}\na = Order(null, null)\nb = Order(9, null)\nc = Order(null, null)");
    let paid = format!(
        "{ORDERS}\nlimit = 0\na = Order(1, true)\nb = Order(1, false)\nc = Order(null, false)"
    );
    let big = format!(
        "{ORDERS}\nevery Order.big = sum($Order) > limit\na = Order(9, true)\nb = Order(null, null)"
    );
    check_listed(&[
        (
            &few,
            "any o in Order: sum(o) > limit or o.paid",
            &[
                "sum(a)>limit",
                "sum(a)<=limit | a.paid",
                "sum(a)<=limit | a.paid!=null | sum(b)>limit",
                "sum(a)<=limit | a.paid!=null | sum(b)<=limit | b.paid",
                "sum(a)<=limit | a.paid!=null | sum(b)<=limit | sum(c)>limit",
                "sum(a)<=limit | a.paid!=null | sum(b)<=limit | sum(c)<=limit | c.paid",
            ],
        ),
        (
            &high,
            "(all o in Order: more(o) > limit and sum(o) < 5) ? ready : limit",
            &[
                "more(a)>limit | sum(a)<5 | more(b)>limit | sum(b)<5 | more(c)>limit | sum(c)<5 | ready",
                "more(a)<=limit | limit",
                "more(a)!=null | sum(a)>=5",
                "more(a)!=null | sum(a)<5 | more(b)<=limit | limit",
                "more(a)!=null | sum(a)<5 | more(b)!=null | sum(b)>=5",
                "more(a)!=null | sum(a)<5 | more(b)!=null | sum(b)<5 | more(c)<=limit | limit",
                "more(a)!=null | sum(a)<5 | more(b)!=null | sum(b)<5 | more(c)!=null | sum(c)>=5",
            ],
        ),
        (
            &paid,
            "(all o in Order: sum(o) <= limit or not o.paid) ? open : limit",
            &[
                "sum(a)<=limit | sum(b)<=limit||!b.paid | sum(c)<=limit",
                "sum(a)<=limit | sum(b)<=limit||!b.paid | sum(c)>limit",
                "sum(a)>limit | !a.paid | sum(b)<=limit||!b.paid | sum(c)<=limit",
                "sum(a)>limit | sum(c)>limit | !a.paid | sum(b)<=limit||!b.paid",
                "sum(a)>limit | limit",
                "(sum(a)<=limit||!a.paid)!=null | sum(b)>limit | b.paid | limit",
                "(sum(a)<=limit||!a.paid)!=null | (sum(b)<=limit||!b.paid)!=null | sum(c)>limit | c.paid | limit",
            ],
        ),
        (
            &big,
            "none o in Order: o.big and o.paid",
            &[
                "sum(a)<=limit | sum(b)<=limit",
                "sum(a)<=limit | sum(b)>limit | !b.paid",
                "sum(a)>limit | !a.paid | sum(b)<=limit",
                "sum(a)>limit | !a.paid | sum(b)>limit | !b.paid",
            ],
        ),
    ]);
}

#[test]
fn members_of_a_list_are_asked_only_as_far_as_they_decide() {
    check_listed(&[
        (
            "book = {}\nwho = \"zoe\"",
            "any x in [book[who], book]: x.p > 3",
            &["book.p>3"],
        ),
        (
            "xs = [null, 9]",
            "(all x in xs: x > 3) != null",
            &["(all x in xs:x>3)!=null"],
        ),
        (
            "lefts = [{ p: 1 }, { p: 2 }]\nrights = [{ q: 1 }, { q: 4 }]",
            "none x in lefts: any y in rights: x.p == y.q",
            &[
                "lefts[0].p!=rights[0].q | lefts[0].p!=rights[1].q | lefts[1].p!=rights[0].q | lefts[1].p!=rights[1].q",
            ],
        ),
        (
            "class Order(this.sum)
o = Order(1)
orders := [o, null]
n = 1
fine = (all x in orders: n == n or x.sum > 3)",
            "(fine ?? 7) == 7",
            &["n==null"],
        ),
    ]);
}

#[test]
fn a_value_that_can_be_missing_opens_ways_of_its_own() {
    check_listed(&[
        (
            "base = 1\nconfig = { limit: base }\npick = config.limit",
            "(pick ?? 9) > 7",
            &["config.limit>7", "config.limit==null"],
        ),
        (
            "class Part(this.size)
a = Part(null)
b = Part(0)
hall = null
spare = null
if hall.open: $Part.state = .size
else: $Part.state = b.size ?? spare.size",
            "not a.state and (any p in Part: p.state)",
            &[
                "hall.open | !a.size | b.size",
                "!a.state | hall.open | b.size",
                "!a.state | hall.open!=null | !hall.open | b.size",
                "!a.state | hall.open!=null | !hall.open | b.size==null | spare.size",
            ],
        ),
    ]);
}

#[test]
fn a_way_that_contradicts_itself_is_left_out() {
    check_listed(&[
        (
            "xs = [{ p: 1 }]\npick = (first x in xs: x.p > 3).p",
            "(pick ?? 7) == 7 and pick > 3",
            &["(first x in xs:x.p>3).p==7"],
        ),
        (
            "class Part(this.size, this.old)
a = Part(null, null)
b = Part(null, true)
open = true
if open: $Part.state = a.size ?? .old",
            "(all p in Part: p.state == 1) and b.state > 3",
            &[],
        ),
    ]);
}

#[test]
fn a_class_that_no_rule_makes_smaller_stays_filled() {
    check_listed(&[(
        "sold = false
spare = { p: 1 }
class Cup:
    this.made = 1
Cup()
if sold: delete spare",
        "not Cup.length",
        &[],
    )]);
}

#[test]
fn a_condition_that_two_rules_ask_is_one_condition() {
    check_listed(&[(
        "gate = { open: true }
shop = {}
ready = true
first = gate.open ? shop.door.open : 1
both = ready ? first : shop.door.open",
        "both",
        &[
            "gate.open | shop.door.open",
            "!ready | shop.door.open",
            "!gate.open",
        ],
    )]);
}

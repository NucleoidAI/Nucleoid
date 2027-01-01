use serde_json::json;

use super::whole::check_after;

#[test]
fn members_that_are_unknown_or_wrong_keep_every_way() {
    check_after(
        "class Order(this.sum, this.paid)
def rich(o): return o.sum > limit
def gone(o): return o.sum > 3 ? o.sum : null
limit = null
o1 = Order(1, true)
o2 = Order(null, true)
o3 = Order(1, true)",
        &[
            "limit = 0",
            "limit = 1",
            "limit = 5",
            "o1.sum = 0",
            "o1.sum = 4",
            "o1.sum = null",
            "o2.sum = 0",
            "o2.sum = 2",
            "o2.sum = 9",
            "o3.sum = 0",
            "o3.sum = 9",
            "o3.sum = null",
        ],
        &[(
            "not (all o in Order: rich(o) and gone(o) != null)",
            json!([
                ["!rich(o1)"],
                ["rich(o1)!=null", "gone(o1)==null"],
                ["rich(o1)!=null", "gone(o1)!=null", "!rich(o2)"],
                [
                    "rich(o1)!=null",
                    "gone(o1)!=null",
                    "rich(o2)!=null",
                    "gone(o2)==null"
                ],
                [
                    "rich(o1)!=null",
                    "gone(o1)!=null",
                    "rich(o2)!=null",
                    "gone(o2)!=null",
                    "!rich(o3)"
                ],
                [
                    "rich(o1)!=null",
                    "gone(o1)!=null",
                    "rich(o2)!=null",
                    "gone(o2)!=null",
                    "rich(o3)!=null",
                    "gone(o3)==null"
                ]
            ]),
        )],
    );
}

#[test]
fn members_that_rest_on_rules_of_rules_keep_every_way() {
    check_after(
        "class Item(this.price)
class Order(this.sum, this.paid, this.items)
def total(o): return o.items.sum(i -> i.price)
limit = null
every Order.sold = total($Order) > limit
every Order.open = .sold or .paid
i1 = Item(9)
i2 = Item(null)
i3 = Item(9)
o1 = Order(1, true, [i1])
o2 = Order(1, null, [i2])
o3 = Order(1, false, [i3])",
        &[
            "limit = 0",
            "limit = 5",
            "limit = 20",
            "i1.price = 1",
            "i1.price = 30",
            "i1.price = null",
            "i2.price = 1",
            "i2.price = 30",
            "i3.price = 1",
            "i3.price = 30",
            "o1.paid = null",
            "o1.paid = false",
            "o2.paid = true",
            "o2.paid = false",
            "o3.paid = true",
        ],
        &[(
            "not (all o in Order: o.open and o.sold)",
            json!([
                ["total(o1)<=limit"],
                ["total(o1)>limit", "o2.paid!=null", "total(o2)<=limit"],
                ["total(o1)>limit", "total(o2)>limit", "total(o3)<=limit"]
            ]),
        )],
    );
}

#[test]
fn members_beside_other_parts_of_the_goal_keep_every_way() {
    check_after(
        "class Order(this.sum, this.paid)
class Desk(this.sum, this.paid)
def rich(o): return o.sum > limit
limit = 5
o1 = Order(null, null)
o2 = Order(null, true)
d1 = Desk(null, null)
d2 = Desk(9, true)",
        &[
            "limit = null\no1.sum = 9",
            "limit = 1\nd1.paid = true",
            "limit = 20\nd1.paid = true",
            "d1.paid = true",
            "d1.paid = false",
            "d2.sum = null\nd1.paid = true",
            "d2.sum = 1\nd1.paid = true",
            "o1.sum = 9\no1.paid = true",
            "o1.sum = 9\no1.paid = false",
            "o1.sum = 1\no1.paid = true",
            "o1.sum = 1\no1.paid = false\no2.sum = 9",
            "o2.sum = 9",
            "o2.sum = 30\no1.paid = false",
            "o2.paid = null",
        ],
        &[(
            "(any o in Order: o.paid and rich(o)) and d1.paid \
             and (d2.sum > limit or d2.paid) \
             and (any o in Order: any d in Desk: o.paid and d.paid)",
            json!([
                [
                    "o1.paid",
                    "rich(o1)",
                    "d1.paid",
                    "d2.sum!=null",
                    "limit!=null"
                ],
                [
                    "!o1.paid",
                    "rich(o2)",
                    "d1.paid",
                    "d2.sum!=null",
                    "limit!=null"
                ],
                [
                    "o1.paid!=null",
                    "rich(o1)!=null",
                    "rich(o2)",
                    "d1.paid",
                    "d2.sum!=null",
                    "limit!=null"
                ]
            ]),
        )],
    );
}

#[test]
fn a_named_member_leaves_the_part_that_reads_the_same_list() {
    check_after(
        "n = 3\nm = 2\nxs = [3]",
        &[
            "n = null", "n = 1", "n = 5", "n = 9", "m = null", "m = 1", "m = 3", "m = 4", "m = 7",
        ],
        &[(
            "(all w in [3, 6]: n > m or (xs.length < 9 and w <= m)) and (all w in xs: w <= m)",
            json!([[
                "n>m||xs.length<9&&3<=m",
                "n>m||xs.length<9&&6<=m",
                "(all w in xs:w<=m)"
            ]]),
        )],
    );
}

#[test]
fn members_that_compute_a_null_keep_every_way() {
    check_after(
        "class Part(this.size)
def pick(v, r): return v > 3 ? r : null
u = null
k = 1
p1 = Part(1)
p2 = Part(9)
m = 0",
        &[
            "u = false",
            "u = true",
            "k = null",
            "k = 0",
            "k = 5",
            "k = 20",
            "p1.size = null",
            "p1.size = 0",
            "p1.size = 9",
            "p2.size = null",
            "p2.size = 0",
            "p2.size = 2",
            "m = null",
            "m = 4",
        ],
        &[(
            "any p in Part: (k > p.size and u) or pick(p.size, m)",
            json!([
                ["k>p1.size", "u"],
                ["k<=p1.size", "pick(p1.size,m)"],
                ["u!=null", "pick(p1.size,m)"],
                ["u", "k>p2.size"],
                [
                    "!(k>p1.size&&u||pick(p1.size,m))",
                    "k<=p2.size",
                    "pick(p2.size,m)"
                ],
                ["!pick(p1.size,m)", "u!=null", "pick(p2.size,m)"]
            ]),
        )],
    );
}

#[test]
fn a_list_that_other_parts_of_the_goal_read_keeps_every_way() {
    check_after(
        "class Item(this.price, this.checked)
i1 = Item(1, true)
i2 = Item(1, false)
i3 = Item(1, true)
xs = [i1, i2]
ys = [i3]
m = 5
c = true
d = true
every Item.dear = .price > m",
        &[
            "m = null",
            "m = 0",
            "m = 9",
            "c = null",
            "c = false",
            "d = null",
            "d = false",
            "i1.price = null",
            "i1.price = 9",
            "i1.checked = null",
            "i1.checked = false",
            "i2.price = null",
            "i2.price = 9",
            "i2.checked = true",
            "i3.price = null",
            "i3.price = 9",
        ],
        &[(
            "(all i in xs: i.dear or not i.checked) \
             and (xs.map(i -> i.price).max() > m or c) \
             and (ys.map(i -> i.price).max() > m or d)",
            json!([
                [
                    "(all i in xs:i.dear||!i.checked)",
                    "xs.map((i)=>i.price).max()>m",
                    "ys.map((i)=>i.price).max()>m"
                ],
                [
                    "(all i in xs:i.dear||!i.checked)",
                    "xs.map((i)=>i.price).max()>m",
                    "ys.map((i)=>i.price).max()<=m"
                ],
                [
                    "(all i in xs:i.dear||!i.checked)",
                    "xs.map((i)=>i.price).max()<=m",
                    "ys.map((i)=>i.price).max()>m"
                ],
                [
                    "(all i in xs:i.dear||!i.checked)",
                    "xs.map((i)=>i.price).max()<=m",
                    "ys.map((i)=>i.price).max()<=m"
                ],
                ["!i1.checked"]
            ]),
        )],
    );
}

const SHOPS: &str = "class Item(this.price)
class Shop(this.items, this.open)
def best(shop): return shop.items.map(i -> i.price).max()";

#[test]
fn a_shop_whose_items_two_conditions_name_keeps_every_way() {
    check_after(
        &format!(
            "{SHOPS}
i1 = Item(1)
i2 = Item(1)
i3 = Item(1)
s1 = Shop([i1, i2], true)
s2 = Shop([i3], true)
limit = 5
every Item.dear = .price > limit
every Shop.good = best($Shop) > limit or .open"
        ),
        &[
            "i1.price = null",
            "i1.price = 9",
            "i2.price = 9",
            "i3.price = null",
            "i3.price = 9",
            "limit = null",
            "limit = 0",
            "s1.open = false",
            "s1.open = null",
            "s2.open = false",
            "s2.open = null",
        ],
        &[(
            "any s in Shop: s.good and (any i in s.items: i.price != null and i.dear)",
            json!([
                [
                    "best(s1)>limit",
                    "(any i in s1.items:i.price!=null&&i.dear)"
                ],
                [
                    "best(s1)<=limit",
                    "(any i in s1.items:i.price!=null&&i.dear)"
                ],
                [
                    "(s1.good&&(any i in s1.items:i.price!=null&&i.dear))!=null",
                    "best(s2)<=limit",
                    "(any i in s2.items:i.price!=null&&i.dear)"
                ],
                [
                    "(s1.good&&(any i in s1.items:i.price!=null&&i.dear))!=null",
                    "best(s2)>limit",
                    "(any i in s2.items:i.price!=null&&i.dear)"
                ]
            ]),
        )],
    );
}

#[test]
fn a_shop_that_another_part_asks_to_be_open_keeps_every_way() {
    check_after(
        &format!(
            "{SHOPS}
i1 = Item(1)
i2 = Item(9)
i3 = Item(9)
s1 = Shop([i1, i2], true)
s2 = Shop([i3], true)
limit = 0"
        ),
        &[
            "i1.price = null",
            "i1.price = 9",
            "i2.price = null",
            "i2.price = 1",
            "i3.price = null",
            "i3.price = 1",
            "limit = null",
            "limit = 5",
            "limit = 9",
            "s1.open = false",
            "s1.open = null",
            "s2.open = false",
            "s2.open = null",
        ],
        &[(
            "(none s in Shop: s.open \
             and (none i in s.items: i.price > limit and s.open or best(s) > i.price)) \
             ? limit > 2 : s1.open",
            json!([
                [
                    "!(s1.open&&(none i in s1.items:i.price>limit&&s1.open||best(s1)>i.price))",
                    "!(s2.open&&(none i in s2.items:i.price>limit&&s2.open||best(s2)>i.price))",
                    "limit>2"
                ],
                ["limit>2", "!s2.open"],
                [
                    "s1.open",
                    "(none i in s1.items:i.price>limit&&s1.open||best(s1)>i.price)"
                ],
                [
                    "(s1.open&&(none i in s1.items:i.price>limit&&s1.open||best(s1)>i.price))\
                     !=null",
                    "s2.open",
                    "(none i in s2.items:i.price>limit&&s2.open||best(s2)>i.price)",
                    "s1.open"
                ]
            ]),
        )],
    );
}

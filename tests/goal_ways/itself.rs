use serde_json::json;

use super::whole::check_after;

#[test]
fn an_instance_that_meets_itself_asks_nothing_of_itself() {
    let changes = [
        "a.day = null",
        "a.day = 1",
        "a.day = 3",
        "a.day = 9",
        "b.day = null",
        "b.day = 1",
        "b.day = 5",
        "b.day = 9",
    ];
    let model = "class Order(this.day)
every Order.first = none o in Order: o.day < $Order.day
every Order.last = all o in Order: $Order.day >= o.day
every Order.late = any o in Order: o.day < $Order.day
a = Order(5)
b = Order(3)";
    check_after(
        model,
        &changes,
        &[
            ("a.first", json!([["b.day>=a.day"]])),
            ("not b.first", json!([["a.day<b.day"]])),
            ("b.last", json!([["b.day>=a.day"]])),
            ("not a.last", json!([["a.day<b.day"]])),
            ("b.late", json!([["a.day<b.day"]])),
        ],
    );
    check_after(
        &model.replace("Order(5)", "Order(null)"),
        &changes,
        &[
            ("a.first", json!([["b.day>=a.day"]])),
            ("a.last", json!([["a.day>=b.day"]])),
            ("a.late", json!([["b.day<a.day"]])),
        ],
    );
    check_after(
        "class Order(this.day)
every Order.first = none o in Order: o.day < $Order.day
a = Order(null)",
        &changes[..4],
        &[("a.first", json!([["a.day>=a.day"]]))],
    );
}

#[test]
fn a_function_of_an_instance_is_not_compared_with_itself() {
    check_after(
        "class Team(this.wins, this.draws)
def points(t): return t.wins * 3 + t.draws
every Team.leader = all t in Team: points(t) <= points($Team)
every Team.behind = any t in Team: points(t) > points($Team)
a = Team(1, 0)
b = Team(2, 1)",
        &[
            "a.wins = null",
            "a.wins = 3",
            "a.wins = 9",
            "a.draws = null",
            "a.draws = 4",
            "a.draws = 9",
            "b.wins = null",
            "b.wins = 0",
            "b.wins = 1",
            "b.draws = null",
            "b.draws = 0",
        ],
        &[
            ("a.leader", json!([["points(b)<=points(a)"]])),
            ("not a.behind", json!([["points(b)<=points(a)"]])),
            ("b.behind", json!([["points(a)>points(b)"]])),
        ],
    );
}

#[test]
fn a_person_is_in_one_room_with_others_and_not_with_itself() {
    let changes = [
        "a.room = 2",
        "a.room = 3",
        "a.room = null",
        "a.exposed = true",
        "b.room = 1",
        "b.room = 3",
        "b.exposed = true",
        "c.room = 1",
        "c.room = 2",
        "c.exposed = true",
    ];
    let model = "class Person(this.room, this.exposed)
if $Person.exposed: $Person.sick = true
if any p in Person: p != $Person and p.room == $Person.room and p.sick: $Person.sick = true
a = Person(1, false)
b = Person(2, false)
c = Person(3, false)";
    check_after(
        model,
        &changes,
        &[(
            "a.sick",
            json!([
                ["a.exposed"],
                ["b.room==a.room", "b.exposed"],
                ["b.room!=a.room", "c.room==a.room", "c.exposed"],
                ["b.exposed", "c.room==a.room", "c.exposed"]
            ]),
        )],
    );
    check_after(
        &model.replace("p != $Person and ", ""),
        &changes,
        &[("a.sick", json!([["a.exposed"]]))],
    );
}

#[test]
fn an_equality_reads_the_same_from_both_sides() {
    check_after(
        "class Seat(this.row, this.taken)
every Seat.free = none s in Seat: s.row == $Seat.row and s.taken
a = Seat(1, false)
b = Seat(1, true)
x = 4
y = 3",
        &[
            "a.row = 2",
            "a.row = null",
            "a.taken = true",
            "a.taken = null",
            "b.row = 2",
            "b.row = null",
            "b.taken = false",
            "b.taken = null",
            "x = 3",
            "x = null",
            "y = 4",
            "y = null",
        ],
        &[
            ("a.free", json!([["b.row!=a.row"], ["!b.taken"]])),
            ("x == y or y == x", json!([["x==y"]])),
            ("x == y and y != x", json!([])),
            ("x === y and y !== x", json!([])),
            (
                "x == y and y == x and a.row > 1",
                json!([["x==y", "a.row>1"]]),
            ),
        ],
    );
}

#[test]
fn a_value_differs_from_itself_only_where_it_does_so_now() {
    let changes = [
        "x = null", "x = 3", "x = 9", "x = true", "y = null", "y = 4", "y = 5", "y = 9",
    ];
    check_after(
        "x = 5\ny = 3",
        &changes,
        &[
            ("x < x", json!([])),
            ("x > x", json!([])),
            ("x != x", json!([])),
            ("x !== x", json!([])),
            ("not (x == x)", json!([])),
            ("not (x <= x)", json!([])),
            ("x != x or y == 4", json!([["y==4"]])),
            ("x <= x and y > x", json!([["y>x"]])),
            ("x == x and y == x", json!([["y==x"]])),
        ],
    );
    check_after(
        "x = null\ny = 3",
        &changes,
        &[
            ("x <= x", json!([["x<=x"]])),
            ("x == x", json!([["x==x"]])),
            ("x <= x and x > y", json!([["x>y"]])),
            ("x <= x and x < 9", json!([["x<9"]])),
            ("x == x and x == y", json!([["x==y"]])),
            ("x === x and x === y", json!([["x===y"]])),
            ("x <= x and x == y", json!([["x<=x", "x==y"]])),
            ("x == x and x === y", json!([["x==x", "x===y"]])),
            ("x != x or y == 4", json!([["x!=null", "y==4"]])),
        ],
    );
    check_after(
        "n = 0\nm = 0\ny = n / m\nb = false",
        &[
            "n = 2", "n = null", "m = 1", "m = null", "b = true", "b = null",
        ],
        &[
            ("y != y and b", json!([["b"]])),
            ("y != y and (n > 1 or b)", json!([["y!=y", "n>1"], ["b"]])),
        ],
    );
}

#[test]
fn a_function_that_counts_may_differ_from_itself() {
    check_after(
        "count = 0
b = false
def next():
  count = count + 1
  return count",
        &["b = true", "b = null"],
        &[
            ("next() < next() and b", json!([["next()<next()&&b"]])),
            ("next() > next()", json!([["next()>next()"]])),
        ],
    );
    check_after(
        "x = 3
b = false
def twice(v): return v * 2",
        &["x = 5", "x = null", "b = true", "b = null"],
        &[
            ("twice(x) > twice(x)", json!([])),
            ("b or twice(x) < twice(x)", json!([["b"]])),
        ],
    );
}

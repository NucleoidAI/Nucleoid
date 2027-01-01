use serde_json::json;

use super::binders::asked;
use super::{check, ways};

const CALLS: &str = "n = 9
m = 4
met = true
xs = [5, 2]
def one(v): return 1
def same(v): return v
def lost(v):
    if v > 3: return 1";

#[test]
fn a_call_has_to_be_known_only_where_it_can_give_null() {
    for (definition, call, can_be_null) in [
        ("def f(v): return v", "f(n)", false),
        ("def f(v): return one(v)", "f(n)", false),
        ("def f(v): return same(v)", "f(n)", false),
        ("def f(...v): return v", "f(n.size)", false),
        (
            "def f(v):\n    if v > 3: return 1\n    else: return 0",
            "f(n)",
            false,
        ),
        (
            "def f(v, w): return w > 3 ? 1 : v.length",
            "f(\"abc\",n)",
            false,
        ),
        ("def f(v, w): return w > 3 ? 1 : 1 in v", "f([1],n)", false),
        ("def f(v): return v > 3 ? 1 : null", "f(n)", true),
        ("def f(v):\n    if v > 3: return 1", "f(n)", true),
        (
            "def f(v):\n    if v > 3: return 1\n    else: return null",
            "f(n)",
            true,
        ),
        (
            "def f(v):\n    if v < 3: return null\n    return 1",
            "f(n)",
            true,
        ),
        ("def f(v):\n    v = null\n    return v", "f(n)", true),
        ("def f(v): return same()", "f(n)", true),
        ("def f(v): return v.find(x -> x > 3)", "f(xs)", true),
        (
            "def f(v, w): return w > 3 ? 1 : v.size",
            "f(\"abc\",n)",
            true,
        ),
        ("def f(v, w): return w > 3 ? 1 : 1 in v", "f(null,n)", true),
        ("def f(one): return one(n)", "f(lost)", true),
    ] {
        let model = format!("{CALLS}\n{definition}\nmet_or_called = met or {call}");
        let (known, refuted) = (format!("{call}!=null"), format!("!{call}"));
        let expected = if can_be_null {
            json!([["!met", known, refuted]])
        } else {
            json!([["!met", refuted]])
        };
        assert_eq!(ways(&model, "not met_or_called"), expected, "{model}");
    }
}

#[test]
fn a_call_that_gave_null_is_asked_by_its_outcome() {
    check(
        &format!(
            "{CALLS}
class Cup(this.size)
cup = Cup(5)
rows = null
def each(l): return l.some(x -> x > 3)
def first(l): return cup.size"
        ),
        &[
            (
                "each(rows) or n > 20",
                json!([["each(rows)"], ["!each(rows)", "n>20"]]),
            ),
            (
                "(first(1) ?? 7) < 3",
                json!([["first(1)!=null", "first(1)<3"]]),
            ),
        ],
    );
    assert_eq!(
        asked(CALLS, ("one", "lost"), "one(n) == null or n > 20"),
        json!([["lost(n)==null"], ["lost(n)!=null", "n>20"]])
    );
}

#[test]
fn a_calculation_over_a_call_asks_nothing_more_of_its_operands() {
    for (left, right, expected) in [
        (
            "null+m",
            "m",
            json!([["!(null+m)"], ["null+m!=null", "!m"]]),
        ),
        (
            "m*xs[5]",
            "m",
            json!([["m*xs[5]!=null", "!(m*xs[5])"], ["!m"]]),
        ),
        (
            "1+lost(n)*m",
            "lost(m)",
            json!([["!(1+lost(n)*m)"], ["lost(m)!=null", "!lost(m)"]]),
        ),
        (
            "-lost(n)-m+1",
            "lost(m)",
            json!([["!(-lost(n)-m+1)"], ["lost(m)!=null", "!lost(m)"]]),
        ),
        (
            "(met&&lost(n))-m+1",
            "lost(m)",
            json!([["!((met&&lost(n))-m+1)"], ["lost(m)!=null", "!lost(m)"]]),
        ),
        (
            "(met?lost(n):1)-m+1",
            "lost(m)",
            json!([["!((met?lost(n):1)-m+1)"], ["lost(m)!=null", "!lost(m)"]]),
        ),
    ] {
        let model = format!("{CALLS}\nfit = ({left}) and {right}");
        assert_eq!(ways(&model, "not fit"), expected, "{model}");
    }
}

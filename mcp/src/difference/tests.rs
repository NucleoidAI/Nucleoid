use nucleoid::Runtime;
use serde_json::{Value, json};

use super::Difference;
use crate::render::Renderer;

fn changes(before: &str, code: &str) -> Value {
    let mut runtime = Runtime::new();
    runtime.run(before).unwrap();
    let old = runtime.state.clone();
    runtime.run(code).unwrap();
    let mut renderer = Renderer::new(&runtime.state, 10_000);
    let changes = Difference::between(&old, &runtime.state).render(&mut renderer);
    serde_json::to_value(changes).unwrap()
}

#[test]
fn a_change_inside_an_object_is_a_change_of_its_variable() {
    let before = "o = {a: 1, b: {c: 2}}\nxs = [{d: 3}]\ntwin = o";
    assert_eq!(
        changes(before, "o.b.c = 5"),
        json!({ "changed": { "o": { "a": 1, "b": { "c": 5 } } } })
    );
    assert_eq!(
        changes(before, "xs := [{d: 4}]"),
        json!({ "changed": { "xs": [{ "d": 4 }] } })
    );
    assert_eq!(changes(before, "xs := [{d: 3}]"), json!({}));
}

#[test]
fn objects_that_point_at_each_other_are_shown_by_name() {
    let names = ["a", "b", "c", "d", "e", "f"];
    let mut ring: Vec<String> = names.iter().map(|name| format!("{name} = {{}}")).collect();
    for name in names {
        let others: Vec<&str> = names.into_iter().filter(|other| *other != name).collect();
        ring.push(format!("{name}.to = [{}]", others.join(", ")));
    }
    let ring = ring.join("\n");
    let changed = changes("x = 1", &ring);
    let link = |name: &str| json!({ "$ref": name });
    assert_eq!(
        changed["changed"]["a"],
        json!({ "to": [link("b"), link("c"), link("d"), link("e"), link("f")] })
    );
    assert_eq!(changes(&ring, "x = 1"), json!({ "changed": { "x": 1 } }));
    assert_eq!(
        changes(&ring, "b.to = [a]"),
        json!({ "changed": { "b": { "to": [link("a")] } } })
    );
}

#[test]
fn nameless_objects_that_contain_themselves_are_compared_once() {
    let ring = "o = {x: {}}\no.x.y = [o.x, o.x, o.x]";
    assert_eq!(changes(ring, "n = 1"), json!({ "changed": { "n": 1 } }));
}

#[test]
fn a_value_that_is_no_number_does_not_change() {
    assert_eq!(
        changes("n = 0 / 0", "x = 1"),
        json!({ "changed": { "x": 1 } })
    );
}

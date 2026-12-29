use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::client::Client;

const README: &str = include_str!("../../README.md");
const MANIFEST: &str = include_str!("../../bundle/manifest.json");

fn blocks(language: &str) -> Vec<&'static str> {
    README
        .split("```")
        .skip(1)
        .step_by(2)
        .filter_map(|block| block.strip_prefix(language)?.strip_prefix('\n'))
        .collect()
}

fn tools(client: &mut Client) -> BTreeSet<String> {
    let listed = client.request("tools/list", json!({}));
    names(&listed["result"]["tools"])
}

fn names(tools: &Value) -> BTreeSet<String> {
    let tools = tools.as_array().unwrap().iter();
    tools
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_example_gives_the_results_shown() {
    let mut client = Client::legacy(&[]);
    let [program, change] = blocks("nuc")[..] else {
        panic!("the example has changed");
    };
    let begun = client.run(program);
    let world = begun.world();
    let changed = client.run_in(&world, change);
    for (answer, shown) in [begun, changed].iter().zip(blocks("json")) {
        let mut shown: Value = serde_json::from_str(shown).unwrap();
        shown["world_id"] = json!(world);
        assert_eq!(answer.json(), shown);
    }
    let refused = client.run_in(&world, "lab.temp = 90").json();
    assert_eq!(refused["error"]["message"], "too hot");
    let supposed = client.run_in(&world, "suppose lab.target = 16: lab.heating");
    assert_eq!(supposed.json()["value"], false);
    let reasons = client.run_in(&world, "(why lab.heating).map(.node)");
    assert_eq!(
        reasons.json()["value"],
        json!(["lab.heating", "lab.temp", "lab.target"])
    );
}

#[test]
fn every_tool_is_listed_in_the_readme_and_in_the_bundle() {
    let tools = tools(&mut Client::legacy(&[]));
    let rows = README.lines().filter_map(|line| {
        let name = line.strip_prefix("| `nucleoid_")?.split('`').next()?;
        Some(format!("nucleoid_{name}"))
    });
    assert_eq!(rows.collect::<BTreeSet<_>>(), tools);
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    assert_eq!(names(&manifest["tools"]), tools);
}

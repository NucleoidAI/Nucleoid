use std::path::PathBuf;
use std::time::Duration;

use rmcp::ServerHandler;
use serde_json::Value;

use super::Server;
use crate::process::Launcher;

const MAX_DESCRIPTION: usize = 1024;
const MAX_INSTRUCTIONS: usize = 2048;
const MAX_OPENING: usize = 512;
const UNREADABLE: [&str; 5] = ["$ref", "$defs", "anyOf", "oneOf", "allOf"];

fn check(path: &str, schema: &Value) {
    let schema = schema
        .as_object()
        .unwrap_or_else(|| panic!("{path} is no object: {schema}"));
    for key in UNREADABLE {
        assert!(!schema.contains_key(key), "{path} uses {key}");
    }
    assert!(schema["type"].is_string(), "{path} has several types");
    assert_ne!(schema.get("default"), Some(&Value::Null), "{path}");
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        for (name, property) in properties {
            let path = format!("{path}.{name}");
            assert!(property["description"].is_string(), "{path} is undescribed");
            check(&path, property);
        }
    }
}

#[test]
fn every_client_can_read_the_tools() {
    let tools = Server::tool_router().list_all();
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        [
            "nucleoid_docs",
            "nucleoid_guide",
            "nucleoid_inspect",
            "nucleoid_run",
            "nucleoid_undo"
        ]
    );
    for tool in &tools {
        let description = tool.description.as_deref().unwrap();
        let length = description.chars().count();
        assert!((1..=MAX_DESCRIPTION).contains(&length), "{}", tool.name);
        check(
            &tool.name,
            &serde_json::to_value(&tool.input_schema).unwrap(),
        );
    }
}

#[test]
fn the_instructions_survive_the_shortest_limits() {
    let launcher = Launcher::new(PathBuf::new(), Duration::ZERO, 0);
    let instructions = Server::new(launcher).get_info().instructions.unwrap();
    let (opening, _) = instructions.split_once("\n\n").unwrap();
    assert!(opening.chars().count() <= MAX_OPENING);
    assert!(opening.contains("nucleoid_guide"));
    assert!(instructions.chars().count() <= MAX_INSTRUCTIONS);
}

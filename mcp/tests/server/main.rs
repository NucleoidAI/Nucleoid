mod client;
mod readme;

use std::time::Duration;

use client::{Client, LEGACY, MODERN};
use serde_json::{Value, json};

const ROOMS: &str = r#"class Room(this.name, this.temp, this.target = 21)
every Room.heating = .temp < .target
if any Room.temp > 40: throw "too hot"
hall = Room("hall", 18)
lab = Room("lab", 23)
cold = Room.filter(.heating).length"#;

const FOREVER: &str = "repeat 90000: repeat 90000: k := 1";
const HUGE: &str =
    "s := \"x\"\nrepeat 40: s := s + s\nrepeat 40: t := s.split(\"\")\nrepeat 9: t := t.concat(t)";

#[test]
fn a_client_of_either_era_is_served() {
    let mut legacy = Client::new(&[]);
    let server = legacy.initialize(LEGACY);
    let mut modern = Client::modern(&[]);
    let discovered = modern.request("server/discover", json!({}));
    let versions = discovered["result"]["supportedVersions"]
        .as_array()
        .unwrap();
    assert!(versions.contains(&json!(MODERN)), "{discovered}");
    for result in [&server["result"], &discovered["result"]] {
        let instructions = result["instructions"].as_str().unwrap();
        assert!(instructions.starts_with("Nucleoid is a logic language"));
        assert!(result["capabilities"]["tools"].is_object(), "{result}");
    }
    assert_eq!(server["result"]["serverInfo"]["name"], "nucleoid");
    for mut client in [legacy, modern] {
        let tools = client.request("tools/list", json!({}));
        assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 5);
        assert_eq!(client.run("1 + 1").json(), json!({ "value": 2 }));
    }
}

#[test]
fn a_world_lives_on_between_runs() {
    let mut client = Client::legacy(&[]);
    let begun = client.run(ROOMS);
    let world = begun.world();
    assert_eq!(
        begun.json(),
        json!({
            "world_id": world,
            "value": 1,
            "created": { "Room": {
                "hall": { "name": "hall", "temp": 18, "target": 21, "heating": true },
                "lab": { "name": "lab", "temp": 23, "target": 21, "heating": false },
            } },
            "changed": { "cold": 1 },
        })
    );
    assert_eq!(
        client.run_in(&world, "lab.temp = 19").json(),
        json!({
            "world_id": world,
            "value": 19,
            "changed": { "cold": 2, "lab.temp": 19, "lab.heating": true },
        })
    );
    assert_eq!(
        client.run_in(&world, "Room.remove(hall)").json(),
        json!({ "world_id": world, "value": null, "changed": { "cold": 1 }, "removed": ["hall"] })
    );
}

#[test]
fn a_refused_run_leaves_the_world_as_it_was() {
    let mut client = Client::legacy(&[]);
    let world = client.run(ROOMS).world();
    let before = client.inspect(&world, "state").text;
    let refused = client.run_in(&world, "lab.temp = 30\nhall.temp = 90");
    assert!(refused.failed);
    let refused = refused.json();
    assert_eq!(refused["error"]["message"], "too hot");
    assert_eq!(refused["error"]["line"], 2);
    assert_eq!(refused["error"]["source"], "hall.temp = 90");
    assert_eq!(refused["note"], "Nothing from this run was kept.");
    assert_eq!(client.inspect(&world, "state").text, before);
}

#[test]
fn a_question_starts_no_world_and_changes_none() {
    let mut client = Client::legacy(&[]);
    assert_eq!(
        client.run("[1, 2].map(x => x * 2)").json(),
        json!({ "value": [2, 4] })
    );
    let world = client.run(ROOMS).world();
    let before = client.inspect(&world, "source").text;
    for question in [
        "why hall.heating",
        "Room.map(.name)",
        "suppose hall.temp = 30: cold",
        "({a: 1})",
    ] {
        let answer = client.run_in(&world, question);
        assert!(!answer.failed, "{}", answer.text);
        let answer = answer.json();
        assert!(answer.get("changed").is_none(), "{question}: {answer}");
        assert!(answer.get("created").is_none(), "{question}: {answer}");
    }
    assert_eq!(client.inspect(&world, "source").text, before);
    let listed = client.call("nucleoid_inspect", json!({})).json();
    assert_eq!(
        listed,
        json!({ "worlds": [{
            "world_id": world,
            "changes": 1,
            "begins": "class Room(this.name, this.temp, this.target = 21)",
        }] })
    );
}

#[test]
fn a_misspelt_property_is_pointed_out() {
    let mut client = Client::legacy(&[]);
    let world = client.run(ROOMS).world();
    for code in ["hall.temprature", "warm = hall.temprature"] {
        let answer = client.run_in(&world, code).json();
        assert_eq!(answer["value"], Value::Null);
        let note = answer["note"].as_str().unwrap();
        assert!(note.starts_with("Read, but not set: `hall.temprature`."));
    }
}

#[test]
fn an_id_in_the_code_is_pointed_out() {
    let mut client = Client::legacy(&[]);
    let world = client.run(ROOMS).world();
    for code in [format!("id = \"{world}\"\n1"), format!("{world}.hall.temp")] {
        let answer = client.run_in(&world, &code).json();
        let note = answer["note"].as_str().unwrap();
        assert!(note.contains("argument `world_id`"), "{note}");
    }
    let answer = client.run(&format!("world_id = \"{world}\"\nlab.temp = 5"));
    assert!(answer.failed);
    assert_eq!(answer.json()["error"]["kind"], "MisplacedId");
}

#[test]
fn a_mistake_points_to_the_guide_until_it_was_read() {
    const UNREAD: &str = "Read nucleoid_guide before you go on";
    let mut client = Client::legacy(&[]);
    let world = client.run(ROOMS).world();
    let is_advised = |client: &mut Client, code: &str| {
        let answer = client.run_in(&world, code).json();
        let note = answer["note"].as_str().unwrap_or_default();
        note.contains(UNREAD)
    };
    for code in ["x = = 1", "nowhere + 1", "hall.temprature"] {
        assert!(is_advised(&mut client, code), "{code}");
    }
    for code in ["hall.temp", "hall.temp = 99"] {
        assert!(!is_advised(&mut client, code), "{code}");
    }
    client.call("nucleoid_guide", json!({}));
    for code in ["x = = 1", "nowhere + 1", "hall.temprature"] {
        assert!(!is_advised(&mut client, code), "{code}");
    }
}

#[test]
fn a_program_sent_twice_is_pointed_to_its_first_world() {
    let mut client = Client::legacy(&[]);
    let first = client.run(ROOMS).world();
    let second = client.run(ROOMS).json();
    assert_ne!(second["world_id"], json!(first));
    let note = second["note"].as_str().unwrap();
    assert!(note.contains(&first), "{note}");
    client.run_in(&first, "lab.temp = 5");
    let second = second["world_id"].as_str().unwrap();
    client.run_in(second, "lab.temp = 6");
    assert!(client.run(ROOMS).json().get("note").is_none());
}

#[test]
fn a_program_that_runs_again_without_effect_is_no_second_change() {
    let mut client = Client::legacy(&[]);
    let program = "hall = 18\ncold = hall < 20\ncold";
    let world = client.run(program).world();
    let again = client.run_in(&world, program).json();
    assert_eq!(again["value"], true);
    let note = again["note"].as_str().unwrap();
    assert!(note.contains("already run"), "{note}");
    let undo = json!({ "world_id": world });
    assert!(!client.call("nucleoid_undo", undo.clone()).failed);
    assert!(client.call("nucleoid_undo", undo).failed);
}

#[test]
fn an_unknown_world_and_bad_arguments_are_tool_errors() {
    let mut client = Client::legacy(&[]);
    let answer = client.run_in("w-nowhere", "1");
    assert!(answer.failed);
    let answer = answer.json();
    assert_eq!(answer["error"]["kind"], "UnknownWorld");
    let message = answer["error"]["message"].as_str().unwrap();
    assert!(message.contains("leave `world_id` out"), "{message}");
    let answer = client.call("nucleoid_run", json!({}));
    assert!(answer.failed);
    assert!(
        answer.text.contains("missing field `code`"),
        "{}",
        answer.text
    );
}

#[test]
fn the_source_of_a_world_builds_it_again() {
    let mut client = Client::legacy(&[]);
    let world = client.run(ROOMS).world();
    client.run_in(&world, "for room in Room: room.temp := room.temp + 1");
    client.run_in(&world, "Room(\"attic\", 12)");
    client.run_in(&world, "if cold > 1: warning = \"cold\"");
    client.run_in(&world, "else: warning = \"fine\"");
    let source = client.inspect(&world, "source").text;
    let twin = client.run(&source).world();
    assert_ne!(twin, world);
    let variables = |client: &mut Client, world: &str| {
        let state = client.inspect(world, "state").json();
        state["variables"].clone()
    };
    assert_eq!(
        variables(&mut client, &world),
        variables(&mut client, &twin)
    );
}

#[test]
fn undo_goes_back_run_by_run() {
    let mut client = Client::legacy(&[]);
    let world = client.run(ROOMS).world();
    client.run_in(&world, "Room(\"attic\", 12)");
    let before = client.inspect(&world, "state").text;
    client.run_in(&world, "Room(\"cellar\", 9)\nlab.temp = 5");
    let undone = client
        .call("nucleoid_undo", json!({ "world_id": world }))
        .json();
    assert_eq!(undone["undone"], "Room(\"cellar\", 9)\nlab.temp = 5");
    assert_eq!(client.inspect(&world, "state").text, before);
    for _ in 0..2 {
        assert!(
            !client
                .call("nucleoid_undo", json!({ "world_id": world }))
                .failed
        );
    }
    let answer = client.call("nucleoid_undo", json!({ "world_id": world }));
    assert!(answer.failed);
    assert_eq!(answer.json()["error"]["kind"], "NothingToUndo");
}

#[test]
fn an_endless_run_is_stopped_and_the_world_survives() {
    let mut client = Client::legacy(&["--timeout", "1"]);
    let world = client.run(ROOMS).world();
    client.run_in(&world, "Room(\"attic\", 12)");
    let before = client.inspect(&world, "state").text;
    let answer = client.run_in(&world, &format!("lab.temp = 1\n{NESTED}"));
    assert!(answer.failed, "{}", answer.text);
    assert_eq!(answer.json()["error"]["kind"], "Timeout", "{}", answer.text);
    assert_eq!(client.inspect(&world, "state").text, before);
}

const NESTED: &str = "x := []\nrepeat 90000: x := [x]";

#[test]
fn a_run_that_needs_too_much_memory_is_stopped_and_the_world_survives() {
    let mut client = Client::legacy(&["--memory", "64"]);
    let world = client.run(ROOMS).world();
    let before = client.inspect(&world, "state").text;
    let answer = client.run_in(&world, HUGE);
    assert!(answer.failed, "{}", answer.text);
    assert_eq!(
        answer.json()["error"]["kind"],
        "MemoryLimit",
        "{}",
        answer.text
    );
    assert_eq!(client.inspect(&world, "state").text, before);
}

#[test]
fn a_run_with_too_many_steps_is_refused() {
    let mut client = Client::legacy(&["--timeout", "300"]);
    let answer = client.run(FOREVER);
    assert!(answer.failed);
    let answer = answer.json();
    assert_eq!(answer["error"]["message"], "Step limit exceeded");
    assert!(answer["error"]["hint"].is_string(), "{answer}");
}

#[test]
fn a_cancelled_run_stops_and_the_server_goes_on() {
    let mut client = Client::legacy(&["--timeout", "60"]);
    let world = client.run(ROOMS).world();
    let before = client.inspect(&world, "state").text;
    let id = client.start("nucleoid_run", json!({ "code": NESTED, "world_id": world }));
    std::thread::sleep(Duration::from_millis(300));
    client.write(&json!({
        "jsonrpc": "2.0",
        "method": "notifications/cancelled",
        "params": { "requestId": id },
    }));
    let started = std::time::Instant::now();
    assert_eq!(client.inspect(&world, "state").text, before);
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn the_server_ends_with_its_input() {
    let mut client = Client::legacy(&["--timeout", "60"]);
    client.start("nucleoid_run", json!({ "code": NESTED }));
    std::thread::sleep(Duration::from_millis(300));
    let (status, elapsed, errors) = client.close();
    assert!(status.success(), "{status}: {errors}");
    assert!(elapsed < Duration::from_secs(10), "{elapsed:?}");
    assert_eq!(errors, "");
}

#[test]
fn worlds_run_side_by_side() {
    let mut client = Client::legacy(&["--timeout", "3"]);
    let world = client.run(ROOMS).world();
    let slow = client.start("nucleoid_run", json!({ "code": NESTED }));
    let started = std::time::Instant::now();
    assert_eq!(client.run_in(&world, "cold").json()["value"], 1);
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(client.finish(slow).json()["error"]["kind"], "Timeout");
}

#[test]
fn a_world_put_to_rest_comes_back_as_it_was() {
    let mut client = Client::legacy(&[]);
    let first = client
        .run(&format!("{ROOMS}\nstart = Date.now()\nRoom(\"attic\", 12)"))
        .world();
    let before = client.inspect(&first, "state").text;
    for number in 0..6 {
        client.run(&format!("x = {number}"));
    }
    assert_eq!(client.inspect(&first, "state").text, before);
}

#[test]
fn the_documentation_answers() {
    let mut client = Client::legacy(&[]);
    let guide = client.call("nucleoid_guide", json!({})).text;
    assert!(guide.starts_with("# Nucleoid guide"));
    let found = client.call("nucleoid_docs", json!({ "query": ":=" })).text;
    assert!(found.contains("name := expression"), "{found}");
}

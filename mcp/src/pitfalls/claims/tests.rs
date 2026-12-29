use super::idle_claims;

const ROOMS: &str = "class Room(this.name, this.temp)\nhall = Room(\"hall\", 18)\n";

#[test]
fn a_claim_that_states_nothing_is_found() {
    for claim in [
        "every Room.temp >= 0",
        "all Room.temp >= 0 and all Room.temp < 40",
        "not any Room.temp > 40",
        "every r in Room: r.temp >= 0",
        "at least 1 r in Room: r.temp >= 0",
        "hall.temp == 18",
    ] {
        let code = format!("{ROOMS}{claim}\nhall.temp");
        assert_eq!(idle_claims(&code), [format!("`{claim}`")]);
    }
    assert_eq!(
        idle_claims("every Room.temp >= 0"),
        ["`every Room.temp >= 0`"]
    );
}

#[test]
fn rules_actions_and_answers_are_no_idle_claims() {
    for code in [
        "every Room.hot = .temp > 30\nhall.hot",
        "if any Room.temp > 40: throw \"too hot\"\nhall.temp",
        "Room(\"lab\", 23)\nxs = [3, 1]\nxs.push(4)\nRoom.length",
        "all r in Room: r.temp >= 0",
        "hall.temp == 18",
        "Room.filter(r => r.temp > 20)",
        "x = 1\n# every Room.temp >= 0\nx",
    ] {
        assert_eq!(idle_claims(code), [""; 0], "{code}");
    }
}

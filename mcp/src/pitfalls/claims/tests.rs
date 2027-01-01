use nucleoid::Runtime;
use nucleoid::state::State;

const ROOMS: &str = "class Room(this.name, this.temp)\nhall = Room(\"hall\", 18)\n";

fn idle_claims(code: &str) -> Vec<String> {
    super::idle_claims(code, &State::new())
}

fn claims_after(code: &str) -> Vec<String> {
    let mut runtime = Runtime::new();
    runtime.run(code).expect(code);
    super::idle_claims(code, &runtime.state)
}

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

#[test]
fn a_generator_in_any_or_all_states_as_little_as_a_quantifier() {
    for claim in [
        "any(r.temp > 20 for r in Room)",
        "all(\n    r.temp >= 0\n    for r in Room\n)",
        "all(r.temp >= 0 for r in Room) and hall.temp > 10",
    ] {
        let question = format!("{ROOMS}{claim}");
        assert_eq!(claims_after(&question), [""; 0]);
        let code = format!("{question}\nhall.temp");
        assert_eq!(claims_after(&code), [format!("`{claim}`")]);
    }
}

#[test]
fn a_call_of_the_programs_own_any_is_no_claim() {
    for own in [
        "seen = []\ndef any(values): seen.push(values)",
        "seen = []\nany = values => seen.push(values)",
        "class any(this.values)",
    ] {
        let call = "any(r.temp > 20 for r in Room)";
        let code = format!("{ROOMS}{own}\n{call}\nhall.temp");
        assert_eq!(claims_after(&code), [""; 0], "{code}");
    }
}

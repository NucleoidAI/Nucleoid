use nucleoid::Runtime;

use super::program;
use crate::protocol::Entry;

fn entries(codes: &[&str]) -> Vec<Entry> {
    codes
        .iter()
        .map(|code| Entry {
            code: (*code).to_owned(),
            time: 0,
            objects: 0,
        })
        .collect()
}

#[test]
fn runs_follow_each_other_line_by_line() {
    assert_eq!(
        program(&entries(&["x = 1\n\n", "y = x + 1"])),
        "x = 1\ny = x + 1\n"
    );
}

#[test]
fn a_run_that_would_join_the_one_before_is_kept_apart() {
    for codes in [
        ["x = 5\nif x > 9:\n    y = 1", "    z = 3"],
        ["xs = [1]\nxs", "[0]"],
        ["x = 5\nif x > 9: y = 1", "else: y = 2"],
    ] {
        let entries = entries(&codes);
        let mut apart = Runtime::new();
        let outcomes: Vec<bool> = codes.iter().map(|code| apart.run(code).is_ok()).collect();
        if outcomes != [true, true] {
            continue;
        }
        let program = program(&entries);
        let mut together = Runtime::new();
        together.run(&program).unwrap();
        let names = |runtime: &Runtime| -> Vec<(String, String)> {
            runtime
                .state
                .variables()
                .map(|(name, value)| (name.to_owned(), value.to_string()))
                .collect()
        };
        assert_eq!(names(&apart), names(&together), "{program}");
    }
}

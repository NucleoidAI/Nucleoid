use std::fmt::Write;

use super::*;

const INPUTS: &[&str] = &[
    "class Room",
    "$Room.area = $Room.width * $Room.depth",
    "r = Room(width=2, depth=3)",
    "x = 1; y = 2; delete x; x = 3",
    "r.width = 5",
    "total = r.area + 1",
    "rooms = Room.length",
    "s = Room(width=1, depth=4)",
    "delete total",
    "enum Color: RED, GREEN",
    "f = 1\nf = 2\nf = 3",
    "first = f@0",
];

fn world(runtime: &Runtime) -> String {
    format!("{:?}\n{:?}", runtime.state, runtime.graph)
}

fn contents(runtime: &Runtime) -> String {
    format!(
        "{:?}\n{:?}",
        runtime.state,
        runtime.graph.nodes().collect::<Vec<_>>()
    )
}

fn session(inputs: &[&str]) -> (Runtime, UndoHistory) {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    for input in inputs {
        history.run(&mut runtime, input).unwrap();
    }
    (runtime, history)
}

fn counts(history: &UndoHistory) -> Vec<usize> {
    history
        .steps
        .iter()
        .chain(history.undone.iter().rev())
        .map(|step| step.changes)
        .collect()
}

fn assignments(prefix: &str, count: usize) -> String {
    let mut source = String::new();
    for index in 0..count {
        writeln!(source, "{prefix}{index} = {index}").unwrap();
    }
    source
}

#[test]
fn redo_brings_back_the_world_before_the_undos_and_undo_again_the_world_after_them() {
    let (mut runtime, mut history) = session(INPUTS);
    history.clear(&mut runtime);
    history.run(&mut runtime, "after = 1").unwrap();
    let total = INPUTS.len() + 2;
    for undone in 0..=total {
        let before = world(&runtime);
        for _ in 0..undone {
            assert!(history.undo(&mut runtime).starts_with("Undid '"));
        }
        let after_undo = world(&runtime);
        for _ in 0..undone {
            assert!(history.redo(&mut runtime).starts_with("Redid '"));
        }
        assert_eq!(world(&runtime), before, "{undone}");
        for _ in 0..undone {
            assert!(history.undo(&mut runtime).starts_with("Undid '"));
        }
        assert_eq!(world(&runtime), after_undo, "{undone}");
        for _ in 0..undone {
            assert!(history.redo(&mut runtime).starts_with("Redid '"));
        }
        assert_eq!(world(&runtime), before, "{undone}");
        assert_eq!(history.redo(&mut runtime), NOTHING_TO_REDO);
    }
}

#[test]
fn undo_and_redo_move_steps_without_changing_their_counts() {
    let (mut runtime, mut history) = session(INPUTS);
    let steps = counts(&history);
    let changes = history.changes;
    for _ in 0..5 {
        assert_ne!(history.undo(&mut runtime), NOTHING_TO_UNDO);
        assert_eq!(
            (counts(&history), history.changes),
            (steps.clone(), changes)
        );
    }
    assert_eq!(history.undone.len(), 5);
    for _ in 0..3 {
        assert_ne!(history.redo(&mut runtime), NOTHING_TO_REDO);
        assert_eq!(
            (counts(&history), history.changes),
            (steps.clone(), changes)
        );
    }
    assert_eq!(
        (history.steps.len(), history.undone.len()),
        (INPUTS.len() - 2, 2)
    );
}

#[test]
fn redo_replies_name_the_step_and_nothing_is_redone_without_an_undo() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    assert_eq!(history.redo(&mut runtime), NOTHING_TO_REDO);
    history.run(&mut runtime, "a = 1").unwrap();
    history
        .load(&mut runtime, ".load model.nuc", "b = a + 1\nb")
        .unwrap();
    history.run(&mut runtime, "if a > 0:\n    c = 3\n").unwrap();
    assert_eq!(history.redo(&mut runtime), NOTHING_TO_REDO);
    let undone: Vec<String> = (0..3).map(|_| history.undo(&mut runtime)).collect();
    assert_eq!(
        undone,
        [
            "Undid 'if a > 0: ...'.",
            "Undid '.load model.nuc'.",
            "Undid 'a = 1'."
        ]
    );
    let redone: Vec<String> = (0..4).map(|_| history.redo(&mut runtime)).collect();
    assert_eq!(
        redone,
        [
            "Redid 'a = 1'.",
            "Redid '.load model.nuc'.",
            "Redid 'if a > 0: ...'.",
            NOTHING_TO_REDO
        ]
    );
    assert_eq!(runtime.run("a + b + c").unwrap(), Value::number(6));
}

#[test]
fn a_new_step_forgets_the_undone_steps_and_inputs_that_change_nothing_keep_them() {
    let (mut runtime, mut history) = session(&["a = 1", "b = 2", "c = 3"]);
    history.undo(&mut runtime);
    history.undo(&mut runtime);
    let before = contents(&runtime);
    history.run(&mut runtime, "a + 1").unwrap();
    history.run(&mut runtime, "assert(a, 1)").unwrap();
    assert!(history.run(&mut runtime, "missing").is_err());
    assert!(history.run(&mut runtime, "z = 1\nmissing").is_err());
    assert!(history.run(&mut runtime, "x = [1,, 2]").is_err());
    assert!(history.load(&mut runtime, ".load none.nuc", "a").is_ok());
    assert_eq!(contents(&runtime), before);
    assert_eq!(history.undone.len(), 2);
    assert_eq!(history.redo(&mut runtime), "Redid 'b = 2'.");
    history.run(&mut runtime, "d = 4").unwrap();
    assert!(history.undone.is_empty());
    assert_eq!(history.redo(&mut runtime), NOTHING_TO_REDO);
    assert_eq!(
        history.changes,
        history.steps.iter().map(|step| step.changes).sum::<usize>()
    );
    assert!(runtime.run("c").is_err());

    history.undo(&mut runtime);
    history.clear(&mut runtime);
    assert!(history.undone.is_empty());
    history.undo(&mut runtime);
    history.undo(&mut runtime);
    history
        .load(&mut runtime, ".load more.nuc", "e = 5")
        .unwrap();
    assert!(history.undone.is_empty());
}

#[test]
fn a_new_step_forgets_the_undone_steps_before_the_change_budget_trims_older_ones() {
    let mut probe = Runtime::new();
    let (_, sample) = probe.run_undoable(&assignments("p", 100)).unwrap();
    let lines = MAX_UNDO_CHANGES * 3 / 5 / (sample.len() / 100);
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    history.run(&mut runtime, "first = 1").unwrap();
    history.run(&mut runtime, &assignments("b", lines)).unwrap();
    let big = history.steps.back().unwrap().changes;
    for _ in 0..2 {
        assert_eq!(history.undo(&mut runtime), "Undid 'b0 = 0 ...'.");
        assert_eq!(history.redo(&mut runtime), "Redid 'b0 = 0 ...'.");
        assert_eq!(history.steps.len(), 2);
    }
    assert_eq!(history.undo(&mut runtime), "Undid 'b0 = 0 ...'.");
    history.run(&mut runtime, &assignments("m", lines)).unwrap();
    let medium = history.steps.back().unwrap().changes;
    assert!(history.changes + big > MAX_UNDO_CHANGES, "{big} {medium}");
    assert!(history.changes <= MAX_UNDO_CHANGES, "{}", history.changes);
    assert_eq!(history.steps.len(), 2);
    assert!(history.undone.is_empty());
    assert_eq!(history.undo(&mut runtime), "Undid 'm0 = 0 ...'.");
    assert_eq!(history.undo(&mut runtime), "Undid 'first = 1'.");
}

#[test]
fn the_bound_covers_the_steps_that_undo_and_redo_can_reach() {
    let inputs: Vec<String> = (1..=MAX_UNDO_STEPS + 5)
        .map(|index| format!("v{index} = {index}"))
        .collect();
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    for input in &inputs {
        history.run(&mut runtime, input).unwrap();
    }
    for _ in 0..MAX_UNDO_STEPS {
        assert_ne!(history.undo(&mut runtime), NOTHING_TO_UNDO);
    }
    assert_eq!(history.undo(&mut runtime), NOTHING_TO_UNDO);
    assert_eq!(history.undone.len(), MAX_UNDO_STEPS);
    assert_eq!(history.program().count(), 5);
    for _ in 0..MAX_UNDO_STEPS {
        assert_ne!(history.redo(&mut runtime), NOTHING_TO_REDO);
    }
    assert_eq!(history.redo(&mut runtime), NOTHING_TO_REDO);
    assert_eq!(history.steps.len(), MAX_UNDO_STEPS);
    assert_eq!(history.program().collect::<Vec<_>>(), inputs);
}

#[test]
fn redoing_clear_swaps_the_cleared_world_back() {
    let (mut runtime, mut history) = session(&INPUTS[..4]);
    let before = world(&runtime);
    history.clear(&mut runtime);
    let cleared = world(&runtime);
    assert_eq!(history.undo(&mut runtime), "Undid '.clear'.");
    assert_eq!(world(&runtime), before);
    assert_eq!(history.redo(&mut runtime), "Redid '.clear'.");
    assert_eq!(world(&runtime), cleared);
    assert_eq!(history.undo(&mut runtime), "Undid '.clear'.");
    assert_eq!(world(&runtime), before);
}

#[test]
fn the_program_follows_undo_and_redo_and_never_holds_forgotten_text() {
    let (mut runtime, mut history) = session(&["a = 1", "b = 2"]);
    let program =
        |history: &UndoHistory| -> Vec<String> { history.program().map(str::to_owned).collect() };
    history.undo(&mut runtime);
    assert_eq!(program(&history), ["a = 1"]);
    history.redo(&mut runtime);
    assert_eq!(program(&history), ["a = 1", "b = 2"]);
    history.clear(&mut runtime);
    assert_eq!(program(&history), Vec::<String>::new());
    history.undo(&mut runtime);
    assert_eq!(program(&history), ["a = 1", "b = 2"]);
    history.redo(&mut runtime);
    assert_eq!(program(&history), Vec::<String>::new());
    history.undo(&mut runtime);
    history.undo(&mut runtime);
    history.run(&mut runtime, "c = 3").unwrap();
    assert_eq!(program(&history), ["a = 1", "c = 3"]);
    assert_eq!(history.redo(&mut runtime), NOTHING_TO_REDO);
}

use super::*;

fn world(runtime: &Runtime) -> String {
    format!(
        "{:?}\n{:?}",
        runtime.state,
        runtime.graph.nodes().collect::<Vec<_>>()
    )
}

fn instances(count: usize) -> String {
    format!("k = 0\nwhile k < {count}:\n    Item(n=k)\n    k = k + 1")
}

fn undo_all(history: &mut UndoHistory, runtime: &mut Runtime) -> Vec<String> {
    let mut messages = Vec::new();
    for _ in 0..=MAX_UNDO_STEPS {
        let message = history.undo(runtime);
        if message == NOTHING_TO_UNDO {
            return messages;
        }
        messages.push(message);
    }
    panic!("the history kept more than {MAX_UNDO_STEPS} steps: {messages:?}");
}

#[test]
fn undo_restores_the_state_and_graph_from_before_each_input() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    let inputs = [
        "class Room",
        "$Room.area = $Room.width * $Room.depth",
        "r = Room(width=2, depth=3)",
        "r.width = 5",
        "total = r.area + 1",
        "s = Room(width=1, depth=4)",
        "\nif r.area > 10:\n    big = r.area\n",
    ];
    let mut worlds = Vec::new();
    for input in inputs {
        worlds.push(world(&runtime));
        history.run(&mut runtime, input).unwrap();
    }
    let summaries = [
        "class Room",
        "$Room.area = $Room.width * $Room.depth",
        "r = Room(width=2, depth=3)",
        "r.width = 5",
        "total = r.area + 1",
        "s = Room(width=1, depth=4)",
        "if r.area > 10: ...",
    ];
    for (summary, before) in summaries.iter().zip(worlds).rev() {
        assert_eq!(history.undo(&mut runtime), format!("Undid '{summary}'."));
        assert_eq!(world(&runtime), before, "{summary}");
    }
    assert_eq!(history.undo(&mut runtime), NOTHING_TO_UNDO);
    assert_eq!(world(&runtime), world(&Runtime::new()));
}

#[test]
fn undoing_a_delete_restores_the_declaration_its_value_and_its_dependencies() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    for input in [
        "class Room",
        "$Room.area = $Room.width * $Room.depth",
        "r = Room(width=2, depth=3)",
        "total = r.area + 1",
        "s = Room(width=1, depth=4)",
    ] {
        history.run(&mut runtime, input).unwrap();
    }
    let nodes = format!("{:?}", runtime.graph.nodes().collect::<Vec<_>>());
    history.run(&mut runtime, "delete total").unwrap();
    assert!(!runtime.state.has_variable("total"));
    assert_eq!(history.undo(&mut runtime), "Undid 'delete total'.");
    assert_eq!(
        format!("{:?}", runtime.graph.nodes().collect::<Vec<_>>()),
        nodes
    );
    assert_eq!(runtime.state.variable("total"), Some(&Value::number(7)));
    history.run(&mut runtime, "r.width = 5").unwrap();
    assert_eq!(runtime.run("total").unwrap(), Value::number(16));
    assert_eq!(runtime.run("total@first").unwrap(), Value::number(7));
}

#[test]
fn failed_and_unchanging_inputs_leave_the_history_alone() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    history.run(&mut runtime, "a = 1").unwrap();
    let after = world(&runtime);
    assert!(history.run(&mut runtime, "b = missing").is_err());
    assert!(history.run(&mut runtime, "b = 2\nmissing").is_err());
    assert!(history.run(&mut runtime, "x = [1,, 2]").is_err());
    history.run(&mut runtime, "a + 1").unwrap();
    history.run(&mut runtime, "assert(a, 2)").unwrap();
    assert_eq!(world(&runtime), after);
    assert_eq!(runtime.take_assertions().len(), 1);
    assert_eq!(runtime.assertions_run(), 1);
    assert_eq!(undo_all(&mut history, &mut runtime), ["Undid 'a = 1'."]);
}

#[test]
fn the_history_keeps_the_most_recent_steps_up_to_its_bound() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    let extra = 7;
    for index in 0..MAX_UNDO_STEPS + extra {
        history
            .run(&mut runtime, &format!("v{index} = {index}"))
            .unwrap();
    }
    let undone = undo_all(&mut history, &mut runtime);
    let expected: Vec<String> = (extra..MAX_UNDO_STEPS + extra)
        .rev()
        .map(|index| format!("Undid 'v{index} = {index}'."))
        .collect();
    assert_eq!(undone, expected);
    for index in 0..MAX_UNDO_STEPS + extra {
        assert_eq!(
            runtime.state.has_variable(&format!("v{index}")),
            index < extra
        );
    }
}

#[test]
fn older_steps_go_once_the_kept_steps_exceed_the_change_budget() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    history.run(&mut runtime, "class Item").unwrap();
    let mut sizes = vec![history.changes];
    for count in [
        MAX_UNDO_CHANGES / 10,
        3,
        MAX_UNDO_CHANGES / 5,
        1,
        MAX_UNDO_CHANGES / 8,
    ] {
        history.run(&mut runtime, &instances(count)).unwrap();
        sizes.push(history.steps.back().unwrap().changes);
        let mut total = 0;
        let kept = sizes
            .iter()
            .rev()
            .take_while(|size| {
                total += *size;
                total <= MAX_UNDO_CHANGES
            })
            .count()
            .max(1);
        assert_eq!(history.steps.len(), kept, "{sizes:?}");
        assert!(history.changes <= MAX_UNDO_CHANGES || history.steps.len() == 1);
    }
    assert!(history.steps.len() < sizes.len(), "{sizes:?}");
}

#[test]
fn a_step_larger_than_the_change_budget_is_kept_alone() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    history.run(&mut runtime, "class Item").unwrap();
    history.run(&mut runtime, "first = 1").unwrap();
    history
        .run(&mut runtime, &instances(MAX_UNDO_CHANGES / 4))
        .unwrap();
    assert!(history.changes > MAX_UNDO_CHANGES, "{}", history.changes);
    assert_eq!(undo_all(&mut history, &mut runtime), ["Undid 'k = 0 ...'."]);
    assert!(runtime.state.has_variable("first"));
    assert!(runtime.state.has_class("Item"));
    assert!(!runtime.state.has_variable("k"));
}

#[test]
fn clear_is_undone_whole_and_weighs_what_it_cleared() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    history.run(&mut runtime, "class Item").unwrap();
    history.run(&mut runtime, "first = 1").unwrap();
    let before = world(&runtime);
    history.clear(&mut runtime);
    assert_eq!(world(&runtime), world(&Runtime::new()));
    history.run(&mut runtime, "second = 2").unwrap();
    assert_eq!(history.undo(&mut runtime), "Undid 'second = 2'.");
    assert_eq!(history.undo(&mut runtime), "Undid '.clear'.");
    assert_eq!(world(&runtime), before);

    history
        .run(&mut runtime, "$Item.double = $Item.n * 2")
        .unwrap();
    history
        .run(&mut runtime, &instances(MAX_UNDO_CHANGES / 2))
        .unwrap();
    assert!(runtime.graph.nodes().count() > MAX_UNDO_CHANGES);
    history.clear(&mut runtime);
    assert_eq!(history.undo(&mut runtime), "Undid '.clear'.");
    history.clear(&mut runtime);
    history.run(&mut runtime, "second = 2").unwrap();
    assert_eq!(
        undo_all(&mut history, &mut runtime),
        ["Undid 'second = 2'."]
    );
    assert!(!runtime.state.has_class("Item"));
}

#[test]
fn a_load_command_takes_the_rest_of_its_line_as_the_path() {
    for (command, path) in [
        (".load model.nuc", "model.nuc"),
        (".load    model.nuc   ", "model.nuc"),
        (".load\tsub/model.nuc", "sub/model.nuc"),
        (
            ".load dir with space/my  model.nuc",
            "dir with space/my  model.nuc",
        ),
        (".load \"model.nuc\"", "\"model.nuc\""),
        (".load ~/model.nuc", "~/model.nuc"),
        (".load .load", ".load"),
    ] {
        assert_eq!(
            Load::parse(command),
            Some(Load::File(PathBuf::from(path))),
            "{command}"
        );
    }
    for command in [".load", ".load ", ".load\t \t"] {
        assert_eq!(Load::parse(command), Some(Load::Usage), "{command:?}");
    }
    assert_eq!(
        Load::Usage.read().map_err(|error| error.to_string()),
        Err("Usage: .load FILE".to_owned())
    );
    for command in [
        ".loadx",
        ".load:x",
        ".load.nuc",
        ".loading x",
        ".Load x",
        ".LOAD x",
        "load x",
        " .load x",
        ".lo",
        "",
    ] {
        assert_eq!(Load::parse(command), None, "{command:?}");
    }
}

#[test]
fn a_loaded_file_is_one_step_named_by_its_command() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    let before = world(&runtime);
    let value = history
        .load(&mut runtime, ".load model.nuc", "a = 1\nb = a + 1\nb")
        .unwrap();
    assert_eq!(value, Value::number(2));
    let loaded = world(&runtime);
    history
        .load(&mut runtime, ".load query.nuc", "a + b")
        .unwrap();
    let error = history
        .load(&mut runtime, ".load failing.nuc", "c = 1\nmissing")
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "ReferenceError: missing is not defined (line 2, column 1)"
    );
    assert_eq!(world(&runtime), loaded);
    assert_eq!(
        undo_all(&mut history, &mut runtime),
        ["Undid '.load model.nuc'."]
    );
    assert_eq!(world(&runtime), before);
}

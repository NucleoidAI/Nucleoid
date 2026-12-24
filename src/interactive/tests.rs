use std::io::{self, BufWriter, ErrorKind, Write};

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

fn program(history: &UndoHistory) -> Vec<&str> {
    history.program().collect()
}

fn texts(history: &UndoHistory) -> Vec<&Arc<str>> {
    history
        .settled
        .iter()
        .chain(history.steps.iter().filter_map(|step| step.input.text()))
        .collect()
}

#[test]
fn the_program_holds_the_text_each_step_ran_in_order() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    assert_eq!(program(&history), Vec::<&str>::new());
    history.run(&mut runtime, "class Room").unwrap();
    assert!(history.run(&mut runtime, "r = Room(); missing").is_err());
    history.run(&mut runtime, "r = Room(width=2)\n").unwrap();
    history.run(&mut runtime, "r.width + 1").unwrap();
    history.run(&mut runtime, "assert(r.width, 2)").unwrap();
    history
        .load(
            &mut runtime,
            ".load model.nuc",
            "r.width = 3\r\nlabel = \"a\"\r\n",
        )
        .unwrap();
    history
        .load(&mut runtime, ".load query.nuc", "r.width")
        .unwrap();
    assert!(
        history
            .load(&mut runtime, ".load failing.nuc", "s = 1\nmissing")
            .is_err()
    );
    assert_eq!(
        program(&history),
        [
            "class Room",
            "r = Room(width=2)\n",
            "r.width = 3\r\nlabel = \"a\"\r\n"
        ]
    );
    assert_eq!(
        undo_all(&mut history, &mut runtime),
        [
            "Undid '.load model.nuc'.",
            "Undid 'r = Room(width=2)'.",
            "Undid 'class Room'."
        ]
    );
    assert_eq!(program(&history), Vec::<&str>::new());
    assert_eq!(runtime.assertions_run(), 1);
}

#[test]
fn loaded_facts_are_one_step_and_join_the_program_as_their_statements() {
    let facts = "{\"a\": [1, \"${b}\"], \"b\": -2}";
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    history
        .run(&mut runtime, "b = 1\nif b > 20: throw \"high\"")
        .unwrap();
    let before = world(&runtime);
    for _ in 0..2 {
        let value = history
            .load(&mut runtime, ".load facts.json", facts)
            .unwrap();
        assert_eq!(value, Value::number(-2));
    }
    let loaded = world(&runtime);
    assert!(history.run(&mut runtime, facts).is_err());
    for refused in ["{\"a\": 1, \"b\": 21}", "{\"a\": 1,}"] {
        assert!(
            history
                .load(&mut runtime, ".load refused.json", refused)
                .is_err()
        );
    }
    assert_eq!(world(&runtime), loaded);
    let text = "a = [1, \"\\${b}\"]\nb = -2\n";
    assert_eq!(program(&history)[1..], [text, text]);
    let kept = texts(&history);
    assert!(Arc::ptr_eq(kept[1], kept[2]));
    for _ in 0..2 {
        assert_eq!(history.undo(&mut runtime), "Undid '.load facts.json'.");
    }
    assert_eq!(world(&runtime), before);
}

#[test]
fn undo_takes_a_text_out_and_undoing_a_clear_restores_the_program_it_emptied() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::new(vec![Arc::from("o = 0\n"), Arc::from("# notes")]);
    assert_eq!(program(&history), ["o = 0\n", "# notes"]);
    history.run(&mut runtime, "a = 1").unwrap();
    history.run(&mut runtime, "b = 2").unwrap();
    assert_eq!(history.undo(&mut runtime), "Undid 'b = 2'.");
    assert_eq!(program(&history), ["o = 0\n", "# notes", "a = 1"]);
    history.clear(&mut runtime);
    assert_eq!(program(&history), Vec::<&str>::new());
    history.run(&mut runtime, "c = 3").unwrap();
    history.clear(&mut runtime);
    history.run(&mut runtime, "d = 4").unwrap();
    assert_eq!(program(&history), ["d = 4"]);
    assert_eq!(history.undo(&mut runtime), "Undid 'd = 4'.");
    assert_eq!(history.undo(&mut runtime), "Undid '.clear'.");
    assert_eq!(program(&history), ["c = 3"]);
    assert_eq!(history.undo(&mut runtime), "Undid 'c = 3'.");
    assert_eq!(history.undo(&mut runtime), "Undid '.clear'.");
    assert_eq!(program(&history), ["o = 0\n", "# notes", "a = 1"]);
    assert!(runtime.state.has_variable("a"));
    assert_eq!(undo_all(&mut history, &mut runtime), ["Undid 'a = 1'."]);
    assert_eq!(program(&history), ["o = 0\n", "# notes"]);
}

#[test]
fn forgotten_steps_stay_in_the_program_and_a_forgotten_clear_empties_it_for_good() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::new(vec![Arc::from("o = 0")]);
    let extra = 10;
    let inputs: Vec<String> = (0..MAX_UNDO_STEPS + extra)
        .map(|index| format!("v{index} = {index}"))
        .collect();
    for input in &inputs {
        history.run(&mut runtime, input).unwrap();
    }
    let all: Vec<&str> = std::iter::once("o = 0")
        .chain(inputs.iter().map(String::as_str))
        .collect();
    assert_eq!(program(&history), all);
    assert_eq!(history.settled.len(), extra + 1);
    assert_eq!(undo_all(&mut history, &mut runtime).len(), MAX_UNDO_STEPS);
    assert_eq!(program(&history), all[..=extra]);

    history.clear(&mut runtime);
    for input in &inputs[..MAX_UNDO_STEPS - 1] {
        history.run(&mut runtime, input).unwrap();
    }
    assert_eq!(history.steps.len(), MAX_UNDO_STEPS);
    assert_eq!(history.settled.len(), extra + 1);
    history.run(&mut runtime, "w = 1").unwrap();
    assert_eq!(history.settled, Vec::<Arc<str>>::new());
    let after: Vec<&str> = inputs[..MAX_UNDO_STEPS - 1]
        .iter()
        .map(String::as_str)
        .chain(["w = 1"])
        .collect();
    assert_eq!(program(&history), after);
    assert_eq!(undo_all(&mut history, &mut runtime).len(), MAX_UNDO_STEPS);
    assert_eq!(program(&history), Vec::<&str>::new());
    assert!(!runtime.state.has_variable("v0"));
}

#[test]
fn a_loaded_text_shares_an_equal_text_the_program_keeps() {
    let mut runtime = Runtime::new();
    let opening = "counter = 0\n";
    let model = "counter = counter + 1\n";
    let mut history = UndoHistory::new(vec![Arc::from(opening)]);
    runtime.run(opening).unwrap();
    for _ in 0..3 {
        history
            .load(&mut runtime, ".load model.nuc", model)
            .unwrap();
    }
    history.run(&mut runtime, model).unwrap();
    history
        .load(&mut runtime, ".load other.nuc", "counter = counter + 2")
        .unwrap();
    history
        .load(&mut runtime, ".load base.nuc", opening)
        .unwrap();
    let kept = texts(&history);
    assert_eq!(kept.len(), 7);
    assert!(Arc::ptr_eq(kept[1], kept[2]) && Arc::ptr_eq(kept[1], kept[3]));
    assert!(!Arc::ptr_eq(kept[4], kept[1]));
    assert_eq!(kept[4], kept[1]);
    assert!(!Arc::ptr_eq(kept[5], kept[1]));
    assert!(Arc::ptr_eq(kept[6], kept[0]));

    for _ in 0..MAX_UNDO_STEPS {
        history
            .load(&mut runtime, ".load other.nuc", "counter = counter + 2")
            .unwrap();
    }
    history
        .load(&mut runtime, ".load model.nuc", model)
        .unwrap();
    let kept = texts(&history);
    assert_eq!(history.settled.len(), 8);
    assert!(Arc::ptr_eq(kept[kept.len() - 1], kept[1]));
    assert!(Arc::ptr_eq(kept[kept.len() - 2], kept[5]));
    assert_eq!(Arc::strong_count(kept[1]), 4);
}

#[test]
fn a_loaded_text_is_shared_only_with_an_equal_text() {
    let mut runtime = Runtime::new();
    let mut history = UndoHistory::default();
    for source in ["n = 1 + 2", "n = 2 + 1", "n = 1 + 2"] {
        history
            .load(&mut runtime, ".load model.nuc", source)
            .unwrap();
    }
    assert_eq!(program(&history), ["n = 1 + 2", "n = 2 + 1", "n = 1 + 2"]);
    let kept = texts(&history);
    assert!(!Arc::ptr_eq(kept[0], kept[1]));
    assert!(Arc::ptr_eq(kept[0], kept[2]));
}

#[test]
fn a_save_command_takes_the_rest_of_its_line_as_the_path() {
    for (command, path) in [
        (".save model.nuc", "model.nuc"),
        (".save    model.nuc   ", "model.nuc"),
        (".save\tsub/model.nuc", "sub/model.nuc"),
        (
            ".save dir with space/my  model.nuc",
            "dir with space/my  model.nuc",
        ),
        (".save \"model.nuc\"", "\"model.nuc\""),
        (".save ~/model.nuc", "~/model.nuc"),
        (".save .save", ".save"),
    ] {
        assert_eq!(
            Save::parse(command),
            Some(Save::File(PathBuf::from(path))),
            "{command}"
        );
        assert_eq!(Load::parse(command), None, "{command}");
    }
    for command in [".save", ".save ", ".save\t \t"] {
        assert_eq!(Save::parse(command), Some(Save::Usage), "{command:?}");
    }
    assert_eq!(
        UndoHistory::default()
            .save(&Save::Usage)
            .map_err(|error| error.to_string()),
        Err("Usage: .save FILE".to_owned())
    );
    for command in [
        ".savex",
        ".save:x",
        ".save.nuc",
        ".saved x",
        ".Save x",
        ".SAVE x",
        "save x",
        " .save x",
        ".sa",
        ".load x",
        "",
    ] {
        assert_eq!(Save::parse(command), None, "{command:?}");
    }
}

fn contents(texts: &[&str]) -> (String, usize) {
    let mut file = Vec::new();
    let inputs = save::write_program(texts.iter().copied(), &mut file).unwrap();
    (String::from_utf8(file).unwrap(), inputs)
}

#[test]
fn the_file_ends_each_text_with_one_line_feed_and_skips_empty_texts() {
    assert_eq!(contents(&[]), (String::new(), 0));
    assert_eq!(
        contents(&[
            "a = 1",
            "",
            " \t\r\n\u{c}",
            "b = 2\r\n\r\n  \n",
            "c = 3 # note"
        ]),
        ("a = 1\nb = 2\nc = 3 # note\n".to_owned(), 3)
    );
    assert_eq!(
        contents(&["s = \"x\r\ny\"\r\nt = 1\r\n"]),
        ("s = \"x\r\ny\"\r\nt = 1\n".to_owned(), 1)
    );
    assert_eq!(contents(&["    g = 2\n"]), ("    g = 2\n".to_owned(), 1));
    assert_eq!(
        contents(&["# only a comment", "x = \u{a0}"]),
        ("# only a comment\npass\nx = \u{a0}\n".to_owned(), 2)
    );
}

#[test]
fn pass_separates_texts_only_where_layout_would_join_them() {
    for header in [
        "class Room:",
        "class Room(width):",
        "class Room extends Base:",
        "class Room: Base",
        "class Room:;",
        "class Room: ;",
        "class Room:\n;",
        "class Room: Base\n;",
        "x = 1; class Room:",
        "if ready: class Room:",
        "if ready: class Room: Base",
        "class Room: # no body yet",
        "class Room:\r\n",
        "class Room(width=1, this.depth): Base",
        "if ready:\n    class Room:",
        "if ready:\n    class Room: Base",
    ] {
        assert_eq!(
            contents(&[header, "r = Room()"]),
            (format!("{}\npass\nr = Room()\n", header.trim_end()), 2),
            "{header:?}"
        );
    }
    for plain in [
        "class Room",
        "class Room extends Base",
        "class Room: pass",
        "class Room: Base;",
        "class Room: width = 1",
        "label = \"class Room:\"",
        "note = 1 # class Room:",
        "x = ready ? a : b",
        "size: Number",
        "def f():\n    return 1",
        "if ready:\n    class Room",
    ] {
        assert_eq!(
            contents(&[plain, "r = Room()"]),
            (format!("{plain}\nr = Room()\n"), 2),
            "{plain:?}"
        );
    }
    assert_eq!(
        contents(&["def f():\n    return 1\n", "    g = f()"]),
        ("def f():\n    return 1\npass\n    g = f()\n".to_owned(), 2)
    );
    assert_eq!(
        contents(&["a = 1", "\n# lead\n\n  b = 2\nc = 3"]),
        ("a = 1\npass\n\n# lead\n\n  b = 2\nc = 3\n".to_owned(), 2)
    );
    assert_eq!(
        contents(&["class Room:", "    size = 2"]),
        ("class Room:\npass\n    size = 2\n".to_owned(), 2)
    );
    assert_eq!(
        contents(&["class Room:", "# a comment", "", "  r = Room()"]),
        (
            "class Room:\npass\n# a comment\npass\n  r = Room()\n".to_owned(),
            3
        )
    );
    assert_eq!(
        contents(&["a = 1", "class Room:"]),
        ("a = 1\nclass Room:\n".to_owned(), 2)
    );
    assert_eq!(
        contents(&["x = \u{a0}", "y = 1"]),
        ("x = \u{a0}\npass\ny = 1\n".to_owned(), 2)
    );
}

struct Disk {
    written: Vec<u8>,
    room: usize,
}

impl Write for Disk {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.room == 0 {
            return Err(ErrorKind::StorageFull.into());
        }
        let taken = bytes.len().min(self.room);
        self.written.extend_from_slice(&bytes[..taken]);
        self.room -= taken;
        Ok(taken)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn write_with_room(room: usize, texts: &[&str]) -> (io::Result<usize>, Vec<u8>) {
    let mut disk = Disk {
        written: Vec::new(),
        room,
    };
    let inputs = save::write_program(texts.iter().copied(), BufWriter::new(&mut disk));
    (inputs, disk.written)
}

#[test]
fn a_write_that_fails_part_way_is_reported_even_from_the_buffer() {
    let texts = ["a = 1", "class Room:", "b = 2"];
    let file = b"a = 1\nclass Room:\npass\nb = 2\n";
    let (inputs, written) = write_with_room(file.len(), &texts);
    assert_eq!(inputs.unwrap(), 3);
    assert_eq!(written, file);
    for room in [0, 1, 8, file.len() - 1] {
        let (inputs, written) = write_with_room(room, &texts);
        assert_eq!(inputs.unwrap_err().kind(), ErrorKind::StorageFull, "{room}");
        assert_eq!(written, file[..room], "{room}");
    }
    let long = "x = 1\n".repeat(4_000);
    let (inputs, written) = write_with_room(10_000, &[long.as_str()]);
    assert_eq!(inputs.unwrap_err().kind(), ErrorKind::StorageFull);
    assert_eq!(written, long.as_bytes()[..10_000]);
}

struct Flaky {
    written: Vec<u8>,
    calls: usize,
    failing: usize,
}

impl Write for Flaky {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.calls += 1;
        if self.calls == self.failing {
            return Err(ErrorKind::TimedOut.into());
        }
        self.written.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn write_failing_at(failing: usize, texts: &[&str]) -> (io::Result<usize>, Flaky) {
    let mut flaky = Flaky {
        written: Vec::new(),
        calls: 0,
        failing,
    };
    let inputs = save::write_program(texts.iter().copied(), &mut flaky);
    (inputs, flaky)
}

#[test]
fn a_save_stops_at_the_first_write_that_fails() {
    let texts = ["a = 1", "class Room:", "b = 2"];
    let (inputs, whole) = write_failing_at(0, &texts);
    assert_eq!(inputs.unwrap(), 3);
    assert_eq!(whole.written, b"a = 1\nclass Room:\npass\nb = 2\n");
    for failing in 1..=whole.calls {
        let (inputs, flaky) = write_failing_at(failing, &texts);
        assert_eq!(inputs.unwrap_err().kind(), ErrorKind::TimedOut, "{failing}");
        assert_eq!(flaky.calls, failing, "{failing}");
        assert!(whole.written.starts_with(&flaky.written), "{failing}");
    }
}

use std::time::{SystemTime, UNIX_EPOCH};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use ratatui::{Terminal, backend::TestBackend};

use super::*;

fn key(app: &mut App, runtime: &mut Runtime, code: KeyCode, modifiers: KeyModifiers) -> bool {
    app.event(Event::Key(KeyEvent::new(code, modifiers)), runtime)
}

fn run(app: &mut App, runtime: &mut Runtime, source: &str) {
    app.editor = editor::new(source);
    assert!(!key(app, runtime, KeyCode::F(5), KeyModifiers::NONE));
}

#[test]
fn comments_reach_terminal_submission_indentation_and_diagnostics() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.editor = editor::new("def half value => // header:");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('j'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines()[1], "    ");
    app.editor.insert_str("value /* units */ / 2");
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    run(&mut app, &mut runtime, "half(10) // result");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "5");

    app.editor = editor::new("if true:\n    /* doc\n                    */    if true:");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('j'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines()[3], "        ");
    app.editor.insert_str("5");
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "5");

    app.editor = editor::new("/* open\nif true:");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('j'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines()[2], "");
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(
        app.entries.last().unwrap().output.text(View::Text),
        "SyntaxError: Unterminated block comment (line 1, column 1)"
    );
    run(&mut app, &mut runtime, ".clear");
    run(&mut app, &mut runtime, "/* done */ 7");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "7");
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn is_assignments_reach_terminal_submission_and_survive_clear() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.editor = editor::new("if true:");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('j'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines()[1], "    ");
    app.editor.insert_str("status is OPEN");
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    run(&mut app, &mut runtime, "label is status");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "OPEN");
    run(&mut app, &mut runtime, "OPEN = \"open\"");
    run(&mut app, &mut runtime, "label");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "open");
    run(&mut app, &mut runtime, ".clear");
    run(&mut app, &mut runtime, "other is 'x'");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "x");
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn conditional_words_reach_terminal_submission_and_survive_clear() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "ready = false");
    app.editor = editor::new("if true:");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('j'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines()[1], "    ");
    app.editor
        .insert_str("status is OPEN if ready else WAITING");
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    run(&mut app, &mut runtime, "status");
    assert_eq!(
        app.entries.last().unwrap().output.text(View::Text),
        "WAITING"
    );
    run(&mut app, &mut runtime, "ready = true");
    run(&mut app, &mut runtime, "OPEN = \"open\"");
    run(&mut app, &mut runtime, "status");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "open");
    run(&mut app, &mut runtime, ".clear");
    run(&mut app, &mut runtime, "other is YES if true else NO");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "YES");
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn item_words_reach_terminal_submission_and_survive_clear() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.editor = editor::new("if true:");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('j'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines()[1], "    ");
    app.editor.insert_str("colors is [RED, GREEN]");
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    run(&mut app, &mut runtime, "colors[0]");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "RED");
    run(&mut app, &mut runtime, "RED = \"red\"");
    run(&mut app, &mut runtime, "colors[0]");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "red");
    run(&mut app, &mut runtime, ".clear");
    run(&mut app, &mut runtime, "pair is {left: YES}");
    run(&mut app, &mut runtime, "pair.left");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "YES");
    run(&mut app, &mut runtime, "late = [YES]");
    assert_eq!(
        app.entries.last().unwrap().output.text(View::Text),
        "ReferenceError: YES is not defined (line 1, column 1)"
    );
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn at_variables_reach_terminal_submission_and_indent_colon_free_headers() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "x = 2");
    run(&mut app, &mut runtime, "C = 2");
    app.editor = editor::new("if x is @C");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('j'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines()[1], "    ");
    app.editor.insert_str("y is @x + 1");
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    run(&mut app, &mut runtime, "y");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "3");
    run(&mut app, &mut runtime, ".clear");
    run(&mut app, &mut runtime, "b is @c + 3");
    assert_eq!(
        app.entries.last().unwrap().output.text(View::Text),
        "ReferenceError: c is not defined (line 1, column 1)"
    );
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn enter_preserves_pasted_indentation_and_never_executes_blank_lines() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for line in [
        "class Person(name):",
        "    this.name = name",
        "    this.active = true",
        "",
    ] {
        app.editor.insert_str(line);
        key(&mut app, &mut runtime, KeyCode::Enter, KeyModifiers::NONE);
    }
    assert_eq!(
        app.editor.lines(),
        [
            "class Person(name):",
            "    this.name = name",
            "    this.active = true",
            "",
            ""
        ]
    );
    assert!(app.entries.is_empty());
    assert!(!runtime.state.has_class("Person"));
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert!(runtime.state.has_class("Person"));
    run(
        &mut app,
        &mut runtime,
        "person = Person(\"Ada\")\nperson.name",
    );
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "Ada");
}

#[test]
fn indented_newlines_open_a_while_suite_and_submission_runs_the_loop_once() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for line in ["count = 0", "while count < 3:"] {
        app.editor.insert_str(line);
        key(
            &mut app,
            &mut runtime,
            KeyCode::Char('j'),
            KeyModifiers::CONTROL,
        );
    }
    app.editor.insert_str("count = count + 1");
    assert_eq!(
        app.editor.lines(),
        ["count = 0", "while count < 3:", "    count = count + 1"]
    );
    assert!(app.entries.is_empty());
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(
        runtime.state.variable("count"),
        Some(&nucleoid::Value::Number(3.0))
    );
    run(&mut app, &mut runtime, "count = 0\ncount");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "0");
}

#[test]
fn paste_waits_for_submission_and_history_restores_multiline_drafts() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.event(Event::Paste("a = 1\r\nb = a + 1".into()), &mut runtime);
    assert!(!runtime.state.has_variable("a"));
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert!(runtime.state.has_variable("b"));
    app.editor = editor::new("unfinished\n    draft");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('p'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines(), ["a = 1", "b = a + 1"]);
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('n'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines(), ["unfinished", "    draft"]);
}

#[test]
fn selector_programs_show_written_paths_in_results_and_graph_diagnostics() {
    let mut app = App::new(false, true);
    let mut runtime = Runtime::new();
    run(
        &mut app,
        &mut runtime,
        "class Bid(amount): this.amount = amount\nBid(5)\nif Bid.some(.amount):\n    open = true\ntop = Bid.max(.amount)\n(why top)[0].rule",
    );
    let entry = app.entries.last().unwrap();
    for view in [View::Text, View::Json, View::Table] {
        assert!(
            entry.output.text(view).contains("top = Bid.max(.amount)"),
            "{}",
            entry.output.text(view)
        );
    }
    assert!(
        entry.diagnostics.contains("if(Bid.some(.amount))"),
        "{}",
        entry.diagnostics
    );
    assert!(!entry.diagnostics.contains("function()"));
}

#[test]
fn settings_errors_and_clear_preserve_runtime_and_result_history() {
    let mut app = App::new(true, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "value = 7");
    run(&mut app, &mut runtime, ".table on");
    assert!(app.view == View::Table);
    run(&mut app, &mut runtime, ".graph on");
    run(&mut app, &mut runtime, "value");
    assert!(
        app.entries
            .last()
            .unwrap()
            .diagnostics
            .contains("logic graph")
    );
    run(&mut app, &mut runtime, ".json invalid");
    assert!(app.entries.last().unwrap().output.is_error(app.view));
    run(&mut app, &mut runtime, "value = (");
    assert_eq!(
        runtime.state.variable("value"),
        Some(&nucleoid::Value::Number(7.0))
    );
    run(&mut app, &mut runtime, ".clear");
    assert!(!runtime.state.has_variable("value"));
    assert_eq!(app.entries[0].output.text(View::Text), "7");
    app.editor = editor::new(".exit");
    assert!(app.submit(&mut runtime));
}

#[test]
fn keyboard_completion_cancellation_and_release_events_do_not_submit() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.editor = editor::new("Math.sq");
    app.edited(&runtime);
    key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
    assert_eq!(app.editor.lines(), ["Math.sqrt"]);
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('c'),
        KeyModifiers::CONTROL,
    );
    assert!(app.editor.is_empty());
    let release =
        KeyEvent::new_with_kind(KeyCode::Enter, KeyModifiers::NONE, KeyEventKind::Release);
    assert!(!app.event(Event::Key(release), &mut runtime));
    assert!(app.entries.is_empty());
    assert!(key(
        &mut app,
        &mut runtime,
        KeyCode::Char('d'),
        KeyModifiers::CONTROL
    ));
}

#[test]
fn familiar_undo_redo_and_cut_paste_shortcuts_work_in_the_editor() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('x'),
        KeyModifiers::NONE,
    );
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('z'),
        KeyModifiers::CONTROL,
    );
    assert!(app.editor.is_empty());
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('y'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines(), ["x"]);
    app.editor.select_all();
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('x'),
        KeyModifiers::CONTROL,
    );
    assert!(app.editor.is_empty());
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('v'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines(), ["x"]);
}

#[test]
fn selected_code_indents_without_replacing_or_running_it() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    let source = "value = 7\nvalue + 1";
    app.editor = editor::new(source);
    app.editor.select_all();
    app.editor.set_yank_text("previous cut");

    key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
    assert_eq!(app.editor.lines(), ["    value = 7", "    value + 1"]);
    assert!(app.editor.is_selecting());
    for (width, height) in [(40, 12), (100, 30)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let screen: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect();
        assert!(screen.contains("Tab indent"));
        assert!(screen.contains("Shift-Tab unindent"));
        assert!(screen.contains("F5 run"));
        assert!(screen.contains("Ctrl-Q quit"));
    }
    key(
        &mut app,
        &mut runtime,
        KeyCode::BackTab,
        KeyModifiers::SHIFT,
    );
    assert_eq!(app.editor.lines().join("\n"), source);
    assert_eq!(app.editor.yank_text(), "previous cut");

    for _ in 0..2 {
        key(
            &mut app,
            &mut runtime,
            KeyCode::Char('z'),
            KeyModifiers::CONTROL,
        );
    }
    assert_eq!(app.editor.lines(), ["    value = 7", "    value + 1"]);
    for _ in 0..2 {
        key(
            &mut app,
            &mut runtime,
            KeyCode::Char('y'),
            KeyModifiers::CONTROL,
        );
    }
    assert_eq!(app.editor.lines().join("\n"), source);
    assert!(app.entries.is_empty());
    assert!(!runtime.state.has_variable("value"));

    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(app.entries.len(), 1);
    assert_eq!(app.entries[0].output.text(View::Text), "8");
}

#[test]
fn unindenting_recalled_input_keeps_the_edited_buffer() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.history.push("    value = 7".into());
    app.editor = editor::new("unfinished draft");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('p'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines(), ["    value = 7"]);
    key(
        &mut app,
        &mut runtime,
        KeyCode::BackTab,
        KeyModifiers::SHIFT,
    );
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('n'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines(), ["value = 7"]);
    assert_eq!(app.draft, "unfinished draft");
    assert!(app.entries.is_empty());
}

#[test]
fn windows_control_enter_is_a_pasted_lf_not_an_execution_shortcut() {
    for mode in [Mode::Editor, Mode::Chat] {
        let mut app = App::new(false, false);
        let mut runtime = Runtime::new();
        app.set_mode(mode);
        app.editor = editor::new("value = 7");
        key(
            &mut app,
            &mut runtime,
            KeyCode::Enter,
            KeyModifiers::CONTROL,
        );
        if cfg!(windows) {
            assert_eq!(app.editor.lines(), ["value = 7", ""]);
            assert!(app.entries.is_empty());
            assert!(!runtime.state.has_variable("value"));
        } else {
            assert_eq!(app.entries.len(), 1);
            assert!(runtime.state.has_variable("value"));
        }
    }
}

#[test]
fn result_focus_scrolls_output_without_editing_or_recalling() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "value = 7");
    app.editor = editor::new("    ");
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    assert!(app.focus == Focus::Result);
    for code in [
        KeyCode::Backspace,
        KeyCode::Char('x'),
        KeyCode::Enter,
        KeyCode::Tab,
        KeyCode::Down,
        KeyCode::Down,
        KeyCode::Up,
        KeyCode::Right,
    ] {
        assert!(!key(&mut app, &mut runtime, code, KeyModifiers::NONE));
    }
    assert_eq!(app.editor.lines(), ["    "]);
    assert!(app.history_index.is_none());
    assert_eq!((app.scroll, app.horizontal), (1, 1));
    key(&mut app, &mut runtime, KeyCode::End, KeyModifiers::NONE);
    assert_eq!(app.scroll, u16::MAX);
    key(&mut app, &mut runtime, KeyCode::Home, KeyModifiers::NONE);
    assert_eq!((app.scroll, app.horizontal), (0, 0));

    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    assert!(app.focus == Focus::Editor);
    key(
        &mut app,
        &mut runtime,
        KeyCode::Backspace,
        KeyModifiers::NONE,
    );
    assert_eq!(app.editor.lines(), [""]);
    app.editor = editor::new("x");
    assert!(!key(
        &mut app,
        &mut runtime,
        KeyCode::Char('d'),
        KeyModifiers::CONTROL
    ));
    assert_eq!(app.editor.lines(), ["x"]);

    key(&mut app, &mut runtime, KeyCode::F(2), KeyModifiers::NONE);
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    assert!(app.focus == Focus::Result);
    key(&mut app, &mut runtime, KeyCode::Esc, KeyModifiers::NONE);
    assert!(app.focus == Focus::Editor);
    assert!(app.mode == Mode::Chat);

    app.editor = editor::new(".exit now");
    assert!(!app.submit(&mut runtime));
    assert_eq!(
        app.entries.last().unwrap().output.text(View::Text),
        "Unknown command '.exit now'. Type .help for commands."
    );
}

#[test]
fn diagnostics_focus_needs_diagnostics_and_scrolls_its_own_offsets() {
    let mut app = App::new(false, true);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "first = 1");
    run(&mut app, &mut runtime, "second = 2");
    assert_eq!(app.selected, 1);
    for expected in [
        Focus::Result,
        Focus::Diagnostics,
        Focus::Editor,
        Focus::Result,
        Focus::Diagnostics,
    ] {
        key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
        assert!(app.focus == expected);
    }
    key(&mut app, &mut runtime, KeyCode::Down, KeyModifiers::NONE);
    key(&mut app, &mut runtime, KeyCode::Right, KeyModifiers::NONE);
    assert_eq!(
        (
            app.scroll,
            app.horizontal,
            app.diagnostic_scroll,
            app.diagnostic_horizontal
        ),
        (0, 0, 1, 1)
    );
    key(&mut app, &mut runtime, KeyCode::Up, KeyModifiers::CONTROL);
    assert_eq!(app.selected, 0);
    assert!(app.focus == Focus::Diagnostics);
    assert_eq!((app.diagnostic_scroll, app.diagnostic_horizontal), (0, 0));

    app.graph = false;
    run(&mut app, &mut runtime, "third = 3");
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    assert!(app.focus == Focus::Editor);
}

#[test]
fn mouse_hits_real_tab_view_history_and_editor_regions() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "[{name: \"Ada\"}, {name: \"Lin\"}]");
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let click = |area: Rect| MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: area.x,
        row: area.y,
        modifiers: KeyModifiers::NONE,
    };
    app.mouse(click(app.regions.views[2]));
    assert!(app.view == View::Table);
    app.mouse(click(app.regions.tabs[1]));
    assert!(app.mode == Mode::Chat);
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert!(app.regions.output.width > 0);
    assert_eq!(app.regions.history.width, 0);
    app.mouse(click(app.regions.tabs[0]));
    app.editor = editor::new("value = 1");
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let mut position = click(app.regions.editor);
    position.column += 2;
    app.mouse(position);
    assert_eq!(app.editor.cursor(), (0, 2));
    position.kind = MouseEventKind::Drag(MouseButton::Left);
    position.column += 3;
    app.mouse(position);
    assert_eq!(app.editor.selection_range(), Some(((0, 2), (0, 5))));
}

#[test]
fn original_branding_renders_top_left_above_the_tabs() {
    let mut app = App::new(false, false);
    for (width, height) in [(80, 12), (80, 24), (100, 30)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let screen = terminal.backend().buffer();
        let line = |row| {
            (0..width)
                .map(|column| screen[(column, row)].symbol())
                .collect::<String>()
        };
        assert_eq!(line(0).trim(), "");
        assert_eq!(screen[(15, 1)].symbol(), "🌿");
        assert!(line(1).contains("Nucleoid - Logic Language for World Models"));
        assert_eq!(screen[(15, 2)].symbol(), "🌎");
        assert!(line(2).contains("Inspired by Nature"));
        for label in ["F1 Editor", "F2 Chat"] {
            assert!(line(3).contains(label));
        }
        assert!(
            app.regions
                .tabs
                .iter()
                .all(|tab| tab.y == 3 && tab.height == 1)
        );
    }
}

#[test]
fn original_wordmark_stays_top_left_after_results_and_tab_changes() {
    for (width, height) in [(40, 18), (80, 24), (100, 30)] {
        let mut app = App::new(false, false);
        let mut runtime = Runtime::new();
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let assert_wordmark = |screen: &ratatui::buffer::Buffer| {
            for (row, logo) in [(1, "⣿⠋⢻⡄⣿ ⢸⡇⢰⡟⠙⠷"), (2, "⣿ ⢸⡇⢻⣄⣼⡇⠸⣧⣠⡶")]
            {
                let line: String = (0..width)
                    .map(|column| screen[(column, row)].symbol())
                    .collect();
                assert!(line.starts_with(&format!(" {logo}")), "{line}");
                for (column, _) in (1_u16..).zip(logo.chars()) {
                    assert_eq!(
                        screen[(column, row)].fg,
                        ratatui::style::Color::LightGreen,
                        "logo cell ({column}, {row})"
                    );
                }
            }
            let text: String = screen
                .content
                .iter()
                .map(ratatui::buffer::Cell::symbol)
                .collect();
            assert_eq!(text.matches("⣿⠋⢻⡄").count(), 1, "{text}");
        };
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert_wordmark(terminal.backend().buffer());
        let editor_area = app.regions.editor;

        run(&mut app, &mut runtime, "\"first result\"");
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert_wordmark(terminal.backend().buffer());
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect();
        assert!(text.contains("first result"), "{text}");
        assert_eq!(app.regions.editor, editor_area);

        key(&mut app, &mut runtime, KeyCode::F(2), KeyModifiers::NONE);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert_wordmark(terminal.backend().buffer());
        assert_eq!(app.regions.editor.bottom(), editor_area.bottom());
        assert!(app.regions.editor.height <= editor_area.height);
    }
}

#[test]
fn idle_logo_sparkles_briefly_without_changing_text_or_layout() {
    let pause_bounds = Duration::from_secs(4)..=Duration::from_secs(12);
    for (width, height) in [(40, 12), (80, 24), (100, 30)] {
        let mut app = App::new(false, false);
        let now = Instant::now();
        app.sparkle = LogoSparkle::new(now);
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let original = terminal.backend().buffer().clone();
        let editor_area = app.regions.editor;
        let start = app.sparkle.next;
        assert!(pause_bounds.contains(&start.duration_since(now)));

        app.sparkle
            .advance(start.checked_sub(Duration::from_millis(1)).unwrap());
        assert!(app.sparkle.cell.is_none());

        app.sparkle.advance(start);
        let active_cell = app.sparkle.cell.unwrap();
        let row = u16::try_from(active_cell.0).unwrap() + 1;
        let column = u16::try_from(active_cell.1).unwrap();
        let end = app.sparkle.next;
        assert_eq!(end, start + Duration::from_millis(220));
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let mut flashed = terminal.backend().buffer().clone();
        assert_eq!(
            flashed[(column, row)].symbol(),
            original[(column, row)].symbol()
        );
        assert_ne!(flashed[(column, row)].symbol().trim(), "");
        assert_eq!(flashed[(column, row)].fg, ratatui::style::Color::White);
        assert!(
            flashed[(column, row)]
                .modifier
                .contains(ratatui::style::Modifier::BOLD)
        );
        flashed[(column, row)] = original[(column, row)].clone();
        assert_eq!(flashed, original);
        assert_eq!(app.regions.editor, editor_area);

        app.sparkle
            .advance(end.checked_sub(Duration::from_millis(1)).unwrap());
        assert_eq!(app.sparkle.cell, Some(active_cell));

        app.sparkle.advance(end);
        assert!(app.sparkle.cell.is_none());
        assert!(app.sparkle.next > end);
        assert!(pause_bounds.contains(&app.sparkle.next.duration_since(end)));
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert_eq!(terminal.backend().buffer(), &original);
        assert_eq!(app.regions.editor, editor_area);
    }
}

#[test]
fn rendering_handles_small_resized_and_scrolled_table_workspaces() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(
        &mut app,
        &mut runtime,
        "[{name: \"Ada\", score: 9}, {name: \"Lin\", score: 8}]",
    );
    app.set_view(View::Table);
    for (width, height) in [(100, 30), (40, 12), (1, 1), (80, 24)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        app.scroll = u16::MAX;
        app.horizontal = u16::MAX;
        terminal.draw(|frame| app.draw(frame)).unwrap();
        if width >= 40 && height >= 12 {
            let screen = terminal.backend().buffer();
            let text = screen
                .content
                .iter()
                .map(ratatui::buffer::Cell::symbol)
                .collect::<String>();
            assert!(text.contains("Nucleoid"));
            assert!(text.contains("Editor"));
        }
    }
}

#[test]
fn compact_workspaces_keep_results_and_editor_visible_with_optional_diagnostics() {
    for (width, height) in [(40, 12), (60, 14), (80, 18)] {
        let mut app = App::new(false, true);
        let mut runtime = Runtime::new();
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert!(app.regions.output.height > 0);
        assert!(screen_line(&terminal, app.regions.output.y).contains("F5 runs it."));
        assert!(app.regions.editor.height > 0);

        app.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: app.regions.output.x,
            row: app.regions.output.y,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.focus == Focus::Result);

        run(&mut app, &mut runtime, "assert(7, 7)\n7");
        assert_eq!(runtime.assertions_run(), 1);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let result = app.regions.output;
        assert!(result.height > 0);
        assert_eq!(
            terminal.backend().buffer()[(result.x, result.y)].symbol(),
            "7"
        );
        if app.regions.diagnostics.height == 0 {
            assert!(screen_line(&terminal, result.y - 1).contains("F4 diagnostics"));
        }

        key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
        key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert!(app.focus == Focus::Diagnostics);
        assert!(app.regions.diagnostics.height > 0);
        assert!(screen_line(&terminal, app.regions.diagnostics.y).contains("logic graph"));
        assert!(app.regions.editor.height > 0);

        key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert!(app.regions.output.height > 0);
        assert_eq!(runtime.assertions_run(), 1);
        assert_eq!(app.entries.len(), 1);
    }
}

#[test]
fn status_bar_tracks_focus_and_completion_without_hiding_run_or_quit() {
    for width in [40, 80, 100] {
        let mut app = App::new(false, true);
        let mut runtime = Runtime::new();
        run(&mut app, &mut runtime, "1");
        let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
        for label in [
            "EDITOR",
            "RESULT",
            if width >= 80 { "DIAGNOSTICS" } else { "DIAG" },
        ] {
            terminal.draw(|frame| app.draw(frame)).unwrap();
            let status = screen_line(&terminal, 23);
            for hint in [label, "F5 run", "F4 focus", "Ctrl-Q quit"] {
                assert!(status.contains(hint), "{status:?} missing {hint:?}");
            }
            if label == "RESULT" && width >= 80 {
                assert!(status.contains("PgUp/Dn scroll"), "{status:?}");
            }
            key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
        }
        app.editor = editor::new("Mat");
        app.edited(&runtime);
        assert!(app.completion.is_some());
        terminal.draw(|frame| app.draw(frame)).unwrap();
        if width >= 80 {
            let status = screen_line(&terminal, 23);
            assert!(status.contains("Tab accept"), "{status:?}");
            assert!(status.contains("Esc dismiss"), "{status:?}");
        }
    }
}

#[test]
fn black_surfaces_preserve_readable_selection_and_explicit_error_markers() {
    use ratatui::style::Color;

    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "\n\nvalue = 7");
    run(&mut app, &mut runtime, "unknown_name");
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let screen = terminal.backend().buffer();
    assert_eq!(screen[(0, 0)].bg, Color::Black);
    let history = app.regions.history;
    let result = app.regions.output;
    let result_cell = &screen[(result.x, result.y)];
    let selected_cell = &screen[(history.x, history.y + 1)];
    let unselected_cell = &screen[(history.x, history.y)];
    for background in [result_cell.bg, selected_cell.bg, unselected_cell.bg] {
        assert!(
            matches!(background, Color::Rgb(red, green, blue)
                if red == green && green == blue && red <= 34),
            "{background:?}"
        );
    }
    assert_ne!(selected_cell.bg, unselected_cell.bg);
    assert_ne!(selected_cell.fg, selected_cell.bg);
    assert_ne!(result_cell.fg, unselected_cell.fg);
    assert_eq!(screen[(history.x + 4, history.y + 1)].symbol(), "!");
    assert!(screen_line(&terminal, history.y).contains("value = 7"));
    assert!(screen_line(&terminal, result.y - 1).contains("Error"));
    assert!(screen_line(&terminal, result.y).contains("ReferenceError"));
}

#[test]
fn long_drafts_expand_the_editor_then_yield_space_to_results_without_losing_text() {
    let source = (0..60)
        .map(|row| format!("# draft {row}"))
        .collect::<Vec<_>>()
        .join("\n");
    for (width, height) in [(40, 12), (40, 18), (80, 30), (100, 60)] {
        let mut app = App::new(false, false);
        let mut runtime = Runtime::new();
        app.entries.push(multiline_entry());
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let baseline = app.regions.editor;
        let result_height = app.regions.output.height;

        app.editor = editor::new(&source);
        let cursor = app.editor.cursor();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let expanded = app.regions.editor;
        assert!(expanded.height >= baseline.height);
        assert!(expanded.height + 2 <= height / 2);
        assert!(app.regions.output.height > 0);
        if height > 12 {
            assert!(expanded.height > baseline.height);
        }
        if width >= 70 {
            let title = screen_line(&terminal, expanded.y - 1);
            assert!(title.contains("60 lines"), "{title:?}");
            assert!(title.contains("F5 run"), "{title:?}");
        }

        key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert_eq!(app.regions.editor.height, baseline.height);
        assert_eq!(app.regions.output.height, result_height);
        key(&mut app, &mut runtime, KeyCode::Esc, KeyModifiers::NONE);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert_eq!(app.regions.editor, expanded);
        assert_eq!(app.editor.cursor(), cursor);
        assert_eq!(app.editor.lines().join("\n"), source);
        assert_eq!(app.entries.len(), 1);
    }
}

#[test]
fn pasted_comments_are_not_completed_or_run_before_explicit_submission() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.event(Event::Paste("/*\nMath.sq".into()), &mut runtime);
    assert!(app.completion.is_none());
    key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
    assert_eq!(app.editor.lines(), ["/*", "Math.sq    "]);
    app.event(Event::Paste(" */\nMath.sq".into()), &mut runtime);
    assert_eq!(app.completion.as_ref().unwrap().candidates, ["Math.sqrt"]);
    key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
    app.editor.insert_str("(9)");
    assert!(app.entries.is_empty());
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(app.entries.len(), 1);
    assert_eq!(app.entries[0].output.text(View::Text), "3");
}

#[test]
fn paging_uses_visible_diagnostic_and_table_rows() {
    for (width, height) in [(100, 30), (40, 14)] {
        let mut app = App::new(false, false);
        let mut runtime = Runtime::new();
        app.entries.push(multiline_entry());
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let result_page = app.regions.output.height;
        key(
            &mut app,
            &mut runtime,
            KeyCode::PageDown,
            KeyModifiers::NONE,
        );
        assert_eq!(app.scroll, result_page);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert!(
            screen_line(&terminal, app.regions.output.y)
                .contains(&format!("line {result_page:02}"))
        );
        key(&mut app, &mut runtime, KeyCode::PageUp, KeyModifiers::NONE);
        assert_eq!(app.scroll, 0);

        key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let diagnostic_page = app.regions.diagnostics.height;
        key(
            &mut app,
            &mut runtime,
            KeyCode::PageDown,
            KeyModifiers::NONE,
        );
        assert_eq!(app.diagnostic_scroll, diagnostic_page);
        assert_eq!(app.scroll, 0);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert!(
            screen_line(&terminal, app.regions.diagnostics.y)
                .contains(&format!("line {diagnostic_page:02}"))
        );
        key(&mut app, &mut runtime, KeyCode::PageUp, KeyModifiers::NONE);
        assert_eq!(app.diagnostic_scroll, 0);

        run(&mut app, &mut runtime, &array_source());
        app.set_view(View::Table);
        key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let table_page = app.regions.output.height - 1;
        assert!(table_page > 0);
        key(
            &mut app,
            &mut runtime,
            KeyCode::PageDown,
            KeyModifiers::NONE,
        );
        assert_eq!(app.scroll, table_page);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert!(screen_line(&terminal, app.regions.output.y).contains("Index"));
        key(&mut app, &mut runtime, KeyCode::PageUp, KeyModifiers::NONE);
        assert_eq!(app.scroll, 0);
    }
}

#[test]
fn history_without_diagnostics_returns_focus_to_the_result() {
    for mouse in [false, true] {
        let mut app = App::new(false, false);
        let mut runtime = Runtime::new();
        app.entries.push(multiline_entry());
        app.entries.push(Entry {
            source: ".clear".into(),
            output: output::Output::Message("State cleared.".into()),
            diagnostics: String::new(),
        });
        app.editor = editor::new("unfinished draft");
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
        key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert!(app.focus == Focus::Diagnostics);
        if mouse {
            app.mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: app.regions.history.x,
                row: app.regions.history.y + 1,
                modifiers: KeyModifiers::NONE,
            });
        } else {
            key(&mut app, &mut runtime, KeyCode::Down, KeyModifiers::CONTROL);
        }
        assert_eq!(app.selected, 1);
        assert!(app.focus == Focus::Result);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        assert!(screen_line(&terminal, 29).contains("RESULT"));
        key(&mut app, &mut runtime, KeyCode::Down, KeyModifiers::NONE);
        assert_eq!((app.scroll, app.diagnostic_scroll), (1, 0));
        assert_eq!(app.editor.lines(), ["unfinished draft"]);
        assert_eq!(app.entries.len(), 2);
    }
}

#[test]
fn completion_popup_captures_wheels_including_its_border() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.entries.push(multiline_entry());
    app.entries.push(multiline_entry());
    app.editor = editor::new("Math.");
    app.edited(&runtime);
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let inner = app.regions.completions;
    let popup = app.regions.completion_popup;
    for (kind, column, row, expected) in [
        (MouseEventKind::ScrollDown, inner.x, inner.y, 1),
        (MouseEventKind::ScrollUp, popup.x + 2, popup.y, 0),
        (MouseEventKind::ScrollRight, inner.x, inner.y, 0),
        (MouseEventKind::ScrollLeft, popup.x + 2, popup.y, 0),
        (MouseEventKind::ScrollDown, inner.x, inner.y, 1),
    ] {
        app.mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.completion.as_ref().unwrap().selected, expected);
        assert_eq!((app.selected, app.scroll, app.horizontal), (0, 0, 0));
        assert_eq!((app.diagnostic_scroll, app.diagnostic_horizontal), (0, 0));
        assert_eq!(app.editor.lines(), ["Math."]);
        terminal.draw(|frame| app.draw(frame)).unwrap();
    }
    let selected = app.completion.as_ref().unwrap().candidates[1].clone();
    key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
    assert_eq!(app.editor.lines(), [selected]);
    assert!(app.completion.is_none());
    assert_eq!(app.entries.len(), 2);
}

#[test]
fn gutter_scrollbars_follow_overflow_and_disappear_when_content_fits() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.entries.push(multiline_entry());
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let top = gutter_symbols(&terminal, app.regions.output);
    assert_ne!(top.trim(), "");
    key(
        &mut app,
        &mut runtime,
        KeyCode::PageDown,
        KeyModifiers::NONE,
    );
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert_ne!(gutter_symbols(&terminal, app.regions.output), top);

    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let top = gutter_symbols(&terminal, app.regions.diagnostics);
    assert_ne!(top.trim(), "");
    key(&mut app, &mut runtime, KeyCode::End, KeyModifiers::NONE);
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert_ne!(gutter_symbols(&terminal, app.regions.diagnostics), top);

    run(&mut app, &mut runtime, &array_source());
    app.set_view(View::Table);
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let output = app.regions.output;
    let body = Rect::new(output.x, output.y + 1, output.width, output.height - 1);
    assert_eq!(
        terminal.backend().buffer()[(output.right(), output.y)].symbol(),
        " "
    );
    let top = gutter_symbols(&terminal, body);
    assert_ne!(top.trim(), "");
    key(&mut app, &mut runtime, KeyCode::End, KeyModifiers::NONE);
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert_ne!(gutter_symbols(&terminal, body), top);

    let mut expanded = Terminal::new(TestBackend::new(100, 120)).unwrap();
    expanded.draw(|frame| app.draw(frame)).unwrap();
    assert_eq!(app.scroll, 0);
    assert_eq!(gutter_symbols(&expanded, app.regions.output).trim(), "");
}

fn multiline_entry() -> Entry {
    let lines = (0..60)
        .map(|row| format!("line {row:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    Entry {
        source: ".help".into(),
        output: output::Output::Message(lines.clone()),
        diagnostics: lines,
    }
}

fn array_source() -> String {
    let items = (0..60)
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(",");
    format!("[{items}]")
}

fn gutter_symbols(terminal: &Terminal<TestBackend>, area: Rect) -> String {
    let screen = terminal.backend().buffer();
    (area.y..area.bottom())
        .map(|row| screen[(area.right(), row)].symbol())
        .collect()
}

fn screen_line(terminal: &Terminal<TestBackend>, row: u16) -> String {
    let screen = terminal.backend().buffer();
    (0..screen.area.width)
        .map(|column| screen[(column, row)].symbol())
        .collect()
}

#[test]
fn universal_claims_reach_terminal_submission_and_indent_every_quantifier_headers() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "xs = [1, 2]");
    app.editor = editor::new("if every v in xs: v > 0");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('j'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines()[1], "    ");
    app.editor.insert_str("r = 1");
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    run(&mut app, &mut runtime, "r");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "1");
    run(
        &mut app,
        &mut runtime,
        "class Human\nevery Human is mortal\nh = Human()\nh.mortal",
    );
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "true");
    run(&mut app, &mut runtime, ".clear");
    run(&mut app, &mut runtime, "every Human is mortal");
    assert_eq!(
        app.entries.last().unwrap().output.text(View::Text),
        "ReferenceError: Human is not defined (line 1, column 1)"
    );
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn any_and_all_class_references_reach_terminal_submission_and_indent_their_headers() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(
        &mut app,
        &mut runtime,
        "class Object(number):\n    this.number = number\nevery Object.label is square",
    );
    app.editor = editor::new("if any Object.number > 4");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('j'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines()[1], "    ");
    app.editor.insert_str("all Object.color is red");
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    run(
        &mut app,
        &mut runtime,
        "a = Object(3)\nb = Object(7)\nb.color",
    );
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "red");
    run(&mut app, &mut runtime, "a.color");
    assert_eq!(
        app.entries.last().unwrap().output.text(View::Text),
        "undefined"
    );
    run(&mut app, &mut runtime, "any Object is shaped\na.shaped");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "true");
    run(&mut app, &mut runtime, ".clear");
    run(&mut app, &mut runtime, "all Object.color is red");
    assert_eq!(
        app.entries.last().unwrap().output.text(View::Text),
        "ReferenceError: Object is not defined (line 1, column 1)"
    );
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn every_inside_if_reaches_terminal_submission_as_a_syntax_error() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(
        &mut app,
        &mut runtime,
        "class Order(total):\n    this.total = total\nlarge = Order(200)",
    );
    app.editor = editor::new("if every Order.total > 100");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('j'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines()[1], "    ");
    app.editor.insert_str("every Order.vip = true");
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(
        app.entries.last().unwrap().output.text(View::Text),
        "SyntaxError: Use all instead of every inside if (line 1, column 4)"
    );
    run(&mut app, &mut runtime, "large.vip");
    assert_eq!(
        app.entries.last().unwrap().output.text(View::Text),
        "undefined"
    );
    run(
        &mut app,
        &mut runtime,
        "if any Order.total > 100:\n    all Order.vip = true\nlarge.vip",
    );
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "true");
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn indented_newlines_open_a_repeat_suite_and_submission_runs_the_loop_once() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for line in ["count = 0", "repeat 3:"] {
        app.editor.insert_str(line);
        key(
            &mut app,
            &mut runtime,
            KeyCode::Char('j'),
            KeyModifiers::CONTROL,
        );
    }
    app.editor.insert_str("count = count + 2");
    assert_eq!(
        app.editor.lines(),
        ["count = 0", "repeat 3:", "    count = count + 2"]
    );
    assert!(app.entries.is_empty());
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(
        runtime.state.variable("count"),
        Some(&nucleoid::Value::Number(6.0))
    );
    run(&mut app, &mut runtime, "count = 0\ncount");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "0");
}

#[test]
fn chat_and_editor_share_state_drafts_history_and_frozen_results() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "value = 41");
    app.editor = editor::new("value + 1");
    app.editor.select_all();
    let selection = app.editor.selection_range();
    key(&mut app, &mut runtime, KeyCode::F(2), KeyModifiers::NONE);
    assert!(app.mode == Mode::Chat);
    assert_eq!(app.editor.lines(), ["value + 1"]);
    assert_eq!(app.editor.selection_range(), selection);
    assert_eq!(app.entries.len(), 1);
    key(&mut app, &mut runtime, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.mode == Mode::Chat);
    assert!(app.editor.is_empty());
    assert_eq!(app.entries.len(), 2);
    assert_eq!(app.entries[1].output.text(View::Text), "42");

    app.editor = editor::new("unfinished\n    draft");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('p'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines(), ["value + 1"]);
    key(&mut app, &mut runtime, KeyCode::F(1), KeyModifiers::NONE);
    assert!(app.mode == Mode::Editor);
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('n'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines(), ["unfinished", "    draft"]);
    key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::CONTROL);
    assert!(app.mode == Mode::Chat);
    key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::CONTROL);
    assert!(app.mode == Mode::Editor);
    run(&mut app, &mut runtime, "value = 99");
    assert_eq!(app.entries[0].output.text(View::Text), "41");
    assert_eq!(app.entries[1].output.text(View::Text), "42");
}

#[test]
fn chat_multiline_input_and_paste_wait_for_an_explicit_send() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    key(&mut app, &mut runtime, KeyCode::F(2), KeyModifiers::NONE);
    app.editor = editor::new("if true:");
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('j'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines(), ["if true:", "    "]);
    app.editor.insert_str("value = 7");
    key(&mut app, &mut runtime, KeyCode::Enter, KeyModifiers::SHIFT);
    assert_eq!(app.editor.lines(), ["if true:", "    value = 7", ""]);
    assert!(!app.event(Event::Paste("\r\nvalue + 1".into()), &mut runtime));
    assert!(app.entries.is_empty());
    assert!(!runtime.state.has_variable("value"));
    key(&mut app, &mut runtime, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.entries.len(), 1);
    assert_eq!(app.entries[0].output.text(View::Text), "8");
    assert!(app.mode == Mode::Chat);
    key(&mut app, &mut runtime, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.entries.len(), 1);
}

#[test]
fn chat_commands_complete_switch_modes_and_preserve_error_recovery() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.editor = editor::new(".ch");
    key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
    assert_eq!(app.editor.lines(), [".chat"]);
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert!(app.mode == Mode::Chat);
    for source in ["value = 7", "value = (", ".chat now", "value", ".json on"] {
        app.editor = editor::new(source);
        assert!(!key(
            &mut app,
            &mut runtime,
            KeyCode::Enter,
            KeyModifiers::NONE
        ));
    }
    assert!(app.entries[2].output.is_error(View::Text));
    assert!(app.entries[3].output.is_error(View::Text));
    assert_eq!(app.entries[4].output.text(View::Text), "7");
    assert!(app.view == View::Json);
    app.editor = editor::new(".ed");
    key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
    assert_eq!(app.editor.lines(), [".editor"]);
    key(&mut app, &mut runtime, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.mode == Mode::Editor);
    assert!(app.view == View::Json);
    run(&mut app, &mut runtime, "value");
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "7");
    run(&mut app, &mut runtime, ".chat");
    app.editor = editor::new(".exit");
    assert!(key(
        &mut app,
        &mut runtime,
        KeyCode::Enter,
        KeyModifiers::NONE
    ));
}

#[test]
fn chat_renders_ordered_sources_results_errors_diagnostics_and_result_formats() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.set_mode(Mode::Chat);
    for source in [
        "item = {count: 1}\n[item]",
        "item.count = 2",
        "unknown_name",
        "assert(1, 2)",
    ] {
        run(&mut app, &mut runtime, source);
    }
    app.graph = true;
    run(&mut app, &mut runtime, "value = 3");
    let mut terminal = Terminal::new(TestBackend::new(100, 100)).unwrap();
    for view in View::ALL {
        app.set_view(view);
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let text = (app.regions.output.y..app.regions.output.bottom())
            .map(|row| {
                (app.regions.output.x..app.regions.output.right())
                    .map(|column| terminal.backend().buffer()[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mut previous = 0;
        for marker in [
            "You 1",
            "item = {count: 1}",
            "Nucleoid",
            "You 2",
            "item.count = 2",
            "You 3",
            "Nucleoid / Error",
            "ReferenceError",
            "You 4",
            "assertion failed: expected 2, got 1",
            "You 5",
            "logic graph",
        ] {
            let position = text[previous..].find(marker).unwrap_or_else(|| {
                panic!(
                    "{} transcript missing ordered marker {marker:?}:\n{text}",
                    view.label()
                )
            });
            previous += position + marker.len();
        }
        let response = text
            .split_once("Nucleoid")
            .unwrap()
            .1
            .split_once("You 2")
            .unwrap()
            .0;
        match view {
            View::Text | View::Json => assert_eq!(
                serde_json::from_str::<serde_json::Value>(response).unwrap(),
                serde_json::json!([{"count": 1.0}]),
                "{response}"
            ),
            View::Table => {
                assert!(response.contains("count"), "{response}");
                assert!(response.contains("1.0"), "{response}");
            }
        }
        assert_eq!(runtime.assertions_run(), 1);
        assert_eq!(app.entries.len(), 5);
        assert_eq!(app.regions.history.width, 0);
        assert_eq!(app.regions.diagnostics.height, 0);
    }
}

#[test]
fn chat_tables_keep_graphemes_and_columns_aligned() {
    let family = "👨‍👩‍👧‍👦";
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.set_mode(Mode::Chat);
    run(
        &mut app,
        &mut runtime,
        &format!("[{{label: \"{family}x\", value: 1}}, {{label: \"plain\", value: 2}}]"),
    );
    app.set_view(View::Table);
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let output = app.regions.output;
    let header = (output.y..output.bottom())
        .find(|&row| screen_line(&terminal, row).contains("label    | value"))
        .unwrap();
    let screen = terminal.backend().buffer();
    let separator = (output.x..output.right())
        .find(|&column| screen[(column, header)].symbol() == "|")
        .unwrap();
    assert_eq!(screen[(output.x, header + 1)].symbol(), family);
    assert_eq!(screen[(output.x + 2, header + 1)].symbol(), "x");
    for row in header..=header + 2 {
        assert_eq!(screen[(separator, row)].symbol(), "|");
    }
}

#[test]
fn chat_scrolls_history_follows_new_results_and_keeps_the_draft() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.set_mode(Mode::Chat);
    for index in 0..10 {
        run(&mut app, &mut runtime, &format!("value = {index}"));
    }
    app.editor = editor::new("unfinished draft");
    let mut terminal = Terminal::new(TestBackend::new(80, 18)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert!(app.transcript.scroll > 0);
    assert!(screen_line(&terminal, app.regions.output.bottom() - 1).contains('9'));
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    key(&mut app, &mut runtime, KeyCode::Home, KeyModifiers::NONE);
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert!(screen_line(&terminal, app.regions.output.y).contains("You 1"));
    let page = app.regions.output.height;
    key(
        &mut app,
        &mut runtime,
        KeyCode::PageDown,
        KeyModifiers::NONE,
    );
    assert_eq!(app.transcript.scroll, usize::from(page));
    terminal.draw(|frame| app.draw(frame)).unwrap();
    app.mouse(MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: app.regions.output.x,
        row: app.regions.output.y,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(app.transcript.scroll, usize::from(page) + 3);
    assert_eq!(app.scroll, 0);
    key(&mut app, &mut runtime, KeyCode::Up, KeyModifiers::CONTROL);
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert!(screen_line(&terminal, app.regions.output.y).contains("You 9"));
    assert_eq!(app.editor.lines(), ["unfinished draft"]);
    key(&mut app, &mut runtime, KeyCode::End, KeyModifiers::NONE);
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert!(screen_line(&terminal, app.regions.output.bottom() - 1).contains('9'));

    for (width, height) in [(40, 12), (100, 30), (1, 1), (80, 18)] {
        let mut resized = Terminal::new(TestBackend::new(width, height)).unwrap();
        resized.draw(|frame| app.draw(frame)).unwrap();
        if width >= 40 && height >= 12 {
            assert!(app.regions.output.height > 0);
            assert!(app.regions.editor.height > 0);
            assert!(screen_line(&resized, app.regions.output.bottom() - 1).contains('9'));
            assert!(screen_line(&resized, height - 1).contains("Ctrl-Q quit"));
        }
    }
    key(&mut app, &mut runtime, KeyCode::Home, KeyModifiers::NONE);
    run(&mut app, &mut runtime, "value = 99");
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert!(screen_line(&terminal, app.regions.output.bottom() - 1).contains("99"));
}

#[test]
fn chat_focus_and_escape_stay_in_chat_without_submitting_the_draft() {
    let mut app = App::new(false, true);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "value = 7");
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    assert!(app.focus == Focus::Diagnostics);
    key(&mut app, &mut runtime, KeyCode::F(2), KeyModifiers::NONE);
    app.editor = editor::new("value + 1");
    assert!(app.focus == Focus::Editor);
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    assert!(app.focus == Focus::Result);
    key(&mut app, &mut runtime, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.entries.len(), 1);
    assert_eq!(app.editor.lines(), ["value + 1"]);
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    assert!(app.focus == Focus::Editor);
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    key(&mut app, &mut runtime, KeyCode::Esc, KeyModifiers::NONE);
    assert!(app.focus == Focus::Editor);
    assert!(app.mode == Mode::Chat);
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(app.entries.last().unwrap().output.text(View::Text), "8");
    assert!(app.mode == Mode::Chat);
}

#[test]
fn chat_keeps_tail_navigation_available_for_large_transcripts() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    app.set_mode(Mode::Chat);
    app.entries.push(Entry {
        source: "large_output".into(),
        output: output::Output::Message(format!("{}tail marker", "earlier line\n".repeat(66_000))),
        diagnostics: String::new(),
    });
    let mut terminal = Terminal::new(TestBackend::new(80, 18)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert!(screen_line(&terminal, app.regions.output.bottom() - 1).contains("tail marker"));
    key(&mut app, &mut runtime, KeyCode::F(4), KeyModifiers::NONE);
    key(&mut app, &mut runtime, KeyCode::Home, KeyModifiers::NONE);
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert!(screen_line(&terminal, app.regions.output.y).contains("You 1"));
    key(&mut app, &mut runtime, KeyCode::End, KeyModifiers::NONE);
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert!(screen_line(&terminal, app.regions.output.bottom() - 1).contains("tail marker"));
}

#[test]
fn editor_and_chat_show_frozen_object_contents_in_default_text_view() {
    for mode in [Mode::Editor, Mode::Chat] {
        let mut app = App::new(false, false);
        let mut runtime = Runtime::new();
        app.set_mode(mode);
        run(
            &mut app,
            &mut runtime,
            "item = {count: 1, nested: {label: \"Ada\"}}\n[[item]]",
        );
        runtime.run("item.count = 2").unwrap();
        assert!(app.view == View::Text);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(app.entries[0].output.text(app.view))
                .unwrap(),
            serde_json::json!([[{"count": 1.0, "nested": {"label": "Ada"}}]])
        );
        let mut terminal = Terminal::new(TestBackend::new(100, 40)).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let result = (app.regions.output.y..app.regions.output.bottom())
            .map(|row| screen_line(&terminal, row))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(result.contains("\"count\": 1.0"), "{result}");
        assert!(result.contains("\"label\": \"Ada\""), "{result}");
        assert!(!result.contains("[object"), "{result}");
    }
}

fn last_text(app: &App) -> &str {
    app.entries.last().unwrap().output.text(View::Text)
}

#[test]
fn undo_reverses_inputs_from_both_modes_through_one_history() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "a = 1");
    key(&mut app, &mut runtime, KeyCode::F(2), KeyModifiers::NONE);
    run(&mut app, &mut runtime, "b = a + 1\nc = b * 2");
    run(&mut app, &mut runtime, "c");
    run(&mut app, &mut runtime, "missing");
    run(&mut app, &mut runtime, "assert(c, 4)");
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid 'b = a + 1 ...'.");
    assert!(!app.entries.last().unwrap().output.is_error(View::Text));
    run(&mut app, &mut runtime, "c");
    assert_eq!(
        last_text(&app),
        "ReferenceError: c is not defined (line 1, column 1)"
    );
    key(&mut app, &mut runtime, KeyCode::F(1), KeyModifiers::NONE);
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid 'a = 1'.");
    assert!(!runtime.state.has_variable("a"));
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Nothing to undo.");
    assert!(app.mode == Mode::Editor);
    assert_eq!(runtime.assertions_run(), 1);
}

#[test]
fn undo_reverses_clear_and_keeps_settings_history_and_transcript() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "class Room");
    run(
        &mut app,
        &mut runtime,
        "$Room.area = $Room.width * $Room.depth",
    );
    run(&mut app, &mut runtime, "r = Room(width=2, depth=3)");
    run(&mut app, &mut runtime, ".table on");
    run(&mut app, &mut runtime, ".graph on");
    run(&mut app, &mut runtime, ".clear");
    assert!(!runtime.state.has_variable("r"));
    let history = app.history.clone();
    let entries = app.entries.len();
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid '.clear'.");
    assert_eq!(app.entries.last().unwrap().diagnostics, "");
    assert_eq!(app.history, [history, vec![".undo".to_owned()]].concat());
    assert_eq!(app.entries.len(), entries + 1);
    assert!(app.view == View::Table && app.graph);
    run(&mut app, &mut runtime, "r.width = 5");
    run(&mut app, &mut runtime, "r.area");
    assert_eq!(last_text(&app), "15");
    assert_ne!(app.entries.last().unwrap().diagnostics, "");
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid 'r.width = 5'.");
    run(&mut app, &mut runtime, "r.area");
    assert_eq!(last_text(&app), "6");
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn undo_takes_no_argument_and_completes_from_its_prefix() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "a = 1");
    for source in [".undo now", ".undo 1", ".undox"] {
        run(&mut app, &mut runtime, source);
        assert_eq!(
            last_text(&app),
            format!("Unknown command '{source}'. Type .help for commands.")
        );
        assert!(app.entries.last().unwrap().output.is_error(View::Text));
    }
    assert!(runtime.state.has_variable("a"));
    app.editor = editor::new(".un");
    key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
    assert_eq!(app.editor.lines(), [".undo"]);
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(last_text(&app), "Undid 'a = 1'.");
    run(&mut app, &mut runtime, "  .undo  ");
    assert_eq!(last_text(&app), "Nothing to undo.");
    run(&mut app, &mut runtime, ".help");
    assert_eq!(
        last_text(&app)
            .lines()
            .filter(|line| line.starts_with(".undo"))
            .count(),
        1
    );
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn undo_messages_escape_control_characters_of_the_input() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "label = \"a\tb\"");
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid 'label = \"a\\tb\"'.");
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn redo_brings_back_inputs_from_both_modes_through_one_history() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, ".redo");
    assert_eq!(last_text(&app), "Nothing to redo.");
    assert!(!app.entries.last().unwrap().output.is_error(View::Text));
    run(&mut app, &mut runtime, "a = 1");
    key(&mut app, &mut runtime, KeyCode::F(2), KeyModifiers::NONE);
    run(&mut app, &mut runtime, "b = a + 1\nc = b * 2");
    run(&mut app, &mut runtime, ".undo");
    key(&mut app, &mut runtime, KeyCode::F(1), KeyModifiers::NONE);
    run(&mut app, &mut runtime, ".undo");
    assert!(!runtime.state.has_variable("a"));
    run(&mut app, &mut runtime, "missing");
    run(&mut app, &mut runtime, ".redo");
    assert_eq!(last_text(&app), "Redid 'a = 1'.");
    assert!(!app.entries.last().unwrap().output.is_error(View::Text));
    key(&mut app, &mut runtime, KeyCode::F(2), KeyModifiers::NONE);
    run(&mut app, &mut runtime, ".redo");
    assert_eq!(last_text(&app), "Redid 'b = a + 1 ...'.");
    run(&mut app, &mut runtime, "c");
    assert_eq!(last_text(&app), "4");
    run(&mut app, &mut runtime, ".redo");
    assert_eq!(last_text(&app), "Nothing to redo.");
    run(&mut app, &mut runtime, ".undo");
    run(&mut app, &mut runtime, "d = 4");
    run(&mut app, &mut runtime, ".redo");
    assert_eq!(last_text(&app), "Nothing to redo.");
    assert!(app.mode == Mode::Chat);
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn redo_brings_back_a_clear_and_keeps_settings_history_and_transcript() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "class Room");
    run(
        &mut app,
        &mut runtime,
        "$Room.area = $Room.width * $Room.depth",
    );
    run(&mut app, &mut runtime, "r = Room(width=2, depth=3)");
    run(&mut app, &mut runtime, ".clear");
    run(&mut app, &mut runtime, ".undo");
    run(&mut app, &mut runtime, ".table on");
    run(&mut app, &mut runtime, ".graph on");
    let history = app.history.clone();
    let entries = app.entries.len();
    run(&mut app, &mut runtime, ".redo");
    assert_eq!(last_text(&app), "Redid '.clear'.");
    assert_eq!(app.entries.last().unwrap().diagnostics, "");
    assert_eq!(app.history, [history, vec![".redo".to_owned()]].concat());
    assert_eq!(app.entries.len(), entries + 1);
    assert!(app.view == View::Table && app.graph);
    assert!(!runtime.state.has_variable("r"));
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid '.clear'.");
    run(&mut app, &mut runtime, "r.area");
    assert_eq!(last_text(&app), "6");
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn redo_completes_from_its_prefix_and_is_listed_once_in_the_help() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "a = 1");
    run(&mut app, &mut runtime, ".undo");
    for prefix in [".r", ".re", ".red"] {
        app.editor = editor::new(prefix);
        key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(app.editor.lines(), [".redo"], "{prefix}");
    }
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(last_text(&app), "Redid 'a = 1'.");
    run(&mut app, &mut runtime, "  .redo  ");
    assert_eq!(last_text(&app), "Nothing to redo.");
    run(&mut app, &mut runtime, ".help");
    let help: Vec<&str> = last_text(&app).lines().collect();
    let redo: Vec<usize> = (0..help.len())
        .filter(|&index| help[index].starts_with(".redo"))
        .collect();
    assert_eq!(redo.len(), 1);
    assert_eq!(
        help[redo[0]],
        ".redo            Redo the last input that .undo took back"
    );
    let undo = help
        .iter()
        .position(|line| line.starts_with(".undo"))
        .unwrap();
    assert!(redo[0] > undo);
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn redo_messages_escape_control_characters_of_the_input() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "label = \"a\tb\"");
    run(&mut app, &mut runtime, ".undo");
    run(&mut app, &mut runtime, ".redo");
    assert_eq!(last_text(&app), "Redid 'label = \"a\\tb\"'.");
    assert_eq!(
        runtime.state.variable("label"),
        Some(&nucleoid::Value::string("a\tb"))
    );
    assert_eq!(runtime.assertions_run(), 0);
}

struct LoadFiles {
    root: std::path::PathBuf,
}

impl LoadFiles {
    fn new(label: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "nucleoid-workspace-load-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn file(&self, name: &str, contents: &[u8]) -> String {
        let path = self.root.join(name);
        std::fs::write(&path, contents).unwrap();
        path.display().to_string()
    }
}

impl Drop for LoadFiles {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

fn world(runtime: &Runtime) -> String {
    format!(
        "{:?}\n{:?}",
        runtime.state,
        runtime.graph.nodes().collect::<Vec<_>>()
    )
}

#[test]
fn load_runs_a_file_in_either_mode_as_one_undoable_input() {
    let files = LoadFiles::new("modes");
    let model = files.file(
        "model.nuc",
        b"class Room\n$Room.area = $Room.width * $Room.depth\nr = Room(width=2, depth=3)\nr.area\n",
    );
    let scenario = files.file("scenario.nuc", b"r.width = 5\nr.area\n");
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, &format!(".load {model}"));
    assert_eq!(last_text(&app), "6");
    assert_eq!(app.entries.last().unwrap().source, format!(".load {model}"));
    key(&mut app, &mut runtime, KeyCode::F(2), KeyModifiers::NONE);
    app.editor = editor::new(&format!("  .load {scenario}  "));
    assert!(!key(
        &mut app,
        &mut runtime,
        KeyCode::Enter,
        KeyModifiers::NONE
    ));
    assert_eq!(last_text(&app), "15");
    assert_eq!(
        app.history,
        [format!(".load {model}"), format!("  .load {scenario}")]
    );
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), format!("Undid '.load {scenario}'."));
    run(&mut app, &mut runtime, "r.area");
    assert_eq!(last_text(&app), "6");
    key(&mut app, &mut runtime, KeyCode::F(1), KeyModifiers::NONE);
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), format!("Undid '.load {model}'."));
    assert_eq!(runtime.graph.len(), 0);
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Nothing to undo.");
    assert!(app.mode == Mode::Editor);
}

#[test]
fn a_load_entry_matches_the_entry_of_its_text_submitted_as_one_input() {
    let texts = [
        "class Item\n$Item.total = $Item.price * $Item.count\nitem = Item(price=2, count=3)\n[item]",
        "a = 1\nassert(a, 2)\na",
        "b = (",
        "c = 1\nassert(c, 3)\nmissing",
        "item.count = 4\n\n[item.total, a]",
        "[1, 2, 3]",
        "x = 1\ndefer:\n    y = x + 1\nreturn x\nz = 3",
    ];
    for graph in [false, true] {
        let files = LoadFiles::new(&format!("entries-{graph}"));
        let mut typed = App::new(false, graph);
        let mut typed_runtime = Runtime::new();
        let mut loaded = App::new(false, graph);
        let mut loaded_runtime = Runtime::new();
        for (index, source) in texts.iter().enumerate() {
            let path = files.file(&format!("input-{index}.nuc"), source.as_bytes());
            run(&mut typed, &mut typed_runtime, source);
            run(&mut loaded, &mut loaded_runtime, &format!(".load {path}"));
            let typed_entry = typed.entries.last().unwrap();
            let loaded_entry = loaded.entries.last().unwrap();
            for view in View::ALL {
                assert_eq!(
                    loaded_entry.output.text(view),
                    typed_entry.output.text(view),
                    "{source}"
                );
                assert_eq!(
                    loaded_entry.output.is_error(view),
                    typed_entry.output.is_error(view),
                    "{source}"
                );
            }
            assert_eq!(
                loaded_entry
                    .output
                    .table()
                    .map(|table| (&table.headers, &table.rows)),
                typed_entry
                    .output
                    .table()
                    .map(|table| (&table.headers, &table.rows)),
                "{source}"
            );
            assert_eq!(
                loaded_entry.diagnostics, typed_entry.diagnostics,
                "{source}"
            );
            assert_eq!(world(&loaded_runtime), world(&typed_runtime), "{source}");
        }
        for _ in 0..5 {
            run(&mut typed, &mut typed_runtime, ".undo");
            run(&mut loaded, &mut loaded_runtime, ".undo");
            assert_eq!(world(&loaded_runtime), world(&typed_runtime));
        }
        assert_eq!(typed_runtime.graph.len(), 0);
        assert_eq!(last_text(&typed), "Nothing to undo.");
        assert_eq!(last_text(&loaded), "Nothing to undo.");
        assert_eq!(typed_runtime.assertions_run(), 2);
        assert_eq!(loaded_runtime.assertions_run(), 2);
    }
}

#[test]
fn load_errors_change_nothing_and_escape_control_characters() {
    let files = LoadFiles::new("errors");
    let invalid = files.file("invalid.nuc", b"x = \xff\n");
    let control = files.root.join("a\tb\u{1b}.nuc").display().to_string();
    let mut app = App::new(false, true);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, ".load");
    assert_eq!(last_text(&app), "Usage: .load FILE");
    run(&mut app, &mut runtime, "  .load   ");
    assert_eq!(last_text(&app), "Usage: .load FILE");
    run(&mut app, &mut runtime, &format!(".load {invalid}"));
    assert_eq!(
        last_text(&app),
        format!("nucleoid: cannot read {invalid}: stream did not contain valid UTF-8")
    );
    run(&mut app, &mut runtime, &format!(".load {control}"));
    let escaped = format!(
        "nucleoid: cannot read {}: ",
        output::visible(&control, false)
    );
    assert!(last_text(&app).starts_with(&escaped), "{}", last_text(&app));
    assert!(last_text(&app).contains("a\\tb\\u{1b}.nuc"));
    for source in [".loadx", ".Load x.nuc", ".load:x.nuc"] {
        run(&mut app, &mut runtime, source);
        assert_eq!(
            last_text(&app),
            format!("Unknown command '{source}'. Type .help for commands.")
        );
    }
    assert_eq!(app.entries.len(), 7);
    for entry in &app.entries {
        assert!(entry.output.is_error(View::Text), "{}", entry.source);
        assert_eq!(entry.diagnostics, "", "{}", entry.source);
    }
    assert_eq!(runtime.graph.len(), 0);
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Nothing to undo.");
}

#[test]
fn a_load_line_in_an_input_of_several_lines_is_source() {
    let model = "tests/fixtures/bare-super.nuc";
    assert!(std::path::Path::new(model).is_file());
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for source in [
        format!(".load {model}\nseed"),
        format!("seed\n.load {model}"),
    ] {
        run(&mut app, &mut runtime, &source);
        let entry = app.entries.last().unwrap();
        assert_eq!(entry.source, source);
        assert!(entry.output.is_error(View::Text), "{source}");
        assert!(
            last_text(&app).starts_with("SyntaxError: Unexpected '.'"),
            "{}",
            last_text(&app)
        );
    }
    assert_eq!(runtime.graph.len(), 0);
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Nothing to undo.");
}

#[test]
fn load_completes_from_its_prefix_reads_the_file_anew_and_is_in_the_help() {
    let files = LoadFiles::new("completion");
    let live = files.file("live.nuc", b"v = 1\n");
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for prefix in [".l", ".lo", ".loa"] {
        app.editor = editor::new(prefix);
        key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(app.editor.lines(), [".load"], "{prefix}");
    }
    app.editor.insert_str(format!(" {live}"));
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(last_text(&app), "1");
    std::fs::write(&live, "v = 2\n").unwrap();
    key(
        &mut app,
        &mut runtime,
        KeyCode::Char('p'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(app.editor.lines(), [format!(".load {live}")]);
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(last_text(&app), "2");
    run(&mut app, &mut runtime, ".help");
    let help: Vec<&str> = last_text(&app).lines().collect();
    let position = help
        .iter()
        .position(|line| *line == ".load FILE       Run a file in the session as one input")
        .unwrap();
    assert!(help[position + 1].starts_with(".clear "));
    assert_eq!(
        help.iter().filter(|line| line.starts_with(".load")).count(),
        1
    );
}

#[test]
fn facts_load_in_either_mode_as_their_program_and_never_when_typed() {
    let files = LoadFiles::new("facts");
    let saved = files.root.join("saved.nuc").display().to_string();
    let rows = "{\"price\": 9, \"rows\": [[2, \"${price}\"], [3, \"b\"]]}";
    let twin = "price = 9\nrows = [[2, \"\\${price}\"], [3, \"b\"]]\n";
    let rows_path = files.file("rows.json", rows.as_bytes());
    let high_path = files.file("high.json", b"{\"rows\": [],\n \"price\": 25}");
    for mode in [KeyCode::F(1), KeyCode::F(2)] {
        let mut typed = App::new(false, true);
        let mut typed_runtime = Runtime::new();
        let mut loaded = App::new(false, true);
        let mut runtime = Runtime::new();
        let guard = "price = 1\nif price > 20: throw \"too high\"";
        run(&mut typed, &mut typed_runtime, guard);
        run(&mut loaded, &mut runtime, guard);
        key(&mut loaded, &mut runtime, mode, KeyModifiers::NONE);
        assert_eq!(loaded.mode == Mode::Chat, mode == KeyCode::F(2));
        let before = world(&runtime);

        run(&mut typed, &mut typed_runtime, twin);
        run(&mut loaded, &mut runtime, &format!(".load {rows_path}"));
        let expected = typed.entries.last().unwrap();
        let entry = loaded.entries.last().unwrap();
        assert_eq!(entry.source, format!(".load {rows_path}"));
        assert!(entry.output.table().is_some());
        assert_eq!(entry.diagnostics, expected.diagnostics);
        for view in View::ALL {
            assert_eq!(entry.output.text(view), expected.output.text(view));
        }
        assert_eq!(world(&runtime), world(&typed_runtime));

        run(&mut loaded, &mut runtime, &format!(".load {high_path}"));
        assert_eq!(last_text(&loaded), "too high (line 2, column 2)");
        run(&mut loaded, &mut runtime, rows);
        assert_eq!(
            last_text(&loaded),
            "SyntaxError: Unexpected ':' (line 1, column 11)"
        );
        assert_eq!(world(&runtime), world(&typed_runtime));
        run(&mut loaded, &mut runtime, &format!(".save {saved}"));
        assert_eq!(
            std::fs::read_to_string(&saved).unwrap(),
            format!("{guard}\n{twin}")
        );
        run(&mut loaded, &mut runtime, ".undo");
        assert_eq!(world(&runtime), before);
    }
}

#[test]
fn save_writes_the_program_from_either_mode_as_a_message_entry() {
    let files = LoadFiles::new("save-modes");
    let model = files.file("model.nuc", b"class Room\r\nr = Room(width=2)\r\n\r\n");
    let saved = files.root.join("saved.nuc").display().to_string();
    let message = |inputs: &str| format!("Saved {inputs} to {}.", output::visible(&saved, false));
    let mut app = App::new(false, true);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, &format!(".load {model}"));
    run(&mut app, &mut runtime, "r.width = 3\nr.width");
    run(&mut app, &mut runtime, "missing");
    run(&mut app, &mut runtime, "r.width + 1");
    run(&mut app, &mut runtime, &format!(".save {saved}"));
    let entry = app.entries.last().unwrap();
    assert_eq!(entry.source, format!(".save {saved}"));
    assert_eq!(last_text(&app), message("2 inputs"));
    assert!(!entry.output.is_error(View::Text));
    assert_eq!(entry.diagnostics, "");
    assert_eq!(
        std::fs::read(&saved).unwrap(),
        b"class Room\r\nr = Room(width=2)\nr.width = 3\nr.width\n"
    );

    key(&mut app, &mut runtime, KeyCode::F(2), KeyModifiers::NONE);
    app.editor = editor::new(&format!("  .save {saved}  "));
    assert!(!key(
        &mut app,
        &mut runtime,
        KeyCode::Enter,
        KeyModifiers::NONE
    ));
    assert_eq!(last_text(&app), message("2 inputs"));
    assert_eq!(app.history.last(), Some(&format!("  .save {saved}")));
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid 'r.width = 3 ...'.");
    run(&mut app, &mut runtime, &format!(".save {saved}"));
    assert_eq!(last_text(&app), message("1 input"));
    assert_eq!(
        std::fs::read(&saved).unwrap(),
        b"class Room\r\nr = Room(width=2)\n"
    );
    run(&mut app, &mut runtime, ".clear");
    run(&mut app, &mut runtime, &format!(".save {saved}"));
    assert_eq!(last_text(&app), message("0 inputs"));
    assert_eq!(std::fs::read(&saved).unwrap(), b"");
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid '.clear'.");
    run(&mut app, &mut runtime, "r.width");
    assert_eq!(last_text(&app), "2");
    assert!(app.mode == Mode::Chat);
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn the_workspace_program_starts_with_the_opening_sources() {
    let files = LoadFiles::new("save-opening");
    let saved = files.root.join("saved.nuc").display().to_string();
    let opening = "class Room\nr = Room(width=2)\n";
    let mut runtime = Runtime::new();
    runtime.run(opening).unwrap();
    let mut app = App::new_with_opening(false, false, vec![Arc::from(opening)]);
    run(&mut app, &mut runtime, "r.width = 3");
    run(&mut app, &mut runtime, &format!(".save {saved}"));
    assert_eq!(
        last_text(&app),
        format!("Saved 2 inputs to {}.", output::visible(&saved, false))
    );
    assert_eq!(
        std::fs::read(&saved).unwrap(),
        b"class Room\nr = Room(width=2)\nr.width = 3\n"
    );
    run(&mut app, &mut runtime, ".undo");
    run(&mut app, &mut runtime, &format!(".save {saved}"));
    assert_eq!(
        std::fs::read(&saved).unwrap(),
        b"class Room\nr = Room(width=2)\n"
    );
    run(&mut app, &mut runtime, ".clear");
    run(&mut app, &mut runtime, &format!(".save {saved}"));
    assert_eq!(std::fs::read(&saved).unwrap(), b"");
    assert_eq!(runtime.assertions_run(), 0);
}

#[test]
fn save_errors_are_error_entries_that_change_nothing() {
    let files = LoadFiles::new("save-errors");
    let missing = files
        .root
        .join("missing")
        .join("model.nuc")
        .display()
        .to_string();
    let folder = files.root.display().to_string();
    let control = files
        .root
        .join("a\tb\u{1b}")
        .join("model.nuc")
        .display()
        .to_string();
    let mut app = App::new(false, true);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "a = 1");
    run(&mut app, &mut runtime, ".save");
    assert_eq!(last_text(&app), "Usage: .save FILE");
    run(&mut app, &mut runtime, "  .save   ");
    assert_eq!(last_text(&app), "Usage: .save FILE");
    for path in [&missing, &folder, &control] {
        run(&mut app, &mut runtime, &format!(".save {path}"));
        let prefix = format!("nucleoid: cannot write {}: ", output::visible(path, false));
        assert!(last_text(&app).starts_with(&prefix), "{}", last_text(&app));
        assert!(last_text(&app).len() > prefix.len(), "{}", last_text(&app));
    }
    assert!(last_text(&app).contains("a\\tb\\u{1b}"));
    for source in [".savex", ".Save x.nuc", ".save:x.nuc", ".SAVE x.nuc"] {
        run(&mut app, &mut runtime, source);
        assert_eq!(
            last_text(&app),
            format!("Unknown command '{source}'. Type .help for commands.")
        );
    }
    assert_eq!(app.entries.len(), 10);
    for entry in app.entries.iter().skip(1) {
        assert!(entry.output.is_error(View::Text), "{}", entry.source);
        assert_eq!(entry.diagnostics, "", "{}", entry.source);
    }
    assert!(!files.root.join("missing").exists());
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid 'a = 1'.");
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Nothing to undo.");
}

#[test]
fn save_messages_escape_control_characters_of_the_path() {
    let files = LoadFiles::new("save-escapes");
    let name = "saved\u{7f}.nuc";
    let saved = files.root.join(name).display().to_string();
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "a = 1");
    run(&mut app, &mut runtime, &format!(".save {saved}"));
    assert_eq!(
        last_text(&app),
        format!("Saved 1 input to {}.", output::visible(&saved, false))
    );
    assert!(last_text(&app).ends_with("saved\\u{7f}.nuc."));
    assert_eq!(std::fs::read(files.root.join(name)).unwrap(), b"a = 1\n");
}

#[test]
fn save_completes_from_its_prefix_joins_the_history_and_is_in_the_help() {
    let files = LoadFiles::new("save-completion");
    let saved = files.root.join("saved.nuc").display().to_string();
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "a = 1");
    for prefix in [".s", ".sa", ".sav"] {
        app.editor = editor::new(prefix);
        key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(app.editor.lines(), [".save"], "{prefix}");
    }
    app.editor.insert_str(format!(" {saved}"));
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(std::fs::read(&saved).unwrap(), b"a = 1\n");
    run(&mut app, &mut runtime, "b = 2");
    for _ in 0..2 {
        key(
            &mut app,
            &mut runtime,
            KeyCode::Char('p'),
            KeyModifiers::CONTROL,
        );
    }
    assert_eq!(app.editor.lines(), [format!(".save {saved}")]);
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(
        last_text(&app),
        format!("Saved 2 inputs to {}.", output::visible(&saved, false))
    );
    assert_eq!(std::fs::read(&saved).unwrap(), b"a = 1\nb = 2\n");
    run(&mut app, &mut runtime, ".help");
    let help: Vec<&str> = last_text(&app).lines().collect();
    let position = help
        .iter()
        .position(|line| {
            *line == ".save FILE       Save the inputs that changed runtime state to a file"
        })
        .unwrap();
    assert_eq!(
        help[position + 1],
        ".load FILE       Run a file in the session as one input"
    );
    assert!(help[position + 2].starts_with(".clear "));
    assert_eq!(
        help.iter().filter(|line| line.starts_with(".save")).count(),
        1
    );
}

#[test]
fn a_save_line_in_an_input_of_several_lines_is_source() {
    let files = LoadFiles::new("save-several-lines");
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "m = 1");
    for source in [
        ".save missing-folder-231/model.nuc\nm",
        "m\n.save missing-folder-231/model.nuc",
    ] {
        run(&mut app, &mut runtime, source);
        let entry = app.entries.last().unwrap();
        assert_eq!(entry.source, source);
        assert!(entry.output.is_error(View::Text), "{source}");
        assert!(
            last_text(&app).starts_with("SyntaxError: Unexpected '.'"),
            "{}",
            last_text(&app)
        );
    }
    let saved = files.root.join("saved.nuc").display().to_string();
    run(&mut app, &mut runtime, &format!(".save {saved}"));
    assert_eq!(std::fs::read(&saved).unwrap(), b"m = 1\n");
}

const STATE_HELP: &str = ".state           List the variables and instances in runtime state";
const PEOPLE_STATE: &str = "state (2 variables, 1 class)
  ann = {\"id\":\"ann\",\"name\":\"Ann\"}
  total = 2.0
  class Person (1 instance)
    ann = {\"id\":\"ann\",\"name\":\"Ann\"}";
const PEOPLE_STATE_JSON: &str = "{\"classes\":[{\"instances\":[{\"id\":\"ann\",\"value\":{\"id\":\"ann\",\"name\":\"Ann\"}}],\"name\":\"Person\"}],\"variables\":[{\"name\":\"ann\",\"value\":{\"id\":\"ann\",\"name\":\"Ann\"}},{\"name\":\"total\",\"value\":2.0}]}";

#[test]
fn state_lists_the_session_in_every_view_and_mode_without_changing_it() {
    for mode in [Mode::Editor, Mode::Chat] {
        let mut app = App::new(false, true);
        let mut runtime = Runtime::new();
        app.set_mode(mode);
        run(
            &mut app,
            &mut runtime,
            "class Person(this.name)\nann = Person(\"Ann\")\ntotal = 2",
        );
        let before = world(&runtime);
        for source in [".state", "  .state  ", ".state\t"] {
            run(&mut app, &mut runtime, source);
            assert_eq!(world(&runtime), before, "{source:?}");
            let entry = app.entries.last().unwrap();
            assert_eq!(entry.source, source.trim_end());
            assert_eq!(entry.diagnostics, "");
            assert!(entry.output.table().is_none());
            assert_eq!(entry.output.text(View::Text), PEOPLE_STATE);
            assert_eq!(entry.output.text(View::Table), PEOPLE_STATE);
            assert_eq!(entry.output.text(View::Json), PEOPLE_STATE_JSON);
            assert_eq!(
                app.history.last().map(String::as_str),
                Some(source.trim_end())
            );
        }
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        for view in View::ALL {
            assert!(
                !app.entries.last().unwrap().output.is_error(view),
                "{}",
                view.label()
            );
            app.set_view(view);
            terminal.draw(|frame| app.draw(frame)).unwrap();
            let screen = (0..30)
                .map(|row| screen_line(&terminal, row))
                .collect::<Vec<_>>()
                .join("\n");
            let shown = if view == View::Json {
                "{\"classes\":[{\"instances\":"
            } else {
                "state (2 variables, 1 class)"
            };
            assert!(screen.contains(shown), "{}:\n{screen}", view.label());
        }
    }
}

#[test]
fn a_state_entry_keeps_the_listing_of_its_moment_and_is_no_undo_step() {
    let mut app = App::new(true, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, ".state");
    assert_eq!(
        app.entries.last().unwrap().output.text(app.view),
        "{\"classes\":[],\"variables\":[]}"
    );
    assert_eq!(last_text(&app), "state (0 variables, 0 classes)");
    run(&mut app, &mut runtime, "total = 2");
    run(&mut app, &mut runtime, ".state");
    run(&mut app, &mut runtime, "total = 3");
    assert_eq!(
        app.entries[2].output.text(View::Text),
        "state (1 variable, 0 classes)\n  total = 2.0"
    );
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid 'total = 3'.");
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid 'total = 2'.");
    run(&mut app, &mut runtime, ".state");
    assert_eq!(last_text(&app), "state (0 variables, 0 classes)");
    run(&mut app, &mut runtime, "x = 1");
    run(&mut app, &mut runtime, ".clear");
    run(&mut app, &mut runtime, ".state");
    assert_eq!(last_text(&app), "state (0 variables, 0 classes)");
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid '.clear'.");
    run(&mut app, &mut runtime, ".state");
    assert_eq!(last_text(&app), "state (1 variable, 0 classes)\n  x = 1.0");
}

#[test]
fn state_escapes_control_characters_in_every_view() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(
        &mut app,
        &mut runtime,
        "t = String.fromCharCode(127)\nu = String.fromCharCode(133)\nv = \"tab\\there\"",
    );
    run(&mut app, &mut runtime, ".state");
    let output = &app.entries.last().unwrap().output;
    let text = "state (3 variables, 0 classes)\n  t = \"\\u{7f}\"\n  u = \"\\u{85}\"\n  v = \"tab\\there\"";
    assert_eq!(output.text(View::Text), text);
    assert_eq!(output.text(View::Table), text);
    assert_eq!(
        output.text(View::Json),
        "{\"classes\":[],\"variables\":[{\"name\":\"t\",\"value\":\"\\u{7f}\"},{\"name\":\"u\",\"value\":\"\\u{85}\"},{\"name\":\"v\",\"value\":\"tab\\there\"}]}"
    );
}

#[test]
fn state_completes_from_its_prefix_and_is_in_the_help_once_after_graph() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for prefix in [".st", ".sta", ".stat"] {
        app.editor = editor::new(prefix);
        key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(app.editor.lines(), [".state"], "{prefix}");
    }
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(last_text(&app), "state (0 variables, 0 classes)");
    run(&mut app, &mut runtime, ".help");
    let help: Vec<&str> = last_text(&app).lines().collect();
    let state = help.iter().position(|line| *line == STATE_HELP).unwrap();
    let graph = help
        .iter()
        .position(|line| line.starts_with(".graph "))
        .unwrap();
    assert!(graph < state, "{help:?}");
    assert_eq!(
        help.iter()
            .filter(|line| line.starts_with(".state"))
            .count(),
        1
    );
}

#[test]
fn a_state_line_in_an_input_of_several_lines_is_source() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "m = 1");
    for (state, undo) in [("m\n.state", "m\n.undo"), (".state\nm", ".undo\nm")] {
        run(&mut app, &mut runtime, undo);
        let entry = app.entries.last().unwrap();
        let expected = (
            entry.output.text(View::Text).to_owned(),
            entry.output.is_error(View::Text),
        );
        run(&mut app, &mut runtime, state);
        let entry = app.entries.last().unwrap();
        assert_eq!(entry.source, state);
        assert_eq!(
            (
                entry.output.text(View::Text).to_owned(),
                entry.output.is_error(View::Text)
            ),
            expected,
            "{state}"
        );
    }
}

const DOT_HELP: &str = ".dot             Print the logic graph as a Graphviz DOT digraph";
const EMPTY_DIGRAPH: &str = "digraph \"logic graph\" {\n}";
const ONE_DIGRAPH: &str = "digraph \"logic graph\" {\n  n0 [label=\"a [variable]\"]\n}";
const CHAIN_DIGRAPH: &str = "digraph \"logic graph\" {
  n0 [label=\"a [variable]\"]
  n1 [label=\"b [variable]\"]
  n0 -> n1
}";

#[test]
fn dot_draws_the_session_in_every_view_and_mode_without_changing_it() {
    for mode in [Mode::Editor, Mode::Chat] {
        let mut app = App::new(false, true);
        let mut runtime = Runtime::new();
        app.set_mode(mode);
        run(&mut app, &mut runtime, "a = 1\nb = a + 1");
        let before = world(&runtime);
        for source in [".dot", "  .dot  ", ".dot\t"] {
            let entries = app.entries.len();
            run(&mut app, &mut runtime, source);
            assert_eq!(app.entries.len(), entries + 1, "{source:?}");
            assert_eq!(world(&runtime), before, "{source:?}");
            let entry = app.entries.last().unwrap();
            assert_eq!(entry.source, source.trim_end());
            assert_eq!(entry.diagnostics, "");
            assert!(entry.output.table().is_none());
            for view in View::ALL {
                assert_eq!(entry.output.text(view), CHAIN_DIGRAPH, "{}", view.label());
                assert!(!entry.output.is_error(view), "{}", view.label());
            }
            assert_eq!(
                app.history.last().map(String::as_str),
                Some(source.trim_end())
            );
        }
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        for view in View::ALL {
            app.set_view(view);
            terminal.draw(|frame| app.draw(frame)).unwrap();
            let screen = (0..30)
                .map(|row| screen_line(&terminal, row))
                .collect::<Vec<_>>()
                .join("\n");
            assert!(
                screen.contains("digraph \"logic graph\" {"),
                "{}:\n{screen}",
                view.label()
            );
        }
    }
}

#[test]
fn a_dot_entry_keeps_the_digraph_of_its_moment_and_is_no_undo_step() {
    let mut app = App::new(true, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, ".dot");
    assert_eq!(
        app.entries.last().unwrap().output.text(app.view),
        EMPTY_DIGRAPH
    );
    run(&mut app, &mut runtime, "a = 1");
    run(&mut app, &mut runtime, "b = a + 1");
    run(&mut app, &mut runtime, ".dot");
    run(&mut app, &mut runtime, "c = b + 1");
    assert_eq!(app.entries[3].output.text(View::Text), CHAIN_DIGRAPH);
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid 'c = b + 1'.");
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid 'b = a + 1'.");
    run(&mut app, &mut runtime, ".dot");
    assert_eq!(last_text(&app), ONE_DIGRAPH);
    run(&mut app, &mut runtime, ".clear");
    run(&mut app, &mut runtime, ".dot");
    assert_eq!(last_text(&app), EMPTY_DIGRAPH);
    run(&mut app, &mut runtime, ".undo");
    assert_eq!(last_text(&app), "Undid '.clear'.");
    run(&mut app, &mut runtime, ".dot");
    assert_eq!(last_text(&app), ONE_DIGRAPH);
}

#[test]
fn dot_escapes_control_characters_and_keeps_the_digraph_escapes() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(
        &mut app,
        &mut runtime,
        "s = \"x\"\nif s == \"a\tb\u{7f}c\u{85}d\\\\e\\\"f\\ng&amp;h\":\n    t = 1\n",
    );
    run(&mut app, &mut runtime, ".dot");
    let output = &app.entries.last().unwrap().output;
    let text = r#"digraph "logic graph" {
  n0 [label="s [variable]"]
  n1 [label="if(s==\"a\tb\u{7f}c\u{85}d\\e\"f\ng&amp;amp;h\") [if]"]
  n0 -> n1
}"#;
    for view in View::ALL {
        assert_eq!(output.text(view), text, "{}", view.label());
    }
    assert!(
        !output
            .text(View::Text)
            .chars()
            .any(|character| character.is_control() && character != '\n')
    );
}

#[test]
fn dot_completes_from_its_prefixes_and_is_in_the_help_once_after_state() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for prefix in [".d", ".do"] {
        app.editor = editor::new(prefix);
        key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(app.editor.lines(), [".dot"], "{prefix}");
    }
    key(&mut app, &mut runtime, KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(last_text(&app), EMPTY_DIGRAPH);
    let commands = Completion::find(&runtime, &editor::new("."), false).unwrap();
    assert_eq!(
        commands
            .candidates
            .iter()
            .filter(|name| *name == ".dot")
            .count(),
        1
    );
    run(&mut app, &mut runtime, ".help");
    let help: Vec<&str> = last_text(&app).lines().collect();
    let dot = help.iter().position(|line| *line == DOT_HELP).unwrap();
    let state = help
        .iter()
        .position(|line| line.starts_with(".state "))
        .unwrap();
    assert!(state < dot, "{help:?}");
    assert_eq!(
        help.iter().filter(|line| line.starts_with(".dot")).count(),
        1
    );
}

#[test]
fn other_dot_lines_hold_no_digraph_and_an_input_of_several_lines_is_source() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, "m = 1");
    let before = world(&runtime);
    for source in [".dot x", ".dotx", ".Dot", ".dot on"] {
        run(&mut app, &mut runtime, source);
        assert_eq!(world(&runtime), before, "{source}");
        let entry = app.entries.last().unwrap();
        assert_eq!(entry.source, source);
        for view in View::ALL {
            assert!(!entry.output.text(view).contains("digraph"), "{source}");
        }
    }
    for (dot, undo) in [("m\n.dot", "m\n.undo"), (".dot\nm", ".undo\nm")] {
        run(&mut app, &mut runtime, undo);
        let entry = app.entries.last().unwrap();
        let expected = (
            entry.output.text(View::Text).to_owned(),
            entry.output.is_error(View::Text),
        );
        run(&mut app, &mut runtime, dot);
        let entry = app.entries.last().unwrap();
        assert_eq!(entry.source, dot);
        assert_eq!(
            (
                entry.output.text(View::Text).to_owned(),
                entry.output.is_error(View::Text)
            ),
            expected,
            "{dot}"
        );
    }
}

const ROOMS: &str = "class Room(this.temp)
every Room.hot = .temp > 30
if any Room.hot: throw \"too hot\"
lab = Room(25)";
const TOO_HOT: [&str; 4] = [
    "too hot (line 1, column 1)",
    "  in if($Room.hot)@lab",
    "  after lab.hot = true ($Room.hot = $Room.temp>30)",
    "  after lab.temp = 35.0",
];

#[test]
fn the_workspace_shows_the_trace_of_an_error_in_its_block() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, ROOMS);
    run(&mut app, &mut runtime, "lab.temp = 35");
    assert_eq!(last_text(&app), TOO_HOT[0]);

    runtime.set_error_traces(true);
    run(&mut app, &mut runtime, "lab.temp = 35");
    let failed = app.entries.last().unwrap();
    assert_eq!(failed.diagnostics, "");
    for view in View::ALL {
        assert!(failed.output.is_error(view));
        assert_eq!(failed.output.text(view), TOO_HOT.join("\n"));
    }
    for mode in [Mode::Editor, Mode::Chat] {
        app.set_mode(mode);
        for view in View::ALL {
            app.set_view(view);
            let mut terminal = Terminal::new(TestBackend::new(90, 60)).unwrap();
            terminal.draw(|frame| app.draw(frame)).unwrap();
            let lines: Vec<String> = (0..60).map(|row| screen_line(&terminal, row)).collect();
            let last = lines
                .iter()
                .rposition(|line| line.contains(TOO_HOT[0]))
                .unwrap();
            for (line, expected) in lines[last..].iter().zip(TOO_HOT) {
                assert!(line.contains(expected), "{}: {line:?}", view.label());
            }
        }
    }

    run(&mut app, &mut runtime, "missing");
    assert_eq!(
        last_text(&app),
        "ReferenceError: missing is not defined (line 1, column 1)"
    );
    run(&mut app, &mut runtime, ".undo");
    assert!(last_text(&app).starts_with("Undid 'class Room"));
}

#[test]
fn a_loaded_file_shows_its_trace_and_clearing_keeps_the_setting() {
    let files = LoadFiles::new("traces");
    let rooms = files.file("rooms.nuc", format!("{ROOMS}\nlab.temp = 35\n").as_bytes());
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    runtime.set_error_traces(true);
    run(&mut app, &mut runtime, "y = 1");
    for command in [".help", ".undo", ".redo", ".clear"] {
        run(&mut app, &mut runtime, command);
        run(&mut app, &mut runtime, &format!(".load {rooms}"));
        assert_eq!(
            last_text(&app),
            TOO_HOT.join("\n").replace("line 1", "line 5"),
            "after {command}"
        );
    }
    run(&mut app, &mut runtime, "x = 0\nif x != 0: throw \"a\\tb\"");
    run(&mut app, &mut runtime, "x = \"c\\td\"");
    assert_eq!(
        last_text(&app),
        "a\\tb (line 1, column 1)\n  in if(x!=0)\n  after x = \"c\\td\""
    );
}

const TRACE_HELP: &str = ".trace [on|off]  Toggle error traces";
const TRACE_KINDS: [&str; 8] = [
    "lab.temp = 35",
    "lab.temp = 20",
    "x = [1,, 2]",
    "assert(lab.temp, 99)",
    "y = missing",
    "try:\n    lab.temp = 40\ncatch e:\n    e",
    "lab.temp",
    "lab.temp = 36",
];
const QUEUED_RULE: [&str; 12] = [
    "class Room(temp):\n    if temp > 30: throw \"too hot\"\n    this.temp = temp",
    "class Hall(this.seats)",
    "main = Hall(3)",
    "class Yard()",
    "every Yard.seats = 5",
    "limit = 10",
    "def low() => limit.value < 5",
    "lab = Room(20)",
    "def ask(steps):\n    if low(): throw \"asked\"\n    return steps.length",
    "known = ask(why lab)",
    "limit = 1",
    "lab = Room(35)",
];

#[derive(Debug, PartialEq, Eq)]
struct Shown {
    source: String,
    views: Vec<(String, bool)>,
    diagnostics: String,
}

fn shown(entry: &Entry) -> Shown {
    Shown {
        source: entry.source.clone(),
        views: View::ALL
            .into_iter()
            .map(|view| {
                (
                    entry.output.text(view).to_owned(),
                    entry.output.is_error(view),
                )
            })
            .collect(),
        diagnostics: entry.diagnostics.clone(),
    }
}

fn shown_session(inputs: &[&str], traced: bool) -> Vec<Shown> {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    runtime.set_error_traces(traced);
    for input in inputs {
        run(&mut app, &mut runtime, input);
    }
    app.entries.iter().map(shown).collect()
}

#[test]
fn trace_turns_the_traces_of_the_following_inputs_on_and_off_in_both_modes() {
    for mode in [Mode::Editor, Mode::Chat] {
        let mut app = App::new(false, false);
        app.set_mode(mode);
        let mut runtime = Runtime::new();
        run(&mut app, &mut runtime, ROOMS);
        for (command, reply, traced) in [
            (".trace on", "trace on.", true),
            (".trace on", "trace on.", true),
            (".trace", "trace off.", false),
            (".trace", "trace on.", true),
            (".trace off", "trace off.", false),
            (".trace off", "trace off.", false),
            ("  .trace   on  ", "trace on.", true),
            (".trace\toff", "trace off.", false),
        ] {
            run(&mut app, &mut runtime, command);
            let entry = app.entries.last().unwrap();
            assert_eq!(entry.source.trim(), command.trim(), "{command}");
            assert_eq!(entry.diagnostics, "", "{command}");
            for view in View::ALL {
                assert!(!entry.output.is_error(view), "{command}");
                assert_eq!(entry.output.text(view), reply, "{command}");
            }
            assert_eq!(runtime.error_traces(), traced, "{command}");
            run(&mut app, &mut runtime, "lab.temp = 35");
            let expected = if traced {
                TOO_HOT.join("\n")
            } else {
                TOO_HOT[0].to_owned()
            };
            assert_eq!(last_text(&app), expected, "{command}");
        }
    }
}

#[test]
fn trace_starts_from_the_runtime_setting_and_is_no_step() {
    let inputs = [
        ROOMS,
        "x = 1",
        ".trace",
        ".undo",
        ".trace",
        ".redo",
        ".trace",
        ".clear",
        ".undo",
        "lab.temp = 35",
    ];
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    runtime.set_error_traces(true);
    for input in inputs {
        run(&mut app, &mut runtime, input);
    }
    let mut untoggled = App::new(false, false);
    let mut untoggled_runtime = Runtime::new();
    for input in inputs
        .into_iter()
        .filter(|input| !input.starts_with(".trace"))
    {
        run(&mut untoggled, &mut untoggled_runtime, input);
    }
    let (replies, others): (Vec<Shown>, Vec<Shown>) = app
        .entries
        .iter()
        .map(shown)
        .partition(|entry| entry.source.starts_with(".trace"));
    let replies: Vec<&str> = replies
        .iter()
        .map(|reply| reply.views[0].0.as_str())
        .collect();
    assert_eq!(replies, ["trace off.", "trace on.", "trace off."]);
    assert_eq!(
        others,
        untoggled.entries.iter().map(shown).collect::<Vec<_>>()
    );
    assert_eq!(world(&runtime), world(&untoggled_runtime));
    assert!(!runtime.error_traces());
}

#[test]
fn after_the_toggle_the_workspace_shows_what_the_setting_shows_from_the_start() {
    let kinds = [&[ROOMS][..], &TRACE_KINDS[..]].concat();
    let commands = [
        ROOMS,
        "lab.temp = 35",
        "x = 1",
        ".undo",
        "lab.temp = 36",
        ".redo",
        "lab.temp = 37",
        ".clear",
        ROOMS,
        "lab.temp = 38",
        ".graph on",
        "lab.temp = 39",
        ".json on",
        "lab.temp = 40",
        ".table",
        "lab.temp = 41",
    ];
    let mut sessions = vec![(kinds, 0), (commands.to_vec(), 0)];
    for reaching in ["y = 1", "lab = Room(20)", "side = Hall(9)"] {
        let queued = [&QUEUED_RULE[..], &[reaching][..]].concat();
        sessions.push((queued, QUEUED_RULE.len() - 2));
    }
    for (inputs, from) in sessions {
        let plain = shown_session(&inputs, false);
        let traced = shown_session(&inputs, true);
        assert_ne!(plain, traced, "{inputs:?}");
        for at in from..=inputs.len() {
            for (toggle, from_traced) in [
                (".trace on", false),
                (".trace", false),
                (".trace off", true),
                (".trace", true),
            ] {
                let toggled = [&inputs[..at], &[toggle][..], &inputs[at..]].concat();
                let mut entries = shown_session(&toggled, from_traced);
                let reply = entries.remove(at);
                let (first, then, text) = if from_traced {
                    (&traced, &plain, "trace off.")
                } else {
                    (&plain, &traced, "trace on.")
                };
                assert_eq!(reply.source, toggle);
                assert_eq!(reply.views, vec![(text.to_owned(), false); View::ALL.len()]);
                assert_eq!(reply.diagnostics, "");
                let expected: Vec<&Shown> = first[..at].iter().chain(&then[at..]).collect();
                assert_eq!(
                    entries.iter().collect::<Vec<_>>(),
                    expected,
                    "{toggle} before input {at} of {inputs:?}"
                );
            }
        }
    }
}

#[test]
fn trace_completes_from_its_prefixes_and_is_in_the_help_once_after_graph() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for prefix in [".tr", ".tra", ".trac"] {
        app.editor = editor::new(prefix);
        key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(app.editor.lines(), [".trace"], "{prefix}");
    }
    app.editor = editor::new(".t");
    key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
    assert_eq!(app.editor.lines(), [".table"]);
    for prefix in [".", ".t"] {
        let commands = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(
            commands
                .candidates
                .iter()
                .filter(|name| *name == ".trace")
                .count(),
            1,
            "{prefix}"
        );
    }
    run(&mut app, &mut runtime, ".help");
    let help: Vec<&str> = last_text(&app).lines().collect();
    let trace = help.iter().position(|line| *line == TRACE_HELP).unwrap();
    let graph = help
        .iter()
        .position(|line| line.starts_with(".graph "))
        .unwrap();
    assert!(graph < trace, "{help:?}");
    assert_eq!(
        help.iter()
            .filter(|line| line.starts_with(".trace"))
            .count(),
        1
    );
}

const STEPS_HELP: &str = ".steps [N|off]   Set or show the step limit of each input";
const COUNTING_LOOP: &str = "while n < 100: n = n + 1";
const LIMIT_EXCEEDED: &str = "TypeError: Step limit exceeded";

#[track_caller]
fn assert_message(app: &App, text: &str) {
    let entry = app.entries.last().unwrap();
    assert_eq!(entry.diagnostics, "", "{text}");
    for view in View::ALL {
        assert!(!entry.output.is_error(view), "{text}");
        assert_eq!(entry.output.text(view), text);
    }
}

fn limit(steps: Option<u64>) -> Option<std::num::NonZeroU64> {
    steps.and_then(std::num::NonZeroU64::new)
}

fn stepped_session(
    inputs: &[&str],
    start: Option<u64>,
    change: Option<(usize, Option<u64>)>,
) -> Vec<Shown> {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    runtime.set_step_limit(limit(start));
    for (index, input) in inputs.iter().enumerate() {
        if let Some((at, steps)) = change {
            if at == index {
                runtime.set_step_limit(limit(steps));
            }
        }
        run(&mut app, &mut runtime, input);
    }
    app.entries.iter().map(shown).collect()
}

fn smallest_passing_limit(source: &str) -> u64 {
    let fits = |steps: u64| {
        let mut runtime = Runtime::new();
        runtime.set_step_limit(limit(Some(steps)));
        runtime.run(source).map_or_else(
            |error| !error.to_string().starts_with(LIMIT_EXCEEDED),
            |_| true,
        )
    };
    let mut high = 1;
    while !fits(high) {
        assert!(high < 1 << 20, "{source}");
        high *= 2;
    }
    let mut low = high / 2 + 1;
    while low < high {
        let middle = low + (high - low) / 2;
        if fits(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    high
}

#[test]
fn steps_sets_reports_and_lifts_the_limit_in_both_modes() {
    for mode in [Mode::Editor, Mode::Chat] {
        let mut app = App::new(false, false);
        app.set_mode(mode);
        let mut runtime = Runtime::new();
        run(&mut app, &mut runtime, ".steps");
        assert_message(&app, "steps off.");
        run(&mut app, &mut runtime, "n = 0");
        run(&mut app, &mut runtime, ".steps 50");
        assert_message(&app, "steps 50.");
        assert_eq!(runtime.step_limit(), limit(Some(50)));
        run(&mut app, &mut runtime, COUNTING_LOOP);
        assert!(app.entries.last().unwrap().output.is_error(View::Text));
        assert_eq!(
            last_text(&app),
            "TypeError: Step limit exceeded (line 1, column 1)"
        );
        run(&mut app, &mut runtime, ".steps");
        assert_message(
            &app,
            "steps 50.\nLast run spent 50 of 50 steps and ran out.",
        );
        run(&mut app, &mut runtime, ".steps off");
        assert_message(&app, "steps off.");
        assert_eq!(runtime.step_limit(), None);
        run(&mut app, &mut runtime, ".steps");
        assert_message(
            &app,
            "steps off.\nLast run spent 50 of 50 steps and ran out.",
        );
        run(&mut app, &mut runtime, "n");
        assert_eq!(last_text(&app), "0");
        run(&mut app, &mut runtime, COUNTING_LOOP);
        assert_eq!(last_text(&app), "null");
        run(&mut app, &mut runtime, "n");
        assert_eq!(last_text(&app), "100");
        run(&mut app, &mut runtime, ".steps");
        assert_message(&app, "steps off.");
        for (command, steps) in [
            ("  .steps   7  ", 7),
            (".steps\t+8", 8),
            (".steps 09", 9),
            (".steps 18446744073709551615", u64::MAX),
        ] {
            run(&mut app, &mut runtime, command);
            assert_eq!(app.entries.last().unwrap().source.trim(), command.trim());
            assert_message(&app, &format!("steps {steps}."));
            assert_eq!(runtime.step_limit(), limit(Some(steps)));
        }
    }
}

#[test]
fn steps_completes_from_its_prefixes_and_is_in_the_help_once_after_trace() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for prefix in [".ste", ".step"] {
        app.editor = editor::new(prefix);
        key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(app.editor.lines(), [".steps"], "{prefix}");
    }
    app.editor = editor::new(".st");
    key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
    assert_eq!(app.editor.lines(), [".state"]);
    for prefix in [".", ".s", ".st"] {
        let commands = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(
            commands
                .candidates
                .iter()
                .filter(|name| *name == ".steps")
                .count(),
            1,
            "{prefix}"
        );
    }
    run(&mut app, &mut runtime, ".help");
    let help: Vec<&str> = last_text(&app).lines().collect();
    let steps = help.iter().position(|line| *line == STEPS_HELP).unwrap();
    let trace = help
        .iter()
        .position(|line| line.starts_with(".trace "))
        .unwrap();
    assert!(trace < steps, "{help:?}");
    assert_eq!(
        help.iter()
            .filter(|line| line.starts_with(".steps"))
            .count(),
        1
    );
}

#[test]
fn steps_is_no_step_and_clear_undo_and_redo_keep_the_limit() {
    let inputs = [
        "x = 1",
        "x = 2",
        ".undo",
        ".redo",
        ".clear",
        ".undo",
        "y = x + 1",
        ".undo",
        ".redo",
        "x",
    ];
    let reference = stepped_session(&inputs, None, None);
    for (command, reply, steps) in [
        (".steps 1000", "steps 1000.", Some(1000)),
        (".steps off", "steps off.", None),
    ] {
        for at in 0..=inputs.len() {
            let toggled = [&inputs[..at], &[command][..], &inputs[at..]].concat();
            let mut app = App::new(false, false);
            let mut runtime = Runtime::new();
            runtime.set_step_limit(limit(Some(50)));
            for input in &toggled {
                run(&mut app, &mut runtime, input);
            }
            let mut entries: Vec<Shown> = app.entries.iter().map(shown).collect();
            let entry = entries.remove(at);
            assert_eq!(entry.source, command);
            assert_eq!(
                entry.views,
                vec![(reply.to_owned(), false); View::ALL.len()]
            );
            assert_eq!(entries, reference, "{command} before input {at}");
            assert_eq!(
                runtime.step_limit(),
                limit(steps),
                "{command} before input {at}"
            );
        }
    }
}

#[test]
fn after_steps_the_workspace_shows_what_a_limit_from_the_start_shows() {
    let failing =
        "try:\n    n = 0\n    while n < 50: n = n + 1\n    done = true\ncatch e:\n    caught = e";
    let sessions: [Vec<&str>; 4] = [
        vec![
            "n = 0",
            COUNTING_LOOP,
            "n",
            "k = 0\nrepeat 3:\n    k = k + 1",
            "k",
            ".steps",
        ],
        vec![
            ROOMS,
            "lab.temp = 35",
            "lab.hot",
            "lab.temp = 20",
            "lab.hot",
            ".steps",
        ],
        vec![
            "a = 1",
            "y = missing",
            "assert(a, 2)",
            "x = [1,, 2]",
            failing,
            "done",
            "caught",
            ".steps",
        ],
        vec![
            "a = 1",
            "b = a + 1",
            ".clear",
            ".undo",
            "b",
            ".redo",
            "a = 2",
            ".undo",
            ".state",
            ".dot",
            ".json on",
            ".table",
            ".json off",
            ".graph on",
            "n = 0",
            ".graph off",
            ".trace on",
            COUNTING_LOOP,
            ".trace off",
            "n",
            ".steps",
        ],
    ];
    for inputs in &sessions {
        let unlimited = stepped_session(inputs, None, None);
        let mut differs = false;
        for steps in [1, 2, 4, 5, 9, 50, 201, 1000] {
            let command = format!(".steps {steps}");
            let reply = (format!("steps {steps}."), false);
            let uniform = stepped_session(inputs, Some(steps), None);
            differs |= uniform != unlimited;

            let mut set = stepped_session(&[&[command.as_str()][..], inputs].concat(), None, None);
            let entry = set.remove(0);
            assert_eq!(entry.views, vec![reply.clone(); View::ALL.len()]);
            assert_eq!(set, uniform, "{inputs:?} under {steps}");

            let mut lifted =
                stepped_session(&[&[".steps off"][..], inputs].concat(), Some(steps), None);
            lifted.remove(0);
            assert_eq!(lifted, unlimited, "{inputs:?} from {steps}");

            if ![4, 50].contains(&steps) {
                continue;
            }
            for at in 0..=inputs.len() {
                let (before, after) = inputs.split_at(at);
                let mut typed = stepped_session(
                    &[before, &[command.as_str()][..], after].concat(),
                    None,
                    None,
                );
                let entry = typed.remove(at);
                assert_eq!(entry.views, vec![reply.clone(); View::ALL.len()]);
                let direct = stepped_session(inputs, None, Some((at, Some(steps))));
                assert_eq!(typed, direct, "{command} before input {at} of {inputs:?}");

                let mut typed = stepped_session(
                    &[before, &[".steps off"][..], after].concat(),
                    Some(steps),
                    None,
                );
                typed.remove(at);
                let direct = stepped_session(inputs, Some(steps), Some((at, None)));
                assert_eq!(typed, direct, ".steps off before input {at} of {inputs:?}");
            }
        }
        assert!(differs, "{inputs:?}");
    }
}

#[test]
fn the_workspace_reports_the_usage_that_the_smallest_passing_limit_measures() {
    let rooms = format!("{ROOMS}\nlab.temp = 35");
    let sources = [
        "x = 1",
        "y = missing",
        "k = 0\nrepeat 3:\n    k = k + 1",
        "n = 0\nwhile n < 100: n = n + 1",
        rooms.as_str(),
    ];
    for source in sources {
        let cost = smallest_passing_limit(source);
        let mut limits = vec![1, cost - 1, cost, cost + 1, 2 * cost];
        limits.retain(|steps| *steps > 0);
        limits.dedup();
        for steps in limits {
            let noun = if steps == 1 { "step" } else { "steps" };
            let ending = if cost > steps { " and ran out" } else { "" };
            let usage = format!(
                "Last run spent {} of {steps} {noun}{ending}.",
                cost.min(steps)
            );
            for (lift, current) in [
                (false, format!("steps {steps}.")),
                (true, "steps off.".to_owned()),
            ] {
                let mut app = App::new(false, false);
                let mut runtime = Runtime::new();
                run(&mut app, &mut runtime, &format!(".steps {steps}"));
                run(&mut app, &mut runtime, source);
                if lift {
                    run(&mut app, &mut runtime, ".steps off");
                }
                run(&mut app, &mut runtime, ".steps");
                assert_message(&app, &format!("{current}\n{usage}"));
            }
        }
    }
}

#[test]
fn the_specification_documents_the_workspace_help_line_of_steps() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, ".help");
    let line = last_text(&app)
        .lines()
        .find(|line| line.starts_with(".steps "))
        .unwrap();
    let specification = include_str!("../../nucleoid.spec.md").replace("\r\n", "\n");
    assert!(specification.contains(&format!("`{line}`")), "{line}");
}

#[test]
fn commands_and_inputs_that_run_nothing_leave_the_workspace_report_as_it_was() {
    let files = LoadFiles::new("steps-report");
    let syntax = files.file("syntax.nuc", b"a = (\n");
    let missing = files.root.join("missing.nuc").display().to_string();
    let saved = files.root.join("saved.nuc").display().to_string();
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for source in [".steps 10", "n = 0", COUNTING_LOOP, ".steps"] {
        run(&mut app, &mut runtime, source);
    }
    let report = last_text(&app).to_owned();
    assert!(report.ends_with(" and ran out."), "{report}");
    let commands = [
        "x = (".to_owned(),
        format!(".load {missing}"),
        format!(".load {syntax}"),
        format!(".save {saved}"),
    ];
    let settings = [
        ".state",
        ".dot",
        ".json on",
        ".json off",
        ".table on",
        ".table off",
        ".graph on",
        ".graph off",
        ".trace on",
        ".trace off",
        ".help",
        ".clear",
        ".undo",
        ".redo",
        ".chat",
        ".editor",
        ".steps",
    ];
    for source in commands.iter().map(String::as_str).chain(settings) {
        run(&mut app, &mut runtime, source);
        run(&mut app, &mut runtime, ".steps");
        assert_message(&app, &report);
    }
}

const NOW_HELP: &str = ".now [TIME|off]  Set or show the fixed current time";
const NOW_START: &str = "1700000000000";
const CLOCK_SESSIONS: [&[&str]; 3] = [
    &[
        "Date.now()",
        "stamp = Date()",
        "new Date().getTime()",
        "Date.UTC(2020, 0, 1)",
        "calendar = Date",
        "calendar.now()",
        "stamp",
    ],
    &[
        "class Order(this.due)",
        "every Order.late = Date.now() > .due",
        "o = Order(1796385600000)",
        "o.late",
        "o.due = 1796385600001",
        "o.late",
    ],
    &[
        "base = 1",
        "t = Date.now() + base",
        "x = [1,, 2]",
        "y = missing",
        "base = 2",
        "t",
        ".json on",
        "Date()",
        ".json off",
        ".state",
    ],
];

fn fixed_at(text: &str) -> SystemTime {
    crate::parse_time(text).unwrap()
}

fn timed_session(
    inputs: &[&str],
    start: Option<&str>,
    change: Option<(usize, &str)>,
) -> Vec<Shown> {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    runtime.set_fixed_time(start.map(fixed_at));
    for (index, input) in inputs.iter().enumerate() {
        if let Some((at, time)) = change {
            if at == index {
                runtime.set_fixed_time(Some(fixed_at(time)));
            }
        }
        run(&mut app, &mut runtime, input);
    }
    app.entries.iter().map(shown).collect()
}

#[test]
fn now_sets_shows_and_lifts_the_fixed_time_in_both_modes() {
    for mode in [Mode::Editor, Mode::Chat] {
        let mut app = App::new(false, false);
        app.set_mode(mode);
        let mut runtime = Runtime::new();
        run(&mut app, &mut runtime, ".now");
        assert_message(&app, "now off.");
        for (command, time) in [
            (".now 1796299200000", "1796299200000"),
            (".now 2026-12-03 12:00:00", "2026-12-03 12:00:00"),
            (".now -11644473600000", "-11644473600000"),
            (".now 910692730085477", "910692730085477"),
            (".now 2026", "2026"),
            ("  .now   7  ", "7"),
            (".now\t+8", "+8"),
            (".now 09", "09"),
        ] {
            run(&mut app, &mut runtime, command);
            assert_eq!(app.entries.last().unwrap().source.trim(), command.trim());
            let reply = last_text(&app).to_owned();
            assert_message(&app, &reply);
            assert_eq!(runtime.fixed_time(), Some(fixed_at(time)), "{command}");
            run(&mut app, &mut runtime, "Date.now()");
            assert_eq!(reply, format!("now {}.", last_text(&app)), "{command}");
            run(&mut app, &mut runtime, ".now");
            assert_message(&app, &reply);
        }
        run(&mut app, &mut runtime, ".now off");
        assert_message(&app, "now off.");
        assert_eq!(runtime.fixed_time(), None);
        let millis = |time: SystemTime| time.duration_since(UNIX_EPOCH).unwrap().as_millis();
        let before = millis(SystemTime::now());
        run(&mut app, &mut runtime, "Date.now()");
        let after = millis(SystemTime::now());
        let reading: u128 = last_text(&app).parse().unwrap();
        assert!((before..=after).contains(&reading), "{reading}");
        run(&mut app, &mut runtime, ".now off");
        assert_message(&app, "now off.");
    }
}

#[test]
fn now_reports_what_a_reading_returns_for_every_fixed_time() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for time in [
        UNIX_EPOCH.checked_sub(Duration::from_micros(500)),
        UNIX_EPOCH.checked_sub(Duration::from_micros(1_000_250)),
        UNIX_EPOCH.checked_add(Duration::from_micros(1_500)),
        UNIX_EPOCH.checked_add(Duration::from_micros(999)),
    ] {
        runtime.set_fixed_time(time);
        run(&mut app, &mut runtime, ".now");
        let reply = last_text(&app).to_owned();
        assert_message(&app, &reply);
        run(&mut app, &mut runtime, "Date.now()");
        assert_eq!(reply, format!("now {}.", last_text(&app)), "{time:?}");
    }
}

#[test]
fn now_completes_from_its_prefixes_and_is_in_the_help_once_after_steps() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for prefix in [".n", ".no"] {
        app.editor = editor::new(prefix);
        key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(app.editor.lines(), [".now"], "{prefix}");
    }
    let commands = Completion::find(&runtime, &editor::new("."), false).unwrap();
    let load = commands
        .candidates
        .iter()
        .position(|name| *name == ".load")
        .unwrap();
    let now = commands
        .candidates
        .iter()
        .position(|name| *name == ".now")
        .unwrap();
    assert!(load < now, "{:?}", commands.candidates);
    for prefix in [".", ".n", ".no"] {
        let commands = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(
            commands
                .candidates
                .iter()
                .filter(|name| *name == ".now")
                .count(),
            1,
            "{prefix}"
        );
    }
    run(&mut app, &mut runtime, ".help");
    let help: Vec<&str> = last_text(&app).lines().collect();
    let steps = help.iter().position(|line| *line == STEPS_HELP).unwrap();
    let now_help = help.iter().position(|line| *line == NOW_HELP).unwrap();
    assert!(steps < now_help, "{help:?}");
    assert_eq!(
        help.iter().filter(|line| line.starts_with(".now")).count(),
        1
    );
}

#[test]
fn now_is_no_step_and_clear_undo_and_redo_keep_the_time() {
    let inputs = [
        "x = 1",
        "x = 2",
        ".undo",
        ".redo",
        ".clear",
        ".undo",
        "y = x + 1",
        ".undo",
        ".redo",
        "x",
    ];
    let reference = timed_session(&inputs, Some(NOW_START), None);
    for (command, fixed) in [
        (".now 1796299200000", Some("1796299200000")),
        (".now off", None),
    ] {
        for at in 0..=inputs.len() {
            let toggled = [&inputs[..at], &[command][..], &inputs[at..]].concat();
            let mut app = App::new(false, false);
            let mut runtime = Runtime::new();
            runtime.set_fixed_time(Some(fixed_at(NOW_START)));
            for input in &toggled {
                run(&mut app, &mut runtime, input);
            }
            let mut entries: Vec<Shown> = app.entries.iter().map(shown).collect();
            let entry = entries.remove(at);
            assert_eq!(entry.source, command);
            assert!(
                entry
                    .views
                    .iter()
                    .all(|(text, error)| text.starts_with("now ") && !error),
                "{entry:?}"
            );
            assert_eq!(entries, reference, "{command} before input {at}");
            assert_eq!(
                runtime.fixed_time(),
                fixed.map(fixed_at),
                "{command} before input {at}"
            );
        }
    }

    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    runtime.set_fixed_time(Some(fixed_at(NOW_START)));
    run(&mut app, &mut runtime, "a = Date.now()");
    let read = last_text(&app).to_owned();
    for command in [".now 5000", ".undo", ".redo", "a"] {
        run(&mut app, &mut runtime, command);
    }
    assert_eq!(last_text(&app), read);
    run(&mut app, &mut runtime, "b = Date.now()");
    let later = last_text(&app).to_owned();
    assert_ne!(later, read);
    for command in [".clear", ".undo", "b"] {
        run(&mut app, &mut runtime, command);
    }
    assert_eq!(last_text(&app), later);
    assert_eq!(runtime.fixed_time(), Some(fixed_at("5000")));
}

#[test]
fn after_now_the_workspace_shows_what_a_fixed_time_from_the_start_shows() {
    let times = ["2026-12-03T12:00:00Z", "2026-12-05T00:00:00Z", "-1000"];
    for inputs in CLOCK_SESSIONS {
        assert_ne!(
            timed_session(inputs, Some(times[0]), None),
            timed_session(inputs, Some(times[1]), None),
            "{inputs:?} reads no clock"
        );
        for time in times {
            let command = format!(".now {time}");
            let uniform = timed_session(inputs, Some(time), None);
            let mut first = timed_session(
                &[&[command.as_str()][..], inputs].concat(),
                Some(NOW_START),
                None,
            );
            assert_eq!(first.remove(0).source, command);
            assert_eq!(first, uniform, "{command} first in {inputs:?}");
            for at in 0..=inputs.len() {
                let (before, after) = inputs.split_at(at);
                let mut typed = timed_session(
                    &[before, &[command.as_str()][..], after].concat(),
                    Some(NOW_START),
                    None,
                );
                typed.remove(at);
                let direct = timed_session(inputs, Some(NOW_START), Some((at, time)));
                assert_eq!(typed, direct, "{command} before input {at} of {inputs:?}");
            }
        }
    }
}

#[test]
fn the_specification_documents_the_workspace_help_line_of_now() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, ".help");
    let line = last_text(&app)
        .lines()
        .find(|line| line.starts_with(".now "))
        .unwrap();
    let specification = include_str!("../../nucleoid.spec.md").replace("\r\n", "\n");
    assert!(specification.contains(&format!("`{line}`")), "{line}");
}

const ERRORS_HELP: &str = ".errors [FORMAT] Set or show the error format, human or json";
const X_RECORD: &str = r#"{"column":1,"kind":"ReferenceError","line":1,"message":"x is not defined","source":"session"}"#;
const REPORTED: [&str; 20] = [
    ROOMS,
    "x",
    "1 +",
    "throw \"boom\"",
    "throw lab",
    "assert(1, 2)",
    "assert(1 == 2)",
    "n = 5",
    "if n > 1:\n    missing",
    "loop = {}",
    "loop.self = loop",
    "loop",
    "r = /(/",
    "[assert(3, 4), loop]",
    "\"ünïcødé ✓\" + undefinedName",
    "lab.temp = 35",
    ".steps 10",
    "repeat 1000: n = 1",
    ".steps off",
    "n",
];

fn record(text: &str) -> serde_json::Map<String, serde_json::Value> {
    assert!(!text.contains('\n'), "{text}");
    match serde_json::from_str(text).unwrap() {
        serde_json::Value::Object(record) => record,
        other => panic!("{other} is no record"),
    }
}

fn reported_session(inputs: &[&str], traced: bool, format: &str) -> Vec<Shown> {
    let command = format!(".errors {format}");
    let mut entries = shown_session(&[&[command.as_str()][..], inputs].concat(), traced);
    let reply = entries.remove(0);
    assert_eq!(reply.source, command);
    assert_eq!(reply.diagnostics, "");
    for (text, error) in reply.views {
        assert_eq!(text, format!("errors {format}."));
        assert!(!error);
    }
    entries
}

#[track_caller]
fn assert_same_report(shown: &str, text: &str, source: &str) {
    let record = record(shown);
    assert_eq!(record["source"], source, "{shown}");
    let message = record["message"].as_str().unwrap();
    assert!(text.contains(message), "{shown} {text:?}");
    match record["kind"].as_str().unwrap() {
        "Thrown" => assert!(text.starts_with(message), "{shown} {text:?}"),
        "RenderError" => assert!(text.ends_with(message), "{shown} {text:?}"),
        kind => assert!(text.starts_with(&format!("{kind}: ")), "{shown} {text:?}"),
    }
    match (record.get("line"), record.get("column")) {
        (Some(line), Some(column)) => assert!(
            text.contains(&format!("(line {line}, column {column})")),
            "{shown} {text:?}"
        ),
        (None, None) => assert!(!text.contains("(line "), "{shown} {text:?}"),
        _ => panic!("{shown} has half a position"),
    }
    let steps = record
        .get("trace")
        .map_or(0, |trace| trace.as_array().unwrap().len());
    assert_eq!(
        text.lines().count(),
        message.lines().count() + steps,
        "{shown} {text:?}"
    );
}

#[track_caller]
fn assert_same_diagnostics(shown: &str, text: &str, source: &str) {
    assert_eq!(shown.lines().count(), text.lines().count(), "{shown:?}");
    for (shown, text) in shown.lines().zip(text.lines()) {
        if let Some(comparison) = text.strip_prefix("assertion failed: ") {
            let record = record(shown);
            assert_eq!(record["kind"], "AssertionFailure", "{shown}");
            assert_eq!(record["message"], comparison, "{shown}");
            assert_eq!(record["source"], source, "{shown}");
            assert!(record.contains_key("expected"), "{shown}");
            assert!(record.contains_key("actual"), "{shown}");
        } else {
            assert_eq!(shown, text);
        }
    }
}

#[track_caller]
fn assert_reports_alike(reported: &[Shown], human: &[Shown], source: &str) -> usize {
    assert_eq!(reported.len(), human.len());
    let mut records = 0;
    for (shown, text) in reported.iter().zip(human) {
        assert_eq!(shown.source, text.source);
        for ((shown, shown_error), (text, text_error)) in shown.views.iter().zip(&text.views) {
            assert_eq!(shown_error, text_error, "{shown} {text:?}");
            if *text_error {
                assert_same_report(shown, text, source);
                records += 1;
            } else {
                assert_eq!(shown, text);
            }
        }
        assert_same_diagnostics(&shown.diagnostics, &text.diagnostics, source);
    }
    records
}

#[test]
fn errors_sets_and_shows_the_error_format_in_both_modes() {
    for mode in [Mode::Editor, Mode::Chat] {
        let mut app = App::new(true, true);
        app.set_mode(mode);
        let mut runtime = Runtime::new();
        for (command, reply) in [
            (".errors", "errors human."),
            (".errors json", "errors json."),
            (".errors", "errors json."),
            (".errors json", "errors json."),
            ("  .errors   human  ", "errors human."),
            (".errors human", "errors human."),
            (".errors", "errors human."),
        ] {
            run(&mut app, &mut runtime, command);
            assert_message(&app, reply);
            assert_eq!(app.entries.last().unwrap().source.trim(), command.trim());
        }
        assert_eq!(app.entries.len(), 7);
    }
}

#[test]
fn after_errors_json_every_error_of_an_input_shows_as_its_record() {
    for traced in [false, true] {
        let human = shown_session(&REPORTED, traced);
        let reported = reported_session(&REPORTED, traced, "json");
        assert_eq!(assert_reports_alike(&reported, &human, "session"), 36);
        assert_eq!(reported_session(&REPORTED, traced, "human"), human);
    }
}

#[test]
fn the_documented_records_show_in_every_view() {
    let inputs = ["x", "1 +", "assert(1, 2)", "item = {}", "item.self = item"];
    let reported = reported_session(&inputs, false, "json");
    let traced = reported_session(&["throw \"boom\"", "x"], true, "json");
    let shown: Vec<(&str, &Shown)> = vec![
        (X_RECORD, &reported[0]),
        (
            r#"{"column":4,"kind":"SyntaxError","line":1,"message":"Unexpected end of input","source":"session"}"#,
            &reported[1],
        ),
        (
            r#"{"kind":"RenderError","message":"Converting circular structure to JSON","source":"session"}"#,
            &reported[4],
        ),
        (
            r#"{"column":1,"kind":"Thrown","line":1,"message":"boom","source":"session","trace":[],"value":"boom"}"#,
            &traced[0],
        ),
        (
            r#"{"column":1,"kind":"ReferenceError","line":1,"message":"x is not defined","source":"session","trace":[]}"#,
            &traced[1],
        ),
    ];
    for (expected, entry) in shown {
        assert_eq!(entry.diagnostics, "");
        for (text, error) in &entry.views {
            assert_eq!(text, expected);
            assert!(error);
        }
    }
    assert_eq!(
        reported[2].views,
        vec![("null".to_owned(), false); View::ALL.len()]
    );
    assert_eq!(
        reported[2].diagnostics,
        r#"{"actual":1.0,"expected":2.0,"kind":"AssertionFailure","message":"expected 2, got 1","source":"session"}"#
    );
}

#[test]
fn records_show_control_characters_as_the_workspace_shows_them_everywhere() {
    let inputs = ["throw \"a\\tb\u{7f}c\u{85}d\""];
    let human = shown_session(&inputs, false);
    let reported = reported_session(&inputs, false, "json");
    assert_eq!(
        human[0].views[0].0,
        "a\\tb\\u{7f}c\\u{85}d (line 1, column 1)"
    );
    assert_eq!(
        reported[0].views[0].0,
        r#"{"column":1,"kind":"Thrown","line":1,"message":"a\tb\u{7f}c\u{85}d","source":"session","value":"a\tb\u{7f}c\u{85}d"}"#
    );
}

#[test]
fn a_value_too_deep_for_the_json_view_shows_a_render_record_there() {
    let inputs = ["x = []", "repeat 130: x = [x]", "x"];
    let human = shown_session(&inputs, false);
    let reported = reported_session(&inputs, false, "json");
    assert_eq!(reported[..2], human[..2]);
    let (shown, text) = (&reported[2], &human[2]);
    assert_eq!(shown.views[0], text.views[0]);
    assert!(!text.views[0].1);
    for ((shown, shown_error), (text, text_error)) in shown.views.iter().zip(&text.views).skip(1) {
        assert!(*shown_error && *text_error);
        assert_eq!(
            serde_json::Value::Object(record(shown)),
            serde_json::json!({"kind": "RenderError", "message": text, "source": "session"})
        );
    }
}

#[test]
fn loaded_files_report_records_under_their_path() {
    let files = LoadFiles::new("records");
    let bad = files.file("bad.nuc", b"y = 1\nmissing\n");
    let syntax = files.file("syntax.nuc", b"a = (\n");
    let failing = files.file("assert.nuc", b"assert(1, 2)\n\"done\"\n");
    let circular = files.file("circular.nuc", b"c = {}\nc.self = c\nc\n");
    let missing = files.root.join("missing.nuc").display().to_string();
    for traced in [false, true] {
        for (path, records) in [(&bad, 3), (&syntax, 3), (&failing, 0), (&circular, 3)] {
            let inputs = [format!(".load {path}")];
            let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
            let human = shown_session(&inputs, traced);
            let reported = reported_session(&inputs, traced, "json");
            assert_eq!(assert_reports_alike(&reported, &human, path), records);
        }
    }
    let inputs = [format!(".load {missing}")];
    let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
    let human = shown_session(&inputs, false);
    let reported = reported_session(&inputs, false, "json");
    for ((shown, shown_error), (text, text_error)) in reported[0].views.iter().zip(&human[0].views)
    {
        assert!(*shown_error && *text_error);
        let record = record(shown);
        assert_eq!(record.len(), 3, "{shown}");
        assert_eq!(record["kind"], "ReadError");
        assert_eq!(record["source"], missing.as_str());
        let reason = record["message"].as_str().unwrap();
        assert_eq!(*text, format!("nucleoid: cannot read {missing}: {reason}"));
    }
}

#[test]
fn render_records_show_the_control_characters_of_a_path_as_chat_shows_them() {
    let files = LoadFiles::new("render-records");
    let path = files.file("d\u{7f}e\u{85}.nuc", b"x = []\nrepeat 130: x = [x]\nx\n");
    let load = format!(".load {path}");
    let human = shown_session(&[load.as_str()], false);
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, ".errors json");
    run(&mut app, &mut runtime, &load);
    let message = &human[0].views[1].0;
    let record = serde_json::json!({"kind": "RenderError", "message": message, "source": path});
    let shown = output::visible(&record.to_string(), false);
    assert!(shown.contains("d\\u{7f}e\\u{85}.nuc"), "{shown}");
    for view in [View::Json, View::Table] {
        assert_eq!(app.entries.last().unwrap().output.text(view), shown);
        for (mode, label) in [(Mode::Editor, "editor"), (Mode::Chat, "chat")] {
            app.set_mode(mode);
            app.set_view(view);
            let mut terminal = Terminal::new(TestBackend::new(400, 40)).unwrap();
            terminal.draw(|frame| app.draw(frame)).unwrap();
            assert!(
                (0..40).any(|row| screen_line(&terminal, row).contains(&shown)),
                "{label} {}",
                view.label()
            );
        }
    }
}

#[test]
fn errors_is_no_step_and_clear_undo_and_redo_keep_the_format() {
    let inputs = [
        "x = 1",
        "y = missing",
        "x = 2",
        ".undo",
        ".redo",
        ".clear",
        ".undo",
        "z = x +",
        "assert(x, 3)",
        ".undo",
        ".redo",
        "x",
        "w",
    ];
    let human = shown_session(&inputs, false);
    let reported = reported_session(&inputs, false, "json");
    assert_ne!(reported, human);
    for at in 0..=inputs.len() {
        let (before, after) = inputs.split_at(at);
        let mut entries = shown_session(&[before, &[".errors json"][..], after].concat(), false);
        let reply = entries.remove(at);
        assert_eq!(reply.source, ".errors json");
        assert_eq!(entries[..at], human[..at], "before input {at}");
        assert_eq!(entries[at..], reported[at..], "after input {at}");
        let mut entries = shown_session(
            &[&[".errors json"][..], before, &[".errors human"][..], after].concat(),
            false,
        );
        entries.remove(at + 1);
        entries.remove(0);
        assert_eq!(entries[..at], reported[..at], "json before input {at}");
        assert_eq!(entries[at..], human[at..], "human after input {at}");
    }
}

#[test]
fn chat_and_editor_show_the_record_of_an_error_in_its_block() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, ".errors json");
    run(&mut app, &mut runtime, "x");
    assert_eq!(last_text(&app), X_RECORD);
    for mode in [Mode::Editor, Mode::Chat] {
        app.set_mode(mode);
        for view in View::ALL {
            app.set_view(view);
            let mut terminal = Terminal::new(TestBackend::new(200, 40)).unwrap();
            terminal.draw(|frame| app.draw(frame)).unwrap();
            assert!(
                (0..40).any(|row| screen_line(&terminal, row).contains(X_RECORD)),
                "{}",
                view.label()
            );
        }
    }
}

#[test]
fn errors_completes_from_its_prefixes_and_is_in_the_help_once_after_now() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    for prefix in [".er", ".err", ".erro", ".error"] {
        app.editor = editor::new(prefix);
        key(&mut app, &mut runtime, KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(app.editor.lines(), [".errors"], "{prefix}");
    }
    for prefix in [".", ".e"] {
        let commands = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(
            commands
                .candidates
                .iter()
                .filter(|name| *name == ".errors")
                .count(),
            1,
            "{prefix}"
        );
    }
    run(&mut app, &mut runtime, ".help");
    let help: Vec<&str> = last_text(&app).lines().collect();
    let now = help.iter().position(|line| *line == NOW_HELP).unwrap();
    let errors = help.iter().position(|line| *line == ERRORS_HELP).unwrap();
    let state = help
        .iter()
        .position(|line| line.starts_with(".state "))
        .unwrap();
    assert!(now < errors && errors < state, "{help:?}");
    assert_eq!(
        help.iter()
            .filter(|line| line.starts_with(".errors"))
            .count(),
        1
    );
}

#[test]
fn the_specification_documents_the_workspace_help_line_of_errors() {
    let mut app = App::new(false, false);
    let mut runtime = Runtime::new();
    run(&mut app, &mut runtime, ".help");
    let line = last_text(&app)
        .lines()
        .find(|line| line.starts_with(".errors "))
        .unwrap();
    let specification = include_str!("../../nucleoid.spec.md").replace("\r\n", "\n");
    assert!(specification.contains(&format!("`{line}`")), "{line}");
}

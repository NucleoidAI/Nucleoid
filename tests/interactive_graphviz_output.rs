use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

use nucleoid::Runtime;
use nucleoid::graph::{Graph, NodeKey, ShapeKey};
use nucleoid::transaction::Transaction;

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const DOT_HELP: &str = ".dot             Print the logic graph as a Graphviz DOT digraph";
const HEADER: &str = "digraph \"logic graph\" {\n";
const EMPTY: &str = "digraph \"logic graph\" {\n}\n";
const ONE: &str = "digraph \"logic graph\" {\n  n0 [label=\"a [variable]\"]\n}\n";
const CHAIN: &str = "digraph \"logic graph\" {\n  n0 [label=\"a [variable]\"]\n  n1 [label=\"b [variable]\"]\n  n0 -> n1\n}\n";
const AB: &str = "a = 1\nb = a + 1\n";
const PROGRAMS: [&str; 7] = [
    "a = 1\nb = a + 1\nc = b * 2\nc\n",
    "class Room
$Room.area = $Room.width * $Room.depth
r = Room(width=2, depth=3)
Room(width=1, depth=1)
if r.area > 1:
    big = true

r.area
",
    "lab = {temp: 22}\nview = {**lab, unit: \"C\"}\nview\n",
    "a = 1\nb = a + 2\nc = b * 2\nx = why c |> intersect(model)\nmodel = 7\n1\n",
    "s = \"q\"
if s == \"a&amp;b\\\\c\\\"d\\ne\\tf\\rg&&h&#13;\\0i\":
  t = 1
{
  u = \"\u{e9}\u{2192}\u{1f33f}\" + s
}
s
",
    "s = \"x\"\nif s == \"a\tb\u{1b}c\u{7f}d\u{85}e\":\n    t = 1\n\ns\n",
    "a = 1\nassert(a, 2)\nb = a + 1\nb\n",
];

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-interactive-graphviz-output-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn file(&self, name: &str, contents: &str) {
        std::fs::write(self.root.join(name), contents).unwrap();
    }

    fn bytes(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.root.join(name)).unwrap()
    }

    fn run(&self, arguments: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .current_dir(&self.root)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = input.as_bytes().to_vec();
        let writer = thread::spawn(move || {
            if let Err(error) = stdin.write_all(&input) {
                assert_eq!(error.kind(), ErrorKind::BrokenPipe, "{error}");
            }
        });
        let output = child.wait_with_output().unwrap();
        writer.join().unwrap();
        output
    }

    #[track_caller]
    fn session(&self, arguments: &[&str], input: &str) -> String {
        let output = self.run(arguments, input);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(text(&output.stderr), "", "{input}");
        text(&output.stdout).replacen(BANNER, "", 1)
    }

    #[track_caller]
    fn twins(&self, sources: &[&str], label: &str) {
        let ran = self.run(sources, "");
        let drawn = self.run(&[&["--dot"], sources].concat(), "");
        let session = self.run(&[&["-i"], sources].concat(), ".dot\n");
        assert!(text(&drawn.stdout).starts_with(HEADER), "{label}");
        assert_eq!(drawn.status.code(), ran.status.code(), "{label}");
        assert_eq!(session.status.code(), ran.status.code(), "{label}");
        assert_eq!(text(&session.stderr), text(&ran.stderr), "{label}");
        assert_eq!(
            text(&session.stdout),
            format!("{}{BANNER}{}", text(&ran.stdout), text(&drawn.stdout)),
            "{label}"
        );
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

fn without_digraphs(stdout: &str) -> (String, usize) {
    let mut kept = Vec::new();
    let mut digraphs = 0;
    let mut inside = false;
    for line in stdout.lines() {
        if inside {
            inside = line != "}";
        } else if format!("{line}\n") == HEADER {
            inside = true;
            digraphs += 1;
        } else {
            kept.push(line);
        }
    }
    (kept.join("\n"), digraphs)
}

struct Outcome {
    status: Option<i32>,
    kept: String,
    stderr: String,
    saved: Vec<u8>,
    resaved: Vec<u8>,
    digraphs: usize,
}

#[derive(Debug, PartialEq)]
struct Drawing {
    nodes: Vec<Shape>,
    edges: Vec<Line>,
}

#[derive(Debug, PartialEq)]
struct Shape {
    label: String,
    extra: bool,
}

#[derive(Debug, PartialEq)]
struct Line {
    from: String,
    to: String,
    observes: bool,
}

fn read(digraph: &str) -> Drawing {
    let body = digraph
        .strip_prefix(HEADER)
        .and_then(|rest| rest.strip_suffix("}\n"))
        .unwrap_or_else(|| panic!("not a framed digraph: {digraph:?}"));
    let mut ids: Vec<String> = Vec::new();
    let mut drawing = Drawing {
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    let label = |ids: &[String], drawing: &Drawing, id: &str| {
        let index = ids.iter().position(|known| known == id);
        let index = index.unwrap_or_else(|| panic!("undeclared {id}"));
        drawing.nodes[index].label.clone()
    };
    for line in body.lines() {
        let statement = line
            .strip_prefix("  ")
            .unwrap_or_else(|| panic!("not indented by two spaces: {line:?}"));
        let (id, rest) = statement
            .split_once(' ')
            .unwrap_or_else(|| panic!("no statement: {line:?}"));
        if let Some(target) = rest.strip_prefix("-> ") {
            let (target, observes) = match target.strip_suffix(" [style=dashed]") {
                Some(target) => (target, true),
                None => (target, false),
            };
            let from = label(&ids, &drawing, id);
            let to = label(&ids, &drawing, target);
            drawing.edges.push(Line { from, to, observes });
            continue;
        }
        assert!(drawing.edges.is_empty(), "node after an edge: {line:?}");
        let rest = rest
            .strip_prefix("[label=\"")
            .unwrap_or_else(|| panic!("no label: {line:?}"));
        let (text, extra) = match rest.strip_suffix("\", style=dashed]") {
            Some(text) => (text, true),
            None => (rest.strip_suffix("\"]").unwrap(), false),
        };
        assert!(
            !text.contains(['"', '\\', '&']),
            "outside the subset: {line:?}"
        );
        let extras = drawing.nodes.iter().filter(|node| node.extra).count();
        let expected = if extra {
            format!("x{extras}")
        } else {
            assert_eq!(extras, 0, "node after an extra node: {line:?}");
            format!("n{}", drawing.nodes.len())
        };
        assert_eq!(id, expected, "{line:?}");
        ids.push(id.to_owned());
        drawing.nodes.push(Shape {
            label: text.to_owned(),
            extra,
        });
    }
    drawing
}

fn library(graph: &Graph) -> Drawing {
    let label = |key: &NodeKey| {
        graph
            .retrieve(key)
            .map(|node| format!("{} [{}]", node.key, node.kind))
    };
    let mut nodes: Vec<Shape> = graph
        .nodes()
        .map(|node| Shape {
            label: format!("{} [{}]", node.key, node.kind),
            extra: false,
        })
        .collect();
    let mut extras: Vec<String> = Vec::new();
    let mut edges = Vec::new();
    for node in graph.nodes() {
        let observer = format!("{} [{}]", node.key, node.kind);
        for shape in graph.shape_dependencies(&node.key) {
            let observed = match shape {
                ShapeKey::Node(key) => label(key),
                ShapeKey::Model | ShapeKey::Entries(_) => None,
            };
            let observed = observed.unwrap_or_else(|| extra(&mut extras, shape.to_string()));
            edges.push(Line {
                from: observed,
                to: observer.clone(),
                observes: true,
            });
        }
        for dependent in &node.dependents {
            let target =
                label(dependent).unwrap_or_else(|| extra(&mut extras, dependent.to_string()));
            edges.push(Line {
                from: observer.clone(),
                to: target,
                observes: false,
            });
        }
    }
    nodes.extend(extras.into_iter().map(|text| Shape {
        label: text,
        extra: true,
    }));
    Drawing { nodes, edges }
}

fn extra(extras: &mut Vec<String>, text: String) -> String {
    if !extras.contains(&text) {
        extras.push(text.clone());
    }
    text
}

#[test]
fn dot_prints_the_session_graph_as_the_digraph_of_the_option() {
    let workspace = Workspace::new("chain");
    workspace.file("ab.nuc", AB);
    assert_eq!(text(&workspace.run(&["--dot", "ab.nuc"], "").stdout), CHAIN);
    assert_eq!(
        workspace.session(&[], "a = 1\nb = a + 1\n.dot\n"),
        format!("1\n2\n{CHAIN}")
    );
    assert_eq!(
        workspace.session(&["--plain"], ".load ab.nuc\n.dot\n"),
        format!("2\n{CHAIN}")
    );
}

#[test]
fn dot_after_a_run_prints_what_the_option_prints() {
    let workspace = Workspace::new("runs");
    workspace.file("first.nuc", "total = 10\ntotal\n");
    workspace.file("second.nuc", "share = total / 2\nshare\n");
    for program in PROGRAMS {
        workspace.file("program.nuc", program);
        workspace.twins(&["program.nuc"], program);
    }
    workspace.twins(&["first.nuc", "second.nuc"], "two files");
    workspace.twins(&["-e", "a = 1", "-e", "b = a + 1"], "two texts");
    workspace.twins(
        &["first.nuc", "-e", "half = total / 2"],
        "a file and a text",
    );
}

#[test]
fn dot_after_a_failed_run_draws_what_the_session_keeps() {
    let workspace = Workspace::new("failed");
    workspace.file("ab.nuc", AB);
    workspace.file("fails.nuc", "c = 3\nmissing\n");
    for sources in [&["fails.nuc"][..], &["ab.nuc", "fails.nuc"]] {
        let drawn = workspace.run(&[&["--dot"], sources].concat(), "");
        assert_eq!(drawn.status.code(), Some(1), "{sources:?}");
        assert_eq!(text(&drawn.stdout), "", "{sources:?}");
    }
    let alone = workspace.run(&["-i", "fails.nuc"], ".dot\n");
    assert_eq!(alone.status.code(), Some(1));
    assert_eq!(text(&alone.stdout), format!("{BANNER}{EMPTY}"));
    let kept = workspace.run(&["-i", "ab.nuc", "fails.nuc"], ".dot\n");
    assert_eq!(kept.status.code(), Some(1));
    assert_eq!(text(&kept.stdout), format!("{BANNER}{CHAIN}"));
}

#[test]
fn dot_draws_the_graph_that_the_library_holds_after_the_same_inputs() {
    let inputs = [
        "a = 1",
        "b = a + 1",
        "c = a + 2",
        "b = 5; missing",
        "d = 4",
        "x = why c |> intersect(model)",
        "e = d + c",
        ".undo",
        "class Room",
        "$Room.area = $Room.width * $Room.depth",
        "r = Room(width=2, depth=3)",
    ];
    let workspace = Workspace::new("library");
    let output = workspace.run(&[], &format!("{}\n.dot\n", inputs.join("\n")));
    assert!(output.status.success(), "{output:?}");
    let (_, digraph) = text(&output.stdout).rsplit_once(HEADER).unwrap();
    let mut runtime = Runtime::new();
    let mut steps: Vec<Transaction> = Vec::new();
    for input in inputs {
        if input == ".undo" {
            let mut step = steps.pop().unwrap();
            step.rollback(&mut runtime.state, &mut runtime.graph);
        } else if let Ok((_, step)) = runtime.run_undoable(input) {
            if !step.is_empty() {
                steps.push(step);
            }
        }
    }
    let drawn = read(&format!("{HEADER}{digraph}"));
    assert_eq!(drawn, library(&runtime.graph));
    assert!(drawn.nodes.iter().any(|node| node.extra), "{drawn:?}");
    let a_updates_c = Line {
        from: "a [variable]".to_owned(),
        to: "c [variable]".to_owned(),
        observes: false,
    };
    assert!(drawn.edges.contains(&a_updates_c), "{drawn:?}");
}

#[test]
fn dot_changes_nothing_that_a_session_prints_or_saves() {
    let inputs = [
        ".json on",
        "class Room",
        "$Room.area = $Room.width * $Room.depth",
        "r = Room(width=2, depth=3)",
        "x = missing",
        "r.area",
        "r.width = 5",
        ".undo",
        ".graph on",
        "s = Room(width=1, depth=1)",
        ".graph off",
        "assert(s.area, 2)",
        ".clear",
        ".undo",
        ".load extra.nuc",
        ".state",
        ".save saved.nuc",
        ".undo",
        "[r.area, s.area, Room.length]",
        ".save resaved.nuc",
    ];
    let [undrawn, drawn] = [false, true].map(|dotted| {
        let workspace = Workspace::new(if dotted { "drawn" } else { "undrawn" });
        workspace.file("extra.nuc", "t = Room(width=3, depth=3)\nt.area\n");
        let mut input = String::new();
        for line in inputs {
            input.push_str(line);
            input.push('\n');
            if dotted {
                input.push_str(".dot\n");
            }
        }
        let output = workspace.run(&[], &input);
        let (kept, digraphs) = without_digraphs(text(&output.stdout));
        Outcome {
            status: output.status.code(),
            kept,
            stderr: text(&output.stderr).to_owned(),
            saved: workspace.bytes("saved.nuc"),
            resaved: workspace.bytes("resaved.nuc"),
            digraphs,
        }
    });
    assert_eq!(undrawn.digraphs, 0);
    assert_eq!(drawn.digraphs, inputs.len());
    assert_eq!(drawn.status, undrawn.status);
    assert_eq!(drawn.kept, undrawn.kept);
    assert_eq!(drawn.stderr, undrawn.stderr);
    assert_eq!(drawn.saved, undrawn.saved);
    assert_eq!(drawn.resaved, undrawn.resaved);
    assert!(
        drawn.kept.contains("Undid 'r.width = 5'."),
        "{}",
        drawn.kept
    );
}

#[test]
fn dot_prints_the_same_digraph_whatever_the_settings() {
    let workspace = Workspace::new("settings");
    assert_eq!(
        workspace.session(
            &[],
            "a = 1\nb = a + 1\n.json on\n.dot\n.graph on\n.dot\n.json off\n.dot\n"
        ),
        format!("1\n2\njson on.\n{CHAIN}graph on.\n{CHAIN}json off.\n{CHAIN}")
    );
    let ran = workspace.session(&["--json", "--graph"], AB);
    assert_eq!(
        workspace.session(&["--json", "--graph"], &format!("{AB}.dot\n")),
        format!("{ran}{CHAIN}")
    );
}

#[test]
fn dot_draws_an_empty_session_and_follows_clear_undo_and_load() {
    let workspace = Workspace::new("steps");
    workspace.file("ab.nuc", AB);
    workspace.file("empty.nuc", "");
    assert_eq!(
        text(&workspace.run(&["--dot", "empty.nuc"], "").stdout),
        EMPTY
    );
    assert_eq!(
        text(&workspace.run(&["--dot", "-e", "a = 1"], "").stdout),
        ONE
    );
    assert_eq!(
        workspace.session(
            &[],
            ".dot\na = 1\nb = a + 1\n.dot\n.undo\n.dot\n.clear\n.dot\n.undo\n.dot\n.load ab.nuc\n.dot\n.undo\n.dot\n"
        ),
        format!(
            "{EMPTY}1\n2\n{CHAIN}Undid 'b = a + 1'.\n{ONE}State cleared.\n{EMPTY}Undid '.clear'.\n{ONE}2\n{CHAIN}Undid '.load ab.nuc'.\n{ONE}"
        )
    );
}

#[test]
fn dot_is_a_whole_command_line_around_which_whitespace_is_ignored() {
    let workspace = Workspace::new("whitespace");
    assert_eq!(
        workspace.session(&[], "a = 1\nb = a + 1\n  .dot  \n\t.dot\t\n.dot\r\n"),
        format!("1\n2\n{CHAIN}{CHAIN}{CHAIN}")
    );
    for line in [".dot x", ".dotx", ".Dot", ".dot on"] {
        let output = workspace.run(&[], &format!("{AB}{line}\n"));
        assert!(!text(&output.stdout).contains("digraph"), "{line}");
    }
}

#[test]
fn a_dot_line_inside_a_pending_block_is_block_source() {
    let workspace = Workspace::new("pending");
    let dot = workspace.run(&[], "if true:\n    a = 1\n.dot\n\n.dot\n");
    let undo = workspace.run(&[], "if true:\n    a = 1\n.undo\n\n.dot\n");
    assert_eq!(dot.status.code(), undo.status.code());
    assert_eq!(text(&dot.stdout), text(&undo.stdout));
    assert_eq!(text(&dot.stderr), text(&undo.stderr));
    assert_eq!(text(&dot.stdout).replacen(BANNER, "", 1), EMPTY);
}

#[test]
fn help_lists_dot_once_after_the_state_line() {
    let workspace = Workspace::new("help");
    let stdout = workspace.session(&[], ".help\n");
    let help: Vec<&str> = stdout.lines().collect();
    let dot = help.iter().position(|line| *line == DOT_HELP).unwrap();
    let state = help
        .iter()
        .position(|line| line.starts_with(".state "))
        .unwrap();
    assert!(state < dot, "{stdout}");
    assert_eq!(
        help.iter().filter(|line| line.starts_with(".dot")).count(),
        1
    );
}

#[test]
fn the_reference_and_the_specification_document_the_command() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let spec = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    for (document, link, contract) in [
        (
            &reference,
            "[NUC 248](nuc-0248.md)",
            "(../nucleoid.spec.md#interactive-graphviz-output)",
        ),
        (
            &spec,
            "[NUC 248](docs/nuc-0248.md)",
            "(#graphviz-logic-graph-output)",
        ),
    ] {
        let (_, section) = document
            .split_once("\n## Interactive Graphviz output\n")
            .expect("the document has a section on the dot command");
        let section = section.split("\n## ").next().unwrap_or_default();
        assert!(section.contains(link), "{link}");
        assert!(section.contains(contract), "{link}");
        assert!(section.contains("`\\t`"), "{link}");
    }
    assert!(spec.contains(&format!("`{DOT_HELP}`")));
    assert!(reference.contains("[Interactive Graphviz output](#interactive-graphviz-output)"));
    let (_, option) = spec
        .split_once("\n## Graphviz logic graph output\n")
        .unwrap();
    let option = option.split("\n## ").next().unwrap_or_default();
    assert!(option.contains("(#interactive-graphviz-output)"));
}

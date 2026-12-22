use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;

use nucleoid::Runtime;
use nucleoid::graph::{Graph, NodeKey, ShapeKey};

const HELP: &str = "Print the logic graph as a Graphviz DOT digraph instead of the result";
const HEADER: &str = "digraph \"logic graph\" {\n";
const KEYWORDS: [&str; 6] = ["node", "edge", "graph", "digraph", "subgraph", "strict"];

const OK: &str = "a = 1\nb = a + 1\nb";
const PEOPLE: &str = "class Person
Person.adult = Person.age >= 18
p = Person(name=\"Bo\", age=20)
q = Person(name=\"Al\", age=12)
total = p.age + q.age
names = Person.map(x => x.name)
def twice(n) => n * 2
t = twice(total)
o = {\"a b\": 1, \"c\\\"d\": 2}
s = \"q\\\\z\"";
const STANDING: &str = "a = 1
{
  if a > 0:
    b = \"x\\\"y\\\\z\"
  c = a + 1
}
s = \"q\"
if s == \"q\\\\\":
    d = 1
model = 3
1";
const MODEL: &str = "a = 1
b = a + 2
c = b * 2
d = 4
x = why c |> intersect(model)
model = 7
1";
const SPREAD: &str = "lab = {temp: 22}\nview = {**lab, unit: \"C\"}\nview";
const WORDS: &str = "node = 1\nGraph = node + 1\nedge = Graph\nstrict = edge\ndigraph = strict";
const ESCAPES: &str = "s = \"q\"
if s == \"a&amp;b\\\\c\\\"d\\ne\\tf\\rg&&h&#13;\\0i\":
  t = 1
{
  u = \"\u{e9}\u{2192}\u{1f33f}\" + s
}
s";
const DELETED: &str = "a = 1\nb = a + 1\ndelete a\nb";
const ASSERTS: &str = "a = 1\nassert(a, 2)\nb = a + 1\nb";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-graphviz-output-{label}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("folder.nuc")).unwrap();
        let workspace = Self { root };
        workspace
            .file("ok.nuc", OK)
            .file("people.nuc", PEOPLE)
            .file("standing.nuc", STANDING)
            .file("model.nuc", MODEL)
            .file("spread.nuc", SPREAD)
            .file("words.nuc", WORDS)
            .file("escapes.nuc", ESCAPES)
            .file("deleted.nuc", DELETED)
            .file("assert.nuc", ASSERTS)
            .file("fails.nuc", "c = 3\nmissing")
            .file("syntax.nuc", "y = 1\nx = [1,, 2]")
            .file("throws.nuc", "z = 1\nthrow \"stop\"")
            .file("steps.nuc", "a = 1\nb = 2\nc = 3\nd = 4")
            .file("empty.nuc", "")
            .file("first.nuc", "total = 10\ntotal")
            .file("second.nuc", "share = total / 2\nshare");
        workspace
    }

    fn file(&self, name: impl AsRef<Path>, source: &str) -> &Self {
        std::fs::write(self.root.join(name), source).unwrap();
        self
    }

    fn run<S: AsRef<OsStr>>(&self, arguments: &[S], input: &str) -> Output {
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
}

impl Drop for Workspace {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[derive(Debug)]
struct Drawing {
    nodes: Vec<Shape>,
    edges: Vec<Line>,
}

#[derive(Debug)]
struct Shape {
    label: String,
    extra: bool,
}

#[derive(Debug)]
struct Line {
    from: usize,
    to: usize,
    observes: bool,
}

fn read(output: &[u8]) -> Result<Drawing, String> {
    let digraph = std::str::from_utf8(output).map_err(|error| error.to_string())?;
    let body = digraph
        .strip_prefix(HEADER)
        .and_then(|rest| rest.strip_suffix("}\n"))
        .ok_or_else(|| format!("not a framed digraph: {digraph:?}"))?;
    let mut ids: HashMap<&str, usize> = HashMap::new();
    let mut drawing = Drawing {
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    for line in body.split_terminator('\n') {
        let statement = line
            .strip_prefix("  ")
            .filter(|statement| !statement.starts_with(' '))
            .ok_or_else(|| format!("not indented by two spaces: {line:?}"))?;
        let (id, rest) = identifier(statement)?;
        if let Some(rest) = rest.strip_prefix(" -> ") {
            let (target, rest) = identifier(rest)?;
            let observes = match rest {
                "" => false,
                " [style=dashed]" => true,
                _ => return Err(format!("edge attributes outside the subset: {line:?}")),
            };
            let from = *ids.get(id).ok_or_else(|| format!("undeclared {id}"))?;
            let to = *ids
                .get(target)
                .ok_or_else(|| format!("undeclared {target}"))?;
            drawing.edges.push(Line { from, to, observes });
            continue;
        }
        if !drawing.edges.is_empty() {
            return Err(format!("node statement after an edge: {line:?}"));
        }
        if KEYWORDS.iter().any(|word| word.eq_ignore_ascii_case(id)) {
            return Err(format!("keyword ID: {line:?}"));
        }
        let rest = rest
            .strip_prefix(" [label=\"")
            .ok_or_else(|| format!("no label: {line:?}"))?;
        let (label, rest) = quoted(rest)?;
        let extra = match rest {
            "]" => false,
            ", style=dashed]" => true,
            _ => return Err(format!("node attributes outside the subset: {line:?}")),
        };
        if ids.insert(id, drawing.nodes.len()).is_some() {
            return Err(format!("repeated ID: {line:?}"));
        }
        drawing.nodes.push(Shape { label, extra });
    }
    Ok(drawing)
}

fn identifier(statement: &str) -> Result<(&str, &str), String> {
    let end = statement
        .find(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .unwrap_or(statement.len());
    let (id, rest) = statement.split_at(end);
    match id.chars().next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => Ok((id, rest)),
        _ => Err(format!("no ID at {statement:?}")),
    }
}

fn quoted(mut rest: &str) -> Result<(String, &str), String> {
    let mut label = String::new();
    loop {
        let position = rest
            .find(['"', '\\', '&', '\r'])
            .ok_or_else(|| format!("unterminated string at {rest:?}"))?;
        label.push_str(&rest[..position]);
        let special = &rest[position..];
        if let Some(after) = special.strip_prefix('"') {
            return Ok((label, after));
        }
        let (decoded, after) = [
            ("\\\"", '"'),
            ("\\\\", '\\'),
            ("\\n", '\n'),
            ("&amp;", '&'),
            ("&#13;", '\r'),
        ]
        .into_iter()
        .find_map(|(escape, character)| {
            special.strip_prefix(escape).map(|after| (character, after))
        })
        .or_else(|| {
            special
                .strip_prefix('&')
                .filter(|after| !begins_reference(after))
                .map(|after| ('&', after))
        })
        .ok_or_else(|| format!("outside the printed subset at {special:?}"))?;
        label.push(decoded);
        rest = after;
    }
}

fn begins_reference(after: &str) -> bool {
    let name: usize = after
        .bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'#')
        .count();
    name > 0 && after.as_bytes().get(name) == Some(&b';')
}

fn drawn(output: &Output) -> Vec<String> {
    let drawing = read(&output.stdout).unwrap_or_else(|error| panic!("{error}\n{output:?}"));
    let name = |shape: &Shape| {
        let role = if shape.extra { "extra" } else { "node" };
        format!("{role} {}", shape.label)
    };
    let mut facts: Vec<String> = drawing.nodes.iter().map(name).collect();
    for line in &drawing.edges {
        let relation = if line.observes { "observes" } else { "updates" };
        let from = name(&drawing.nodes[line.from]);
        let to = name(&drawing.nodes[line.to]);
        facts.push(format!("{relation} {from} -> {to}"));
    }
    canonical(&facts)
}

fn library(sources: &[&str]) -> Vec<String> {
    let mut runtime = Runtime::new();
    for source in sources {
        runtime.run(source).unwrap();
    }
    graph_facts(&runtime.graph)
}

fn graph_facts(graph: &Graph) -> Vec<String> {
    let node = |key: &NodeKey| {
        graph.retrieve(key).map_or_else(
            || format!("extra {key}"),
            |found| format!("node {} [{}]", found.key, found.kind),
        )
    };
    let mut nodes: Vec<String> = graph.keys().map(node).collect();
    let mut extras: Vec<String> = Vec::new();
    let mut relations = Vec::new();
    for key in graph.keys() {
        let observer = node(key);
        for shape in graph.shape_dependencies(key) {
            let observed = match shape {
                ShapeKey::Node(observed) => node(observed),
                ShapeKey::Model | ShapeKey::Entries(_) => format!("extra {shape}"),
            };
            if observed.starts_with("extra ") && !extras.contains(&observed) {
                extras.push(observed.clone());
            }
            relations.push(format!("observes {observed} -> {observer}"));
        }
        for dependent in graph
            .retrieve(key)
            .into_iter()
            .flat_map(|found| &found.dependents)
        {
            let target = node(dependent);
            if target.starts_with("extra ") && !extras.contains(&target) {
                extras.push(target.clone());
            }
            relations.push(format!("updates {observer} -> {target}"));
        }
    }
    nodes.extend(extras);
    nodes.extend(relations);
    canonical(&nodes)
}

fn canonical(facts: &[String]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut renamed = Vec::with_capacity(facts.len());
    for fact in facts {
        let mut out = String::new();
        let mut rest = fact.as_str();
        while let Some(position) = rest.find("obj:") {
            out.push_str(&rest[..position + 4]);
            rest = &rest[position + 4..];
            let digits = rest
                .find(|character: char| !character.is_ascii_digit())
                .unwrap_or(rest.len());
            if digits == 0 {
                continue;
            }
            let id = &rest[..digits];
            let index = seen
                .iter()
                .position(|known| known == id)
                .unwrap_or_else(|| {
                    seen.push(id.to_owned());
                    seen.len() - 1
                });
            out.push_str(&format!("#{index}"));
            rest = &rest[digits..];
        }
        out.push_str(rest);
        renamed.push(out);
    }
    renamed
}

#[test]
fn the_reader_accepts_only_the_printed_subset() {
    let framed = |statements: &str| format!("{HEADER}{statements}}}\n");
    let accepted = read(
        framed("  n0 [label=\"a\\\"b\\\\c\\nd&amp;e&#13;f&&g&h [if]\"]\n  x0 [label=\"model\", style=dashed]\n  x0 -> n0 [style=dashed]\n  n0 -> x0\n")
            .as_bytes(),
    )
    .unwrap();
    assert_eq!(accepted.nodes[0].label, "a\"b\\c\nd&e\rf&&g&h [if]");
    assert!(accepted.nodes[1].extra);
    assert_eq!(accepted.edges.len(), 2);
    for statements in [
        "  n0 [label=\"a\\tb\"]\n",
        "  n0 [label=\"a\\\\\\lb\"]\n",
        "  n0 [label=\"a&#10;b\"]\n",
        "  n0 [label=\"a&lt;b\"]\n",
        "  n0 [label=\"a\rb\"]\n",
        "  n0 [label=\"a\n",
        "  n0 [label=\"a\"];\n",
        "  n0 [label=\"a\", shape=box]\n",
        "  node [label=\"a\"]\n",
        "  n0 [label=\"a\"]\n  n0 [label=\"b\"]\n",
        "  n0 [label=\"a\"]\n  n0 -> n1\n",
        "  n0 [label=\"a\"]\n  n0 -> n0\n  n1 [label=\"b\"]\n",
        "  n0 [label=\"a\"]\n  n0 -> n0 [color=red]\n",
        "   n0 [label=\"a\"]\n",
    ] {
        assert!(
            read(framed(statements).as_bytes()).is_err(),
            "{statements:?}"
        );
    }
    for digraph in [
        "digraph {\n}\n",
        "digraph \"logic graph\" {\n}",
        "digraph \"logic graph\" {\n}\n\n",
    ] {
        assert!(read(digraph.as_bytes()).is_err(), "{digraph:?}");
    }
}

fn listed(output: &Output) -> bool {
    text(&output.stdout).contains("\nlogic graph (")
}

#[test]
fn the_digraph_alone_replaces_the_result() {
    let workspace = Workspace::new("alone");
    let output = workspace.run(&["--dot", "ok.nuc"], "");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    assert_eq!(
        text(&output.stdout),
        "digraph \"logic graph\" {\n  n0 [label=\"a [variable]\"]\n  n1 [label=\"b [variable]\"]\n  n0 -> n1\n}\n"
    );
}

#[test]
fn an_empty_graph_prints_an_empty_digraph() {
    let workspace = Workspace::new("empty");
    for arguments in [&["--dot", "-e", "1"][..], &["--dot", "empty.nuc"]] {
        let output = workspace.run(arguments, "");
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        assert_eq!(text(&output.stdout), "digraph \"logic graph\" {\n}\n");
    }
}

#[test]
fn every_program_draws_the_library_graph() {
    let workspace = Workspace::new("programs");
    for (file, source) in [
        ("ok.nuc", OK),
        ("people.nuc", PEOPLE),
        ("standing.nuc", STANDING),
        ("model.nuc", MODEL),
        ("spread.nuc", SPREAD),
        ("words.nuc", WORDS),
        ("escapes.nuc", ESCAPES),
        ("deleted.nuc", DELETED),
        ("assert.nuc", ASSERTS),
    ] {
        let output = workspace.run(&["--dot", file], "");
        assert!(!output.stdout.is_empty(), "{file}: {output:?}");
        assert_eq!(drawn(&output), library(&[source]), "{file}");
    }
}

#[test]
fn every_source_mix_draws_one_graph_for_the_one_runtime() {
    let workspace = Workspace::new("sources");
    let alone = "n = 2\nm = n * 3\nm";
    let after = "extra = b * 2\nextra";
    for (arguments, input, sources) in [
        (
            &["--dot", "first.nuc", "second.nuc"][..],
            "",
            &["total = 10\ntotal", "share = total / 2\nshare"][..],
        ),
        (&["--stdin", "--dot"], alone, &[alone]),
        (
            &["-e", "a = 1", "--dot", "-e", "b = a + 1"],
            "",
            &["a = 1", "b = a + 1"],
        ),
        (
            &["ok.nuc", "--stdin", "-e", "c = extra + b", "--dot"],
            after,
            &[OK, after, "c = extra + b"],
        ),
    ] {
        let output = workspace.run(arguments, input);
        assert_eq!(output.status.code(), Some(0), "{arguments:?} {output:?}");
        assert_eq!(drawn(&output), library(sources), "{arguments:?}");
    }
}

#[test]
fn labels_read_back_as_the_exact_keys() {
    let workspace = Workspace::new("labels");
    let output = workspace.run(&["--dot", "escapes.nuc"], "");
    assert!(!output.stdout.contains(&b'\r'), "{output:?}");
    let drawing = read(&output.stdout).unwrap();
    let mut runtime = Runtime::new();
    runtime.run(ESCAPES).unwrap();
    let labels: Vec<String> = runtime
        .graph
        .nodes()
        .map(|node| format!("{} [{}]", node.key, node.kind))
        .collect();
    let read: Vec<String> = drawing.nodes.into_iter().map(|shape| shape.label).collect();
    assert_eq!(read, labels);
    assert!(
        labels
            .iter()
            .any(|label| label.contains("a&amp;b\\c\"d\ne\tf\rg&&h&#13;\0i")),
        "{labels:?}"
    );
}

#[test]
fn a_large_graph_draws_every_node_once() {
    let workspace = Workspace::new("large");
    let mut source = String::from("v0 = 1\n");
    for index in 1..2000 {
        source.push_str(&format!("v{index} = v{} + 1\n", index - 1));
    }
    workspace.file("large.nuc", &source);
    let output = workspace.run(&["--dot", "large.nuc"], "");
    let drawing = read(&output.stdout).unwrap();
    assert_eq!(drawing.nodes.len(), 2000);
    assert_eq!(drawing.edges.len(), 1999);
    assert_eq!(drawn(&output), library(&[&source]));
}

#[test]
fn standard_error_and_status_follow_the_run_without_the_option() {
    let workspace = Workspace::new("statuses");
    let stdin = "a = 2\nb = a * 3\nb";
    for (arguments, input) in [
        (&["ok.nuc"][..], ""),
        (&["first.nuc", "second.nuc"], ""),
        (&["--stdin"], stdin),
        (&["--stdin"], ""),
        (&["-e", "a = 1", "-e", "b = a + 1"], ""),
        (&["ok.nuc", "--stdin", "-e", "c = b + 1"], stdin),
        (&["assert.nuc"], ""),
        (&["--error-format", "json", "assert.nuc"], ""),
        (&["ok.nuc", "assert.nuc"], ""),
        (&["fails.nuc"], ""),
        (&["--error-format", "json", "fails.nuc"], ""),
        (&["ok.nuc", "fails.nuc"], ""),
        (&["syntax.nuc"], ""),
        (&["--error-format", "json", "syntax.nuc"], ""),
        (&["throws.nuc"], ""),
        (&["missing.nuc"], ""),
        (&["folder.nuc"], ""),
        (&["--error-format", "json", "missing.nuc"], ""),
        (&["--max-steps", "2", "steps.nuc"], ""),
        (&["--max-steps", "1000", "steps.nuc"], ""),
        (&["--now", "0", "-e", "Date.now()"], ""),
        (&["--plain", "ok.nuc"], ""),
        (&["--check", "ok.nuc"], ""),
        (&["--check", "syntax.nuc"], ""),
        (&["empty.nuc"], ""),
    ] {
        let without = workspace.run(arguments, input);
        let listing = workspace.run(&[&["--graph"], arguments].concat(), input);
        for with in [
            workspace.run(&[&["--dot"], arguments].concat(), input),
            workspace.run(&[arguments, &["--dot"]].concat(), input),
        ] {
            assert_eq!(with.status.code(), without.status.code(), "{arguments:?}");
            assert_eq!(with.stderr, without.stderr, "{arguments:?}");
            if listed(&listing) {
                assert!(read(&with.stdout).is_ok(), "{arguments:?} {with:?}");
            } else {
                assert!(with.stdout.is_empty(), "{arguments:?} {with:?}");
            }
        }
    }
}

#[test]
fn combinations_never_panic() {
    let workspace = Workspace::new("combinations");
    for arguments in [
        &["--dot", "--graph", "ok.nuc"][..],
        &["--graph", "--dot", "ok.nuc"],
        &["--dot", "--state", "ok.nuc"],
        &["--json", "--dot", "ok.nuc"],
        &["--dot", "-i", "ok.nuc"],
        &["-i", "--dot"],
        &["--dot", "--interactive"],
        &["--dot", "--dot", "ok.nuc"],
        &["--dot=yes", "ok.nuc"],
        &["--dot"],
        &["--dot", "--check"],
        &["--dot", "--plain"],
        &["--plain", "--dot", "--max-steps", "3"],
    ] {
        let output = workspace.run(arguments, "");
        assert_ne!(output.status.code(), Some(101), "{arguments:?} {output:?}");
        assert!(
            !text(&output.stderr).contains("panicked"),
            "{arguments:?} {output:?}"
        );
    }
}

#[test]
fn the_option_as_program_text_runs_as_a_file_holding_that_text() {
    let workspace = Workspace::new("text");
    workspace.file("dot-text.nuc", "--dot");
    let file = workspace.run(&["dot-text.nuc"], "");
    for arguments in [&["-e", "--dot"][..], &["--eval=--dot"]] {
        let output = workspace.run(arguments, "");
        assert_eq!(output.status.code(), file.status.code(), "{arguments:?}");
        assert_eq!(output.stdout, file.stdout, "{arguments:?}");
        assert_eq!(output.stderr, file.stderr, "{arguments:?}");
    }
}

#[test]
fn a_file_named_like_the_option_runs_after_the_separator() {
    let workspace = Workspace::new("separator");
    workspace.file("--dot", "x = 40\nx");
    let output = workspace.run(&["--", "--dot"], "");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(text(&output.stdout).lines().collect::<Vec<_>>(), ["40"]);
    let output = workspace.run(&["--dot", "--", "--dot"], "");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(drawn(&output), library(&["x = 40\nx"]));
}

#[test]
fn the_help_lists_the_option_in_the_shared_description_column() {
    let workspace = Workspace::new("help");
    let column = |line: &str, option: &str| {
        let start = line.find(option)? + option.len();
        let rest = &line[start..];
        let description = rest.trim_start();
        Some((
            start + rest.len() - description.len(),
            description.to_owned(),
        ))
    };
    for flag in ["--help", "-h"] {
        let output = workspace.run(&[flag], "");
        let help = text(&output.stdout);
        let lines: Vec<&str> = help
            .lines()
            .filter(|line| line.trim_start().starts_with("--dot "))
            .collect();
        let [line] = lines.as_slice() else {
            panic!("{help}");
        };
        let graph = help
            .lines()
            .find_map(|line| column(line, "--graph"))
            .unwrap();
        let dot = column(line, "--dot").unwrap();
        assert_eq!(dot.1, HELP);
        assert_eq!(dot.0, graph.0, "{help}");
    }
}

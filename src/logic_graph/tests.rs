use super::*;
use nucleoid::graph::{GraphNode, NodeKind};

fn ran(source: &str) -> Runtime {
    let mut runtime = Runtime::new();
    runtime.run(source).unwrap();
    runtime
}

fn digraph(graph: &Graph) -> String {
    Digraph::new(graph).to_string()
}

#[test]
fn an_empty_graph_is_an_empty_digraph() {
    assert_eq!(digraph(&Graph::new()), "digraph \"logic graph\" {\n}");
}

#[test]
fn nodes_carry_their_key_and_kind_and_updates_are_solid_edges() {
    let runtime = ran("a = 1\nb = a + 1\ndelete a");
    assert_eq!(
        digraph(&runtime.graph),
        concat!(
            "digraph \"logic graph\" {\n",
            "  n0 [label=\"a [pending]\"]\n",
            "  n1 [label=\"b [variable]\"]\n",
            "  n0 -> n1\n",
            "}"
        )
    );
}

#[test]
fn the_observed_model_and_a_variable_named_model_are_different_nodes() {
    let runtime = ran("model = 2\nx = model |> nodes");
    assert_eq!(
        digraph(&runtime.graph),
        concat!(
            "digraph \"logic graph\" {\n",
            "  n0 [label=\"model [variable]\"]\n",
            "  n1 [label=\"x [variable]\"]\n",
            "  x0 [label=\"model\", style=dashed]\n",
            "  n0 -> n1\n",
            "  x0 -> n1 [style=dashed]\n",
            "  n0 -> n1 [style=dashed]\n",
            "}"
        )
    );
}

#[test]
fn an_observed_spread_is_one_extra_node_for_all_its_observers() {
    let runtime = ran("class Person(this.name)\np = Person(\"Ann\")\nview = {**p}\ncopy = {**p}");
    let text = digraph(&runtime.graph);
    let extras: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("label=") && line.ends_with("style=dashed]"))
        .collect();
    assert_eq!(extras, ["  x0 [label=\"{...p}\", style=dashed]"]);
    let observations = text
        .lines()
        .filter(|line| line.starts_with("  x0 -> "))
        .count();
    assert_eq!(observations, 2, "{text}");
}

#[test]
fn a_dependent_without_a_node_is_drawn_as_an_extra_node() {
    let mut graph = Graph::new();
    let mut node = GraphNode::new(NodeKey::variable("a"), NodeKind::Variable, 0);
    assert!(node.dependents.insert(NodeKey::variable("gone")));
    assert!(graph.insert(node).is_none());
    assert_eq!(
        digraph(&graph),
        concat!(
            "digraph \"logic graph\" {\n",
            "  n0 [label=\"a [variable]\"]\n",
            "  x0 [label=\"gone\", style=dashed]\n",
            "  n0 -> x0\n",
            "}"
        )
    );
}

#[test]
fn each_label_is_escaped_as_one_text() {
    let mut graph = Graph::new();
    let key = NodeKey::variable("if(s==\"a&amp;b\\c\"\nnext\rend&&x&#13;)");
    assert!(graph.insert(GraphNode::new(key, NodeKind::If, 0)).is_none());
    assert_eq!(
        digraph(&graph),
        concat!(
            "digraph \"logic graph\" {\n",
            r#"  n0 [label="if(s==\"a&amp;amp;b\\c\"\nnext&#13;end&&x&amp;#13;) [if]"]"#,
            "\n}"
        )
    );
}

#[test]
fn quoted_text_escapes_what_dot_or_graphviz_would_read_differently() {
    for (text, quoted) in [
        ("plain", r#""plain""#),
        (r"a\b", r#""a\\b""#),
        ("say \"hi\"", r#""say \"hi\"""#),
        ("one\ntwo", r#""one\ntwo""#),
        ("cr\rlf", r#""cr&#13;lf""#),
        ("a&amp;b", r#""a&amp;amp;b""#),
        ("&#13;", r#""&amp;#13;""#),
        ("&#x41;&beta;", r#""&amp;#x41;&amp;beta;""#),
        ("&&x;", r#""&&amp;x;""#),
        ("enabled&&trigger>0", r#""enabled&&trigger>0""#),
        ("&;", r#""&;""#),
        ("&a b;", r#""&a b;""#),
        ("&\u{e9};", "\"&\u{e9};\""),
        ("end&", r#""end&""#),
        (r"end\", r#""end\\""#),
        ("", r#""""#),
    ] {
        assert_eq!(Quoted(text).to_string(), quoted, "{text:?}");
    }
}

#[test]
fn every_other_character_is_written_as_it_is() {
    let text =
        "nul\0tab\tvt\u{b}ff\u{c}nel\u{85}ls\u{2028}ps\u{2029} \u{e9}\u{2192}\u{1f33f} <b>{x}|y";
    assert_eq!(Quoted(text).to_string(), format!("\"{text}\""));
}

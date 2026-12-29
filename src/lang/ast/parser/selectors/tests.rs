use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use super::{Selectors, read};
use crate::error::Result;
use crate::lang::ast::parser::Parser;
use crate::lang::ast::parser::braces::Origin;

const DEPTHS: [usize; 5] = [1, 2, 4, 8, 16];
const STACK: usize = 64 * 1024 * 1024;

fn counted<T>(
    count: &AtomicUsize,
    parse: impl Fn(&mut Parser) -> Result<T>,
) -> impl Fn(&mut Parser) -> Result<T> {
    move |parser| {
        count.fetch_add(1, Ordering::Relaxed);
        parse(parser)
    }
}

fn sequence<T>(
    source: &str,
    selectors: Selectors,
    parse: impl Fn(&mut Parser) -> Result<T>,
) -> (usize, bool) {
    let count = AtomicUsize::new(0);
    let origin = Origin {
        selectors,
        ..Origin::default()
    };
    let parsed = Parser::from_source_within(source, origin)
        .and_then(|mut parser| parser.attempt(counted(&count, parse)))
        .is_ok();
    (count.into_inner(), parsed)
}

fn reads<T>(source: &str, parse: impl Fn(&mut Parser) -> Result<T> + Copy) -> bool {
    let count = AtomicUsize::new(0);
    let parsed = read(source, counted(&count, parse)).is_ok();
    let total = count.into_inner();
    let (accepted, accepted_parsed) = sequence(source, Selectors::Accepted, parse);
    let (selecting, selecting_parsed) = sequence(source, Selectors::Read, parse);
    assert!(accepted > 0, "{source}");
    assert_eq!(parsed, accepted_parsed || selecting_parsed, "{source}");
    if accepted_parsed {
        assert_eq!(total, accepted, "{source}");
    }
    assert!(
        total == accepted || total == accepted + selecting,
        "{source}: {total} runs against {accepted} accepted and {selecting} selecting runs"
    );
    parsed
}

fn nested(depth: usize, innermost: &str, wrap: impl Fn(&str) -> String) -> String {
    let mut expression = innermost.to_string();
    for _ in 0..depth {
        expression = wrap(&expression);
    }
    expression
}

fn expressions(call: &str) -> Vec<String> {
    let mut found = vec![
        format!("'${{{call}}}'"),
        format!("\"${{{call}}}${{'${{{call}}}'}}\""),
        format!("`${{{call}}}${{\"${{{call}}}${{'${{{call}}}'}}\"}}`"),
        format!("`${{f\"{{{call}}}{{f'{{{call}}}'}}\"}}`"),
        format!("\"{{{{{call}}}}}\""),
        format!("`${{\"{{{{{call}}}}}\"}}${{{call}}}`"),
    ];
    for depth in DEPTHS {
        found.push(nested(depth, call, |inner| format!("({inner})")));
        found.push(nested(depth, call, |inner| {
            format!("id(`${{{call}}}`, {inner})")
        }));
        found.push(nested(depth, call, |inner| {
            format!("[{inner}].map(row -> {call})")
        }));
    }
    found
}

fn read_counts() {
    let program = |parser: &mut Parser| parser.program();
    let expression = |parser: &mut Parser| parser.standalone_expression();
    for call in ["xs.map(.[0])", "xs.map(.[1:][0])", "xs.map(row -> row[0])"] {
        for written in expressions(call) {
            let source = format!("def id(a, b) => a\nxs = [[5, 6]]\ns = {written}");
            assert!(reads(&source, program), "{source}");
            assert!(reads(&written, expression), "{written}");
        }
    }
    for call in ["xs.map(.[0] + 1)", "xs.map(.[0]) + .[0]"] {
        for written in expressions(call) {
            let source = format!("def id(a, b) => a\nxs = [[5, 6]]\ns = {written}");
            let _: bool = reads(&source, program);
            let _: bool = reads(&written, expression);
        }
    }
}

#[test]
fn a_parse_reads_the_accepted_sequence_and_at_most_one_more() {
    thread::Builder::new()
        .stack_size(STACK)
        .spawn(read_counts)
        .unwrap()
        .join()
        .unwrap();
}

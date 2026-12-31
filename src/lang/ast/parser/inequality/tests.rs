use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use super::read;
use crate::error::{Error, Result};
use crate::lang::ast::lexer::{Inequality, LUA_NOT_EQUAL, or_lua_inequality};
use crate::lang::ast::parser::braces::Origin;
use crate::lang::ast::parser::{Parser, selectors};

const STACK: usize = 64 * 1024 * 1024;

const PROGRAMS: [&str; 11] = [
    "a = 1\nb = a ~= 2",
    "a = 1\nb = a != 2",
    "a = 1\nb = a ~= 2 ~= 3",
    "s = `${1 ~= 2}`",
    "s = f\"{1 ~= 2}\"",
    "s = \"${`${1 ~= 2}`}\"",
    "s = \"{{1 ~= 2}}\"",
    "s = \"a ~= b\"  # c ~= d",
    "x = 1\ns = \"{{ `${x ~= 2}` }}\"",
    "xs = [[1], [2]]\nys = xs.map(.[0])",
    "xs = [[1], [2]]\nys = xs.map(.[0])\nflag = 1 ~= 2",
];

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
    inequality: Inequality,
    parse: impl Fn(&mut Parser) -> Result<T>,
) -> (usize, bool) {
    let count = AtomicUsize::new(0);
    let origin = Origin {
        inequality,
        ..Origin::default()
    };
    let parsed = selectors::read_within(source, origin, counted(&count, parse)).is_ok();
    (count.into_inner(), parsed)
}

fn reads<T>(source: &str, parse: impl Fn(&mut Parser) -> Result<T> + Copy) -> bool {
    let count = AtomicUsize::new(0);
    let parsed = read(source, counted(&count, parse)).is_ok();
    let total = count.into_inner();
    let (accepted, accepted_parsed) = sequence(source, Inequality::Accepted, parse);
    let (lua, lua_parsed) = sequence(source, Inequality::Lua, parse);
    let held = source.contains(LUA_NOT_EQUAL);
    assert_eq!(parsed, accepted_parsed || (held && lua_parsed), "{source}");
    if accepted_parsed || !held {
        assert_eq!(total, accepted, "{source}");
    } else {
        assert_eq!(total, accepted + lua, "{source}");
    }
    parsed
}

fn read_counts() {
    let program = |parser: &mut Parser| parser.program();
    let expression = |parser: &mut Parser| parser.standalone_expression();
    for source in PROGRAMS {
        assert!(reads(source, program), "{source}");
        let (_, line) = source.rsplit_once('\n').unwrap_or(("", source));
        let _: bool = reads(line, expression);
    }
}

#[test]
fn a_parse_reads_the_inequality_run_only_after_the_accepted_sequence_fails() {
    thread::Builder::new()
        .stack_size(STACK)
        .spawn(read_counts)
        .unwrap()
        .join()
        .unwrap();
}

fn second(calls: &AtomicUsize, reading: Result<usize>) -> impl FnOnce() -> Result<usize> {
    move || {
        calls.fetch_add(1, Ordering::Relaxed);
        reading
    }
}

#[test]
fn only_a_failing_source_that_holds_the_alias_is_read_again_and_keeps_its_first_error() {
    let calls = AtomicUsize::new(0);
    let first = Error::syntax("first reading");
    let other = Error::syntax("second reading");
    assert_eq!(
        or_lua_inequality("a ~= b", Ok(1), second(&calls, Ok(2))),
        Ok(1)
    );
    assert_eq!(
        or_lua_inequality("a != b", Err(first.clone()), second(&calls, Ok(2))),
        Err(first.clone())
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    assert_eq!(
        or_lua_inequality("a ~= b", Err(first.clone()), second(&calls, Ok(2))),
        Ok(2)
    );
    assert_eq!(
        or_lua_inequality("a ~= b", Err(first.clone()), second(&calls, Err(other))),
        Err(first)
    );
    assert_eq!(calls.into_inner(), 2);
}

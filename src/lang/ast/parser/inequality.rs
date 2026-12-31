use super::braces::Origin;
use super::{Parser, selectors};
use crate::error::Result;
use crate::lang::ast::lexer::{Inequality, or_lua_inequality};

pub(super) fn read<T>(source: &str, parse: impl Fn(&mut Parser) -> Result<T>) -> Result<T> {
    let accepted = selectors::read(source, &parse);
    or_lua_inequality(source, accepted, || {
        let origin = Origin {
            inequality: Inequality::Lua,
            ..Origin::default()
        };
        selectors::read_within(source, origin, &parse)
    })
}

#[cfg(test)]
mod tests;

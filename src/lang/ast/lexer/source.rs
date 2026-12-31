use super::indentation::{Lines, layout};
use super::scanner::{Input, scan_reading};
use super::token::Token;
use super::{Inequality, SourceTokens};
use crate::error::Result;

pub(in crate::lang::ast) fn tokenize_source(
    source: &str,
    inequality: Inequality,
) -> Result<SourceTokens> {
    let lines = Lines::new(source);
    let scan = scan_reading(source, &lines, Input::Whole, inequality, |_, _| false)?;
    let mut line_breaks = Vec::new();
    let mut end_line = 1;
    for item in &scan.scanned {
        if item.token == Token::Newline {
            continue;
        }
        if item.position.line > end_line {
            line_breaks.push(item.position);
        }
        end_line = item.end_line;
    }
    Ok(SourceTokens {
        tokens: layout(scan.scanned, lines.end()),
        line_breaks,
        mustaches: scan.mustaches,
        elifs: scan.elifs,
    })
}

#[cfg(test)]
mod tests;

use nucleoid::statement;

use crate::protocol::Entry;

const SEPARATOR: &str = "pass\n";

#[must_use]
pub(crate) fn program(entries: &[Entry]) -> String {
    let mut program = String::new();
    let mut previous: Option<&str> = None;
    for entry in entries {
        let code = entry.code.trim_end();
        if previous.is_some_and(|previous| !joins(previous, code)) {
            program.push_str(SEPARATOR);
        }
        program.push_str(code);
        program.push('\n');
        previous = Some(code);
    }
    program
}

fn joins(first: &str, second: &str) -> bool {
    let joined = format!("{first}\n{second}");
    let (Ok(mut apart), Ok(rest), Ok(together)) = (
        statement::compile(first),
        statement::compile(second),
        statement::compile(&joined),
    ) else {
        return false;
    };
    apart.statements.extend(rest.statements);
    apart.statements == together.statements
}

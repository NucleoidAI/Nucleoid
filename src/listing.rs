use std::fmt::{self, Display, Formatter};

use nucleoid::state::ClassData;
use nucleoid::{Runtime, Value};

use super::diagnostics;

const ENTRY_INDENT: &str = "  ";
const INSTANCE_INDENT: &str = "    ";

pub(super) fn print(runtime: &Runtime, json: bool) {
    let listing = render(runtime, json);
    if json {
        println!("{listing}");
    } else {
        println!("\n{listing}");
    }
}

#[must_use]
pub(super) fn render(runtime: &Runtime, json: bool) -> String {
    if json {
        Json(runtime).to_string()
    } else {
        Text(runtime).to_string()
    }
}

#[derive(Debug, Clone, Copy)]
struct Text<'runtime>(&'runtime Runtime);

#[derive(Debug, Clone, Copy)]
struct Json<'runtime>(&'runtime Runtime);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Noun {
    Variable,
    Class,
    Instance,
}

impl Noun {
    #[must_use]
    fn counted(self, number: usize) -> &'static str {
        match (self, number) {
            (Noun::Variable, 1) => "variable",
            (Noun::Variable, _) => "variables",
            (Noun::Class, 1) => "class",
            (Noun::Class, _) => "classes",
            (Noun::Instance, 1) => "instance",
            (Noun::Instance, _) => "instances",
        }
    }
}

#[derive(Debug)]
struct Entry<'runtime> {
    label: &'runtime str,
    rendering: nucleoid::Result<String>,
}

impl Entry<'_> {
    fn write_text(&self, formatter: &mut Formatter<'_>, indent: &str) -> fmt::Result {
        match &self.rendering {
            Ok(json) => write!(formatter, "\n{indent}{} = {json}", self.label),
            Err(error) => write!(formatter, "\n{indent}{} ({error})", self.label),
        }
    }

    fn write_json(&self, formatter: &mut Formatter<'_>, member: &str) -> fmt::Result {
        let label = diagnostics::json_string(self.label);
        match &self.rendering {
            Ok(json) => write!(formatter, "{{\"{member}\":{label},\"value\":{json}}}"),
            Err(error) => write!(
                formatter,
                "{{\"error\":{{\"kind\":{},\"message\":{}}},\"{member}\":{label}}}",
                diagnostics::json_string(error.kind().as_str()),
                diagnostics::json_string(&error.message()),
            ),
        }
    }
}

fn variables(runtime: &Runtime) -> impl Iterator<Item = Entry<'_>> {
    runtime.state.variables().map(|(name, value)| Entry {
        label: name,
        rendering: runtime.serialize_json(value),
    })
}

fn instances<'runtime>(
    runtime: &'runtime Runtime,
    class: &'runtime ClassData,
) -> impl Iterator<Item = Entry<'runtime>> {
    class.instances.iter().map(|id| Entry {
        label: id.as_str(),
        rendering: runtime.serialize_json(&Value::Object(id.clone())),
    })
}

fn write_json_entries<'runtime>(
    formatter: &mut Formatter<'_>,
    member: &str,
    entries: impl Iterator<Item = Entry<'runtime>>,
) -> fmt::Result {
    formatter.write_str("[")?;
    for (position, entry) in entries.enumerate() {
        if position > 0 {
            formatter.write_str(",")?;
        }
        entry.write_json(formatter, member)?;
    }
    formatter.write_str("]")
}

impl Display for Text<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let state = &self.0.state;
        let variable_count = state.variables().count();
        let class_count = state.class_count();
        write!(
            formatter,
            "state ({variable_count} {}, {class_count} {})",
            Noun::Variable.counted(variable_count),
            Noun::Class.counted(class_count),
        )?;
        for entry in variables(self.0) {
            entry.write_text(formatter, ENTRY_INDENT)?;
        }
        for class in state.classes() {
            let instance_count = class.instances.len();
            write!(
                formatter,
                "\n{ENTRY_INDENT}class {} ({instance_count} {})",
                class.name,
                Noun::Instance.counted(instance_count),
            )?;
            for entry in instances(self.0, class) {
                entry.write_text(formatter, INSTANCE_INDENT)?;
            }
        }
        Ok(())
    }
}

impl Display for Json<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("{\"classes\":[")?;
        for (position, class) in self.0.state.classes().enumerate() {
            if position > 0 {
                formatter.write_str(",")?;
            }
            formatter.write_str("{\"instances\":")?;
            write_json_entries(formatter, "id", instances(self.0, class))?;
            let name = diagnostics::json_string(&class.name);
            write!(formatter, ",\"name\":{name}}}")?;
        }
        formatter.write_str("],\"variables\":")?;
        write_json_entries(formatter, "name", variables(self.0))?;
        formatter.write_str("}")
    }
}

#[cfg(test)]
mod tests;

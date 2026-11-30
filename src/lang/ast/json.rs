use crate::builtins::date;
use crate::error::{Error, Result};
use crate::graph::{NodeKey, ShapeKey};
use crate::lang::evaluation::Tracking;
use crate::runtime::{MAX_DEPTH, Runtime};
use crate::state::State;
use crate::value::{ObjectId, Value, format_number};

const CIRCULAR_STRUCTURE: &str = "Converting circular structure to JSON";
const NESTED_TOO_DEEPLY: &str = "Maximum expression depth exceeded";

#[derive(Debug, Default)]
struct Nesting<'a> {
    depth: usize,
    objects: Vec<&'a ObjectId>,
}

impl<'a> Nesting<'a> {
    fn enter(&mut self) -> Result<()> {
        if self.depth >= MAX_DEPTH {
            return Err(Error::type_error(NESTED_TOO_DEEPLY));
        }
        self.depth += 1;
        Ok(())
    }

    fn leave(&mut self) {
        debug_assert!(self.depth > self.objects.len());
        self.depth = self.depth.saturating_sub(1);
    }

    fn enter_object(&mut self, id: &'a ObjectId) -> Result<()> {
        if self.objects.contains(&id) {
            return Err(Error::type_error(CIRCULAR_STRUCTURE));
        }
        self.enter()?;
        self.objects.push(id);
        Ok(())
    }

    fn leave_object(&mut self, id: &ObjectId) {
        let left = self.objects.pop();
        debug_assert_eq!(left, Some(id));
        self.leave();
    }
}

#[derive(Debug)]
struct Writer<'a> {
    state: &'a State,
    tracking: &'a mut Tracking,
    output: &'a mut String,
    nesting: Nesting<'a>,
}

impl Runtime {
    pub(super) fn write_json(&mut self, output: &mut String, value: &Value) -> Result<()> {
        let mut writer = Writer {
            state: &self.state,
            tracking: &mut self.tracking,
            output,
            nesting: Nesting::default(),
        };
        let written = writer.write_value(value);
        debug_assert!(
            written.is_err() || (writer.nesting.depth == 0 && writer.nesting.objects.is_empty())
        );
        written
    }
}

impl<'a> Writer<'a> {
    fn write_value(&mut self, value: &'a Value) -> Result<()> {
        match value {
            Value::List(items) => return self.write_list(items),
            Value::Object(id) => return self.write_object(id),
            Value::String(text) => return self.write_string(text),
            Value::Date(millis) => return self.write_string(&date::to_iso_string(*millis)),
            Value::Bool(true) => self.output.push_str("true"),
            Value::Bool(false) => self.output.push_str("false"),
            Value::Number(number) if number.is_finite() => {
                self.output.push_str(&format_number(*number));
            }
            Value::Regex(_) => self.output.push_str("{}"),
            Value::Undefined
            | Value::Null
            | Value::Number(_)
            | Value::Class(_)
            | Value::Function(_) => self.output.push_str("null"),
        }
        Ok(())
    }

    fn write_list(&mut self, items: &'a [Value]) -> Result<()> {
        self.nesting.enter()?;
        self.output.push('[');
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                self.output.push(',');
            }
            self.write_value(item)?;
        }
        self.output.push(']');
        self.nesting.leave();
        Ok(())
    }

    fn write_object(&mut self, id: &'a ObjectId) -> Result<()> {
        self.nesting.enter_object(id)?;
        self.tracking.track_shape(&ShapeKey::Entries(id.clone()));
        self.output.push('{');
        let properties = self.state.object(id).map(|object| &object.properties);
        let mut separated = false;
        for (key, entry) in properties.into_iter().flatten() {
            let slot = NodeKey::property(id, key);
            if self.tracking.declares(&slot) {
                continue;
            }
            self.tracking.track(&slot);
            if !member(entry) {
                continue;
            }
            if separated {
                self.output.push(',');
            }
            separated = true;
            self.write_string(key)?;
            self.output.push(':');
            self.write_value(entry)?;
        }
        self.output.push('}');
        self.nesting.leave_object(id);
        Ok(())
    }

    fn write_string(&mut self, text: &str) -> Result<()> {
        let quoted = serde_json::to_string(text).map_err(|error| {
            Error::type_error(format!("Cannot serialize value as JSON: {error}"))
        })?;
        self.output.push_str(&quoted);
        Ok(())
    }
}

fn member(value: &Value) -> bool {
    match value {
        Value::Undefined | Value::Class(_) | Value::Function(_) => false,
        Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::List(_)
        | Value::Object(_)
        | Value::Date(_)
        | Value::Regex(_) => true,
    }
}

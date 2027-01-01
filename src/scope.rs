use std::ptr;

use indexmap::IndexMap;

use crate::history::History;
use crate::lang::ast::VersionSelector;
use crate::splice::Splice;
use crate::value::{ObjectId, Value};

#[derive(Debug, Clone)]
struct Binding {
    value: Value,
    history: History,
}

impl Binding {
    fn new(value: Value) -> Self {
        let mut history = History::default();
        history.push(None, &value);
        Self { value, history }
    }

    fn assign(&mut self, value: Value) {
        if !self.value.same_value(&value) {
            self.history.push(Some(&self.value), &value);
        }
        self.value = value;
    }

    fn splice(&mut self, splice: Splice<Value>) {
        if let Value::List(items) = &mut self.value {
            self.history.splice(items, splice);
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Frame {
    locals: IndexMap<String, Binding>,
    /// State names this block assigned, so a nested block writing the same name
    /// shadows it instead of writing through.
    assigned: Vec<String>,
    /// The instance a class-level declaration is being applied to.
    instance: Option<ObjectId>,
    /// The receiver of a constructor body.
    this: Option<ObjectId>,
    constructor_class: Option<String>,
}

/// The chain of local scopes surrounding the statement being executed. Locals
/// shadow state variables and are never filed in the dependency graph.
#[derive(Debug, Clone)]
pub struct Scope {
    frames: Vec<Frame>,
}

impl Default for Scope {
    fn default() -> Self {
        Scope::new()
    }
}

impl Scope {
    #[must_use]
    pub fn new() -> Self {
        Scope {
            frames: vec![Frame::default()],
        }
    }

    pub fn push(&mut self) {
        self.frames.push(Frame::default());
    }

    pub fn pop(&mut self) {
        debug_assert!(self.frames.len() > 1);
        if self.frames.len() > 1 {
            self.frames.pop();
        }
    }

    pub(crate) fn truncate(&mut self, depth: usize) {
        debug_assert!((1..=self.frames.len()).contains(&depth));
        self.frames.truncate(depth.max(1));
    }

    #[must_use]
    pub fn depth(&self) -> usize {
        self.frames.len()
    }

    /// Whether this is the outermost scope, where assignments become state.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.frames.len() == 1
    }

    /// The innermost binding of a name, walking outwards through the frames.
    #[must_use]
    pub fn retrieve(&self, name: &str) -> Option<&Value> {
        self.binding(name).map(|binding| &binding.value)
    }

    pub(crate) fn version(&self, name: &str, selector: VersionSelector) -> Option<Value> {
        self.binding(name)?.history.get(selector)
    }

    pub(crate) fn versions(&self, name: &str) -> usize {
        self.binding(name)
            .map_or(0, |binding| binding.history.len())
    }

    pub(crate) fn list(&self, name: &str) -> &[Value] {
        match self.retrieve(name) {
            Some(Value::List(items)) => items,
            _ => &[],
        }
    }

    pub(crate) fn splice(&mut self, name: &str, splice: Splice<Value>) {
        if splice.is_empty() {
            return;
        }
        if let Some(binding) = self.binding_mut(name) {
            binding.splice(splice);
        }
    }

    fn binding(&self, name: &str) -> Option<&Binding> {
        self.frames
            .iter()
            .rev()
            .find_map(|frame| frame.locals.get(name))
    }

    fn binding_mut(&mut self, name: &str) -> Option<&mut Binding> {
        self.frames
            .iter_mut()
            .rev()
            .find_map(|frame| frame.locals.get_mut(name))
    }

    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.retrieve(name).is_some()
    }

    pub(crate) fn locals(&self) -> impl Iterator<Item = (&str, &Value)> {
        let frames = self.frames.iter().rev();
        let bindings = frames.flat_map(|frame| &frame.locals);
        let locals = bindings.map(|(name, binding)| (name.as_str(), &binding.value));
        locals.filter(|(name, value)| {
            let visible = self.retrieve(name);
            visible.is_some_and(|visible| ptr::eq(visible, *value))
        })
    }

    /// Declares a local in the innermost frame.
    pub fn declare(&mut self, name: impl Into<String>, value: Value) {
        if let Some(frame) = self.frames.last_mut() {
            let name = name.into();
            if let Some(binding) = frame.locals.get_mut(&name) {
                binding.assign(value);
            } else {
                frame.locals.insert(name, Binding::new(value));
            }
        }
    }

    /// Assigns to the innermost frame that already holds the name, reporting
    /// whether such a frame existed.
    pub fn assign(&mut self, name: &str, value: Value) -> bool {
        let Some(binding) = self.binding_mut(name) else {
            return false;
        };
        binding.assign(value);
        true
    }

    pub(crate) fn forget(&mut self, name: &str) {
        if let Some(frame) = self.frames.last_mut() {
            frame.locals.shift_remove(name);
        }
    }

    /// Records that this frame assigned a state name.
    pub fn record_assignment(&mut self, name: &str) {
        if let Some(frame) = self.frames.last_mut() {
            if !frame.assigned.iter().any(|assigned| assigned == name) {
                frame.assigned.push(name.to_string());
            }
        }
    }

    /// Whether an enclosing block — not the outermost scope — already assigned
    /// this name.
    #[must_use]
    pub fn assigned_by_enclosing(&self, name: &str) -> bool {
        let last = self.frames.len().saturating_sub(1);

        self.frames
            .iter()
            .take(last)
            .skip(1)
            .any(|frame| frame.assigned.iter().any(|assigned| assigned == name))
    }

    #[must_use]
    pub fn instance(&self) -> Option<&ObjectId> {
        self.frames
            .iter()
            .rev()
            .find_map(|frame| frame.instance.as_ref())
    }

    pub fn set_instance(&mut self, instance: Option<ObjectId>) {
        if let Some(frame) = self.frames.last_mut() {
            frame.instance = instance;
        }
    }

    #[must_use]
    pub fn this(&self) -> Option<&ObjectId> {
        self.frames
            .iter()
            .rev()
            .find_map(|frame| frame.this.as_ref())
    }

    pub fn set_this(&mut self, this: Option<ObjectId>) {
        if let Some(frame) = self.frames.last_mut() {
            frame.this = this;
        }
    }

    pub(crate) fn constructor_class(&self) -> Option<&str> {
        self.frames
            .iter()
            .rev()
            .find_map(|frame| frame.constructor_class.as_deref())
    }

    pub(crate) fn set_constructor_class(&mut self, name: String) {
        if let Some(frame) = self.frames.last_mut() {
            frame.constructor_class = Some(name);
        }
    }
}

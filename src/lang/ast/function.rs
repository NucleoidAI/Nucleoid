//! Function bodies and how they are entered.

use std::sync::Arc;

use crate::error::{Error, Result};
use crate::lang::ast::{Expr, Function as FunctionDecl, FunctionBody, ListPattern, Parameter};
use crate::lang::evaluation::Flow;
use crate::nuc::object::ConstructorCall;
use crate::number;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::{ObjectId, Value};

pub(crate) const SELECTOR_PARAMETER: &str = "";

const RIGHT_PARAMETER: &str = " ";

#[derive(Debug)]
pub struct Function<'a> {
    pub node: &'a Expr,
}

impl FunctionDecl {
    #[must_use]
    pub(crate) fn unnamed_parameter() -> Expr {
        Expr::Identifier(SELECTOR_PARAMETER.to_string())
    }

    #[must_use]
    pub(crate) fn right_parameter() -> Expr {
        Expr::Identifier(RIGHT_PARAMETER.to_string())
    }

    #[must_use]
    fn over_parameters(names: &[&str], body: Expr) -> Arc<Self> {
        Arc::new(FunctionDecl {
            name: None,
            parameters: names
                .iter()
                .map(|name| Parameter {
                    name: (*name).to_string(),
                    type_name: None,
                    default: None,
                    rest: false,
                })
                .collect(),
            body: FunctionBody::Expression(Box::new(body)),
        })
    }

    #[must_use]
    fn over_unnamed_parameter(body: Expr) -> Arc<Self> {
        Self::over_parameters(&[SELECTOR_PARAMETER], body)
    }

    #[must_use]
    pub(crate) fn selector(path: Vec<String>) -> Arc<Self> {
        let body = path
            .into_iter()
            .fold(Self::unnamed_parameter(), |object, property| Expr::Member {
                object: Box::new(object),
                property,
            });
        let selector = Self::over_unnamed_parameter(body);
        debug_assert!(selector.selector_path().is_some());
        selector
    }

    #[must_use]
    pub(crate) fn subscript_selector(body: Expr) -> Arc<Self> {
        let selector = Self::over_unnamed_parameter(body);
        debug_assert!(selector.selector_path().is_some());
        selector
    }

    #[must_use]
    pub(crate) fn section(body: Expr) -> Arc<Self> {
        let section = Self::over_unnamed_parameter(body);
        debug_assert!(section.selector_path().is_none());
        section
    }

    #[must_use]
    pub(crate) fn operator(body: Expr) -> Arc<Self> {
        Self::over_parameters(&[SELECTOR_PARAMETER, RIGHT_PARAMETER], body)
    }

    #[must_use]
    pub(crate) fn selector_path(&self) -> Option<&Expr> {
        let [parameter] = self.parameters.as_slice() else {
            return None;
        };
        let unnamed = self.name.is_none()
            && parameter.name == SELECTOR_PARAMETER
            && parameter.type_name.is_none()
            && parameter.default.is_none()
            && !parameter.rest;
        if !unnamed {
            return None;
        }
        let FunctionBody::Expression(body) = &self.body else {
            return None;
        };
        let mut node = body.as_ref();
        let mut members = 0_usize;
        while let Expr::Member { object, .. } = node {
            node = object;
            members += 1;
        }
        let mut subscripts = 0_usize;
        while let Some(object) = subscripted(node) {
            node = object;
            subscripts += 1;
        }
        let rooted = matches!(node, Expr::Identifier(name) if name == SELECTOR_PARAMETER);
        (rooted && (members > 0) != (subscripts > 0)).then_some(body)
    }

    #[must_use]
    pub(crate) fn takes_two_arguments(&self) -> bool {
        match self.parameters.as_slice() {
            [] => false,
            [only] => only.rest,
            _ => true,
        }
    }
}

fn subscripted(node: &Expr) -> Option<&Expr> {
    match node {
        Expr::Index { object, .. }
        | Expr::Slice { object, .. }
        | Expr::SteppedSlice { object, .. }
        | Expr::Subscript { object, .. } => Some(object),
        _ => None,
    }
}

impl<'a> Function<'a> {
    #[must_use]
    pub fn new(node: &'a Expr) -> Self {
        Function { node }
    }

    pub fn resolve(&self) -> Result<Value> {
        let Expr::Function(function) = self.node else {
            return Err(Error::type_error(format!(
                "{} is not a function",
                self.node
            )));
        };

        Ok(Value::Function(function.clone()))
    }
}

impl Runtime {
    pub(crate) fn invoke(
        &mut self,
        function: &Arc<FunctionDecl>,
        arguments: &[Value],
    ) -> Result<Value> {
        self.invoke_with_this(function, arguments, None)
    }

    pub(crate) fn invoke_with_this(
        &mut self,
        function: &Arc<FunctionDecl>,
        arguments: &[Value],
        this: Option<ObjectId>,
    ) -> Result<Value> {
        self.spend_step()?;
        let mut scope = Scope::new();
        // A second frame keeps function locals out of the state.
        scope.push();
        scope.set_this(this);
        // A function called from a class-level rule keeps seeing that instance,
        // so `$Class` inside a predicate means the same thing as outside it.
        scope.set_instance(self.instances.last().cloned());

        let mut arguments = arguments.iter().cloned().map(Some);
        for (parameter, pattern) in function.formals() {
            let value = parameter.bind_value(&mut arguments);
            match pattern {
                Some(pattern) => self.bind_pattern(pattern, &value, &mut scope),
                None => scope.declare(parameter.name.clone(), value),
            }
        }

        match function.split().1 {
            FunctionBody::Expression(expression) => self.evaluate(expression, &mut scope),
            FunctionBody::Block(statements) => {
                let flow = self.execute_all(statements, &mut scope)?;

                Ok(match flow {
                    Flow::Return(value) => value,
                    Flow::Normal(_) => Value::Null,
                })
            }
        }
    }

    fn bind_pattern(&mut self, pattern: &ListPattern, value: &Value, scope: &mut Scope) {
        self.note_nullish(value);
        for (position, name) in pattern.names.iter().enumerate() {
            let item = self.read_index(value, &Value::Number(number::from_usize(position)));
            scope.declare(name.clone(), item);
        }
    }

    /// `super(...)`, which runs the parent constructor against the same object.
    pub(crate) fn call_super(&mut self, arguments: &[Expr], scope: &mut Scope) -> Result<Value> {
        // Only labeled calls pin a parent before values run. Positional calls
        // must resolve it after any argument-side class redeclaration.
        if arguments
            .iter()
            .any(|argument| argument.named_argument().is_some())
        {
            if let Ok((this, Some(parent))) = self.super_target(scope) {
                if self.state.has_class(&parent) {
                    let call = self.prepare_constructor(&parent, arguments, scope)?;
                    self.run_constructor(&parent, call, &this)?;
                    return Ok(Value::Null);
                }
            }
        }

        // Preserve argument evaluation before receiver/parent resolution for
        // positional calls and calls without a receiver or parent.
        let mut values = Vec::new();
        for argument in arguments {
            values.push(self.evaluate(argument, scope)?);
        }

        let (this, parent) = self.super_target(scope)?;

        if let Some(parent) = parent {
            if self.state.has_class(&parent) {
                self.run_constructor(&parent, ConstructorCall::Positional(values), &this)?;
            }
        }

        Ok(Value::Null)
    }

    pub(crate) fn super_target(&self, scope: &Scope) -> Result<(ObjectId, Option<String>)> {
        let this = scope
            .this()
            .cloned()
            .ok_or_else(|| Error::reference("super is not defined"))?;
        let class = scope.constructor_class().map(str::to_string).or_else(|| {
            self.state
                .object(&this)
                .and_then(|object| object.class.clone())
        });
        let parent = class.and_then(|class| {
            self.state
                .class(&class)
                .and_then(|data| data.parent.clone())
        });

        Ok((this, parent))
    }
}

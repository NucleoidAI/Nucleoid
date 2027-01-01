use std::slice;

use super::Query;
use super::nullish::{Worst, by_form, drawn};
use super::region::Marks;
use super::slot::Slot;
use crate::error::Result;
use crate::graph::NodeKey;
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::{Expr, Function, FunctionBody, Stmt};
use crate::value::Value;

const MAX_FUNCTIONS: usize = 16;
const MAX_BODIES: usize = 1_000;

#[derive(Debug, Clone, Copy)]
struct Ending {
    worst: Worst,
    goes_on: bool,
}

impl Ending {
    const OPEN: Ending = Ending {
        worst: Worst::Value,
        goes_on: true,
    };

    fn returning(worst: Worst) -> Self {
        Ending {
            worst,
            goes_on: false,
        }
    }

    fn or(self, other: Self) -> Self {
        Ending {
            worst: self.worst.max(other.worst),
            goes_on: self.goes_on || other.goes_on,
        }
    }

    fn given_back(self) -> Worst {
        if self.goes_on {
            self.worst.max(Worst::Null)
        } else {
            self.worst
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Given {
    pub worst: Worst,
    pub held: Option<Value>,
}

impl Given {
    #[must_use]
    pub(super) fn unheld(worst: Worst) -> Self {
        Given { worst, held: None }
    }
}

#[derive(Debug)]
pub(super) struct Look<'m> {
    marks: Option<&'m Marks>,
    bodies: usize,
}

impl<'m> Look<'m> {
    #[must_use]
    pub(super) fn new(marks: Option<&'m Marks>) -> Self {
        Look { marks, bodies: 0 }
    }
}

#[derive(Debug)]
struct Frame {
    parameters: Vec<(String, Given)>,
    assigned: Vec<String>,
    depth: usize,
}

impl Frame {
    fn parameter(&self, name: &str) -> Option<&Given> {
        let mut parameters = self.parameters.iter();
        parameters
            .find(|(parameter, _)| parameter == name)
            .map(|(_, given)| given)
    }

    fn has_assigned(&self, name: &str) -> bool {
        self.assigned.iter().any(|assigned| assigned == name)
    }
}

impl Query<'_> {
    pub(super) fn returned(
        &self,
        name: &str,
        given: &[Given],
        depth: usize,
        look: &mut Look<'_>,
    ) -> Result<Worst> {
        let Some(function) = self.runtime.state.function(name) else {
            return Ok(Worst::Undefined);
        };
        if depth >= MAX_FUNCTIONS || look.bodies >= MAX_BODIES {
            return Ok(Worst::Undefined);
        }
        look.bodies += 1;
        let mut frame = Frame {
            parameters: parameters(function, given),
            assigned: Vec::new(),
            depth,
        };
        match function.split().1 {
            FunctionBody::Expression(expression) => self.worst_in(expression, &frame, look),
            FunctionBody::Block(statements) => {
                Ok(self.ending(statements, &mut frame, look)?.given_back())
            }
        }
    }

    fn worst_in(&self, expression: &Expr, frame: &Frame, look: &mut Look<'_>) -> Result<Worst> {
        let marks = look.marks;
        let mut children = |child: &Expr| self.worst_in(child, frame, look);
        if let Some(known) = by_form(expression, marks, &mut children)? {
            return Ok(known);
        }
        match expression {
            Expr::Identifier(name) => Ok(frame
                .parameter(name)
                .map_or(Worst::Value, |given| given.worst)),
            Expr::Member { object, property } if property != SNAPSHOT => {
                Ok(self.member_in(object, property, frame, marks))
            }
            Expr::Call { callee, arguments } => match &**callee {
                Expr::Identifier(name)
                    if frame.parameter(name).is_none() && !has_labels(arguments) =>
                {
                    if let Some(drawn) = self.tested(name, arguments) {
                        return self.worst_in(drawn, frame, look);
                    }
                    let mut given = Vec::with_capacity(arguments.len());
                    for argument in arguments {
                        given.push(Given {
                            worst: self.worst_in(argument, frame, look)?,
                            held: self.held_in(argument, frame, marks),
                        });
                    }
                    self.returned(name, &given, frame.depth + 1, look)
                }
                Expr::Member { object, property }
                    if marks.is_some() && self.is_never_null(property) =>
                {
                    let joined = drawn(arguments)
                        .map_or(Ok(Worst::Value), |drawn| self.worst_in(drawn, frame, look))?;
                    Ok(self.worst_in(object, frame, look)?.max(joined))
                }
                _ => Ok(Worst::Undefined),
            },
            _ => Ok(Worst::Undefined),
        }
    }

    fn member_in(
        &self,
        object: &Expr,
        property: &str,
        frame: &Frame,
        marks: Option<&Marks>,
    ) -> Worst {
        let is_there = match self.held_in(object, frame, marks) {
            Some(Value::Object(id)) => !self.is_undefined(&NodeKey::property(&id, property)),
            Some(Value::List(_) | Value::String(_)) => property == "length",
            _ => false,
        };
        if is_there {
            Worst::Value
        } else {
            Worst::Undefined
        }
    }

    fn held_in(&self, path: &Expr, frame: &Frame, marks: Option<&Marks>) -> Option<Value> {
        match path {
            Expr::Identifier(name) => match frame.parameter(name) {
                Some(given) => given.held.clone(),
                None if frame.has_assigned(name) => None,
                None => self.held_at(&NodeKey::variable(name), marks?),
            },
            Expr::Member { object, property } if property != SNAPSHOT => {
                match self.held_in(object, frame, marks)? {
                    Value::Object(id) => self.held_at(&NodeKey::property(&id, property), marks?),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn held_at(&self, key: &NodeKey, marks: &Marks) -> Option<Value> {
        let is_kept = self.region.has_admitted(key) && !marks.has(key);
        self.current(&Slot::at(key)).filter(|_| is_kept).cloned()
    }

    fn ending(
        &self,
        statements: &[Stmt],
        frame: &mut Frame,
        look: &mut Look<'_>,
    ) -> Result<Ending> {
        let mut worst = Worst::Value;
        for statement in statements {
            let ending = match statement {
                Stmt::Return(Some(expression)) => {
                    Ending::returning(self.worst_in(expression, frame, look)?)
                }
                Stmt::If {
                    consequent,
                    alternate,
                    ..
                } => {
                    let alternate = alternate.as_deref().map(slice::from_ref);
                    let otherwise = self.ending(alternate.unwrap_or_default(), frame, look)?;
                    self.ending(consequent, frame, look)?.or(otherwise)
                }
                Stmt::Block(body) => self.ending(body, frame, look)?,
                Stmt::Assign {
                    target: Expr::Identifier(name),
                    ..
                }
                | Stmt::ValueAssign {
                    target: Expr::Identifier(name),
                    ..
                } if frame.parameter(name).is_none() => {
                    frame.assigned.push(name.clone());
                    Ending::OPEN
                }
                _ => Ending::returning(Worst::Undefined),
            };
            worst = worst.max(ending.worst);
            if !ending.goes_on {
                return Ok(Ending::returning(worst));
            }
        }
        Ok(Ending {
            worst,
            goes_on: true,
        })
    }
}

#[must_use]
pub(super) fn has_labels(arguments: &[Expr]) -> bool {
    let mut arguments = arguments.iter();
    arguments.any(|argument| argument.named_argument().is_some())
}

fn parameters(function: &Function, given: &[Given]) -> Vec<(String, Given)> {
    let mut parameters = Vec::with_capacity(function.parameters.len());
    for (position, (parameter, pattern)) in function.formals().enumerate() {
        if let Some(pattern) = pattern {
            let items = pattern.names.iter();
            parameters.extend(items.map(|name| (name.clone(), Given::unheld(Worst::Undefined))));
            continue;
        }
        let given = match given.get(position) {
            _ if parameter.rest => Given::unheld(Worst::Value),
            Some(given) => given.clone(),
            None => Given::unheld(Worst::Null),
        };
        parameters.push((parameter.name.clone(), given));
    }
    parameters
}

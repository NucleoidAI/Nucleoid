use indexmap::IndexMap;
use std::fmt;

use super::{Projection, Ranked, Selection, Step, StepField};
use crate::error::{Error, Result};
use crate::graph::{NodeKey, NodeKind};
use crate::lang::ast::Expr;
use crate::lang::ast::generator::{WordValue, enum_source};
use crate::nuc::Nuc;
use crate::nuc::property::Owner;
use crate::number;
use crate::runtime::Runtime;
use crate::transaction::{Origin, Start};
use crate::value::{ObjectId, Value};

pub(super) fn held<'t>(origin: &Origin<'t>, key: &NodeKey, kind: NodeKind) -> Start<&'t Value> {
    match kind {
        NodeKind::Variable | NodeKind::Object => origin.variable(key.as_str()),
        NodeKind::Property => key
            .as_str()
            .rsplit_once('.')
            .map_or(Start::Unchanged, |(object, property)| {
                origin.property(object, property)
            }),
        NodeKind::Pending
        | NodeKind::Class
        | NodeKind::Function
        | NodeKind::If
        | NodeKind::When
        | NodeKind::Block => Start::Absent,
    }
}

pub(super) fn rule_of(node: Option<&Nuc>, key: &NodeKey) -> String {
    let Some(node) = node else {
        return key.to_string();
    };

    match node {
        Nuc::Variable(variable) => declaration_rule(&variable.name, &variable.value),
        Nuc::Let(binding) => declaration_rule(&binding.name, &binding.value),
        Nuc::Property(property) => match &property.owner {
            Owner::Object(id) => format!("{}.{}{}", id, property.name, Bound(&property.value)),
            Owner::Class(class) => {
                format!("${}.{}{}", class, property.name, Bound(&property.value))
            }
        },
        _ => key.to_string(),
    }
}

fn input_name(key: &NodeKey) -> Value {
    Value::string(key.to_string())
}

fn declaration_rule(name: &str, value: &Expr) -> String {
    match value {
        Expr::Enum(members) => enum_source(name, members),
        _ => format!("{name}{}", Bound(value)),
    }
}

struct Bound<'a>(&'a Expr);

impl fmt::Display for Bound<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match WordValue::of(self.0) {
            Some(words) => write!(f, " is {words}"),
            None => write!(f, " = {}", self.0),
        }
    }
}

impl Runtime {
    #[must_use]
    pub(crate) fn rule_text(&self, key: &NodeKey) -> String {
        let Some(node) = self.graph.retrieve(key) else {
            return key.to_string();
        };
        match (&node.instance, &node.node) {
            (Some(instance), Some(Nuc::Property(property))) => {
                self.property_rule(instance, &property.name, &property.value)
            }
            (_, nuc) => rule_of(nuc.as_ref(), key),
        }
    }

    #[must_use]
    pub(crate) fn property_rule(&self, instance: &ObjectId, name: &str, value: &Expr) -> String {
        let class = self
            .state
            .object(instance)
            .and_then(|data| data.class.as_ref());
        match class {
            Some(class) => format!("${class}.{name}{}", Bound(value)),
            None => format!("{instance}.{name}{}", Bound(value)),
        }
    }

    pub(super) fn node_value(&self, key: &NodeKey, kind: NodeKind) -> Value {
        match kind {
            NodeKind::Variable | NodeKind::Object => self
                .state
                .variable(key.as_str())
                .cloned()
                .unwrap_or(Value::Null),
            NodeKind::Property => {
                let text = key.as_str();

                match text.rsplit_once('.') {
                    Some((object, property)) => self
                        .state
                        .property(&ObjectId::from(object), property)
                        .cloned()
                        .unwrap_or(Value::Null),
                    None => Value::Null,
                }
            }
            _ => Value::Null,
        }
    }

    pub(crate) fn materialize(&mut self, selection: &Selection) -> Value {
        Value::List(
            selection
                .steps
                .iter()
                .map(|step| self.record(step))
                .collect(),
        )
    }

    pub(crate) fn projected(&mut self, ranked: &Ranked, projection: Projection) -> Value {
        let steps = &ranked.selection.steps;
        debug_assert_eq!(steps.len(), ranked.distances.len());
        let size = steps.iter().map(|step| projection.width(step)).sum();
        let mut values = Vec::with_capacity(size);
        for (step, &distance) in steps.iter().zip(&ranked.distances) {
            let _: Value = self.record(step);
            match projection {
                Projection::Field(field) => {
                    let value = field.of(step);
                    self.note_nullish(&value);
                    values.push(value);
                }
                Projection::Edges => {
                    let node = StepField::Node.of(step);
                    values.extend(
                        step.from
                            .iter()
                            .map(|input| Value::List(vec![input_name(input), node.clone()])),
                    );
                }
                Projection::Distances => values.push(Value::Number(number::from_usize(distance))),
                Projection::Entries => {
                    let value = StepField::Holds.of(step);
                    self.note_nullish(&value);
                    values.push(Value::List(vec![StepField::Node.of(step), value]));
                }
            }
        }
        debug_assert_eq!(values.len(), size);
        Value::List(values)
    }

    fn record(&mut self, step: &Step) -> Value {
        let mut properties: IndexMap<String, Value> = IndexMap::new();
        properties.insert("node".to_string(), StepField::Node.of(step));
        properties.insert("holds".to_string(), StepField::Holds.of(step));
        properties.insert("rule".to_string(), Value::string(step.rule.clone()));
        properties.insert("state".to_string(), Value::string(step.state.as_str()));
        properties.insert(
            "from".to_string(),
            Value::List(step.from.iter().map(input_name).collect()),
        );

        self.create_anonymous(properties)
    }

    pub(crate) fn reference_key(&mut self, name: &str) -> Result<NodeKey> {
        let key = NodeKey::variable(name);

        if self.graph.contains(&key) {
            return Ok(key);
        }

        Err(Error::not_defined(name))
    }
}

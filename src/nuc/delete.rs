//! Removing variables, properties, objects or class-level rules, and clearing
//! whatever depended on them.

use std::slice;

use crate::error::{Error, Result};
use crate::graph::NodeKey;
use crate::lang::ast::Expr;
use crate::nuc::Outcome;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::stack::Fact;
use crate::state::DeclarationKey;
use crate::value::{ObjectId, Value};

#[derive(Debug, Clone)]
pub struct Delete {
    pub target: Expr,
}

impl Delete {
    #[must_use]
    pub fn new(target: Expr) -> Self {
        Delete { target }
    }

    pub fn run(&mut self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let value = runtime.delete(&self.target, scope)?;
        Ok(Outcome::value(value))
    }
}

impl Runtime {
    /// Shared by the statement above and by `delete` used as an expression.
    pub(crate) fn delete(&mut self, expression: &Expr, scope: &mut Scope) -> Result<Value> {
        match expression {
            Expr::Version { .. } => Err(Error::type_error("State versions are read-only")),
            Expr::Identifier(name) => {
                let key = NodeKey::variable(name.clone());

                let Some(value) = self.state.variable(name).cloned() else {
                    return Ok(Value::Bool(false));
                };

                if let Value::Object(id) = &value {
                    let leaving = slice::from_ref(id);
                    self.moving_places(leaving, |runtime| runtime.delete_object(id))?;
                }

                self.remove_variable(name);
                self.remove_node(&key);
                self.cascade_removal(&key)?;

                Ok(Value::Bool(true))
            }

            Expr::Member { object, property } => {
                if let Expr::ClassRef(class) = object.as_ref() {
                    if scope.instance().is_none() {
                        return self.delete_declaration(class, property);
                    }
                }

                let base = self.evaluate(object, scope)?;

                let Value::Object(id) = base else {
                    return Ok(Value::Bool(false));
                };

                self.ensure_writable(&id)?;

                if self.state.property(&id, property).is_none() {
                    return Ok(Value::Bool(false));
                }

                self.delete_property(&id, property)?;

                Ok(Value::Bool(true))
            }

            Expr::Index { .. } => {
                let value = self.evaluate(expression, scope)?;

                let Value::Object(id) = value else {
                    return Ok(Value::Bool(false));
                };

                let leaving = slice::from_ref(&id);
                self.moving_places(leaving, |runtime| runtime.remove_instance_object(&id))?;

                Ok(Value::Bool(true))
            }

            other => Err(Error::syntax(format!("Cannot delete {other}"))),
        }
    }

    pub(crate) fn remove_instance(
        &mut self,
        class: &str,
        instance: Option<&Value>,
    ) -> Result<Value> {
        let Some(id) = self.population_member(class, instance) else {
            return Err(Error::type_error(format!(
                "remove expects an instance of {class}"
            )));
        };

        let leaving = slice::from_ref(id);
        self.moving_places(leaving, |runtime| runtime.remove_member(id))?;

        Ok(Value::Undefined)
    }

    pub(crate) fn clear_population(&mut self, class: &str) -> Result<Value> {
        let members = self.own_instances(class);
        self.remove_members(class, &members)?;

        Ok(Value::Undefined)
    }

    pub(crate) fn remove_where(&mut self, class: &str, predicate: Option<&Value>) -> Result<Value> {
        let Some(Value::Function(function)) = predicate else {
            return Err(Error::type_error("removeWhere expects a function"));
        };

        let mut selected = Vec::new();

        for id in self.own_instances(class) {
            if self.accepts(function, &Value::Object(id.clone()))? {
                selected.push(id);
            }
        }

        self.remove_members(class, &selected)?;

        Ok(Value::Undefined)
    }

    fn own_instances(&self, class: &str) -> Vec<ObjectId> {
        self.state
            .class(class)
            .map_or_else(Vec::new, |data| data.instances.clone())
    }

    fn remove_members(&mut self, class: &str, members: &[ObjectId]) -> Result<()> {
        self.moving_places(members, |runtime| {
            for id in members {
                if runtime.in_population(class, id) {
                    runtime.remove_member(id)?;
                }
            }

            Ok(())
        })
    }

    fn remove_member(&mut self, id: &ObjectId) -> Result<()> {
        let properties: Vec<String> = self.state.object(id).map_or_else(Vec::new, |data| {
            data.properties
                .keys()
                .filter(|name| name.as_str() != "id")
                .cloned()
                .collect()
        });

        for property in properties.iter().rev() {
            if self.state.property(id, property).is_some() {
                self.delete_property(id, property)?;
            }
        }

        self.remove_instance_object(id)
    }

    fn population_member<'v>(
        &self,
        class: &str,
        instance: Option<&'v Value>,
    ) -> Option<&'v ObjectId> {
        let Some(Value::Object(id)) = instance else {
            return None;
        };

        self.in_population(class, id).then_some(id)
    }

    fn in_population(&self, class: &str, id: &ObjectId) -> bool {
        self.state
            .class(class)
            .is_some_and(|data| data.instances.contains(id))
    }

    fn delete_property(&mut self, id: &ObjectId, property: &str) -> Result<()> {
        self.remove_property(id, property);

        let key = NodeKey::property(id, property);
        self.remove_node(&key);
        self.cascade_removal(&key)
    }

    fn remove_instance_object(&mut self, id: &ObjectId) -> Result<()> {
        self.delete_object(id)?;

        let key = NodeKey::object(id);
        self.remove_node(&key);

        if self.state.has_variable(id.as_str()) {
            self.remove_variable(id.as_str());
        }

        self.cascade_removal(&key)
    }

    /// Removes a class-level rule and the values it produced.
    fn delete_declaration(&mut self, class: &str, property: &str) -> Result<Value> {
        let key = DeclarationKey::property(class, property);

        let Some(data) = self.state.class(class).cloned() else {
            return Err(Error::not_defined(class));
        };

        let Some(declaration) = data.declarations.get(&key) else {
            return Ok(Value::Bool(false));
        };

        let instances: Vec<ObjectId> = self
            .instances_for_class(class)
            .into_iter()
            .filter(|instance| !self.property_rule_is_overridden(class, instance, property))
            .collect();

        self.update_class(class, |updated| {
            updated.declarations.shift_remove(&key);
        });

        for instance in instances {
            let node = NodeKey::property(&instance, property);
            self.remove_node(&node);

            if self.state.property(&instance, property).is_some() {
                self.assign_property(&instance, property, Value::Null);
            }
            self.propagate_change(Fact::Removed(&node), true)?;
        }
        self.queue_class_rules(class, [&declaration.statement])?;

        Ok(Value::Bool(true))
    }

    /// Removes an instance, refusing while it still carries properties.
    fn delete_object(&mut self, id: &ObjectId) -> Result<()> {
        let Some(data) = self.state.object(id).cloned() else {
            return Ok(());
        };

        let remaining = data
            .properties
            .iter()
            .filter(|(name, _)| name.as_str() != "id")
            .count();

        if remaining > 0 {
            return Err(Error::type_error(format!("Cannot delete object '{id}'")));
        }

        let data_class = data.class.clone();

        if let Some(class_name) = &data_class {
            self.update_class(class_name, |class| {
                class.instances.retain(|instance| instance != id);
            });
        }

        self.retire_events(id);
        self.remove_object(id);

        if let Some(class_name) = data_class {
            self.propagate_population(&class_name, Fact::Removed(&NodeKey::object(id)))?;
        }

        Ok(())
    }
}

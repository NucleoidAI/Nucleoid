use std::sync::Arc;

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::holder::{Base, Holder, objects_in};
use super::members::member_at;
use super::observe::Subject;
use super::region::Marks;
use super::slot::Place;
use super::text::{MAX_SEGMENTS, Names};
use crate::error::Result;
use crate::graph::{NodeKey, ShapeKey};
use crate::lang::ast::lexer::spells_name;
use crate::lang::ast::{Expr, Function, literal};
use crate::value::{ObjectId, Value};

fn property_of(object: Expr, name: String) -> Expr {
    let object = Box::new(object);
    if spells_name(&name) {
        return Expr::Member {
            object,
            property: name,
        };
    }
    Expr::Index {
        object,
        index: Box::new(Expr::String(name)),
    }
}

impl Query<'_> {
    pub(super) fn note_path(&mut self, id: &ObjectId, path: Id<Subject>) -> Result<()> {
        if self.is_called(id.as_str()) || self.is_plain(id) {
            return Ok(());
        }
        let subject = self.subjects.get(path)?;
        let is_path = match &*subject.expression {
            Expr::ObjectRef(_) | Expr::ClassRef(_) | Expr::This => false,
            Expr::Identifier(name) => !self.envs.get(subject.env)?.scope.has(name),
            _ => true,
        };
        if is_path {
            self.paths.entry(id.clone()).or_default().insert(path);
        }
        Ok(())
    }

    pub(super) fn value_named(&mut self, value: &Value, names: &mut Names<'_>) -> Result<Expr> {
        match value {
            Value::Object(id) => self.object_named(id, names),
            Value::List(items) => {
                let mut members = Vec::with_capacity(items.len());
                for item in items {
                    members.push(self.deeper(|query| query.value_named(item, names))?);
                }
                Ok(Expr::List(members))
            }
            Value::Function(function) => Ok(self.function_named(function, names)),
            other => Ok(literal::constant(other)),
        }
    }

    fn function_named(&mut self, function: &Arc<Function>, names: &mut Names<'_>) -> Expr {
        let Some(name) = &function.name else {
            return Expr::Function(function.clone());
        };
        let is_marked = names.marks.has(&NodeKey::function(name));
        names.is_lost |= is_marked || !self.is_defined(function);
        Expr::Identifier(name.clone())
    }

    pub(super) fn object_named(&mut self, id: &ObjectId, names: &mut Names<'_>) -> Result<Expr> {
        let path = if self.is_plain(id) {
            self.held_name(id, names)?
        } else {
            match self.own_name(id, names.marks) {
                Some(name) => Some(name),
                None => self.noted_name(id, names)?,
            }
        };
        names.is_lost |= path.is_none();
        Ok(path.unwrap_or_else(|| Expr::Identifier(id.to_string())))
    }

    pub(super) fn local_named(
        &mut self,
        name: &str,
        value: &Value,
        marks: &Marks,
    ) -> Result<Option<Expr>> {
        self.hold_locals()?;
        let outer = self.envs.get(self.inside)?.scope.retrieve(name);
        let is_outer = outer.is_some_and(|outer| outer.same_value(value));
        if !is_outer || !matches!(value, Value::List(_)) || !self.holders.names.contains(name) {
            return Ok(None);
        }
        for (object, _) in objects_in(value) {
            if self.is_plain(&object) && self.placed_chain(&object, marks)?.is_none() {
                return Ok(Some(Expr::Identifier(name.to_owned())));
            }
        }
        Ok(None)
    }

    fn placed_chain(&mut self, id: &ObjectId, marks: &Marks) -> Result<Option<Vec<Holder>>> {
        let known = self.chain_of(id, |held| self.holders.places.get(held));
        if known.is_none() {
            self.look_for(id)?;
        }
        let places = &self.holders.places;
        let chain = self.chain_of(id, |held| {
            places.get(held).filter(|place| place.is_still(marks))
        });
        Ok(chain.map(|chain| chain.into_iter().cloned().collect()))
    }

    fn held_name(&mut self, id: &ObjectId, names: &mut Names<'_>) -> Result<Option<Expr>> {
        self.hold_locals()?;
        let chain = match self.placed_chain(id, names.marks)? {
            Some(chain) => chain,
            None => match self.local_chain(id, names.marks) {
                Some(chain) => chain,
                None => return Ok(None),
            },
        };
        self.record
            .reads
            .extend(chain.iter().filter_map(|holder| holder.key().cloned()));
        let mut path = None;
        for holder in chain.into_iter().rev() {
            let mut place = match (holder.base, path) {
                (Base::Local(name), _) => Expr::Identifier(name),
                (Base::Fact(slot), path) => match (slot.place, path) {
                    (Place::Variable(name), _) => Expr::Identifier(name),
                    (Place::Property { name, .. }, Some(object)) => property_of(object, name),
                    (Place::Property { owner, name }, None) => {
                        property_of(self.object_named(&owner, names)?, name)
                    }
                },
            };
            for position in holder.positions {
                place = member_at(place, position);
            }
            path = Some(place);
        }
        Ok(path)
    }

    fn local_chain(&self, id: &ObjectId, marks: &Marks) -> Option<Vec<Holder>> {
        let chain = self.chain_of(id, |held| {
            let holder = self.holders.holder_of(held);
            holder.filter(|holder| holder.is_still(marks))
        })?;
        Some(chain.into_iter().cloned().collect())
    }

    pub(super) fn own_name(&mut self, id: &ObjectId, marks: &Marks) -> Option<Expr> {
        if !id.is_anonymous() {
            let slot = NodeKey::object(id);
            let owners = slot.owners().filter(|owner| !owner.is_class());
            let owners = owners.map(|owner| ShapeKey::rules_of(&owner));
            self.record.shapes.extend(owners);
            self.record.shapes.insert(ShapeKey::rules_of(&slot));
        }
        if let Some(path) = self.path_name(id, marks) {
            return Some(path);
        }
        let member = self.member_name(id, marks)?;
        self.record.shapes.insert(ShapeKey::place_of(id));
        Some(member)
    }

    fn noted_name(&mut self, id: &ObjectId, names: &mut Names<'_>) -> Result<Option<Expr>> {
        let is_open = !names.naming.contains(id);
        let known = self.paths.get(id).filter(|_| is_open);
        for position in 0..known.map_or(0, IndexSet::len) {
            let paths = self.paths.get(id);
            let Some(path) = paths.and_then(|paths| paths.get_index(position)).copied() else {
                break;
            };
            let seen = self.observe(path)?;
            if !names.marks.has_any(&self.movable(&seen.reads)) {
                names.naming.push(id.clone());
                let closed = self.closed_subject(path, names);
                names.naming.pop();
                return closed.map(Some);
            }
        }
        Ok(self.holder_name(id, names.marks))
    }

    fn holder_name(&mut self, id: &ObjectId, marks: &Marks) -> Option<Expr> {
        let mut variables = self.runtime.state.variables();
        let (name, _) = variables.find(|(name, value)| {
            matches!(value, Value::Object(held) if held == id)
                && !marks.has(&NodeKey::variable(*name))
        })?;
        let name = name.to_owned();
        self.record.reads.insert(NodeKey::variable(name.as_str()));
        Some(Expr::Identifier(name))
    }

    fn member_name(&self, id: &ObjectId, marks: &Marks) -> Option<Expr> {
        let state = &self.runtime.state;
        let class = state.object(id)?.class.as_deref();
        let class = class.and_then(|name| state.class(name))?;
        if marks.has(&NodeKey::class(&class.name)) && self.may_shrink() {
            return None;
        }
        let mut members = class.instances.iter();
        let position = members.rposition(|member| member == id)?;
        Some(member_at(Expr::Identifier(class.name.clone()), position))
    }

    fn path_name(&self, id: &ObjectId, marks: &Marks) -> Option<Expr> {
        let mut segments = id.as_str().split('.');
        let root = segments.next()?;
        if !self.is_called(root) {
            return None;
        }
        if id.as_str().matches('.').count() > MAX_SEGMENTS {
            return Some(Expr::Identifier(id.to_string()));
        }
        let mut reached = ObjectId::named(root);
        let mut path = Expr::Identifier(root.to_owned());
        for segment in segments {
            let next = ObjectId::nested(&reached, segment);
            let holds = match self.runtime.state.property(&reached, segment) {
                Some(Value::Object(held)) => *held == next,
                Some(_) => false,
                None => self.runtime.is_newborn(&NodeKey::object(&next)),
            };
            if !holds || marks.has(&NodeKey::property(&reached, segment)) {
                return None;
            }
            path = Expr::Member {
                object: Box::new(path),
                property: segment.to_owned(),
            };
            reached = next;
        }
        Some(path)
    }
}

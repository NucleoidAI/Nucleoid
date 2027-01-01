use std::mem;

use indexmap::IndexSet;

use super::Query;
use super::answers::asks;
use super::arena::Id;
use super::env::Env;
use super::footprint::{Footprint, Walk};
use super::form::Form;
use super::held::{Held, Picked};
use crate::error::Result;
use crate::graph::{NodeKey, ShapeKey};
use crate::lang::ast::array::original_query;
use crate::lang::ast::object::EntryPart;
use crate::lang::ast::{BinaryOp, Expr, FunctionBody, ObjectEntry, TemplatePart};
use crate::nuc::object::ID;
use crate::state::State;
use crate::value::{Newcomers, ObjectId, Value};

#[derive(Debug, Default, Clone)]
pub(super) struct Whole {
    pub keys: IndexSet<NodeKey>,
    pub has_untracked: bool,
    pub is_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Extent {
    Names,
    Keyed,
    Own,
    Everything,
    Contents,
}

#[derive(Debug, Clone, PartialEq)]
enum Side {
    Nothing,
    Known(Expr, Id<Env>),
    Property(String),
    Anything,
}

#[derive(Debug, Clone, PartialEq)]
struct WholeRead {
    sides: Vec<Side>,
    extent: Extent,
    is_silent: bool,
    is_tracked: bool,
}

#[derive(Debug, Default)]
pub(super) struct Wholes {
    mentioned: Vec<(Expr, Id<Env>)>,
    reads: Vec<WholeRead>,
}

#[derive(Debug, Default)]
pub(super) struct Contents {
    pub has_untracked: bool,
    pub held: Held,
    properties: Option<IndexSet<String>>,
}

#[derive(Debug, Default, Clone)]
struct Reached {
    objects: IndexSet<ObjectId>,
    has_record: bool,
    is_open: bool,
}

#[derive(Debug, Default)]
struct Parts {
    objects: IndexSet<ObjectId>,
    has_gap: bool,
}

impl Extent {
    #[must_use]
    fn goes_deep(self) -> bool {
        matches!(self, Extent::Everything | Extent::Contents)
    }
}

impl Whole {
    pub(super) fn absorb(&mut self, other: &Whole) {
        self.keys.extend(other.keys.iter().cloned());
        self.has_untracked |= other.has_untracked;
        self.is_open |= other.is_open;
    }
}

impl Reached {
    fn absorb(&mut self, other: Reached) {
        self.objects.extend(other.objects);
        self.has_record |= other.has_record;
        self.is_open |= other.is_open;
    }
}

impl Footprint {
    fn property_names(&self) -> IndexSet<String> {
        let keys = self.keys.iter().filter_map(NodeKey::property_name);
        let hops = self.hops.iter().map(|hop| hop.property.as_str());
        let names = self.names.iter().map(String::as_str);
        keys.chain(hops).chain(names).map(str::to_owned).collect()
    }
}

impl Side {
    fn behind(expression: &Expr) -> Self {
        let mut base = expression;
        while let Expr::Index { object, .. } = base {
            base = object;
        }
        match base {
            Expr::Member { property, .. } => Side::Property(property.clone()),
            other if is_scalar(other) => Side::Nothing,
            _ => Side::Anything,
        }
    }
}

fn is_scalar(expression: &Expr) -> bool {
    match expression {
        Expr::List(items) => !items.is_empty() && items.iter().all(is_scalar),
        Expr::Unary { .. }
        | Expr::Binary { .. }
        | Expr::Quantified { .. }
        | Expr::Template(_)
        | Expr::Interpolated(_) => true,
        Expr::Null => false,
        other => Form::of(other) == Form::Constant,
    }
}

fn parts_of(state: &State, value: &Value, extent: Extent, newcomers: Newcomers) -> Parts {
    let mut parts = Parts::default();
    let mut pending = vec![value];
    while let Some(part) = pending.pop() {
        match part {
            Value::Object(object) => {
                let is_first = parts.objects.insert(object.clone());
                if is_first && extent.goes_deep() && newcomers.own(object.as_str()) {
                    let made = state.object(object).into_iter();
                    let held = made.flat_map(|made| made.properties.values());
                    pending.extend(held.filter(|held| !held.is_nullish()));
                }
            }
            Value::Null | Value::Undefined => parts.has_gap = true,
            Value::Class(name) if extent.goes_deep() => {
                let instances = state.class(name).into_iter();
                parts
                    .objects
                    .extend(instances.flat_map(|class| class.instances.iter().cloned()));
            }
            Value::List(items) if extent.goes_deep() => {
                parts.has_gap |= items.is_empty();
                pending.extend(items.iter().rev());
            }
            _ => {}
        }
    }
    parts
}

impl Walk {
    fn side_of(&mut self, expression: &Expr) -> Side {
        if is_scalar(expression) {
            Side::Nothing
        } else if self.is_unknown(expression) {
            Side::behind(expression)
        } else {
            Side::Known(expression.clone(), self.frame.env)
        }
    }

    fn takes(&mut self, sides: Vec<Side>, extent: Extent, is_tracked: bool) {
        let read = WholeRead {
            sides,
            extent,
            is_silent: self.is_silent || !is_tracked,
            is_tracked,
        };
        if !read.sides.contains(&Side::Nothing) && !self.wholes.reads.contains(&read) {
            self.wholes.reads.push(read);
        }
    }

    pub(super) fn mention(&mut self, expression: &Expr) {
        let mention = (expression.clone(), self.frame.env);
        if !self.wholes.mentioned.contains(&mention) {
            self.wholes.mentioned.push(mention);
        }
    }

    pub(super) fn takes_whole(&mut self, object: &Expr, extent: Extent, is_tracked: bool) {
        if self.is_own(object) || asks(object) {
            return;
        }
        let side = self.side_of(object);
        let is_item = matches!(object, Expr::Index { .. }) && !matches!(side, Side::Known(..));
        let extent = if is_item { Extent::Everything } else { extent };
        self.takes(vec![side], extent, is_tracked);
    }

    fn compares(&mut self, compared: &[&Expr]) {
        if compared.iter().any(|side| asks(side)) {
            return;
        }
        let sides = compared.iter().map(|side| self.side_of(side)).collect();
        self.takes(sides, Extent::Contents, false);
    }

    pub(super) fn compares_each(&mut self, value: &Expr) {
        self.takes(vec![Side::behind(value)], Extent::Contents, false);
    }

    pub(super) fn takes_parts(&mut self, expression: &Expr) {
        match expression {
            Expr::Interpolated(parts) => {
                for part in parts {
                    if let TemplatePart::Expression(shown) = part {
                        self.takes_whole(shown, Extent::Everything, true);
                    }
                }
            }
            Expr::SpreadObject(entries) => {
                for entry in entries {
                    if let ObjectEntry::Spread(source) = entry {
                        self.takes_whole(source, Extent::Own, true);
                    }
                }
            }
            Expr::Binary {
                operator: BinaryOp::In | BinaryOp::NotIn,
                left,
                right,
            } => self.compares(&[left, right]),
            _ => {}
        }
    }

    pub(super) fn takes_call(&mut self, callee: &Expr, arguments: &[Expr]) {
        let Expr::Member { object, property } = callee else {
            return;
        };
        let anything = vec![Side::Anything];
        match (original_query(property, arguments.len()), arguments) {
            ("includes" | "contains" | "indexOf" | "lastIndexOf", [wanted, ..]) => {
                self.compares(&[object, wanted]);
            }
            ("distinct" | "mode", []) => self.compares(&[object]),
            ("clusters", [Expr::Function(links), ..]) if links.takes_two_arguments() => {}
            ("distinct" | "mode" | "clusters", [Expr::Function(key), ..]) => match &key.body {
                FunctionBody::Expression(value) => self.compares_each(value),
                FunctionBody::Block(_) => self.takes(anything, Extent::Contents, false),
            },
            ("distinct" | "mode" | "clusters", [_, ..]) => {
                self.takes(anything, Extent::Contents, false);
            }
            _ => {
                if let Some(extent) = extent_of_entries(object, property) {
                    for argument in arguments {
                        self.takes_whole(argument, extent, true);
                    }
                }
            }
        }
    }
}

fn extent_of_entries(object: &Expr, property: &str) -> Option<Extent> {
    if !matches!(object, Expr::Identifier(name) if name == "Object") {
        return None;
    }
    let part = EntryPart::from_name(property)?;
    Some(if part == EntryPart::Name {
        Extent::Names
    } else {
        Extent::Own
    })
}

impl Query<'_> {
    pub(super) fn found_in(&mut self, mut walk: Walk) -> Result<Footprint> {
        let mut picked = Picked::default();
        loop {
            self.take_wholes(&mut walk)?;
            let functions = self.held_behind(&walk.found, &mut picked);
            if functions.is_empty() {
                return Ok(walk.found);
            }
            for function in functions {
                self.walk_body(&function, &mut walk)?;
            }
        }
    }

    fn take_wholes(&mut self, walk: &mut Walk) -> Result<()> {
        let reads = mem::take(&mut walk.wholes.reads);
        let mut sides = reads.iter().flat_map(|read| &read.sides);
        let mentioned = if sides.all(|side| matches!(side, Side::Known(..))) {
            Reached::default()
        } else {
            self.mentioned_in(walk)?
        };
        for read in reads {
            let Some(reached) = self.reached_by(&read, &mentioned)? else {
                continue;
            };
            walk.found.is_quiet |= read.is_silent;
            walk.found.whole.has_untracked |= !read.is_tracked;
            self.add_whole(reached, read.extent, &mut walk.found.whole)?;
        }
        Ok(())
    }

    #[must_use]
    pub(super) fn with_whole(&mut self, mut found: Footprint) -> Footprint {
        let whole = mem::take(&mut found.whole);
        found.keys.extend(whole.keys);
        let asks_for_rules = found.keys.contains(&NodeKey::structure());
        let state = &self.runtime.state;
        if whole.is_open || asks_for_rules {
            let properties = self.contents.properties.get_or_insert_with(|| {
                let objects = state.objects();
                let names = objects.flat_map(|(_, object)| object.properties.keys());
                names.cloned().collect()
            });
            found.names.extend(properties.iter().cloned());
        }
        if asks_for_rules {
            let variables = state.variables().map(|(name, _)| NodeKey::variable(name));
            found
                .keys
                .extend(variables.filter(|key| self.is_movable(key)));
        }
        found
    }

    fn mentioned_in(&mut self, walk: &Walk) -> Result<Reached> {
        let mut mentioned = Reached::default();
        for (expression, env) in &walk.wholes.mentioned {
            mentioned.absorb(self.value_of(expression, *env, Extent::Everything)?);
        }
        let names = walk.found.property_names();
        self.behind_objects(mentioned, |name| names.contains(name))
    }

    fn reached_by(&mut self, read: &WholeRead, mentioned: &Reached) -> Result<Option<Reached>> {
        let mut all = Reached::default();
        for side in &read.sides {
            let reached = match side {
                Side::Nothing => return Ok(None),
                Side::Known(expression, env) => self.value_of(expression, *env, read.extent)?,
                Side::Property(property) => self.values_of(property, read.extent, mentioned),
                Side::Anything => mentioned.clone(),
            };
            if reached.objects.is_empty() && !reached.is_open {
                return Ok(None);
            }
            all.absorb(reached);
        }
        let is_read =
            read.extent != Extent::Contents || all.has_record || self.share_an_id(&all.objects);
        Ok(is_read.then_some(all))
    }

    fn share_an_id(&mut self, objects: &IndexSet<ObjectId>) -> bool {
        let state = &self.runtime.state;
        let mut ids = Vec::with_capacity(objects.len());
        for object in objects {
            if let Some(instance) = state.object(object).filter(|held| held.class.is_some()) {
                let place = NodeKey::property(object, ID);
                self.record.shapes.insert(ShapeKey::value_of(&place));
                ids.push(
                    instance
                        .properties
                        .get(ID)
                        .cloned()
                        .unwrap_or(Value::Undefined),
                );
            }
        }
        let count = ids.len();
        self.runtime.distinct_values(ids).len() < count
    }

    fn value_of(&mut self, expression: &Expr, env: Id<Env>, extent: Extent) -> Result<Reached> {
        let newcomers = self.newcomers;
        let seen = self.observing(env, |runtime, scope| {
            let value = runtime.evaluate(expression, scope)?;
            Ok(parts_of(&runtime.state, &value, extent, newcomers))
        })?;
        let mut reached = Reached::default();
        let is_movable = !self.movable(&seen.reads).is_empty();
        self.reach(seen.outcome.unwrap_or_default(), is_movable, &mut reached);
        Ok(reached)
    }

    fn values_of(&self, property: &str, extent: Extent, owners: &Reached) -> Reached {
        let mut reached = Reached {
            is_open: owners.is_open,
            ..Reached::default()
        };
        for owner in &owners.objects {
            self.reach_through(owner, extent, |name| name == property, &mut reached);
        }
        reached
    }

    fn behind_objects(
        &mut self,
        mut reached: Reached,
        follows: impl Fn(&str) -> bool,
    ) -> Result<Reached> {
        let mut position = 0;
        while let Some(owner) = reached.objects.get_index(position).cloned() {
            position += 1;
            self.runtime.spend_step()?;
            self.reach_through(&owner, Extent::Everything, &follows, &mut reached);
        }
        Ok(reached)
    }

    fn reach_through(
        &self,
        owner: &ObjectId,
        extent: Extent,
        follows: impl Fn(&str) -> bool,
        reached: &mut Reached,
    ) {
        let state = &self.runtime.state;
        let properties = state.object(owner).into_iter();
        let properties = properties.flat_map(|object| &object.properties);
        for (name, value) in properties.filter(|(name, _)| follows(name)) {
            let parts = parts_of(state, value, extent, self.newcomers);
            if parts.has_gap || !parts.objects.is_empty() {
                let is_movable = self.is_movable(&NodeKey::property(owner, name));
                self.reach(parts, is_movable, reached);
            }
        }
    }

    fn reach(&self, parts: Parts, is_movable: bool, reached: &mut Reached) {
        reached.is_open |= is_movable && (parts.has_gap || !parts.objects.is_empty());
        for object in parts.objects {
            reached.has_record |= self.newcomers.own(object.as_str()) || self.is_plain(&object);
            reached.objects.insert(object);
        }
    }

    fn add_whole(&mut self, reached: Reached, extent: Extent, whole: &mut Whole) -> Result<()> {
        let reached = match extent {
            Extent::Names | Extent::Keyed | Extent::Own => reached,
            Extent::Everything | Extent::Contents => self.behind_objects(reached, |_| true)?,
        };
        if reached.is_open {
            whole.is_open |= extent != Extent::Names;
            whole.keys.insert(NodeKey::properties_of(None));
        }
        let state = &self.runtime.state;
        for owner in &reached.objects {
            if extent != Extent::Keyed {
                whole.keys.insert(NodeKey::properties_of(Some(owner)));
                self.record.shapes.insert(ShapeKey::Entries(owner.clone()));
            }
            if extent == Extent::Names {
                continue;
            }
            let properties = state.object(owner).into_iter();
            let names = properties.flat_map(|object| object.properties.keys());
            let keys = names.map(|name| NodeKey::property(owner, name));
            whole.keys.extend(keys.filter(|key| self.is_movable(key)));
        }
        Ok(())
    }
}

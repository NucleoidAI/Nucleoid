use std::collections::{HashMap, HashSet};
use std::slice;
use std::sync::Arc;

use indexmap::IndexSet;

use super::Query;
use super::arena::Id;
use super::footprint::Footprint;
use super::formula::Leaf;
use super::observe::Subject;
use super::slot::{Place, Slot};
use super::writers::Reach;
use crate::error::Result;
use crate::graph::{NodeKey, ShapeKey};
use crate::nuc::Nuc;
use crate::value::ObjectId;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Spot {
    Key(NodeKey),
    Named(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Back {
    ThroughRules,
    ThroughEverything,
}

#[derive(Debug, Default)]
struct Spots {
    keys: HashSet<NodeKey>,
    names: HashSet<String>,
}

#[derive(Debug, Default)]
pub(super) struct Region {
    spots: Spots,
    readers: HashMap<Spot, Vec<Spot>>,
}

#[derive(Debug, Default)]
struct Grounds {
    seeds: Vec<Spot>,
    behind: Spots,
}

#[derive(Debug, Default)]
pub(super) struct Marks {
    pub serial: usize,
    spots: Spots,
    grounds: Arc<Grounds>,
}

impl Spots {
    #[must_use]
    fn has(&self, spot: &Spot) -> bool {
        match spot {
            Spot::Key(key) => self.keys.contains(key),
            Spot::Named(property) => self.names.contains(property),
        }
    }

    #[must_use]
    fn insert(&mut self, spot: Spot) -> bool {
        match spot {
            Spot::Key(key) => self.keys.insert(key),
            Spot::Named(property) => self.names.insert(property),
        }
    }

    #[must_use]
    fn has_name_of(&self, key: &NodeKey) -> bool {
        key.property_name()
            .is_some_and(|property| self.names.contains(property))
    }

    #[must_use]
    fn cover(&self, key: &NodeKey) -> bool {
        self.keys.contains(key) || self.has_name_of(key)
    }
}

impl Region {
    #[must_use]
    pub(super) fn has_admitted(&self, key: &NodeKey) -> bool {
        self.spots.keys.contains(key)
    }
}

impl Marks {
    #[must_use]
    pub(super) fn has(&self, key: &NodeKey) -> bool {
        self.spots.cover(key)
    }

    #[must_use]
    pub(super) fn has_any<'k>(&self, keys: impl IntoIterator<Item = &'k NodeKey>) -> bool {
        keys.into_iter().any(|key| self.has(key))
    }

    #[must_use]
    pub(super) fn may_set(&self, key: &NodeKey) -> bool {
        self.grounds.behind.keys.contains(key) || self.spots.has_name_of(key)
    }

    #[must_use]
    pub(super) fn may_state(&self, key: &NodeKey) -> bool {
        self.grounds.behind.cover(key)
    }

    #[must_use]
    pub(super) fn has_name(&self, property: &str) -> bool {
        self.spots.names.contains(property)
    }

    fn spread(&mut self, mut pending: Vec<Spot>, region: &Region, unless: Option<&Spot>) {
        while let Some(spot) = pending.pop() {
            let readers = region.readers.get(&spot);
            if self.spots.insert(spot) {
                let unmarked = readers
                    .into_iter()
                    .flatten()
                    .filter(|reader| Some(*reader) != unless && !self.spots.has(reader));
                pending.extend(unmarked.cloned());
            }
        }
    }

    #[must_use]
    pub(super) fn beside(&self, latch: &Spot, region: &Region) -> Self {
        let mut aside = Marks {
            serial: self.serial,
            grounds: self.grounds.clone(),
            ..Marks::default()
        };
        aside.spread(self.grounds.seeds.clone(), region, Some(latch));
        aside
    }
}

impl Query<'_> {
    pub(super) fn admit<'k>(&mut self, keys: impl IntoIterator<Item = &'k NodeKey>) -> Result<()> {
        self.admit_spots(keys.into_iter().cloned().map(Spot::Key))
    }

    pub(super) fn admit_reads(&mut self, statement: &NodeKey) -> Result<()> {
        let read = self.behind_spot(Spot::Key(statement.clone()), Back::ThroughRules)?;
        let receivers = read.hops.iter().flat_map(|hop| &hop.receiver);
        let keys = read.keys.iter().chain(receivers).cloned().map(Spot::Key);
        self.admit_spots(keys.chain(read.names.iter().cloned().map(Spot::Named)))
    }

    fn admit_spots(&mut self, spots: impl IntoIterator<Item = Spot>) -> Result<()> {
        let mut pending: Vec<Spot> = spots
            .into_iter()
            .filter(|spot| !self.region.spots.has(spot))
            .collect();
        if pending.is_empty() {
            return Ok(());
        }
        self.forget_asides();
        let mut reached = Vec::new();
        while let Some(spot) = pending.pop() {
            if !self.region.spots.insert(spot.clone()) {
                continue;
            }
            if let Spot::Key(key) = &spot {
                let slot = Slot::at(key);
                for rival in self.rivals_of(&slot)?.iter() {
                    let dependencies = self.dependencies(&rival.key)?;
                    pending.extend(dependencies.iter().cloned().map(Spot::Key));
                }
            }
            for feeder in self.feeders(&spot)? {
                self.region
                    .readers
                    .entry(feeder.clone())
                    .or_default()
                    .push(spot.clone());
                if self
                    .context
                    .as_ref()
                    .is_some_and(|context| context.marks.spots.has(&feeder))
                {
                    reached.push(spot.clone());
                }
                if !self.region.spots.has(&feeder) {
                    pending.push(feeder);
                }
            }
        }
        if let Some(context) = &mut self.context {
            context.marks.spread(reached, &self.region, None);
        }
        Ok(())
    }

    fn feeders(&mut self, spot: &Spot) -> Result<IndexSet<Spot>> {
        let key = match spot {
            Spot::Key(key) => key.clone(),
            Spot::Named(property) => return self.feeders_of_name(property),
        };
        let dependencies = self.dependencies(&key)?;
        let mut feeders: IndexSet<Spot> = dependencies.iter().cloned().map(Spot::Key).collect();
        if self.runtime.graph.asks_ways(&key) {
            let ground = self.ground_of(&key)?;
            feeders.extend(ground.names.iter().cloned().map(Spot::Named));
        }
        let place = Slot::at(&key);
        feeders.extend(self.absences_of(&place).map(Spot::Key));
        if let Some((owner, property)) = key.as_str().rsplit_once('.') {
            feeders.insert(Spot::Named(property.to_owned()));
            let owner = NodeKey::object(&ObjectId::named(owner));
            feeders.extend(self.dependencies(&owner)?.iter().cloned().map(Spot::Key));
            self.record.shapes.insert(ShapeKey::rules_of(&owner));
        }
        for (writer, reach) in self.writers_of(&place)?.iter() {
            if *reach == Reach::Now {
                let writer = self.writers.get(*writer)?.key.clone();
                feeders.extend(self.dependencies(&writer)?.iter().cloned().map(Spot::Key));
            }
        }
        feeders.swap_remove(spot);
        Ok(feeders)
    }

    fn feeders_of_name(&mut self, property: &str) -> Result<IndexSet<Spot>> {
        let mut feeders = IndexSet::new();
        for writer in self.writers_through(property) {
            let writer = self.writers.get(writer)?.clone();
            for (receiver, written) in &writer.paths {
                if written == property {
                    let (_, reads) = self.receiver_of(&writer, receiver)?;
                    feeders.extend(reads.into_iter().map(Spot::Key));
                }
            }
        }
        Ok(feeders)
    }

    pub(super) fn marks_of(&mut self, listed: &IndexSet<Id<Leaf>>) -> Result<Marks> {
        let mut grounds = Grounds::default();
        for leaf in listed {
            let behind = self.reach_behind(*leaf, Back::ThroughEverything)?;
            let facts = behind.keys.iter().filter(|key| !key.is_class());
            grounds.seeds.extend(facts.clone().cloned().map(Spot::Key));
            grounds.behind.keys.extend(facts.cloned());
            let names = behind.names.iter().cloned();
            grounds.seeds.extend(names.clone().map(Spot::Named));
            grounds.behind.names.extend(names);
            self.work.spend_steps(behind.keys.len())?;
        }
        if !grounds.seeds.is_empty() {
            grounds.seeds.push(Spot::Key(NodeKey::structure()));
        }
        self.marked += 1;
        let mut marks = Marks {
            serial: self.marked,
            ..Marks::default()
        };
        marks.spread(grounds.seeds.clone(), &self.region, None);
        marks.grounds = Arc::new(grounds);
        Ok(marks)
    }

    pub(super) fn reach_behind(&mut self, leaf: Id<Leaf>, back: Back) -> Result<Arc<Footprint>> {
        if let Some(reach) = self.behind.get(&(leaf, back)) {
            return Ok(reach.clone());
        }
        let known = self.leaves.get(leaf)?;
        let reach = if let Some(slot) = &known.slot {
            Footprint::at(slot.key.clone())
        } else {
            let (subject, ask, reads) = (known.subject, known.ask.clone(), known.reads.clone());
            let mut grounds = self.grounds_of(subject, &reads)?;
            if let Some((whole, _)) = self.outcome_of(subject, &ask)? {
                let seen = self.observe(whole)?;
                grounds.absorb(&self.grounds_of(whole, &self.movable(&seen.reads))?);
            }
            grounds
        };
        let mut reach = self.follow_back(reach, back)?;
        let mut added = Vec::new();
        for key in &reach.keys {
            added.extend(key.absence());
            if let Some(owner) = self.owner_without(&Slot::at(key)) {
                added.extend([Some(owner), None].map(NodeKey::properties_of));
            }
        }
        reach.keys.extend(added);
        let reach = Arc::new(reach);
        self.behind.insert((leaf, back), reach.clone());
        Ok(reach)
    }

    pub(super) fn absences_of(&self, slot: &Slot) -> impl Iterator<Item = NodeKey> {
        let owner = self.owner_without(slot);
        let absences = owner.map(|owner| [Some(owner), None].map(NodeKey::absent_from));
        absences.into_iter().flatten()
    }

    fn owner_without<'s>(&self, slot: &'s Slot) -> Option<&'s ObjectId> {
        let Place::Property { owner, name } = &slot.place else {
            return None;
        };
        let object = self.runtime.state.object(owner)?;
        (!object.properties.contains_key(name)).then_some(owner)
    }

    pub(super) fn grounds_of(
        &mut self,
        subject: Id<Subject>,
        reads: &IndexSet<NodeKey>,
    ) -> Result<Footprint> {
        let subject = self.subjects.get(subject)?;
        let expression = subject.expression.clone();
        let env = subject.env;
        let mut grounds = self.footprint_of(&expression, env)?;
        grounds.keys.extend(reads.iter().cloned());
        Ok(grounds)
    }

    pub(super) fn follow_back(&mut self, reach: Footprint, back: Back) -> Result<Footprint> {
        let mut reach = self.with_whole(reach);
        let (mut keys, mut hops, mut names) = (0, 0, 0);
        loop {
            let behind = if let Some(key) = reach.keys.get_index(keys).cloned() {
                keys += 1;
                self.behind_spot(Spot::Key(key), back)?
            } else if let Some(hop) = reach.hops.get(hops) {
                hops += 1;
                reach.names.insert(hop.property.clone());
                continue;
            } else if let Some(name) = reach.names.get_index(names).cloned() {
                names += 1;
                self.behind_spot(Spot::Named(name), back)?
            } else {
                break;
            };
            reach.absorb(&behind);
        }
        Ok(reach)
    }

    pub(super) fn behind_spot(&mut self, spot: Spot, back: Back) -> Result<Arc<Footprint>> {
        let entry = (spot, back);
        if let Some(reach) = self.behind_spots.get(&entry) {
            return Ok(reach.clone());
        }
        let reach = match &entry.0 {
            Spot::Key(key) => self.behind_key(key, back)?,
            Spot::Named(property) => self.behind_name(property, back)?,
        };
        let reach = Arc::new(self.with_whole(reach));
        self.behind_spots.insert(entry, reach.clone());
        Ok(reach)
    }

    fn behind_name(&mut self, property: &str, back: Back) -> Result<Footprint> {
        self.record.shapes.insert(ShapeKey::rules_named(property));
        let assigners = self.runtime.graph.assigners();
        let mut keys: IndexSet<NodeKey> = assigners.ruled(property).cloned().collect();
        if back == Back::ThroughEverything {
            for writer in self.writers_through(property) {
                keys.insert(self.writers.get(writer)?.key.clone());
            }
        }
        let mut reach = Footprint::default();
        for key in keys {
            reach.absorb(&self.behind_key(&key, back)?);
        }
        Ok(reach)
    }

    fn behind_key(&mut self, key: &NodeKey, back: Back) -> Result<Footprint> {
        let mut reach = Footprint::default();
        let slot = Slot::at(key);
        reach.absorb(&self.footprint_of_node(key)?);
        if let Some((owner, _)) = key.as_str().rsplit_once('.') {
            let owner = NodeKey::object(&ObjectId::named(owner));
            if self.is_ruled(&owner) {
                reach.absorb(&self.footprint_of_node(&owner)?);
            }
        }
        if back == Back::ThroughEverything {
            for (writer, _) in self.writers_of(&slot)?.iter() {
                let writer = self.writers.get(*writer)?.key.clone();
                reach.absorb(&self.footprint_of_node(&writer)?);
            }
        }
        Ok(reach)
    }

    pub(super) fn footprint_of_node(&mut self, key: &NodeKey) -> Result<Footprint> {
        let is_asking = self.runtime.graph.asks_ways(key);
        let dependencies = if is_asking {
            Arc::default()
        } else {
            self.filed_dependencies(key)
        };
        let Some(node) = self.runtime.graph.retrieve(key) else {
            return Ok(Footprint::default());
        };
        let instance = node.instance.clone();
        let statement = node.node.clone();
        let env = self.rule_env(key, instance.as_ref());
        let is_ruled = is_asking || !dependencies.is_empty();
        let mut found = match statement {
            Some(Nuc::Variable(variable)) if is_ruled => self.footprint_of(&variable.value, env)?,
            Some(Nuc::Property(property)) if is_ruled => self.footprint_of(&property.value, env)?,
            Some(Nuc::If(standing)) => {
                let mut found = self.footprint_of(&standing.condition, env)?;
                found.absorb(&self.footprint_of_statements(&standing.consequent, env)?);
                if let Some(alternate) = &standing.alternate {
                    let alternate = slice::from_ref(&**alternate);
                    found.absorb(&self.footprint_of_statements(alternate, env)?);
                }
                found
            }
            Some(Nuc::Block(block)) => self.footprint_of_statements(&block.statements, env)?,
            Some(Nuc::When(event)) => {
                let mut found = self.footprint_of(&event.prepared, env)?;
                found.absorb(&self.footprint_of_statements(&event.body, env)?);
                found
            }
            _ => Footprint::default(),
        };
        found.keys.extend(dependencies.iter().cloned());
        Ok(found)
    }
}

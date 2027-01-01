mod absence;
mod agree;
mod answers;
mod arena;
mod bits;
mod bodies;
mod children;
mod combine;
mod compare;
mod condition;
mod contest;
mod context;
mod effects;
mod env;
mod follow;
mod footprint;
mod form;
mod formula;
mod free;
mod goal;
mod held;
mod holder;
mod implication;
mod inquiry;
mod lack;
mod latch;
mod members;
mod naming;
mod notice;
mod nullish;
mod observe;
mod onward;
mod pack;
mod reduce;
mod region;
mod returned;
mod rivals;
mod rules;
mod settle;
mod slot;
mod source;
mod table;
mod target;
mod telling;
mod test;
mod text;
mod tried;
mod way;
mod whole;
mod witness;
mod work;
mod writers;

use std::collections::{HashMap, HashSet};
use std::mem;
use std::sync::Arc;

use indexmap::IndexSet;

use crate::error::Result;
use crate::graph::{NodeKey, ShapeKey};
use crate::lang::ast::Expr;
use crate::lang::evaluation::Observed;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::{Newcomers, ObjectId, Value};
use answers::Nulls;
use arena::{Arena, Id, Interner};
use condition::Condition;
use context::Context;
use effects::Effects;
use env::{Env, Reader};
use footprint::Footprint;
use formula::{Formula, Leaf, Part};
use goal::{Goal, State, Step};
use holder::Holders;
use lack::Lacks;
use latch::Asides;
use members::Members;
use observe::{Seen, Subject};
use reduce::Reducer;
use region::{Back, Region, Spot};
use rivals::Rivals;
use settle::Settled;
use target::Targets;
use test::{Ask, Check, Judgement, Test};
use tried::Tried;
use whole::Contents;
use work::{Work, check_ways};
use writers::{Calls, Reaching, Writer};

pub(crate) use inquiry::Inquiries;

#[derive(Debug, Default)]
struct Record {
    reads: IndexSet<NodeKey>,
    shapes: IndexSet<ShapeKey>,
    names: Vec<ObjectId>,
}

#[derive(Debug)]
struct Query<'a> {
    runtime: &'a mut Runtime,
    envs: Arena<Env>,
    subjects: Arena<Subject>,
    formulas: Arena<Formula>,
    leaves: Arena<Leaf>,
    leaves_by_reads: HashMap<(Reader, Vec<NodeKey>), Vec<Id<Leaf>>>,
    targets: Targets,
    parts: Interner<Part>,
    lacks: Lacks,
    steps: Arena<Step>,
    goals: Arena<Goal>,
    writers: Arena<Writer>,
    goals_of: HashMap<NodeKey, Vec<Id<Goal>>>,
    slots: HashMap<NodeKey, Id<Subject>>,
    paths: HashMap<ObjectId, IndexSet<Id<Subject>>>,
    holders: Holders,
    contents: Contents,
    members: HashMap<Id<Subject>, Option<Members>>,
    rule_envs: HashMap<NodeKey, Id<Env>>,
    function_envs: HashMap<Id<Env>, Id<Env>>,
    openings: HashMap<Id<Leaf>, Id<Formula>>,
    opened_goals: HashMap<Id<Leaf>, Id<Goal>>,
    guards: HashMap<(Id<Leaf>, NodeKey), Option<Id<Formula>>>,
    guarded: HashMap<(Id<Step>, NodeKey), Id<Step>>,
    context: Option<Box<Context>>,
    tried: Tried,
    admitted: HashSet<Id<Part>>,
    excluding: HashMap<(Id<Leaf>, Id<Leaf>), bool>,
    implying: HashMap<(Id<Leaf>, Id<Leaf>), bool>,
    behind: HashMap<(Id<Leaf>, Back), Arc<Footprint>>,
    behind_spots: HashMap<(Spot, Back), Arc<Footprint>>,
    region: Region,
    marked: usize,
    asides: Asides,
    latch: Option<NodeKey>,
    dependencies: HashMap<NodeKey, Arc<IndexSet<NodeKey>>>,
    written: HashMap<NodeKey, Option<Id<Writer>>>,
    writers_of: HashMap<NodeKey, Reaching>,
    rivals: Rivals,
    agreeing: HashMap<(NodeKey, NodeKey), Vec<(Test, bool)>>,
    calls: Option<Calls>,
    grounds: HashMap<NodeKey, Arc<Footprint>>,
    nulls: Nulls,
    replaceable: HashSet<NodeKey>,
    own_names: IndexSet<NodeKey>,
    outside: Id<Env>,
    inside: Id<Env>,
    epoch: usize,
    era: usize,
    is_saturating: bool,
    is_offering: bool,
    is_rerun: bool,
    newcomers: Newcomers,
    work: Work,
    started: IndexSet<NodeKey>,
    record: Record,
}

pub(crate) fn list(runtime: &mut Runtime, goal: &Expr, scope: &mut Scope) -> Result<Value> {
    let Some(outer) = runtime.inquire()? else {
        return Ok(Value::Null);
    };
    let answered = runtime.unobserved(|runtime| answer(runtime, goal, scope));
    runtime.inquiries.resume(outer);
    let (ways, record) = answered?;
    record.replay(runtime);
    Ok(Value::List(
        ways?
            .into_iter()
            .map(|way| Value::List(way.into_iter().map(Value::String).collect()))
            .collect(),
    ))
}

type Answer = Result<Vec<Vec<String>>>;

fn answer(runtime: &mut Runtime, goal: &Expr, scope: &mut Scope) -> Result<(Answer, Record)> {
    let assertions = runtime.assertions.len();
    let assertions_run = runtime.assertions_run;
    let is_rerun = runtime.stack.is_draining();
    let recorded = runtime.transaction.take_recorded();
    let answered = runtime.hypothetically(
        scope,
        |runtime, scope| {
            let mut query = Query::new(runtime, is_rerun);
            let ways = query.ways_of(goal, scope);
            Ok((ways, query.record))
        },
        |_, answered| answered,
    );
    runtime.transaction.restore_recorded(recorded);
    let answered = answered?;
    runtime.assertions.truncate(assertions);
    runtime.assertions_run = assertions_run;
    Ok(answered)
}

impl Record {
    fn observe(&mut self, observed: &Observed) {
        self.shapes.extend(observed.shapes.iter().cloned());
        self.names.extend(observed.names.iter().cloned());
    }

    fn observe_definitions(&mut self, effects: &Effects) {
        let definitions = effects.through.iter().map(ShapeKey::rules_of);
        self.shapes.extend(definitions);
    }

    fn replay(self, runtime: &mut Runtime) {
        for key in self.reads.iter().filter(|key| !key.is_ground()) {
            runtime.track(key);
        }
        runtime.track_shape(&ShapeKey::asking());
        for shape in &self.shapes {
            runtime.track_shape(shape);
        }
        for object in &self.names {
            runtime.track_names(object);
        }
    }
}

impl<'a> Query<'a> {
    fn new(runtime: &'a mut Runtime, is_rerun: bool) -> Self {
        let mut envs = Arena::default();
        let outside = envs.add(Env::of_goal(Scope::new()));
        Query {
            runtime,
            envs,
            subjects: Arena::default(),
            formulas: Arena::default(),
            leaves: Arena::default(),
            leaves_by_reads: HashMap::new(),
            targets: Targets::default(),
            parts: Interner::default(),
            lacks: Lacks::default(),
            steps: Arena::default(),
            goals: Arena::default(),
            writers: Arena::default(),
            goals_of: HashMap::new(),
            slots: HashMap::new(),
            paths: HashMap::new(),
            holders: Holders::default(),
            contents: Contents::default(),
            members: HashMap::new(),
            rule_envs: HashMap::new(),
            function_envs: HashMap::new(),
            openings: HashMap::new(),
            opened_goals: HashMap::new(),
            guards: HashMap::new(),
            guarded: HashMap::new(),
            context: None,
            tried: Tried::default(),
            admitted: HashSet::new(),
            excluding: HashMap::new(),
            implying: HashMap::new(),
            behind: HashMap::new(),
            behind_spots: HashMap::new(),
            region: Region::default(),
            marked: 0,
            asides: Asides::default(),
            latch: None,
            dependencies: HashMap::new(),
            written: HashMap::new(),
            writers_of: HashMap::new(),
            rivals: Rivals::default(),
            agreeing: HashMap::new(),
            calls: None,
            grounds: HashMap::new(),
            nulls: Nulls::default(),
            replaceable: HashSet::new(),
            own_names: IndexSet::new(),
            outside,
            inside: outside,
            epoch: 0,
            era: 0,
            is_saturating: false,
            is_offering: false,
            is_rerun,
            newcomers: Newcomers::from_now(),
            work: Work::default(),
            started: IndexSet::new(),
            record: Record::default(),
        }
    }

    fn ways_of(&mut self, goal: &Expr, scope: &Scope) -> Result<Vec<Vec<String>>> {
        self.runtime.graph.assigners();
        let env = self.envs.add(Env::of_goal(scope.clone()));
        self.inside = env;
        let ask = Ask::new(Check::Truthy, false, Judgement::Strict);
        let effects = self.effects_in(goal);
        let is_assigning = effects.is_some();
        if let Some(effects) = &effects {
            self.effectful_calls();
            self.follow_readers(effects);
            let read = self.without_edges(|query| query.footprint_of_asked(goal, env))?;
            let names = effects.names.iter();
            self.own_names = names.filter(|name| !read.has(name)).cloned().collect();
        }
        self.contents.has_untracked = self.reads_untracked(goal, env)?;
        if self.holds_already(goal, env, &ask)? {
            self.follow_started(goal, env, is_assigning)?;
            return Ok(vec![Vec::new()]);
        }
        self.runtime.deleted.clear();
        self.effectful_calls();
        let subject = self.subject(goal.clone(), env);
        let formula = if self.disturbs_itself(goal, effects, env)? {
            self.as_written(subject, &ask)?
        } else {
            self.pursue(subject, &ask)?
        };
        let mut ways = self.search(formula)?;
        if ways.count() == 0 {
            self.offer_again()?;
            ways = self.search(formula)?;
        }
        check_ways(ways.count())?;
        self.follow_started(goal, env, is_assigning)?;
        self.observe_rules();
        Ok(ways.texts())
    }

    fn reads_untracked(&mut self, goal: &Expr, env: Id<Env>) -> Result<bool> {
        let reads = mem::take(&mut self.record.reads);
        let read = self.footprint_of(goal, env);
        self.record.reads = reads;
        Ok(read?.whole.has_untracked)
    }

    fn disturbs_itself(
        &mut self,
        goal: &Expr,
        effects: Option<Effects>,
        env: Id<Env>,
    ) -> Result<bool> {
        let Some(effects) = effects else {
            return Ok(false);
        };
        let read = self.footprint_of(goal, env)?;
        let read = self.follow_back(read, Back::ThroughEverything)?;
        Ok(self.disturbs(&effects, &read) || self.wakes(&effects))
    }

    fn follow_started(&mut self, goal: &Expr, env: Id<Env>, is_assigning: bool) -> Result<()> {
        if self.started.is_empty() {
            return Ok(());
        }
        let read = self.footprint_of(goal, env)?;
        let behind = self.follow_back(read, Back::ThroughEverything)?;
        for key in mem::take(&mut self.started) {
            if is_assigning && behind.has(&key) {
                self.record.reads.insert(key);
            } else {
                self.record.shapes.insert(ShapeKey::value_of(&key));
            }
        }
        Ok(())
    }

    fn observe_rules(&mut self) {
        let rules = self.record.reads.iter().map(ShapeKey::rules_of);
        self.record.shapes.extend(rules);
    }

    fn holds_already(&mut self, goal: &Expr, env: Id<Env>, ask: &Ask) -> Result<bool> {
        let deleted = mem::take(&mut self.runtime.deleted);
        let mut seen = self.observe_anew(goal, env)?;
        if seen.outcome.is_err() && self.expect_names() {
            seen = self.observe_anew(goal, env)?;
            if seen.outcome.is_ok() {
                return Ok(false);
            }
        }
        if seen.outcome.is_err() && self.defer_names(deleted, &seen) {
            seen = self.observe_anew(goal, env)?;
        }
        seen.outcome.as_ref().map_err(Clone::clone)?;
        self.meets(&seen, ask)
    }

    fn observe_anew(&mut self, goal: &Expr, env: Id<Env>) -> Result<Arc<Seen>> {
        let subject = self.subject(goal.clone(), env);
        self.observe(subject)
    }

    fn defer_names(&mut self, deleted: IndexSet<NodeKey>, seen: &Seen) -> bool {
        let known = self.runtime.deleted.len();
        self.runtime.deleted.extend(deleted);
        for key in &seen.reads {
            if self.is_rerun && self.is_unnamed(key) && self.runtime.waits_for_name(key) {
                self.runtime.deleted.insert(key.clone());
            }
        }
        self.runtime.deleted.len() > known
    }

    fn expect_names(&mut self) -> bool {
        let mut has_new = false;
        for name in self.assigned_names() {
            let state = &self.runtime.state;
            let is_defined =
                state.has_variable(&name) || state.has_class(&name) || state.has_function(&name);
            if !is_defined {
                has_new |= self.runtime.deleted.insert(NodeKey::variable(name));
            }
        }
        has_new
    }

    fn offer_again(&mut self) -> Result<()> {
        self.is_offering = true;
        self.tried = Tried::default();
        self.restart()
    }

    fn restart(&mut self) -> Result<()> {
        self.era += 1;
        for goal in self.goals.ids() {
            self.goals.get_mut(goal)?.state = State::Fresh;
        }
        Ok(())
    }

    fn search(&mut self, formula: Id<Formula>) -> Result<Reducer> {
        let branches = self.solve(formula)?;
        let settled = self.settle(formula, branches)?;
        let mut reducer = Reducer::default();
        for way in settled {
            if let Some(conditions) = self.stated(&way)? {
                self.reduce(&mut reducer, conditions)?;
            }
        }
        Ok(reducer)
    }

    fn stated(&mut self, way: &Settled) -> Result<Option<Vec<Condition>>> {
        let mut conditions = Vec::with_capacity(way.listed.len());
        for leaf in &way.listed {
            match self.conditions_of(*leaf, &way.marks)? {
                Some(stated) => conditions.extend(stated),
                None => return Ok(None),
            }
        }
        Ok(Some(conditions))
    }
}

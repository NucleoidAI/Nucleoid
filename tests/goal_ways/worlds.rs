use std::collections::BTreeSet;

use nucleoid::{Runtime, Value};

use super::{built, digest, run};

const FLAGS: &[&str] = &["false", "true"];
const NUMBERS: &[&str] = &["1", "4", "7"];

type Changes = Vec<(String, &'static str)>;

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        usize::try_from((mixed ^ (mixed >> 31)) % u64::try_from(limit).unwrap()).unwrap()
    }

    fn pick<'t, T>(&mut self, items: &'t [T]) -> &'t T {
        &items[self.below(items.len())]
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            items.swap(last, self.below(last + 1));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Plain,
    Unknown,
    Owned,
    Looping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Through {
    Derived,
    Everything,
}

#[derive(Debug, Clone)]
struct Fact {
    slot: &'static str,
    values: &'static [&'static str],
    now: &'static str,
}

#[derive(Debug, Clone)]
struct Rule {
    slot: String,
    source: String,
    reads: String,
    is_standing: bool,
}

#[derive(Debug, Clone)]
struct World {
    kind: Kind,
    facts: Vec<Fact>,
    rules: Vec<Rule>,
    goal: String,
}

#[derive(Debug, Default)]
struct Tally {
    ways: usize,
    met: usize,
    covered: usize,
    followed: usize,
}

fn atom(random: &mut Random, names: &[String]) -> String {
    let name = random.pick(names);
    if name == "x" || name == "y" {
        let other = if name == "x" { "y" } else { "x" };
        let limit = *random.pick(&["3", "5", "4", other]);
        let operator = random.pick(&[">", "<", ">=", "<=", "==", "!="]);
        format!("({name} {operator} {limit})")
    } else {
        name.clone()
    }
}

fn formula(random: &mut Random, kind: Kind, names: &[String], depth: usize) -> String {
    if depth == 0 {
        return atom(random, names);
    }
    let part = |random: &mut Random| {
        let shallower = random.below(depth);
        formula(random, kind, names, shallower)
    };
    let (first, second) = (part(random), part(random));
    match random.below(10) {
        0..=2 => format!("({first} and {second})"),
        3..=5 => format!("({first} or {second})"),
        6 | 7 => format!("(not {first})"),
        8 => format!("({} ? {first} : {second})", part(random)),
        _ if kind == Kind::Unknown => format!("({first} ?? {second})"),
        _ => format!("({first} == {second})"),
    }
}

impl World {
    fn new(kind: Kind, random: &mut Random) -> Self {
        let mut facts = Vec::new();
        let mut fact = |random: &mut Random, slot, values: &'static [&'static str]| {
            let is_unknown = kind == Kind::Unknown && random.below(4) == 0;
            let now = if is_unknown {
                "null"
            } else {
                *random.pick(values)
            };
            facts.push(Fact { slot, values, now });
        };
        for slot in ["a", "b", "c"] {
            fact(random, slot, FLAGS);
        }
        if kind == Kind::Owned {
            for slot in ["q1.v", "q2.v", "p.u"] {
                fact(random, slot, FLAGS);
            }
            fact(random, "p.r", &["q1", "q2"]);
        } else {
            for slot in ["x", "y"] {
                fact(random, slot, NUMBERS);
            }
        }
        let mut names: Vec<String> = facts.iter().map(|fact| fact.slot.to_owned()).collect();
        if kind == Kind::Owned {
            names.retain(|name| name != "p.r");
            names.extend(["p.r.v", "p.r.v", "(p.r == q2)"].map(str::to_owned));
        }
        let mut rules: Vec<Rule> = Vec::new();
        for index in 0..3 + random.below(3) {
            let is_standing = random.below(2) == 0;
            let is_owned = kind == Kind::Owned && random.below(2) == 0;
            let owner = if is_owned { "p." } else { "" };
            let slot = format!("{owner}{}{index}", if is_standing { "s" } else { "d" });
            if is_standing && kind == Kind::Looping {
                names.push(slot.clone());
            }
            let condition = formula(random, kind, &names, 2);
            let of_class = |text: &str| {
                if is_owned {
                    text.replace("p.", "$P.")
                } else {
                    text.to_owned()
                }
            };
            let (reads, source) = if is_standing {
                let value = match random.below(3) {
                    0 => formula(random, Kind::Plain, &names, 1),
                    _ => "true".to_owned(),
                };
                let otherwise = match random.below(4) {
                    0 if kind != Kind::Looping => format!("\nelse: {slot} = false"),
                    _ => String::new(),
                };
                let source = format!("if {condition}: {slot} = {value}{otherwise}");
                (format!("{condition} {value}"), source)
            } else {
                (condition.clone(), format!("{slot} = {condition}"))
            };
            if rules
                .iter()
                .any(|rule| rule.source.contains(&format!("if {condition}:")))
            {
                continue;
            }
            rules.push(Rule {
                source: of_class(&source),
                slot: slot.clone(),
                reads,
                is_standing,
            });
            names.extend([slot.clone(), slot]);
        }
        let goal = formula(random, kind, &names, 2);
        World {
            kind,
            facts,
            rules,
            goal,
        }
    }

    fn source(&self) -> String {
        let mut lines = Vec::new();
        if self.kind == Kind::Owned {
            lines.extend(
                ["class Q()", "class P()", "q1 = Q()", "q2 = Q()", "p = P()"].map(str::to_owned),
            );
        }
        lines.extend(
            self.facts
                .iter()
                .map(|fact| format!("{} = {}", fact.slot, fact.now)),
        );
        for rule in &self.rules {
            if rule.is_standing {
                lines.push(format!("{} = false", rule.slot));
            }
            lines.push(rule.source.clone());
        }
        lines.join("\n")
    }

    fn behind(&self, text: &str, through: Through, reached: &[&Runtime]) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut pending = vec![text.to_owned()];
        while let Some(text) = pending.pop() {
            for word in text.split(|letter: char| !(letter.is_alphanumeric() || letter == '.')) {
                if let Some(rule) = self.rules.iter().find(|rule| rule.slot == word) {
                    if rule.is_standing {
                        found.insert(rule.slot.clone());
                    }
                    let is_followed = !rule.is_standing || through == Through::Everything;
                    if is_followed && visited.insert(rule.slot.clone()) {
                        pending.push(rule.reads.clone());
                    }
                } else if let Some(property) = word.strip_prefix("p.r.") {
                    found.insert("p.r".to_owned());
                    for runtime in reached {
                        let mut asked = Runtime::clone(runtime);
                        if let Value::Object(object) = asked.run("p.r").unwrap() {
                            found.insert(format!("{object}.{property}"));
                        }
                    }
                } else if self.facts.iter().any(|fact| fact.slot == word) {
                    found.insert(word.to_owned());
                }
            }
        }
        found
    }

    fn changeable(&self, way: &[String], reached: &[&Runtime]) -> BTreeSet<String> {
        let mut slots = self.behind(&way.join(" "), Through::Everything, reached);
        slots.retain(|slot| !self.turns_in_a_circle(way, slot, reached));
        slots
    }

    fn turns_in_a_circle(&self, way: &[String], slot: &str, reached: &[&Runtime]) -> bool {
        let named = self.behind(&way.join(" "), Through::Derived, reached);
        if named.contains(slot) || self.facts.iter().any(|fact| fact.slot == slot) {
            return false;
        }
        let rests_on = |text: &str, slot: &str| {
            self.behind(text, Through::Everything, reached)
                .contains(slot)
        };
        way.iter()
            .filter(|condition| rests_on(condition, slot))
            .all(|condition| {
                self.behind(condition, Through::Derived, reached)
                    .iter()
                    .any(|read| rests_on(read, slot) && rests_on(slot, read))
            })
    }

    fn changes(&self, random: &mut Random, slots: &BTreeSet<String>) -> Changes {
        let mut changes = Vec::new();
        for slot in slots {
            let fact = self.facts.iter().find(|fact| fact.slot == slot);
            let value = *random.pick(fact.map_or(FLAGS, |fact| fact.values));
            if fact.is_none_or(|fact| fact.now != value) && random.below(4) > 0 {
                changes.push((slot.clone(), value));
            }
        }
        random.shuffle(&mut changes);
        changes
    }
}

fn holds(runtime: &Runtime, text: &str) -> bool {
    let is_asked_as_written = text.ends_with("==null");
    let source = if is_asked_as_written {
        text.to_owned()
    } else {
        format!("judged = {text}\njudged")
    };
    runtime.clone().run(&source).unwrap().truthy()
}

fn changed(runtime: &Runtime, changes: &Changes) -> Runtime {
    let mut after = runtime.clone();
    for (slot, value) in changes {
        after.run(&format!("{slot} = {value}")).unwrap();
    }
    after
}

fn listed(runtime: &mut Runtime, source: &str) -> Vec<Vec<String>> {
    serde_json::from_value(run(runtime, source)).unwrap()
}

fn meets(runtime: &Runtime, way: &[String]) -> bool {
    way.iter().all(|condition| holds(runtime, condition))
}

fn check_sound(
    world: &World,
    before: &Runtime,
    ways: &[Vec<String>],
    random: &mut Random,
) -> usize {
    let moved: Vec<Runtime> = world
        .facts
        .iter()
        .filter(|fact| fact.slot == "p.r")
        .flat_map(|fact| fact.values)
        .map(|value| changed(before, &vec![("p.r".to_owned(), *value)]))
        .collect();
    let elsewhere: Vec<&Runtime> = moved.iter().collect();
    let mut met = 0;
    for way in ways {
        let slots = world.changeable(way, &elsewhere);
        for _ in 0..24 {
            let changes = world.changes(random, &slots);
            let after = changed(before, &changes);
            let allowed = world.changeable(way, &[before, &after]);
            if !changes.iter().all(|(slot, _)| allowed.contains(slot)) || !meets(&after, way) {
                continue;
            }
            met += 1;
            assert!(
                holds(&after, &world.goal),
                "{way:?} after {changes:?}\n{}\n{}",
                world.source(),
                world.goal
            );
        }
    }
    met
}

fn check_complete(
    world: &World,
    before: &Runtime,
    ways: &[Vec<String>],
    random: &mut Random,
) -> usize {
    let slots: BTreeSet<String> = world
        .facts
        .iter()
        .filter(|fact| fact.slot != "p.r")
        .map(|fact| fact.slot.to_owned())
        .collect();
    let concluded: Vec<&str> = world.rules.iter().map(|rule| rule.slot.as_str()).collect();
    let concluded = format!("[{}]", concluded.join(", "));
    let mut covered = 0;
    for _ in 0..24 {
        let changes = world.changes(random, &slots);
        let after = changed(before, &changes);
        let mut fresh = world.clone();
        for fact in &mut fresh.facts {
            if let Some((_, value)) = changes.iter().find(|(slot, _)| slot == fact.slot) {
                fact.now = value;
            }
        }
        let backwards: Changes = changes.iter().rev().cloned().collect();
        let mut reordered = changes.clone();
        random.shuffle(&mut reordered);
        let others = [
            changed(before, &backwards),
            changed(before, &reordered),
            built(&fresh.source()),
        ];
        let left = |state: &Runtime| run(&mut state.clone(), &concluded);
        let is_settled = others.iter().all(|other| left(other) == left(&after));
        if !is_settled || !holds(&after, &world.goal) {
            continue;
        }
        covered += 1;
        assert!(
            ways.iter().any(|way| meets(&after, way)),
            "{ways:?} after {changes:?}\n{}\n{}",
            world.source(),
            world.goal
        );
    }
    covered
}

fn check_followed(world: &World, random: &mut Random) -> usize {
    let query = format!("({}) |> ways", world.goal);
    let mut runtime = built(&format!("{}\nneeds = {query}", world.source()));
    let slots: BTreeSet<String> = world
        .facts
        .iter()
        .map(|fact| fact.slot.to_owned())
        .collect();
    let mut followed = 0;
    for _ in 0..3 {
        for (slot, value) in world.changes(random, &slots) {
            runtime.run(&format!("{slot} = {value}")).unwrap();
            let stored = listed(&mut runtime, "needs");
            let fresh = listed(&mut runtime.clone(), &query);
            assert_eq!(
                stored,
                fresh,
                "{slot} = {value}\n{}\n{query}",
                world.source()
            );
            followed += 1;
        }
        let rule = random.pick(&world.rules);
        runtime.run(&rule.source).unwrap();
    }
    followed
}

fn check_worlds(kind: Kind, seeds: std::ops::Range<u64>) -> Tally {
    let mut tally = Tally::default();
    for seed in seeds {
        let mut random = Random(seed);
        let world = World::new(kind, &mut random);
        let mut before = built(&world.source());
        let trace = digest(&before);
        let ways = listed(&mut before, &format!("({}) |> ways", world.goal));
        assert_eq!(digest(&before), trace, "{}\n{}", world.source(), world.goal);
        let is_met = ways == [Vec::<String>::new()];
        assert_eq!(
            is_met,
            holds(&before, &world.goal),
            "{}\n{}",
            world.source(),
            world.goal
        );
        for (place, way) in ways.iter().enumerate() {
            let others = ways.iter().enumerate().filter(|(other, _)| *other != place);
            for (_, other) in others {
                assert!(
                    !other.iter().all(|condition| way.contains(condition)),
                    "{ways:?}"
                );
            }
        }
        if !is_met {
            tally.ways += ways.len();
            tally.met += check_sound(&world, &before, &ways, &mut random);
            if matches!(kind, Kind::Plain | Kind::Owned) {
                tally.covered += check_complete(&world, &before, &ways, &mut random);
            }
        }
        tally.followed += check_followed(&world, &mut random);
    }
    tally
}

#[test]
fn meeting_a_way_reaches_the_goal_and_every_state_that_holds_meets_one() {
    let tally = check_worlds(Kind::Plain, 0..120);
    assert!(
        tally.ways > 60 && tally.met > 300 && tally.covered > 200,
        "{tally:?}"
    );
}

#[test]
fn ways_through_references_and_class_rules_reach_the_goal() {
    let tally = check_worlds(Kind::Owned, 0..120);
    assert!(
        tally.ways > 60 && tally.met > 300 && tally.covered > 200,
        "{tally:?}"
    );
}

#[test]
fn ways_from_unknown_facts_reach_the_goal() {
    let tally = check_worlds(Kind::Unknown, 0..120);
    assert!(
        tally.ways > 60 && tally.met > 300 && tally.followed > 500,
        "{tally:?}"
    );
}

#[test]
fn ways_through_statements_that_read_each_other_reach_the_goal() {
    let tally = check_worlds(Kind::Looping, 0..120);
    assert!(
        tally.ways > 60 && tally.met > 300 && tally.followed > 500,
        "{tally:?}"
    );
}

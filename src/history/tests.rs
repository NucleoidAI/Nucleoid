use super::*;

const PARTS: [&str; 5] = [
    "a",
    "é",
    "xy",
    "a longer part of a text, with an 語 in it",
    "",
];

struct Generator(u64);

impl Generator {
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound
    }

    fn number(&mut self) -> Value {
        number(self.below(5))
    }
}

fn number(value: usize) -> Value {
    Value::Number(f64::from(u32::try_from(value).unwrap()))
}

fn list(items: &[Value]) -> Value {
    Value::List(items.to_vec())
}

fn text(text: &str) -> Value {
    Value::String(text.to_string())
}

fn length(value: &Value) -> usize {
    match value {
        Value::List(items) => items.len(),
        Value::String(text) => text.len(),
        _ => 0,
    }
}

fn most_steps(value: &Value) -> usize {
    match value {
        Value::List(items) => items.len() / 2,
        other => length(other) / 64,
    }
}

fn retained(history: &History) -> usize {
    history
        .versions
        .iter()
        .map(|version| match version {
            Version::Whole(value) => length(value),
            Version::Sealed(value) => length(value),
            Version::Items(step) => inserted(&step.splice),
            Version::Text(step) => inserted(&step.splice),
        })
        .sum()
}

fn inserted<T: Clone>(splice: &Splice<T>) -> usize {
    Splice::rebuild(&[], [splice].into_iter()).len()
}

fn walked(history: &History, index: usize) -> usize {
    history.versions[..=index]
        .iter()
        .rev()
        .take_while(|version| version.whole().is_none())
        .count()
}

struct Recorded {
    history: History,
    versions: Vec<Value>,
}

impl Recorded {
    fn new(first: Value) -> Self {
        let mut history = History::default();
        history.push(None, &first);
        Recorded {
            history,
            versions: vec![first],
        }
    }

    fn current(&self) -> &Value {
        self.versions.last().unwrap()
    }

    fn items(&self) -> Vec<Value> {
        match self.current() {
            Value::List(items) => items.clone(),
            other => vec![other.clone()],
        }
    }

    fn replace(&mut self, value: Value) {
        if self.current().same_value(&value) {
            return;
        }
        self.history.push(self.versions.last(), &value);
        self.versions.push(value);
    }

    fn splice(&mut self, splice: Splice<Value>) {
        if splice.is_empty() {
            return;
        }
        if let Value::List(mut items) = self.current().clone() {
            self.history.splice(&mut items, splice);
            self.versions.push(Value::List(items));
        }
    }

    fn check(&self, change: &str) {
        let last = self.versions.len() - 1;
        assert_eq!(self.history.len(), self.versions.len(), "{change}");
        for (index, version) in self.versions.iter().enumerate() {
            let read = self.history.get(VersionSelector::Index(index)).unwrap();
            assert!(read.same_value(version), "{change} {index}: {read:?}");
            assert!(
                walked(&self.history, index) <= most_steps(version),
                "{change} {index}"
            );
        }
        for (selector, index) in [
            (VersionSelector::First, Some(0)),
            (VersionSelector::Last, Some(last)),
            (VersionSelector::Previous, last.checked_sub(1)),
            (VersionSelector::Index(last + 1), None),
        ] {
            let read = self.history.get(selector);
            assert_eq!(
                read.is_some(),
                index.is_some(),
                "{change} {selector:?} {read:?}"
            );
            if let (Some(read), Some(index)) = (read, index) {
                assert!(read.same_value(&self.versions[index]), "{change}");
            }
        }
    }
}

fn change_list(recorded: &mut Recorded, generator: &mut Generator) -> &'static str {
    let mut items = recorded.items();
    let length = items.len();
    match generator.below(12) {
        0..=2 => {
            let added = (0..=generator.below(3)).map(|_| generator.number());
            recorded.splice(Splice::append(length, added.collect()));
            "push"
        }
        3 => {
            recorded.splice(Splice::remove_last(length));
            "pop"
        }
        4 => {
            recorded.splice(Splice::remove_first(length));
            "shift"
        }
        5 => {
            items.insert(0, generator.number());
            recorded.replace(Value::List(items));
            "add at the front"
        }
        6 => {
            items.insert(generator.below(length + 1), generator.number());
            recorded.replace(Value::List(items));
            "add anywhere"
        }
        7 => {
            items.sort_by(|left, right| left.to_number().total_cmp(&right.to_number()));
            recorded.replace(Value::List(items));
            "sort"
        }
        8 => {
            let kept = items.split_off(generator.below(length + 1));
            recorded.replace(Value::List(kept));
            "drop some at the front"
        }
        9 => {
            recorded.replace(generator.number());
            "number"
        }
        10 => {
            recorded.history.seal();
            "seal"
        }
        _ => {
            let shorter = generator.below(recorded.versions.len()) + 1;
            let tail = recorded.history.split_off(shorter);
            assert_eq!(tail.is_some(), shorter < recorded.versions.len());
            match tail {
                Some(tail) if generator.below(2) == 0 => recorded.history.join(tail),
                _ => recorded.versions.truncate(shorter),
            }
            "take back"
        }
    }
}

#[test]
fn every_version_of_a_list_reads_like_a_whole_copy() {
    let mut generator = Generator(53);
    for _ in 0..300 {
        let first: Vec<Value> = (0..generator.below(5))
            .map(|_| generator.number())
            .collect();
        let mut recorded = Recorded::new(list(&first));
        for _ in 0..30 {
            let change = change_list(&mut recorded, &mut generator);
            recorded.check(change);
        }
    }
}

fn change_text(recorded: &mut Recorded, generator: &mut Generator) -> &'static str {
    let Value::String(current) = recorded.current().clone() else {
        panic!("not a text");
    };
    let part = PARTS[generator.below(PARTS.len())];
    let cut = current
        .char_indices()
        .map(|(at, _)| at)
        .nth(generator.below(4))
        .unwrap_or(0);
    let after = match generator.below(7) {
        0..=2 => current + part,
        3 => part.to_string() + &current,
        4 => current[cut..].to_string(),
        5 => current[..cut].to_string(),
        _ => {
            recorded.history.seal();
            current
        }
    };
    recorded.replace(Value::String(after));
    part
}

#[test]
fn every_version_of_a_text_reads_like_a_whole_copy() {
    let mut generator = Generator(54);
    for _ in 0..200 {
        let mut recorded = Recorded::new(text(PARTS[generator.below(PARTS.len())]));
        for _ in 0..40 {
            let change = change_text(&mut recorded, &mut generator);
            recorded.check(change);
        }
    }
}

fn put_tails_back(
    first: &Value,
    change: impl Fn(&mut Recorded, &mut Generator) -> &'static str,
) -> usize {
    let mut generator = Generator(57);
    let mut elsewhere = 0;
    for _ in 0..1_500 {
        let mut recorded = Recorded::new(first.clone());
        for _ in 0..generator.below(12) + 2 {
            change(&mut recorded, &mut generator);
        }
        let length = generator.below(recorded.versions.len()) + 1;
        let tail = recorded.history.split_off(length);
        let versions = recorded.versions.split_off(length);
        for _ in 0..generator.below(4) {
            change(&mut recorded, &mut generator);
        }
        if let Some(tail) = tail {
            elsewhere += usize::from(recorded.versions.len() != length);
            recorded.history.join(tail);
            recorded.versions.extend(versions);
        }
        recorded.check("put back");
        let change = change(&mut recorded, &mut generator);
        recorded.check(change);
    }
    elsewhere
}

#[test]
fn a_tail_keeps_its_versions_wherever_it_is_put_back() {
    let numbers: Vec<Value> = (0..8).map(number).collect();
    assert!(put_tails_back(&list(&numbers), change_list) > 500);
    assert!(put_tails_back(&text(&PARTS.concat().repeat(4)), change_text) > 500);
}

#[test]
fn a_tail_that_is_put_back_in_its_place_costs_nothing() {
    let mut recorded = Recorded::new(list(&[]));
    for size in 1..=200 {
        recorded.splice(Splice::append(size - 1, vec![number(size)]));
        let before = retained(&recorded.history);
        let tail = recorded.history.split_off(size).unwrap();
        recorded.history.join(tail);
        assert_eq!(retained(&recorded.history), before, "{size}");
    }
    recorded.check("put back");
}

#[test]
fn a_history_ends_with_the_value_of_its_last_version_alone() {
    let mut recorded = Recorded::new(text("é"));
    assert!(!History::default().ends_with(recorded.current()));
    let mut steps = 0;
    for part in PARTS.repeat(8) {
        let before = recorded.current().clone();
        let Value::String(current) = before.clone() else {
            panic!("not a text");
        };
        let after = current + part;
        recorded.replace(text(&after));
        assert!(recorded.history.ends_with(&text(&after)), "{part}");
        assert!(!recorded.history.ends_with(&text(&(after + "!"))));
        assert_eq!(recorded.history.ends_with(&before), part.is_empty());
        steps += usize::from(recorded.history.ends_with_step());
    }
    assert!(steps > 10, "{steps}");
    recorded.history.seal();
    assert!(recorded.history.ends_with(recorded.current()));
    assert!(!recorded.history.ends_with(&number(1)));

    let mut recorded = Recorded::new(list(&[]));
    for size in 1..=40 {
        recorded.splice(Splice::append(size - 1, vec![number(size)]));
        assert!(recorded.history.ends_with(recorded.current()), "{size}");
        assert!(!recorded.history.ends_with(&text("é")), "{size}");
        for index in 0..size {
            let mut items = recorded.items();
            items[index] = number(0);
            assert!(!recorded.history.ends_with(&list(&items)), "{size}");
        }
    }
}

#[test]
fn a_history_tells_signed_zeros_apart_and_takes_nan_for_nan() {
    let [zero, negative, nan] = [0.0, -0.0, f64::NAN].map(Value::Number);
    let mut recorded = Recorded::new(list(&[number(1), number(2), number(3)]));
    recorded.splice(Splice::append(3, vec![zero.clone(), nan.clone()]));
    assert!(recorded.history.ends_with_step());
    let ending = |zero: Value| {
        let start = [number(1), number(2), number(3)];
        list(&[start.as_slice(), &[zero, nan.clone()]].concat())
    };
    assert!(recorded.history.ends_with(&ending(zero)));
    assert!(!recorded.history.ends_with(&ending(negative)));
}

#[test]
fn a_list_that_grows_one_by_one_retains_fewer_than_three_items_for_each_of_its_own() {
    let mut recorded = Recorded::new(list(&[]));
    for size in 1..=600 {
        recorded.splice(Splice::append(size - 1, vec![number(size)]));
        assert!(retained(&recorded.history) < 3 * size, "{size}");
    }
    recorded.check("push");

    let mut replaced = Recorded::new(list(&[]));
    for size in 1..=600 {
        let grown = [replaced.items().as_slice(), &[number(size)]].concat();
        replaced.replace(Value::List(grown));
    }
    assert_eq!(retained(&replaced.history), retained(&recorded.history));
}

#[test]
fn retained_items_are_bounded_by_the_added_ones_and_two_for_each_version() {
    let mut generator = Generator(55);
    for size in [0, 1, 7, 100, 400] {
        let first: Vec<Value> = (0..size).map(number).collect();
        let mut recorded = Recorded::new(list(&first));
        let mut added = size;
        for _ in 0..900 {
            let length = recorded.items().len();
            match generator.below(3) {
                0 => {
                    let count = generator.below(2) + 1;
                    added += count;
                    recorded.splice(Splice::append(length, vec![number(7); count]));
                }
                1 => recorded.splice(Splice::remove_first(length)),
                _ => recorded.splice(Splice::remove_last(length)),
            }
            assert!(retained(&recorded.history) <= added + 2 * recorded.history.len());
        }
        recorded.check("ends");
    }
}

#[test]
fn retained_bytes_are_bounded_by_the_added_ones_and_sixty_four_for_each_version() {
    let mut generator = Generator(56);
    let mut recorded = Recorded::new(text(""));
    let mut bytes = 0;
    for _ in 0..1_500 {
        let Value::String(current) = recorded.current().clone() else {
            panic!("not a text");
        };
        let part = ["é", "ab", "a line of a report\n"][generator.below(3)];
        let after = if generator.below(3) == 0 {
            part.to_string() + &current
        } else {
            current + part
        };
        bytes += part.len();
        recorded.replace(Value::String(after));
        assert!(retained(&recorded.history) <= bytes + 64 * recorded.history.len());
    }
    recorded.check("text");
}

#[test]
fn a_sealed_version_is_kept_whole_and_so_is_the_next_one() {
    let mut recorded = Recorded::new(list(&[number(1), number(2), number(3), number(4)]));
    recorded.splice(Splice::append(4, vec![number(5)]));
    assert!(recorded.history.ends_with_step());
    assert!(!recorded.history.is_sealed());

    recorded.history.seal();
    assert!(recorded.history.is_sealed());
    recorded.check("seal");

    let changed = list(&[number(1), number(2), number(3), number(4), number(9)]);
    recorded.replace(changed);
    assert!(!recorded.history.ends_with_step());
    assert!(!recorded.history.is_sealed());
    recorded.check("replace");
    assert_eq!(retained(&recorded.history), 4 + 5 + 5);
}

#[test]
fn a_version_is_as_small_as_a_value_and_prints_its_values() {
    assert_eq!(size_of::<Version>(), size_of::<Value>());

    let mut recorded = Recorded::new(list(&[number(1), number(2)]));
    recorded.splice(Splice::append(2, vec![number(3)]));
    recorded.splice(Splice::remove_first(3));
    assert_eq!(
        format!("{:?}", recorded.history),
        format!("History {{ values: {:?} }}", recorded.versions)
    );
}

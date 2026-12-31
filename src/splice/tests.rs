use super::*;

struct Generator(u64);

impl Generator {
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound
    }
}

fn sequences<T: Copy>(alphabet: &[T], longest: usize) -> Vec<Vec<T>> {
    let mut found = vec![Vec::new()];
    let mut last = found.clone();
    for _ in 0..longest {
        last = last
            .iter()
            .flat_map(|items: &Vec<T>| {
                alphabet
                    .iter()
                    .map(move |item| [items.as_slice(), &[*item]].concat())
            })
            .collect();
        found.extend(last.iter().cloned());
    }
    found
}

fn shared_start(before: &[u8], after: &[u8]) -> usize {
    (0..=before.len().min(after.len()))
        .rfind(|kept| before[..*kept] == after[..*kept])
        .unwrap()
}

fn shared_end(before: &[u8], after: &[u8]) -> usize {
    (0..=before.len().min(after.len()))
        .rfind(|kept| before[before.len() - kept..] == after[after.len() - kept..])
        .unwrap()
}

#[test]
fn a_difference_keeps_the_longest_shared_start_or_end() {
    let lists = sequences(&[1_u8, 2, 3], 4);
    let mut kept = 0;
    for before in &lists {
        for after in lists.iter().filter(|after| *after != before) {
            let longest = shared_start(before, after).max(shared_end(before, after));
            let Some(splice) = Splice::between(before, after, u8::eq) else {
                assert_eq!(longest, 0, "{before:?} {after:?}");
                continue;
            };
            assert_eq!(
                splice.inserted.len(),
                after.len() - longest,
                "{before:?} {after:?}"
            );
            assert_eq!(
                Splice::rebuild(before, [&splice].into_iter()),
                *after,
                "{before:?} {splice:?}"
            );
            let mut changed = before.clone();
            splice.apply(&mut changed);
            assert_eq!(changed, *after, "{before:?}");
            kept += 1;
        }
    }
    assert!(kept > 5_000, "{kept}");
}

#[test]
fn a_text_difference_needs_one_text_to_start_or_end_the_other() {
    let texts: Vec<String> = sequences(&['a', 'b', 'é'], 4)
        .into_iter()
        .map(String::from_iter)
        .collect();
    for before in &texts {
        for after in texts.iter().filter(|after| *after != before) {
            let (short, long) = if before.len() < after.len() {
                (before, after)
            } else {
                (after, before)
            };
            let related = long.starts_with(short.as_str()) || long.ends_with(short.as_str());
            let splice = Splice::between_texts(before, after);
            assert_eq!(
                splice.is_some(),
                related && !short.is_empty(),
                "{before:?} {after:?}"
            );
            if let Some(splice) = splice {
                assert_eq!(
                    splice.inserted.len(),
                    after.len() - short.len(),
                    "{before:?} {after:?}"
                );
                assert_eq!(
                    Splice::rebuild(before.as_bytes(), [&splice].into_iter()),
                    after.as_bytes(),
                    "{before:?} {after:?}"
                );
            }
        }
    }
}

fn check_comparison(whole: &[usize], splices: &[Splice<usize>], items: &[usize]) {
    let compare = |other: &[usize]| {
        Splice::rebuilds_to(whole, splices.iter(), other, |part, start| part == start)
    };
    assert!(compare(items), "{whole:?} {splices:?}");
    let longer = [items, &[300]].concat();
    assert!(!compare(&longer), "{whole:?} {splices:?}");
    for index in 0..items.len() {
        assert!(!compare(&items[..index]), "{whole:?} {splices:?} {index}");
        let mut other = items.to_vec();
        other[index] = 300;
        assert!(!compare(&other), "{whole:?} {splices:?} {index}");
    }
}

#[test]
fn a_chain_of_differences_rebuilds_what_applying_each_one_gives() {
    let mut generator = Generator(292);
    for _ in 0..2_000 {
        let whole: Vec<usize> = (0..generator.below(6)).collect();
        let mut items = whole.clone();
        let mut splices = Vec::new();
        for step in 0..generator.below(12) {
            let splice = match generator.below(5) {
                0 | 1 => Splice::append(items.len(), vec![100 + step; generator.below(3) + 1]),
                2 => Splice::remove_first(items.len()),
                3 => Splice::remove_last(items.len()),
                _ => {
                    let kept = items.get(generator.below(3)..).unwrap_or_default();
                    let after = [&[200 + step], kept].concat();
                    match Splice::between(&items, &after, usize::eq) {
                        Some(splice) => splice,
                        None => continue,
                    }
                }
            };
            splices.push(splice.clone());
            splice.apply(&mut items);
            assert_eq!(
                Splice::rebuild(&whole, splices.iter()),
                items,
                "{whole:?} {splices:?}"
            );
            check_comparison(&whole, &splices, &items);
        }
    }
}

#[test]
fn removing_from_nothing_and_adding_nothing_are_empty_differences() {
    assert!(Splice::<u8>::remove_first(0).is_empty());
    assert!(Splice::<u8>::remove_last(0).is_empty());
    assert!(Splice::<u8>::append(3, Vec::new()).is_empty());
    assert!(!Splice::<u8>::remove_first(1).is_empty());
    assert!(!Splice::<u8>::remove_last(1).is_empty());
    assert!(!Splice::append(0, vec![1]).is_empty());
}

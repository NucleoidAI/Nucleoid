use std::num::NonZeroU64;
use std::ops::Range;

use super::*;
use crate::runtime::Runtime;

fn numbered(numbers: Range<usize>) -> impl Iterator<Item = String> {
    numbers.map(|number| format!("rule {number}"))
}

#[test]
fn equal_texts_are_one_copy() {
    let mut texts = SharedTexts::default();
    let first = texts.share("total = x+1");
    let other = texts.share("total = x+2");
    let again = texts.share(&String::from("total = x+1"));
    assert!(Arc::ptr_eq(&first, &again));
    assert!(!Arc::ptr_eq(&first, &other));
    assert_eq!((&*first, &*other), ("total = x+1", "total = x+2"));
}

#[test]
fn texts_that_nothing_uses_are_released_once_the_table_has_doubled() {
    let mut texts = SharedTexts::default();
    let held: Vec<Arc<str>> = numbered(0..1000).map(|text| texts.share(&text)).collect();
    let mut largest = 0;
    for text in numbered(1000..20_000) {
        assert_eq!(&*texts.share(&text), text);
        largest = largest.max(texts.known.len());
    }
    assert_eq!(largest, 2 * held.len());
    for (text, copy) in numbered(0..1000).zip(&held) {
        assert!(Arc::ptr_eq(&texts.share(&text), copy), "{text}");
    }

    drop(held);
    for text in numbered(20_000..30_000) {
        assert_eq!(&*texts.share(&text), text);
    }
    assert!(texts.known.len() <= MIN_SWEEP_SIZE);
}

#[test]
fn clearing_forgets_every_text_and_leaves_the_copies_in_use() {
    let mut texts = SharedTexts::default();
    let held: Vec<Arc<str>> = numbered(0..1000).map(|text| texts.share(&text)).collect();
    texts.clear();
    assert_eq!((texts.known.len(), texts.kept), (0, 0));
    assert_eq!(&*held[999], "rule 999");
    assert!(!Arc::ptr_eq(&texts.share("rule 999"), &held[999]));
}

fn kept(runtime: &Runtime) -> Vec<&str> {
    let known = &runtime.traces.texts.known;
    let mut kept: Vec<&str> = known.iter().map(|text| &**text).collect();
    kept.sort_unstable();
    kept
}

#[test]
fn a_loop_of_rules_keeps_one_copy_of_each_name_and_rule() {
    let source = "a = 0\nb = 0\nif a > 0: b = a + 1\nif b > 0: a = b + 1\na = 1";
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(3_000));
    runtime.run(source).unwrap_err();
    assert_eq!(kept(&runtime), [""; 0]);

    runtime.set_error_traces(true);
    let error = runtime.run(source).unwrap_err();
    assert_eq!(error.message(), "Step limit exceeded");
    assert_eq!(kept(&runtime), ["a", "b", "if(a>0)", "if(b>0)"]);

    runtime.run("d = 1").unwrap();
    assert_eq!(kept(&runtime), [""; 0]);
}

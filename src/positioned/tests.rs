use super::*;

const KEYS: [&str; 5] = ["first", "second", "third", "fourth", "fifth"];

fn filled() -> IndexMap<&'static str, IndexSet<u8>> {
    let entries = KEYS.iter().map(|key| (*key, IndexSet::from([1])));
    entries.collect()
}

#[test]
fn an_entry_that_was_taken_out_returns_to_its_place() {
    for removal in [Removal::Shift, Removal::Swap] {
        for key in KEYS {
            let mut map = filled();
            let placement = take_member(&mut map, &key, &1, removal).unwrap();
            assert!(!map.contains_key(key), "{key} after a {removal:?}");
            assert!(place_member(&mut map, key, 1, placement));
            assert!(map.keys().eq(&KEYS), "{key} after a {removal:?}");
        }
    }
}

#[test]
fn a_swap_fills_the_gap_with_the_last_entry() {
    for (removal, left) in [
        (Removal::Shift, ["first", "third", "fourth", "fifth"]),
        (Removal::Swap, ["first", "fifth", "third", "fourth"]),
    ] {
        let mut map = filled();
        assert!(take_member(&mut map, &"second", &1, removal).is_some());
        assert!(map.keys().eq(&left), "{removal:?}");
    }
}

#[test]
fn an_entry_with_other_members_stays_where_it_is() {
    for removal in [Removal::Shift, Removal::Swap] {
        let mut map = filled();
        let members = IndexSet::from([1, 2, 3]);
        assert!(map.insert("second", members.clone()).is_some());
        let placement = take_member(&mut map, &"second", &2, removal).unwrap();
        assert!(map.keys().eq(&KEYS), "{removal:?}");
        assert!(map["second"].iter().eq(&[1, 3]), "{removal:?}");
        assert!(place_member(&mut map, "second", 2, placement));
        assert!(map["second"].iter().eq(&members), "{removal:?}");
    }
}

use super::*;

#[test]
fn a_reserved_key_tells_what_it_stands_for() {
    let slot = NodeKey::from_name("o.p");
    let statement = NodeKey::from_name("if(a>1)@o");
    for (key, text, ruled, place) in [
        (
            ShapeKey::rules_of(&slot),
            "rules(o.p)",
            Some(Ruled::Slot("o.p")),
            "o.p",
        ),
        (
            ShapeKey::rules_of(&statement),
            "rules(if(a>1)@o)",
            Some(Ruled::Slot("if(a>1)@o")),
            "if(a>1)@o",
        ),
        (
            ShapeKey::rules_named("p"),
            "rules(*.p)",
            Some(Ruled::Property("p")),
            "rules(*.p)",
        ),
        (
            ShapeKey::rules_anywhere(),
            "rules(*)",
            Some(Ruled::Slot("*")),
            "*",
        ),
        (
            ShapeKey::first_query(),
            "rules(ways())",
            Some(Ruled::Slot("ways()")),
            "ways()",
        ),
        (ShapeKey::readers_of(&slot), "readers(o.p)", None, "o.p"),
        (ShapeKey::readers_named("p"), "readers(*.p)", None, "*.p"),
        (ShapeKey::readers_anywhere(), "readers(*)", None, "*"),
        (ShapeKey::value_of(&slot), "value(o.p)", None, "o.p"),
        (
            ShapeKey::place_of(&ObjectId::named("o")),
            "place(o)",
            None,
            "o",
        ),
        (ShapeKey::asking(), "ways()", None, "ways()"),
    ] {
        assert_eq!(key.to_string(), text);
        assert_eq!(key.ruled(), ruled, "{text}");
        assert_eq!(key.place(), Some(place), "{text}");
        let placed = text.starts_with("place(").then_some(place);
        assert_eq!(key.placed(), placed, "{text}");
        assert_eq!(key.removal(), Removal::Swap, "{text}");
    }
}

#[test]
fn a_ground_is_told_apart_from_every_place() {
    let object = ObjectId::named("o");
    for owner in [None, Some(&object)] {
        let [properties, absent] = [NodeKey::properties_of(owner), NodeKey::absent_from(owner)];
        assert_ne!(properties, absent);
        assert_eq!(properties.absence(), Some(absent.clone()));
        assert_eq!(absent.absence(), None);
        assert!(properties.is_ground() && absent.is_ground());
    }
    assert_ne!(
        NodeKey::properties_of(None),
        NodeKey::properties_of(Some(&object))
    );
    let structure = NodeKey::structure();
    assert!(structure.is_ground());
    assert_eq!(structure.absence(), None);
    for place in [
        "o",
        "o.p",
        "absent",
        "properties.p",
        "if(graph())",
        "$Graph",
    ] {
        let place = NodeKey::from_name(place);
        assert!(!place.is_ground(), "{place}");
        assert_eq!(place.absence(), None, "{place}");
    }
}

#[test]
fn a_shape_rests_on_the_ground_that_its_changes_move() {
    let object = ObjectId::named("o");
    let slot = NodeKey::from_name("o.p");
    for (shape, ground) in [
        (ShapeKey::Model, Some(NodeKey::structure())),
        (ShapeKey::Node(slot.clone()), Some(NodeKey::structure())),
        (
            ShapeKey::Entries(object.clone()),
            Some(NodeKey::properties_of(Some(&object))),
        ),
        (ShapeKey::rules_of(&slot), None),
        (ShapeKey::readers_named("p"), None),
        (ShapeKey::value_of(&slot), None),
        (ShapeKey::place_of(&object), None),
        (ShapeKey::asking(), None),
    ] {
        assert_eq!(shape.ground(), ground, "{shape}");
    }
}

#[test]
fn a_statement_is_not_taken_for_a_reserved_key() {
    for text in [
        "rules",
        "$Rules",
        "o.p",
        "if(a>1)",
        "if(rules(a))",
        "block(a=1)",
        "o.value(x)",
        "rules(a)@o",
    ] {
        let key = ShapeKey::Node(NodeKey::from_name(text));
        assert_eq!(key.ruled(), None, "{text}");
        assert_eq!(key.place(), Some(text));
        assert_eq!(key.placed(), None, "{text}");
        assert_eq!(key.removal(), Removal::Shift, "{text}");
    }
}

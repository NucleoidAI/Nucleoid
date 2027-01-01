use super::*;
use crate::terminal::editor;

#[test]
fn completion_uses_runtime_bindings_aliases_and_nested_properties_without_execution() {
    let mut runtime = Runtime::new();
    runtime
        .run("person = {name: \"Ada\", address: {city: \"London\"}}\nalias = person")
        .unwrap();
    for (prefix, expected) in [
        ("ali", "alias"),
        ("alias.na", "alias.name"),
        ("alias.address.c", "alias.address.city"),
        ("Math.sq", "Math.sqrt"),
        (".ta", ".table"),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert!(
            completion.candidates.iter().any(|name| name == expected),
            "{prefix}"
        );
    }
}

#[test]
fn completion_offers_list_queries_and_instance_list_members() {
    let mut runtime = Runtime::new();
    runtime
        .run("scores = [3, 1]\nclass User\nada = User()")
        .unwrap();
    for (prefix, expected) in [
        ("scores.findL", "scores.findLast"),
        ("scores.findLastI", "scores.findLastIndex"),
        ("scores.lastI", "scores.lastIndexOf"),
        ("scores.con", "scores.concat"),
        ("scores.a", "scores.at"),
        ("scores.su", "scores.sum"),
        ("User.su", "User.sum"),
        ("scores.ma", "scores.max"),
        ("scores.mi", "scores.min"),
        ("User.ma", "User.max"),
        ("User.mi", "User.min"),
        ("scores.di", "scores.distinct"),
        ("User.di", "User.distinct"),
        ("User.li", "User.list"),
        ("User.al", "User.all"),
        ("User.findI", "User.findIndex"),
        ("User.sl", "User.slice"),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert!(
            completion.candidates.iter().any(|name| name == expected),
            "{prefix}"
        );
    }
    // A plain list is already a list, so it offers neither list() nor all().
    for prefix in ["scores.li", "scores.al"] {
        assert!(
            Completion::find(&runtime, &editor::new(prefix), false).is_none_or(|completion| {
                !completion.candidates.iter().any(|name| {
                    name.rsplit_once('.')
                        .is_some_and(|(_, member)| member == "list" || member == "all")
                })
            }),
            "{prefix}"
        );
    }
}

#[test]
fn completion_offers_the_mode_query_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("sizes = [3, 1]\nclass Vote\nVote()\nmoderate = 1")
        .unwrap();
    for (prefix, expected) in [("sizes.mo", "sizes.mode"), ("Vote.mo", "Vote.mode")] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert!(
            completion.candidates.iter().any(|name| name == expected),
            "{prefix}"
        );
    }
    // `mode` is a member of lists, not a name of its own.
    let completion = Completion::find(&runtime, &editor::new("mo"), false).unwrap();
    assert_eq!(completion.candidates, ["moderate"]);
}

#[test]
fn completion_offers_the_extreme_item_queries_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("readings = [3, 1]\nclass Bid\nBid()\nmaxBytes = 1")
        .unwrap();
    for (prefix, expected) in [
        ("readings.maxB", "readings.maxBy"),
        ("readings.minB", "readings.minBy"),
        ("Bid.maxB", "Bid.maxBy"),
        ("Bid.minB", "Bid.minBy"),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert!(
            completion.candidates.iter().any(|name| name == expected),
            "{prefix}"
        );
    }
    let completion = Completion::find(&runtime, &editor::new("maxB"), false).unwrap();
    assert_eq!(completion.candidates, ["maxBytes"]);
}

#[test]
fn completion_offers_flat_beside_flat_map_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("rows = [[1], [2]]\nclass Row\nRow()\nflatness = 1")
        .unwrap();
    for (prefix, expected) in [
        ("rows.fla", ["rows.flat", "rows.flatMap"]),
        ("Row.fla", ["Row.flat", "Row.flatMap"]),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("fla"), false).unwrap();
    assert_eq!(completion.candidates, ["flatness"]);
}

#[test]
fn completion_offers_sort_by_beside_some_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("scores = [3, 1]\nclass Bid\nBid()\nsorting = 1")
        .unwrap();
    for (prefix, expected) in [
        ("scores.so", ["scores.some", "scores.sortBy"]),
        ("Bid.so", ["Bid.some", "Bid.sortBy"]),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("sor"), false).unwrap();
    assert_eq!(completion.candidates, ["sorting"]);
}

#[test]
fn completion_offers_pad_start_and_pad_end_on_strings_only() {
    let mut runtime = Runtime::new();
    runtime
        .run("code = \"7\"\nscores = [3, 1]\npadding = 1")
        .unwrap();
    for (prefix, expected) in [
        ("code.pa", &["code.padEnd", "code.padStart"][..]),
        ("code.padS", &["code.padStart"][..]),
        ("scores.pa", &["scores.partition"][..]),
        ("pad", &["padding"][..]),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
}

#[test]
fn completion_offers_count_matches_on_strings_only() {
    let mut runtime = Runtime::new();
    runtime
        .run("letter = \"Dear [name]\"\npage = {body: \"a-b\", words: 2}\nscores = [3, 1]")
        .unwrap();
    let completion = Completion::find(&runtime, &editor::new("letter."), false).unwrap();
    assert!(
        completion
            .candidates
            .iter()
            .any(|name| name == "letter.countMatches")
    );
    for (prefix, expected) in [
        ("letter.countM", "letter.countMatches"),
        ("page.body.countM", "page.body.countMatches"),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, [expected], "{prefix}");
    }
    for prefix in [
        "countM",
        "page.countM",
        "page.words.countM",
        "scores.countM",
        "gone.countM",
    ] {
        assert!(
            Completion::find(&runtime, &editor::new(prefix), false).is_none(),
            "{prefix}"
        );
    }
}

#[test]
fn completion_offers_to_fixed_on_numbers_only() {
    let mut runtime = Runtime::new();
    runtime
        .run("price = 12.5\nitem = {cost: 3, name: \"pen\"}\nscores = [3, 1]\nready = true\ntotal = 1")
        .unwrap();
    for (prefix, expected) in [
        ("price.", "price.toFixed"),
        ("price.to", "price.toFixed"),
        ("item.cost.t", "item.cost.toFixed"),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert!(
            completion.candidates.iter().any(|name| name == expected),
            "{prefix}"
        );
    }
    let completion = Completion::find(&runtime, &editor::new("to"), false).unwrap();
    assert_eq!(completion.candidates, ["total"]);
    for prefix in [
        "item.toF",
        "item.name.toF",
        "scores.toF",
        "ready.toF",
        "gone.toF",
    ] {
        assert!(
            Completion::find(&runtime, &editor::new(prefix), false).is_none(),
            "{prefix}"
        );
    }
}

#[test]
fn completion_offers_partition_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("scores = [3, 1]\nclass Bid\nBid()\nparts = 1")
        .unwrap();
    for (prefix, expected) in [
        ("scores.pa", ["scores.partition"]),
        ("Bid.pa", ["Bid.partition"]),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("par"), false).unwrap();
    assert_eq!(completion.candidates, ["parts"]);
}

#[test]
fn completion_offers_clusters_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("cells = [3, 1]\nclass Friend\nFriend()")
        .unwrap();
    for (prefix, expected) in [
        ("cells.clus", "cells.clusters"),
        ("Friend.clus", "Friend.clusters"),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert!(
            completion.candidates.iter().any(|name| name == expected),
            "{prefix}"
        );
    }
}

#[test]
fn completion_offers_the_average_query_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("temps = [3, 1]\nclass Trip\nTrip()\navailable = 1")
        .unwrap();
    for (prefix, expected) in [("temps.av", "temps.average"), ("Trip.av", "Trip.average")] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert!(
            completion.candidates.iter().any(|name| name == expected),
            "{prefix}"
        );
    }
    let completion = Completion::find(&runtime, &editor::new("av"), false).unwrap();
    assert_eq!(completion.candidates, ["available"]);
}

#[test]
fn completion_offers_the_median_query_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("waits = [3, 1]\nclass Trip\nTrip()\nmeters = 1")
        .unwrap();
    for (prefix, expected) in [("waits.med", "waits.median"), ("Trip.med", "Trip.median")] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert!(
            completion.candidates.iter().any(|name| name == expected),
            "{prefix}"
        );
    }
    let completion = Completion::find(&runtime, &editor::new("me"), false).unwrap();
    assert_eq!(completion.candidates, ["meters"]);
}

#[test]
fn completion_offers_product_beside_sum_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("sides = [3, 1]\nclass Part\nPart()\nprofit = 1")
        .unwrap();
    for (prefix, expected) in [
        ("sides.pro", ["sides.product"]),
        ("Part.pro", ["Part.product"]),
        ("sides.su", ["sides.sum"]),
        ("Part.su", ["Part.sum"]),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("pro"), false).unwrap();
    assert_eq!(completion.candidates, ["profit"]);
}

#[test]
fn completion_offers_variance_and_stdev_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("levels = [3, 1]\nclass Reading\nReading()\nvalley = 1")
        .unwrap();
    for (prefix, expected) in [
        ("levels.var", ["levels.variance"]),
        ("Reading.var", ["Reading.variance"]),
        ("levels.std", ["levels.stdev"]),
        ("Reading.std", ["Reading.stdev"]),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("va"), false).unwrap();
    assert_eq!(completion.candidates, ["valley"]);
}

#[test]
fn completion_offers_quantile_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("waits = [3, 1]\nclass Trip\nTrip()\nquota = 1")
        .unwrap();
    for (prefix, expected) in [
        ("waits.qua", ["waits.quantile"]),
        ("Trip.qua", ["Trip.quantile"]),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("qu"), false).unwrap();
    assert_eq!(completion.candidates, ["quota"]);
}

#[test]
fn completion_offers_zip_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("stops = [3, 1]\nclass Truck\nTruck()\nzipper = 1")
        .unwrap();
    for (prefix, expected) in [("stops.zi", ["stops.zip"]), ("Truck.zi", ["Truck.zip"])] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("zi"), false).unwrap();
    assert_eq!(completion.candidates, ["zipper"]);
}

#[test]
fn completion_offers_chunk_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("seats = [3, 1]\nclass Row\nRow()\nchunky = 1")
        .unwrap();
    for (prefix, expected) in [("seats.chu", ["seats.chunk"]), ("Row.chu", ["Row.chunk"])] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("chu"), false).unwrap();
    assert_eq!(completion.candidates, ["chunky"]);
}

#[test]
fn completion_offers_transpose_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("grid = [[3, 1], [2, 4]]\nclass Board\nBoard()\ntransit = 1")
        .unwrap();
    for (prefix, expected) in [
        ("grid.tran", ["grid.transpose"]),
        ("Board.tran", ["Board.transpose"]),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("tran"), false).unwrap();
    assert_eq!(completion.candidates, ["transit"]);
}

#[test]
fn completion_offers_windows_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("temps = [3, 1, 4]\nclass Lap\nLap()\nwinter = 1")
        .unwrap();
    for (prefix, expected) in [
        ("temps.win", ["temps.windows"]),
        ("Lap.win", ["Lap.windows"]),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("win"), false).unwrap();
    assert_eq!(completion.candidates, ["winter"]);
}

#[test]
fn completion_offers_repeat_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("beat = [1, 0]\nclass Step\nStep()\nreply = 1")
        .unwrap();
    for (prefix, expected) in [("beat.rep", ["beat.repeat"]), ("Step.rep", ["Step.repeat"])] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("rep"), false).unwrap();
    assert_eq!(completion.candidates, ["repeat", "reply"]);
}

#[test]
fn completion_offers_cumsum_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("moves = [5, -2]\nclass Leg\nLeg()\ncumulus = 1")
        .unwrap();
    for (prefix, expected) in [("moves.cum", ["moves.cumsum"]), ("Leg.cum", ["Leg.cumsum"])] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("cum"), false).unwrap();
    assert_eq!(completion.candidates, ["cumulus"]);
}

#[test]
fn completion_offers_rotations_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("ring = [1, 2]\nclass Seat\nSeat()\nrotor = 1")
        .unwrap();
    for (prefix, expected) in [
        ("ring.rotate", vec!["ring.rotateLeft", "ring.rotateRight"]),
        ("ring.rotateR", vec!["ring.rotateRight"]),
        ("Seat.rotateL", vec!["Seat.rotateLeft"]),
        ("Seat.rotateR", vec!["Seat.rotateRight"]),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("rot"), false).unwrap();
    assert_eq!(completion.candidates, ["rotor"]);
}

#[test]
fn completion_offers_leading_runs_on_lists_and_instance_lists() {
    let mut runtime = Runtime::new();
    runtime
        .run("temps = [18, 25]\nclass Step\nStep()\ntakeaway = 1")
        .unwrap();
    for (prefix, expected) in [
        ("temps.take", ["temps.takeWhile"]),
        ("temps.drop", ["temps.dropWhile"]),
        ("Step.take", ["Step.takeWhile"]),
        ("Step.drop", ["Step.dropWhile"]),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, expected, "{prefix}");
    }
    let completion = Completion::find(&runtime, &editor::new("take"), false).unwrap();
    assert_eq!(completion.candidates, ["takeaway"]);
}

#[test]
fn completion_offers_suppose_beside_a_variable_of_the_same_prefix() {
    let mut runtime = Runtime::new();
    runtime.run("supply = 3").unwrap();
    let completion = Completion::find(&runtime, &editor::new("sup"), false).unwrap();
    for expected in ["suppose", "supply", "super"] {
        assert!(
            completion.candidates.iter().any(|name| name == expected),
            "{expected}"
        );
    }
}

#[test]
fn completion_offers_then_beside_bindings_that_share_its_prefix() {
    let mut runtime = Runtime::new();
    runtime.run("theta = 1\nticket = {then: 1}").unwrap();
    let completion = Completion::find(&runtime, &editor::new("if theta > 0 the"), false).unwrap();
    assert_eq!(completion.candidates, ["then", "theta"]);
    assert!(Completion::find(&runtime, &editor::new("then"), false).is_none());
    let completion = Completion::find(&runtime, &editor::new("ticket.t"), false).unwrap();
    assert_eq!(completion.candidates, ["ticket.then"]);
}

#[test]
fn completion_offers_while_beside_bindings_that_share_its_prefix() {
    let mut runtime = Runtime::new();
    runtime.run("whale = 1").unwrap();
    let completion = Completion::find(&runtime, &editor::new("wh"), false).unwrap();
    assert_eq!(completion.candidates, ["whale", "while"]);
    assert!(Completion::find(&runtime, &editor::new("while"), false).is_none());
}

#[test]
fn completion_offers_extends_beside_bindings_that_share_its_prefix() {
    let mut runtime = Runtime::new();
    runtime.run("extent = 4\nclass Animal").unwrap();
    let completion = Completion::find(&runtime, &editor::new("ext"), false).unwrap();
    assert_eq!(completion.candidates, ["extends", "extent"]);
    let completion =
        Completion::find(&runtime, &editor::new("class Dog extends An"), false).unwrap();
    assert_eq!(completion.candidates, ["Animal"]);
    assert!(Completion::find(&runtime, &editor::new("extends"), false).is_none());
}

#[test]
fn completion_offers_enum_beside_bindings_that_share_its_prefix() {
    let mut runtime = Runtime::new();
    runtime.run("energy = 4").unwrap();
    let completion = Completion::find(&runtime, &editor::new("en"), false).unwrap();
    assert_eq!(completion.candidates, ["energy", "enum"]);
    assert!(Completion::find(&runtime, &editor::new("enum"), false).is_none());
}

#[test]
fn completion_offers_nothing_after_a_selector_dot_and_no_unnamed_binding() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Bid(amount): this.amount = amount\nada = Bid(5)\ntop = Bid.max(.amount)")
        .unwrap();
    for prefix in ["Bid.max(.", "Bid.max(.am", "Bid.maxBy(1, .a"] {
        assert!(
            Completion::find(&runtime, &editor::new(prefix), true).is_none(),
            "{prefix}"
        );
    }
    let completion = Completion::find(&runtime, &editor::new(""), true).unwrap();
    assert!(completion.candidates.iter().any(|name| name == "top"));
    assert!(
        completion
            .candidates
            .iter()
            .all(|name| !name.is_empty() && !name.starts_with('.'))
    );
}

#[test]
fn completing_in_the_middle_replaces_the_suffix_and_respects_character_offsets() {
    let runtime = Runtime::new();
    let mut editor = editor::new("\"界\"; Math.squ");
    editor.move_cursor(CursorMove::Back);
    let completion = Completion::find(&runtime, &editor, false).unwrap();
    completion.apply(&mut editor);
    assert_eq!(editor.lines(), ["\"界\"; Math.sqrt"]);
}

#[test]
fn strings_comments_and_whitespace_do_not_trigger_automatic_completion() {
    let runtime = Runtime::new();
    for source in ["", "    ", "\"Math.sq", "# Math.sq", "value = 'ret"] {
        assert!(Completion::find(&runtime, &editor::new(source), false).is_none());
    }
    assert!(Completion::find(&runtime, &editor::new(""), true).is_some());
    assert!(Completion::find(&runtime, &editor::new("\"#\"; Math.sq"), false).is_some());
}

#[test]
fn completion_stays_out_of_comments_and_multiline_literals_even_when_requested() {
    let runtime = Runtime::new();
    for source in [
        "// Math.sq",
        "value = 1 // Math.sq",
        "/* Math.sq",
        "/* ignored\nMath.sq",
        "/* closed */ # Math.sq",
        "\"open\nMath.sq",
        "'open\nMath.sq",
        "`open\nMath.sq",
        r#"value = "escaped \" quote Math.sq"#,
        "__nucleoid_completion_cursor # Math.sq",
    ] {
        let editor = editor::new(source);
        for explicit in [false, true] {
            assert!(
                Completion::find(&runtime, &editor, explicit).is_none(),
                "{source:?}, explicit: {explicit}"
            );
        }
    }
}

#[test]
fn completion_resumes_after_literals_comments_and_division_without_running_code() {
    let runtime = Runtime::new();
    for source in [
        "// ignored \"\nMath.sq",
        "# ignored '\nMath.sq",
        "/* ignored ' # */ Math.sq",
        "/* ignored\n*/ Math.sq",
        "\"closed\ntext\"; Math.sq",
        "`closed\ntext`; Math.sq",
        "pattern = /[#]/; Math.sq",
        "value = 8 / 2; Math.sq",
        "\"/* // #\"; Math.sq",
    ] {
        let editor = editor::new(source);
        let completion = Completion::find(&runtime, &editor, false).unwrap();
        assert_eq!(completion.candidates, ["Math.sqrt"], "{source:?}");
    }
}

#[test]
fn completion_checks_only_source_before_the_cursor() {
    let runtime = Runtime::new();
    let mut editor = editor::new("Math.sq\n/* unterminated");
    editor.move_cursor(CursorMove::Jump(0, 7));
    let completion = Completion::find(&runtime, &editor, false).unwrap();
    completion.apply(&mut editor);
    assert_eq!(editor.lines(), ["Math.sqrt", "/* unterminated"]);

    let mut editor = editor::new("/* Math.sq */\nMath.sq");
    editor.move_cursor(CursorMove::Jump(0, 10));
    assert!(Completion::find(&runtime, &editor, true).is_none());
}

#[test]
fn completion_offers_repeat_as_it_offers_while() {
    let mut runtime = Runtime::new();
    runtime.run("reply = 1").unwrap();
    let completion = Completion::find(&runtime, &editor::new("rep"), false).unwrap();
    assert_eq!(completion.candidates, ["repeat", "reply"]);
    assert!(Completion::find(&runtime, &editor::new("repeat"), false).is_none());
}

#[test]
fn completion_offers_finally_as_it_offers_catch() {
    let mut runtime = Runtime::new();
    runtime.run("final = 1").unwrap();
    let completion = Completion::find(&runtime, &editor::new("fin"), false).unwrap();
    assert_eq!(completion.candidates, ["final", "finally"]);
    assert!(Completion::find(&runtime, &editor::new("finally"), false).is_none());
    let completion = Completion::find(&runtime, &editor::new("cat"), false).unwrap();
    assert_eq!(completion.candidates, ["catch"]);
}

#[test]
fn completion_offers_except_as_it_offers_catch() {
    let mut runtime = Runtime::new();
    runtime.run("excess = 1").unwrap();
    let completion = Completion::find(&runtime, &editor::new("exc"), false).unwrap();
    assert_eq!(completion.candidates, ["except", "excess"]);
    assert!(Completion::find(&runtime, &editor::new("except"), false).is_none());
    let completion = Completion::find(&runtime, &editor::new("    ex"), false).unwrap();
    assert_eq!(completion.candidates, ["except", "excess", "extends"]);
}

#[test]
fn completion_treats_f_strings_and_string_templates_as_strings() {
    let runtime = Runtime::new();
    for source in [
        "f\"open\nMath.sq",
        "F'open Math.sq",
        "\"${open Math.sq",
        "\"$Math.sq",
    ] {
        let editor = editor::new(source);
        for explicit in [false, true] {
            assert!(
                Completion::find(&runtime, &editor, explicit).is_none(),
                "{source:?}, explicit: {explicit}"
            );
        }
    }
    for source in ["f\"{x}\"; Math.sq", "\"${x}\"; Math.sq", "'$x'; Math.sq"] {
        let completion = Completion::find(&runtime, &editor::new(source), false).unwrap();
        assert_eq!(completion.candidates, ["Math.sqrt"], "{source:?}");
    }
}

#[test]
fn completion_offers_the_entry_lists_of_object_unless_a_variable_hides_them() {
    let mut runtime = Runtime::new();
    for (program, expected) in [
        (
            "stock = {rice: 3}\nentrance = 2",
            &[
                ("Object.k", &["Object.keys"][..]),
                ("Object.v", &["Object.values"]),
                ("Object.ent", &["Object.entries"]),
                ("stock.r", &["stock.rice"]),
                ("entr", &["entrance"]),
                ("Object.keys.value", &[]),
                ("Math.value", &[]),
                ("other.", &[]),
            ][..],
        ),
        (
            "class Object\nclass Shop",
            &[
                ("Object.ent", &["Object.entries"]),
                ("Object.ev", &["Object.every"]),
                ("Object.value", &["Object.values"]),
                ("Shop.ev", &["Shop.every"]),
                ("Shop.value", &[]),
            ],
        ),
        (
            "Object = {keys: 1, size: 2}",
            &[("Object.", &["Object.keys", "Object.size"])],
        ),
        ("Object = null", &[("Object.", &[])]),
    ] {
        runtime.run(program).unwrap();
        for (prefix, names) in expected {
            let candidates = Completion::find(&runtime, &editor::new(prefix), false)
                .map(|completion| completion.candidates)
                .unwrap_or_default();
            assert_eq!(candidates, *names, "{program}: {prefix}");
        }
    }
}

#[test]
fn completion_offers_the_properties_of_an_instance_and_the_methods_of_its_class() {
    let mut runtime = Runtime::new();
    runtime
        .run("class Shop:\n    def stocked() => this.size > 0\nshop = Shop(size=3)\nplain = {size: 3}")
        .unwrap();
    for (prefix, names) in [
        ("shop.si", ["shop.size"]),
        ("shop.st", ["shop.stocked"]),
        ("plain.si", ["plain.size"]),
    ] {
        let completion = Completion::find(&runtime, &editor::new(prefix), false).unwrap();
        assert_eq!(completion.candidates, names, "{prefix}");
    }
}

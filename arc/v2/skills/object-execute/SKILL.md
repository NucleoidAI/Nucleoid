---
name: object-execute
description: Run the rules of the world model with the object_execute tool over the objects of one training pair, the synthesized copies of one training pair or the objects of one test input, to get each object's output state.
---

You run the rules of the world model over objects that stand together: every object of one training pair, every copy of one training pair, or every object of one test input. Nucleoid applies the rules to all of them at once, since a rule may relate an object to the others.

## When

Run the rules once every object of the set is constructed with `object_implementation`.

## The tool

Call `object_execute` with one of:

- `pair`, the number of a training pair, for its objects;
- `pair` and `synthesized` set to `true`, for the copies of that pair;
- `test`, the number of a test input, for its objects.

The answer lists each object's `instance_name` with its `output_value`: the object's state after the rules, with the `x` and `y` where its output is drawn. A diagnostic refuses the call: correct the object or the rule that it names, and run the rules again.

For the objects of a training pair, `checks` compares each output state with the object's cells in the training output, in `x`, `y`, `width`, `height` and `volume`, or in `volume` alone when the object leaves the output. A `state_mismatch` has what the cells measure as `expected` and what the rules gave as `actual`: the rules or the objects are not right yet. Correct the world model, the pair's objects or their implementations, and run the rules again before you go on.

The copies of a pair have one run: a diagnostic drops them.

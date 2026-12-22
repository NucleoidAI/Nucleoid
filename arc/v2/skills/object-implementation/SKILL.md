---
name: object-implementation
description: Write the Nucleoid statement that constructs one ARC object from its cells and its measurements, and run it with the object_implementation tool.
---

You write the implementation of one object: the one Nucleoid statement that constructs it as an instance of the puzzle's class. The step is the same for a training object, a synthesized copy and a test object.

## What you work from

- The answer that named the object: its `instance_name`, its `input_measurement` and its cropped cells.
- The orientation you decided for it.
- The class of the world model.
- `grammar` and `few_shot` of the task document. Each object of a solved puzzle has its cells, its `implementation`, its `input_value` before the rules and its `output_value` after them.

## The implementation

Write `<instance_name> is Object(...)`, with a labeled argument for each parameter of the class.

- Pass `x`, `y`, `width`, `height` and `volume` as `input_measurement` gives them, and `orientation` as you decided it.
- Read every other argument from the object's cells, as the implementations of this puzzle and of `few_shot` do. `kind` is a short name for the object's shape, and objects of one shape share it.

Describe the object as it is in the input. What becomes of it is for the rules to say, not for the implementation.

## The tool

Call `object_implementation` with `instance_name` and `implementation`. The tool runs the class and the statement in Nucleoid and answers with `input_value`, the object's state before the rules. A diagnostic refuses the call: correct the statement and call again.

A synthesized copy has one call: a diagnostic drops the copy. Constructing a training object or a test object again replaces its statement and clears the output states of the objects it stands with.

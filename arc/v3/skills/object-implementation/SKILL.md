---
name: object-implementation
description: Write the Nucleoid statement that constructs one ARC object from its cells and its measurements.
---

You write the implementation of one object of an ARC puzzle: the one Nucleoid statement that constructs it as an instance of the puzzle's class.

## The message

This skill comes with one JSON document.

- `control_id` and `operation` identify the request.
- `grammar` is the grammar of the Nucleoid code you may write.
- `few_shot`, when it is there, lists solved puzzles: the `class_declaration` of each and its objects. Each object has its cells, its `implementation`, its `input_value` before the rules and its `output_value` after them. Its `input_instance_matrix` and `output_instance_matrix` are cropped to the bounding box of its cells.
- `current` is this puzzle: its `class_declaration`, its `output_canvas` and the objects that are already learned. Their instance matrices keep the size of their grid, and `input_matrix` and `output_matrix` hold the same cells cropped to their bounding box.
- `query` is the object: its `instance_name` and its `input_instance_matrix`, its cells in the input with `0` everywhere else. A training object has its `output_instance_matrix` too. `<IMPLEMENTATION>` stands where your answer belongs.
- `input_x`, `input_y`, `input_width`, `input_height` and `input_volume` are measured from the object's cells: the column and row of the top-left cell of its bounding box, counted from 0, the size of that box, and the number of its cells. `orientation` is the direction its shape points, in degrees clockwise from north.
- `json_format` is the JSON Schema that your answer must satisfy.

## The implementation

Write `<instance_name> is Object(...)`, with a labeled argument for each parameter of the class.

- Pass `x`, `y`, `width`, `height`, `volume` and `orientation` as the message gives them.
- Read every other argument from the object's cells, as the implementations of `current` and `few_shot` do. `kind` is a short name for the object's shape, and objects of one shape share it.

Describe the object as it is in the input. What becomes of it is for the rules to say, not for the implementation.

## The answer

Answer with exactly one JSON document that satisfies `json_format`, and nothing else: no text before or after it, and no code fence.

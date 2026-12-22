---
name: prediction-segment
description: Segment one connected group of an ARC test input into the objects of the puzzle's world model.
---

You segment one part of the test input of an ARC puzzle into its objects, as the training inputs were segmented.

## The message

This skill comes with one JSON document.

- `control_id` and `operation` identify the request.
- `grammar` is the grammar of the Nucleoid code in the document.
- `current` is what the puzzle has taught: its `class_declaration` and, for each learned pair, the `input_matrix` with the `instances` it was segmented into. An instance has its cells as `instance_matrix`, at their places in a matrix of the input's size with `0` everywhere else, and as `instance_crop_matrix`, cropped to their bounding box. It also has its `implementation`, its measurements and its `value` before the rules.
- `rejected_attempts` lists the attempts of this run that failed. Each holds the `dataset` that was tried and the `error` that refused it: a `code` and, where there are any, its `issues` or Nucleoid's `diagnostic`.
- `query` is the task. Its `input_matrix` is one group of the test input: cells that touch each other, diagonally too, at their places in a matrix of the input's size with `0` everywhere else. `<INSTANCE_MATRIX>` and `<INPUT_INSTANCE_CROP_MATRIX>` stand where your answer belongs.
- `json_format` is the JSON Schema that your answer must satisfy.

A matrix with `silhouette` in its name repeats the matrix it is named after, with a letter for each color, `A` for the color with the most cells.

## The instances

Give one entry for each object in the group. A group is one object, or several objects that touch: divide it as `current` divides such cells.

- `instance_matrix` holds the object's cells at their places, in a matrix of the group's size with `0` everywhere else.
- `instance_crop_matrix` holds the same cells cropped to their bounding box.

Cells keep their colors, and every nonzero cell of the group belongs to exactly one object. Do not repeat a rejected attempt: change what its `error` names.

## The answer

Answer with exactly one JSON document that satisfies `json_format`, and nothing else: no text before or after it, and no code fence.

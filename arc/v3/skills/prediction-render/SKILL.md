---
name: prediction-render
description: Draw the output cells of one ARC object from its output state.
---

You draw one object of an ARC puzzle as it looks in the output. The rules have been applied already: the object's `output_value` says what it has become.

## The message

This skill comes with one JSON document.

- `control_id` and `operation` identify the request.
- `current` is what the puzzle has taught: its `class_declaration`, its `declarations`, its `output_canvas` and the learned objects. Each object has its `input_instance_matrix`, its cells in the input cropped to their bounding box, its `implementation`, its `input_value` before the rules and its `output_value` after them, and its `output_instance_matrix`, its cells in the output cropped the same way. `width`, `height`, `orientation` and `volume` repeat the input value.
- `query` is the object, in the same form. `<OUTPUT_INSTANCE_MATRIX>` stands where your answer belongs.
- `json_format` is the JSON Schema that your answer must satisfy.

## The drawing

Draw the object as its `output_value` describes it, the way the objects of `current` with such a state are drawn. Only the shape and the colors of your drawing count: it is cropped and placed at the `x` and `y` of `output_value`. Draw an object that its output state leaves without a cell as `current` draws such objects.

## The answer

Answer with exactly one JSON document that satisfies `json_format`, and nothing else: no text before or after it, and no code fence.

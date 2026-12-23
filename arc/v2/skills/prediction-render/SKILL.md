---
name: prediction-render
description: Draw the output cells of one ARC object, a test object or a synthesized copy, from its output state, and set the drawing with the prediction_render tool.
---

You draw one object as it looks in the output. The rules have been applied already: the object's `output_value` says what it has become.

## What you work from

- The object's `output_value`, from the answer of `object_execute`, and its cells in the input.
- The training objects of this puzzle. Each has its cells in the input, its `output_value`, and its cells in the output: the `output_instance_matrix` you gave it.
- The objects of `few_shot` in the task document, in the same form.

## The drawing

Draw the object as its `output_value` describes it, the way training objects with such a state are drawn. Only the shape and the colors of your drawing count: it is cropped and placed at the `x` and `y` of `output_value`. Draw an object that its output state leaves without a cell as a matrix of `0`, such as `[[0]]`.

## The tool

Call `prediction_render` with `instance_name` and the drawing as `output_instance_matrix`, a matrix of any size. The answer has `output_measurement`: where the placed drawing lies, how large it is and how many cells it has.

The tool compares that measurement with the object's output state, in `x`, `y`, `width`, `height` and `volume`.

For a synthesized copy, `validated` says whether they agree. A copy has one drawing: one that does not agree is dropped. With the last drawing of a pair's copies, the answer has `synthesized`, the pair that the validated copies make.

For a test object, `checks` lists what differs. A `drawing_mismatch` has the value of the output state as `expected` and that of the drawing as `actual`: the drawing or the state is not right yet. Drawing a test object again replaces its drawing.

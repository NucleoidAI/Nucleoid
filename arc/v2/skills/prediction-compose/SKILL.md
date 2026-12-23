---
name: prediction-compose
description: Compose the prediction of one ARC test input from the drawings of its objects with the prediction_compose tool.
---

You compose the prediction of one test input, once every group of the input is segmented, the rules have run over its objects, and every object has its drawing.

## The tool

Call `prediction_compose` with `test`, the number of the test input. The tool starts from a canvas of the input's size, all `0`, and merges the drawings in the order of the objects, so a later object covers an earlier one where they overlap. The canvas grows where a drawing reaches past it. Then the tool frames the result as the `output_canvas` of the world model says: `EXACT` keeps the canvas, and `FIT` crops it to what is drawn.

The answer has the result as `output_matrix`. It is the prediction of that test input. As long as another test input has no prediction, a step that is run again for the input clears it, and it is composed anew. With the last prediction the answer has `frozen` as `true`: every prediction is final then.

## Open checks

The tool refuses with `checks_open` while a check is open, and `issues` lists them all: in the training pairs, in the groups of the test input and in its drawings. A `missing_output_state` stands for a training pair that has not run under the present rules. Go back to the step that a check is about, correct it, and compose again.

When a check cannot be closed and you hold the world model to be right, `override: true` composes the prediction anyway.

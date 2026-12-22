---
name: prediction-compose
description: Compose the prediction of one ARC test input from the drawings of its objects with the prediction_compose tool.
---

You compose the prediction of one test input, once every group of the input is segmented, the rules have run over its objects, and every object has its drawing.

## The tool

Call `prediction_compose` with `test`, the number of the test input. The tool starts from a canvas of the input's size, all `0`, and merges the drawings in the order of the objects, so a later object covers an earlier one where they overlap. The canvas grows where a drawing reaches past it. Then the tool frames the result as the `output_canvas` of the world model says: `EXACT` keeps the canvas, and `FIT` crops it to what is drawn.

The answer has the result as `output_matrix`. It is the prediction of that test input. A step that is run again for the input clears the prediction, and it is composed anew.

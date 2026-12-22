---
name: prediction-separate
description: Separate one ARC test input into groups of touching cells with the prediction_separate tool, before its objects are segmented.
---

You separate one test input into groups. A group is made of nonzero cells that touch each other, diagonally too, whatever their colors.

## The tool

Call `prediction_separate` with `test`, the number of a test input. The answer lists the groups in reading order of their first cell, each with:

- `group`, its number, counted from 1;
- `input_measurement`, the bounding box of its cells and their number, as for an object;
- `input_matrix`, its cells at their places in a matrix of the input's size, with `0` everywhere else.

Each group is then segmented into objects on its own. Separating a test input again clears its objects.

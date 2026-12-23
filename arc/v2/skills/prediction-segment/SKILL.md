---
name: prediction-segment
description: Segment one group of an ARC test input into the objects of the puzzle's world model, as input instance matrices, and set them with the prediction_segment tool.
---

You segment one group of a test input into its objects, as the training inputs were segmented.

## What you work from

- The group, from the answer of `prediction_separate`: its cells at their places in a matrix of the input's size.
- The training pairs of this puzzle and the objects you segmented them into.
- The class of the world model.

## The instances

Give one entry for each object in the group. A group is one object, or several objects that touch: divide it as the training inputs divide such cells.

- `input_instance_matrix` holds the object's cells at their places, in a matrix of the input's size with `0` everywhere else.

Cells keep their colors, and every nonzero cell of the group belongs to exactly one object.

## The tool

Call `prediction_segment` with the test input's number as `test`, the group's number as `group` and the entries as `instances`. The tool checks the sizes, refuses a cell that the input does not have there, names each object and measures it. Its answer lists the objects as `learning_segment` does: `instance_name`, `input_measurement`, `input_crop_matrix` and `input_silhouette_matrix`. An `uncovered_cells` in `checks` says that nonzero cells of the group are in no object: segment the group again with those cells in its objects.

Segmenting a group again replaces its objects, under new names, and clears the output states and the drawings of the test input.

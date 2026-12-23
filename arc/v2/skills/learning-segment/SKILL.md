---
name: learning-segment
description: Segment one ARC training pair into the objects of the puzzle's world model, as input and output instance matrices, and set them with the learning_segment tool.
---

You segment one training pair of the puzzle into its objects, as the puzzle's world model sees them.

## What you work from

- The pair, from `train` of the task document: its `input_matrix` and its `output_matrix`.
- The world model you set with `learning_induce`: the class describes one object, and the rules transform it.
- `few_shot` of the task document: for every pair of a solved puzzle, the `instances` it was segmented into.

## The instances

Give one entry for each object of the pair: what the class describes and the rules transform. See the pair as figures before you look at single cells.

- `input_instance_matrix` holds the object's cells in the input, as a matrix of the input's size with `0` everywhere else.
- `output_instance_matrix` holds its cells in the output, as a matrix of the output's size with `0` everywhere else, and all `0` when the object leaves the output.

Cells keep their colors and their places. Every nonzero cell of the input belongs to exactly one object, and the output instance matrices together make up the output.

## The tool

Call `learning_segment` with the pair's number as `pair` and the entries as `instances`. The tool checks the sizes, refuses a cell that the input does not have there, names each object and measures it. Its answer lists the objects in your order, each with:

- `instance_name`, the name the object has from now on;
- `input_measurement`: `x` and `y`, the column and row of the top-left cell of the object's bounding box in the input, counted from 0; `width` and `height`, the size of that box; and `volume`, the number of its cells;
- `input_crop_matrix`, its cells cropped to that box;
- `input_silhouette_matrix`, the cropped cells with a letter for each color, `A` for the color with the most cells.

An `uncovered_cells` in `checks` says that nonzero cells of the input are in no object: `actual` has their `count` and the first of them in `cells`, each as `[x, y]`. Segment the pair again with those cells in its objects.

Segmenting a pair again replaces its objects, under new names.

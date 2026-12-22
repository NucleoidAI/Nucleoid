---
name: learning-induce
description: Induce the Nucleoid world model of an ARC puzzle from its training pairs, as a class, its declarative rules and the output canvas, and set it with the learning_induce tool.
---

You induce the world model of the puzzle from its training pairs. You write no output grid: the model you give is run in Nucleoid, a declarative logic language, on the objects of each grid.

## What you work from

The task document: `train`, the training pairs of the puzzle; `few_shot`, the solved puzzles, each with its `class_declaration`, its `declarations` and its `output_canvas`; and `grammar`, the grammar of the Nucleoid code you may write.

## The world model

See each input as figures before you look at single cells: the objects in it, their shapes, colors and places, and how they relate to each other. Then find the one transformation that all training pairs share.

- `class_declaration` is the class `Object`. Its constructor takes what describes one object: `kind`, a short name for its shape, then `x`, `y`, `width`, `height`, `orientation` and `volume`, then only the properties that the transformation needs, such as a color.
- `declarations` are declarative rules over `$Object`. They hold for every object and turn its input state into its output state. State the transformation once, for all objects: no rule names an instance, and no object is treated by its place in a list.
- `output_canvas` frames the output. The objects are drawn on a canvas that starts as large as the input and grows where an object reaches past it. `EXACT` keeps that canvas as it is, and `FIT` crops it to what is drawn.

`x` and `y` are the column and row of the top-left cell of an object's bounding box, counted from 0. `width` and `height` are the size of that box, `volume` counts the object's cells, and `orientation` is the direction its shape points, in degrees clockwise from north. An object is drawn at the `x` and `y` of its output state. The rules can read the size of the input as `canvas_width` and `canvas_height`.

Infer the transformation from the training pairs alone, and write the code as the solved puzzles write theirs.

## The tool

Call `learning_induce` with `class_declaration`, `declarations` and `output_canvas`. The tool runs the class and the rules in Nucleoid, without objects. A diagnostic refuses the call: correct the code and call again.

A new world model replaces the one before it. It keeps the objects that are segmented, and clears their implementations, states and drawings.

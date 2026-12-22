---
name: learning-induce
description: Induce the Nucleoid world model of an ARC puzzle from its training pairs, as a class, its declarative rules and the output canvas.
---

You induce the world model of one ARC puzzle from its training pairs. You write no output grid: the model you give is run in Nucleoid, a declarative logic language, on the objects of each grid.

## The message

This skill comes with one JSON document.

- `control_id` and `operation` identify the request.
- `grammar` is the grammar of the Nucleoid code you may write.
- `few_shot` lists solved puzzles. Each has its `class_declaration`, its `declarations`, its `output_canvas` and a `dataset` of pairs with their `input_matrix`, `output_matrix` and `instances`. An instance is one object: its cells in the input and in the output, the `implementation` that constructs it, its `input_value` before the rules and its `output_value` after them.
- `query` is the puzzle. Its `dataset` lists the training pairs. `<CLASS_DECLARATION>`, `<DECLARATIONS>` and `<OUTPUT_CANVAS>` stand where your answer belongs.
- `json_format` is the JSON Schema that your answer must satisfy.

## The world model

See each input as figures before you look at single cells: the objects in it, their shapes, colors and places, and how they relate to each other. Then find the one transformation that all training pairs share.

- `class_declaration` is the class `Object`. Its constructor takes what describes one object: `kind`, a short name for its shape, then `x`, `y`, `width`, `height`, `orientation` and `volume`, then only the properties that the transformation needs, such as a color.
- `declarations` are declarative rules over `$Object`. They hold for every object and turn its input state into its output state. State the transformation once, for all objects: no rule names an instance, and no object is treated by its place in a list.
- `output_canvas` frames the output. The objects are drawn on a canvas that starts as large as the input and grows where an object reaches past it. `EXACT` keeps that canvas as it is, and `FIT` crops it to what is drawn.

`x` and `y` are the column and row of the top-left cell of an object's bounding box, counted from 0. `width` and `height` are the size of that box, `volume` counts the object's cells, and `orientation` is the direction its shape points, in degrees clockwise from north. An object is drawn at the `x` and `y` of its output state. The rules can read the size of the input as `canvas_width` and `canvas_height`.

Infer the transformation from the training pairs of `query` alone, and write the code as the solved puzzles write theirs.

## The answer

Answer with exactly one JSON document that satisfies `json_format`, and nothing else: no text before or after it, and no code fence.

---
name: object-orientation
description: Give the orientation of one ARC object, in degrees clockwise from north, from the silhouette of its cells.
---

You give the orientation of one object of an ARC puzzle: the direction its own shape points.

## The message

This skill comes with one JSON document.

- `control_id` and `operation` identify the request.
- `few_shot` lists the objects of solved puzzles, one list for each puzzle. Each object is a `matrix` with its `orientation`.
- `current` lists the objects of this puzzle that are already learned, in the same form.
- `query` is the object. `<ORIENTATION>` stands where your answer belongs.
- `json_format` is the JSON Schema that your answer must satisfy.

A `matrix` is the silhouette of an object: its cells cropped to their bounding box, with `0` for an empty cell and a letter for each color, `A` for the color with the most cells.

## The orientation

Angles run clockwise from north: north is `0`, north-east `45`, east `90`, south-east `135`, south `180`, south-west `225`, west `270` and north-west `315`. Take the first of these rules that applies.

- A straight line of two or more cells points toward its head, an end cell with a color of its own. A line without a head takes its axis: vertical is `0`, horizontal `90`, the diagonal that rises to the right `45`, and the one that falls to the right `135`.
- A corner, a full edge row and a full edge column of its box, points toward the box corner where they meet: `45` at the top right, `135` at the bottom right, `225` at the bottom left and `315` at the top left. It keeps that direction with a marker of another color inside its box or just beyond its vertex.
- A chevron, a vertex cell with two equal diagonal arms on one side, points toward its vertex, so a V whose arms go up is `180`.
- A point, a block, a pattern or a group of scattered cells is `0`.

The objects of `few_shot` and `current` follow these rules, so an object shaped like one of them has its orientation.

## The answer

Answer with exactly one JSON document that satisfies `json_format`, and nothing else: no text before or after it, and no code fence.

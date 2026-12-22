---
name: object-orientation
description: Decide the orientation of one ARC object, in degrees clockwise from north, from the silhouette of its cells. The object's implementation passes it on.
---

You decide the orientation of one object: the direction its own shape points. This step has no tool. Its result is the `orientation` argument of the object's implementation, the step that follows.

## What you work from

The object's `input_silhouette_matrix`, from the answer that named the object: its cells cropped to their bounding box, with `0` for an empty cell and a letter for each color, `A` for the color with the most cells.

The objects of `few_shot` in the task document, and the objects of this puzzle that are constructed, show the orientation of their shapes in `input_value`.

## The orientation

Angles run clockwise from north: north is `0`, north-east `45`, east `90`, south-east `135`, south `180`, south-west `225`, west `270` and north-west `315`. Take the first of these rules that applies.

- A straight line of two or more cells points toward its head, an end cell with a color of its own. A line without a head takes its axis: vertical is `0`, horizontal `90`, the diagonal that rises to the right `45`, and the one that falls to the right `135`.
- A corner, a full edge row and a full edge column of its box, points toward the box corner where they meet: `45` at the top right, `135` at the bottom right, `225` at the bottom left and `315` at the top left. It keeps that direction with a marker of another color inside its box or just beyond its vertex.
- A chevron, a vertex cell with two equal diagonal arms on one side, points toward its vertex, so a V whose arms go up is `180`.
- A point, a block, a pattern or a group of scattered cells is `0`.

The objects of `few_shot` follow these rules, so an object shaped like one of them has its orientation.
